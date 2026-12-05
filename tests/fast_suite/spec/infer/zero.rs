use crate::spec::infer::*;

#[test]
fn zero_of_int() {
    infer("zero<int>()").assert_last_type(int_type());
}

#[test]
fn zero_of_string() {
    infer("zero<string>()").assert_last_type(string_type());
}

#[test]
fn zero_of_slice() {
    infer("zero<Slice<int>>()").assert_last_type(slice_type(int_type()));
}

#[test]
fn zero_of_array() {
    infer("zero<Array<int, 3>>()").assert_last_type(array_type(3, int_type()));
}

#[test]
fn zero_of_a_wrapper_around_a_zeroable_parameter() {
    for wrapper in ["Array<T, 2>", "Slice<T>", "Option<T>", "(T, int)"] {
        infer(&format!(
            "fn f<T: Zeroable>() -> {wrapper} {{ zero<{wrapper}>() }}"
        ))
        .assert_no_errors();
    }
    infer("struct Box<T> { v: T }\nfn f<T: Zeroable>() -> Box<T> { zero<Box<T>>() }")
        .assert_no_errors();
}

#[test]
fn zero_of_a_wrapper_around_a_parameter_that_is_not_zeroable() {
    infer("fn f<T>() -> Array<T, 2> { zero<Array<T, 2>>() }")
        .assert_infer_code("not_zeroable_bound");
    infer("struct Box<T> { v: T }\nfn f<T: Comparable>() -> Box<T> { zero<Box<T>>() }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_struct() {
    infer("struct Point { x: int, y: int }\nfn f() { let _ = zero<Point>() }").assert_no_errors();
}

#[test]
fn zero_takes_its_type_from_the_annotation() {
    infer("let n: int = zero(); n").assert_last_type(int_type());
}

#[test]
fn zero_of_type_parameter_under_bound() {
    infer("fn empty<T: Zeroable>() -> T { zero<T>() }").assert_no_errors();
}

#[test]
fn zero_of_type_parameter_without_bound() {
    infer("fn empty<T>() -> T { zero<T>() }").assert_infer_code("missing_bound_on_param");
}

#[test]
fn zero_forwarded_to_a_bounded_callee_needs_its_own_bound() {
    infer("fn empty<T: Zeroable>() -> T { zero<T>() }\nfn forward<T>() -> T { empty<T>() }")
        .assert_infer_code("missing_bound_on_param");
}

#[test]
fn zero_of_ref_is_rejected() {
    infer("zero<Ref<int>>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_map_is_rejected() {
    infer("zero<Map<string, int>>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_function_is_rejected() {
    infer("zero<fn(int) -> int>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_unknown_is_rejected() {
    infer("zero<Unknown>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_error_is_rejected() {
    infer("zero<error>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_interface_is_rejected() {
    infer("interface Speaker { fn Speak() -> string }\nfn f() { let _ = zero<Speaker>() }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_enum_is_rejected() {
    infer("enum Color { Red, Green }\nfn f() { let _ = zero<Color>() }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn a_bad_type_argument_does_not_cascade_a_zero_error() {
    infer("fn f() { let _ = zero<Array<3, int>>() }")
        .assert_infer_code_count("not_zeroable_bound", 0)
        .assert_infer_code("integer_in_type_position");
}

#[test]
fn zero_as_a_bare_value_is_rejected_like_other_prelude_functions() {
    infer("fn f() { let g: fn() -> int = zero\nlet _ = g }")
        .assert_infer_code("native_constructor_value");
}

#[test]
fn zero_of_enum_with_a_default_variant_is_accepted() {
    infer("enum Color { Red, #[default] Green }\nfn f() { let _ = zero<Color>() }")
        .assert_no_errors();
}

#[test]
fn zeroable_bound_admits_an_enum_with_a_default_variant() {
    infer(
        "enum Color { Red, #[default] Green }\nfn make<T: Zeroable>() -> T { zero<T>() }\nfn f() { let _ = make<Color>() }",
    )
    .assert_no_errors();
}

#[test]
fn zero_of_channel_is_rejected() {
    infer("zero<Channel<int>>()").assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_rejection_reaches_through_a_struct_field() {
    infer("struct HasFn { f: fn(int) -> int }\nfn f() { let _ = zero<HasFn>() }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_rejection_reaches_through_a_map_field() {
    infer("struct HasMap { m: Map<string, int> }\nfn f() { let _ = zero<HasMap>() }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_without_a_type_argument_is_rejected() {
    infer("fn f() { let _ = zero() }").assert_infer_code("unconstrained_type_param");
}

#[test]
fn zero_of_option_is_none() {
    infer("zero<Option<int>>()").assert_no_errors();
}

#[test]
fn zero_of_option_of_ref_is_none() {
    infer("zero<Option<Ref<int>>>()").assert_no_errors();
}

#[test]
fn zero_infers_a_bounded_parameter_from_a_later_assignment() {
    infer("fn f<T: Zeroable>(v: T) -> T { let mut x = zero()\n  x = v\n  x }").assert_no_errors();
}

#[test]
fn zero_infers_an_unbounded_parameter_from_a_later_assignment_and_rejects_it() {
    infer("fn f<T>(v: T) -> T { let mut x = zero()\n  x = v\n  x }")
        .assert_infer_code("missing_bound_on_param");
}

#[test]
fn zero_of_unit_is_allowed() {
    infer("fn f() { let u = zero<()>()\n  let _ = u }").assert_no_errors();
}

#[test]
fn zero_inferred_as_unknown_is_rejected_like_the_written_form() {
    infer("import \"go:fmt\"\nfn f() { let x = zero()\n  fmt.Println(x) }")
        .assert_infer_code("not_zeroable_bound");
}

#[test]
fn a_binding_named_zero_is_not_the_builtin() {
    infer("fn add(zero: int) -> int { zero + 1 }").assert_no_errors();
    infer("fn f() -> int { let zero = 5\n  zero + 1 }").assert_no_errors();
}

#[test]
fn autofill_zeroes_a_field_whose_type_is_a_zeroable_parameter() {
    infer("struct Box<T: Zeroable> { v: T, n: int }\nfn blank<T: Zeroable>() -> Box<T> { Box { n: 1, .. } }")
        .assert_no_errors();
}

#[test]
fn autofill_refuses_a_field_whose_parameter_is_not_zeroable() {
    infer("struct Box<T: Comparable> { v: T, n: int }\nfn blank<T: Comparable>() -> Box<T> { Box { n: 1, .. } }")
        .assert_infer_code("field_no_zero");
    infer("struct Box<T> { v: T, n: int }\nfn blank<T>() -> Box<T> { Box { n: 1, .. } }")
        .assert_infer_code("field_no_zero");
}

#[test]
fn slice_make_accepts_a_zeroable_parameter() {
    infer("fn buf<T: Zeroable>(n: int) -> Slice<T> { Slice.make<T>(n) }").assert_no_errors();
    infer("fn buf<T: Zeroable>() -> Array<T, 4> { Array.new<T, 4>() }").assert_no_errors();
}

#[test]
fn slice_make_refuses_a_parameter_that_is_not_zeroable() {
    infer("fn buf<T>(n: int) -> Slice<T> { Slice.make<T>(n) }")
        .assert_infer_code("slice_make_no_zero");
    infer("fn buf<T: Comparable>(n: int) -> Slice<T> { Slice.make<T>(n) }")
        .assert_infer_code("slice_make_no_zero");
}

#[test]
fn zero_of_an_embedded_struct() {
    infer(
        "struct Base { x: int, tag: string }\nstruct Mid { embed Base, y: float64 }\nstruct Top { embed Mid, z: bool }\nfn f() { let _ = zero<Top>() }",
    )
    .assert_no_errors();
}

#[test]
fn zero_rejection_reaches_through_an_embed() {
    infer(
        "struct Bad { m: Map<string, int> }\nstruct Embeds { embed Bad, ok: int }\nfn f() { let _ = zero<Embeds>() }",
    )
    .assert_infer_code("not_zeroable_bound");
}

#[test]
fn zero_of_a_generic_embed_resolves_the_parameter() {
    infer(
        "struct Gen<T> { v: T }\nstruct Embeds<T> { embed Gen<T>, n: int }\nfn f<T: Zeroable>() -> Embeds<T> { zero<Embeds<T>>() }",
    )
    .assert_no_errors();
}

#[test]
fn zero_of_a_tuple_struct() {
    infer("struct Meters(int)\nfn f() { let _ = zero<Meters>() }").assert_no_errors();
    infer("struct Pair(int, string)\nfn f() { let _ = zero<Pair>() }").assert_no_errors();
}

#[test]
fn zero_of_a_nested_generic_struct() {
    infer("struct Box<T> { v: T }\nfn f<T: Zeroable>() -> Box<Box<T>> { zero<Box<Box<T>>>() }")
        .assert_no_errors();
}

#[test]
fn map_bracket_read_accepts_a_zeroable_parameter() {
    infer("fn pick<K: Comparable, V: Zeroable>(m: Map<K, V>, k: K) -> V { m[k] }")
        .assert_no_errors();
}

#[test]
fn map_bracket_read_sees_an_impl_block_bound() {
    infer(
        "struct Store<T: Zeroable> { items: Map<string, T> }\n\
         impl<T: Zeroable> Store<T> {\n  fn pick(self, key: string) -> T { self.items[key] }\n}",
    )
    .assert_no_errors();
}

#[test]
fn zero_deferred_inside_a_wrapper_sees_the_bound() {
    infer("fn f<T: Zeroable>(v: (T, int)) -> (T, int) { let mut x = zero()\n  x = v\n  x }")
        .assert_no_errors();
}

#[test]
fn map_bracket_read_sees_the_receiver_declared_bound() {
    infer(
        "struct Store<T: Zeroable> { items: Map<string, T> }\n\
         impl<T> Store<T> {\n  fn pick(self, key: string) -> T { self.items[key] }\n}",
    )
    .assert_no_errors();
}

#[test]
fn map_bracket_read_sees_the_receiver_bound_when_one_parameter_fills_two_positions() {
    infer(
        "struct Pair<A: Zeroable, B> { items: Map<string, A>, other: B }\n\
         impl<T> Pair<T, T> {\n  fn pick(self, key: string) -> T { self.items[key] }\n}",
    )
    .assert_no_errors();
}

#[test]
fn zero_deferred_in_another_package_keeps_that_package() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "model",
        "model.lis",
        "pub struct Point { x: int }\npub fn blank() -> Point { let p = zero()\n  p }\n",
    );
    fs.add_file(
        "main",
        "main.lis",
        "import \"model\"\nfn f() -> model.Point { model.blank() }\n",
    );
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn map_read_in_a_closure_keeps_the_inherited_receiver_bound() {
    infer(
        "struct Store<T: Zeroable> { items: Map<int, T> }\n\
         impl<U> Store<U> {\n\
           fn pick(self) -> U {\n\
             let read = || { self.items[0] }\n\
             read()\n\
           }\n\
         }",
    )
    .assert_no_errors();
}
