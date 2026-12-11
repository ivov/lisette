use diagnostics::lint;
use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;

use diagnostics::LisetteDiagnostic;
use syntax::ast::{Annotation, Expression, Span};
use syntax::program::File;
use syntax::program::{
    AliasKind, Definition, DefinitionBody, EnumVariants, Package, Visibility,
    interface_requirements,
};
use syntax::types::{Symbol, Type, TypeKind, unqualified_name};

use crate::model::store::Store;
use crate::types::promotion::{MemberKind, promoted_members};

pub(super) fn check_internal_type_leak(
    package: &Package,
    store: &Store,
    files: &FxHashMap<u32, File>,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    walk_public_api(package, store, Some((files, diagnostics)));
}

pub(crate) fn exposed_private_types(package: &Package, store: &Store) -> FxHashSet<Symbol> {
    walk_public_api(package, store, None)
}

fn walk_public_api(
    package: &Package,
    store: &Store,
    report: Option<(&FxHashMap<u32, File>, &mut Vec<LisetteDiagnostic>)>,
) -> FxHashSet<Symbol> {
    let public_definitions: Vec<_> = package
        .definitions
        .iter()
        .filter(|(_, definition)| definition.visibility == Visibility::Public)
        .collect();
    let (function_annotations, diagnostics) = match report {
        Some((files, diagnostics)) => (
            function_return_annotations(
                files,
                public_definitions
                    .iter()
                    .map(|(qualified_name, _)| item_name(qualified_name)),
            ),
            Some(diagnostics),
        ),
        None => (FxHashMap::default(), None),
    };

    let mut checker = InternalTypeLeakChecker {
        package,
        store,
        public_item_name: String::new(),
        fallback_span: None,
        owner: None,
        reports: true,
        exposed_types: Vec::new(),
        exposed_private: FxHashSet::default(),
        diagnostics,
    };
    for (qualified_name, definition) in public_definitions {
        let item_name = item_name(qualified_name);
        checker.public_item_name = item_name.to_string();
        checker.fallback_span = definition.name_span;
        checker.reports = !is_transparent_alias(definition);
        let annotation = function_annotations.get(item_name).copied();
        checker.check_type(&definition.ty.body, annotation);
        checker.exposed_types.push(qualified_name.clone());
    }

    checker.reports = true;
    let mut visited = FxHashSet::default();
    while let Some(type_id) = checker.exposed_types.pop() {
        if let Some(definition) = package.definitions.get(type_id.as_str())
            && visited.insert(type_id.clone())
        {
            checker.owner = Some(type_id.clone());
            checker.check_members(unqualified_name(&type_id), definition);
        }
    }
    checker.exposed_private
}

fn is_transparent_alias(definition: &Definition) -> bool {
    matches!(
        definition.body,
        DefinitionBody::TypeAlias {
            alias: AliasKind::Transparent { .. },
            ..
        }
    )
}

fn item_name(qualified_name: &str) -> &str {
    qualified_name
        .split('.')
        .next_back()
        .unwrap_or(qualified_name)
}

fn function_return_annotations<'files, 'names>(
    files: &'files FxHashMap<u32, File>,
    names: impl IntoIterator<Item = &'names str>,
) -> FxHashMap<&'files str, &'files Annotation> {
    let mut annotations = FxHashMap::default();
    let mut pending: FxHashSet<&str> = names.into_iter().collect();
    if pending.is_empty() {
        return annotations;
    }
    #[expect(clippy::iter_over_hash_type)]
    for file in files.values() {
        for item in &file.items {
            if let Expression::Function {
                name: fn_name,
                return_annotation,
                ..
            } = item
                && pending.remove(fn_name.as_str())
            {
                annotations.insert(fn_name.as_str(), return_annotation);
                if pending.is_empty() {
                    return annotations;
                }
            }
        }
    }
    annotations
}

struct InternalTypeLeakChecker<'a> {
    package: &'a Package,
    store: &'a Store,
    public_item_name: String,
    fallback_span: Option<Span>,
    owner: Option<Symbol>,
    reports: bool,
    exposed_types: Vec<Symbol>,
    exposed_private: FxHashSet<Symbol>,
    diagnostics: Option<&'a mut Vec<LisetteDiagnostic>>,
}

impl InternalTypeLeakChecker<'_> {
    fn check_members(&mut self, type_name: &str, definition: &Definition) {
        let methods = match &definition.body {
            DefinitionBody::Struct {
                fields, methods, ..
            } => {
                for field in fields.as_slice() {
                    if field.visibility == Visibility::Public {
                        self.check_member(
                            type_name,
                            &field.name,
                            Some(field.name_span),
                            &field.ty,
                            Some(&field.annotation),
                        );
                    }
                }
                self.check_promoted_members(type_name, definition);
                methods
            }
            DefinitionBody::Enum {
                variants, methods, ..
            } => {
                if definition.visibility == Visibility::Private {
                    self.check_variants(type_name, variants);
                }
                methods
            }
            DefinitionBody::TypeAlias { methods, .. } => methods,
            DefinitionBody::Interface { .. } => {
                self.check_interface_requirements(type_name, definition);
                return;
            }
            DefinitionBody::Value { .. } => return,
        };
        for (name, method) in methods.iter() {
            if method.visibility == Visibility::Public {
                self.check_method(type_name, name, method.name_span, &method.ty.body);
            }
        }
    }

    fn check_interface_requirements(&mut self, type_name: &str, definition: &Definition) {
        let store = self.store;
        for requirement in
            interface_requirements(&definition.ty.body, |id| store.get_definition(id))
        {
            if requirement.method.visibility == Visibility::Public {
                let span = if self.owner.as_ref() == Some(&requirement.declaring_interface) {
                    requirement.method.name_span
                } else {
                    definition.name_span
                };
                self.check_method(type_name, &requirement.name, span, &requirement.ty);
            }
        }
    }

    fn check_promoted_members(&mut self, type_name: &str, definition: &Definition) {
        let store = self.store;
        for (name, member) in promoted_members(&definition.ty.body, |id| store.get_definition(id)) {
            match &member.kind {
                MemberKind::Field { ty, visibility } => {
                    if *visibility == Visibility::Public {
                        self.check_member(type_name, &name, definition.name_span, ty, None);
                    }
                }
                MemberKind::Method(method) => {
                    if method.visibility == Visibility::Public {
                        self.check_method(type_name, &name, definition.name_span, &method.ty.body);
                    }
                }
            }
        }
    }

    fn check_method(&mut self, type_name: &str, name: &str, span: Option<Span>, ty: &Type) {
        self.enter_member(type_name, name, span);
        let Some(function) = ty.as_function_type() else {
            self.check_type(ty, None);
            return;
        };
        for param in &function.params {
            if param.name.as_deref() != Some("self") {
                self.check_type(&param.ty, None);
            }
        }
        self.check_type(&function.return_type, None);
    }

    fn check_unreported(&mut self, ty: &Type) {
        let reports = mem::replace(&mut self.reports, false);
        self.check_kind(ty, None);
        self.reports = reports;
    }

    fn check_variants(&mut self, type_name: &str, variants: &EnumVariants) {
        for variant in variants {
            for field in &variant.fields {
                self.check_member(
                    type_name,
                    &variant.name,
                    Some(field.name_span),
                    &field.ty,
                    Some(&field.annotation),
                );
            }
        }
    }

    fn check_member(
        &mut self,
        type_name: &str,
        member_name: &str,
        span: Option<Span>,
        ty: &Type,
        annotation: Option<&Annotation>,
    ) {
        self.enter_member(type_name, member_name, span);
        self.check_type(ty, annotation);
    }

    fn enter_member(&mut self, type_name: &str, member_name: &str, span: Option<Span>) {
        self.public_item_name = format!("{type_name}.{member_name}");
        self.fallback_span = span;
    }

    fn check_named(&mut self, id: &Symbol, params: &[Type], annotation: Option<&Annotation>) {
        if self.owner.as_ref() != Some(id)
            && let Some(definition) = self.package.definitions.get(id.as_str())
            && definition.visibility == Visibility::Private
        {
            if self.reports
                && let Some(diagnostics) = self.diagnostics.as_deref_mut()
            {
                let span = annotation.map(|ann| ann.get_span()).or(self.fallback_span);
                diagnostics.push(lint::internal_type_leak(
                    span.as_ref(),
                    unqualified_name(id),
                    &self.public_item_name,
                    matches!(definition.body, DefinitionBody::Interface { .. }),
                ));
            }
            self.exposed_private.insert(id.clone());
            self.exposed_types.push(id.clone());
        }
        for (i, param) in params.iter().enumerate() {
            let param_ann = annotation.and_then(|a| match a {
                Annotation::Constructor { params, .. } => params.get(i),
                _ => None,
            });
            self.check_type(param, param_ann);
        }
    }

    fn check_type(&mut self, ty: &Type, annotation: Option<&Annotation>) {
        if let Some(spelling) = ty.spelling() {
            self.check_named(&spelling.alias, &spelling.args, annotation);
            self.check_unreported(ty);
            return;
        }
        self.check_kind(ty, annotation);
    }

    fn check_kind(&mut self, ty: &Type, annotation: Option<&Annotation>) {
        match ty.kind() {
            TypeKind::Nominal { id, params, .. } => self.check_named(id, params, annotation),
            TypeKind::Function(function) => {
                let return_ann = match annotation {
                    Some(Annotation::Function { return_type, .. }) => Some(return_type.as_ref()),
                    Some(ann @ (Annotation::Constructor { .. } | Annotation::Tuple { .. })) => {
                        Some(ann)
                    }
                    _ => None,
                };

                for param in &function.params {
                    self.check_type(&param.ty, None);
                }
                self.check_type(&function.return_type, return_ann);
            }
            TypeKind::Tuple(elements) => {
                let element_annotations = annotation.and_then(|a| match a {
                    Annotation::Tuple { elements, .. } => Some(elements),
                    _ => None,
                });
                for (i, element) in elements.iter().enumerate() {
                    let element_annotation =
                        element_annotations.and_then(|annotations| annotations.get(i));
                    self.check_type(element, element_annotation);
                }
            }
            TypeKind::Compound { args, .. } => {
                for a in args {
                    self.check_type(a, None);
                }
            }
            TypeKind::Array { element, .. } => {
                let elem_ann = annotation.and_then(|a| match a {
                    Annotation::Constructor { params, .. } => params.first(),
                    _ => None,
                });
                self.check_type(element, elem_ann);
            }
            TypeKind::Simple(_)
            | TypeKind::Var { .. }
            | TypeKind::Uninferred
            | TypeKind::Parameter(_)
            | TypeKind::Never
            | TypeKind::Error(_)
            | TypeKind::ImportNamespace(_)
            | TypeKind::ReceiverPlaceholder => {}
        }
    }
}
