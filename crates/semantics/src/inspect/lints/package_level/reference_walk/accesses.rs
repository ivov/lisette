use crate::types::promotion::{has_direct_embed, resolve_selector};
use rustc_hash::FxHashSet;

use crate::types::promotion::{MemberKind, SelectorResolution};
use syntax::ast::{
    Expression, OwnerName, StructCallResolution, StructFieldAssignment, StructSpread,
};
use syntax::program::{DefinitionBody, Package};
use syntax::resolution::DotAccessResolution;
use syntax::types::{Type, TypeKind, unqualified_name};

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
    mark_local_variant_used(package, graph, owner, member);
    if let Some(from) = enclosing_item {
        graph.insert_reference(from, PackageItemId::method(member, owner_name));
    }
}

pub(super) fn insert_owner_reference(
    package: &Package,
    written: &str,
    owner: Option<&OwnerName>,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    if let Some(owner) = owner {
        insert_resolved_owner_reference(package, owner, graph, alias_map, enclosing_item);
    } else if let Some((prefix, _)) = written.split_once('.')
        && alias_map.is_import_alias(prefix)
    {
        insert_item_reference(graph, enclosing_item, alias_map, package, prefix);
    }
}

fn insert_resolved_owner_reference(
    package: &Package,
    owner: &OwnerName,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let symbol = owner.symbol();
    if let Some(local) = local_name(package, symbol) {
        insert_item_reference(graph, enclosing_item, alias_map, package, local);
    } else if let Some(alias) = alias_map
        .store
        .package_for_qualified_name(symbol)
        .and_then(|package_id| alias_map.import_alias_of(package_id))
    {
        insert_item_reference(graph, enclosing_item, alias_map, package, alias);
    }
}

pub(super) fn mark_local_variant_used(
    package: &Package,
    graph: &mut ReferenceGraph,
    enum_name: &str,
    variant: &str,
) {
    let is_enum = package
        .definitions
        .get(enum_name)
        .is_some_and(|definition| matches!(definition.body, DefinitionBody::Enum { .. }));
    if is_enum {
        graph.mark_enum_variant_used(EnumVariantId::new(unqualified_name(enum_name), variant));
    }
}

fn local_name<'n>(package: &Package, name: &'n str) -> Option<&'n str> {
    name.strip_prefix(package.id.as_str())?.strip_prefix('.')
}

pub(super) fn local_member<'n>(package: &Package, name: &'n str) -> Option<(&'n str, &'n str)> {
    let (_, member) = local_name(package, name)?.rsplit_once('.')?;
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
    if let Some(from) = enclosing_item {
        for type_arg in type_arguments.annotations() {
            walk_annotation(package, type_arg, graph, alias_map, from);
        }
    }
    if let Some(owner) = alias_map.usages.written_owner(expression.id()) {
        insert_resolved_owner_reference(package, owner, graph, alias_map, enclosing_item);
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
        resolution,
        ty,
        ..
    } = expression
    else {
        return;
    };
    let owner = match resolution {
        StructCallResolution::Struct { owner, .. } => Some(owner),
        StructCallResolution::Variant {
            name: variant,
            owner,
        } => {
            if let Some((enum_name, variant)) = local_member(package, variant) {
                mark_local_variant_used(package, graph, enum_name, variant);
            }
            Some(owner)
        }
        StructCallResolution::Unresolved => None,
    };
    insert_owner_reference(package, name, owner, graph, alias_map, enclosing_item);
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

    if let Some(ty_name) = spread_ty.and_then(|ty| qualified_type_name(&ty)) {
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
    if let DotAccessResolution::EnumVariant { definition, .. } = resolution
        && let Some((owner, variant)) = local_member(package, definition)
    {
        mark_local_variant_used(package, graph, owner, variant);
    }
    let receiver_ty = expression.get_type();
    if let Some(ty_name) = qualified_type_name(&receiver_ty) {
        graph.mark_struct_field_used(StructFieldId::new(ty_name.as_str(), member));
    }
    mark_promoted_field_used(&receiver_ty, member, graph, alias_map);
    if let Some(from) = enclosing_item
        && is_method_access(resolution)
        && is_local_method_receiver(&receiver_ty, package)
        && let Some(to) = method_item_id(package, member, &receiver_ty, resolution)
    {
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

fn method_item_id(
    package: &Package,
    member: &str,
    receiver_ty: &Type,
    resolution: &DotAccessResolution,
) -> Option<PackageItemId> {
    if let Some(owner) = resolution
        .method()
        .and_then(|method| local_name(package, &method.owner))
    {
        return Some(PackageItemId::method(member, owner));
    }
    if let Some((owner, _)) = resolution
        .defined_name()
        .and_then(|definition| local_member(package, definition))
    {
        return Some(PackageItemId::method(member, unqualified_name(owner)));
    }
    unqualified_type_name(receiver_ty).map(|name| PackageItemId::method(member, &name))
}

fn is_local_method_receiver(receiver_ty: &Type, package: &Package) -> bool {
    let current = match receiver_ty.receiver_shape().into_kind() {
        TypeKind::Function(function) => (*function.return_type).clone(),
        other => other.into(),
    };
    match current.kind() {
        TypeKind::Nominal { id, .. } => id.as_str().starts_with(&format!("{}.", package.id)),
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
