use std::cell::RefCell;
use std::collections::HashSet;

use syntax::ParseError;
use syntax::ast::Span;
use syntax::types::ErrorReported;

use crate::LisetteDiagnostic;
use crate::infer::internal_error;

#[derive(Debug, Default)]
pub struct LocalSink {
    diagnostics: RefCell<Vec<LisetteDiagnostic>>,
    delayed_errors: RefCell<Vec<String>>,
}

#[derive(Debug)]
pub struct DiagnosticCheckpoint {
    diagnostics: usize,
    delayed_errors: usize,
}

impl LocalSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, diagnostic: LisetteDiagnostic) {
        self.diagnostics.borrow_mut().push(diagnostic);
    }

    pub fn report(&self, diagnostic: LisetteDiagnostic) -> ErrorReported {
        debug_assert!(
            diagnostic.is_error(),
            "only an error can stand for an error type"
        );
        self.push(diagnostic);
        ErrorReported::unchecked()
    }

    pub fn delay_error(&self, detail: &str) -> ErrorReported {
        self.delayed_errors.borrow_mut().push(detail.to_string());
        ErrorReported::unchecked()
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.borrow().iter().any(|d| d.is_error())
    }

    pub fn any(&self, predicate: impl FnMut(&LisetteDiagnostic) -> bool) -> bool {
        self.diagnostics.borrow().iter().any(predicate)
    }

    pub fn error_label_points(&self) -> Vec<(u32, usize)> {
        self.diagnostics
            .borrow()
            .iter()
            .filter(|d| d.is_error())
            .flat_map(LisetteDiagnostic::label_points)
            .collect()
    }

    pub fn error_label_spans(&self, file_id: u32) -> Vec<Span> {
        self.diagnostics
            .borrow()
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .flat_map(LisetteDiagnostic::label_spans)
            .filter(|span| span.file_id == file_id)
            .collect()
    }

    pub fn checkpoint(&self) -> DiagnosticCheckpoint {
        DiagnosticCheckpoint {
            diagnostics: self.diagnostics.borrow().len(),
            delayed_errors: self.delayed_errors.borrow().len(),
        }
    }

    pub fn into_diagnostics(self) -> Vec<LisetteDiagnostic> {
        without_repeats(self.into_checked_diagnostics())
    }

    pub fn into_diagnostics_since(
        self,
        checkpoint: DiagnosticCheckpoint,
    ) -> (Vec<LisetteDiagnostic>, Vec<LisetteDiagnostic>) {
        let mut before = self.into_checked_diagnostics();
        let since = before.split_off(checkpoint.diagnostics);
        (without_repeats(before), without_repeats(since))
    }

    fn into_checked_diagnostics(self) -> Vec<LisetteDiagnostic> {
        let mut diagnostics = self.diagnostics.into_inner();
        let delayed_errors = self.delayed_errors.into_inner();
        if !diagnostics.iter().any(LisetteDiagnostic::is_error)
            && let Some(detail) = delayed_errors.first()
        {
            if cfg!(debug_assertions) {
                panic!("internal error: {detail}");
            }
            diagnostics.push(internal_error(detail, None));
        }
        diagnostics
    }

    pub fn rollback(&self, checkpoint: DiagnosticCheckpoint) {
        self.diagnostics
            .borrow_mut()
            .truncate(checkpoint.diagnostics);
        self.delayed_errors
            .borrow_mut()
            .truncate(checkpoint.delayed_errors);
    }

    pub fn drop_reports_repeated_since(&self, checkpoint: DiagnosticCheckpoint) {
        let mut diagnostics = self.diagnostics.borrow_mut();
        let since = diagnostics.split_off(checkpoint.diagnostics);
        for diagnostic in since {
            if !diagnostics
                .iter()
                .any(|earlier| earlier.reports_same_as(&diagnostic))
            {
                diagnostics.push(diagnostic);
            }
        }
    }

    pub fn has_code_since(&self, checkpoint: DiagnosticCheckpoint, code: &str) -> bool {
        self.diagnostics.borrow()[checkpoint.diagnostics..]
            .iter()
            .any(|diagnostic| diagnostic.code_str() == Some(code))
    }

    pub fn drop_code_since(&self, checkpoint: &DiagnosticCheckpoint, code: &str) {
        let mut diagnostics = self.diagnostics.borrow_mut();
        let since = diagnostics.split_off(checkpoint.diagnostics);
        diagnostics.extend(
            since
                .into_iter()
                .filter(|diagnostic| diagnostic.code_str() != Some(code)),
        );
    }

    pub fn has_errors_since(&self, checkpoint: &DiagnosticCheckpoint) -> bool {
        self.diagnostics.borrow()[checkpoint.diagnostics..]
            .iter()
            .any(LisetteDiagnostic::is_error)
    }

    pub fn error_since(&self, checkpoint: &DiagnosticCheckpoint) -> Option<ErrorReported> {
        self.has_errors_since(checkpoint)
            .then(ErrorReported::unchecked)
    }

    pub fn has_changed_since(&self, checkpoint: DiagnosticCheckpoint) -> bool {
        self.diagnostics.borrow().len() != checkpoint.diagnostics
    }

    pub fn extend(&self, diagnostics: impl IntoIterator<Item = LisetteDiagnostic>) {
        self.diagnostics.borrow_mut().extend(diagnostics);
    }

    pub fn extend_parse_errors(&self, errors: Vec<ParseError>) {
        let diagnostics = errors.into_iter().map(LisetteDiagnostic::from);
        self.diagnostics.borrow_mut().extend(diagnostics);
    }

    pub fn absorb(&self, sinks: Vec<LocalSink>) {
        let mut all = Vec::new();
        for sink in sinks {
            all.extend(without_repeats(sink.diagnostics.into_inner()));
            self.delayed_errors
                .borrow_mut()
                .extend(sink.delayed_errors.into_inner());
        }
        all.sort_by(LisetteDiagnostic::sort_key);
        self.extend(without_repeats(all));
    }
}

fn without_repeats(diagnostics: Vec<LisetteDiagnostic>) -> Vec<LisetteDiagnostic> {
    let is_first: Vec<bool> = {
        let mut seen = HashSet::with_capacity(diagnostics.len());
        diagnostics
            .iter()
            .map(|diagnostic| seen.insert(diagnostic))
            .collect()
    };
    diagnostics
        .into_iter()
        .zip(is_first)
        .filter_map(|(diagnostic, is_first)| is_first.then_some(diagnostic))
        .collect()
}
