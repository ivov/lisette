mod position;

use crate::model::store::Store;
use position::{Position, ValueContext};
use std::slice;
use syntax::ast::{
    ConstructorPatternResolution, Literal, MatchArm, Pattern, RecordPatternResolution,
    SequencePatternResolution, StructFieldPattern, expand_or_patterns,
};
use syntax::program::{DefinitionBody, PatternPositions, constructor_fields};
use syntax::types::{Type, TypeKind, unqualified_name};

use super::normalized_pattern::NormalizedPattern::Wildcard;
use super::normalized_pattern::{
    Constructor, INTERFACE_UNKNOWN_TAG, NormalizedPattern, Row, TagId, TypeName, UnionTable,
};
use crate::types::inhabitance::{
    InhabitanceCache, is_inhabited, is_struct_inhabited, is_variant_inhabited,
};

fn type_name_with_args(name: &str, type_args: &[Type]) -> TypeName {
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

pub(super) struct NormalizationContext<'a> {
    store: &'a Store,
    positions: &'a PatternPositions,
    pattern_ty: Option<Type>,
}

impl<'a> NormalizationContext<'a> {
    pub(super) fn new(
        store: &'a Store,
        positions: &'a PatternPositions,
        scrutinee_ty: Type,
    ) -> Self {
        Self {
            store,
            positions,
            pattern_ty: Some(scrutinee_ty),
        }
    }

    fn with_pattern_ty(&self, pattern_ty: Option<Type>) -> NormalizationContext<'a> {
        NormalizationContext {
            store: self.store,
            positions: self.positions,
            pattern_ty,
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
        } => type_name_with_args("Slice", slice::from_ref(element_type)).to_string(),
        pattern => match pattern.get_type() {
            Some(ty) => {
                let ty = ty;
                match ty.kind() {
                    TypeKind::Nominal { id, params, .. } => {
                        type_name_with_args(id, params).to_string()
                    }
                    _ => ty.to_string(),
                }
            }
            None => return Wildcard,
        },
    };

    let TypeKind::Nominal { id, params, .. } = interface.kind() else {
        unreachable!("an interface position has a nominal type")
    };
    let interface_type_name = type_name_with_args(id, params);
    let implementer_ty = pattern.get_type();
    let inner = if implementer_ty
        .as_ref()
        .is_some_and(|ty| ctx.store.is_interface(ty))
    {
        Wildcard
    } else {
        let implementer_ctx = ctx.with_pattern_ty(implementer_ty);
        normalize_value_pattern(pattern, unions, &implementer_ctx.value_context(), cache)
    };
    let tag: TagId = match &inner {
        NormalizedPattern::Constructor { type_name, .. } => type_name.as_str().into(),
        _ => implementer.into(),
    };

    let union = unions
        .entry(interface_type_name.clone())
        .or_insert_with(|| {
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
        type_name: interface_type_name,
        tag,
        args: vec![inner],
    }
}

pub(super) fn normalize_arm(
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

pub(super) fn normalize_pattern(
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
    match ctx.position(pattern) {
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
            NormalizedPattern::UnevaluatedConst(qualified_name.to_string())
        }
        ConstructorPatternResolution::ConstValue { value, .. } => match value {
            Literal::Boolean(b) => normalize_boolean(*b, unions),
            literal => NormalizedPattern::Literal(literal.clone()),
        },
        ConstructorPatternResolution::EnumVariant {
            enum_name,
            variant_name,
        } => {
            let Some(resolved_fields) =
                constructor_fields(enum_name, Some(variant_name), ty, |id| {
                    ctx.store.get_definition(id)
                })
            else {
                return Wildcard;
            };
            let type_args = resolved_fields.type_args;
            let definition_body = &resolved_fields.definition.body;
            let field_types: Vec<Type> = resolved_fields
                .fields
                .into_iter()
                .map(|field| field.ty)
                .collect();
            let patterns: Vec<NormalizedPattern> = fields
                .iter()
                .enumerate()
                .map(|(index, field_pattern)| {
                    let child = ctx.with_pattern_ty(field_types.get(index).cloned());
                    normalize_pattern(field_pattern, unions, &child, cache)
                })
                .collect();

            let mut patterns = patterns;
            if rest && patterns.len() < field_types.len() {
                patterns.resize(field_types.len(), Wildcard);
            }

            let type_name = type_name_with_args(enum_name, &type_args);

            let is_struct_def = matches!(definition_body, DefinitionBody::Struct { .. });
            let tag = if is_struct_def {
                enum_name.to_string()
            } else {
                format!("{}.{}", enum_name, unqualified_name(variant_name))
            };

            insert_union_if_absent(unions, &type_name, || match definition_body {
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
                } if is_struct_inhabited(struct_fields, &type_args, generics, ctx.store, cache) => {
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
            let Some(resolved_fields) =
                constructor_fields(enum_name, Some(variant_name), ty, |id| {
                    ctx.store.get_definition(id)
                })
            else {
                return Wildcard;
            };
            let DefinitionBody::Enum { variants, .. } = &resolved_fields.definition.body else {
                return Wildcard;
            };
            let generics = resolved_fields.generics;
            let type_args = resolved_fields.type_args;
            let patterns = resolved_fields
                .fields
                .into_iter()
                .map(|field| {
                    field_pattern_or_wildcard(fields, field.name, field.ty, unions, ctx, cache)
                })
                .collect();

            let type_name = type_name_with_args(enum_name, &type_args);

            insert_union_if_absent(unions, &type_name, || {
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
            let Some(resolved_fields) =
                constructor_fields(struct_name, None, ty, |id| ctx.store.get_definition(id))
            else {
                return Wildcard;
            };
            let DefinitionBody::Struct {
                fields: struct_fields,
                ..
            } = &resolved_fields.definition.body
            else {
                return Wildcard;
            };
            let generics = resolved_fields.generics;
            let type_args = resolved_fields.type_args;
            let patterns: Vec<NormalizedPattern> = resolved_fields
                .fields
                .into_iter()
                .map(|field| {
                    field_pattern_or_wildcard(fields, field.name, field.ty, unions, ctx, cache)
                })
                .collect();

            let type_name = type_name_with_args(struct_name, &type_args);

            insert_union_if_absent(unions, &type_name, || {
                if is_struct_inhabited(struct_fields, &type_args, generics, ctx.store, cache) {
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
    field_ty: Type,
    unions: &mut UnionTable,
    ctx: &NormalizationContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    written_fields
        .iter()
        .find_map(|field| {
            if field.name == field_name {
                let child = ctx.with_pattern_ty(Some(field_ty.clone()));
                Some(normalize_pattern(&field.value, unions, &child, cache))
            } else {
                None
            }
        })
        .unwrap_or(Wildcard)
}

fn insert_union_if_absent(
    unions: &mut UnionTable,
    type_name: &TypeName,
    constructors: impl FnOnce() -> Vec<Constructor>,
) {
    if unions.get(type_name).is_none() {
        unions.insert(type_name.clone(), constructors().into());
    }
}

fn normalize_slice(
    prefix: &[Pattern],
    has_rest: bool,
    element_ty: &Type,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let type_name = type_name_with_args("Slice", slice::from_ref(element_ty));
    insert_union_if_absent(unions, &type_name, || {
        let mut constructors = vec![Constructor {
            tag_id: "EmptySlice".into(),
            arity: 0,
        }];

        if is_inhabited(element_ty, ctx.store, cache) {
            constructors.push(Constructor {
                tag_id: "NonEmptySlice".into(),
                arity: 2,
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

    let element_ctx = ctx.with_pattern_ty(Some(element_ty.clone()));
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

    insert_union_if_absent(unions, &type_name, || {
        vec![Constructor {
            tag_id: type_name.as_str().into(),
            arity,
        }]
    });

    let element_types = match ctx.pattern_ty.as_ref().map(|ty| ty.clone().into_kind()) {
        Some(TypeKind::Tuple(types)) => Some(types),
        _ => None,
    };

    let patterns = elements
        .iter()
        .enumerate()
        .map(|(index, element)| {
            let child = ctx.with_pattern_ty(
                element_types
                    .as_ref()
                    .and_then(|tys| tys.get(index).cloned()),
            );
            normalize_pattern(element, unions, &child, cache)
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
    element_ty: &Type,
    length: u64,
    unions: &mut UnionTable,
    ctx: &ValueContext,
    cache: &mut InhabitanceCache,
) -> NormalizedPattern {
    let type_name = type_name_with_args(&format!("Array{length}"), slice::from_ref(element_ty));

    if length == 0 {
        insert_union_if_absent(unions, &type_name, || {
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

    insert_union_if_absent(unions, &type_name, || {
        if is_inhabited(element_ty, ctx.store, cache) {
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

    let element_ctx = ctx.with_pattern_ty(Some(element_ty.clone()));
    let head = normalize_pattern(first, unions, &element_ctx, cache);
    let tail = normalize_array(rest, element_ty, length - 1, unions, ctx, cache);

    NormalizedPattern::Constructor {
        type_name,
        tag: "ArrayCons".into(),
        args: vec![head, tail],
    }
}

fn normalize_boolean(boolean: bool, unions: &mut UnionTable) -> NormalizedPattern {
    let type_name: TypeName = "Bool".into();

    insert_union_if_absent(unions, &type_name, || {
        let bool_constructor = |b: bool| Constructor {
            tag_id: b.to_string().into(),
            arity: 0,
        };

        vec![bool_constructor(true), bool_constructor(false)]
    });

    NormalizedPattern::Constructor {
        type_name,
        tag: boolean.to_string().into(),
        args: vec![],
    }
}
