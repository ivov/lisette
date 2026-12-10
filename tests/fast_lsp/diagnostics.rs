use lisette_lsp::protocol::*;

use crate::lsp_harness::TestClient;

const URI: &str = "file:///test.lis";

fn diagnostic_starting_with(source: &str, prefix: &str) -> Diagnostic {
    let mut client = TestClient::new();
    client.initialize();
    client.open(URI, source);
    let diagnostics = client.await_diagnostics();
    diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.starts_with(prefix))
        .cloned()
        .unwrap_or_else(|| panic!("no diagnostic starts with {prefix:?}: {diagnostics:#?}"))
}

#[test]
fn an_info_lint_reaches_the_client_as_information() {
    let source = "fn f() -> int {\n  return 1\n}\n\nfn main() {\n  let _ = f()\n}\n";

    let diagnostic = diagnostic_starting_with(source, "Redundant in tail position");

    assert_eq!(diagnostic.severity, Some(DiagnosticSeverity::INFORMATION));
}

#[test]
fn a_warning_reaches_the_client_with_its_label_capitalized_and_its_help() {
    let diagnostic = diagnostic_starting_with("fn main() {\n  let x = 1\n}\n", "Never used");

    assert_eq!(diagnostic.severity, Some(DiagnosticSeverity::WARNING));
    assert_eq!(
        diagnostic.message,
        "Never used · Use this variable or prefix it with an underscore: `_x`"
    );
}

#[test]
fn a_label_that_starts_with_a_name_keeps_its_case() {
    let source = "fn main() {\n  let mut x = 1\n  x = 2\n}\n";

    let diagnostic = diagnostic_starting_with(source, "`x` is assigned but never read");

    assert_eq!(diagnostic.severity, Some(DiagnosticSeverity::WARNING));
}

#[test]
fn a_long_expected_found_label_stays_on_one_line() {
    let source =
        "fn main() {\n  let pair: (Slice<string>, Slice<string>) = (1, 2)\n  let _ = pair\n}\n";

    let diagnostic = diagnostic_starting_with(source, "Expected `(Slice<string>");

    assert!(
        diagnostic
            .message
            .starts_with("Expected `(Slice<string>, Slice<string>)`, found `(int, int)` · "),
        "{}",
        diagnostic.message
    );
}

#[test]
fn a_diagnostic_with_two_labels_leads_with_its_message_and_relates_the_second_label() {
    let diagnostic = diagnostic_starting_with(
        "fn main() {\n  1\n}\n",
        "Mismatch between return type and return value",
    );

    let related = diagnostic
        .related_information
        .expect("the second label becomes related information");
    assert_eq!(related.len(), 1);
    assert_eq!(related[0]["message"], "has `()` as implicit return type");
    assert_eq!(related[0]["location"]["uri"], URI);
}

#[test]
fn a_multi_line_help_leads_with_the_message() {
    let source = "interface ReadWriter {\n  fn read() -> string\n  fn write() -> int\n}\n\nstruct File {}\n\nfn take(w: ReadWriter) {\n  let _ = w\n}\n\nfn main() {\n  take(File {})\n}\n";

    let diagnostic = diagnostic_starting_with(source, "`File` does not implement `ReadWriter`");

    assert!(
        diagnostic
            .message
            .starts_with("`File` does not implement `ReadWriter` · Two methods do not satisfy"),
        "{}",
        diagnostic.message
    );
}
