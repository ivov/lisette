use crate::declare::Declarer;
use syntax::ast::{Annotation, Generic, Span};
use syntax::types::{CompoundKind, Type};

use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::task::{BoundMapKey, WrittenTypeArguments};
use crate::types::bounds::children_outside_forall;

impl Declarer<'_> {
    pub(crate) fn convert_generic_bounds(
        &mut self,
        store: &Store,
        generics: &mut [Generic],
        span: &Span,
    ) {
        for generic in &mut *generics {
            if !generic.bounds_are_resolved() {
                generic
                    .resolve_bounds_with(|bound| self.convert_bound_annotation(store, bound, span));
            }
        }
        self.put_generic_bounds_in_scope(generics);
        for generic in &*generics {
            for bound in generic
                .resolved_bounds()
                .expect("generic bounds were resolved before recording")
            {
                self.record_written_types_in(store, bound, generic.span);
            }
        }
    }

    pub(crate) fn put_generic_bounds_in_scope(&mut self, generics: &[Generic]) {
        for generic in generics {
            for bound in generic
                .resolved_bounds()
                .expect("generic bounds were resolved before recording")
            {
                self.put_parameter_bound_in_scope(&generic.name, bound.clone());
            }
        }
    }

    pub(crate) fn with_converted_generic_bounds(
        &mut self,
        store: &Store,
        mut generics: Vec<Generic>,
        span: &Span,
    ) -> Vec<Generic> {
        self.convert_generic_bounds(store, &mut generics, span);
        generics
    }

    pub(crate) fn record_written_type_arguments(
        &mut self,
        definition: &str,
        arguments: &[Type],
        span: Span,
    ) {
        let arguments: Vec<Type> = arguments
            .iter()
            .map(|argument| argument.resolve_in(&self.env))
            .collect();
        let parameter_spans = arguments
            .iter()
            .filter_map(|argument| match argument {
                Type::Parameter(name) => Some((name.clone(), self.scopes.type_param_span(name)?)),
                _ => None,
            })
            .collect();
        let available_bounds = self.visible_parameter_bounds();
        self.pending
            .written_type_arguments
            .push(WrittenTypeArguments {
                definition: definition.into(),
                arguments,
                span,
                available_bounds,
                parameter_spans,
            });
    }

    fn record_written_types_in(&mut self, store: &Store, ty: &Type, span: Span) {
        match ty {
            Type::Nominal { id, params, .. } if !params.is_empty() => {
                self.record_written_type_arguments(id, params, span);
            }
            Type::Compound {
                kind: CompoundKind::Map,
                args,
                ..
            } if let Some(key) = args.first() => {
                let map_key = BoundMapKey {
                    key: key.clone(),
                    span,
                    available_bounds: self.visible_parameter_bounds(),
                    in_typedef_file: self.in_typedef_file(store),
                };
                self.pending.bound_map_keys.push(map_key);
            }
            _ => {}
        }
        for child in children_outside_forall(ty) {
            self.record_written_types_in(store, child, span);
        }
    }

    fn convert_bound_annotation(&mut self, store: &Store, bound: &Annotation, span: &Span) -> Type {
        let resolved = store
            .unaliased(&self.convert_bound_to_type(store, bound, span))
            .into_type();
        if !self.in_typedef_file(store) && store.contains_unknown(&resolved) {
            self.sink
                .push(diagnostics::infer::unknown_in_bound_position(
                    bound.get_span(),
                ));
        }
        resolved
    }
}
