use syntax::ast::Expression;
use syntax::program::Package;

use crate::inspect::lints::package_level::reference_graph::{PackageItemId, ReferenceGraph};

use super::equality::mark_synthesized_equals_roots;
use super::patterns::walk_pattern;
use super::types::{walk_annotation, walk_type_or_annotation};
use super::{AliasMap, enclosing_or_own_id, walk_expression};

pub(super) fn walk_const(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::Const {
        identifier,
        annotation,
        expression: initializer,
        ..
    } = expression
    else {
        return;
    };
    let const_id = enclosing_or_own_id(enclosing_item, identifier);
    if let Some(ann) = annotation {
        walk_annotation(package, ann, graph, alias_map, &const_id);
    }
    if let Some(value) = initializer.value() {
        walk_expression(package, value, graph, alias_map, Some(&const_id));
    }
}

pub(super) fn walk_type_declaration(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
) {
    match expression {
        Expression::Enum {
            name,
            variants,
            attributes,
            ..
        } => {
            let enum_id = PackageItemId::definition(name);
            for variant in variants {
                for field in &variant.fields {
                    walk_annotation(package, &field.annotation, graph, alias_map, &enum_id);
                }
            }
            mark_synthesized_equals_roots(graph, package, name, attributes, alias_map);
        }

        Expression::Struct {
            name,
            generics,
            fields,
            attributes,
            ..
        } => {
            let struct_id = PackageItemId::definition(name);
            for generic in generics {
                for bound in generic.bounds() {
                    walk_annotation(package, bound, graph, alias_map, &struct_id);
                }
            }
            for field in fields {
                walk_annotation(package, &field.annotation, graph, alias_map, &struct_id);
            }
            mark_synthesized_equals_roots(graph, package, name, attributes, alias_map);
        }

        Expression::TypeAlias {
            name, annotation, ..
        } => {
            let alias_id = PackageItemId::definition(name);
            walk_annotation(package, annotation, graph, alias_map, &alias_id);
        }

        Expression::Interface {
            name,
            method_signatures,
            parents,
            ..
        } => {
            let interface_id = PackageItemId::definition(name);
            for parent in parents {
                walk_annotation(package, &parent.annotation, graph, alias_map, &interface_id);
            }
            for sig in method_signatures {
                walk_expression(package, sig, graph, alias_map, Some(&interface_id));
            }
        }
        _ => {}
    }
}

pub(super) fn walk_impl_block(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let Expression::ImplBlock {
        annotation,
        methods,
        generics,
        receiver_name,
        ..
    } = expression
    else {
        return;
    };
    if let Some(from) = enclosing_item {
        walk_annotation(package, annotation, graph, alias_map, from);
    }
    let receiver_id = PackageItemId::definition(receiver_name);
    let impl_item_id = enclosing_item.unwrap_or(&receiver_id);
    for generic in generics {
        for bound in generic.bounds() {
            walk_annotation(package, bound, graph, alias_map, impl_item_id);
        }
    }
    for method in methods {
        if let Expression::Function { name, .. } = method {
            let method_id = PackageItemId::method(name, receiver_name);
            walk_function(package, method, graph, alias_map, &method_id);
        } else {
            walk_expression(package, method, graph, alias_map, enclosing_item);
        }
    }
}

pub(super) fn walk_function(
    package: &Package,
    function: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    function_id: &PackageItemId,
) {
    let Expression::Function {
        generics,
        params,
        return_annotation,
        body,
        ..
    } = function
    else {
        return;
    };
    for generic in generics {
        for bound in generic.bounds() {
            walk_annotation(package, bound, graph, alias_map, function_id);
        }
    }
    for param in params {
        walk_pattern(package, &param.pattern, graph, alias_map, Some(function_id));
        walk_type_or_annotation(
            package,
            &param.ty,
            param.annotation.as_ref(),
            graph,
            alias_map,
            function_id,
        );
    }
    walk_annotation(package, return_annotation, graph, alias_map, function_id);
    if let Some(body) = body.definition() {
        walk_expression(package, body, graph, alias_map, Some(function_id));
    }
}
