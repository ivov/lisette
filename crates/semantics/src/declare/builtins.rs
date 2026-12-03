use crate::declare::Declarer;
use crate::task::EnvResolve;
use syntax::program::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::types::{Symbol, Type};

use crate::model::store::Store;

pub(crate) fn prelude_type(name: &str, params: Vec<Type>) -> Type {
    Type::Nominal {
        id: Symbol::from_parts(PRELUDE_PACKAGE_ID, name),
        params: params.into(),
        writable: false,
    }
}

impl Declarer<'_> {
    pub(crate) fn wraps_interface_or_go_type(&self, store: &Store, ty: &Type) -> bool {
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
