use crate::inspect::walk::FileVisitState;
use diagnostics::{Lint, LocalSink};
use rustc_hash::FxHashSet;
use syntax::ast::{Attribute, AttributeArg, Expression, StructFieldDefinition};
use syntax::attributes;
use syntax::attributes::is_serialization_key;

pub(super) fn check_function_and_type_alias_attributes(
    expression: &Expression,
    state: &FileVisitState,
) {
    let attributes = match expression {
        Expression::Function { attributes, .. } | Expression::TypeAlias { attributes, .. } => {
            attributes
        }
        _ => return,
    };

    for attribute in attributes {
        check_unknown_attribute(attribute, state.sink);
    }
    check_misplaced_default(attributes, state.sink);
}

pub(super) fn check_enum_attributes(expression: &Expression, state: &FileVisitState) {
    let Expression::Enum {
        attributes,
        variants,
        ..
    } = expression
    else {
        return;
    };

    for attribute in attributes {
        check_unknown_attribute(attribute, state.sink);
    }
    check_misplaced_default(attributes, state.sink);

    for variant in variants {
        for attribute in &variant.attributes {
            check_unknown_attribute(attribute, state.sink);
            check_variant_attribute_target(attribute, state.sink);
        }
    }
}

fn check_variant_attribute_target(attribute: &Attribute, sink: &LocalSink) {
    let applies_to_variant = attributes::lookup(&attribute.name)
        .is_some_and(|info| info.applies_to(attributes::AttributeTarget::EnumVariant));
    if !applies_to_variant && attributes::is_known_attribute(&attribute.name) {
        sink.push(diagnostics::attribute::attribute_not_on_enum_variant(
            &attribute.name,
            &attribute.span,
        ));
    }
}

fn check_misplaced_default(attributes: &[Attribute], sink: &LocalSink) {
    for attribute in attributes.iter().filter(|a| a.name == "default") {
        sink.push(diagnostics::attribute::default_not_on_enum_variant(
            &attribute.span,
        ));
    }
}

pub(super) fn check_struct_attributes(expression: &Expression, state: &FileVisitState) {
    let sink = state.sink;
    let Expression::Struct {
        attributes: struct_attributes,
        fields,
        ..
    } = expression
    else {
        return;
    };

    for attribute in struct_attributes {
        check_unknown_attribute(attribute, sink);
        check_unknown_tag_options(attribute, sink);
        check_conflicting_case_transforms(attribute, sink);
    }
    check_misplaced_default(struct_attributes, sink);

    let struct_keys: FxHashSet<&str> = struct_attributes
        .iter()
        .filter_map(|a| struct_tag_key(a))
        .filter(|k| is_serialization_key(k))
        .collect();

    for field in fields {
        check_field_attributes(field, &struct_keys, sink);
    }
}

fn check_unknown_attribute(attribute: &Attribute, sink: &LocalSink) {
    let name = &attribute.name;

    if !attributes::is_known_attribute(name) {
        sink.push(diagnostics::lint::unknown_attribute(
            &attribute.span,
            name,
            &attributes::known_attribute_names(),
        ));
    }

    if name == "allow" {
        for arg in &attribute.args {
            if let AttributeArg::Flag(lint_name) = arg
                && Lint::from_name(lint_name).is_none()
            {
                sink.push(diagnostics::lint::unknown_lint(&attribute.span, lint_name));
            }
        }
    }
}

fn check_field_attributes(
    field: &StructFieldDefinition,
    struct_keys: &FxHashSet<&str>,
    sink: &LocalSink,
) {
    let mut seen_keys: Vec<(&str, &Attribute)> = Vec::new();

    for attribute in field.attributes() {
        let attribute_key = struct_tag_key(attribute);

        check_unknown_attribute(attribute, sink);
        check_unknown_tag_options(attribute, sink);

        if let Some(key) = attribute_key
            && is_serialization_key(key)
            && !struct_keys.contains(key)
        {
            sink.push(
                diagnostics::attribute::field_attribute_without_struct_attribute(
                    &attribute.span,
                    key,
                ),
            );
        }

        if let Some(key) = attribute_key {
            if let Some((_, first_attribute)) = seen_keys.iter().find(|(k, _)| *k == key) {
                sink.push(diagnostics::attribute::duplicate_tag_key(
                    &attribute.span,
                    key,
                    &first_attribute.span,
                ));
            } else {
                seen_keys.push((key, attribute));
            }
        }

        check_conflicting_case_transforms(attribute, sink);

        check_tag_with_alias(attribute, sink);
    }
    check_misplaced_default(field.attributes(), sink);
}

fn struct_tag_key(attribute: &Attribute) -> Option<&str> {
    if attribute.name == "tag" {
        match attribute.args.first() {
            Some(AttributeArg::String(key)) => Some(key),
            Some(AttributeArg::Raw(raw)) => key_from_raw_tag(raw),
            _ => None,
        }
    } else {
        Some(&attribute.name)
    }
}

fn key_from_raw_tag(raw: &str) -> Option<&str> {
    raw.split(':').next().filter(|k| !k.is_empty())
}

const KNOWN_TAG_OPTIONS: &[&str] = &[
    "snake_case",
    "camel_case",
    "omitempty",
    "omitzero",
    "skip",
    "string",
];

const NEGATABLE_TAG_OPTIONS: &[&str] = &["omitempty", "omitzero"];

fn check_unknown_tag_options(attribute: &Attribute, sink: &LocalSink) {
    let is_serialization = is_serialization_key(&attribute.name);
    let is_structured_tag = attribute.name == "tag"
        && attribute
            .args
            .first()
            .map(|a| matches!(a, AttributeArg::String(_)))
            .unwrap_or(false);

    if !is_serialization && !is_structured_tag {
        return;
    }

    let skip_count = if is_structured_tag { 1 } else { 0 };

    for (i, arg) in attribute.args.iter().enumerate() {
        if is_structured_tag && i < skip_count {
            continue;
        }

        match arg {
            AttributeArg::Flag(flag) => {
                if !KNOWN_TAG_OPTIONS.contains(&flag.as_str()) {
                    sink.push(diagnostics::lint::unknown_tag_option(&attribute.span, flag));
                }
            }
            AttributeArg::NegatedFlag(flag) if !NEGATABLE_TAG_OPTIONS.contains(&flag.as_str()) => {
                sink.push(diagnostics::lint::unknown_tag_option(
                    &attribute.span,
                    &format!("!{}", flag),
                ));
            }
            _ => {}
        }
    }
}

fn check_conflicting_case_transforms(attribute: &Attribute, sink: &LocalSink) {
    let mut has_snake_case = false;
    let mut has_camel_case = false;

    for arg in &attribute.args {
        if let AttributeArg::Flag(flag) = arg {
            match flag.as_str() {
                "snake_case" => has_snake_case = true,
                "camel_case" => has_camel_case = true,
                _ => {}
            }
        }
    }

    if has_snake_case && has_camel_case {
        sink.push(diagnostics::attribute::conflicting_case_transforms(
            &attribute.span,
        ));
    }
}

fn check_tag_with_alias(attribute: &Attribute, sink: &LocalSink) {
    if attribute.name != "tag" {
        return;
    }

    let key = match attribute.args.first() {
        Some(AttributeArg::Raw(raw)) => key_from_raw_tag(raw),
        Some(AttributeArg::String(s)) => Some(s.as_str()),
        _ => None,
    };

    if let Some(key) = key
        && is_serialization_key(key)
    {
        sink.push(diagnostics::lint::tag_has_alias(&attribute.span, key));
    }
}
