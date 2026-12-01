use crate::declare::*;
use crate::types::sealing::unexported_key;
use std::slice::from_ref;
use syntax::program::GoHint;
use syntax::program::GoTypeRecipe;
use syntax::program::GoTypeTerms;

pub(super) fn extract_go_hints(attributes: &[Attribute]) -> Vec<GoHint> {
    extract_attribute_flags(attributes, "go")
        .iter()
        .filter_map(|flag| GoHint::parse(flag))
        .collect()
}

pub(super) fn extract_go_name(attributes: &[Attribute]) -> Option<String> {
    attributes
        .iter()
        .filter(|a| a.name == "go")
        .filter(|a| {
            !a.args
                .iter()
                .any(|arg| matches!(arg, AttributeArg::Flag(_)))
        })
        .find_map(|a| {
            a.args.iter().find_map(|arg| match arg {
                AttributeArg::String(name) => Some(name.clone()),
                _ => None,
            })
        })
}

/// The recipe string from `#[go(collapsed_type_params, "...")]`. This is
/// Go's full type-param in declaration order, each entry as a Lisette type.
pub(super) fn extract_go_type_param_recipe(attributes: &[Attribute]) -> Option<Vec<GoTypeRecipe>> {
    extract_go_flag_string(attributes, "collapsed_type_params")
        .and_then(|recipe| GoTypeRecipe::parse_list(&recipe))
}

pub(super) fn extract_go_type_terms(attributes: &[Attribute]) -> Vec<GoTypeTerms> {
    extract_go_flag_string(attributes, "type_terms")
        .and_then(|terms| GoTypeTerms::parse_list(&terms))
        .unwrap_or_default()
}

pub(super) fn extract_go_superseded_by(attributes: &[Attribute]) -> Option<String> {
    extract_go_flag_string(attributes, "superseded_by")
}

/// The string argument of `#[go(<flag>, "...")]`.
fn extract_go_flag_string(attributes: &[Attribute], flag: &str) -> Option<String> {
    attributes
        .iter()
        .filter(|a| a.name == "go")
        .filter(|a| {
            a.args
                .iter()
                .any(|arg| matches!(arg, AttributeArg::Flag(f) if f == flag))
        })
        .find_map(|a| {
            a.args.iter().find_map(|arg| match arg {
                AttributeArg::String(value) => Some(value.clone()),
                _ => None,
            })
        })
}

pub(super) fn has_display_attribute(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|a| a.name == "display")
}

pub(super) fn has_go_flag(attributes: &[Attribute], flag: &str) -> bool {
    attributes
        .iter()
        .filter(|attribute| attribute.name == "go")
        .flat_map(|attribute| &attribute.args)
        .any(|argument| matches!(argument, AttributeArg::Flag(name) if name == flag))
}

pub(super) fn has_serialization_attribute(attributes: &[Attribute]) -> bool {
    attributes.iter().any(struct_attribute_forces_field_export)
}

pub(super) fn collect_interface_attributes(attributes: &[Attribute]) -> Attributes {
    let mut map = Attributes::default();
    if has_go_flag(attributes, "constraint") {
        map.insert(TypeAttribute::Constraint);
    }
    map
}

pub(super) fn collect_enum_attributes(attributes: &[Attribute]) -> Attributes {
    let mut map = Attributes::default();
    if has_display_attribute(attributes) {
        map.insert(TypeAttribute::Display);
    }
    map
}

pub(super) fn collect_struct_attributes(
    attributes: &[Attribute],
    generics: &[Generic],
) -> Attributes {
    let mut map = Attributes::default();
    if let Some(names) = extract_go_flag_string(attributes, "comparable_if") {
        for name in names.split(',').map(str::trim) {
            if let Some(position) = generics.iter().position(|g| g.name == name) {
                map.require_comparable_argument(position);
            }
        }
    }
    if has_display_attribute(attributes) {
        map.insert(TypeAttribute::Display);
    }
    if has_serialization_attribute(attributes) {
        map.insert(TypeAttribute::Serialized);
    }
    for flag in extract_attribute_flags(attributes, "go") {
        let attribute = match flag.as_str() {
            "closed_domain" => TypeAttribute::ClosedDomain,
            "anon_struct" => TypeAttribute::AnonStruct,
            "hidden_embed" => TypeAttribute::HiddenEmbed,
            "zero_safe" => TypeAttribute::ZeroSafe,
            "zero_unsafe" => TypeAttribute::ZeroUnsafe,
            "hidden_fields" => TypeAttribute::HiddenFields,
            "incomparable" => TypeAttribute::Incomparable,
            "constraint" => TypeAttribute::Constraint,
            _ => continue,
        };
        map.insert(attribute);
    }
    map
}

pub(super) fn check_go_hints(
    attributes: &[Attribute],
    is_typedef: bool,
    sink: &diagnostics::LocalSink,
) {
    for attribute in attributes.iter().filter(|a| a.name == "go") {
        if !is_typedef && !is_user_go_hint(attribute) {
            sink.push(diagnostics::attribute::go_hint_outside_typedef(
                &attribute.span,
            ));
            continue;
        }
        if has_go_flag(from_ref(attribute), "collapsed_type_params")
            && extract_go_type_param_recipe(from_ref(attribute)).is_none()
        {
            sink.push(diagnostics::attribute::invalid_go_type_recipe(
                &attribute.span,
            ));
        }
        if has_go_flag(from_ref(attribute), "type_terms")
            && extract_go_type_terms(from_ref(attribute)).is_empty()
        {
            sink.push(diagnostics::attribute::invalid_go_type_terms(
                &attribute.span,
            ));
        }
        for arg in &attribute.args {
            if let AttributeArg::Flag(flag) = arg
                && GoHint::parse(flag).is_none()
            {
                sink.push(diagnostics::attribute::unknown_go_hint(
                    &attribute.span,
                    flag,
                ));
            }
        }
    }
}

fn is_user_go_hint(attribute: &Attribute) -> bool {
    attribute
        .args
        .iter()
        .all(|argument| matches!(argument, AttributeArg::Flag(flag) if flag == "comma_ok"))
}

pub(super) fn extract_attribute_flags(attributes: &[Attribute], name: &str) -> Vec<String> {
    attributes
        .iter()
        .filter(|a| a.name == name)
        .flat_map(|a| {
            a.args.iter().filter_map(|arg| {
                if let AttributeArg::Flag(name) = arg {
                    Some(name.clone())
                } else {
                    None
                }
            })
        })
        .collect()
}

pub(super) fn extract_attribute_string(attributes: &[Attribute], name: &str) -> Option<String> {
    attributes.iter().filter(|a| a.name == name).find_map(|a| {
        a.args.iter().find_map(|arg| match arg {
            AttributeArg::String(s) => Some(s.clone()),
            _ => None,
        })
    })
}

pub(super) fn seal_method_key(
    attributes: &[Attribute],
    package_id: &str,
    name: &str,
) -> ecow::EcoString {
    let id = extract_attribute_string(attributes, "go")
        .unwrap_or_else(|| format!("{package_id}.{name}"));
    unexported_key(&id)
}
