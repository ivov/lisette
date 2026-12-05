use crate::infer::core::context::InferCtx;
use crate::infer::expressions::patterns::clear_bindings;
use crate::model::facts::BindingOrigin;
use crate::task::EnvResolve;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{BindingKind, Pattern, Span, collect_pattern_bindings, expand_or_patterns};
use syntax::types::Type;

struct FirstAlternative {
    bindings: Vec<(String, Span)>,
    binding_types: FxHashMap<String, Type>,
}

fn or_pattern_error_span(
    first_bindings: &[(String, Span)],
    alt_bindings: &[(String, Span)],
    missing_in_alt: &[&str],
    missing_in_first: &[&str],
) -> Option<Span> {
    if let Some(name) = missing_in_alt.first() {
        first_bindings
            .iter()
            .find(|(n, _)| n == *name)
            .map(|(_, s)| *s)
    } else if let Some(name) = missing_in_first.first() {
        alt_bindings
            .iter()
            .find(|(n, _)| n == *name)
            .map(|(_, s)| *s)
    } else {
        None
    }
}

impl InferCtx<'_> {
    pub(super) fn infer_or_pattern(
        &mut self,
        patterns: Vec<Pattern>,
        span: Span,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let first = self.infer_pattern_inner(
            patterns
                .first()
                .cloned()
                .unwrap_or(Pattern::WildCard { span }),
            expected_ty.clone(),
            kind,
            false,
        );

        let bindings = collect_pattern_bindings(&first);
        let binding_types: FxHashMap<String, Type> = bindings
            .iter()
            .filter_map(|(name, _)| {
                self.scopes
                    .lookup_value(name)
                    .map(|ty| (name.clone(), ty.body.clone()))
            })
            .collect();
        let first_alternative = FirstAlternative {
            bindings,
            binding_types,
        };

        let mut inferred = vec![first];
        let mut only_in_later_alternatives: Vec<(String, Span)> = Vec::new();

        for pattern in patterns.iter().skip(1) {
            let (mut alt, only_in_alt) =
                self.infer_or_alternative(pattern, &expected_ty, kind, &first_alternative, span);
            only_in_later_alternatives.extend(only_in_alt);
            self.link_or_pattern_usages(&alt, &first_alternative.bindings);
            clear_bindings(&mut alt);
            inferred.push(alt);
        }

        let mut bound_late: FxHashSet<String> = FxHashSet::default();
        for (name, name_span) in only_in_later_alternatives {
            if bound_late.insert(name.clone()) {
                let reported = self
                    .sink
                    .delay_error("a binding missing from the first alternative has no diagnostic");
                self.bind_name_in_scope(
                    name,
                    name_span,
                    Type::error(reported),
                    kind,
                    BindingOrigin::Name {
                        in_typedef_file: false,
                        shorthand_field: false,
                    },
                );
            }
        }

        Pattern::Or {
            patterns: inferred,
            span,
        }
    }

    fn infer_or_alternative(
        &mut self,
        pattern: &Pattern,
        expected_ty: &Type,
        kind: BindingKind,
        first: &FirstAlternative,
        span: Span,
    ) -> (Pattern, Vec<(String, Span)>) {
        self.with_temporary_bindings(|this| {
            this.with_scope(|this| {
                let alt =
                    this.infer_pattern_inner(pattern.clone(), expected_ty.clone(), kind, false);
                let alt_bindings = collect_pattern_bindings(&alt);
                let names = |bindings: &[(String, Span)]| -> FxHashSet<String> {
                    bindings.iter().map(|(name, _)| name.clone()).collect()
                };
                let only_in_alt = if names(&first.bindings) == names(&alt_bindings) {
                    this.check_or_pattern_binding_types(&alt_bindings, &first.binding_types);
                    Vec::new()
                } else {
                    this.report_or_pattern_mismatch(&first.bindings, &alt_bindings, span)
                };

                (alt, only_in_alt)
            })
        })
    }

    fn report_or_pattern_mismatch(
        &mut self,
        first_bindings: &[(String, Span)],
        alt_bindings: &[(String, Span)],
        span: Span,
    ) -> Vec<(String, Span)> {
        let first_names: FxHashSet<&str> = first_bindings
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let alt_names: FxHashSet<&str> =
            alt_bindings.iter().map(|(name, _)| name.as_str()).collect();
        let missing_in_alt: Vec<&str> = first_names.difference(&alt_names).copied().collect();
        let missing_in_first: Vec<&str> = alt_names.difference(&first_names).copied().collect();
        let error_span = or_pattern_error_span(
            first_bindings,
            alt_bindings,
            &missing_in_alt,
            &missing_in_first,
        );

        self.sink
            .push(diagnostics::infer::or_pattern_binding_mismatch(
                error_span.unwrap_or(span),
                &missing_in_alt,
                &missing_in_first,
            ));
        self.facts.add_pattern_error_span(span);
        alt_bindings
            .iter()
            .filter(|(name, _)| missing_in_first.contains(&name.as_str()))
            .cloned()
            .collect()
    }

    fn link_or_pattern_usages(&mut self, alt: &Pattern, first_bindings: &[(String, Span)]) {
        for expansion in expand_or_patterns(alt, &|_| true) {
            for (name, alt_span) in collect_pattern_bindings(&expansion.pattern) {
                if let Some((_, first_span)) = first_bindings.iter().find(|(n, _)| *n == name) {
                    self.facts.add_usage(alt_span, *first_span);
                }
            }
        }
    }

    fn check_or_pattern_binding_types(
        &mut self,
        alt_bindings: &[(String, Span)],
        first_binding_types: &FxHashMap<String, Type>,
    ) {
        for (name, alt_span) in alt_bindings {
            if let Some(first_ty) = first_binding_types.get(name)
                && let Some(alt_ty) = self.scopes.lookup_value(name)
            {
                let first_resolved = first_ty.resolve_in(&self.env);
                let alt_resolved = alt_ty.body.resolve_in(&self.env);
                if first_resolved != alt_resolved {
                    self.sink.push(diagnostics::infer::or_pattern_type_mismatch(
                        *alt_span,
                        &first_resolved.to_string(),
                        &alt_resolved.to_string(),
                    ));
                }
            }
        }
    }
}
