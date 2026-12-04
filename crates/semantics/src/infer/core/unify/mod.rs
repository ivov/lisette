use crate::task::EnvResolve;
use crate::types::relate;
use Type::{Function, Nominal};
use syntax::ast::Span;
use syntax::constant::ConstantSource;
use syntax::program::is_go_import;
use syntax::types::{Bound, ErrorReported, Type};

use crate::infer::core::context::InferCtx;

use crate::types::comparability::BuiltinBound;

mod mismatch_help;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum UnifyError {
    TypeMismatch,
    WritabilityMismatch,
    InfiniteType,
    ArityMismatch,
    #[expect(
        clippy::box_collection,
        reason = "the box keeps `Result<(), UnifyError>` small on a hot path"
    )]
    Multiple(Box<Vec<UnifyError>>),
    AlreadyReported,
}

impl InferCtx<'_> {
    pub(crate) fn unify(&mut self, expected_ty: &Type, actual_ty: &Type, span: &Span) -> bool {
        match self.try_unify(expected_ty, actual_ty, span) {
            Ok(()) => true,
            Err(UnifyError::AlreadyReported) => false,
            Err(unify_error) => {
                let err = self.unification_diagnostic(expected_ty, actual_ty, span, &unify_error);
                let reported = self.sink.report(err);
                if unify_error == UnifyError::InfiniteType {
                    self.close_with_error(expected_ty, reported);
                    self.close_with_error(actual_ty, reported);
                }
                false
            }
        }
    }

    pub(crate) fn close_with_error(&mut self, ty: &Type, reported: ErrorReported) {
        let mut open = Vec::new();
        ty.resolve_in(&self.env).collect_variables(&mut open);
        for id in open {
            if let Type::Var { .. } = self.env.shallow_resolve(&Type::Var { id, hint: None }) {
                self.env.bind(id, Type::Error(reported));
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
        expected_ty: &Type,
        actual_ty: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let store = self.store;
        let r1 = self.env.shallow_resolve(expected_ty);
        let r2 = self.env.shallow_resolve(actual_ty);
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
                self.check_writability(r1_unknown == Some(true), r2_unknown == Some(true))?;
                Ok(())
            }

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
                    Err(UnifyError::WritabilityMismatch)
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

            _ => self.unify_concrete_types(&r1, &r2, span),
        }
    }

    fn unify_concrete_types(
        &mut self,
        r1: &Type,
        r2: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let store = self.store;
        match (r1, r2) {
            (Type::Parameter(name1), Type::Parameter(name2)) if name1 == name2 => Ok(()),

            (Type::ImportNamespace(m1), Type::ImportNamespace(m2)) if m1 == m2 => Ok(()),

            (Type::Simple(_), Type::Simple(_)) if relate::identical(store, r1, r2) => Ok(()),

            (Nominal { id, .. }, other)
                if other.is_structural_alias_body()
                    && let Some(u) = store.underlying_type(r1) =>
            {
                if self.newtype_differs_from(id, other) {
                    Err(UnifyError::TypeMismatch)
                } else {
                    self.try_unify(&u, r2, span)
                }
            }

            (other, Nominal { id, .. })
                if other.is_structural_alias_body()
                    && let Some(u) = store.underlying_type(r2) =>
            {
                if self.newtype_differs_from(id, other) {
                    Err(UnifyError::TypeMismatch)
                } else {
                    self.try_unify(r1, &u, span)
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
                self.unify_compound_args(a1, *w1, a2, *w2, span)
            }

            (Nominal { .. }, Nominal { .. }) => self.unify_nominals(r1, r2, span),

            (Function(_), Function(_)) => self.unify_functions(r1, r2, span),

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
                if let Some(u) = store.underlying_type(r1)
                    && !self.newtype_differs_from(id, r2) =>
            {
                self.try_unify(&u, r2, span)
            }

            (Function(_), Nominal { id, .. })
                if let Some(u) = store.underlying_type(r2)
                    && !self.newtype_differs_from(id, r1) =>
            {
                self.try_unify(r1, &u, span)
            }

            _ => Err(UnifyError::TypeMismatch),
        }
    }

    fn unify_compound_args(
        &mut self,
        a1: &[Type],
        w1: bool,
        a2: &[Type],
        w2: bool,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let expected_writable = match self.check_writability(w1, w2) {
            Ok(expected_writable) => expected_writable,
            Err(error) => {
                let _ = self
                    .in_invariant_position(|this| this.unify_pairs(a1.iter().zip(a2.iter()), span));
                return Err(error);
            }
        };

        self.in_invariant_position(|this| {
            this.in_writability_invariant(expected_writable, |this| {
                this.unify_pairs(a1.iter().zip(a2.iter()), span)
            })
        })
    }

    fn newtype_differs_from(&self, id: &str, other: &Type) -> bool {
        self.store.is_newtype(id)
            && (matches!(other, Type::Simple(_)) || self.is_inside_invariant_position())
    }

    fn should_unify_refs(&self, expected_ty: &Type, actual_ty: &Type) -> bool {
        let either_is_ref =
            self.store.unaliased(expected_ty).is_ref() || self.store.unaliased(actual_ty).is_ref();
        let both_concrete = !expected_ty.is_variable() && !actual_ty.is_variable();
        let neither_is_interface =
            !self.store.is_interface(expected_ty) && !self.store.is_interface(actual_ty);
        let neither_is_unknown = !expected_ty.is_unknown() && !actual_ty.is_unknown();
        let neither_is_error = !expected_ty.is_error() && !actual_ty.is_error();
        let neither_is_never = !expected_ty.is_never() && !actual_ty.is_never();
        let neither_is_alias =
            !self.is_transparent_alias(expected_ty) && !self.is_transparent_alias(actual_ty);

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

    fn unify_refs(
        &mut self,
        expected_ty: &Type,
        actual_ty: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        match (
            self.store.unaliased(expected_ty).is_ref(),
            self.store.unaliased(actual_ty).is_ref(),
        ) {
            (true, true) => {
                let expected_writable =
                    self.check_writability(expected_ty.is_writable(), actual_ty.is_writable())?;
                let (Some(inner1), Some(inner2)) = (expected_ty.inner(), actual_ty.inner()) else {
                    unreachable!("a `Ref` has an inner type")
                };
                self.in_invariant_position(|this| {
                    this.in_writability_invariant(expected_writable, |this| {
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

    fn unify_nominals(
        &mut self,
        expected_ty: &Type,
        actual_ty: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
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
        ) = (expected_ty, actual_ty)
        else {
            unreachable!("unify_nominals called with non-nominal types")
        };

        if symbol1 != symbol2 {
            let aliases_interface =
                |ty: &Type| self.is_transparent_alias(ty) && store.interface_of(ty).is_some();
            if (aliases_interface(expected_ty) || aliases_interface(actual_ty))
                && self
                    .try_unify(
                        &store.unaliased(expected_ty).into_type(),
                        &store.unaliased(actual_ty).into_type(),
                        span,
                    )
                    .is_ok()
            {
                return Ok(());
            }
            if store.get_interface(symbol2).is_none()
                && !store.is_newtype(symbol1.as_str())
                && let Some(underlying) = store.underlying_type(expected_ty)
                && self.try_unify(&underlying, actual_ty, span).is_ok()
            {
                return Ok(());
            }
            if store.get_interface(symbol1).is_none()
                && !store.is_newtype(symbol2.as_str())
                && let Some(underlying) = store.underlying_type(actual_ty)
                && self.try_unify(expected_ty, &underlying, span).is_ok()
            {
                return Ok(());
            }
            let result = self.try_coerce_or_satisfy_interface(expected_ty, actual_ty, span);
            if matches!(result, Err(UnifyError::TypeMismatch))
                && (self.is_transparent_alias(expected_ty) || self.is_transparent_alias(actual_ty))
            {
                self.try_unify(
                    &store.unaliased(expected_ty).into_type(),
                    &store.unaliased(actual_ty).into_type(),
                    span,
                )?;
            }
            return result;
        }

        if params1.len() != params2.len() {
            return Err(UnifyError::TypeMismatch);
        }

        let expected_writable = self.check_writability(*w1, *w2)?;

        self.in_invariant_position(|this| {
            this.in_writability_invariant(expected_writable, |this| {
                params1
                    .iter()
                    .zip(params2)
                    .try_for_each(|(p1, p2)| this.try_unify(p1, p2, span))
            })
        })
    }

    fn check_writability(&self, w1: bool, w2: bool) -> Result<bool, UnifyError> {
        let (expected, actual) = if self.is_qualifier_variance_flipped() {
            (w2, w1)
        } else {
            (w1, w2)
        };
        let compatible = if self.is_writability_invariant() {
            expected == actual
        } else {
            actual || !expected
        };
        if compatible {
            Ok(expected)
        } else {
            Err(UnifyError::WritabilityMismatch)
        }
    }

    fn try_coerce_or_satisfy_interface(
        &mut self,
        expected_ty: &Type,
        actual_ty: &Type,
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
        ) = (expected_ty, actual_ty)
        else {
            unreachable!("try_coerce_or_satisfy_interface called with non-nominal types")
        };

        if relate::are_go_type_aliases(symbol1, symbol2) {
            return Ok(());
        }

        if self.is_inside_invariant_position() {
            return Err(UnifyError::TypeMismatch);
        }

        if symbol1 == "prelude.Option"
            && params1.len() == 1
            && is_go_import(symbol2)
            && store.get_interface(symbol2).is_some()
        {
            return self.try_unify(&params1[0], actual_ty, span);
        }
        self.try_satisfy_interface(actual_ty, expected_ty, span)
    }

    #[expect(
        clippy::map_err_ignore,
        reason = "`check_conformance` already pushed a diagnostic for each violation"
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
        self.check_conformance(actual, interface_ty, span)
            .map_err(|_| UnifyError::AlreadyReported)
    }

    fn unify_pairs<'a>(
        &mut self,
        pairs: impl Iterator<Item = (&'a Type, &'a Type)>,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let mut errors = Vec::new();

        for (expected_ty, actual_ty) in pairs {
            if let Err(e) = self.try_unify(expected_ty, actual_ty, span) {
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
            .all(|error| *error == UnifyError::WritabilityMismatch)
        {
            Err(UnifyError::WritabilityMismatch)
        } else {
            Err(UnifyError::Multiple(Box::new(errors)))
        }
    }

    fn unify_functions(
        &mut self,
        expected_ty: &Type,
        actual_ty: &Type,
        span: &Span,
    ) -> Result<(), UnifyError> {
        let (Function(f1), Function(f2)) = (expected_ty, actual_ty) else {
            unreachable!("unify_functions called with non-Function types")
        };

        if f1.params.len() != f2.params.len() {
            return Err(UnifyError::ArityMismatch);
        }

        let (params_result, return_type_result) = self.in_invariant_position(|this| {
            let params_result = this.in_flipped_writability_variance(|this| {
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
            (Err(UnifyError::WritabilityMismatch), Err(UnifyError::WritabilityMismatch)) => {
                Err(UnifyError::WritabilityMismatch)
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
        let resolved_ty = self.unaliased_resolved(&bound.generic).into_type();
        if resolved_ty.is_variable() {
            match site {
                BoundSite::Call { callee_name } => {
                    self.record_function_bound_obligation(bound, callee_name, true, *span)
                }
                BoundSite::FunctionValue => {
                    self.record_function_bound_obligation(bound, None, false, *span)
                }
            }
            return;
        }
        let required = self.unaliased_resolved(&bound.ty).into_type();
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
