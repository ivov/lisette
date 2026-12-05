use crate::declare::Declarer;
use syntax::program::{Definition, DefinitionBody, Visibility};
use syntax::types::{CompoundKind, Symbol, Type, TypeScheme};

use crate::model::store::Store;
use crate::task::state::{DerivedAttribute, DerivedAttributeContext, DerivedAttributeTarget};
use syntax::program::ValueKind;

impl Declarer<'_> {
    pub(super) fn derive_iterate_variants(
        &mut self,
        store: &mut Store,
        context: &DerivedAttributeContext,
        candidate: &DerivedAttribute,
    ) {
        let DerivedAttributeTarget::Enum {
            name,
            name_span,
            is_generic,
            payload_variant_span,
        } = &candidate.target
        else {
            self.sink
                .push(diagnostics::attribute::iterate_not_an_enum(&candidate.span));
            return;
        };

        if context.in_typedef_file {
            self.sink
                .push(diagnostics::attribute::iterate_in_typedef(&candidate.span));
            return;
        }
        if *is_generic {
            self.sink.push(diagnostics::attribute::iterate_generic_enum(
                &candidate.span,
            ));
            return;
        }
        if let Some(variant_span) = payload_variant_span {
            self.sink
                .push(diagnostics::attribute::iterate_non_unit_variant(
                    &candidate.span,
                    variant_span,
                ));
            return;
        }

        let qualified = Symbol::from_parts(&context.package_id, name);
        let variants_key = qualified.with_segment("variants");

        let existing_span = store
            .get_definition(variants_key.as_str())
            .and_then(|definition| definition.name_span);
        let (has_instance_variants, visibility) = match store.get_definition(qualified.as_str()) {
            Some(definition) => (
                matches!(&definition.body, DefinitionBody::Enum { methods, .. } if methods.contains_key("variants")),
                definition.visibility,
            ),
            None => (false, Visibility::Private),
        };

        if existing_span.is_some() || has_instance_variants {
            self.sink
                .push(diagnostics::attribute::iterate_variants_conflict(
                    &candidate.span,
                    existing_span.as_ref(),
                ));
            return;
        }

        let Some(enum_ty) = store
            .get_type(qualified.as_str())
            .map(|scheme| scheme.body.clone())
        else {
            return;
        };

        let slice_ty = Type::compound(CompoundKind::Slice, vec![enum_ty]);
        let fn_ty = Type::function(vec![], Default::default(), Box::new(slice_ty));

        let package = store
            .edit_package(&context.package_id)
            .expect("package must exist");
        package.definitions.insert(
            variants_key,
            Definition {
                visibility,
                ty: TypeScheme::mono(fn_ty),
                name_span: Some(*name_span),
                doc: None,
                body: DefinitionBody::Value {
                    kind: ValueKind::Runtime,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    go_name: None,
                    go_type_param_recipe: None,
                    go_type_terms: Vec::new(),
                    superseded_by: None,
                    impl_receiver: None,
                },
            },
        );
    }
}
