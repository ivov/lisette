use syntax::ast::Span;
use syntax::types::Type;

#[derive(Clone)]
pub(crate) enum ValueSource {
    Place { name: String, ty: Type },
    Call { callee: Option<String>, span: Span },
    GoFieldCopy(diagnostics::infer::WriteContext),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LetMutability {
    NoFix,
    AddMut,
    RestoreWriteWithMut,
}

impl LetMutability {
    pub(crate) fn can_add_mut(self) -> bool {
        !matches!(self, Self::NoFix)
    }

    pub(crate) fn was_demoted(self) -> bool {
        matches!(self, Self::RestoreWriteWithMut)
    }
}

#[derive(Clone)]
pub(crate) struct LetInference {
    pub(crate) mutability: LetMutability,
    pub(crate) source: Option<ValueSource>,
    pub(crate) annotated: bool,
}

#[derive(Clone)]
pub(crate) struct LoopElementInference {
    pub(crate) collection: Option<String>,
    pub(crate) was_demoted: bool,
    pub(crate) reads: Vec<Span>,
    pub(crate) writes: Vec<Span>,
}

#[derive(Clone)]
pub(crate) enum BindingInference {
    Let(LetInference),
    LoopElement(LoopElementInference),
}

impl BindingInference {
    pub(crate) fn as_let(&self) -> Option<&LetInference> {
        match self {
            Self::Let(inference) => Some(inference),
            Self::LoopElement(_) => None,
        }
    }

    pub(crate) fn as_loop_element(&self) -> Option<&LoopElementInference> {
        match self {
            Self::LoopElement(inference) => Some(inference),
            Self::Let(_) => None,
        }
    }

    pub(crate) fn as_loop_element_mut(&mut self) -> Option<&mut LoopElementInference> {
        match self {
            Self::LoopElement(inference) => Some(inference),
            Self::Let(_) => None,
        }
    }
}
