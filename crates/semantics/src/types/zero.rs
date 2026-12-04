use ecow::EcoString;
use syntax::ast::StructFieldDefinition;
use syntax::ast::StructFields;
use syntax::display::type_display_name;
use syntax::program::Definition;
use syntax::program::DefinitionBody;
use syntax::program::{AliasKind, is_go_import};
use syntax::types::{
    CompoundKind, SimpleKind, SubstitutionMap, Symbol, Type, build_named_substitution_map,
    substitute,
};
use syntax::walk::{Visit, Walk};

use crate::model::store::Store;

#[derive(Debug, Clone)]
pub(crate) struct NoZero {
    pub(crate) chain: Vec<EcoString>,
    pub(crate) reason: NoZeroReason,
    pub(crate) leaf_ty: Box<Type>,
}

impl NoZero {
    pub(crate) fn hidden_go_state(&self) -> Option<&str> {
        match &self.reason {
            NoZeroReason::HiddenGoState { go_type } => Some(go_type),
            _ => None,
        }
    }

    pub(crate) fn cause(&self) -> diagnostics::infer::NotZeroableCause<'_> {
        match &self.reason {
            NoZeroReason::HiddenGoState { go_type } => {
                diagnostics::infer::NotZeroableCause::HiddenGoState { go_type }
            }
            NoZeroReason::EnumWithoutDefault => {
                diagnostics::infer::NotZeroableCause::EnumWithoutDefault
            }
            NoZeroReason::PrivateField {
                struct_name,
                field,
                owning_package,
            } => diagnostics::infer::NotZeroableCause::PrivateField {
                struct_name,
                field,
                owning_package,
            },
            NoZeroReason::NoZeroForType
            | NoZeroReason::NilMap
            | NoZeroReason::TypeParameterNotZeroable => diagnostics::infer::NotZeroableCause::Type,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum NoZeroReason {
    NoZeroForType,
    PrivateField {
        struct_name: EcoString,
        field: EcoString,
        owning_package: EcoString,
    },
    HiddenGoState {
        go_type: EcoString,
    },
    NilMap,
    TypeParameterNotZeroable,
    EnumWithoutDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MapZero {
    Built,
    Nil,
}

pub(crate) fn has_zero(
    store: &Store,
    ty: &Type,
    from_package: &str,
    map_zero: MapZero,
) -> Result<(), NoZero> {
    has_zero_in_scope(store, ty, from_package, map_zero, &[])
}

pub(crate) fn has_zero_in_scope(
    store: &Store,
    ty: &Type,
    from_package: &str,
    map_zero: MapZero,
    param_bounds: &[(EcoString, Vec<Type>)],
) -> Result<(), NoZero> {
    ZeroWalk {
        store,
        from_package,
        map_zero,
        param_bounds,
        ancestors: Walk::default(),
    }
    .walk(ty)
}

struct ZeroWalk<'a> {
    store: &'a Store,
    from_package: &'a str,
    map_zero: MapZero,
    param_bounds: &'a [(EcoString, Vec<Type>)],
    ancestors: Walk<Type>,
}

impl ZeroWalk<'_> {
    const MAX_ZERO_DEPTH: usize = 256;

    fn parameter_is_zeroable(&self, name: &str) -> bool {
        self.param_bounds
            .iter()
            .filter(|(parameter, _)| parameter == name)
            .any(|(_, bounds)| {
                bounds
                    .iter()
                    .any(|bound| bound.get_qualified_id() == Some("prelude.Zeroable"))
            })
    }

    fn walk(&mut self, ty: &Type) -> Result<(), NoZero> {
        match ty {
            Type::Simple(kind) => match kind {
                SimpleKind::Bool
                | SimpleKind::String
                | SimpleKind::Int
                | SimpleKind::Int8
                | SimpleKind::Int16
                | SimpleKind::Int32
                | SimpleKind::Int64
                | SimpleKind::Uint
                | SimpleKind::Uint8
                | SimpleKind::Uint16
                | SimpleKind::Uint32
                | SimpleKind::Uint64
                | SimpleKind::Uintptr
                | SimpleKind::Byte
                | SimpleKind::Float32
                | SimpleKind::Float64
                | SimpleKind::Complex64
                | SimpleKind::Complex128
                | SimpleKind::Rune
                | SimpleKind::Unit => Ok(()),
            },
            Type::Compound { kind, .. } => match kind {
                CompoundKind::Map => match self.map_zero {
                    MapZero::Built => Ok(()),
                    MapZero::Nil => Err(NoZero {
                        chain: vec![],
                        reason: NoZeroReason::NilMap,
                        leaf_ty: Box::new(ty.clone()),
                    }),
                },
                CompoundKind::Slice | CompoundKind::EnumeratedSlice => Ok(()),
                CompoundKind::Ref
                | CompoundKind::Channel
                | CompoundKind::Sender
                | CompoundKind::Receiver
                | CompoundKind::VarArgs => Err(NoZero {
                    chain: vec![],
                    reason: NoZeroReason::NoZeroForType,
                    leaf_ty: Box::new(ty.clone()),
                }),
            },
            Type::Tuple(elements) => {
                for (i, e) in elements.iter().enumerate() {
                    if let Err(mut nz) = self.walk(e) {
                        let mut chain = vec![EcoString::from(i.to_string())];
                        chain.append(&mut nz.chain);
                        nz.chain = chain;
                        return Err(nz);
                    }
                }
                Ok(())
            }
            Type::Array { length, element } => {
                if *length == 0 {
                    Ok(())
                } else {
                    self.walk(element)
                }
            }
            Type::Function(_) => Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::NoZeroForType,
                leaf_ty: Box::new(ty.clone()),
            }),
            Type::Nominal { id, params, .. } => {
                if id.as_str() == "prelude.Option" {
                    return Ok(());
                }
                self.walk_nominal(id, params, ty)
            }
            Type::Forall { body, .. } => self.walk(body),
            Type::Parameter(name) if self.parameter_is_zeroable(name) => Ok(()),
            Type::Parameter(_) => Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::TypeParameterNotZeroable,
                leaf_ty: Box::new(ty.clone()),
            }),
            Type::Var { .. } | Type::Uninferred | Type::Ignored | Type::ReceiverPlaceholder => {
                Err(NoZero {
                    chain: vec![],
                    reason: NoZeroReason::NoZeroForType,
                    leaf_ty: Box::new(ty.clone()),
                })
            }
            Type::Never | Type::Error(_) | Type::ImportNamespace(_) => Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::NoZeroForType,
                leaf_ty: Box::new(ty.clone()),
            }),
        }
    }

    fn walk_nominal(
        &mut self,
        id: &Symbol,
        params: &[Type],
        original_ty: &Type,
    ) -> Result<(), NoZero> {
        let size = type_node_count(original_ty);
        let is_recursion = self.ancestors.path().iter().any(|ancestor| match ancestor {
            Type::Nominal {
                id: ancestor_id, ..
            } => ancestor_id.as_str() == id.as_str() && type_node_count(ancestor) <= size,
            _ => false,
        });

        if is_recursion {
            return Ok(());
        }
        if self.ancestors.path().len() >= Self::MAX_ZERO_DEPTH {
            return Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::NoZeroForType,
                leaf_ty: Box::new(original_ty.clone()),
            });
        }
        let Visit::First = self.ancestors.enter(original_ty.clone()) else {
            return Ok(());
        };
        let result = self.walk_nominal_definition(id, params, original_ty);
        self.ancestors.backtrack();
        result
    }

    fn walk_nominal_definition(
        &mut self,
        id: &Symbol,
        params: &[Type],
        original_ty: &Type,
    ) -> Result<(), NoZero> {
        let Some(def) = self.store.get_definition(id.as_str()) else {
            return Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::NoZeroForType,
                leaf_ty: Box::new(original_ty.clone()),
            });
        };

        match &def.body {
            DefinitionBody::Struct { fields, .. } => {
                let is_go_struct = is_go_import(id);
                if is_go_struct && go_struct_denies_zero(def, fields) {
                    return Err(NoZero {
                        chain: vec![],
                        reason: NoZeroReason::HiddenGoState {
                            go_type: type_display_name(id).into(),
                        },
                        leaf_ty: Box::new(original_ty.clone()),
                    });
                }
                let def_ty = &def.ty;
                let map = build_substitution(def_ty, params);
                let struct_package = self
                    .store
                    .package_for_qualified_name(id.as_str())
                    .unwrap_or(self.from_package);
                let struct_is_foreign = struct_package != self.from_package;

                let struct_name: EcoString = id.last_segment().into();
                for f in fields {
                    if is_go_struct && is_hidden_embed_field(f) {
                        continue;
                    }
                    if struct_is_foreign && !f.visibility.is_public() && !is_go_struct {
                        return Err(NoZero {
                            chain: vec![f.name.clone()],
                            reason: NoZeroReason::PrivateField {
                                struct_name: struct_name.clone(),
                                field: f.name.clone(),
                                owning_package: EcoString::from(struct_package),
                            },
                            leaf_ty: Box::new(f.ty.clone()),
                        });
                    }
                    let resolved = if map.is_empty() {
                        f.ty.clone()
                    } else {
                        substitute(&f.ty, &map)
                    };
                    if let Err(mut nz) = self.walk(&resolved) {
                        let mut chain = vec![f.name.clone()];
                        chain.append(&mut nz.chain);
                        nz.chain = chain;
                        return Err(nz);
                    }
                }
                Ok(())
            }
            DefinitionBody::TypeAlias { alias, .. } => {
                if matches!(alias, AliasKind::Opaque(_)) {
                    if def.is_zero_safe() {
                        return Ok(());
                    }
                    let reason = if is_go_import(id) {
                        NoZeroReason::HiddenGoState {
                            go_type: type_display_name(id).into(),
                        }
                    } else {
                        NoZeroReason::NoZeroForType
                    };

                    return Err(NoZero {
                        chain: vec![],
                        reason,
                        leaf_ty: Box::new(original_ty.clone()),
                    });
                }
                let resolved = def
                    .instantiate_alias_target(params, false)
                    .expect("transparent alias has a target");
                self.walk(&resolved)
            }
            DefinitionBody::Enum {
                default_variant: Some(_),
                ..
            } => Ok(()),
            DefinitionBody::Enum { .. } => Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::EnumWithoutDefault,
                leaf_ty: Box::new(original_ty.clone()),
            }),
            _ => Err(NoZero {
                chain: vec![],
                reason: NoZeroReason::NoZeroForType,
                leaf_ty: Box::new(original_ty.clone()),
            }),
        }
    }
}

fn type_node_count(ty: &Type) -> usize {
    1 + ty.children().map(type_node_count).sum::<usize>()
}

pub(crate) fn go_struct_denies_zero(def: &Definition, fields: &StructFields) -> bool {
    if def.is_zero_unsafe() {
        return true;
    }
    if def.is_zero_safe() {
        return false;
    }
    let has_hidden_state = def.has_hidden_fields() || fields.iter().any(is_hidden_embed_field);
    has_hidden_state && !fields.iter().any(|f| f.visibility.is_public())
}

pub(crate) fn is_hidden_embed_field(field: &StructFieldDefinition) -> bool {
    field.is_embedded() && !field.visibility.is_public()
}

pub(crate) fn build_substitution(def_ty: &Type, params: &[Type]) -> SubstitutionMap {
    if let Type::Forall { vars, .. } = def_ty
        && vars.len() == params.len()
    {
        return build_named_substitution_map(vars, params);
    }
    SubstitutionMap::default()
}
