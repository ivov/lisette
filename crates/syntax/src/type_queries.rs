use rustc_hash::FxHashSet;

use crate::ast::VariantFields;
use crate::package_id::is_go_import;
use crate::program::{Definition, DefinitionBody};
use crate::types::{
    CompoundKind, RUNE_ALIAS, SimpleKind, Symbol, Type, TypeKind, build_substitution_map,
    substitute,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IterSeqKind {
    Seq,
    Seq2,
}

pub fn is_rune<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.clone();
    let mut seen: Vec<Symbol> = Vec::new();
    while current.is_simple(SimpleKind::Int32) {
        let Some(spelling) = current.spelling() else {
            return false;
        };

        if spelling.alias.as_str() == RUNE_ALIAS {
            return true;
        }
        if seen.contains(&spelling.alias) {
            return false;
        }
        seen.push(spelling.alias.clone());
        let Some(next) = lookup(spelling.alias.as_str()).and_then(|alias| {
            alias.instantiate_alias_target(&spelling.args, current.is_writable())
        }) else {
            return false;
        };

        current = next.clone();
    }
    false
}

pub fn peel_to_iter_seq<'d, F>(ty: &Type, lookup: F) -> Option<(IterSeqKind, Type)>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.clone();
    let mut seen: Vec<Symbol> = Vec::new();
    loop {
        let spelling = current.spelling()?;
        match spelling.alias.as_str() {
            "go:iter.Seq" => return Some((IterSeqKind::Seq, current)),
            "go:iter.Seq2" => return Some((IterSeqKind::Seq2, current)),
            _ => {}
        }
        if seen.contains(&spelling.alias) {
            return None;
        }
        seen.push(spelling.alias.clone());
        let next = lookup(spelling.alias.as_str())?
            .instantiate_alias_target(&spelling.args, current.is_writable())?;
        current = next.strip_refs();
    }
}

pub fn newtype_underlying<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let TypeKind::Nominal { writable, .. } = ty.kind() else {
        return None;
    };
    instantiated_newtype_field(ty, lookup, *writable)
}

pub fn newtype_field_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    instantiated_newtype_field(ty, lookup, true)
}

fn instantiated_newtype_field<'d, F>(ty: &Type, lookup: F, writable: bool) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let TypeKind::Nominal { id, params, .. } = ty.kind() else {
        return None;
    };
    let definition = lookup(id.as_str())?;
    let field = definition.newtype_field()?;
    let field = if writable {
        field.clone()
    } else {
        field.demoted()
    };
    let generics = definition.body.generics().unwrap_or_default();
    Some(substitute(
        &field,
        &build_substitution_map(generics, params),
    ))
}

pub fn underlying_type<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.clone();
    let mut seen: FxHashSet<Symbol> = FxHashSet::default();
    while let TypeKind::Nominal { id, .. } = current.kind() {
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(underlying) = newtype_underlying(&current, &lookup) else {
            break;
        };

        current = underlying;
    }
    current
}

pub fn as_interface<'d, F>(ty: &Type, lookup: F) -> Option<Symbol>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let TypeKind::Nominal { id, .. } = ty.without_spelling().into_kind() else {
        return None;
    };

    matches!(
        lookup(id.as_str()).map(|definition| &definition.body),
        Some(DefinitionBody::Interface { .. })
    )
    .then_some(id)
}

pub fn is_lisette_enum<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(ty.without_spelling().kind(), TypeKind::Nominal { id, .. }
    if !is_go_import(id)
        && matches!(
            lookup(id.as_str()).map(|definition| &definition.body),
            Some(DefinitionBody::Enum { .. })
        ))
}

pub fn resolve_to_function_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let resolved = ty.without_spelling();
    if resolved.is_function() {
        return Some(resolved);
    }
    newtype_underlying(&resolved, &lookup).filter(|underlying| underlying.is_function())
}

pub fn declares_writable_components<'d, F>(id: &str, lookup: &F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match lookup(id).map(|definition| &definition.body) {
        Some(DefinitionBody::Struct { fields, .. }) => fields
            .as_slice()
            .iter()
            .any(|field| field.ty.demotion_changes()),
        Some(DefinitionBody::Enum { variants, .. }) => variants
            .iter()
            .flat_map(|variant| match &variant.fields {
                VariantFields::Unit => [].as_slice(),
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
            })
            .any(|field| field.ty.demotion_changes()),
        _ => false,
    }
}

pub fn writable_ref_pointee<'d, F>(pointee: &Type, lookup: &F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match pointee.without_spelling().kind() {
        TypeKind::Nominal {
            id,
            writable: false,
            ..
        } if declares_writable_components(id.as_str(), lookup) => pointee.clone().make_writable(),
        _ => pointee.clone(),
    }
}

pub fn underlying_simple_kind<'d, F>(ty: &Type, lookup: F) -> Option<SimpleKind>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    underlying_type(ty, lookup).as_simple()
}

pub fn underlying_numeric_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let underlying = underlying_type(ty, lookup);
    underlying.is_numeric().then_some(underlying)
}

pub fn literal_adaptation_target<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    underlying_numeric_type(ty, &lookup).or_else(|| {
        (ty.is_nominal() && underlying_simple_kind(ty, &lookup) == Some(SimpleKind::Uintptr))
            .then_some(Type::simple(SimpleKind::Uintptr))
    })
}

pub fn is_numeric_compatible_with<'d, F>(left: &Type, right: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match (
        underlying_numeric_type(left, &lookup),
        underlying_numeric_type(right, &lookup),
    ) {
        (Some(left), Some(right)) => left.numeric_family() == right.numeric_family(),
        _ => false,
    }
}

pub fn is_named_numeric_type<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let ty = ty.without_spelling();
    ty.is_nominal()
        && newtype_underlying(&ty, &lookup).is_some()
        && underlying_numeric_type(&ty, lookup).is_some()
}

pub fn has_byte_or_rune_slice_underlying<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = underlying_type(ty, &lookup);
    let Some((CompoundKind::Slice, [element])) = peeled.as_compound() else {
        return false;
    };

    matches!(
        element.without_spelling().as_simple(),
        Some(SimpleKind::Uint8 | SimpleKind::Int32)
    )
}

pub fn is_orderable<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(
        underlying_simple_kind(ty, lookup),
        Some(kind) if kind.is_ordered() || kind == SimpleKind::String
    )
}

pub fn satisfies_ordered_constraint<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Some(kind) = underlying_simple_kind(ty, lookup) else {
        return ty.is_type_parameter();
    };

    matches!(
        kind,
        SimpleKind::Int
            | SimpleKind::Int8
            | SimpleKind::Int16
            | SimpleKind::Int32
            | SimpleKind::Int64
            | SimpleKind::Uint
            | SimpleKind::Uint8
            | SimpleKind::Uint16
            | SimpleKind::Uint32
            | SimpleKind::Uint64
            | SimpleKind::Uintptr
            | SimpleKind::Float32
            | SimpleKind::Float64
            | SimpleKind::String
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoNilForm {
    Never,
    Pointer,
    Interface,
}

pub fn go_nil_form<'a>(ty: &Type, lookup: impl Fn(&str) -> Option<&'a Definition>) -> GoNilForm {
    let core = underlying_type(ty, &lookup);
    if let TypeKind::Nominal { id, .. } = core.kind() {
        return if matches!(lookup(id.as_str()), Some(d) if matches!(d.body, DefinitionBody::Interface { .. }))
        {
            GoNilForm::Interface
        } else {
            GoNilForm::Never
        };
    }
    let pointer = core.is_ref()
        || core.is_function()
        || core.is_map()
        || core.is_channel()
        || core.is_native(CompoundKind::Sender)
        || core.is_receiver();
    if pointer {
        GoNilForm::Pointer
    } else {
        GoNilForm::Never
    }
}

pub fn is_nilable_go_type<'a>(ty: &Type, lookup: impl Fn(&str) -> Option<&'a Definition>) -> bool {
    go_nil_form(ty, lookup) != GoNilForm::Never
}

pub fn nil_can_mean_absent<'a>(ty: &Type, lookup: impl Fn(&str) -> Option<&'a Definition>) -> bool {
    let core = underlying_type(ty, &lookup);
    let channel = core.is_channel() || core.is_native(CompoundKind::Sender) || core.is_receiver();
    !channel && is_nilable_go_type(&core, lookup)
}

pub fn partial_ok_is_nilable<'a>(
    ty: &Type,
    lookup: impl Fn(&str) -> Option<&'a Definition>,
) -> bool {
    is_nilable_go_type(ty, &lookup) || ty.without_spelling().is_slice()
}
