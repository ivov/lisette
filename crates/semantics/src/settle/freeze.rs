//! Post-inference freeze pass.
//!
//! After inference finishes, every `Type` field reachable through the AST is
//! env-resolved: bound type variables are substituted with their values,
//! unbound vars are left as-is. Downstream crates (emit, lsp, format, cache)
//! therefore do not need access to the checker's `TypeEnv`: the emitter maps
//! any remaining unbound `Type::Var` to Go's `any`.

use crate::model::facts::{
    BindingFact, DeadCodeFact, ExpressionOnlyFstringFact, FactParts, Facts, InterfaceSatisfactions,
    OverusedReferenceFact, Selections, UnprefixedFstringFact, UsageFacts, UsageIndex,
};
use crate::settle::unresolved::report_deferred_checks;
use crate::settle::verify::verify_frozen_program;
use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};
use syntax::ast::{
    Binding, BindingId, EnumFieldDefinition, Expression, ExpressionId, FormatStringPart,
    IdentifierResolution, Literal, Pattern, SelectArm, SequencePatternResolution, Span,
    StructFieldDefinition, StructSpread, VariantFields,
};
use syntax::collections::DenseMap;
use syntax::program::{
    CheckedBodies, CheckedBodiesBuilder, DotAccessResolution, PRELUDE_PACKAGE_ID, PatternPositions,
    strip_go_prefix,
};
use syntax::types::{SubstitutionMap, Symbol, Type, Unaliased};

use crate::model::store::Store;
use crate::task::type_env::TypeEnv;

pub struct FreezeFolder<'a> {
    env: &'a TypeEnv,
    store: &'a Store,
    package_id: Option<&'a str>,
    mentions_unspellable_type: Cell<bool>,
    named_types: RefCell<FxHashMap<Symbol, NamedType>>,
    alias_targets: RefCell<FxHashMap<Type, Type>>,
}

#[derive(Clone, Copy)]
struct NamedType {
    is_alias: bool,
    is_unspellable: bool,
}

impl<'a> FreezeFolder<'a> {
    pub fn new(env: &'a TypeEnv, store: &'a Store) -> Self {
        Self {
            env,
            store,
            package_id: None,
            mentions_unspellable_type: Cell::new(false),
            named_types: RefCell::default(),
            alias_targets: RefCell::default(),
        }
    }

    pub fn in_package(env: &'a TypeEnv, store: &'a Store, package_id: &'a str) -> Self {
        Self {
            package_id: Some(package_id),
            ..Self::new(env, store)
        }
    }

    pub fn mentions_unspellable_type(&self) -> bool {
        self.mentions_unspellable_type.get()
    }

    fn looks_for_unspellable_types(&self) -> bool {
        self.package_id.is_some() && !self.mentions_unspellable_type.get()
    }

    fn unaliased(&self, ty: &Type) -> Unaliased {
        self.store
            .unaliased_cached(ty, &mut self.alias_targets.borrow_mut())
    }

    fn normalize_ref_aliases(&self, ty: &Type) -> Type {
        if matches!(ty, Type::Nominal { .. }) {
            let peeled = self.unaliased(ty).into_type();
            if peeled.is_ref() {
                return self.normalize_ref_aliases(&peeled);
            }
        }
        ty.map_children(|child| self.normalize_ref_aliases(child))
    }

    fn scan(&self, ty: &Type) -> bool {
        let mut mentions_ref_alias = false;
        match ty {
            Type::Nominal { id, .. } => {
                if self.note_named_type(id) {
                    let target = self.unaliased(ty).into_type();
                    mentions_ref_alias = target.is_ref();
                    if self.looks_for_unspellable_types() {
                        self.note_alias_target(&target, &mut vec![id.clone()]);
                    }
                }
            }
            Type::Function(function) => {
                for bound in &function.bounds {
                    mentions_ref_alias |= self.scan(&bound.generic);
                    mentions_ref_alias |= self.scan(&bound.ty);
                }
            }
            Type::Error(_) => self.mentions_unspellable_type.set(true),
            _ => {}
        }
        for child in ty.children() {
            mentions_ref_alias |= self.scan(child);
        }
        mentions_ref_alias
    }

    fn note_alias_target(&self, ty: &Type, expanding: &mut Vec<Symbol>) {
        match ty {
            Type::Nominal { id, .. } => {
                if self.note_named_type(id) && !expanding.contains(id) {
                    expanding.push(id.clone());
                    self.note_alias_target(&self.unaliased(ty).into_type(), expanding);
                    expanding.pop();
                }
            }
            Type::Error(_) => self.mentions_unspellable_type.set(true),
            _ => {}
        }
        for child in ty.children() {
            self.note_alias_target(child, expanding);
        }
    }

    fn note_named_type(&self, id: &Symbol) -> bool {
        let cached = self.named_types.borrow().get(id).copied();
        let named = cached.unwrap_or_else(|| {
            let named = NamedType {
                is_alias: self
                    .store
                    .get_definition(id)
                    .is_some_and(|definition| definition.is_type_alias()),
                is_unspellable: self.is_unspellable_name(id),
            };
            self.named_types.borrow_mut().insert(id.clone(), named);
            named
        });
        if named.is_unspellable {
            self.mentions_unspellable_type.set(true);
        }
        named.is_alias
    }

    fn is_unspellable_name(&self, id: &str) -> bool {
        let Some(current_package) = self.package_id else {
            return false;
        };
        let split = match strip_go_prefix(id) {
            Some(rest) => rest
                .rsplit_once('.')
                .map(|(_, name)| (&id[..id.len() - name.len() - 1], name)),
            None => id.split_once('.'),
        };
        let Some((package, name)) = split else {
            return false;
        };
        package != current_package
            && package != PRELUDE_PACKAGE_ID
            && name != "Unknown"
            && !name.starts_with(char::is_uppercase)
    }

    fn normalize_ref_aliases_in_place(&self, ty: &mut Type) {
        if self.scan(ty) {
            *ty = self.normalize_ref_aliases(ty);
        }
    }

    pub fn freeze_items(&mut self, mut items: Vec<Expression>) -> Vec<Expression> {
        for item in &mut items {
            self.freeze_expr(item);
        }
        items
    }

    fn freeze_expr(&mut self, expression: &mut Expression) {
        if let Expression::Binary { .. } = expression {
            let mut current = expression;
            loop {
                match current {
                    Expression::Binary {
                        left, right, ty, ..
                    } => {
                        self.freeze_expr_ty(ty);
                        self.freeze_expr(right.as_mut());
                        current = left.as_mut();
                    }
                    leaf => {
                        self.freeze_expr(leaf);
                        break;
                    }
                }
            }
            return;
        }

        self.recurse_children(expression);
        self.freeze_outer(expression);
    }

    fn recurse_children(&mut self, expression: &mut Expression) {
        match expression {
            Expression::Block { items, .. }
            | Expression::TryBlock { items, .. }
            | Expression::RecoverBlock { items, .. }
            | Expression::Tuple {
                elements: items, ..
            } => {
                for item in items {
                    self.freeze_expr(item);
                }
            }

            Expression::ImplBlock { methods, .. } => {
                for method in methods {
                    self.freeze_expr(method);
                }
            }

            Expression::Call {
                expression,
                args,
                spread,
                ..
            } => {
                self.freeze_expr(expression.as_mut());
                for arg in args {
                    self.freeze_expr(arg);
                }
                if let Some(spread) = spread.as_mut() {
                    self.freeze_expr(spread);
                }
            }

            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => {
                self.freeze_expr(condition.as_mut());
                self.freeze_expr(consequence.as_mut());
                if let Some(alternative) = alternative {
                    self.freeze_expr(alternative.as_mut());
                }
            }

            Expression::IfLet {
                scrutinee,
                consequence,
                alternative,
                ..
            } => {
                self.freeze_expr(scrutinee.as_mut());
                self.freeze_expr(consequence.as_mut());
                if let Some(alternative) = alternative.expression_mut() {
                    self.freeze_expr(alternative);
                }
            }

            Expression::Match { subject, arms, .. } => {
                self.freeze_expr(subject.as_mut());
                for arm in arms {
                    self.freeze_pattern(&mut arm.pattern);
                    self.freeze_expr(arm.expression.as_mut());
                    if let Some(guard) = &mut arm.guard {
                        self.freeze_expr(guard.as_mut());
                    }
                }
            }

            Expression::Let { value, mode, .. } => {
                self.freeze_expr(value.as_mut());
                if let Some(else_block) = mode.else_block_mut() {
                    self.freeze_expr(else_block);
                }
            }

            Expression::Return { expression, .. }
            | Expression::Propagate { expression, .. }
            | Expression::Unary { expression, .. }
            | Expression::Paren { expression, .. }
            | Expression::DotAccess { expression, .. }
            | Expression::Reference { expression, .. }
            | Expression::Task { expression, .. }
            | Expression::Defer { expression, .. }
            | Expression::Assert { expression, .. }
            | Expression::Cast { expression, .. } => {
                self.freeze_expr(expression.as_mut());
            }

            Expression::Const { expression, .. } => {
                if let Some(value) = expression.value_mut() {
                    self.freeze_expr(value);
                }
            }

            Expression::IndexedAccess {
                expression, index, ..
            } => {
                self.freeze_expr(expression.as_mut());
                self.freeze_expr(index.as_mut());
            }

            Expression::Assignment { target, value, .. } => {
                self.freeze_expr(target.as_mut());
                self.freeze_expr(value.as_mut());
            }

            Expression::StructCall {
                field_assignments,
                spread,
                ..
            } => {
                for assignment in field_assignments {
                    self.freeze_expr(assignment.value.as_mut());
                }
                if let StructSpread::From(spread) = spread {
                    self.freeze_expr(spread.as_mut());
                }
            }

            Expression::Function { body, .. } => {
                if let Some(body) = body.definition_mut() {
                    self.freeze_expr(body);
                }
            }

            Expression::Lambda { body, .. } | Expression::Loop { body, .. } => {
                self.freeze_expr(body.as_mut());
            }

            Expression::For { iterable, body, .. } => {
                self.freeze_expr(iterable.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::While {
                condition, body, ..
            } => {
                self.freeze_expr(condition.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::WhileLet {
                scrutinee, body, ..
            } => {
                self.freeze_expr(scrutinee.as_mut());
                self.freeze_expr(body.as_mut());
            }

            Expression::Select { arms, .. } => {
                for arm in arms {
                    self.recurse_select_arm(arm);
                }
            }

            Expression::Break {
                value: Some(value), ..
            } => {
                self.freeze_expr(value.as_mut());
            }

            Expression::Range { start, end, .. } => {
                if let Some(start) = start {
                    self.freeze_expr(start.as_mut());
                }
                if let Some(end) = end {
                    self.freeze_expr(end.as_mut());
                }
            }

            Expression::Literal { literal, .. } => match literal {
                Literal::Slice(elements) => {
                    for element in elements {
                        self.freeze_expr(element);
                    }
                }
                Literal::FormatString(parts) => {
                    for part in parts {
                        if let FormatStringPart::Expression(expression) = part {
                            self.freeze_expr(expression.as_mut());
                        }
                    }
                }
                _ => {}
            },

            Expression::Binary { .. }
            | Expression::Interface { .. }
            | Expression::Identifier { .. }
            | Expression::Enum { .. }
            | Expression::Struct { .. }
            | Expression::TypeAlias { .. }
            | Expression::VariableDeclaration { .. }
            | Expression::PackageImport { .. }
            | Expression::Break { value: None, .. }
            | Expression::Continue { .. }
            | Expression::Unit { .. } => {}
        }
    }

    fn recurse_select_arm(&mut self, arm: &mut SelectArm) {
        match arm {
            SelectArm::Receive {
                binding,
                receive_expression,
                body,
            } => {
                self.freeze_pattern(binding);
                self.freeze_expr(receive_expression.as_mut());
                self.freeze_expr(body.as_mut());
            }
            SelectArm::Send {
                send_expression,
                body,
            } => {
                self.freeze_expr(send_expression.as_mut());
                self.freeze_expr(body.as_mut());
            }
            SelectArm::MatchReceive {
                receive_expression,
                arms,
            } => {
                self.freeze_expr(receive_expression.as_mut());
                for arm in arms {
                    self.freeze_pattern(&mut arm.pattern);
                    self.freeze_expr(arm.expression.as_mut());
                    if let Some(guard) = &mut arm.guard {
                        self.freeze_expr(guard.as_mut());
                    }
                }
            }
            SelectArm::WildCard { body, .. } => {
                self.freeze_expr(body.as_mut());
            }
        }
    }

    pub fn freeze_facts(&self, facts: &mut Facts) {
        facts.visit_conformance_types_mut(
            |ty| {
                self.env.resolve_in_place(ty);
                self.normalize_ref_aliases_in_place(ty);
            },
            |id| self.store.get_definition(id),
        );
        facts.visit_deferred_types_mut(|ty| {
            self.env.resolve_in_place(ty);
        });
        facts.visit_value_use_types_mut(|ty| self.freeze_expr_ty(ty));
        facts.settle_pattern_positions(
            |ty| {
                self.env.resolve_in_place(ty);
            },
            self.store,
        );
    }

    fn freeze_ty(&self, ty: &mut Type) {
        self.env.resolve_in_place(ty);
        if self.looks_for_unspellable_types() {
            self.scan(ty);
        }
    }

    fn freeze_expr_ty(&self, ty: &mut Type) {
        self.env.resolve_in_place(ty);
        self.normalize_ref_aliases_in_place(ty);
    }

    fn freeze_instantiation(&self, instantiation: &mut SubstitutionMap) {
        for ty in instantiation.types_mut() {
            self.freeze_expr_ty(ty);
        }
    }

    fn freeze_binding(&self, binding: &mut Binding) {
        self.freeze_ty(&mut binding.ty);
        self.freeze_pattern(&mut binding.pattern);
    }

    fn freeze_pattern(&self, pattern: &mut Pattern) {
        match pattern {
            Pattern::Literal { ty, .. } | Pattern::Unit { ty, .. } => self.freeze_ty(ty),
            Pattern::EnumVariant { ty, fields, .. } => {
                self.freeze_ty(ty);
                for f in fields {
                    self.freeze_pattern(f);
                }
            }
            Pattern::Struct { ty, fields, .. } => {
                self.freeze_ty(ty);
                for f in fields {
                    self.freeze_pattern(&mut f.value);
                }
            }
            Pattern::Slice {
                prefix, resolution, ..
            } => {
                for p in prefix {
                    self.freeze_pattern(p);
                }
                match resolution {
                    SequencePatternResolution::Slice { element_type }
                    | SequencePatternResolution::Array { element_type, .. } => {
                        self.freeze_ty(element_type);
                    }
                    SequencePatternResolution::Unresolved => {}
                }
            }
            Pattern::Tuple { elements, .. } => {
                for e in elements {
                    self.freeze_pattern(e);
                }
            }
            Pattern::Or { patterns, .. } => {
                for p in patterns {
                    self.freeze_pattern(p);
                }
            }
            Pattern::AsBinding { pattern, .. } => self.freeze_pattern(pattern),
            Pattern::WildCard { .. } | Pattern::Identifier { .. } => {}
        }
    }

    fn freeze_struct_field(&self, field: &mut StructFieldDefinition) {
        self.freeze_ty(&mut field.ty);
    }

    fn freeze_enum_field(&self, field: &mut EnumFieldDefinition) {
        self.freeze_ty(&mut field.ty);
    }

    fn freeze_variant_fields(&self, vf: &mut VariantFields) {
        match vf {
            VariantFields::Unit => {}
            VariantFields::Tuple(fields) | VariantFields::Struct(fields) => {
                for f in fields {
                    self.freeze_enum_field(f);
                }
            }
        }
    }

    /// Freeze all `Type` fields on the outer expression and on any nested
    /// structural nodes (bindings, patterns, variant fields, interface
    /// methods) that `recurse_children` does not walk.
    fn freeze_outer(&mut self, expression: &mut Expression) {
        match expression {
            Expression::Identifier { ty, resolution, .. } => {
                self.freeze_expr_ty(ty);
                if let IdentifierResolution::Definition { instantiation, .. }
                | IdentifierResolution::Method { instantiation, .. } = resolution
                {
                    self.freeze_instantiation(instantiation);
                }
            }

            Expression::DotAccess { ty, resolution, .. } => {
                self.freeze_expr_ty(ty);
                if let DotAccessResolution::PackageMember { instantiation, .. }
                | DotAccessResolution::EnumVariant { instantiation, .. }
                | DotAccessResolution::InstanceMethod { instantiation, .. }
                | DotAccessResolution::InstanceMethodValue { instantiation, .. }
                | DotAccessResolution::StaticMethod { instantiation, .. } = resolution
                {
                    self.freeze_instantiation(instantiation);
                }
            }

            Expression::Literal { ty, .. }
            | Expression::Call { ty, .. }
            | Expression::If { ty, .. }
            | Expression::Match { ty, .. }
            | Expression::Tuple { ty, .. }
            | Expression::StructCall { ty, .. }
            | Expression::Return { ty, .. }
            | Expression::Propagate { ty, .. }
            | Expression::TryBlock { ty, .. }
            | Expression::RecoverBlock { ty, .. }
            | Expression::ImplBlock { ty, .. }
            | Expression::Binary { ty, .. }
            | Expression::Unary { ty, .. }
            | Expression::Paren { ty, .. }
            | Expression::Const { ty, .. }
            | Expression::VariableDeclaration { ty, .. }
            | Expression::Loop { ty, .. }
            | Expression::Reference { ty, .. }
            | Expression::IndexedAccess { ty, .. }
            | Expression::Task { ty, .. }
            | Expression::Defer { ty, .. }
            | Expression::Assert { ty, .. }
            | Expression::Select { ty, .. }
            | Expression::Unit { ty, .. }
            | Expression::Range { ty, .. }
            | Expression::Cast { ty, .. }
            | Expression::Block { ty, .. } => self.freeze_expr_ty(ty),

            Expression::Function {
                ty,
                return_type,
                params,
                ..
            } => {
                self.freeze_ty(ty);
                self.freeze_ty(return_type);
                for p in params {
                    self.freeze_binding(p);
                }
            }

            Expression::Lambda { ty, params, .. } => {
                self.freeze_ty(ty);
                for p in params {
                    self.freeze_binding(p);
                }
            }

            Expression::Let { ty, binding, .. } => {
                self.freeze_ty(ty);
                self.freeze_binding(binding);
            }

            Expression::IfLet { ty, pattern, .. } => {
                self.freeze_ty(ty);
                self.freeze_pattern(pattern);
            }

            Expression::For { binding, .. } => {
                self.freeze_binding(binding);
            }

            Expression::WhileLet { pattern, .. } => {
                self.freeze_pattern(pattern);
            }

            Expression::Struct { fields, .. } => {
                for f in fields {
                    self.freeze_struct_field(f);
                }
            }

            Expression::Enum { variants, .. } => {
                for v in variants {
                    self.freeze_variant_fields(&mut v.fields);
                }
            }

            Expression::TypeAlias { ty, .. } => self.freeze_ty(ty),

            Expression::Interface {
                parents,
                method_signatures,
                ..
            } => {
                for parent in parents {
                    self.freeze_ty(&mut parent.ty);
                }
                for signature in method_signatures {
                    self.freeze_expr(signature);
                }
            }

            Expression::Assignment { .. }
            | Expression::While { .. }
            | Expression::Break { .. }
            | Expression::Continue { .. }
            | Expression::PackageImport { .. } => {}
        }
    }
}

pub enum UnresolvedReport {
    Report,
    Skip,
}

pub struct RetainedFacts {
    pub bindings: DenseMap<BindingId, BindingFact>,
    pub usages: UsageIndex,
    pub checked_bodies: CheckedBodies,
    pub files_with_unspellable_types: FxHashSet<u32>,
    pub pattern_positions: PatternPositions,
}

pub struct FrozenFacts {
    bindings: DenseMap<BindingId, BindingFact>,
    usages: UsageFacts,
    checked_bodies: CheckedBodiesBuilder,
    selections: Selections,
    dead_code: Vec<DeadCodeFact>,
    overused_references: Vec<OverusedReferenceFact>,
    always_failing_try_blocks: Vec<Span>,
    expression_only_fstrings: Vec<ExpressionOnlyFstringFact>,
    redundant_pipeline_placeholders: Vec<Span>,
    unprefixed_fstrings: Vec<UnprefixedFstringFact>,
    interface_satisfied_methods: FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>>,
    suggested_names: FxHashMap<String, FxHashSet<String>>,
    pattern_error_spans: FxHashSet<Span>,
    pattern_positions: PatternPositions,
    type_error_spans: FxHashSet<Span>,
    function_spans: Vec<Span>,
    files_with_unspellable_types: FxHashSet<u32>,
    lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

pub fn settle_facts(
    facts: Facts,
    store: &Store,
    sink: &LocalSink,
    unresolved: UnresolvedReport,
) -> FrozenFacts {
    if matches!(unresolved, UnresolvedReport::Report) {
        report_deferred_checks(store, facts.deferred_checks(), sink);
    }
    let FactParts {
        bindings,
        usages,
        checked_bodies,
        selections,
        dead_code,
        overused_references,
        always_failing_try_blocks,
        expression_only_fstrings,
        redundant_pipeline_placeholders,
        unprefixed_fstrings,
        interface_satisfied_methods,
        suggested_names,
        pattern_error_spans,
        pattern_positions,
        type_error_spans,
        function_spans,
        files_with_unspellable_types,
        lambdas_in_go_function_slots,
    } = facts.into_parts();
    if cfg!(debug_assertions) && !sink.has_errors() {
        verify_frozen_program(store, &selections, sink);
    }
    FrozenFacts {
        bindings,
        usages,
        checked_bodies,
        selections,
        dead_code,
        overused_references,
        always_failing_try_blocks,
        expression_only_fstrings,
        redundant_pipeline_placeholders,
        unprefixed_fstrings,
        interface_satisfied_methods,
        suggested_names,
        pattern_error_spans,
        pattern_positions,
        type_error_spans,
        function_spans,
        files_with_unspellable_types,
        lambdas_in_go_function_slots,
    }
}

impl FrozenFacts {
    pub fn bindings(&self) -> &DenseMap<BindingId, BindingFact> {
        &self.bindings
    }

    pub fn usages(&self) -> &UsageFacts {
        &self.usages
    }

    pub fn selections(&self) -> &Selections {
        &self.selections
    }

    pub fn dead_code(&self) -> &[DeadCodeFact] {
        &self.dead_code
    }

    pub fn overused_references(&self) -> &[OverusedReferenceFact] {
        &self.overused_references
    }

    pub fn always_failing_try_blocks(&self) -> &[Span] {
        &self.always_failing_try_blocks
    }

    pub fn expression_only_fstrings(&self) -> &[ExpressionOnlyFstringFact] {
        &self.expression_only_fstrings
    }

    pub fn redundant_pipeline_placeholders(&self) -> &[Span] {
        &self.redundant_pipeline_placeholders
    }

    pub fn unprefixed_fstrings(&self) -> &[UnprefixedFstringFact] {
        &self.unprefixed_fstrings
    }

    pub fn interface_satisfied_methods(
        &self,
    ) -> &FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>> {
        &self.interface_satisfied_methods
    }

    pub fn method_spelling_pinned_by_interface(
        &self,
        package_id: &str,
        method_name: &str,
        type_name: &str,
    ) -> bool {
        self.interface_satisfied_methods
            .get(package_id)
            .and_then(|methods| methods.get(method_name))
            .is_some_and(|satisfactions| satisfactions.spelling_pinned(type_name))
    }

    pub fn suggested_names(&self) -> &FxHashMap<String, FxHashSet<String>> {
        &self.suggested_names
    }

    pub fn checked_bodies(&self) -> &CheckedBodiesBuilder {
        &self.checked_bodies
    }

    pub fn pattern_error_spans(&self) -> &FxHashSet<Span> {
        &self.pattern_error_spans
    }

    pub fn pattern_positions(&self) -> &PatternPositions {
        &self.pattern_positions
    }

    pub fn type_error_spans(&self) -> &FxHashSet<Span> {
        &self.type_error_spans
    }

    pub fn function_spans(&self) -> &[Span] {
        &self.function_spans
    }

    pub fn files_with_unspellable_types(&self) -> &FxHashSet<u32> {
        &self.files_with_unspellable_types
    }

    pub fn lambdas_in_go_function_slots(&self) -> &FxHashSet<ExpressionId> {
        &self.lambdas_in_go_function_slots
    }

    pub fn into_retained(self) -> RetainedFacts {
        RetainedFacts {
            bindings: self.bindings,
            usages: self.usages.freeze(),
            checked_bodies: self.checked_bodies.publish(),
            files_with_unspellable_types: self.files_with_unspellable_types,
            pattern_positions: self.pattern_positions,
        }
    }
}
