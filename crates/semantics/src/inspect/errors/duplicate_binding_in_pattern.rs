use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::ast::{Expression, Pattern, SelectArm, Span};

use syntax::ast::{collect_pattern_bindings, expand_or_patterns};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let sink = state.sink;
    match expression {
        Expression::Let { binding, .. } | Expression::For { binding, .. } => {
            check_pattern(&binding.pattern, sink);
        }
        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. } => {
            check_pattern(pattern, sink);
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                check_pattern(&arm.pattern, sink);
            }
        }
        Expression::Select { arms, .. } => {
            for arm in arms {
                check_select_arm(arm, sink);
            }
        }
        Expression::Function { params, .. } | Expression::Lambda { params, .. } => {
            for param in params {
                check_pattern(&param.pattern, sink);
            }
        }
        _ => {}
    }
}

fn check_select_arm(arm: &SelectArm, sink: &LocalSink) {
    if let SelectArm::Receive { binding, .. } = arm {
        check_pattern(binding, sink);
    } else if let SelectArm::MatchReceive { arms, .. } = arm {
        for arm in arms {
            check_pattern(&arm.pattern, sink);
        }
    }
}

fn check_pattern(pattern: &Pattern, sink: &LocalSink) {
    let mut reported: Vec<(Span, Span)> = vec![];
    for expansion in expand_or_patterns(pattern, &|_| true) {
        let bindings = collect_pattern_bindings(&expansion.pattern);
        let mut seen: FxHashMap<&str, Span> = FxHashMap::default();
        for (name, span) in &bindings {
            if let Some(first_span) = seen.get(name.as_str()) {
                if !reported.contains(&(*first_span, *span)) {
                    reported.push((*first_span, *span));
                    sink.push(diagnostics::infer::duplicate_binding_in_pattern(
                        name,
                        *first_span,
                        *span,
                    ));
                }
            } else {
                seen.insert(name.as_str(), *span);
            }
        }
    }
}
