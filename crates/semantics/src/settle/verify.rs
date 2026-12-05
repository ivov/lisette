use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{
    Annotation, Binding, ConstructorPatternResolution, Expression, Generic, IdentifierResolution,
    Pattern, RecordPatternResolution, Span, VariantFields,
};
use syntax::program::{CallOperation, DotAccessResolution, EqualityRecipe, PRELUDE_PACKAGE_ID};
use syntax::types::SELF_TYPE_NAME;

use crate::model::facts::{Selections, UsageFacts};
use crate::model::store::Store;
use crate::task::internal_error::report_internal_error;

struct Verifier<'a> {
    store: &'a Store,
    selections: &'a Selections,
    recorded_uses: FxHashMap<Span, Vec<Span>>,
    recorded_names: FxHashSet<Span>,
    sink: &'a LocalSink,
}

pub(super) fn verify_frozen_program(
    store: &Store,
    selections: &Selections,
    usages: &UsageFacts,
    sink: &LocalSink,
) {
    let mut recorded_uses: FxHashMap<Span, Vec<Span>> = FxHashMap::default();
    let mut recorded_names = FxHashSet::default();
    for usage in usages {
        recorded_uses
            .entry(usage.definition_span)
            .or_default()
            .push(usage.usage_span);
        recorded_names.insert(usage.usage_span);
    }
    let verifier = Verifier {
        store,
        selections,
        recorded_uses,
        recorded_names,
        sink,
    };

    for package in store.packages().values() {
        for file in package.files.values().filter(|file| !file.is_d_lis()) {
            for item in &file.items {
                verifier.verify_expression(item);
            }
        }
    }
    for operation in selections.operations.values() {
        if let CallOperation::BoundMethod { bound, .. } = operation
            && bound.has_variables()
        {
            report_internal_error(sink, None, "a selected bound method holds a type variable");
        }
    }
    for recipe in selections.equalities.values() {
        verify_equality(recipe, sink);
    }
}

impl Verifier<'_> {
    fn verify_expression(&self, expression: &Expression) {
        let span = expression.get_span();
        if expression.get_type().is_uninferred() {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the expression at {span:?} has no recorded type"),
            );
        }
        if matches!(expression, Expression::Paren { .. }) {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the typed tree has a paren at {span:?}"),
            );
        }
        if matches!(expression, Expression::Call { .. })
            && matches!(
                self.selections.call_operation(expression),
                None | Some(CallOperation::Unavailable)
            )
        {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the call at {span:?} has no recorded call kind"),
            );
        }
        self.verify_name_use(expression);
        self.verify_written_names(expression);
        expression.introduced_patterns(|pattern, _| self.verify_pattern(pattern));
        for child in expression.children() {
            self.verify_expression(child);
        }
    }

    fn verify_name_use(&self, expression: &Expression) {
        let source = |span: Span| {
            self.store
                .get_file(span.file_id)
                .map(|file| file.source.as_str())
        };
        let (span, name_span, definition_span) = match expression {
            Expression::Identifier {
                value,
                resolution,
                span,
                ..
            } => (
                *span,
                source(*span).and_then(|source| {
                    span.name_segments(source, value)
                        .and_then(|segments| segments.last().copied())
                        .or_else(|| {
                            span.trailing_name(source, value.rsplit('.').next().unwrap_or(value))
                        })
                }),
                self.identifier_definition_span(resolution),
            ),
            Expression::DotAccess {
                member,
                resolution,
                span,
                ..
            } => (
                *span,
                source(*span).and_then(|source| span.trailing_name(source, member)),
                self.member_definition_span(resolution),
            ),
            _ => return,
        };

        let Some(definition_span) = definition_span else {
            return;
        };
        let is_recorded = self
            .recorded_uses
            .get(&definition_span)
            .is_some_and(|uses| uses.iter().any(|usage| Some(*usage) == name_span));
        if !is_recorded {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the name at {span:?} resolves, but its use is not recorded"),
            );
        }
    }

    fn verify_written_names(&self, expression: &Expression) {
        match expression {
            Expression::Identifier {
                value, span, ty, ..
            } if ty.as_import_namespace().is_some() => {
                self.require_name(*span, value);
            }
            Expression::StructCall {
                name,
                field_assignments,
                span,
                ..
            } => {
                self.require_name(*span, name);
                for field in field_assignments {
                    self.require_name(field.name_span, &field.name);
                }
            }
            Expression::Function {
                params,
                return_annotation,
                generics,
                ..
            } => {
                self.verify_generics(generics);
                params.iter().for_each(|param| self.verify_binding(param));
                self.verify_annotation(return_annotation);
            }
            Expression::Lambda {
                params,
                return_annotation,
                ..
            } => {
                params.iter().for_each(|param| self.verify_binding(param));
                self.verify_annotation(return_annotation);
            }
            Expression::Let { binding, .. } | Expression::For { binding, .. } => {
                self.verify_binding(binding);
            }
            Expression::Struct {
                fields, generics, ..
            } => {
                self.verify_generics(generics);
                for field in fields.as_slice() {
                    self.verify_annotation(&field.annotation);
                }
            }
            Expression::Enum {
                variants, generics, ..
            } => {
                self.verify_generics(generics);
                let fields = variants.iter().flat_map(|variant| match &variant.fields {
                    VariantFields::Unit => [].as_slice(),
                    VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
                });
                for field in fields {
                    self.verify_annotation(&field.annotation);
                }
            }
            Expression::TypeAlias {
                annotation,
                generics,
                ..
            }
            | Expression::ImplBlock {
                annotation,
                generics,
                ..
            } => {
                self.verify_generics(generics);
                self.verify_annotation(annotation);
            }
            Expression::Interface {
                generics, parents, ..
            } => {
                self.verify_generics(generics);
                for parent in parents {
                    self.verify_annotation(&parent.annotation);
                }
            }
            Expression::Const {
                annotation: Some(annotation),
                ..
            }
            | Expression::VariableDeclaration { annotation, .. }
            | Expression::Cast {
                target_type: annotation,
                ..
            } => self.verify_annotation(annotation),
            Expression::Call { type_arguments, .. } => {
                for annotation in type_arguments.annotations() {
                    self.verify_annotation(annotation);
                }
            }
            _ => {}
        }
    }

    fn verify_binding(&self, binding: &Binding) {
        if let Some(annotation) = &binding.annotation {
            self.verify_annotation(annotation);
        }
    }

    fn verify_generics(&self, generics: &[Generic]) {
        for annotation in generics.iter().flat_map(Generic::bounds) {
            self.verify_annotation(annotation);
        }
    }

    fn verify_annotation(&self, annotation: &Annotation) {
        match annotation {
            Annotation::Constructor {
                name, params, span, ..
            } => {
                if name != SELF_TYPE_NAME {
                    self.require_name(*span, name);
                }
                for param in params {
                    self.verify_annotation(param);
                }
            }
            Annotation::Function {
                params,
                return_type,
                ..
            } => {
                for param in params {
                    self.verify_annotation(param);
                }
                self.verify_annotation(return_type);
            }
            Annotation::Tuple { elements, .. } => {
                for element in elements {
                    self.verify_annotation(element);
                }
            }
            Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => {}
        }
    }

    fn verify_pattern(&self, pattern: &Pattern) {
        match pattern {
            Pattern::EnumVariant {
                identifier,
                fields,
                resolution,
                span,
                ..
            } => {
                if !matches!(resolution, ConstructorPatternResolution::Unresolved) {
                    self.require_name(*span, identifier);
                }
                for field in fields {
                    self.verify_pattern(field);
                }
            }
            Pattern::Struct {
                identifier,
                fields,
                resolution,
                span,
                ..
            } => {
                if !matches!(resolution, RecordPatternResolution::Unresolved) {
                    self.require_name(*span, identifier);
                }
                for field in fields {
                    self.require_name(field.name_span, &field.name);
                    self.verify_pattern(&field.value);
                }
            }
            Pattern::Tuple { elements, .. }
            | Pattern::Or {
                patterns: elements, ..
            }
            | Pattern::Slice {
                prefix: elements, ..
            } => {
                for element in elements {
                    self.verify_pattern(element);
                }
            }
            Pattern::AsBinding { pattern, .. } => self.verify_pattern(pattern),
            Pattern::Literal { .. }
            | Pattern::Unit { .. }
            | Pattern::WildCard { .. }
            | Pattern::Identifier { .. } => {}
        }
    }

    fn require_name(&self, span: Span, name: &str) {
        if span.is_dummy() {
            return;
        }
        let Some(segments) = self
            .store
            .get_file(span.file_id)
            .and_then(|file| span.name_segments(&file.source, name))
        else {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the name `{name}` at {span:?} does not match its source"),
            );
            return;
        };
        let names_prelude = name.split('.').next() == Some(PRELUDE_PACKAGE_ID);
        for (index, segment) in segments.into_iter().enumerate() {
            if !(names_prelude && index == 0) && !self.recorded_names.contains(&segment) {
                report_internal_error(
                    self.sink,
                    Some(&segment),
                    &format!("the name `{name}` at {segment:?} has no recorded use"),
                );
            }
        }
    }

    fn identifier_definition_span(&self, resolution: &IdentifierResolution) -> Option<Span> {
        match resolution {
            IdentifierResolution::Definition { name, .. } => {
                self.store.get_definition(name)?.name_span
            }
            IdentifierResolution::Method { method, .. } => {
                self.store
                    .get_method(&method.owner, &method.name)?
                    .name_span
            }
            IdentifierResolution::Unresolved | IdentifierResolution::Binding(_) => None,
        }
    }

    fn member_definition_span(&self, resolution: &DotAccessResolution) -> Option<Span> {
        if let Some(method) = resolution.method() {
            return self
                .store
                .get_method(&method.owner, &method.name)?
                .name_span;
        }
        self.store
            .get_definition(resolution.defined_name()?)?
            .name_span
    }
}

fn verify_equality(recipe: &EqualityRecipe, sink: &LocalSink) {
    if let EqualityRecipe::Slice(Some(element)) | EqualityRecipe::Map(Some(element)) = recipe {
        if element.ty.has_variables() {
            report_internal_error(sink, None, "a selected equality holds a type variable");
        }
        verify_equality(&element.recipe, sink);
    }
}
