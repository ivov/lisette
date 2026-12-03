use crate::model::facts::interface_satisfactions::InterfaceSatisfactions;
use crate::model::facts::{
    BindingFact, DeadCodeFact, ExpressionOnlyFstringFact, FactParts, Facts, OverusedReferenceFact,
    Selections, UnprefixedFstringFact, UsageFacts, UsageIndex,
};
use crate::settle::unresolved::report_failed_package_obligations;
use crate::settle::verify::verify_frozen_program;
use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};
use syntax::ast::{
    Binding, BindingId, Expression, ExpressionId, IdentifierResolution, Span, VariantFields,
};
use syntax::collections::DenseMap;
use syntax::program::{
    CheckedBodies, CheckedBodiesBuilder, DotAccessResolution, EmitBindings, PRELUDE_PACKAGE_ID,
    PatternPositions, strip_go_prefix,
};
use syntax::types::{SubstitutionMap, Symbol, Type, Unaliased};

use crate::model::store::Store;
use crate::task::type_env::TypeEnv;

mod traversal;

pub(crate) struct FreezeFolder<'a> {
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
    pub(super) fn new(env: &'a TypeEnv, store: &'a Store) -> Self {
        Self {
            env,
            store,
            package_id: None,
            mentions_unspellable_type: Cell::new(false),
            named_types: RefCell::default(),
            alias_targets: RefCell::default(),
        }
    }

    pub(crate) fn in_package(env: &'a TypeEnv, store: &'a Store, package_id: &'a str) -> Self {
        Self {
            package_id: Some(package_id),
            ..Self::new(env, store)
        }
    }

    pub(crate) fn mentions_unspellable_type(&self) -> bool {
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

    pub(crate) fn freeze_facts(&self, facts: &mut Facts) {
        facts.walk_conformance_types_mut(
            |ty| {
                self.env.resolve_in_place(ty);
                self.normalize_ref_aliases_in_place(ty);
            },
            |id| self.store.get_definition(id),
        );
        facts.walk_obligation_types_mut(|ty| {
            self.env.resolve_in_place(ty);
        });
        facts.walk_value_use_types_mut(|ty| self.freeze_and_normalize_ref_aliases(ty));
        facts.add_interface_pattern_positions(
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

    fn freeze_and_normalize_ref_aliases(&self, ty: &mut Type) {
        self.env.resolve_in_place(ty);
        self.normalize_ref_aliases_in_place(ty);
    }

    fn freeze_instantiation(&self, instantiation: &mut SubstitutionMap) {
        for ty in instantiation.types_mut() {
            self.freeze_and_normalize_ref_aliases(ty);
        }
    }

    fn freeze_binding(&self, binding: &mut Binding) {
        self.freeze_ty(&mut binding.ty);
        self.freeze_pattern(&mut binding.pattern);
    }

    fn freeze_variant_fields(&self, vf: &mut VariantFields) {
        match vf {
            VariantFields::Unit => {}
            VariantFields::Tuple(fields) | VariantFields::Struct(fields) => {
                for f in fields {
                    self.freeze_ty(&mut f.ty);
                }
            }
        }
    }

    #[expect(clippy::too_many_lines)]
    fn freeze_own_types(&mut self, expression: &mut Expression) {
        match expression {
            Expression::Identifier { ty, resolution, .. } => {
                self.freeze_and_normalize_ref_aliases(ty);
                if let IdentifierResolution::Definition { instantiation, .. }
                | IdentifierResolution::Method { instantiation, .. } = resolution
                {
                    self.freeze_instantiation(instantiation);
                }
            }

            Expression::DotAccess { ty, resolution, .. } => {
                self.freeze_and_normalize_ref_aliases(ty);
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
            | Expression::Block { ty, .. } => self.freeze_and_normalize_ref_aliases(ty),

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
                    self.freeze_ty(&mut f.ty);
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

pub enum ObligationReport {
    Report,
    Skip,
}

pub struct RetainedFacts {
    pub(crate) bindings: DenseMap<BindingId, BindingFact>,
    pub(crate) usages: UsageIndex,
    pub checked_bodies: CheckedBodies,
    pub files_with_unspellable_types: FxHashSet<u32>,
    pub pattern_positions: PatternPositions,
}

pub struct FrozenFacts {
    parts: FactParts,
}

pub fn report_obligations_and_split_facts(
    facts: Facts,
    store: &Store,
    sink: &LocalSink,
    unresolved: ObligationReport,
) -> FrozenFacts {
    if matches!(unresolved, ObligationReport::Report) {
        report_failed_package_obligations(store, facts.package_obligations(), sink);
    }
    let parts = facts.into_parts();
    if cfg!(debug_assertions) && !sink.has_errors() {
        verify_frozen_program(store, &parts.selections, &parts.usages, sink);
    }
    FrozenFacts { parts }
}

impl FrozenFacts {
    pub fn bindings(&self) -> &DenseMap<BindingId, BindingFact> {
        &self.parts.bindings
    }

    pub fn emit_bindings(&self) -> EmitBindings {
        let mut bindings = EmitBindings::default();
        for (&id, binding) in &self.parts.bindings {
            bindings.record(id, binding.mutation, binding.hides);
        }
        bindings
    }

    pub fn usages(&self) -> &UsageFacts {
        &self.parts.usages
    }

    pub(crate) fn selections(&self) -> &Selections {
        &self.parts.selections
    }

    pub fn dead_code(&self) -> &[DeadCodeFact] {
        &self.parts.dead_code
    }

    pub fn overused_references(&self) -> &[OverusedReferenceFact] {
        &self.parts.overused_references
    }

    pub fn always_failing_try_blocks(&self) -> &[Span] {
        &self.parts.always_failing_try_blocks
    }

    pub fn expression_only_fstrings(&self) -> &[ExpressionOnlyFstringFact] {
        &self.parts.expression_only_fstrings
    }

    pub fn redundant_pipeline_placeholders(&self) -> &[Span] {
        &self.parts.redundant_pipeline_placeholders
    }

    pub fn unprefixed_fstrings(&self) -> &[UnprefixedFstringFact] {
        &self.parts.unprefixed_fstrings
    }

    pub fn interface_satisfied_methods(
        &self,
    ) -> &FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>> {
        &self.parts.interface_satisfied_methods
    }

    pub(crate) fn method_spelling_pinned_by_interface(
        &self,
        package_id: &str,
        method_name: &str,
        type_name: &str,
    ) -> bool {
        self.parts
            .interface_satisfied_methods
            .get(package_id)
            .and_then(|methods| methods.get(method_name))
            .is_some_and(|satisfactions| satisfactions.matches_by_source_name(type_name))
    }

    pub fn suggested_names(&self) -> &FxHashMap<String, FxHashSet<String>> {
        &self.parts.suggested_names
    }

    pub fn checked_bodies(&self) -> &CheckedBodiesBuilder {
        &self.parts.checked_bodies
    }

    pub fn pattern_error_spans(&self) -> &FxHashSet<Span> {
        &self.parts.pattern_error_spans
    }

    pub fn pattern_positions(&self) -> &PatternPositions {
        &self.parts.pattern_positions
    }

    pub fn rejected_binary_spans(&self) -> &FxHashSet<Span> {
        &self.parts.rejected_binary_spans
    }

    pub fn function_spans(&self) -> &[Span] {
        &self.parts.function_spans
    }

    pub fn files_with_unspellable_types(&self) -> &FxHashSet<u32> {
        &self.parts.files_with_unspellable_types
    }

    pub fn lambdas_in_go_function_slots(&self) -> &FxHashSet<ExpressionId> {
        &self.parts.lambdas_in_go_function_slots
    }

    pub fn into_retained(self) -> RetainedFacts {
        RetainedFacts {
            bindings: self.parts.bindings,
            usages: self.parts.usages.freeze(),
            checked_bodies: self.parts.checked_bodies.publish(),
            files_with_unspellable_types: self.parts.files_with_unspellable_types,
            pattern_positions: self.parts.pattern_positions,
        }
    }
}
