use syntax::ast::Span;
use syntax::types::Type;

#[derive(Debug, Clone)]
pub(crate) struct Expectation {
    pub(crate) role: ExpectationRole,
    pub(crate) span: Span,
    pub(crate) expected_ty: Type,
    pub(crate) write_context: Option<diagnostics::infer::WriteContext>,
}

#[derive(Debug, Clone)]
pub(crate) enum ExpectationRole {
    CallArgument {
        callee_label: String,
        index: usize,
        parameter_name: Option<String>,
    },
    TailReturn {
        function_name: String,
        return_annotation_span: Span,
    },
    MatchArm,
    FallibleBlockTail {
        keyword: &'static str,
    },
    Receiver,
    Condition,
}

impl Expectation {
    pub(crate) fn help(&self, expected_name: &str, actual_name: &str) -> Option<String> {
        let help = match &self.role {
            ExpectationRole::CallArgument {
                callee_label,
                index,
                parameter_name: Some(parameter_name),
            } => format!(
                "Convert the value to `{}`, or change the parameter type. {} expects `{}` for its {} argument `{}`.",
                expected_name,
                callee_label,
                expected_name,
                ordinal(*index),
                parameter_name,
            ),
            ExpectationRole::CallArgument {
                callee_label,
                index,
                parameter_name: None,
            } => format!(
                "Convert the value to `{}`. {} expects `{}` for its {} argument.",
                expected_name,
                callee_label,
                expected_name,
                ordinal(*index),
            ),
            ExpectationRole::TailReturn { function_name, .. } => format!(
                "Change the value, or declare `-> {}`. `{}` declares return type `{}`, but this tail expression has type `{}`.",
                actual_name, function_name, expected_name, actual_name,
            ),
            ExpectationRole::MatchArm => {
                "Every `match` arm must produce the same type.".to_string()
            }
            ExpectationRole::FallibleBlockTail { keyword } => format!(
                "The last expression of a `{}` block is its success value.",
                keyword,
            ),
            ExpectationRole::Receiver => return None,
            ExpectationRole::Condition => {
                "A condition must be a `bool`. Compare the value with an operator such as `==` or `<`"
                    .to_string()
            }
        };

        Some(help)
    }

    pub(crate) fn callee_label(&self) -> Option<&str> {
        match &self.role {
            ExpectationRole::CallArgument { callee_label, .. } => Some(callee_label),
            _ => None,
        }
    }

    pub(crate) fn argument_requirement(&self, expected_name: &str) -> Option<String> {
        let ExpectationRole::CallArgument {
            callee_label,
            index,
            parameter_name,
        } = &self.role
        else {
            return None;
        };
        let argument = match parameter_name {
            Some(name) => format!("{} argument `{}`", ordinal(*index), name),
            None => format!("{} argument", ordinal(*index)),
        };
        Some(format!(
            "{callee_label} expects `{expected_name}` for its {argument}"
        ))
    }
}

fn ordinal(n: usize) -> String {
    let word = match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        6 => "sixth",
        7 => "seventh",
        8 => "eighth",
        9 => "ninth",
        10 => "tenth",
        _ => {
            let suffix = match (n % 100, n % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            };

            return format!("{n}{suffix}");
        }
    };

    word.to_string()
}
