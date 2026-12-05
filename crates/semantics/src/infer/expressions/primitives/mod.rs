use crate::infer::core::access::AccessOperation;
use crate::model::facts::obligations::{StatementTailObligation, ValueUseMode};
use crate::task::EnvResolve;
use syntax::EcoString;
use syntax::ast::{BindingId, DeadCodeCause, Expression, IdentifierResolution, Span};
use syntax::program::{MethodName, ValueUseKey};
use syntax::types::{CompoundKind, Symbol, Type, TypeKind, TypeScheme};

use crate::infer::core::context::{InferCtx, UseContext};
use crate::infer::core::position::{Position, is_statement_only};

mod assignments;
mod name_errors;
pub(super) mod references;

impl InferCtx<'_> {
    pub(super) fn infer_paren(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        position: Position<'_>,
        is_subexpression: bool,
        operation: AccessOperation,
    ) -> Expression {
        if !is_subexpression {
            self.check_jump_in_expression(&expression);
        }

        let mut new_expression =
            self.infer_expression_kind(*expression, position, is_subexpression, operation);
        new_expression.set_span(span);
        new_expression
    }

    pub(super) fn infer_block(
        &mut self,
        mut items: Vec<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        if items.is_empty() {
            let unit_ty = Type::unit();
            if let Position::Value(expected_ty) = position {
                let resolved = expected_ty.resolve_in(&self.env);
                if let Some((CompoundKind::Map, args)) = resolved.as_compound()
                    && args.len() == 2
                {
                    let k = args[0].resolve_in(&self.env);
                    let v = args[1].resolve_in(&self.env);
                    self.sink
                        .push(diagnostics::infer::invalid_map_initialization(&k, &v, span));
                } else {
                    self.unify(expected_ty, &unit_ty, &span);
                }
            }
            return Expression::Block {
                id: self.fresh_expression_id(),
                items,
                ty: unit_ty,
                span,
            };
        }

        let (new_items, block_ty) = self.with_scope(|this| {
            this.put_block_local_items_in_scope(&mut items);
            let new_items = this.infer_block_items(items, position);
            let last = new_items.last().expect("block must have at least one item");
            let block_ty = match last {
                Expression::Assignment { .. }
                | Expression::While { .. }
                | Expression::WhileLet { .. }
                | Expression::For { .. } => Type::unit(),
                _ => last.get_type(),
            };

            (new_items, block_ty)
        });

        let id = self.fresh_expression_id();
        let suppliers = new_items
            .last()
            .filter(|last| !is_statement_only(last))
            .map(ValueUseKey::value)
            .into_iter()
            .collect();
        self.facts.add_value_suppliers(id, suppliers);
        Expression::Block {
            id,
            items: new_items,
            ty: block_ty,
            span,
        }
    }

    fn record_binding_reference(&mut self, id: BindingId, span: Span) {
        if !self.is_assignment_target_context() {
            self.facts.mark_used(id);
            if let Some(inference) = self
                .binding_mut_facts
                .get_mut(&id)
                .and_then(|binding| binding.as_loop_element_mut())
            {
                inference.reads.push(span);
            }
        }

        if let Some(binding_fact) = self.facts.binding(id) {
            let definition_span = binding_fact.span;
            self.facts.add_usage(span, definition_span);
        }
    }

    fn identifier_target(
        &mut self,
        value: &str,
        span: Span,
        binding_id: Option<BindingId>,
    ) -> NameTarget {
        let store = self.store;
        let method_name = || {
            let (owner, method) = value.rsplit_once('.')?;
            let owner = self.lookup_qualified_name(store, owner)?;
            let name_span = store.get_method(&owner, method)?.name_span;
            Some((MethodName::new(Symbol::from_raw(owner), method), name_span))
        };

        let target = if let Some(id) = binding_id {
            NameTarget::Binding(id)
        } else if let Some(qualified) = self.lookup_qualified_name(store, value) {
            NameTarget::Definition(qualified)
        } else {
            method_name().map_or(NameTarget::Unresolved, |(method, name_span)| {
                if let Some(definition_span) = name_span {
                    self.record_name_use(store, value, span, definition_span);
                }
                NameTarget::Method(method)
            })
        };
        if matches!(target, NameTarget::Unresolved)
            && let Some(statement) = self.imports.statement_span(value)
        {
            self.facts.add_usage(span, statement);
        }
        target
    }

    pub(super) fn infer_identifier(
        &mut self,
        value: EcoString,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        let binding_id = self.scopes.lookup_binding_id(&value);
        if self.scopes.const_is_uninitialized(&value) {
            self.sink
                .push(diagnostics::infer::const_before_declaration(&value, span));
        }
        if let Some(id) = binding_id {
            self.record_binding_reference(id, span);
        }

        let target = self.identifier_target(&value, span, binding_id);

        let qualified = match &target {
            NameTarget::Definition(qualified) => Some(qualified),
            NameTarget::Binding(_) | NameTarget::Method(_) | NameTarget::Unresolved => None,
        };

        if let Some(qname) = qualified
            && let Some(definition) = store.get_definition(qname.as_str())
        {
            if let Some(definition_span) = definition.name_span {
                self.record_name_use(store, &value, span, definition_span);
            }
            if store.is_test_definition(definition)
                && store.test_index.contains_qualified(qname.as_str())
            {
                self.sink
                    .push(diagnostics::infer::test_function_not_callable(span, &value));
            }
        }
        let base_ty = qualified
            .and_then(|qname| store.get_definition(qname.as_str()))
            .and_then(|definition| self.type_named_as_base(definition));
        let ty = match base_ty.or_else(|| self.lookup_type(store, &value)) {
            Some(ty) => ty,
            None => {
                let reported = if value == "self" {
                    self.sink
                        .report(diagnostics::infer::self_in_static_method(span))
                } else {
                    self.report_name_not_found(&value, span, expected_ty)
                };

                TypeScheme::mono(Type::error(reported))
            }
        };

        if ty.body.as_import_namespace().is_some() && !self.is_dot_access_base() {
            self.sink
                .push(diagnostics::infer::package_namespace_used_as_value(
                    &value, span,
                ));
        }

        let definition = qualified.and_then(|qname| store.get_definition(qname.as_str()));
        self.check_value_reference(definition, &ty, &value, span);

        let (identifier_ty, instantiation) = self.instantiate(&ty);

        let expected = expected_ty.resolve_in(&self.env);
        if !self.is_callee_context()
            && !self.is_assignment_target_context()
            && (expected.is_variable() || expected.is_unknown())
        {
            self.record_function_value_obligations(&value, &identifier_ty, span);
        }

        self.unify(expected_ty, &identifier_ty, &span);

        if let Some(enum_id) = self.enum_of_variant(&value) {
            let resolved = identifier_ty.resolve_in(&self.env);
            let constructed = resolved.get_function_ret().unwrap_or(&resolved);
            self.record_construction_obligations(&enum_id, constructed, None, span);
        }

        let resolution = match target {
            NameTarget::Binding(id) => IdentifierResolution::Binding(id),
            NameTarget::Definition(name) => IdentifierResolution::Definition {
                name: Symbol::from_raw(name),
                instantiation,
            },
            NameTarget::Method(method) => IdentifierResolution::Method {
                method,
                instantiation,
            },
            NameTarget::Unresolved => IdentifierResolution::Unresolved,
        };

        Expression::Identifier {
            id: self.fresh_expression_id(),
            value,
            ty: identifier_ty,
            span,
            resolution,
        }
    }

    pub(crate) fn enum_of_variant(&self, value: &str) -> Option<EcoString> {
        let store = self.store;
        let (type_part, variant_name) = value.rsplit_once('.')?;
        let qualified = self.lookup_qualified_name(store, type_part)?;
        store
            .variant_of(qualified.as_str(), variant_name)
            .map(|_| qualified)
    }

    pub(super) fn infer_tuple(
        &mut self,
        elements: Vec<Expression>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let expected_elements: Vec<Type> = match expected_ty.resolve_in(&self.env).into_kind() {
            TypeKind::Tuple(elems) if elems.len() == elements.len() => elems,
            _ => elements.iter().map(|_| self.new_type_var()).collect(),
        };

        let inferred_elements: Vec<Expression> = elements
            .into_iter()
            .zip(expected_elements.iter())
            .map(|(element, expected)| {
                self.with_value_context(|s| s.infer_expression(element, expected))
            })
            .collect();

        for (element, expected) in inferred_elements.iter().zip(expected_elements.iter()) {
            self.facts
                .set_value_use_mode(ValueUseKey::value(element), ValueUseMode::AsSource);
            if expected.resolve_in(&self.env).demotion_changes() {
                self.mark_place_root_mutated(element);
            }
        }

        let element_types: Vec<Type> = inferred_elements.iter().map(|e| e.get_type()).collect();

        let tuple_ty = Type::tuple(element_types);

        self.unify(expected_ty, &tuple_ty, &span);

        Expression::Tuple {
            id: self.fresh_expression_id(),
            elements: inferred_elements,
            ty: tuple_ty,
            span,
        }
    }

    pub(crate) fn check_statement_tails(&mut self, tails: Vec<StatementTailObligation>) {
        for check in tails {
            let expected = check.expected_ty.resolve_in(&self.env);
            if expected.is_variable() {
                self.unify(&check.expected_ty, &Type::unit(), &check.span);
            } else if !expected.is_unit() && !expected.is_error() {
                let reported = self
                    .sink
                    .report(diagnostics::infer::statement_as_tail(check.span, &expected));
                self.close_with_error(&expected, reported);
            }
        }
    }

    pub(super) fn infer_block_items(
        &mut self,
        items: Vec<Expression>,
        last_position: Position<'_>,
    ) -> Vec<Expression> {
        let items_len = items.len();
        let mut new_items = Vec::with_capacity(items_len);
        let mut diverged_at: Option<(usize, DeadCodeCause)> = None;

        for (i, item) in items.into_iter().enumerate() {
            if diverged_at.is_some() {
                let inferred_item = self.infer_root_expression(item, Position::Statement);
                new_items.push(inferred_item);
                continue;
            }

            let is_last = i == items_len - 1;
            let is_statement_only = is_statement_only(&item);

            if is_last
                && is_statement_only
                && let Position::Value(last_item_expected_ty) = last_position
            {
                let item_span = item.get_span();
                let expected = self.env.resolve(last_item_expected_ty);
                if expected.is_variable() {
                    self.file_obligations
                        .obligations_mut()
                        .statement_tails
                        .push(StatementTailObligation {
                            expected_ty: last_item_expected_ty.clone(),
                            span: item_span,
                        });
                } else if !expected.is_unit() && !expected.is_error() {
                    let reported = self
                        .sink
                        .report(diagnostics::infer::statement_as_tail(item_span, &expected));
                    self.close_with_error(&expected, reported);
                }
            }

            let inferred_item = if !is_last {
                self.with_use_context(UseContext::Statement, |state| {
                    state.infer_root_expression(item, Position::Statement)
                })
            } else if is_statement_only {
                self.infer_root_expression(item, Position::Statement)
            } else {
                self.infer_root_expression(item, last_position)
            };

            if let Some(cause) = inferred_item.diverges() {
                diverged_at = Some((i, cause));
            }

            new_items.push(inferred_item);
        }

        if let Some((diverged_index, cause)) = diverged_at
            && let Some(first_dead) = new_items.get(diverged_index + 1)
        {
            self.facts.add_dead_code(first_dead.get_span(), cause);
        }

        new_items
    }
}

pub(super) fn is_placeholder_identifier(expression: &Expression) -> bool {
    matches!(expression, Expression::Identifier { value, .. } if value == "_")
}

enum NameTarget {
    Binding(BindingId),
    Definition(EcoString),
    Method(MethodName),
    Unresolved,
}
