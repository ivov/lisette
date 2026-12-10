use crate::input::ScriptUnit;
use deps::{BindgenFailure, DeclarationStatus, TypedefLocatorResult, TypedefOrigin};
use diagnostics::LocalSink;
use diagnostics::resolve;
use stdlib::Target;
use syntax::ast::Span;

#[derive(Clone, Copy)]
pub(crate) enum ReplaceImporter<'a> {
    Module(&'a str),
    Local(&'a str),
}

pub(crate) struct GoImportSite<'a> {
    pub(crate) go_pkg: &'a str,
    pub(crate) name_span: Option<Span>,
    pub(crate) target: Target,
    pub(crate) script: Option<ScriptUnit>,
    pub(crate) replace_importer: Option<ReplaceImporter<'a>>,
    pub(crate) transitive_importer: Option<&'a str>,
}

pub(crate) fn report_unless_found(
    result: &TypedefLocatorResult,
    site: &GoImportSite,
    sink: &LocalSink,
) -> bool {
    let GoImportSite {
        go_pkg,
        name_span,
        target,
        script,
        replace_importer,
        transitive_importer,
    } = *site;

    let span = name_span.unwrap_or_else(|| Span::new(0, 0, 0));
    match result {
        TypedefLocatorResult::Found {
            content,
            origin: TypedefOrigin::Cache(path),
        } if let Some(first_error) = stdlib::unloadable_package_error(content) => {
            sink.push(resolve::unloadable_go_package(
                go_pkg,
                first_error,
                &path.display().to_string(),
                span,
            ));
        }
        TypedefLocatorResult::Found { .. } => return true,
        TypedefLocatorResult::UnknownStdlib => {
            report_unknown_stdlib(go_pkg, span, target, script, sink);
        }
        TypedefLocatorResult::UndeclaredImport => {
            report_undeclared_go_import(
                go_pkg,
                span,
                script,
                replace_importer,
                transitive_importer,
                sink,
            );
        }
        TypedefLocatorResult::InternalPackage { root } => {
            sink.push(resolve::internal_go_package(go_pkg, root, span));
        }
        TypedefLocatorResult::MissingTypedef {
            module,
            version,
            replacement_path,
            local,
        } => {
            if *local {
                sink.push(resolve::missing_local_go_typedef(module, span));
            } else {
                sink.push(resolve::missing_go_typedef(
                    go_pkg,
                    module,
                    version,
                    replacement_path.as_deref(),
                    span,
                    script.is_some(),
                ));
            }
        }
        TypedefLocatorResult::UnreadableTypedef { path, error } => {
            sink.push(resolve::unreadable_go_typedef(path, error, span));
        }
        TypedefLocatorResult::BindgenFailed {
            module,
            version,
            kind,
            ..
        } => match kind {
            BindgenFailure::GoToolchainMissing => {
                sink.push(resolve::go_toolchain_missing(go_pkg, span));
            }
            BindgenFailure::InvocationFailed { stderr, hint } => {
                sink.push(resolve::bindgen_failed(
                    resolve::BindgenFailureDetails {
                        go_pkg,
                        module,
                        version,
                        stderr,
                        hint: hint.as_deref(),
                        script: script.is_some(),
                    },
                    span,
                ));
            }
        },
    }
    false
}

pub(crate) fn report_unless_declared(
    status: &DeclarationStatus,
    site: &GoImportSite,
    sink: &LocalSink,
) -> bool {
    let GoImportSite {
        go_pkg,
        name_span,
        target,
        script,
        transitive_importer,
        ..
    } = *site;

    let span = name_span.unwrap_or_else(|| Span::new(0, 0, 0));
    match status {
        DeclarationStatus::Stdlib
        | DeclarationStatus::DeclaredThirdParty { .. }
        | DeclarationStatus::DeclaredReplacement { .. }
        | DeclarationStatus::DeclaredLocal { .. } => true,
        DeclarationStatus::UnknownStdlib => {
            report_unknown_stdlib(go_pkg, span, target, script, sink);
            false
        }
        DeclarationStatus::UndeclaredImport => {
            report_undeclared_go_import(go_pkg, span, script, None, transitive_importer, sink);
            false
        }
        DeclarationStatus::InternalPackage { root } => {
            sink.push(resolve::internal_go_package(go_pkg, root, span));
            false
        }
    }
}

fn report_unknown_stdlib(
    go_pkg: &str,
    span: Span,
    target: Target,
    script: Option<ScriptUnit>,
    sink: &LocalSink,
) {
    if let Some(targets) = stdlib::get_go_stdlib_package_targets(go_pkg) {
        sink.push(resolve::go_stdlib_unavailable_on_target(
            go_pkg,
            &target.to_string(),
            &stdlib::format_targets(targets),
            span,
        ));
    } else {
        sink.push(resolve::unknown_go_stdlib_package(
            go_pkg,
            span,
            script.is_some(),
        ));
    }
}

fn report_undeclared_go_import(
    go_pkg: &str,
    span: Span,
    script: Option<ScriptUnit>,
    replace_importer: Option<ReplaceImporter>,
    transitive_importer: Option<&str>,
    sink: &LocalSink,
) {
    if is_prelude_go_package(go_pkg) {
        let importer = match replace_importer {
            Some(ReplaceImporter::Module(module) | ReplaceImporter::Local(module)) => Some(module),
            None => transitive_importer,
        };
        sink.push(match importer {
            Some(importer) => resolve::prelude_in_go_api(importer, span),
            None => resolve::cannot_import_prelude(span),
        });
    } else if let (Some(_), Some(importer)) = (script, transitive_importer) {
        sink.push(resolve::script_transitive_go_dependency(
            go_pkg, importer, span,
        ));
    } else if script.is_some() {
        sink.push(resolve::script_undeclared_dependency(span));
    } else if let Some(ReplaceImporter::Module(replaced_module)) = replace_importer {
        sink.push(resolve::undeclared_go_import_via_replace(
            go_pkg,
            replaced_module,
            span,
        ));
    } else if let Some(ReplaceImporter::Local(local_package)) = replace_importer {
        sink.push(resolve::undeclared_go_import_via_local(
            go_pkg,
            local_package,
            span,
        ));
    } else if let Some(importer) = transitive_importer {
        sink.push(resolve::undeclared_transitive_go_import(
            go_pkg, importer, span,
        ));
    } else {
        sink.push(resolve::undeclared_go_import(go_pkg, span));
    }
}

fn is_prelude_go_package(go_pkg: &str) -> bool {
    deps::ModuleKind::of(go_pkg) == deps::ModuleKind::Prelude
}
