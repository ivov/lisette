use crate::types::promotion::{has_direct_embed, resolve_selector};
use rustc_hash::FxHashSet;

use crate::types::promotion::{MemberKind, SelectorResolution};
use syntax::ast::{Expression, StructFieldAssignment, StructSpread};
use syntax::program::{DefinitionBody, DotAccessResolution, Package};
use syntax::types::{Type, unqualified_name};

use crate::inspect::lints::package_level::reference_graph::{
    EnumVariantId, PackageItemId, ReferenceGraph, StructFieldId,
};

use super::equality::insert_equals_references;
use super::types::walk_annotation;
use super::{
    AliasMap, insert_item_reference, qualified_type_name, referenced_item_name,
    unqualified_type_name, walk_expression,
};

pub(super) fn walk_identifier(
    package: &Package,
    value: &str,
    callee_qualified_name: Option<&str>,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    insert_item_reference(
        graph,
        enclosing_item,
        alias_map,
        package,
        referenced_item_name(value),
    );
    let Some((owner, member)) = callee_qualified_name.and_then(|name| local_member(package, name))
    else {
        return;
    };
    let owner_name = unqualified_name(owner);
    insert_item_reference(graph, enclosing_item, alias_map, package, owner_name);
    let is_enum = package
        .definitions
        .get(owner)
        .is_some_and(|definition| matches!(definition.body, DefinitionBody::Enum { .. }));
    if is_enum {
        graph.mark_enum_variant_used(EnumVariantId::new(owner_name, member));
    }
    if let Some(from) = enclosing_item {
        graph.insert_reference(from, PackageItemId::method(member, owner_name));
    }
}

fn local_member<'n>(package: &Package, name: &'n str) -> Option<(&'n str, &'n str)> {
    let local = name.strip_prefix(package.id.as_str())?.strip_prefix('.')?;
    let (_, member) = local.rsplit_once('.')?;
    let owner = &name[..name.len() - member.len() - 1];
    package
        .definitions
        .contains_key(owner)
        .then_some((owner, member))
}

pub(super) fn walk_call(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        type_arguments,
        ..
    } = expression
    else {
        return;
    };
    if let Expression::Identifier { .. } = callee.as_ref()
        && let Some(from) = enclosing_item
        && let Some(recipe) = alias_map.selections.equality(callee.id())
    {
        insert_equals_references(graph, from, recipe, package);
    }
    walk_expression(package, callee, graph, alias_map, enclosing_item);
    for arg in args {
        walk_expression(package, arg, graph, alias_map, enclosing_item);
    }
    if let Some(spread_expr) = spread {
        walk_expression(package, spread_expr, graph, alias_map, enclosing_item);
    }
    if let Some(from) = enclosing_item {
        for type_arg in type_arguments.annotations() {
            walk_annotation(package, type_arg, graph, alias_map, from);
        }
    }
}

pub(super) fn walk_struct_call(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::StructCall {
        name,
        field_assignments,
        spread,
        ty,
        ..
    } = expression
    else {
        return;
    };
    let mut segments = name.split('.');
    let first = segments.next().unwrap_or("");
    let second = segments.next();
    let third = segments.next();
    if !first.starts_with(char::is_uppercase) {
        insert_item_reference(graph, enclosing_item, alias_map, package, first);
    } else {
        insert_item_reference(
            graph,
            enclosing_item,
            alias_map,
            package,
            referenced_item_name(name),
        );
    }
    match (second, third) {
        (Some(second), _)
            if first.starts_with(char::is_uppercase) && second.starts_with(char::is_uppercase) =>
        {
            graph.mark_enum_variant_used(EnumVariantId::new(first, second));
        }
        (Some(second), Some(third))
            if second.starts_with(char::is_uppercase) && third.starts_with(char::is_uppercase) =>
        {
            graph.mark_enum_variant_used(EnumVariantId::new(second, third));
        }
        _ => {}
    }
    for f in field_assignments {
        walk_expression(package, &f.value, graph, alias_map, enclosing_item);
    }
    let spread_ty = match spread {
        StructSpread::None => None,
        StructSpread::From(spread_expression) => {
            walk_expression(package, spread_expression, graph, alias_map, enclosing_item);
            Some(spread_expression.get_type())
        }
        StructSpread::Autofill { .. } => Some(ty.clone()),
    };

    if let Some(ty_name) = spread_ty.and_then(|ty| qualified_type_name(&ty, alias_map)) {
        mark_unassigned_fields_used(package, graph, &ty_name, field_assignments);
    }
}

fn mark_unassigned_fields_used(
    package: &Package,
    graph: &mut ReferenceGraph,
    ty_name: &str,
    field_assignments: &[StructFieldAssignment],
) {
    let Some(def) = package.definitions.get(ty_name) else {
        return;
    };
    let DefinitionBody::Struct { fields, .. } = &def.body else {
        return;
    };
    let explicit: FxHashSet<&str> = field_assignments.iter().map(|f| f.name.as_str()).collect();
    for field in fields {
        if !explicit.contains(field.name.as_str()) {
            graph.mark_struct_field_used(StructFieldId::new(ty_name, &field.name));
        }
    }
}

pub(super) fn walk_dot_access(
    package: &Package,
    dot_access: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::DotAccess {
        expression,
        member,
        resolution,
        ..
    } = dot_access
    else {
        unreachable!("walk_dot_access called with non-DotAccess expression");
    };
    walk_expression(package, expression, graph, alias_map, enclosing_item);
    let receiver_ty = expression.get_type();
    if let Some(ty_name) = qualified_type_name(&receiver_ty, alias_map) {
        graph.mark_struct_field_used(StructFieldId::new(ty_name.as_str(), member));
    }
    mark_promoted_field_used(&receiver_ty, member, graph, alias_map);
    if let Some(from) = enclosing_item
        && is_method_access(resolution)
        && is_local_method_receiver(&receiver_ty, package, alias_map)
    {
        let to = method_item_id(member, &receiver_ty, alias_map);
        graph.insert_reference(from, to);
    }
    if let Some(from) = enclosing_item
        && let Some(recipe) = alias_map.selections.equality(dot_access.id())
    {
        insert_equals_references(graph, from, recipe, package);
    }
}

fn is_method_access(resolution: &DotAccessResolution) -> bool {
    matches!(
        resolution,
        DotAccessResolution::InstanceMethod { .. }
            | DotAccessResolution::InstanceMethodValue { .. }
            | DotAccessResolution::StaticMethod { .. }
    )
}

fn method_item_id(member: &str, receiver_ty: &Type, alias_map: &AliasMap) -> PackageItemId {
    match unqualified_type_name(receiver_ty, alias_map) {
        Some(name) => PackageItemId::method(member, &name),
        None => PackageItemId::definition(member),
    }
}

fn is_local_method_receiver(receiver_ty: &Type, package: &Package, alias_map: &AliasMap) -> bool {
    let current = match alias_map.store.receiver_shape(receiver_ty) {
        Type::Function(function) => (*function.return_type).clone(),
        other => other,
    };
    match current {
        Type::Nominal { id, .. } => id.as_str().starts_with(&format!("{}.", package.id)),
        _ => false,
    }
}

fn mark_promoted_field_used(
    receiver_ty: &Type,
    member: &str,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
) {
    let receiver = receiver_ty.strip_refs();
    if !has_direct_embed(alias_map.store, &receiver) {
        return;
    }
    if let SelectorResolution::Found(resolved) =
        resolve_selector(alias_map.store, &receiver, member)
        && matches!(resolved.kind, MemberKind::Field { .. })
    {
        graph.mark_struct_field_used(StructFieldId::new(resolved.declaring_type.as_str(), member));
    }
}
