use syntax::ast::{ConstructorPatternResolution, Pattern};
use syntax::program::Package;
use syntax::types::{Symbol, Type, unqualified_name};

use crate::inspect::lints::package_level::reference_graph::{
    EnumVariantId, PackageItemId, ReferenceGraph, StructFieldId,
};

use super::accesses::walk_identifier;
use super::{AliasMap, insert_item_reference, qualified_type_name, unqualified_type_name};

pub(super) fn walk_pattern(
    package: &Package,
    pattern: &Pattern,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    match pattern {
        Pattern::EnumVariant {
            identifier,
            fields,
            resolution,
            ty,
            ..
        } => {
            if matches!(
                resolution,
                ConstructorPatternResolution::Const { .. }
                    | ConstructorPatternResolution::ConstValue { .. }
            ) {
                let definition = match resolution {
                    ConstructorPatternResolution::Const { qualified_name }
                    | ConstructorPatternResolution::ConstValue { qualified_name, .. } => {
                        Some(qualified_name.as_str())
                    }
                    _ => None,
                };

                walk_identifier(
                    package,
                    identifier,
                    definition,
                    graph,
                    alias_map,
                    enclosing_item,
                );
            } else {
                walk_constructor_pattern(package, identifier, ty, graph, alias_map, enclosing_item);
            }
            for f in fields {
                walk_pattern(package, f, graph, alias_map, enclosing_item);
            }
        }
        Pattern::Struct {
            identifier,
            fields,
            ty,
            ..
        } => {
            walk_constructor_pattern(package, identifier, ty, graph, alias_map, enclosing_item);
            let struct_name = qualified_type_name(ty, alias_map).or_else(|| {
                (!identifier.contains('.')).then(|| Symbol::from_parts(&package.id, identifier))
            });
            for field in fields {
                walk_pattern(package, &field.value, graph, alias_map, enclosing_item);
                if let Some(struct_name) = &struct_name {
                    graph.mark_struct_field_used(StructFieldId::new(
                        struct_name.as_str(),
                        &field.name,
                    ));
                }
            }
        }
        Pattern::Tuple { elements, .. } => {
            for e in elements {
                walk_pattern(package, e, graph, alias_map, enclosing_item);
            }
        }
        Pattern::Slice { prefix, .. } => {
            for p in prefix {
                walk_pattern(package, p, graph, alias_map, enclosing_item);
            }
        }
        Pattern::Or { patterns, .. } => {
            for p in patterns {
                walk_pattern(package, p, graph, alias_map, enclosing_item);
            }
        }
        Pattern::AsBinding { pattern, .. } => {
            walk_pattern(package, pattern, graph, alias_map, enclosing_item);
        }
        Pattern::Literal { .. }
        | Pattern::Identifier { .. }
        | Pattern::WildCard { .. }
        | Pattern::Unit { .. } => {}
    }
}

fn walk_constructor_pattern(
    package: &Package,
    identifier: &str,
    ty: &Type,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    if let Some((alias, _)) = identifier.split_once('.')
        && alias_map.is_import_alias(alias)
    {
        insert_item_reference(graph, enclosing_item, alias_map, package, alias);
        return;
    }

    let enum_name = unqualified_type_name(ty, alias_map).or_else(|| {
        identifier
            .split_once('.')
            .map(|(first, _)| first.to_string())
    });
    if let Some(enum_name) = enum_name {
        insert_item_reference(graph, enclosing_item, alias_map, package, &enum_name);
        graph.mark_enum_variant_used(EnumVariantId::new(&enum_name, unqualified_name(identifier)));
    }
}
