use std::fmt::Debug;
use std::iter;

use rustc_hash::FxHashMap;
use semantics::Store;
use syntax::ast::{Expression, Span};
use syntax::lex::Lexer;
use syntax::parse::Parser;

use super::pipeline::{InferredTestFile, TEST_FILE_ID, infer_test_file};

pub fn checker_output(source: &str) -> String {
    let lex_result = Lexer::new(source, TEST_FILE_ID).lex();
    assert!(!lex_result.failed(), "{:?}", lex_result.errors);
    let parse_result = Parser::new(lex_result.tokens, source).parse();
    assert!(!parse_result.has_errors(), "{:?}", parse_result.errors);

    let InferredTestFile { store, state } = infer_test_file(source, parse_result.ast, &[]);
    let facts = semantics::report_obligations_and_split_facts(
        state.facts,
        &store,
        &state.sink,
        semantics::ObligationReport::Skip,
    );
    let items = &store
        .get_file(TEST_FILE_ID)
        .expect("inferred test file must remain in the store")
        .items;
    let printer = Printer::new(source, items, &store);

    let mut out = String::new();

    let mut types = Vec::new();
    for item in items {
        walk(item, &mut |expression| {
            types.push(format!(
                "{} {} : {}",
                printer.span(&expression.get_span()),
                printer.excerpt(&expression.get_span()),
                expression
                    .value_type()
                    .map_or_else(|| "no type".to_string(), |ty| ty.to_string())
            ));
        });
    }
    printer.section(&mut out, "types", types);

    let checked = facts.checked_bodies().clone().publish().debug_lines();
    printer.section(&mut out, "checked", checked);

    let bindings = facts
        .bindings()
        .values()
        .map(|binding| {
            let hides = binding
                .hides
                .and_then(|id| facts.bindings().get(&id))
                .map(|hidden| printer.span(&hidden.span));
            format!(
                "{} {} kind={:?} used={} mutation={:?} origin={:?} shadows={:?} hides={hides:?}",
                printer.span(&binding.span),
                binding.name,
                binding.kind,
                binding.used,
                binding.mutation,
                binding.origin,
                binding.shadows,
            )
        })
        .collect();
    printer.section(&mut out, "bindings", bindings);

    printer.debug_section(&mut out, "usages", facts.usages().in_file(TEST_FILE_ID));
    printer.debug_section(&mut out, "dead_code", facts.dead_code());
    printer.debug_section(&mut out, "overused_references", facts.overused_references());
    printer.debug_section(
        &mut out,
        "always_failing_try_blocks",
        facts.always_failing_try_blocks(),
    );
    printer.debug_section(
        &mut out,
        "expression_only_fstrings",
        facts.expression_only_fstrings(),
    );
    printer.debug_section(
        &mut out,
        "redundant_pipeline_placeholders",
        facts.redundant_pipeline_placeholders(),
    );
    printer.debug_section(
        &mut out,
        "parenthesized_conditions",
        facts.parenthesized_conditions(),
    );
    printer.debug_section(&mut out, "unprefixed_fstrings", facts.unprefixed_fstrings());
    printer.debug_section(
        &mut out,
        "interface_satisfied_methods",
        facts
            .interface_satisfied_methods()
            .iter()
            .flat_map(|(package, methods)| {
                methods.iter().flat_map(move |(method, satisfactions)| {
                    satisfactions
                        .impl_type_names()
                        .map(move |impl_type| (package, method, impl_type))
                })
            }),
    );
    printer.debug_section(
        &mut out,
        "suggested_names",
        facts
            .suggested_names()
            .iter()
            .flat_map(|(scope, names)| names.iter().map(move |name| (scope, name))),
    );
    printer.debug_section(&mut out, "pattern_error_spans", facts.pattern_error_spans());
    printer.debug_section(
        &mut out,
        "interface_pattern_positions",
        facts.pattern_positions().interfaces(),
    );
    printer.debug_section(&mut out, "rejected_binaries", facts.rejected_binaries());
    printer.debug_section(&mut out, "function_spans", facts.function_spans());
    printer.debug_section(
        &mut out,
        "files_with_unspellable_types",
        facts.files_with_unspellable_types(),
    );
    printer.debug_section(
        &mut out,
        "lambdas_in_go_function_slots",
        facts.lambdas_in_go_function_slots(),
    );

    let diagnostics = state
        .sink
        .into_diagnostics()
        .iter()
        .map(|diagnostic| {
            format!(
                "{} {:?} {}",
                printer.offset(diagnostic.primary_offset()),
                diagnostic.code_str(),
                diagnostic.plain_message()
            )
        })
        .collect();
    printer.section(&mut out, "diagnostics", diagnostics);

    out
}

fn walk<'a>(expression: &'a Expression, visit: &mut impl FnMut(&'a Expression)) {
    visit(expression);
    for child in expression.children() {
        walk(child, visit);
    }
}

struct Printer<'a> {
    source: &'a str,
    store: &'a Store,
    line_starts: Vec<usize>,
    expressions: FxHashMap<String, String>,
}

impl<'a> Printer<'a> {
    fn new(source: &'a str, items: &[Expression], store: &'a Store) -> Self {
        let line_starts = iter::once(0)
            .chain(source.match_indices('\n').map(|(index, _)| index + 1))
            .collect();
        let mut printer = Self {
            source,
            store,
            line_starts,
            expressions: FxHashMap::default(),
        };
        let mut expressions = FxHashMap::default();
        for item in items {
            walk(item, &mut |expression| {
                expressions.insert(
                    format!("{:?}", expression.id()),
                    printer.span(&expression.get_span()),
                );
            });
        }
        printer.expressions = expressions;
        printer
    }

    fn offset(&self, offset: usize) -> String {
        let line = self.line_starts.partition_point(|start| *start <= offset);
        let column = offset - self.line_starts[line - 1] + 1;
        format!("{line}:{column}")
    }

    fn span(&self, span: &Span) -> String {
        if span.file_id != TEST_FILE_ID {
            let name = self
                .store
                .get_file(span.file_id)
                .map_or("unknown", |file| file.name.as_str());
            return format!("@{name}");
        }
        format!(
            "@{}+{}",
            self.offset(span.byte_offset as usize),
            span.byte_length
        )
    }

    fn excerpt(&self, span: &Span) -> String {
        if span.file_id != TEST_FILE_ID {
            return String::new();
        }
        let start = span.byte_offset as usize;
        let end = (start + span.byte_length as usize).min(self.source.len());
        let text = self.source[start..end].lines().next().unwrap_or("");
        let mut short: String = text.chars().take(40).collect();
        if short.len() < text.len() || text.len() < end - start {
            short.push_str("...");
        }
        format!("`{short}`")
    }

    fn section(&self, out: &mut String, name: &str, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        let mut lines: Vec<String> = lines.iter().map(|line| self.normalize(line)).collect();
        lines.sort_by_key(|line| natural_key(line));
        out.push_str(&format!("== {name}\n"));
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
    }

    fn debug_section<T: Debug>(
        &self,
        out: &mut String,
        name: &str,
        entries: impl IntoIterator<Item = T>,
    ) {
        let lines = entries
            .into_iter()
            .map(|entry| format!("{entry:?}"))
            .collect();
        self.section(out, name, lines);
    }

    fn normalize(&self, line: &str) -> String {
        let line = self.replace_spans(line);
        let line = self.replace_expression_ids(&line);
        let line = replace_numbered(&line, '#');
        replace_numbered(&line, '?')
    }

    fn replace_spans(&self, line: &str) -> String {
        const OPEN: &str = "Span { ";
        let mut out = String::new();
        let mut rest = line;
        while let Some(start) = rest.find("Span { file_id: ") {
            out.push_str(&rest[..start]);
            let after = &rest[start..];
            let end = after
                .find('}')
                .expect("a span debug form ends with a brace");
            let numbers: Vec<u32> = after[OPEN.len()..end]
                .split(',')
                .map(|field| {
                    field
                        .rsplit(':')
                        .next()
                        .expect("a span field has a value")
                        .trim()
                        .parse()
                        .expect("a span field is a number")
                })
                .collect();
            out.push_str(&self.span(&Span::new(numbers[0], numbers[1], numbers[2])));
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        out
    }

    fn replace_expression_ids(&self, line: &str) -> String {
        const OPEN: &str = "ExpressionId(";
        let mut out = String::new();
        let mut rest = line;
        while let Some(start) = rest.find(OPEN) {
            out.push_str(&rest[..start]);
            let after = &rest[start..];
            let end = after
                .find(')')
                .expect("an expression id debug form ends with a paren");
            let id = &after[..=end];
            match self.expressions.get(id) {
                Some(span) => out.push_str(span),
                None => out.push_str("@generated"),
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        out
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum KeyPart {
    Number(u64),
    Text(String),
}

fn natural_key(line: &str) -> Vec<KeyPart> {
    let mut parts = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        let digits = c.is_ascii_digit();
        let mut run = String::new();
        while let Some(&next) = chars.peek()
            && next.is_ascii_digit() == digits
        {
            run.push(next);
            chars.next();
        }
        parts.push(match run.parse() {
            Ok(number) if digits => KeyPart::Number(number),
            _ => KeyPart::Text(run),
        });
    }
    parts
}

fn replace_numbered(line: &str, marker: char) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == marker && chars.peek().is_some_and(char::is_ascii_digit) {
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
            out.push('_');
        }
    }
    out
}
