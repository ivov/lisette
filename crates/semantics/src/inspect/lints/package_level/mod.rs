mod internal_type_leak;
mod redundant_import_alias;
mod reference_graph;
mod reference_walk;

use rayon::prelude::*;
use rustc_hash::FxHashSet;
use std::sync::Arc;

use crate::inspect::UnusedItemReporting;
use crate::inspect::lints::span_edit::statement_deletion;
use crate::model::PARALLEL_THRESHOLD;
use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;
use diagnostics::LisetteDiagnostic;
use diagnostics::LocalSink;
use diagnostics::{Edit, Fix};
use syntax::ast::{Attribute, AttributeArg, Expression, Span, StructFieldDefinition, Visibility};
use syntax::program::EqualityIndex;
use syntax::program::File;
use syntax::program::UnusedImports;
use syntax::program::{Package, is_internal_package_id};

use internal_type_leak::check_internal_type_leak;
use redundant_import_alias::check_redundant_aliases;
use reference_graph::{
    EnumVariantId, ItemKind, MemberKind, PackageItemId, ReferenceGraph, RootStatus, StructFieldId,
};
use reference_walk::{AliasMap, starts_uppercase, walk_expression};
use syntax::attributes;
use syntax::attributes::SERIALIZATION_KEYS;

struct PackageLintResult {
    diagnostics: Vec<LisetteDiagnostic>,
    unused_import_spans: FxHashSet<Span>,
}

pub(crate) fn run(
    store: &Store,
    facts: &FrozenFacts,
    unused_item_reporting: UnusedItemReporting,
) -> (Vec<LisetteDiagnostic>, UnusedImports) {
    let mut packages: Vec<&Package> = store
        .packages()
        .values()
        .map(Arc::as_ref)
        .filter(|m| !is_internal_package_id(&m.id))
        .collect();
    packages.sort_unstable_by(|a, b| a.id.cmp(&b.id));

    let mut unused = UnusedImports::default();

    if packages.len() < PARALLEL_THRESHOLD {
        let sink = LocalSink::new();
        for package in &packages {
            check_package_lints(
                package,
                facts,
                store,
                unused_item_reporting,
                &mut unused,
                &sink,
            );
        }
        return (sink.into_diagnostics(), unused);
    }

    type WorkerOutput = (LocalSink, UnusedImports);
    let outputs: Vec<WorkerOutput> = packages
        .par_iter()
        .map(|package| {
            let local_sink = LocalSink::new();
            let mut local_unused = UnusedImports::default();
            check_package_lints(
                package,
                facts,
                store,
                unused_item_reporting,
                &mut local_unused,
                &local_sink,
            );
            (local_sink, local_unused)
        })
        .collect();

    let mut worker_sinks = Vec::with_capacity(outputs.len());
    for (worker_sink, worker_unused) in outputs {
        worker_sinks.push(worker_sink);
        unused.merge(worker_unused);
    }
    (LocalSink::merge(worker_sinks), unused)
}

fn check_package_lints(
    package: &Package,
    facts: &FrozenFacts,
    store: &Store,
    unused_item_reporting: UnusedItemReporting,
    unused: &mut UnusedImports,
    sink: &LocalSink,
) {
    let result = package_lint_result(package, facts, store, unused_item_reporting);
    for file in package.files.values() {
        for import in file.imports() {
            if result.unused_import_spans.contains(&import.name_span) {
                unused.mark_unused_import(&import);
            }
        }
    }
    let mut diagnostics = result.diagnostics;
    if !diagnostics.is_empty() {
        let allows: super::suppression::AllowIndex = package
            .source_files()
            .map(|file| super::suppression::collect_declaration_allows(&file.items))
            .collect();
        diagnostics = super::suppression::filter_unused_allowed(diagnostics, &allows);
    }
    diagnostics.sort_by(LisetteDiagnostic::sort_key);
    sink.extend(diagnostics);
}

fn package_lint_result(
    package: &Package,
    facts: &FrozenFacts,
    store: &Store,
    unused_item_reporting: UnusedItemReporting,
) -> PackageLintResult {
    let report_unused_items = unused_item_reporting == UnusedItemReporting::Report;
    let files = &package.files;
    let equality_index = &store.equality_index;
    let mut diagnostics = Vec::new();
    let mut unused_import_spans = FxHashSet::default();
    let mut graph = ReferenceGraph::default();

    let files_with_aliases: Vec<_> = files
        .values()
        .filter(|file| !file.is_d_lis())
        .map(|file| (file, AliasMap::build(file, store, facts.selections())))
        .collect();
    insert_package_items(&files_with_aliases, &package.id, equality_index, &mut graph);

    for (file, alias_map) in &files_with_aliases {
        for item in &file.items {
            walk_expression(package, item, &mut graph, alias_map, None);
        }
    }

    if let Some(methods) = facts.interface_satisfied_methods().get(&package.id) {
        for (method_name, satisfactions) in methods {
            if method_name == "equals" {
                for impl_type_name in satisfactions.impl_type_names() {
                    graph.mark_as_root(PackageItemId::equality_method(impl_type_name));
                }
            } else {
                graph.mark_as_root(PackageItemId::definition(method_name));
            }
        }
    }

    if let Some(names) = facts.suggested_names().get(&package.id) {
        for name in names {
            graph.mark_as_root(PackageItemId::definition(name));
        }
    }

    let reachability = graph.compute_reachability();
    for (_, item) in reachability.unreachable_items() {
        if matches!(item.kind, ItemKind::Import { .. }) {
            unused_import_spans.insert(item.span);
        }
        if !report_unused_items {
            continue;
        }
        let mut diagnostic = unused_item_diagnostic(item.kind, &item.span);
        if let ItemKind::Import { statement_span } = item.kind
            && let Some(file) = files.get(&statement_span.file_id)
        {
            let deletion = statement_deletion(&file.source, statement_span);
            diagnostic = diagnostic.with_fix(Fix::new(
                "Remove the unused import",
                Edit::deletion(deletion),
            ));
        }
        diagnostics.push(diagnostic);
    }

    check_redundant_aliases(files, store, &unused_import_spans, &mut diagnostics);

    check_internal_type_leak(package, files, &mut diagnostics);

    if report_unused_items {
        for (kind, span) in graph.unused_members() {
            diagnostics.push(match kind {
                MemberKind::StructField => diagnostics::lint::unused_field(span),
                MemberKind::EnumVariant => diagnostics::lint::unused_variant(span),
            });
        }
    }

    PackageLintResult {
        diagnostics,
        unused_import_spans,
    }
}

fn insert_package_items(
    files: &[(&File, AliasMap<'_>)],
    package_id: &str,
    equality_index: &EqualityIndex,
    graph: &mut ReferenceGraph,
) {
    for (file, alias_map) in files {
        for (alias, name_span, statement_span) in alias_map.imports() {
            graph.insert_import(
                PackageItemId::import(file.id, alias),
                name_span,
                statement_span,
            );
        }
        for item in &file.items {
            insert_package_item(item, package_id, equality_index, graph);
        }
    }
}

fn insert_package_item(
    item: &Expression,
    package_id: &str,
    equality_index: &EqualityIndex,
    graph: &mut ReferenceGraph,
) {
    match item {
        Expression::Function {
            name,
            name_span,
            visibility,
            attributes,
            ..
        } => {
            graph.insert_item(
                PackageItemId::definition(name),
                *name_span,
                ItemKind::Function,
                function_root_status(name, *visibility, attributes),
            );
        }
        Expression::Const {
            identifier,
            identifier_span,
            visibility,
            ..
        } => {
            graph.insert_item(
                PackageItemId::definition(identifier),
                *identifier_span,
                ItemKind::Constant,
                visibility_root_status(*visibility),
            );
        }
        Expression::Enum { .. } => insert_enum(item, graph),
        Expression::Struct { .. } => insert_struct(item, package_id, equality_index, graph),
        Expression::TypeAlias {
            name,
            name_span,
            visibility,
            ..
        }
        | Expression::Interface {
            name,
            name_span,
            visibility,
            ..
        } => {
            graph.insert_item(
                PackageItemId::definition(name),
                *name_span,
                ItemKind::Type,
                visibility_root_status(*visibility),
            );
        }
        Expression::ImplBlock {
            methods,
            receiver_name,
            ..
        } => insert_methods(methods, receiver_name, graph),
        _ => {}
    }
}

fn insert_methods(methods: &[Expression], receiver_name: &str, graph: &mut ReferenceGraph) {
    for method in methods {
        let Expression::Function {
            name,
            name_span,
            visibility,
            ..
        } = method
        else {
            continue;
        };
        graph.insert_item(
            PackageItemId::method(name, receiver_name),
            *name_span,
            ItemKind::Function,
            method_root_status(name, *visibility),
        );
    }
}

fn insert_enum(item: &Expression, graph: &mut ReferenceGraph) {
    let Expression::Enum {
        name,
        name_span,
        variants,
        attributes,
        visibility,
        ..
    } = item
    else {
        return;
    };
    let is_public = *visibility == Visibility::Public;
    graph.insert_item(
        PackageItemId::definition(name),
        *name_span,
        ItemKind::Type,
        visibility_root_status(*visibility),
    );
    let has_iterate_attr = attributes.iter().any(|a| a.name == "iterate");
    if is_public || has_serialization_attr(attributes) || has_iterate_attr {
        return;
    }
    for enum_variant in variants {
        graph.insert_enum_variant(
            EnumVariantId::new(name, &enum_variant.name),
            enum_variant.name_span,
        );
    }
}

fn insert_struct(
    item: &Expression,
    package_id: &str,
    equality_index: &EqualityIndex,
    graph: &mut ReferenceGraph,
) {
    let Expression::Struct {
        name,
        name_span,
        fields,
        attributes,
        visibility,
        ..
    } = item
    else {
        return;
    };
    let is_public = *visibility == Visibility::Public;
    graph.insert_item(
        PackageItemId::definition(name),
        *name_span,
        ItemKind::Type,
        visibility_root_status(*visibility),
    );

    let qualified_name = format!("{package_id}.{name}");
    let exemptions = StructFieldExemptions {
        is_public,
        has_serialization_attr: has_serialization_attr(attributes),
        has_display_attr: attributes.iter().any(|a| a.name == "display"),
        synthesizes_equals: equality_index.is_synthesized(&qualified_name),
    };
    for struct_field in fields {
        if is_field_tracked(struct_field, &exemptions) {
            graph.insert_struct_field(
                StructFieldId::new(&qualified_name, &struct_field.name),
                struct_field.name_span,
            );
        }
    }
}

fn function_root_status(
    name: &str,
    visibility: Visibility,
    attributes: &[Attribute],
) -> RootStatus {
    let is_test = attributes::has_test_attribute(attributes);
    if visibility == Visibility::Public || name == "main" || is_test {
        RootStatus::Root
    } else {
        RootStatus::NonRoot
    }
}

fn method_root_status(name: &str, visibility: Visibility) -> RootStatus {
    if visibility == Visibility::Public
        || starts_uppercase(name)
        || matches!(name, "string" | "goString" | "error")
    {
        RootStatus::Root
    } else {
        RootStatus::NonRoot
    }
}

fn visibility_root_status(visibility: Visibility) -> RootStatus {
    if visibility == Visibility::Public {
        RootStatus::Root
    } else {
        RootStatus::NonRoot
    }
}

struct StructFieldExemptions {
    is_public: bool,
    has_serialization_attr: bool,
    has_display_attr: bool,
    synthesizes_equals: bool,
}

fn is_field_tracked(field: &StructFieldDefinition, exemptions: &StructFieldExemptions) -> bool {
    field.visibility != Visibility::Public
        && !exemptions.is_public
        && !exemptions.has_serialization_attr
        && !exemptions.has_display_attr
        && !exemptions.synthesizes_equals
        && !field.attributes().iter().any(|a| a.name == "tag")
        && !field.is_embedded()
        && !field.name.starts_with('_')
}

fn has_serialization_attr(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        if SERIALIZATION_KEYS.contains(&attribute.name.as_str()) {
            return true;
        }
        if attribute.name == "tag" {
            return match attribute.args.first() {
                Some(AttributeArg::String(key)) => SERIALIZATION_KEYS.contains(&key.as_str()),
                Some(AttributeArg::Raw(raw)) => raw
                    .split(':')
                    .next()
                    .is_some_and(|k| SERIALIZATION_KEYS.contains(&k)),
                _ => false,
            };
        }
        false
    })
}

fn unused_item_diagnostic(kind: ItemKind, span: &Span) -> LisetteDiagnostic {
    let diagnostic_fn: fn(&Span) -> LisetteDiagnostic = match kind {
        ItemKind::Import { .. } => diagnostics::lint::unused_import,
        ItemKind::Type => diagnostics::lint::unused_type,
        ItemKind::Function => diagnostics::lint::unused_function,
        ItemKind::Constant => diagnostics::lint::unused_constant,
    };
    diagnostic_fn(span)
}
