use crate::LisetteDiagnostic;
use crate::text::english_list;
use syntax::ast::{Annotation, Span};
use syntax::types::Type;

pub fn integer_in_type_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Integer in type position")
        .infer_code("integer_in_type_position")
        .label(&span, "expected a type, found an integer literal")
        .help("Integer literals are not valid type arguments.")
}

pub fn type_param_with_args(type_arg_count: usize, span: Span) -> LisetteDiagnostic {
    let noun = if type_arg_count == 1 {
        "type argument"
    } else {
        "type arguments"
    };

    LisetteDiagnostic::error("Invalid type argument")
        .infer_code("type_param_with_args")
        .label(&span, "type is not parameterized")
        .help(format!("Remove {}", noun))
}

pub fn type_arg_on_non_generic(type_arg_count: usize, span: Span) -> LisetteDiagnostic {
    let noun = if type_arg_count == 1 {
        "type argument"
    } else {
        "type arguments"
    };

    LisetteDiagnostic::error("Unexpected type arguments")
        .infer_code("type_arg_on_non_generic")
        .label(&span, "accepts no type arguments")
        .help(format!("Remove the {} from this call", noun))
}

pub fn type_arg_count_mismatch(
    expected_generic_params: &[String],
    actual_type_args: &[Annotation],
    actual_types: &[Type],
    span: Span,
) -> LisetteDiagnostic {
    let expected: Vec<Type> = expected_generic_params
        .iter()
        .map(|param| Type::parameter(param.as_str().into()))
        .collect();

    let expected_str = expected
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let actual_str = actual_types
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let expected_count = expected.len();
    let actual_count = actual_types.len();
    let expected_word = if expected_count == 1 {
        "type parameter"
    } else {
        "type parameters"
    };
    let actual_word = if actual_count == 1 {
        "type parameter"
    } else {
        "type parameters"
    };

    let generics_span =
        if let (Some(first), Some(last)) = (actual_type_args.first(), actual_type_args.last()) {
            let first_span = first.get_span();
            let last_span = last.get_span();
            Span::new(
                first_span.file_id,
                first_span.byte_offset.saturating_sub(1),
                (last_span.byte_offset + last_span.byte_length + 1)
                    .saturating_sub(first_span.byte_offset.saturating_sub(1)),
            )
        } else {
            span
        };

    LisetteDiagnostic::error("Wrong type argument count")
        .infer_code("type_arg_count_mismatch")
        .label(&generics_span, {
            if actual_types.iter().any(Type::is_error) {
                let noun = if actual_count == 1 {
                    "type argument"
                } else {
                    "type arguments"
                };
                format!(
                    "expected `<{}>`, found {} {}",
                    expected_str, actual_count, noun
                )
            } else {
                format!("expected `<{}>`, found `<{}>`", expected_str, actual_str)
            }
        })
        .help(format!(
            "This type expects {} {} but received {} {}",
            expected_count, expected_word, actual_count, actual_word
        ))
}

pub fn unknown_iterable_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .infer_code("type_not_inferred")
        .label(&span, "cannot be inferred")
        .help("Add a type annotation to the iterable expression")
}

pub fn type_must_be_known(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .infer_code("type_not_inferred")
        .label(&span, "cannot be inferred")
        .help("Add a type annotation to help the compiler infer the type")
}

pub fn closure_not_inferred(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .infer_code("type_not_inferred")
        .label(&span, "cannot be inferred")
        .help("Nothing gives the types of this closure. Add a type to each parameter, for example `|x: int, y: int| x * y`, or call the closure")
}

pub fn uninferred_binding(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .infer_code("type_not_inferred")
        .label(&span, "cannot be inferred")
        .help(format!(
            "Add a type annotation. For example: `let {}: Slice<int> = ...`",
            name
        ))
}

pub fn unconstrained_type_param(
    param_name: &str,
    example: &str,
    in_signature: bool,
    span: Span,
) -> LisetteDiagnostic {
    let (label, help) = if in_signature {
        (
            format!("nothing here determines `{param_name}`"),
            format!("Supply the type argument explicitly: `{example}`"),
        )
    } else {
        (
            format!("`{param_name}` is not used in a parameter or return type"),
            format!(
                "Use `{param_name}` in a parameter or return type, or supply it explicitly: \
                 `{example}`. `{param_name}` can never be inferred from a call"
            ),
        )
    };
    LisetteDiagnostic::error("Unconstrained type parameter")
        .infer_code("unconstrained_type_param")
        .label(&span, label)
        .help(help)
}

pub fn growing_declaration_type_argument(
    parameter_name: &str,
    type_argument: &Type,
    target_type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Infinitely growing type dependency")
        .infer_code("instantiation_cycle")
        .label(&span, format!("`{parameter_name}` occurs inside `{type_argument}` in this recursive type dependency"))
        .help(format!("Break the recursive type dependency or keep its type arguments unchanged. It requires `{target_type_name}` at ever-larger type arguments"))
}

pub fn growing_call_type_argument(
    parameter_name: &str,
    type_argument: &Type,
    target_function_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Growing type argument")
        .infer_code("instantiation_cycle")
        .label(
            &span,
            format!(
                "`{}` becomes `{}` in this recursive call",
                parameter_name, type_argument
            ),
        )
        .help(format!(
            "Keep type arguments fixed across recursive calls. Each recursive call would need a new version of `{}` at a larger type, so compilation would never finish",
            target_function_name
        ))
}

pub fn missing_type_argument(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing type argument")
        .infer_code("missing_type_argument")
        .label(&span, "expected type argument")
        .help("Supply a type argument for the call, e.g. `Channel.new<int>()`")
}

pub fn uninferable_generic_reference(
    function: &str,
    params: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let quoted: Vec<String> = params.iter().map(|param| format!("`{param}`")).collect();
    let joined = english_list(&quoted);
    let noun = if params.len() == 1 {
        "type parameter"
    } else {
        "type parameters"
    };
    LisetteDiagnostic::error("Cannot infer type argument")
        .infer_code("uninferable_generic_reference")
        .label(
            &span,
            format!("cannot infer {joined} for `{function}` used as a value"),
        )
        .help(format!(
            "Give `{function}` a signature that uses {joined}, or remove the unused {noun}. A generic function used as a value cannot have its type arguments inferred."
        ))
}

pub fn cannot_infer_struct_type_argument(
    struct_name: &str,
    param_name: &str,
    bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer type argument")
        .infer_code("cannot_infer_struct_type_argument")
        .label(
            &span,
            format!("cannot infer `{param_name}` (bound by `{bound}`) for `{struct_name}`"),
        )
        .help(format!(
            "Annotate the binding so the type argument is known, e.g. `let x: {struct_name}<T> = ...`, where `T` satisfies `{bound}`"
        ))
}

pub fn cannot_infer_bounded_function_reference(
    function_name: &str,
    param_name: &str,
    bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer type argument")
        .infer_code("cannot_infer_bounded_function_reference")
        .label(
            &span,
            format!(
                "cannot infer `{param_name}` (bound by `{bound}`) for `{function_name}` used as a value"
            ),
        )
        .help(format!(
            "Use `{function_name}` in a way that determines `{param_name}`, or call it directly. The type argument would default to `any`, which does not satisfy `{bound}`."
        ))
}

pub fn empty_slice_no_element_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the element type of this empty slice")
        .infer_code("empty_slice_no_element_type")
        .label(&span, "`[]` needs an element type from context")
        .help(
            "Annotate the enclosing binding, e.g. `let xs: Slice<int> = []`, or write `Slice.new<int>()`",
        )
}
