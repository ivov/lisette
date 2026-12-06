use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn arg_count_mismatch(
    expected: &[Type],
    actual: &[Type],
    type_parameter_names: &[String],
    is_constructor: bool,
    variant_hint: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let expected_str = if !type_parameter_names.is_empty() {
        type_parameter_names.join(", ")
    } else {
        expected
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let actual_str = actual
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let expected_count = expected.len();
    let actual_count = actual.len();
    let expected_word = if expected_count == 1 {
        "argument"
    } else {
        "arguments"
    };
    let actual_word = if actual_count == 1 {
        "argument"
    } else {
        "arguments"
    };

    LisetteDiagnostic::error("Wrong argument count")
        .infer_code("arg_count_mismatch")
        .expected_found_label(
            &span,
            &format!("({expected_str})"),
            &format!("({actual_str})"),
        )
        .help(format!(
            "This {} expects {} {} but received {} {}{}",
            if is_constructor {
                "constructor"
            } else {
                "function"
            },
            expected_count,
            expected_word,
            actual_count,
            actual_word,
            variant_hint
                .map(|variant| format!(". Did you mean `{variant}`?"))
                .unwrap_or_default()
        ))
}

pub fn tuple_element_count_mismatch(
    pattern_arity: usize,
    expected_arity: usize,
    span: Span,
) -> LisetteDiagnostic {
    let expected_word = if expected_arity == 1 {
        "element"
    } else {
        "elements"
    };
    let actual_word = if pattern_arity == 1 {
        "element"
    } else {
        "elements"
    };
    LisetteDiagnostic::error("Tuple size mismatch")
        .infer_code("tuple_element_count_mismatch")
        .label(
            &span,
            format!(
                "expected {} {}, found {} {}",
                expected_arity, expected_word, pattern_arity, actual_word
            ),
        )
        .help("Adjust the pattern to match the number of elements in the tuple.")
}

pub fn test_function_not_callable(span: Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is a test, not a callable function"))
        .infer_code("test_function_not_callable")
        .label(&span, "a `#[test]` function cannot be called or used as a value")
        .help(
            "Move shared logic into a separate function. A `#[test]` function is an entry point run by `lis test`",
        )
}

pub fn assert_without_test_context(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`assert` outside a test")
        .infer_code("assert_without_test_context")
        .label(&span, "no test context is in scope here")
        .help(
            "`assert` is only valid inside a `#[test]` function or a function that takes a `t: TestContext` parameter",
        )
}

pub fn not_callable(
    ty: &Type,
    names_type: bool,
    arg_name: Option<&str>,
    has_underlying_type: bool,
    span: Span,
) -> LisetteDiagnostic {
    let type_name = ty.display_name().map(|name| name.to_string());
    let is_conversion_target = has_underlying_type || ty.as_simple().is_some();

    let help = if names_type && is_conversion_target {
        let subject = arg_name.unwrap_or("value");
        format!(
            "Use `{} as {}` to convert between types",
            subject,
            type_name.unwrap_or_default()
        )
    } else {
        "Only functions can be called with `()`".to_string()
    };

    let label = if names_type {
        format!("`{}` is a type", ty)
    } else {
        format!("expected function, found `{}`", ty)
    };

    LisetteDiagnostic::error("Not callable")
        .infer_code("not_callable")
        .label(&span, label)
        .help(help)
}

pub fn type_conversion_arity(
    type_name: &str,
    actual_count: usize,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Wrong argument count")
        .infer_code("type_conversion_arity")
        .label(
            &span,
            format!("expected 1 argument, found {}", actual_count),
        )
        .help(format!(
            "Type conversion `{}(value)` takes exactly one argument, the value to convert",
            type_name
        ))
}

pub fn go_builtin_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot use `{name}` as a value"))
        .infer_code("go_builtin_value")
        .label(&span, format!("`{name}` must be called directly"))
        .help(format!("Use a closure instead: `|a, b| {name}(a, b)`"))
}

pub fn spread_into_go_builtin(name: &str, span: Span) -> LisetteDiagnostic {
    let go_function = if name == "min" { "Min" } else { "Max" };
    LisetteDiagnostic::error(format!("Cannot spread a slice into `{name}`"))
        .infer_code("spread_into_go_builtin")
        .label(&span, format!("`{name}` takes a fixed list of arguments"))
        .help(format!(
            "Use `slices.{go_function}` from `import \"go:slices\"`, or a loop"
        ))
}

pub fn invalid_main_signature(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid main signature")
        .infer_code("invalid_main_signature")
        .label(
            &span,
            "`main` must have no parameters, no return type and no type parameters, and must not be `pub`",
        )
        .help(
            "Use `fn main() { ... }`. To handle errors, use `match` or `if let` \
             inside main instead of returning `Result`.",
        )
}

pub fn missing_main_function(display_path: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{display_path}` has no `main` function"))
        .infer_code("missing_main_function")
        .file_location(display_path)
        .help(
            "Add `fn main() { ... }` at the top level of the file. A program starts at `main`, \
             and a method named `main` does not count",
        )
}

pub fn variadic_param_not_last(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variadic parameter must be last")
        .infer_code("variadic_param_not_last")
        .label(&span, "a `VarArgs<T>` must be the last function parameter")
        .help("Move this `VarArgs<T>` parameter to the end of the parameter list")
}

pub fn variadic_type_not_allowed(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variadic type not allowed here")
        .infer_code("variadic_type_not_allowed")
        .label(
            &span,
            "`VarArgs<T>` is only valid as a function's final parameter",
        )
        .help("Use `Slice<T>` to hold a collection of values")
}

pub fn array_new_takes_no_arguments(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array.new` takes no value arguments")
        .infer_code("array_new_takes_no_arguments")
        .label(&span, format!("found {actual} argument(s)"))
        .help("The element type and length are type arguments: `Array.new<int, 3>()`")
}

pub fn array_from_takes_one_argument(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array.from` takes exactly one value argument")
        .infer_code("array_from_takes_one_argument")
        .label(&span, format!("found {actual} argument(s)"))
        .help("Pass the source slice: `Array.from<int, 3>(xs)`")
}

pub fn spread_on_non_variadic(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid spread argument")
        .infer_code("spread_on_non_variadic")
        .label(&span, "this function does not accept variadic arguments")
        .help("Only functions with a `VarArgs<T>` parameter accept a `xs...` spread")
}

pub fn range_to_for_variadic(span: Span, var_name: Option<&str>) -> LisetteDiagnostic {
    let suggestion = match var_name {
        Some(name) => format!("Use postfix: `{}...`", name),
        None => "Use postfix `...` for variadic spread".to_string(),
    };
    LisetteDiagnostic::error("Invalid range argument")
        .infer_code("range_to_for_variadic")
        .label(&span, "this is a range, not a spread")
        .help(suggestion)
}
