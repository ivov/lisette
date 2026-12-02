use crate::infer::core::addressability::{check_is_non_addressable, restricted_package_value};
use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;
use syntax::ast::{Expression, Literal, Span, UnaryOperator};
use syntax::program::ConformanceWitness;
use syntax::types::{CompoundKind, ErrorReported, Type};

pub(crate) struct CheckedReference {
    pub(crate) operand: Expression,
    pub(crate) operand_ty: Type,
    witnesses: Vec<ConformanceWitness>,
    pub(crate) kind: ReferenceKind,
}

pub(crate) enum ReferenceKind {
    Collapsed,
    Fresh(Type),
    Failed(Type, ErrorReported),
}

pub(crate) fn into_reference_operand(expression: Expression) -> (Expression, Span) {
    match expression {
        Expression::Paren { expression, .. } => into_reference_operand(*expression),
        Expression::Reference {
            expression, span, ..
        } => (*expression, span),
        _ => unreachable!("only a reference has a reference operand"),
    }
}

/// Checks whether an expression contains a stored Reference (`&var_name`) to a specific variable.
/// Used to detect self-referential assignment patterns like `x = Foo { field: &x }`.
///
/// Note: This does NOT reject immediately-dereferenced references like `(&x).*` since those
/// don't create circular references - the reference is created and consumed in the same expression.
pub(super) fn contains_stored_reference_to(expression: &Expression, var_name: &str) -> bool {
    match expression {
        // A reference inside a deref is immediately consumed, so it's safe
        Expression::Unary {
            operator: UnaryOperator::Deref,
            ..
        } => {
            // Don't check inside a deref - references here are immediately consumed
            false
        }
        // References in struct fields are stored
        Expression::StructCall {
            field_assignments, ..
        } => {
            field_assignments
                .iter()
                .any(|f| contains_stored_reference_to(&f.value, var_name))
                || field_assignments.iter().any(|f| {
                    // Direct reference in a field value
                    if let Expression::Reference { expression, .. } = &*f.value {
                        expression.get_var_name().as_deref() == Some(var_name)
                    } else {
                        false
                    }
                })
        }
        // References in function arguments might be stored (e.g., Some(&x))
        Expression::Call { args, spread, .. } => {
            let check = |expr: &Expression| {
                if let Expression::Reference { expression, .. } = expr {
                    expression.get_var_name().as_deref() == Some(var_name)
                } else {
                    contains_stored_reference_to(expr, var_name)
                }
            };
            args.iter().any(check) || spread.as_deref().is_some_and(check)
        }
        Expression::Literal {
            literal: Literal::Slice(elements),
            ..
        }
        | Expression::Tuple { elements, .. } => elements.iter().any(|element| {
            if let Expression::Reference { expression, .. } = element {
                expression.get_var_name().as_deref() == Some(var_name)
            } else {
                contains_stored_reference_to(element, var_name)
            }
        }),
        // Recurse but skip immediately-dereferenced contexts
        Expression::Binary { left, right, .. } => {
            contains_stored_reference_to(left, var_name)
                || contains_stored_reference_to(right, var_name)
        }
        Expression::Paren { expression, .. } | Expression::DotAccess { expression, .. } => {
            contains_stored_reference_to(expression, var_name)
        }
        Expression::IndexedAccess {
            expression, index, ..
        } => {
            contains_stored_reference_to(expression, var_name)
                || contains_stored_reference_to(index, var_name)
        }
        _ => false,
    }
}

impl InferCtx<'_> {
    pub(crate) fn infer_reference(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let checked = self.check_reference(*expression, span);
        self.finish_reference(checked, span, expected_ty)
    }

    pub(crate) fn check_reference(&mut self, operand: Expression, span: Span) -> CheckedReference {
        let store = self.store;
        let operand_ty = self.new_type_var();
        let (operand, witnesses) = self.selecting_witnesses(|this| {
            this.with_dot_access_base(false, |this| {
                let operand = this.infer_expression_kind(operand, &operand_ty, true);
                if let Type::Error(reported) = operand.get_type().resolve_in(&this.env) {
                    this.unify(&operand_ty, &Type::Error(reported), &operand.get_span());
                }
                operand
            })
        });

        let resolved_inner = operand_ty.resolve_in(&self.env);
        let kind = if resolved_inner.is_ref() {
            self.facts
                .add_overused_reference(span, operand.get_var_name());
            ReferenceKind::Collapsed
        } else if matches!(resolved_inner.unwrap_forall(), Type::Nominal { .. })
            && store.is_interface(&store.unaliased(&resolved_inner).into_type())
        {
            let reported = self.sink.report(diagnostics::infer::ref_of_interface_value(
                &resolved_inner,
                span,
            ));
            ReferenceKind::Failed(Type::Error(reported), reported)
        } else {
            // A construction or a call result is a fresh cell that no binding shares.
            let writable = match operand.unwrap_parens() {
                Expression::StructCall { .. } | Expression::Call { .. } => true,
                other => self.writable(other).permits_write(),
            };
            let ref_ty =
                Type::qualified_compound(CompoundKind::Ref, vec![operand_ty.clone()], writable);
            let restricted = restricted_package_value(&operand, store);
            let is_const = matches!(operand.unwrap_parens(), Expression::Identifier { value, .. }
                if self.is_const_var(store, value));
            if let Some(kind) = check_is_non_addressable(&operand, &self.env, self.store) {
                let reported = self
                    .sink
                    .report(diagnostics::infer::non_addressable_expression(kind, span));
                ReferenceKind::Failed(ref_ty, reported)
            } else if restricted == Some("constant") || is_const {
                let reported = self
                    .sink
                    .report(diagnostics::infer::non_addressable_const(span));
                ReferenceKind::Failed(ref_ty, reported)
            } else if let Some(kind) = restricted {
                let reported = self
                    .sink
                    .report(diagnostics::infer::non_addressable_expression(kind, span));
                ReferenceKind::Failed(ref_ty, reported)
            } else if let Some(slot) = self.converted_go_slot(&operand) {
                let reported = self
                    .sink
                    .report(diagnostics::infer::converted_go_slot_reference(
                        slot.kind.noun(),
                        slot.name,
                        span,
                    ));
                ReferenceKind::Failed(Type::Error(reported), reported)
            } else {
                ReferenceKind::Fresh(ref_ty)
            }
        };
        CheckedReference {
            operand,
            operand_ty,
            witnesses,
            kind,
        }
    }

    fn finish_reference(
        &mut self,
        checked: CheckedReference,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let CheckedReference {
            operand,
            operand_ty,
            witnesses,
            kind,
        } = checked;
        let ty = match kind {
            ReferenceKind::Collapsed => {
                self.facts.add_selected_witnesses(witnesses);
                self.unify(expected_ty, &operand_ty, &span);
                return operand;
            }
            ReferenceKind::Fresh(ref_ty) => {
                let constructed = operand.unwrap_parens().get_span();
                match self.read_only_constructions.remove(&constructed) {
                    Some(components) => {
                        self.read_only_constructions.insert(span, components);
                    }
                    None => {
                        self.read_only_constructions.remove(&span);
                    }
                }
                if let Some(var_name) = operand.get_var_name()
                    && let Some(binding_id) = self.scopes.lookup_binding_id(&var_name)
                {
                    self.facts.mark_alias_mutated(binding_id);
                    if ref_ty.is_writable() && expected_ty.resolve_in(&self.env).is_writable() {
                        self.record_loop_copy_write(&var_name, span);
                    }
                }
                self.unify(expected_ty, &ref_ty, &span);
                ref_ty
            }
            ReferenceKind::Failed(ty, reported) => {
                self.unify(expected_ty, &Type::Error(reported), &span);
                ty
            }
        };
        self.record_value_use(&operand, &operand_ty, witnesses);
        Expression::Reference {
            id: self.fresh_expression_id(),
            expression: operand.into(),
            ty,
            span,
        }
    }

    pub(crate) fn finish_reference_value(&mut self, checked: CheckedReference) -> Expression {
        self.facts.add_selected_witnesses(checked.witnesses);
        checked.operand
    }

    pub(crate) fn finish_reference_recorded(
        &mut self,
        checked: CheckedReference,
        span: Span,
        slot: &Type,
    ) -> Expression {
        let (expression, witnesses) =
            self.selecting_witnesses(|this| this.finish_reference(checked, span, slot));
        self.record_value_use(&expression, slot, witnesses);
        expression
    }

    pub(super) fn writes_through_reference(&self, target: &Expression) -> bool {
        match target {
            Expression::Paren { expression, .. } => self.writes_through_reference(expression),
            Expression::DotAccess { expression, .. }
            | Expression::IndexedAccess { expression, .. }
            | Expression::Unary {
                operator: UnaryOperator::Deref,
                expression,
                ..
            } => {
                self.peel_resolved(&expression.get_type()).is_ref()
                    || self.writes_through_reference(expression)
            }
            _ => false,
        }
    }
}
