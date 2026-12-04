use crate::infer::core::context::InferCtx;
use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::infer::core::unify::UnifyError;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::relate::identical;
use Type::{Function, Nominal};
use diagnostics::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::{Bound, Type, Unaliased};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClosureAdapter {
    Widens,
    Narrows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WideningContainer {
    Slice,
    Option,
    Result,
    Partial,
    Map,
}

#[derive(Debug, Clone, Copy)]
enum Widening {
    Elements,
    Value,
    Error,
    Entries,
}

impl WideningContainer {
    fn of(store: &Store, ty: &Type) -> Option<Self> {
        let ty = store.unaliased(ty);
        if ty.is_slice() {
            Some(Self::Slice)
        } else if ty.is_option() {
            Some(Self::Option)
        } else if ty.is_result() {
            Some(Self::Result)
        } else if ty.is_partial() {
            Some(Self::Partial)
        } else if ty.is_map() {
            Some(Self::Map)
        } else {
            None
        }
    }

    fn widening(self, position: usize) -> Option<Widening> {
        match self {
            Self::Slice => Some(Widening::Elements),
            Self::Option => Some(Widening::Value),
            Self::Result | Self::Partial if position == 0 => Some(Widening::Value),
            Self::Result | Self::Partial => Some(Widening::Error),
            Self::Map if position == 1 => Some(Widening::Entries),
            Self::Map => None,
        }
    }
}

fn result_error_help_applies(store: &Store, expected: &Type, actual: &Type) -> bool {
    store.unaliased(expected).is_result()
        && expected
            .get_type_params()
            .and_then(|params| params.get(1))
            .is_some_and(|error_type| identical(store, error_type, actual))
}

fn array_to_slice_help_applies(store: &Store, expected: &Type, actual: &Type) -> bool {
    if !store.unaliased(expected).is_slice() {
        return false;
    }
    let Type::Array { element, .. } = actual else {
        return false;
    };
    let Some(expected_element) = expected.get_type_params().and_then(|params| params.first())
    else {
        return false;
    };
    expected_element == element.as_ref()
}

fn slice_to_array_help_applies(store: &Store, expected: &Type, actual: &Type) -> bool {
    let Type::Array { element, .. } = expected else {
        return false;
    };
    if !store.unaliased(actual).is_slice() {
        return false;
    }
    actual
        .get_type_params()
        .and_then(|params| params.first())
        .is_some_and(|actual_element| actual_element == element.as_ref())
}

#[expect(clippy::too_many_lines)]
fn fill_parameters_from_actual(expected: &Type, actual: &Type) -> Type {
    match expected {
        Type::Parameter(_) => actual.clone(),
        Type::Compound {
            kind,
            args: arguments,
            writable,
        } => {
            let Type::Compound {
                kind: other_kind,
                args: other_args,
                ..
            } = actual
            else {
                return expected.clone();
            };
            if kind != other_kind || arguments.len() != other_args.len() {
                return expected.clone();
            }
            Type::Compound {
                kind: *kind,
                writable: *writable,
                args: arguments
                    .iter()
                    .zip(other_args)
                    .map(|(expected, actual)| fill_parameters_from_actual(expected, actual))
                    .collect(),
            }
        }
        Nominal {
            id,
            params: parameters,
            writable,
        } => {
            let Nominal {
                id: other_id,
                params: other_params,
                ..
            } = actual
            else {
                return expected.clone();
            };
            if id != other_id || parameters.len() != other_params.len() {
                return expected.clone();
            }
            Nominal {
                id: id.clone(),
                writable: *writable,
                params: parameters
                    .iter()
                    .zip(other_params)
                    .map(|(expected, actual)| fill_parameters_from_actual(expected, actual))
                    .collect(),
            }
        }
        Type::Tuple(items) => {
            let Type::Tuple(other_items) = actual else {
                return expected.clone();
            };
            if items.len() != other_items.len() {
                return expected.clone();
            }
            Type::Tuple(
                items
                    .iter()
                    .zip(other_items)
                    .map(|(expected, actual)| fill_parameters_from_actual(expected, actual))
                    .collect(),
            )
        }
        Type::Array { length, element } => {
            let Type::Array {
                length: other_length,
                element: other_element,
            } = actual
            else {
                return expected.clone();
            };
            if length != other_length {
                return expected.clone();
            }
            Type::Array {
                length: *length,
                element: Box::new(fill_parameters_from_actual(element, other_element)),
            }
        }
        Function(function) => {
            let Function(other) = actual else {
                return expected.clone();
            };
            if function.params.len() != other.params.len()
                || function.bounds.len() != other.bounds.len()
            {
                return expected.clone();
            }
            let parameters = function
                .params
                .iter()
                .zip(&other.params)
                .map(|(expected, actual)| {
                    expected.with_type(fill_parameters_from_actual(&expected.ty, &actual.ty))
                })
                .collect();
            let bounds = function
                .bounds
                .iter()
                .zip(&other.bounds)
                .map(|(expected, actual)| Bound {
                    param_name: expected.param_name.clone(),
                    generic: fill_parameters_from_actual(&expected.generic, &actual.generic),
                    ty: fill_parameters_from_actual(&expected.ty, &actual.ty),
                })
                .collect();
            function.rebuild(
                parameters,
                bounds,
                Box::new(fill_parameters_from_actual(
                    &function.return_type,
                    &other.return_type,
                )),
            )
        }
        Type::Forall { vars, body } => {
            let Type::Forall {
                vars: other_vars,
                body: other_body,
            } = actual
            else {
                return expected.clone();
            };
            if vars != other_vars {
                return expected.clone();
            }
            Type::Forall {
                vars: vars.clone(),
                body: Box::new(fill_parameters_from_actual(body, other_body)),
            }
        }
        Type::Simple(_)
        | Type::ImportNamespace(_)
        | Type::Var { .. }
        | Type::Uninferred
        | Type::Ignored
        | Type::Never
        | Type::Error(_)
        | Type::ReceiverPlaceholder => expected.clone(),
    }
}

fn arity_difference<'a>(expected: &'a Type, actual: &'a Type) -> Option<(&'a Type, &'a Type)> {
    let differs = match (expected, actual) {
        (Type::Tuple(a), Type::Tuple(b)) => a.len() != b.len(),
        (Type::Array { length: a, .. }, Type::Array { length: b, .. }) => a != b,
        (Function(a), Function(b)) => a.params.len() != b.params.len(),
        _ => false,
    };

    if differs {
        return Some((expected, actual));
    }
    expected
        .children()
        .zip(actual.children())
        .find_map(|(e, a)| arity_difference(e, a))
}

fn arity_mismatch_diagnostic(expected: &Type, actual: &Type, span: &Span) -> LisetteDiagnostic {
    let (differing_expected, differing_actual) =
        arity_difference(expected, actual).unwrap_or((expected, actual));
    let is_nested = differing_expected != expected;

    if let (Some(expected_len), Some(actual_len)) =
        (differing_expected.array_len(), differing_actual.array_len())
        && !is_nested
    {
        return diagnostics::infer::array_length_mismatch(expected_len, actual_len, *span);
    }

    if let (Some(expected_arity), Some(actual_arity)) = (
        differing_expected.tuple_arity(),
        differing_actual.tuple_arity(),
    ) {
        let element_word = |count: usize| if count == 1 { "element" } else { "elements" };
        if !is_nested {
            return LisetteDiagnostic::error("Tuple size mismatch")
                .with_infer_code("tuple_element_count_mismatch")
                .with_span_label(
                    span,
                    format!(
                        "expected {} {}, found {} {}",
                        expected_arity,
                        element_word(expected_arity),
                        actual_arity,
                        element_word(actual_arity)
                    ),
                )
                .with_help(format!(
                    "Give the tuple {} {}",
                    expected_arity,
                    element_word(expected_arity)
                ));
        }
        let (expected_name, actual_name) = Type::stringify_pair(expected, actual);
        return LisetteDiagnostic::error("Type mismatch")
            .with_infer_code("type_mismatch")
            .with_expected_found_label(span, &expected_name, &actual_name)
            .with_help(format!(
                "The tuples must have the same number of elements: expected {} {}, found {}",
                expected_arity,
                element_word(expected_arity),
                actual_arity
            ));
    }

    let (expected_name, actual_name) = Type::stringify_pair(expected, actual);
    let diagnostic = LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_expected_found_label(span, &expected_name, &actual_name);
    if let (Some(expected_len), Some(actual_len)) =
        (differing_expected.array_len(), differing_actual.array_len())
    {
        diagnostic.with_help(format!(
            "The arrays must have the same length: expected {expected_len}, found {actual_len}"
        ))
    } else {
        diagnostic.with_help("The function types must have the same number of parameters")
    }
}

impl InferCtx<'_> {
    pub(super) fn unification_diagnostic(
        &mut self,
        expected_ty: &Type,
        actual_ty: &Type,
        span: &Span,
        error: &UnifyError,
    ) -> LisetteDiagnostic {
        let expected_normalized = expected_ty.resolve_in(&self.env);
        let actual_normalized = actual_ty.resolve_in(&self.env);
        let (types, _) = Type::remove_vars(&[&expected_normalized, &actual_normalized]);
        let expected = &types[0];
        let actual = &types[1];

        match error {
            UnifyError::InfiniteType => LisetteDiagnostic::error("Infinite type")
                .with_infer_code("infinite_type")
                .with_span_label(span, "infinite type detected here"),

            UnifyError::ArityMismatch => arity_mismatch_diagnostic(expected, actual, span),

            UnifyError::WritabilityMismatch => {
                self.writability_mismatch_diagnostic(expected, actual, span)
            }

            UnifyError::TypeMismatch | UnifyError::Multiple(_) => {
                self.type_mismatch_diagnostic(expected, actual, &expected_normalized, span)
            }

            UnifyError::AlreadyReported => {
                unreachable!("AlreadyReported should be filtered before creating diagnostic")
            }
        }
    }

    fn writability_mismatch_diagnostic(
        &self,
        expected: &Type,
        actual: &Type,
        span: &Span,
    ) -> LisetteDiagnostic {
        let concrete_expected = fill_parameters_from_actual(expected, actual);
        let (expected_name, actual_name) = Type::stringify_pair(&concrete_expected, actual);
        if let Some(components) = self.read_only_constructions.get(span) {
            return diagnostics::infer::read_only_construction(
                &expected_name,
                &actual_name,
                &actual.strip_refs().to_string(),
                self.store.unaliased(actual).is_ref(),
                components,
            );
        }
        if let Some(diagnostic) =
            self.read_only_generic_argument_diagnostic(span, &concrete_expected)
        {
            return diagnostic;
        }
        let diagnostic = LisetteDiagnostic::error("Missing write permission")
            .with_infer_code("needs_writable")
            .with_primary_expected_found_label(span, &expected_name, &actual_name);
        if matches!(actual.unwrap_forall(), Function(_)) {
            return diagnostic.with_help(format!(
                "Match `mut` on each differing parameter, or expect \
                 `{actual_name}` instead. A function value may demand less \
                 permission than its type promises, never more"
            ));
        }
        if concrete_expected.is_writable() == actual.is_writable() {
            return diagnostic.with_help(format!(
                "`{expected_name}` and `{actual_name}` differ in a nested `mut`. \
                 The element permission of a container must match exactly"
            ));
        }
        let expectation = self.expectation_at(span);
        let context = expectation.and_then(|e| e.write_context.clone());
        let requirement = expectation.and_then(|e| e.argument_requirement(&expected_name));
        let diagnostic = match &context {
            Some(diagnostics::infer::WriteContext::CallResult {
                binding_source_span: Some(call_span),
                ..
            }) => diagnostic.with_span_label(call_span, format!("returns `{actual_name}`")),
            _ => diagnostic,
        };

        let help = match (context, requirement) {
            (None, Some(requirement)) => {
                diagnostics::infer::needs_writable_argument_help(&actual_name, &requirement)
            }
            (context, _) => {
                diagnostics::infer::needs_writable_help(&expected_name, &actual_name, context)
            }
        };

        diagnostic.with_help(help)
    }

    fn type_mismatch_diagnostic(
        &self,
        expected: &Type,
        actual: &Type,
        expected_normalized: &Type,
        span: &Span,
    ) -> LisetteDiagnostic {
        let (expected_name, actual_name) = Type::stringify_pair(expected, actual);
        let expectation = self.expectation_for_type_at(span, expected_normalized);
        let help =
            self.type_mismatch_help(expected, actual, &expected_name, &actual_name, expectation);

        let mut diagnostic = LisetteDiagnostic::error("Type mismatch")
            .with_infer_code("type_mismatch")
            .with_expected_found_label(span, &expected_name, &actual_name)
            .with_help(help);
        if let Some(Expectation {
            role:
                ExpectationRole::TailReturn {
                    return_annotation_span,
                    ..
                },
            ..
        }) = expectation
        {
            let return_annotation_span = *return_annotation_span;
            diagnostic =
                diagnostic.with_span_label(&return_annotation_span, "return type declared here");
        }
        diagnostic
    }

    fn read_only_generic_argument_diagnostic(
        &self,
        span: &Span,
        expected: &Type,
    ) -> Option<LisetteDiagnostic> {
        let expectation = self.expectation_at(span)?;
        let ExpectationRole::CallArgument {
            callee_label,
            parameter_name: Some(parameter_name),
            ..
        } = &expectation.role
        else {
            return None;
        };
        let read_only_container = matches!(
            expected,
            Type::Compound {
                writable: false,
                ..
            }
        );

        if !read_only_container || !expectation.expected_ty.has_variables() {
            return None;
        }
        let remedy = if callee_label == "`Map.from()`" {
            "Create the map with `Map.new()` and assign each entry with an index write"
        } else {
            "Create the value with a function that takes writable input, or fill it in place after creating it"
        };
        Some(
            LisetteDiagnostic::error("Missing write permission")
                .with_infer_code("needs_writable")
                .with_span_label(span, format!("`{parameter_name}` is read-only"))
                .with_help(format!(
                    "{remedy}. {callee_label} takes `{parameter_name}` as read-only, so it \
                     cannot build a result with writable contents"
                )),
        )
    }

    fn expectation_for_type_at(
        &self,
        span: &Span,
        expected_resolved: &Type,
    ) -> Option<&Expectation> {
        self.expectation_at(span).filter(|expectation| {
            expectation.expected_ty.resolve_in(&self.env) == *expected_resolved
        })
    }

    fn type_mismatch_help(
        &self,
        expected: &Type,
        actual: &Type,
        expected_name: &str,
        actual_name: &str,
        expectation: Option<&Expectation>,
    ) -> String {
        if actual.is_unknown() {
            return format!(
                "Use `assert_type` to narrow the value to a concrete type, e.g. `let value = assert_type<{}>(...)?`. The `Unknown` type cannot be used directly.",
                expected_name
            );
        }

        if expected.is_unknown() {
            return format!(
                "Use `assert_type` to narrow the value to a concrete type, e.g. `let value = assert_type<{}>(...)?`. The `Unknown` type cannot be used directly.",
                actual_name
            );
        }

        let expected_shape = self.store.unaliased(expected);
        let actual_shape = self.store.unaliased(actual);
        let expected = expected_shape.ty();
        let actual = actual_shape.ty();

        if self.points_at(&expected_shape, actual) {
            return "Add `&` to create a reference".to_string();
        }

        if self.points_at(&actual_shape, expected) {
            return "Dereference with `.*`, e.g. `value.*`".to_string();
        }

        let is_option = |ty: &Type| self.store.unaliased(ty).is_option();
        let is_result = |ty: &Type| self.store.unaliased(ty).is_result();
        let is_slice = |ty: &Type| self.store.unaliased(ty).is_slice();
        if expected.wraps(is_option, actual)
            || self.option_of_interface_help_applies(expected, actual)
        {
            return "Wrap the value: `Some(...)`".to_string();
        }

        if actual.wraps(is_option, expected) {
            return "Unwrap the inner value with `?` or using `match`".to_string();
        }

        if expected.wraps(is_result, actual) {
            return "Wrap the value: `Ok(...)`".to_string();
        }

        if result_error_help_applies(self.store, expected, actual) {
            return "Wrap the value: `Err(...)`".to_string();
        }

        if actual.wraps(is_result, expected) {
            return "Unwrap the inner value with `?` or using `match`".to_string();
        }

        if array_to_slice_help_applies(self.store, expected, actual) {
            return format!(
                "Call `.to_slice()` to copy the elements into a new slice, or change the receiving type to `{actual_name}`"
            );
        }

        if slice_to_array_help_applies(self.store, expected, actual) {
            return format!(
                "Copy the elements with `Array.from(...)`, which yields `Option<{expected_name}>`, or change the receiving type to `{actual_name}`"
            );
        }

        if actual.wraps(is_slice, expected) {
            return "Index into the slice, e.g. `items[0]`".to_string();
        }

        if expected.wraps(is_slice, actual) {
            return "Wrap the value in a slice literal".to_string();
        }

        if self.store.contains_unknown(expected) && !self.store.contains_unknown(actual) {
            return self.unknown_mismatch_help(expected, actual, expected_name, actual_name);
        }

        if self.store.is_interface(actual) && !self.store.is_interface(expected) {
            return format!(
                "Narrow the interface value with `assert_type`, e.g. `let value = assert_type<{}>(value)?`. An interface value does not carry its concrete type",
                expected_name
            );
        }

        if self.store.is_numeric_compatible_with(expected, actual) {
            return format!("Cast with `as`, e.g. `value as {}`", expected_name);
        }

        if let Some(Function(function)) = self.store.resolve_to_function_type(expected)
            && identical(self.store, &function.return_type, actual)
        {
            return "Remove the `()` so that the type matches".to_string();
        }

        match self.closure_adapter(expected, actual) {
            Some(ClosureAdapter::Widens) => {
                return "Wrap the value in a closure to convert at the call site, e.g. `|value| callee(value)`. Function types must match exactly".to_string();
            }
            Some(ClosureAdapter::Narrows) => {
                return "Wrap the value in a closure that narrows the interface value with `assert_type`, or change the signature to match. Function types must match exactly".to_string();
            }
            None => {}
        }

        if let Some(widening) = self.container_widening_help(expected, actual, expected_name) {
            return widening;
        }

        if let Some(help) =
            expectation.and_then(|expectation| expectation.help(expected_name, actual_name))
        {
            return help;
        }

        format!(
            "Change the type annotation to `{}` or convert the value to `{}`",
            actual_name, expected_name
        )
    }

    fn unknown_mismatch_help(
        &self,
        expected: &Type,
        actual: &Type,
        expected_name: &str,
        actual_name: &str,
    ) -> String {
        use syntax::types::CompoundKind::{Map, Slice};
        match self.store.unaliased(expected).as_compound() {
            Some((Map, [key, value])) if self.store.resolves_to_unknown(value) => {
                format!(
                    "Build the map at `Map<{0}, {1}>`, e.g. `Map.from<{0}, {1}>([(k, v)])`",
                    key.stringify(),
                    value.stringify()
                )
            }
            Some((Slice, args))
                if args
                    .first()
                    .is_some_and(|ty| self.store.resolves_to_unknown(ty)) =>
            {
                format!("Annotate the slice literal: `let xs: {} = [v1, v2, ...]`", expected_name)
            }
            _ if self.store.resolve_to_function_type(expected).is_some()
                && self.store.resolve_to_function_type(actual).is_some() =>
            {
                "Declare the function with the expected signature and narrow with `assert_type` inside, or wrap it in a closure that narrows at the call site. Function types must match exactly, and `Unknown` matches only `Unknown`".to_string()
            }
            _ => format!(
                "Build `{expected_name}` from a value already annotated as `Unknown`, e.g. `let value: Unknown = ...`, or change the expected type to `{actual_name}`. `Unknown` matches only `Unknown`, never a concrete type"
            ),
        }
    }

    fn container_widening_help(
        &self,
        expected: &Type,
        actual: &Type,
        expected_name: &str,
    ) -> Option<String> {
        let container = WideningContainer::of(self.store, expected)?;
        if WideningContainer::of(self.store, actual) != Some(container) {
            return None;
        }

        let (expected_args, actual_args) = (expected.get_type_params()?, actual.get_type_params()?);
        if expected_args.len() != actual_args.len() {
            return None;
        }

        let mut differing = expected_args
            .iter()
            .zip(actual_args)
            .enumerate()
            .filter(|(_, (expected_arg, actual_arg))| expected_arg != actual_arg);
        let (position, (expected_element, actual_element)) = differing.next()?;
        if differing.next().is_some() {
            return None;
        }

        if !self.store.is_interface(expected_element) || !self.widens_into_interface(actual_element)
        {
            return None;
        }

        let cast = format!("|value| value as {expected_element}");
        Some(match container.widening(position)? {
            Widening::Elements => format!("Use `.map({cast})` to widen each element"),
            Widening::Value => format!("Use `.map({cast})` to widen the value"),
            Widening::Error => format!("Use `.map_err({cast})` to widen the error"),
            Widening::Entries => format!(
                "Copy the entries into a new `{expected_name}`, widening each value: `widened[key] = value as {expected_element}`"
            ),
        })
    }

    fn points_at(&self, reference: &Unaliased, target: &Type) -> bool {
        reference.is_ref()
            && reference
                .ty()
                .inner()
                .is_some_and(|inner| identical(self.store, &inner, target))
    }

    fn option_of_interface_help_applies(&self, expected: &Type, actual: &Type) -> bool {
        self.store.unaliased(expected).is_option()
            && !self.store.unaliased(actual).is_option()
            && expected
                .get_type_params()
                .and_then(|params| params.first())
                .is_some_and(|inner| self.store.is_interface(inner))
            && self.widens_into_interface(actual)
    }

    fn widens_into_interface(&self, ty: &Type) -> bool {
        !matches!(ty, Type::Parameter(_))
            && !self.store.is_interface(ty)
            && !self.store.resolves_to_unknown(ty)
    }

    fn closure_adapter(&self, expected: &Type, actual: &Type) -> Option<ClosureAdapter> {
        if !matches!((expected, actual), (Function(_), Function(_))) {
            return None;
        }

        let (expected_positions, actual_positions) = (expected.children(), actual.children());
        if expected_positions.len() != actual_positions.len() {
            return None;
        }
        let return_index = expected_positions.len().checked_sub(1)?;

        let mut adapter = None;
        for (index, (left, right)) in expected_positions.zip(actual_positions).enumerate() {
            if left == right {
                continue;
            }
            if !self.store.is_interface(left) && !self.store.is_interface(right) {
                return None;
            }
            let narrows = if index == return_index {
                self.store.is_interface(right)
            } else {
                self.store.is_interface(left)
            };
            if narrows {
                adapter = Some(ClosureAdapter::Narrows);
            } else if adapter.is_none() {
                adapter = Some(ClosureAdapter::Widens);
            }
        }
        adapter
    }
}
