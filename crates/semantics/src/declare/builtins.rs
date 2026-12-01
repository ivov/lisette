use crate::declare::Declarer;
use crate::task::EnvResolve;
use syntax::program::is_go_import;
use syntax::types::{CompoundKind, Symbol, Type, TypeList};

use crate::model::store::Store;

impl Declarer<'_> {
    fn builtin_qualified_name(&mut self, store: &Store, type_name: &str) -> Symbol {
        self.lookup_qualified_name(store, type_name)
            .map(Symbol::from_raw)
            .unwrap_or_else(|| panic!("Builtin type {type_name} not found in store"))
    }

    pub(crate) fn type_slice(&mut self, element_type: Type) -> Type {
        Type::compound(CompoundKind::Slice, vec![element_type])
    }

    pub(crate) fn type_array(&mut self, length: u64, element_type: Type) -> Type {
        Type::Array {
            length,
            element: Box::new(element_type),
        }
    }

    pub(crate) fn type_reference(&mut self, inner_type: Type) -> Type {
        Type::compound(CompoundKind::Ref, vec![inner_type])
    }

    pub(crate) fn type_map(&mut self, key_type: Type, value_type: Type) -> Type {
        Type::compound(CompoundKind::Map, vec![key_type, value_type])
    }

    pub(crate) fn type_result(&mut self, store: &Store, ok_type: Type, error_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "Result"),
            params: vec![ok_type, error_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_option(&mut self, store: &Store, some_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "Option"),
            params: vec![some_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_panic_value(&mut self, store: &Store) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "PanicValue"),
            params: TypeList::new(),
            writable: false,
        }
    }

    pub(crate) fn type_range(&mut self, store: &Store, element_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "Range"),
            params: vec![element_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_range_inclusive(&mut self, store: &Store, element_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "RangeInclusive"),
            params: vec![element_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_range_from(&mut self, store: &Store, element_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "RangeFrom"),
            params: vec![element_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_range_to(&mut self, store: &Store, element_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "RangeTo"),
            params: vec![element_type].into(),
            writable: false,
        }
    }

    pub(crate) fn type_range_to_inclusive(&mut self, store: &Store, element_type: Type) -> Type {
        Type::Nominal {
            id: self.builtin_qualified_name(store, "RangeToInclusive"),
            params: vec![element_type].into(),
            writable: false,
        }
    }

    /// Checks if a type is a generic container (Option, Result) whose
    /// type parameter needs the expected type to flow through for
    /// codegen: Go interfaces (for method-set satisfaction) or
    /// Go-imported named types (for Go generic instantiation preserving
    /// alias names like `tea.Cmd` instead of collapsing to the
    /// underlying `func() Msg`).
    pub(crate) fn is_generic_container_with_interface(&self, store: &Store, ty: &Type) -> bool {
        let resolved = ty.resolve_in(&self.env);
        let Type::Nominal { id, params, .. } = &resolved else {
            return false;
        };

        if id != "prelude.Option" && id != "prelude.Result" {
            return false;
        }

        params.iter().any(|p| {
            if let Type::Nominal { id, .. } = p.resolve_in(&self.env) {
                store.get_interface(&id).is_some() || is_go_import(&id)
            } else {
                false
            }
        })
    }
}
