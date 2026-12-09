use syntax::build_ast;

#[test]
fn inserted_semicolon_reads_as_end_of_line() {
    let source = "fn foo(a: int, b: int) -> int { a + b }\nfn main() {\n  let x = foo([]int(1), 2)\n  let y = 3\n}\n";
    let labels: Vec<String> = build_ast(source, 0)
        .errors
        .into_iter()
        .flat_map(|error| error.labels)
        .map(|(_, label)| label)
        .collect();
    assert!(
        labels
            .iter()
            .any(|label| label == "expected expression, found end of line"),
        "{labels:?}"
    );
    assert!(!labels.iter().any(|label| label.contains("Semicolon")));
}
