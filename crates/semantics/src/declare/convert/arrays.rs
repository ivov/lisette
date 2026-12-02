use crate::declare::Declarer;
use crate::declare::convert::ConvertMode;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::task::state::PendingArraySizeCheck;
use std::mem;
use syntax::ast::{Annotation, Span};
use syntax::program::{ConstantValue, PRELUDE_PACKAGE_ID};
use syntax::types::{SimpleKind, Symbol, Type};

enum ArraySizeError {
    NotInteger,
    Negative,
    TooLarge,
}

impl ArraySizeError {
    fn into_diagnostic(self, name: &str, value: u64, span: Span) -> diagnostics::LisetteDiagnostic {
        match self {
            Self::NotInteger => diagnostics::infer::array_size_not_integer_constant(name, span),
            Self::Negative => diagnostics::infer::array_size_negative_constant(name, span),
            Self::TooLarge => diagnostics::infer::array_size_too_large(value, span),
        }
    }
}

fn constant_size_of(kind: SimpleKind, value: u64) -> Result<u64, ArraySizeError> {
    if kind.integer_range().is_none() {
        return Err(ArraySizeError::NotInteger);
    }
    // Past `i64::MAX` a signed constant is a wrapped negative, not a huge size.
    if value > i64::MAX as u64 {
        return Err(if kind.is_signed_int() {
            ArraySizeError::Negative
        } else {
            ArraySizeError::TooLarge
        });
    }
    Ok(value)
}

impl Declarer<'_> {
    pub(super) fn convert_array_annotation(
        &mut self,
        store: &Store,
        params: &[Annotation],
        annotation_span: Span,
        span: &Span,
        mode: ConvertMode,
    ) -> Type {
        if params.len() == 1 && self.cursor.package_id() == PRELUDE_PACKAGE_ID {
            let element = self.convert_to_type_mode(store, &params[0], span, mode.nested());
            return Type::Nominal {
                id: Symbol::from_parts(PRELUDE_PACKAGE_ID, "Array"),
                params: vec![element].into(),
                writable: false,
            };
        }

        if params.len() != 2 {
            let reported = self.sink.report(diagnostics::infer::array_type_arity(
                params.len(),
                annotation_span,
            ));
            for param in params {
                let _ = self.convert_to_type_mode(store, param, span, mode.nested());
            }
            return Type::Error(reported);
        }

        let element = self.convert_to_type_mode(store, &params[0], span, mode.nested());
        if let Some(reported) = element.reported_error() {
            return Type::Error(reported);
        }

        match self.resolve_array_size(store, &params[1]) {
            Some(length) => Type::Array {
                length,
                element: Box::new(element),
            },
            None => Type::Error(
                self.sink
                    .delay_error("an array size was rejected without a diagnostic"),
            ),
        }
    }

    pub(crate) fn resolve_array_size(
        &mut self,
        store: &Store,
        annotation: &Annotation,
    ) -> Option<u64> {
        let span = annotation.get_span();
        match annotation {
            Annotation::Constant { value, .. } => self
                .check_array_size_in_bounds(*value, span)
                .then_some(*value),
            Annotation::Constructor { name, params, .. }
                if params.is_empty() && !self.scopes.has_type_param(name) =>
            {
                self.resolve_named_array_size(store, name, span)
            }
            _ => {
                self.sink
                    .push(diagnostics::infer::array_size_not_literal(span));
                None
            }
        }
    }

    fn resolve_named_array_size(&mut self, store: &Store, name: &str, span: Span) -> Option<u64> {
        if self.scopes.lookup_value(name).is_some() {
            self.sink.push(if self.scopes.lookup_const(name) {
                diagnostics::infer::array_size_local_constant(name, span)
            } else {
                diagnostics::infer::array_size_not_constant(name, span)
            });
            return None;
        }

        let Some(qualified_name) = self.lookup_qualified_name(store, name) else {
            let error = self
                .unsupported_go_name_error(store, name, span)
                .unwrap_or_else(|| diagnostics::infer::array_size_unknown_constant(name, span));
            self.sink.push(error);
            return None;
        };
        let Some(definition) = store.get_definition(&qualified_name) else {
            self.sink
                .push(diagnostics::infer::array_size_unknown_constant(name, span));
            return None;
        };
        if !definition.is_const() {
            self.sink.push(if definition.is_value(&qualified_name) {
                diagnostics::infer::array_size_not_constant(name, span)
            } else {
                // A type in size position, as in `Array<int, int>`.
                diagnostics::infer::array_size_not_literal(span)
            });
            return None;
        }
        self.track_name_usage(store, &qualified_name, &span, name.len() as u32);

        let Some(literal) = definition.const_value() else {
            self.sink
                .push(diagnostics::infer::array_size_computed_constant(name, span));
            return None;
        };
        let ConstantValue::Integer { value, .. } = literal else {
            self.sink
                .push(diagnostics::infer::array_size_not_integer_constant(
                    name, span,
                ));
            return None;
        };
        let value = *value;

        // A type alias holding an array can read a constant before that constant's
        // own type name resolves, so settle those after registration instead.
        let Some(kind) = store.underlying_simple_kind(&definition.ty.resolve_in(&self.env)) else {
            self.pending.array_size_checks.push(PendingArraySizeCheck {
                qualified_name: qualified_name.to_string(),
                name: name.into(),
                span,
            });
            return (value <= i64::MAX as u64).then_some(value);
        };

        match constant_size_of(kind, value) {
            Ok(length) => Some(length),
            Err(error) => {
                self.sink.push(error.into_diagnostic(name, value, span));
                None
            }
        }
    }

    /// Settles the size constants whose type had not resolved at conversion time.
    pub(crate) fn check_pending_array_size_checks(&mut self, store: &Store) {
        let mut seen = rustc_hash::FxHashSet::default();
        for pending in mem::take(&mut self.pending.array_size_checks) {
            if !seen.insert((pending.span, pending.qualified_name.clone())) {
                continue;
            }
            let Some(definition) = store.get_definition(&pending.qualified_name) else {
                continue;
            };
            let Some(ConstantValue::Integer { value, .. }) = definition.const_value() else {
                continue;
            };
            let outcome = store
                .underlying_simple_kind(&definition.ty.resolve_in(&self.env))
                .map_or(Err(ArraySizeError::NotInteger), |kind| {
                    constant_size_of(kind, *value)
                });
            if let Err(error) = outcome {
                self.sink
                    .push(error.into_diagnostic(&pending.name, *value, pending.span));
            }
        }
    }

    pub(crate) fn check_array_size_in_bounds(&mut self, value: u64, span: Span) -> bool {
        if value > i64::MAX as u64 {
            self.sink
                .push(diagnostics::infer::array_size_too_large(value, span));
            false
        } else {
            true
        }
    }
}
