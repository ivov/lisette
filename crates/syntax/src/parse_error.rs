use crate::ast::Span;

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub labels: Vec<(Span, String)>,
    pub help: Option<String>,
    pub code: String,
    pub replacement: Option<(Span, String)>,
}

impl ParseError {
    pub(crate) fn new(message: impl Into<String>, span: Span, label: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            labels: vec![(span, label.into())],
            help: None,
            code: String::new(),
            replacement: None,
        }
    }

    pub(crate) fn label(mut self, span: Span, label: impl Into<String>) -> Self {
        self.labels.push((span, label.into()));
        self
    }

    pub(crate) fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub(crate) fn lex_code(mut self, code: &str) -> Self {
        self.code = format!("lex.{}", code);
        self
    }

    pub(crate) fn parse_code(mut self, code: &str) -> Self {
        self.code = format!("parse.{}", code);
        self
    }
}
