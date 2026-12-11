use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::ast::{
    ConstructorPatternResolution, Expression, IdentifierResolution, Pattern,
    RecordPatternResolution, Span, StructCallResolution,
};
use syntax::program::{CallOperation, EqualityRecipe};
use syntax::resolution::DotAccessResolution;

use crate::model::facts::{Selections, UsageFacts};
use crate::model::store::Store;
use crate::settle::written_names::unrecorded_names;
use crate::task::internal_error::report_internal_error;

struct Verifier<'a> {
    store: &'a Store,
    selections: &'a Selections,
    recorded_uses: FxHashMap<Span, Vec<Span>>,
    sink: &'a LocalSink,
}

pub(super) fn verify_frozen_program(
    store: &Store,
    selections: &Selections,
    usages: &UsageFacts,
    sink: &LocalSink,
) {
    let mut recorded_uses: FxHashMap<Span, Vec<Span>> = FxHashMap::default();
    for usage in usages {
        recorded_uses
            .entry(usage.definition_span)
            .or_default()
            .push(usage.usage_span);
    }
    let verifier = Verifier {
        store,
        selections,
        recorded_uses,
        sink,
    };

    #[expect(clippy::iter_over_hash_type)]
    for package in store.packages().values() {
        for file in package.files.values().filter(|file| !file.is_d_lis()) {
            for item in &file.items {
                verifier.verify_expression(item);
            }
        }
    }
    for unrecorded in unrecorded_names(store, usages)
        .into_iter()
        .filter(|unrecorded| unrecorded.resolves)
    {
        report_internal_error(
            sink,
            Some(&unrecorded.span),
            &format!(
                "the name `{}` at {:?} has no recorded use",
                unrecorded.name, unrecorded.span
            ),
        );
    }
    #[expect(clippy::iter_over_hash_type)]
    for operation in selections.operations.values() {
        if let CallOperation::BoundMethod { bound, .. } = operation
            && bound.has_variables()
        {
            report_internal_error(sink, None, "a selected bound method holds a type variable");
        }
    }
    #[expect(clippy::iter_over_hash_type)]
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
        if let Expression::StructCall {
            resolution: StructCallResolution::Unresolved,
            ..
        } = expression
        {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the struct literal at {span:?} has no recorded resolution"),
            );
        }
        if let Expression::DotAccess {
            resolution: DotAccessResolution::Unresolved,
            ..
        } = expression
        {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the member access at {span:?} has no recorded resolution"),
            );
        }
        self.verify_name_use(expression);
        expression.introduced_patterns(|pattern, _| self.verify_pattern(pattern));
        for child in expression.children() {
            self.verify_expression(child);
        }
    }

    fn verify_pattern(&self, pattern: &Pattern) {
        let unresolved = match pattern {
            Pattern::EnumVariant {
                resolution, fields, ..
            } => {
                fields.iter().for_each(|field| self.verify_pattern(field));
                matches!(resolution, ConstructorPatternResolution::Unresolved)
            }
            Pattern::Struct {
                resolution, fields, ..
            } => {
                fields
                    .iter()
                    .for_each(|field| self.verify_pattern(&field.value));
                matches!(resolution, RecordPatternResolution::Unresolved)
            }
            Pattern::Tuple { elements, .. }
            | Pattern::Or {
                patterns: elements, ..
            }
            | Pattern::Slice {
                prefix: elements, ..
            } => {
                elements
                    .iter()
                    .for_each(|element| self.verify_pattern(element));
                false
            }
            Pattern::AsBinding { pattern, .. } => {
                self.verify_pattern(pattern);
                false
            }
            Pattern::Literal { .. }
            | Pattern::Unit { .. }
            | Pattern::WildCard { .. }
            | Pattern::Identifier { .. } => false,
        };
        if unresolved {
            let span = pattern.get_span();
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the pattern at {span:?} has no recorded resolution"),
            );
        }
    }

    fn verify_name_use(&self, expression: &Expression) {
        let (span, definition_span) = match expression {
            Expression::Identifier {
                value,
                resolution,
                name_span,
                ..
            } => {
                if value.contains('.') {
                    report_internal_error(
                        self.sink,
                        Some(name_span),
                        &format!("the identifier `{value}` at {name_span:?} holds a dotted path"),
                    );
                }
                (*name_span, self.identifier_definition_span(resolution))
            }
            Expression::DotAccess {
                resolution,
                member_span,
                ..
            } => (*member_span, self.member_definition_span(resolution)),
            _ => return,
        };

        let Some(definition_span) = definition_span else {
            return;
        };
        let is_recorded = self
            .recorded_uses
            .get(&definition_span)
            .is_some_and(|uses| uses.contains(&span));
        if !is_recorded {
            report_internal_error(
                self.sink,
                Some(&span),
                &format!("the name at {span:?} resolves, but its use is not recorded"),
            );
        }
    }

    fn identifier_definition_span(&self, resolution: &IdentifierResolution) -> Option<Span> {
        match resolution {
            IdentifierResolution::Definition { name, .. } => {
                self.store.get_definition(name)?.name_span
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
