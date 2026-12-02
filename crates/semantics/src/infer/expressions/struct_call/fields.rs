use crate::infer::core::context::InferCtx;
use crate::infer::expressions::struct_call::LiteralFields;
use crate::task::EnvResolve;
use crate::types::zero;
use crate::types::zero::{MapZero, NoZero, NoZeroReason};
use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{Span, StructFieldAssignment};
use syntax::types::{SubstitutionMap, Type, substitute};

pub(super) fn index_by_name<'a, T>(
    items: &'a [T],
    name: impl Fn(&'a T) -> &'a str,
) -> FxHashMap<&'a str, &'a T> {
    let mut by_name = FxHashMap::default();
    for item in items {
        by_name.entry(name(item)).or_insert(item);
    }
    by_name
}

impl InferCtx<'_> {
    pub(super) fn infer_literal_fields<'a, DeclaredFieldType>(
        &mut self,
        ctx: LiteralFields<'_, impl Iterator<Item = (&'a EcoString, &'a Type)> + Clone>,
        mut declared_field_type: DeclaredFieldType,
    ) -> (Vec<StructFieldAssignment>, FxHashSet<EcoString>)
    where
        DeclaredFieldType: FnMut(&mut Self, &StructFieldAssignment) -> Option<&'a Type>,
    {
        let mut matched = FxHashSet::default();
        let mut unknown_fields: Vec<EcoString> = vec![];
        let new_assignments: Vec<StructFieldAssignment> = ctx
            .field_assignments
            .iter()
            .map(|field| {
                let field_ty = match declared_field_type(self, field) {
                    Some(def_ty) => {
                        matched.insert(field.name.clone());
                        substitute(&self.component_expected_type(def_ty, &field.value), ctx.map)
                    }
                    None => {
                        let available: Vec<String> =
                            ctx.all_fields.clone().map(|(n, _)| n.to_string()).collect();
                        unknown_fields.push(field.name.clone());
                        self.sink.push(diagnostics::infer::member_not_found(
                            ctx.target_ty,
                            &field.name,
                            ctx.span,
                            Some(&available),
                            None,
                            false,
                        ));
                        self.new_type_var()
                    }
                };
                let new_value = self
                    .with_value_context(|s| s.infer_expression((*field.value).clone(), &field_ty));
                StructFieldAssignment {
                    name: field.name.clone(),
                    name_span: field.name_span,
                    value: Box::new(new_value),
                }
            })
            .collect();

        if ctx.spread.is_none() {
            let mut missing: Vec<String> = ctx
                .all_fields
                .clone()
                .filter(|(n, _)| !matched.contains(n.as_str()))
                .map(|(n, _)| n.to_string())
                .collect();
            if !unknown_fields.is_empty() {
                let all_field_names: Vec<String> =
                    ctx.all_fields.clone().map(|(n, _)| n.to_string()).collect();
                for unknown in &unknown_fields {
                    if let Some(suggested) =
                        diagnostics::infer::find_similar_name(unknown, &all_field_names)
                        && let Some(position) = missing.iter().position(|f| f == &suggested)
                    {
                        missing.remove(position);
                    }
                }
            }
            if !missing.is_empty() {
                missing.sort();
                self.sink.push(diagnostics::infer::struct_missing_fields(
                    ctx.owner_name,
                    &missing,
                    ctx.span,
                ));
            }
        }

        (new_assignments, matched)
    }

    pub(super) fn check_autofill_fields<'a>(
        &mut self,
        owner_name: &str,
        fields: impl Iterator<Item = (&'a EcoString, &'a Type)>,
        matched_fields: &FxHashSet<EcoString>,
        map: &SubstitutionMap,
        spread_span: Span,
    ) {
        let from_package = self.cursor.package_id().to_string();
        for (name, ty) in fields {
            if matched_fields.contains(name.as_str()) {
                continue;
            }
            let resolved = substitute(ty, map).resolve_in(&self.env);
            let Err(no_zero) = self.has_zero(&resolved, &from_package, MapZero::Built) else {
                continue;
            };
            let chain: Vec<&str> = no_zero.chain.iter().map(EcoString::as_str).collect();
            let cause = match &no_zero.reason {
                NoZeroReason::PrivateField {
                    struct_name,
                    field,
                    owning_package,
                } => diagnostics::infer::FieldNoZeroCause::PrivateField {
                    struct_name,
                    field,
                    owning_package,
                },
                NoZeroReason::HiddenGoState { go_type } => {
                    diagnostics::infer::FieldNoZeroCause::HiddenGoState { go_type }
                }
                NoZeroReason::EnumWithoutDefault => {
                    diagnostics::infer::FieldNoZeroCause::EnumWithoutDefault
                }
                NoZeroReason::TypeParameterNotZeroable => {
                    diagnostics::infer::FieldNoZeroCause::TypeParameterNotZeroable
                }
                NoZeroReason::NoZeroForType | NoZeroReason::NilMap => {
                    diagnostics::infer::FieldNoZeroCause::Type
                }
            };
            self.sink.push(diagnostics::infer::field_no_zero(
                owner_name,
                name,
                &no_zero.leaf_ty,
                &chain,
                cause,
                spread_span,
            ));
        }
    }

    pub(crate) fn has_zero(
        &self,
        ty: &Type,
        from_package: &str,
        map_zero: MapZero,
    ) -> Result<(), NoZero> {
        let store = self.store;
        let param_bounds = self.visible_parameter_bounds();
        zero::has_zero_in_scope(store, ty, from_package, map_zero, &param_bounds)
    }
}
