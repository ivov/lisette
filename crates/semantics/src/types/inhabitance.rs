use crate::model::store::Store;
use syntax::ast::{EnumVariant, Generic, StructFieldDefinition};
use syntax::program::DefinitionBody;
use syntax::types::{SubstitutionMap, build_substitution_map, substitute};
use syntax::types::{Type, TypeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InhabitanceState {
    Visiting,
    Inhabited,
    Uninhabited,
}

#[derive(Default)]
pub(crate) struct InhabitanceCache {
    states: Vec<(Type, InhabitanceState)>,
}

#[must_use]
struct InhabitanceSlot(usize);

impl InhabitanceCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn lookup(&self, ty: &Type) -> Option<bool> {
        self.states
            .iter()
            .rev()
            .find(|(key, _)| key == ty)
            .map(|(_, state)| *state != InhabitanceState::Uninhabited)
    }

    fn begin(&mut self, ty: Type) -> InhabitanceSlot {
        let slot = InhabitanceSlot(self.states.len());
        self.states.push((ty, InhabitanceState::Visiting));
        slot
    }

    fn finish(&mut self, slot: InhabitanceSlot, inhabited: bool) {
        self.states[slot.0].1 = if inhabited {
            InhabitanceState::Inhabited
        } else {
            InhabitanceState::Uninhabited
        };
    }
}

pub(crate) fn is_inhabited(ty: &Type, store: &Store, cache: &mut InhabitanceCache) -> bool {
    match ty.kind() {
        TypeKind::Never => return false,
        TypeKind::Function(_) => return true,
        TypeKind::Var { .. }
        | TypeKind::Uninferred
        | TypeKind::Ignored
        | TypeKind::Parameter(_) => return true,
        _ => {}
    }

    if let TypeKind::Tuple(elements) = ty.kind() {
        return elements.iter().all(|e| is_inhabited(e, store, cache));
    }

    if let Some(inhabited) = cache.lookup(ty) {
        return inhabited;
    }
    let slot = cache.begin(ty.clone());

    let result = match ty.kind() {
        TypeKind::Nominal { id, params, .. } => is_nominal_inhabited(id, params, store, cache),
        TypeKind::Forall { body, .. } => is_inhabited(body, store, cache),
        TypeKind::Array { length, element } => *length == 0 || is_inhabited(element, store, cache),
        _ => true,
    };

    cache.finish(slot, result);

    result
}

fn is_nominal_inhabited(
    id: &str,
    params: &[Type],
    store: &Store,
    cache: &mut InhabitanceCache,
) -> bool {
    let Some(definition) = store.get_definition(id) else {
        return true;
    };

    match &definition.body {
        DefinitionBody::Enum {
            generics, variants, ..
        } => {
            let map = build_substitution_map(generics, params);
            variants
                .iter()
                .any(|v| is_substituted_variant_inhabited(v, &map, store, cache))
        }

        DefinitionBody::Struct {
            generics, fields, ..
        } => {
            let map = build_substitution_map(generics, params);
            fields.iter().all(|f| {
                let field_ty = substitute(&f.ty, &map);
                is_inhabited(&field_ty, store, cache)
            })
        }

        DefinitionBody::TypeAlias { .. }
        | DefinitionBody::Interface { .. }
        | DefinitionBody::Value { .. } => true,
    }
}

pub(crate) fn is_variant_inhabited(
    variant: &EnumVariant,
    type_args: &[Type],
    generics: &[Generic],
    store: &Store,
    cache: &mut InhabitanceCache,
) -> bool {
    let map = build_substitution_map(generics, type_args);
    is_substituted_variant_inhabited(variant, &map, store, cache)
}

fn is_substituted_variant_inhabited(
    variant: &EnumVariant,
    map: &SubstitutionMap,
    store: &Store,
    cache: &mut InhabitanceCache,
) -> bool {
    variant.fields.iter().all(|field| {
        let field_ty = substitute(&field.ty, map);
        is_inhabited(&field_ty, store, cache)
    })
}

pub(crate) fn is_struct_inhabited(
    fields: &[StructFieldDefinition],
    type_args: &[Type],
    generics: &[Generic],
    store: &Store,
    cache: &mut InhabitanceCache,
) -> bool {
    let map = build_substitution_map(generics, type_args);
    fields.iter().all(|f| {
        let field_ty = substitute(&f.ty, &map);
        is_inhabited(&field_ty, store, cache)
    })
}
