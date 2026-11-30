use crate::declare::*;
use crate::input::GoTypedef;
use crate::input::diagnostics::ReplaceImporter;
use deps::TypedefLocator;
use diagnostics::LocalSink;
use ecow::EcoString;
use rustc_hash::FxHashMap;
use std::mem;
use syntax::ast::ImportAlias;
use syntax::ast::Span;
use syntax::attributes::unsupported_go_symbol;
use syntax::program::{GO_IMPORT_PREFIX, strip_go_prefix};

pub trait GoPackageLoader<'a> {
    fn locator(&self) -> &'a TypedefLocator;

    fn load_cached(&mut self, store: &mut Store, package_id: &str) -> bool;
}

impl Declarer<'_> {
    /// Register a Go package (stdlib or third-party). Unlike regular packages,
    /// Go packages export everything as public and do not put their own package
    /// in scope (no self-references like `MyPackage.Type`).
    pub fn parse_and_register_go_package(
        &mut self,
        store: &mut Store,
        package_id: &str,
        typedef: GoTypedef,
        user_import: Option<Span>,
        sources: &mut dyn GoPackageLoader<'_>,
    ) {
        let GoTypedef { source, cache_path } = typedef;
        let locator = sources.locator();
        if store.has(package_id) {
            return;
        }

        store.add_package(package_id);

        if let Some(pkg_name) = stdlib::declared_package_name(source) {
            store
                .go_package_names
                .insert(package_id.to_string(), pkg_name.to_string());
        }

        let file_id = store.new_file_id();
        let filename = format!("{}.d.lis", package_id.replace('/', "_"));

        let build_result = syntax::build_ast(source, file_id);
        if build_result.has_errors() {
            let discarded = cache_path.as_deref().is_some_and(|path| {
                locator.discard_typedef(path);
                !path.exists()
            });
            self.sink
                .push(diagnostics::package_graph::corrupt_go_typedef(
                    strip_go_prefix(package_id).unwrap_or(package_id),
                    discarded,
                    self.script.is_some(),
                ));
        }

        let (mut file, _) = File::from_parse(
            file_id,
            package_id,
            filename.clone(),
            filename,
            source.to_string(),
            build_result,
        );
        file.source_path = cache_path;

        let imports = file.imports();

        let replace_importer =
            strip_go_prefix(package_id).and_then(|pkg| match locator.validate_declaration(pkg) {
                deps::DeclarationStatus::DeclaredReplacement { .. } => {
                    Some(ReplaceImporter::Module(pkg))
                }
                deps::DeclarationStatus::DeclaredLocal { .. } => Some(ReplaceImporter::Local(pkg)),
                _ => None,
            });

        for import in &imports {
            if let Some(go_pkg) = strip_go_prefix(&import.name) {
                if matches!(import.alias, Some(ImportAlias::Blank(_))) {
                    continue;
                }

                let import_package_id = format!("{GO_IMPORT_PREFIX}{go_pkg}");

                if store.has(&import_package_id) || sources.load_cached(store, &import_package_id) {
                    continue;
                }

                match locator.find_typedef_content(go_pkg) {
                    deps::TypedefLocatorResult::Found { content, origin } => {
                        self.parse_and_register_go_package(
                            store,
                            &import_package_id,
                            GoTypedef {
                                source: content.as_ref(),
                                cache_path: origin.into_cache_path(),
                            },
                            user_import,
                            sources,
                        );
                    }
                    other => {
                        let typedef_sink = LocalSink::new();
                        emit_for_locator_result(
                            &other,
                            &GoImportSite {
                                go_pkg,
                                name_span: Some(import.name_span),
                                target: locator.target(),
                                script: self.script,
                                replace_importer,
                                transitive_importer: strip_go_prefix(package_id),
                            },
                            &typedef_sink,
                        );
                        let diagnostics = typedef_sink.into_diagnostics();
                        self.sink.extend(diagnostics.into_iter().map(
                            |diagnostic| match user_import {
                                Some(span) => diagnostic.with_leading_label(
                                    &span,
                                    format!("this import needs `{go_pkg}`"),
                                ),
                                None => diagnostic,
                            },
                        ));
                    }
                }
            }
        }

        let unsupported_go_symbols = take_unsupported_go_symbols(&mut file.items);
        *store
            .edit_package(package_id)
            .expect("package was added above")
            .unsupported_go_symbols = unsupported_go_symbols;
        store.store_file(file);

        self.with_file_context_mut(
            store,
            FileContext::ImportedTypedef {
                package_id,
                file_id,
                imports: &imports,
            },
            |this, store| {
                let mut items = mem::take(
                    store
                        .file_items_mut(file_id)
                        .expect("file must exist after store_file"),
                );
                this.register_types_and_values(store, &mut items, &Visibility::Public);
            },
        );
    }
}

fn take_unsupported_go_symbols(items: &mut Vec<Expression>) -> FxHashMap<EcoString, String> {
    let mut symbols = FxHashMap::default();
    items.retain(|item| {
        let Some((name, reason)) = unsupported_go_symbol(item) else {
            return true;
        };
        symbols.insert(name.clone(), reason.to_string());
        false
    });
    symbols
}
