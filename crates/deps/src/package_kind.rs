use stdlib::PRELUDE_GO_MODULE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Prelude,
    Declarable,
}

impl ModuleKind {
    pub fn of(module_path: &str) -> Self {
        if module_path == PRELUDE_GO_MODULE
            || module_path
                .strip_prefix(PRELUDE_GO_MODULE)
                .is_some_and(|rest| rest.starts_with('/'))
        {
            Self::Prelude
        } else {
            Self::Declarable
        }
    }

    pub fn is_declarable(self) -> bool {
        match self {
            Self::Prelude => false,
            Self::Declarable => true,
        }
    }
}

pub fn is_third_party(package: &str) -> bool {
    package
        .split('/')
        .next()
        .is_some_and(|first| first.contains('.'))
}

pub fn is_valid_package_path(package: &str) -> bool {
    !package.is_empty()
        && !package.contains('@')
        && package
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

pub fn forbidden_internal_root<'a>(package: &'a str, importer: Option<&str>) -> Option<&'a str> {
    let root = package
        .rmatch_indices("/internal")
        .find(|(index, segment)| {
            let rest = &package[index + segment.len()..];
            rest.is_empty() || rest.starts_with('/')
        })
        .map(|(index, _)| &package[..index])?;
    let allowed = importer.is_some_and(|importer| {
        importer == root
            || importer
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
    });
    (!allowed).then_some(root)
}

pub fn is_stdlib(package: &str) -> bool {
    !is_third_party(package)
}
