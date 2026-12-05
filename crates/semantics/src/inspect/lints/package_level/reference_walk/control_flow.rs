use syntax::ast::{Expression, SelectArm};
use syntax::program::Package;

use crate::inspect::lints::package_level::reference_graph::{PackageItemId, ReferenceGraph};

use super::AliasMap;
use super::patterns::walk_pattern;
use super::types::walk_type_or_annotation;

pub(super) fn walk_lambda(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Lambda { params, .. } = expression else {
        return;
    };
    for param in params {
        walk_pattern(package, &param.pattern, graph, alias_map, enclosing_item);
        if let Some(from) = enclosing_item {
            walk_type_or_annotation(
                package,
                &param.ty,
                param.annotation.as_ref(),
                graph,
                alias_map,
                from,
            );
        }
    }
}

pub(super) fn walk_let(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Let { binding, .. } = expression else {
        return;
    };
    walk_pattern(package, &binding.pattern, graph, alias_map, enclosing_item);
    if let Some(from) = enclosing_item {
        walk_type_or_annotation(
            package,
            &binding.ty,
            binding.annotation.as_ref(),
            graph,
            alias_map,
            from,
        );
    }
}

pub(super) fn walk_select(
    package: &Package,
    arms: &[SelectArm],
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    for arm in arms {
        match arm {
            SelectArm::Receive { binding, .. } => {
                walk_pattern(package, binding, graph, alias_map, enclosing_item);
            }
            SelectArm::MatchReceive { arms, .. } => {
                for arm in arms {
                    walk_pattern(package, &arm.pattern, graph, alias_map, enclosing_item);
                }
            }
            SelectArm::Send { .. } | SelectArm::WildCard { .. } => {}
        }
    }
}
