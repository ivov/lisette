//! Writes a type alias in place of some type annotations of a case, so that each rule meets an alias next to the type that it names.

use std::collections::HashSet;
use std::slice;

use syntax::ast::{Annotation, Binding, Expression, Pattern, StructFields, VariantFields};
use syntax::lex::Lexer;
use syntax::parse::Parser;

pub fn alias_variant(files: &[(String, String)]) -> Option<Vec<(String, String)>> {
    let mut next_alias = 0;
    let rewritten: Vec<(String, String)> = files
        .iter()
        .map(|(path, source)| {
            let source = alias_file(source, path == "main.lis", &mut next_alias)?;
            Some((path.clone(), source))
        })
        .collect::<Option<_>>()?;
    (next_alias > 0).then_some(rewritten)
}

fn alias_file(source: &str, is_main: bool, next_alias: &mut usize) -> Option<String> {
    let lexed = Lexer::new(source, 0).lex();
    if lexed.failed() {
        return None;
    }
    let parsed = Parser::new(lexed.tokens, source).parse();
    if parsed.has_errors() {
        return None;
    }

    let mut found = Found::default();
    for item in &parsed.ast {
        found.visit(item);
    }

    let mut chosen = Vec::new();
    let mut position = 0;
    for annotation in &found.annotations {
        choose(
            annotation,
            source,
            &found.generic_names,
            &mut position,
            &mut chosen,
        );
    }
    chosen.sort_by_key(|(start, _)| *start);
    chosen.dedup();

    let visibility = if is_main { "" } else { "pub " };
    let named: Vec<(String, usize, usize)> = chosen
        .into_iter()
        .map(|(start, end)| {
            *next_alias += 1;
            (format!("Alias{}", *next_alias), start, end)
        })
        .collect();
    let mut aliased = source.to_string();
    let mut declarations = String::new();
    for (name, start, end) in &named {
        declarations.push_str(&format!(
            "{visibility}type {name} = {}\n",
            &source[*start..*end]
        ));
    }
    for (name, start, end) in named.iter().rev() {
        aliased.replace_range(*start..*end, name);
    }
    Some(format!("{aliased}\n{declarations}"))
}

#[derive(Default)]
struct Found<'a> {
    annotations: Vec<&'a Annotation>,
    generic_names: HashSet<String>,
}

impl<'a> Found<'a> {
    fn visit(&mut self, expression: &'a Expression) {
        match expression {
            Expression::Function {
                generics,
                params,
                return_annotation,
                ..
            } => {
                self.generic_names
                    .extend(generics.iter().map(|generic| generic.name.to_string()));
                self.bindings(params);
                self.annotations.push(return_annotation);
            }
            Expression::Lambda {
                params,
                return_annotation,
                ..
            } => {
                self.bindings(params);
                self.annotations.push(return_annotation);
            }
            Expression::Let { binding, .. } => self.bindings(slice::from_ref(binding)),
            Expression::Const {
                annotation: Some(annotation),
                ..
            } => self.annotations.push(annotation),
            Expression::VariableDeclaration { annotation, .. } => {
                self.annotations.push(annotation);
            }
            Expression::Struct {
                generics, fields, ..
            } => {
                self.generic_names
                    .extend(generics.iter().map(|generic| generic.name.to_string()));
                let (StructFields::Record(fields) | StructFields::Tuple(fields)) = fields;
                self.annotations
                    .extend(fields.iter().map(|field| &field.annotation));
            }
            Expression::Enum {
                generics, variants, ..
            } => {
                self.generic_names
                    .extend(generics.iter().map(|generic| generic.name.to_string()));
                for variant in variants {
                    if let VariantFields::Tuple(fields) | VariantFields::Struct(fields) =
                        &variant.fields
                    {
                        self.annotations
                            .extend(fields.iter().map(|field| &field.annotation));
                    }
                }
            }
            Expression::ImplBlock {
                annotation,
                generics,
                ..
            } => {
                self.generic_names
                    .extend(generics.iter().map(|generic| generic.name.to_string()));
                if let Annotation::Constructor { params, .. } = annotation {
                    self.annotations.extend(params);
                }
            }
            Expression::Interface { generics, .. } | Expression::TypeAlias { generics, .. } => {
                self.generic_names
                    .extend(generics.iter().map(|generic| generic.name.to_string()));
            }
            Expression::Cast { target_type, .. } => self.annotations.push(target_type),
            Expression::Call { type_arguments, .. } => {
                self.annotations.extend(type_arguments.annotations());
            }
            _ => {}
        }
        expression.for_each_child(|child| self.visit(child));
    }

    fn bindings(&mut self, bindings: &'a [Binding]) {
        self.annotations.extend(
            bindings
                .iter()
                .filter(|binding| {
                    !matches!(&binding.pattern, Pattern::Identifier { identifier, .. } if identifier == "self")
                })
                .filter_map(|binding| binding.annotation.as_ref()),
        );
    }
}

/// Aliases every second annotation in source order, and looks inside each annotation that it leaves as written.
fn choose(
    annotation: &Annotation,
    source: &str,
    generic_names: &HashSet<String>,
    position: &mut usize,
    chosen: &mut Vec<(usize, usize)>,
) {
    let children: &[Annotation] = match annotation {
        Annotation::Constructor { params, .. } => params,
        Annotation::Tuple { elements, .. } => elements,
        Annotation::Function { .. }
        | Annotation::Unknown
        | Annotation::Opaque { .. }
        | Annotation::Constant { .. } => &[],
    };
    if let Some(range) = written_range(annotation, source, generic_names) {
        *position += 1;
        if *position % 2 == 1 {
            chosen.push(range);
            return;
        }
    }
    for child in children {
        choose(child, source, generic_names, position, chosen);
    }
}

fn written_range(
    annotation: &Annotation,
    source: &str,
    generic_names: &HashSet<String>,
) -> Option<(usize, usize)> {
    let first = match annotation {
        Annotation::Constructor { name, writable, .. } => {
            if *writable || name == "Self" || name == "Unknown" {
                return None;
            }
            name.split('.').next()?
        }
        Annotation::Tuple { .. } => "(",
        Annotation::Function { .. } => "fn",
        Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => {
            return None;
        }
    };
    if names_any(annotation, generic_names) {
        return None;
    }
    let span = annotation.get_span();
    let start = span.byte_offset as usize;
    let end = start + span.byte_length as usize;
    let text = source.get(start..end)?;
    (span.byte_length > 0 && text.starts_with(first) && !text.contains('\n'))
        .then_some((start, end))
}

fn names_any(annotation: &Annotation, names: &HashSet<String>) -> bool {
    match annotation {
        Annotation::Constructor { name, params, .. } => {
            names.contains(name.as_str()) || params.iter().any(|param| names_any(param, names))
        }
        Annotation::Tuple { elements, .. } => {
            elements.iter().any(|element| names_any(element, names))
        }
        Annotation::Function {
            params,
            return_type,
            ..
        } => params.iter().any(|param| names_any(param, names)) || names_any(return_type, names),
        Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => false,
    }
}
