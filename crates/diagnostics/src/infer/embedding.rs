use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn embed_defined_type(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed this type")
        .infer_code("embed_defined_type")
        .label(&span, "not embeddable yet")
        .help(format!(
            "Embed a record struct, an interface, or a pointer to one. Embedding `{}` is \
             not supported yet.",
            target
        ))
}

pub fn embed_imported_target(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed an imported type yet")
        .infer_code("embed_imported_target")
        .label(&span, "imported embeds are not supported yet")
        .help(format!(
            "Embed a Lisette struct or interface for now. Embedding the imported Go type \
             `{}` is not supported yet.",
            target
        ))
}

pub fn comma_ok_abi_mismatch(interface: &str, method: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!(
        "`{method}` returns its optional value in a way `{interface}` does not accept"
    ))
    .infer_code("comma_ok_abi_mismatch")
    .label(&span, format!("cannot be used as `{interface}` here"))
    .help(format!(
        "In Go, `{interface}.{method}` and the matching method on this value return their \
         optional result differently: one as a `(value, ok)` pair, the other as a single \
         value. Both look like `Option` in Lisette, but Go treats them as different method \
         signatures, so this value does not satisfy `{interface}`."
    ))
}

pub fn embed_no_surface(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type cannot be embedded")
        .infer_code("embed_no_surface")
        .label(&span, "no methods or fields to promote")
        .help(format!(
            "Embed a struct, interface, or a named type with methods, or use a named field. \
             `{}` has no fields or methods, so embedding it would promote nothing.",
            target
        ))
}

pub fn embed_pointer_to_interface(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed a pointer to an interface")
        .infer_code("embed_pointer_to_interface")
        .label(&span, "pointer to an interface")
        .help(format!(
            "Embed the interface by value. \
             `{}` embeds a pointer to an interface, which Go rejects.",
            target
        ))
}

pub fn embed_nested_ref(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed a pointer to a pointer")
        .infer_code("embed_nested_ref")
        .label(&span, "pointer to a pointer")
        .help(format!(
            "Embed `T` or `Ref<T>`. \
             `{}` embeds a pointer to a pointer, which Go rejects.",
            target
        ))
}

pub fn embed_pointer_backed_newtype(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed a pointer-backed type")
        .infer_code("embed_pointer_backed_newtype")
        .label(&span, "underlying type is a pointer")
        .help(format!(
            "Embed `T` or `Ref<T>`. `{}` is a defined type whose underlying type is a \
             pointer, which Go rejects as an embedded field.",
            target
        ))
}

pub fn embed_non_interface(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed this type in an interface")
        .infer_code("embed_non_interface")
        .label(&span, "not an interface")
        .help(format!(
            "Embed an interface, or declare the methods you need directly. \
             An interface can only embed another interface, but `{}` is not one.",
            target
        ))
}

pub fn embed_option_target(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot embed `Option<T>`")
        .infer_code("embed_option_target")
        .label(&span, "embedded type cannot be `Option`")
        .help(
            "Embed `T` (or `Ref<T>` for a pointer). The zero value of the embedded type \
             decides whether an embed can be empty, so `embed` takes no `Option`.",
        )
}
