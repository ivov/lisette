use diagnostics::LocalSink;
use syntax::ast::Expression;
use syntax::program::{CallOperation, EqualityRecipe};

use crate::model::facts::Selections;
use crate::model::store::Store;
use crate::settle::unresolved::mentions_type_variable;
use crate::task::internal_error::report_internal_error;

pub(crate) fn verify_frozen_program(store: &Store, selections: &Selections, sink: &LocalSink) {
    for package in store.packages().values() {
        for file in package.files.values().filter(|file| !file.is_d_lis()) {
            for item in &file.items {
                verify_expression(item, selections, sink);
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

fn verify_expression(expression: &Expression, selections: &Selections, sink: &LocalSink) {
    let span = expression.get_span();
    if expression.get_type().is_uninferred() {
        report_internal_error(
            sink,
            Some(&span),
            &format!("the expression at {span:?} has no recorded type"),
        );
    }
    if matches!(expression.unwrap_parens(), Expression::Call { .. })
        && matches!(
            selections.call_operation(expression),
            None | Some(CallOperation::Unavailable)
        )
    {
        report_internal_error(
            sink,
            Some(&span),
            &format!("the call at {span:?} has no recorded call kind"),
        );
    }
    for child in expression.children() {
        verify_expression(child, selections, sink);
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
