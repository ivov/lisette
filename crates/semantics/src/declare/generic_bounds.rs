use crate::declare::Declarer;
use syntax::ast::{Annotation, Generic, Span};
use syntax::types::{CompoundKind, Type, unqualified_name};

use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::bounds::interface_requires_methods;
use crate::types::bounds::{apply_bounds, bound_implied, type_argument_children};
use crate::types::comparability::BuiltinBound;

#[derive(Clone, Copy)]
enum BoundCheckContext {
    Declaration,
    Value,
}

#[derive(Clone, Copy)]
struct BoundsCheckSite<'a> {
    store: &'a Store,
    own_generics: &'a [Generic],
    declaration_span: Span,
}

impl Declarer<'_> {
    pub(crate) fn resolve_generic_bounds(
        &mut self,
        store: &Store,
        generics: &mut [Generic],
        span: &Span,
    ) {
        for generic in &mut *generics {
            if !generic.bounds_are_resolved() {
                generic.resolve_bounds_with(|bound| {
                    self.register_bound_annotation(store, bound, span)
                });
            }
        }
        self.record_resolved_generic_bounds(generics);
    }

    pub(crate) fn record_resolved_generic_bounds(&mut self, generics: &[Generic]) {
        for generic in generics {
            for bound in generic
                .resolved_bounds()
                .expect("generic bounds were resolved before recording")
            {
                self.record_generic_bound(&generic.name, bound.clone());
            }
        }
    }

    pub(crate) fn ensure_generic_bounds(
        &mut self,
        store: &Store,
        mut generics: Vec<Generic>,
        span: &Span,
    ) -> Vec<Generic> {
        self.resolve_generic_bounds(store, &mut generics, span);
        generics
    }

    fn register_bound_annotation(
        &mut self,
        store: &Store,
        bound: &Annotation,
        span: &Span,
    ) -> Type {
        let resolved = store
            .unaliased(&self.convert_bound_to_type(store, bound, span))
            .into_type();
        if self.is_lis(store) && store.contains_unknown(&resolved) {
            self.sink
                .push(diagnostics::infer::unknown_in_bound_position(
                    bound.get_span(),
                ));
        }
        resolved
    }

    pub(crate) fn check_transitive_generic_bounds(
        &mut self,
        store: &Store,
        own_generics: &[Generic],
        declaration_span: Span,
    ) {
        let site = BoundsCheckSite {
            store,
            own_generics,
            declaration_span,
        };
        for generic in own_generics {
            for bound in generic
                .resolved_bounds()
                .expect("generic bounds were resolved before checking")
            {
                self.check_bound_type(&site, bound, BoundCheckContext::Declaration);
            }
        }
    }

    pub(crate) fn check_value_position_bounds(
        &mut self,
        store: &Store,
        own_generics: &[Generic],
        types: &[(Type, Span)],
    ) {
        let mut seen = rustc_hash::FxHashSet::default();
        for (ty, span) in types {
            if seen.insert(ty.clone()) {
                let site = BoundsCheckSite {
                    store,
                    own_generics,
                    declaration_span: *span,
                };
                self.check_bound_type(&site, ty, BoundCheckContext::Value);
            }
        }
    }

    fn check_bound_type(
        &mut self,
        site: &BoundsCheckSite<'_>,
        ty: &Type,
        context: BoundCheckContext,
    ) {
        if let Type::Nominal { id, params, .. } = ty
            && !params.is_empty()
        {
            self.check_nominal_arguments(site, id, params, context);
        }
        if matches!(context, BoundCheckContext::Declaration)
            && let Type::Compound {
                kind: CompoundKind::Map,
                args,
                ..
            } = ty
            && let Some(key) = args.first()
        {
            self.check_map_key_comparable(site.store, key, site.declaration_span);
        }
        for child in type_argument_children(ty) {
            self.check_bound_type(site, child, context);
        }
    }

    fn check_nominal_arguments(
        &mut self,
        site: &BoundsCheckSite<'_>,
        referenced_id: &str,
        argument_types: &[Type],
        context: BoundCheckContext,
    ) {
        let BoundsCheckSite {
            store,
            own_generics,
            declaration_span,
        } = *site;
        let Some(definition) = store.get_definition(referenced_id) else {
            return;
        };
        let referenced_generics = definition.body.generics().unwrap_or_default();
        for applied in apply_bounds(referenced_generics, argument_types) {
            let required = applied.required;
            if required.get_qualified_id() == Some(referenced_id) || required.contains_error() {
                continue;
            }
            let resolved_required = store.unaliased(&required).into_type();
            if let Some(required_id) = resolved_required.get_qualified_id()
                && store.get_interface(required_id).is_some()
                && !interface_requires_methods(store, required_id)
            {
                continue;
            }
            if matches!(context, BoundCheckContext::Value)
                && resolved_required
                    .get_qualified_id()
                    .and_then(BuiltinBound::from_qualified_id)
                    .is_some()
            {
                continue;
            }
            let argument = store
                .unaliased(&applied.argument.resolve_in(&self.env))
                .into_type();
            if let Type::Parameter(parameter_name) = &argument {
                let Some(parameter_bounds) = self.parameter_bounds(parameter_name, own_generics)
                else {
                    continue;
                };
                if !bound_implied(store, &parameter_bounds, &required) {
                    let span = own_generics
                        .iter()
                        .find(|generic| generic.name == *parameter_name)
                        .map_or(declaration_span, |generic| generic.span);
                    self.sink.push(diagnostics::infer::missing_transitive_bound(
                        parameter_name,
                        &type_bound_display(&required),
                        unqualified_name(referenced_id),
                        span,
                    ));
                }
            } else if let Some(required) = resolved_required
                .get_qualified_id()
                .and_then(BuiltinBound::from_qualified_id)
            {
                self.check_builtin_bound_argument(
                    store,
                    &argument,
                    required,
                    declaration_span,
                    None,
                );
            } else if !argument.contains_error()
                && !store.contains_unknown(&argument)
                && !argument.is_variable()
                && resolved_required
                    .get_qualified_id()
                    .is_some_and(|id| store.get_interface(id).is_some())
            {
                match context {
                    BoundCheckContext::Declaration => self
                        .pending
                        .pre_inference_bound_checks
                        .push((argument, required, declaration_span)),
                    BoundCheckContext::Value => self.pending.post_inference_bound_checks.push((
                        argument,
                        required,
                        declaration_span,
                    )),
                }
            }
        }
    }

    fn parameter_bounds(
        &self,
        parameter_name: &str,
        own_generics: &[Generic],
    ) -> Option<Vec<Type>> {
        if self.scopes.has_type_param(parameter_name) {
            let bounds: Vec<_> = self
                .scopes
                .bounds_on_param(parameter_name)
                .iter()
                .map(|bound| bound.resolve_in(&self.env))
                .collect();
            return (!bounds.iter().any(Type::contains_error)).then_some(bounds);
        }
        let generic = own_generics
            .iter()
            .find(|generic| generic.name == parameter_name)?;
        let bounds = generic.resolved_bounds()?.cloned().collect::<Vec<_>>();
        (!bounds.iter().any(Type::contains_error)).then_some(bounds)
    }
}

fn type_bound_display(ty: &Type) -> String {
    match ty {
        Type::Nominal { id, params, .. } => {
            let name = unqualified_name(id).to_string();
            if params.is_empty() {
                name
            } else {
                let arguments = params
                    .iter()
                    .map(type_bound_display)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{name}<{arguments}>")
            }
        }
        Type::Parameter(name) => name.to_string(),
        other => other.to_string(),
    }
}
