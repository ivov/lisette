use diagnostics::{Fix, LisetteDiagnostic, apply_fixes, drop_fixes_that_change_comments};
use syntax::{
    lex::{Lexer, sorted_comment_texts},
    parse::Parser,
};

use super::pipeline::{InferredTestFile, TEST_FILE_ID, infer_test_file};

pub fn lint(source: &str) -> Vec<LisetteDiagnostic> {
    lint_with_go_typedefs(source, &[])
}

pub fn lint_with_go_typedefs(source: &str, typedefs: &[(&str, &str)]) -> Vec<LisetteDiagnostic> {
    let lex_result = Lexer::new(source, TEST_FILE_ID).lex();
    if lex_result.failed() {
        panic!("Lexing failed in lint test: {:?}", lex_result.errors);
    }

    let parse_result = Parser::new(lex_result.tokens, source).parse();
    if parse_result.has_errors() {
        panic!("Parsing failed in lint test: {:?}", parse_result.errors);
    }

    let typedefs: Vec<_> = typedefs
        .iter()
        .map(|(name, source)| (name.to_string(), source.to_string()))
        .collect();
    let InferredTestFile { store, state } = infer_test_file(source, parse_result.ast, &typedefs);
    let inference_checkpoint = state.sink.checkpoint();
    let facts = semantics::report_obligations_and_split_facts(
        state.facts,
        &store,
        &state.sink,
        semantics::ObligationReport::Report,
    );

    semantics::run_inspection(&store, &facts, &state.sink, semantics::LintMode::Run);

    // Deferred inference errors surface when the facts settle, after the
    // checkpoint, mixed in with the error-severity lint diagnostics the tests assert on.
    let deferred_codes = [
        "infer.statement_as_tail",
        "infer.type_not_inferred",
        "infer.missing_type_argument",
    ];
    let (inference_diagnostics, pass_diagnostics) =
        state.sink.into_diagnostics_since(inference_checkpoint);
    let mut diagnostics: Vec<LisetteDiagnostic> = inference_diagnostics
        .into_iter()
        .filter(|diagnostic| !diagnostic.is_error())
        .collect();
    diagnostics.extend(pass_diagnostics.into_iter().filter(|diagnostic| {
        !diagnostic.is_error()
            || !diagnostic
                .code_str()
                .is_some_and(|code| deferred_codes.contains(&code))
    }));
    drop_fixes_that_change_comments(&mut diagnostics, |_| Some(source));
    diagnostics
}

pub fn apply_infer_fixes(source: &str) -> String {
    let result = super::infer::infer(source);
    let fixes: Vec<&Fix> = result
        .errors
        .iter()
        .filter_map(LisetteDiagnostic::suggested_fix)
        .collect();
    assert!(!fixes.is_empty(), "expected at least one fix");
    apply_fixes(source, fixes).source
}

const MAX_FIX_PASSES: usize = 10;

pub fn apply_lint_fixes(source: &str) -> String {
    let checked = super::infer::infer(source);
    if !checked.errors.is_empty() {
        panic!(
            "Fix test input does not check:\n{source}\nerrors: {:?}",
            checked.errors
        );
    }

    let mut current = source.to_string();
    for _ in 0..MAX_FIX_PASSES {
        let fixed = apply_lint_fixes_once(&current);
        if fixed == current {
            return fixed;
        }
        current = fixed;
    }
    panic!("Fixes did not reach a stable result after {MAX_FIX_PASSES} passes:\n{current}");
}

fn apply_lint_fixes_once(source: &str) -> String {
    let lints = lint(source);
    let fixes: Vec<&Fix> = lints
        .iter()
        .filter_map(LisetteDiagnostic::suggested_fix)
        .collect();
    if fixes.is_empty() {
        return source.to_string();
    }
    let fixed = apply_fixes(source, fixes).source;

    let reparsed = syntax::build_ast(&fixed, TEST_FILE_ID);
    if !reparsed.errors.is_empty() {
        panic!(
            "Applied fix produced source that no longer parses:\n{fixed}\nerrors: {:?}",
            reparsed.errors
        );
    }

    let rechecked = super::infer::infer(&fixed);
    if !rechecked.errors.is_empty() {
        panic!(
            "Applied fix produced source that no longer checks:\n{fixed}\nerrors: {:?}",
            rechecked.errors
        );
    }

    let comments_before = sorted_comment_texts(source);
    let comments_after = sorted_comment_texts(&fixed);
    if comments_before != comments_after {
        panic!(
            "Applied fix changed the comments:\n{source}\n=== fixed ===\n{fixed}\nbefore: {comments_before:?}\nafter: {comments_after:?}"
        );
    }
    fixed
}

pub fn assert_fixes_keep_comments(source: &str) {
    let mut trailing = Vec::new();
    let mut leading = Vec::new();
    for (index, line) in source.lines().enumerate() {
        if line.trim().is_empty() {
            trailing.push(line.to_string());
            leading.push(line.to_string());
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        trailing.push(format!("{line} // trailing {index}"));
        leading.push(format!("{indent}// leading {index}"));
        leading.push(line.to_string());
    }
    apply_lint_fixes(&(trailing.join("\n") + "\n"));
    apply_lint_fixes(&(leading.join("\n") + "\n"));
}
