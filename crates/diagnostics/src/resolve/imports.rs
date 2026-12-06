use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::program::suggested_import_alias;

pub fn blank_import_non_go(blank_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Blank import of a Lisette package")
        .resolve_code("blank_import_non_go")
        .label(&blank_span, "only allowed for Go packages")
        .help(
            "Remove the underscore. Blank imports are allowed only for Go imports, \
             because Lisette packages have no `init()` side effects.",
        )
}

pub fn import_conflict(
    alias: &str,
    path1: &str,
    path2: &str,
    name_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Import conflict")
        .resolve_code("import_conflict")
        .label(
            &name_span,
            format!("conflicts with prior import `{}`", alias),
        )
        .help(format!(
            "Add an alias to at least one of the imports: `import my_{} \"{}\"`. \
             `{}` and `{}` resolve to the same name",
            alias, path2, path1, path2
        ))
}

pub fn reserved_import_alias(alias: &str, alias_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved import alias")
        .resolve_code("reserved_import_alias")
        .label(&alias_span, "reserved name")
        .help(format!(
            "Choose a different alias, e.g. `import my_{} \"...\"`. \
             `{}` is a reserved name and cannot be used as an import alias",
            alias, alias
        ))
}

pub fn duplicate_import(path: &str, name_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate import")
        .resolve_code("duplicate_import")
        .label(&name_span, "already imported above")
        .help(format!(
            "Remove the duplicate import. Package `{}` is already imported.",
            path
        ))
}

pub fn name_shadows_import(name: &str, import_path: &str, name_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Name shadows import")
        .resolve_code("name_shadows_import")
        .label(&name_span, format!("conflicts with `{}`", import_path))
        .help(format!(
            "Rename `{}` or re-alias the package, e.g. `import {} \"{}\"`. \
             `{}` shadows the package alias `{}`.",
            name,
            suggested_import_alias(import_path, name),
            import_path,
            name,
            import_path
        ))
}
