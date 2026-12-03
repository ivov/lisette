use diagnostics::LocalSink;
use rustc_hash::FxHashSet;
use syntax::ast::{Expression, IdentifierResolution, Span};
use syntax::program::{CallOperation, DotAccessResolution, EqualityRecipe};

use crate::model::facts::{Selections, UsageFacts};
use crate::model::store::Store;
use crate::settle::unresolved::mentions_type_variable;
use crate::task::internal_error::report_internal_error;

struct Verifier<'a> {
    store: &'a Store,
    selections: &'a Selections,
    recorded_uses: FxHashSet<(u32, u32, Span)>,
    sink: &'a LocalSink,
}

pub(super) fn verify_frozen_program(
    store: &Store,
    selections: &Selections,
    usages: &UsageFacts,
    sink: &LocalSink,
) {
    let verifier = Verifier {
        store,
        selections,
        recorded_uses: usages
            .into_iter()
            .map(|usage| {
                (
                    usage.usage_span.file_id,
                    usage.usage_span.byte_offset,
                    usage.definition_span,
                )
            })
            .collect(),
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
            && mentions_type_variable(bound)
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
        if matches!(expression.unwrap_parens(), Expression::Call { .. })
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
        for child in expression.children() {
            self.verify_expression(child);
        }
    }

    fn verify_name_use(&self, expression: &Expression) {
        let (span, definition_span) = match expression {
            Expression::Identifier {
                resolution, span, ..
            } => (*span, self.identifier_definition_span(resolution)),
            Expression::DotAccess {
                resolution, span, ..
            } => (*span, self.member_definition_span(resolution)),
            _ => return,
        };
        let Some(definition_span) = definition_span else {
            return;
        };
        if !self
            .recorded_uses
            .contains(&(span.file_id, span.byte_offset, definition_span))
        {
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
        if mentions_type_variable(&element.ty) {
            report_internal_error(sink, None, "a selected equality holds a type variable");
        }
        verify_equality(&element.recipe, sink);
    }
}
