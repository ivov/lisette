use crate::declare::go_imports::ReplaceImporter;
use crate::declare::*;
use crate::input::GoTypedef;
use deps::TypedefLocator;
use diagnostics::LocalSink;
use diagnostics::resolve;
use ecow::EcoString;
use rustc_hash::FxHashMap;
use syntax::ast::ImportAlias;
use syntax::ast::Span;
use syntax::attributes::unsupported_go_symbol;
use syntax::package_id::{GO_IMPORT_PREFIX, strip_go_prefix};

pub trait GoPackageLoader<'a> {
    fn locator(&self) -> &'a TypedefLocator;

    fn load_cached(&mut self, store: &mut Store, package_id: &str) -> bool;
}

impl Declarer<'_> {
    pub fn parse_and_declare_go_package(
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
            self.sink.push(resolve::corrupt_go_typedef(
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
                    deps::TypedefLocatorResult::Found { content, origin }
                        if stdlib::unloadable_package_error(&content).is_none() =>
                    {
                        self.parse_and_declare_go_package(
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
                    other => self.report_missing_go_dependency(
                        &other,
                        &GoImportSite {
                            go_pkg,
                            name_span: Some(import.name_span),
                            target: locator.target(),
                            script: self.script,
                            replace_importer,
                            transitive_importer: strip_go_prefix(package_id),
                        },
                        user_import,
                    ),
                }
            }
        }

        let unsupported_go_symbols = take_unsupported_go_symbols(&mut file.items);
        *store
            .edit_package(package_id)
            .expect("package was added above")
            .unsupported_go_symbols = unsupported_go_symbols;
        store.store_file(file);

        let _typedef = self.declare_package(store, package_id, PackageSource::GoTypedef);
    }

    fn report_missing_go_dependency(
        &mut self,
        result: &deps::TypedefLocatorResult,
        site: &GoImportSite<'_>,
        user_import: Option<Span>,
    ) {
        let typedef_sink = LocalSink::new();
        report_unless_found(result, site, &typedef_sink);
        let diagnostics = typedef_sink.into_diagnostics();
        let go_pkg = site.go_pkg;
        self.sink
            .extend(diagnostics.into_iter().map(|diagnostic| match user_import {
                Some(span) => {
                    diagnostic.leading_label(&span, format!("this import needs `{go_pkg}`"))
                }
                None => diagnostic,
            }));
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
