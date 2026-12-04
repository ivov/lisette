use crate::declare::Declarer;
use crate::model::store::Store;
use rustc_hash::FxHashSet;
use syntax::ast::{Span, StructFields};
use syntax::program::{Definition, DefinitionBody, Visibility, is_go_import};
use syntax::types::{CompoundKind, Type};

fn is_embeddable_nominal(store: &Store, ty: &Type) -> bool {
    matches!(ty, Type::Nominal { .. }) && !store.unaliased(ty).is_option()
}

fn is_imported_nominal(ty: &Type) -> bool {
    matches!(ty, Type::Nominal { id, .. } if is_go_import(id))
}

fn is_faithful_imported_embed_target(store: &Store, ty: &Type) -> bool {
    is_faithful_imported_graph(store, ty, &mut FxHashSet::default())
}

fn is_faithful_imported_graph(store: &Store, ty: &Type, seen: &mut FxHashSet<String>) -> bool {
    let target = store
        .unaliased(&embed_promotion_target(store, ty))
        .into_type();
    let Type::Nominal { id, .. } = &target else {
        return false;
    };
    if !is_go_import(id) {
        return false;
    }
    if !seen.insert(id.to_string()) {
        return true;
    }
    let Some(definition) = store.get_definition(id.as_str()) else {
        return false;
    };
    if definition.has_hidden_embed() {
        return false;
    }
    match &definition.body {
        DefinitionBody::Struct {
            fields: StructFields::Record(fields),
            generics,
            ..
        } if generics.is_empty() => fields
            .iter()
            .filter(|field| field.is_embedded())
            .all(|field| is_faithful_imported_graph(store, &field.ty, seen)),
        DefinitionBody::Struct { generics, .. } if generics.is_empty() => {
            has_selector_surface(store, &target)
        }
        DefinitionBody::Interface { .. } => has_selector_surface(store, &target),
        DefinitionBody::TypeAlias { .. } => has_selector_surface(store, &target),
        _ => false,
    }
}

fn embed_promotion_target(store: &Store, ty: &Type) -> Type {
    let mut target = store.unaliased(ty);
    while target.is_option() || target.is_ref() {
        let Some(inner) = target.ty().inner() else {
            break;
        };
        target = store.unaliased(&inner);
    }
    target.into_type()
}

fn is_unsupported_local_target(store: &Store, ty: &Type) -> bool {
    let Type::Nominal { id, .. } = ty else {
        return false;
    };
    let id = id.as_str();
    if is_go_import(id) {
        return false;
    }
    match store.get_definition(id).map(|definition| &definition.body) {
        Some(
            DefinitionBody::Struct {
                fields: StructFields::Record(_),
                ..
            }
            | DefinitionBody::Interface { .. },
        ) => false,
        Some(_) => true,
        None => false,
    }
}

fn has_selector_surface(store: &Store, ty: &Type) -> bool {
    if store.type_has_any_method(ty) {
        return true;
    }
    let Type::Nominal { id, .. } = ty else {
        return false;
    };
    let id = id.as_str();
    let is_newtype = store.get_definition(id).is_some_and(Definition::is_newtype);
    !is_newtype && store.fields_of(id).is_some_and(|fields| !fields.is_empty())
}

fn is_pointer_backed_newtype(store: &Store, ty: &Type) -> bool {
    store
        .underlying_type(ty)
        .is_some_and(|underlying| store.is_reference(&underlying))
}

pub(super) fn embed_field_visibility(store: &Store, field_ty: &Type) -> Visibility {
    let mut target = field_ty.clone();
    loop {
        let unaliased = store.unaliased(&target);
        if !unaliased.is_option() && !unaliased.is_ref() {
            break;
        }
        let Some(inner) = unaliased.ty().inner() else {
            break;
        };
        target = inner;
    }
    let public = matches!(&target, Type::Nominal { id, .. }
        if store.get_definition(id.as_str()).is_some_and(|d| d.visibility.is_public()));
    if public {
        Visibility::Public
    } else {
        Visibility::Private
    }
}

impl Declarer<'_> {
    pub(crate) fn check_package_embeds(&mut self, store: &Store, package_id: &str) {
        let Some(package) = store.get_package(package_id) else {
            return;
        };
        for definition in package.definitions.values() {
            if definition
                .name_span
                .is_some_and(|span| package.is_typedef(span.file_id))
            {
                continue;
            }
            let DefinitionBody::Struct { fields, .. } = &definition.body else {
                continue;
            };
            for field in fields.iter().filter(|f| f.is_embedded()) {
                self.check_embed_target(store, &field.ty, field.name_span);
            }
        }
    }

    fn check_embed_target(&mut self, store: &Store, ty: &Type, span: Span) {
        let display = ty.to_string();
        let unaliased = store.unaliased(ty);
        let resolved_is_option = unaliased.is_option();
        let resolved_is_ref = unaliased.is_ref();
        let resolved = unaliased.into_type();

        if resolved_is_option {
            self.sink.push(diagnostics::embed::option_target(span));
            return;
        }

        let promotion_target = embed_promotion_target(store, &resolved);
        if is_imported_nominal(&promotion_target)
            && !is_faithful_imported_embed_target(store, &promotion_target)
        {
            self.sink
                .push(diagnostics::embed::imported_target(&display, span));
            return;
        }

        if resolved_is_ref {
            match resolved
                .inner()
                .map(|inner| store.unaliased(&inner).into_type())
            {
                Some(inner) if store.unaliased(&inner).is_ref() => {
                    self.sink
                        .push(diagnostics::embed::nested_ref(&display, span));
                }
                Some(inner) if store.is_interface(&inner) => {
                    if !matches!(
                        ty,
                        Type::Compound {
                            kind: CompoundKind::Ref,
                            ..
                        }
                    ) {
                        self.sink
                            .push(diagnostics::embed::pointer_to_interface(&display, span));
                    }
                }
                Some(inner) if is_pointer_backed_newtype(store, &inner) => {
                    self.sink
                        .push(diagnostics::embed::pointer_backed_newtype(&display, span));
                }
                Some(inner) if is_unsupported_local_target(store, &inner) => {
                    self.sink
                        .push(diagnostics::embed::defined_type(&display, span));
                }
                Some(inner)
                    if is_embeddable_nominal(store, &inner)
                        && has_selector_surface(store, &inner) => {}
                _ => self
                    .sink
                    .push(diagnostics::embed::no_surface(&display, span)),
            }
            return;
        }

        if is_pointer_backed_newtype(store, &resolved) {
            self.sink
                .push(diagnostics::embed::pointer_backed_newtype(&display, span));
            return;
        }

        if is_unsupported_local_target(store, &resolved) {
            self.sink
                .push(diagnostics::embed::defined_type(&display, span));
            return;
        }

        if !is_embeddable_nominal(store, &resolved) || !has_selector_surface(store, &resolved) {
            self.sink
                .push(diagnostics::embed::no_surface(&display, span));
        }
    }
}
