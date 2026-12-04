use syntax::ast::{Expression, UnaryOperator};
use syntax::program::{
    DefinitionBody, DotAccessResolution, SlotOrigin, ValueKind, go_boundary_converts_container,
    is_go_import,
};
use syntax::types::{CompoundKind, Type};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::EnvResolve;

pub(crate) enum GoSlotKind {
    Field,
    Variable,
}

impl GoSlotKind {
    pub(crate) fn noun(&self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Variable => "variable",
        }
    }
}

pub(crate) struct ConvertedGoSlot<'a> {
    pub(crate) kind: GoSlotKind,
    pub(crate) name: &'a str,
}

pub(crate) enum Writability {
    Writable { binding: Option<String> },
    ThroughReadOnly { governing: Type },
    ImmutableBinding { name: String },
    NotAPlace,
}

impl Writability {
    fn through(governing: Type) -> Self {
        if governing.is_writable() || governing.is_error() {
            Self::Writable { binding: None }
        } else {
            Self::ThroughReadOnly { governing }
        }
    }

    pub(crate) fn permits_write(&self) -> bool {
        matches!(self, Self::Writable { .. })
    }
}

impl InferCtx<'_> {
    pub(crate) fn writable(&self, place: &Expression) -> Writability {
        match place.unwrap_parens() {
            Expression::Identifier { value, .. } => {
                if self.imports.namespace(value).is_some() {
                    Writability::NotAPlace
                } else if self.scopes.is_mutable_binding(value) {
                    Writability::Writable {
                        binding: Some(value.to_string()),
                    }
                } else {
                    Writability::ImmutableBinding {
                        name: value.to_string(),
                    }
                }
            }
            Expression::IndexedAccess {
                expression: base, ..
            } => match self.indexed_container_type(base) {
                Some(_)
                    if self.converted_go_place_type(base).is_some_and(|declared| {
                        self.store.unaliased(&declared).into_type().is_writable()
                    }) =>
                {
                    Writability::Writable { binding: None }
                }
                Some(governing) => Writability::through(governing),
                None => self.writable(base),
            },
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: base,
                ..
            } => Writability::through(self.unaliased_resolved(&base.get_type())),
            Expression::DotAccess {
                expression: base, ..
            } => {
                let base_ty = self.unaliased_resolved(&base.get_type());
                if base_ty.is_ref() {
                    Writability::through(self.innermost_ref(base_ty))
                } else {
                    self.writable(base)
                }
            }
            _ => Writability::NotAPlace,
        }
    }

    fn indexed_container_type(&self, base: &Expression) -> Option<Type> {
        let base_ty = self.unaliased_resolved(&base.get_type());
        match &base_ty {
            Type::Compound {
                kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map,
                ..
            } => Some(base_ty),
            _ => None,
        }
    }

    fn innermost_ref(&self, ref_ty: Type) -> Type {
        let mut current = ref_ty;
        loop {
            let inner = match current.inner() {
                Some(inner) => self.unaliased_resolved(&inner),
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
        let resolved = self.unaliased_resolved(receiver_ty);
        match &resolved {
            Type::Compound {
                kind: CompoundKind::Ref,
                ..
            } => {
                let innermost = self.innermost_ref(resolved);
                if !innermost.is_writable() {
                    return false;
                }
                match innermost.inner() {
                    Some(inner) => match self.unaliased_resolved(&inner) {
                        Type::Nominal { writable, .. } => writable,
                        _ => true,
                    },
                    None => true,
                }
            }
            other => other.is_writable(),
        }
    }

    pub(crate) fn component_type_through_owner(&self, declared: &Type, owner_ty: &Type) -> Type {
        if self.owner_grants_write(owner_ty) {
            declared.clone()
        } else {
            self.store.demoted(declared)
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
        match ty {
            Type::Compound {
                kind:
                    kind @ (CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map),
                args: arguments,
                ..
            } if arguments
                .iter()
                .any(|argument| converts_at_go_boundary(self.store, argument)) =>
            {
                Type::Compound {
                    kind: *kind,
                    args: arguments
                        .iter()
                        .map(|argument| self.demote_converted_containers(argument))
                        .collect(),
                    writable: false,
                }
            }
            Type::Array { length, element } => Type::Array {
                length: *length,
                element: Box::new(self.demote_converted_containers(element)),
            },
            _ => ty.clone(),
        }
    }

    pub(crate) fn converted_go_place_type(&self, place: &Expression) -> Option<Type> {
        match place.unwrap_parens() {
            Expression::DotAccess {
                expression: owner,
                member,
                resolution,
                ..
            } => {
                let declared = self.converted_go_field_type(owner, member, resolution)?;
                Some(self.component_type_through_owner(declared, &self.owner_value_type(owner)?))
            }
            Expression::IndexedAccess { expression, .. } => {
                match self
                    .store
                    .unaliased(&self.converted_go_place_type(expression)?)
                    .into_type()
                {
                    Type::Compound {
                        kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice,
                        args,
                        ..
                    } => args.first().cloned(),
                    Type::Compound {
                        kind: CompoundKind::Map,
                        args,
                        ..
                    } => args.get(1).cloned(),
                    Type::Array { element, .. } => Some(*element),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn converted_go_slot<'a>(
        &self,
        place: &'a Expression,
    ) -> Option<ConvertedGoSlot<'a>> {
        match place.unwrap_parens() {
            Expression::DotAccess {
                expression: owner,
                member,
                resolution,
                ..
            } => {
                let kind = match resolution {
                    DotAccessResolution::PackageMember {
                        definition: Some(definition),
                        ..
                    } => is_converted_go_variable(self.store, definition)
                        .then_some(GoSlotKind::Variable)?,
                    _ => self
                        .converted_go_field_type(owner, member, resolution)
                        .map(|_| GoSlotKind::Field)?,
                };

                Some(ConvertedGoSlot { kind, name: member })
            }
            Expression::IndexedAccess { expression, .. } => self.converted_go_slot(expression),
            _ => None,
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
        Some(
            self.store
                .unaliased(&self.owner_value_type(owner)?.strip_refs())
                .into_type(),
        )
    }

    fn owner_value_type(&self, owner: &Expression) -> Option<Type> {
        let from_tree = owner.get_type().resolve_in(&self.env);
        if !from_tree.is_uninferred() && !from_tree.is_error() {
            return Some(from_tree);
        }
        let name = owner.unwrap_parens().get_var_name()?;
        Some(self.scopes.lookup_value(&name)?.resolve_in(&self.env))
    }
}

fn converts_at_go_boundary(store: &Store, declared: &Type) -> bool {
    go_boundary_converts_container(declared, SlotOrigin::GoField, |id| store.get_definition(id))
}

fn converted_go_field<'a>(store: &'a Store, owner: &str, field: &str) -> Option<&'a Type> {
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
            ) && converts_at_go_boundary(store, &definition.ty)
        })
}
