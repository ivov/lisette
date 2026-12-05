use syntax::ast::{Attribute, Expression, VariantFields};

use crate::declare::{DeclarationFile, Declarer};
use crate::model::store::Store;
use crate::task::state::{
    DerivedAttribute, DerivedAttributeContext, DerivedAttributeTarget, EqualityAttributes,
};

struct DerivedAttributes {
    context: DerivedAttributeContext,
    display: Vec<DerivedAttribute>,
    equality: Vec<DerivedAttribute>,
    iterate: Vec<DerivedAttribute>,
}

impl Declarer<'_> {
    pub(super) fn declare_package_derived_attributes(
        &mut self,
        store: &mut Store,
        package_id: &str,
        files: &[DeclarationFile],
    ) {
        let candidates = files
            .iter()
            .map(|file| {
                let in_typedef_file = store
                    .get_file(file.id)
                    .expect("declared file must remain in the store")
                    .is_d_lis();
                collect_derived_attributes(
                    DerivedAttributeContext {
                        package_id: package_id.to_string(),
                        in_typedef_file,
                    },
                    &file.items,
                )
            })
            .collect::<Vec<_>>();
        for candidates in candidates {
            self.declare_derived_attributes(store, candidates);
        }
    }

    fn declare_derived_attributes(&mut self, store: &mut Store, candidates: DerivedAttributes) {
        let DerivedAttributes {
            context,
            display,
            equality,
            iterate,
        } = candidates;

        for candidate in &iterate {
            self.derive_iterate_variants(store, &context, candidate);
        }
        for candidate in &display {
            self.derive_display(store, &context, candidate);
        }
        if !equality.is_empty() {
            self.pending.equality_attributes.push(EqualityAttributes {
                context,
                candidates: equality,
            });
        }
    }
}

fn collect_derived_attributes(
    context: DerivedAttributeContext,
    items: &[Expression],
) -> DerivedAttributes {
    let mut out = DerivedAttributes {
        context,
        display: Vec::new(),
        equality: Vec::new(),
        iterate: Vec::new(),
    };

    for item in items {
        match item {
            Expression::Struct {
                attributes,
                name,
                fields,
                ..
            } => {
                collect_item_derived_attributes(
                    attributes,
                    DerivedAttributeTarget::Struct { name: name.clone() },
                    &mut out,
                );
                for field in fields {
                    collect_item_derived_attributes(
                        field.attributes(),
                        DerivedAttributeTarget::Misplaced,
                        &mut out,
                    );
                }
            }
            Expression::Enum {
                attributes,
                name,
                name_span,
                generics,
                variants,
                ..
            } => collect_item_derived_attributes(
                attributes,
                DerivedAttributeTarget::Enum {
                    name: name.clone(),
                    name_span: *name_span,
                    is_generic: !generics.is_empty(),
                    payload_variant_span: variants
                        .iter()
                        .find(|variant| !matches!(variant.fields, VariantFields::Unit))
                        .map(|variant| variant.name_span),
                },
                &mut out,
            ),
            Expression::Function { attributes, .. } | Expression::TypeAlias { attributes, .. } => {
                collect_item_derived_attributes(
                    attributes,
                    DerivedAttributeTarget::Misplaced,
                    &mut out,
                )
            }
            Expression::ImplBlock { methods, .. }
            | Expression::Interface {
                method_signatures: methods,
                ..
            } => {
                for method in methods {
                    if let Expression::Function { attributes, .. } = method {
                        collect_item_derived_attributes(
                            attributes,
                            DerivedAttributeTarget::Misplaced,
                            &mut out,
                        );
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn collect_item_derived_attributes(
    attributes: &[Attribute],
    target: DerivedAttributeTarget,
    out: &mut DerivedAttributes,
) {
    let collect = |name: &str, target| {
        attributes
            .iter()
            .find(|attribute| attribute.name == name)
            .map(|attribute| DerivedAttribute {
                span: attribute.span,
                has_args: !attribute.args.is_empty(),
                target,
            })
    };

    if let Some(attribute) = collect("display", target.clone()) {
        out.display.push(attribute);
    }
    if let Some(attribute) = collect("equality", target.clone()) {
        out.equality.push(attribute);
    }
    if let Some(attribute) = collect("iterate", target) {
        out.iterate.push(attribute);
    }
}
