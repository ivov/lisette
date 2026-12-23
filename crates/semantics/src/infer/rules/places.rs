use crate::infer::core::access::{
    AccessOperation, ConvertedGoSlot, GoSlotKind, ResolvedAccess, Writability,
};
use crate::infer::core::aliasing::{PlaceKey, index_key};
use crate::infer::core::context::file_obligations::MapReadObligation;
use syntax::EcoString;
use syntax::ast::{Expression, IdentifierResolution, Span, UnaryOperator};
use syntax::package_id::is_go_import;
use syntax::program::{DefinitionBody, SlotOrigin, ValueKind, go_boundary_converts_container};
use syntax::resolution::DotAccessResolution;
use syntax::types::{CompoundKind, Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::EnvResolve;

impl InferCtx<'_> {
    pub(crate) fn record_access(&mut self, expression: &Expression, operation: AccessOperation) {
        if self.accesses.contains_key(&expression.id()) {
            return;
        }
        let access = match expression {
            Expression::Identifier {
                value, resolution, ..
            } => self.binding_access(value, resolution),
            Expression::DotAccess {
                expression: owner,
                member,
                resolution,
                ..
            } if self.resolved_access(owner).is_some() => {
                self.field_access(owner, member, resolution)
            }
            Expression::DotAccess { ty, .. } if ty.is_error() => ResolvedAccess::default(),
            Expression::IndexedAccess {
                expression: owner,
                index,
                span,
                ..
            } => self.index_access(owner, index, *span, operation),
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: owner,
                ..
            } => {
                let base = self.access(owner);
                let owner_ty = owner.get_type().resolve_in(&self.env);
                ResolvedAccess {
                    place: base
                        .place
                        .clone()
                        .map(|place| PlaceKey::Dereference(Box::new(place))),
                    root: base.root.clone(),
                    write: Writability::through(owner_ty.clone()),
                    through_reference: owner_ty.is_ref() || base.through_reference,
                    ..ResolvedAccess::default()
                }
            }
            Expression::DotAccess { .. } => ResolvedAccess {
                borrow_error: Some("expression"),
                ..ResolvedAccess::default()
            },
            _ => return,
        };
        self.accesses.insert(expression.id(), access);
        self.access_order.push(expression.id());
    }

    fn binding_access(
        &self,
        value: &EcoString,
        resolution: &IdentifierResolution,
    ) -> ResolvedAccess {
        let binding = match resolution {
            IdentifierResolution::Binding(id) => Some(*id),
            _ => self.scopes.lookup_binding_id(value),
        };
        ResolvedAccess {
            place: match resolution {
                IdentifierResolution::Binding(id) => Some(PlaceKey::Binding(*id)),
                IdentifierResolution::Definition { name, .. } => {
                    self.definition_place(name.as_str())
                }
                IdentifierResolution::Unresolved => None,
            },
            root: Some((value.clone(), binding)),
            write: if self.imports.namespace(value).is_some() {
                Writability::NotAPlace
            } else if self.scopes.is_mutable_binding(value) {
                Writability::Writable {
                    binding: Some(value.to_string()),
                }
            } else {
                Writability::ImmutableBinding {
                    name: value.to_string(),
                }
            },
            restriction: self.is_const_var(self.store, value).then_some("constant"),
            assignment_error: match resolution {
                IdentifierResolution::Definition { name, .. } => {
                    self.definition_assignment_error(name.as_str())
                }
                _ => None,
            },
            ..ResolvedAccess::default()
        }
    }

    fn definition_place(&self, name: &str) -> Option<PlaceKey> {
        matches!(
            self.store
                .get_definition(name)
                .map(|definition| &definition.body),
            Some(DefinitionBody::Value {
                kind: ValueKind::Variable,
                ..
            })
        )
        .then(|| PlaceKey::Definition(name.into()))
    }

    fn field_access(
        &self,
        owner: &Expression,
        member: &EcoString,
        resolution: &DotAccessResolution,
    ) -> ResolvedAccess {
        let base = self.access(owner);
        let owner_ty = owner.get_type().resolve_in(&self.env);
        let declared = self.converted_go_field_type(owner, member, resolution);
        let restriction = match resolution {
            DotAccessResolution::PackageMember {
                definition: Some(id),
                ..
            } => self.store.get_definition(id).and_then(|definition| {
                if definition.is_const() {
                    Some("constant")
                } else if definition.is_read_only() {
                    Some("read-only Go variable")
                } else {
                    None
                }
            }),
            _ => None,
        };
        let converted_slot = match resolution {
            DotAccessResolution::PackageMember {
                definition: Some(id),
                ..
            } => is_converted_go_variable(self.store, id).then_some(GoSlotKind::Variable),
            _ => declared.map(|_| GoSlotKind::Field),
        }
        .map(|kind| ConvertedGoSlot {
            kind,
            name: member.clone(),
        });
        ResolvedAccess {
            place: match resolution {
                DotAccessResolution::PackageMember { definition, .. } => definition
                    .as_ref()
                    .and_then(|name| self.definition_place(name.as_str())),
                DotAccessResolution::EnumVariant { .. }
                | DotAccessResolution::StaticMethod { .. }
                | DotAccessResolution::InstanceMethodValue { .. } => None,
                _ => base
                    .place
                    .clone()
                    .map(|place| PlaceKey::Field(Box::new(place), member.clone())),
            },
            root: base.root.clone(),
            write: if owner_ty.is_ref() {
                Writability::through(self.innermost_ref(owner_ty.clone()))
            } else {
                base.write.clone()
            },
            borrow_error: if base.temporary
                && (!owner_ty.is_ref()
                    || matches!(owner.unwrap_parens(), Expression::StructCall { .. }))
            {
                Some("field access on non-addressable value")
            } else {
                base.borrow_error
            },
            restriction,
            assignment_error: restriction
                .or(self.member_assignment_error(resolution))
                .or_else(|| {
                    if matches!(owner.unwrap_parens(), Expression::Call { .. }) && owner_ty.is_ref()
                    {
                        None
                    } else {
                        base.assignment_error
                    }
                }),
            converted_slot,
            converted_type: declared.and_then(|ty| {
                self.owner_value_type(owner)
                    .map(|owner| self.component_type_through_owner(ty, &owner))
            }),
            through_reference: owner_ty.is_ref() || base.through_reference,
            map_field: base.map_element || base.map_field,
            ..ResolvedAccess::default()
        }
    }

    fn member_assignment_error(&self, resolution: &DotAccessResolution) -> Option<&'static str> {
        match resolution {
            DotAccessResolution::PackageMember {
                definition: Some(id),
                ..
            } => self.value_assignment_error(id),
            DotAccessResolution::InstanceMethod { .. }
            | DotAccessResolution::InstanceMethodValue { .. }
            | DotAccessResolution::StaticMethod { .. } => Some("method"),
            DotAccessResolution::EnumVariant { .. } => Some("enum variant"),
            _ => None,
        }
    }

    fn definition_assignment_error(&self, name: &str) -> Option<&'static str> {
        match &self.store.get_definition(name)?.body {
            DefinitionBody::Value { .. } => self.value_assignment_error(name),
            DefinitionBody::Struct { .. }
            | DefinitionBody::Enum { .. }
            | DefinitionBody::TypeAlias { .. }
            | DefinitionBody::Interface { .. } => Some("type"),
        }
    }

    fn value_assignment_error(&self, name: &str) -> Option<&'static str> {
        match &self.store.get_definition(name)?.body {
            DefinitionBody::Value {
                kind: ValueKind::Runtime,
                ..
            } if self.store.is_variant_constructor(name) => Some("enum variant"),
            DefinitionBody::Value {
                kind: ValueKind::Runtime,
                ..
            } => Some("function"),
            _ => None,
        }
    }

    fn index_access(
        &mut self,
        owner: &Expression,
        index: &Expression,
        span: Span,
        operation: AccessOperation,
    ) -> ResolvedAccess {
        let owner_ty = owner.get_type().resolve_in(&self.env);
        let base = self.access(owner);
        let range = matches!(index.unwrap_parens(), Expression::Range { .. })
            || index.get_type().range_type().is_some();
        let map_element = owner_ty.is_map();
        let converted_type =
            base.converted_type
                .as_ref()
                .and_then(|ty| match ty.clone().into_kind() {
                    TypeKind::Compound {
                        kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice,
                        args,
                        ..
                    } => args.first().cloned(),
                    TypeKind::Compound {
                        kind: CompoundKind::Map,
                        args,
                        ..
                    } => args.get(1).cloned(),
                    TypeKind::Array { element, .. } => Some(*element),
                    _ => None,
                });
        let access = ResolvedAccess {
            place: base.place.clone().map(|place| {
                PlaceKey::Index(
                    Box::new(place),
                    Box::new(index_key(index, |e| self.place_key(e))),
                )
            }),
            root: base.root.clone(),
            write: match owner_ty.as_compound().map(|(kind, _)| kind) {
                Some(CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map) => {
                    if base
                        .converted_type
                        .as_ref()
                        .is_some_and(|ty| ty.clone().is_writable())
                    {
                        Writability::Writable { binding: None }
                    } else {
                        Writability::through(owner_ty.clone())
                    }
                }
                _ => base.write.clone(),
            },
            borrow_error: if range {
                Some("sub-slice expression")
            } else if map_element {
                Some("map index expression")
            } else if owner_ty.as_compound().map(|(kind, _)| kind) == Some(CompoundKind::Slice) {
                None
            } else if matches!(owner.unwrap_parens(), Expression::Call { .. }) {
                Some("index access on function call")
            } else {
                base.borrow_error
            },
            assignment_error: if range {
                Some("sub-slice expression")
            } else if owner_ty.is_array() {
                base.borrow_error.or(base.assignment_error)
            } else {
                None
            },
            converted_slot: base.converted_slot.clone(),
            converted_type,
            through_reference: owner_ty.is_ref() || base.through_reference,
            map_element,
            ..ResolvedAccess::default()
        };
        if operation != AccessOperation::Store && (map_element || owner_ty.is_variable()) {
            let obligation = MapReadObligation {
                collection: owner.get_type(),
                receiver: owner.root_identifier().unwrap_or("m").into(),
                span,
                bounds: self.visible_parameter_bounds(),
            };
            self.file_obligations
                .obligations_mut()
                .map_reads
                .push(obligation);
        }
        access
    }

    fn innermost_ref(&self, ref_ty: Type) -> Type {
        let mut current = ref_ty;
        loop {
            let inner = match current.inner() {
                Some(inner) => inner.resolve_in(&self.env),
                None => return current,
            };
            if inner.is_ref() {
                current = inner;
            } else {
                return current;
            }
        }
    }

    pub(crate) fn owner_grants_write(&self, receiver_ty: &Type) -> bool {
        let resolved = receiver_ty.resolve_in(&self.env);
        match resolved.kind() {
            TypeKind::Compound {
                kind: CompoundKind::Ref,
                ..
            } => {
                let innermost = self.innermost_ref(resolved);
                if !innermost.is_writable() {
                    return false;
                }
                match innermost.inner() {
                    Some(inner) => match inner.resolve_in(&self.env).into_kind() {
                        TypeKind::Nominal { writable, .. } => writable,
                        _ => true,
                    },
                    None => true,
                }
            }
            _ => resolved.is_writable(),
        }
    }

    pub(crate) fn component_type_through_owner(&self, declared: &Type, owner_ty: &Type) -> Type {
        if self.owner_grants_write(owner_ty) {
            declared.clone()
        } else {
            declared.demoted()
        }
    }

    pub(crate) fn field_type_through_owner(
        &self,
        declaring: &str,
        declared: &Type,
        owner_ty: &Type,
    ) -> Type {
        let granted = self.component_type_through_owner(declared, owner_ty);
        if is_go_import(declaring) {
            self.demote_converted_containers(&granted)
        } else {
            granted
        }
    }

    fn demote_converted_containers(&self, ty: &Type) -> Type {
        match ty.kind() {
            TypeKind::Compound {
                kind:
                    kind @ (CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map),
                args: arguments,
                ..
            } if arguments
                .iter()
                .any(|argument| converts_at_go_boundary(self.store, argument)) =>
            {
                TypeKind::Compound {
                    kind: *kind,
                    args: arguments
                        .iter()
                        .map(|argument| self.demote_converted_containers(argument))
                        .collect(),
                    writable: false,
                }
                .into()
            }
            TypeKind::Array { length, element } => TypeKind::Array {
                length: *length,
                element: Box::new(self.demote_converted_containers(element)),
            }
            .into(),
            _ => ty.clone(),
        }
    }

    fn converted_go_field_type(
        &self,
        owner: &Expression,
        member: &str,
        resolution: &DotAccessResolution,
    ) -> Option<&Type> {
        let declaring = match resolution.declaring_type() {
            Some(declaring) => declaring.to_string(),
            None => self.owner_type(owner)?.get_qualified_id()?.to_string(),
        };
        converted_go_field(self.store, &declaring, member)
    }

    pub(crate) fn owner_type(&self, owner: &Expression) -> Option<Type> {
        Some(self.owner_value_type(owner)?.strip_refs())
    }

    fn owner_value_type(&self, owner: &Expression) -> Option<Type> {
        let from_tree = owner.get_type().resolve_in(&self.env);
        if !from_tree.is_uninferred() && !from_tree.is_error() {
            return Some(from_tree);
        }
        let name = owner.unwrap_parens().get_var_name()?;
        Some(self.scopes.lookup_value(&name)?.body.resolve_in(&self.env))
    }
}

fn converts_at_go_boundary(store: &Store, declared: &Type) -> bool {
    go_boundary_converts_container(declared, SlotOrigin::GoField, |id| store.get_definition(id))
}

pub(crate) fn converted_go_field<'a>(
    store: &'a Store,
    owner: &str,
    field: &str,
) -> Option<&'a Type> {
    if !is_go_import(owner) {
        return None;
    }
    store
        .fields_of(owner)?
        .iter()
        .find(|candidate| candidate.name == field)
        .map(|candidate| &candidate.ty)
        .filter(|declared| converts_at_go_boundary(store, declared))
}

fn is_converted_go_variable(store: &Store, qualified_name: &str) -> bool {
    if !is_go_import(qualified_name) {
        return false;
    }
    store
        .get_definition(qualified_name)
        .is_some_and(|definition| {
            matches!(
                definition.body,
                DefinitionBody::Value {
                    kind: ValueKind::Variable,
                    ..
                }
            ) && converts_at_go_boundary(store, &definition.ty.body)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::TaskState;
    use syntax::ast::ExpressionId;

    #[test]
    fn nested_speculation_preserves_only_committed_accesses() {
        let expressions: Vec<_> = (0..4)
            .map(|index| Expression::Identifier {
                id: ExpressionId::parsed(0, index),
                value: format!("value_{index}").into(),
                ty: Type::int(),
                span: Span::new(0, index, 1),
                name_span: Span::new(0, index, 1),
                resolution: IdentifierResolution::Unresolved,
            })
            .collect();
        for committed in [true, false] {
            let store = Store::new();
            let mut state = TaskState::for_package("main");
            let mut ctx = InferCtx::new(&mut state, &store);
            ctx.record_access(&expressions[0], AccessOperation::Read);

            let result = ctx.attempt(|ctx| {
                ctx.record_access(&expressions[0], AccessOperation::Read);
                ctx.record_access(&expressions[1], AccessOperation::Read);
                assert_eq!(
                    ctx.attempt(|ctx| {
                        ctx.record_access(&expressions[2], AccessOperation::Read);
                        Some(())
                    }),
                    Some(())
                );
                ctx.with_rollback(|ctx| {
                    ctx.record_access(&expressions[3], AccessOperation::Read);
                    assert_eq!(ctx.accesses.len(), 4);
                });
                assert_eq!(ctx.accesses.len(), 3);
                assert!(!ctx.accesses.contains_key(&expressions[3].id()));
                committed.then_some(())
            });

            assert_eq!(result, committed.then_some(()));
            assert!(ctx.accesses.contains_key(&expressions[0].id()));
            for expression in &expressions[1..3] {
                assert_eq!(ctx.accesses.contains_key(&expression.id()), committed);
            }
            assert!(!ctx.accesses.contains_key(&expressions[3].id()));
        }
    }
}
