use syntax::EcoString;
use syntax::ast::{
    BinaryOperator, BindingId, Expression, IdentifierResolution, Literal, Span, UnaryOperator,
};

pub(crate) fn place_root(expression: &Expression) -> Option<&Expression> {
    match expression {
        Expression::Identifier { .. } => Some(expression),
        Expression::DotAccess {
            expression: inner, ..
        }
        | Expression::IndexedAccess {
            expression: inner, ..
        }
        | Expression::Unary {
            operator: UnaryOperator::Deref,
            expression: inner,
            ..
        } => place_root(inner.unwrap_parens()),
        _ => None,
    }
}

/// Name of the identifier a place expression is rooted at.
pub(crate) fn place_root_name(expression: &Expression) -> Option<String> {
    place_root(expression)?.get_var_name()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PlaceKey {
    Binding(BindingId),
    Definition(EcoString),
    Field(Box<PlaceKey>, EcoString),
    Index(Box<PlaceKey>, Box<IndexKey>),
    Dereference(Box<PlaceKey>),
}

impl PlaceKey {
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.contains(other, Self::may_equal) || other.contains(self, Self::may_equal)
    }

    pub(crate) fn certainly_overlaps(&self, other: &Self) -> bool {
        self.contains(other, Self::eq) || other.contains(self, Self::eq)
    }

    fn contains(&self, other: &Self, equal: fn(&Self, &Self) -> bool) -> bool {
        if equal(self, other) {
            return true;
        }
        match other {
            Self::Field(parent, _) | Self::Index(parent, _) | Self::Dereference(parent) => {
                self.contains(parent, equal)
            }
            Self::Binding(_) | Self::Definition(_) => false,
        }
    }

    fn may_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Field(owner, field), Self::Field(other_owner, other_field)) => {
                field == other_field && owner.may_equal(other_owner)
            }
            (Self::Index(owner, index), Self::Index(other_owner, other_index)) => {
                owner.may_equal(other_owner) && !index.differs_from(other_index)
            }
            (Self::Dereference(owner), Self::Dereference(other_owner)) => {
                owner.may_equal(other_owner)
            }
            _ => self == other,
        }
    }

    fn is_stable(&self) -> bool {
        match self {
            Self::Binding(_) | Self::Definition(_) => true,
            Self::Field(owner, _) | Self::Dereference(owner) => owner.is_stable(),
            Self::Index(owner, index) => owner.is_stable() && index.is_stable(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum IndexKey {
    Place(PlaceKey),
    Integer(u64),
    String(String),
    Boolean(bool),
    Range(Option<Box<IndexKey>>, Option<Box<IndexKey>>, bool),
    Binary(BinaryOperator, Box<IndexKey>, Box<IndexKey>),
    Unary(UnaryOperator, Box<IndexKey>),
    Unknown(Span),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Offset<'k> {
    base: Option<&'k IndexKey>,
    amount: i128,
}

impl Offset<'_> {
    fn shifted(self, by: i128) -> Self {
        Self {
            amount: self.amount + by,
            ..self
        }
    }

    fn at_or_before(self, other: Self) -> bool {
        self.base == other.base && self.amount <= other.amount
    }
}

struct Interval<'k> {
    start: Offset<'k>,
    end: Option<Offset<'k>>,
}

impl IndexKey {
    fn differs_from(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::String(left), Self::String(right)) => left != right,
            (Self::Boolean(left), Self::Boolean(right)) => left != right,
            _ => match (self.interval(), other.interval()) {
                (Some(left), Some(right)) => left.is_disjoint_from(&right),
                _ => false,
            },
        }
    }

    fn is_stable(&self) -> bool {
        match self {
            Self::Place(place) => place.is_stable(),
            Self::Integer(_) | Self::String(_) | Self::Boolean(_) => true,
            Self::Range(start, end, _) => [start, end]
                .into_iter()
                .flatten()
                .all(|endpoint| endpoint.is_stable()),
            Self::Binary(_, left, right) => left.is_stable() && right.is_stable(),
            Self::Unary(_, operand) => operand.is_stable(),
            Self::Unknown(_) => false,
        }
    }

    fn offset(&self) -> Option<Offset<'_>> {
        if !self.is_stable() {
            return None;
        }
        Some(match self {
            Self::Integer(value) => Offset {
                base: None,
                amount: i128::from(*value),
            },
            Self::Binary(BinaryOperator::Addition, base, amount)
            | Self::Binary(BinaryOperator::Addition, amount, base)
                if let Self::Integer(value) = amount.as_ref() =>
            {
                Offset {
                    base: Some(base.as_ref()),
                    amount: i128::from(*value),
                }
            }
            Self::Binary(BinaryOperator::Subtraction, base, amount)
                if let Self::Integer(value) = amount.as_ref() =>
            {
                Offset {
                    base: Some(base.as_ref()),
                    amount: -i128::from(*value),
                }
            }
            Self::String(_) | Self::Boolean(_) | Self::Range(..) => return None,
            _ => Offset {
                base: Some(self),
                amount: 0,
            },
        })
    }

    fn interval(&self) -> Option<Interval<'_>> {
        match self {
            Self::Range(start, end, inclusive) => Some(Interval {
                start: match start {
                    Some(start) => start.offset()?,
                    None => Offset {
                        base: None,
                        amount: 0,
                    },
                },
                end: match end {
                    Some(end) => Some(end.offset()?.shifted(i128::from(*inclusive))),
                    None => None,
                },
            }),
            _ => {
                let at = self.offset()?;
                Some(Interval {
                    start: at,
                    end: Some(at.shifted(1)),
                })
            }
        }
    }
}

impl Interval<'_> {
    fn is_disjoint_from(&self, other: &Self) -> bool {
        let ends_before = |interval: &Self, later: &Self| {
            interval
                .end
                .is_some_and(|end| end.at_or_before(later.start))
        };
        ends_before(self, other) || ends_before(other, self)
    }
}

pub(crate) fn place_key(expression: &Expression) -> Option<PlaceKey> {
    Some(match expression.unwrap_parens() {
        Expression::Identifier { resolution, .. } => match resolution {
            IdentifierResolution::Binding(id) => PlaceKey::Binding(*id),
            IdentifierResolution::Definition { name, .. } => {
                PlaceKey::Definition(name.as_eco().clone())
            }
            IdentifierResolution::Method { method, .. } => {
                PlaceKey::Definition(method.to_string().into())
            }
            IdentifierResolution::Unresolved => return None,
        },
        Expression::DotAccess {
            expression, member, ..
        } => PlaceKey::Field(Box::new(place_key(expression)?), member.clone()),
        Expression::IndexedAccess {
            expression, index, ..
        } => PlaceKey::Index(
            Box::new(place_key(expression)?),
            Box::new(index_key(index)?),
        ),
        Expression::Unary {
            operator: UnaryOperator::Deref,
            expression,
            ..
        } => PlaceKey::Dereference(Box::new(place_key(expression)?)),
        _ => return None,
    })
}

fn index_key(expression: &Expression) -> Option<IndexKey> {
    Some(match expression.unwrap_parens() {
        Expression::Literal {
            literal: Literal::Integer { value, .. },
            ..
        } => IndexKey::Integer(*value),
        Expression::Literal {
            literal: Literal::String { value, .. },
            ..
        } => IndexKey::String(value.clone()),
        Expression::Literal {
            literal: Literal::Boolean(value),
            ..
        } => IndexKey::Boolean(*value),
        Expression::Range {
            start,
            end,
            inclusive,
            ..
        } => {
            let endpoint = |value: &Option<Box<Expression>>| match value {
                Some(value) => Some(Some(Box::new(index_key(value)?))),
                None => Some(None),
            };
            IndexKey::Range(endpoint(start)?, endpoint(end)?, *inclusive)
        }
        Expression::Binary {
            operator,
            left,
            right,
            ..
        } => IndexKey::Binary(
            *operator,
            Box::new(index_key(left)?),
            Box::new(index_key(right)?),
        ),
        Expression::Unary {
            operator,
            expression,
            ..
        } if *operator != UnaryOperator::Deref => {
            IndexKey::Unary(operator.clone(), Box::new(index_key(expression)?))
        }
        other => match place_key(other) {
            Some(place) => IndexKey::Place(place),
            None => IndexKey::Unknown(other.get_span()),
        },
    })
}

/// Reconstructed source text for a place expression. Indexes that are not
/// literals or identifiers render as `..` placeholders.
pub(crate) fn render_place(expression: &Expression) -> String {
    let expression = expression.unwrap_parens();
    match expression {
        Expression::Identifier { .. } => expression.get_var_name().unwrap_or_default(),
        Expression::DotAccess {
            expression: inner,
            member,
            ..
        } => format!("{}.{member}", render_place(inner.unwrap_parens())),
        Expression::IndexedAccess {
            expression: inner,
            index,
            ..
        } => format!(
            "{}[{}]",
            render_place(inner.unwrap_parens()),
            render_index(index.unwrap_parens())
        ),
        Expression::Unary {
            operator: UnaryOperator::Deref,
            expression: inner,
            ..
        } => format!("{}.*", render_place(inner.unwrap_parens())),
        Expression::Call { expression, .. } => {
            format!("{}()", render_place(expression.unwrap_parens()))
        }
        _ => String::new(),
    }
}

fn render_index(index: &Expression) -> String {
    match index {
        Expression::Range {
            start,
            end,
            inclusive,
            ..
        } => {
            let endpoint = |e: &Option<Box<Expression>>| match e {
                None => Some(String::new()),
                Some(e) => render_scalar(e.unwrap_parens()),
            };
            match (endpoint(start), endpoint(end)) {
                (Some(s), Some(e)) => {
                    format!("{s}{}{e}", if *inclusive { "..=" } else { ".." })
                }
                _ => "..".to_string(),
            }
        }
        other => render_scalar(other).unwrap_or_else(|| "..".to_string()),
    }
}

fn render_scalar(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Identifier { .. } => expression.get_var_name(),
        Expression::Literal { literal, .. } => match literal {
            Literal::Integer { value, text } => {
                Some(text.clone().unwrap_or_else(|| value.to_string()))
            }
            Literal::String { value, .. } => Some(format!("{value:?}")),
            Literal::Boolean(value) => Some(value.to_string()),
            _ => None,
        },
        _ => None,
    }
}
