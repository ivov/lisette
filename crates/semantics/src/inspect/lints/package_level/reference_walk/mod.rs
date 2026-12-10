mod accesses;
mod control_flow;
mod equality;
mod items;
mod patterns;
mod types;

use rustc_hash::FxHashMap;

use crate::model::facts::{RejectedQualifierFact, Selections, UsageFacts};
use crate::model::store::Store;
use syntax::ast::{Expression, Span};
use syntax::program::File;
use syntax::program::Package;
use syntax::types::{Symbol, Type, TypeKind, unqualified_name};

use super::reference_graph::{PackageItemId, ReferenceGraph};

use accesses::{
    mark_local_variant_used, walk_call, walk_dot_access, walk_identifier, walk_struct_call,
};
use control_flow::{walk_lambda, walk_let, walk_select};
use items::{walk_const, walk_function, walk_impl_block, walk_type_declaration};
use patterns::walk_pattern;
use types::walk_annotation;

pub(super) struct AliasMap<'a> {
    aliases: FxHashMap<String, ImportSpans>,
    package_aliases: FxHashMap<String, String>,
    file_id: u32,
    store: &'a Store,
    selections: &'a Selections,
    usages: &'a UsageFacts,
}

struct ImportSpans {
    name: Span,
    statement: Span,
}

impl<'a> AliasMap<'a> {
    pub(super) fn build(
        file: &File,
        store: &'a Store,
        selections: &'a Selections,
        usages: &'a UsageFacts,
    ) -> Self {
        let mut aliases = FxHashMap::default();
        let mut package_aliases = FxHashMap::default();

        for import in file.imports() {
            if let Some(effective) = import.effective_alias(&store.go_package_names) {
                package_aliases.insert(import.name.to_string(), effective.clone());
                aliases.insert(
                    effective,
                    ImportSpans {
                        name: import.name_span,
                        statement: import.span,
                    },
                );
            }
        }

        Self {
            aliases,
            package_aliases,
            file_id: file.id,
            store,
            selections,
            usages,
        }
    }

    fn resolve(&self, package: &Package, name: &str) -> Option<PackageItemId> {
        if self.is_import_alias(name) {
            return Some(PackageItemId::import(self.file_id, name));
        }
        let qualified_name = Symbol::from_parts(&package.id, name);
        package
            .definitions
            .contains_key(qualified_name.as_str())
            .then(|| PackageItemId::definition(name))
    }

    fn is_import_alias(&self, name: &str) -> bool {
        self.aliases.contains_key(name)
    }

    fn import_alias_of(&self, package_id: &str) -> Option<&str> {
        self.package_aliases.get(package_id).map(String::as_str)
    }

    pub(super) fn imports(&self) -> impl Iterator<Item = (&str, Span, Span)> {
        self.aliases
            .iter()
            .map(|(alias, spans)| (alias.as_str(), spans.name, spans.statement))
    }
}

pub(super) fn mark_rejected_qualifiers_used<'a>(
    package: &Package,
    rejected_qualifiers: &'a [RejectedQualifierFact],
    graph: &mut ReferenceGraph,
) {
    let local = |symbol: &'a str| {
        symbol
            .strip_prefix(package.id.as_str())
            .and_then(|rest| rest.strip_prefix('.'))
    };
    for rejected in rejected_qualifiers {
        if let Some(alias) = local(rejected.written.symbol()) {
            graph.mark_as_root(PackageItemId::definition(alias));
        }
        if let Some(target) = local(&rejected.target) {
            graph.mark_as_root(PackageItemId::method(&rejected.member, target));
        }
        mark_local_variant_used(package, graph, &rejected.target, &rejected.member);
    }
}

fn enclosing_or_own_id(enclosing_item: Option<&PackageItemId>, name: &str) -> PackageItemId {
    enclosing_item
        .cloned()
        .unwrap_or_else(|| PackageItemId::definition(name))
}

pub(super) fn walk_expression(
    package: &Package,
    expression: &Expression,
    graph: &mut ReferenceGraph,
    alias_map: &AliasMap,
    enclosing_item: Option<&PackageItemId>,
) {
    match expression {
        Expression::Identifier {
            value, resolution, ..
        } => {
            walk_identifier(
                package,
                value,
                resolution
                    .callee_name()
                    .map(|name| name.qualified_name())
                    .as_deref(),
                graph,
                alias_map,
                enclosing_item,
            );
        }

        Expression::Call { .. } => {
            walk_call(package, expression, graph, alias_map, enclosing_item);
        }

        Expression::StructCall { .. } => {
            walk_struct_call(package, expression, graph, alias_map, enclosing_item);
            return;
        }

        Expression::DotAccess { .. } => {
            walk_dot_access(package, expression, graph, alias_map, enclosing_item);
            return;
        }

        Expression::Function { name, .. } => {
            let function_id = enclosing_or_own_id(enclosing_item, name);
            walk_function(package, expression, graph, alias_map, &function_id);
            return;
        }

        Expression::Const { .. } => {
            walk_const(package, expression, graph, alias_map, enclosing_item);
            return;
        }

        Expression::Enum { .. }
        | Expression::Struct { .. }
        | Expression::TypeAlias { .. }
        | Expression::Interface { .. } => {
            walk_type_declaration(package, expression, graph, alias_map);
            return;
        }

        Expression::ImplBlock { .. } => {
            walk_impl_block(package, expression, graph, alias_map, enclosing_item);
            return;
        }

        Expression::Lambda { .. } => {
            walk_lambda(package, expression, graph, alias_map, enclosing_item);
        }

        Expression::Let { .. } => {
            walk_let(package, expression, graph, alias_map, enclosing_item);
        }

        Expression::Match { arms, .. } => {
            for arm in arms {
                walk_pattern(package, &arm.pattern, graph, alias_map, enclosing_item);
            }
        }

        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. } => {
            walk_pattern(package, pattern, graph, alias_map, enclosing_item);
        }

        Expression::For { binding, .. } => {
            walk_pattern(package, &binding.pattern, graph, alias_map, enclosing_item);
        }

        Expression::Select { arms, .. } => {
            walk_select(package, arms, graph, alias_map, enclosing_item);
        }

        Expression::Cast { target_type, .. } => {
            if let Some(from) = enclosing_item {
                walk_annotation(package, target_type, graph, alias_map, from);
            }
        }

        _ => {}
    }
    expression.for_each_child(|child| {
        walk_expression(package, child, graph, alias_map, enclosing_item);
    });
}

fn insert_item_reference(
    graph: &mut ReferenceGraph,
    enclosing_item: Option<&PackageItemId>,
    alias_map: &AliasMap,
    package: &Package,
    name: &str,
) {
    if let Some(from) = enclosing_item
        && let Some(to) = alias_map.resolve(package, name)
    {
        graph.insert_reference(from, to);
    }
}

fn unqualified_type_name(ty: &Type) -> Option<String> {
    match ty.receiver_shape().into_kind() {
        TypeKind::Nominal { id, .. } => Some(unqualified_name(&id).to_string()),
        _ => None,
    }
}

fn qualified_type_name(ty: &Type) -> Option<Symbol> {
    match ty.receiver_shape().into_kind() {
        TypeKind::Nominal { id, .. } => Some(id),
        _ => None,
    }
}

fn referenced_item_name(name: &str) -> &str {
    let mut segments = name.split('.');
    let first = segments.next().unwrap_or("");
    let Some(second) = segments.next() else {
        return first;
    };
    let Some(_third) = segments.next() else {
        return if second.starts_with(char::is_uppercase) {
            first
        } else {
            second
        };
    };

    if segments.next().is_none() {
        return second;
    }
    name.split('.')
        .find(|p| p.starts_with(char::is_uppercase))
        .or_else(|| name.split('.').next_back())
        .unwrap_or("")
}
