use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;

use crate::EcoString;
use crate::ast::StructFieldDefinition;
use crate::ast::{EnumVariant, VariantFields};
use crate::attributes;
use crate::casing::{snake_to_camel, snake_to_lower_camel};
use crate::package_id::{is_go_import, is_prelude_symbol};
use crate::program::Methods;
use crate::types::{Type, TypeScheme};

pub const GO_KEYWORDS: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

pub const GO_BUILTINS: &[&str] = &[
    "any",
    "append",
    "cap",
    "clear",
    "close",
    "complex",
    "copy",
    "delete",
    "imag",
    "init",
    "len",
    "make",
    "max",
    "min",
    "new",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "bool",
    "byte",
    "comparable",
    "complex64",
    "complex128",
    "error",
    "float32",
    "float64",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "rune",
    "string",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
    "false",
    "iota",
    "nil",
    "true",
];

pub const ENUM_TAG_FIELD: &str = "Tag";

pub const ENUM_STRINGER_METHOD: &str = "String";
pub const ENUM_GO_STRINGER_METHOD: &str = "GoString";

pub fn unexported_method_go_name(name: &str) -> String {
    escape_keyword(&snake_to_lower_camel(name)).into_owned()
}

pub fn escape_keyword(name: &str) -> Cow<'_, str> {
    if GO_KEYWORDS.contains(&name) {
        Cow::Owned(format!("{}_", name))
    } else {
        Cow::Borrowed(name)
    }
}

pub fn is_go_reserved_word(name: &str) -> bool {
    GO_KEYWORDS.contains(&name) || GO_BUILTINS.contains(&name)
}

pub fn escape_type_name(name: &str) -> Cow<'_, str> {
    if is_go_reserved_word(name) {
        Cow::Owned(format!("{}_", name))
    } else {
        Cow::Borrowed(name)
    }
}

pub fn struct_field_is_exported(field: &StructFieldDefinition, struct_forces_export: bool) -> bool {
    !field.is_embedded()
        && (field.visibility.is_public()
            || struct_forces_export
            || field
                .attributes()
                .iter()
                .any(attributes::field_attribute_forces_export))
}

pub fn struct_field_go_name(
    field: &StructFieldDefinition,
    struct_forces_export: bool,
) -> Cow<'_, str> {
    if let Some(name) = attributes::declared_go_name(field.attributes()) {
        Cow::Borrowed(name)
    } else if struct_field_is_exported(field, struct_forces_export) {
        Cow::Owned(escape_keyword(&snake_to_camel(&field.name)).into_owned())
    } else if field.is_embedded() {
        embedded_field_go_name(field)
    } else {
        Cow::Owned(escape_keyword(&snake_to_lower_camel(&field.name)).into_owned())
    }
}

fn embedded_field_go_name(field: &StructFieldDefinition) -> Cow<'_, str> {
    let declared_in_lisette = field
        .ty
        .strip_refs()
        .get_qualified_id()
        .is_some_and(|id| !is_prelude_symbol(id) && !is_go_import(id));
    if declared_in_lisette {
        escape_type_name(&field.name)
    } else {
        escape_keyword(&field.name)
    }
}

#[derive(Clone)]
pub enum ConformanceCandidate {
    Unresolved,
    Resolved {
        depth: usize,
        owner: EcoString,
        shadowed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumFieldShape {
    Struct,
    TupleSingle,
    TupleMultiple,
}

pub fn enum_field_shape(fields: &VariantFields) -> Option<EnumFieldShape> {
    match fields {
        VariantFields::Unit => None,
        VariantFields::Struct(_) => Some(EnumFieldShape::Struct),
        VariantFields::Tuple(fields) if fields.len() == 1 => Some(EnumFieldShape::TupleSingle),
        VariantFields::Tuple(_) => Some(EnumFieldShape::TupleMultiple),
    }
}

pub fn interface_matches_by_source_name(interface_id: &str, interface_is_public: bool) -> bool {
    !is_go_import(interface_id) && (is_prelude_symbol(interface_id) || !interface_is_public)
}

pub fn conformance_method<'a>(
    methods: &'a Methods,
    interface_id: &str,
    interface_is_public: bool,
    method_name: &str,
    candidate: &dyn Fn(&str) -> ConformanceCandidate,
) -> Option<(&'a EcoString, &'a TypeScheme)> {
    if interface_matches_by_source_name(interface_id, interface_is_public) {
        return methods
            .get_key_value(method_name)
            .map(|(name, method)| (name, &method.ty));
    }
    select_by_emitted_name(
        methods,
        interface_id,
        method_name,
        candidate,
        Exports::AsDeclared,
    )
}

pub fn conformance_method_if_public<'a>(
    methods: &'a Methods,
    interface_id: &str,
    interface_is_public: bool,
    method_name: &str,
    candidate: &dyn Fn(&str) -> ConformanceCandidate,
) -> Option<(&'a EcoString, &'a TypeScheme)> {
    if interface_matches_by_source_name(interface_id, interface_is_public) {
        return None;
    }
    select_by_emitted_name(
        methods,
        interface_id,
        method_name,
        candidate,
        Exports::AllPublic,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exports {
    AsDeclared,
    AllPublic,
}

struct EmittedMethodMatch<'a> {
    depth: usize,
    exact: bool,
    owner: Option<EcoString>,
    name: &'a EcoString,
    ty: &'a TypeScheme,
}

fn select_by_emitted_name<'a>(
    methods: &'a Methods,
    interface_id: &str,
    method_name: &str,
    candidate: &dyn Fn(&str) -> ConformanceCandidate,
    exports: Exports,
) -> Option<(&'a EcoString, &'a TypeScheme)> {
    let want = if is_go_import(interface_id) {
        Cow::Borrowed(method_name)
    } else {
        Cow::Owned(snake_to_camel(method_name))
    };

    let mut matches = Vec::new();
    for (name, method) in methods {
        let ty = &method.ty;
        let exported = method.visibility.is_public();
        let exact = name == method_name;
        let (depth, owner, shadowed) = match candidate(name) {
            ConformanceCandidate::Unresolved => (0, None, false),
            ConformanceCandidate::Resolved {
                depth,
                owner,
                shadowed,
            } => (depth, Some(owner), shadowed),
        };

        if shadowed {
            continue;
        }
        if exports == Exports::AllPublic && (exported || exact) {
            continue;
        }
        let emitted = if exported || exports == Exports::AllPublic {
            Cow::Owned(snake_to_camel(name))
        } else {
            Cow::Owned(snake_to_lower_camel(name))
        };

        if !exact && emitted != *want {
            continue;
        }
        matches.push(EmittedMethodMatch {
            depth,
            exact,
            owner,
            name,
            ty,
        });
    }
    let depth = matches.iter().map(|candidate| candidate.depth).min()?;
    matches.retain(|candidate| candidate.depth == depth);
    if matches
        .iter()
        .any(|candidate| candidate.owner.as_ref() != matches[0].owner.as_ref())
    {
        return None;
    }
    matches
        .into_iter()
        .min_by_key(|candidate| (!candidate.exact, candidate.name.clone()))
        .map(|candidate| (candidate.name, candidate.ty))
}

pub(crate) fn is_builtin_enum_member(go_name: &str) -> bool {
    go_name == ENUM_TAG_FIELD
        || go_name == ENUM_STRINGER_METHOD
        || go_name == ENUM_GO_STRINGER_METHOD
}

pub fn enum_field_go_name(
    variant_name: &str,
    field_name: &str,
    field_index: usize,
    shape: EnumFieldShape,
    enum_name: &str,
) -> String {
    if shape == EnumFieldShape::Struct {
        let base = snake_to_camel(field_name);
        if is_builtin_enum_member(&base) {
            escape_keyword(&format!("{}{}", variant_name, base)).into_owned()
        } else {
            escape_keyword(&base).into_owned()
        }
    } else if shape == EnumFieldShape::TupleSingle {
        let base = variant_name.to_string();
        if is_builtin_enum_member(&base) {
            format!("{}{}_", enum_name, base)
        } else {
            base
        }
    } else {
        let base = format!("{}{}", variant_name, field_index);
        if is_builtin_enum_member(&base) {
            format!("{}{}_{}", enum_name, variant_name, field_index)
        } else {
            base
        }
    }
}

pub fn enum_field_slots(enum_name: &str, variants: &[EnumVariant]) -> Vec<Vec<String>> {
    let mut slots: Vec<Vec<String>> = variants
        .iter()
        .map(|variant| match enum_field_shape(&variant.fields) {
            None => Vec::new(),
            Some(shape) => variant
                .fields
                .iter()
                .enumerate()
                .map(|(index, field)| {
                    enum_field_go_name(&variant.name, &field.name, index, shape, enum_name)
                })
                .collect(),
        })
        .collect();

    let contested = contested_slots(variants, &slots);
    if contested.is_empty() {
        return slots;
    }

    for (variant, names) in variants.iter().zip(&mut slots) {
        if enum_field_shape(&variant.fields) != Some(EnumFieldShape::Struct) {
            continue;
        }
        for (field, name) in variant.fields.iter().zip(names) {
            if contested.contains(name.as_str()) {
                *name = escape_keyword(&format!("{}{}", variant.name, snake_to_camel(&field.name)))
                    .into_owned();
            }
        }
    }

    slots
}

fn contested_slots(variants: &[EnumVariant], slots: &[Vec<String>]) -> FxHashSet<String> {
    let mut claimed: FxHashMap<&str, &Type> = FxHashMap::default();
    let mut contested = FxHashSet::default();

    for (variant, names) in variants.iter().zip(slots) {
        for (field, name) in variant.fields.iter().zip(names) {
            if field.ty.is_error() {
                continue;
            }
            match claimed.get(name.as_str()) {
                None => {
                    claimed.insert(name, &field.ty);
                }
                Some(first) if **first != field.ty => {
                    contested.insert(name.clone());
                }
                Some(_) => {}
            }
        }
    }

    contested
}
