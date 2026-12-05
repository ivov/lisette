use rustc_hash::FxHashSet;

use crate::inspect::lints::span_edit::span_text;
use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;
use diagnostics::LisetteDiagnostic;
use diagnostics::LocalSink;
use diagnostics::{Edit, Fix};
use syntax::ast::{BindingKind, Span};

pub(crate) fn run(
    store: &Store,
    facts: &FrozenFacts,
    pattern_lints: Vec<LisetteDiagnostic>,
    mut diagnostics: Vec<LisetteDiagnostic>,
    sink: &LocalSink,
) {
    let erroring_functions = erroring_function_spans(facts, sink);
    collect_binding_lints(store, facts, &erroring_functions, &mut diagnostics);
    collect_shadowed_captures(store, facts, &mut diagnostics);
    collect_dead_code(facts, &mut diagnostics);
    diagnostics.extend(pattern_lints);
    collect_overused_references(facts, &mut diagnostics);
    collect_always_failing_try_blocks(facts, &mut diagnostics);
    collect_expression_only_fstrings(store, facts, &mut diagnostics);
    collect_redundant_pipeline_placeholders(store, facts, &mut diagnostics);
    collect_parenthesized_conditions(store, facts, &mut diagnostics);
    collect_unprefixed_fstrings(store, facts, &mut diagnostics);

    diagnostics.sort_by(LisetteDiagnostic::sort_key);
    sink.extend(diagnostics);
}

fn mut_keyword_deletion(store: &Store, name: Span) -> Option<Span> {
    let source = &store.get_file(name.file_id)?.source;
    let name_start = name.byte_offset as usize;
    let before = source.get(..name_start)?.trim_end();
    let mut_start = before.strip_suffix("mut")?.len();
    let preceded_by_word = before[..mut_start]
        .bytes()
        .last()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
    if preceded_by_word {
        return None;
    }
    Some(Span::new(
        name.file_id,
        mut_start as u32,
        (name_start - mut_start) as u32,
    ))
}

fn fstring_inner(store: &Store, span: Span) -> Option<&str> {
    let source = &store.get_file(span.file_id)?.source;
    let text = span_text(source, span)?;
    let inner = text.strip_prefix("f\"")?.strip_suffix('"')?.trim();
    Some(inner.strip_prefix('{')?.strip_suffix('}')?.trim())
}

fn collect_redundant_pipeline_placeholders(
    store: &Store,
    facts: &FrozenFacts,
    out: &mut Vec<LisetteDiagnostic>,
) {
    let produced: Vec<LisetteDiagnostic> = facts
        .redundant_pipeline_placeholders()
        .iter()
        .map(|placeholder| {
            let diagnostic = diagnostics::lint::redundant_pipeline_placeholder(placeholder);
            match placeholder_removal(store, *placeholder) {
                Some(removal) => {
                    diagnostic.with_fix(Fix::new("Remove the `_`", Edit::deletion(removal)))
                }
                None => diagnostic,
            }
        })
        .collect();
    push_suppressible(store, produced, out);
}

fn collect_parenthesized_conditions(
    store: &Store,
    facts: &FrozenFacts,
    out: &mut Vec<LisetteDiagnostic>,
) {
    let produced: Vec<LisetteDiagnostic> = facts
        .parenthesized_conditions()
        .iter()
        .map(|fact| {
            let diagnostic = diagnostics::lint::unnecessary_parens(&fact.span, fact.keyword);
            let inner = store
                .get_file(fact.inner.file_id)
                .and_then(|file| span_text(&file.source, fact.inner));
            match inner {
                Some(inner) => diagnostic.with_fix(Fix::new(
                    "Remove redundant parentheses",
                    Edit::replacement(fact.span, inner.to_string()),
                )),
                None => diagnostic,
            }
        })
        .collect();
    push_suppressible(store, produced, out);
}

fn placeholder_removal(store: &Store, placeholder: Span) -> Option<Span> {
    let source = &store.get_file(placeholder.file_id)?.source;
    let after = source.get(placeholder.end() as usize..)?;
    let rest = after.trim_start().strip_prefix(',').unwrap_or(after);
    let next_token = rest.trim_start();
    let rest = if next_token.starts_with("//") {
        rest.trim_start_matches([' ', '\t'])
    } else {
        next_token
    };
    let end = (source.len() - rest.len()) as u32;
    Some(Span::new(
        placeholder.file_id,
        placeholder.byte_offset,
        end - placeholder.byte_offset,
    ))
}

fn collect_unprefixed_fstrings(
    store: &Store,
    facts: &FrozenFacts,
    out: &mut Vec<LisetteDiagnostic>,
) {
    let produced: Vec<LisetteDiagnostic> = facts
        .unprefixed_fstrings()
        .iter()
        .map(|fact| diagnostics::lint::unprefixed_fstring(&fact.span, &fact.first_hole_name))
        .collect();
    push_suppressible(store, produced, out);
}

fn erroring_function_spans(facts: &FrozenFacts, sink: &LocalSink) -> Vec<Span> {
    let error_points = sink.error_label_points();
    if error_points.is_empty() {
        return Vec::new();
    }
    facts
        .function_spans()
        .iter()
        .filter(|function_span| {
            error_points.iter().any(|(file_id, offset)| {
                *file_id == function_span.file_id
                    && function_span.byte_offset as usize <= *offset
                    && *offset < function_span.end() as usize
            })
        })
        .copied()
        .collect()
}

fn within_any(function_spans: &[Span], span: Span) -> bool {
    function_spans.iter().any(|function_span| {
        function_span.file_id == span.file_id
            && function_span.byte_offset <= span.byte_offset
            && span.end() <= function_span.end()
    })
}

fn collect_binding_lints(
    store: &Store,
    facts: &FrozenFacts,
    erroring_functions: &[Span],
    out: &mut Vec<LisetteDiagnostic>,
) {
    for binding in facts.bindings().values() {
        if matches!(binding.kind, BindingKind::Const) {
            continue;
        }
        let is_underscore_named = binding.name.starts_with('_');
        let written_but_not_read = binding.kind.is_mutable()
            && binding.mutation.is_some()
            && !binding.used
            && !is_underscore_named;

        if !binding.used {
            if !is_underscore_named
                && binding.kind.is_param()
                && !binding.origin.in_typedef_file()
                && binding.name != "self"
            {
                out.push(diagnostics::lint::unused_parameter(
                    &binding.span,
                    &binding.name,
                ));
            } else if !written_but_not_read
                && !is_underscore_named
                && !binding.kind.is_param()
                && (!binding.kind.is_pattern_position() || binding.origin.is_as_alias())
            {
                out.push(diagnostics::lint::unused_variable(
                    &binding.span,
                    &binding.name,
                    binding.origin.is_struct_field(),
                ));
            }
        }

        if binding.kind.is_mutable()
            && binding.mutation.is_none()
            && !within_any(erroring_functions, binding.span)
        {
            let mut diagnostic = diagnostics::lint::unused_mut(&binding.span);
            if let Some(deletion) = mut_keyword_deletion(store, binding.span) {
                diagnostic =
                    diagnostic.with_fix(Fix::new("Remove `mut`", Edit::deletion(deletion)));
            }
            out.push(diagnostic);
        }

        if written_but_not_read {
            out.push(diagnostics::lint::written_but_not_read(
                &binding.span,
                &binding.name,
            ));
        }
    }
}

fn collect_shadowed_captures(store: &Store, facts: &FrozenFacts, out: &mut Vec<LisetteDiagnostic>) {
    let produced: Vec<LisetteDiagnostic> = facts
        .bindings()
        .values()
        .filter_map(|binding| {
            let outer = binding.shadows?;
            Some(diagnostics::lint::shadowed_capture(
                &binding.span,
                &outer,
                &binding.name,
                binding.kind.is_param(),
                binding.origin.is_struct_field(),
            ))
        })
        .collect();
    push_suppressible(store, produced, out);
}

fn push_suppressible(
    store: &Store,
    produced: Vec<LisetteDiagnostic>,
    out: &mut Vec<LisetteDiagnostic>,
) {
    if produced.is_empty() {
        return;
    }
    let reported: FxHashSet<u32> = produced
        .iter()
        .filter_map(LisetteDiagnostic::file_id)
        .collect();
    let allows: super::suppression::AllowIndex = store
        .packages()
        .values()
        .flat_map(|package| package.source_files())
        .filter(|file| reported.contains(&file.id))
        .map(|file| super::suppression::collect_function_allows(&file.items))
        .collect();
    out.extend(super::suppression::filter_allowed(produced, &allows));
}

fn collect_dead_code(facts: &FrozenFacts, out: &mut Vec<LisetteDiagnostic>) {
    for dc in facts.dead_code() {
        out.push(diagnostics::lint::dead_code(&dc.span, dc.cause));
    }
}

fn collect_overused_references(facts: &FrozenFacts, out: &mut Vec<LisetteDiagnostic>) {
    for fact in facts.overused_references() {
        out.push(
            diagnostics::lint::unnecessary_reference(&fact.span, fact.name.as_deref()).with_fix(
                Fix::new(
                    "Remove the redundant `&`",
                    Edit::deletion(Span::new(fact.span.file_id, fact.span.byte_offset, 1)),
                ),
            ),
        );
    }
}

fn collect_always_failing_try_blocks(facts: &FrozenFacts, out: &mut Vec<LisetteDiagnostic>) {
    for span in facts.always_failing_try_blocks() {
        out.push(diagnostics::lint::ineffective_try_block(span));
    }
}

fn collect_expression_only_fstrings(
    store: &Store,
    facts: &FrozenFacts,
    out: &mut Vec<LisetteDiagnostic>,
) {
    for fact in facts.expression_only_fstrings() {
        let mut diagnostic = diagnostics::lint::expression_only_fstring(&fact.span);
        if let Some(inner) = fstring_inner(store, fact.span) {
            let replacement = if fact.needs_parens {
                format!("({inner})")
            } else {
                inner.to_string()
            };
            diagnostic = diagnostic.with_fix(Fix::replace_with(fact.span, replacement));
        }
        out.push(diagnostic);
    }
}
