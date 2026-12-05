use crate::declare::types::embeds::embed_field_visibility;
use crate::declare::{Declarer, PredeclaredPackage, scheme_over_generics};
use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{Annotation, Expression, Generic, Span, StructFieldDefinition, StructFields};
use syntax::containment::{EnumPayloads, definition_contains_by_value, newtype_contains_itself};
use syntax::program::{AliasKind, Definition, DefinitionBody, PRELUDE_PACKAGE_ID, is_go_import};
use syntax::types::{
    CompoundKind, ErrorReported, SimpleKind, Spelling, Symbol, Type, TypeKind, TypeScheme,
};

use crate::model::store::Store;

mod embeds;
mod enums;

impl Declarer<'_> {
    pub(super) fn declare_struct(&mut self, store: &mut Store, expression: &mut Expression) {
        let Expression::Struct {
            name,
            name_span,
            generics,
            fields,
            span,
            doc,
            attributes,
            ..
        } = expression
        else {
            unreachable!("declare_struct called with non-Struct expression");
        };
        let attributes = super::collect_struct_and_alias_attributes(attributes, generics);
        let qualified_name = self.qualify_name(name);
        let struct_ty = store
            .get_type(&qualified_name)
            .expect("struct type scheme must exist")
            .clone();

        let (generics, new_fields) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(generics);
            this.convert_generic_bounds(&*store, generics, span);

            let new_fields = fields
                .iter()
                .map(|field| {
                    let field_ty = this.convert_to_type(&*store, &field.annotation, span);
                    let visibility = if field.is_embedded() {
                        embed_field_visibility(&*store, &field_ty)
                    } else {
                        field.visibility
                    };
                    StructFieldDefinition {
                        ty: field_ty,
                        visibility,
                        ..field.clone()
                    }
                })
                .collect();

            let new_fields = match fields {
                StructFields::Record(_) => StructFields::Record(new_fields),
                StructFields::Tuple(_) => StructFields::Tuple(new_fields),
            };
            (generics.clone(), new_fields)
        });

        let visibility = self.placeholder_visibility(&*store, &qualified_name);

        self.define_package_item(
            store,
            super::PackageItem {
                kind: super::PackageItemKind::Struct,
                name,
                name_span: *name_span,
            },
            qualified_name.clone(),
            Definition {
                visibility,
                ty: struct_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Struct {
                    generics,
                    fields: new_fields,
                    methods: Default::default(),
                    attributes,
                },
            },
        );
    }

    pub(super) fn check_package_recursive_types(&mut self, store: &Store, package_id: &str) {
        if is_go_import(package_id) {
            return;
        }
        let Some(package) = store.get_package(package_id) else {
            return;
        };

        let mut targets: Vec<(&str, &str, Span)> = package
            .definitions
            .iter()
            .filter(|(_, definition)| matches!(definition.body, DefinitionBody::Struct { .. }))
            .filter_map(|(qualified_name, definition)| {
                let span = definition.name_span?;
                if package.is_typedef(span.file_id) {
                    return None;
                }
                Some((qualified_name.as_str(), qualified_name.last_segment(), span))
            })
            .collect();
        targets.sort_by_key(|(_, _, span)| (span.file_id, span.byte_offset));

        let mut flagged: FxHashSet<String> = FxHashSet::default();
        for (qualified_name, name, span) in targets {
            if definition_contains_by_value(
                qualified_name,
                qualified_name,
                EnumPayloads::Skip,
                &flagged,
                |id| store.get_definition(id),
            ) {
                self.sink
                    .push(diagnostics::infer::recursive_type(name, span));
                flagged.insert(qualified_name.to_string());
            } else if let Some(field_ty) = store
                .get_definition(qualified_name)
                .and_then(Definition::newtype_field)
                && newtype_contains_itself(qualified_name, &flagged, |id| store.get_definition(id))
            {
                self.sink
                    .push(diagnostics::infer::recursive_newtype(name, field_ty, span));
                flagged.insert(qualified_name.to_string());
            }
        }
    }

    pub(in crate::declare) fn declare_type_aliases(
        &mut self,
        store: &mut Store,
        package: &mut PredeclaredPackage,
    ) {
        let mut sites = Vec::new();
        for file in 0..package.file_count() {
            package.for_file(file, self, store, |this, store, items| {
                sites.extend(items.iter().enumerate().filter_map(|(item, expression)| {
                    this.alias_site(store, file, item, expression)
                }));
            });
        }

        let (order, cycles) = alias_declaration_order(&sites);
        let mut circular: FxHashMap<usize, ErrorReported> = FxHashMap::default();
        for cycle in cycles {
            let Some(&reported_at) = cycle.iter().max() else {
                continue;
            };
            let site = &sites[reported_at];
            let reported = self.sink.report(diagnostics::infer::circular_type_alias(
                &site.name, site.span,
            ));
            for member in cycle {
                circular.insert(member, reported);
            }
        }

        for index in order {
            let site = &sites[index];
            let circular = circular.get(&index).copied();
            package.for_file(site.file, self, store, |this, store, items| {
                this.with_scope(|this| {
                    this.declare_type_alias(store, &mut items[site.item], circular);
                });
            });
        }
    }

    fn alias_site(
        &mut self,
        store: &Store,
        file: usize,
        item: usize,
        expression: &Expression,
    ) -> Option<AliasSite> {
        let Expression::TypeAlias {
            name,
            generics,
            annotation,
            span,
            ..
        } = expression
        else {
            return None;
        };
        let mut references = Vec::new();
        self.without_diagnostics(|this| {
            this.with_scope(|this| {
                this.put_type_parameters_in_scope(generics);
                this.collect_type_names(store, annotation, &mut references);
            });
        });
        Some(AliasSite {
            file,
            item,
            name: name.clone(),
            qualified_name: self.qualify_name(name),
            span: *span,
            references,
        })
    }

    fn collect_type_names(&self, store: &Store, annotation: &Annotation, names: &mut Vec<Symbol>) {
        match annotation {
            Annotation::Constructor { name, params, .. } => {
                if let Some((qualified_name, _)) = self.resolve_type_name(store, name) {
                    names.push(Symbol::from_raw(&qualified_name));
                }
                for param in params {
                    self.collect_type_names(store, param, names);
                }
            }
            Annotation::Function {
                params,
                return_type,
                ..
            } => {
                for param in params {
                    self.collect_type_names(store, param, names);
                }
                self.collect_type_names(store, return_type, names);
            }
            Annotation::Tuple { elements, .. } => {
                for element in elements {
                    self.collect_type_names(store, element, names);
                }
            }
            Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => {}
        }
    }

    fn declare_type_alias(
        &mut self,
        store: &mut Store,
        expression: &mut Expression,
        circular: Option<ErrorReported>,
    ) {
        let Expression::TypeAlias {
            name,
            name_span,
            generics,
            annotation,
            attributes,
            span,
            doc,
            ..
        } = expression
        else {
            unreachable!("declare_type_alias called with non-TypeAlias expression");
        };
        let qualified_name = self.qualify_name(name);

        self.put_type_parameters_in_scope(generics);
        self.convert_generic_bounds(&*store, generics, span);
        let generics = generics.clone();
        let attributes = super::collect_struct_and_alias_attributes(attributes, &generics);

        if annotation.is_opaque() {
            if !self.in_typedef_file(&*store) {
                self.sink
                    .push(diagnostics::infer::opaque_type_outside_typedef(*span));
            }

            let visibility = self.placeholder_visibility(&*store, &qualified_name);

            let alias_ty = if name == "Never" && generics.is_empty() {
                TypeScheme::mono(Type::never())
            } else {
                let in_prelude = self.cursor.package_id() == PRELUDE_PACKAGE_ID;
                canonical_type(name, &qualified_name, &generics, in_prelude)
            };

            self.define_package_item(
                store,
                super::PackageItem {
                    kind: super::PackageItemKind::TypeAlias,
                    name,
                    name_span: *name_span,
                },
                qualified_name,
                Definition {
                    visibility,
                    ty: alias_ty,
                    name_span: Some(*name_span),
                    doc: doc.clone(),
                    body: DefinitionBody::TypeAlias {
                        generics,
                        alias: AliasKind::Opaque(annotation.clone()),
                        methods: Default::default(),
                        attributes,
                    },
                },
            );

            return;
        }

        let body_ty = match circular {
            Some(reported) => Type::error(reported),
            None => self.convert_alias_target_to_type(&*store, annotation, span),
        };

        let alias_ty = scheme_over_generics(
            &generics,
            Type::spelled(
                body_ty.kind().clone(),
                Spelling {
                    alias: qualified_name.clone(),
                    args: type_parameters(&generics).into(),
                },
            ),
        );

        let visibility = self.placeholder_visibility(&*store, &qualified_name);

        self.define_package_item(
            store,
            super::PackageItem {
                kind: super::PackageItemKind::TypeAlias,
                name,
                name_span: *name_span,
            },
            qualified_name,
            Definition {
                visibility,
                ty: alias_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::TypeAlias {
                    generics,
                    alias: AliasKind::Transparent {
                        annotation: annotation.clone(),
                        target: body_ty,
                    },
                    methods: Default::default(),
                    attributes,
                },
            },
        );
    }
}

struct AliasSite {
    file: usize,
    item: usize,
    name: EcoString,
    qualified_name: Symbol,
    span: Span,
    references: Vec<Symbol>,
}

fn alias_declaration_order(sites: &[AliasSite]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let index_of: FxHashMap<&Symbol, usize> = sites
        .iter()
        .enumerate()
        .map(|(index, site)| (&site.qualified_name, index))
        .collect();
    let dependencies: Vec<Vec<usize>> = sites
        .iter()
        .map(|site| {
            site.references
                .iter()
                .filter_map(|name| index_of.get(name).copied())
                .collect()
        })
        .collect();

    #[derive(Clone, Copy, PartialEq)]
    enum Visit {
        New,
        Open,
        Done,
    }
    let mut visits = vec![Visit::New; sites.len()];
    let mut order = Vec::with_capacity(sites.len());
    let mut cycles: Vec<Vec<usize>> = Vec::new();
    let mut in_cycle = vec![false; sites.len()];
    for root in 0..sites.len() {
        if visits[root] != Visit::New {
            continue;
        }
        visits[root] = Visit::Open;
        let mut path: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some((node, next)) = path.last_mut() {
            let node = *node;
            let Some(&dependency) = dependencies[node].get(*next) else {
                visits[node] = Visit::Done;
                order.push(node);
                path.pop();
                continue;
            };
            *next += 1;
            match visits[dependency] {
                Visit::New => {
                    visits[dependency] = Visit::Open;
                    path.push((dependency, 0));
                }
                Visit::Open => {
                    let start = path
                        .iter()
                        .position(|(member, _)| *member == dependency)
                        .expect("an open alias is on the path");
                    let members: Vec<usize> = path[start..]
                        .iter()
                        .map(|(member, _)| *member)
                        .filter(|member| !in_cycle[*member])
                        .collect();
                    members.iter().for_each(|member| in_cycle[*member] = true);
                    cycles.extend((!members.is_empty()).then_some(members));
                }
                Visit::Done => {}
            }
        }
    }
    (order, cycles)
}

pub(in crate::declare) fn canonical_type(
    name: &str,
    qualified_name: &Symbol,
    generics: &[Generic],
    in_prelude: bool,
) -> TypeScheme {
    let canonical_ty = if in_prelude && let Some(simple) = SimpleKind::from_name(name) {
        Type::simple(simple)
    } else if in_prelude && let Some(compound) = CompoundKind::from_name(name) {
        TypeKind::Compound {
            kind: compound,
            args: type_parameters(generics).into(),
            writable: false,
        }
        .into()
    } else {
        alias_reference(qualified_name, generics)
    };

    scheme_over_generics(generics, canonical_ty)
}

fn alias_reference(qualified_name: &Symbol, generics: &[Generic]) -> Type {
    TypeKind::Nominal {
        id: qualified_name.clone(),
        params: type_parameters(generics).into(),
        writable: false,
    }
    .into()
}

fn type_parameters(generics: &[Generic]) -> Vec<Type> {
    generics
        .iter()
        .map(|g| Type::parameter(g.name.clone()))
        .collect()
}
