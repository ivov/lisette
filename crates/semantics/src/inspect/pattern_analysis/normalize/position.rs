use std::ops::Deref;

use syntax::ast::Pattern;
use syntax::program::PatternPosition;
use syntax::types::Type;

use super::NormalizationContext;

pub(super) enum Position<'c, 'a> {
    Interface(Type),
    Value(ValueContext<'c, 'a>),
}

pub(super) struct ValueContext<'c, 'a> {
    context: &'c NormalizationContext<'a>,
}

impl<'a> Deref for ValueContext<'_, 'a> {
    type Target = NormalizationContext<'a>;

    fn deref(&self) -> &Self::Target {
        self.context
    }
}

impl<'a> NormalizationContext<'a> {
    pub(super) fn position(&self, pattern: &Pattern) -> Position<'_, 'a> {
        match self.positions.position(pattern.get_span()) {
            PatternPosition::Interface(interface) => Position::Interface(interface.clone()),
            PatternPosition::Value => Position::Value(self.value_context()),
        }
    }

    pub(super) fn value_context(&self) -> ValueContext<'_, 'a> {
        ValueContext { context: self }
    }
}
