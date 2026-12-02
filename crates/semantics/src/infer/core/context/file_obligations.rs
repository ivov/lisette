use crate::model::facts::deferred::StatementTailCheck;
use std::mem;
use syntax::ast::Span;
use syntax::program::ValueUseKey;
use syntax::types::Type;

#[derive(Debug, Clone)]
pub(crate) struct BranchArm {
    ty: Type,
    span: Span,
    /// The value uses that produce this arm's value.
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
pub(crate) enum ArmAgreement {
    NotCompared,
    Conflicting,
}

pub(crate) struct BranchSubsumption {
    pub(crate) result_ty: Type,
    pub(crate) arms: Vec<BranchArm>,
    pub(crate) arm_agreement: ArmAgreement,
}

pub(crate) struct SelectExhaustivenessCheck {
    pub(crate) result_ty: Type,
    pub(crate) span: Span,
}

#[derive(Default)]
pub(crate) struct FileObligations {
    pub(crate) branch_subsumptions: Vec<BranchSubsumption>,
    pub(crate) select_exhaustiveness: Vec<SelectExhaustivenessCheck>,
    pub(crate) statement_tails: Vec<StatementTailCheck>,
}

pub(crate) enum FileChecks {
    Collecting(FileObligations),
    Discharged,
}

impl Default for FileChecks {
    fn default() -> Self {
        Self::Collecting(FileObligations::default())
    }
}

impl FileChecks {
    pub(crate) fn pending_mut(&mut self) -> &mut FileObligations {
        match self {
            Self::Collecting(pending) => pending,
            Self::Discharged => panic!("cannot enqueue work after the file inference phase"),
        }
    }

    pub(crate) fn branches(&self) -> &[BranchSubsumption] {
        match self {
            Self::Collecting(pending) => &pending.branch_subsumptions,
            Self::Discharged => &[],
        }
    }

    pub(super) fn checkpoint(&self) -> Option<(usize, usize, usize)> {
        match self {
            Self::Collecting(pending) => Some((
                pending.branch_subsumptions.len(),
                pending.select_exhaustiveness.len(),
                pending.statement_tails.len(),
            )),
            Self::Discharged => None,
        }
    }

    pub(super) fn rollback(&mut self, checkpoint: Option<(usize, usize, usize)>) {
        if let Some((branches, selects, tails)) = checkpoint {
            let pending = self.pending_mut();
            pending.branch_subsumptions.truncate(branches);
            pending.select_exhaustiveness.truncate(selects);
            pending.statement_tails.truncate(tails);
        } else {
            *self = Self::Discharged;
        }
    }

    pub(crate) fn discharge(&mut self) -> FileObligations {
        match mem::replace(self, Self::Discharged) {
            Self::Collecting(pending) => pending,
            Self::Discharged => panic!("file obligations must be discharged exactly once"),
        }
    }
}
