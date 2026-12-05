use ecow::EcoString;
use rustc_hash::FxHashSet;
use syntax::ast::{
    Annotation, Binding, Expression, Generic, IdentifierResolution, Pattern, Span, VariantFields,
};
use syntax::program::{DotAccessResolution, PRELUDE_PACKAGE_ID};
use syntax::types::SELF_TYPE_NAME;

use crate::model::facts::UsageFacts;
use crate::model::store::Store;

pub(super) struct UnrecordedName {
    pub(super) span: Span,
    pub(super) name: EcoString,
    pub(super) resolves: bool,
}

struct NameWalker<'a> {
    store: &'a Store,
    recorded: FxHashSet<Span>,
    unrecorded: Vec<UnrecordedName>,
}

pub(super) fn unrecorded_names(store: &Store, usages: &UsageFacts) -> Vec<UnrecordedName> {
    let mut walker = NameWalker {
        store,
        recorded: usages.into_iter().map(|usage| usage.usage_span).collect(),
        unrecorded: Vec::new(),
    };
    for package in store.packages().values() {
        for file in package.files.values().filter(|file| !file.is_d_lis()) {
            for item in &file.items {
                walker.visit_expression(item);
            }
        }
    }
    walker.unrecorded
}

pub(super) fn unresolved_names(
    store: &Store,
    usages: &UsageFacts,
    rejected_patterns: &FxHashSet<Span>,
) -> FxHashSet<EcoString> {
    let rejected_text = rejected_patterns.iter().filter_map(|span| {
        store
            .get_file(span.file_id)?
            .source
            .get(span.byte_offset as usize..span.end() as usize)
    });
    let unrecorded = unrecorded_names(store, usages);
    unrecorded
        .iter()
        .map(|unrecorded| unrecorded.name.as_str())
        .chain(rejected_text)
        .flat_map(|text| text.split(|c: char| !(c.is_alphanumeric() || c == '_')))
        .filter(|name| name.starts_with(|c: char| c.is_alphabetic() || c == '_'))
        .map(EcoString::from)
        .collect()
}

impl NameWalker<'_> {
    fn visit_expression(&mut self, expression: &Expression) {
        self.visit_name_use(expression);
        self.visit_written_names(expression);
        expression.introduced_patterns(|pattern, _| self.visit_pattern(pattern));
        for child in expression.children() {
            self.visit_expression(child);
        }
    }

    fn visit_name_use(&mut self, expression: &Expression) {
        match expression {
            Expression::Identifier {
                value,
                resolution: IdentifierResolution::Unresolved,
                ty,
                span,
                ..
            } if ty.as_import_namespace().is_none() => self.push(*span, value, false),
            Expression::Identifier {
                resolution: IdentifierResolution::Definition { name, .. },
                ..
            } if self
                .store
                .get_definition(name)
                .is_none_or(|definition| definition.name_span.is_none()) => {}
            Expression::Identifier { value, span, .. } => self.require_name(*span, value),
            Expression::DotAccess {
                member,
                resolution: DotAccessResolution::Unresolved,
                span,
                ..
            } => self.push(*span, member, false),
            Expression::DotAccess {
                member,
                resolution,
                span,
                ..
            } if resolution.method().is_some() || resolution.defined_name().is_some() => {
                self.require_member(*span, member);
            }
            _ => {}
        }
    }

    fn visit_written_names(&mut self, expression: &Expression) {
        match expression {
            Expression::StructCall {
                name,
                field_assignments,
                span,
                ..
            } => {
                self.require_name(*span, name);
                for field in field_assignments {
                    self.require_name(field.name_span, &field.name);
                }
            }
            Expression::Function {
                params,
                return_annotation,
                generics,
                ..
            } => {
                self.visit_generics(generics);
                params.iter().for_each(|param| self.visit_binding(param));
                self.visit_annotation(return_annotation);
            }
            Expression::Lambda {
                params,
                return_annotation,
                ..
            } => {
                params.iter().for_each(|param| self.visit_binding(param));
                self.visit_annotation(return_annotation);
            }
            Expression::Let { binding, .. } | Expression::For { binding, .. } => {
                self.visit_binding(binding);
            }
            Expression::Struct {
                fields, generics, ..
            } => {
                self.visit_generics(generics);
                for field in fields.as_slice() {
                    self.visit_annotation(&field.annotation);
                }
            }
            Expression::Enum {
                variants, generics, ..
            } => {
                self.visit_generics(generics);
                let fields = variants.iter().flat_map(|variant| match &variant.fields {
                    VariantFields::Unit => [].as_slice(),
                    VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
                });
                for field in fields {
                    self.visit_annotation(&field.annotation);
                }
            }
            Expression::TypeAlias {
                annotation,
                generics,
                ..
            }
            | Expression::ImplBlock {
                annotation,
                generics,
                ..
            } => {
                self.visit_generics(generics);
                self.visit_annotation(annotation);
            }
            Expression::Interface {
                generics, parents, ..
            } => {
                self.visit_generics(generics);
                for parent in parents {
                    self.visit_annotation(&parent.annotation);
                }
            }
            Expression::Const {
                annotation: Some(annotation),
                ..
            }
            | Expression::VariableDeclaration { annotation, .. }
            | Expression::Cast {
                target_type: annotation,
                ..
            } => self.visit_annotation(annotation),
            Expression::Call { type_arguments, .. } => {
                for annotation in type_arguments.annotations() {
                    self.visit_annotation(annotation);
                }
            }
            _ => {}
        }
    }

    fn visit_binding(&mut self, binding: &Binding) {
        if let Some(annotation) = &binding.annotation {
            self.visit_annotation(annotation);
        }
    }

    fn visit_generics(&mut self, generics: &[Generic]) {
        for annotation in generics.iter().flat_map(Generic::bounds) {
            self.visit_annotation(annotation);
        }
    }

    fn visit_annotation(&mut self, annotation: &Annotation) {
        match annotation {
            Annotation::Constructor {
                name, params, span, ..
            } => {
                if name != SELF_TYPE_NAME {
                    self.require_name(*span, name);
                }
                for param in params {
                    self.visit_annotation(param);
                }
            }
            Annotation::Function {
                params,
                return_type,
                ..
            } => {
                for param in params {
                    self.visit_annotation(param);
                }
                self.visit_annotation(return_type);
            }
            Annotation::Tuple { elements, .. } => {
                for element in elements {
                    self.visit_annotation(element);
                }
            }
            Annotation::Unknown | Annotation::Opaque { .. } | Annotation::Constant { .. } => {}
        }
    }

    fn visit_pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::EnumVariant {
                identifier,
                fields,
                span,
                ..
            } => {
                self.require_name(*span, identifier);
                for field in fields {
                    self.visit_pattern(field);
                }
            }
            Pattern::Struct {
                identifier,
                fields,
                span,
                ..
            } => {
                self.require_name(*span, identifier);
                for field in fields {
                    self.require_name(field.name_span, &field.name);
                    self.visit_pattern(&field.value);
                }
            }
            Pattern::Tuple { elements, .. }
            | Pattern::Or {
                patterns: elements, ..
            }
            | Pattern::Slice {
                prefix: elements, ..
            } => {
                for element in elements {
                    self.visit_pattern(element);
                }
            }
            Pattern::AsBinding { pattern, .. } => self.visit_pattern(pattern),
            Pattern::Literal { .. }
            | Pattern::Unit { .. }
            | Pattern::WildCard { .. }
            | Pattern::Identifier { .. } => {}
        }
    }

    fn source(&self, span: Span) -> Option<&str> {
        self.store
            .get_file(span.file_id)
            .map(|file| file.source.as_str())
    }

    fn require_member(&mut self, span: Span, member: &str) {
        if span.is_dummy() {
            return;
        }
        let name_span = self
            .source(span)
            .and_then(|source| span.trailing_name(source, member));
        self.require_span(name_span, span, member);
    }

    fn require_name(&mut self, span: Span, name: &str) {
        if span.is_dummy() {
            return;
        }
        let Some(source) = self.source(span) else {
            return self.push(span, name, true);
        };
        let Some(segments) = span.name_segments(source, name) else {
            let last = name.rsplit('.').next().unwrap_or(name);
            return self.require_span(span.trailing_name(source, last), span, last);
        };
        for (index, (segment, segment_name)) in
            segments.into_iter().zip(name.split('.')).enumerate()
        {
            if !(index == 0 && segment_name == PRELUDE_PACKAGE_ID) {
                self.require_span(Some(segment), segment, segment_name);
            }
        }
    }

    fn require_span(&mut self, name_span: Option<Span>, span: Span, name: &str) {
        if name_span.is_none_or(|name_span| !self.recorded.contains(&name_span)) {
            self.push(name_span.unwrap_or(span), name, true);
        }
    }

    fn push(&mut self, span: Span, name: &str, resolves: bool) {
        self.unrecorded.push(UnrecordedName {
            span,
            name: name.into(),
            resolves,
        });
    }
}
