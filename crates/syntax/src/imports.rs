use ecow::EcoString;
use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::ast::{ImportAlias, Span};
use crate::lex;
use crate::package_id::{go_import_default_name, is_go_import, strip_go_prefix};

pub fn scan_imports(source: &str, file_id: u32) -> Vec<FileImport> {
    if source.len() > lex::MAX_SOURCE_BYTES {
        return Vec::new();
    }

    let mut scanner = Scanner {
        source,
        offset: 0,
        file_id,
    };

    scanner.skip_shebang();
    let mut imports = Vec::new();
    while let Some(import) = scanner.next_import() {
        imports.push(import);
    }
    imports
}

struct Scanner<'source> {
    source: &'source str,
    offset: usize,
    file_id: u32,
}

impl<'source> Scanner<'source> {
    fn byte(&self) -> Option<u8> {
        self.source.as_bytes().get(self.offset).copied()
    }

    fn rest(&self) -> &'source str {
        &self.source[self.offset..]
    }

    fn byte_at(&self, ahead: usize) -> Option<u8> {
        self.source.as_bytes().get(self.offset + ahead).copied()
    }

    fn skip_line(&mut self) {
        while !matches!(self.byte(), None | Some(b'\n')) {
            self.offset += 1;
        }
    }

    fn skip_shebang(&mut self) {
        self.offset = lex::bom_len(self.source);
        if let Some(length) = lex::shebang_len(&self.source[self.offset..]) {
            self.offset += length;
        }
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.byte() {
                Some(byte) if byte.is_ascii_whitespace() => self.offset += 1,
                Some(b';') => self.offset += 1,
                Some(b'/') if self.byte_at(1) == Some(b'/') => self.skip_line(),
                _ => return,
            }
        }
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            match self.byte() {
                Some(byte) if byte.is_ascii_whitespace() => self.offset += 1,
                Some(b'/')
                    if self.byte_at(1) == Some(b'/')
                        && !matches!(self.byte_at(2), Some(b'/' | b'!')) =>
                {
                    self.skip_line()
                }
                _ => return,
            }
        }
    }

    fn skip_whitespace_within_line(&mut self) {
        while matches!(self.byte(), Some(byte) if byte.is_ascii_whitespace() && byte != b'\n') {
            self.offset += 1;
        }
    }

    fn eat_keyword(&mut self, keyword: &str) -> bool {
        let Some(after) = self.rest().strip_prefix(keyword) else {
            return false;
        };

        if after.chars().next().is_some_and(is_identifier_character) {
            return false;
        }
        self.offset += keyword.len();
        true
    }

    fn next_import(&mut self) -> Option<FileImport> {
        self.skip_trivia();

        let start = self.offset;
        if !self.eat_keyword("import") {
            return None;
        }
        self.skip_whitespace_and_comments();

        let alias = if self.byte()? == b'"' {
            None
        } else {
            let (text, span) = self.scan_identifier()?;
            self.skip_whitespace_within_line();
            Some(match text {
                "_" => ImportAlias::Blank(span),
                _ => ImportAlias::Named(text.into(), span),
            })
        };

        let path_start = self.offset;
        let name = self.scan_path()?;

        Some(FileImport {
            name,
            name_span: self.span_from(path_start),
            alias,
            span: self.span_from(start),
        })
    }

    fn scan_identifier(&mut self) -> Option<(&'source str, Span)> {
        let start = self.offset;
        if !self
            .rest()
            .chars()
            .next()
            .is_some_and(|first| first.is_alphabetic() || first == '_')
        {
            return None;
        }
        for character in self.rest().chars() {
            if !is_identifier_character(character) {
                break;
            }
            self.offset += character.len_utf8();
        }

        let text = &self.source[start..self.offset];
        if matches!(text, "r" | "f" | "rf" | "fr") && self.byte() == Some(b'"') {
            return None;
        }
        Some((text, self.span_from(start)))
    }

    fn scan_path(&mut self) -> Option<EcoString> {
        if self.byte()? != b'"' {
            return None;
        }
        self.offset += 1;

        let content_start = self.offset;
        loop {
            match self.byte()? {
                b'\\' => {
                    self.offset += 1;
                    let escaped = self.rest().chars().next().map_or(0, char::len_utf8);
                    self.offset += escaped;
                }
                b'"' => {
                    let content = &self.source[content_start..self.offset];
                    self.offset += 1;
                    return Some(content.into());
                }
                _ => self.offset += 1,
            }
        }
    }

    fn span_from(&self, start: usize) -> Span {
        Span::new(self.file_id, start as u32, (self.offset - start) as u32)
    }
}

fn is_identifier_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileImport {
    pub name: EcoString,
    pub name_span: Span,
    pub alias: Option<ImportAlias>,
    pub span: Span,
}

impl FileImport {
    pub fn effective_alias<S: BuildHasher>(
        &self,
        go_package_names: &HashMap<String, String, S>,
    ) -> Option<String> {
        match &self.alias {
            Some(ImportAlias::Named(name, _)) => Some(name.to_string()),
            Some(ImportAlias::Blank(_)) => None,
            None => Some(unaliased_binding_name(&self.name, go_package_names).to_string()),
        }
    }

    pub fn key(&self) -> ImportKey {
        ImportKey(self.name_span)
    }
}

pub fn unaliased_binding_name<'a, S: BuildHasher>(
    path: &'a str,
    go_package_names: &'a HashMap<String, String, S>,
) -> &'a str {
    if let Some(package_name) = go_package_names.get(path) {
        return package_name;
    }
    if is_go_import(path) {
        return go_import_default_name(path);
    }
    path.rsplit('/').next().unwrap_or(path)
}

pub fn suggested_import_alias(import_path: &str, name: &str) -> String {
    let path = strip_go_prefix(import_path).unwrap_or(import_path);
    let mut alias = match path.rsplit_once('/') {
        Some((head, last)) => {
            let parent = head.rsplit_once('/').map_or(head, |(_, parent)| parent);
            format!("{}_{}", alias_segment(parent), alias_segment(last))
        }
        None => format!("{}_pkg", alias_segment(path)),
    };

    if alias == name {
        alias.push_str("_pkg");
    }
    alias
}

fn alias_segment(segment: &str) -> String {
    segment
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImportKey(Span);
