use syntax::ast::Annotation;
use syntax::program::Package;
use syntax::types::{Type, TypeKind};

use crate::inspect::lints::package_level::reference_graph::{PackageItemId, ReferenceGraph};

use super::{AliasMap, referenced_item_name};

pub(super) fn walk_type_or_annotation(
    package: &Package,
    ty: &Type,
    annotation: Option<&Annotation>,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    from: &PackageItemId,
) {
    if let Some(annotation) = annotation {
        walk_annotation(package, annotation, graph, alias_map, from);
    } else {
        walk_type(package, ty, graph, alias_map, from);
    }
}

pub(super) fn walk_annotation(
    package: &Package,
    ann: &Annotation,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    from: &PackageItemId,
) {
    match ann {
        Annotation::Constructor { name, params, .. } => {
            let base_name = referenced_item_name(name);
            if let Some(to) = alias_map.resolve(package, base_name) {
                graph.insert_reference(from, to);
            }
            for p in params {
                walk_annotation(package, p, graph, alias_map, from);
            }
        }
        Annotation::Function {
            params,
            return_type,
            ..
        } => {
            for p in params {
                walk_annotation(package, p, graph, alias_map, from);
            }
            walk_annotation(package, return_type, graph, alias_map, from);
        }
        Annotation::Tuple { elements, .. } => {
            for e in elements {
                walk_annotation(package, e, graph, alias_map, from);
            }
        }
        Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => {}
    }
}

fn walk_type(
    package: &Package,
    ty: &Type,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    from: &PackageItemId,
) {
    match ty.kind() {
        TypeKind::Nominal { id, params, .. } => {
            let package_prefix = format!("{}.", package.id);
            let local_id = id.strip_prefix(&package_prefix).unwrap_or(id);
            let base_name = referenced_item_name(local_id);
            if let Some(to) = alias_map.resolve(package, base_name) {
                graph.insert_reference(from, to);
            }
            for p in params {
                walk_type(package, p, graph, alias_map, from);
            }
        }
        TypeKind::Function(function) => {
            for param in &function.params {
                walk_type(package, &param.ty, graph, alias_map, from);
            }
            walk_type(package, &function.return_type, graph, alias_map, from);
        }
        TypeKind::Forall { body, .. } => walk_type(package, body, graph, alias_map, from),
        TypeKind::Tuple(elems) => {
            for e in elems {
                walk_type(package, e, graph, alias_map, from);
            }
        }
        TypeKind::Compound { args, .. } => {
            for a in args {
                walk_type(package, a, graph, alias_map, from);
            }
        }
        TypeKind::Array { element, .. } => walk_type(package, element, graph, alias_map, from),
        TypeKind::Simple(_)
        | TypeKind::Var { .. }
        | TypeKind::Uninferred
        | TypeKind::Ignored
        | TypeKind::Parameter(_)
        | TypeKind::Never
        | TypeKind::Error(_)
        | TypeKind::ImportNamespace(_)
        | TypeKind::ReceiverPlaceholder => {}
    }
}
