use semantics::store::Store;
use std::slice;
use syntax::ast::{
    ConstructorPatternResolution, Literal, MatchArm, Pattern, RecordPatternResolution,
    SequencePatternResolution, StructFieldPattern, expand_or_patterns,
};
use syntax::program::{DefinitionBody, constructor_fields};
use syntax::types::{Type, unqualified_name};

use super::NormalizedPattern::Wildcard;
use super::inhabitance::{InhabitanceCache, is_inhabited, is_variant_inhabited};
use super::types::Row;
use super::types::*;

fn make_type_key(name: &str, type_args: &[Type]) -> TypeName {
    if type_args.is_empty() {
        name.into()
    } else {
        let args = type_args
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}<{}>", name, args).into()
    }
}

mod position;

use position::{Position, ValueContext};

pub struct NormalizationContext<'a> {
    store: &'a Store,
    scrutinee_type: Option<Type>,
}

impl<'a> NormalizationContext<'a> {
    pub fn new(store: &'a Store, scrutinee_type: Type) -> Self {
        Self {
            store,
            scrutinee_type: Some(scrutinee_type),
        }
    }

    fn at_position(&self, scrutinee_type: Option<Type>) -> NormalizationContext<'a> {
        NormalizationContext {
            store: self.store,
            scrutinee_type,
        }
    }
}

fn normalize_on_interface(
    interface: &Type,
    pattern: &Pattern,
    unions: &mut UnionTable,
    ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let implementer = match pattern {
        Pattern::Identifier { .. } | Pattern::WildCard { .. } => return Wildcard,
        Pattern::AsBinding { pattern, .. } => {
            return normalize_pattern(pattern, unions, ctx, cache);
        }
        Pattern::Or { .. } => {
            unreachable!("Or-patterns are expanded by `expand_or_patterns` before normalization")
        }
        Pattern::Slice {
            resolution: SequencePatternResolution::Slice { element_type },
            ..
        } => make_type_key("Slice", slice::from_ref(element_type)).to_string(),
        pattern => match pattern.get_type() {
            Some(ty) => match ctx.store.unaliased(&ty).into_type() {
                Type::Nominal { id, params, .. } => make_type_key(&id, &params).to_string(),
                other => other.to_string(),
            },
            None => return Wildcard,
        },
    };
    let Type::Nominal { id, params, .. } = interface else {
        unreachable!("an interface position has a nominal type")
    };
    let interface_key = make_type_key(id, params);
    let implementer_ctx = ctx.at_position(pattern.get_type());
    let inner = match implementer_ctx.position() {
        Position::Value(value_ctx) => normalize_value_pattern(pattern, unions, &value_ctx, cache),
        Position::Interface(_) => Wildcard,
    };
    let tag: TagId = match &inner {
        NormalizedPattern::Constructor { type_name, .. } => type_name.as_str().into(),
        _ => implementer.into(),
    };

    let union = unions.entry(interface_key.clone()).or_insert_with(|| {
        vec![Constructor {
            tag_id: INTERFACE_UNKNOWN_TAG.into(),
            arity: 0,
        }]
        .into()
    });
    if !union.contains_tag(&tag) {
        let unknown_position = union
            .iter()
            .position(|c| c.tag_id.as_str() == INTERFACE_UNKNOWN_TAG)
            .unwrap_or(union.len());
        union.insert(
            unknown_position,
            Constructor {
                tag_id: tag.clone(),
                arity: 1,
            },
        );
    }

    NormalizedPattern::Constructor {
        type_name: interface_key,
        tag,
        args: vec![inner],
    }
}

pub fn normalize_arm(
    arm: &MatchArm,
    unions: &mut UnionTable,
    ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> Vec<Row> {
    expand_or_patterns(&arm.pattern, &|_| true)
        .iter()
        .map(|expansion| vec![normalize_pattern(&expansion.pattern, unions, ctx, cache)])
        .collect()
}

pub fn normalize_pattern(
    pattern: &Pattern,
    unions: &mut UnionTable,
    ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    if matches!(
        pattern,
        Pattern::Identifier { .. } | Pattern::WildCard { .. }
    ) {
        return Wildcard;
    }
    match ctx.position() {
        Position::Interface(interface) => {
            normalize_on_interface(&interface, pattern, unions, ctx, cache)
        }
        Position::Value(value_ctx) => normalize_value_pattern(pattern, unions, &value_ctx, cache),
    }
}

fn normalize_value_pattern(
    pattern: &Pattern,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    match pattern {
        Pattern::Identifier { .. } | Pattern::WildCard { .. } | Pattern::Unit { .. } => Wildcard,

        Pattern::AsBinding { pattern, .. } => normalize_value_pattern(pattern, unions, ctx, cache),

        Pattern::Literal { literal, .. } => {
            if let Literal::Boolean(b) = literal {
                return normalize_boolean(*b, unions);
            }

            NormalizedPattern::Literal(literal.clone())
        }

        Pattern::EnumVariant { .. } => normalize_enum_variant_pattern(pattern, unions, ctx, cache),

        Pattern::Struct {
            fields,
            ty,
            resolution,
            ..
        } => normalize_record_pattern(fields, ty, resolution, unions, ctx, cache),

        Pattern::Slice {
            prefix,
            rest,
            resolution: SequencePatternResolution::Slice { element_type },
            ..
        } => normalize_slice(prefix, rest.is_present(), element_type, unions, ctx, cache),

        Pattern::Slice {
            prefix,
            resolution:
                SequencePatternResolution::Array {
                    element_type,
                    length,
                },
            ..
        } => normalize_array(prefix, element_type, *length, unions, ctx, cache),

        Pattern::Slice {
            resolution: SequencePatternResolution::Unresolved,
            ..
        } => Wildcard,

        Pattern::Tuple { elements, .. } => normalize_tuple(elements, unions, ctx, cache),

        Pattern::Or { .. } => {
            unreachable!("Or-patterns are expanded by `expand_or_patterns` before normalization")
        }
    }
}

fn normalize_enum_variant_pattern(
    pattern: &Pattern,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let Pattern::EnumVariant {
        fields,
        rest,
        resolution,
        ty,
        ..
    } = pattern
    else {
        unreachable!("normalize_enum_variant_pattern called with non-EnumVariant pattern");
    };
    let rest = *rest;
    match resolution {
        ConstructorPatternResolution::Unresolved => Wildcard,
        ConstructorPatternResolution::Const { qualified_name } => {
            NormalizedPattern::OpaqueConst(qualified_name.to_string())
        }
        ConstructorPatternResolution::ConstValue { value, .. } => match value {
            Literal::Boolean(b) => normalize_boolean(*b, unions),
            literal => NormalizedPattern::Literal(literal.clone()),
        },
        ConstructorPatternResolution::EnumVariant {
            enum_name,
            variant_name,
        } => {
            let Some(constructor) = constructor_fields(enum_name, Some(variant_name), ty, |id| {
                ctx.store.get_definition(id)
            }) else {
                return Wildcard;
            };
            let type_args = constructor.type_args;
            let enum_body = &constructor.definition.body;
            let field_types: Vec<Type> = constructor
                .fields
                .into_iter()
                .map(|field| field.ty)
                .collect();
            let patterns: Vec<NormalizedPattern> = fields
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let child = ctx.at_position(field_types.get(i).cloned());
                    normalize_pattern(f, unions, &child, cache)
                })
                .collect();

            let mut patterns = patterns;
            if rest && patterns.len() < field_types.len() {
                patterns.resize(field_types.len(), Wildcard);
            }

            let type_name = make_type_key(enum_name, &type_args);

            // Tuple struct / newtype tags are the bare type name (like record
            // structs); enum variants are `Type.Variant`.
            let is_struct_def = matches!(enum_body, DefinitionBody::Struct { .. });
            let tag = if is_struct_def {
                enum_name.to_string()
            } else {
                format!("{}.{}", enum_name, unqualified_name(variant_name))
            };

            register_union(unions, &type_name, || match enum_body {
                DefinitionBody::Enum {
                    variants, generics, ..
                } => variants
                    .iter()
                    .filter(|v| is_variant_inhabited(v, &type_args, generics, ctx.store, cache))
                    .map(|v| Constructor {
                        tag_id: format!("{}.{}", enum_name, v.name).into(),
                        arity: v.fields.len(),
                    })
                    .collect(),
                DefinitionBody::Struct {
                    fields: struct_fields,
                    generics,
                    ..
                } if super::inhabitance::is_struct_inhabited(
                    struct_fields,
                    &type_args,
                    generics,
                    ctx.store,
                    cache,
                ) =>
                {
                    vec![Constructor {
                        tag_id: tag.clone().into(),
                        arity: struct_fields.len(),
                    }]
                }
                _ => vec![],
            });

            NormalizedPattern::Constructor {
                type_name,
                tag: tag.into(),
                args: patterns,
            }
        }
    }
}

fn normalize_record_pattern(
    fields: &[StructFieldPattern],
    ty: &Type,
    resolution: &RecordPatternResolution,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    match resolution {
        RecordPatternResolution::Unresolved => Wildcard,

        RecordPatternResolution::EnumVariant {
            enum_name,
            variant_name,
        } => {
            let Some(constructor) = constructor_fields(enum_name, Some(variant_name), ty, |id| {
                ctx.store.get_definition(id)
            }) else {
                return Wildcard;
            };
            let DefinitionBody::Enum { variants, .. } = &constructor.definition.body else {
                return Wildcard;
            };
            let generics = constructor.generics;
            let type_args = constructor.type_args;
            let patterns = constructor
                .fields
                .into_iter()
                .map(|field| {
                    field_pattern_or_wildcard(fields, field.name, field.ty, unions, ctx, cache)
                })
                .collect();

            let type_name = make_type_key(enum_name, &type_args);

            register_union(unions, &type_name, || {
                variants
                    .iter()
                    .filter(|v| is_variant_inhabited(v, &type_args, generics, ctx.store, cache))
                    .map(|v| Constructor {
                        tag_id: format!("{}.{}", enum_name, v.name).into(),
                        arity: v.fields.len(),
                    })
                    .collect()
            });

            let tag = format!("{}.{}", enum_name, unqualified_name(variant_name));

            NormalizedPattern::Constructor {
                type_name,
                tag: tag.into(),
                args: patterns,
            }
        }

        RecordPatternResolution::Struct { struct_name } => {
            let Some(constructor) =
                constructor_fields(struct_name, None, ty, |id| ctx.store.get_definition(id))
            else {
                return Wildcard;
            };
            let DefinitionBody::Struct {
                fields: struct_fields,
                ..
            } = &constructor.definition.body
            else {
                return Wildcard;
            };
            let generics = constructor.generics;
            let type_args = constructor.type_args;
            let patterns: Vec<NormalizedPattern> = constructor
                .fields
                .into_iter()
                .map(|field| {
                    field_pattern_or_wildcard(fields, field.name, field.ty, unions, ctx, cache)
                })
                .collect();

            let type_name = make_type_key(struct_name, &type_args);

            register_union(unions, &type_name, || {
                if super::inhabitance::is_struct_inhabited(
                    struct_fields,
                    &type_args,
                    generics,
                    ctx.store,
                    cache,
                ) {
                    vec![Constructor {
                        tag_id: struct_name.as_str().into(),
                        arity: struct_fields.len(),
                    }]
                } else {
                    vec![]
                }
            });

            NormalizedPattern::Constructor {
                type_name,
                tag: struct_name.as_str().into(),
                args: patterns,
            }
        }
    }
}

fn field_pattern_or_wildcard(
    written_fields: &[StructFieldPattern],
    field_name: &str,
    field_type: Type,
    unions: &mut UnionTable,
    ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    written_fields
        .iter()
        .find_map(|field| {
            if field.name == field_name {
                let child = ctx.at_position(Some(field_type.clone()));
                Some(normalize_pattern(&field.value, unions, &child, cache))
            } else {
                None
            }
        })
        .unwrap_or(Wildcard)
}

fn register_union(
    unions: &mut UnionTable,
    type_name: &TypeName,
    alternatives: impl FnOnce() -> Vec<Constructor>,
) {
    if unions.get(type_name).is_none() {
        unions.insert(type_name.clone(), alternatives().into());
    }
}

fn normalize_slice(
    prefix: &[Pattern],
    has_rest: bool,
    element_type: &Type,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let type_name = make_type_key("Slice", slice::from_ref(element_type));
    register_union(unions, &type_name, || {
        let mut constructors = vec![Constructor {
            tag_id: "EmptySlice".into(),
            arity: 0,
        }];

        if is_inhabited(element_type, ctx.store, cache) {
            constructors.push(Constructor {
                tag_id: "NonEmptySlice".into(),
                arity: 2, // head and tail
            });
        }

        constructors
    });

    if prefix.is_empty() && has_rest {
        return Wildcard;
    }

    if prefix.is_empty() && !has_rest {
        return NormalizedPattern::Constructor {
            type_name,
            tag: "EmptySlice".into(),
            args: vec![],
        };
    }

    let tail = if has_rest {
        Wildcard
    } else {
        NormalizedPattern::Constructor {
            type_name: type_name.clone(),
            tag: "EmptySlice".into(),
            args: vec![],
        }
    };

    let element_ctx = ctx.at_position(Some(element_type.clone()));
    let mut result = tail;
    for element in prefix.iter().rev() {
        let head = normalize_pattern(element, unions, &element_ctx, cache);
        result = NormalizedPattern::Constructor {
            type_name: type_name.clone(),
            tag: "NonEmptySlice".into(),
            args: vec![head, result],
        };
    }

    result
}

fn normalize_tuple(
    elements: &[Pattern],
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let arity = elements.len();
    let type_name: TypeName = format!("Tuple{}", arity).into();

    register_union(unions, &type_name, || {
        vec![Constructor {
            tag_id: type_name.as_str().into(),
            arity,
        }]
    });

    let element_types = match ctx
        .scrutinee_type
        .as_ref()
        .map(|t| ctx.store.unaliased(t).into_type())
    {
        Some(Type::Tuple(types)) => Some(types),
        _ => None,
    };

    let patterns = elements
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let child = ctx.at_position(element_types.as_ref().and_then(|ts| ts.get(i).cloned()));
            normalize_pattern(e, unions, &child, cache)
        })
        .collect();

    NormalizedPattern::Constructor {
        type_name: type_name.clone(),
        tag: type_name.as_str().into(),
        args: patterns,
    }
}

fn normalize_array(
    prefix: &[Pattern],
    element_type: &Type,
    length: u64,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let type_name = make_type_key(&format!("Array{length}"), slice::from_ref(element_type));

    if length == 0 {
        register_union(unions, &type_name, || {
            vec![Constructor {
                tag_id: "ArrayNil".into(),
                arity: 0,
            }]
        });
        return NormalizedPattern::Constructor {
            type_name,
            tag: "ArrayNil".into(),
            args: vec![],
        };
    }

    register_union(unions, &type_name, || {
        if is_inhabited(element_type, ctx.store, cache) {
            vec![Constructor {
                tag_id: "ArrayCons".into(),
                arity: 2,
            }]
        } else {
            vec![]
        }
    });

    let Some((first, rest)) = prefix.split_first() else {
        return Wildcard;
    };

    let element_ctx = ctx.at_position(Some(element_type.clone()));
    let head = normalize_pattern(first, unions, &element_ctx, cache);
    let tail = normalize_array(rest, element_type, length - 1, unions, ctx, cache);

    NormalizedPattern::Constructor {
        type_name,
        tag: "ArrayCons".into(),
        args: vec![head, tail],
    }
}

fn normalize_boolean(boolean: bool, unions: &mut UnionTable) -> NormalizedPattern {
    let type_name: TypeName = "Bool".into();

    register_union(unions, &type_name, || {
        let make_alt = |b: bool| Constructor {
            tag_id: b.to_string().into(),
            arity: 0,
        };

        vec![make_alt(true), make_alt(false)]
    });

    NormalizedPattern::Constructor {
        type_name,
        tag: boolean.to_string().into(),
        args: vec![],
    }
}
