use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;
use syntax::package_id::strip_go_prefix;
use syntax::types::SimpleKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintfOperand {
    Verb { modifiers: String, verb: char },
    StarWidth,
    StarPrecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintfClass {
    Integer,
    Float,
    Complex,
    Boolean,
    String,
}

impl PrintfClass {
    pub fn of(kind: SimpleKind) -> Option<PrintfClass> {
        Some(match kind {
            SimpleKind::Int
            | SimpleKind::Int8
            | SimpleKind::Int16
            | SimpleKind::Int32
            | SimpleKind::Int64
            | SimpleKind::Uint
            | SimpleKind::Uint8
            | SimpleKind::Uint16
            | SimpleKind::Uint32
            | SimpleKind::Uint64
            | SimpleKind::Uintptr => PrintfClass::Integer,
            SimpleKind::Float32 | SimpleKind::Float64 => PrintfClass::Float,
            SimpleKind::Complex64 | SimpleKind::Complex128 => PrintfClass::Complex,
            SimpleKind::Bool => PrintfClass::Boolean,
            SimpleKind::String => PrintfClass::String,
            SimpleKind::Unit => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            PrintfClass::Integer => "an integer",
            PrintfClass::Float => "a float",
            PrintfClass::Complex => "a complex number",
            PrintfClass::Boolean => "a boolean",
            PrintfClass::String => "a string",
        }
    }

    fn suggested_verb(self) -> char {
        match self {
            PrintfClass::Integer => 'd',
            PrintfClass::Float | PrintfClass::Complex => 'f',
            PrintfClass::Boolean => 't',
            PrintfClass::String => 's',
        }
    }
}

fn printf_classes_phrase(accepted: &[PrintfClass]) -> String {
    match accepted {
        [] => "a pointer".to_string(),
        [only] => only.name().to_string(),
        [first, second] => format!("{} or {}", first.name(), second.name()),
        [leading @ .., last] => {
            let listed: Vec<&str> = leading.iter().map(|class| class.name()).collect();
            format!("{}, or {}", listed.join(", "), last.name())
        }
    }
}

pub fn printf_verb_type_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    verb: char,
    accepted: &[PrintfClass],
    argument: SimpleKind,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let type_name = argument.leaf_name();
    let needs = printf_classes_phrase(accepted);
    let suggestion = PrintfClass::of(argument).map_or('v', PrintfClass::suggested_verb);

    LisetteDiagnostic::warn("Format verb mismatch")
        .lint(Lint::printf)
        .label(span, format!("`{type_name}` argument for `%{verb}`"))
        .help(format!(
            "Use `%{suggestion}`, or convert the argument. `{display_package}.{function}` formats `%{verb}`, which needs {needs}, but the argument has type `{type_name}`"
        ))
}

pub fn printf_star_type_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    precision: bool,
    argument: SimpleKind,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let type_name = argument.leaf_name();
    let part = if precision { "precision" } else { "width" };

    LisetteDiagnostic::warn(format!("Format {part} mismatch"))
        .lint(Lint::printf)
        .label(span, format!("`{type_name}` argument for the `*` {part}"))
        .help(format!(
            "Use a fixed {part}, or convert the argument. `{display_package}.{function}` takes the `*` {part} from an argument of type `{type_name}`, but a {part} must be an integer"
        ))
}

pub fn printf_non_constant_format(
    span: &Span,
    package: &str,
    function: &str,
    argument: &str,
    suggestion: &str,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);

    LisetteDiagnostic::warn("Non-constant format string")
        .lint(Lint::printf)
        .label(span, "not constant")
        .help(format!(
            "Write `{suggestion}` to print `{argument}` as plain text. `{display_package}.{function}` reads a `%` in `{argument}` as a verb"
        ))
}

fn printf_verb_text(verb: char) -> String {
    if verb.is_control() {
        verb.escape_default().to_string()
    } else {
        verb.to_string()
    }
}

pub fn printf_verb_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    operands: &[PrintfOperand],
    supplied: usize,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let only_verbs = operands
        .iter()
        .all(|operand| matches!(operand, PrintfOperand::Verb { .. }));
    let operand_word = match (only_verbs, operands.len()) {
        (true, 1) => "verb",
        (true, _) => "verbs",
        (false, 1) => "operand",
        (false, _) => "operands",
    };
    let arguments = match supplied {
        0 => "no argument".to_string(),
        1 => "1 argument".to_string(),
        count => format!("{count} arguments"),
    };
    let listed: Vec<String> = operands
        .iter()
        .map(|operand| match operand {
            PrintfOperand::Verb { verb, .. } => format!("`{}`", printf_verb_text(*verb)),
            PrintfOperand::StarWidth | PrintfOperand::StarPrecision => "`*`".to_string(),
        })
        .collect();
    let listed = match listed.as_slice() {
        [] => String::new(),
        [only] => format!(" {only}"),
        _ => format!(" ({})", listed.join(", ")),
    };
    let label = format!("{} {operand_word}{listed}, {arguments}", operands.len());

    let display_function = format!("`{display_package}.{function}`");
    match operands.get(supplied) {
        Some(unmatched) => {
            let (cause, repair) = match unmatched {
                PrintfOperand::Verb { modifiers, verb } => {
                    let verb = printf_verb_text(*verb);
                    (
                        format!(
                            "{display_function} reads `%{modifiers}{verb}` as the verb `{verb}` and finds no argument, so it will print `%!{verb}(MISSING)`"
                        ),
                        "Add an argument, or write `%%` to print a percent sign".to_string(),
                    )
                }
                PrintfOperand::StarWidth | PrintfOperand::StarPrecision => {
                    let (part, marker) = if matches!(unmatched, PrintfOperand::StarWidth) {
                        ("width", "BADWIDTH")
                    } else {
                        ("precision", "BADPREC")
                    };
                    (
                        format!(
                            "{display_function} finds no argument for the `*` {part}, so it will print `%!({marker})`"
                        ),
                        format!("Add the {part} argument, or write a fixed {part}"),
                    )
                }
            };
            LisetteDiagnostic::warn("Format argument count mismatch")
                .lint(Lint::printf)
                .label(span, label)
                .help(format!("{repair}. {cause}"))
        }
        None => {
            let (extras, repair) = if supplied == operands.len() + 1 {
                (
                    "the extra argument, so it will print",
                    "Add a verb, or remove the extra argument",
                )
            } else {
                (
                    "the extra arguments, so they will print",
                    "Add verbs, or remove the extra arguments",
                )
            };
            LisetteDiagnostic::warn("Format argument count mismatch")
                .lint(Lint::printf)
                .label(span, label)
                .help(format!(
                    "{repair}. {display_function} finds no verb for {extras} as `%!(EXTRA ...)` at the end of the output"
                ))
        }
    }
}
