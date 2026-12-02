use diagnostics::{Edit, Fix};
use rustc_hash::FxHashSet;
use syntax::ast::{Expression, Literal, Span, StructFieldAssignment, StructSpread};
use syntax::program::{DefinitionBody, DotAccessResolution, is_go_import};
use syntax::types::{SubstitutionMap, Type, substitute, unqualified_name};

use super::helpers::replacement_drops_comment;
use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::types::zero::{MapZero, build_substitution, has_zero};

const ZERO_FIELD_THRESHOLD: usize = 3;

pub(crate) fn check_replaceable_with_autofill(expression: &Expression, state: &FileVisitState) {
    let Expression::StructCall {
        name,
        field_assignments,
        spread,
        ty,
        span,
        ..
    } = expression
    else {
        return;
    };
    if !matches!(spread, StructSpread::None) {
        return;
    }

    let zero_count = field_assignments
        .iter()
        .filter(|f| is_obvious_zero(&f.value, state.store))
        .count();
    if zero_count < ZERO_FIELD_THRESHOLD {
        return;
    }

    let Some(unassigned) = unassigned_fields(state.store, ty, name, field_assignments) else {
        return;
    };
    if !unassigned.is_empty() {
        return;
    }
    if !rewrite_would_typecheck(state.store, ty, name, field_assignments, state.package_id()) {
        return;
    }

    let kept = render_kept_fields(state.source(), field_assignments, state.store);
    let struct_name_span = Span::new(span.file_id, span.byte_offset, name.len() as u32);
    let replacement = if kept.is_empty() {
        format!("{name} {{ .. }}")
    } else {
        format!("{name} {{ {kept}, .. }}")
    };
    let mut diagnostic =
        diagnostics::lint::replaceable_with_autofill(&struct_name_span, &kept, name);
    if !replacement_drops_comment(state.source(), *span, &replacement) {
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn render_kept_fields(source: &str, fields: &[StructFieldAssignment], store: &Store) -> String {
    fields
        .iter()
        .filter(|f| !is_obvious_zero(&f.value, store))
        .map(|field| {
            let value_span = field.value.get_span();
            let start = field.name_span.byte_offset as usize;
            let end = (value_span.byte_offset + value_span.byte_length) as usize;
            source
                .get(start..end)
                .map(|s| s.to_string())
                .unwrap_or_else(|| field.name.to_string())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_obvious_zero(value: &Expression, store: &Store) -> bool {
    match value {
        Expression::Literal { literal, .. } => match literal {
            Literal::Integer { value, .. } => *value == 0,
            Literal::Float { value, .. } => *value == 0.0,
            Literal::Boolean(b) => !*b,
            Literal::String { value, .. } => value.is_empty(),
            _ => false,
        },
        Expression::Identifier { value, .. } => value.as_str() == "None",
        Expression::DotAccess { resolution, .. } => is_default_variant(resolution, store),
        _ => false,
    }
}

fn is_default_variant(resolution: &DotAccessResolution, store: &Store) -> bool {
    let DotAccessResolution::EnumVariant { definition, .. } = resolution else {
        return false;
    };
    let Some((enum_id, variant_name)) = definition.as_str().rsplit_once('.') else {
        return false;
    };
    let Some(DefinitionBody::Enum {
        variants,
        default_variant: Some(index),
        ..
    }) = store.get_definition(enum_id).map(|d| &d.body)
    else {
        return false;
    };
    variants
        .get(*index)
        .is_some_and(|variant| variant.name == variant_name)
}

fn is_go_imported(ty: &Type) -> bool {
    let Type::Nominal { id, .. } = ty.strip_refs() else {
        return false;
    };
    is_go_import(&id)
}

fn struct_package(ty: &Type) -> Option<String> {
    let Type::Nominal { id, .. } = ty.strip_refs() else {
        return None;
    };
    id.as_str().split_once('.').map(|(m, _)| m.to_string())
}

fn rewrite_would_typecheck(
    store: &Store,
    ty: &Type,
    name: &str,
    field_assignments: &[StructFieldAssignment],
    from_package: &str,
) -> bool {
    if is_go_imported(ty) {
        return true;
    }
    let Some(unassigned) = unassigned_fields_after_rewrite(store, ty, name, field_assignments)
    else {
        return false;
    };
    let is_cross_package = struct_package(ty).is_some_and(|m| m.as_str() != from_package);
    unassigned.iter().all(|field| {
        (!is_cross_package || field.is_public)
            && has_zero(store, &field.ty, from_package, MapZero::Built).is_ok()
    })
}

struct UnassignedField {
    ty: Type,
    is_public: bool,
}

fn unassigned_fields(
    store: &Store,
    ty: &Type,
    name: &str,
    field_assignments: &[StructFieldAssignment],
) -> Option<Vec<UnassignedField>> {
    let assigned: FxHashSet<&str> = field_assignments.iter().map(|f| f.name.as_str()).collect();
    fields_not_in(store, ty, name, &assigned)
}

fn unassigned_fields_after_rewrite(
    store: &Store,
    ty: &Type,
    name: &str,
    field_assignments: &[StructFieldAssignment],
) -> Option<Vec<UnassignedField>> {
    let kept: FxHashSet<&str> = field_assignments
        .iter()
        .filter(|f| !is_obvious_zero(&f.value, store))
        .map(|f| f.name.as_str())
        .collect();
    fields_not_in(store, ty, name, &kept)
}

fn fields_not_in(
    store: &Store,
    ty: &Type,
    name: &str,
    assigned_names: &FxHashSet<&str>,
) -> Option<Vec<UnassignedField>> {
    let stripped = ty.strip_refs();
    let Type::Nominal {
        id,
        params: type_args,
        ..
    } = &stripped
    else {
        return None;
    };

    let definition = store.get_definition(id.as_str())?;
    match &definition.body {
        DefinitionBody::Struct { fields, .. } => {
            let map = build_substitution(&definition.ty, type_args);
            Some(
                fields
                    .iter()
                    .filter(|f| !assigned_names.contains(f.name.as_str()))
                    .map(|field| UnassignedField {
                        ty: substitute_or_clone(&field.ty, &map),
                        is_public: field.visibility.is_public(),
                    })
                    .collect(),
            )
        }
        DefinitionBody::Enum {
            variants, generics, ..
        } => {
            let variant = variants.by_name(unqualified_name(name))?;
            let mut map = SubstitutionMap::default();
            if generics.len() == type_args.len() {
                for (type_param, type_arg) in generics.iter().zip(type_args.iter()) {
                    map.insert(type_param.name.clone(), type_arg.clone());
                }
            }
            Some(
                variant
                    .fields
                    .iter()
                    .filter(|f| !assigned_names.contains(f.name.as_str()))
                    .map(|field| UnassignedField {
                        ty: substitute_or_clone(&field.ty, &map),
                        is_public: true,
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

fn substitute_or_clone(ty: &Type, map: &SubstitutionMap) -> Type {
    if map.is_empty() {
        ty.clone()
    } else {
        substitute(ty, map)
    }
}
