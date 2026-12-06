use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use diagnostics::infer;
use rustc_hash::FxHashMap;
use syntax::ast::{Expression, Pattern, Span};

use syntax::ast::{collect_pattern_bindings, expand_or_patterns};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    expression.introduced_patterns(|pattern, _| check_pattern(pattern, state.sink));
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
                    sink.push(infer::duplicate_binding_in_pattern(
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
