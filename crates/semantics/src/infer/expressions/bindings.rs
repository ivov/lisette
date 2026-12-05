use crate::infer::core::access::AccessOperation;
use crate::infer::core::context::bindings::{BindingMutFacts, LetMutFacts, LetMutFix};
use crate::task::EnvResolve;
use diagnostics::infer::NeverLetExit;
use syntax::EcoString;
use syntax::ast::{Binding, BindingKind, Expression, IdentifierResolution, Literal, Pattern, Span};
use syntax::types::{Symbol, Type, contains_unknown};

use crate::infer::core::context::InferCtx;
use crate::infer::core::position::Position;
use crate::infer::rules::never::Nesting;
use crate::model::facts::obligations::EmptyCollectionObligation;

enum ConstInitReject {
    NotSimple,
    Composite,
    RuntimeValue(EcoString, Span),
}

impl InferCtx<'_> {
    fn classify_const_init(&self, expression: &Expression) -> Option<ConstInitReject> {
        match expression.unwrap_parens() {
            Expression::Literal { literal, .. } => match literal {
                Literal::Slice(_) => Some(ConstInitReject::Composite),
                Literal::FormatString(_) => Some(ConstInitReject::NotSimple),
                _ => None,
            },
            Expression::Identifier {
                value,
                resolution,
                span,
                ..
            } => {
                let is_constant = match resolution {
                    IdentifierResolution::Binding(_) => self.scopes.is_local_const(value),
                    IdentifierResolution::Definition { name, .. } => self.store.is_const(name),
                    IdentifierResolution::Method { .. } => false,
                    IdentifierResolution::Unresolved => true,
                };

                (!is_constant).then(|| ConstInitReject::RuntimeValue(value.clone(), *span))
            }
            Expression::Binary { left, right, .. } => self
                .classify_const_init(left)
                .or_else(|| self.classify_const_init(right)),
            Expression::Unary { expression, .. } => self.classify_const_init(expression),
            Expression::StructCall { .. } => Some(ConstInitReject::Composite),
            Expression::Tuple { .. } => Some(ConstInitReject::Composite),
            dot if self.is_package_const_access(dot) => None,
            _ => Some(ConstInitReject::NotSimple),
        }
    }

    fn newtype_literal(&self, expression: &Expression) -> Option<String> {
        let Expression::Call {
            expression: callee,
            args,
            ..
        } = expression.unwrap_parens()
        else {
            return None;
        };
        let Expression::Identifier {
            resolution: IdentifierResolution::Definition { name, .. },
            ..
        } = callee.unwrap_parens()
        else {
            return None;
        };
        if !self
            .store
            .get_definition(name)
            .is_some_and(|d| d.is_newtype())
        {
            return None;
        }
        let [Expression::Literal { literal, .. }] = args.as_slice() else {
            return None;
        };
        match literal {
            Literal::Integer { value, text } => {
                Some(text.clone().unwrap_or_else(|| value.to_string()))
            }
            Literal::Float { value, text } => {
                Some(text.clone().unwrap_or_else(|| value.to_string()))
            }
            Literal::Boolean(value) => Some(value.to_string()),
            Literal::String { value, raw: false }
                if !value.contains(['"', '\\']) && !value.contains(char::is_control) =>
            {
                Some(format!("\"{value}\""))
            }
            _ => None,
        }
    }

    fn is_package_const_access(&self, expression: &Expression) -> bool {
        let Expression::DotAccess {
            expression: inner,
            member,
            ..
        } = expression
        else {
            return false;
        };
        let inner_ty = inner.get_type();
        let Some(package_id) = inner_ty.as_import_namespace() else {
            return false;
        };
        let qualified = Symbol::from_parts(package_id, member.as_str());
        self.store.is_const(qualified.as_str())
    }

    pub(super) fn infer_const_binding(&mut self, expression: Expression) -> Expression {
        let Expression::Const {
            binding,
            doc,
            annotation,
            expression,
            identifier,
            identifier_span,
            visibility,
            span,
            ..
        } = expression
        else {
            unreachable!("infer_const_binding called with non-Const expression");
        };
        let store = self.store;
        let ty = if let Some(annotation) = &annotation {
            let ty = self.declarer().convert_to_type(store, annotation, &span);
            if contains_unknown(&ty) {
                self.sink
                    .push(diagnostics::infer::unknown_in_const_annotation(
                        annotation.get_span(),
                    ));
            }
            ty
        } else {
            self.lookup_type(store, &identifier)
                .map(|scheme| scheme.body)
                .unwrap_or_else(|| self.new_type_var())
        };

        let new_expression = expression.map_value(|expression| {
            let checkpoint = self.sink.checkpoint();
            let expression = self.infer_expression(expression, &ty);
            match self.classify_const_init(&expression) {
                None => {}
                Some(ConstInitReject::NotSimple) => {
                    self.sink
                        .drop_code_since(&checkpoint, "infer.control_flow_in_expression");
                    let literal_form = self.newtype_literal(&expression).map(|literal| {
                        format!(
                            "const {identifier}: {} = {literal}",
                            ty.resolve_in(&self.env)
                        )
                    });
                    self.sink
                        .push(diagnostics::infer::const_requires_simple_expression(
                            expression.get_span(),
                            literal_form.as_deref(),
                            self.scopes.lookup_fn_return_type().is_some(),
                        ));
                }
                Some(ConstInitReject::Composite) => {
                    self.sink
                        .push(diagnostics::infer::const_disallows_composite(
                            expression.get_span(),
                        ));
                }
                Some(ConstInitReject::RuntimeValue(name, span)) => {
                    self.sink
                        .push(diagnostics::infer::const_reads_runtime_value(&name, span));
                }
            }
            expression
        });

        if let Some(id) = binding {
            self.scopes.mark_const_initialized(&identifier, id);
        }

        Expression::Const {
            id: self.fresh_expression_id(),
            binding,
            doc,
            identifier,
            identifier_span,
            expression: new_expression,
            annotation,
            ty,
            span,
            visibility,
        }
    }

    pub(super) fn infer_let_binding(
        &mut self,
        expression: Expression,
        position: Position<'_>,
    ) -> Expression {
        let Expression::Let {
            binding,
            value,
            mode,
            span,
            ..
        } = expression
        else {
            unreachable!("infer_let_binding called with non-Let expression");
        };
        let binding = *binding;
        let mutable = binding.is_mutable();
        let mut_span = binding.mut_span;
        let store = self.store;
        let has_annotation = binding.annotation.is_some();
        let binding_name = binding.pattern.get_identifier();
        let pattern_span = binding.pattern.get_span();

        let is_assert = mode.is_assert();
        if is_assert && !self.scopes.has_test_context() {
            self.sink
                .push(diagnostics::infer::assert_without_test_context(
                    pattern_span,
                ));
        }

        let ty = if let Some(annotation) = &binding.annotation {
            self.declarer().convert_to_type(store, annotation, &span)
        } else {
            self.new_type_var()
        };

        let new_value = self.infer_let_value(*value, &ty);

        let new_mode = mode.map_else(|else_expression, else_span| {
            self.infer_let_else(else_expression, else_span, &span)
        });

        let mut demoted_from_writable = false;
        let binding_ty = if mutable || has_annotation || !binding.pattern.is_identifier() {
            ty.clone()
        } else {
            let resolved = ty.resolve_in(&self.env);
            demoted_from_writable = resolved.is_writable();
            self.store.demoted_at_binding(&resolved)
        };

        if mutable
            && binding_ty.resolve_in(&self.env).is_writable()
            && let Some((binding_id, _)) = self.binding_for_place(&new_value)
        {
            self.facts.mark_alias_mutated(binding_id);
        }

        let is_plain_identifier = binding.pattern.is_identifier();
        if !is_plain_identifier {
            self.mark_scrutinee_mutated_for_writable_components(
                &new_value,
                &binding_ty.resolve_in(&self.env),
            );
        }
        let inferred_pattern = self.infer_pattern(
            binding.pattern,
            binding_ty.clone(),
            BindingKind::Let { mutable },
        );

        if is_plain_identifier {
            let mutability = let_mut_fix(mutable || is_assert, demoted_from_writable);
            self.record_let_mut_facts(&inferred_pattern, &new_value, mutability, has_annotation);
        }

        let new_binding = Binding {
            pattern: inferred_pattern,
            annotation: binding.annotation,
            ty: binding_ty,
            mut_span,
        };

        if !has_annotation
            && new_value.is_empty_collection()
            && let Some(ref name) = binding_name
        {
            let package_id = self.cursor.package_id().to_string();
            self.facts
                .add_empty_collection_obligation(EmptyCollectionObligation {
                    name: name.to_string(),
                    ty: new_binding.ty.clone(),
                    span,
                    package_id,
                });
        }

        if mutable && !new_binding.pattern.is_identifier() {
            self.sink.push(diagnostics::infer::disallowed_mut_use(
                mut_span.unwrap_or(span),
            ));
        }

        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &Type::unit(), &span);
        }

        Expression::Let {
            id: self.fresh_expression_id(),
            binding: Box::new(new_binding),
            value: new_value.into(),
            mode: new_mode,
            ty: Type::unit(),
            span,
        }
    }

    fn infer_let_value(&mut self, value: Expression, ty: &Type) -> Expression {
        let checkpoint = self.sink.checkpoint();
        let whole_value_is_name = value.unwrap_parens().as_dotted_path().is_some();
        let new_value = self.with_whole_let_value(whole_value_is_name, |state| {
            state.with_value_context(|state| {
                state.infer_expression_at(
                    value,
                    Position::Value(ty),
                    Nesting::Value,
                    AccessOperation::Read,
                )
            })
        });
        if new_value.get_type().resolve_in(&self.env).is_never()
            && !self.sink.has_errors_since(&checkpoint)
            && let Some((exit, exit_span)) = never_let_exit(&new_value)
        {
            let reported = self
                .sink
                .report(diagnostics::infer::never_let_value(exit, exit_span));
            self.close_with_error(ty, reported);
        }
        new_value
    }

    fn infer_let_else(
        &mut self,
        else_expression: Expression,
        else_span: Span,
        span: &Span,
    ) -> Expression {
        let else_ty = self.new_type_var();
        let new_else = self.infer_expression_at(
            else_expression,
            Position::Value(&else_ty),
            Nesting::Value,
            AccessOperation::Read,
        );

        let resolved_else_ty = else_ty.resolve_in(&self.env);
        if new_else.diverges().is_none() && !resolved_else_ty.is_never() {
            self.sink
                .push(diagnostics::infer::let_else_must_diverge(else_span));
        }
        let never_ty = Type::never();
        self.unify(&else_ty, &never_ty, span);

        new_else
    }

    fn record_let_mut_facts(
        &mut self,
        pattern: &Pattern,
        value: &Expression,
        mutability: LetMutFix,
        annotated: bool,
    ) {
        let Some(name) = pattern.get_identifier() else {
            return;
        };
        let Some(binding_id) = self.scopes.lookup_binding_id(&name) else {
            return;
        };
        let source = self.value_source(value.unwrap_parens(), &name);
        self.binding_mut_facts.insert(
            binding_id,
            BindingMutFacts::Let(LetMutFacts {
                mutability,
                source,
                annotated,
            }),
        );
    }
}

fn let_mut_fix(has_mut_or_assert: bool, demoted_from_writable: bool) -> LetMutFix {
    if has_mut_or_assert {
        LetMutFix::NoFix
    } else if demoted_from_writable {
        LetMutFix::RestoreWriteWithMut
    } else {
        LetMutFix::AddMut
    }
}

fn never_let_exit(value: &Expression) -> Option<(NeverLetExit, Span)> {
    match value {
        Expression::Return {
            expression, span, ..
        } => {
            let exit = if matches!(expression.as_ref(), Expression::Unit { .. }) {
                NeverLetExit::BareReturn
            } else {
                NeverLetExit::ReturnOnly
            };
            Some((exit, *span))
        }
        Expression::Break { span, .. } => Some((NeverLetExit::Break, *span)),
        Expression::Continue { span, .. } => Some((NeverLetExit::Continue, *span)),
        Expression::Paren { expression, .. } => never_let_exit(expression),
        Expression::Block { items, .. } => {
            let index = items.iter().position(|item| item.diverges().is_some())?;
            let (exit, span) = never_let_exit(&items[index])?;
            let exit = match exit {
                NeverLetExit::ReturnOnly if index > 0 => NeverLetExit::ReturnAfterWork,
                other => other,
            };
            Some((exit, span))
        }
        Expression::Loop { body, span, .. } => match body.as_ref() {
            Expression::Block { items, .. } if items.is_empty() => None,
            _ => Some((NeverLetExit::LoopWithoutBreak, keyword_span(span, "loop"))),
        },
        Expression::Call {
            expression: callee,
            span,
            ..
        } => {
            let name = match callee.unwrap_parens() {
                Expression::Identifier { value, .. } => Some(value.to_string()),
                _ => None,
            };
            Some((NeverLetExit::NeverCall(name), *span))
        }
        Expression::Match { span, .. } => {
            Some((NeverLetExit::EveryArm, keyword_span(span, "match")))
        }
        Expression::If { span, .. } | Expression::IfLet { span, .. } => {
            Some((NeverLetExit::EveryBranch, keyword_span(span, "if")))
        }
        Expression::Identifier { .. } => None,
        _ => Some((NeverLetExit::Other, value.get_span())),
    }
}

fn keyword_span(span: &Span, keyword: &str) -> Span {
    Span::new(span.file_id, span.byte_offset, keyword.len() as u32)
}
