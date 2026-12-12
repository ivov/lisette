use crate::infer::core::aliasing::render_place;
use crate::model::facts::obligations::{
    CalleeObligation, EqualityObligation, EqualityUse, ValueSourceKind, ValueUseMode,
    ValueUseObligation, ValueUseObligations,
};
use crate::settle::value_uses::adaptation::{Mismatch, go_function_type_name};
use crate::settle::value_uses::uninferred::{
    Uninferred, UninferredKind, has_unhinted_variable_or_uninferred,
};
use diagnostics::infer;
use rustc_hash::{FxHashMap, FxHashSet};
use std::iter;
use syntax::program::EqualityRecipe;

use syntax::ast::{Expression, ExpressionId, Span};
use syntax::package_id::is_go_import;
use syntax::program::{Adaptation, CheckedBodiesBuilder, CheckedValueUse, ValueUseKey};
use syntax::program::{Definition, DefinitionBody};
use syntax::resolution::{ReceiverCoercion, prelude_constructor, resolved_definition_name};
use syntax::types::{CompoundKind, Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::infer::rules::never;
use crate::model::store::Store;
use crate::settle::unresolved::variables_reported_as_uninferred;
use crate::types::comparability::select_equality;
use diagnostics::LisetteDiagnostic;

mod adaptation;
mod graph;
mod uninferred;

pub(crate) fn check_value_uses(ctx: &mut InferCtx<'_>, items: &[Expression], file_id: u32) {
    let ValueUseObligations {
        uses: obligations,
        use_indices,
        suppliers,
        failure_targets,
        equalities,
        callees,
        receiver_coercions,
        selected_witnesses: _,
        implicit_units,
        struct_literals,
        field_selections,
        rejected_values,
    } = ctx.facts.take_value_uses();

    let mut checker = ValueUseChecker {
        store: ctx.store,
        settled: settled_uses(obligations.len(), &use_indices, receiver_coercions),
        obligations,
        use_indices,
        destinations: suppliers
            .iter()
            .flat_map(|(owner, values)| {
                values
                    .iter()
                    .map(move |value| (*value, ValueUseKey::value_id(*owner)))
            })
            .collect(),
        suppliers,
        callees,
        bodies: CheckedBodiesBuilder::default(),
        findings: Findings {
            store: ctx.store,
            failures: Vec::new(),
            mismatches: Vec::new(),
            uninferred: Vec::new(),
            error_depth: 0,
        },
        valueless_type_arguments: Vec::new(),
        lambdas_in_go_function_slots: Vec::new(),
        keeps_uses: ctx.state.keeps_all_checked_bodies
            || ctx.facts.files_with_unspellable_types().contains(&file_id),
    };

    for item in items {
        checker.check_expression(item);
    }
    for (key, source, target) in failure_targets {
        if source.clone().demoted() == target.clone().demoted() {
            checker.bodies.insert_forwarded_failure_id(key.expression());
        }
    }
    let ValueUseChecker {
        mut bodies,
        findings:
            Findings {
                mut failures,
                mut mismatches,
                mut uninferred,
                ..
            },
        valueless_type_arguments,
        lambdas_in_go_function_slots,
        keeps_uses,
        ..
    } = checker;

    for (if_let, unit) in implicit_units {
        bodies.insert_implicit_unit(if_let, unit);
    }
    for (literal, record) in struct_literals {
        bodies.insert_struct_literal(literal, record);
    }
    for (key, selection) in field_selections {
        bodies.insert_field_selection(key, selection);
    }
    record_selected_equalities(ctx, equalities, &mut bodies);
    for (key, callee) in bodies.records().callees() {
        ctx.facts
            .add_selected_operation(key.expression(), callee.operation.clone());
    }
    let mut rejected = ctx.sink.error_label_spans(file_id);
    rejected.extend(rejected_values);
    let is_rejected = |span: &Span| rejected.iter().any(|error| overlaps(error, span));
    failures.retain(|(span, _)| !is_rejected(span));
    mismatches.retain(|mismatch| !is_rejected(&mismatch.span));
    uninferred.retain(|value| !is_rejected(&value.span));
    if !valueless_type_arguments.is_empty() {
        for diagnostic in valueless_type_arguments {
            ctx.sink.push(diagnostic);
        }
        return;
    }
    if rejected.is_empty() && failures.is_empty() && mismatches.is_empty() && uninferred.is_empty()
    {
        ctx.facts
            .add_lambdas_in_go_function_slots(lambdas_in_go_function_slots);
        if keeps_uses {
            ctx.facts.merge_checked_bodies(bodies);
        }
    }
    report_uninferred_values(ctx, uninferred);
    report_value_use_failures(ctx, items, mismatches, failures);
}

fn settled_uses(
    count: usize,
    use_indices: &FxHashMap<ValueUseKey, usize>,
    receiver_coercions: Vec<(ValueUseKey, ReceiverCoercion)>,
) -> Vec<SettledUse> {
    let mut settled: Vec<SettledUse> = iter::repeat_with(SettledUse::default).take(count).collect();
    for (key, coercion) in receiver_coercions {
        if let Some(index) = use_indices.get(&key) {
            settled[*index].receiver_coercion = Some(coercion);
        }
    }
    settled
}

fn record_selected_equalities(
    ctx: &mut InferCtx<'_>,
    obligations: Vec<EqualityObligation>,
    bodies: &mut CheckedBodiesBuilder,
) {
    for obligation in obligations {
        let ty = match obligation.kind {
            EqualityUse::Collection(kind) => {
                let ty = obligation.ty.strip_refs().clone();
                if !matches!(ty.kind(), TypeKind::Compound { kind: actual, .. } if *actual == kind)
                {
                    continue;
                }
                ty
            }
            EqualityUse::Assertion => obligation.ty,
        };
        let recipe = select_equality(ctx.store, &ty, ctx.cursor.package_id(), &[]);
        if matches!(obligation.kind, EqualityUse::Assertion) && recipe == EqualityRecipe::Operator {
            continue;
        }
        ctx.facts
            .add_selected_equality(obligation.expression, recipe.clone());
        bodies.insert_equality(obligation.expression, recipe);
    }
}

fn overlaps(left: &Span, right: &Span) -> bool {
    left.byte_offset < right.byte_offset + right.byte_length.max(1)
        && right.byte_offset < left.byte_offset + left.byte_length.max(1)
}

fn report_uninferred_values(ctx: &InferCtx<'_>, uninferred: Vec<Uninferred>) {
    let mut reported_variables = if uninferred.is_empty() {
        FxHashSet::default()
    } else {
        variables_reported_as_uninferred(ctx)
    };
    for value in uninferred {
        let is_new = value.variables.iter().fold(false, |is_new, variable| {
            reported_variables.insert(*variable) | is_new
        });
        if !is_new {
            continue;
        }
        ctx.sink.push(match value.kind {
            UninferredKind::Closure => infer::closure_not_inferred(value.span),
            UninferredKind::Value => infer::type_must_be_known(value.span),
        });
    }
}

fn report_value_use_failures(
    ctx: &InferCtx<'_>,
    items: &[Expression],
    mismatches: Vec<Mismatch>,
    failures: Vec<(Span, &'static str)>,
) {
    for mismatch in mismatches {
        let expected = mismatch.slot.to_string();
        let found = mismatch.source.to_string();
        if let Some(copied_into) = &mismatch.copied_into {
            let receiver = items
                .iter()
                .find_map(|item| copy_site(ctx.store, item, mismatch.span))
                .flatten();
            ctx.sink.push(infer::writable_container_copy(
                (function_side(ctx.store, &mismatch.source), &found),
                (function_side(ctx.store, &mismatch.slot), &expected),
                copied_into,
                receiver.as_deref(),
                mismatch.span,
            ));
            continue;
        }
        ctx.sink
            .push(match (mismatch.source.kind(), mismatch.slot.kind()) {
                (TypeKind::Function(source), TypeKind::Function(slot))
                    if source.return_type.is_never() && !slot.return_type.is_never() =>
                {
                    infer::never_function_value(&expected, &found, mismatch.span)
                }
                _ => infer::no_go_conversion(&expected, &found, mismatch.span),
            });
    }
    for (span, reason) in failures {
        ctx.sink.push(infer::unchecked_value_use(reason, span));
    }
}

fn function_side(store: &Store, ty: &Type) -> &'static str {
    if go_function_type_name(store, ty).is_some() {
        "Go"
    } else {
        "Lisette"
    }
}

fn copy_site(store: &Store, expression: &Expression, span: Span) -> Option<Option<String>> {
    if let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression
        && args.iter().any(|argument| argument.get_span() == span)
    {
        return Some(callee_name(store, callee.unwrap_parens()));
    }
    if expression.get_span() == span {
        return Some(None);
    }
    let mut found = None;
    expression.for_each_child(|child| {
        if found.is_none() {
            found = copy_site(store, child, span);
        }
    });
    found
}

fn callee_name(store: &Store, callee: &Expression) -> Option<String> {
    if !matches!(
        callee,
        Expression::Identifier { .. } | Expression::DotAccess { .. }
    ) || constructs_value(store, callee)
    {
        return None;
    }
    Some(render_place(callee))
}

fn constructs_value(store: &Store, callee: &Expression) -> bool {
    let Some(name) = resolved_definition_name(callee) else {
        return false;
    };
    if let Some(Definition {
        body: DefinitionBody::Struct { .. },
        ..
    }) = store.get_definition(name)
    {
        return true;
    }
    prelude_constructor(callee).is_some_and(|(owner, member)| {
        matches!(
            store.get_definition(owner),
            Some(Definition { body: DefinitionBody::Enum { variants, .. }, .. })
                if variants.contains_name(member)
        )
    })
}

#[derive(Default)]
struct SettledUse {
    receiver_coercion: Option<ReceiverCoercion>,
    slot: Option<Option<Type>>,
    adaptation: Option<Adaptation>,
}

struct ValueUseChecker<'s> {
    store: &'s Store,
    obligations: Vec<ValueUseObligation>,
    settled: Vec<SettledUse>,
    use_indices: FxHashMap<ValueUseKey, usize>,
    callees: FxHashMap<ValueUseKey, CalleeObligation>,
    bodies: CheckedBodiesBuilder,
    findings: Findings<'s>,
    valueless_type_arguments: Vec<LisetteDiagnostic>,
    suppliers: FxHashMap<ExpressionId, Vec<ValueUseKey>>,
    destinations: FxHashMap<ValueUseKey, ValueUseKey>,
    lambdas_in_go_function_slots: Vec<ExpressionId>,
    keeps_uses: bool,
}

struct Findings<'s> {
    store: &'s Store,
    failures: Vec<(Span, &'static str)>,
    mismatches: Vec<Mismatch>,
    uninferred: Vec<Uninferred>,
    error_depth: usize,
}

impl Findings<'_> {
    fn fail(&mut self, span: Span, reason: &'static str) {
        if self.error_depth == 0 {
            self.failures.push((span, reason));
        }
    }
}

impl<'s> ValueUseChecker<'s> {
    fn check_expression(&mut self, expression: &Expression) {
        let is_error = expression.type_ref().is_some_and(Type::is_error);
        if !is_error {
            self.check_recorded_use(expression);
        }
        self.findings.error_depth += usize::from(is_error);
        self.check_callee(ValueUseKey::value(expression));
        if !matches!(expression, Expression::Interface { .. }) {
            expression.for_each_child(|child| self.check_expression(child));
        }
        for key in [
            ValueUseKey::cast_operand(expression.id()),
            ValueUseKey::propagated_error(expression),
        ] {
            if let Some(index) = self.use_indices.get(&key).copied() {
                let obligation = &self.obligations[index];
                let slot = obligation.slot.clone();
                let span = obligation.span;
                let adaptation = self.adaptation(index);
                self.bodies.insert_use(
                    key,
                    CheckedValueUse {
                        slot,
                        adaptation,
                        span,
                    },
                );
            }
        }
        self.findings.error_depth -= usize::from(is_error);
    }

    fn check_recorded_use(&mut self, expression: &Expression) {
        let Some(expression_ty) = expression.value_type() else {
            return;
        };
        let key = ValueUseKey::value(expression);
        let Some(index) = self.use_indices.get(&key).copied() else {
            self.findings
                .fail(expression.get_span(), "this value has no checked slot");
            return;
        };
        let ValueUseObligation {
            span,
            mode,
            source_kind,
            ..
        } = self.obligations[index];
        let receiver_coercion = self.settled[index].receiver_coercion;
        if source_kind == ValueSourceKind::Closure
            && has_unhinted_variable_or_uninferred(&expression_ty)
        {
            self.findings.collect_uninferred(
                span,
                &expression_ty,
                UninferredKind::Closure,
                "this closure has an unresolved type",
            );
        }
        let adaptation = self.adaptation(index);
        if mode == ValueUseMode::Unadapted && receiver_coercion.is_none() && adaptation.converts() {
            self.findings.fail(
                span,
                "this position takes its value as it is, but the value converts",
            );
        }
        let receiver_slot =
            receiver_coercion.map(|change| self.receiver_slot(&expression_ty, change, span));
        let slot = receiver_slot
            .as_ref()
            .or(self.settled[index].slot.as_ref().and_then(Option::as_ref))
            .unwrap_or(&expression_ty);
        if matches!(expression, Expression::Lambda { .. })
            && matches!(slot.kind(), TypeKind::Nominal { id, .. } if is_go_import(id))
            && self.store.resolve_to_function_type(slot).is_some()
        {
            self.lambdas_in_go_function_slots.push(key.expression());
        }
        if self.keeps_uses {
            self.bodies.insert_use(
                key,
                CheckedValueUse {
                    slot: slot.clone(),
                    adaptation,
                    span: expression.get_span(),
                },
            );
        }
    }

    fn check_callee(&mut self, key: ValueUseKey) {
        let Some(obligation) = self.callees.remove(&key) else {
            return;
        };
        let checked = obligation.selected;
        if obligation.is_call {
            let declared = checked
                .name
                .as_ref()
                .and_then(|name| self.store.callee_type(name));
            if let Some(diagnostic) = never::type_argument_without_values(
                self.store,
                obligation.go_call_label.as_deref(),
                &checked,
                declared,
            ) {
                self.valueless_type_arguments.push(diagnostic);
            }
            if let Some(declared) = declared
                && declared
                    .vars
                    .iter()
                    .any(|name| checked.type_arguments.get(name).is_none())
            {
                self.findings
                    .fail(checked.span, "this call has no checked type arguments");
            }
        } else if self
            .use_indices
            .get(&key)
            .map(|index| &self.obligations[*index].source)
            .and_then(|ty| self.store.resolve_to_function_type(ty))
            .is_none()
        {
            return;
        }
        self.bodies.insert_callee(key, checked);
    }

    fn receiver_slot(&mut self, source: &Type, change: ReceiverCoercion, span: Span) -> Type {
        match change {
            ReceiverCoercion::AutoAddress => TypeKind::Compound {
                kind: CompoundKind::Ref,
                args: vec![source.clone()].into(),
                writable: false,
            }
            .into(),
            ReceiverCoercion::AutoDeref => source.clone().inner().unwrap_or_else(|| {
                self.findings
                    .fail(span, "this receiver reads through no reference");
                source.clone()
            }),
        }
    }
}
