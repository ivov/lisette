use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;
use syntax::ast::{BindingId, Span};
use syntax::collections::FlatMap;
use syntax::types::Type;

use crate::model::store::Store;
use crate::task::{EnvResolve, TypeEnv};
use crate::types::comparability::{BuiltinBound, interface_bound_guarantees_equals};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryCarrier {
    Result,
    Option,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TryUsage {
    #[default]
    Unused,
    Unknown,
    Carrier(TryCarrier),
}

impl TryUsage {
    /// Record one `?` operand and report whether it conflicts with a carrier
    /// already established by an earlier operand.
    pub(crate) fn observe(&mut self, observed: Option<TryCarrier>) -> bool {
        match (*self, observed) {
            (Self::Unused, None) => *self = Self::Unknown,
            (Self::Unused | Self::Unknown, Some(carrier)) => *self = Self::Carrier(carrier),
            (Self::Carrier(TryCarrier::Result), Some(TryCarrier::Option))
            | (Self::Carrier(TryCarrier::Option), Some(TryCarrier::Result)) => return true,
            _ => {}
        }
        false
    }

    pub(crate) fn was_used(self) -> bool {
        self != Self::Unused
    }
}

#[derive(Debug, Clone)]
pub struct TryBlockContext {
    pub(crate) ok_ty: Type,
    pub(crate) err_ty: Type,
    pub(crate) usage: TryUsage,
    pub(crate) entry_loop_depth: usize,
}

#[derive(Debug, Clone)]
pub struct RecoverBlockContext {
    pub(crate) entry_loop_depth: usize,
}

#[derive(Debug, Clone, Default)]
enum PropagationContext {
    #[default]
    None,
    Try(TryBlockContext),
    Recover(RecoverBlockContext),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FallibleBlockKind {
    Try,
    Recover,
}

#[derive(Debug, Clone)]
pub(crate) enum DeferredMapKeyCheck {
    Comparable { key: Type, span: Span },
    Bounds { key: Type, span: Span },
}

#[derive(Debug, Clone)]
enum TestContext {
    Handle,
    Function(EcoString),
}

#[derive(Debug, Clone, Copy)]
enum ScopedValueKind {
    Value,
    Binding { id: BindingId, mutable: bool },
    Const { id: BindingId, initialized: bool },
}

#[derive(Debug, Clone)]
struct ScopedValue {
    ty: Type,
    kind: ScopedValueKind,
}

#[derive(Debug, Clone)]
enum FunctionContext {
    LambdaPendingReturn,
    Lambda(FunctionBodyContext),
    Named(FunctionBodyContext),
}

#[derive(Debug, Clone)]
struct FunctionBodyContext {
    return_type: Type,
    deferred_map_key_checks: Vec<DeferredMapKeyCheck>,
}

impl FunctionBodyContext {
    fn new(return_type: Type) -> Self {
        Self {
            return_type,
            deferred_map_key_checks: Vec::new(),
        }
    }
}

impl FunctionContext {
    fn return_type(&self) -> Option<&Type> {
        match self {
            Self::LambdaPendingReturn => None,
            Self::Lambda(body) | Self::Named(body) => Some(&body.return_type),
        }
    }

    fn body_mut(&mut self) -> Option<&mut FunctionBodyContext> {
        match self {
            Self::LambdaPendingReturn => None,
            Self::Lambda(body) | Self::Named(body) => Some(body),
        }
    }

    fn is_lambda(&self) -> bool {
        matches!(self, Self::LambdaPendingReturn | Self::Lambda(_))
    }
}

#[derive(Debug, Clone)]
struct GenericParameter {
    span: Span,
    bounds: Vec<Type>,
}

#[derive(Debug, Clone)]
pub struct Scope {
    values: FlatMap<String, ScopedValue>,
    generic_parameters: FxHashMap<String, GenericParameter>,
    function: Option<FunctionContext>,
    propagation_context: PropagationContext,
    impl_receiver_type: Option<Type>,
    test_context: Option<TestContext>,
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

impl Scope {
    fn new() -> Self {
        Scope {
            values: Default::default(),
            generic_parameters: FxHashMap::default(),
            function: None,
            propagation_context: PropagationContext::None,
            impl_receiver_type: None,
            test_context: None,
        }
    }

    pub(crate) fn insert_value(&mut self, name: String, ty: Type) {
        self.values.insert(
            name,
            ScopedValue {
                ty,
                kind: ScopedValueKind::Value,
            },
        );
    }

    pub(crate) fn insert_value_if_absent(&mut self, name: String, ty: Type) {
        self.values.insert_if_absent(
            name,
            ScopedValue {
                ty,
                kind: ScopedValueKind::Value,
            },
        );
    }

    pub(crate) fn insert_binding(&mut self, name: String, ty: Type, id: BindingId, mutable: bool) {
        self.values.insert(
            name,
            ScopedValue {
                ty,
                kind: ScopedValueKind::Binding { id, mutable },
            },
        );
    }

    pub(crate) fn insert_const(&mut self, name: String, ty: Type, id: BindingId) {
        self.values.insert(
            name,
            ScopedValue {
                ty,
                kind: ScopedValueKind::Const {
                    id,
                    initialized: false,
                },
            },
        );
    }

    fn fn_return_type(&self) -> Option<&Type> {
        self.function
            .as_ref()
            .and_then(FunctionContext::return_type)
    }

    fn is_function_boundary(&self) -> bool {
        self.fn_return_type().is_some()
    }

    fn is_lambda(&self) -> bool {
        self.function
            .as_ref()
            .is_some_and(FunctionContext::is_lambda)
    }
}

#[derive(Clone)]
pub struct Scopes {
    stack: Vec<Scope>,
}

impl Default for Scopes {
    fn default() -> Self {
        Self::new()
    }
}

impl Scopes {
    pub(crate) fn new() -> Self {
        Scopes {
            stack: vec![Scope::new()],
        }
    }

    pub(crate) fn current(&self) -> &Scope {
        self.stack.last().expect("scope stack must not be empty")
    }

    pub(crate) fn current_mut(&mut self) -> &mut Scope {
        self.stack
            .last_mut()
            .expect("scope stack must not be empty")
    }

    pub(crate) fn push(&mut self) {
        self.stack.push(Scope::new());
    }

    pub(crate) fn pop(&mut self) {
        assert!(self.stack.len() > 1, "root scope cannot be popped");
        self.stack.pop();
    }

    /// Look up a value by walking the scope stack from top to bottom.
    pub(crate) fn lookup_value(&self, name: &str) -> Option<&Type> {
        self.lookup_scoped_value(name).map(|value| &value.ty)
    }

    pub(crate) fn binding_ids(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.stack
            .iter()
            .flat_map(|scope| scope.values.iter())
            .filter_map(|(_, value)| match value.kind {
                ScopedValueKind::Binding { id, .. } | ScopedValueKind::Const { id, .. } => Some(id),
                _ => None,
            })
    }

    pub(crate) fn binding_type(&self, binding: BindingId) -> Option<&Type> {
        self.stack
            .iter()
            .rev()
            .flat_map(|scope| scope.values.iter())
            .find_map(|(_, value)| match value.kind {
                ScopedValueKind::Binding { id, .. } | ScopedValueKind::Const { id, .. }
                    if id == binding =>
                {
                    Some(&value.ty)
                }
                _ => None,
            })
    }

    /// Check whether the visible value is a mutable binding.
    pub(crate) fn lookup_mutable(&self, name: &str) -> bool {
        matches!(
            self.lookup_scoped_value(name).map(|value| value.kind),
            Some(ScopedValueKind::Binding { mutable: true, .. })
        )
    }

    /// Whether the visible value is a block-local `const`.
    pub(crate) fn lookup_const(&self, name: &str) -> bool {
        matches!(
            self.lookup_scoped_value(name).map(|value| value.kind),
            Some(ScopedValueKind::Const { .. })
        )
    }

    pub(crate) fn const_is_uninitialized(&self, name: &str) -> bool {
        matches!(
            self.lookup_scoped_value(name).map(|value| value.kind),
            Some(ScopedValueKind::Const {
                initialized: false,
                ..
            })
        )
    }

    pub(crate) fn initialize_const(&mut self, name: &str, binding: BindingId) {
        if let Some(value) = self.current_mut().values.get_mut(name)
            && let ScopedValueKind::Const { id, initialized } = &mut value.kind
            && *id == binding
        {
            *initialized = true;
        }
    }

    /// Look up a binding ID by walking the scope stack from top to bottom.
    pub(crate) fn lookup_binding_id(&self, name: &str) -> Option<BindingId> {
        match self.lookup_scoped_value(name)?.kind {
            ScopedValueKind::Binding { id, .. } | ScopedValueKind::Const { id, .. } => Some(id),
            ScopedValueKind::Value => None,
        }
    }

    pub(crate) fn mark_lambda_scope(&mut self) {
        let function = &mut self.current_mut().function;
        assert!(function.is_none(), "a scope can contain only one function");
        *function = Some(FunctionContext::LambdaPendingReturn);
    }

    pub(crate) fn set_fn_return_type(&mut self, ty: Type) {
        let function = &mut self.current_mut().function;
        *function = Some(match function.take() {
            None => FunctionContext::Named(FunctionBodyContext::new(ty)),
            Some(FunctionContext::LambdaPendingReturn) => {
                FunctionContext::Lambda(FunctionBodyContext::new(ty))
            }
            Some(FunctionContext::Lambda(_) | FunctionContext::Named(_)) => {
                panic!("a function return type can be set only once")
            }
        });
    }

    pub(crate) fn shadowed_capturable_binding(&self, name: &str) -> Option<BindingId> {
        let mut crossed_lambda = false;
        for scope in self.stack.iter().rev() {
            if let Some(value) = scope.values.get(name) {
                return match value.kind {
                    ScopedValueKind::Binding { id, .. } if crossed_lambda => Some(id),
                    _ => None,
                };
            }
            crossed_lambda |= scope.is_lambda();
        }
        None
    }

    /// Whether resolving `name` crosses a function scope, meaning captured.
    pub(crate) fn binding_crosses_function_boundary(&self, name: &str) -> bool {
        let mut crossed = false;
        for scope in self.stack.iter().rev() {
            if let Some(value) = scope.values.get(name) {
                return crossed && matches!(value.kind, ScopedValueKind::Binding { .. });
            }
            if scope.is_function_boundary() {
                crossed = true;
            }
        }
        false
    }

    fn lookup_scoped_value(&self, name: &str) -> Option<&ScopedValue> {
        self.stack
            .iter()
            .rev()
            .find_map(|scope| scope.values.get(name))
    }

    pub(crate) fn has_type_param(&self, name: &str) -> bool {
        self.stack
            .iter()
            .rev()
            .any(|scope| scope.generic_parameters.contains_key(name))
    }

    pub(crate) fn insert_type_param(&mut self, name: &str, span: Span) {
        self.current_mut().generic_parameters.insert(
            name.to_string(),
            GenericParameter {
                span,
                bounds: Vec::new(),
            },
        );
    }

    pub(crate) fn type_param_span(&self, name: &str) -> Option<Span> {
        self.stack
            .iter()
            .rev()
            .find_map(|scope| scope.generic_parameters.get(name))
            .map(|parameter| parameter.span)
    }

    pub(crate) fn insert_trait_bound(&mut self, parameter: &str, bound: Type) {
        let bounds = &mut self
            .current_mut()
            .generic_parameters
            .get_mut(parameter)
            .expect("a generic parameter must be in scope before recording its bounds")
            .bounds;
        if !bounds.contains(&bound) {
            bounds.push(bound);
        }
    }

    /// Look up the enclosing function's return type.
    pub(crate) fn lookup_fn_return_type(&self) -> Option<&Type> {
        for scope in self.stack.iter().rev() {
            if let Some(ty) = scope.fn_return_type() {
                return Some(ty);
            }
        }
        None
    }

    pub(crate) fn defer_map_key_check(&mut self, check: DeferredMapKeyCheck) {
        if let Some(body) = self
            .stack
            .iter_mut()
            .rev()
            .find_map(|scope| scope.function.as_mut()?.body_mut())
        {
            body.deferred_map_key_checks.push(check);
        }
    }

    pub(crate) fn take_deferred_map_key_checks(&mut self) -> Vec<DeferredMapKeyCheck> {
        self.current_mut()
            .function
            .as_mut()
            .and_then(FunctionContext::body_mut)
            .map(|body| mem::take(&mut body.deferred_map_key_checks))
            .unwrap_or_default()
    }

    /// Include the nearest function frame, but never inspect its enclosing scopes.
    fn propagation_scope_start(&self) -> usize {
        self.stack
            .iter()
            .rposition(|scope| scope.is_function_boundary())
            .unwrap_or(0)
    }

    /// Look up the enclosing try block context, stopping at function boundaries.
    pub(crate) fn lookup_try_block_context(&self) -> Option<&TryBlockContext> {
        self.stack[self.propagation_scope_start()..]
            .iter()
            .rev()
            .find_map(|scope| match &scope.propagation_context {
                PropagationContext::Try(context) => Some(context),
                PropagationContext::None | PropagationContext::Recover(_) => None,
            })
    }

    pub(crate) fn lookup_try_block_context_mut(&mut self) -> Option<&mut TryBlockContext> {
        let start = self.propagation_scope_start();
        self.stack[start..].iter_mut().rev().find_map(|scope| {
            match &mut scope.propagation_context {
                PropagationContext::Try(context) => Some(context),
                PropagationContext::None | PropagationContext::Recover(_) => None,
            }
        })
    }

    /// Look up the enclosing recover block context, stopping at function boundaries.
    pub(crate) fn lookup_recover_block_context(&self) -> Option<&RecoverBlockContext> {
        self.stack[self.propagation_scope_start()..]
            .iter()
            .rev()
            .find_map(|scope| match &scope.propagation_context {
                PropagationContext::Recover(context) => Some(context),
                PropagationContext::None | PropagationContext::Try(_) => None,
            })
    }

    /// Look up the innermost `try` or `recover` block, stopping at function boundaries.
    pub(crate) fn lookup_fallible_block_kind(&self) -> Option<FallibleBlockKind> {
        self.stack[self.propagation_scope_start()..]
            .iter()
            .rev()
            .find_map(|scope| match scope.propagation_context {
                PropagationContext::Try(_) => Some(FallibleBlockKind::Try),
                PropagationContext::Recover(_) => Some(FallibleBlockKind::Recover),
                PropagationContext::None => None,
            })
    }

    pub(crate) fn set_try_block_context(&mut self, context: TryBlockContext) {
        self.current_mut().propagation_context = PropagationContext::Try(context);
    }

    pub(crate) fn current_try_block_context(&self) -> Option<&TryBlockContext> {
        match &self.current().propagation_context {
            PropagationContext::Try(context) => Some(context),
            PropagationContext::None | PropagationContext::Recover(_) => None,
        }
    }

    pub(crate) fn set_recover_block_context(&mut self, context: RecoverBlockContext) {
        self.current_mut().propagation_context = PropagationContext::Recover(context);
    }

    pub(crate) fn collect_all_value_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for scope in &self.stack {
            names.extend(scope.values.keys().cloned());
        }
        names
    }

    pub(crate) fn visible_parameter_bounds(&self) -> impl Iterator<Item = (&str, &[Type])> {
        let mut seen = FxHashSet::default();
        self.stack
            .iter()
            .rev()
            .flat_map(|scope| &scope.generic_parameters)
            .filter(move |(name, _)| seen.insert(name.as_str()))
            .filter(|(_, parameter)| !parameter.bounds.is_empty())
            .map(|(name, parameter)| (name.as_str(), parameter.bounds.as_slice()))
    }

    pub(crate) fn bounds_on_param(&self, name: &str) -> &[Type] {
        self.stack
            .iter()
            .rev()
            .find_map(|scope| scope.generic_parameters.get(name))
            .map_or(&[], |parameter| parameter.bounds.as_slice())
    }

    pub(crate) fn mark_test_handle(&mut self) {
        if !self.has_test_handle() {
            self.current_mut().test_context = Some(TestContext::Handle);
        }
    }

    pub(crate) fn has_test_handle(&self) -> bool {
        self.stack
            .iter()
            .rev()
            .any(|scope| scope.test_context.is_some())
    }

    pub(crate) fn set_test_fn_name(&mut self, name: EcoString) {
        self.current_mut().test_context = Some(TestContext::Function(name));
    }

    pub(crate) fn test_fn_name(&self) -> Option<&str> {
        self.stack
            .iter()
            .rev()
            .find_map(|scope| scope.test_context.as_ref())
            .and_then(|context| match context {
                TestContext::Function(name) => Some(name.as_str()),
                TestContext::Handle => None,
            })
    }

    pub(crate) fn set_impl_receiver_type(&mut self, ty: Type) {
        self.current_mut().impl_receiver_type = Some(ty);
    }

    pub(crate) fn impl_receiver_type(&self) -> Option<&Type> {
        self.stack
            .iter()
            .rev()
            .find_map(|scope| scope.impl_receiver_type.as_ref())
    }
}

pub(crate) fn param_is_comparable(scopes: &Scopes, env: &TypeEnv, param_name: &str) -> bool {
    scopes.bounds_on_param(param_name).iter().any(|bound_ty| {
        bound_ty
            .resolve_in(env)
            .get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id)
            .is_some_and(|declared| declared.satisfies(BuiltinBound::Comparable))
    })
}

pub(crate) fn param_is_equatable(
    scopes: &Scopes,
    env: &TypeEnv,
    store: &Store,
    param_name: &str,
) -> bool {
    if param_is_comparable(scopes, env, param_name) {
        return true;
    }
    scopes.bounds_on_param(param_name).iter().any(|bound_ty| {
        interface_bound_guarantees_equals(store, &bound_ty.resolve_in(env), param_name)
    })
}
