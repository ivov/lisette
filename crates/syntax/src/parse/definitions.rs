use ecow::EcoString;
use rustc_hash::FxHashMap;

use super::{ParamMode, Parser};
use crate::ast::{
    Annotation, Attribute, AttributeArg, ConstInitializer, EnumFieldDefinition, EnumVariant,
    Expression, Generic, ParentInterface, Span, StructFieldDefinition, StructFieldKind,
    StructFields, VariantFields, Visibility, tuple_field_name,
};
use crate::lex::Token;
use crate::lex::TokenKind::*;
use crate::parse_error::ParseError;
use crate::types::Type;
use std::string;

struct DefinitionHeader<'source> {
    doc: Option<string::String>,
    attributes: Vec<Attribute>,
    name: EcoString,
    name_span: Span,
    generics: Vec<Generic>,
    start: Token<'source>,
}

impl<'source> Parser<'source> {
    fn parse_definition_header(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
        start: Token<'source>,
    ) -> DefinitionHeader<'source> {
        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
        let name = self.read_identifier();
        let generics = self.parse_generics();
        DefinitionHeader {
            doc,
            attributes,
            name,
            name_span,
            generics,
            start,
        }
    }

    pub(crate) fn parse_attributes(&mut self) -> Vec<Attribute> {
        let mut attributes = vec![];
        loop {
            self.advance_if(Semicolon);
            if !self.is(Hash) {
                break;
            }
            if let Some(attribute) = self.parse_attribute() {
                attributes.push(attribute);
            }
        }
        attributes
    }

    fn parse_attribute(&mut self) -> Option<Attribute> {
        let start = self.current_token();
        self.ensure(Hash);

        if !self.is(LeftSquareBracket) {
            self.track_error("expected `[` after `#`", "Add `[` to start the attribute");
            return None;
        }
        self.next();

        if !self.is(Identifier) {
            self.track_error(
                "expected attribute name",
                "Add an attribute name, e.g. `json` or `db`",
            );

            while self.is_not(RightSquareBracket) && !self.at_eof() {
                self.next();
            }
            self.advance_if(RightSquareBracket);
            return None;
        }

        let name = self.read_identifier();
        let args = if self.advance_if(LeftParen) {
            self.parse_attribute_args()
        } else {
            vec![]
        };

        if !self.advance_if(RightSquareBracket) {
            self.track_error("expected `]`", "Add `]` to close the attribute");
        }

        Some(Attribute {
            name: name.to_string(),
            args,
            span: self.span_from_offset(start.byte_offset),
        })
    }

    fn parse_attribute_args(&mut self) -> Vec<AttributeArg> {
        let mut args = vec![];

        while self.is_not(RightParen) && self.is_not(RightSquareBracket) && !self.at_eof() {
            match self.parse_attribute_arg() {
                Some(arg) => args.push(arg),
                None => self.resync_on_error(),
            }

            if !self.advance_if(Comma) {
                break;
            }
        }

        if !self.advance_if(RightParen) {
            self.track_error("expected `)`", "Add `)` to close the attribute arguments");
        }
        args
    }

    fn parse_attribute_arg(&mut self) -> Option<AttributeArg> {
        if self.advance_if(Bang) {
            if self.is(Identifier) {
                return Some(AttributeArg::NegatedFlag(
                    self.read_identifier().to_string(),
                ));
            } else {
                self.track_error(
                    "expected identifier after `!`",
                    "Add an identifier after `!`, e.g. `omitempty`",
                );

                return None;
            }
        }

        if self.is(Identifier) {
            return Some(AttributeArg::Flag(self.read_identifier().to_string()));
        }

        if self.is(String) {
            let token = self.current_token();
            self.next();
            let text = token.text;
            let value = if text.len() >= 2 {
                &text[1..text.len() - 1]
            } else {
                text
            };

            return Some(AttributeArg::String(value.to_string()));
        }

        if self.is(Backtick) {
            let token = self.current_token();
            self.next();
            let text = token.text;
            let value = if text.len() >= 2 {
                &text[1..text.len() - 1]
            } else {
                text
            };

            return Some(AttributeArg::Raw(value.to_string()));
        }

        self.track_error(
            "expected attribute argument",
            "Add a flag (e.g. `omitempty`), string (e.g. `\"name\"`), or raw tag (e.g. `` `json:\"name\"` ``)",
        );

        None
    }

    pub(crate) fn parse_enum_definition(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Expression {
        let start = self.current_token();

        self.ensure(Enum);

        let header = self.parse_definition_header(doc, attributes, start);

        let underlying_start = self.current_token();
        if self.advance_if(Colon) {
            let _ = self.parse_annotation();
            let underlying_span = Span::new(
                self.file_id,
                underlying_start.byte_offset,
                underlying_start.byte_length,
            );

            let error = ParseError::new(
                "Enum with underlying type",
                underlying_span,
                "enums cannot have an underlying type",
            )
            .parse_code("enum_underlying_type")
            .help(
                "Remove the `: type` annotation. To model a Go defined primitive type, use a named primitive type, e.g. `pub struct Weekday(int)`, with package-level constants.",
            );

            self.errors.push(error);
        }

        self.ensure(LeftCurlyBrace);

        self.parse_regular_enum_body(header)
    }

    fn parse_regular_enum_body(&mut self, header: DefinitionHeader<'source>) -> Expression {
        let mut variants = vec![];
        let mut seen_variants: FxHashMap<EcoString, Span> = FxHashMap::default();

        while self.is_not(RightCurlyBrace) {
            let start_position = self.stream.position;

            let variant_doc = self.collect_doc_comments().map(|(text, _)| text);
            let variant_attributes = self.parse_attributes();
            if let Some(variant) = self.parse_enum_variant_with_doc(variant_doc, variant_attributes)
            {
                self.record_enum_variant(&variant, &mut seen_variants);
                variants.push(variant);
            }
            self.expect_comma_or(RightCurlyBrace);
            self.ensure_progress(start_position, RightCurlyBrace);
        }

        self.ensure(RightCurlyBrace);

        let DefinitionHeader {
            doc,
            attributes,
            name,
            name_span,
            generics,
            start,
        } = header;
        Expression::Enum {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            variants,
            visibility: Visibility::Private,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_enum_variant_with_doc(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Option<EnumVariant> {
        if self.is_not(Identifier) {
            self.track_error(
                "expected variant name",
                "Variant names must be identifiers.",
            );

            return None;
        }

        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
        let name = self.read_identifier();

        if self.is(Equal) {
            let eq_token = self.current_token();
            let eq_span = Span::new(self.file_id, eq_token.byte_offset, eq_token.byte_length);
            let error = ParseError::new(
                "Assigned enum variant",
                eq_span,
                "enum variants cannot have assigned values",
            )
            .parse_code("enum_assigned_variant")
            .help(
                "To model a Go defined primitive type, use a named primitive type, e.g. `pub struct Weekday(int)`, with package-level constants. A Lisette enum is not a group of Go constants, so its variants take no values.",
            );

            self.errors.push(error);
            self.next();
            self.skip_assigned_variant_value();
        }

        let fields = self.parse_enum_variant_fields();

        Some(EnumVariant {
            doc,
            attributes,
            name,
            name_span,
            fields,
        })
    }

    fn skip_assigned_variant_value(&mut self) {
        self.advance_if(Minus);
        if self.is(Integer) || self.is(String) {
            self.next();
        }
    }

    fn parse_enum_variant_fields(&mut self) -> VariantFields {
        if self.advance_if(LeftParen) {
            return self.parse_tuple_variant_fields();
        }

        if self.advance_if(LeftCurlyBrace) {
            return self.parse_struct_variant_fields();
        }

        VariantFields::Unit
    }

    fn at_tuple_fields_end(&self) -> bool {
        if self.at_eof() {
            return true;
        }

        if self.is(Function) {
            return self.stream.peek_ahead(1).kind != LeftParen;
        }

        !self.can_start_annotation()
    }

    fn parse_tuple_variant_fields(&mut self) -> VariantFields {
        let mut fields = vec![];

        loop {
            if self.at_tuple_fields_end() {
                break;
            }

            let field = EnumFieldDefinition {
                name: format!("field{}", fields.len()).into(),
                name_span: Span::dummy(),
                annotation: self.parse_annotation(),
                ty: Type::uninferred(),
            };

            fields.push(field);

            self.expect_comma_or(RightParen);
        }

        self.ensure(RightParen);

        VariantFields::Tuple(fields)
    }

    fn parse_struct_variant_fields(&mut self) -> VariantFields {
        let mut fields = vec![];
        let mut seen_fields: FxHashMap<EcoString, Span> = FxHashMap::default();

        loop {
            if self.at_eof()
                || self.is(RightCurlyBrace)
                || self.at_item_boundary()
                || self.is_not(Identifier)
            {
                break;
            }

            let name_token = self.current_token();
            let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
            let name = self.read_identifier();
            let annotation = if self.ensure_in_place(Colon) || self.can_recover_annotation() {
                self.parse_annotation()
            } else {
                Annotation::Unknown
            };

            if let Some(first_span) = seen_fields.get(&name) {
                self.error_duplicate_struct_field(&name, *first_span, name_span);
            } else {
                seen_fields.insert(name.clone(), name_span);
            }

            let field = EnumFieldDefinition {
                name,
                name_span,
                annotation,
                ty: Type::uninferred(),
            };

            fields.push(field);

            self.expect_comma_or(RightCurlyBrace);
        }

        self.ensure(RightCurlyBrace);

        VariantFields::Struct(fields)
    }

    pub(crate) fn parse_struct_definition(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Expression {
        let start = self.current_token();

        self.ensure(Struct);

        let header = self.parse_definition_header(doc, attributes, start);

        if self.is(LeftParen) {
            return self.parse_tuple_struct(header);
        }

        self.parse_named_struct(header)
    }

    fn parse_named_struct(&mut self, header: DefinitionHeader<'source>) -> Expression {
        let mut fields = vec![];
        let mut seen_fields: FxHashMap<EcoString, Span> = FxHashMap::default();

        self.ensure(LeftCurlyBrace);

        while self.is_not(RightCurlyBrace) {
            let start_position = self.stream.position;

            let field_attributes = self.parse_attributes();
            let field_doc = self.collect_doc_comments().map(|(text, _)| text);
            if let Some(field) = self.parse_struct_field_with_doc(field_doc, field_attributes) {
                self.record_struct_field_name(&field.name, field.name_span, &mut seen_fields);
                fields.push(field);
            }
            self.expect_comma_or(RightCurlyBrace);
            self.ensure_progress(start_position, RightCurlyBrace);
        }

        self.ensure(RightCurlyBrace);

        let DefinitionHeader {
            doc,
            attributes,
            name,
            name_span,
            generics,
            start,
        } = header;
        Expression::Struct {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            fields: StructFields::Record(fields),
            visibility: Visibility::Private,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_tuple_struct(&mut self, header: DefinitionHeader<'source>) -> Expression {
        self.ensure(LeftParen);

        let mut fields = vec![];
        let mut index = 0;

        while self.is_not(RightParen) {
            if self.at_tuple_fields_end() {
                break;
            }

            let field_start = self.current_token();
            let annotation = self.parse_annotation();
            let field_span = self.span_from_offset(field_start.byte_offset);

            fields.push(StructFieldDefinition {
                doc: None,
                name: tuple_field_name(index),
                name_span: field_span,
                annotation,
                visibility: Visibility::Private,
                ty: Type::uninferred(),
                kind: StructFieldKind::Named { attributes: vec![] },
            });

            index += 1;
            self.expect_comma_or(RightParen);
        }

        self.ensure(RightParen);

        let DefinitionHeader {
            doc,
            attributes,
            name,
            name_span,
            generics,
            start,
        } = header;
        Expression::Struct {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            fields: StructFields::Tuple(fields),
            visibility: Visibility::Private,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_struct_field_with_doc(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Option<StructFieldDefinition> {
        let visibility = if self.advance_if(Pub) {
            Visibility::Public
        } else {
            Visibility::Private
        };

        if self.is(Mut) {
            let current = self.current_token();
            let span = Span::new(self.file_id, current.byte_offset, current.byte_length);
            if !self.too_many_errors() {
                self.errors.push(
                    ParseError::new("Misplaced `mut`", span, "`mut` goes on the field's type")
                        .parse_code("misplaced_mut")
                        .help(
                            "Place the permission right before the type, e.g. `items: mut Slice<int>`.",
                        ),
                );
            }
            self.next();
        }

        if self.is(Identifier)
            && self.current_token().text == "embed"
            && self.stream.peek_ahead(1).kind != Colon
        {
            if visibility.is_public() {
                self.track_coded_error("Invalid embedded field", "invalid_embedded_field", "embedded field cannot be `pub`", "An embedded field takes no `pub`; its visibility derives from the embedded type.");
            }
            return self.parse_embedded_field(doc, attributes);
        }

        if self.is_not(Identifier) {
            self.track_error("expected field name", "Field names must be identifiers.");
            return None;
        }

        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
        let name = self.read_identifier();

        let annotation = if self.ensure_in_place(Colon) || self.can_recover_annotation() {
            self.parse_annotation()
        } else {
            Annotation::Unknown
        };

        Some(StructFieldDefinition {
            doc,
            visibility,
            name,
            name_span,
            annotation,
            ty: Type::uninferred(),
            kind: StructFieldKind::Named { attributes },
        })
    }

    fn parse_embedded_field(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Option<StructFieldDefinition> {
        let start = self.current_token();
        self.ensure(Identifier);

        let annotation = self.parse_annotation();
        let span = self.span_from_offset(start.byte_offset);

        let Some(name) = Self::embedded_field_name(&annotation) else {
            self.track_coded_error_at(
                span,
                "Invalid embedded field",
                "invalid_embedded_field",
                "expected a named type after `embed`",
                "`embed` requires a named type; a function or tuple type cannot be embedded.",
            );

            return None;
        };

        if let Some(attribute) = attributes.first() {
            self.track_coded_error_at(attribute.span, "Invalid embedded field", "invalid_embedded_field", "embedded field cannot have attributes", "An embedded field takes no attributes; its serialization follows Go's anonymous-field inlining.");
        }

        Some(StructFieldDefinition {
            doc,
            visibility: Visibility::Private,
            name,
            name_span: span,
            annotation,
            ty: Type::uninferred(),
            kind: StructFieldKind::Embedded,
        })
    }

    fn embedded_field_name(annotation: &Annotation) -> Option<EcoString> {
        let mut current = annotation;
        loop {
            let Annotation::Constructor { name, params, .. } = current else {
                return None;
            };

            let segment = name.rsplit('.').next().unwrap_or(name);
            if (segment == "Option" || segment == "Ref") && params.len() == 1 {
                current = &params[0];
                continue;
            }
            return Some(segment.into());
        }
    }

    pub(crate) fn parse_const_definition(&mut self, doc: Option<string::String>) -> Expression {
        let start = self.current_token();

        self.ensure(Const);

        let identifier_token = self.current_token();
        let identifier_span = Span::new(
            self.file_id,
            identifier_token.byte_offset,
            identifier_token.byte_length,
        );

        let identifier = self.read_identifier();
        let annotation = if self.advance_if(Colon) {
            Some(self.parse_annotation())
        } else {
            None
        };

        let expression = if self.advance_if(Equal) {
            ConstInitializer::Value(Box::new(self.parse_expression()))
        } else {
            ConstInitializer::Declaration
        };

        Expression::Const {
            id: self.next_expression_id(),
            binding: None,
            doc,
            identifier,
            identifier_span,
            annotation,
            expression,
            visibility: Visibility::Private,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_var_declaration(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Expression {
        let start = self.current_token();

        self.ensure(Var);

        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
        let name = self.read_identifier();

        if self.advance_if(Equal) {
            return self.recover_var_initializer(start);
        }

        let annotation = if self.ensure_in_place(Colon) || self.can_recover_annotation() {
            self.parse_annotation()
        } else {
            Annotation::Unknown
        };

        if self.advance_if(Equal) {
            return self.recover_var_initializer(start);
        }

        Expression::VariableDeclaration {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            annotation,
            visibility: Visibility::Private,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn recover_var_initializer(&mut self, start: Token<'source>) -> Expression {
        self.parse_expression();
        self.error_var_initializer(self.span_from_token(start));

        self.error_expression(self.span_from_offset(start.byte_offset))
    }

    pub(crate) fn parse_impl_block(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Impl);

        let generics = self.parse_generics();

        let receiver = self.parse_annotation();

        let (receiver_name, annotation) = match &receiver {
            Annotation::Constructor { name, .. } => (name.clone(), receiver),
            _ => {
                self.track_error("expected `impl` receiver", "Use `impl TypeName { ... }`.");
                ("".into(), Annotation::Unknown)
            }
        };

        if self.is(For) {
            self.track_coded_error("Unsupported `impl ... for`", "impl_for", "interfaces need no `impl`", "Use `impl Type { ... }` to add methods. Lisette types satisfy interfaces automatically by having the required methods.");
            self.next();
            self.parse_annotation();
        }

        let mut methods = vec![];

        self.ensure(LeftCurlyBrace);

        while self.is_not(RightCurlyBrace) {
            self.advance_if(Semicolon);
            if self.is(RightCurlyBrace) {
                break;
            }

            let method_doc = self.collect_doc_comments();
            let method_attrs = self.parse_attributes();
            let is_public = self.advance_if(Pub);

            if !self.is(Function) {
                self.reject_impl_item(method_doc);
                continue;
            }

            let method = self.parse_function(
                method_doc.map(|(text, _)| text),
                method_attrs,
                ParamMode::Strict,
            );

            let method = if is_public {
                method.set_public()
            } else {
                method
            };

            methods.push(method);
        }

        self.ensure(RightCurlyBrace);

        Expression::ImplBlock {
            id: self.next_expression_id(),
            annotation,
            methods,
            receiver_name,
            generics,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_interface_definition(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
    ) -> Expression {
        let start = self.current_token();

        self.ensure(Interface);

        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);
        let name = self.read_identifier();

        let generics = self.parse_generics();

        let mut parents = vec![];
        let mut seen_parents: Vec<(EcoString, Span)> = vec![];
        let mut method_signatures = vec![];
        let mut seen_methods: Vec<(EcoString, Span)> = vec![];

        self.ensure(LeftCurlyBrace);

        while self.is_not(RightCurlyBrace) {
            self.advance_if(Semicolon);
            if self.is(RightCurlyBrace) {
                break;
            }

            let item_doc = self.collect_doc_comments();
            let method_attrs = self.parse_attributes();
            if !self.is(Function)
                && let Some(attribute) = method_attrs.first()
            {
                self.error_misplaced_attribute(attribute.span);
            }
            match self.current_token().kind {
                Function => {
                    let method =
                        self.parse_interface_method(item_doc.map(|(text, _)| text), method_attrs);
                    self.record_interface_method(&method, &mut seen_methods);
                    method_signatures.push(method);
                    self.advance_if(Semicolon);
                }

                Impl => {
                    let keyword = self.current_token();
                    let keyword_span =
                        Span::new(self.file_id, keyword.byte_offset, keyword.byte_length);
                    self.ensure(Impl);
                    self.error_impl_interface_embed(keyword_span);
                    self.parse_interface_parent(item_doc, &mut seen_parents, &mut parents);
                }

                Identifier if self.current_token().text == "embed" => {
                    self.next();
                    self.parse_interface_parent(item_doc, &mut seen_parents, &mut parents);
                }

                _ => self.reject_interface_item(item_doc),
            }
        }

        self.ensure(RightCurlyBrace);

        Expression::Interface {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            parents,
            method_signatures,
            visibility: Visibility::Private,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn record_enum_variant(
        &mut self,
        variant: &EnumVariant,
        seen_variants: &mut FxHashMap<EcoString, Span>,
    ) {
        match seen_variants.get(&variant.name) {
            Some(first_span) => {
                self.error_duplicate_enum_variant(&variant.name, *first_span, variant.name_span)
            }
            None => {
                seen_variants.insert(variant.name.clone(), variant.name_span);
            }
        }
    }

    pub(super) fn record_struct_field_name(
        &mut self,
        name: &EcoString,
        name_span: Span,
        seen_fields: &mut FxHashMap<EcoString, Span>,
    ) {
        match seen_fields.get(name) {
            Some(first_span) => self.error_duplicate_struct_field(name, *first_span, name_span),
            None => {
                seen_fields.insert(name.clone(), name_span);
            }
        }
    }

    fn reject_impl_item(&mut self, method_doc: Option<(string::String, Span)>) {
        if let Some((_, span)) = method_doc {
            self.error_detached_doc_comment(span);
        }
        self.track_coded_error(
            "Invalid `impl` item",
            "invalid_impl_item",
            "expected `fn` in impl block",
            "Only functions are allowed in `impl` blocks.",
        );

        self.next();
    }

    fn reject_interface_item(&mut self, item_doc: Option<(string::String, Span)>) {
        if let Some((_, span)) = item_doc {
            self.error_detached_doc_comment(span);
        }
        self.track_coded_error(
            "Invalid interface item",
            "invalid_interface_item",
            "expected `fn` or `embed`",
            "Only method signatures (`fn`) and embeddings (`embed`) are allowed in interfaces.",
        );
        self.next();
    }

    fn record_interface_method(
        &mut self,
        method: &Expression,
        seen_methods: &mut Vec<(EcoString, Span)>,
    ) {
        let Expression::Function {
            name, name_span, ..
        } = method
        else {
            return;
        };

        match seen_methods.iter().find(|(seen, _)| seen == name) {
            Some((_, first_span)) => {
                self.error_duplicate_interface_method(name, *first_span, *name_span)
            }
            None => seen_methods.push((name.clone(), *name_span)),
        }
    }

    fn parse_interface_parent(
        &mut self,
        item_doc: Option<(string::String, Span)>,
        seen_parents: &mut Vec<(EcoString, Span)>,
        parents: &mut Vec<ParentInterface>,
    ) {
        if let Some((_, span)) = item_doc {
            self.error_detached_doc_comment(span);
        }

        let parent_start = self.current_token();
        let annotation = self.parse_annotation();
        let parent_span = self.span_from_offset(parent_start.byte_offset);

        if let Annotation::Constructor { name, .. } = &annotation {
            if let Some((_, first_span)) = seen_parents.iter().find(|(n, _)| n == name.as_str()) {
                self.error_duplicate_embed_parent(*first_span, parent_span);
            } else {
                seen_parents.push((name.clone(), parent_span));
            }
        }

        parents.push(ParentInterface {
            annotation,
            ty: Type::uninferred(),
            span: parent_span,
        });

        self.advance_if(Semicolon);
    }
}
