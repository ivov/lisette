use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn param_needs_ordered_bound(param: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("param_needs_ordered_bound")
        .label(&span, format!("expected orderable, found `{}`", param))
        .help(format!(
            "Add the bound where `{param}` is declared: `<{param}: Ordered>`. \
             `{param}` is an unconstrained type parameter"
        ))
}

fn comparable_bound_list(parameters: &[String]) -> String {
    let bounds = parameters
        .iter()
        .map(|parameter| format!("{parameter}: Comparable"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("<{bounds}>")
}

fn declared_where(parameters: &[String]) -> String {
    match parameters {
        [one] => format!("where `{one}` is declared"),
        _ => "where they are declared".to_string(),
    }
}

pub fn param_needs_comparable_bound(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .infer_code("param_needs_comparable_bound")
        .label(&span, format!("`{ty}` cannot be compared with `==`"))
        .help(format!(
            "Add the bound {}: `{}`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn param_needs_comparable_bound_for_equals(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .infer_code("param_needs_comparable_bound")
        .label(&span, format!("`{ty}` cannot be compared"))
        .help(format!(
            "Add the bound {}: `{}`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn param_needs_comparable_bound_then_equals(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .infer_code("param_needs_comparable_bound")
        .label(&span, format!("`{ty}` cannot be compared with `==`"))
        .help(format!(
            "Add the bound {}: `{}`, then use `.equals()`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn type_outside_constraint(
    argument: &str,
    argument_is_parameter: bool,
    parameter: &str,
    function: &str,
    terms: &str,
    span: Span,
) -> LisetteDiagnostic {
    let label = if argument_is_parameter {
        format!("`{argument}` can be a type that `{function}` does not accept for `{parameter}`")
    } else {
        format!("`{function}` does not accept `{argument}` for `{parameter}`")
    };
    LisetteDiagnostic::error("Type not in Go constraint")
        .infer_code("type_outside_constraint")
        .label(&span, label)
        .help(format!(
            "Pass one of these types for `{parameter}`: {terms}. A `~` type also accepts a named \
             type whose underlying type it is"
        ))
}

pub fn not_orderable_bound(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Bound not satisfied")
        .infer_code("not_orderable_bound")
        .label(&span, "does not satisfy `cmp.Ordered`")
        .help(
            "Relax the bound or pass an orderable argument. The type parameter must be \
             `cmp.Ordered` but the argument is not orderable",
        )
}

pub struct EquatableFieldHint<'a> {
    pub type_name: &'a str,
    pub param_name: &'a str,
}

pub fn not_comparable_bound(
    reason: &str,
    hint: Option<EquatableFieldHint<'_>>,
    span: Span,
) -> LisetteDiagnostic {
    let help = match hint {
        Some(EquatableFieldHint {
            type_name,
            param_name,
        }) => format!(
            "Declare `{param_name}`'s bound as an interface holding \
             `fn equals(other: {param_name}) -> bool`, because `{type_name}` already has its own \
             `equals`. `Comparable` requires `==`, and {reason} cannot be compared with `==` in Go"
        ),
        None => format!(
            "If you own this bound, relax it, or accept the comparison as an explicit argument \
             instead. `Comparable` requires `==`, and {reason} cannot be compared with `==` in Go"
        ),
    };
    LisetteDiagnostic::error("Bound not satisfied")
        .infer_code("not_comparable_bound")
        .label(&span, "does not satisfy `Comparable`")
        .help(help)
}

pub fn bound_only_in_value_position(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{}` is a bound, not a value type", name))
        .infer_code("bound_only_in_value_position")
        .label(&span, "not allowed here")
        .help(format!(
            "Use `{}` only as a bound to constrain a generic parameter, e.g. `fn f<T: {}>(x: T)`",
            name, name
        ))
}

pub fn missing_bound_on_param(
    param_name: &str,
    required_bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    let short = required_bound.rsplit('.').next().unwrap_or(required_bound);
    LisetteDiagnostic::error("Missing bound on type parameter")
        .infer_code("missing_bound_on_param")
        .label(&span, format!("does not satisfy `{}`", short))
        .help(format!(
            "Add this bound to the enclosing function: `<{}: {}>`. \
             The parameter must be `{}` but the argument is unbounded",
            param_name, required_bound, required_bound
        ))
}

pub fn missing_transitive_bound(
    param_name: &str,
    required_bound: &str,
    referenced_type: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing bound on type parameter")
        .infer_code("missing_transitive_bound")
        .label(&span, format!("must satisfy `{required_bound}`"))
        .help(format!(
            "Add the bound: `{}: {}`. `{}` requires its type argument to satisfy `{}`",
            param_name, required_bound, referenced_type, required_bound
        ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceUse {
    Bound,
    Value,
}

pub fn unsupported_bound_argument(
    interface_name: &str,
    type_name: &str,
    interface_use: InterfaceUse,
    span: Span,
) -> LisetteDiagnostic {
    let help = match interface_use {
        InterfaceUse::Bound => format!(
            "Lisette does not yet support using `{}` where a generic requires `{}`",
            type_name, interface_name
        ),
        InterfaceUse::Value => format!(
            "Lisette does not yet support using `{}` as a `{}` value",
            type_name, interface_name
        ),
    };
    LisetteDiagnostic::error("Not supported yet")
        .infer_code("unsupported_bound_argument")
        .label(&span, "unsupported")
        .help(help)
}

pub fn unknown_in_bound_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Unknown` bound")
        .infer_code("unknown_in_bound_position")
        .label(&span, "invalid bound")
        .help("`Unknown` cannot constrain a generic")
}

pub fn non_comparable_map_key(key_ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    let mut chars = reason.chars();
    let reason = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect::<String>())
        .unwrap_or_default();
    LisetteDiagnostic::error("Invalid map key type")
        .infer_code("non_comparable_map_key")
        .label(&span, format!("`{}` is not comparable", key_ty))
        .help(format!(
            "Map keys must be comparable in Go. {} cannot be used as map keys.",
            reason
        ))
}

pub fn missing_map_key_bound(parameter: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing map key bound")
        .infer_code("missing_map_key_bound")
        .label(
            &span,
            format!("`{parameter}` reaches this map key without `Comparable`"),
        )
        .help(format!(
            "Add the bound where `{parameter}` is declared: `<{parameter}: Comparable>`. \
             Map keys must be comparable"
        ))
}
