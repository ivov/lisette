use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn undefined_type_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Undefined type")
        .infer_code("undefined_type_outside_typedef")
        .label(&span, "needs a definition")
        .help("Use `type Point = ...` to define the type. Opaque declarations are only allowed in `.d.lis` files")
}

pub fn bodyless_function_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing function body")
        .infer_code("bodyless_function_outside_typedef")
        .label(&span, "needs a body")
        .help("Add a body: `fn greet() { ... }`. Bodyless declarations are only allowed in `.d.lis` files")
}

pub fn bodyless_impl_method(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing method body")
        .infer_code("bodyless_impl_method")
        .label(&span, "needs a body")
        .help(format!(
            "Add a body to `{name}`. A method in an `impl` block needs a body, except in a `.d.lis` file"
        ))
}

pub fn valueless_const_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing const value")
        .infer_code("valueless_const_outside_typedef")
        .label(&span, "needs a value")
        .help(
            "Ensure the constant has a value: `const MAX_SIZE: int = 100`. Valueless const declarations are only allowed in `.d.lis` files",
        )
}

pub fn valueless_const_missing_annotation(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing const annotation")
        .infer_code("valueless_const_missing_annotation")
        .label(&span, "needs a type annotation")
        .help("Valueless const declarations require a type annotation: `const MAX_SIZE: int`")
}

pub fn typedef_const_not_literal(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported const value in typedef")
        .infer_code("typedef_const_not_literal")
        .label(&span, "expected a literal")
        .help(
            "A const in a typedef needs a literal value, such as `const MAX_SIZE: int = 100`. Write the value that Go computes",
        )
}

pub fn variable_declaration_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid variable declaration")
        .infer_code("variable_declaration_outside_typedef")
        .label(&span, "`var` is not allowed here")
        .help(
            "Use `const` for a primitive, or a function that returns the value e.g. `fn origin() -> Point { ... }` for a composite",
        )
}
