use syntax::ast::{ConstructorPatternResolution, Pattern, RecordPatternResolution};
use syntax::program::Package;

use crate::inspect::lints::package_level::reference_graph::{
    PackageItemId, ReferenceGraph, StructFieldId,
};

use super::accesses::{insert_owner_reference, mark_local_variant_used, walk_identifier};
use super::{AliasMap, qualified_type_name};

fn walk_constructor_resolution(
    package: &Package,
    identifier: &str,
    resolution: &ConstructorPatternResolution,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    let owner = match resolution {
        ConstructorPatternResolution::Const { qualified_name }
        | ConstructorPatternResolution::ConstValue { qualified_name, .. } => {
            walk_identifier(
                package,
                identifier,
                Some(qualified_name.as_str()),
                graph,
                alias_map,
                enclosing_item,
            );
            return;
        }
        ConstructorPatternResolution::EnumVariant {
            enum_name,
            variant_name,
            owner,
        } => {
            mark_local_variant_used(package, graph, enum_name, variant_name);
            Some(owner)
        }
        ConstructorPatternResolution::Unresolved => None,
    };
    insert_owner_reference(package, identifier, owner, graph, alias_map, enclosing_item);
}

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
            ..
        } => {
            walk_constructor_resolution(
                package,
                identifier,
                resolution,
                graph,
                alias_map,
                enclosing_item,
            );
            for f in fields {
                walk_pattern(package, f, graph, alias_map, enclosing_item);
            }
        }
        Pattern::Struct {
            identifier,
            fields,
            resolution,
            ty,
            ..
        } => {
            let (owner, struct_name) = match resolution {
                RecordPatternResolution::Struct { struct_name, owner } => {
                    (Some(owner), Some(struct_name.clone()))
                }
                RecordPatternResolution::EnumVariant {
                    enum_name,
                    variant_name,
                    owner,
                } => {
                    mark_local_variant_used(package, graph, enum_name, variant_name);
                    (Some(owner), qualified_type_name(ty))
                }
                RecordPatternResolution::Unresolved => (None, None),
            };
            insert_owner_reference(package, identifier, owner, graph, alias_map, enclosing_item);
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
