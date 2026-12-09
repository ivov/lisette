use super::Formatter;
use super::INDENT_WIDTH;
use super::sequence::{SiblingEntry, binding_end};
use crate::comments::TakenComments;
use crate::document::{Document, join, strict_break};
use syntax::ast::{
    Annotation, Attribute, AttributeArg, Binding, ConstInitializer, EnumVariant, Expression,
    FunctionBody, Generic, ParentInterface, Span, StructFieldDefinition, StructFields,
    VariantFields,
};

struct StructFieldEntries<'a> {
    entries: Vec<SiblingEntry<'a>>,
    trailing: TakenComments<'a>,
}

impl StructFieldEntries<'_> {
    fn has_comments(&self) -> bool {
        self.trailing.document.is_some()
            || self
                .entries
                .iter()
                .any(|entry| entry.leading.is_some() || entry.trailing.is_some())
    }
}

impl<'a> Formatter<'a> {
    pub(super) fn function(
        &mut self,
        name: &'a str,
        generics: &'a [Generic],
        params_document: Document<'a>,
        return_annotation: &'a Annotation,
        body: &'a FunctionBody,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);

        let return_document = if return_annotation.is_unknown() {
            Document::Sequence(vec![])
        } else {
            Document::str(" -> ").append(Self::annotation(return_annotation))
        };

        let signature = Document::str("fn ")
            .append(Document::string(name.to_string()))
            .append(generics_document)
            .append(params_document)
            .append(return_document)
            .group();

        match body.definition() {
            None => signature,
            Some(body) => signature.append(" ").append(self.as_block(body)),
        }
    }

    pub(super) fn wrap_params(&mut self, params: &'a [Binding], open_after: u32) -> Document<'a> {
        let after = params.last().map_or(open_after, binding_end);
        let end = self.closing_position(b')', after, u32::MAX);
        if params.is_empty() {
            return self.empty_delimited(Document::Sequence(vec![]), "(", ")", "()", end);
        }

        let entries = self.parameter_entries(params);
        let joined = self.join_pattern_entries(entries, "", end);

        Document::str("(")
            .append(strict_break("", ""))
            .append(joined.body)
            .nest(INDENT_WIDTH)
            .append(joined.close_separator)
            .append(")")
    }

    pub(super) fn signature_open_after(name_span: &Span, generics: &[Generic]) -> u32 {
        generics
            .last()
            .map_or(name_span.end(), |generic| generic.span.end())
    }

    pub(super) fn struct_definition(
        &mut self,
        name: &'a str,
        generics: &'a [Generic],
        fields: &'a StructFields,
        span: &Span,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);
        let header = Document::str("struct ")
            .append(name)
            .append(generics_document);
        let struct_end = span.byte_offset + span.byte_length;

        let fields = match fields {
            StructFields::Record(fields) => fields,
            StructFields::Tuple(fields) => {
                let type_documents: Vec<_> = fields
                    .iter()
                    .map(|f| Self::annotation(&f.annotation))
                    .collect();
                return header
                    .append("(")
                    .append(join(type_documents, Document::str(", ")))
                    .append(")");
            }
        };

        if fields.is_empty() {
            return self.empty_delimited(header, " {", "}", " {}", struct_end);
        }

        let field_entries = self.struct_fields_with_comments(fields, struct_end);
        let requires_multiline = field_entries.has_comments()
            || fields.iter().any(|field| {
                !field.attributes().is_empty()
                    || field.visibility.is_public()
                    || field.is_embedded()
            });

        if requires_multiline {
            return Self::braced_body(header, Self::multiline_struct_fields(field_entries));
        }

        let fields_documents: Vec<_> = field_entries
            .entries
            .into_iter()
            .map(|entry| entry.document)
            .collect();
        Self::flexible_struct_body(header, fields_documents)
    }

    fn multiline_struct_fields(field_entries: StructFieldEntries<'a>) -> Document<'a> {
        let mut body = Document::Sequence(vec![]);
        for (index, entry) in field_entries.entries.into_iter().enumerate() {
            if index > 0 {
                body = body.append(Document::Newline);
            }
            if index > 0 && entry.has_blank_above {
                body = body.append(Document::Newline);
            }
            let mut document = match entry.leading {
                Some(comment) => comment.append(Document::Newline).append(entry.document),
                None => entry.document,
            };

            document = document.append(",");
            if let Some(trailing) = entry.trailing {
                document = document.append(" ").append(trailing);
            }
            body = body.append(document);
        }
        if let Some(trailing) = field_entries.trailing.document {
            body = body.append(Document::Newline);
            if field_entries.trailing.has_blank_line {
                body = body.append(Document::Newline);
            }
            body = body.append(trailing);
        }
        body
    }

    fn struct_fields_with_comments(
        &mut self,
        fields: &'a [StructFieldDefinition],
        struct_end: u32,
    ) -> StructFieldEntries<'a> {
        let mut entries: Vec<SiblingEntry<'a>> = Vec::new();
        let mut previous_anchor: Option<u32> = None;

        for field in fields {
            let leading_edge = field
                .attributes()
                .first()
                .map(|a| a.span.byte_offset)
                .unwrap_or(field.name_span.byte_offset);
            let split = self
                .comments
                .take_split_by_newline_after(previous_anchor, leading_edge);

            if let Some(trailing) = split.trailing
                && let Some(last) = entries.last_mut()
            {
                last.trailing = Some(trailing);
            }

            let field_attributes = self.field_attributes(field.attributes());
            let between_attributes_and_name = self
                .comments
                .take_comments_before(field.name_span.byte_offset);

            let field_definition = if field.is_embedded() {
                Document::str("embed ").append(Self::annotation(&field.annotation))
            } else if field.visibility.is_public() {
                Document::str("pub ")
                    .append(Document::string(field.name.to_string()))
                    .append(": ")
                    .append(Self::annotation(&field.annotation))
            } else {
                Document::string(field.name.to_string())
                    .append(": ")
                    .append(Self::annotation(&field.annotation))
            };

            let attributes_with_field = match between_attributes_and_name {
                Some(comment) => field_attributes
                    .append(comment.force_break())
                    .append(Document::Newline)
                    .append(field_definition),
                None => field_attributes.append(field_definition),
            };

            entries.push(SiblingEntry {
                leading: split.leading,
                document: attributes_with_field,
                trailing: None,
                has_blank_above: split.has_blank_before_leading,
            });

            let ann_span = field.annotation.get_span();
            previous_anchor = Some(ann_span.byte_offset + ann_span.byte_length);
        }

        let split = self
            .comments
            .take_split_by_newline_after(previous_anchor, struct_end);

        if let Some(trailing) = split.trailing
            && let Some(last) = entries.last_mut()
        {
            last.trailing = Some(trailing);
        }

        StructFieldEntries {
            entries,
            trailing: TakenComments {
                document: split.leading,
                has_blank_line: split.has_blank_before_leading,
            },
        }
    }

    fn field_attributes(&mut self, attributes: &'a [Attribute]) -> Document<'a> {
        if attributes.is_empty() {
            return Document::Sequence(vec![]);
        }

        let attribute_documents: Vec<_> = attributes.iter().map(|a| self.attribute(a)).collect();
        join(attribute_documents, Document::Newline).append(Document::Newline)
    }

    pub(super) fn braced_body(header: Document<'a>, body: Document<'a>) -> Document<'a> {
        header
            .append(" {")
            .append(Document::Newline.append(body).nest(INDENT_WIDTH))
            .append(Document::Newline)
            .append("}")
            .force_break()
    }

    fn flexible_struct_body(header: Document<'a>, items: Vec<Document<'a>>) -> Document<'a> {
        let items_document = join(items, strict_break(",", ", "));
        header
            .append(" {")
            .append(strict_break("", " "))
            .append(items_document)
            .nest(INDENT_WIDTH)
            .append(strict_break(",", " "))
            .append("}")
            .group()
    }

    pub(super) fn enum_definition(
        &mut self,
        name: &'a str,
        generics: &'a [Generic],
        variants: &'a [EnumVariant],
        span: &Span,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);
        let header = Document::str("enum ")
            .append(name)
            .append(generics_document);

        let mut entries: Vec<SiblingEntry<'a>> = Vec::with_capacity(variants.len());
        for variant in variants {
            let document_leading = self
                .comments
                .take_doc_comments_before(variant.name_span.byte_offset);
            self.push_sibling_entry(&mut entries, variant.name_span.byte_offset, |s| {
                s.enum_variant_body(variant)
            });

            if let Some(document) = document_leading
                && let Some(last) = entries.last_mut()
            {
                last.leading = Some(match last.leading.take() {
                    Some(reg) => document.append(Document::Newline).append(reg),
                    None => document,
                });
            }
        }
        self.sibling_body(header, entries, span.end())
    }

    fn enum_variant_body(&mut self, variant: &'a EnumVariant) -> Document<'a> {
        let attributes = self.field_attributes(&variant.attributes);
        attributes.append(Self::enum_variant_declaration(variant))
    }

    fn enum_variant_declaration(variant: &'a EnumVariant) -> Document<'a> {
        let name = Document::string(variant.name.to_string());
        match &variant.fields {
            VariantFields::Unit => name.append(","),
            VariantFields::Tuple(fields) => {
                let field_documents: Vec<_> = fields
                    .iter()
                    .map(|f| Self::annotation(&f.annotation))
                    .collect();
                name.append("(")
                    .append(join(field_documents, Document::str(", ")))
                    .append("),")
            }
            VariantFields::Struct(fields) => {
                let field_documents: Vec<_> = fields
                    .iter()
                    .map(|f| {
                        Document::string(f.name.to_string())
                            .append(": ")
                            .append(Self::annotation(&f.annotation))
                    })
                    .collect();
                name.append(" { ")
                    .append(join(field_documents, Document::str(", ")))
                    .append(" },")
            }
        }
    }

    pub(super) fn type_alias(
        name: &'a str,
        generics: &'a [Generic],
        annotation: &'a Annotation,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);

        let base = Document::str("type ")
            .append(name)
            .append(generics_document);

        if annotation.is_opaque() {
            base
        } else {
            base.append(" = ").append(Self::annotation(annotation))
        }
    }

    pub(super) fn interface(
        &mut self,
        name: &'a str,
        generics: &'a [Generic],
        parents: &'a [ParentInterface],
        methods: &'a [Expression],
        span: &Span,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);
        let header = Document::str("interface ")
            .append(name)
            .append(generics_document);

        let mut entries: Vec<SiblingEntry<'a>> = Vec::with_capacity(parents.len() + methods.len());

        for parent in parents {
            self.push_sibling_entry(&mut entries, parent.span.byte_offset, |_| {
                Document::str("embed ").append(Self::annotation(&parent.annotation))
            });
        }

        for method in methods {
            let keyword_start = method.get_span().byte_offset;
            let leading_edge = match method {
                Expression::Function { attributes, .. } => attributes
                    .first()
                    .map(|a| a.span.byte_offset)
                    .unwrap_or(keyword_start),
                _ => keyword_start,
            };

            self.push_sibling_entry(&mut entries, leading_edge, |s| {
                s.interface_method_body(method, keyword_start)
            });
        }

        self.sibling_body(header, entries, span.end())
    }

    fn interface_method_body(
        &mut self,
        method: &'a Expression,
        keyword_start: u32,
    ) -> Document<'a> {
        match method {
            Expression::Function {
                name,
                name_span,
                generics,
                params,
                return_annotation,
                attributes,
                ..
            } => {
                let attributes_document = self.attributes(attributes);
                let between_attributes_and_keyword =
                    self.comments.take_comments_before(keyword_start);
                let generics_document = Self::generics(generics);

                let params_document =
                    self.wrap_params(params, Self::signature_open_after(name_span, generics));

                let return_document = if return_annotation.is_unknown() {
                    Document::Sequence(vec![])
                } else {
                    Document::str(" -> ").append(Self::annotation(return_annotation))
                };

                let signature = Document::str("fn ")
                    .append(Document::string(name.to_string()))
                    .append(generics_document)
                    .append(params_document)
                    .append(return_document)
                    .group();
                match between_attributes_and_keyword {
                    Some(comment) => attributes_document
                        .append(comment.force_break())
                        .append(Document::Newline)
                        .append(signature),
                    None => attributes_document.append(signature),
                }
            }
            _ => Document::Sequence(vec![]),
        }
    }

    pub(super) fn impl_block(
        &mut self,
        annotation: &'a Annotation,
        generics: &'a [Generic],
        methods: &'a [Expression],
        impl_end: u32,
    ) -> Document<'a> {
        let generics_document = Self::generics(generics);
        let header = Document::str("impl")
            .append(generics_document)
            .append(" ")
            .append(Self::annotation(annotation));

        let mut entries: Vec<SiblingEntry<'a>> = Vec::with_capacity(methods.len());
        for method in methods {
            let start = method.get_span().byte_offset;
            self.push_sibling_entry(&mut entries, start, |s| s.definition(method));
        }
        for entry in entries.iter_mut().skip(1) {
            entry.has_blank_above = true;
        }
        self.sibling_body(header, entries, impl_end)
    }

    pub(super) fn const_definition(
        &mut self,
        name: &'a str,
        annotation: Option<&'a Annotation>,
        value: &'a ConstInitializer,
    ) -> Document<'a> {
        let type_document = match annotation {
            Some(ann) => Document::str(": ").append(Self::annotation(ann)),
            None => Document::Sequence(vec![]),
        };

        let declaration = Document::str("const ").append(name).append(type_document);

        match value.value() {
            None => declaration,
            Some(value) => declaration.append(" = ").append(self.expression(value)),
        }
    }

    pub(super) fn binding(&mut self, binding: &'a Binding) -> Document<'a> {
        self.with_leading_comments(binding.pattern.get_span().byte_offset, |s| {
            let pattern_document = if binding.is_mutable() {
                Document::str("mut ").append(s.pattern(&binding.pattern))
            } else {
                s.pattern(&binding.pattern)
            };

            match &binding.annotation {
                Some(annotation) => pattern_document
                    .append(": ")
                    .append(Self::annotation(annotation)),
                None => pattern_document,
            }
        })
    }

    pub(super) fn annotation(annotation: &'a Annotation) -> Document<'a> {
        match annotation {
            Annotation::Constructor {
                name,
                params,
                writable,
                ..
            } => {
                let base = if params.is_empty() && name == "Unit" {
                    Document::str("()")
                } else if params.is_empty() {
                    Document::string(name.to_string())
                } else {
                    let param_documents: Vec<_> = params.iter().map(Self::annotation).collect();
                    Document::string(name.to_string())
                        .append("<")
                        .append(join(param_documents, Document::str(", ")))
                        .append(">")
                };

                if *writable {
                    Document::str("mut ").append(base)
                } else {
                    base
                }
            }
            Annotation::Function {
                params,
                return_type,
                ..
            } => {
                let param_documents: Vec<_> = params.iter().map(Self::annotation).collect();
                let return_document = if return_type.is_unknown() {
                    Document::Sequence(vec![])
                } else {
                    Document::str(" -> ").append(Self::annotation(return_type))
                };

                Document::str("fn(")
                    .append(join(param_documents, Document::str(", ")))
                    .append(")")
                    .append(return_document)
            }
            Annotation::Unknown => Document::str("_"),
            Annotation::Tuple { elements, .. } => {
                let element_documents: Vec<_> = elements.iter().map(Self::annotation).collect();
                Document::str("(")
                    .append(join(element_documents, Document::str(", ")))
                    .append(")")
            }
            Annotation::Constant { value, text, .. } => {
                Document::string(text.clone().unwrap_or_else(|| value.to_string()))
            }
            Annotation::Opaque { .. } => Document::Sequence(vec![]),
        }
    }

    fn generics(generics: &'a [Generic]) -> Document<'a> {
        if generics.is_empty() {
            return Document::Sequence(vec![]);
        }

        let generics_documents: Vec<_> = generics
            .iter()
            .map(|g| {
                if g.bound_count() == 0 {
                    Document::string(g.name.to_string())
                } else {
                    let bounds: Vec<_> = g.bounds().map(Self::annotation).collect();
                    Document::string(g.name.to_string())
                        .append(": ")
                        .append(join(bounds, Document::str(" + ")))
                }
            })
            .collect();

        Document::str("<")
            .append(join(generics_documents, Document::str(", ")))
            .append(">")
    }

    fn attribute(&mut self, attribute: &'a Attribute) -> Document<'a> {
        self.with_leading_comments(attribute.span.byte_offset, |_| {
            let name = Document::string(attribute.name.clone());
            if attribute.args.is_empty() {
                Document::str("#[").append(name).append("]")
            } else {
                let args_documents: Vec<_> =
                    attribute.args.iter().map(Self::attribute_arg).collect();
                Document::str("#[")
                    .append(name)
                    .append("(")
                    .append(join(args_documents, Document::str(", ")))
                    .append(")]")
            }
        })
    }

    fn attribute_arg(arg: &'a AttributeArg) -> Document<'a> {
        match arg {
            AttributeArg::Flag(name) => Document::string(name.clone()),
            AttributeArg::NegatedFlag(name) => {
                Document::str("!").append(Document::string(name.clone()))
            }
            AttributeArg::String(text) => Document::string(format!("\"{}\"", text)),
            AttributeArg::Raw(text) => Document::string(format!("`{}`", text)),
        }
    }

    pub(super) fn attributes(&mut self, attributes: &'a [Attribute]) -> Document<'a> {
        if attributes.is_empty() {
            return Document::Sequence(vec![]);
        }

        let attribute_documents: Vec<_> = attributes.iter().map(|a| self.attribute(a)).collect();
        join(attribute_documents, Document::Newline).append(Document::Newline)
    }
}
