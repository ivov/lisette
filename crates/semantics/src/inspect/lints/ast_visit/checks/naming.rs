use diagnostics::{Lint, LocalSink};
use syntax::ast::{Binding, Expression, Generic, Pattern, RestPattern, Span, Visibility};

use crate::inspect::walk::{FileVisitState, FunctionRole, PatternRole};
use syntax::casing::{is_snake_case, to_pascal_case, to_snake_case};

use super::helpers::first_param_is_self;

pub(crate) fn check_expression_naming<'a>(
    expression: &Expression,
    state: &FileVisitState<'a>,
    role: FunctionRole<'a>,
) {
    let sink = state.sink;
    let is_typedef_file = state.is_typedef_file();
    match expression {
        Expression::Struct {
            name,
            name_span,
            generics,
            fields,
            visibility,
            ..
        } => {
            check_type_declaration_names(name, name_span, generics, *visibility, sink);

            if !is_typedef_file {
                for field in fields.iter().filter(|f| !f.is_embedded()) {
                    check_snake_case(
                        &field.name,
                        &field.name_span,
                        Lint::non_snake_case_struct_field,
                        sink,
                    );
                }
            }
        }

        Expression::Enum {
            name,
            name_span,
            generics,
            variants,
            visibility,
            ..
        } => {
            check_type_declaration_names(name, name_span, generics, *visibility, sink);

            for variant in variants {
                check_pascal_case(
                    &variant.name,
                    &variant.name_span,
                    Lint::non_pascal_case_enum_variant,
                    sink,
                );

                if !is_typedef_file && variant.fields.is_struct() {
                    for field in variant.fields.iter() {
                        check_snake_case(
                            &field.name,
                            &field.name_span,
                            Lint::non_snake_case_enum_field,
                            sink,
                        );
                    }
                }
            }
        }

        Expression::TypeAlias {
            name,
            name_span,
            generics,
            visibility,
            ..
        }
        | Expression::Interface {
            name,
            name_span,
            generics,
            visibility,
            ..
        } => {
            check_type_declaration_names(name, name_span, generics, *visibility, sink);
        }

        Expression::Function {
            name,
            name_span,
            generics,
            params,
            visibility,
            ..
        } => {
            let exempt = is_exempt_from_snake_case(state, role, params, *visibility, name);
            if !is_typedef_file && !exempt {
                check_snake_case(name, name_span, Lint::non_snake_case_function, sink);
            }

            for generic in generics {
                check_type_parameter(generic, sink);
            }
        }

        Expression::ImplBlock { generics, .. } => {
            for generic in generics {
                check_type_parameter(generic, sink);
            }
        }

        _ => {}
    }
}

fn check_type_declaration_names(
    name: &str,
    name_span: &Span,
    generics: &[Generic],
    visibility: Visibility,
    sink: &LocalSink,
) {
    if !visibility.is_public() {
        check_pascal_case(name, name_span, Lint::non_pascal_case_type, sink);
    }
    for generic in generics {
        check_type_parameter(generic, sink);
    }
}

pub(crate) fn check_pattern_naming(pattern: &Pattern, state: &FileVisitState, role: PatternRole) {
    if state.is_typedef_file() {
        return;
    }
    let (name, span) = match pattern {
        Pattern::Identifier {
            identifier, span, ..
        } => (identifier, span),
        Pattern::AsBinding {
            name, name_span, ..
        } => (name, name_span),
        Pattern::Slice {
            rest: RestPattern::Bind { name, span, .. },
            ..
        } => (name, span),
        _ => return,
    };
    let code = match role {
        PatternRole::Parameter => Lint::non_snake_case_parameter,
        PatternRole::Binding | PatternRole::GuardedArm => Lint::non_snake_case_variable,
    };
    check_snake_case(name, span, code, state.sink);
}

fn is_exempt_from_snake_case(
    state: &FileVisitState,
    role: FunctionRole<'_>,
    params: &[Binding],
    visibility: Visibility,
    name: &str,
) -> bool {
    let (is_method, is_public, impl_type_name) = match role {
        FunctionRole::InterfaceMethod { is_public } => (true, is_public, None),
        FunctionRole::ImplMethod { type_name } => (
            first_param_is_self(params),
            visibility.is_public(),
            Some(type_name),
        ),
        FunctionRole::Free => (false, false, None),
    };
    if !is_method {
        return false;
    }
    if is_builtin_interface_method(name) {
        return true;
    }
    if let Some(type_name) = impl_type_name
        && state
            .facts
            .method_spelling_pinned_by_interface(state.package_id(), name, type_name)
    {
        return true;
    }
    if is_public {
        to_pascal_case(&to_snake_case(name)) != to_pascal_case(name)
    } else {
        name.chars().next().is_some_and(char::is_uppercase)
    }
}

fn is_builtin_interface_method(name: &str) -> bool {
    name == "Error"
}

fn check_type_parameter(generic: &Generic, sink: &LocalSink) {
    check_pascal_case(
        &generic.name,
        &generic.span,
        Lint::non_pascal_case_type_parameter,
        sink,
    );
}

fn check_pascal_case(name: &str, span: &Span, code: Lint, sink: &LocalSink) {
    if name.starts_with('_') {
        return;
    }

    let first_char = name.chars().next().unwrap_or('A');
    if !first_char.is_uppercase() {
        sink.push(diagnostics::lint::miscased_pascal(
            span,
            code,
            &to_pascal_case(name),
        ));
    }
}

fn check_snake_case(name: &str, span: &Span, code: Lint, sink: &LocalSink) {
    if name.starts_with('_') || is_snake_case(name) {
        return;
    }

    sink.push(diagnostics::lint::miscased_snake(
        span,
        code,
        &to_snake_case(name),
    ));
}
