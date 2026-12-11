use crate::text::find_similar_name;
use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;
use syntax::struct_tags::TagOption;

pub fn internal_type_leak(
    span: Option<&Span>,
    private_type: &str,
    public_definition: &str,
    is_interface: bool,
) -> LisetteDiagnostic {
    let fix = if is_interface {
        format!("Add `pub` to `{private_type}`, or remove it from the public API")
    } else {
        format!(
            "Add `pub` to `{private_type}` to make it part of the API, or expose a public interface that `{private_type}` implements to keep it opaque"
        )
    };
    let mut diagnostic = LisetteDiagnostic::warn(format!(
        "Private type `{}` in public API",
        private_type
    ))
    .lint(Lint::internal_type_leak)
    .help(format!(
        "`{private_type}` is private but exposed by `{public_definition}`, which is public. {fix}"
    ));

    if let Some(s) = span {
        diagnostic = diagnostic.label(s, format!("exposed by `{}`", public_definition));
    }

    diagnostic
}

pub fn unknown_attribute(span: &Span, name: &str, known: &[&str]) -> LisetteDiagnostic {
    let known_list = known
        .iter()
        .map(|attribute| format!("`#[{attribute}]`"))
        .collect::<Vec<_>>()
        .join(", ");
    LisetteDiagnostic::warn("Unknown attribute")
        .lint(Lint::unknown_attribute)
        .label(span, "not recognized")
        .help(format!(
            "`{name}` is not a recognized attribute. Known attributes: {known_list}"
        ))
}

pub fn unknown_lint(span: &Span, name: &str) -> LisetteDiagnostic {
    let known: Vec<String> = Lint::ALL
        .iter()
        .map(|lint| lint.name().to_string())
        .collect();
    let help = match find_similar_name(name, &known) {
        Some(similar) => format!("Did you mean `{similar}`?"),
        None => format!("`{name}` is not a lint name. Check the spelling"),
    };
    LisetteDiagnostic::warn("Unknown lint")
        .lint(Lint::unknown_lint)
        .label(span, format!("`{name}` is not a lint"))
        .help(help)
}

pub fn tag_has_alias(span: &Span, key: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Prefer predefined tag alias")
        .lint(Lint::tag_has_alias)
        .label(span, "use alias instead")
        .help(format!(
            "Use `#[{}(...)]` instead of `#[tag(...)]` for better validation",
            key
        ))
}

pub fn unknown_tag_option(span: &Span, option: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unknown tag option")
        .lint(Lint::unknown_tag_option)
        .label(span, "not recognized")
        .help(format!(
            "`{option}` is not a recognized tag option. Known options: {}",
            TagOption::ALL
                .into_iter()
                .flat_map(|known| {
                    let negated = known.is_negatable().then(|| format!("`!{}`", known.name()));
                    [Some(format!("`{}`", known.name())), negated]
                })
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
        ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeverEmptyType {
    Struct,
    Enum,
    Tuple,
    Array,
}

impl NeverEmptyType {
    fn description(self) -> &'static str {
        match self {
            Self::Struct => "a struct",
            Self::Enum => "an enum",
            Self::Tuple => "a tuple",
            Self::Array => "a fixed-size array",
        }
    }

    fn advice(self) -> &'static str {
        match self {
            Self::Enum => {
                "Remove `omitempty`, or use `omitzero` to omit the first variant when its fields are all zero"
            }
            _ => "Use `omitzero` to omit the zero value",
        }
    }
}

pub fn ineffective_omitempty(
    span: &Span,
    never_empty: NeverEmptyType,
    set_by: Option<&Span>,
) -> LisetteDiagnostic {
    let diagnostic =
        LisetteDiagnostic::warn("Ineffective `omitempty`").lint(Lint::ineffective_omitempty);
    let diagnostic = match set_by {
        None => diagnostic.label(span, "has no effect"),
        Some(set_by) => diagnostic
            .label(span, "always serialized")
            .label(set_by, "`omitempty` set here"),
    };
    diagnostic.help(format!(
        "{}. Go omits an `omitempty` field only when it is empty, and {} never is",
        never_empty.advice(),
        never_empty.description()
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonDirection {
    Reads,
    Fills,
}

pub fn json_skipped_field(
    span: &Span,
    owner: &str,
    fields: &[(&str, Span)],
    direction: JsonDirection,
) -> LisetteDiagnostic {
    let names = quoted_names(fields);
    let one = fields.len() == 1;
    let title = if one {
        "Field skipped by JSON"
    } else {
        "Fields skipped by JSON"
    };
    let label = match (direction, one) {
        (JsonDirection::Reads, _) => format!("{names} will not be serialized"),
        (JsonDirection::Fills, true) => format!("{names} will keep its current value"),
        (JsonDirection::Fills, false) => format!("{names} will keep their current values"),
    };
    let rule = match direction {
        JsonDirection::Reads => "Only `pub` fields are written to JSON",
        JsonDirection::Fills => "Only `pub` fields are filled from JSON",
    };
    let mut diagnostic = LisetteDiagnostic::warn(title)
        .lint(Lint::json_skipped_field)
        .label(span, label)
        .help(format!(
            "Add `#[json]` to `{owner}`, or mark {names} as `pub`. {rule}"
        ));
    for (_, declared_at) in fields {
        diagnostic = diagnostic.label(declared_at, "declared without `pub`");
    }
    diagnostic
}

fn quoted_names(fields: &[(&str, Span)]) -> String {
    let quoted: Vec<String> = fields.iter().map(|(name, _)| format!("`{name}`")).collect();
    match quoted.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

pub fn deprecated(span: &Span, message: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Use of deprecated API")
        .lint(Lint::deprecated)
        .label(span, "not intended for new code")
        .help(message)
}

pub fn superseded_api(span: &Span, successor: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Superseded API")
        .lint(Lint::superseded_api)
        .label(span, "no longer modern Go")
        .help(format!("Use `{successor}` instead"))
}
