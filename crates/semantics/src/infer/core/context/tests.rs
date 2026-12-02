use super::*;
use crate::infer::core::context::file_obligations::{
    FileObligationState, SelectExhaustivenessObligation,
};
use crate::infer::core::unify::UnifyError;
use crate::model::store;
use crate::task::EnvResolve;
use syntax::types::ErrorReported;

#[test]
#[should_panic(expected = "cannot enqueue work after the file inference phase")]
fn discharged_file_rejects_new_obligations() {
    let mut checks = FileObligationState::default();
    let _completed = checks.discharge();
    checks
        .obligations_mut()
        .select_exhaustiveness
        .push(SelectExhaustivenessObligation {
            result_ty: Type::int(),
            span: Span::dummy(),
        });
}

#[test]
fn rollback_restores_facts_usages_and_diagnostics() {
    use crate::model::facts::BindingOrigin;
    use syntax::ast::BindingKind;

    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut context = InferCtx::new(&mut task, &store);
    let binding = context.facts.add_binding(
        "value".into(),
        Span::dummy(),
        BindingKind::Let { mutable: true },
        BindingOrigin::Name {
            in_typedef_file: false,
            shorthand_field: false,
        },
        None,
    );
    context
        .scopes
        .current_mut()
        .insert_binding("value".into(), Type::int(), binding, true);
    context
        .sink
        .push(diagnostics::LisetteDiagnostic::error("before"));
    let before = format!("{:?}", context.facts);
    context.with_rollback(|context| {
        assert_eq!(context.facts.binding(binding).unwrap().name, "value");
        assert!(!context.facts.binding(binding).unwrap().used);
        context.facts.mark_used(binding);
        assert!(context.facts.binding(binding).unwrap().used);
        context.facts.mark_mutated_directly(binding);
        context.facts.add_usage(Span::dummy(), Span::dummy());
        context.facts.add_function_span(Span::dummy());
        context.with_speculation(|context| {
            context.facts.mark_method_used_for_interface(
                "pkg".into(),
                "method".into(),
                "Owner".into(),
                true,
            );
            context
                .sink
                .push(diagnostics::LisetteDiagnostic::error("nested commit"));
            ((), SpeculationOutcome::Commit)
        });
    });
    assert_eq!(format!("{:?}", context.facts), before);
    let diagnostics = task.sink.into_diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].plain_message(), "before");
}

#[test]
fn unification_attempt_rolls_back_partial_binding_and_nested_facts() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut context = InferCtx::new(&mut task, &store);
    let variable = context.new_type_var();
    let before = format!("{:?}", context.facts);
    let result = context.unify_speculatively(|attempt| {
        attempt.try_unify(&variable, &Type::int(), &Span::dummy())?;

        attempt.context.unify_speculatively(|nested| {
            nested.context.facts.add_usage(Span::dummy(), Span::dummy());
            nested
                .context
                .sink
                .push(diagnostics::LisetteDiagnostic::error("nested"));
            Ok::<_, UnifyError>(())
        })?;
        attempt.try_unify(&variable, &Type::string(), &Span::dummy())
    });
    assert!(result.is_err());
    assert_eq!(variable.resolve_in(&context.env), variable);
    assert_eq!(format!("{:?}", context.facts), before);
    assert!(task.sink.into_diagnostics().is_empty());
}

#[test]
fn failed_speculation_rolls_back_diagnostics() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let result: Result<(), ()> = {
        let mut context = InferCtx::new(&mut task, &store);
        context
            .sink
            .push(diagnostics::LisetteDiagnostic::error("before"));
        context.with_speculation(|context| {
            context
                .sink
                .push(diagnostics::LisetteDiagnostic::error("speculative"));
            (Err(()), SpeculationOutcome::Rollback)
        })
    };

    assert!(result.is_err());
    let diagnostics = task.sink.into_diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].plain_message(), "before");
}

#[test]
fn rollback_undoes_a_nested_commit_without_losing_outer_changes() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut context = InferCtx::new(&mut task, &store);
    let outer = context.new_type_var();
    let inner = context.new_type_var();
    let span = Span::dummy();

    context.with_speculation(|context| {
        context.try_unify(&outer, &Type::int(), &span).unwrap();
        let observed = context.with_rollback(|context| {
            context.with_speculation(|context| {
                context.try_unify(&inner, &Type::string(), &span).unwrap();
                context
                    .sink
                    .push(diagnostics::LisetteDiagnostic::error("probe"));
                (inner.resolve_in(&context.env), SpeculationOutcome::Commit)
            })
        });
        assert_eq!(observed, Type::string());
        assert_eq!(inner.resolve_in(&context.env), inner);
        ((), SpeculationOutcome::Commit)
    });

    assert_eq!(outer.resolve_in(&context.env), Type::int());
    assert!(task.sink.into_diagnostics().is_empty());
}

#[test]
fn successful_speculation_keeps_diagnostics() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let result: Result<(), ()> = InferCtx::new(&mut task, &store).with_speculation(|context| {
        context
            .sink
            .push(diagnostics::LisetteDiagnostic::error("reported"));
        (Ok(()), SpeculationOutcome::Commit)
    });

    assert!(result.is_ok());
    let diagnostics = task.sink.into_diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].plain_message(), "reported");
}

#[test]
fn unification_resolves_bound_variables_before_comparing_either_side() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut ctx = InferCtx::new(&mut task, &store);
    let a = ctx.new_type_var();
    let b = ctx.new_type_var();
    let span = Span::dummy();
    ctx.try_unify(&a, &b, &span).unwrap();
    ctx.try_unify(&Type::int(), &b, &span).unwrap();

    assert_eq!(a.resolve_in(&ctx.env), Type::int());
    assert_eq!(
        ctx.try_unify(&a, &Type::string(), &span),
        Err(UnifyError::TypeMismatch)
    );
    assert_eq!(
        ctx.try_unify(&Type::string(), &a, &span),
        Err(UnifyError::TypeMismatch)
    );
}

#[test]
fn unification_rejects_recursive_bindings_through_variable_chains() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut ctx = InferCtx::new(&mut task, &store);
    let a = ctx.new_type_var();
    let b = ctx.new_type_var();
    let span = Span::dummy();
    ctx.try_unify(&a, &b, &span).unwrap();

    assert_eq!(
        ctx.try_unify(&b, &Type::Tuple(vec![a.clone()]), &span),
        Err(UnifyError::InfiniteType)
    );
    assert_eq!(b.resolve_in(&ctx.env), b);
    assert_eq!(ctx.try_unify(&a, &a, &span), Ok(()));
}

#[test]
fn error_unification_reaches_variables_inside_arrays() {
    let mut task = TaskState::for_package(store::ENTRY_PACKAGE_ID);
    let store = Store::new();
    let mut ctx = InferCtx::new(&mut task, &store);
    let element = ctx.new_type_var();
    let array = Type::Array {
        length: 2,
        element: Box::new(element.clone()),
    };

    ctx.try_unify(
        &Type::Error(ErrorReported::unchecked()),
        &array,
        &Span::dummy(),
    )
    .unwrap();

    assert_eq!(
        element.resolve_in(&ctx.env),
        Type::Error(ErrorReported::unchecked())
    );
}
