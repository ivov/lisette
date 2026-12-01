use super::helpers::span_text;
use crate::passes::walk::NodeCtx;
use diagnostics::lint::{PrintfClass, PrintfOperand};
use diagnostics::{Edit, Fix};
use std::{iter, str};
use syntax::ast::Expression;
use syntax::constant::{self, Value};
use syntax::types::{SimpleKind, Type};

/// (package_id, function_name, index of the format-string argument)
const PRINTF_TARGETS: &[(&str, &str, usize)] = &[
    ("go:fmt", "Appendf", 1),
    ("go:fmt", "Errorf", 0),
    ("go:fmt", "Fprintf", 1),
    ("go:fmt", "Printf", 0),
    ("go:fmt", "Sprintf", 0),
    ("go:log", "Fatalf", 0),
    ("go:log", "Panicf", 0),
    ("go:log", "Printf", 0),
];

pub fn check_printf_verb_mismatch(expression: &Expression, ctx: &NodeCtx) {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        span,
        ..
    } = expression
    else {
        return;
    };

    if spread.is_some() {
        return;
    }

    let Expression::DotAccess {
        expression: namespace,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };

    let namespace_ty = namespace.get_type();
    let Some(package_id) = namespace_ty.as_import_namespace() else {
        return;
    };

    let Some((_, function, format_index)) = PRINTF_TARGETS
        .iter()
        .find(|(package, function, _)| package_id == *package && member.as_str() == *function)
    else {
        return;
    };

    let Some(format_argument) = args.get(*format_index) else {
        return;
    };
    let supplied = args.len() - format_index - 1;

    let Some(Value::String(runtime_format)) = constant::value_of(format_argument, ctx) else {
        if supplied == 0 {
            check_non_constant_format(expression, callee, args, package_id, function, ctx);
        }
        return;
    };
    let Some(operands) = format_operands(&runtime_format) else {
        return;
    };

    if operands.len() == supplied {
        check_operand_types(
            &operands,
            &args[format_index + 1..],
            package_id,
            function,
            ctx,
        );
        return;
    }

    ctx.sink.push(diagnostics::lint::printf_verb_mismatch(
        span, package_id, function, &operands, supplied,
    ));
}

fn check_non_constant_format(
    call: &Expression,
    callee: &Expression,
    args: &[Expression],
    package_id: &str,
    function: &str,
    ctx: &NodeCtx,
) {
    let Some(format_argument) = args.last() else {
        return;
    };
    if !ctx
        .store
        .unaliased(&format_argument.get_type())
        .into_type()
        .is_string()
    {
        return;
    }
    let Some(texts) = iter::once(callee)
        .chain(args)
        .map(|expression| span_text(ctx.source(), expression))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let [callee_text, leading_texts @ .., argument_text] = texts.as_slice() else {
        return;
    };
    let replacement = format!("\"%s\", {argument_text}");
    let arguments = leading_texts
        .iter()
        .copied()
        .chain([replacement.as_str()])
        .collect::<Vec<_>>()
        .join(", ");
    let suggestion = format!("{callee_text}({arguments})");
    let format_span = format_argument.get_span();
    let diagnostic = diagnostics::lint::printf_non_constant_format(
        &format_span,
        package_id,
        function,
        argument_text,
        &suggestion,
    );
    let diagnostic = if call.is_piped_call() {
        diagnostic
    } else {
        diagnostic.with_fix(Fix::new(
            format!("Replace with `{suggestion}`"),
            Edit::replacement(format_span, replacement),
        ))
    };
    ctx.sink.push(diagnostic);
}

const VERB_CLASSES: &[(char, &[PrintfClass])] = {
    use PrintfClass::{Boolean, Complex, Float, Integer, String};
    &[
        ('v', &[Integer, Float, Complex, Boolean, String]),
        ('s', &[String]),
        ('q', &[Integer, String]),
        ('d', &[Integer]),
        ('b', &[Integer, Float, Complex]),
        ('o', &[Integer]),
        ('O', &[Integer]),
        ('x', &[Integer, Float, Complex, String]),
        ('X', &[Integer, Float, Complex, String]),
        ('c', &[Integer]),
        ('U', &[Integer]),
        ('e', &[Float, Complex]),
        ('E', &[Float, Complex]),
        ('f', &[Float, Complex]),
        ('F', &[Float, Complex]),
        ('g', &[Float, Complex]),
        ('G', &[Float, Complex]),
        ('t', &[Boolean]),
        ('p', &[]),
    ]
};

fn check_operand_types(
    operands: &[PrintfOperand],
    arguments: &[Expression],
    package_id: &str,
    function: &str,
    ctx: &NodeCtx,
) {
    for (operand, argument) in operands.iter().zip(arguments) {
        match operand {
            PrintfOperand::Verb { verb, .. } => {
                let Some((_, accepted)) = VERB_CLASSES.iter().find(|(known, _)| known == verb)
                else {
                    continue;
                };
                let Some((kind, class)) = primitive_class(argument) else {
                    continue;
                };
                if accepted.contains(&class) {
                    continue;
                }
                ctx.sink.push(diagnostics::lint::printf_verb_type_mismatch(
                    &argument.get_span(),
                    package_id,
                    function,
                    *verb,
                    accepted,
                    kind,
                ));
            }
            PrintfOperand::StarWidth | PrintfOperand::StarPrecision => {
                let Some((kind, class)) = primitive_class(argument) else {
                    continue;
                };
                if class == PrintfClass::Integer {
                    continue;
                }
                ctx.sink.push(diagnostics::lint::printf_star_type_mismatch(
                    &argument.get_span(),
                    package_id,
                    function,
                    matches!(operand, PrintfOperand::StarPrecision),
                    kind,
                ));
            }
        }
    }
}

fn primitive_class(argument: &Expression) -> Option<(SimpleKind, PrintfClass)> {
    let Type::Simple(kind) = argument.get_type() else {
        return None;
    };
    Some((kind, PrintfClass::of(kind)?))
}

/// The parts of `format` that consume an argument, or `None` for an explicit
/// argument index or a verbless directive, neither of which this check models.
fn format_operands(format: &[u8]) -> Option<Vec<PrintfOperand>> {
    let mut operands = Vec::new();
    let mut cursor = 0;

    while cursor < format.len() {
        if format[cursor] != b'%' {
            cursor += 1;
            continue;
        }
        cursor += 1;
        let modifiers_start = cursor;

        while matches!(format.get(cursor), Some(b'+' | b'-' | b'#' | b' ' | b'0')) {
            cursor += 1;
        }

        if format.get(cursor) == Some(&b'[') {
            return None;
        }
        if format.get(cursor) == Some(&b'*') {
            operands.push(PrintfOperand::StarWidth);
            cursor += 1;
        } else {
            while matches!(format.get(cursor), Some(b'0'..=b'9')) {
                cursor += 1;
            }
        }

        if format.get(cursor) == Some(&b'.') {
            cursor += 1;
            if format.get(cursor) == Some(&b'[') {
                return None;
            }
            if format.get(cursor) == Some(&b'*') {
                operands.push(PrintfOperand::StarPrecision);
                cursor += 1;
            } else {
                while matches!(format.get(cursor), Some(b'0'..=b'9')) {
                    cursor += 1;
                }
            }
        }

        if format.get(cursor) == Some(&b'[') {
            return None;
        }

        let modifiers = &format[modifiers_start..cursor];
        // A `%` verb consumes nothing, but a `*` before it still takes one.
        let (verb, width) = read_verb(format.get(cursor..)?)?;
        cursor += width;
        if verb != '%' {
            operands.push(PrintfOperand::Verb {
                modifiers: String::from_utf8_lossy(modifiers).into_owned(),
                verb,
            });
        }
    }

    Some(operands)
}

/// The verb at the start of `tail` and its byte length, as `fmt` reads it.
fn read_verb(tail: &[u8]) -> Option<(char, usize)> {
    let first = *tail.first()?;
    if first < 0x80 {
        return Some((first as char, 1));
    }
    for width in 2..=4 {
        if let Some(sequence) = tail.get(..width)
            && let Ok(text) = str::from_utf8(sequence)
            && let Some(verb) = text.chars().next()
        {
            return Some((verb, width));
        }
    }
    Some((char::REPLACEMENT_CHARACTER, 1))
}
