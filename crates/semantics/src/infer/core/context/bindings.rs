use diagnostics::infer::Callee;
use syntax::ast::Span;
use syntax::types::Type;

#[derive(Clone)]
pub(crate) enum ValueSource {
    Place { name: String, ty: Type },
    Call { callee: Option<Callee>, span: Span },
    GoFieldCopy(diagnostics::infer::WriteContext),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LetMutFix {
    NoFix,
    AddMut,
    RestoreWriteWithMut,
}

impl LetMutFix {
    pub(crate) fn can_add_mut(self) -> bool {
        !matches!(self, Self::NoFix)
    }

    pub(crate) fn was_demoted(self) -> bool {
        matches!(self, Self::RestoreWriteWithMut)
    }
}

#[derive(Clone)]
pub(crate) struct LetMutFacts {
    pub(crate) mutability: LetMutFix,
    pub(crate) source: Option<ValueSource>,
    pub(crate) annotated: bool,
}

#[derive(Clone)]
pub(crate) struct LoopElementMutFacts {
    pub(crate) collection: Option<String>,
    pub(crate) was_demoted: bool,
    pub(crate) reads: Vec<Span>,
    pub(crate) writes: Vec<Span>,
}

#[derive(Clone)]
pub(crate) enum BindingMutFacts {
    Let(LetMutFacts),
    LoopElement(LoopElementMutFacts),
}

impl BindingMutFacts {
    pub(crate) fn as_let(&self) -> Option<&LetMutFacts> {
        match self {
            Self::Let(inference) => Some(inference),
            Self::LoopElement(_) => None,
        }
    }

    pub(crate) fn as_loop_element(&self) -> Option<&LoopElementMutFacts> {
        match self {
            Self::LoopElement(inference) => Some(inference),
            Self::Let(_) => None,
        }
    }

    pub(crate) fn as_loop_element_mut(&mut self) -> Option<&mut LoopElementMutFacts> {
        match self {
            Self::LoopElement(inference) => Some(inference),
            Self::Let(_) => None,
        }
    }
}
