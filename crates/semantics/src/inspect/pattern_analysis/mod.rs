mod escape;
mod maranget;
mod normalize;
mod normalized_pattern;
mod pattern_matrix;
mod witness;

use crate::inspect::is_trivial_expression;

use crate::types::inhabitance::{InhabitanceCache, is_inhabited};
use maranget::missing_patterns;
use normalize::{NormalizationContext, normalize_pattern};
use normalized_pattern::{Row, UnionTable};
use witness::format_witness;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::model::store::Store;
use diagnostics::{IssueKind, LocalSink};
use std::slice;
use syntax::ast::MatchArm;
use syntax::ast::{
    ConstructorPatternResolution, Expression, IfLetAlternative, Literal, OrChoice, Pattern,
    SelectArm, Span, expand_or_patterns, outermost_or_patterns,
};
use syntax::program::PatternPositions;
use syntax::types::{Type, unqualified_name};

use maranget::{is_useful, useful_rows};
use normalize::normalize_arm;

pub(super) struct PatternAnalysisContext<'a, 'sink> {
    store: &'a Store,
    cache: InhabitanceCache,
    pattern_error_spans: &'a FxHashSet<Span>,
    pattern_positions: &'a PatternPositions,
    sink: &'sink LocalSink,
    lint_sink: Option<&'sink LocalSink>,
}

impl<'a, 'sink> PatternAnalysisContext<'a, 'sink> {
    pub(super) fn new(
        store: &'a Store,
        pattern_error_spans: &'a FxHashSet<Span>,
        pattern_positions: &'a PatternPositions,
        sink: &'sink LocalSink,
        lint_sink: Option<&'sink LocalSink>,
    ) -> Self {
        Self {
            store,
            cache: InhabitanceCache::new(),
            pattern_error_spans,
            pattern_positions,
            sink,
            lint_sink,
        }
    }

    pub(super) fn sink(&self) -> &'sink LocalSink {
        self.sink
    }

    fn normalize_context(&self, scrutinee_ty: Type) -> NormalizationContext<'a> {
        NormalizationContext::new(self.store, self.pattern_positions, scrutinee_ty)
    }

    fn report_pattern_lint(&self, span: Span, kind: IssueKind) {
        if let Some(sink) = self.lint_sink {
            sink.push(diagnostics::lint::pattern_issue(&span, kind));
        }
    }
}

pub(super) fn check(expression: &Expression, ctx: &mut PatternAnalysisContext) {
    let sink = ctx.sink;
    match expression {
        Expression::Literal { literal, .. } => {
            if let Literal::Slice(expressions) = literal {
                for element in expressions {
                    check(element, ctx);
                }
            }
        }

        Expression::Function { params, body, .. } => {
            for param in params {
                if !check_refutability(&param.pattern, &param.ty, ctx) {
                    return;
                }
            }
            if let Some(body) = body.definition() {
                check(body, ctx);
            }
        }
        Expression::Lambda { params, body, .. } => {
            for param in params {
                if !check_refutability(&param.pattern, &param.ty, ctx) {
                    return;
                }
            }
            check(body, ctx);
        }

        Expression::Let { .. } => check_let(expression, ctx),

        Expression::IfLet {
            pattern,
            scrutinee,
            consequence,
            alternative,
            ..
        } => {
            check(scrutinee, ctx);
            if !is_rejected(scrutinee) && !has_rejected_pattern(pattern, ctx.pattern_error_spans) {
                check_if_let(pattern, &scrutinee.get_type(), alternative, ctx);
            }
            check(consequence, ctx);
            if let Some(alternative) = alternative.expression() {
                check(alternative, ctx);
            }
        }

        Expression::Match { .. } => check_match(expression, ctx),

        Expression::StructCall { spread, .. } => {
            if let Some(expression) = spread.as_expression() {
                check(expression, ctx);
            }
        }
        Expression::Assignment { .. } => {}

        Expression::Interface { .. } => {}

        Expression::WhileLet {
            pattern,
            scrutinee,
            body,
            ..
        } => {
            check(scrutinee, ctx);
            check(body, ctx);

            if !is_rejected(scrutinee)
                && !has_rejected_pattern(pattern, ctx.pattern_error_spans)
                && is_pattern_irrefutable(
                    pattern,
                    &scrutinee.get_type(),
                    ctx.store,
                    ctx.pattern_positions,
                )
            {
                sink.push(diagnostics::pattern::irrefutable_while_let(
                    pattern.get_span(),
                ));
            }
        }

        Expression::For {
            binding,
            iterable,
            body,
            ..
        } => {
            if !check_refutability(&binding.pattern, &binding.ty, ctx) {
                return;
            }
            check(iterable, ctx);
            check(body, ctx);
        }

        Expression::Select { .. } => check_select(expression, ctx),
        _ => {
            expression.for_each_child(|child| {
                check(child, ctx);
            });
        }
    }
}

fn check_let(expression: &Expression, ctx: &mut PatternAnalysisContext) {
    let Expression::Let {
        binding,
        value,
        mode,
        ..
    } = expression
    else {
        return;
    };
    check(value, ctx);

    if is_rejected(value) || has_rejected_pattern(&binding.pattern, ctx.pattern_error_spans) {
        if let Some(else_expression) = mode.else_block() {
            check(else_expression, ctx);
        }
    } else if let Some(else_expression) = mode.else_block() {
        check(else_expression, ctx);

        if is_pattern_irrefutable(
            &binding.pattern,
            &binding.ty,
            ctx.store,
            ctx.pattern_positions,
        ) {
            ctx.report_pattern_lint(binding.pattern.get_span(), IssueKind::RedundantLetElse);
        }
    } else if mode.is_assert() {
        if is_pattern_irrefutable(
            &binding.pattern,
            &binding.ty,
            ctx.store,
            ctx.pattern_positions,
        ) {
            ctx.report_pattern_lint(binding.pattern.get_span(), IssueKind::RedundantLetAssert);
        }
    } else {
        check_refutability(&binding.pattern, &binding.ty, ctx);
    }
}

fn check_match(expression: &Expression, ctx: &mut PatternAnalysisContext) {
    let Expression::Match {
        subject,
        arms,
        span,
        ..
    } = expression
    else {
        return;
    };
    let sink = ctx.sink;
    check(subject, ctx);

    if is_rejected(subject) {
        check_arm_bodies(arms, ctx);
        return;
    }

    if !is_inhabited(&subject.get_type(), ctx.store, &mut ctx.cache) {
        return;
    }

    let mut unions = FxHashMap::default();
    let normalization_ctx = ctx.normalize_context(subject.get_type());

    let pattern_error_spans = ctx.pattern_error_spans;
    if arms
        .iter()
        .any(|arm| has_rejected_pattern(&arm.pattern, pattern_error_spans))
    {
        check_redundancy_with_guards(
            arms,
            pattern_error_spans,
            &mut unions,
            &normalization_ctx,
            &mut ctx.cache,
            sink,
        );
        check_arm_bodies(arms, ctx);
        return;
    }

    let unguarded_rows: Vec<Row> = arms
        .iter()
        .filter(|arm| !arm.has_guard())
        .flat_map(|arm| normalize_arm(arm, &mut unions, &normalization_ctx, &mut ctx.cache))
        .collect();

    if let Err(witnesses) = missing_patterns(&unguarded_rows, &unions) {
        let mut cases: Vec<String> = witnesses.iter().map(format_witness).collect();
        cases.sort();
        cases.dedup();

        let subject_span = subject.get_span();
        let match_span = Span::new(
            span.file_id,
            span.byte_offset,
            (subject_span.byte_offset + subject_span.byte_length) - span.byte_offset,
        );

        sink.push(diagnostics::pattern::non_exhaustive(match_span, &cases));
        return;
    }

    if !check_redundancy_with_guards(
        arms,
        pattern_error_spans,
        &mut unions,
        &normalization_ctx,
        &mut ctx.cache,
        sink,
    ) {
        return;
    }

    check_arm_bodies(arms, ctx);
}

fn check_arm_bodies(arms: &[MatchArm], ctx: &mut PatternAnalysisContext) {
    for arm in arms {
        check(&arm.expression, ctx);
        if let Some(guard) = &arm.guard {
            check(guard, ctx);
        }
    }
}

fn check_select(expression: &Expression, ctx: &mut PatternAnalysisContext) {
    let Expression::Select { arms, .. } = expression else {
        return;
    };
    for arm in arms {
        match arm {
            SelectArm::Receive {
                binding,
                receive_expression,
                body,
            } => {
                check(receive_expression.as_ref(), ctx);
                check_select_payload(binding, receive_expression, ctx);
                check(body.as_ref(), ctx);
            }
            SelectArm::Send {
                send_expression,
                body,
            } => {
                check(send_expression.as_ref(), ctx);
                check(body.as_ref(), ctx);
            }
            SelectArm::MatchReceive {
                receive_expression,
                arms: match_arms,
            } => {
                check(receive_expression.as_ref(), ctx);
                for match_arm in match_arms {
                    check_select_payload(&match_arm.pattern, receive_expression, ctx);
                    check(&match_arm.expression, ctx);
                }
            }
            SelectArm::WildCard { body, .. } => {
                check(body.as_ref(), ctx);
            }
        }
    }
}

fn check_redundancy_with_guards(
    arms: &[MatchArm],
    pattern_error_spans: &FxHashSet<Span>,
    unions: &mut UnionTable,
    normalization_ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
    sink: &LocalSink,
) -> bool {
    let TestedMatch {
        matrix,
        guarded,
        row_arm_indices,
        arms: tested_arms,
    } = test_arms(arms, pattern_error_spans, unions, normalization_ctx, cache);
    let useful = useful_rows(&matrix, &guarded, unions);
    let mut found_redundant = false;

    for TestedArm {
        index,
        arm,
        first_matrix_index,
        mut rows,
    } in tested_arms
    {
        for row in &mut rows {
            if let Some(matrix_index) = row.matrix_index {
                row.is_useful = useful[matrix_index];
            }
        }
        let earlier_unguarded = || -> (Vec<Row>, Vec<usize>) {
            (0..first_matrix_index)
                .filter(|&matrix_index| !guarded[matrix_index])
                .map(|matrix_index| (matrix[matrix_index].clone(), row_arm_indices[matrix_index]))
                .unzip()
        };
        let tested_row = |row: &TestedRow| {
            row.matrix_index
                .map(|matrix_index| &matrix[matrix_index])
                .expect("a useless row is tested")
        };

        if rows.iter().all(|row| !row.is_useful) {
            let (earlier_rows, earlier_indices) = earlier_unguarded();
            let help = covered_by_earlier_arm_help(
                &earlier_rows,
                &earlier_indices,
                tested_row(&rows[0]),
                unions,
            );
            sink.push(diagnostics::pattern::redundant_arm(
                arm.pattern.get_span(),
                format!("arm #{} is unreachable", index + 1),
                help,
            ));
            found_redundant = true;
        } else {
            for alternative_span in outermost_redundant_alternatives(&rows) {
                let first_row = rows
                    .iter()
                    .find(|row| {
                        row.choices
                            .iter()
                            .any(|choice| choice.alternative_span == alternative_span)
                    })
                    .map(tested_row)
                    .expect("a useless row is tested");
                let (earlier_rows, earlier_indices) = earlier_unguarded();
                let help = if is_useful(&earlier_rows, first_row, unions) {
                    "This alternative is unreachable because it is already covered by an earlier alternative in the same arm"
                        .to_string()
                } else {
                    covered_by_earlier_arm_help(&earlier_rows, &earlier_indices, first_row, unions)
                };
                sink.push(diagnostics::pattern::redundant_arm(
                    alternative_span,
                    "this alternative is unreachable".to_string(),
                    help,
                ));
                found_redundant = true;
            }
        }
    }

    !found_redundant
}

fn test_arms<'a>(
    arms: &'a [MatchArm],
    pattern_error_spans: &FxHashSet<Span>,
    unions: &mut UnionTable,
    normalization_ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> TestedMatch<'a> {
    let mut tested = TestedMatch {
        matrix: vec![],
        guarded: vec![],
        row_arm_indices: vec![],
        arms: vec![],
    };

    for (index, arm) in arms.iter().enumerate() {
        if pattern_error_spans.contains(&arm.pattern.get_span()) {
            continue;
        }

        let first_matrix_index = tested.matrix.len();
        let mut rows: Vec<TestedRow> = vec![];

        for expansion in expand_or_patterns(&arm.pattern, &|_| true) {
            let rejected = has_rejected_pattern(&expansion.pattern, pattern_error_spans)
                || expansion
                    .choices
                    .iter()
                    .any(|choice| pattern_error_spans.contains(&choice.or_span));
            if rejected {
                rows.push(TestedRow {
                    choices: expansion.choices,
                    matrix_index: None,
                    is_useful: true,
                });
                continue;
            }

            rows.push(TestedRow {
                choices: expansion.choices,
                matrix_index: Some(tested.matrix.len()),
                is_useful: false,
            });
            tested.matrix.push(vec![normalize_pattern(
                &expansion.pattern,
                unions,
                normalization_ctx,
                cache,
            )]);
            tested.guarded.push(arm.has_guard());
            tested.row_arm_indices.push(index);
        }

        tested.arms.push(TestedArm {
            index,
            arm,
            first_matrix_index,
            rows,
        });
    }

    tested
}

struct TestedMatch<'a> {
    matrix: Vec<Row>,
    guarded: Vec<bool>,
    row_arm_indices: Vec<usize>,
    arms: Vec<TestedArm<'a>>,
}

struct TestedArm<'a> {
    index: usize,
    arm: &'a MatchArm,
    first_matrix_index: usize,
    rows: Vec<TestedRow>,
}

struct TestedRow {
    choices: Vec<OrChoice>,
    matrix_index: Option<usize>,
    is_useful: bool,
}

fn outermost_redundant_alternatives(rows: &[TestedRow]) -> Vec<Span> {
    let mut alternatives: Vec<(Span, bool)> = vec![];
    for row in rows {
        for choice in &row.choices {
            match alternatives
                .iter_mut()
                .find(|(span, _)| *span == choice.alternative_span)
            {
                Some((_, useful)) => *useful |= row.is_useful,
                None => alternatives.push((choice.alternative_span, row.is_useful)),
            }
        }
    }

    let redundant: Vec<Span> = alternatives
        .into_iter()
        .filter(|(_, useful)| !useful)
        .map(|(span, _)| span)
        .collect();

    redundant
        .iter()
        .copied()
        .filter(|inner| {
            !redundant
                .iter()
                .any(|outer| outer != inner && outer.contains(inner))
        })
        .collect()
}

fn covered_by_earlier_arm_help(
    earlier_rows: &[Row],
    earlier_indices: &[usize],
    row: &Row,
    unions: &UnionTable,
) -> String {
    let covering = earlier_rows
        .iter()
        .zip(earlier_indices)
        .find(|(earlier, _)| !is_useful(slice::from_ref(*earlier), row, unions));

    if let Some((covering_row, covering_index)) = covering {
        let covering_pattern = covering_row
            .first()
            .map(witness::format_written_pattern)
            .unwrap_or_default();
        format!(
            "This pattern is unreachable because it is already covered by arm #{}: `{}`",
            covering_index + 1,
            covering_pattern
        )
    } else {
        "This pattern is covered by earlier match arms and will never be reached".to_string()
    }
}

fn is_rejected(value: &Expression) -> bool {
    value.get_type().is_error()
}

fn has_rejected_pattern(pattern: &Pattern, pattern_error_spans: &FxHashSet<Span>) -> bool {
    if pattern_error_spans.contains(&pattern.get_span()) {
        return true;
    }
    match pattern {
        Pattern::EnumVariant {
            fields: patterns, ..
        }
        | Pattern::Tuple {
            elements: patterns, ..
        }
        | Pattern::Or { patterns, .. }
        | Pattern::Slice {
            prefix: patterns, ..
        } => patterns
            .iter()
            .any(|pattern| has_rejected_pattern(pattern, pattern_error_spans)),
        Pattern::Struct { fields, .. } => fields
            .iter()
            .any(|field| has_rejected_pattern(&field.value, pattern_error_spans)),
        Pattern::AsBinding { pattern, .. } => has_rejected_pattern(pattern, pattern_error_spans),
        _ => false,
    }
}

fn check_if_let(
    pattern: &Pattern,
    scrutinee_ty: &Type,
    alternative: &IfLetAlternative,
    ctx: &mut PatternAnalysisContext,
) {
    if is_pattern_irrefutable(pattern, scrutinee_ty, ctx.store, ctx.pattern_positions) {
        ctx.report_pattern_lint(pattern.get_span(), IssueKind::RedundantIfLet);

        if let (Some(alternative_expression), Some(else_span)) =
            (alternative.expression(), alternative.else_span())
            && !is_trivial_expression(alternative_expression)
        {
            ctx.report_pattern_lint(else_span, IssueKind::UnreachableIfLetElse);
        }
    } else if let (Some(alternative_expression), Some(else_span)) =
        (alternative.expression(), alternative.else_span())
        && is_trivial_expression(alternative_expression)
        && !alternative_expression.is_conditional()
    {
        ctx.report_pattern_lint(else_span, IssueKind::RedundantIfLetElse);
    }
}

fn check_refutability(
    pattern: &Pattern,
    scrutinee_ty: &Type,
    ctx: &mut PatternAnalysisContext,
) -> bool {
    let mut innermost = pattern;
    while let Pattern::AsBinding { pattern, .. } = innermost {
        innermost = pattern;
    }
    if matches!(innermost, Pattern::Literal { .. }) || !outermost_or_patterns(pattern).is_empty() {
        return true;
    }

    let mut unions = FxHashMap::default();
    let normalization_ctx = ctx.normalize_context(scrutinee_ty.clone());
    let row = vec![normalize_pattern(
        pattern,
        &mut unions,
        &normalization_ctx,
        &mut ctx.cache,
    )];

    if let Err(witnesses) = missing_patterns(&[row], &unions) {
        let witness = witnesses.first().expect("witnesses not empty");
        let witness_string = format_witness(witness);
        let interface = scrutinee_ty.to_string();
        let type_pattern = type_pattern_on_interface(pattern, &witness_string);

        let refutable = match &type_pattern {
            Some((type_name, type_pattern)) => {
                diagnostics::pattern::RefutablePattern::InterfaceType {
                    interface: &interface,
                    type_name,
                    pattern: type_pattern,
                }
            }
            None => refutable_pattern(pattern, &witness_string),
        };

        ctx.sink.push(diagnostics::pattern::refutable_pattern(
            pattern.get_span(),
            refutable,
        ));
        return false;
    }

    true
}

fn type_pattern_on_interface(pattern: &Pattern, witness: &str) -> Option<(String, String)> {
    if witness != "_" {
        return None;
    }
    let (pattern, as_name) = match pattern {
        Pattern::AsBinding { pattern, name, .. } => (pattern.as_ref(), Some(name)),
        pattern => (pattern, None),
    };
    let (type_name, type_pattern) = match pattern {
        Pattern::Struct {
            identifier,
            fields,
            rest,
            ..
        } => {
            let mut parts: Vec<String> = fields
                .iter()
                .map(|field| match &field.value {
                    _ if field.is_shorthand() => field.name.to_string(),
                    Pattern::Identifier { identifier, .. } => {
                        format!("{}: {}", field.name, identifier)
                    }
                    _ => format!("{}: _", field.name),
                })
                .collect();
            if *rest {
                parts.push("..".to_string());
            }
            let body = if parts.is_empty() {
                "{}".to_string()
            } else {
                format!("{{ {} }}", parts.join(", "))
            };
            (identifier.to_string(), format!("{} {}", identifier, body))
        }
        Pattern::EnumVariant {
            identifier,
            fields,
            rest,
            ..
        } => {
            let mut parts: Vec<String> = fields
                .iter()
                .map(|field| match field {
                    Pattern::Identifier { identifier, .. } => identifier.to_string(),
                    _ => "_".to_string(),
                })
                .collect();
            if *rest {
                parts.push("..".to_string());
            }
            (
                identifier.to_string(),
                format!("{}({})", identifier, parts.join(", ")),
            )
        }
        _ => return None,
    };
    let type_pattern = match as_name {
        Some(as_name) => format!("{} as {}", type_pattern, as_name),
        None => type_pattern,
    };
    Some((type_name, type_pattern))
}

fn refutable_pattern<'a>(
    pattern: &Pattern,
    witness: &'a str,
) -> diagnostics::pattern::RefutablePattern<'a> {
    let pattern = match pattern {
        Pattern::AsBinding { pattern, .. } => pattern,
        pattern => pattern,
    };

    match pattern {
        Pattern::Slice { prefix, rest, .. } if rest.is_present() => {
            diagnostics::pattern::RefutablePattern::SlicePrefix(prefix.len())
        }
        Pattern::Slice { prefix, .. } => {
            diagnostics::pattern::RefutablePattern::ExactSlice(prefix.len())
        }
        Pattern::EnumVariant {
            resolution:
                ConstructorPatternResolution::EnumVariant {
                    enum_name,
                    variant_name,
                },
            ..
        } if unqualified_name(enum_name) == "Option" && variant_name == "Some" => {
            diagnostics::pattern::RefutablePattern::Some
        }
        Pattern::EnumVariant {
            resolution:
                ConstructorPatternResolution::EnumVariant {
                    enum_name,
                    variant_name,
                },
            ..
        } if unqualified_name(enum_name) == "Result" && variant_name == "Ok" => {
            diagnostics::pattern::RefutablePattern::Ok
        }
        _ => diagnostics::pattern::RefutablePattern::Other(witness),
    }
}

fn check_select_payload(
    pattern: &Pattern,
    receive_expression: &Expression,
    ctx: &PatternAnalysisContext,
) {
    let Pattern::EnumVariant {
        identifier, fields, ..
    } = pattern
    else {
        return;
    };
    let [payload] = fields.as_slice() else {
        return;
    };
    let received = receive_expression.get_type();
    if unqualified_name(identifier) != "Some"
        || !received.is_option()
        || has_rejected_pattern(pattern, ctx.pattern_error_spans)
    {
        return;
    }
    if !is_pattern_irrefutable(
        payload,
        &received.ok_type(),
        ctx.store,
        ctx.pattern_positions,
    ) {
        ctx.sink
            .push(diagnostics::infer::select_receive_refutable_pattern(
                payload.get_span(),
            ));
    }
}

fn is_pattern_irrefutable(
    pattern: &Pattern,
    scrutinee_ty: &Type,
    store: &Store,
    positions: &PatternPositions,
) -> bool {
    let mut cache = InhabitanceCache::new();
    let normalization_ctx = NormalizationContext::new(store, positions, scrutinee_ty.clone());

    let mut unions = FxHashMap::default();

    let rows: Vec<Row> = expand_or_patterns(pattern, &|_| true)
        .iter()
        .map(|expansion| {
            vec![normalize_pattern(
                &expansion.pattern,
                &mut unions,
                &normalization_ctx,
                &mut cache,
            )]
        })
        .collect();

    missing_patterns(&rows, &unions).is_ok()
}
