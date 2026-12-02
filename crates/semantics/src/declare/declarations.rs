use crate::declare::*;
use syntax::program::{PRELUDE_PACKAGE_ID, ValueKind};
use syntax::types::CompoundKind;
use syntax::types::SELF_TYPE_NAME;
use syntax::types::SimpleKind;

impl Declarer<'_> {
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
            let (name, generics, syntactic_visibility, attributes): (_, _, _, &[Attribute]) =
                match item {
                    Expression::Enum {
                        name,
                        generics,
                        visibility,
                        attributes,
                        ..
                    } => (name, generics, *visibility, attributes),
                    Expression::Struct {
                        name,
                        generics,
                        visibility,
                        attributes,
                        ..
                    } => (name, generics, *visibility, attributes),
                    Expression::Interface {
                        name,
                        generics,
                        visibility,
                        ..
                    } => (name, generics, *visibility, &[]),
                    Expression::TypeAlias {
                        name,
                        generics,
                        visibility,
                        attributes,
                        ..
                    } => (name, generics, *visibility, attributes),
                    _ => continue,
                };

            let qualified_name = Symbol::from_parts(package_id, name);
            let args: Vec<Type> = generics
                .iter()
                .map(|g| Type::Parameter(g.name.clone()))
                .collect();

            let canonical_ty = if package_id == PRELUDE_PACKAGE_ID {
                if let Some(simple) = SimpleKind::from_name(name) {
                    debug_assert!(args.is_empty(), "simple kinds have no generics");
                    Type::Simple(simple)
                } else if let Some(compound) = CompoundKind::from_name(name) {
                    Type::Compound {
                        kind: compound,
                        args: args.into(),
                        writable: false,
                    }
                } else {
                    Type::Nominal {
                        id: qualified_name.clone(),
                        params: args.into(),
                        writable: false,
                    }
                }
            } else {
                Type::Nominal {
                    id: qualified_name.clone(),
                    params: args.into(),
                    writable: false,
                }
            };

            let ty = if generics.is_empty() {
                canonical_ty
            } else {
                Type::Forall {
                    vars: generics.iter().map(|g| g.name.clone()).collect(),
                    body: Box::new(canonical_ty),
                }
            };

            let item_visibility = if has_go_flag(attributes, "unexported") {
                Visibility::Private
            } else if syntactic_visibility == SyntacticVisibility::Public || in_typedef_file {
                Visibility::Public
            } else {
                Visibility::Private
            };

            entries.push((
                qualified_name,
                Definition {
                    visibility: item_visibility,
                    ty,
                    name_span: None,
                    doc: None,
                    body: DefinitionBody::Value {
                        kind: ValueKind::Runtime,
                        allowed_lints: vec![],
                        go_hints: vec![],
                        go_name: None,
                        go_type_param_recipe: None,
                        go_type_terms: Vec::new(),
                        superseded_by: None,
                        impl_receiver: None,
                    },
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

    fn reject_reserved_type_names(&mut self, items: &[Expression]) {
        for item in items {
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
                    .push(diagnostics::infer::self_type_is_reserved(kind, *name_span));
            }
        }
    }

    pub(super) fn declare_type_aliases(&mut self, store: &mut Store, items: &mut [Expression]) {
        for item in items {
            if matches!(item, Expression::TypeAlias { .. }) {
                self.declare_type_alias(store, item);
            }
        }
    }

    pub(super) fn declare_type_bodies(&mut self, store: &mut Store, items: &mut [Expression]) {
        self.reject_reserved_type_names(items);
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

fn function_attributes(function: &Expression) -> Option<&[Attribute]> {
    match function {
        Expression::Function { attributes, .. } => Some(attributes.as_slice()),
        _ => None,
    }
}
