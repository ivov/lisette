use crate::inspect::walk::FileVisitState;
use syntax::ast::{BindingId, Expression, IdentifierResolution};

pub(crate) fn check_unnecessary_range_loop(expression: &Expression, state: &FileVisitState) {
    let Expression::For {
        binding,
        iterable,
        body,
        ..
    } = expression
    else {
        return;
    };
    let Some(index_id) = binding.pattern.binding_id() else {
        return;
    };
    let Expression::Range {
        start: Some(start),
        end: Some(end),
        inclusive: false,
        span,
        ..
    } = iterable.unwrap_parens()
    else {
        return;
    };
    if start.as_integer() != Some(0) {
        return;
    }
    let Some((collection, collection_id)) = length_receiver(end) else {
        return;
    };

    let mut search = IndexOnlyUseSearch {
        index_id,
        collection_id,
        outcome: SearchOutcome::Searching,
    };
    search.walk(body);

    if search.outcome == SearchOutcome::FoundIndexing {
        state
            .sink
            .push(diagnostics::lint::unnecessary_range_loop(span, collection));
    }
}

fn length_receiver(expression: &Expression) -> Option<(&str, BindingId)> {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    if member != "length" {
        return None;
    }
    let Expression::Identifier {
        value,
        resolution: IdentifierResolution::Binding(binding_id),
        ..
    } = receiver.unwrap_parens()
    else {
        return None;
    };
    if !receiver.get_type().is_slice() {
        return None;
    }
    Some((value.as_str(), *binding_id))
}

struct IndexOnlyUseSearch {
    index_id: BindingId,
    collection_id: BindingId,
    outcome: SearchOutcome,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchOutcome {
    Searching,
    FoundIndexing,
    Disqualified,
}

impl IndexOnlyUseSearch {
    fn walk(&mut self, expression: &Expression) {
        if self.outcome == SearchOutcome::Disqualified {
            return;
        }
        match expression {
            Expression::Assignment { target, value, .. } => {
                if touches_slice_place(target) {
                    self.outcome = SearchOutcome::Disqualified;
                    return;
                }
                self.walk(target);
                self.walk(value);
            }
            Expression::Reference {
                expression: inner, ..
            } => {
                if touches_slice_place(inner) {
                    self.outcome = SearchOutcome::Disqualified;
                    return;
                }
                self.walk(inner);
            }
            Expression::Call { .. }
            | Expression::Function { .. }
            | Expression::Lambda { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. } => {
                self.outcome = SearchOutcome::Disqualified;
            }
            Expression::IndexedAccess {
                expression: receiver,
                index,
                ..
            } => {
                if receiver.binding_id() == Some(self.collection_id)
                    && index.binding_id() == Some(self.index_id)
                {
                    self.outcome = SearchOutcome::FoundIndexing;
                    return;
                }
                self.walk(receiver);
                self.walk(index);
            }
            other => {
                if other.binding_id() == Some(self.index_id) {
                    self.outcome = SearchOutcome::Disqualified;
                    return;
                }
                for child in other.children() {
                    self.walk(child);
                }
            }
        }
    }
}

fn touches_slice_place(expression: &Expression) -> bool {
    let expression = expression.unwrap_parens();
    if expression.get_type().is_slice() {
        return true;
    }
    match expression {
        Expression::IndexedAccess { expression, .. } | Expression::DotAccess { expression, .. } => {
            touches_slice_place(expression)
        }
        _ => false,
    }
}
