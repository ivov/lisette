use crate::declare::types::canonical_type;
use crate::declare::*;
use diagnostics::resolve;
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::program::ValueKind;
use syntax::types::SELF_TYPE_NAME;

impl Declarer<'_> {
    pub(super) fn placeholder_visibility(
        &self,
        store: &Store,
        qualified_name: &Symbol,
    ) -> Visibility {
        self.current_package(store)
            .definitions
            .get(qualified_name.as_str())
            .map(|definition| definition.visibility)
            .unwrap_or(Visibility::Private)
    }

    pub(super) fn collect_package_type_placeholders(
        &self,
        store: &Store,
        package_id: &str,
    ) -> Vec<(Symbol, Definition)> {
        let package = store
            .get_package(package_id)
            .expect("package must exist for declaration");
        let mut entries = Vec::new();
        for file in package.source_files() {
            entries.extend(self.collect_type_placeholders(&file.items, false, package_id));
        }
        for file in package.typedef_files() {
            entries.extend(self.collect_type_placeholders(&file.items, true, package_id));
        }
        entries
    }

    pub(super) fn insert_type_placeholders(
        &mut self,
        store: &mut Store,
        package_id: &str,
        type_placeholders: Vec<(Symbol, Definition)>,
    ) {
        let package = store
            .edit_package(package_id)
            .expect("package must exist for declaration");
        for (qualified_name, definition) in type_placeholders {
            package
                .definitions
                .insert_if_absent(qualified_name, definition);
        }
    }

    fn collect_type_placeholders(
        &self,
        items: &[Expression],
        in_typedef_file: bool,
        package_id: &str,
    ) -> Vec<(Symbol, Definition)> {
        let mut entries = Vec::new();

        for item in items {
            let (name, name_span, generics, syntactic_visibility, attributes): (
                _,
                _,
                _,
                _,
                &[Attribute],
            ) = match item {
                Expression::Enum {
                    name,
                    name_span,
                    generics,
                    visibility,
                    attributes,
                    ..
                } => (name, name_span, generics, *visibility, attributes),
                Expression::Struct {
                    name,
                    name_span,
                    generics,
                    visibility,
                    attributes,
                    ..
                } => (name, name_span, generics, *visibility, attributes),
                Expression::Interface {
                    name,
                    name_span,
                    generics,
                    visibility,
                    ..
                } => (name, name_span, generics, *visibility, &[]),
                Expression::TypeAlias {
                    name,
                    name_span,
                    generics,
                    visibility,
                    attributes,
                    ..
                } => (name, name_span, generics, *visibility, attributes),
                _ => continue,
            };

            let qualified_name = Symbol::from_parts(package_id, name);
            let ty = canonical_type(
                name,
                &qualified_name,
                generics,
                package_id == PRELUDE_PACKAGE_ID,
            );

            let item_visibility = if has_go_flag(attributes, "unexported") {
                Visibility::Private
            } else {
                declared_visibility(syntactic_visibility, in_typedef_file)
            };

            entries.push((
                qualified_name,
                Definition {
                    visibility: item_visibility,
                    ty,
                    name_span: Some(*name_span),
                    doc: None,
                    body: DefinitionBody::value(ValueKind::Runtime),
                },
            ));
        }

        entries
    }

    fn check_go_hints_in_items(&self, store: &Store, items: &[Expression]) {
        let in_typedef_file = self.in_typedef_file(store);
        let check =
            |attributes: &[Attribute]| check_go_hints(attributes, in_typedef_file, &self.sink);
        for item in items {
            match item {
                Expression::Struct {
                    attributes, fields, ..
                } => {
                    check(attributes);
                    for field in fields.as_slice() {
                        check(field.attributes());
                    }
                }
                Expression::Enum { attributes, .. }
                | Expression::TypeAlias { attributes, .. }
                | Expression::VariableDeclaration { attributes, .. }
                | Expression::Function { attributes, .. } => check(attributes),
                Expression::Interface {
                    attributes,
                    method_signatures: functions,
                    ..
                } => {
                    check(attributes);
                    functions
                        .iter()
                        .filter_map(function_attributes)
                        .for_each(check);
                }
                Expression::ImplBlock {
                    methods: functions, ..
                } => {
                    functions
                        .iter()
                        .filter_map(function_attributes)
                        .for_each(check);
                }
                _ => {}
            }
        }
    }

    fn reject_reserved_names(&mut self, store: &Store, items: &[Expression]) {
        let in_typedef_file = self.in_typedef_file(store);
        for item in items {
            if !in_typedef_file {
                self.reject_reserved_value_names(item);
            }

            let (kind, name, name_span) = match item {
                Expression::Struct {
                    name, name_span, ..
                } => ("struct", name, name_span),
                Expression::Enum {
                    name, name_span, ..
                } => ("enum", name, name_span),
                Expression::Interface {
                    name, name_span, ..
                } => ("interface", name, name_span),
                Expression::TypeAlias {
                    name, name_span, ..
                } => ("alias", name, name_span),
                _ => continue,
            };

            if name == SELF_TYPE_NAME {
                self.sink
                    .push(resolve::self_type_is_reserved(kind, *name_span));
            }
        }
    }

    fn reject_reserved_value_names(&mut self, item: &Expression) {
        let mut check = |kind: &str, name: &str, span: Span| {
            if name == SELF_TYPE_NAME {
                self.sink.push(resolve::self_name_is_reserved(kind, span));
            }
        };
        match item {
            Expression::Function { .. } => function_names(item, "function", &mut check),
            Expression::Const {
                identifier,
                identifier_span,
                ..
            } => check("constant", identifier, *identifier_span),
            Expression::Struct {
                generics, fields, ..
            } => {
                for field in fields.as_slice() {
                    check("field", &field.name, field.name_span);
                }
                generic_names(generics, &mut check);
            }
            Expression::Enum {
                generics, variants, ..
            } => {
                for variant in variants {
                    check("variant", &variant.name, variant.name_span);
                }
                let record_fields = variants
                    .iter()
                    .filter(|variant| variant.fields.is_struct())
                    .flat_map(|variant| variant.fields.iter());
                for field in record_fields {
                    check("field", &field.name, field.name_span);
                }
                generic_names(generics, &mut check);
            }
            Expression::Interface {
                generics,
                method_signatures: methods,
                ..
            }
            | Expression::ImplBlock {
                generics, methods, ..
            } => {
                for method in methods {
                    function_names(method, "method", &mut check);
                }
                generic_names(generics, &mut check);
            }
            Expression::TypeAlias { generics, .. } => generic_names(generics, &mut check),
            _ => {}
        }
    }

    pub(super) fn declare_type_bodies(&mut self, store: &mut Store, items: &mut [Expression]) {
        self.reject_reserved_names(&*store, items);
        self.check_go_hints_in_items(&*store, items);
        for item in items {
            match item {
                Expression::Enum { .. } => self.declare_enum(store, item),
                Expression::Struct { .. } => self.declare_struct(store, item),
                Expression::Interface { .. } => self.declare_interface(store, item),
                _ => (),
            }
        }
    }

    pub(super) fn declare_impl_blocks(&mut self, store: &mut Store, items: &mut [Expression]) {
        for item in items {
            if let Expression::ImplBlock {
                annotation,
                methods,
                generics,
                span,
                ..
            } = item
            {
                self.declare_impl_methods(store, annotation, generics, methods, span);
            }
        }
    }
}

fn function_names(function: &Expression, kind: &str, check: &mut impl FnMut(&str, &str, Span)) {
    if let Expression::Function {
        name,
        name_span,
        generics,
        ..
    } = function
    {
        check(kind, name, *name_span);
        generic_names(generics, check);
    }
}

fn generic_names(generics: &[Generic], check: &mut impl FnMut(&str, &str, Span)) {
    for generic in generics {
        check("type parameter", &generic.name, generic.span);
    }
}

fn function_attributes(function: &Expression) -> Option<&[Attribute]> {
    match function {
        Expression::Function { attributes, .. } => Some(attributes.as_slice()),
        _ => None,
    }
}
