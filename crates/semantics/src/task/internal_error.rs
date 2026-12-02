use diagnostics::LocalSink;
use syntax::ast::Span;

#[track_caller]
pub(crate) fn report_internal_error(sink: &LocalSink, span: Option<&Span>, detail: &str) {
    if cfg!(debug_assertions) {
        panic!("internal error: {detail}");
    }
    sink.push(diagnostics::infer::internal_error(detail, span));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "internal error: a fact is missing")]
    fn internal_error_panics_in_debug_builds() {
        report_internal_error(&LocalSink::new(), None, "a fact is missing");
    }
}
