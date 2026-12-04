use crate::model::facts::obligations::StatementTailObligation;
use std::mem;
use syntax::ast::Span;
use syntax::program::ValueUseKey;
use syntax::types::Type;

#[derive(Debug, Clone)]
pub(crate) struct BranchArm {
    ty: Type,
    span: Span,
    values: Vec<ValueUseKey>,
}

impl BranchArm {
    pub(crate) fn new(slot: &Type, span: Span, values: Vec<ValueUseKey>) -> Self {
        Self {
            ty: slot.clone(),
            span,
            values,
        }
    }

    pub(crate) fn ty(&self) -> &Type {
        &self.ty
    }

    pub(crate) fn span(&self) -> Span {
        self.span
    }

    pub(crate) fn values(&self) -> &[ValueUseKey] {
        &self.values
    }
}

#[derive(Clone, Copy)]
pub(crate) enum BranchObligationReason {
    PendingResultType,
    NoCommonType,
}

pub(crate) struct BranchObligation {
    pub(crate) result_ty: Type,
    pub(crate) arms: Vec<BranchArm>,
    pub(crate) reason: BranchObligationReason,
}

pub(crate) struct SelectExhaustivenessObligation {
    pub(crate) result_ty: Type,
    pub(crate) span: Span,
}

pub(crate) struct MapReadObligation {
    pub(crate) collection: Type,
    pub(crate) receiver: syntax::EcoString,
    pub(crate) span: Span,
    pub(crate) bounds: Vec<(syntax::EcoString, Vec<Type>)>,
}

#[derive(Default)]
pub(crate) struct FileObligations {
    pub(crate) branch_obligations: Vec<BranchObligation>,
    pub(crate) select_exhaustiveness: Vec<SelectExhaustivenessObligation>,
    pub(crate) statement_tails: Vec<StatementTailObligation>,
    pub(crate) map_reads: Vec<MapReadObligation>,
}

pub(crate) enum FileObligationState {
    Collecting(FileObligations),
    Discharged,
}

impl Default for FileObligationState {
    fn default() -> Self {
        Self::Collecting(FileObligations::default())
    }
}

impl FileObligationState {
    pub(crate) fn obligations_mut(&mut self) -> &mut FileObligations {
        match self {
            Self::Collecting(obligations) => obligations,
            Self::Discharged => panic!("cannot enqueue work after the file inference phase"),
        }
    }

    pub(crate) fn branches(&self) -> &[BranchObligation] {
        match self {
            Self::Collecting(obligations) => &obligations.branch_obligations,
            Self::Discharged => &[],
        }
    }

    pub(super) fn checkpoint(&self) -> Option<(usize, usize, usize, usize)> {
        match self {
            Self::Collecting(obligations) => Some((
                obligations.branch_obligations.len(),
                obligations.select_exhaustiveness.len(),
                obligations.statement_tails.len(),
                obligations.map_reads.len(),
            )),
            Self::Discharged => None,
        }
    }

    pub(super) fn rollback(&mut self, checkpoint: Option<(usize, usize, usize, usize)>) {
        if let Some((branches, selects, tails, map_reads)) = checkpoint {
            let obligations = self.obligations_mut();
            obligations.branch_obligations.truncate(branches);
            obligations.select_exhaustiveness.truncate(selects);
            obligations.statement_tails.truncate(tails);
            obligations.map_reads.truncate(map_reads);
        } else {
            *self = Self::Discharged;
        }
    }

    pub(crate) fn discharge(&mut self) -> FileObligations {
        match mem::replace(self, Self::Discharged) {
            Self::Collecting(obligations) => obligations,
            Self::Discharged => panic!("file obligations must be discharged exactly once"),
        }
    }
}
