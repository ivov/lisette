use diagnostics::infer;
use syntax::ast::{Expression, Literal, StructCallResolution};
use syntax::package_id::is_go_import;
use syntax::program::{CallOperation, SlotOrigin, go_boundary_copies_storage};
use syntax::resolution::{CalleeName, prelude_variant, resolved_callee};
use syntax::types::{CompoundKind, Type};

use crate::infer::core::access::GoSlotKind;
use crate::infer::core::aliasing::render_place;
use crate::infer::core::context::InferCtx;
use crate::infer::rules::converted_go_field;
use crate::task::EnvResolve;

pub(crate) fn check_go_container_copies(ctx: &InferCtx<'_>, items: &[Expression]) {
    for item in items {
        walk(ctx, item);
    }
}

fn walk(ctx: &InferCtx<'_>, expression: &Expression) {
    match expression {
        Expression::Assignment {
            target,
            value,
            compound_operator: None,
            ..
        } => check_assignment(ctx, target, value),
        Expression::StructCall {
            field_assignments,
            resolution: StructCallResolution::Struct { name, .. },
            ..
        } if is_go_import(name) => {
            for field in field_assignments {
                if let Some(declared) = converted_go_field(ctx.store, name, &field.name) {
                    check_value(ctx, GoSlotKind::Field, &field.name, declared, &field.value);
                }
            }
        }
        _ => {}
    }
    expression.for_each_child(|child| walk(ctx, child));
}

fn check_assignment(ctx: &InferCtx<'_>, target: &Expression, value: &Expression) {
    let target = target.unwrap_parens();
    if !matches!(
        target,
        Expression::DotAccess { .. } | Expression::IndexedAccess { .. }
    ) {
        return;
    }
    let Some(slot) = ctx
        .resolved_access(target)
        .and_then(|access| access.converted_slot.clone())
    else {
        return;
    };
    let slot_ty = target.get_type().resolve_in(&ctx.env);
    check_value(ctx, slot.kind, &render_place(target), &slot_ty, value);
}

fn check_value(
    ctx: &InferCtx<'_>,
    kind: GoSlotKind,
    slot: &str,
    slot_ty: &Type,
    value: &Expression,
) {
    if slot_ty.is_error() {
        return;
    }
    let check = NewStorage { ctx };
    let Some((shared, shared_slot_ty)) = check.shared_part(value, slot_ty) else {
        return;
    };
    let name = matches!(
        shared.unwrap_parens(),
        Expression::Identifier { .. }
            | Expression::DotAccess { .. }
            | Expression::IndexedAccess { .. }
    )
    .then(|| render_place(shared));
    ctx.sink.push(infer::go_container_copy(
        kind.noun(),
        slot,
        name.as_deref(),
        check.clone_copies_every_layer(&shared_slot_ty),
        shared.get_span(),
    ));
}

fn copies_storage(ctx: &InferCtx<'_>, ty: &Type, origin: SlotOrigin) -> bool {
    go_boundary_copies_storage(ty, origin, |id| ctx.store.get_definition(id))
}

struct NewStorage<'a, 'b> {
    ctx: &'a InferCtx<'b>,
}

impl NewStorage<'_, '_> {
    fn shared_part<'e>(
        &self,
        value: &'e Expression,
        slot_ty: &Type,
    ) -> Option<(&'e Expression, Type)> {
        let value_ty = value.get_type().resolve_in(&self.ctx.env);
        if value_ty.is_never()
            || value_ty.is_error()
            || !copies_storage(self.ctx, slot_ty, SlotOrigin::GoField)
        {
            return None;
        }
        if prelude_variant(value.unwrap_parens()) == Some("None") {
            return None;
        }
        match value.unwrap_parens() {
            Expression::Literal {
                literal: Literal::Slice(elements),
                ..
            } => {
                let element_ty = element_type(slot_ty);
                elements
                    .iter()
                    .find_map(|element| self.shared_part(element, &element_ty))
            }
            Expression::Block { items, .. } => items
                .last()
                .and_then(|tail| self.shared_part(tail, slot_ty)),
            Expression::If {
                consequence,
                alternative,
                ..
            } => self.shared_part(consequence, slot_ty).or_else(|| {
                alternative
                    .as_deref()
                    .and_then(|alternative| self.shared_part(alternative, slot_ty))
            }),
            Expression::IfLet {
                consequence,
                alternative,
                ..
            } => self.shared_part(consequence, slot_ty).or_else(|| {
                alternative
                    .expression()
                    .and_then(|alternative| self.shared_part(alternative, slot_ty))
            }),
            Expression::Match { arms, .. } => arms
                .iter()
                .find_map(|arm| self.shared_part(&arm.expression, slot_ty)),
            Expression::DotAccess { .. } | Expression::IndexedAccess { .. }
                if self.reads_converted_go_place(value) =>
            {
                None
            }
            call @ Expression::Call {
                expression, args, ..
            } => {
                if prelude_variant(expression) == Some("Some") {
                    return args
                        .first()
                        .and_then(|payload| self.shared_part(payload, slot_ty));
                }
                if self.is_new_storage_call(call, expression, slot_ty) {
                    None
                } else {
                    Some((value, slot_ty.clone()))
                }
            }
            _ => Some((value, slot_ty.clone())),
        }
    }

    fn reads_converted_go_place(&self, value: &Expression) -> bool {
        self.ctx
            .resolved_access(value)
            .is_some_and(|access| access.converted_slot.is_some())
    }

    fn is_new_storage_call(&self, call: &Expression, callee: &Expression, slot_ty: &Type) -> bool {
        match self.ctx.facts.call_operation(call) {
            Some(CallOperation::NativeConstructor { kind, method }) => {
                kind.is_container()
                    && match method.as_str() {
                        "new" | "make" => true,
                        "from" => !self.has_nested_storage(slot_ty),
                        _ => false,
                    }
            }
            Some(CallOperation::Native { kind, method }) if kind.is_container() => {
                match method.as_str() {
                    "clone" => self.clone_copies_every_layer(slot_ty),
                    "filter" | "map" => !self.has_nested_storage(slot_ty),
                    _ => false,
                }
            }
            _ => self.returns_converted_go_container(callee),
        }
    }

    fn returns_converted_go_container(&self, callee: &Expression) -> bool {
        let Some(name) = resolved_callee(callee.unwrap_parens()).filter(CalleeName::is_go) else {
            return false;
        };
        self.ctx
            .store
            .callee_type(&name)
            .and_then(|scheme| scheme.body.get_function_ret())
            .is_some_and(|declared| copies_storage(self.ctx, declared, SlotOrigin::GoReturn))
    }

    fn has_nested_storage(&self, slot_ty: &Type) -> bool {
        container_arguments(slot_ty)
            .iter()
            .any(|argument| copies_storage(self.ctx, argument, SlotOrigin::GoField))
    }

    fn clone_copies_every_layer(&self, slot_ty: &Type) -> bool {
        container_arguments(slot_ty).iter().all(|argument| {
            let argument = argument.without_spelling();
            match argument.as_compound() {
                Some((
                    CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map,
                    _,
                )) => self.clone_copies_every_layer(&argument),
                _ => !copies_storage(self.ctx, &argument, SlotOrigin::GoField),
            }
        })
    }
}

fn container_arguments(ty: &Type) -> Vec<Type> {
    let mut ty = ty.without_spelling();
    while ty.is_option() {
        ty = ty.ok_type().without_spelling();
    }
    if let Some((_, element)) = ty.array_parts() {
        return vec![element.clone()];
    }
    ty.as_compound()
        .map(|(_, arguments)| arguments.to_vec())
        .unwrap_or_default()
}

fn element_type(slot_ty: &Type) -> Type {
    container_arguments(slot_ty)
        .pop()
        .unwrap_or_else(|| slot_ty.clone())
}
