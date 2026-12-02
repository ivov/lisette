use super::*;
use syntax::ast::BindingKind;

fn span(offset: u32) -> Span {
    Span::new(0, offset, 1)
}

#[test]
fn merge_preserves_unique_binding_ids_across_tasks() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut a = Facts::new(allocator.clone());
    let mut b = Facts::new(allocator.clone());

    let a_id = a.add_binding(
        "a".into(),
        span(0),
        BindingKind::Let { mutable: false },
        BindingOrigin::Name {
            in_typedef_file: false,
            shorthand_field: false,
        },
        None,
    );
    let b_id = b.add_binding(
        "b".into(),
        span(1),
        BindingKind::Let { mutable: false },
        BindingOrigin::Name {
            in_typedef_file: false,
            shorthand_field: false,
        },
        None,
    );
    assert_ne!(a_id, b_id);

    a.merge(b);
    assert_eq!(a.bindings.len(), 2);
    assert!(a.bindings.contains_key(&a_id));
    assert!(a.bindings.contains_key(&b_id));
}

#[test]
fn direct_mutation_does_not_downgrade_alias_mutation() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut facts = Facts::new(allocator);
    let id = facts.add_binding(
        "value".into(),
        span(0),
        BindingKind::Let { mutable: true },
        BindingOrigin::Name {
            in_typedef_file: false,
            shorthand_field: false,
        },
        None,
    );

    facts.mark_alias_mutated(id);
    facts.mark_mutated_directly(id);

    assert_eq!(
        facts.bindings[&id].mutation,
        Some(BindingMutation::ThroughAlias)
    );
}

#[test]
fn write_through_reference_does_not_downgrade_rebind() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut facts = Facts::new(allocator);
    let id = facts.add_binding(
        "ctx".into(),
        span(0),
        BindingKind::Let { mutable: true },
        BindingOrigin::Name {
            in_typedef_file: false,
            shorthand_field: false,
        },
        None,
    );

    facts.mark_mutated_directly(id);
    facts.mark_written_through(id);

    assert_eq!(facts.bindings[&id].mutation, Some(BindingMutation::Direct));
}

#[test]
fn merge_extends_vec_facts() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut a = Facts::new(allocator.clone());
    let mut b = Facts::new(allocator);

    a.add_always_failing_try_block(span(0));
    b.add_always_failing_try_block(span(1));
    b.add_always_failing_try_block(span(2));

    a.merge(b);
    assert_eq!(a.always_failing_try_blocks.len(), 3);
}

#[test]
fn merge_deduplicates_usages() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut a = Facts::new(allocator.clone());
    let mut b = Facts::new(allocator);

    a.add_usage(span(10), span(0));
    b.add_usage(span(10), span(0));
    b.add_usage(span(20), span(0));

    a.merge(b);
    assert_eq!((&a.usages).into_iter().count(), 2);
}

#[test]
fn merge_deduplicates_pattern_error_spans() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut a = Facts::new(allocator.clone());
    let mut b = Facts::new(allocator);

    a.pattern_error_spans.insert(span(0));
    b.pattern_error_spans.insert(span(0));
    b.pattern_error_spans.insert(span(1));

    a.merge(b);
    assert_eq!(a.pattern_error_spans.len(), 2);
}

#[test]
fn merge_combines_interface_method_impl_types() {
    let allocator = Arc::new(BindingIdAllocator::new());
    let mut a = Facts::new(allocator.clone());
    let mut b = Facts::new(allocator);

    a.mark_method_used_for_interface("m".into(), "f".into(), "A".into(), false);
    b.mark_method_used_for_interface("m".into(), "f".into(), "A".into(), true);
    b.mark_method_used_for_interface("m".into(), "f".into(), "B".into(), false);
    b.mark_method_used_for_interface("m".into(), "g".into(), "C".into(), true);

    a.merge(b);
    let methods = &a.interface_satisfied_methods["m"];
    assert_eq!(methods.len(), 2);
    assert_eq!(methods["f"].impl_type_names().count(), 2);
    assert_eq!(methods["g"].impl_type_names().count(), 1);
    assert!(methods["f"].matches_by_source_name("A"));
}
