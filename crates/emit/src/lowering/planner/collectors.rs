use rustc_hash::{FxHashMap, FxHashSet};
use std::ptr;

use crate::lookup::facts::definition_key::DeclaredName;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::package_names::PackageNames;
use crate::target::names::go_name;
use crate::target::types::enum_layout::EnumForm;
use syntax::EcoString;
use syntax::ast::{Expression, Generic, Visibility};
use syntax::program::File;
use syntax::resolution::DotAccessResolution;
use syntax::types::Symbol;

pub(in crate::lowering) fn collect_escape_remap(
    names: &PackageNames,
    files: &[&File],
) -> FxHashMap<String, String> {
    let entries: Vec<(&str, String)> = files
        .iter()
        .flat_map(|f| &f.items)
        .filter_map(|item| {
            let Expression::Function {
                name,
                visibility: Visibility::Private,
                ..
            } = item
            else {
                return None;
            };
            let natural =
                go_name::escape_reserved(&go_name::snake_to_lower_camel(name)).into_owned();
            Some((name.as_str(), natural))
        })
        .collect();

    let taken: FxHashSet<String> = entries
        .iter()
        .filter(|(name, natural)| *name == natural)
        .map(|(_, natural)| natural.clone())
        .collect();
    let pending = entries
        .iter()
        .filter(|(name, natural)| *name != natural)
        .map(|(name, natural)| (*name, natural.as_str()));
    assign_fresh_names(names, taken, pending)
}

pub(in crate::lowering) fn collect_generic_renames(
    names: &PackageNames,
    files: &[&File],
) -> FxHashMap<String, String> {
    let mut generic_names: FxHashSet<EcoString> = FxHashSet::default();
    for item in files.iter().flat_map(|file| &file.items) {
        collect_item_generic_names(item, &mut generic_names);
    }
    if generic_names.is_empty() {
        return FxHashMap::default();
    }

    let mut colliding: Vec<&EcoString> = generic_names
        .iter()
        .filter(|name| names.is_package_block_name(go_name::escape_type_name(name).as_ref()))
        .collect();
    if colliding.is_empty() {
        return FxHashMap::default();
    }
    colliding.sort();

    let taken: FxHashSet<String> = generic_names.iter().map(EcoString::to_string).collect();
    let pending = colliding
        .into_iter()
        .map(|name| (name.as_str(), name.as_str()));
    assign_fresh_names(names, taken, pending)
}

fn assign_fresh_names<'n>(
    names: &PackageNames,
    mut taken: FxHashSet<String>,
    pending: impl Iterator<Item = (&'n str, &'n str)>,
) -> FxHashMap<String, String> {
    let mut renames = FxHashMap::default();
    for (name, base) in pending {
        let fresh = names.fresh_package_name(base, |candidate| taken.contains(candidate));
        taken.insert(fresh.clone());
        renames.insert(name.to_string(), fresh);
    }
    renames
}

pub(in crate::lowering) fn collect_omitted_make_functions(
    facts: &EmitFacts<'_>,
    files: &[&File],
) -> FxHashMap<Symbol, FxHashSet<EcoString>> {
    let mut omitted: FxHashMap<Symbol, FxHashSet<EcoString>> = FxHashMap::default();
    for item in files.iter().flat_map(|file| &file.items) {
        let Expression::Enum {
            visibility,
            variants,
            ..
        } = item
        else {
            continue;
        };
        let enum_id = facts.qualified_current(DeclaredName::declared(item));
        let layout = facts.enum_layout(&enum_id);
        if !matches!(visibility, Visibility::Private) && layout.form != EnumForm::Integer {
            continue;
        }
        let names: FxHashSet<EcoString> = variants
            .iter()
            .filter(|variant| layout.builds_inline(layout.variant(&variant.name)))
            .map(|variant| variant.name.clone())
            .collect();
        if !names.is_empty() {
            omitted.insert(enum_id, names);
        }
    }
    if !omitted.is_empty() {
        for item in files.iter().flat_map(|file| &file.items) {
            keep_variants_used_as_values(item, None, &mut omitted);
        }
    }
    omitted
}

fn keep_variants_used_as_values(
    expression: &Expression,
    callee: Option<&Expression>,
    omitted: &mut FxHashMap<Symbol, FxHashSet<EcoString>>,
) {
    let child_callee = if let Expression::Call {
        expression: called, ..
    } = expression
    {
        Some(called.unwrap_value_wrappers())
    } else {
        callee
    };
    expression.for_each_child(|child| keep_variants_used_as_values(child, child_callee, omitted));
    if callee.is_some_and(|callee| ptr::eq(callee, expression)) {
        return;
    }
    let (symbol, ty) = if let Expression::Identifier { resolution, ty, .. } = expression {
        (resolution.definition(), ty)
    } else if let Expression::DotAccess {
        resolution: DotAccessResolution::EnumVariant { definition, .. },
        ty,
        ..
    } = expression
    {
        (Some(definition.as_str()), ty)
    } else {
        return;
    };
    if ty.as_function_type().is_some()
        && let Some((enum_id, variant)) = symbol.and_then(|symbol| symbol.rsplit_once('.'))
        && let Some(variants) = omitted.get_mut(enum_id)
    {
        variants.remove(variant);
    }
}

fn collect_item_generic_names(item: &Expression, out: &mut FxHashSet<EcoString>) {
    let extend = |out: &mut FxHashSet<EcoString>, generics: &[Generic]| {
        out.extend(generics.iter().map(|g| g.name.clone()));
    };
    match item {
        Expression::Function { generics, .. }
        | Expression::Struct { generics, .. }
        | Expression::Enum { generics, .. }
        | Expression::TypeAlias { generics, .. } => extend(out, generics),
        Expression::Interface {
            generics,
            method_signatures,
            ..
        } => {
            extend(out, generics);
            for method in method_signatures {
                if let Expression::Function { generics, .. } = method {
                    extend(out, generics);
                }
            }
        }
        Expression::ImplBlock {
            generics, methods, ..
        } => {
            extend(out, generics);
            for method in methods {
                if let Expression::Function { generics, .. } = method {
                    extend(out, generics);
                }
            }
        }
        Expression::Const { .. }
        | Expression::VariableDeclaration { .. }
        | Expression::PackageImport { .. }
        | body_expression!() => {}
    }
}
