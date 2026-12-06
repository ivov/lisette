use crate::infer::core::access::AccessOperation;
use crate::task::EnvResolve;
use diagnostics::infer;
pub(crate) mod bindings;
mod branches;
pub(crate) mod call_effects;
mod calls;
mod comparison;
mod control_flow;
mod definitions;
mod dot_access;
mod functions;
mod impl_blocks;
mod indexed_access;
mod literals;
mod loops;
mod method_access;
pub(crate) mod operators;
mod patterns;
mod permission;
mod primitives;
mod propagate;
mod qualified_path;
mod select;
mod struct_call;

use syntax::ast::{BinaryOperator, CallTypeArguments, Expression, Span};
use syntax::types::{Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::infer::core::context::UseContext;
use crate::infer::core::position::{Position, discards_value};
use crate::infer::expressions::primitives::is_placeholder_identifier;
use crate::infer::rules::never::Nesting;

impl InferCtx<'_> {
    fn infer_expression(&mut self, expression: Expression, expected_ty: &Type) -> Expression {
        self.infer_expression_at(
            expression,
            Position::Value(expected_ty),
            Nesting::Operand,
            AccessOperation::Read,
        )
    }

    pub(crate) fn infer_root_expression(
        &mut self,
        expression: Expression,
        position: Position<'_>,
    ) -> Expression {
        match position {
            Position::Statement if !discards_value(&expression) => {
                let slot = self.new_type_var();
                let inferred = self.infer_expression_at(
                    expression,
                    Position::Value(&slot),
                    Nesting::Root,
                    AccessOperation::Read,
                );
                self.discard_value(&inferred);
                inferred
            }
            position => {
                self.infer_expression_at(expression, position, Nesting::Root, AccessOperation::Read)
            }
        }
    }

    fn infer_expression_at(
        &mut self,
        expression: Expression,
        position: Position<'_>,
        nesting: Nesting,
        operation: AccessOperation,
    ) -> Expression {
        let (inferred, witnesses) = self.selecting_witnesses(|this| {
            let inferred = this.infer_expression_kind(
                expression,
                position,
                nesting.is_subexpression(),
                operation,
            );
            if let Position::Value(expected_ty) = position
                && let TypeKind::Error(reported) =
                    inferred.get_type().resolve_in(&this.env).into_kind()
            {
                this.unify(expected_ty, &Type::error(reported), &inferred.get_span());
            }
            inferred
        });

        if nesting == Nesting::Operand {
            self.check_never_operand(&inferred);
        }
        match position {
            Position::Value(expected_ty) => {
                self.record_value_use(&inferred, expected_ty, witnesses)
            }
            Position::Statement => {
                self.record_value_use(&inferred, &inferred.get_type(), witnesses);
                self.discard_value(&inferred);
            }
        }
        inferred
    }

    fn infer_expression_kind(
        &mut self,
        expression: Expression,
        position: Position<'_>,
        is_subexpression: bool,
        operation: AccessOperation,
    ) -> Expression {
        if self.is_dot_access_base()
            && !matches!(
                expression,
                Expression::Identifier { .. }
                    | Expression::DotAccess { .. }
                    | Expression::Paren { .. }
            )
        {
            return self.without_dot_access_base(|state| {
                state.infer_expression_kind(expression, position, is_subexpression, operation)
            });
        }

        let inferred = match expression {
            Expression::Block { items, span, .. } => self.infer_block(items, span, position),

            Expression::Let { .. } => self.infer_let_binding(expression, position),

            Expression::If {
                condition,
                consequence,
                alternative,
                span,
                ..
            } => self.infer_if(condition, consequence, alternative, span, position),

            Expression::IfLet { .. } => self.infer_if_let(expression, position),

            Expression::Match {
                subject,
                arms,
                span,
                ..
            } => self.infer_match(subject, arms, span, position),

            Expression::Assignment {
                target,
                value,
                compound_operator,
                span,
                ..
            } => {
                let assignment = self.infer_assignment(target, value, compound_operator, span);
                if let Position::Value(expected_ty) = position {
                    self.unify(expected_ty, &Type::unit(), &span);
                }
                assignment
            }

            Expression::Paren {
                expression, span, ..
            } => self.infer_paren(expression, span, position, is_subexpression, operation),

            Expression::Loop { body, span, .. } => self.infer_loop(body, span, position),

            Expression::While {
                condition,
                body,
                span,
                ..
            } => self.infer_while(condition, body, span, position),

            Expression::WhileLet {
                pattern,
                scrutinee,
                body,
                span,
                ..
            } => self.infer_while_let(pattern, scrutinee, body, span, position),

            Expression::For {
                binding,
                iterable,
                body,
                span,
                ..
            } => self.infer_for(*binding, iterable, body, span, position),

            Expression::Task {
                expression, span, ..
            } => {
                self.check_task_or_defer_in_expression("task", span, is_subexpression);
                self.infer_task(expression, span, position)
            }

            Expression::Defer {
                expression, span, ..
            } => {
                self.check_task_or_defer_in_expression("defer", span, is_subexpression);
                self.infer_defer(expression, span, position)
            }

            Expression::Assert {
                expression, span, ..
            } => self.infer_assert(expression, span, position),

            Expression::Select { arms, span, .. } => self.infer_select(arms, span, position),

            expression => match position {
                Position::Value(expected_ty) => {
                    self.infer_value_kind(expression, expected_ty, is_subexpression, operation)
                }
                Position::Statement => {
                    let slot = self.new_type_var();
                    self.infer_value_kind(expression, &slot, is_subexpression, operation)
                }
            },
        };
        self.record_access(&inferred, operation);
        inferred
    }

    #[expect(clippy::too_many_lines)]
    fn infer_value_kind(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
        is_subexpression: bool,
        operation: AccessOperation,
    ) -> Expression {
        match expression {
            Expression::Literal { literal, span, .. } => {
                self.infer_literal(literal, expected_ty, span)
            }

            Expression::Function { .. } => self.infer_function(expression, expected_ty),

            Expression::Lambda {
                params,
                return_annotation,
                body,
                span,
                ..
            } => self.infer_lambda(params, return_annotation, body, span, expected_ty),

            Expression::Unit { ty, span, .. } => self.infer_unit(ty, span, expected_ty),

            Expression::Identifier {
                ref value,
                span,
                name_span,
                ..
            } => self.infer_identifier(value.clone(), span, name_span, expected_ty),

            Expression::Call { .. } => self.infer_call(expression, expected_ty),

            Expression::Tuple { elements, span, .. } => {
                self.infer_tuple(elements, span, expected_ty)
            }

            Expression::StructCall { .. } => self.infer_struct_call(expression, expected_ty),

            Expression::DotAccess {
                expression,
                member,
                span,
                member_span,
                ..
            } => self.infer_dot_access_or_qualified_path(
                expression,
                member,
                span,
                member_span,
                expected_ty,
            ),

            Expression::Enum { .. } => expression,

            Expression::Struct { .. } => self.copy_declared_struct(expression),

            Expression::TypeAlias { .. } => self.copy_declared_type_alias(expression),

            Expression::VariableDeclaration { .. } => expression,

            Expression::ImplBlock {
                annotation,
                ty: _,
                methods,
                receiver_name,
                generics,
                span,
                ..
            } => self.infer_impl_block(annotation, methods, receiver_name, generics, span),

            Expression::Interface { .. } => self.infer_interface(expression),

            Expression::Return {
                expression, span, ..
            } => self.infer_return_statement(expression, span, is_subexpression),

            Expression::Propagate {
                expression, span, ..
            } => {
                let propagate = self.infer_propagate(expression, span, expected_ty);
                if is_subexpression && let Expression::Propagate { expression, .. } = &propagate {
                    self.check_failure_propagation_in_subexpression(expression, span);
                }
                propagate
            }

            Expression::TryBlock {
                items,
                try_keyword_span,
                span,
                ..
            } => self.infer_try_block(items, try_keyword_span, span, expected_ty),

            Expression::RecoverBlock {
                items,
                recover_keyword_span,
                span,
                ..
            } => self.infer_recover_block(items, recover_keyword_span, span, expected_ty),

            Expression::Binary {
                operator: BinaryOperator::Pipeline,
                left,
                right,
                span,
                ..
            } => match self.lower_pipeline(*left, *right, span) {
                Ok(lowered) => self.infer_expression_kind(
                    lowered,
                    Position::Value(expected_ty),
                    is_subexpression,
                    operation,
                ),
                Err(rejected) => self.infer_rejected_pipeline(rejected, expected_ty, span),
            },

            Expression::Binary { .. } | Expression::Unary { .. }
                if self.adapts_as_constant(&expression, expected_ty) =>
            {
                self.infer_constant_operation(expression, expected_ty)
            }

            Expression::Binary {
                operator,
                left,
                right,
                span,
                ..
            } => self.infer_binary(operator, left, right, expected_ty, span),

            Expression::Unary {
                operator,
                expression,
                span,
                ..
            } => self.infer_unary(operator, expression, expected_ty, span),

            Expression::Const { .. } => self.infer_const_binding(expression),

            Expression::Reference {
                expression, span, ..
            } => self.infer_reference(expression, span, expected_ty),

            Expression::IndexedAccess {
                expression,
                index,
                span,
                from_colon_syntax,
                ..
            } => {
                if from_colon_syntax {
                    self.infer_colon_subscript(expression, index, span)
                } else {
                    self.infer_indexed_access(expression, index, span, expected_ty)
                }
            }

            Expression::PackageImport {
                name,
                name_span,
                alias,
                span,
                ..
            } => Expression::PackageImport {
                id: self.fresh_expression_id(),
                name,
                name_span,
                alias,
                span,
            },

            Expression::Range {
                start,
                end,
                inclusive,
                span,
                ..
            } => self.infer_range(start, end, inclusive, span, expected_ty),

            Expression::Cast {
                expression,
                target_type,
                span,
                ..
            } => self.infer_cast(expression, target_type, span, expected_ty),

            Expression::Break { value, span, .. } => {
                self.infer_break(value, span, is_subexpression)
            }
            Expression::Continue { span, .. } => self.infer_continue(span, is_subexpression),

            Expression::Block { .. }
            | Expression::Let { .. }
            | Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Assignment { .. }
            | Expression::Paren { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::WhileLet { .. }
            | Expression::For { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Assert { .. }
            | Expression::Select { .. } => {
                unreachable!("infer_expression_kind infers expressions that take a position")
            }
        }
    }

    fn lower_pipeline(
        &mut self,
        left: Expression,
        right: Expression,
        span: Span,
    ) -> Result<Expression, RejectedPipeline> {
        let mut segments = vec![(right, span)];
        let mut current = left;
        while let Expression::Binary {
            operator: BinaryOperator::Pipeline,
            left,
            right,
            span,
            ..
        } = current
        {
            segments.push((*right, span));
            current = *left;
        }

        let mut lowered = Ok(current);
        while let Some((right, span)) = segments.pop() {
            lowered = match lowered {
                Ok(left) => self.lower_pipeline_step(left, right, span),
                Err(mut rejected) => {
                    rejected.extend(pipeline_target_parts(right));
                    Err(rejected)
                }
            };
        }
        lowered
    }

    fn lower_pipeline_step(
        &mut self,
        left: Expression,
        right: Expression,
        span: Span,
    ) -> Result<Expression, RejectedPipeline> {
        let right = Self::unwrap_parens_owned(right);
        if matches!(
            right,
            Expression::Identifier { .. }
                | Expression::DotAccess { .. }
                | Expression::Call { .. }
                | Expression::Binary {
                    operator: BinaryOperator::Pipeline,
                    ..
                }
        ) && let Some(stray) = stray_placeholder_in_target(&right)
        {
            self.sink
                .push(diagnostics::parse::misplaced_pipeline_placeholder(stray));
            return Err(rejected_step(left, pipeline_target_parts(right)));
        }
        let right = match right {
            Expression::Binary {
                operator: BinaryOperator::Pipeline,
                left: inner_left,
                right: inner_right,
                span,
                ..
            } => match self.lower_pipeline(*inner_left, *inner_right, span) {
                Ok(lowered) => lowered,
                Err(rejected) => return Err(rejected_step(left, rejected)),
            },
            other => other,
        };

        match right {
            Expression::Identifier { .. } | Expression::DotAccess { .. } => Ok(Expression::Call {
                id: self.fresh_expression_id(),
                expression: Box::new(right),
                args: vec![left],
                spread: None,
                type_arguments: CallTypeArguments::none(),
                ty: Type::uninferred(),
                span,
            }),
            Expression::Call {
                expression,
                mut args,
                mut spread,
                type_arguments,
                ty,
                ..
            } => {
                let (has_placeholder, repeated) = {
                    let mut placeholders = args
                        .iter()
                        .chain(spread.as_deref())
                        .filter(|arg| is_placeholder_identifier(arg))
                        .map(Expression::get_span);
                    (placeholders.next().is_some(), placeholders.next())
                };

                if let Some(repeated) = repeated {
                    self.sink
                        .push(diagnostics::parse::repeated_pipeline_placeholder(repeated));
                    return Err(rejected_step(left, pipeline_target_parts(*expression)));
                }
                if !has_placeholder {
                    args.insert(0, left);
                } else if let Some(index) = args.iter().position(is_placeholder_identifier) {
                    if index == 0 {
                        self.facts
                            .add_redundant_pipeline_placeholder(args[0].get_span());
                    }
                    args[index] = left;
                } else {
                    spread = Some(Box::new(left));
                }
                Ok(Expression::Call {
                    id: self.fresh_expression_id(),
                    expression,
                    args,
                    spread,
                    type_arguments,
                    ty,
                    span,
                })
            }
            Expression::Propagate {
                span: propagate_span,
                ..
            } => {
                self.sink
                    .push(diagnostics::parse::propagate_in_pipeline(propagate_span));
                Err(rejected_step(left, pipeline_target_parts(right)))
            }
            other => {
                self.sink.push(diagnostics::parse::invalid_pipeline_target(
                    other.get_span(),
                ));
                Err(rejected_step(left, Vec::new()))
            }
        }
    }

    fn infer_rejected_pipeline(
        &mut self,
        rejected: RejectedPipeline,
        expected_ty: &Type,
        span: Span,
    ) -> Expression {
        let elements = rejected
            .into_iter()
            .map(|part| {
                let ty = self.new_type_var();
                match part {
                    PipelinePart::Value(value) => {
                        self.with_value_context(|state| state.infer_expression(value, &ty))
                    }
                    PipelinePart::Callee(callee) => self
                        .with_use_context(UseContext::Callee, |state| {
                            state.infer_expression(callee, &ty)
                        }),
                }
            })
            .collect();
        let error_ty = Type::error(
            self.sink
                .delay_error("a rejected pipeline has no diagnostic"),
        );
        self.unify(expected_ty, &error_ty, &span);
        Expression::Tuple {
            id: self.fresh_expression_id(),
            elements,
            ty: error_ty,
            span,
        }
    }

    fn unwrap_parens_owned(mut expression: Expression) -> Expression {
        loop {
            match expression {
                Expression::Paren {
                    expression: inner, ..
                } => expression = *inner,
                other => return other,
            }
        }
    }

    fn check_task_or_defer_in_expression(
        &mut self,
        kind: &str,
        span: Span,
        is_subexpression: bool,
    ) {
        if is_subexpression && !self.is_value_context() {
            self.sink
                .push(infer::control_flow_in_expression(kind, span));
        }
    }
}

enum PipelinePart {
    Value(Expression),
    Callee(Expression),
}

type RejectedPipeline = Vec<PipelinePart>;

fn rejected_step(left: Expression, target_parts: RejectedPipeline) -> RejectedPipeline {
    let mut parts = Vec::new();
    if stray_placeholder(&left).is_none() {
        parts.push(PipelinePart::Value(left));
    }
    parts.extend(target_parts);
    parts
}

fn pipeline_target_parts(target: Expression) -> RejectedPipeline {
    let callee = match target {
        Expression::Paren { expression, .. } | Expression::Propagate { expression, .. } => {
            return pipeline_target_parts(*expression);
        }
        Expression::Binary {
            operator: BinaryOperator::Pipeline,
            left,
            right,
            ..
        } => {
            let mut parts = pipeline_target_parts_of_value(*left);
            parts.extend(pipeline_target_parts(*right));
            return parts;
        }
        Expression::Call { expression, .. } => *expression,
        callee @ (Expression::Identifier { .. } | Expression::DotAccess { .. }) => callee,
        _ => return Vec::new(),
    };

    if stray_placeholder(&callee).is_some() {
        return Vec::new();
    }
    vec![PipelinePart::Callee(callee)]
}

fn pipeline_target_parts_of_value(value: Expression) -> RejectedPipeline {
    match value {
        Expression::Binary {
            operator: BinaryOperator::Pipeline,
            left,
            right,
            ..
        } => {
            let mut parts = pipeline_target_parts_of_value(*left);
            parts.extend(pipeline_target_parts(*right));
            parts
        }
        value => rejected_step(value, Vec::new()),
    }
}

fn stray_placeholder(expression: &Expression) -> Option<Span> {
    match expression {
        Expression::Identifier { span, .. } if is_placeholder_identifier(expression) => Some(*span),
        Expression::Binary {
            operator: BinaryOperator::Pipeline,
            left,
            right,
            ..
        } => stray_placeholder(left).or_else(|| stray_placeholder_in_target(right.unwrap_parens())),
        _ => expression
            .children()
            .into_iter()
            .find_map(stray_placeholder),
    }
}

fn stray_placeholder_in_target(target: &Expression) -> Option<Span> {
    match target {
        Expression::Call {
            expression,
            args,
            spread,
            ..
        } => stray_placeholder(expression).or_else(|| {
            args.iter()
                .chain(spread.as_deref())
                .filter(|arg| !is_placeholder_identifier(arg))
                .find_map(stray_placeholder)
        }),
        other => stray_placeholder(other),
    }
}
