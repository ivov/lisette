use crate::infer::core::context::InferCtx;
use crate::model::facts::BindingOrigin;
use crate::task::EnvResolve;
use diagnostics::infer;
use syntax::ast::{BindingKind, Pattern, RestPattern, SequencePatternResolution};
use syntax::types::{CompoundKind, Type, TypeKind};

impl InferCtx<'_> {
    pub(super) fn infer_array_pattern(
        &mut self,
        pattern: Pattern,
        length: u64,
        element_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::Slice {
            prefix, rest, span, ..
        } = pattern
        else {
            unreachable!("infer_array_pattern called with non-Slice pattern");
        };
        let inferred_prefix: Vec<_> = prefix
            .into_iter()
            .map(|p| self.infer_pattern_inner(p, element_ty.clone(), kind, false))
            .collect();

        let prefix_count = inferred_prefix.len() as u64;
        let arity_ok = if rest.is_present() {
            prefix_count <= length
        } else {
            prefix_count == length
        };
        if !arity_ok {
            self.sink.push(infer::array_pattern_length_mismatch(
                length,
                inferred_prefix.len(),
                rest.is_present(),
                span,
            ));
        }

        let remaining = length.saturating_sub(inferred_prefix.len() as u64);
        let rest = self.infer_rest_pattern(
            rest,
            &element_ty,
            kind,
            TypeKind::Array {
                length: remaining,
                element: Box::new(element_ty.clone()),
            }
            .into(),
        );

        Pattern::Slice {
            prefix: inferred_prefix,
            rest,
            resolution: SequencePatternResolution::Array {
                element_type: element_ty,
                length,
            },
            span,
        }
    }

    pub(super) fn infer_slice_pattern(
        &mut self,
        pattern: Pattern,
        resolved_ty: Type,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::Slice {
            prefix, rest, span, ..
        } = pattern
        else {
            unreachable!("infer_slice_pattern called with non-Slice pattern");
        };
        let element_ty = match resolved_ty.as_compound() {
            Some((CompoundKind::Slice, args)) if args.len() == 1 => args[0].clone(),
            _ => {
                let element_ty = self.new_type_var();
                let slice_ty = Type::compound(CompoundKind::Slice, vec![element_ty.clone()]);
                self.unify(&expected_ty, &slice_ty, &span);
                element_ty
            }
        };

        let inferred_prefix: Vec<_> = prefix
            .into_iter()
            .map(|p| self.infer_pattern_inner(p, element_ty.clone(), kind, false))
            .collect();

        let rest = self.infer_rest_pattern(
            rest,
            &element_ty,
            kind,
            Type::compound(CompoundKind::Slice, vec![element_ty.clone()]),
        );

        Pattern::Slice {
            prefix: inferred_prefix,
            rest,
            resolution: SequencePatternResolution::Slice {
                element_type: element_ty,
            },
            span,
        }
    }

    fn infer_rest_pattern(
        &mut self,
        rest: RestPattern,
        element_ty: &Type,
        kind: BindingKind,
        rest_ty: Type,
    ) -> RestPattern {
        let RestPattern::Bind { name, span, .. } = rest else {
            return rest;
        };
        if name.starts_with(char::is_uppercase) {
            self.sink.push(infer::uppercase_binding(span, &name));
        }
        let rest_ty = if let TypeKind::Error(reported) =
            element_ty.shallow_resolve_in(&self.env).into_kind()
        {
            Type::error(reported)
        } else {
            rest_ty
        };
        let binding = self.bind_name_in_scope(
            name.to_string(),
            span,
            rest_ty,
            kind,
            BindingOrigin::Name {
                shorthand_field: false,
            },
        );

        RestPattern::Bind {
            name,
            span,
            binding: Some(binding),
        }
    }
}
