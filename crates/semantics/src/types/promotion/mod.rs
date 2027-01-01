use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::collections::BTreeMap;

use syntax::ast::{Generic, StructFieldDefinition, Visibility};
use syntax::casing;
use syntax::go_names;
use syntax::package_id::is_go_import;
use syntax::program::{
    Definition, DefinitionBody, Method, Methods, method_for_type, methods_for_type,
};
use syntax::type_queries;
use syntax::types::{
    CompoundKind, SubstitutionMap, Symbol, Type, TypeKind, TypeScheme,
    build_named_substitution_map, build_substitution_map, substitute,
};

use crate::model::store::Store;
use crate::types::sealing::is_seal_key;

pub(crate) struct MethodSelection {
    pub(crate) method: Method,
    pub(crate) bound: Option<Type>,
    pub(crate) declaring_type_arguments: SubstitutionMap,
}

#[derive(Clone, Debug)]
pub enum MemberKind {
    Field { ty: Type, visibility: Visibility },
    Method(Method),
}

#[derive(Clone, Debug)]
pub struct ResolvedMember {
    pub(crate) depth: usize,
    pub declaring_type: Symbol,
    pub(crate) declaring_instance: Box<Type>,
    pub kind: MemberKind,
}

#[derive(Clone, Debug)]
pub enum SelectorResolution {
    Found(Box<ResolvedMember>),
    Ambiguous { sources: Vec<Symbol> },
    NotFound,
}

pub(crate) fn has_direct_embed(store: &Store, ty: &Type) -> bool {
    has_embed(ty, |id| store.get_definition(id))
}

fn has_embed<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let TypeKind::Nominal { id, .. } = ty.strip_refs().into_kind() else {
        return false;
    };
    lookup(id.as_str())
        .and_then(Definition::fields)
        .is_some_and(|fields| fields.iter().any(|field| field.is_embedded()))
}

pub(crate) fn resolve_selector(store: &Store, outer: &Type, name: &str) -> SelectorResolution {
    let lookup = |id: &str| store.get_definition(id);
    let entries = walk(outer, lookup);
    resolve_in_entries(&entries, outer, name, lookup)
}

pub(crate) fn unpromoted_method_path(
    store: &Store,
    outer: &Type,
    name: &str,
) -> Option<(Vec<EcoString>, Type)> {
    let lookup = |id: &str| store.get_definition(id);
    let mut seen: FxHashSet<Type> = FxHashSet::default();
    let mut current: Vec<(Type, Vec<EcoString>)> = vec![(outer.strip_refs(), Vec::new())];
    while !current.is_empty() {
        let mut next = Vec::new();
        for (ty, path) in current {
            if !seen.insert(ty.clone()) {
                continue;
            }
            let Some(id) = ty.get_qualified_id() else {
                continue;
            };
            let Some(definition) = lookup(id) else {
                continue;
            };
            if !path.is_empty() && definition.is_ufcs_method(id, name) {
                return Some((path, ty));
            }
            if definition.is_interface() {
                continue;
            }
            for field in definition.fields().into_iter().flatten() {
                if !field.is_embedded() {
                    continue;
                }
                let (target, _) = deref_once(&instantiate_field(&ty, &field.ty, lookup));
                let mut field_path = path.clone();
                field_path.push(field.name.clone());
                next.push((target.strip_refs(), field_path));
            }
        }
        current = next;
    }
    None
}

pub(crate) fn method_through_embeds(
    store: &Store,
    outer: &Type,
    name: &str,
) -> Option<MethodSelection> {
    let SelectorResolution::Found(member) = resolve_selector(store, outer, name) else {
        return None;
    };
    let ResolvedMember {
        kind: MemberKind::Method(method),
        declaring_type,
        declaring_instance,
        ..
    } = *member
    else {
        return None;
    };
    let lookup = |id: &str| store.get_definition(id);
    let declaring_type_arguments = lookup(&declaring_type)
        .and_then(Definition::methods)
        .and_then(|methods| methods.get(name))
        .and_then(|declared| impl_type_arguments(&declaring_instance, &declared.ty, lookup))
        .unwrap_or_default();
    Some(MethodSelection {
        method,
        bound: None,
        declaring_type_arguments,
    })
}

pub(crate) fn method_set_through_embeds(store: &Store, outer: &Type) -> Methods {
    member_set(outer, |id| store.get_definition(id))
        .into_iter()
        .filter_map(|(name, member)| match member.kind {
            MemberKind::Method(method) => Some((name, method)),
            MemberKind::Field { .. } => None,
        })
        .collect()
}

pub fn promoted_members<'d, F>(outer: &Type, lookup: F) -> Vec<(EcoString, ResolvedMember)>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    if !has_embed(outer, lookup) {
        return Vec::new();
    }

    member_set(outer, lookup)
        .into_iter()
        .filter(|(_, member)| member.depth > 0)
        .collect()
}

fn member_set<'d, F>(outer: &Type, lookup: F) -> Vec<(EcoString, ResolvedMember)>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let entries = walk(outer, lookup);

    let mut names: FxHashSet<EcoString> = FxHashSet::default();
    for entry in &entries {
        collect_member_names(&entry.ty, lookup, &mut names);
    }

    names
        .into_iter()
        .filter_map(
            |name| match resolve_in_entries(&entries, outer, &name, lookup) {
                SelectorResolution::Found(member) => Some((name, *member)),
                SelectorResolution::Ambiguous { .. } | SelectorResolution::NotFound => None,
            },
        )
        .collect()
}

pub(crate) fn field_selector_depth(store: &Store, outer: &Type, selector: &str) -> Option<usize> {
    let lookup = |id: &str| store.get_definition(id);
    let mut min: Option<usize> = None;
    for entry in walk(outer, lookup) {
        let Some(id) = entry.ty.get_qualified_id() else {
            continue;
        };
        let Some(definition) = lookup(id) else {
            continue;
        };
        let DefinitionBody::Struct { fields, .. } = &definition.body else {
            continue;
        };
        let forces_export = definition.is_serialized();
        let claimed = fields
            .iter()
            .any(|field| go_names::struct_field_go_name(field, forces_export) == selector);
        if claimed && min.is_none_or(|m| entry.depth < m) {
            min = Some(entry.depth);
        }
    }
    min
}

#[derive(Clone)]
struct Entry {
    ty: Type,
    depth: usize,
    indirect: bool,
    reached_by_multiple_paths: bool,
}

fn walk<'d, F>(outer: &Type, lookup: F) -> Vec<Entry>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let mut walked: Vec<Entry> = Vec::new();
    let mut seen: FxHashSet<Type> = FxHashSet::default();

    let Some(root) = nominal_entry(outer.clone(), 0, false, false) else {
        return walked;
    };
    let mut current = vec![root];
    let mut depth = 0;

    while !current.is_empty() {
        let mut next: Vec<Entry> = Vec::new();

        for entry in &current {
            if !seen.insert(entry.ty.clone()) {
                continue;
            }
            walked.push(entry.clone());

            let Some(id) = entry.ty.get_qualified_id() else {
                continue;
            };
            if lookup(id).is_some_and(Definition::is_interface) {
                continue;
            }
            let Some(fields) = lookup(id).and_then(Definition::fields) else {
                continue;
            };
            for field in fields {
                if !field.is_embedded() {
                    continue;
                }
                let field_ty = instantiate_field(&entry.ty, &field.ty, lookup);
                let (target, is_pointer) = deref_once(&field_ty);
                if let Some(child) = nominal_entry(
                    target,
                    depth + 1,
                    entry.indirect || is_pointer,
                    entry.reached_by_multiple_paths,
                ) {
                    next.push(child);
                }
            }
        }

        current = merge_repeated_types(next);
        depth += 1;
    }

    walked
}

fn resolve_in_entries<'d, F>(
    entries: &[Entry],
    outer: &Type,
    name: &str,
    lookup: F,
) -> SelectorResolution
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let mut by_depth: BTreeMap<usize, Vec<(&Entry, Candidate)>> = BTreeMap::new();
    for entry in entries {
        if let Some(candidate) = declared_member(&entry.ty, name, lookup) {
            by_depth
                .entry(entry.depth)
                .or_default()
                .push((entry, candidate));
        }
    }

    let Some((_, candidates)) = by_depth.into_iter().next() else {
        return SelectorResolution::NotFound;
    };

    if let [(entry, candidate)] = candidates.as_slice()
        && !entry.reached_by_multiple_paths
    {
        if seal_go_name_is_taken(entries, entry.depth, name, candidate, lookup) {
            return SelectorResolution::NotFound;
        }
        return SelectorResolution::Found(Box::new(promote_member(
            outer, entry, candidate, lookup,
        )));
    }

    let mut sources: Vec<Symbol> = candidates
        .iter()
        .map(|(_, c)| c.declaring_type.clone())
        .collect();
    sources.sort();
    sources.dedup();
    SelectorResolution::Ambiguous { sources }
}

fn seal_go_name_is_taken<'d, F>(
    entries: &[Entry],
    depth: usize,
    name: &str,
    candidate: &Candidate,
    lookup: F,
) -> bool
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    if !is_seal_key(name) {
        return false;
    }
    let MemberKind::Method(method) = &candidate.kind else {
        return false;
    };
    let selector = method.source_name.as_str();
    if !selector.starts_with(char::is_uppercase) {
        return false;
    }
    entries
        .iter()
        .filter(|entry| entry.depth <= depth)
        .any(|entry| declares_go_selector(&entry.ty, name, selector, lookup))
}

fn declares_go_selector<'d, F>(ty: &Type, seal_key: &str, selector: &str, lookup: F) -> bool
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let Some(id) = ty.get_qualified_id() else {
        return false;
    };
    let Some(definition) = lookup(id) else {
        return false;
    };
    let go_import = is_go_import(id);
    let claims = |key: &EcoString, method: &Method| {
        key != seal_key && method_go_name(key, method, go_import) == selector
    };
    if definition.is_interface() {
        return methods_for_type(ty, &Default::default(), lookup)
            .iter()
            .any(|(key, method)| claims(key, method));
    }
    let method_claims = definition.methods().is_some_and(|methods| {
        methods
            .iter()
            .any(|(key, method)| !definition.is_ufcs_method(id, key) && claims(key, method))
    });
    if method_claims {
        return true;
    }
    let forces_export = definition.is_serialized();
    definition.fields().is_some_and(|fields| {
        fields
            .iter()
            .any(|field| field_go_name(go_import, field, forces_export) == selector)
    })
}

fn method_go_name(key: &str, method: &Method, go_import: bool) -> String {
    if is_seal_key(key) {
        method.source_name.to_string()
    } else if go_import {
        key.to_string()
    } else if method.visibility.is_public() {
        casing::snake_to_camel(key)
    } else {
        go_names::unexported_method_go_name(key)
    }
}

fn field_go_name(
    go_import: bool,
    field: &StructFieldDefinition,
    forces_export: bool,
) -> Cow<'_, str> {
    if go_import {
        Cow::Borrowed(field.name.as_str())
    } else {
        go_names::struct_field_go_name(field, forces_export)
    }
}

struct Candidate {
    declaring_type: Symbol,
    kind: MemberKind,
}

fn declared_member<'d, F>(ty: &Type, name: &str, lookup: F) -> Option<Candidate>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let id = ty.get_qualified_id()?;

    if lookup(id).is_some_and(Definition::is_interface) {
        let method = method_for_type(ty, &Default::default(), lookup, name)?;
        return Some(Candidate {
            declaring_type: Symbol::from_raw(id),
            kind: MemberKind::Method(method),
        });
    }

    if !lookup(id).is_some_and(|d| d.is_ufcs_method(id, name))
        && let Some(method) = lookup(id)
            .and_then(Definition::methods)
            .and_then(|m| m.get(name))
    {
        return Some(Candidate {
            declaring_type: Symbol::from_raw(id),
            kind: MemberKind::Method(method.with_type(instantiate_method(ty, &method.ty, lookup))),
        });
    }

    if let Some(field) = lookup(id)
        .and_then(Definition::fields)
        .and_then(|fields| fields.iter().find(|f| f.name == name))
    {
        return Some(Candidate {
            declaring_type: Symbol::from_raw(id),
            kind: MemberKind::Field {
                ty: instantiate_field(ty, &field.ty, lookup),
                visibility: field.visibility,
            },
        });
    }

    None
}

fn promote_member<'d, F>(
    outer: &Type,
    entry: &Entry,
    candidate: &Candidate,
    lookup: F,
) -> ResolvedMember
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let kind = match &candidate.kind {
        MemberKind::Field { ty, visibility } => MemberKind::Field {
            ty: ty.clone(),
            visibility: *visibility,
        },
        MemberKind::Method(method) => {
            let receiver_writable = receiver_type(&method.ty.body).is_some_and(Type::is_writable);
            let method_ty = if entry.depth == 0 {
                method.ty.clone()
            } else {
                let pointer =
                    !entry.indirect && receiver_type(&method.ty.body).is_some_and(Type::is_ref);
                let replacement = match (pointer, receiver_writable) {
                    (true, true) => Type::qualified_compound(
                        CompoundKind::Ref,
                        vec![type_queries::writable_ref_pointee(outer, &lookup)],
                        true,
                    ),
                    (true, false) => Type::compound(CompoundKind::Ref, vec![outer.clone()]),
                    (false, true) => outer.clone().make_writable(),
                    (false, false) => outer.clone(),
                };

                TypeScheme {
                    vars: method.ty.vars.clone(),
                    body: method.ty.body.with_replaced_first_param(&replacement),
                }
            };

            MemberKind::Method(method.with_type(method_ty))
        }
    };

    ResolvedMember {
        depth: entry.depth,
        declaring_type: candidate.declaring_type.clone(),
        declaring_instance: Box::new(entry.ty.clone()),
        kind,
    }
}

fn collect_member_names<'d, F>(ty: &Type, lookup: F, names: &mut FxHashSet<EcoString>)
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let Some(id) = ty.get_qualified_id() else {
        return;
    };
    if lookup(id).is_some_and(Definition::is_interface) {
        for key in methods_for_type(ty, &Default::default(), lookup).keys() {
            names.insert(key.clone());
        }
        return;
    }
    if let Some(methods) = lookup(id).and_then(Definition::methods) {
        for key in methods.keys() {
            names.insert(key.clone());
        }
    }
    if let Some(fields) = lookup(id).and_then(Definition::fields) {
        for field in fields {
            names.insert(field.name.clone());
        }
    }
}

fn nominal_entry(
    target: Type,
    depth: usize,
    indirect: bool,
    reached_by_multiple_paths: bool,
) -> Option<Entry> {
    let resolved = target.strip_refs();
    if !resolved.is_nominal() {
        return None;
    }
    Some(Entry {
        ty: resolved,
        depth,
        indirect,
        reached_by_multiple_paths,
    })
}

fn merge_repeated_types(list: Vec<Entry>) -> Vec<Entry> {
    let mut result: Vec<Entry> = Vec::with_capacity(list.len());
    let mut index_of: FxHashMap<Type, usize> = FxHashMap::default();
    for entry in list {
        if let Some(&i) = index_of.get(&entry.ty) {
            result[i].reached_by_multiple_paths = true;
        } else {
            index_of.insert(entry.ty.clone(), result.len());
            result.push(entry);
        }
    }
    result
}

fn deref_once(ty: &Type) -> (Type, bool) {
    if let Some(inner) = ty.inner().filter(|_| ty.is_ref()) {
        (inner, true)
    } else {
        (ty.clone(), false)
    }
}

fn receiver_type(method_ty: &Type) -> Option<&Type> {
    match method_ty.kind() {
        TypeKind::Function(f) => f.params.first().map(|param| &param.ty),
        _ => None,
    }
}

fn declaring_generics<'d, F>(id: &str, lookup: F) -> &'d [Generic]
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match lookup(id).map(|d| &d.body) {
        Some(
            DefinitionBody::Struct { generics, .. }
            | DefinitionBody::Enum { generics, .. }
            | DefinitionBody::TypeAlias { generics, .. },
        ) => generics,
        Some(DefinitionBody::Interface { definition }) => &definition.generics,
        _ => &[],
    }
}

fn instantiate_field<'d, F>(container: &Type, member_ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Some(id) = container.get_qualified_id() else {
        return member_ty.clone();
    };
    let args = container.get_type_params().unwrap_or_default();
    if args.is_empty() {
        return member_ty.clone();
    }
    substitute(
        member_ty,
        &build_substitution_map(declaring_generics(id, lookup), args),
    )
}

fn instantiate_method<'d, F>(container: &Type, method_ty: &TypeScheme, lookup: F) -> TypeScheme
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match impl_type_arguments(container, method_ty, lookup) {
        Some(map) => TypeScheme::mono(substitute(&method_ty.body, &map)),
        None => method_ty.clone(),
    }
}

fn impl_type_arguments<'d, F>(
    container: &Type,
    method_ty: &TypeScheme,
    lookup: F,
) -> Option<SubstitutionMap>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let id = container.get_qualified_id()?;
    let arity = declaring_generics(id, lookup).len();
    let args = container.get_type_params().unwrap_or_default();
    if args.is_empty() || arity == 0 {
        return None;
    }
    if !method_ty.is_generic() {
        return None;
    }
    Some(build_named_substitution_map(&method_ty.vars, args))
}
