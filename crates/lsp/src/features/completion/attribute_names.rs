use super::without_trailing_identifier;
use crate::protocol::{CompletionItem, CompletionItemKind};
use syntax::attributes::{AttributeInfo, AttributeTarget, attributes_for};
use syntax::lex::{Lexer, Token, TokenKind};

use syntax::attributes;

pub(crate) fn attribute_completions(
    source: &str,
    offset: usize,
    is_test_file: bool,
) -> Option<Vec<CompletionItem>> {
    let tokens = Lexer::new(source, 0).lex().tokens;
    let split = tokens.partition_point(|t| (t.byte_offset as usize) < offset);
    let (before, after) = tokens.split_at(split);

    if !in_attribute_name_position(before) {
        return None;
    }

    let mut items = match enclosing_context(before) {
        EnclosingContext::Struct => collect(attributes_for(AttributeTarget::StructField)),
        EnclosingContext::Enum => collect(attributes_for(AttributeTarget::EnumVariant)),
        EnclosingContext::Parenthesized | EnclosingContext::Function => Vec::new(),
        EnclosingContext::Impl => match following_item(after).item {
            FollowingItem::Target(AttributeTarget::Function) | FollowingItem::Unknown => {
                collect(attributes_for(AttributeTarget::Method))
            }
            _ => Vec::new(),
        },
        EnclosingContext::Interface => match following_item(after) {
            Following {
                item: FollowingItem::Target(AttributeTarget::Function),
                is_pub: false,
            }
            | Following {
                item: FollowingItem::Unknown,
                is_pub: false,
            } => collect(attributes_for(AttributeTarget::Method)),
            _ => Vec::new(),
        },
        EnclosingContext::TopLevel => match following_item(after).item {
            FollowingItem::Target(target) => collect(attributes_for(target)),
            FollowingItem::Invalid => Vec::new(),
            FollowingItem::Unknown => collect(top_level_attributes()),
        },
    };

    if !is_test_file {
        items.retain(|item| item.label != "test");
    }

    Some(items)
}

fn collect<'a>(infos: impl Iterator<Item = &'a AttributeInfo>) -> Vec<CompletionItem> {
    infos.map(attribute_item).collect()
}

fn attribute_item(info: &AttributeInfo) -> CompletionItem {
    CompletionItem {
        label: info.name.to_string(),
        kind: Some(CompletionItemKind::KEYWORD),
        detail: Some(info.detail.to_string()),
        ..Default::default()
    }
}

fn top_level_attributes() -> impl Iterator<Item = &'static AttributeInfo> {
    attributes::ATTRIBUTES.iter().filter(|a| {
        a.applies_to(AttributeTarget::Struct)
            || a.applies_to(AttributeTarget::Enum)
            || a.applies_to(AttributeTarget::Function)
    })
}

fn in_attribute_name_position(before: &[Token]) -> bool {
    matches!(
        without_trailing_identifier(before),
        [.., hash, bracket]
            if hash.kind == TokenKind::Hash && bracket.kind == TokenKind::LeftSquareBracket
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnclosingContext {
    Parenthesized,
    Struct,
    Enum,
    Impl,
    Interface,
    Function,
    TopLevel,
}

fn enclosing_context(before: &[Token]) -> EnclosingContext {
    enum Frame {
        Paren,
        Brace(EnclosingContext),
    }
    let mut stack: Vec<Frame> = Vec::new();
    let mut pending = EnclosingContext::TopLevel;
    for token in before {
        match token.kind {
            TokenKind::LeftCurlyBrace => {
                stack.push(Frame::Brace(pending));
                pending = EnclosingContext::TopLevel;
            }
            TokenKind::LeftParen => stack.push(Frame::Paren),
            TokenKind::RightCurlyBrace | TokenKind::RightParen => {
                stack.pop();
            }
            TokenKind::Semicolon => pending = EnclosingContext::TopLevel,
            TokenKind::Struct => pending = EnclosingContext::Struct,
            TokenKind::Enum => pending = EnclosingContext::Enum,
            TokenKind::Impl => pending = EnclosingContext::Impl,
            TokenKind::Interface => pending = EnclosingContext::Interface,
            TokenKind::Function => pending = EnclosingContext::Function,
            _ => {}
        }
    }
    for frame in stack.iter().rev() {
        match frame {
            Frame::Paren => return EnclosingContext::Parenthesized,
            Frame::Brace(EnclosingContext::TopLevel) => continue,
            Frame::Brace(context) => return *context,
        }
    }
    EnclosingContext::TopLevel
}

enum FollowingItem {
    Target(AttributeTarget),
    Invalid,
    Unknown,
}

struct Following {
    item: FollowingItem,
    is_pub: bool,
}

fn following_item(after: &[Token]) -> Following {
    let kind = |index: usize| after.get(index).map(|t| t.kind);
    let mut index = 0;

    if kind(index) == Some(TokenKind::Identifier)
        && after.get(index).is_none_or(|t| t.text != "embed")
    {
        index += 1;
    }
    if kind(index) == Some(TokenKind::LeftParen) {
        index = skip_balanced(after, index, TokenKind::LeftParen, TokenKind::RightParen);
    }
    if kind(index) == Some(TokenKind::RightSquareBracket) {
        index += 1;
    }

    let mut is_pub = false;
    loop {
        let item = match kind(index) {
            Some(TokenKind::Comment | TokenKind::Semicolon) => {
                index += 1;
                continue;
            }
            Some(TokenKind::Hash) if kind(index + 1) == Some(TokenKind::LeftSquareBracket) => {
                index = skip_stacked_attribute(after, index);
                continue;
            }
            Some(TokenKind::Pub) => {
                is_pub = true;
                index += 1;
                continue;
            }
            Some(TokenKind::Struct) => FollowingItem::Target(AttributeTarget::Struct),
            Some(TokenKind::Enum) => FollowingItem::Target(AttributeTarget::Enum),
            Some(TokenKind::Function) => FollowingItem::Target(AttributeTarget::Function),
            Some(TokenKind::Type) => FollowingItem::Target(AttributeTarget::TypeAlias),
            Some(
                TokenKind::DocComment
                | TokenKind::FileComment
                | TokenKind::Interface
                | TokenKind::Impl
                | TokenKind::Const
                | TokenKind::Var
                | TokenKind::Import,
            ) => FollowingItem::Invalid,
            Some(TokenKind::Identifier) if after.get(index).is_some_and(|t| t.text == "embed") => {
                FollowingItem::Invalid
            }
            _ => FollowingItem::Unknown,
        };
        return Following { item, is_pub };
    }
}

fn skip_balanced(after: &[Token], mut index: usize, open: TokenKind, close: TokenKind) -> usize {
    let mut depth = 0;
    while let Some(token) = after.get(index) {
        if token.kind == open {
            depth += 1;
        } else if token.kind == close {
            depth -= 1;
        }
        index += 1;
        if depth == 0 {
            break;
        }
    }
    index
}

fn skip_stacked_attribute(after: &[Token], mut index: usize) -> usize {
    while after
        .get(index)
        .is_some_and(|token| token.kind != TokenKind::RightSquareBracket)
    {
        index += 1;
    }
    if after.get(index).is_some() {
        index + 1
    } else {
        index
    }
}
