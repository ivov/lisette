use diagnostics::attribute;
use diagnostics::lint;
use diagnostics::lint::NeverEmptyType;
use syntax::ast::{Attribute, AttributeArg, Expression, Span, StructFieldDefinition, StructFields};
use syntax::attributes::struct_attribute_forces_field_export;
use syntax::program::DefinitionBody;
use syntax::struct_tags::{field_tag, go_tag_value};
use syntax::types::{SimpleKind, Type, TypeKind, unqualified_name};

use crate::inspect::walk::FileVisitState;

const JSON_KEY: &str = "json";

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Struct {
        attributes, fields, ..
    } = expression
    else {
        return;
    };

    let StructFields::Record(fields) = fields else {
        return;
    };
    if attributes.is_empty() && fields.iter().all(|field| field.attributes().is_empty()) {
        return;
    }
    let struct_tag = struct_json_tag(attributes);

    for field in fields.iter().filter(|field| !field.is_embedded()) {
        let source = omitempty_source(field, struct_tag.as_ref());
        if let Some(variant) = integer_enum_zero_variant(state, &field.ty) {
            if json_drops_zero_value(field, attributes) {
                let (span, set_by) = source.map_or_else(
                    || (raw_attribute_span(field), None),
                    |source| (source.span, source.set_by),
                );
                state
                    .sink
                    .push(attribute::omitempty_drops_variant(span, set_by, &variant));
            }
            continue;
        }
        let Some(source) = source else {
            continue;
        };
        let Some(never_empty) = never_empty_type(state, &field.ty, source.omitzero) else {
            continue;
        };
        state.sink.push(lint::ineffective_omitempty(
            source.span,
            never_empty,
            source.set_by,
        ));
    }
}

#[derive(Clone, Copy, Default)]
struct JsonTagSettings {
    omitempty: Option<bool>,
    omitzero: Option<bool>,
}

impl JsonTagSettings {
    fn apply(&mut self, arguments: &[AttributeArg]) {
        if let Some(setting) = flag_setting(arguments, "omitempty") {
            self.omitempty = Some(setting);
        }
        if let Some(setting) = flag_setting(arguments, "omitzero") {
            self.omitzero = Some(setting);
        }
    }

    fn has_omitempty_without_omitzero(self) -> bool {
        self.omitempty == Some(true) && self.omitzero != Some(true)
    }
}

struct StructJsonTag<'a> {
    span: &'a Span,
    settings: JsonTagSettings,
}

struct OmitemptySource<'a> {
    span: &'a Span,
    set_by: Option<&'a Span>,
    omitzero: Option<bool>,
}

fn struct_json_tag(attributes: &[Attribute]) -> Option<StructJsonTag<'_>> {
    let mut tag: Option<StructJsonTag> = None;
    for attribute in attributes {
        if !struct_attribute_forces_field_export(attribute) {
            continue;
        }
        let Some(JsonTag::Arguments(arguments)) = json_tag(attribute) else {
            continue;
        };
        let tag = tag.get_or_insert(StructJsonTag {
            span: &attribute.span,
            settings: JsonTagSettings::default(),
        });
        tag.settings.apply(arguments);
        if flag_setting(arguments, "omitempty") == Some(true) {
            tag.span = &attribute.span;
        }
    }
    tag
}

fn omitempty_source<'a>(
    field: &'a StructFieldDefinition,
    struct_tag: Option<&StructJsonTag<'a>>,
) -> Option<OmitemptySource<'a>> {
    for attribute in field.attributes() {
        let arguments = match json_tag(attribute) {
            None => continue,
            Some(JsonTag::RawString) => return None,
            Some(JsonTag::Arguments(arguments)) => arguments,
        };
        if attribute.name == JSON_KEY && arguments.iter().any(is_raw) {
            return None;
        }
        if has_flag(arguments, "skip") {
            return None;
        }
        let mut settings = match attribute.name.as_str() {
            "tag" => JsonTagSettings::default(),
            _ => struct_tag.map(|tag| tag.settings).unwrap_or_default(),
        };
        let own_omitempty = flag_setting(arguments, "omitempty") == Some(true);
        settings.apply(arguments);
        if !settings.has_omitempty_without_omitzero() {
            return None;
        }
        return Some(if own_omitempty {
            OmitemptySource {
                span: &attribute.span,
                set_by: None,
                omitzero: settings.omitzero,
            }
        } else {
            OmitemptySource {
                span: &field.name_span,
                set_by: struct_tag.map(|tag| tag.span),
                omitzero: settings.omitzero,
            }
        });
    }

    let tag = struct_tag?;
    tag.settings
        .has_omitempty_without_omitzero()
        .then_some(OmitemptySource {
            span: &field.name_span,
            set_by: Some(tag.span),
            omitzero: tag.settings.omitzero,
        })
}

enum JsonTag<'a> {
    RawString,
    Arguments(&'a [AttributeArg]),
}

fn json_tag(attribute: &Attribute) -> Option<JsonTag<'_>> {
    if attribute.name == JSON_KEY {
        return Some(JsonTag::Arguments(&attribute.args));
    }
    if attribute.name != "tag" {
        return None;
    }
    match attribute.args.first()? {
        AttributeArg::String(key) if key == JSON_KEY => {
            Some(JsonTag::Arguments(&attribute.args[1..]))
        }
        AttributeArg::Raw(raw) if raw.split(':').next() == Some(JSON_KEY) => {
            Some(JsonTag::RawString)
        }
        _ => None,
    }
}

fn is_raw(argument: &AttributeArg) -> bool {
    matches!(argument, AttributeArg::Raw(_))
}

fn has_flag(arguments: &[AttributeArg], name: &str) -> bool {
    arguments
        .iter()
        .any(|argument| matches!(argument, AttributeArg::Flag(flag) if flag == name))
}

fn flag_setting(arguments: &[AttributeArg], name: &str) -> Option<bool> {
    arguments.iter().rev().find_map(|argument| match argument {
        AttributeArg::Flag(flag) if flag == name => Some(true),
        AttributeArg::NegatedFlag(flag) if flag == name => Some(false),
        _ => None,
    })
}

fn never_empty_type(
    state: &FileVisitState,
    ty: &Type,
    omitzero: Option<bool>,
) -> Option<NeverEmptyType> {
    if omitzero != Some(false) && ty.is_option() {
        return None;
    }
    match state.store.underlying_type(ty).into_kind() {
        TypeKind::Array { length, .. } if length > 0 => Some(NeverEmptyType::Array),
        TypeKind::Tuple(_) => Some(NeverEmptyType::Tuple),
        TypeKind::Simple(SimpleKind::Unit) | TypeKind::Never => Some(NeverEmptyType::Struct),
        TypeKind::Nominal { id, .. } => match state.store.get_definition(id.as_str())?.body {
            DefinitionBody::Struct { .. } => Some(NeverEmptyType::Struct),
            DefinitionBody::Enum { .. } => Some(NeverEmptyType::Enum),
            _ => None,
        },
        _ => None,
    }
}

fn json_drops_zero_value(field: &StructFieldDefinition, struct_attributes: &[Attribute]) -> bool {
    let Some(value) =
        field_tag(field, struct_attributes).and_then(|tag| go_tag_value(&tag, JSON_KEY))
    else {
        return false;
    };
    let has = |option: &[u8]| {
        value
            .split(|byte| *byte == b',')
            .skip(1)
            .any(|candidate| candidate == option)
    };
    has(b"omitempty") && !has(b"omitzero")
}

fn raw_attribute_span(field: &StructFieldDefinition) -> &Span {
    field
        .attributes()
        .iter()
        .find(|attribute| attribute.args.iter().any(is_raw))
        .map_or(&field.name_span, |attribute| &attribute.span)
}

fn integer_enum_zero_variant(state: &FileVisitState, ty: &Type) -> Option<String> {
    let TypeKind::Nominal { id, .. } = state.store.underlying_type(ty).into_kind() else {
        return None;
    };
    let body = &state.store.get_definition(id.as_str())?.body;
    if !body.is_integer_enum() {
        return None;
    }
    let variant = body.zero_variant()?;
    Some(format!("{}.{}", unqualified_name(&id), variant.name))
}
