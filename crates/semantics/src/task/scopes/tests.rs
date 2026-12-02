use super::*;
use syntax::types::ErrorReported;

#[test]
fn shadowing_replaces_all_value_metadata() {
    let mut scopes = Scopes::new();
    scopes.current_mut().insert_binding(
        "value".into(),
        Type::Error(ErrorReported::unchecked()),
        BindingId::new(1),
        true,
    );

    scopes.push();
    scopes.current_mut().insert_binding(
        "value".into(),
        Type::Error(ErrorReported::unchecked()),
        BindingId::new(2),
        false,
    );

    assert_eq!(scopes.lookup_binding_id("value"), Some(BindingId::new(2)));
    assert!(!scopes.is_mutable_binding("value"));
    assert!(!scopes.is_local_const("value"));

    scopes.current_mut().insert_const(
        "value".into(),
        Type::Error(ErrorReported::unchecked()),
        BindingId::new(99),
    );

    assert_eq!(scopes.lookup_binding_id("value"), Some(BindingId::new(99)));
    assert!(!scopes.is_mutable_binding("value"));
    assert!(scopes.is_local_const("value"));
}

#[test]
fn non_binding_shadow_stops_capture_lookup() {
    let mut scopes = Scopes::new();
    scopes.current_mut().insert_binding(
        "value".into(),
        Type::Error(ErrorReported::unchecked()),
        BindingId::new(1),
        true,
    );

    scopes.push();
    scopes.set_fn_return_type(Type::Error(ErrorReported::unchecked()));
    scopes
        .current_mut()
        .insert_value("value".into(), Type::Error(ErrorReported::unchecked()));

    assert_eq!(scopes.lookup_binding_id("value"), None);
    assert!(!scopes.binding_crosses_function_boundary("value"));
}

#[test]
fn named_test_context_always_provides_a_handle() {
    let mut scopes = Scopes::new();

    scopes.set_test_fn_name("example".into());

    assert!(scopes.has_test_context());
    assert_eq!(scopes.test_fn_name(), Some("example"));
}

#[test]
fn popping_a_scope_reveals_the_enclosing_test_context() {
    let mut scopes = Scopes::new();
    scopes.set_test_fn_name("outer".into());
    scopes.push();
    scopes.set_test_fn_name("inner".into());

    scopes.pop();

    assert_eq!(scopes.test_fn_name(), Some("outer"));
}

#[test]
fn known_try_carrier_replaces_an_unknown_observation() {
    let mut usage = TryUsage::default();
    usage.update_carrier_and_detect_mismatch(None);

    let mismatched = usage.update_carrier_and_detect_mismatch(Some(TryCarrier::Result));

    assert_eq!(
        (usage, mismatched),
        (TryUsage::Carrier(TryCarrier::Result), false)
    );
}

#[test]
fn conflicting_try_carrier_does_not_replace_the_first_carrier() {
    let mut usage = TryUsage::Carrier(TryCarrier::Result);

    let mismatched = usage.update_carrier_and_detect_mismatch(Some(TryCarrier::Option));

    assert_eq!(
        (usage, mismatched),
        (TryUsage::Carrier(TryCarrier::Result), true)
    );
}

#[test]
fn impl_receiver_lifetime_is_tied_to_its_scope() {
    let mut scopes = Scopes::new();
    scopes.push();
    scopes.set_impl_receiver_type(Type::Error(ErrorReported::unchecked()));
    scopes.push();

    assert!(scopes.impl_receiver_type().is_some());

    scopes.pop();
    scopes.pop();
    assert!(scopes.impl_receiver_type().is_none());
}

#[test]
fn nested_recover_preserves_enclosing_try_context() {
    let mut scopes = Scopes::new();
    scopes.set_try_block_context(TryBlockContext {
        ok_ty: Type::Error(ErrorReported::unchecked()),
        err_ty: Type::Error(ErrorReported::unchecked()),
        usage: TryUsage::Unused,
        entry_loop_depth: 1,
    });
    scopes.push();
    scopes.set_recover_block_context(RecoverBlockContext {
        entry_loop_depth: 2,
    });

    assert_eq!(
        scopes
            .lookup_try_block_context()
            .map(|ctx| ctx.entry_loop_depth),
        Some(1)
    );
    assert_eq!(
        scopes
            .lookup_recover_block_context()
            .map(|ctx| ctx.entry_loop_depth),
        Some(2)
    );

    scopes.mark_lambda_scope();
    assert!(scopes.lookup_try_block_context().is_some());
    scopes.set_fn_return_type(Type::unit());
    assert!(scopes.lookup_try_block_context().is_none());
    assert!(scopes.lookup_try_block_context_mut().is_none());
    assert!(scopes.lookup_recover_block_context().is_some());
    assert_eq!(
        scopes.lookup_fallible_block_kind(),
        Some(FallibleBlockKind::Recover)
    );
    scopes.pop();
    assert_eq!(
        scopes.lookup_fallible_block_kind(),
        Some(FallibleBlockKind::Try)
    );
}

#[test]
fn type_parameters_keep_independent_bounds_by_name() {
    let mut scopes = Scopes::new();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_type_param("U", Span::dummy());
    scopes.insert_parameter_bound("T", Type::int());
    scopes.insert_parameter_bound("U", Type::string());

    assert!(scopes.has_type_param("T"));
    assert!(scopes.has_type_param("U"));
    assert_eq!(scopes.bounds_on_param("T"), [Type::int()]);
    assert_eq!(scopes.bounds_on_param("U"), [Type::string()]);
}

#[test]
fn inner_type_parameter_shadows_outer_bounds_without_declaring_its_own() {
    let mut scopes = Scopes::new();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::Error(ErrorReported::unchecked()));
    scopes.push();
    scopes.insert_type_param("T", Span::dummy());

    assert_eq!(scopes.visible_parameter_bounds().count(), 0);
    assert!(scopes.bounds_on_param("T").is_empty());
}

#[test]
fn popping_type_parameter_scope_restores_outer_bounds() {
    let mut scopes = Scopes::new();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::Error(ErrorReported::unchecked()));
    scopes.push();
    scopes.insert_type_param("T", Span::dummy());

    scopes.pop();

    assert_eq!(
        scopes.bounds_on_param("T"),
        [Type::Error(ErrorReported::unchecked())]
    );
}

#[test]
fn redeclaring_a_parameter_does_not_resurrect_its_bounds_after_pop() {
    let mut scopes = Scopes::new();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::int());
    scopes.push();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::string());
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::bool());

    scopes.pop();

    assert_eq!(scopes.bounds_on_param("T"), [Type::int()]);
    assert!(scopes.has_type_param("T"));
}

#[test]
fn visible_bounds_use_the_nearest_parameter_and_keep_unshadowed_parameters() {
    let mut scopes = Scopes::new();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::int());
    scopes.insert_type_param("U", Span::dummy());
    scopes.insert_parameter_bound("U", Type::string());
    scopes.push();
    scopes.insert_type_param("T", Span::dummy());
    scopes.insert_parameter_bound("T", Type::bool());
    scopes.insert_parameter_bound("T", Type::bool());

    let bounds: FxHashMap<_, _> = scopes.visible_parameter_bounds().collect();

    assert_eq!(bounds["T"], [Type::bool()]);
    assert_eq!(bounds["U"], [Type::string()]);
}
