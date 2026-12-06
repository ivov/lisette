use crate::_harness::infer::infer;

#[test]
fn generic_function_in_parentheses_needs_type_argument() {
    infer("fn p<T>() -> int { 1 }\n\nfn test() -> int { (p)() }")
        .assert_infer_code("missing_type_argument");
}

#[test]
fn generic_constructor_in_parentheses_needs_type_argument() {
    infer("fn test() { let _ = (Channel.new)() }").assert_infer_code("missing_type_argument");
}

#[test]
fn generic_constructor_in_parentheses_takes_type_argument() {
    infer("fn test() -> Slice<byte> { (Slice.make)<byte>(3) }").assert_no_errors();
}

#[test]
fn generic_method_in_parentheses_takes_type_argument() {
    infer(
        r#"
struct Foo { value: int }

impl Foo {
  fn convert<T>(self: Ref<Foo>, v: T) -> T { v }
}

fn test() -> string {
  let mut foo = Foo { value: 42 }
  (foo.convert)<string>("hello")
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn variant_constructor_in_parentheses_adapts_literal() {
    infer("fn test() -> Option<int32> { (Some)(5) }").assert_no_errors();
}

#[test]
fn map_constructor_in_parentheses_checks_writable_values() {
    infer(
        r#"
fn test() {
  let mut a = [1, 2]
  let m: mut Map<string, mut Slice<int>> = (Map.from)([("k", a)])
  let _ = m
}
"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn always_failing_value_in_parentheses_is_rejected_before_propagation() {
    infer(
        r#"
fn f(x: int) -> int { x }

fn test() -> Result<int, string> {
  Ok(f((Err("e"))?))
}
"#,
    )
    .assert_infer_code("failure_propagation_in_expression");
}

#[test]
fn imaginary_literal_in_parentheses_scales_float() {
    infer("fn test(x: float32) -> complex64 { x * (2i) }").assert_no_errors();
}

#[test]
fn negative_constant_in_parentheses_gets_one_array_size_error() {
    infer("const N = (-2)\n\nfn test(x: Array<int, N>) {}")
        .assert_infer_code_once("array_size_negative_constant")
        .assert_error_count(1);
}

#[test]
fn enum_in_parentheses_as_let_value_names_enum_type() {
    infer("enum Color { Red, Blue }\n\nfn test() {\n  let c = (Color)\n  let _ = c\n}")
        .assert_infer_code("let_binding_enum_type");
}

#[test]
fn empty_slice_in_parentheses_as_let_value_names_binding() {
    infer("fn test() {\n  let x = ([])\n  let _ = x\n}").assert_infer_code("type_not_inferred");
}

#[test]
fn elided_reference_read_keeps_its_name_position() {
    infer(
        "struct P { x: int }\n\nfn test() {\n  let p = P { x: 1 }\n  let _ = ((&p).*)\n  let _ = (((&p)).*)\n  let _ = ((&p).*).x\n  let _ = ((&p.x).*)\n  let _ = (&P { x: 2 }).*\n  let _ = ((&P { x: 2 }).*)\n}",
    )
    .assert_no_errors();
}
