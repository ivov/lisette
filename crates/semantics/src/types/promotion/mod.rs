use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::collections::BTreeMap;

use syntax::ast::{Generic, StructFieldDefinition, Visibility};
use syntax::go_names;
use syntax::program::{
    Definition, DefinitionBody, Method, Methods, is_go_import, method_for_type, methods_for_type,
};
use syntax::types::{
    self, CompoundKind, SubstitutionMap, Symbol, Type, build_named_substitution_map,
    build_substitution_map, substitute,
};

use crate::model::store::Store;
use crate::types::sealing::is_unexported_key;

#[cfg(test)]
mod tests;

/// A method that member lookup selected for a receiver type.
pub(crate) struct MethodSelection {
    pub(crate) method: Method,
    /// The bound that declares the method, when the receiver is a type parameter.
    pub(crate) bound: Option<Type>,
    /// The type arguments of the embed that declares a promoted method, which the method type already substitutes.
    pub(crate) owner_arguments: SubstitutionMap,
}

#[derive(Clone, Debug)]
pub enum MemberKind {
    Field {
        ty: Type,
        visibility: Visibility,
    },
    /// `ty` already carries the effective receiver: value embeds keep the
    /// declared receiver, promoted methods are re-pointed at the embedder.
    Method(Method),
}

#[derive(Clone, Debug)]
pub struct ResolvedMember {
    pub(crate) depth: usize,
    pub declaring_type: Symbol,
    pub declaring_instance: Box<Type>,
    pub kind: MemberKind,
}

#[derive(Clone, Debug)]
pub enum Resolution {
    Found(ResolvedMember),
    Ambiguous { sources: Vec<Symbol> },
    NotFound,
}

pub fn has_direct_embed(store: &Store, ty: &Type) -> bool {
    has_embed(ty, |id| store.get_definition(id))
}

/// Whether `ty` embeds anything: the cheap precondition for `walk`.
fn has_embed<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let Type::Nominal { id, .. } = selector_receiver(ty, lookup) else {
        return false;
    };
    lookup(id.as_str())
        .and_then(Definition::fields)
        .is_some_and(|fields| fields.iter().any(|field| field.is_embedded()))
}

pub fn resolve_selector(store: &Store, outer: &Type, name: &str) -> Resolution {
    let lookup = |id: &str| store.get_definition(id);
    let entries = walk(outer, lookup);
    resolve_in_entries(&entries, outer, name, lookup)
}

pub(crate) fn selector_receiver<'d>(
    ty: &Type,
    lookup: impl Fn(&str) -> Option<&'d Definition>,
) -> Type {
    let mut current = ty.unwrap_forall().strip_refs();
    let mut seen = FxHashSet::default();
    while let Type::Nominal {
        id,
        params: parameters,
        writable,
    } = &current
    {
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(definition) = lookup(id) else { break };
        if definition
            .methods()
            .is_some_and(|methods| !methods.is_empty())
        {
            break;
        }
        let Some(target) = definition.instantiate_alias_target(parameters, *writable) else {
            break;
        };
        current = target.unwrap_forall().strip_refs();
    }
    current
}

/// One promoted or own method, without building the whole promoted set.
pub(crate) fn promoted_method(store: &Store, outer: &Type, name: &str) -> Option<MethodSelection> {
    let Resolution::Found(ResolvedMember {
        kind: MemberKind::Method(method),
        declaring_type,
        declaring_instance,
        ..
    }) = resolve_selector(store, outer, name)
    else {
        return None;
    };
    let owner_arguments = match store.get_definition(&declaring_type).map(|owner| &owner.ty) {
        Some(Type::Forall { vars, .. }) => build_named_substitution_map(
            vars,
            declaring_instance.get_type_params().unwrap_or_default(),
        ),
        _ => SubstitutionMap::default(),
    };
    Some(MethodSelection {
        method,
        bound: None,
        owner_arguments,
    })
}

pub(crate) fn promoted_method_set(store: &Store, outer: &Type) -> Methods {
    member_set(outer, |id| store.get_definition(id))
        .into_iter()
        .filter_map(|(name, member)| match member.kind {
            MemberKind::Method(method) => Some((name, method)),
            MemberKind::Field { .. } => None,
        })
        .collect()
}

/// The members `outer` gains from its embeds. Its own members are already
/// reachable, and an ambiguous name is not a valid selector.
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

/// Every selector `outer` resolves, own and promoted, one winner per name.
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
                Resolution::Found(member) => Some((name, member)),
                Resolution::Ambiguous { .. } | Resolution::NotFound => None,
            },
        )
        .collect()
}

/// Shallowest depth at which any field of `outer` emits `selector` as its Go name.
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
    /// A pointer edge was crossed on the path to this subobject.
    indirect: bool,
    /// Reached by more than one path at this depth, so its members collide.
    multiples: bool,
}

fn walk<'d, F>(outer: &Type, lookup: F) -> Vec<Entry>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let mut visited: Vec<Entry> = Vec::new();
    let mut seen: FxHashSet<Type> = FxHashSet::default();

    let Some(root) = nominal_entry(outer.clone(), 0, false, false, lookup) else {
        return visited;
    };
    let mut current = vec![root];
    let mut depth = 0;

    while !current.is_empty() {
        let mut next: Vec<Entry> = Vec::new();

        for entry in &current {
            // Seen at a shallower depth: shadows here, and breaks cycles.
            if !seen.insert(entry.ty.clone()) {
                continue;
            }
            visited.push(entry.clone());

            // Interfaces contribute their method set but have no fields to descend.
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
                let resolved_field = types::unalias(&field_ty, lookup);
                let (target, is_pointer) = deref_once(&resolved_field);
                if let Some(child) = nominal_entry(
                    target,
                    depth + 1,
                    entry.indirect || is_pointer,
                    entry.multiples,
                    lookup,
                ) {
                    next.push(child);
                }
            }
        }

        current = consolidate(next);
        depth += 1;
    }

    visited
}

/// Resolve `name` to its shallowest candidate; a lone non-`multiples` hit wins,
/// anything else is ambiguous.
fn resolve_in_entries<'d, F>(entries: &[Entry], outer: &Type, name: &str, lookup: F) -> Resolution
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let mut by_depth: BTreeMap<usize, Vec<(&Entry, Candidate)>> = BTreeMap::new();
    for entry in entries {
        if let Some(candidate) = entry_candidate(&entry.ty, name, lookup) {
            by_depth
                .entry(entry.depth)
                .or_default()
                .push((entry, candidate));
        }
    }

    let Some((_, candidates)) = by_depth.into_iter().next() else {
        return Resolution::NotFound;
    };

    if let [(entry, candidate)] = candidates.as_slice()
        && !entry.multiples
    {
        if hidden_exported_seal(entries, entry.depth, name, candidate, lookup) {
            return Resolution::NotFound;
        }
        return Resolution::Found(build_member(outer, entry, candidate, lookup));
    }

    let mut sources: Vec<Symbol> = candidates
        .iter()
        .map(|(_, c)| c.declaring_type.clone())
        .collect();
    sources.sort();
    sources.dedup();
    Resolution::Ambiguous { sources }
}

/// Whether a member at the seal's depth or above emits the same Go name as this exported seal.
fn hidden_exported_seal<'d, F>(
    entries: &[Entry],
    depth: usize,
    name: &str,
    candidate: &Candidate,
    lookup: F,
) -> bool
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    if !is_unexported_key(name) {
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

/// Whether `ty` declares a member other than `seal_key` that emits `selector` as its Go name.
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
            .any(|(key, method)| !definition.is_ufcs_method(key) && claims(key, method))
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
    if is_unexported_key(key) {
        method.source_name.to_string()
    } else if go_import {
        key.to_string()
    } else if method.visibility.is_public() {
        go_names::snake_to_camel(key)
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

/// The field or method a type declares under `name`. A method shadows a
/// same-named field, as gc checks attached methods first.
fn entry_candidate<'d, F>(ty: &Type, name: &str, lookup: F) -> Option<Candidate>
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

    if !lookup(id).is_some_and(|d| d.is_ufcs_method(name))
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

fn build_member<'d, F>(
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
            let receiver_writable = receiver_type(&method.ty).is_some_and(Type::is_writable);
            let method_ty = if entry.depth == 0 {
                method.ty.clone()
            } else {
                let pointer = !entry.indirect && method_has_pointer_receiver(&method.ty);
                let replacement = match (pointer, receiver_writable) {
                    (true, true) => Type::qualified_compound(
                        CompoundKind::Ref,
                        vec![types::writable_ref_pointee(outer, &lookup)],
                        true,
                    ),
                    (true, false) => ref_of(outer),
                    (false, true) => outer.clone().make_writable(),
                    (false, false) => outer.clone(),
                };
                method.ty.with_replaced_first_param(&replacement)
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

/// Every field and method name a type exposes.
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

/// Build an entry for `target` if it resolves (through aliases) to a nominal type.
fn nominal_entry<'d, F>(
    target: Type,
    depth: usize,
    indirect: bool,
    multiples: bool,
    lookup: F,
) -> Option<Entry>
where
    F: Copy + Fn(&str) -> Option<&'d Definition>,
{
    let resolved = selector_receiver(&target, lookup);
    if !matches!(resolved, Type::Nominal { .. }) {
        return None;
    }
    Some(Entry {
        ty: resolved,
        depth,
        indirect,
        multiples,
    })
}

/// gc's `consolidateMultiples`: dedup by type, flagging any reached by more than
/// one path so its members resolve as ambiguous.
fn consolidate(list: Vec<Entry>) -> Vec<Entry> {
    let mut result: Vec<Entry> = Vec::with_capacity(list.len());
    let mut index_of: FxHashMap<Type, usize> = FxHashMap::default();
    for entry in list {
        if let Some(&i) = index_of.get(&entry.ty) {
            result[i].multiples = true;
        } else {
            index_of.insert(entry.ty.clone(), result.len());
            result.push(entry);
        }
    }
    result
}

/// Strip one `Ref`, reporting whether it was present (a pointer edge).
fn deref_once(ty: &Type) -> (Type, bool) {
    if let Some(inner) = ty.inner().filter(|_| ty.is_ref()) {
        (inner, true)
    } else {
        (ty.clone(), false)
    }
}

fn method_has_pointer_receiver(method_ty: &Type) -> bool {
    matches!(receiver_type(method_ty), Some(ty) if ty.is_ref())
}

fn receiver_type(method_ty: &Type) -> Option<&Type> {
    let body = match method_ty {
        Type::Forall { body, .. } => body.as_ref(),
        other => other,
    };
    match body {
        Type::Function(f) => f.params.first().map(|param| &param.ty),
        _ => None,
    }
}

fn ref_of(ty: &Type) -> Type {
    Type::compound(CompoundKind::Ref, vec![ty.clone()])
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

fn instantiate_method<'d, F>(container: &Type, method_ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Some(id) = container.get_qualified_id() else {
        return method_ty.clone();
    };
    let arity = declaring_generics(id, lookup).len();
    let args = container.get_type_params().unwrap_or_default();
    if args.is_empty() || arity == 0 {
        return method_ty.clone();
    }
    let Type::Forall { vars, body } = method_ty else {
        return method_ty.clone();
    };
    let map = build_named_substitution_map(vars, args);
    substitute(body, &map)
}
