use syntax::ast::{Expression, SelectArm};
use syntax::program::Package;

use crate::inspect::lints::package_level::reference_graph::{PackageItemId, ReferenceGraph};

use super::patterns::walk_pattern;
use super::types::walk_type_or_annotation;
use super::{AliasMap, walk_expression};

pub(super) fn walk_if_let(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::IfLet {
        pattern,
        scrutinee,
        consequence,
        alternative,
        ..
    } = expression
    else {
        return;
    };
    walk_expression(package, scrutinee, graph, alias_map, enclosing_item);
    walk_pattern(package, pattern, graph, alias_map, enclosing_item);
    walk_expression(package, consequence, graph, alias_map, enclosing_item);
    if let Some(alternative) = alternative.expression() {
        walk_expression(package, alternative, graph, alias_map, enclosing_item);
    }
}

pub(super) fn walk_match(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Match { subject, arms, .. } = expression else {
        return;
    };
    walk_expression(package, subject, graph, alias_map, enclosing_item);
    for arm in arms {
        walk_pattern(package, &arm.pattern, graph, alias_map, enclosing_item);
        if let Some(guard) = &arm.guard {
            walk_expression(package, guard, graph, alias_map, enclosing_item);
        }
        walk_expression(package, &arm.expression, graph, alias_map, enclosing_item);
    }
}

pub(super) fn walk_lambda(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Lambda { params, body, .. } = expression else {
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
    walk_expression(package, body, graph, alias_map, enclosing_item);
}

pub(super) fn walk_let(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Let {
        binding,
        value,
        mode,
        ..
    } = expression
    else {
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
    walk_expression(package, value, graph, alias_map, enclosing_item);
    if let Some(else_block) = mode.else_block() {
        walk_expression(package, else_block, graph, alias_map, enclosing_item);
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
            SelectArm::Receive {
                binding,
                receive_expression,
                body,
                ..
            } => {
                walk_pattern(package, binding, graph, alias_map, enclosing_item);
                walk_expression(
                    package,
                    receive_expression,
                    graph,
                    alias_map,
                    enclosing_item,
                );
                walk_expression(package, body, graph, alias_map, enclosing_item);
            }
            SelectArm::Send {
                send_expression,
                body,
            } => {
                walk_expression(package, send_expression, graph, alias_map, enclosing_item);
                walk_expression(package, body, graph, alias_map, enclosing_item);
            }
            SelectArm::MatchReceive {
                receive_expression,
                arms: match_arms,
            } => {
                walk_expression(
                    package,
                    receive_expression,
                    graph,
                    alias_map,
                    enclosing_item,
                );
                for match_arm in match_arms {
                    walk_pattern(
                        package,
                        &match_arm.pattern,
                        graph,
                        alias_map,
                        enclosing_item,
                    );
                    walk_expression(
                        package,
                        &match_arm.expression,
                        graph,
                        alias_map,
                        enclosing_item,
                    );
                }
            }
            SelectArm::WildCard { body, .. } => {
                walk_expression(package, body, graph, alias_map, enclosing_item);
            }
        }
    }
}
