use rustc_hash::FxHashMap;
use syntax::types::{self, Symbol, Type, Unaliased};

use crate::model::store::Store;

impl Store {
    pub fn unaliased(&self, ty: &Type) -> Unaliased {
        types::unaliased(ty, |id| self.get_definition(id))
    }

    pub fn unaliased_cached(&self, ty: &Type, aliases: &mut FxHashMap<Type, Type>) -> Unaliased {
        types::unaliased_cached(ty, |id| self.get_definition(id), aliases)
    }

    /// The nominal type a definition names once its type aliases are removed.
    pub fn unaliased_name(&self, qualified_name: &str) -> Option<Symbol> {
        match self
            .unaliased(&self.get_definition(qualified_name)?.ty)
            .into_type()
        {
            Type::Nominal { id, .. } => Some(id),
            _ => None,
        }
    }

    pub(crate) fn unalias_deep(&self, ty: &Type) -> Type {
        match self.unaliased(ty).into_type() {
            Type::Compound {
                kind,
                args,
                writable,
            } => Type::qualified_compound(
                kind,
                args.iter().map(|a| self.unalias_deep(a)).collect(),
                writable,
            ),
            Type::Tuple(elements) => {
                Type::Tuple(elements.iter().map(|e| self.unalias_deep(e)).collect())
            }
            Type::Array { length, element } => Type::Array {
                length,
                element: Box::new(self.unalias_deep(&element)),
            },
            Type::Nominal {
                id,
                params,
                writable,
            } => Type::Nominal {
                id,
                params: params.iter().map(|p| self.unalias_deep(p)).collect(),
                writable,
            },
            Type::Function(f) => {
                let new_params = f
                    .params
                    .iter()
                    .map(|p| p.with_type(self.unalias_deep(&p.ty)))
                    .collect();
                let new_return = Box::new(self.unalias_deep(&f.return_type));
                f.rebuild(new_params, f.bounds.clone(), new_return)
            }
            other => other,
        }
    }
}
