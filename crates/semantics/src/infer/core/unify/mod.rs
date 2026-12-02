use crate::task::EnvResolve;
use crate::types::relate;
use Type::{Function, Nominal};
use syntax::ast::Span;
use syntax::program::is_go_import;
use syntax::types::{Bound, ErrorReported, Type};

use crate::infer::core::context::InferCtx;

use crate::types::comparability::BuiltinBound;

mod mismatch_help;

#[derive(Debug, Clone, PartialEq)]
pub enum UnifyError {
    TypeMismatch,
    /// Equal apart from a qualifier difference that would grant permission.
    QualifierMismatch,
    InfiniteType,
    ArityMismatch,
    #[expect(clippy::box_collection)] // Intentional: shrinks Result<(), UnifyError> on hot path
    Multiple(Box<Vec<UnifyError>>),
    AlreadyReported,
}

impl InferCtx<'_> {
    /// Make two types equal. Returns `false` when they do not match.
    ///
    /// - For two concrete types, verifies that they match.
    /// - For two variable types, records that the first equals the second.
    /// - For a concrete and a variable type, records that the variable equals the concrete.
    pub(crate) fn unify(&mut self, t1: &Type, t2: &Type, span: &Span) -> bool {
        match self.try_unify(t1, t2, span) {
            Ok(()) => true,
            Err(UnifyError::AlreadyReported) => false,
            Err(unify_error) => {
                let err = self.unification_diagnostic(t1, t2, span, &unify_error);
                self.sink.push(err);
                false
            }
        }
    }

    pub(crate) fn unify_statement_loop(&mut self, expected_ty: &Type, span: &Span, keyword: &str) {
        let unit_ty = Type::unit();
        if let Err(unify_error) = self.try_unify(expected_ty, &unit_ty, span) {
            if unify_error == UnifyError::AlreadyReported {
                return;
            }
            let expected = expected_ty.resolve_in(&self.env);
            let (types, _) = Type::remove_vars(&[&expected]);
            self.sink.push(diagnostics::infer::loop_produces_no_value(
                span,
                keyword,
                &types[0].to_string(),
            ));
        }
    }

    pub(crate) fn try_unify(
        &mut self,
        t1: &Type,
        t2: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let store = self.store;
        let r1 = self.env.shallow_resolve(t1);
        let r2 = self.env.shallow_resolve(t2);
        let r1_unknown = self.unknown_writability(&r1);
        let r2_unknown = self.unknown_writability(&r2);

        match (&r1, &r2) {
            _ if r1.is_ignored() || r2.is_ignored() || r1.is_uninferred() || r2.is_uninferred() => {
                Ok(())
            }
            _ if r1.is_receiver_placeholder() || r2.is_receiver_placeholder() => Ok(()),
            _ if self.should_unify_refs(&r1, &r2) => self.unify_refs(&r1, &r2, span),

            (Type::Var { id: i1, .. }, Type::Var { id: i2, .. }) if i1 == i2 => Ok(()),

            _ if r1_unknown.is_some() && r2_unknown.is_some() => {
                self.check_qualifier(r1_unknown == Some(true), r2_unknown == Some(true))?;
                Ok(())
            }

            // Shallow resolution above leaves only unbound variables here.
            (Type::Var { id, .. }, other) | (other, Type::Var { id, .. }) => {
                if self.env.occurs(*id, other) {
                    return Err(UnifyError::InfiniteType);
                }
                self.env.bind(*id, other.clone());
                Ok(())
            }

            _ if r1_unknown.is_some() && self.is_inside_invariant_position() => {
                Err(UnifyError::TypeMismatch)
            }
            _ if r1_unknown.is_some() => {
                if r1_unknown == Some(true)
                    && !matches!(r2, Type::Never | Type::Error(_))
                    && !store.unaliased(&r2).into_type().is_writable()
                {
                    Err(UnifyError::QualifierMismatch)
                } else {
                    Ok(())
                }
            }
            _ if r2_unknown.is_some() => Err(UnifyError::TypeMismatch),

            _ if matches!(r2, Type::Never) => Ok(()),
            _ if matches!(r1, Type::Never) => Err(UnifyError::TypeMismatch),

            (Type::Error(reported), _) => {
                self.collapse_vars_to_error(&r2, *reported);
                Ok(())
            }
            (_, Type::Error(reported)) => {
                self.collapse_vars_to_error(&r1, *reported);
                Ok(())
            }

            (Type::Parameter(name1), Type::Parameter(name2)) if name1 == name2 => Ok(()),

            (Type::ImportNamespace(m1), Type::ImportNamespace(m2)) if m1 == m2 => Ok(()),

            (Type::Simple(_), Type::Simple(_)) if relate::identical(store, &r1, &r2) => Ok(()),

            (Nominal { id, .. }, other)
                if other.is_structural_alias_body()
                    && let Some(u) = store.underlying_type(&r1) =>
            {
                if self.newtype_differs_from(id, other) {
                    Err(UnifyError::TypeMismatch)
                } else {
                    self.try_unify(&u, &r2, span)
                }
            }

            (other, Nominal { id, .. })
                if other.is_structural_alias_body()
                    && let Some(u) = store.underlying_type(&r2) =>
            {
                if self.newtype_differs_from(id, other) {
                    Err(UnifyError::TypeMismatch)
                } else {
                    self.try_unify(&r1, &u, span)
                }
            }

            (
                Type::Compound {
                    kind: k1,
                    args: a1,
                    writable: w1,
                },
                Type::Compound {
                    kind: k2,
                    args: a2,
                    writable: w2,
                },
            ) if k1 == k2 && a1.len() == a2.len() => {
                // Compound type arguments are invariant (same rule as generic
                // user types). Track depth so that interface coercion is
                // rejected inside generic positions.
                let a1 = a1.clone();
                let a2 = a2.clone();
                let expected_writable = match self.check_qualifier(*w1, *w2) {
                    Ok(expected_writable) => expected_writable,
                    Err(error) => {
                        let _ = self.in_invariant_position(|this| {
                            this.unify_pairs(a1.iter().zip(a2.iter()), span)
                        });
                        return Err(error);
                    }
                };
                self.in_invariant_position(|this| {
                    this.in_qualifier_invariant(expected_writable, |this| {
                        this.unify_pairs(a1.iter().zip(a2.iter()), span)
                    })
                })
            }

            (Nominal { .. }, Nominal { .. }) => self.unify_constructors(&r1, &r2, span),

            (Function(_), Function(_)) => self.unify_functions(&r1, &r2, span),

            (Type::Tuple(elems1), Type::Tuple(elems2)) => {
                if elems1.len() != elems2.len() {
                    return Err(UnifyError::ArityMismatch);
                }
                let elems1 = elems1.clone();
                let elems2 = elems2.clone();
                self.unify_pairs(elems1.iter().zip(elems2.iter()), span)
            }

            (
                Type::Array {
                    length: length1,
                    element: element1,
                },
                Type::Array {
                    length: length2,
                    element: element2,
                },
            ) => {
                if length1 != length2 {
                    return Err(UnifyError::ArityMismatch);
                }
                let element1 = element1.as_ref().clone();
                let element2 = element2.as_ref().clone();
                self.try_unify(&element1, &element2, span)
            }

            // Bridge the size-erased `prelude.Array` method-host self-type to the
            // real `Type::Array` by unifying the element and ignoring the size.
            (Type::Array { element, .. }, Nominal { id, params, .. })
            | (Nominal { id, params, .. }, Type::Array { element, .. })
                if id.as_str() == "prelude.Array" =>
            {
                let element = element.as_ref().clone();
                match params.first().cloned() {
                    Some(nominal_elem) => self.try_unify(&element, &nominal_elem, span),
                    None => Ok(()),
                }
            }

            (
                interface_ty @ Nominal { .. },
                actual @ (Type::Simple(_) | Type::Compound { .. } | Type::Array { .. }),
            ) => self.try_satisfy_interface(actual, interface_ty, span),

            (Nominal { id, .. }, Function(_))
                if let Some(u) = store.underlying_type(&r1)
                    && !self.newtype_differs_from(id, &r2) =>
            {
                self.try_unify(&u, &r2, span)
            }

            (Function(_), Nominal { id, .. })
                if let Some(u) = store.underlying_type(&r2)
                    && !self.newtype_differs_from(id, &r1) =>
            {
                self.try_unify(&r1, &u, span)
            }

            _ => Err(UnifyError::TypeMismatch),
        }
    }

    fn newtype_differs_from(&self, id: &str, other: &Type) -> bool {
        self.store.is_nominal_defined_type(id)
            && (matches!(other, Type::Simple(_)) || self.is_inside_invariant_position())
    }

    fn should_unify_refs(&self, t1: &Type, t2: &Type) -> bool {
        let either_is_ref = t1.is_ref() || t2.is_ref();
        let both_concrete = !t1.is_variable() && !t2.is_variable();
        let neither_is_interface = !self.store.is_interface(t1) && !self.store.is_interface(t2);
        let neither_is_unknown = !t1.is_unknown() && !t2.is_unknown();
        let neither_is_error = !t1.is_error() && !t2.is_error();
        let neither_is_never = !t1.is_never() && !t2.is_never();
        let neither_is_alias = !self.is_transparent_alias(t1) && !self.is_transparent_alias(t2);

        either_is_ref
            && both_concrete
            && neither_is_interface
            && neither_is_unknown
            && neither_is_error
            && neither_is_never
            && neither_is_alias
    }

    fn unknown_writability(&self, ty: &Type) -> Option<bool> {
        if ty.is_unknown() {
            return Some(ty.is_writable());
        }
        if !self.is_transparent_alias(ty) {
            return None;
        }
        let peeled = self.store.unaliased(ty).into_type();
        peeled.is_unknown().then(|| peeled.is_writable())
    }

    fn is_transparent_alias(&self, ty: &Type) -> bool {
        let Nominal { id, .. } = ty else {
            return false;
        };
        self.store
            .get_definition(id)
            .is_some_and(|definition| definition.is_transparent_type_alias())
    }

    fn unify_refs(&mut self, t1: &Type, t2: &Type, span: &Span) -> Result<(), UnifyError> {
        match (t1.is_ref(), t2.is_ref()) {
            (true, true) => {
                let expected_writable = self.check_qualifier(t1.is_writable(), t2.is_writable())?;
                // One `Ref` layer at a time, so every nested qualifier is compared.
                let (Some(inner1), Some(inner2)) = (t1.inner(), t2.inner()) else {
                    unreachable!("a `Ref` has an inner type")
                };
                self.in_invariant_position(|this| {
                    this.in_qualifier_invariant(expected_writable, |this| {
                        this.try_unify(&inner1, &inner2, span)
                    })
                })
            }
            (true, false) | (false, true) => Err(UnifyError::TypeMismatch),
            (false, false) => unreachable!("unify_refs called without refs"),
        }
    }

    fn collapse_vars_to_error(&mut self, ty: &Type, reported: ErrorReported) {
        let resolved = self.env.shallow_resolve(ty);
        if let Type::Var { id, .. } = resolved {
            self.env.bind(id, Type::Error(reported));
        } else {
            for child in resolved.children() {
                self.collapse_vars_to_error(child, reported);
            }
        }
    }

    fn unify_constructors(&mut self, t1: &Type, t2: &Type, span: &Span) -> Result<(), UnifyError> {
        let store = self.store;
        let (
            Nominal {
                id: symbol1,
                params: params1,
                writable: w1,
            },
            Nominal {
                id: symbol2,
                params: params2,
                writable: w2,
            },
        ) = (t1, t2)
        else {
            unreachable!("unify_constructors called with non-Constructor types")
        };

        if symbol1 != symbol2 {
            let aliases_interface = |ty: &Type| {
                self.is_transparent_alias(ty)
                    && store.is_interface(&store.unaliased(ty).into_type())
            };
            if (aliases_interface(t1) || aliases_interface(t2))
                && self
                    .try_unify(
                        &store.unaliased(t1).into_type(),
                        &store.unaliased(t2).into_type(),
                        span,
                    )
                    .is_ok()
            {
                return Ok(());
            }
            if store.get_interface(symbol2).is_none()
                && !store.is_nominal_defined_type(symbol1.as_str())
                && let Some(underlying) = store.underlying_type(t1)
                && self.try_unify(&underlying, t2, span).is_ok()
            {
                return Ok(());
            }
            if store.get_interface(symbol1).is_none()
                && !store.is_nominal_defined_type(symbol2.as_str())
                && let Some(underlying) = store.underlying_type(t2)
                && self.try_unify(t1, &underlying, span).is_ok()
            {
                return Ok(());
            }
            return self.try_coerce_or_satisfy_interface(t1, t2, span);
        }

        if params1.len() != params2.len() {
            return Err(UnifyError::TypeMismatch);
        }

        let expected_writable = self.check_qualifier(*w1, *w2)?;

        // Generics are invariant: Box<Dog> is not Box<Animal>
        // even if Dog satisfies Animal. Track depth so we reject
        // interface coercion inside generic type params. All generic types
        // are treated uniformly, including prelude types (Option, Result,
        // Slice, Map, Ref).
        //
        // Bail on the first error rather than collecting via `unify_pairs`:
        // continuing past a failed pair would bind subsequent type variables
        // and erase their original names from the diagnostic.
        self.in_invariant_position(|this| {
            this.in_qualifier_invariant(expected_writable, |this| {
                let mut result = Ok(());
                for (p1, p2) in params1.iter().zip(params2) {
                    if let Err(e) = this.try_unify(p1, p2, span) {
                        result = Err(e);
                        break;
                    }
                }
                result
            })
        })
    }

    fn check_qualifier(&self, w1: bool, w2: bool) -> Result<bool, UnifyError> {
        let (expected, actual) = if self.is_qualifier_variance_flipped() {
            (w2, w1)
        } else {
            (w1, w2)
        };
        let compatible = if self.is_qualifier_invariant() {
            expected == actual
        } else {
            actual || !expected
        };
        if compatible {
            Ok(expected)
        } else {
            Err(UnifyError::QualifierMismatch)
        }
    }

    fn try_coerce_or_satisfy_interface(
        &mut self,
        t1: &Type,
        t2: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let store = self.store;
        let (
            Nominal {
                id: symbol1,
                params: params1,
                ..
            },
            Nominal { id: symbol2, .. },
        ) = (t1, t2)
        else {
            unreachable!("try_coerce_or_satisfy_interface called with non-Constructor types")
        };

        if relate::are_go_type_aliases(symbol1, symbol2) {
            return Ok(());
        }

        if self.is_inside_invariant_position() {
            return Err(UnifyError::TypeMismatch);
        }

        // Allow a Go interface value where Option<T> is expected, as an implicit
        // `Some`. The opposite direction would let `None` reach a non-nil slot.
        if symbol1 == "prelude.Option"
            && params1.len() == 1
            && is_go_import(symbol2)
            && store.get_interface(symbol2).is_some()
        {
            return self.try_unify(&params1[0], t2, span);
        }
        self.try_satisfy_interface(t2, t1, span)
    }

    #[expect(
        clippy::map_err_ignore,
        reason = "`conforms_to_interface` already pushed a diagnostic for each violation"
    )]
    fn try_satisfy_interface(
        &mut self,
        actual: &Type,
        interface_ty: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        if self.is_inside_invariant_position() {
            return Err(UnifyError::TypeMismatch);
        }
        if !self.store.is_interface(interface_ty) {
            return Err(UnifyError::TypeMismatch);
        }
        self.conforms_to_interface(actual, interface_ty, span)
            .map_err(|_| UnifyError::AlreadyReported)
    }

    fn unify_pairs<'a>(
        &mut self,
        pairs: impl Iterator<Item = (&'a Type, &'a Type)>,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let mut errors = Vec::new();

        for (t1, t2) in pairs {
            if let Err(e) = self.try_unify(t1, t2, span) {
                errors.push(e);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else if errors.len() == 1 {
            Err(errors
                .into_iter()
                .next()
                .expect("single-element vec has first element"))
        } else if errors
            .iter()
            .all(|error| *error == UnifyError::QualifierMismatch)
        {
            Err(UnifyError::QualifierMismatch)
        } else {
            Err(UnifyError::Multiple(Box::new(errors)))
        }
    }

    fn unify_functions(&mut self, t1: &Type, t2: &Type, span: &Span) -> Result<(), UnifyError> {
        let (Function(f1), Function(f2)) = (t1, t2) else {
            unreachable!("unify_functions called with non-Function types")
        };

        if f1.params.len() != f2.params.len() {
            return Err(UnifyError::ArityMismatch);
        }

        let (params_result, return_type_result) = self.in_invariant_position(|this| {
            let params_result = this.in_flipped_qualifier_variance(|this| {
                this.unify_pairs(
                    f1.params
                        .iter()
                        .zip(&f2.params)
                        .map(|(left, right)| (&left.ty, &right.ty)),
                    span,
                )
            });
            let return_type_result = this.try_unify(&f1.return_type, &f2.return_type, span);
            (params_result, return_type_result)
        });

        for bound in f1.bounds.iter().chain(&f2.bounds) {
            self.check_bound(
                bound,
                span,
                BoundSite::FunctionValue,
                Some(diagnostics::infer::BoundParameterHint {
                    generic: &bound.param_name,
                    parameter: None,
                }),
            );
        }

        if !self.bounds_equivalent(&f1.bounds, &f2.bounds) {
            return Err(UnifyError::TypeMismatch);
        }

        match (params_result, return_type_result) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(e1), Ok(())) => Err(e1),
            (Ok(()), Err(e2)) => Err(e2),
            (Err(UnifyError::QualifierMismatch), Err(UnifyError::QualifierMismatch)) => {
                Err(UnifyError::QualifierMismatch)
            }
            (Err(e1), Err(e2)) => Err(UnifyError::Multiple(Box::new(vec![e1, e2]))),
        }
    }

    fn bounds_equivalent(&self, bounds1: &[Bound], bounds2: &[Bound]) -> bool {
        if bounds1.is_empty() || bounds2.is_empty() {
            return true;
        }

        if bounds1.len() != bounds2.len() {
            return false;
        }

        let matches = |a: &Bound, b: &Bound| {
            a.generic.resolve_in(&self.env) == b.generic.resolve_in(&self.env)
                && a.ty.resolve_in(&self.env) == b.ty.resolve_in(&self.env)
        };

        let all_in = |source: &[Bound], target: &[Bound]| {
            source.iter().all(|s| target.iter().any(|t| matches(s, t)))
        };

        all_in(bounds1, bounds2) && all_in(bounds2, bounds1)
    }

    pub(crate) fn check_bound(
        &mut self,
        bound: &Bound,
        span: &Span,
        site: BoundSite<'_>,
        parameter_hint: Option<diagnostics::infer::BoundParameterHint<'_>>,
    ) {
        let resolved_ty = self.peel_resolved(&bound.generic);
        if resolved_ty.is_variable() {
            match site {
                BoundSite::Call { callee_name } => {
                    self.defer_function_bound(bound, callee_name, true, *span)
                }
                BoundSite::FunctionValue => self.defer_function_bound(bound, None, false, *span),
            }
            return;
        }
        let required = self.peel_resolved(&bound.ty);
        if resolved_ty.contains_error() || required.contains_error() {
            return;
        }
        let checkpoint = self.sink.checkpoint();
        if let Some(builtin) = required
            .get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id)
        {
            let store = self.store;
            self.declarer()
                .check_builtin_bound_argument(store, &resolved_ty, builtin, *span, None);
        } else {
            self.check_concrete_bound_with_hint(&resolved_ty, &required, span, parameter_hint);
        }
        self.sink.drop_reports_repeated_since(checkpoint);
    }
}

#[derive(Clone, Copy)]
pub(crate) enum BoundSite<'a> {
    Call { callee_name: Option<&'a str> },
    FunctionValue,
}

pub(crate) fn contains_type_variable(ty: &Type) -> bool {
    matches!(ty, Type::Var { .. }) || ty.children().into_iter().any(contains_type_variable)
}
