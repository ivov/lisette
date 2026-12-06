use diagnostics::{LisetteDiagnostic, LocalSink};
use syntax::ast::Span;

#[track_caller]
pub(crate) fn report_internal_error(sink: &LocalSink, span: Option<&Span>, detail: &str) {
    if cfg!(debug_assertions) {
        panic!("internal error: {detail}");
    }
    sink.push(LisetteDiagnostic::internal_error(detail, span));
}
