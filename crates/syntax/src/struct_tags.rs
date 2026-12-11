use std::str::Chars;

use crate::ast::{Attribute, AttributeArg, StructFieldDefinition};
use crate::attributes::{is_serialization_key, struct_attribute_forces_field_export};
use crate::casing::{to_lower_camel_case, to_snake_case};
use crate::lex::push_char;

struct TagConfig {
    key: String,
    value: TagValue,
}

enum TagValue {
    Structured(StructuredTag),
    Raw(String),
}

#[derive(Default)]
struct StructuredTag {
    name_override: Option<String>,
    case_transform: Option<CaseTransform>,
    omitempty: Option<bool>,
    omitzero: Option<bool>,
    skip: bool,
    string_encoding: bool,
}

impl TagConfig {
    fn structured(key: String, settings: StructuredTag) -> Self {
        Self {
            key,
            value: TagValue::Structured(settings),
        }
    }

    fn raw(key: String, value: String) -> Self {
        Self {
            key,
            value: TagValue::Raw(value),
        }
    }

    fn settings(&self) -> Option<&StructuredTag> {
        match &self.value {
            TagValue::Structured(settings) => Some(settings),
            TagValue::Raw(_) => None,
        }
    }

    fn settings_mut(&mut self) -> Option<&mut StructuredTag> {
        match &mut self.value {
            TagValue::Structured(settings) => Some(settings),
            TagValue::Raw(_) => None,
        }
    }

    fn merge_from(&mut self, other: TagConfig) {
        debug_assert_eq!(self.key, other.key);
        match other.value {
            TagValue::Raw(raw) => self.value = TagValue::Raw(raw),
            TagValue::Structured(other) => {
                let Some(current) = self.settings_mut() else {
                    return;
                };
                if other.case_transform.is_some() {
                    current.case_transform = other.case_transform;
                }
                if other.omitempty.is_some() {
                    current.omitempty = other.omitempty;
                }
                if other.omitzero.is_some() {
                    current.omitzero = other.omitzero;
                }
                current.skip |= other.skip;
                current.string_encoding |= other.string_encoding;
                if other.name_override.is_some() {
                    current.name_override = other.name_override;
                }
            }
        }
    }

    fn sort_key(&self) -> (u8, &str) {
        if matches!(&self.value, TagValue::Raw(_)) {
            return (3, &self.key);
        }

        match self.key.as_str() {
            "json" => (0, ""),
            "db" => (1, ""),
            _ => (2, &self.key),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TagOption {
    SnakeCase,
    CamelCase,
    OmitEmpty,
    OmitZero,
    Skip,
    String,
}

impl TagOption {
    pub const ALL: [TagOption; 6] = [
        TagOption::SnakeCase,
        TagOption::CamelCase,
        TagOption::OmitEmpty,
        TagOption::OmitZero,
        TagOption::Skip,
        TagOption::String,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TagOption::SnakeCase => "snake_case",
            TagOption::CamelCase => "camel_case",
            TagOption::OmitEmpty => "omitempty",
            TagOption::OmitZero => "omitzero",
            TagOption::Skip => "skip",
            TagOption::String => "string",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|option| option.name() == name)
    }

    pub fn is_negatable(self) -> bool {
        matches!(self, TagOption::OmitEmpty | TagOption::OmitZero)
    }

    pub fn applies_to_struct(self) -> bool {
        !matches!(self, TagOption::Skip | TagOption::String)
    }

    fn of_arg(arg: &AttributeArg) -> Option<(Self, bool)> {
        match arg {
            AttributeArg::Flag(flag) => Self::from_name(flag).map(|option| (option, true)),
            AttributeArg::NegatedFlag(flag) => Self::from_name(flag)
                .filter(|option| option.is_negatable())
                .map(|option| (option, false)),
            AttributeArg::String(_) | AttributeArg::Raw(_) => None,
        }
    }
}

pub fn tag_key(raw: &str) -> Option<&str> {
    raw.split(':').next().filter(|key| !key.is_empty())
}

impl StructuredTag {
    fn apply_option(&mut self, option: TagOption, enabled: bool) {
        match option {
            TagOption::SnakeCase => self.case_transform = Some(CaseTransform::SnakeCase),
            TagOption::CamelCase => self.case_transform = Some(CaseTransform::CamelCase),
            TagOption::OmitEmpty => self.omitempty = Some(enabled),
            TagOption::OmitZero => self.omitzero = Some(enabled),
            TagOption::Skip => self.skip = true,
            TagOption::String => self.string_encoding = true,
        }
    }
}

#[derive(Clone, Copy)]
enum CaseTransform {
    SnakeCase,
    CamelCase,
}

fn interpret_field_attributes(
    field: &StructFieldDefinition,
    struct_attrs: &[Attribute],
) -> Vec<TagConfig> {
    let mut configs = Vec::new();

    let mut struct_defaults: Vec<TagConfig> = Vec::new();
    for attribute in struct_attrs {
        if let Some(config) = interpret_struct_attribute(attribute) {
            if let Some(existing) = struct_defaults.iter_mut().find(|c| c.key == config.key) {
                existing.merge_from(config);
            } else {
                struct_defaults.push(config);
            }
        }
    }

    for attribute in field.attributes() {
        if let Some(config) = interpret_field_attribute(attribute, &struct_defaults) {
            configs.push(config);
        }
    }

    for mut default in struct_defaults {
        if !configs.iter().any(|c| c.key == default.key) {
            if let Some(settings) = default.settings_mut() {
                settings.name_override = None;
            }
            configs.push(default);
        }
    }

    configs
}

fn interpret_struct_attribute(attribute: &Attribute) -> Option<TagConfig> {
    if !struct_attribute_forces_field_export(attribute) {
        return None;
    }

    let (key, args) = if attribute.name == "tag" {
        let (AttributeArg::String(key), args) = attribute.args.split_first()? else {
            return None;
        };
        (key, args)
    } else {
        (&attribute.name, attribute.args.as_slice())
    };

    let mut settings = StructuredTag::default();
    for (option, enabled) in args.iter().filter_map(TagOption::of_arg) {
        if option.applies_to_struct() {
            settings.apply_option(option, enabled);
        }
    }
    Some(TagConfig::structured(key.clone(), settings))
}

fn interpret_field_attribute(
    attribute: &Attribute,
    struct_defaults: &[TagConfig],
) -> Option<TagConfig> {
    let key = &attribute.name;

    if key == "tag" {
        return interpret_tag_attribute(attribute);
    }

    if !is_serialization_key(key) {
        return None;
    }

    let mut settings = StructuredTag::default();
    if let Some(default) = struct_defaults
        .iter()
        .find(|config| config.key == *key)
        .and_then(TagConfig::settings)
    {
        settings.case_transform = default.case_transform;
        settings.omitempty = default.omitempty;
        settings.omitzero = default.omitzero;
    }
    let mut config = TagConfig::structured(key.clone(), settings);

    for arg in &attribute.args {
        if let AttributeArg::Raw(raw) = arg {
            config.value = TagValue::Raw(raw.clone());
            continue;
        }
        let Some(settings) = config.settings_mut() else {
            continue;
        };
        if let Some((option, enabled)) = TagOption::of_arg(arg) {
            settings.apply_option(option, enabled);
        } else if let AttributeArg::String(name) = arg {
            settings.name_override = Some(name.clone());
        }
    }

    Some(config)
}

fn interpret_tag_attribute(attribute: &Attribute) -> Option<TagConfig> {
    if attribute.args.is_empty() {
        return None;
    }

    let first_arg = &attribute.args[0];

    match first_arg {
        AttributeArg::Raw(raw) => {
            let key = tag_key(raw).unwrap_or("tag").to_string();
            Some(TagConfig::raw(key, raw.clone()))
        }

        AttributeArg::String(key) => {
            let mut settings = StructuredTag::default();

            for (i, arg) in attribute.args.iter().enumerate().skip(1) {
                if let Some((option, enabled)) = TagOption::of_arg(arg) {
                    settings.apply_option(option, enabled);
                } else if let AttributeArg::String(name) = arg
                    && i == 1
                {
                    settings.name_override = Some(name.clone());
                }
            }

            Some(TagConfig::structured(key.clone(), settings))
        }

        AttributeArg::Flag(_) | AttributeArg::NegatedFlag(_) => None,
    }
}

pub fn field_tag(field: &StructFieldDefinition, struct_attributes: &[Attribute]) -> Option<String> {
    if field.is_embedded() {
        return None;
    }
    let mut configs = interpret_field_attributes(field, struct_attributes);
    if configs.is_empty() {
        return None;
    }

    configs.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    let is_option = field.ty.is_option();
    let parts: Vec<String> = configs
        .iter()
        .map(|config| format_single_tag(&field.name, config, is_option))
        .collect();

    Some(parts.join(" "))
}

pub fn go_tag_value(tag: &str, key: &str) -> Option<Vec<u8>> {
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(' ');
        let name_end = rest
            .bytes()
            .position(|byte| byte <= b' ' || byte == b':' || byte == b'"' || byte == 0x7f)
            .unwrap_or(rest.len());
        let quoted = rest[name_end..].strip_prefix(':')?;
        if name_end == 0 || !quoted.starts_with('"') {
            return None;
        }
        let bytes = quoted.as_bytes();
        let mut index = 1;
        while index < bytes.len() && bytes[index] != b'"' {
            if bytes[index] == b'\\' {
                index += 1;
            }
            index += 1;
        }
        if index >= bytes.len() {
            return None;
        }
        if &rest[..name_end] == key {
            return go_unquote(&quoted[1..index]);
        }
        rest = &quoted[index + 1..];
    }
}

fn go_unquote(body: &str) -> Option<Vec<u8>> {
    if body.contains('\n') {
        return None;
    }
    let mut decoded = Vec::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            push_char(&mut decoded, character);
            continue;
        }
        let escaped = chars.next()?;
        match escaped {
            'a' => decoded.push(0x07),
            'b' => decoded.push(0x08),
            'f' => decoded.push(0x0c),
            'n' => decoded.push(b'\n'),
            'r' => decoded.push(b'\r'),
            't' => decoded.push(b'\t'),
            'v' => decoded.push(0x0b),
            '\\' => decoded.push(b'\\'),
            '"' => decoded.push(b'"'),
            'x' => decoded.push(u8::try_from(digits(&mut chars, 2, 16)?).ok()?),
            'u' => push_char(&mut decoded, char::from_u32(digits(&mut chars, 4, 16)?)?),
            'U' => push_char(&mut decoded, char::from_u32(digits(&mut chars, 8, 16)?)?),
            '0'..='7' => {
                let value = escaped.to_digit(8)? * 64 + digits(&mut chars, 2, 8)?;
                decoded.push(u8::try_from(value).ok()?);
            }
            _ => return None,
        }
    }
    Some(decoded)
}

fn digits(chars: &mut Chars<'_>, count: usize, radix: u32) -> Option<u32> {
    (0..count).try_fold(0, |value, _| {
        Some(value * radix + chars.next()?.to_digit(radix)?)
    })
}

fn format_single_tag(field_name: &str, config: &TagConfig, is_option: bool) -> String {
    let settings = match &config.value {
        TagValue::Raw(raw) => {
            let key_prefix = format!("{}:", config.key);
            if raw.starts_with(&key_prefix) {
                return raw.clone();
            }
            return format!("{}:{}", config.key, raw);
        }
        TagValue::Structured(settings) => settings,
    };

    if settings.skip {
        return format!("{}:\"-\"", config.key);
    }

    let name = if let Some(ref override_name) = settings.name_override {
        override_name.clone()
    } else {
        apply_case_transform(field_name, settings.case_transform)
    };

    let mut options = Vec::new();
    if settings.omitempty == Some(true) {
        let as_omitzero = is_option && config.key == "json" && settings.omitzero != Some(false);
        options.push(if as_omitzero { "omitzero" } else { "omitempty" });
    }
    if settings.omitzero == Some(true) && !options.contains(&"omitzero") {
        options.push("omitzero");
    }
    if settings.string_encoding {
        options.push("string");
    }

    let value = if options.is_empty() {
        name
    } else {
        format!("{},{}", name, options.join(","))
    };

    format!("{}:\"{}\"", config.key, value)
}

fn apply_case_transform(name: &str, transform: Option<CaseTransform>) -> String {
    match transform {
        Some(CaseTransform::SnakeCase) => to_snake_case(name),
        Some(CaseTransform::CamelCase) => to_lower_camel_case(name),
        None => name.to_string(),
    }
}
