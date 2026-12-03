use syntax::ast::Span;
use syntax::types::{FunctionParameter, Symbol, Type};

use crate::declare::{Declarer, insert_synthesized_method, wrap_with_impl_generics};
use crate::model::store::Store;
use crate::task::state::{DerivedAttribute, DerivedAttributeContext, DerivedAttributeTarget};

impl Declarer<'_> {
    pub(super) fn derive_display(
        &mut self,
        store: &mut Store,
        context: &DerivedAttributeContext,
        candidate: &DerivedAttribute,
    ) {
        let (name, is_struct) = match &candidate.target {
            DerivedAttributeTarget::Misplaced => {
                self.sink
                    .push(diagnostics::attribute::display_not_a_struct_or_enum(
                        &candidate.span,
                    ));
                return;
            }
            DerivedAttributeTarget::Struct { name } => (name, true),
            DerivedAttributeTarget::Enum { name, .. } => (name, false),
        };

        if candidate.has_args {
            self.sink
                .push(diagnostics::attribute::display_with_arguments(
                    &candidate.span,
                ));
            return;
        }
        if context.in_typedef_file {
            self.sink
                .push(diagnostics::attribute::display_in_typedef(&candidate.span));
            return;
        }

        let qualified = Symbol::from_parts(&context.package_id, name);
        if is_struct
            && let Some(definition) = store.get_definition(qualified.as_str())
            && definition.is_pointer_backed_newtype(|id| store.get_definition(id))
        {
            self.sink
                .push(diagnostics::attribute::display_on_pointer_newtype(
                    &candidate.span,
                ));
            return;
        }

        self.synthesize_to_string(store, &context.package_id, &candidate.span, &qualified);
    }

    fn synthesize_to_string(
        &mut self,
        store: &mut Store,
        package_id: &str,
        attribute_span: &Span,
        qualified: &Symbol,
    ) {
        if let Some(definition) = store.get_definition(qualified.as_str())
            && let Some(user_ty) = definition
                .methods()
                .and_then(|methods| methods.get("to_string"))
        {
            if definition.is_ufcs_method("to_string") {
                self.sink
                    .push(diagnostics::attribute::display_specialized_to_string(
                        attribute_span,
                    ));
                return;
            }
            if user_ty
                .ty
                .is_stringer_signature(|ty| store.unaliased(ty).into_type())
            {
                return;
            }
        }

        insert_synthesized_method(
            store,
            package_id,
            qualified,
            "to_string",
            |receiver_ty, generics| {
                let fn_ty = Type::function(
                    vec![FunctionParameter::new(receiver_ty)],
                    Default::default(),
                    Box::new(Type::string()),
                );
                wrap_with_impl_generics(&fn_ty, generics, &[])
            },
        );
    }
}
