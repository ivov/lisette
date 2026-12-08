use crate::LisetteDiagnostic;
use syntax::ast::Span;

const UNNAMABLE_GO_TYPE: &str = "unnamable_go_type";
const TYPE_WITHOUT_GO_FORM: &str = "type_without_go_form";

pub fn is_unspellable_type(diagnostic: &LisetteDiagnostic) -> bool {
    diagnostic.has_code("emit", UNNAMABLE_GO_TYPE)
        || diagnostic.has_code("emit", TYPE_WITHOUT_GO_FORM)
}

pub fn go_name_collision(
    go_name: &str,
    first: &Span,
    second: &Span,
    rest: &[Span],
    detail: Option<&str>,
) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error(format!("Go name collision on `{}`", go_name));
    for (index, span) in [first, second].into_iter().chain(rest).enumerate() {
        let label = format!("becomes `{}` in Go", go_name);
        diagnostic = if index == 0 {
            diagnostic.primary_label(span, label)
        } else {
            diagnostic.label(span, label)
        };
    }
    let mut help = format!(
        "Rename all but one. These declarations all become `{}` in generated Go, \
         but Go requires package-level names to be distinct.",
        go_name
    );
    if let Some(detail) = detail {
        help.push(' ');
        help.push_str(detail);
    }
    diagnostic.emit_code("go_name_collision").help(help)
}

pub fn reserved_go_prefix(name: &str, prefix: &str, span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved Go name prefix")
        .emit_code("reserved_go_prefix")
        .primary_label(span, "uses a reserved prefix")
        .help(format!(
            "Rename the declaration. `{}` starts with `{}`, which is reserved for \
             compiler-generated code.",
            name, prefix
        ))
}

pub fn reserved_go_method(
    source: &str,
    interface: &str,
    method: &str,
    span: &Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved Go method name")
        .emit_code("reserved_go_method")
        .primary_label(span, format!("converts `{source}` to `{interface}`"))
        .help(format!(
            "`{interface}` requires `{method}`, which is reserved for compiler-generated code. \
             Convert `{source}` to an interface without this method"
        ))
}

pub fn unnamable_go_type(go_type: &str, span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private Go type in a typed position")
        .emit_code(UNNAMABLE_GO_TYPE)
        .primary_label(
            span,
            format!("the Go code for this needs the type `{go_type}`"),
        )
        .help(
            "Only its own Go package can name this type. Bind the value with `let`, \
             pass it to a call, or call its methods, so that Go infers the type",
        )
}

pub fn type_without_go_form(what: &str, span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Internal compiler error")
        .emit_code(TYPE_WITHOUT_GO_FORM)
        .primary_label(
            span,
            format!("the Go code for this needs the Go type of {what}"),
        )
        .help("The checker should have rejected this program. Please report it as a bug")
}

pub fn reserved_go_qualifier(name: &str, span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved Go name")
        .emit_code("reserved_go_qualifier")
        .primary_label(span, "reserved for generated imports")
        .help(format!(
            "Rename the type. `{}` is the qualifier of a Go package that generated \
             code may import implicitly.",
            name
        ))
}
