use crate::infer::core::aliasing;
use diagnostics::infer;
use diagnostics::infer::{
    Callee, GoCallee, ReadOnlyComponent, ReadOnlyComponentKind, WriteContext,
};
use syntax::ast::{
    BindingId, Expression, Literal, Span, StructFieldDefinition, UnaryOperator, tuple_field_name,
};
use syntax::package_id::is_go_import;
use syntax::resolution::{DotAccessResolution, resolved_definition_name};
use syntax::types::{CompoundKind, Type, TypeKind};

use crate::infer::core::access::Writability;
use crate::infer::core::context::InferCtx;
use crate::infer::core::context::bindings::ValueSource;
use crate::task::EnvResolve;

pub(super) enum ConstructionGrant {
    Ungated,
    Writable,
    ReadOnly(Vec<ReadOnlyComponent>),
}

#[derive(Clone, Copy)]
pub(super) enum MissingFieldSource<'e> {
    Zero,
    Spread(&'e Expression),
    Absent,
}

impl InferCtx<'_> {
    pub(super) fn mark_owner_mutated_for_writable_component(
        &mut self,
        owner: &Expression,
        owner_ty: &Type,
        declared: &Type,
    ) {
        if self.owner_grants_write(owner_ty) && declared.demotion_changes() {
            self.mark_place_root_mutated(owner);
        }
    }

    pub(super) fn mark_scrutinee_mutated_for_writable_components(
        &mut self,
        subject: &Expression,
        subject_ty: &Type,
    ) {
        let peeled = subject_ty.strip_refs();
        if let TypeKind::Nominal { id, .. } = peeled.kind()
            && self.store.nominal_declares_writable_components(id)
            && self.owner_grants_write(subject_ty)
        {
            self.mark_place_root_mutated(subject);
        }
    }

    pub(super) fn mark_place_root_mutated(&mut self, place: &Expression) {
        if let Some((binding_id, _)) = self.binding_for_place(place) {
            self.facts.mark_alias_mutated(binding_id);
        }
    }

    pub(super) fn component_expected_type(
        &mut self,
        declared: &Type,
        initializer: &Expression,
    ) -> Type {
        if !declared.demotion_changes() {
            return declared.clone();
        }
        if self.demoting_would_pin_qualifier(initializer)
            || self.initializer_fits_declared(declared, initializer)
        {
            declared.clone()
        } else {
            declared.demoted()
        }
    }

    pub(super) fn components_grant_write<'c>(
        &self,
        components: impl Iterator<Item = (String, Type, Option<&'c Expression>)>,
        missing: MissingFieldSource<'_>,
    ) -> ConstructionGrant {
        let missing_grants = match missing {
            MissingFieldSource::Zero => true,
            MissingFieldSource::Spread(base) => self.owner_grants_write(&base.get_type()),
            MissingFieldSource::Absent => false,
        };
        let mut gated = false;
        let mut withheld = vec![];
        let mut unsupplied = vec![];
        for (name, declared, value) in components {
            if !declared.demotion_changes() {
                continue;
            }
            gated = true;
            match value {
                Some(value) => {
                    let actual = value.get_type();
                    if !self.value_provides_declared_permissions(&declared, &actual) {
                        let (declared, actual) =
                            Type::stringify_pair(&declared, &actual.resolve_in(&self.env));
                        withheld.push(ReadOnlyComponent {
                            kind: ReadOnlyComponentKind::Field(name),
                            declared,
                            actual,
                            span: value.get_span(),
                            context: self.initializer_write_context(value),
                        });
                    }
                }
                None if !missing_grants => unsupplied.push(name),
                None => {}
            }
        }
        if !gated {
            return ConstructionGrant::Ungated;
        }
        if withheld.is_empty() && unsupplied.is_empty() {
            return ConstructionGrant::Writable;
        }
        if let MissingFieldSource::Spread(base) = missing
            && !unsupplied.is_empty()
        {
            let actual = base.get_type().resolve_in(&self.env);
            let (declared, actual) = Type::stringify_pair(&actual.clone().make_writable(), &actual);
            withheld.push(ReadOnlyComponent {
                kind: ReadOnlyComponentKind::Spread(unsupplied),
                declared,
                actual,
                span: base.get_span(),
                context: self.value_write_context(base),
            });
        }
        ConstructionGrant::ReadOnly(withheld)
    }

    pub(super) fn apply_construction_grant(
        &mut self,
        span: Span,
        grant: ConstructionGrant,
    ) -> bool {
        match grant {
            ConstructionGrant::Ungated => {
                self.read_only_constructions.remove(&span);
                false
            }
            ConstructionGrant::Writable => {
                self.read_only_constructions.remove(&span);
                true
            }
            ConstructionGrant::ReadOnly(components) => {
                if components.is_empty() {
                    self.read_only_constructions.remove(&span);
                } else {
                    self.read_only_constructions.insert(span, components);
                }
                false
            }
        }
    }

    pub(super) fn initializer_write_context(
        &self,
        initializer: &Expression,
    ) -> Option<WriteContext> {
        let initializer = initializer.unwrap_parens();
        if let Expression::Identifier { value: name, .. } = initializer
            && let Some((binding_id, _)) = self.binding_for_place(initializer)
        {
            if self
                .facts
                .binding(binding_id)
                .is_some_and(|binding| binding.kind.is_param())
            {
                return Some(WriteContext::Parameter(name.to_string()));
            }
            if self
                .binding_mut_facts
                .get(&binding_id)
                .and_then(|binding| binding.as_let())
                .is_some_and(|inference| inference.mutability.was_demoted())
            {
                return Some(WriteContext::ImmutableBinding(name.to_string()));
            }
        }
        self.value_write_context(initializer)
    }

    fn initializer_fits_declared(&mut self, declared: &Type, initializer: &Expression) -> bool {
        if !matches!(
            initializer.unwrap_parens(),
            Expression::Literal {
                literal: Literal::Slice(_),
                ..
            }
        ) {
            return false;
        }
        let declared = declared.clone();
        let initializer = initializer.clone();
        self.with_rollback(|this| {
            let before = this.sink.checkpoint();
            let _ = this.with_value_context(|state| state.infer_expression(initializer, &declared));
            !this.sink.has_changed_since(before)
        })
    }

    fn demoting_would_pin_qualifier(&mut self, expression: &Expression) -> bool {
        let callee = match expression.unwrap_parens() {
            Expression::Lambda { .. } => return true,
            Expression::Call {
                expression: callee, ..
            } => callee.as_ref(),
            identifier @ Expression::Identifier { .. } => identifier,
            _ => return false,
        };

        let callee = callee.clone();
        self.with_rollback(|this| {
            let callee_ty = this.new_type_var();
            let _ = this.with_value_context(|s| s.infer_expression(callee, &callee_ty));
            let resolved = callee_ty.resolve_in(&this.env);
            let result_ty = match resolved.kind() {
                TypeKind::Function(function) => function.return_type.as_ref().clone(),
                value => value.clone().into(),
            };
            this.contains_type_variable_or_parameter(&result_ty)
        })
    }

    fn contains_type_variable_or_parameter(&self, ty: &Type) -> bool {
        let resolved = ty.resolve_in(&self.env);
        match resolved.kind() {
            TypeKind::Var { .. } | TypeKind::Parameter(_) => true,
            _ => resolved
                .children()
                .into_iter()
                .any(|child| self.contains_type_variable_or_parameter(child)),
        }
    }

    pub(super) fn value_provides_declared_permissions(
        &self,
        declared: &Type,
        value: &Type,
    ) -> bool {
        let declared = declared.resolve_in(&self.env);
        if !declared.demotion_changes() {
            return true;
        }
        let value = value.resolve_in(&self.env);
        if value.is_error() || value.is_never() {
            return true;
        }
        let pairwise = |declared: &[Type], value: &[Type]| {
            declared.len() == value.len()
                && declared
                    .iter()
                    .zip(value)
                    .all(|(d, v)| self.value_provides_declared_permissions(d, v))
        };

        match (declared.kind(), value.kind()) {
            (
                TypeKind::Compound {
                    writable,
                    args: declared_args,
                    ..
                },
                TypeKind::Compound {
                    args: value_args, ..
                },
            ) => (!writable || value.is_writable()) && pairwise(declared_args, value_args),
            (
                TypeKind::Nominal {
                    writable,
                    params: declared_params,
                    ..
                },
                TypeKind::Nominal {
                    params: value_params,
                    ..
                },
            ) => (!writable || value.is_writable()) && pairwise(declared_params, value_params),
            (TypeKind::Tuple(declared_elements), TypeKind::Tuple(value_elements)) => {
                pairwise(declared_elements, value_elements)
            }
            (
                TypeKind::Array {
                    element: declared_element,
                    ..
                },
                TypeKind::Array {
                    element: value_element,
                    ..
                },
            ) => self.value_provides_declared_permissions(declared_element, value_element),
            (TypeKind::Function(declared_fn), TypeKind::Function(value_fn)) => self
                .value_provides_declared_permissions(
                    &declared_fn.return_type,
                    &value_fn.return_type,
                ),
            _ => false,
        }
    }

    pub(super) fn binding_for_place<'a>(
        &'a self,
        place: &'a Expression,
    ) -> Option<(BindingId, &'a str)> {
        let place = place.unwrap_parens();
        if let Some(access) = self.accesses.get(&place.id()) {
            let (name, binding) = access.root.as_ref()?;
            return Some(((*binding)?, name.as_str()));
        }
        let Expression::Identifier { value, .. } = place.unwrap_parens() else {
            return None;
        };
        Some((self.scopes.lookup_binding_id(value)?, value.as_str()))
    }

    fn write_context(&self, target: &Expression) -> Option<WriteContext> {
        if let Some(element) = self.element_write_declaration(target) {
            return Some(WriteContext::Element(element));
        }
        let hop = Self::write_base(target)?;
        self.value_write_context(hop)
            .or_else(|| self.binding_write_context(target))
            .or_else(|| self.parameter_write_context(target))
    }

    fn parameter_write_context(&self, target: &Expression) -> Option<WriteContext> {
        let (binding_id, root) = self.binding_for_place(target)?;
        let kind = self.facts.binding(binding_id)?.kind;
        kind.is_param()
            .then_some(WriteContext::Parameter(root.to_string()))
    }

    pub(super) fn value_write_context(&self, value: &Expression) -> Option<WriteContext> {
        if let Some(copy) = self.go_field_copy(value) {
            return Some(copy);
        }
        match value.unwrap_parens() {
            Expression::DotAccess {
                expression: owner,
                member,
                ..
            } => {
                let field = self.struct_field(owner, member)?;
                let name = if member.parse::<usize>().is_ok() {
                    format!(".{member}")
                } else {
                    member.to_string()
                };
                let field_ty = field.ty.clone();
                if field_ty.is_writable() {
                    Some(WriteContext::ReadOnlyOwner {
                        owner: aliasing::render_place(owner.unwrap_parens()),
                        field: name,
                        origin: self.owner_source_callee(owner),
                    })
                } else if matches!(field_ty.kind(), TypeKind::Compound { kind, .. } if kind.accepts_write_qualifier())
                {
                    Some(WriteContext::Field(name))
                } else {
                    None
                }
            }
            identifier @ Expression::Identifier { .. } => self.binding_write_context(identifier),
            call @ Expression::Call { .. } => Some(WriteContext::CallResult {
                callee: self.callee(call)?,
                binding_source_span: None,
            }),
            Expression::Reference { expression, .. } => {
                let name = expression.unwrap_parens().get_var_name()?;
                let (binding_id, _) = self.binding_for_place(expression)?;
                let inference = self.binding_mut_facts.get(&binding_id)?.as_loop_element()?;
                Some(WriteContext::LoopCopy {
                    binding: name,
                    collection: inference.collection.clone(),
                })
            }
            _ => None,
        }
    }

    fn binding_write_context(&self, place: &Expression) -> Option<WriteContext> {
        let (binding_id, _) = self.binding_for_place(place)?;
        let name = &self.facts.binding(binding_id)?.name;
        if let Some(inference) = self
            .binding_mut_facts
            .get(&binding_id)
            .and_then(|binding| binding.as_loop_element())
        {
            return Some(WriteContext::LoopElement {
                binding: name.clone(),
                collection: inference.collection.clone(),
            });
        }
        let kind = self.facts.binding(binding_id).map(|binding| binding.kind)?;
        let declared = self.scopes.binding_type(binding_id)?;
        if kind.is_param() && !declared.clone().is_writable() {
            return Some(WriteContext::Parameter(name.clone()));
        }
        let inference = self.binding_mut_facts.get(&binding_id)?.as_let()?;
        match inference.source.as_ref()? {
            ValueSource::Place { name: source, ty } => {
                let source_writable = ty.resolve_in(&self.env).is_writable();
                if inference.annotated && source_writable {
                    return Some(WriteContext::ReadOnlyAnnotation(name.clone()));
                }
                Some(WriteContext::AliasOf {
                    binding: name.clone(),
                    source: source.clone(),
                })
            }
            ValueSource::Call { .. } if inference.annotated => {
                Some(WriteContext::ReadOnlyAnnotation(name.clone()))
            }
            ValueSource::Call { callee, span } => Some(WriteContext::CallResult {
                callee: callee.clone()?,
                binding_source_span: Some(*span),
            }),
            ValueSource::GoFieldCopy(copy) => Some(copy.clone()),
        }
    }

    fn struct_field(&self, owner: &Expression, member: &str) -> Option<&StructFieldDefinition> {
        let owner_ty = self.owner_type(owner)?;
        let tuple_name = member.parse::<usize>().ok().map(tuple_field_name);
        self.store
            .fields_of(owner_ty.get_qualified_id()?)?
            .iter()
            .find(|field| field.name == member || tuple_name.as_ref() == Some(&field.name))
    }

    fn go_field_copy(&self, value: &Expression) -> Option<WriteContext> {
        let place = match value.unwrap_parens() {
            Expression::Reference { expression, .. } => expression.unwrap_parens(),
            other => other,
        };
        let declared = &self.accesses.get(&place.id())?.converted_type.clone()?;
        declared.is_writable().then(|| WriteContext::GoFieldCopy {
            place: aliasing::render_place(place),
            index: match declared.as_compound() {
                Some((CompoundKind::Map, _)) => "k",
                _ => "i",
            },
        })
    }

    fn write_base(target: &Expression) -> Option<&Expression> {
        match target.unwrap_parens() {
            Expression::IndexedAccess { expression, .. }
            | Expression::Unary {
                operator: UnaryOperator::Deref,
                expression,
                ..
            }
            | Expression::DotAccess { expression, .. } => Some(expression.unwrap_parens()),
            _ => None,
        }
    }

    fn read_only_write_key(&self, target: &Expression) -> Option<(BindingId, aliasing::PlaceKey)> {
        let owner = Self::write_base(target)?;
        let (binding_id, _) = self.binding_for_place(owner)?;
        Some((binding_id, self.place_key(owner)?))
    }

    fn element_write_declaration(&self, target: &Expression) -> Option<infer::ElementDeclaration> {
        let Expression::IndexedAccess {
            expression: element_base,
            ..
        } = target.unwrap_parens()
        else {
            return None;
        };
        let Expression::IndexedAccess {
            expression: container,
            ..
        } = element_base.unwrap_parens()
        else {
            return None;
        };
        let container_ty = container.get_type().resolve_in(&self.env);
        if !container_ty.is_writable() {
            return None;
        }
        let Expression::DotAccess {
            expression: owner,
            member,
            ..
        } = container.unwrap_parens()
        else {
            return None;
        };
        let owner_ty = owner.get_type().resolve_in(&self.env).strip_refs();
        let tuple_name = member.parse::<usize>().ok().map(tuple_field_name);
        let field = self
            .store
            .fields_of(owner_ty.get_qualified_id()?)?
            .iter()
            .find(|field| &field.name == member || tuple_name.as_ref() == Some(&field.name))?;
        let (element_index, index) = match container_ty.as_compound()? {
            (CompoundKind::Map, _) => (1, "k"),
            _ => (0, "i"),
        };
        let TypeKind::Compound { kind, args, .. } = field.ty.kind() else {
            return None;
        };
        let mut deepened = args.to_vec();
        *deepened.get_mut(element_index)? = deepened.get(element_index)?.clone().make_writable();
        let replacement = Type::qualified_compound(*kind, deepened, true);
        let annotation_span = field.annotation.get_span();
        let declared_end = annotation_span.byte_offset + annotation_span.byte_length;
        let declaration_span = (annotation_span.file_id == target.get_span().file_id).then(|| {
            Span::new(
                field.name_span.file_id,
                field.name_span.byte_offset,
                declared_end.saturating_sub(field.name_span.byte_offset),
            )
        });

        let name = if tuple_name.is_some() {
            format!(".{member}")
        } else {
            field.name.to_string()
        };
        Some(infer::ElementDeclaration {
            place: element_place(&name, container, element_base.unwrap_parens()),
            name,
            replacement_type: replacement.to_string(),
            index,
            declaration_span,
        })
    }

    fn write_base_place(target: &Expression) -> String {
        Self::write_base(target)
            .map(aliasing::render_place)
            .unwrap_or_default()
    }

    fn mark_read_only_write_reported(&mut self, target: &Expression) -> bool {
        match self.read_only_write_key(target) {
            Some(key) => self.reported_read_only_writes.insert(key),
            None => true,
        }
    }

    pub(super) fn check_place_writable(
        &mut self,
        place: &Expression,
        span: Span,
        rhs_is_ref: bool,
    ) -> bool {
        match self.access(place).write.clone() {
            Writability::Writable {
                binding: Some(name),
            } => {
                self.insert_loop_copy_write(&name, span);
                false
            }
            _ => self.report_unwritable_place(place, span, rhs_is_ref, None),
        }
    }

    pub(crate) fn report_unwritable_place(
        &mut self,
        place: &Expression,
        span: Span,
        rhs_is_ref: bool,
        writer: Option<&str>,
    ) -> bool {
        match self.access(place).write.clone() {
            Writability::Writable { .. } | Writability::NotAPlace => false,
            Writability::ThroughReadOnly { governing } => {
                self.report_write_through_read_only(place, &governing, span, writer);
                true
            }
            Writability::ImmutableBinding { name } => {
                self.report_disallowed_mutation(&name, span, rhs_is_ref, writer);
                true
            }
        }
    }

    fn report_write_through_read_only(
        &mut self,
        target: &Expression,
        governing: &Type,
        span: Span,
        writer: Option<&str>,
    ) {
        let store = self.store;
        let root = self.place_root_name(target);
        let root_binding = self.binding_for_place(target).map(|(binding, _)| binding);
        let receiver_needs_mut = root.as_deref() == Some("self")
            && !self
                .lookup_type(store, "self")
                .map(|ty| ty.body.resolve_in(&self.env))
                .is_some_and(|ty| ty.is_ref() && ty.is_writable());
        if receiver_needs_mut {
            self.report_disallowed_mutation("self", span, false, None);
        } else if root_binding
            .and_then(|id| self.binding_mut_facts.get(&id))
            .and_then(|binding| binding.as_let())
            .is_some_and(|inference| inference.mutability.was_demoted())
        {
            self.report_disallowed_mutation(&root.expect("rooted"), span, false, writer);
        } else if let Some(id) = root_binding.filter(|id| {
            self.binding_mut_facts
                .get(id)
                .and_then(|binding| binding.as_loop_element())
                .is_some_and(|inference| inference.was_demoted)
        }) {
            if self.reported_immutable.insert(id) {
                self.sink
                    .push(infer::loop_binding_read_only(&root.expect("rooted"), span));
            }
        } else if self.mark_read_only_write_reported(target) {
            let context = self.write_context(target);
            let (root_type, required_type) = self.root_write_types(target, governing);
            self.sink.push(infer::write_through_read_only(
                &aliasing::render_place(target),
                &Self::write_base_place(target),
                infer::WriteTypes {
                    governing: &governing.to_string(),
                    root: &root_type,
                    required: &required_type,
                },
                span,
                context,
                writer,
            ));
        }
    }

    fn root_write_types(&self, target: &Expression, governing: &Type) -> (String, String) {
        let root_type = self
            .binding_for_place(target)
            .and_then(|(binding, _)| self.scopes.binding_type(binding))
            .map(|ty| ty.resolve_in(&self.env))
            .unwrap_or_else(|| governing.clone());
        let mut layers = 0;
        let mut current = target.unwrap_parens();
        while let Expression::IndexedAccess { expression, .. } = current {
            layers += 1;
            current = expression.unwrap_parens();
        }
        let layers = if matches!(current, Expression::Identifier { .. }) {
            layers
        } else {
            1
        };
        let required = writable_layers(root_type.clone(), layers);
        (root_type.to_string(), required.to_string())
    }

    fn owner_source_callee(&self, owner: &Expression) -> Option<Callee> {
        let (binding_id, _) = self.binding_for_place(owner)?;
        match self
            .binding_mut_facts
            .get(&binding_id)?
            .as_let()?
            .source
            .as_ref()?
        {
            ValueSource::Call { callee, .. } => callee.clone(),
            ValueSource::Place { .. } | ValueSource::GoFieldCopy(_) => None,
        }
    }

    fn callee(&self, call: &Expression) -> Option<Callee> {
        let Expression::Call { expression, .. } = call else {
            return None;
        };
        let callee = expression.unwrap_parens();
        let path = aliasing::render_place(callee);
        let is_path = !path.is_empty()
            && path.split('.').all(|segment| {
                !segment.is_empty() && segment.chars().all(|c| c.is_alphanumeric() || c == '_')
            });
        is_path.then(|| Callee {
            path,
            go: self.go_callee(call, callee),
        })
    }

    fn go_callee(&self, call: &Expression, callee: &Expression) -> Option<GoCallee> {
        let result = call.get_type().resolve_in(&self.env);
        let Expression::DotAccess {
            expression: receiver,
            resolution: DotAccessResolution::InstanceMethod { .. },
            ..
        } = callee
        else {
            return is_go_import(resolved_definition_name(callee)?).then_some(GoCallee {
                result,
                receiver_type: None,
            });
        };
        let receiver_ty = receiver.get_type().resolve_in(&self.env).strip_refs();
        is_go_import(receiver_ty.get_qualified_id()?).then(|| GoCallee {
            result,
            receiver_type: Some(
                Type::qualified_compound(CompoundKind::Ref, vec![receiver_ty], true).to_string(),
            ),
        })
    }

    pub(super) fn value_source(&self, value: &Expression, name: &str) -> Option<ValueSource> {
        if let Some(copy) = self.go_field_copy(value) {
            return Some(ValueSource::GoFieldCopy(copy));
        }
        match value.unwrap_parens() {
            call @ Expression::Call { .. } => Some(ValueSource::Call {
                callee: self.callee(call),
                span: call.get_span(),
            }),
            place => self
                .place_root_name(place)
                .filter(|root| root != name)
                .map(|name| ValueSource::Place {
                    ty: self
                        .binding_for_place(place)
                        .and_then(|(binding, _)| self.scopes.binding_type(binding))
                        .cloned()
                        .unwrap_or_else(|| place.get_type()),
                    name,
                }),
        }
    }
}

fn writable_layers(ty: Type, layers: usize) -> Type {
    match ty.kind() {
        TypeKind::Compound { kind, args, .. } if layers > 1 && kind.accepts_write_qualifier() => {
            let index = if *kind == CompoundKind::Map { 1 } else { 0 };
            let mut args = args.to_vec();
            if let Some(element) = args.get_mut(index) {
                *element = writable_layers(element.clone(), layers - 1);
            }
            Type::qualified_compound(*kind, args, true)
        }
        _ => ty.make_writable(),
    }
}

fn element_place(name: &str, container: &Expression, element_base: &Expression) -> String {
    let container_place = aliasing::render_place(container.unwrap_parens());
    let element = aliasing::render_place(element_base);
    match element.strip_prefix(&container_place) {
        Some(index) => format!("{name}{index}"),
        None => element,
    }
}
