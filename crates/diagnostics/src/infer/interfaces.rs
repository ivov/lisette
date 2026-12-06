use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::{FunctionParameter, Type, TypeKind};

pub fn stringer_signature_mismatch(method_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved method signature")
        .infer_code("stringer_signature_mismatch")
        .label(
            &span,
            format!("`{}` must have signature `(self) -> string`", method_name),
        )
        .help(format!(
            "Change the signature to `(self) -> string`, or rename the method. `{}` is reserved for the Go `fmt.Stringer` (or `fmt.GoStringer`) interface and is auto-emitted by Lisette",
            method_name
        ))
}

#[derive(Debug, Clone)]
pub struct InterfaceViolation {
    pub interface_name: String,
    pub parent_of: Option<String>,
    pub methods: Vec<InterfaceMethodViolation>,
}

#[derive(Debug, Clone)]
pub enum InterfaceMethodViolation {
    Missing(MissingMethod),
    Incompatible {
        name: String,
        expected: Type,
        actual: Type,
        impl_span: Option<Span>,
        through_type_parameter: bool,
    },
}

#[derive(Debug, Clone)]
pub struct MissingMethod {
    pub name: String,
    pub signature: Type,
    pub private_candidate: Option<String>,
    pub private_to_package: Option<String>,
}

pub fn sealed_interface(
    interface_name: &str,
    type_name: &str,
    is_go_type: bool,
    span: Span,
) -> LisetteDiagnostic {
    let help = if is_go_type {
        format!(
            "`{type_name}` is a Go type, but Lisette cannot match its Go signatures to the method \
             of `{interface_name}` that only Go code in its own module can declare. If Go accepts \
             `{type_name}` here, Lisette does not support that pairing yet."
        )
    } else {
        format!(
            "Satisfy `{interface_name}` by embedding it, or by embedding a Go type that implements \
             it. `{interface_name}` has a method that only Go code in its own module can declare."
        )
    };
    LisetteDiagnostic::error(format!(
        "`{type_name}` cannot implement the sealed interface `{interface_name}`"
    ))
    .infer_code("sealed_interface")
    .label(
        &span,
        format!("`{interface_name}` is sealed and cannot be implemented here"),
    )
    .help(help)
}

struct LabelledMethod<'a> {
    interface: &'a str,
    name: &'a str,
    span: Span,
    expected: &'a Type,
    actual: &'a Type,
}

fn labelled_methods<'a>(
    violations: &'a [InterfaceViolation],
    file_id: u32,
) -> Option<Vec<LabelledMethod<'a>>> {
    let mut methods = Vec::new();
    for violation in violations {
        for method in &violation.methods {
            let InterfaceMethodViolation::Incompatible {
                name,
                expected,
                actual,
                impl_span,
                ..
            } = method
            else {
                return None;
            };
            let span = (*impl_span)?;
            if span.file_id != file_id {
                return None;
            }
            methods.push(LabelledMethod {
                interface: &violation.interface_name,
                name,
                span,
                expected,
                actual,
            });
        }
    }
    (!methods.is_empty() && methods.len() <= 2).then_some(methods)
}

fn ordinal(index: usize) -> String {
    match index {
        0 => "first".to_string(),
        1 => "second".to_string(),
        2 => "third".to_string(),
        3 => "fourth".to_string(),
        4 => "fifth".to_string(),
        other => format!("{}th", other + 1),
    }
}

fn count_word(count: usize) -> String {
    match count {
        1 => "One".to_string(),
        2 => "Two".to_string(),
        3 => "Three".to_string(),
        4 => "Four".to_string(),
        5 => "Five".to_string(),
        6 => "Six".to_string(),
        7 => "Seven".to_string(),
        8 => "Eight".to_string(),
        9 => "Nine".to_string(),
        other => other.to_string(),
    }
}

fn change_sentence(method: &LabelledMethod<'_>) -> String {
    let (TypeKind::Function(expected), TypeKind::Function(actual)) =
        (method.expected.kind(), method.actual.kind())
    else {
        return format!("Change `{}` to `{}`", method.name, method.expected);
    };

    if expected.params.len() != actual.params.len() {
        let plural = if expected.params.len() == 1 { "" } else { "s" };
        return format!(
            "`{}` requires `{}` to take {} parameter{}, not {}",
            method.interface,
            method.name,
            expected.params.len(),
            plural,
            actual.params.len()
        );
    }

    let diverged: Vec<usize> = expected
        .params
        .iter()
        .zip(&actual.params)
        .enumerate()
        .filter(|(_, (expected, actual))| expected.ty != actual.ty)
        .map(|(index, _)| index)
        .collect();
    let return_diverged = expected.return_type != actual.return_type;

    match (diverged.as_slice(), return_diverged) {
        ([], true) => format!(
            "Change `{}` to return `{}`",
            method.name, expected.return_type
        ),
        ([index], false) => {
            let parameter = expected.params[*index].name.as_ref().map_or_else(
                || format!("{} parameter", ordinal(*index)),
                |name| format!("`{}` parameter", name),
            );
            let expected_ty = &expected.params[*index].ty;
            let actual_ty = &actual.params[*index].ty;
            if expected_ty.demoted() == actual_ty.demoted() {
                format!(
                    "Change the {} of `{}` to `{}`, or require `{}` in `{}`",
                    parameter, method.name, expected_ty, actual_ty, method.interface
                )
            } else {
                format!(
                    "Change the {} of `{}` to `{}`",
                    parameter, method.name, expected_ty
                )
            }
        }
        _ => format!("Change `{}` to `{}`", method.name, method.expected),
    }
}

fn declaration(name: &str, signature: &Type, receiver: Option<&str>) -> String {
    let TypeKind::Function(function) = signature.kind() else {
        return format!("{}: {}", name, signature);
    };

    let mut params: Vec<String> = receiver
        .map(|receiver| format!("self: {}", receiver))
        .into_iter()
        .collect();
    for (index, param) in function.params.iter().enumerate() {
        let name = param
            .name
            .as_ref()
            .map_or_else(|| format!("arg{}", index + 1), ToString::to_string);
        params.push(format!("{}: {}", name, param.ty));
    }

    format!(
        "fn {}({}) -> {}",
        name,
        params.join(", "),
        function.return_type
    )
}

fn attribution(violation: &InterfaceViolation) -> String {
    match &violation.parent_of {
        Some(parent) => format!(
            "from `{}`, embedded in `{}`",
            violation.interface_name, parent
        ),
        None => format!("from `{}`", violation.interface_name),
    }
}

fn list_lead(
    interface_name: &str,
    type_name: &str,
    violations: &[InterfaceViolation],
    foreign_package: Option<&str>,
) -> String {
    let missing = violations
        .iter()
        .flat_map(|violation| &violation.methods)
        .filter(|method| matches!(method, InterfaceMethodViolation::Missing(_)))
        .count();
    let total: usize = violations
        .iter()
        .map(|violation| violation.methods.len())
        .sum();

    if let Some(package) = foreign_package {
        let noun = if missing > 0 { "missing" } else { "required" };
        let plural = if total == 1 { "" } else { "s" };
        return format!(
            "`{}` comes from `{}`, so methods cannot be added to it. Wrap it in a local struct \
             that embeds it and declares the {} method{}:",
            type_name, package, noun, plural
        );
    }

    let embedded: Vec<&str> = violations
        .iter()
        .filter(|violation| violation.interface_name != interface_name)
        .map(|violation| violation.interface_name.as_str())
        .collect();
    match embedded.as_slice() {
        [] => {
            let plural = if total == 1 { " does" } else { "s do" };
            format!(
                "{} method{} not satisfy `{}`:",
                count_word(total),
                plural,
                interface_name
            )
        }
        [single] => format!(
            "`{}` embeds `{}`, so both contracts apply:",
            interface_name, single
        ),
        _ => format!(
            "`{}` embeds other interfaces, so their requirements apply too:",
            interface_name
        ),
    }
}

pub fn interface_not_implemented(
    interface_name: &str,
    type_name: &str,
    violations: &[InterfaceViolation],
    foreign_package: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error(format!(
        "`{}` does not implement `{}`",
        type_name, interface_name
    ))
    .infer_code("interface_not_implemented")
    .label(&span, format!("`{}` needed here", interface_name));

    if let Some(methods) = labelled_methods(violations, span.file_id) {
        let sentences: Vec<String> = methods.iter().map(change_sentence).collect();
        for method in &methods {
            diagnostic = diagnostic.label(
                &method.span,
                format!("`{}` requires `{}`", method.interface, method.expected),
            );
        }
        return diagnostic.help(sentences.join(". "));
    }

    let receiver = foreign_package.is_none().then_some(type_name);
    let attribute = violations
        .iter()
        .any(|violation| violation.interface_name != interface_name);

    let mut missing: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    let mut incompatible: Vec<(String, Option<String>)> = Vec::new();
    for violation in violations {
        let attributed = attribute.then(|| attribution(violation));
        for method in &violation.methods {
            match method {
                InterfaceMethodViolation::Missing(method) => missing.push((
                    declaration(&method.name, &method.signature, receiver),
                    private_method_hint(method),
                    attributed.clone(),
                )),
                InterfaceMethodViolation::Incompatible {
                    name,
                    expected,
                    actual,
                    ..
                } => incompatible.push((
                    format!("{}: expected `{}`, found `{}`", name, expected, actual),
                    attributed.clone(),
                )),
            }
        }
    }

    let width = missing
        .iter()
        .map(|(row, _, _)| row.chars().count())
        .chain(incompatible.iter().map(|(row, _)| row.chars().count()))
        .max()
        .unwrap_or(0);
    let pad = |row: &str, attributed: &Option<String>| match attributed {
        Some(attributed) => format!("  {:<width$}  {}", row, attributed, width = width),
        None => format!("  {}", row),
    };

    let mut help = vec![list_lead(
        interface_name,
        type_name,
        violations,
        foreign_package,
    )];
    if !missing.is_empty() {
        help.push("Missing:".to_string());
        for (row, private_candidate, attributed) in &missing {
            help.push(pad(row, attributed));
            if let Some(hint) = private_candidate {
                help.push(format!("    ({})", hint));
            }
        }
    }
    if !incompatible.is_empty() {
        help.push("Incompatible:".to_string());
        for (row, attributed) in &incompatible {
            help.push(pad(row, attributed));
        }
    }

    diagnostic.help(help.join("\n"))
}

fn private_method_hint(method: &MissingMethod) -> Option<String> {
    let private = method.private_candidate.as_ref()?;
    Some(match &method.private_to_package {
        Some(package) => format!(
            "`{}` is private to package `{}`. Add `pub` to it to satisfy this",
            private, package
        ),
        None => format!(
            "add `pub` to the private method `{}` to satisfy this",
            private
        ),
    })
}

#[derive(Debug, Clone, Copy)]
pub enum WrapperKind {
    Result,
    Option,
    Partial,
}

pub fn wrapper_does_not_implement_interface(
    interface_name: &str,
    wrapper: WrapperKind,
    wrapper_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let help = match wrapper {
        WrapperKind::Result => "Unwrap the `Result` with `match` or `if let` first.",
        WrapperKind::Option => "Unwrap the `Option` with `match` or `if let` first.",
        WrapperKind::Partial => "Unwrap the `Partial` with `match` first.",
    };
    LisetteDiagnostic::error("Interface not implemented")
        .infer_code("interface_not_implemented")
        .label(
            &span,
            format!("`{}` does not implement `{}`", wrapper_ty, interface_name),
        )
        .help(help)
}

pub fn builtin_type_cannot_implement_interface(
    interface_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Interface not implemented")
        .infer_code("interface_not_implemented")
        .label(
            &span,
            format!("`{type_name}` cannot implement `{interface_name}`"),
        )
        .help(format!(
            "Wrap the value in a struct that implements `{interface_name}`. Built-in types \
             have no Go methods, so they cannot satisfy interfaces."
        ))
}

pub fn unknown_cannot_implement_interface(interface_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Interface not implemented")
        .infer_code("interface_not_implemented")
        .label(
            &span,
            format!("`Unknown` cannot implement `{interface_name}`"),
        )
        .help(format!(
            "`Unknown` has no methods. Use a type that implements `{interface_name}`"
        ))
}

pub fn unsupported_generic_go_interface(
    interface_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not supported yet")
        .infer_code("unsupported_generic_go_interface")
        .label(&span, "unsupported")
        .help(format!(
            "Lisette does not yet support using `{}` as the generic Go interface `{}`",
            type_name, interface_name
        ))
}

pub struct BoundParameterHint<'a> {
    pub generic: &'a str,
    pub parameter: Option<&'a FunctionParameter>,
}

pub fn pointer_receiver_interface_mismatch(
    interface_name: &str,
    type_name: &str,
    methods: &[(String, bool)],
    span: Span,
    parameter_hint: Option<BoundParameterHint<'_>>,
) -> LisetteDiagnostic {
    let receiver = |writable: bool| {
        if writable {
            format!("mut Ref<{type_name}>")
        } else {
            format!("Ref<{type_name}>")
        }
    };
    let takes = methods
        .iter()
        .map(|(method, writable)| {
            format!(
                "`{type_name}.{method}` takes `self: {}`",
                receiver(*writable)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let reference = receiver(methods.iter().any(|(_, writable)| *writable));
    let help = match parameter_hint {
        Some(BoundParameterHint {
            generic,
            parameter: Some(parameter),
        }) => format!(
            "For a helper that only calls interface methods, change `{name}: {ty}` to `{name}: {generic}` so `{generic}` can be `{reference}` and keep passing the reference. `{generic}: {interface_name}` requires `{generic}` itself to implement `{interface_name}`.",
            name = parameter.name.as_deref().unwrap_or("_"),
            ty = parameter.ty,
        ),
        Some(BoundParameterHint {
            generic,
            parameter: None,
        }) => format!(
            "For a helper that only calls interface methods, change a `Ref<{generic}>` or `mut Ref<{generic}>` parameter to `{generic}` and pass the reference. `{generic}: {interface_name}` requires `{generic}` itself to implement `{interface_name}`, so to use the reference implementation, `{generic}` must be `{reference}`."
        ),
        None => format!(
            "Take a reference with `&` (for example `&{type_name} {{ ... }}`). {takes}, so `{interface_name}` is satisfied by a `{reference}`, not a value.",
        ),
    };
    LisetteDiagnostic::error("Interface not implemented")
        .infer_code("interface_not_implemented")
        .label(
            &span,
            format!("`{}` does not implement `{}`", type_name, interface_name),
        )
        .help(help)
}

pub fn interpolation_without_stringer(
    type_name: &str,
    span: Span,
    pointer_newtype: bool,
) -> LisetteDiagnostic {
    let help = if pointer_newtype {
        "Interpolate the inner value directly, or change the representation".to_string()
    } else {
        format!("Mark `{type_name}` with `#[display]`, or interpolate its fields directly.")
    };
    LisetteDiagnostic::error(format!("`{type_name}` cannot be interpolated"))
        .infer_code("interpolation_without_stringer")
        .label(&span, "has no display form")
        .help(help)
}

pub fn ref_of_interface_type(inner_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `Ref` with interface")
        .infer_code("ref_of_interface")
        .label(&span, "not allowed")
        .help(format!(
            "Use `{}` instead of `Ref<{}>`. Interfaces are already reference types in Go.",
            inner_ty, inner_ty
        ))
}

pub fn ref_of_interface_value(inner_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `&` with interface")
        .infer_code("ref_of_interface")
        .label(
            &span,
            format!("cannot take a reference to a `{inner_ty}` value"),
        )
        .help("Use the value directly, without `&`. Interfaces are already reference types in Go.")
}

pub fn ref_to_interface_does_not_implement(
    interface_name: &str,
    ref_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `Ref` with interface")
        .infer_code("ref_of_interface")
        .label(
            &span,
            format!("`{ref_ty}` does not implement `{interface_name}`"),
        )
        .help(
            "Dereference with `.*` until reaching the interface value. A reference to an interface does not implement the interface.",
        )
}

pub fn interface_self_embedding(interface_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Recursive interface embedding")
        .infer_code("interface_cycle")
        .label(&span, format!("`{}` embeds itself", interface_name))
        .help("Remove the self-referencing `impl`. An interface cannot embed itself.")
}

pub fn interface_embedding_cycle(cycle: &[String], span: Span) -> LisetteDiagnostic {
    let cycle_str = cycle.join(" → ");
    LisetteDiagnostic::error("Recursive interface embedding")
        .infer_code("interface_cycle")
        .label(&span, "creates a cycle")
        .help(format!(
            "Break the cycle by removing one of the embeddings. Interface embedding cycle detected: {}.",
            cycle_str
        ))
}

pub fn interface_method_conflict(
    interface_name: &str,
    method_name: &str,
    parent1: &str,
    parent2: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conflicting method signatures")
        .infer_code("interface_method_conflict")
        .label(&span, format!("duplicate method `{}`", method_name))
        .help(format!(
            "Rename one of the methods or remove one of the embeddings. \
             Interface `{}` inherits conflicting definitions of `{}` from `{}` and `{}`.",
            interface_name, method_name, parent1, parent2
        ))
}

pub fn specialized_impl_cannot_satisfy_interface(
    struct_name: &str,
    interface_name: &str,
    method_name: &str,
    generics: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let params = generics.join(", ");
    LisetteDiagnostic::error("Specialized impl cannot satisfy interface")
        .infer_code("specialized_impl_cannot_satisfy_interface")
        .label(
            &span,
            format!(
                "`{}` on `{}` cannot satisfy `{}`",
                method_name, struct_name, interface_name
            ),
        )
        .help(format!(
            "Move `{}` to a generic `impl` block: `impl<{params}> {}<{params}> {{}}`. \
             Methods in specialized `impl` blocks cannot satisfy interfaces",
            method_name, struct_name
        ))
}
