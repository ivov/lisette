use crate::infer::core::access::ResolvedAccess;
use crate::infer::core::context::bindings::BindingMutFacts;
use crate::infer::core::context::expectation::Expectation;
use crate::infer::core::context::file_obligations::FileObligationState;
use std::cell::Cell;
use std::ops::{Deref, DerefMut};

use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{BindingId, ExpressionId, Span};
use syntax::types::Type;

use crate::declare::Declarer;
use crate::model::facts::Facts;
use crate::model::store::Store;
use crate::task::type_env::SpeculationOutcome;
use crate::task::{EnvResolve, FileContext, TaskState};
use std::mem;

pub(crate) mod bindings;
pub(crate) mod expectation;
pub(crate) mod file_obligations;

pub(crate) struct UnificationAttempt<'context, 'state> {
    context: &'context mut InferCtx<'state>,
}

impl UnificationAttempt<'_, '_> {
    pub(crate) fn try_unify(
        &mut self,
        expected: &Type,
        actual: &Type,
        span: &Span,
    ) -> Result<(), super::unify::UnifyError> {
        self.context.try_unify(expected, actual, span)
    }

    pub(super) fn resolve(&self, ty: &Type) -> Type {
        ty.resolve_in(&self.context.env)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UseContext {
    Statement,
    Value,
    Callee,
    AssignmentTarget,
}

#[derive(Debug, Clone)]
pub(crate) enum LoopContext {
    Statement,
    Value { ty: Type, result: ExpressionId },
}

#[derive(Debug, Clone)]
struct LoopFrames {
    stack: Vec<LoopFrame>,
}

#[derive(Debug, Clone, Default)]
struct LoopFrame {
    loops: Vec<LoopContext>,
    is_defer: bool,
}

impl Default for LoopFrames {
    fn default() -> Self {
        Self {
            stack: vec![LoopFrame::default()],
        }
    }
}

impl LoopFrames {
    fn current(&self) -> &[LoopContext] {
        &self
            .stack
            .last()
            .expect("the root loop frame must always exist")
            .loops
    }

    fn current_mut(&mut self) -> &mut Vec<LoopContext> {
        &mut self
            .stack
            .last_mut()
            .expect("the root loop frame must always exist")
            .loops
    }

    fn enter_boundary(&mut self, is_defer: bool) {
        self.stack.push(LoopFrame {
            loops: Vec::new(),
            is_defer,
        });
    }

    fn exit_boundary(&mut self) {
        assert!(self.stack.len() > 1, "the root loop frame cannot be exited");
        let frame = self
            .stack
            .pop()
            .expect("a loop boundary must be entered before it is exited");
        assert!(
            frame.loops.is_empty(),
            "loops entered within a boundary must exit before the boundary"
        );
    }

    fn is_inside_defer(&self) -> bool {
        self.stack.iter().any(|frame| frame.is_defer)
    }
}

#[derive(Debug, Clone)]
struct TraversalContext {
    loops: LoopFrames,
    in_rejected_go_builtin_args: bool,
    in_constant_expression: bool,
    in_invariant_position: bool,
    writability_invariant: bool,
    flipped_writability_variance: bool,
    use_context: UseContext,
    dot_access_base: bool,
    in_pattern: bool,
    whole_let_value: bool,
    literal_tree_target: Option<Type>,
    expectation: Option<Expectation>,
}

pub(crate) struct InferCtx<'a> {
    pub(crate) state: &'a mut TaskState,
    pub(crate) store: &'a Store,
    pub(crate) file_obligations: FileObligationState,
    pub(crate) accesses: FxHashMap<ExpressionId, ResolvedAccess>,
    pub(crate) access_order: Vec<ExpressionId>,
    pub(super) satisfactions_in_progress: FxHashSet<(Type, Type)>,
    pub(crate) reported_immutable: FxHashSet<BindingId>,
    pub(crate) binding_mut_facts: FxHashMap<BindingId, BindingMutFacts>,
    pub(crate) reported_read_only_writes: FxHashSet<(BindingId, super::aliasing::PlaceKey)>,
    pub(crate) read_only_constructions: FxHashMap<Span, Vec<diagnostics::infer::ReadOnlyComponent>>,
    traversal: TraversalContext,
    generated_expressions: Cell<u32>,
}

impl<'a> InferCtx<'a> {
    pub(crate) fn new(state: &'a mut TaskState, store: &'a Store) -> Self {
        Self {
            state,
            store,
            file_obligations: FileObligationState::default(),
            accesses: FxHashMap::default(),
            access_order: Vec::new(),
            satisfactions_in_progress: FxHashSet::default(),
            reported_immutable: FxHashSet::default(),
            binding_mut_facts: FxHashMap::default(),
            reported_read_only_writes: FxHashSet::default(),
            read_only_constructions: FxHashMap::default(),
            traversal: TraversalContext {
                loops: LoopFrames::default(),
                in_rejected_go_builtin_args: false,
                in_constant_expression: false,
                in_invariant_position: false,
                writability_invariant: false,
                flipped_writability_variance: false,
                use_context: UseContext::Statement,
                dot_access_base: false,
                in_pattern: false,
                whole_let_value: false,
                literal_tree_target: None,
                expectation: None,
            },
            generated_expressions: Cell::new(0),
        }
    }

    pub(crate) fn fresh_expression_id(&self) -> ExpressionId {
        let index = self.generated_expressions.get();
        self.generated_expressions.set(index + 1);
        let file_id = self
            .cursor
            .file_id()
            .expect("inference builds nodes only inside a file");
        ExpressionId::generated(file_id, index)
    }

    pub(crate) fn with_loop<T>(
        &mut self,
        context: LoopContext,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.traversal.loops.current_mut().push(context);
        let result = f(self);
        self.traversal
            .loops
            .current_mut()
            .pop()
            .expect("a visible loop must be entered before it is exited");
        result
    }

    pub(crate) fn is_inside_loop(&self) -> bool {
        !self.traversal.loops.current().is_empty()
    }

    pub(crate) fn loop_depth(&self) -> usize {
        self.traversal.loops.current().len()
    }

    pub(crate) fn loop_break_type(&self) -> Option<&Type> {
        match self.traversal.loops.current().last() {
            Some(LoopContext::Value { ty, .. }) => Some(ty),
            Some(LoopContext::Statement) | None => None,
        }
    }

    pub(crate) fn loop_result(&self) -> Option<ExpressionId> {
        match self.traversal.loops.current().last() {
            Some(LoopContext::Value { result, .. }) => Some(*result),
            _ => None,
        }
    }

    pub(crate) fn is_inside_defer_block(&self) -> bool {
        self.traversal.loops.is_inside_defer()
    }

    pub(crate) fn is_inside_rejected_go_builtin_args(&self) -> bool {
        self.traversal.in_rejected_go_builtin_args
    }

    pub(crate) fn is_inside_constant_expression(&self) -> bool {
        self.traversal.in_constant_expression
    }

    pub(crate) fn is_value_context(&self) -> bool {
        self.traversal.use_context == UseContext::Value
    }

    pub(crate) fn is_callee_context(&self) -> bool {
        self.traversal.use_context == UseContext::Callee
    }

    pub(crate) fn is_assignment_target_context(&self) -> bool {
        self.traversal.use_context == UseContext::AssignmentTarget
    }

    pub(crate) fn is_dot_access_base(&self) -> bool {
        self.traversal.dot_access_base
    }

    pub(crate) fn is_in_pattern(&self) -> bool {
        self.traversal.in_pattern
    }

    pub(crate) fn is_whole_let_value(&self) -> bool {
        self.traversal.whole_let_value
    }

    pub(super) fn is_inside_invariant_position(&self) -> bool {
        self.traversal.in_invariant_position
    }

    pub(crate) fn declarer(&mut self) -> Declarer<'_> {
        Declarer::new(self.state)
    }

    pub(crate) fn with_scope<T>(&mut self, region: Span, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scopes.push(Some(region));
        let result = f(self);
        self.scopes.pop();
        result
    }

    pub(crate) fn with_use_context<T>(
        &mut self,
        context: UseContext,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = mem::replace(&mut self.traversal.use_context, context);
        let result = f(self);
        self.traversal.use_context = previous;
        result
    }

    pub(crate) fn with_value_context<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with_use_context(UseContext::Value, f)
    }

    pub(crate) fn with_expectation<T>(
        &mut self,
        expectation: Expectation,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.traversal.expectation.replace(expectation);
        let result = f(self);
        self.traversal.expectation = previous;
        result
    }

    pub(crate) fn expectation_at(&self, span: &Span) -> Option<&Expectation> {
        self.traversal
            .expectation
            .as_ref()
            .filter(|expectation| expectation.span == *span)
    }

    pub(crate) fn with_dot_access_base<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.dot_access_base, true);
        let result = f(self);
        self.traversal.dot_access_base = previous;
        result
    }

    pub(crate) fn without_dot_access_base<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.dot_access_base, false);
        let result = f(self);
        self.traversal.dot_access_base = previous;
        result
    }

    pub(crate) fn is_in_name_path(&self) -> bool {
        self.is_dot_access_base() || self.is_callee_context()
    }

    pub(crate) fn without_name_path<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let use_context = match self.traversal.use_context {
            UseContext::Callee => UseContext::Value,
            other => other,
        };
        self.without_dot_access_base(|this| this.with_use_context(use_context, f))
    }

    pub(crate) fn with_pattern<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.in_pattern, true);
        let result = f(self);
        self.traversal.in_pattern = previous;
        result
    }

    pub(crate) fn with_whole_let_value<T>(
        &mut self,
        whole_let_value: bool,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = mem::replace(&mut self.traversal.whole_let_value, whole_let_value);
        let result = f(self);
        self.traversal.whole_let_value = previous;
        result
    }

    pub(crate) fn literal_tree_target(&self) -> Option<&Type> {
        self.traversal.literal_tree_target.as_ref()
    }

    pub(crate) fn with_literal_tree_target<T>(
        &mut self,
        target: &Type,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.traversal.literal_tree_target.replace(target.clone());
        let result = f(self);
        self.traversal.literal_tree_target = previous;
        result
    }

    pub(crate) fn with_file_context<T>(
        &mut self,
        context: FileContext<'_>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let saved = self.state.enter_file_context(self.store, context);
        let result = f(self);
        self.state.exit_file_context(saved);
        result
    }

    pub(crate) fn unify_speculatively<T, E>(
        &mut self,
        f: impl FnOnce(&mut UnificationAttempt<'_, '_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let speculation = self.env.begin_speculation();
        let diagnostics = self.sink.checkpoint();

        let delta = Facts::new(self.facts.allocator());
        let previous = mem::replace(&mut self.state.facts, delta);
        let result = f(&mut UnificationAttempt { context: self });
        let delta = mem::replace(&mut self.state.facts, previous);
        let outcome = if result.is_ok() {
            self.facts.merge(delta);
            SpeculationOutcome::Commit
        } else {
            self.sink.rollback(diagnostics);
            SpeculationOutcome::Rollback
        };

        self.env.end_speculation(speculation, outcome);
        result
    }

    pub(crate) fn with_rollback<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with_speculation(|this| (f(this), SpeculationOutcome::Rollback))
    }

    pub(crate) fn attempt<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        self.with_speculation(|this| {
            let value = f(this);
            let outcome = if value.is_some() {
                SpeculationOutcome::Commit
            } else {
                SpeculationOutcome::Rollback
            };
            (value, outcome)
        })
    }

    fn with_speculation<T>(&mut self, f: impl FnOnce(&mut Self) -> (T, SpeculationOutcome)) -> T {
        let Self {
            state,
            store: _,
            file_obligations,
            accesses: _,
            access_order,
            satisfactions_in_progress,
            reported_immutable,
            binding_mut_facts,
            reported_read_only_writes,
            read_only_constructions,
            traversal,
            generated_expressions: _,
        } = self;

        let TaskState {
            env: _,
            scopes,
            cursor,
            imports,
            sink: _,
            facts,
            project_kind,
            script,
            pending,
            keeps_all_checked_bodies,
        } = &mut **state;

        let mut delta = Facts::new(facts.allocator());
        delta.copy_bindings(facts, scopes.binding_ids());
        let mut saved_task = TaskState {
            env: Default::default(),
            scopes: scopes.clone(),
            cursor: cursor.clone(),
            imports: imports.clone(),
            sink: Default::default(),
            facts: mem::replace(facts, delta),
            project_kind: *project_kind,
            script: *script,
            pending: mem::take(pending),
            keeps_all_checked_bodies: *keeps_all_checked_bodies,
        };

        let diagnostics = state.sink.checkpoint();
        let local_bindings = state
            .scopes
            .binding_ids()
            .filter_map(|id| {
                binding_mut_facts
                    .get(&id)
                    .map(|inference| (id, inference.clone()))
            })
            .collect();
        let saved_binding_inference = mem::replace(binding_mut_facts, local_bindings);
        let file_checkpoint = file_obligations.checkpoint();
        let access_checkpoint = access_order.len();
        let saved_context = (
            satisfactions_in_progress.clone(),
            reported_immutable.clone(),
            reported_read_only_writes.clone(),
            read_only_constructions.clone(),
            traversal.clone(),
        );

        let speculation = self.env.begin_speculation();
        let (value, outcome) = f(self);
        match outcome {
            SpeculationOutcome::Commit => {
                let local = mem::replace(&mut self.binding_mut_facts, saved_binding_inference);
                self.binding_mut_facts.extend(local);
                let delta = mem::replace(&mut self.state.facts, saved_task.facts);
                self.facts.merge(delta);
                let pending = mem::replace(&mut self.state.pending, saved_task.pending);
                self.state.pending.merge(pending);
                self.env
                    .end_speculation(speculation, SpeculationOutcome::Commit);
            }
            SpeculationOutcome::Rollback => {
                self.env
                    .end_speculation(speculation, SpeculationOutcome::Rollback);

                saved_task.env = mem::take(&mut self.state.env);
                self.sink.rollback(diagnostics);
                saved_task.sink = mem::take(&mut self.state.sink);
                *self.state = saved_task;
                self.binding_mut_facts = saved_binding_inference;
                self.file_obligations.rollback(file_checkpoint);
                for id in self.access_order.drain(access_checkpoint..) {
                    self.accesses.remove(&id);
                }
                (
                    self.satisfactions_in_progress,
                    self.reported_immutable,
                    self.reported_read_only_writes,
                    self.read_only_constructions,
                    self.traversal,
                ) = saved_context;
            }
        }
        value
    }

    pub(crate) fn without_diagnostics<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let diagnostics_before = self.sink.checkpoint();
        let result = f(self);
        self.sink.rollback(diagnostics_before);
        result
    }

    pub(crate) fn tracking_diagnostics<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, bool) {
        let checkpoint = self.sink.checkpoint();
        let result = f(self);
        (result, self.sink.has_changed_since(checkpoint))
    }

    pub(crate) fn without_enclosing_loop<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.traversal.loops.enter_boundary(false);
        let result = f(self);
        self.traversal.loops.exit_boundary();
        result
    }

    pub(crate) fn in_defer_block<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.traversal.loops.enter_boundary(true);
        let result = f(self);
        self.traversal.loops.exit_boundary();
        result
    }

    pub(crate) fn in_rejected_go_builtin_args<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.in_rejected_go_builtin_args, true);
        let result = f(self);
        self.traversal.in_rejected_go_builtin_args = previous;
        result
    }

    pub(crate) fn in_constant_expression<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.in_constant_expression, true);
        let result = f(self);
        self.traversal.in_constant_expression = previous;
        result
    }

    pub(super) fn in_invariant_position<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = mem::replace(&mut self.traversal.in_invariant_position, true);
        let result = f(self);
        self.traversal.in_invariant_position = previous;
        result
    }

    pub(super) fn is_writability_invariant(&self) -> bool {
        self.traversal.writability_invariant
    }

    pub(super) fn in_writability_invariant<T>(
        &mut self,
        invariant: bool,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let entered = self.traversal.writability_invariant || invariant;
        let previous = mem::replace(&mut self.traversal.writability_invariant, entered);
        let result = f(self);
        self.traversal.writability_invariant = previous;
        result
    }

    pub(super) fn is_qualifier_variance_flipped(&self) -> bool {
        self.traversal.flipped_writability_variance
    }

    pub(super) fn in_flipped_writability_variance<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.traversal.flipped_writability_variance;
        self.traversal.flipped_writability_variance = !previous;
        let result = f(self);
        self.traversal.flipped_writability_variance = previous;
        result
    }

    pub(crate) fn with_temporary_bindings<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let checkpoint = self.facts.binding_checkpoint();
        let result = f(self);
        self.facts.remove_bindings_from(checkpoint);
        result
    }
}

impl Deref for InferCtx<'_> {
    type Target = TaskState;

    fn deref(&self) -> &Self::Target {
        self.state
    }
}

impl DerefMut for InferCtx<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.state
    }
}
