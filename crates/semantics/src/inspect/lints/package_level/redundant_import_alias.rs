use diagnostics::lint;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::model::store::Store;
use diagnostics::{Edit, Fix, LisetteDiagnostic};
use syntax::ENTRY_PACKAGE_ID;
use syntax::ast::{Expression, ImportAlias, Span};
use syntax::imports::unaliased_binding_name;
use syntax::package_id::is_go_import;
use syntax::program::{File, Package};

pub(super) fn check_redundant_aliases(
    files: &FxHashMap<u32, File>,
    store: &Store,
    unused_import_spans: &FxHashSet<Span>,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    for file in files.values().filter(|file| !file.is_d_lis()) {
        for item in &file.items {
            let Expression::PackageImport {
                name,
                name_span,
                alias: Some(ImportAlias::Named(alias, alias_span)),
                ..
            } = item
            else {
                continue;
            };

            if unused_import_spans.contains(name_span) {
                continue;
            }

            if name == ENTRY_PACKAGE_ID {
                continue;
            }

            if is_go_import(name) && store.get_package(name).is_none_or(Package::is_empty_stub) {
                continue;
            }

            if unaliased_binding_name(name, &store.go_package_names) != alias.as_str() {
                continue;
            }

            let deletion = Span::new(
                alias_span.file_id,
                alias_span.byte_offset,
                name_span.byte_offset - alias_span.byte_offset,
            );
            diagnostics.push(lint::redundant_import_alias(alias_span, name).fix(Fix::new(
                "Remove the redundant alias",
                Edit::deletion(deletion),
            )));
        }
    }
}
