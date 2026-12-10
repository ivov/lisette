use crate::protocol::Error;
use std::borrow::Cow;
use syntax::lex::{Lexer, TokenKind};
use syntax::package_id::{is_go_import, is_prelude_symbol};

pub(crate) fn validate_rename(new_name: &str) -> Result<(), String> {
    let Some(first) = new_name.chars().next() else {
        return Err("Identifier cannot be empty".to_string());
    };
    let tokens = Lexer::new(new_name, 0).lex().tokens;
    let Some(word) = tokens.first().filter(|token| {
        token.byte_offset == 0
            && (matches!(token.kind, TokenKind::Identifier | TokenKind::Boolean)
                || token.kind.is_keyword())
    }) else {
        return Err(format!(
            "Identifier must start with a letter or underscore, not '{}'",
            first
        ));
    };
    if let Some(invalid) = new_name
        .get(word.text.len()..)
        .and_then(|rest| rest.chars().next())
    {
        return Err(format!(
            "Identifier cannot contain '{}' - only letters, digits, and underscores allowed",
            invalid
        ));
    }
    if word.kind != TokenKind::Identifier {
        return Err(format!("'{}' is a reserved keyword", new_name));
    }
    Ok(())
}

pub(crate) fn rename_error(message: impl Into<Cow<'static, str>>) -> Error {
    Error::invalid_params(message)
}

pub(crate) fn check_rename_guards(qualified_name: &str) -> Result<(), Error> {
    if is_prelude_symbol(qualified_name) {
        return Err(rename_error("Cannot rename prelude symbol"));
    }
    if is_go_import(qualified_name) {
        return Err(rename_error("Cannot rename Go import"));
    }
    Ok(())
}
