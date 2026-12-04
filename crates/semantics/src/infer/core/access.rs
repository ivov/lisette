use std::borrow::Cow;

use crate::infer::core::aliasing::PlaceKey;
use crate::infer::core::context::InferCtx;
use syntax::EcoString;
use syntax::ast::{BindingId, Expression, UnaryOperator};
use syntax::types::Type;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessOperation {
    Read,
    Store,
    Update,
    Borrow,
}

#[derive(Clone, Default)]
pub(crate) struct ResolvedAccess {
    pub(crate) place: Option<PlaceKey>,
    pub(crate) root: Option<(EcoString, Option<BindingId>)>,
    pub(crate) write: Writability,
    pub(crate) borrow_error: Option<&'static str>,
    pub(crate) restriction: Option<&'static str>,
    pub(crate) assignment_error: Option<&'static str>,
    pub(crate) temporary: bool,
    pub(crate) converted_slot: Option<ConvertedGoSlot>,
    pub(crate) converted_type: Option<Type>,
    pub(crate) through_reference: bool,
    pub(crate) map_element: bool,
    pub(crate) map_field: bool,
}

#[derive(Clone)]
pub(crate) enum GoSlotKind {
    Field,
    Variable,
}

impl GoSlotKind {
    pub(crate) fn noun(&self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Variable => "variable",
        }
    }
}

#[derive(Clone)]
pub(crate) struct ConvertedGoSlot {
    pub(crate) kind: GoSlotKind,
    pub(crate) name: EcoString,
}

#[derive(Clone, Default)]
pub(crate) enum Writability {
    Writable {
        binding: Option<String>,
    },
    ThroughReadOnly {
        governing: Type,
    },
    ImmutableBinding {
        name: String,
    },
    #[default]
    NotAPlace,
}

impl Writability {
    pub(crate) fn through(governing: Type) -> Self {
        if governing.is_writable() || governing.is_error() {
            Self::Writable { binding: None }
        } else {
            Self::ThroughReadOnly { governing }
        }
    }

    pub(crate) fn permits_write(&self) -> bool {
        matches!(self, Self::Writable { .. })
    }
}

impl InferCtx<'_> {
    pub(crate) fn access(&self, expression: &Expression) -> Cow<'_, ResolvedAccess> {
        self.resolved_access(expression).unwrap_or_else(|| {
            panic!("storage operand must have a resolved access: {expression:?}")
        })
    }

    pub(crate) fn resolved_access(
        &self,
        expression: &Expression,
    ) -> Option<Cow<'_, ResolvedAccess>> {
        let expression = expression.unwrap_parens();
        if let Some(access) = self.accesses.get(&expression.id()) {
            return Some(Cow::Borrowed(access));
        }
        let access = match expression {
            Expression::Identifier { .. }
            | Expression::DotAccess { .. }
            | Expression::IndexedAccess { .. }
            | Expression::Unary {
                operator: UnaryOperator::Deref,
                ..
            } => return None,
            Expression::Call { .. } | Expression::StructCall { .. } => ResolvedAccess {
                temporary: true,
                assignment_error: Some(if matches!(expression, Expression::Call { .. }) {
                    "function call result"
                } else {
                    "struct literal"
                }),
                ..ResolvedAccess::default()
            },
            _ => ResolvedAccess {
                borrow_error: Some(match expression {
                    Expression::Literal { .. } => "literal",
                    Expression::Binary { .. } => "binary expression",
                    Expression::If { .. } | Expression::IfLet { .. } => "conditional expression",
                    Expression::Match { .. } => "match expression",
                    Expression::Block { .. } => "block expression",
                    Expression::Lambda { .. } => "lambda",
                    Expression::Tuple { .. } => "tuple",
                    Expression::Range { .. } => "range expression",
                    _ => "expression",
                }),
                assignment_error: matches!(expression, Expression::Tuple { .. })
                    .then_some("tuple literal"),
                ..ResolvedAccess::default()
            },
        };
        Some(Cow::Owned(access))
    }

    pub(crate) fn place_key(&self, expression: &Expression) -> Option<PlaceKey> {
        self.accesses
            .get(&expression.unwrap_parens().id())?
            .place
            .clone()
    }

    pub(crate) fn place_root_name(&self, expression: &Expression) -> Option<String> {
        self.accesses
            .get(&expression.unwrap_parens().id())?
            .root
            .as_ref()
            .map(|(name, _)| name.to_string())
    }
}
