use syntax::ast::{Expression, UnaryOperator};
use syntax::program::{SlotOrigin, go_boundary_converts_container, is_go_import};
use syntax::types::{CompoundKind, Type};

use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;

pub(crate) enum Writability {
    Writable { binding: Option<String> },
    ThroughReadOnly { governing: Type },
    ImmutableBinding { name: String },
    NotAPlace,
}

impl Writability {
    fn through(governing: Type) -> Self {
        if governing.is_writable() {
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
    /// Whether a write to this place is permitted. Slice and map indexing and
    /// dereferencing go through a reference, field and array access stay in the value.
    pub(crate) fn writable(&self, place: &Expression) -> Writability {
        match place.unwrap_parens() {
            Expression::Identifier { value, .. } => {
                if self.imports.namespace(value).is_some() {
                    Writability::NotAPlace
                } else if self.scopes.lookup_mutable(value) {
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
            } => {
                match self.governing_index_type(base) {
                    Some(_)
                        if self.go_place_declaration(base).is_some_and(|declared| {
                            self.store.unaliased(&declared).into_type().is_writable()
                        }) =>
                    {
                        Writability::Writable { binding: None }
                    }
                    Some(governing) => Writability::through(governing),
                    // An `Array` index writes the array's own memory.
                    None => self.writable(base),
                }
            }
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: base,
                ..
            } => Writability::through(self.peel_resolved(&base.get_type())),
            Expression::DotAccess {
                expression: base, ..
            } => {
                // Field access auto-derefs, so the innermost `Ref` governs.
                let base_ty = self.peel_resolved(&base.get_type());
                if base_ty.is_ref() {
                    Writability::through(self.innermost_ref(base_ty))
                } else {
                    self.writable(base)
                }
            }
            _ => Writability::NotAPlace,
        }
    }

    /// The base's type when indexing it writes into shared storage.
    pub(crate) fn governing_index_type(&self, base: &Expression) -> Option<Type> {
        let base_ty = self.peel_resolved(&base.get_type());
        match &base_ty {
            Type::Compound {
                kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map,
                ..
            } => Some(base_ty),
            _ => None,
        }
    }

    /// The `Ref` layer closest to the pointee, which governs writes.
    pub(crate) fn innermost_ref(&self, ref_ty: Type) -> Type {
        let mut current = ref_ty;
        loop {
            let inner = match current.inner() {
                Some(inner) => self.peel_resolved(&inner),
                None => return current,
            };
            if inner.is_ref() {
                current = inner;
            } else {
                return current;
            }
        }
    }

    /// Whether fields read from a value of this type keep their `mut`.
    /// A read-only value hands out everything read-only.
    pub(crate) fn owner_grants_write(&self, receiver_ty: &Type) -> bool {
        let resolved = self.peel_resolved(receiver_ty);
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
                    Some(inner) => match self.peel_resolved(&inner) {
                        Type::Nominal { writable, .. } => writable,
                        _ => true,
                    },
                    None => true,
                }
            }
            other => other.is_writable(),
        }
    }

    /// The field's declared type, demoted when the owner is read-only.
    /// Demoting before substitution spares instantiated type parameters.
    pub(crate) fn granted_component_type(&self, declared: &Type, owner_ty: &Type) -> Type {
        if self.owner_grants_write(owner_ty) {
            declared.clone()
        } else {
            self.store.demoted(declared)
        }
    }

    /// A struct field's granted type. `declaring` names the struct that declares the field.
    pub(crate) fn granted_field_type(
        &self,
        declaring: &str,
        declared: &Type,
        owner_ty: &Type,
    ) -> Type {
        let granted = self.granted_component_type(declared, owner_ty);
        if is_go_import(declaring) {
            self.demote_converted_containers(&granted)
        } else {
            granted
        }
    }

    /// A Go field read converts `Option` elements, so its containers are read-only copies.
    pub(crate) fn demote_converted_containers(&self, ty: &Type) -> Type {
        match ty {
            Type::Compound {
                kind:
                    kind @ (CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map),
                args: arguments,
                ..
            } if arguments.iter().any(|argument| {
                go_boundary_converts_container(argument, SlotOrigin::GoField, |id| {
                    self.store.get_definition(id)
                })
            }) =>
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

    /// The declared type of a place inside a Go field whose read converts.
    pub(crate) fn go_place_declaration(&self, place: &Expression) -> Option<Type> {
        match place.unwrap_parens() {
            Expression::DotAccess {
                expression: owner,
                member,
                resolution,
                ..
            } => {
                let owner_ty = self.owner_value_type(owner)?;
                let declaring = match resolution.declaring_type() {
                    Some(declaring) => declaring.to_string(),
                    None => self.owner_type(owner)?.get_qualified_id()?.to_string(),
                };
                if !is_go_import(&declaring) {
                    return None;
                }
                let field = self
                    .store
                    .fields_of(&declaring)?
                    .iter()
                    .find(|field| &field.name == member)?;
                go_boundary_converts_container(&field.ty, SlotOrigin::GoField, |id| {
                    self.store.get_definition(id)
                })
                .then(|| self.granted_component_type(&field.ty, &owner_ty))
            }
            Expression::IndexedAccess { expression, .. } => {
                match self
                    .store
                    .unaliased(&self.go_place_declaration(expression)?)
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

    pub(crate) fn owner_type(&self, owner: &Expression) -> Option<Type> {
        Some(
            self.store
                .unaliased(&self.owner_value_type(owner)?.strip_refs())
                .into_type(),
        )
    }

    /// An argument is classified before it is inferred.
    pub(crate) fn owner_value_type(&self, owner: &Expression) -> Option<Type> {
        let from_tree = owner.get_type().resolve_in(&self.env);
        if !from_tree.is_uninferred() && !from_tree.is_error() {
            return Some(from_tree);
        }
        let name = owner.unwrap_parens().get_var_name()?;
        Some(self.scopes.lookup_value(&name)?.resolve_in(&self.env))
    }
}
