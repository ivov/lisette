use crate::infer::core::context::bindings::{BindingMutFacts, LoopElementMutFacts};
use diagnostics::infer;
use std::mem;

use crate::infer::core::context::{InferCtx, LoopContext};
use crate::task::EnvResolve;
use syntax::ast::{Binding, BindingId, BindingKind, Expression, Pattern, Span};
use syntax::program::ValueUseKey;
use syntax::type_queries;
use syntax::type_queries::IterSeqKind;
use syntax::types::{IterableKind, SimpleKind, Type, TypeKind};

use crate::infer::core::position::Position;
use crate::infer::rules::LoopExit;

fn collect_nested_loop_and_lambda_spans(
    expression: &Expression,
    nested_loops: &mut Vec<Span>,
    lambdas: &mut Vec<Span>,
) {
    match expression {
        Expression::Loop { span, .. }
        | Expression::While { span, .. }
        | Expression::WhileLet { span, .. }
        | Expression::For { span, .. } => nested_loops.push(*span),
        Expression::Lambda { span, .. } => lambdas.push(*span),
        _ => {}
    }
    for child in expression.children() {
        collect_nested_loop_and_lambda_spans(child, nested_loops, lambdas);
    }
}

impl InferCtx<'_> {
    pub(super) fn infer_loop(
        &mut self,
        body: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        let break_ty = self.new_type_var();
        let breaks = body.contains_break();
        if breaks
            && let Position::Value(expected_ty) = position
            && !expected_ty.resolve_in(&self.env).is_variable()
        {
            self.unify(&break_ty, expected_ty, &span);
        }

        let id = self.fresh_expression_id();
        self.facts.add_value_suppliers(id, Vec::new());
        let new_body = self.with_loop(
            LoopContext::Value {
                ty: break_ty.clone(),
                result: id,
            },
            |this| this.infer_root_expression(*body, Position::Statement),
        );

        let loop_type = if breaks { break_ty } else { Type::never() };

        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &loop_type, &span);
        }

        Expression::Loop {
            id,
            body: new_body.into(),
            ty: loop_type,
            span,
        }
    }

    pub(super) fn infer_while(
        &mut self,
        condition: Box<Expression>,
        body: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        self.unify_statement_loop(position, &span, "while");
        self.record_parenthesized_condition(&condition, "while");

        let new_condition = self.infer_condition(*condition);
        if let Some(span) = Self::find_propagate(&new_condition) {
            self.sink.push(infer::propagate_in_condition(span));
        }

        let new_body = self.with_loop(LoopContext::Statement, |s| {
            s.infer_root_expression(*body, Position::Statement)
        });

        Expression::While {
            id: self.fresh_expression_id(),
            condition: new_condition.into(),
            body: new_body.into(),
            span,
        }
    }

    pub(super) fn infer_while_let(
        &mut self,
        pattern: Pattern,
        scrutinee: Box<Expression>,
        body: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        self.unify_statement_loop(position, &span, "while");

        let scrutinee_ty = self.new_type_var();
        let new_scrutinee = self.infer_expression(*scrutinee, &scrutinee_ty);
        self.require_unadapted_value(&new_scrutinee);

        let resolved_scrutinee_ty = scrutinee_ty.resolve_in(&self.env);
        self.check_subject_matchable(&resolved_scrutinee_ty, &new_scrutinee.get_span());
        self.mark_scrutinee_mutated_for_writable_components(&new_scrutinee, &resolved_scrutinee_ty);

        let region = body.get_span();
        let (new_pattern, new_body) = self.with_scope(region, |this| {
            let new_pattern =
                this.infer_pattern(pattern, resolved_scrutinee_ty, BindingKind::WhileLet);
            let new_body = this.with_loop(LoopContext::Statement, |s| {
                s.infer_root_expression(*body, Position::Statement)
            });
            (new_pattern, new_body)
        });

        Expression::WhileLet {
            id: self.fresh_expression_id(),
            pattern: new_pattern,
            scrutinee: new_scrutinee.into(),
            body: new_body.into(),
            span,
        }
    }

    pub(super) fn infer_for(
        &mut self,
        binding: Binding,
        iterable: Box<Expression>,
        body: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        let store = self.store;
        self.unify_statement_loop(position, &span, "for");

        let iterable_ty = self.new_type_var();
        let new_iterable = self.infer_expression(*iterable, &iterable_ty);
        self.require_unadapted_value(&new_iterable);

        let (element_ty, iterable_kind) = self.infer_for_element_type(&iterable_ty, &new_iterable);
        let requires_tuple_destructuring = iterable_kind.yields_key_value();

        if let Some(annotation) = &binding.annotation {
            let annotated_ty = self.declarer().convert_to_type(store, annotation, &span);
            self.unify(&element_ty, &annotated_ty, &span);
        }

        let mutable = binding.mut_span.is_some();
        if mutable && !binding.pattern.is_identifier() {
            self.sink
                .push(infer::mut_not_allowed(binding.mut_span.unwrap_or(span)));
        }
        let mut demoted_from_writable = false;
        let binding_element_ty = if mutable {
            element_ty.clone()
        } else {
            let resolved = element_ty.resolve_in(&self.env);
            demoted_from_writable = resolved.is_writable();
            self.store.demoted_at_binding(&resolved)
        };

        if mutable && binding_element_ty.resolve_in(&self.env).is_writable() {
            self.mark_place_root_mutated(&new_iterable);
        }

        let region = body.get_span();
        let (new_binding, new_body) = self.with_scope(region, |this| {
            let inferred_pattern = this.infer_pattern(
                binding.pattern,
                binding_element_ty.clone(),
                BindingKind::Let { mutable },
            );

            let element_binding_id = inferred_pattern
                .get_identifier()
                .and_then(|name| this.scopes.lookup_binding_id(&name));
            if let Some(binding_id) = element_binding_id {
                let collection = this
                    .place_root_name(new_iterable.unwrap_parens())
                    .map(|root| root.to_string());
                this.binding_mut_facts.insert(
                    binding_id,
                    BindingMutFacts::LoopElement(LoopElementMutFacts {
                        collection,
                        was_demoted: demoted_from_writable,
                        reads: Vec::new(),
                        writes: Vec::new(),
                    }),
                );
            }

            let new_binding = Binding {
                pattern: inferred_pattern,
                annotation: binding.annotation,
                ty: binding_element_ty.clone(),
                mut_span: binding.mut_span,
            };

            if requires_tuple_destructuring && element_ty.is_tuple() {
                match &new_binding.pattern {
                    Pattern::Tuple { .. } => (),
                    Pattern::WildCard { .. } => (),
                    _ => {
                        this.sink.push(infer::tuple_literal_required_in_loop(span));
                    }
                }
            }

            let new_body = this.with_loop(LoopContext::Statement, |s| {
                s.infer_root_expression(*body, Position::Statement)
            });
            if let Some(binding_id) = element_binding_id {
                this.report_dead_loop_copy_writes(binding_id, &new_body);
            }
            (new_binding, new_body)
        });

        let id = self.fresh_expression_id();
        self.facts.add_iterable_kind(id, iterable_kind);
        Expression::For {
            id,
            binding: Box::new(new_binding),
            iterable: new_iterable.into(),
            body: new_body.into(),
            span,
        }
    }

    pub(super) fn insert_loop_copy_write(&mut self, name: &str, span: Span) {
        let Some(binding_id) = self.scopes.lookup_binding_id(name) else {
            return;
        };
        let Some(inference) = self
            .binding_mut_facts
            .get_mut(&binding_id)
            .and_then(|binding| binding.as_loop_element_mut())
        else {
            return;
        };
        inference.writes.push(span);
    }

    fn report_dead_loop_copy_writes(&mut self, binding_id: BindingId, body: &Expression) {
        let Some(inference) = self
            .binding_mut_facts
            .get_mut(&binding_id)
            .and_then(|binding| binding.as_loop_element_mut())
        else {
            return;
        };
        let writes = mem::take(&mut inference.writes);
        let reads = mem::take(&mut inference.reads);
        if writes.is_empty() {
            return;
        }
        let mut nested_loops = Vec::new();
        let mut lambdas = Vec::new();
        collect_nested_loop_and_lambda_spans(body, &mut nested_loops, &mut lambdas);
        let observes = |read: &Span, write: &Span| {
            read.byte_offset >= write.end()
                || lambdas.iter().any(|lambda| lambda.contains(read))
                || nested_loops
                    .iter()
                    .any(|nested_loop| nested_loop.contains(read) && nested_loop.contains(write))
        };

        let dead_write = writes
            .iter()
            .find(|write| !reads.iter().any(|read| observes(read, write)));
        if let Some(write) = dead_write
            && let Some(binding) = self.state.facts.binding(binding_id)
        {
            let diagnostic =
                infer::loop_copy_write(&binding.name, inference.collection.as_deref(), *write);
            self.sink.push(diagnostic);
        }
    }

    fn classify_iterable(
        &mut self,
        iter_seq: Option<IterSeqKind>,
        resolved_iterable_ty: &Type,
        has_iterable_error: bool,
        iterable_expr: &Expression,
    ) -> IterableKind {
        match iter_seq {
            Some(IterSeqKind::Seq) => IterableKind::Seq,
            Some(IterSeqKind::Seq2) => IterableKind::Seq2,
            None => IterableKind::of(resolved_iterable_ty).unwrap_or_else(|| {
                if !has_iterable_error {
                    self.sink
                        .push(infer::unknown_iterable_type(iterable_expr.get_span()));
                }
                IterableKind::Slice
            }),
        }
    }

    fn infer_for_element_type(
        &mut self,
        iterable_ty: &Type,
        iterable_expr: &Expression,
    ) -> (Type, IterableKind) {
        let store = self.store;

        let resolved_unpeeled = iterable_ty.resolve_in(&self.env).strip_refs();

        let (iter_seq, resolved_iterable_ty) =
            match type_queries::peel_to_iter_seq(&resolved_unpeeled, |id| store.get_definition(id))
            {
                Some((kind, seq)) => (Some(kind), seq),
                None => (None, resolved_unpeeled.receiver_shape()),
            };

        let iterable_error = match resolved_iterable_ty.kind() {
            TypeKind::Error(reported) => Some(reported),
            _ => None,
        };

        let iterable_kind = self.classify_iterable(
            iter_seq,
            &resolved_iterable_ty,
            iterable_error.is_some(),
            iterable_expr,
        );

        let fallback_args;
        let seq_args = resolved_iterable_ty
            .spelling()
            .filter(|_| iter_seq.is_some())
            .map(|spelling| spelling.args.as_slice());
        let iterable_ty_args = match seq_args.or_else(|| resolved_iterable_ty.get_type_params()) {
            Some(args) => args,
            None => {
                let element = match iterable_error {
                    Some(reported) => Type::error(*reported),
                    None => self.new_type_var(),
                };
                fallback_args = [element.clone(), element];
                &fallback_args
            }
        };

        let element_ty = match iterable_kind {
            IterableKind::String => {
                let receiver = iterable_expr.root_identifier().unwrap_or("s");
                Type::error(self.sink.report(infer::string_not_iterable(
                    iterable_expr.get_span(),
                    receiver,
                )))
            }

            IterableKind::Slice | IterableKind::Channel if !iterable_ty_args.is_empty() => {
                iterable_ty_args[0].clone()
            }

            IterableKind::EnumeratedSlice if !iterable_ty_args.is_empty() => {
                Type::tuple(vec![Type::int(), iterable_ty_args[0].clone()])
            }

            IterableKind::Array => match resolved_iterable_ty.kind() {
                TypeKind::Array { element, .. } => element.as_ref().clone(),
                _ => unreachable!("an array kind comes from an array type"),
            },

            IterableKind::Map | IterableKind::Seq2 if iterable_ty_args.len() >= 2 => {
                Type::tuple(vec![
                    iterable_ty_args[0].clone(),
                    iterable_ty_args[1].clone(),
                ])
            }

            IterableKind::Seq if !iterable_ty_args.is_empty() => iterable_ty_args[0].clone(),

            IterableKind::Range(range) if range.has_start() && !iterable_ty_args.is_empty() => {
                let elem_ty = &iterable_ty_args[0];
                if !elem_ty.is_simple(SimpleKind::Int) && !elem_ty.is_variable() {
                    self.sink.push(infer::non_int_range_not_iterable(
                        elem_ty,
                        iterable_expr.get_span(),
                    ));
                }
                elem_ty.clone()
            }

            IterableKind::Range(range) if !range.has_start() => {
                let range_name = resolved_iterable_ty
                    .display_name()
                    .map(|name| name.to_string())
                    .unwrap_or_default();
                Type::error(self.sink.report(infer::range_not_iterable(
                    &range_name,
                    iterable_expr.get_span(),
                )))
            }

            _ => Type::error(self.sink.report(infer::not_iterable(
                &resolved_iterable_ty,
                iterable_expr.get_span(),
            ))),
        };

        (element_ty, iterable_kind)
    }

    pub(super) fn infer_break(
        &mut self,
        value: Option<Box<Expression>>,
        span: Span,
        is_subexpression: bool,
    ) -> Expression {
        if is_subexpression {
            self.sink
                .push(infer::control_flow_in_expression("break", span));
        }
        self.check_loop_exit(span, LoopExit::Break);

        let new_value = if let Some(val) = value {
            let break_ty = match self.loop_break_type().cloned() {
                Some(break_ty) => break_ty,
                None if self.is_inside_loop() => {
                    Type::error(self.sink.report(infer::break_value_in_non_loop(span)))
                }
                None => Type::error(
                    self.sink
                        .delay_error("a `break` value outside a loop has no diagnostic"),
                ),
            };

            let inferred = self.with_value_context(|s| s.infer_expression(*val, &break_ty));
            if let Some(result) = self.loop_result() {
                self.facts
                    .add_value_suppliers(result, vec![ValueUseKey::value(&inferred)]);
            }
            Some(Box::new(inferred))
        } else {
            if let Some(break_ty) = self.loop_break_type().cloned() {
                let unit = Type::unit();
                self.unify(&break_ty, &unit, &span);
            }
            None
        };

        Expression::Break {
            id: self.fresh_expression_id(),
            value: new_value,
            span,
        }
    }

    pub(super) fn infer_continue(&mut self, span: Span, is_subexpression: bool) -> Expression {
        if is_subexpression {
            self.sink
                .push(infer::control_flow_in_expression("continue", span));
        }
        self.check_loop_exit(span, LoopExit::Continue);

        Expression::Continue {
            id: self.fresh_expression_id(),
            span,
        }
    }
}
