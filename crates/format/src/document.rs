use std::borrow::Cow;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Unbroken,
    Broken,
    ForcedBroken,
    ForcedUnbroken,
}

type PendingDocument<'a, 'document> = (isize, Mode, &'document Document<'a>);

fn display_width(text: &str) -> isize {
    if text.is_ascii() {
        text.len() as isize
    } else {
        text.width() as isize
    }
}

fn fits<'a, 'document>(
    limit: isize,
    mut current_width: isize,
    documents: &[PendingDocument<'a, 'document>],
    first: Option<PendingDocument<'a, 'document>>,
    expanded: &mut Vec<PendingDocument<'a, 'document>>,
) -> bool {
    expanded.clear();
    expanded.extend(first);
    let mut remaining = documents.len();

    loop {
        if current_width > limit {
            return false;
        }

        let (indent, mode, document) = match expanded.pop() {
            Some(document) => document,
            None if remaining > 0 => {
                remaining -= 1;
                documents[remaining]
            }
            None => return true,
        };

        match document {
            Document::ForceBroken(inner) => match mode {
                Mode::ForcedBroken => expanded.push((indent, mode, inner)),
                _ => return false,
            },

            Document::Newline => return true,

            Document::Nest(nesting, inner) => {
                expanded.push((indent + nesting, mode, inner));
            }

            Document::NestIfBroken(_, inner) => {
                expanded.push((indent, mode, inner));
            }

            Document::Group(inner) => match mode {
                Mode::Broken => expanded.push((indent, Mode::Unbroken, inner)),
                _ => expanded.push((indent, mode, inner)),
            },

            Document::MeasureFlat(inner) => {
                expanded.push((indent, Mode::ForcedUnbroken, inner));
            }

            Document::Text(text) => {
                current_width += display_width(text);
            }

            Document::VerbatimText(text) => {
                if text.contains('\n') {
                    return false;
                }
                current_width += display_width(text);
            }

            Document::StrictBreak { unbroken, .. } | Document::FlexBreak { unbroken, .. } => {
                match mode {
                    Mode::Broken | Mode::ForcedBroken => return true,
                    Mode::Unbroken | Mode::ForcedUnbroken => {
                        current_width += unbroken.len() as isize;
                    }
                }
            }

            Document::NextBreakFits(inner) => match mode {
                Mode::ForcedUnbroken => expanded.push((indent, mode, inner)),
                _ => expanded.push((indent, Mode::ForcedBroken, inner)),
            },

            Document::NextBreakDoesNotFit(inner) => match mode {
                Mode::ForcedBroken => expanded.push((indent, mode, inner)),
                _ => expanded.push((indent, Mode::ForcedUnbroken, inner)),
            },

            Document::Sequence(children) => {
                for inner in children.iter().rev() {
                    expanded.push((indent, mode, inner));
                }
            }
        }
    }
}

fn write_indent(output: &mut String, indent: isize) {
    for _ in 0..indent {
        output.push(' ');
    }
}

fn write_pending_indent(output: &mut String, pending_indent: &mut Option<isize>) {
    if let Some(indent) = pending_indent.take() {
        write_indent(output, indent);
    }
}

fn format<'a, 'document>(
    output: &mut String,
    limit: isize,
    mut width: isize,
    mut documents: Vec<PendingDocument<'a, 'document>>,
) {
    let mut pending_indent = None;
    let mut fits_buffer = Vec::new();

    while let Some((indent, mode, document)) = documents.pop() {
        match document {
            Document::Newline => {
                output.push('\n');
                pending_indent = Some(indent);
                width = indent;
            }

            Document::FlexBreak { broken, unbroken } => {
                let unbroken_width = width + unbroken.len() as isize;
                let unbroken_fits = mode == Mode::Unbroken || {
                    fits(limit, unbroken_width, &documents, None, &mut fits_buffer)
                };

                if unbroken_fits {
                    write_pending_indent(output, &mut pending_indent);
                    output.push_str(unbroken);
                    width = unbroken_width;
                } else {
                    write_pending_indent(output, &mut pending_indent);
                    output.push_str(broken);
                    output.push('\n');
                    pending_indent = Some(indent);
                    width = indent;
                }
            }

            Document::StrictBreak { broken, unbroken } => match mode {
                Mode::Broken | Mode::ForcedBroken => {
                    write_pending_indent(output, &mut pending_indent);
                    output.push_str(broken);
                    output.push('\n');
                    pending_indent = Some(indent);
                    width = indent;
                }
                Mode::Unbroken | Mode::ForcedUnbroken => {
                    write_pending_indent(output, &mut pending_indent);
                    output.push_str(unbroken);
                    width += unbroken.len() as isize;
                }
            },

            Document::Text(text) => {
                write_pending_indent(output, &mut pending_indent);
                width += display_width(text);
                output.push_str(text);
            }

            Document::VerbatimText(text) => {
                write_pending_indent(output, &mut pending_indent);
                let mut segments = text.split('\n');
                if let Some(first) = segments.next() {
                    output.push_str(first);
                    width += display_width(first);
                }
                for segment in segments {
                    output.push('\n');
                    output.push_str(segment);
                    width = display_width(segment);
                }
            }

            Document::Sequence(children) => {
                for inner in children.iter().rev() {
                    documents.push((indent, mode, inner));
                }
            }

            Document::Nest(nesting, inner) => {
                documents.push((indent + nesting, mode, inner));
            }

            Document::NestIfBroken(nesting, inner) => {
                if mode == Mode::Broken {
                    documents.push((indent + nesting, mode, inner));
                } else {
                    documents.push((indent, mode, inner));
                }
            }

            Document::Group(inner) => {
                if fits(
                    limit,
                    width,
                    &[],
                    Some((indent, Mode::Unbroken, inner.as_ref())),
                    &mut fits_buffer,
                ) {
                    documents.push((indent, Mode::Unbroken, inner));
                } else {
                    documents.push((indent, Mode::Broken, inner));
                }
            }

            Document::ForceBroken(document)
            | Document::NextBreakFits(document)
            | Document::NextBreakDoesNotFit(document)
            | Document::MeasureFlat(document) => {
                documents.push((indent, mode, document));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Document<'a> {
    Newline,
    ForceBroken(Box<Self>),
    NextBreakFits(Box<Self>),
    NextBreakDoesNotFit(Box<Self>),
    MeasureFlat(Box<Self>),
    StrictBreak { broken: &'a str, unbroken: &'a str },
    FlexBreak { broken: &'a str, unbroken: &'a str },
    Sequence(Vec<Self>),
    Nest(isize, Box<Self>),
    NestIfBroken(isize, Box<Self>),
    Group(Box<Self>),
    Text(Cow<'a, str>),
    VerbatimText(Cow<'a, str>),
}

impl<'a> Document<'a> {
    pub(crate) fn str(string: &'a str) -> Self {
        Document::Text(Cow::Borrowed(string))
    }

    pub(crate) fn string(string: String) -> Self {
        Document::Text(Cow::Owned(string))
    }

    pub(crate) fn verbatim(string: String) -> Self {
        Document::VerbatimText(Cow::Owned(string))
    }

    pub(crate) fn group(self) -> Self {
        Self::Group(Box::new(self))
    }

    pub(crate) fn nest(self, indent: isize) -> Self {
        Self::Nest(indent, Box::new(self))
    }

    pub(crate) fn nest_if_broken(self, indent: isize) -> Self {
        Self::NestIfBroken(indent, Box::new(self))
    }

    pub(crate) fn force_break(self) -> Self {
        Self::ForceBroken(Box::new(self))
    }

    pub(crate) fn next_break_fits(self) -> Self {
        Self::NextBreakFits(Box::new(self))
    }

    pub(crate) fn next_break_does_not_fit(self) -> Self {
        Self::NextBreakDoesNotFit(Box::new(self))
    }

    pub(crate) fn measure_flat(self) -> Self {
        Self::MeasureFlat(Box::new(self))
    }

    pub(crate) fn append(self, second: impl Documentable<'a>) -> Self {
        match self {
            Self::Sequence(mut children) => {
                children.push(second.to_document());
                Self::Sequence(children)
            }
            first => Self::Sequence(vec![first, second.to_document()]),
        }
    }

    pub(crate) fn to_pretty_string(&self, limit: isize) -> String {
        let mut buffer = String::new();
        self.pretty_print(limit, &mut buffer);
        buffer
    }

    pub(crate) fn pretty_print(&self, limit: isize, writer: &mut String) {
        format(writer, limit, 0, vec![(0, Mode::Unbroken, self)]);
    }
}

pub(crate) trait Documentable<'a> {
    fn to_document(self) -> Document<'a>;
}

impl<'a> Documentable<'a> for &'a str {
    fn to_document(self) -> Document<'a> {
        Document::str(self)
    }
}

impl<'a> Documentable<'a> for Document<'a> {
    fn to_document(self) -> Document<'a> {
        self
    }
}

pub(crate) fn concat<'a>(documents: impl IntoIterator<Item = Document<'a>>) -> Document<'a> {
    Document::Sequence(documents.into_iter().collect())
}

pub(crate) fn join<'a>(
    documents: impl IntoIterator<Item = Document<'a>>,
    separator: Document<'a>,
) -> Document<'a> {
    let mut result = Vec::new();
    let mut first = true;
    for document in documents {
        if first {
            first = false;
        } else {
            result.push(separator.clone());
        }
        result.push(document);
    }
    Document::Sequence(result)
}

pub(crate) fn strict_break<'a>(broken: &'a str, unbroken: &'a str) -> Document<'a> {
    Document::StrictBreak { broken, unbroken }
}

pub(crate) fn flex_break<'a>(broken: &'a str, unbroken: &'a str) -> Document<'a> {
    Document::FlexBreak { broken, unbroken }
}
