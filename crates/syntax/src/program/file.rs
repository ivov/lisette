use std::path::PathBuf;

use ecow::{EcoString, eco_format};

use crate::FileParseStatus;
use crate::ast::{Expression, ImportAlias};
use crate::imports::FileImport;
use crate::parse::ParseResult;
use crate::parse_error::ParseError;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub id: u32,
    pub package_id: String,
    pub parse_status: FileParseStatus,
    pub name: String,
    pub display_path: String,
    pub source_path: Option<PathBuf>,
    pub source: String,
    pub items: Vec<Expression>,
    pub file_comment: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFileKind {
    Production,
    Test,
    MisnamedTest,
    Typedef,
    Other,
}

impl SourceFileKind {
    pub fn of(name: &str) -> Self {
        if !name.ends_with(".lis") {
            Self::Other
        } else if name.ends_with(".d.lis") {
            Self::Typedef
        } else if name.ends_with(".test.lis") {
            Self::Test
        } else if name.ends_with("_test.lis") {
            Self::MisnamedTest
        } else {
            Self::Production
        }
    }

    pub fn is_lis(self) -> bool {
        !matches!(self, Self::Other)
    }

    pub fn emits_go(self) -> bool {
        match self {
            Self::Production | Self::MisnamedTest => true,
            Self::Test | Self::Typedef | Self::Other => false,
        }
    }
}

pub fn is_test_file(name: &str) -> bool {
    SourceFileKind::of(name) == SourceFileKind::Test
}

impl File {
    pub fn from_parse(
        id: u32,
        package_id: &str,
        name: String,
        display_path: String,
        source: String,
        result: ParseResult,
    ) -> (Self, Vec<ParseError>) {
        let file = Self {
            id,
            package_id: package_id.to_string(),
            name,
            display_path,
            source_path: None,
            source,
            parse_status: result.status,
            items: result.ast,
            file_comment: result.file_comment,
        };

        (file, result.errors)
    }

    pub fn new_cached(
        package_id: &str,
        name: &str,
        display_path: &str,
        source: &str,
        id: u32,
    ) -> Self {
        Self {
            id,
            package_id: package_id.to_string(),
            parse_status: FileParseStatus::Clean,
            name: name.to_string(),
            display_path: display_path.to_string(),
            source_path: None,
            source: source.to_string(),
            items: vec![],
            file_comment: None,
        }
    }

    pub fn is_d_lis(&self) -> bool {
        SourceFileKind::of(&self.name) == SourceFileKind::Typedef
    }

    pub fn is_test(&self) -> bool {
        is_test_file(&self.name)
    }

    pub fn imports(&self) -> Vec<FileImport> {
        self.items
            .iter()
            .filter_map(|item| match item {
                Expression::PackageImport {
                    name,
                    name_span,
                    alias,
                    span,
                    ..
                } => Some(FileImport {
                    name: name.clone(),
                    name_span: *name_span,
                    alias: alias.clone(),
                    span: *span,
                }),
                _ => None,
            })
            .collect()
    }

    pub fn public_declarations(&self) -> Vec<EcoString> {
        let exports_all = self.is_d_lis();
        let mut names = Vec::new();
        for item in &self.items {
            if let Expression::Enum {
                name,
                variants,
                visibility,
                ..
            } = item
                && (exports_all || visibility.is_public())
            {
                names.extend(
                    variants
                        .iter()
                        .map(|variant| eco_format!("{}.{}", name, variant.name)),
                );
            }

            let (name, visibility) = match item {
                Expression::Function {
                    name, visibility, ..
                }
                | Expression::Enum {
                    name, visibility, ..
                }
                | Expression::Struct {
                    name, visibility, ..
                }
                | Expression::TypeAlias {
                    name, visibility, ..
                }
                | Expression::Interface {
                    name, visibility, ..
                }
                | Expression::VariableDeclaration {
                    name, visibility, ..
                } => (name, visibility),
                Expression::Const {
                    identifier,
                    visibility,
                    ..
                } => (identifier, visibility),
                _ => continue,
            };

            if exports_all || visibility.is_public() {
                names.push(name.clone());
            }
        }
        names
    }

    pub fn rewrite_import(&mut self, from: &str, to: &str) {
        for item in &mut self.items {
            if let Expression::PackageImport {
                name,
                name_span,
                alias,
                ..
            } = item
                && name.as_str() == from
            {
                alias.get_or_insert_with(|| ImportAlias::Named(name.clone(), *name_span));
                *name = to.into();
            }
        }
    }

    pub fn go_filename(&self) -> String {
        go_filename(&self.name)
    }
}

pub fn go_filename(lisette_filename: &str) -> String {
    if let Some(stem) = lisette_filename.strip_suffix(".test.lis") {
        return format!("{stem}_test.go");
    }
    Path::new(lisette_filename)
        .with_extension("go")
        .display()
        .to_string()
}
