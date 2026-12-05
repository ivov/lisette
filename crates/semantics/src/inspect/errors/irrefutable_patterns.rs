use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use syntax::ast::{Binding, Expression, Pattern, SelectArm, outermost_or_patterns};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let sink = state.sink;
    match expression {
        Expression::Let { binding, mode, .. } => {
            check_as_bindings(&binding.pattern, sink);
            if mode.else_block().is_none() && !mode.is_assert() {
                check_irrefutable_pattern(&binding.pattern, sink);
            } else {
                check_bare_literal_pattern(&binding.pattern, sink);
            }
        }
        Expression::For { binding, .. } => {
            check_as_bindings(&binding.pattern, sink);
            check_irrefutable_pattern(&binding.pattern, sink);
        }
        Expression::Function { params, .. } | Expression::Lambda { params, .. } => {
            for param in params {
                check_param(param, sink);
            }
        }
        Expression::Select { arms, .. } => {
            for arm in arms {
                check_select_arm(arm, sink);
            }
        }
        _ => {}
    }
}

fn check_param(param: &Binding, sink: &LocalSink) {
    check_as_bindings(&param.pattern, sink);
    check_irrefutable_pattern(&param.pattern, sink);
}

fn check_select_arm(arm: &SelectArm, sink: &LocalSink) {
    if let SelectArm::Receive { binding, .. } = arm {
        check_irrefutable_pattern(binding, sink);
    }
}

fn check_as_bindings(pattern: &Pattern, sink: &LocalSink) {
    match pattern {
        Pattern::AsBinding { span, .. } => {
            sink.push(diagnostics::infer::as_binding_in_irrefutable_context(*span));
        }
        Pattern::Tuple { elements, .. } => {
            for elem in elements {
                check_as_bindings(elem, sink);
            }
        }
        Pattern::Struct { fields, .. } => {
            for field in fields {
                check_as_bindings(&field.value, sink);
            }
        }
        Pattern::Slice { prefix, .. } => {
            for elem in prefix {
                check_as_bindings(elem, sink);
            }
        }
        Pattern::EnumVariant { fields, .. } => {
            for field in fields {
                check_as_bindings(field, sink);
            }
        }
        _ => {}
    }
}

fn check_irrefutable_pattern(pattern: &Pattern, sink: &LocalSink) {
    if let Pattern::AsBinding { pattern, .. } = pattern {
        check_irrefutable_pattern(pattern, sink);
        return;
    }

    if matches!(pattern, Pattern::Literal { .. }) {
        sink.push(diagnostics::infer::literal_pattern_in_binding(
            pattern.get_span(),
        ));
    }

    for or_pattern in outermost_or_patterns(pattern) {
        sink.push(diagnostics::infer::or_pattern_in_irrefutable_context(
            or_pattern.get_span(),
        ));
    }
}

fn check_bare_literal_pattern(pattern: &Pattern, sink: &LocalSink) {
    let mut innermost = pattern;
    while let Pattern::AsBinding { pattern, .. } = innermost {
        innermost = pattern;
    }
    if matches!(innermost, Pattern::Literal { .. }) {
        sink.push(diagnostics::infer::literal_pattern_in_binding(
            pattern.get_span(),
        ));
    }
}
