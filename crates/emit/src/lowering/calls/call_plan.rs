use crate::lookup::facts::callables::CallableDeclaration;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::value_layout::{FunctionLayout, ResultProducer, ValueLayout};
use crate::lowering::abi::CalleeSignature;
use crate::lowering::abi::callable::{CallableAbi, CallableParamAbi};
use crate::lowering::abi::coercion_plan::LayoutChange;
use crate::lowering::calls::call_site::CallSite;
use crate::lowering::definitions::interface_adapter::MethodUse;
use crate::lowering::planner::queries::PlannerQueries;
use syntax::ast::Expression;
use syntax::package_id::is_go_import;
use syntax::program::SlotOrigin;
use syntax::program::{CallOperation, CheckedCallee};
use syntax::resolution::{CalleeName, resolved_callee};
use syntax::types::{CompoundKind, FunctionParameter, Type, TypeScheme};

#[derive(Debug)]
pub(in crate::lowering) struct CallPlan<'a, 'e> {
    pub(in crate::lowering) site: CallSite<'e>,
    pub(in crate::lowering) resolved: ResolvedCallee<'a>,
    pub(in crate::lowering) arguments: Vec<ArgumentPlan>,
}

impl CallPlan<'_, '_> {
    pub(in crate::lowering) fn wraps_result(&self) -> bool {
        self.resolved.abi.result.is_lowered()
    }
}

#[derive(Debug)]
pub(in crate::lowering) struct ResolvedCallee<'a> {
    pub(in crate::lowering) origin: CallableOrigin<'a>,
    pub(in crate::lowering) declaration: Option<CallableDeclaration<'a>>,
    pub(in crate::lowering) instantiated: Type,
    pub(in crate::lowering) receiver_offset: usize,
    pub(in crate::lowering) abi: CallableAbi,
    pub(in crate::lowering) is_prelude_dispatch: bool,
}

impl ResolvedCallee<'_> {
    pub(in crate::lowering) fn declared_type(&self) -> Option<&TypeScheme> {
        self.declaration.map(CallableDeclaration::ty)
    }

    pub(in crate::lowering) fn function_layout(&self, facts: &EmitFacts<'_>) -> FunctionLayout {
        FunctionLayout {
            producer: self.origin.producer(),
            ..self.abi.function_layout(facts)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::lowering) enum CallableOrigin<'a> {
    GoInterop,
    Source(&'a CallOperation),
}

impl CallableOrigin<'_> {
    pub(in crate::lowering) fn producer(self) -> ResultProducer {
        match self {
            CallableOrigin::GoInterop => ResultProducer::Go,
            CallableOrigin::Source(_) => ResultProducer::Lisette,
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::lowering) enum ArgumentPlan {
    Direct,
    LayoutChange(Box<ArgumentSlotLayoutChange>),
}

#[derive(Debug, Clone)]
pub(in crate::lowering) struct FunctionLayoutChange {
    pub(in crate::lowering) source: FunctionLayout,
    pub(in crate::lowering) target: FunctionLayout,
}

impl FunctionLayoutChange {
    pub(in crate::lowering) fn into_argument(
        self,
        function_type: Type,
    ) -> ArgumentSlotLayoutChange {
        ArgumentSlotLayoutChange {
            target: ValueLayout::Function {
                function_type,
                layout: self.target.clone(),
            },
            change: LayoutChange::Function {
                source: Box::new(self.source),
                target: Box::new(self.target),
            },
            source: ArgumentValueSource::Callable,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::lowering) enum ArgumentValueSource {
    Lisette,
    GoPhysical,
    GoSlot,
    Callable,
}

#[derive(Debug, Clone)]
pub(in crate::lowering) struct ArgumentSlotLayoutChange {
    pub(in crate::lowering) target: ValueLayout,
    pub(in crate::lowering) change: LayoutChange,
    pub(in crate::lowering) source: ArgumentValueSource,
}

struct ParamAbiSource<'s> {
    declared: Option<&'s [FunctionParameter]>,
    receiver_offset: usize,
    callee_id: Option<&'s CalleeName>,
    origin: CallableOrigin<'s>,
    binding: Option<&'s FunctionLayout>,
}

struct ParamSlot {
    declared: Option<Type>,
    origin: SlotOrigin,
    layout: ValueLayout,
}

fn callee_return_slot<'r>(
    facts: &'r EmitFacts<'_>,
    origin: &CallableOrigin<'_>,
    id: Option<&CalleeName>,
    declared_return: Option<&'r Type>,
    return_type: &Type,
) -> (SlotOrigin, Option<&'r Type>) {
    if !matches!(origin, CallableOrigin::GoInterop) {
        return (SlotOrigin::Lisette, declared_return);
    }
    match id.and_then(|id| facts.go_callable_return_slot(id)) {
        Some(slot) => (slot.origin, Some(&slot.declared_type)),
        None => (
            SlotOrigin::of_go_declaration(
                SlotOrigin::GoReturn,
                declared_return.unwrap_or(return_type),
            ),
            declared_return,
        ),
    }
}

pub(in crate::lowering) fn is_prelude_dispatch(
    id: Option<&CalleeName>,
    origin: &CallableOrigin<'_>,
) -> bool {
    id.is_some_and(CalleeName::is_prelude)
        || matches!(
            origin,
            CallableOrigin::Source(
                CallOperation::NativeConstructor { .. } | CallOperation::Native { .. }
            )
        )
}

impl<'a> PlannerQueries<'_, 'a> {
    pub(in crate::lowering) fn plan_call<'e>(&self, site: CallSite<'e>) -> CallPlan<'a, 'e> {
        let args = site.args;
        let resolved = self.resolve_call_callee(site.callee);
        let arguments = args
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                let param = resolved.abi.param(index);
                self.plan_argument(argument, &resolved, param)
            })
            .collect();

        CallPlan {
            site,
            resolved,
            arguments,
        }
    }

    fn resolve_call_callee(&self, callee: &Expression) -> ResolvedCallee<'a> {
        let checked = self.facts.checked(callee).callee();
        let origin = if self.is_go_callable(callee) {
            CallableOrigin::GoInterop
        } else {
            CallableOrigin::Source(&checked.operation)
        };
        self.resolve_callee(
            callee,
            origin,
            checked.name.clone(),
            checked.receiver_offset(),
            MethodUse::Call,
        )
    }

    fn resolve_callee(
        &self,
        function: &Expression,
        origin: CallableOrigin<'a>,
        id: Option<CalleeName>,
        receiver_offset: usize,
        method_use: MethodUse,
    ) -> ResolvedCallee<'a> {
        let callee_ty = function
            .type_ref()
            .expect("internal error: a callee has a type");
        let declaration = id.as_ref().map(|id| self.facts.callable(id));
        let alias_declaration = self.facts.function_alias_declaration(callee_ty);
        let declared_type = declaration
            .map(|declaration| &declaration.ty().body)
            .or(alias_declaration.as_ref());
        let instantiated = self
            .facts
            .resolve_to_function_type(callee_ty)
            .expect("a callee must have a function type");
        let instantiated_function = instantiated
            .as_function_type()
            .expect("a callee must have a function type");
        let declared_function = declared_type.and_then(Type::as_function_type);
        let declared_params = declared_function.map(|function| function.params.as_slice());
        let declared_return = declared_function.map(|function| function.return_type.as_ref());
        let binding = self.callee_value_layout(function);
        let converts = method_use == MethodUse::Call
            && self.facts.checked(function).callee().operation == CallOperation::TypeConversion;
        let (params, return_type) = if converts {
            (vec![self.conversion_param(callee_ty)], callee_ty)
        } else {
            (
                self.build_param_abi(
                    &instantiated,
                    ParamAbiSource {
                        declared: declared_params,
                        receiver_offset,
                        callee_id: id.as_ref(),
                        origin,
                        binding: binding.as_ref(),
                    },
                ),
                instantiated_function.return_type.as_ref(),
            )
        };
        let abi = match &binding {
            Some(layout) => CallableAbi {
                params,
                result: layout.return_abi(),
                return_layout: (*layout.result_layout).clone(),
                result_declaration: layout.result_declaration.clone(),
            },
            None => self.callable_abi(
                params,
                CalleeSignature {
                    callee: function,
                    origin: &origin,
                    named: id.as_ref().zip(declaration),
                    function: instantiated_function,
                    declared_return,
                    return_type,
                    method_use,
                },
            ),
        };
        let is_prelude_dispatch = is_prelude_dispatch(id.as_ref(), &origin);

        ResolvedCallee {
            origin,
            declaration,
            instantiated,
            receiver_offset,
            abi,
            is_prelude_dispatch,
        }
    }

    fn callee_value_layout(&self, function: &Expression) -> Option<FunctionLayout> {
        if self.names_definition(function) {
            return None;
        }
        let computed = self.known_function_layout(function)?;
        let ValueLayout::Function { layout, .. } = computed.underlying() else {
            return None;
        };
        Some(layout.clone())
    }

    pub(in crate::lowering) fn call_function_layout(
        &self,
        callee: &Expression,
    ) -> Option<ValueLayout> {
        let layout = self.resolve_call_callee(callee).abi.return_layout;
        matches!(layout.underlying(), ValueLayout::Function { .. }).then_some(layout)
    }

    fn conversion_param(&self, callee_ty: &Type) -> CallableParamAbi {
        CallableParamAbi {
            instantiated: callee_ty.clone(),
            declared: None,
            origin: SlotOrigin::Lisette,
            layout: self
                .facts
                .value_layout(callee_ty, SlotOrigin::Lisette)
                .underlying()
                .clone(),
            variadic: None,
        }
    }

    fn callable_abi(
        &self,
        params: Vec<CallableParamAbi>,
        signature: CalleeSignature<'_, '_>,
    ) -> CallableAbi {
        let (return_origin, return_declaration) = callee_return_slot(
            self.facts,
            signature.origin,
            signature.named.map(|(id, _)| id),
            signature.declared_return,
            signature.return_type,
        );
        let return_type = signature.return_type;
        let result = self.callee_return_abi(signature);
        let return_layout = self.facts.callable_result_layout(
            return_type,
            return_origin,
            return_declaration,
            &result,
        );
        CallableAbi {
            params,
            result,
            return_layout,
            result_declaration: return_declaration.cloned(),
        }
    }

    pub(in crate::lowering) fn resolve_callable_value(
        &self,
        expression: &Expression,
    ) -> Option<ResolvedCallee<'a>> {
        self.facts
            .resolve_to_function_type(&expression.get_type())?;
        let origin = if self.is_go_callable(expression) {
            CallableOrigin::GoInterop
        } else {
            CallableOrigin::Source(&CallOperation::Function)
        };
        let (id, _) = self.resolve_callee_definition(expression);
        let receiver_offset = self
            .facts
            .checked(expression)
            .function_value()
            .map_or(0, CheckedCallee::receiver_offset);
        Some(self.resolve_callee(expression, origin, id, receiver_offset, MethodUse::Value))
    }

    pub(in crate::lowering) fn is_go_callable(&self, expression: &Expression) -> bool {
        resolved_callee(expression).is_some_and(|name| name.is_go())
            || self
                .scope
                .binding_layout(expression)
                .is_some_and(ValueLayout::is_go_function)
            || self.constructs_go_newtype(expression)
            || self.go_bound_requirement(expression).is_some()
            || self
                .facts
                .function_type_origin(&expression.get_type(), SlotOrigin::Lisette)
                .declared_by_go()
    }

    fn constructs_go_newtype(&self, expression: &Expression) -> bool {
        matches!(
            self.facts.checked(expression).function_value(),
            Some(CheckedCallee {
                operation: CallOperation::TupleStructConstructor {
                    owner,
                    is_newtype: true,
                },
                ..
            }) if is_go_import(owner)
        )
    }

    pub(in crate::lowering) fn call_target_is_go(&self, expression: &Expression) -> bool {
        matches!(
            expression,
            Expression::Call { expression: callee, .. }
                if self.is_go_callable(callee)
        )
    }

    fn build_param_abi(
        &self,
        instantiated: &Type,
        source: ParamAbiSource<'_>,
    ) -> Vec<CallableParamAbi> {
        let parameters = &instantiated
            .as_function_type()
            .expect("a callee must have a function type")
            .params;
        let variadic_element = instantiated.is_variadic();
        parameters
            .iter()
            .enumerate()
            .map(|(index, instantiated)| {
                let slot = self.param_slot(&source, index, &instantiated.ty);
                let element = (index + 1 == parameters.len())
                    .then(|| variadic_element.clone())
                    .flatten();
                match element {
                    Some(element) => variadic_param_abi(slot, element),
                    None => CallableParamAbi {
                        instantiated: instantiated.ty.clone(),
                        declared: slot.declared,
                        origin: slot.origin,
                        layout: slot.layout,
                        variadic: None,
                    },
                }
            })
            .collect()
    }

    fn param_slot(
        &self,
        source: &ParamAbiSource<'_>,
        index: usize,
        instantiated: &Type,
    ) -> ParamSlot {
        if let Some(layout) = source
            .binding
            .and_then(|binding| binding.parameters.get(index))
        {
            return ParamSlot {
                declared: None,
                origin: SlotOrigin::GoParameter,
                layout: layout.clone(),
            };
        }
        let position = source.receiver_offset + index;
        let declared = source
            .declared
            .and_then(|params| params.get(position))
            .map(|param| param.ty.clone());
        let from_go = matches!(source.origin, CallableOrigin::GoInterop);
        let catalog_slot = if from_go {
            source
                .callee_id
                .and_then(|id| self.facts.go_callable_parameter(id, position))
        } else {
            None
        };

        let origin = catalog_slot.map_or_else(
            || {
                if from_go {
                    SlotOrigin::of_go_declaration(
                        SlotOrigin::GoParameter,
                        declared.as_ref().unwrap_or(instantiated),
                    )
                } else {
                    SlotOrigin::Lisette
                }
            },
            |slot| slot.origin,
        );

        let layout = catalog_slot
            .map(|slot| {
                self.facts
                    .value_layout_with_declaration(instantiated, origin, &slot.declared_type)
            })
            .or_else(|| {
                declared.as_ref().map(|declared| {
                    self.facts
                        .value_layout_with_declaration(instantiated, origin, declared)
                })
            })
            .unwrap_or_else(|| self.facts.value_layout(instantiated, origin));

        ParamSlot {
            declared,
            origin,
            layout,
        }
    }
}

fn variadic_param_abi(slot: ParamSlot, element: Type) -> CallableParamAbi {
    let declared_element = slot.declared.map(|declared| {
        if declared.is_native(CompoundKind::VarArgs) {
            declared
                .inner()
                .expect("a variadic parameter has an element type")
        } else {
            declared
        }
    });

    let element_layout = slot
        .layout
        .element()
        .unwrap_or_else(|| {
            panic!(
                "internal error: the variadic layout {:?} has no element layout",
                slot.layout
            )
        })
        .clone();
    CallableParamAbi {
        instantiated: element,
        declared: declared_element,
        origin: slot.origin,
        layout: element_layout,
        variadic: Some(slot.layout),
    }
}
