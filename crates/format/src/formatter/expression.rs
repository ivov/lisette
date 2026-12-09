use super::Formatter;
use super::INDENT_WIDTH;
use super::sequence::{PatternEntry, SiblingEntry, binding_end};
use crate::comments::prepend_comments;
use crate::document::{Document, concat, flex_break, join, strict_break};
use syntax::ast::{
    Annotation, BinaryOperator, Binding, CallTypeArguments, Expression, FormatStringPart,
    IfLetAlternative, LetMode, Literal, MatchArm, Pattern, SelectArm, Span, StructFieldAssignment,
    StructSpread, UnaryOperator,
};

impl<'a> Formatter<'a> {
    pub(crate) fn expression(&mut self, expression: &'a Expression) -> Document<'a> {
        let start = expression.get_span().byte_offset;
        let comments = self.comments.take_comments_before(start);

        let document = match expression {
            Expression::Literal { literal, span, .. } => self.literal(literal, span.end()),

            Expression::Identifier { value, .. } => Document::string(value.to_string()),

            Expression::Unit { span, .. } => self.unit(span.end()),

            Expression::Paren { expression, .. } => Document::str("(")
                .append(self.expression(expression))
                .append(")"),

            Expression::Binary {
                operator,
                left,
                right,
                ..
            } => self.binary_operator(operator, left, right),

            Expression::Unary {
                operator,
                expression,
                ..
            } => self.unary_operator(operator, expression),

            Expression::Call {
                expression,
                args,
                spread,
                type_arguments,
                span,
                ..
            } => self.call(expression, args, spread, type_arguments, span.end()),

            Expression::DotAccess {
                expression, member, ..
            } => self.dot_access(expression, member),

            Expression::IndexedAccess {
                expression,
                index,
                from_colon_syntax,
                ..
            } => self.indexed_access(expression, index, *from_colon_syntax),

            Expression::Tuple { elements, span, .. } => self.tuple(elements, span.end()),

            Expression::StructCall {
                name,
                field_assignments,
                spread,
                span,
                ..
            } => self.struct_call(name, field_assignments, spread, span.end()),

            Expression::Assignment {
                target,
                value,
                compound_operator,
                ..
            } => self.assignment(target, value, *compound_operator),

            Expression::Task { expression, .. } => self.task(expression),

            Expression::Defer { expression, .. } => self.defer_(expression),

            Expression::Assert { expression, .. } => self.assert_(expression),

            Expression::Propagate { expression, .. } => self.propagate_(expression),

            Expression::Reference { expression, .. } => self.reference(expression),

            Expression::Range {
                start,
                end,
                inclusive,
                ..
            } => self.range(start, end, *inclusive),

            Expression::Cast {
                expression,
                target_type,
                ..
            } => self.cast(expression, target_type),

            Expression::Lambda {
                params,
                return_annotation,
                body,
                span,
                ..
            } => self.lambda(params, return_annotation, body, span),

            Expression::Function { .. }
            | Expression::Struct { .. }
            | Expression::Enum { .. }
            | Expression::TypeAlias { .. }
            | Expression::Interface { .. }
            | Expression::ImplBlock { .. }
            | Expression::Const { .. }
            | Expression::VariableDeclaration { .. }
            | Expression::PackageImport { .. } => self.definition(expression),

            Expression::Break { .. }
            | Expression::Continue { .. }
            | Expression::Block { .. }
            | Expression::Let { .. }
            | Expression::Return { .. }
            | Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::WhileLet { .. }
            | Expression::For { .. }
            | Expression::Select { .. }
            | Expression::TryBlock { .. }
            | Expression::RecoverBlock { .. } => self.control_flow(expression),
        };

        prepend_comments(document, comments)
    }

    fn control_flow(&mut self, expression: &'a Expression) -> Document<'a> {
        match expression {
            Expression::Break { value, .. } => {
                if let Some(value) = value {
                    Document::str("break ").append(self.expression(value))
                } else {
                    Document::str("break")
                }
            }

            Expression::Continue { .. } => Document::str("continue"),

            Expression::Block { items, span, .. } => self.block(items, span),

            Expression::Let {
                binding,
                value,
                mode,
                ..
            } => self.let_(binding, value, mode),

            Expression::Return { expression, .. } => self.return_(expression),

            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => self.if_(condition, consequence, alternative.as_deref()),

            Expression::IfLet {
                pattern,
                scrutinee,
                consequence,
                alternative,
                ..
            } => self.if_let(pattern, scrutinee, consequence, alternative),

            Expression::Match {
                subject,
                arms,
                span,
                ..
            } => self.match_(subject, arms, span),

            Expression::Loop { body, .. } => self.loop_(body),

            Expression::While {
                condition, body, ..
            } => self.while_(condition, body),

            Expression::WhileLet {
                pattern,
                scrutinee,
                body,
                ..
            } => self.while_let(pattern, scrutinee, body),

            Expression::For {
                binding,
                iterable,
                body,
                ..
            } => self.for_(binding, iterable, body),

            Expression::Select { arms, span, .. } => self.select(arms, span),

            Expression::TryBlock { items, span, .. } => self.try_block(items, span),

            Expression::RecoverBlock { items, span, .. } => self.recover_block(items, span),

            _ => unreachable!("control_flow called with {expression:?}"),
        }
    }

    pub(super) fn literal(&mut self, literal: &'a Literal, end: u32) -> Document<'a> {
        match literal {
            Literal::Integer { value, text } => {
                if let Some(original) = text {
                    Document::string(original.clone())
                } else {
                    Document::string(value.to_string())
                }
            }
            Literal::Float { value, text } => match text {
                Some(original) => Document::string(original.clone()),
                None => {
                    let rendered = value.to_string();
                    if rendered.contains('.') || rendered.contains('e') || rendered.contains('E') {
                        Document::string(rendered)
                    } else {
                        Document::string(format!("{}.0", rendered))
                    }
                }
            },
            Literal::Imaginary(coefficient) => {
                if *coefficient == coefficient.trunc() && coefficient.abs() < 1e15 {
                    Document::string(format!("{}i", *coefficient as i64))
                } else {
                    Document::string(format!("{}i", coefficient))
                }
            }
            Literal::Boolean(boolean) => Document::str(if *boolean { "true" } else { "false" }),
            Literal::String { value, raw: true } if value.contains('\n') => {
                Document::verbatim(format!("r\"{value}\""))
            }
            Literal::String { value, raw: true } => Document::string(format!("r\"{value}\"")),
            Literal::String { value, raw: false } if value.contains('\n') => {
                Document::verbatim(format!("\"{value}\""))
            }
            Literal::String { value, raw: false } => Document::string(format!("\"{value}\"")),
            Literal::Char(character) => Document::string(format!("'{character}'")),
            Literal::Slice(elements) => self.slice(elements, end),
            Literal::FormatString(parts) => self.format_string(parts),
        }
    }

    fn slice(&mut self, elements: &'a [Expression], end: u32) -> Document<'a> {
        if elements.is_empty() {
            return self.empty_delimited(Document::Sequence(vec![]), "[", "]", "[]", end);
        }

        let entries = self.expression_entries(elements);
        self.delimited(Document::str("["), "", "]", entries, end)
    }

    fn format_string(&mut self, parts: &'a [FormatStringPart]) -> Document<'a> {
        let mut documents = vec![Document::str("f\"")];

        for part in parts {
            match part {
                FormatStringPart::Text(text) if text.contains('\n') => {
                    documents.push(Document::verbatim(text.clone()))
                }
                FormatStringPart::Text(text) => documents.push(Document::string(text.clone())),
                FormatStringPart::Expression(expression) => {
                    documents.push(Document::str("{"));
                    documents.push(Document::string(self.interpolation(expression)));
                    documents.push(Document::str("}"));
                }
            }
        }

        documents.push(Document::str("\""));
        concat(documents)
    }

    fn interpolation(&mut self, expression: &'a Expression) -> String {
        let rendered = self.expression(expression).to_pretty_string(isize::MAX);
        let mut content = if rendered.contains('\n') {
            let span = expression.get_span();
            self.comments
                .source_slice(span.byte_offset, span.byte_length)
                .to_string()
        } else {
            rendered
        };

        if content.starts_with('{') {
            content.insert(0, ' ');
        }
        content
    }

    fn block(&mut self, items: &'a [Expression], span: &Span) -> Document<'a> {
        let block_end = span.byte_offset + span.byte_length;

        if items.is_empty() {
            return self.empty_delimited(Document::Sequence(vec![]), "{", "}", "{}", block_end);
        }

        let mut documents = Vec::new();

        for (index, item) in items.iter().enumerate() {
            let start = item.get_span().byte_offset;
            let leading = self.comments.take_comments_and_blank_lines_before(start);

            if index > 0 {
                documents.push(Document::Newline);
            }
            if index > 0 && leading.has_blank_line {
                documents.push(Document::Newline);
            }

            let item_document = self.expression(item);
            documents.push(prepend_comments(item_document, leading.document));

            let next_start = items
                .get(index + 1)
                .map_or(block_end, |next| next.get_span().byte_offset);
            if let Some(trailing) = self
                .comments
                .take_trailing_comments_after(item.get_span().end(), next_start)
            {
                documents.push(Document::str(" "));
                documents.push(trailing);
            }
        }

        let split = self.comments.take_split_at_line_start(block_end);
        if let Some(trailing) = split.trailing {
            documents.push(Document::str(" "));
            documents.push(trailing);
        }
        if let Some(leading) = split.leading {
            documents.push(Document::Newline);
            documents.push(leading.force_break());
        }

        let body = concat(documents);

        Document::str("{")
            .append(Document::Newline.append(body).nest(INDENT_WIDTH))
            .append(Document::Newline)
            .append("}")
            .force_break()
    }

    fn let_(
        &mut self,
        binding: &'a Binding,
        value: &'a Expression,
        mode: &'a LetMode,
    ) -> Document<'a> {
        let (keyword, else_block) = match mode {
            LetMode::Plain => ("let ", None),
            LetMode::Assert => ("let assert ", None),
            LetMode::Else { block, .. } => ("let ", Some(block.as_ref())),
            LetMode::InvalidAssertElse { block, .. } => ("let assert ", Some(block.as_ref())),
        };

        let base = Document::str(keyword)
            .append(self.binding(binding))
            .append(" = ")
            .append(self.expression(value));

        if let Some(else_expression) = else_block {
            base.append(" else ").append(self.as_block(else_expression))
        } else {
            base
        }
    }

    fn return_(&mut self, expression: &'a Expression) -> Document<'a> {
        if matches!(expression, Expression::Unit { .. }) {
            Document::str("return")
        } else {
            Document::str("return ").append(self.expression(expression))
        }
    }

    fn if_(
        &mut self,
        condition: &'a Expression,
        consequence: &'a Expression,
        alternative: Option<&'a Expression>,
    ) -> Document<'a> {
        let if_document = Document::str("if ")
            .append(self.header_expression(condition))
            .append(" ")
            .append(self.as_inline_block(consequence));

        match alternative {
            None | Some(Expression::Unit { .. }) => if_document,
            Some(alternative @ (Expression::If { .. } | Expression::IfLet { .. })) => if_document
                .append(" else ")
                .append(self.expression(alternative)),
            Some(alternative) => if_document
                .append(" else ")
                .append(self.as_inline_block(alternative)),
        }
        .group()
    }

    fn if_let(
        &mut self,
        pattern: &'a Pattern,
        scrutinee: &'a Expression,
        consequence: &'a Expression,
        alternative: &'a IfLetAlternative,
    ) -> Document<'a> {
        let if_let_document = Document::str("if let ")
            .append(self.pattern(pattern))
            .append(" = ")
            .append(self.header_expression(scrutinee))
            .append(" ")
            .append(self.as_inline_block(consequence));

        match alternative {
            IfLetAlternative::Absent => if_let_document,
            IfLetAlternative::Present { expression, .. } => match expression.as_ref() {
                Expression::If { .. } | Expression::IfLet { .. } => if_let_document
                    .append(" else ")
                    .append(self.expression(expression)),
                _ => if_let_document
                    .append(" else ")
                    .append(self.as_inline_block(expression)),
            },
        }
        .group()
    }

    pub(super) fn as_block(&mut self, expression: &'a Expression) -> Document<'a> {
        match expression {
            Expression::Block { items, span, .. } => self.block(items, span),
            _ => Document::str("{ ")
                .append(self.expression(expression))
                .append(" }"),
        }
    }

    fn as_inline_block(&mut self, expression: &'a Expression) -> Document<'a> {
        match expression {
            Expression::Block { items, span, .. } => {
                if items.len() == 1 && !self.comments.has_comments_in_range(*span) {
                    let expression = self.expression(&items[0]);
                    return Document::str("{")
                        .append(strict_break("", " ").append(expression).nest(INDENT_WIDTH))
                        .append(strict_break("", " "))
                        .append("}");
                }
                self.block(items, span)
            }
            _ => {
                let expression = self.expression(expression);
                Document::str("{")
                    .append(strict_break("", " ").append(expression).nest(INDENT_WIDTH))
                    .append(strict_break("", " "))
                    .append("}")
            }
        }
    }

    fn match_arm_entries(&mut self, arms: &'a [MatchArm]) -> Vec<SiblingEntry<'a>> {
        let mut entries: Vec<SiblingEntry<'a>> = Vec::with_capacity(arms.len());
        for arm in arms {
            let start = arm.pattern.get_span().byte_offset;
            self.push_sibling_entry(&mut entries, start, |s| s.match_arm(arm));
        }
        entries
    }

    fn match_arm(&mut self, arm: &'a MatchArm) -> Document<'a> {
        let pattern = self.pattern(&arm.pattern);
        let expression = self.expression(&arm.expression);
        let pattern_with_guard = if let Some(guard) = &arm.guard {
            pattern.append(" if ").append(self.expression(guard))
        } else {
            pattern
        };

        pattern_with_guard
            .append(" => ")
            .append(expression)
            .append(",")
    }

    fn match_(
        &mut self,
        subject: &'a Expression,
        arms: &'a [MatchArm],
        span: &Span,
    ) -> Document<'a> {
        let entries = self.match_arm_entries(arms);

        let header = Document::str("match ").append(self.header_expression(subject));
        self.sibling_body(header, entries, span.end())
    }

    fn loop_(&mut self, body: &'a Expression) -> Document<'a> {
        Document::str("loop ").append(self.as_block(body))
    }

    fn while_(&mut self, condition: &'a Expression, body: &'a Expression) -> Document<'a> {
        Document::str("while ")
            .append(self.header_expression(condition))
            .append(" ")
            .append(self.as_block(body))
    }

    fn while_let(
        &mut self,
        pattern: &'a Pattern,
        scrutinee: &'a Expression,
        body: &'a Expression,
    ) -> Document<'a> {
        Document::str("while let ")
            .append(self.pattern(pattern))
            .append(" = ")
            .append(self.header_expression(scrutinee))
            .append(" ")
            .append(self.as_block(body))
    }

    fn for_(
        &mut self,
        binding: &'a Binding,
        iterable: &'a Expression,
        body: &'a Expression,
    ) -> Document<'a> {
        Document::str("for ")
            .append(self.binding(binding))
            .append(" in ")
            .append(self.header_expression(iterable))
            .append(" ")
            .append(self.as_block(body))
    }

    fn binary_operator(
        &mut self,
        operator: &BinaryOperator,
        left_operand: &'a Expression,
        right_operand: &'a Expression,
    ) -> Document<'a> {
        if matches!(operator, BinaryOperator::Pipeline) {
            return self.pipeline(left_operand, right_operand);
        }

        self.expression(left_operand)
            .append(" ")
            .append(Self::binary_operator_symbol(operator))
            .append(strict_break("", " "))
            .append(self.expression(right_operand))
            .group()
            .measure_flat()
    }

    fn binary_operator_symbol(operator: &BinaryOperator) -> &'static str {
        use BinaryOperator::*;

        match operator {
            Addition => "+",
            Subtraction => "-",
            Multiplication => "*",
            Division => "/",
            Remainder => "%",
            BitwiseAnd => "&",
            BitwiseOr => "|",
            BitwiseXor => "^",
            BitwiseAndNot => "&^",
            ShiftLeft => "<<",
            ShiftRight => ">>",
            LessThan => "<",
            LessThanOrEqual => "<=",
            GreaterThan => ">",
            GreaterThanOrEqual => ">=",
            Equal => "==",
            NotEqual => "!=",
            And => "&&",
            Or => "||",
            Pipeline => unreachable!(),
        }
    }

    fn header_expression(&mut self, expression: &'a Expression) -> Document<'a> {
        let Expression::Binary {
            operator,
            left,
            right,
            ..
        } = expression
        else {
            return self.expression(expression);
        };

        if matches!(operator, BinaryOperator::Pipeline) {
            return self.expression(expression);
        }

        let start = expression.get_span().byte_offset;
        let comments = self.comments.take_comments_before(start);

        let document = self
            .header_expression(left)
            .append(" ")
            .append(Self::binary_operator_symbol(operator))
            .append(" ")
            .append(self.header_expression(right))
            .group()
            .measure_flat();

        prepend_comments(document, comments)
    }

    fn pipeline(&mut self, left: &'a Expression, right: &'a Expression) -> Document<'a> {
        let mut segments = vec![right];
        let mut current = left;

        while let Expression::Binary {
            operator: BinaryOperator::Pipeline,
            left: step_left,
            right: step_right,
            ..
        } = current
        {
            segments.push(step_right);
            current = step_left;
        }
        segments.push(current);
        segments.reverse();

        let has_comments_between_steps = segments.windows(2).any(|pair| {
            let from = pair[0].get_span().end();
            let to = pair[1].get_span().byte_offset;
            let gap = Span::new(pair[0].get_span().file_id, from, to.saturating_sub(from));
            self.comments.has_comments_in_range(gap)
        });

        if segments.len() == 2 && !has_comments_between_steps {
            return self
                .expression(segments[0])
                .append(flex_break("", " "))
                .append("|> ")
                .append(self.expression(segments[1]))
                .nest_if_broken(INDENT_WIDTH)
                .group();
        }

        let mut documents = Vec::new();
        for (index, segment) in segments.iter().enumerate() {
            if index > 0 {
                documents.push(Document::Newline);
                documents.extend(
                    self.comments
                        .take_comments_before(segment.get_span().byte_offset)
                        .map(|leading| leading.append(Document::Newline)),
                );
                documents.push(Document::str("|> "));
            }
            documents.push(self.expression(segment));
            if let Some(next) = segments.get(index + 1)
                && let Some(trailing) = self.comments.take_trailing_comments_after(
                    segment.get_span().end(),
                    next.get_span().byte_offset,
                )
            {
                documents.push(Document::str(" "));
                documents.push(trailing);
            }
        }

        concat(documents).nest(INDENT_WIDTH)
    }

    fn unary_operator(
        &mut self,
        operator: &UnaryOperator,
        expression: &'a Expression,
    ) -> Document<'a> {
        match operator {
            UnaryOperator::Negative => Document::str("-").append(self.expression(expression)),
            UnaryOperator::Not => Document::str("!").append(self.expression(expression)),
            UnaryOperator::BitwiseNot => Document::str("^").append(self.expression(expression)),
            UnaryOperator::Deref => self.expression(expression).append(".*"),
        }
    }

    fn call(
        &mut self,
        callee: &'a Expression,
        args: &'a [Expression],
        spread: &'a Option<Box<Expression>>,
        type_arguments: &'a CallTypeArguments,
        end: u32,
    ) -> Document<'a> {
        if let Expression::DotAccess {
            expression: inner,
            member,
            span,
            ..
        } = callee
        {
            let (root, mut chain_segments) = collect_method_chain(inner);
            let member_start = span.byte_offset + span.byte_length - member.len() as u32;
            chain_segments.push(MethodChainSegment {
                member,
                member_start,
                args,
                spread,
                type_arguments,
                end,
            });

            if chain_segments.len() >= 2 {
                return self.format_method_chain(root, &chain_segments);
            }
            if self
                .comments
                .has_comment_immediately_before(chain_segments[0].member_start.saturating_sub(1))
            {
                return self.format_method_chain(root, &chain_segments);
            }
        }

        let head = self
            .expression(callee)
            .append(Self::format_type_arguments(type_arguments));
        self.format_call_with_head(head, args, spread, end)
    }

    fn format_type_arguments(type_arguments: &'a CallTypeArguments) -> Document<'a> {
        if type_arguments.is_empty() {
            Document::Sequence(vec![])
        } else {
            let types: Vec<_> = type_arguments.annotations().map(Self::annotation).collect();
            Document::str("<")
                .append(join(types, Document::str(", ")))
                .append(">")
        }
    }

    fn format_call_with_head(
        &mut self,
        head: Document<'a>,
        args: &'a [Expression],
        spread: &'a Option<Box<Expression>>,
        end: u32,
    ) -> Document<'a> {
        if args.is_empty() && spread.is_none() {
            return self.empty_delimited(head, "(", ")", "()", end);
        }

        if let Some(spread_expr) = spread {
            if args.is_empty() && !self.comments.has_comments_before(end) {
                let spread_document = self.expression(spread_expr).append(Document::str("..."));
                return head
                    .append("(")
                    .append(spread_document.group().next_break_fits())
                    .append(")")
                    .group()
                    .next_break_does_not_fit();
            }
            let mut entries = self.expression_entries(args);
            let spread_start = spread_expr.get_span().byte_offset;
            self.push_pattern_entry(&mut entries, spread_start, |formatter| {
                formatter
                    .expression(spread_expr)
                    .append(Document::str("..."))
            });

            let joined = self.join_pattern_entries(entries, "", end);
            return Self::wrap_args(head, joined.body, joined.close_separator)
                .next_break_does_not_fit();
        }

        let Some((last, init)) = args.split_last().filter(|(last, _)| {
            let last_span = last.get_span();
            let after_last = Span::new(
                last_span.file_id,
                last_span.end(),
                end.saturating_sub(last_span.end()),
            );
            is_inlinable_arg(last, args.len()) && !self.comments.has_comments_in_range(after_last)
        }) else {
            let entries = self.expression_entries(args);
            let joined = self.join_pattern_entries(entries, "", end);
            return Self::wrap_args(head, joined.body, joined.close_separator);
        };

        let mut entries = self.expression_entries(init);
        let last_start = last.get_span().byte_offset;
        self.push_pattern_entry(&mut entries, last_start, |formatter| {
            formatter.expression(last).group().next_break_fits()
        });

        let joined = self.join_pattern_entries(entries, "", end);
        Self::wrap_args(head, joined.body, joined.close_separator).next_break_does_not_fit()
    }

    fn wrap_args(
        head: Document<'a>,
        body: Document<'a>,
        close_separator: Document<'a>,
    ) -> Document<'a> {
        head.append("(")
            .append(strict_break("", ""))
            .append(body)
            .nest_if_broken(INDENT_WIDTH)
            .append(close_separator)
            .append(")")
            .group()
    }

    fn format_method_chain(
        &mut self,
        root: &'a Expression,
        segments: &[MethodChainSegment<'a>],
    ) -> Document<'a> {
        let root_document = self.expression(root);
        self.format_method_chain_with_root(root_document, segments)
    }

    fn format_method_chain_with_root(
        &mut self,
        root_document: Document<'a>,
        segments: &[MethodChainSegment<'a>],
    ) -> Document<'a> {
        let segment_documents: Vec<Document<'a>> = segments
            .iter()
            .map(|segment| {
                let comments = self.comments.take_comments_before(segment.member_start);
                let head = Document::str(".")
                    .append(segment.member)
                    .append(Self::format_type_arguments(segment.type_arguments));
                let call_document = strict_break("", "").append(self.format_call_with_head(
                    head,
                    segment.args,
                    segment.spread,
                    segment.end,
                ));
                match comments {
                    Some(comment) => strict_break("", "")
                        .append(comment)
                        .force_break()
                        .append(call_document),
                    None => call_document,
                }
            })
            .collect();

        root_document
            .append(concat(segment_documents).nest_if_broken(INDENT_WIDTH))
            .group()
    }

    fn dot_access(&mut self, expression: &'a Expression, member: &'a str) -> Document<'a> {
        self.expression(expression).append(".").append(member)
    }

    fn indexed_access(
        &mut self,
        expression: &'a Expression,
        index: &'a Expression,
        from_colon_syntax: bool,
    ) -> Document<'a> {
        let body = if from_colon_syntax && let Expression::Range { start, end, .. } = index {
            let start_document = match start {
                Some(start_bound) => self.expression(start_bound),
                None => Document::str(""),
            };

            let end_document = match end {
                Some(end_bound) => self.expression(end_bound),
                None => Document::str(""),
            };

            start_document.append(":").append(end_document)
        } else {
            self.expression(index)
        };

        self.expression(expression)
            .append("[")
            .append(body)
            .append("]")
    }

    fn tuple(&mut self, elements: &'a [Expression], end: u32) -> Document<'a> {
        let entries = self.expression_entries(elements);
        self.delimited(Document::str("("), "", ")", entries, end)
    }

    fn struct_field_assignment(&mut self, field: &'a StructFieldAssignment) -> Document<'a> {
        if let Expression::Identifier { value, .. } = &*field.value
            && value == &field.name
        {
            return Document::string(field.name.to_string());
        }

        Document::string(field.name.to_string())
            .append(": ")
            .append(self.expression(&field.value))
    }

    fn struct_call(
        &mut self,
        name: &'a str,
        fields: &'a [StructFieldAssignment],
        spread: &'a StructSpread,
        end: u32,
    ) -> Document<'a> {
        let mut entries: Vec<PatternEntry<'a>> = Vec::with_capacity(fields.len());
        for field in fields {
            self.push_pattern_entry(&mut entries, field.name_span.byte_offset, |s| {
                s.struct_field_assignment(field)
            });
        }

        if entries.is_empty() && matches!(spread, StructSpread::None) {
            return Document::str(name).append(" {}");
        }

        match spread {
            StructSpread::None => {}
            StructSpread::From(spread_expression) => {
                let dots_position = spread_expression.get_span().byte_offset.saturating_sub(2);
                self.push_pattern_entry(&mut entries, dots_position, |formatter| {
                    Document::str("..").append(formatter.expression(spread_expression))
                });
            }
            StructSpread::Autofill { span } => {
                self.push_pattern_entry(&mut entries, span.byte_offset, |_| Document::str(".."));
            }
        }

        self.delimited(Document::str(name).append(" {"), " ", "}", entries, end)
    }

    fn assignment(
        &mut self,
        target: &'a Expression,
        value: &'a Expression,
        compound_operator: Option<BinaryOperator>,
    ) -> Document<'a> {
        if let Some(operator) = compound_operator
            && let Some(symbol) = operator.compound_assignment_symbol()
        {
            return self
                .expression(target)
                .append(" ")
                .append(symbol)
                .append(" ")
                .append(self.expression(value));
        }

        self.expression(target)
            .append(" = ")
            .append(self.expression(value))
    }

    fn lambda(
        &mut self,
        params: &'a [Binding],
        return_annotation: &'a Annotation,
        body: &'a Expression,
        span: &'a Span,
    ) -> Document<'a> {
        let after = params.last().map_or(span.byte_offset + 1, binding_end);
        let end = self.closing_position(b'|', after, body.get_span().byte_offset);
        let params_document = if params.is_empty() {
            self.empty_delimited(Document::Sequence(vec![]), "|", "|", "||", end)
        } else {
            let entries = self.parameter_entries(params);
            self.delimited(Document::str("|"), "", "|", entries, end)
                .measure_flat()
        };

        let return_document = if return_annotation.is_unknown() {
            Document::Sequence(vec![])
        } else {
            Document::str(" -> ").append(Self::annotation(return_annotation))
        };

        let body_document = self.expression(body);

        params_document
            .append(return_document)
            .append(" ")
            .append(body_document)
    }

    fn task(&mut self, expression: &'a Expression) -> Document<'a> {
        Document::str("task ").append(self.expression(expression))
    }

    fn defer_(&mut self, expression: &'a Expression) -> Document<'a> {
        Document::str("defer ").append(self.expression(expression))
    }

    fn assert_(&mut self, expression: &'a Expression) -> Document<'a> {
        Document::str("assert ").append(self.expression(expression))
    }

    fn try_block(&mut self, items: &'a [Expression], span: &Span) -> Document<'a> {
        Document::str("try ").append(self.block(items, span))
    }

    fn recover_block(&mut self, items: &'a [Expression], span: &Span) -> Document<'a> {
        Document::str("recover ").append(self.block(items, span))
    }

    fn range(
        &mut self,
        start: &'a Option<Box<Expression>>,
        end: &'a Option<Box<Expression>>,
        inclusive: bool,
    ) -> Document<'a> {
        let start_document = match start {
            Some(bound) => self.expression(bound),
            None => Document::Sequence(vec![]),
        };

        let end_document = match end {
            Some(bound) => self.expression(bound),
            None => Document::Sequence(vec![]),
        };

        let operator = if inclusive { "..=" } else { ".." };
        start_document.append(operator).append(end_document)
    }

    fn cast(&mut self, expression: &'a Expression, target_type: &'a Annotation) -> Document<'a> {
        self.expression(expression)
            .append(" as ")
            .append(Self::annotation(target_type))
    }

    fn select(&mut self, arms: &'a [SelectArm], span: &Span) -> Document<'a> {
        let mut entries: Vec<SiblingEntry<'a>> = Vec::with_capacity(arms.len());
        for (index, arm) in arms.iter().enumerate() {
            let start = Self::select_arm_start(arm);
            let upper_bound = arms
                .get(index + 1)
                .map(Self::select_arm_start)
                .unwrap_or_else(|| span.end());
            self.push_sibling_entry(&mut entries, start, |s| s.select_arm_body(arm, upper_bound));
        }
        self.sibling_body(Document::str("select"), entries, span.end())
    }

    fn select_arm_start(arm: &'a SelectArm) -> u32 {
        match arm {
            SelectArm::Receive { binding, .. } => binding.get_span().byte_offset,
            SelectArm::Send {
                send_expression, ..
            } => send_expression.get_span().byte_offset,
            SelectArm::MatchReceive {
                receive_expression, ..
            } => receive_expression.get_span().byte_offset,
            SelectArm::WildCard { body, .. } => body.get_span().byte_offset,
        }
    }

    fn select_arm_body(&mut self, arm: &'a SelectArm, upper_bound: u32) -> Document<'a> {
        match arm {
            SelectArm::Receive {
                binding,
                receive_expression,
                body,
                ..
            } => Document::str("let ")
                .append(self.pattern(binding))
                .append(" = ")
                .append(self.expression(receive_expression))
                .append(" => ")
                .append(self.expression(body))
                .append(","),
            SelectArm::Send {
                send_expression,
                body,
            } => self
                .expression(send_expression)
                .append(" => ")
                .append(self.expression(body))
                .append(","),
            SelectArm::MatchReceive {
                receive_expression,
                arms,
            } => {
                let header = Document::str("match ").append(self.expression(receive_expression));
                let last_arm_end = arms
                    .last()
                    .map(|a| a.expression.get_span().end())
                    .unwrap_or(0);
                let body_end = self.closing_position(b'}', last_arm_end, upper_bound);
                let entries = self.match_arm_entries(arms);
                self.sibling_body(header, entries, body_end).append(",")
            }
            SelectArm::WildCard { body, .. } => Document::str("_")
                .append(" => ")
                .append(self.expression(body))
                .append(","),
        }
    }

    fn propagate_(&mut self, expression: &'a Expression) -> Document<'a> {
        self.expression(expression).append("?")
    }

    fn reference(&mut self, expression: &'a Expression) -> Document<'a> {
        Document::str("&").append(self.expression(expression))
    }
}

struct MethodChainSegment<'a> {
    member: &'a str,
    member_start: u32,
    args: &'a [Expression],
    spread: &'a Option<Box<Expression>>,
    type_arguments: &'a CallTypeArguments,
    end: u32,
}

fn collect_method_chain(expression: &Expression) -> (&Expression, Vec<MethodChainSegment<'_>>) {
    let mut segments = Vec::new();
    let mut current = expression;

    while let Expression::Call {
        expression,
        args,
        spread,
        type_arguments,
        span: call_span,
        ..
    } = current
    {
        let Expression::DotAccess {
            expression: inner,
            member,
            span,
            ..
        } = expression.as_ref()
        else {
            break;
        };

        let member_start = span.byte_offset + span.byte_length - member.len() as u32;
        segments.push(MethodChainSegment {
            member,
            member_start,
            args,
            spread,
            type_arguments,
            end: call_span.end(),
        });

        current = inner;
    }

    segments.reverse();
    (current, segments)
}

fn is_inlinable_arg(expression: &Expression, arity: usize) -> bool {
    matches!(
        expression,
        Expression::Lambda { .. }
            | Expression::Block { .. }
            | Expression::Match { .. }
            | Expression::Tuple { .. }
            | Expression::Literal {
                literal: Literal::Slice(_),
                ..
            }
    ) || matches!(expression, Expression::Call { .. } if arity == 1)
}
