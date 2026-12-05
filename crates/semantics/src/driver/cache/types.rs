use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use syntax::ast::{
    Annotation, Attribute, EnumFieldDefinition, EnumVariant, Generic, Span, StructFieldDefinition,
    StructFieldKind, VariantFields,
};
use syntax::collections::DenseMap;
use syntax::program::{AliasKind, Definition, DefinitionBody, Interface, Method};
use syntax::types::Symbol;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct CachedDefinition(Definition);

impl CachedDefinition {
    pub fn as_definition(&self) -> &Definition {
        &self.0
    }

    fn from_definition(definition: &Definition, file_id_to_index: &FxHashMap<u32, u32>) -> Self {
        debug_assert!(
            definition
                .body
                .generics()
                .is_none_or(|generics| generics.iter().all(Generic::bounds_are_resolved)),
            "generic bounds must be resolved before caching",
        );
        let mut definition = definition.clone();
        remap_definition_spans(&mut definition, &mut |span| {
            if !span.is_dummy() {
                span.file_id = file_id_to_index.get(&span.file_id).copied().unwrap_or(0);
            }
        });
        Self(definition)
    }

    pub(super) fn install_into(
        self,
        definitions: &mut DenseMap<Symbol, Definition>,
        qualified_name: Symbol,
        file_ids: &[u32],
    ) {
        definitions.insert(qualified_name, self.into_definition(file_ids));
    }

    pub(super) fn into_definition(self, file_ids: &[u32]) -> Definition {
        let mut definition = self.0;
        remap_definition_spans(&mut definition, &mut |span| {
            if !span.is_dummy() {
                span.file_id = file_ids.get(span.file_id as usize).copied().unwrap_or(0);
            }
        });
        definition
    }
}

pub(super) fn cached_definitions<'a>(
    definitions: impl Iterator<Item = (&'a Symbol, &'a Definition)>,
    file_id_to_index: &FxHashMap<u32, u32>,
) -> FxHashMap<String, CachedDefinition> {
    definitions
        .map(|(name, definition)| {
            (
                name.to_string(),
                CachedDefinition::from_definition(definition, file_id_to_index),
            )
        })
        .collect()
}

fn remap_definition_spans(definition: &mut Definition, remap: &mut impl FnMut(&mut Span)) {
    let Definition {
        visibility: _,
        ty: _,
        name_span,
        doc: _,
        body,
    } = definition;

    if let Some(span) = name_span {
        remap(span);
    }

    match body {
        DefinitionBody::TypeAlias {
            generics,
            alias,
            methods,
            attributes: _,
        } => {
            remap_generics(generics, remap);
            match alias {
                AliasKind::Opaque(annotation)
                | AliasKind::Transparent {
                    annotation,
                    target: _,
                } => remap_annotation(annotation, remap),
            }
            remap_methods(methods.values_mut(), remap);
        }
        DefinitionBody::Enum {
            generics,
            variants,
            methods,
            attributes: _,
            default_variant: _,
        } => {
            remap_generics(generics, remap);
            for variant in variants {
                remap_variant(variant, remap);
            }
            remap_methods(methods.values_mut(), remap);
        }
        DefinitionBody::Struct {
            generics,
            fields,
            methods,
            attributes: _,
        } => {
            remap_generics(generics, remap);
            for field in fields {
                remap_struct_field(field, remap);
            }
            remap_methods(methods.values_mut(), remap);
        }
        DefinitionBody::Interface { definition } => remap_interface(definition, remap),
        DefinitionBody::Value {
            kind: _,
            allowed_lints: _,
            go_hints: _,
            go_name: _,
            go_type_param_recipe: _,
            go_type_terms: _,
            superseded_by: _,
            impl_receiver: _,
        } => {}
    }
}

fn remap_generics(generics: &mut [Generic], remap: &mut impl FnMut(&mut Span)) {
    for generic in generics {
        remap(&mut generic.span);
        generic.for_each_bound_annotation_mut(|annotation| remap_annotation(annotation, remap));
    }
}

fn remap_annotation(annotation: &mut Annotation, remap: &mut impl FnMut(&mut Span)) {
    match annotation {
        Annotation::Constructor {
            name: _,
            params,
            writable: _,
            mut_span,
            span,
        } => {
            remap(span);
            if let Some(mut_span) = mut_span {
                remap(mut_span);
            }
            for param in params {
                remap_annotation(param, remap);
            }
        }
        Annotation::Function {
            params,
            return_type,
            span,
        } => {
            remap(span);
            for param in params {
                remap_annotation(param, remap);
            }
            remap_annotation(return_type, remap);
        }
        Annotation::Tuple { elements, span } => {
            remap(span);
            for element in elements {
                remap_annotation(element, remap);
            }
        }
        Annotation::Opaque { span } | Annotation::Constant { span, .. } => remap(span),
        Annotation::Unknown => {}
    }
}

fn remap_methods<'a>(
    methods: impl Iterator<Item = &'a mut Method>,
    remap: &mut impl FnMut(&mut Span),
) {
    for method in methods {
        let Method {
            source_name: _,
            ty: _,
            visibility: _,
            origin: _,
            name_span,
            doc: _,
            allowed_lints: _,
            go_hints: _,
            superseded_by: _,
        } = method;

        if let Some(span) = name_span {
            remap(span);
        }
    }
}

fn remap_variant(variant: &mut EnumVariant, remap: &mut impl FnMut(&mut Span)) {
    let EnumVariant {
        doc: _,
        attributes,
        name: _,
        name_span,
        fields,
    } = variant;

    remap(name_span);
    for attribute in attributes {
        remap(&mut attribute.span);
    }
    match fields {
        VariantFields::Unit => {}
        VariantFields::Tuple(fields) | VariantFields::Struct(fields) => {
            for field in fields {
                let EnumFieldDefinition {
                    name: _,
                    name_span,
                    annotation,
                    ty: _,
                } = field;

                remap(name_span);
                remap_annotation(annotation, remap);
            }
        }
    }
}

fn remap_struct_field(field: &mut StructFieldDefinition, remap: &mut impl FnMut(&mut Span)) {
    let StructFieldDefinition {
        doc: _,
        name: _,
        name_span,
        annotation,
        visibility: _,
        ty: _,
        kind,
    } = field;

    remap(name_span);
    remap_annotation(annotation, remap);
    if let StructFieldKind::Named { attributes } = kind {
        for attribute in attributes {
            let Attribute {
                name: _,
                args: _,
                span,
            } = attribute;
            remap(span);
        }
    }
}

fn remap_interface(interface: &mut Interface, remap: &mut impl FnMut(&mut Span)) {
    let Interface {
        generics,
        parents: _,
        methods,
        attributes: _,
    } = interface;

    remap_generics(generics, remap);
    remap_methods(methods.values_mut(), remap);
}
