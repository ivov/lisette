use crate::_harness::infer::checker_errors;
use crate::_harness::infer::for_each_expression;
use crate::_harness::infer::has_code;
use crate::spec::infer::*;

#[test]
fn integer_literal() {
    infer("1").assert_type_int();
}

#[test]
fn boolean_true() {
    infer("true").assert_type_bool();
}

#[test]
fn boolean_false() {
    infer("false").assert_type_bool();
}

#[test]
fn string_literal() {
    infer(r#""hello""#).assert_type_string();
}

#[test]
fn float_literal() {
    infer("3.14").assert_type_float();
}

#[test]
fn char_literal() {
    infer("'a'").assert_type_char();
}

#[test]
fn char_literal_unicode() {
    infer("'🔥'").assert_type_char();
}

#[test]
fn char_literal_as_uint8() {
    infer("let x: uint8 = 'f'; x").assert_type(con_type("uint8", vec![]));
}

#[test]
fn const_used_in_function() {
    infer(
        r#"{
    const MAX = 100;

    let get_max = || -> int { MAX };

    get_max()
    }"#,
    )
    .assert_last_type(int_type());
}

#[test]
fn const_in_arithmetic() {
    infer(
        r#"{
    const BASE = 50;

    let calculate = || -> int { BASE * 2 + 10 };

    calculate()
    }"#,
    )
    .assert_last_type(int_type());
}

#[test]
fn multiple_constants() {
    infer(
        r#"{
    const A = 10;
    const B = 20;

    let add = || -> int { A + B };

    add()
    }"#,
    )
    .assert_last_type(int_type());
}

#[test]
fn const_bool() {
    infer(
        r#"{
    const IS_DEBUG = true;

    let get_debug = || -> bool { IS_DEBUG };

    get_debug()
    }"#,
    )
    .assert_last_type(bool_type());
}

#[test]
fn const_string() {
    infer(
        r#"{
    const NAME = "lisette";

    let get_name = || -> string { NAME };

    get_name()
    }"#,
    )
    .assert_last_type(string_type());
}

#[test]
fn const_float() {
    infer(
        r#"{
    const PI = 3.14;

    let get_pi = || -> float64 { PI };

    get_pi()
    }"#,
    )
    .assert_last_type(float_type());
}

#[test]
fn const_with_explicit_annotation() {
    infer(
        r#"{
    const MAX: int = 100;

    let get_max = || -> int { MAX };

    get_max()
    }"#,
    )
    .assert_last_type(int_type());
}

#[test]
fn const_with_expression() {
    infer(
        r#"{
    const RESULT = 10 + 20;
    RESULT
    }"#,
    )
    .assert_type_int();
}

#[test]
fn const_negative_integer() {
    infer(
        r#"{
    const MIN = -128;
    MIN
    }"#,
    )
    .assert_type_int();
}

#[test]
fn const_rejects_function_call() {
    infer(
        r#"{
    fn noop() {}
    const U = noop();
    U
    }"#,
    )
    .assert_infer_code("const_requires_simple_expression");
}

#[test]
fn const_accepts_imported_constant() {
    let typedef = r#"
pub struct Duration(int64)
pub const Second: Duration = 1000000000
"#;
    let input = r#"
import "go:time"

const DELAY = time.Second / 12

fn main() {
  let _ = DELAY
}
"#;
    infer_with_go_typedefs(input, &[("go:time", typedef)]).assert_no_errors();
}

#[test]
fn const_rejects_imported_variable() {
    let typedef = r#"
pub struct Duration(int64)
pub var Now: Duration
"#;
    let input = r#"
import "go:time"

const BAD = time.Now

fn main() {
  let _ = BAD
}
"#;
    infer_with_go_typedefs(input, &[("go:time", typedef)])
        .assert_infer_code("const_requires_simple_expression");
}

#[test]
fn format_string_simple() {
    infer(r#"f"hello world""#).assert_type_string();
}

#[test]
fn format_string_with_variable() {
    let input = r#"
let name = "Alice";
f"hello {name}"
"#;
    infer(input).assert_type_string();
}

#[test]
fn format_string_multiple_interpolations() {
    let input = r#"
let first = "John";
let last = "Doe";
f"hello {first} {last}"
"#;
    infer(input).assert_type_string();
}

#[test]
fn format_string_empty() {
    infer(r#"f"""#).assert_type_string();
}

#[test]
fn format_string_mixed_types() {
    let input = r#"
let name = "Alice";
let age = 30;
let height = 5.7;
f"{name} is {age} years old and {height} feet tall"
"#;
    infer(input).assert_type_string();
}

#[test]
fn tuple_two_elements() {
    infer("(1, 2)").assert_type_tuple(int_type(), int_type());
}

#[test]
fn tuple_mixed_types() {
    infer("(1, \"hello\")").assert_type_tuple(int_type(), string_type());
}

#[test]
fn empty_tuple() {
    infer("()").assert_type_unit();
}

#[test]
fn nested_tuple() {
    infer("((1, 2), 3)").assert_type_tuple(tuple_type(vec![int_type(), int_type()]), int_type());
}

#[test]
fn tuple_in_block() {
    infer("{ let pair = (1, 2); pair }").assert_type_tuple(int_type(), int_type());
}

#[test]
fn tuple_with_expressions() {
    infer("(1 + 2, 3 * 4)").assert_type_tuple(int_type(), int_type());
}

#[test]
fn tuple_pattern_let_destructure() {
    infer("{ let (a, b) = (1, 2); a }").assert_type_int();
}

#[test]
fn tuple_pattern_size_mismatch() {
    infer("{ let (a, b, c) = (1, 2); a }").assert_infer_code("tuple_element_count_mismatch");
}

#[test]
fn tuple_pattern_let_destructure_second_element() {
    infer("{ let (a, b) = (1, 2); b }").assert_type_int();
}

#[test]
fn tuple_pattern_mixed_types() {
    infer("{ let (x, y) = (42, \"hello\"); x }").assert_type_int();
}

#[test]
fn tuple_pattern_mixed_types_second() {
    infer("{ let (x, y) = (42, \"hello\"); y }").assert_type_string();
}

#[test]
fn tuple_pattern_nested() {
    infer("{ let ((a, b), c) = ((1, 2), 3); a }").assert_type_int();
}

#[test]
fn tuple_pattern_nested_inner() {
    infer("{ let ((a, b), c) = ((1, 2), 3); b }").assert_type_int();
}

#[test]
fn tuple_pattern_nested_outer() {
    infer("{ let ((a, b), c) = ((1, 2), 3); c }").assert_type_int();
}

#[test]
fn tuple_pattern_in_match() {
    infer(
        r#"
    {
      let pair = (1, 2);
      match pair {
        (x, y) => x
      }
    }
        "#,
    )
    .assert_type_int();
}

#[test]
fn tuple_pattern_in_match_second_element() {
    infer(
        r#"
    {
      let pair = (1, 2);
      match pair {
        (x, y) => y
      }
    }
        "#,
    )
    .assert_type_int();
}

#[test]
fn tuple_pattern_match_literal() {
    infer(
        r#"
    {
      let pair = (1, 2);
      match pair {
        (1, 2) => true,
        _ => false
      }
    }
        "#,
    )
    .assert_type_bool();
}

#[test]
fn empty_slice() {
    infer("[]").assert_type_empty_slice();
}

#[test]
fn slice_homogeneous_int() {
    infer("[1, 2, 3]").assert_type_slice_of_ints();
}

#[test]
fn slice_homogeneous_string() {
    infer(r#"["hello", "world"]"#).assert_type_slice_of_strings();
}

#[test]
fn slice_homogeneous_bool() {
    infer("[true, false, true]").assert_type_slice_of_booleans();
}

#[test]
fn slice_single_element() {
    infer("[42]").assert_type_slice_of_ints();
}

#[test]
fn slice_with_expressions() {
    infer("[1 + 2, 3 * 4, 5 - 1]").assert_type_slice_of_ints();
}

#[test]
fn slice_in_block() {
    infer("{ let nums = [1, 2, 3]; nums }").assert_type_slice_of_ints();
}

#[test]
fn nested_slice() {
    infer("[[1, 2], [3, 4]]").assert_type_slice_of(slice_type(int_type()));
}

#[test]
fn slice_mixed_types_should_error() {
    infer(r#"[1, "hello"]"#).assert_type_mismatch();
}

#[test]
fn slice_with_boolean_expressions() {
    infer("[1 > 2, true, false]").assert_type_slice_of_booleans();
}

#[test]
fn deeply_nested_slice() {
    infer("[[[1, 2]], [[3, 4]]]").assert_type_slice_of(slice_type(slice_type(int_type())));
}

#[test]
fn slice_literal_adapts_int8_element_type() {
    infer("{ let arr: Slice<int8> = [1, 2, 3]; arr }").assert_type_slice_of(int8_type());
}

#[test]
fn slice_literal_adapts_int16_element_type() {
    infer("{ let arr: Slice<int16> = [100, 200, 300]; arr }").assert_type_slice_of(int16_type());
}

#[test]
fn slice_literal_adapts_float32_element_type() {
    infer("{ let arr: Slice<float32> = [1.5, 2.5, 3.5]; arr }")
        .assert_type_slice_of(float32_type());
}

#[test]
fn slice_literal_adapts_negative_int8_elements() {
    infer("{ let arr: Slice<int8> = [-1, -2, -3]; arr }").assert_type_slice_of(int8_type());
}

#[test]
fn constant_expression_adapts_to_annotated_type() {
    infer("{ let x: int8 = 1 + 1; x }").assert_type(int8_type());
    infer("{ let x: int8 = -(1 + 1); x }").assert_type(int8_type());
    infer("{ let x: int8 = ^0; x }").assert_type(int8_type());
    infer("{ let x: int8 = 1 << 2; x }").assert_type(int8_type());
}

#[test]
fn constant_expression_adapts_in_typed_positions() {
    infer(
        r#"{
    let takes = |x: int8| -> int8 { x }
    let returns = || -> int8 { 2 * 3 }
    let s: Slice<int8> = [1 + 1, 2 - 1]
    let _ = (s, returns())
    takes(1 + 1)
    }"#,
    )
    .assert_type(int8_type());
}

#[test]
fn constant_expression_adapts_beside_typed_operand() {
    infer("{ let n: int8 = 1; n + (1 + 1) }").assert_type(int8_type());
    infer("{ let n: int8 = 1; n == 1 + 1 }").assert_type_bool();
    infer("{ let n: int8 = 1; 1 + 1 == n }").assert_type_bool();
    infer("{ let n: int8 = 1; 1 + 2 + n }").assert_type(int8_type());
}

#[test]
fn constant_expression_skips_literal_range_checks() {
    infer("{ let x: int8 = 200 - 100; x }").assert_no_errors();
    infer("{ let x: int8 = -200 + 100; x }").assert_no_errors();
    infer("{ let x: uint8 = -1 + 2; x }").assert_no_errors();
}

#[test]
fn constant_expression_beside_shift_count_keeps_int() {
    infer("{ let n: int8 = 1; (1 + 1) << n }").assert_type_int();
    infer("{ let n: int8 = 1; n << (1 + 1) }").assert_type(int8_type());
}

#[test]
fn shift_by_constant_count_keeps_constant_checks() {
    infer("{ let x: int8 = 1 << 128; x }").assert_infer_code("constant_overflow");
    infer("{ let x: int8 = 1 << (8 as uint8); x }").assert_infer_code("constant_overflow");
}

#[test]
fn constant_expression_without_destination_is_int() {
    infer("1 + 1").assert_type_int();
}

#[test]
fn constant_expression_does_not_adapt_to_float() {
    infer("{ let x: float64 = 1 / 2; x }").assert_type_mismatch();
}

#[test]
fn integer_operation_on_right_of_float_literal_adapts_to_float() {
    infer("{ let x: float64 = 2.5 + 2 * 2; x }").assert_no_errors();
}

#[test]
fn integer_operation_in_parentheses_before_float_literal_adapts_to_float() {
    infer("{ let x: float64 = (2 + 2) + 2.5; x }").assert_no_errors();
}

#[test]
fn negated_integer_operation_in_float_literal_chain_adapts_to_float() {
    infer("{ let x: float32 = 0.5 - -(2 * 3); x }").assert_no_errors();
}

#[test]
fn custom_enum_variant_constructor_must_be_qualified() {
    infer(
        r#"{
    enum Color { Red, Green, Blue }
    Red
    }"#,
    )
    .assert_not_found();
}

#[test]
fn enum_variant_qualified() {
    infer(
        r#"{
    enum Color { Red, Green, Blue }
    Color.Red
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_variant_with_payload_unqualified() {
    infer(
        r#"{
    Some(42)
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_variant_with_payload_qualified() {
    infer(
        r#"{
    Option.Some(42)
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_pattern_match_unqualified() {
    infer(
        r#"{
    let opt = Some(42);
    match opt {
      Some(x) => x,
      None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_pattern_match_qualified() {
    infer(
        r#"{
    let opt = Option.Some(42);
    match opt {
      Option.Some(x) => x,
      Option.None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_pattern_match_mixed_qualified_unqualified() {
    infer(
        r#"{
    let opt = Some(42);
    match opt {
      Option.Some(x) => x,
      None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn nested_enum_variants() {
    infer(
        r#"{
    let value: Option<Result<int, string>> = Some(Ok(42));
    value
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_variant_in_function_call() {
    infer(
        r#"{
    let unwrap_or = |opt: Option<int>, fallback: int| -> int {
      match opt {
        Some(x) => x,
        None => fallback,
      }
    };
    unwrap_or(Some(42), 0)
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_variant_constructor_type_inference() {
    infer(
        r#"{
    let x = Some(42);
    x
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_multiple_variants_same_name_different_enums() {
    infer(
        r#"{
    let r: Result<int, string> = Ok(42);
    let o = Some(true);
    (r, o)
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_pattern_destructuring() {
    infer(
        r#"{
    let result: Result<int, string> = Ok(42);
    match result {
      Ok(value) => value,
      Err(msg) => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_unit_variant() {
    infer(
        r#"{
    enum Status { Running, Stopped }
    let s = Status.Running;
    match s {
      Running => "active",
      Stopped => "inactive",
    }
    }"#,
    )
    .assert_type_string();
}

#[test]
fn enum_variant_in_let_binding() {
    infer(
        r#"{
    enum Color { Red, Green, Blue }
    let c = Color.Red;
    c
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_generic_inference() {
    infer(
        r#"{
    let id = |x: Option<int>| -> Option<int> { x };
    id(Some(42))
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_nested_pattern_match() {
    infer(
        r#"{
    let nested: Option<Result<int, string>> = Some(Ok(42));
    match nested {
      Some(Ok(x)) => x,
      Some(Err(_)) => 0,
      None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_in_if_expression() {
    infer(
        r#"{
    let opt = Some(42);
    let chosen = if true {
      Some(1)
    } else {
      None
    };
    chosen
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_tuple_variant() {
    infer(
        r#"{
    enum IpAddress { V4(int, int, int, int), V6(string) }
    IpAddress.V4(192, 168, 1, 1)
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_variant_as_expression() {
    infer(
        r#"{
    let get_default = || -> Option<int> { None };
    get_default()
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn enum_variant_wrong_qualified_name() {
    infer(
        r#"{
    Option.Ok(42)
    }"#,
    )
    .assert_not_found();
}

#[test]
fn enum_variant_undefined() {
    infer(
        r#"{
    enum Color { Red, Green }
    Blue
    }"#,
    )
    .assert_not_found();
}

#[test]
fn enum_pattern_undefined_variant() {
    infer(
        r#"{
    enum Color { Red, Green }
    let c = Color.Red;
    match c {
      Red => 1,
      Blue => 2,
    }
    }"#,
    )
    .assert_not_found();
}

#[test]
fn enum_qualified_and_unqualified_in_pattern_arms() {
    infer(
        r#"{
    let r: Result<int, string> = Ok(42);
    match r {
      Result.Ok(x) => x,
      Err(_) => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_unqualified_construction_qualified_pattern() {
    infer(
        r#"{
    let opt = Some(42);
    match opt {
      Option.Some(x) => x,
      Option.None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_qualified_construction_unqualified_pattern() {
    infer(
        r#"{
    let opt = Option.Some(42);
    match opt {
      Some(x) => x,
      None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn enum_with_numeric_like_variant() {
    infer(
        r#"{
    enum HttpStatus { Status200, Status404, Status500 }
    HttpStatus.Status200
    }"#,
    )
    .assert_no_errors();
}

#[test]
fn simple_type_alias() {
    infer(
        r#"
    type UserId = int

    fn test() -> UserId {
      let x: UserId = 42;
      return x;
    }
        "#,
    )
    .assert_last_function_type(vec![], int_type());
}

#[test]
fn fn_type_alias_accepts_closure_without_conversion() {
    infer(
        r#"
    type Transformer = fn(int) -> int

    fn apply(t: Transformer, x: int) -> int {
      t(x)
    }

    fn test() -> int {
      apply(|x| x * 2, 21)
    }
        "#,
    )
    .assert_last_function_type(vec![], int_type());
}

#[test]
fn type_alias_in_function_param() {
    infer(
        r#"
    type UserId = int

    fn get_user(id: UserId) -> UserId {
      return id;
    }
        "#,
    )
    .assert_last_function_type(vec![int_type()], int_type());
}

#[test]
fn generic_type_alias_with_string_param() {
    infer(
        r#"
    type StringMap<V> = Map<string, V>

    fn test() -> StringMap<int> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![string_type(), int_type()]));
}

#[test]
fn generic_type_alias_foo_to_map() {
    infer(
        r#"
    type Foo<V> = Map<int, V>

    fn test() -> Foo<string> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![int_type(), string_type()]));
}

#[test]
fn nested_generic_type_alias() {
    infer(
        r#"
    type Foo<V> = Map<int, V>

    fn test() -> Foo<Foo<string>> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(
        vec![],
        con_type(
            "Map",
            vec![int_type(), con_type("Map", vec![int_type(), string_type()])],
        ),
    );
}

#[test]
fn type_alias_of_alias() {
    infer(
        r#"
    type ID = int
    type UserId = ID

    fn test() -> UserId {
      return 42;
    }
        "#,
    )
    .assert_last_function_type(vec![], int_type());
}

#[test]
fn multiple_generic_params_in_alias() {
    infer(
        r#"
    type Pair<A: Comparable, B> = Map<A, B>

    fn test() -> Pair<int, string> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![int_type(), string_type()]));
}

#[test]
fn generic_alias_in_function_return() {
    infer(
        r#"
    type StringMap<V> = Map<string, V>

    fn create_map() -> StringMap<int> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![string_type(), int_type()]));
}

#[test]
fn type_alias_used_in_parameter() {
    infer(
        r#"
    type StringMap<V> = Map<string, V>

    fn process(m: StringMap<int>) -> int {
      return 42;
    }
        "#,
    )
    .assert_last_function_type(
        vec![con_type("Map", vec![string_type(), int_type()])],
        int_type(),
    );
}

#[test]
fn unused_generic_parameter() {
    infer(
        r#"
    type Ignore<T> = int

    fn test() -> Ignore<string> {
      return 42;
    }
        "#,
    )
    .assert_last_function_type(vec![], int_type());
}

#[test]
fn parameter_reuse() {
    infer(
        r#"
    type Mirror<T: Comparable> = Map<T, T>

    fn test() -> Mirror<int> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![int_type(), int_type()]));
}

#[test]
fn parameter_order_swapping() {
    infer(
        r#"
    type Swapped<A, B: Comparable> = Map<B, A>

    fn test() -> Swapped<int, string> {
      return Map.new();
    }
        "#,
    )
    .assert_last_function_type(vec![], con_type("Map", vec![string_type(), int_type()]));
}

#[test]
fn circular_type_alias_self_referential() {
    infer(
        r#"
    type T = T

    fn test() -> T {
      return 42;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_mutual() {
    infer(
        r#"
    type A = B
    type B = A

    fn test() -> A {
      return 42;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_chain() {
    infer(
        r#"
    type A = B
    type B = C
    type C = A

    fn test() -> A {
      return 42;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_slice_param() {
    infer(
        r#"
    type A = Slice<A>

    fn test() -> A {
      return [];
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_tuple_element() {
    infer(
        r#"
    type A = (A, int)

    fn test() -> A {
      return (42, 1);
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_map_value() {
    infer(
        r#"
    type A = Map<int, A>

    fn test() -> A {
      return {};
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_result_param() {
    infer(
        r#"
    type A = Result<int, A>

    fn test() -> A {
      return Ok(1);
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_growing_argument() {
    infer(
        r#"
    type A<T> = Option<A<Option<T>>>

    fn test(x: A<int>) -> A<int> {
      return x;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_growing_argument_as_map_key() {
    infer(
        r#"
    type A<T> = Option<A<Option<T>>>
    type M = Map<A<int>, int>

    fn test(m: M) -> M {
      return m;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn circular_type_alias_mutual_function() {
    infer(
        r#"
    type A = fn(B) -> ()
    type B = fn(A) -> ()

    fn test(a: A) -> A {
      return a;
    }
        "#,
    )
    .assert_circular_type();
}

#[test]
fn reference_to_int() {
    infer(
        r#"
    {
      let x = 5;
      &x
    }
        "#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn reference_to_bool() {
    infer(
        r#"
    {
      let x = true;
      &x
    }
        "#,
    )
    .assert_type(ref_type(bool_type()));
}

#[test]
fn reference_to_string() {
    infer(
        r#"
    {
      let x = "hello";
      &x
    }
        "#,
    )
    .assert_type(ref_type(string_type()));
}

#[test]
fn reference_to_struct() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }

    let p = Point { x: 1, y: 2 };
    &p
    }"#,
    )
    .assert_last_type(ref_type(con_type("Point", vec![])));
}

#[test]
fn reference_to_tuple() {
    infer(
        r#"
    {
      let t = (1, true);
      &t
    }
        "#,
    )
    .assert_type(ref_type(tuple_type(vec![int_type(), bool_type()])));
}

#[test]
fn nested_references() {
    infer(
        r#"
    {
      let x = 5;
      let r1 = &x;
      &r1
    }
        "#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn both_references_unify_in_if() {
    infer(
        r#"
    {
      let a = 1;
      let b = 2;
      let result = if true {
        &a
      } else {
        &b
      };
      result
    }
        "#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn nested_refs_unify_in_if() {
    infer(
        r#"
    {
      let a = 1;
      let b = 2;
      let r1 = &a;
      let r2 = &b;
      if true {
        &r1
      } else {
        &r2
      }
    }
        "#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn reference_type_mismatch_in_if() {
    infer(
        r#"
    fn test() {
      let n = 42;
      let s = "hello";
      let x = if true {
        &n
      } else {
        &s
      };
      x
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn reference_vs_value_unifies() {
    infer(
        r#"
    {
      let n = 42;
      if true {
        &n
      } else {
        n
      }
    }
        "#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn user_defined_type_named_unit_rejected() {
    infer(
        r#"{
    enum Unit { Value }
    let x: Unit = Unit.Value
    x
    }"#,
    )
    .assert_error_contains("Cannot shadow built-in type");
}

fn assert_main_package_clean(source: &str) {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", source);
    let result = infer_package("main", fs);
    assert!(
        result.errors.is_empty(),
        "expected no errors, got: {:?}",
        result.errors
    );
}

#[test]
fn bare_unit_variant_in_match_arm() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green, Blue }

fn name(c: Color) -> string {
  match c {
    Red => "red",
    Green => "green",
    Blue => "blue",
  }
}
"#,
    );
}

#[test]
fn bare_tuple_variant_in_match_arm() {
    assert_main_package_clean(
        r#"
enum Shape { Circle(int), Square(int) }

fn measure(s: Shape) -> int {
  match s {
    Circle(r) => r,
    Square(w) => w,
  }
}
"#,
    );
}

#[test]
fn bare_struct_variant_in_match_arm() {
    assert_main_package_clean(
        r#"
enum Shape { Rect { w: int, h: int }, Dot }

fn area(s: Shape) -> int {
  match s {
    Rect { w, h } => w * h,
    Dot => 0,
  }
}
"#,
    );
}

#[test]
fn bare_nested_variant_in_match_arm() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green }

fn describe(o: Option<Color>) -> int {
  match o {
    Some(Red) => 1,
    Some(Green) => 2,
    None => 0,
  }
}
"#,
    );
}

#[test]
fn bare_variant_in_or_pattern() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green, Blue }

fn warm(c: Color) -> bool {
  match c {
    Red | Green => true,
    Blue => false,
  }
}
"#,
    );
}

#[test]
fn bare_variant_does_not_resolve_in_if_let() {
    let mut fs = MockFileSystem::new();
    let source = r#"
enum Color { Red, Green, Blue }

fn f(c: Color) -> int {
  if let Red = c {
    1
  } else {
    0
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    let result = infer_package("main", fs);
    assert!(
        !result.errors.is_empty(),
        "bare user variants must not resolve in if-let; expected an error"
    );
}

#[test]
fn bare_variant_does_not_resolve_in_while_let() {
    let mut fs = MockFileSystem::new();
    let source = r#"
enum State { Running, Done }

fn f(s: State) -> int {
  while let Running = s {
    return 1
  }
  0
}
"#;
    fs.add_file("main", "main.lis", source);
    let result = infer_package("main", fs);
    assert!(
        !result.errors.is_empty(),
        "bare user variants must not resolve in while-let; expected an error"
    );
}

#[test]
fn prelude_variant_still_resolves_in_if_let() {
    assert_main_package_clean(
        r#"
fn f(o: Option<int>) -> int {
  if let Some(x) = o {
    x
  } else {
    0
  }
}
"#,
    );
}

#[test]
fn bare_variant_collision_resolves_to_local_enum() {
    assert_main_package_clean(
        r#"
enum Maybe { Some, Nothing }

fn to_int(m: Maybe) -> int {
  match m {
    Some => 1,
    Nothing => 0,
  }
}
"#,
    );
}

#[test]
fn bare_and_qualified_variants_may_be_mixed() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green, Blue }

fn rank(c: Color) -> int {
  match c {
    Red => 1,
    Color.Green => 2,
    Blue => 3,
  }
}
"#,
    );
}

#[test]
fn lowercase_pattern_still_binds_not_variant() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green, Blue }

fn label(c: Color) -> string {
  match c {
    other => "any",
  }
}
"#,
    );
}

#[test]
fn bare_struct_variant_wins_over_in_scope_struct_in_match_arm() {
    assert_main_package_clean(
        r#"
struct Rect { w: int, h: int }

enum Shape { Rect { w: int, h: int }, Dot }

fn area(s: Shape) -> int {
  match s {
    Rect { w, h } => w * h,
    Dot => 0,
  }
}
"#,
    );
}

#[test]
fn bare_variant_through_type_alias_in_match_arm() {
    assert_main_package_clean(
        r#"
enum Color { Red, Green, Blue }
type Palette = Color

fn name(p: Palette) -> string {
  match p {
    Red => "red",
    Green => "green",
    Blue => "blue",
  }
}
"#,
    );
}

#[test]
fn bare_variant_through_chained_alias_in_match_arm() {
    assert_main_package_clean(
        r#"
type A = B
type B = Color
enum Color { Red, Green, Blue }

fn f(x: A) -> int {
  match x {
    Red => 1,
    Green => 2,
    Blue => 3,
  }
}
"#,
    );
}

#[test]
fn qualified_variant_through_chained_alias_in_match_arm() {
    assert_main_package_clean(
        r#"
type A = B
type B = Color
enum Color { Red, Green, Blue }

fn f(x: A) -> int {
  match x {
    A.Red => 1,
    A.Green => 2,
    A.Blue => 3,
  }
}
"#,
    );
}

#[test]
fn bare_variant_through_chained_alias_nested_in_option() {
    assert_main_package_clean(
        r#"
type A = B
type B = Color
enum Color { Red, Green }

fn f(o: Option<A>) -> int {
  match o {
    Some(Red) => 1,
    Some(Green) => 2,
    None => 0,
  }
}
"#,
    );
}

#[test]
fn qualified_variant_through_chained_alias_nested_in_option() {
    assert_main_package_clean(
        r#"
type A = B
type B = Color
enum Color { Red, Green }

fn f(o: Option<A>) -> int {
  match o {
    Some(A.Red) => 1,
    Some(A.Green) => 2,
    None => 0,
  }
}
"#,
    );
}

#[test]
fn bare_variant_cross_package_in_match_arm() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "palette",
        "lib.lis",
        r#"
pub enum Color { Red, Green, Blue }
"#,
    );
    let source = r#"
import "palette"

fn name(c: palette.Color) -> string {
  match c {
    Red => "red",
    Green => "green",
    Blue => "blue",
  }
}
"#;
    fs.add_file("main", "main.lis", source);

    let result = infer_package("main", fs);
    assert!(
        result.errors.is_empty(),
        "expected no errors, got: {:?}",
        result.errors
    );
}

#[test]
fn builtin_names_can_be_local_bindings() {
    for name in [
        "zero",
        "real",
        "imaginary",
        "complex",
        "assert_type",
        "max",
        "min",
        "len",
        "make",
        "println",
    ] {
        infer(&format!("fn f() -> int {{ let {name} = 5\n  {name} + 1 }}")).assert_no_errors();
        infer(&format!("fn g({name}: int) -> int {{ {name} + 1 }}")).assert_no_errors();
    }
    infer("fn f() -> int { let assert_type = || 1\n  assert_type() }").assert_no_errors();
    infer("fn f() -> int { let panic = 5\n  panic + 1 }").assert_no_errors();
}

#[test]
fn local_constants_reject_use_before_initialization() {
    for source in [
        "fn main() { let _ = LATE; const LATE = 5 }",
        "fn main() { let f = || LATE; const LATE = 5; let _ = f() }",
        "fn main() { const LATE = LATE }",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(
            has_code(&errors, "infer.const_before_declaration"),
            "{source}\n{errors:?}"
        );
    }
}

#[test]
fn local_constants_have_resolved_binding_identities() {
    use crate::_harness::infer::infer;
    use syntax::ast::Expression;
    let result =
        infer("fn test() -> int { const LIMIT = 3; let f = || LIMIT; f() }").assert_no_errors();

    let mut found = false;
    for_each_expression(&result.ast, |expression| {
        if let Expression::Const { binding, .. } = expression {
            assert!(binding.is_some());
        }
        if let Expression::Identifier {
            value, resolution, ..
        } = expression
            && value == "LIMIT"
        {
            assert!(resolution.binding_id().is_some());
            found = true;
        }
    });
    assert!(found);
}

#[test]
fn integer_literal_past_int64_without_destination_is_rejected() {
    infer("fn test() { let x = 9223372036854775808; let _ = x }")
        .assert_infer_code("integer_literal_overflow");
}

#[test]
fn integer_literal_past_uint64_fits_a_float_destination() {
    infer("fn test() { let _v: float64 = 18446744073709551616 }").assert_no_errors();
    infer("fn test() { let _x: uint64 = 99999999999999999999 }")
        .assert_infer_code("integer_literal_overflow");
}

#[test]
fn float_constant_conversion_out_of_range_is_rejected() {
    infer("const C = 1e39\nfn test() { let _ = C as int }")
        .assert_infer_code("constant_conversion_overflow");
    infer("const C = 1e39\nfn test() { let _ = C as float32 }")
        .assert_infer_code("float_literal_overflow");
}

#[test]
fn constant_past_int_is_rejected_but_its_folded_value_is_not() {
    infer("const C = 1 << 200").assert_infer_code("constant_overflow");
    infer("const C = 1 << 600 >> 598").assert_infer_code("constant_too_large");
    infer("const C = 1 << 200 >> 198").assert_no_errors();
}

#[test]
fn constant_zero_divisors_are_rejected() {
    infer("const F0 = 0.0\nfn test() -> float64 { 7.0 / F0 }")
        .assert_infer_code("division_by_zero");
    infer("fn test(x: int) -> int { x / \"\".length() }").assert_infer_code("division_by_zero");
    infer("fn test(x: int) -> int { x / min(0, 1) }").assert_infer_code("division_by_zero");
}

#[test]
fn constant_string_index_past_its_length_is_rejected() {
    infer("const S3 = \"abc\"\nfn test() { let _ = S3.byte_at(3) }")
        .assert_infer_code("index_out_of_bounds");
}

#[test]
fn constant_slice_bounds_out_of_order_are_rejected() {
    infer("fn test() {\n  let s = [1, 2, 3]\n  let _ = s[1 + 2..1]\n}")
        .assert_infer_code("slice_bounds_swapped");
}

#[test]
fn shift_of_literal_takes_its_destination_type() {
    infer("fn test(n: uint) -> int {\n  let v: int = 1 << n\n  v\n}").assert_no_errors();
    infer("const SHIFT = 1 + 1\nfn test() -> int8 {\n  let x: int8 = 1 << SHIFT\n  x\n}")
        .assert_no_errors();
    infer("fn test(n: uint) -> int8 { (255 << n) as int8 }")
        .assert_error_contains("overflows `int8`");
}

#[test]
fn complement_of_go_constant_of_named_type_stays_in_range() {
    infer_with_go_typedefs(
        "import \"go:example.com/fs\"\nfn test(m: fs.FileMode) -> fs.FileMode { m & ^fs.ModePerm }",
        &[(
            "go:example.com/fs",
            "pub struct FileMode(uint32)\npub const ModePerm: FileMode = 511\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn negated_rune_into_unsigned_slot_is_rejected() {
    infer("fn test() { let _v: uint8 = -('a') }").assert_infer_code("constant_overflow");
}

#[test]
fn compound_division_by_constant_zero_is_rejected() {
    infer("fn test(x: int) -> int {\n  let mut y = x\n  y %= 1 - 1\n  y\n}")
        .assert_infer_code("division_by_zero");
}

#[test]
fn float_variable_divided_by_named_zero_is_accepted() {
    infer("const F0 = 0.0\nfn test(x: float64) -> float64 { x / F0 }").assert_no_errors();
}

#[test]
fn ordered_type_parameter_supports_addition() {
    infer("fn f<T: Ordered>(a: T, b: T) -> T { a + b }").assert_no_errors();
}
