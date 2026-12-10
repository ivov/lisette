use syntax::ast::Attribute;
use syntax::program::{EqualityRecipe, Package};
use syntax::types::unqualified_name;

use crate::inspect::lints::package_level::reference_graph::{PackageItemId, ReferenceGraph};

use super::AliasMap;

fn has_equality_attr(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|a| a.name == "equality")
}

pub(super) fn mark_synthesized_equals_roots(
    graph: &mut ReferenceGraph,
    package: &Package,
    name: &str,
    attributes: &[Attribute],
    alias_map: &AliasMap,
) {
    if !has_equality_attr(attributes) {
        return;
    }
    let owner = format!("{}.{}", package.id, name);
    for recipe in alias_map.store.equality_index.synthesized_fields(&owner) {
        mark_equals_roots(graph, recipe, package);
    }
}

pub(super) fn insert_equals_references(
    graph: &mut ReferenceGraph,
    from: &PackageItemId,
    recipe: &EqualityRecipe,
    package: &Package,
) {
    for to in local_equals_methods_called(recipe, package) {
        graph.insert_reference(from, to);
    }
}

fn mark_equals_roots(graph: &mut ReferenceGraph, recipe: &EqualityRecipe, package: &Package) {
    for target in local_equals_methods_called(recipe, package) {
        graph.mark_as_root(target);
    }
}

fn local_equals_methods_called(recipe: &EqualityRecipe, package: &Package) -> Vec<PackageItemId> {
    recipe
        .owners()
        .into_iter()
        .filter(|owner| owner.as_str().starts_with(&format!("{}.", package.id)))
        .map(|owner| PackageItemId::method("equals", unqualified_name(owner)))
        .collect()
}
