use crate::_harness::infer::checker_errors;
use crate::_harness::infer::has_code;
use crate::_harness::lint::apply_infer_fixes;
use crate::spec::infer::*;
use std::time::{Duration, Instant};
use syntax::ast::BinaryOperator;
use syntax::ast::Expression;

#[test]
fn addition() {
    infer("1 + 2").assert_type_int();
}

#[test]
fn subtraction() {
    infer("10 - 5").assert_type_int();
}

#[test]
fn multiplication() {
    infer("3 * 4").assert_type_int();
}

#[test]
fn division() {
    infer("10 / 2").assert_type_int();
}

#[test]
fn remainder() {
    infer("10 % 3").assert_type_int();
}

#[test]
fn equal() {
    infer("1 == 2").assert_type_bool();
}

#[test]
fn not_equal() {
    infer("1 != 2").assert_type_bool();
}

#[test]
fn less_than() {
    infer("1 < 2").assert_type_bool();
}

#[test]
fn less_than_or_equal() {
    infer("1 <= 2").assert_type_bool();
}

#[test]
fn greater_than() {
    infer("2 > 1").assert_type_bool();
}

#[test]
fn greater_than_or_equal() {
    infer("2 >= 1").assert_type_bool();
}

#[test]
fn logical_and() {
    infer("true && false").assert_type_bool();
}

#[test]
fn logical_or() {
    infer("true || false").assert_type_bool();
}

#[test]
fn nested_arithmetic() {
    infer("(1 + 2) * 3").assert_type_int();
}

#[test]
fn complex_comparison() {
    infer("(1 + 2) == (5 - 2)").assert_type_bool();
}

#[test]
fn chained_arithmetic() {
    infer("1 + 2 + 3 + 4").assert_type_int();
}

#[test]
fn string_concat_string() {
    infer(r#""hello" + "world""#).assert_type_string();
}

#[test]
fn string_concat_with_variables() {
    infer(
        r#"{
    let a = "hello";
    let b = "world";
    a + b
    }"#,
    )
    .assert_type_string();
}

#[test]
fn string_concat_empty_string() {
    infer(r#""" + "hello""#).assert_type_string();
}

#[test]
fn string_concat_chained() {
    infer(r#""a" + "b" + "c""#).assert_type_string();
}

#[test]
fn float_addition() {
    infer("3.14 + 2.71").assert_type_float();
}

#[test]
fn float_subtraction() {
    infer("10.5 - 3.2").assert_type_float();
}

#[test]
fn float_multiplication() {
    infer("2.5 * 4.0").assert_type_float();
}

#[test]
fn float_division() {
    infer("10.0 / 2.5").assert_type_float();
}

#[test]
fn string_equality() {
    infer(r#""hello" == "hello""#).assert_type_bool();
}

#[test]
fn string_inequality() {
    infer(r#""hello" != "world""#).assert_type_bool();
}

#[test]
fn string_less_than() {
    infer(r#""abc" < "def""#).assert_type_bool();
}

#[test]
fn string_less_than_or_equal() {
    infer(r#""abc" <= "abc""#).assert_type_bool();
}

#[test]
fn string_greater_than() {
    infer(r#""xyz" > "abc""#).assert_type_bool();
}

#[test]
fn string_greater_than_or_equal() {
    infer(r#""xyz" >= "xyz""#).assert_type_bool();
}

#[test]
fn bool_equality() {
    infer("true == false").assert_type_bool();
}

#[test]
fn bool_inequality() {
    infer("true != false").assert_type_bool();
}

#[test]
fn bool_less_than_is_rejected() {
    infer("false < true").assert_type_mismatch();
}

#[test]
fn bool_greater_than_is_rejected() {
    infer("true > false").assert_type_mismatch();
}

#[test]
fn float_equality() {
    infer("3.14 == 3.14").assert_type_bool();
}

#[test]
fn float_less_than() {
    infer("2.5 < 3.5").assert_type_bool();
}

#[test]
fn float_greater_than() {
    infer("5.0 > 2.0").assert_type_bool();
}

#[test]
fn int_comparison_with_variables() {
    infer(
        r#"{
    let x = 5;
    let y = 10;
    x < y
    }"#,
    )
    .assert_type_bool();
}

#[test]
fn string_comparison_with_variables() {
    infer(
        r#"{
    let a = "hello";
    let b = "world";
    a == b
    }"#,
    )
    .assert_type_bool();
}

#[test]
fn string_concat_int_error() {
    infer(r#""count: " + 42"#).assert_type_mismatch();
}

#[test]
fn int_concat_string_error() {
    infer(r#"42 + " items""#).assert_type_mismatch();
}

#[test]
fn string_concat_bool_error() {
    infer(r#""value: " + true"#).assert_type_mismatch();
}

#[test]
fn string_concat_float_error() {
    infer(r#""pi: " + 3.14"#).assert_type_mismatch();
}

#[test]
fn int_minus_string_error() {
    infer(r#"42 - "hello""#).assert_type_mismatch();
}

#[test]
fn string_multiply_int_error() {
    infer(r#""hello" * 3"#).assert_type_mismatch();
}

#[test]
fn bool_plus_int_error() {
    infer(r#"true + 42"#).assert_type_mismatch();
}

#[test]
fn int_divide_string_error() {
    infer(r#"100 / "ten""#).assert_type_mismatch();
}

#[test]
fn int_compare_string_error() {
    infer(r#"42 < "hello""#).assert_type_mismatch();
}

#[test]
fn string_compare_bool_error() {
    infer(r#""hello" > true"#).assert_type_mismatch();
}

#[test]
fn int_compare_bool_error() {
    infer(r#"42 == true"#).assert_type_mismatch();
}

#[test]
fn and_with_int_error() {
    infer(r#"42 && true"#).assert_type_mismatch();
}

#[test]
fn or_with_string_error() {
    infer(r#"true || "false""#).assert_type_mismatch();
}

#[test]
fn and_with_both_int_error() {
    infer(r#"1 && 0"#).assert_type_mismatch();
}

#[test]
fn addition_type_inference() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    add(5, 10)
    }"#,
    )
    .assert_type_int();
}

#[test]
fn comparison_in_if() {
    infer(
        r#"{
    let x = 10;
    if x > 5 {
      1
    } else {
      0
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn unary_minus_int_literal() {
    infer("-42").assert_type_int();
}

#[test]
fn unary_minus_float_literal() {
    infer("-3.14").assert_type_float();
}

#[test]
fn unary_minus_int_variable() {
    infer("{ let x = 5; -x }").assert_type_int();
}

#[test]
fn unary_minus_expression() {
    infer("-(1 + 2)").assert_type_int();
}

#[test]
fn double_negative() {
    infer("--42").assert_type_int();
}

#[test]
fn unary_minus_in_arithmetic() {
    infer("-5 + 10").assert_type_int();
}

#[test]
fn unary_minus_with_multiplication() {
    infer("-2 * 3").assert_type_int();
}

#[test]
fn unary_not_true() {
    infer("!true").assert_type_bool();
}

#[test]
fn unary_not_false() {
    infer("!false").assert_type_bool();
}

#[test]
fn unary_not_bool_variable() {
    infer("{ let b = true; !b }").assert_type_bool();
}

#[test]
fn unary_not_comparison() {
    infer("!(1 > 2)").assert_type_bool();
}

#[test]
fn double_negation() {
    infer("!!true").assert_type_bool();
}

#[test]
fn unary_not_in_condition() {
    infer("{ let x = false; if !x { 1 } else { 2 } }").assert_type_int();
}

#[test]
fn unary_not_with_equality() {
    infer("!(1 == 2)").assert_type_bool();
}

#[test]
fn negative_in_comparison() {
    infer("-5 < 0").assert_type_bool();
}

#[test]
fn not_with_negative() {
    infer("{ let x = -5; !(x > 0) }").assert_type_bool();
}

#[test]
fn unary_in_block() {
    infer("{ let x = 10; let y = -x; y }").assert_type_int();
}

#[test]
fn unary_not_in_block() {
    infer("{ let x = true; let y = !x; y }").assert_type_bool();
}

#[test]
fn nested_unary_expressions() {
    infer("{ let a = 5; let b = -a; let c = -b; c }").assert_type_int();
}

#[test]
fn unary_minus_on_bool_should_error() {
    infer("-true").assert_infer_code("type_mismatch");
}

#[test]
fn unary_minus_on_string_should_error() {
    infer(r#"-"hello""#).assert_infer_code("type_mismatch");
}

#[test]
fn pipeline_simple() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    5 |> double
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_chained() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let add_ten = |x: int| -> int { x + 10 };
    5 |> double |> add_ten
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_multiple_chains() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let triple = |x: int| -> int { x * 3 };
    let add = |x: int| -> int { x + 1 };
    5 |> double |> triple |> add
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_with_partial_application() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    5 |> add(3)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_prepends_value_before_existing_arguments() {
    infer(
        r#"{
    let keep_first = |value: int, label: string| -> int { value };
    5 |> keep_first("five")
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_with_parenthesized_target() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    5 |> (double)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_with_parenthesized_pipeline_target() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    5 |> (3 |> add)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_is_absent_from_inferred_ast() {
    fn contains_pipeline(expression: &Expression) -> bool {
        matches!(
            expression,
            Expression::Binary {
                operator: BinaryOperator::Pipeline,
                ..
            }
        ) || expression.children().into_iter().any(contains_pipeline)
    }

    let result = infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    5 |> double |> double
  }"#,
    )
    .assert_no_errors();

    assert!(!result.ast.iter().any(contains_pipeline));
}

#[test]
fn pipeline_with_invalid_parenthesized_pipeline_target_reports_once() {
    infer(
        r#"{
    let x = 1;
    x |> (3 |> 7)
  }"#,
    )
    .assert_error_count(1);
}

#[test]
fn pipeline_chained_with_partial_application() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    let multiply = |x: int, y: int| -> int { x * y };
    5 |> add(3) |> multiply(2)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_partial_application_multiple_args() {
    infer(
        r#"{
    let sum_three = |x: int, y: int, z: int| -> int { x + y + z };
    10 |> sum_three(20, 30)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_with_strings() {
    infer(
        r#"{
    let greet = |name: string| -> string { "Hello, " + name };
    "World" |> greet
  }"#,
    )
    .assert_type_string();
}

#[test]
fn pipeline_type_transformation() {
    infer(
        r#"{
    let length = |s: string| -> int { 5 };
    "hello" |> length
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_bool_result() {
    infer(
        r#"{
    let is_positive = |x: int| -> bool { x > 0 };
    5 |> is_positive
  }"#,
    )
    .assert_type_bool();
}

#[test]
fn pipeline_with_let_binding() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let value = 5;
    value |> double
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_result_in_let() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let result = 5 |> double;
    result
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_chained_result_in_let() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let add = |x: int, y: int| -> int { x + y };
    let result = 5 |> double |> add(10);
    result
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_with_arithmetic() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    (2 + 3) |> double
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_complex_expression() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    let multiply = |x: int, y: int| -> int { x * y };
    (10 + 5) |> multiply(2) |> add(100)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_precedence_with_addition() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    2 + 3 |> double
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_in_function() {
    infer(
        r#"{
    let double = |x: int| -> int { x * 2 };
    let add_ten = |x: int| -> int { x + 10 };
    let process = |value: int| -> int { value |> double |> add_ten };
    process(5)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_placeholder_passes_value_in_its_position() {
    infer(
        r#"{
    let label = |prefix: string, count: int| -> string { prefix };
    5 |> label("items", _)
  }"#,
    )
    .assert_type_string();
}

#[test]
fn pipeline_placeholder_in_middle_position() {
    infer(
        r#"{
    let pick = |a: string, b: int, c: bool| -> int { b };
    5 |> pick("x", _, true)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_placeholder_after_prepended_step() {
    infer(
        r#"{
    let add = |x: int, y: int| -> int { x + y };
    let label = |prefix: string, count: int| -> string { prefix };
    5 |> add(1) |> label("items", _)
  }"#,
    )
    .assert_type_string();
}

#[test]
fn pipeline_placeholder_in_spread_position() {
    infer(
        r#"{
    let count = |label: string, items: VarArgs<int>| -> int { items.length() };
    [1, 2] |> count("n", _...)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_placeholder_in_argument_pipeline_belongs_to_it() {
    infer(
        r#"{
    let label = |prefix: string, count: int| -> string { prefix };
    let size = |text: string, extra: int| -> int { extra };
    1 |> size("a" |> label(_, 2), _)
  }"#,
    )
    .assert_type_int();
}

#[test]
fn pipeline_placeholder_errors_report_once() {
    for step in [
        "5 |> add(_, _)",
        "5 |> add(id(_), 1)",
        "5 |> _",
        "5 |> (_ |> add(1))",
        "5 |> (3 |> add(_, _))",
    ] {
        infer(&format!(
            r#"{{
    let add = |x: int, y: int| -> int {{ x + y }};
    let id = |x: int| -> int {{ x }};
    {step}
  }}"#
        ))
        .assert_error_count(1);
    }
}

#[test]
fn failed_pipeline_binding_accepts_any_later_use() {
    for step in ["5 |> add(_, _)", "5 |> |x| x"] {
        infer(&format!(
            r#"{{
    let add = |x: int, y: int| -> int {{ x + y }};
    let s = {step};
    let a: string = s;
    let b: int = s;
    b
  }}"#
        ))
        .assert_error_count(1);
    }
}

#[test]
fn simple_chained_field_access() {
    infer(
        r#"{
    struct C { value: int }
    struct B { c: C }
    struct A { b: B }
    let a = A { b: B { c: C { value: 42 } } };
    a.b.c.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn four_level_field_access() {
    infer(
        r#"{
    struct D { value: int }
    struct C { d: D }
    struct B { c: C }
    struct A { b: B }
    let a = A { b: B { c: C { d: D { value: 42 } } } };
    a.b.c.d.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_container_chain() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let outer = Container { value: Container { value: 42 } };
    outer.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn triple_generic_container_chain() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let c = Container { value: Container { value: Container { value: 42 } } };
    c.value.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_chain_with_type_change() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let c1 = Container { value: 42 };
    let c2 = Container { value: c1 };
    c2.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_containing_non_generic() {
    infer(
        r#"{
    struct Point { x: int, y: int }
    struct Container<T> { value: T }
    let c = Container { value: Point { x: 1, y: 2 } };
    c.value.x
    }"#,
    )
    .assert_type_int();
}

#[test]
fn non_generic_containing_generic() {
    infer(
        r#"{
    struct Container<T> { value: T }
    struct Wrapper { container: Container<int> }
    let w = Wrapper { container: Container { value: 42 } };
    w.container.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn alternating_generic_non_generic() {
    infer(
        r#"{
    struct Container<T> { value: T }
    struct Point { x: int, y: int }
    struct Outer<T> { inner: T }
    let o = Outer { inner: Point { x: 1, y: 2 } };
    let c = Container { value: o };
    c.value.inner.x
    }"#,
    )
    .assert_type_int();
}

#[test]
fn two_param_generic_chain() {
    infer(
        r#"{
    struct Pair<K, V> { key: K, value: V }
    let outer = Pair { key: "id", value: Pair { key: 1, value: 42 } };
    outer.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn two_param_generic_access_both() {
    infer(
        r#"{
    struct Pair<K, V> { key: K, value: V }
    let p = Pair { key: "name", value: 42 };
    let result = p.key;
    result
    }"#,
    )
    .assert_type_string();
}

#[test]
fn nested_two_param_generics() {
    infer(
        r#"{
    struct Pair<K, V> { key: K, value: V }
    let outer = Pair {
      key: Pair { key: "outer", value: 1 },
      value: Pair { key: "inner", value: 42 }
    };
    outer.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_field_different_instantiation() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let int_container = Container { value: 42 };
    let str_container = Container { value: "hello" };
    int_container.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_chain_multiple_types() {
    infer(
        r#"{
    struct Container<T> { value: T }
    struct Pair<K, V> { key: K, value: V }
    let c = Container { value: Pair { key: "id", value: 42 } };
    c.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn deeply_nested_same_generic() {
    infer(
        r#"{
    struct Box<T> { inner: T }
    let b = Box {
      inner: Box {
        inner: Box {
          inner: Box {
            inner: 42
          }
        }
      }
    };
    b.inner.inner.inner.inner
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_chain_with_enum() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let c = Container { value: Some(42) };
    c.value
    }"#,
    )
    .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn inference_through_generic_chain() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let get_value = |c: Container<Container<int>>| -> int { c.value.value };
    get_value
    }"#,
    )
    .assert_function_type(
        vec![con_type(
            "Container",
            vec![con_type("Container", vec![int_type()])],
        )],
        int_type(),
    );
}

#[test]
fn generic_chain_in_function_call() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let process = |x: int| -> int { x + 1 };
    let c = Container { value: Container { value: 42 } };
    process(c.value.value)
    }"#,
    )
    .assert_type_int();
}

#[test]
fn wrong_field_in_generic_chain() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let c = Container { value: Container { value: 42 } };
    c.value.wrong_field
    }"#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn field_access_on_non_struct() {
    infer(
        r#"{
    let x = 42;
    x.field
    }"#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn generic_chain_with_function_return() {
    infer(
        r#"{
    struct Container<T> { value: T }
    let make_nested = || -> Container<Container<int>> { Container { value: Container { value: 42 } } };
    let result = make_nested();
    result.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn nested_generic_with_mixed_params() {
    infer(
        r#"{
    struct Container<T> { value: T }
    struct Pair<K, V> { key: K, value: V }
    let nested = Container {
      value: Pair {
        key: Container { value: "id" },
        value: Container { value: 42 }
      }
    };
    nested.value.value.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn triple_nested_different_generics() {
    infer(
        r#"{
    struct Container<T> { value: T }
    struct Wrapper<T> { data: T }
    struct Holder<T> { item: T }
    let nested = Container {
      value: Wrapper {
        data: Holder {
          item: 42
        }
      }
    };
    nested.value.data.item
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_first_field_non_generic_second() {
    infer(
        r#"{
    struct Point { x: int, y: int }
    struct Container<T> { value: T, metadata: string }
    let c = Container { value: Point { x: 1, y: 2 }, metadata: "data" };
    c.value.x
    }"#,
    )
    .assert_type_int();
}

#[test]
fn multiple_fields_generic_access() {
    infer(
        r#"{
    struct Pair<K, V> { first: K, second: V }
    let p = Pair { first: Container { value: 1 }, second: Container { value: "hello" } };
    struct Container<T> { value: T }
    p.first.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn empty_block() {
    infer("{}").assert_type_unit();
}

#[test]
fn block_single_expression() {
    infer("{ 42 }").assert_type_int();
}

#[test]
fn block_with_binding() {
    infer("{ let x = 5; x }").assert_type_int();
}

#[test]
fn block_with_multiple_bindings() {
    infer("{ let x = 10; let y = 20; x + y }").assert_type_int();
}

#[test]
fn block_with_only_let_statement() {
    infer("{ let x = 5 }").assert_type_unit();
}

#[test]
fn block_with_multiple_let_statements() {
    infer("{ let x = 10; let y = 20 }").assert_type_unit();
}

#[test]
fn block_returns_bool() {
    infer("{ let x = 5; x > 0 }").assert_type_bool();
}

#[test]
fn nested_blocks() {
    infer(
        r#"
    {
      let x = {
        let y = 5;
        y + 1
      };
      x * 2
    }
        "#,
    )
    .assert_type_int();
}

#[test]
fn infer_bool() {
    infer("{ let flag = true; flag }").assert_type_bool();
}

#[test]
fn infer_string() {
    infer("{ let greeting = \"hello\"; greeting }").assert_type_string();
}

#[test]
fn annotation_int() {
    infer("{ let x: int = 42; x }").assert_type_int();
}

#[test]
fn annotation_bool() {
    infer("{ let flag: bool = true; flag }").assert_type_bool();
}

#[test]
fn annotation_mismatch() {
    infer("{ let x: bool = 42; x }").assert_type_mismatch();
}

#[test]
fn mixed_annotations() {
    infer("{ let x = 10; let y: int = 20; x + y }").assert_type_int();
}

#[test]
fn variable_in_arithmetic() {
    infer("{ let x = 10; x + 5 }").assert_type_int();
}

#[test]
fn chained_operations() {
    infer("{ let x = 10; let y = x + 5; y }").assert_type_int();
}

#[test]
fn shadowing_same_type() {
    infer("{ let x = 1; let x = 2; x }").assert_type_int();
}

#[test]
fn shadowing_different_types() {
    infer("{ let x = 1; let x = true; x }").assert_type_bool();
}

#[test]
fn undefined_variable() {
    infer("undefined_var").assert_not_found();
}

#[test]
fn use_before_definition() {
    infer("{ let x = y; let y = 42; x }").assert_not_found();
}

#[test]
fn block_with_local_function_declaration() {
    infer(
        r#"
    {
      let helper = |x: int| -> int { x + 1 };

      let result = helper(5);
      result
    }
        "#,
    )
    .assert_type_int();
}

#[test]
fn block_with_local_struct_declaration() {
    infer(
        r#"
    {
      struct Point {
        x: int,
        y: int,
      }

      let p = Point { x: 10, y: 20 };
      p.x
    }
        "#,
    )
    .assert_type_int();
}

#[test]
fn reference_of_variable() {
    infer("{ let x = 42; &x }").assert_type(ref_type(int_type()));
}

#[test]
fn reference_of_struct_literal() {
    infer(
        r#"{
    struct Foo { value: int }
    &Foo { value: 42 }
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn can_take_address_of_function_call() {
    infer(
        r#"{
    let make_int = || -> int { 42 };
    &make_int()
  }"#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn cannot_take_address_of_field_on_function_call() {
    infer(
        r#"{
    struct Foo { value: int }
    let make_foo = || -> Foo { Foo { value: 42 } };
    &make_foo().value
  }"#,
    )
    .assert_infer_code("non_addressable_expression");
}

#[test]
fn cannot_take_address_of_field_on_parenthesized_function_call() {
    infer(
        r#"{
    struct Foo { value: int }
    let make_foo = || -> Foo { Foo { value: 42 } };
    &(make_foo()).value
  }"#,
    )
    .assert_infer_code("non_addressable_expression");
}

#[test]
fn cannot_take_address_of_literal() {
    infer("&42").assert_infer_code("non_addressable_expression");
}

#[test]
fn cannot_take_address_of_binary_expression() {
    infer("&(1 + 2)").assert_infer_code("non_addressable_expression");
}

#[test]
fn cannot_take_address_of_conditional() {
    infer("&(if true { 1 } else { 2 })")
        .assert_infer_code("non_addressable_expression")
        .assert_infer_code("complex_sub_expression");
}

#[test]
fn can_take_address_of_field_access() {
    infer(
        r#"{
    struct Foo { value: int }
    let f = Foo { value: 42 };
    &f.value
  }"#,
    )
    .assert_type(ref_type(int_type()));
}

#[test]
fn cannot_take_address_of_index_on_map_call() {
    infer(
        r#"{
    let make_map = || -> Map<string, int> { Map.new() };
    &make_map()["k"]
  }"#,
    )
    .assert_infer_code("non_addressable_expression");
}

#[test]
fn can_take_address_of_slice_call_index() {
    infer(
        r#"{
    let make_slice = || -> Slice<int> { [1, 2, 3] };
    &make_slice()[0]
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn cannot_take_address_of_field_on_struct_literal() {
    infer(
        r#"{
    struct Point { x: int }
    &Point { x: 1 }.x
  }"#,
    )
    .assert_infer_code("non_addressable_expression");
}

#[test]
fn cannot_assign_to_field_on_function_call() {
    infer(
        r#"{
    struct Box { x: int }
    fn make_box() -> Box { Box { x: 1 } }
    make_box().x = 2
  }"#,
    )
    .assert_infer_code("non_addressable_assignment");
}

#[test]
fn cannot_assign_to_field_on_struct_literal() {
    infer(
        r#"{
    struct Point { x: int }
    Point { x: 1 }.x = 2
  }"#,
    )
    .assert_infer_code("non_addressable_assignment");
}

#[test]
fn cannot_assign_to_tuple_literal_field() {
    infer(
        r#"{
    (1, 2).0 = 3
  }"#,
    )
    .assert_infer_code("non_addressable_assignment");
}

const GO_CONSTANTS_TYPEDEF: &str = r#"
pub interface Order {
  fn Name() -> string
}

#[go(read_only)]
pub var Big: Order

pub const Limit: int = 3

pub var Current: Order

pub struct Mode(int)

#[go(read_only)]
pub var Fast: Mode
"#;

#[test]
fn cannot_assign_to_go_package_constant() {
    let input = r#"
import "go:example.com/order"

fn main() {
  order.Limit = 4
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code("non_addressable_assignment");
}

#[test]
fn cannot_take_address_of_go_package_constant() {
    let input = r#"
import "go:example.com/order"

fn main() {
  let _ = &order.Limit
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code("non_addressable_const");
}

#[test]
fn cannot_take_address_of_parenthesized_constant() {
    let input = r#"
import "go:example.com/order"

const LOCAL = 1

fn main() {
  let _ = &(order.Limit)
  let _ = &(LOCAL)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code_count("non_addressable_const", 2);
}

#[test]
fn cannot_take_address_of_block_local_constant() {
    let input = r#"
fn main() {
  const MAX = 100
  let _ = &MAX
  let _ = (&MAX).*
}
"#;
    infer(input).assert_infer_code_count("non_addressable_const", 2);
}

#[test]
fn a_reference_read_once_checks_like_its_operand() {
    let input = r#"
fn test(m: mut Map<string, int>, key: string) {
  (&m).delete(key)
  let xs = [1, 2]
  let _ = (&xs).append(3)
}
"#;
    infer(input).assert_no_errors();
}

#[test]
fn cannot_assign_to_read_only_go_variable() {
    let input = r#"
import "go:example.com/order"

fn main() {
  order.Big = order.Current
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code("non_addressable_assignment");
}

#[test]
fn explicit_type_argument_on_method_through_writable_reference() {
    let input = r#"
struct Counter { n: int }

impl Counter {
  fn put<T>(self: mut Ref<Counter>, v: T) -> T {
    self.n += 1
    v
  }
}

fn main() {
  let mut c = Counter { n: 0 }
  let r: mut Ref<Counter> = &c
  let _ = r.put<int>(1)
}
"#;
    infer(input).assert_no_errors();
}

#[test]
fn explicit_type_argument_on_method_through_read_only_reference() {
    let input = r#"
struct Counter { n: int }

impl Counter {
  fn put<T>(self: mut Ref<Counter>, v: T) -> T {
    self.n += 1
    v
  }
}

fn main() {
  let mut c = Counter { n: 0 }
  let r = &c
  let _ = r.put<int>(1)
}
"#;
    infer(input).assert_infer_code("needs_writable");
}

#[test]
fn cannot_assign_to_method() {
    let input = r#"
struct Handler { label: string }

impl Handler {
  fn describe(self) -> string { self.label }
}

fn main() {
  let mut h = Handler { label: "h" }
  h.describe = || "x"
  let _ = h
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_method_through_writable_receiver() {
    let input = r#"
struct Handler { label: string }

impl Handler {
  fn reset(self: mut Ref<Handler>) {
    self.describe = |e: string| e
  }

  fn describe(self, e: string) -> string { f"{self.label}: {e}" }
}

fn main() {
  let mut h = Handler { label: "h" }
  h.reset()
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_static_method() {
    let input = r#"
struct Point { x: int }

impl Point {
  fn origin() -> Point { Point { x: 0 } }
}

fn main() {
  Point.origin = || Point { x: 1 }
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_function() {
    let input = r#"
fn answer() -> int { 42 }

fn main() {
  answer = || 0
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_enum_variant() {
    let input = r#"
enum Color { Red, Blue }

fn main() {
  Color.Red = Color.Blue
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_go_package_function() {
    let input = r#"
import "go:example.com/order"

fn main() {
  order.Parse = order.Parse
}
"#;
    let typedef = r#"
pub fn Parse(s: string) -> int
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", typedef)])
        .assert_infer_code("non_addressable_assignment")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_prelude_variant() {
    let input = r#"
fn main() {
  None = Some(1)
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_contains("enum variant")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_type() {
    let input = r#"
struct Point { x: int }

fn main() {
  Point = Point { x: 1 }
}
"#;
    infer(input)
        .assert_infer_code("non_addressable_assignment")
        .assert_error_contains("cannot assign to type")
        .assert_error_count(1);
}

#[test]
fn cannot_assign_to_go_package_type() {
    let input = r#"
import "go:example.com/order"

fn main() {
  order.Item = order.Item { id: 1 }
}
"#;
    let typedef = r#"
pub struct Item { pub id: int }
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", typedef)])
        .assert_infer_code("record_struct_value")
        .assert_error_count(1);
}

#[test]
fn cannot_take_address_of_read_only_go_variable() {
    let input = r#"
import "go:example.com/order"

fn main() {
  let _ = &(order.Fast)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code("non_addressable_expression");
}

#[test]
fn read_only_go_variable_is_not_a_constant() {
    let input = r#"
import "go:example.com/order"

const BIG = order.Big

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_infer_code("const_requires_simple_expression");
}

#[test]
fn can_assign_to_go_package_variable() {
    let input = r#"
import "go:example.com/order"

fn main() {
  order.Current = order.Big
  let _ = order.Big.Name()
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/order", GO_CONSTANTS_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn can_assign_to_field_on_ref_returning_call() {
    infer(
        r#"{
    struct Point { x: int }
    let make = || -> mut Ref<Point> { &Point { x: 1 } };
    make().x = 2
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn can_take_address_of_field_on_ref_returning_call() {
    infer(
        r#"{
    struct Point { x: int }
    let make = || -> Ref<Point> { &Point { x: 1 } };
    &make().x
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn immutable_let_fix_inserts_mut() {
    let fixed = apply_infer_fixes(
        r#"fn main() {
  let n = 1;
  n = 2;
  let _ = n
}"#,
    );
    assert!(
        fixed.contains("let mut n = 1"),
        "the fix must make the binding mutable: {fixed}"
    );
}

#[test]
fn container_let_write_fix_inserts_mut() {
    let fixed = apply_infer_fixes(
        r#"fn main() {
  let scores = [70, 85]
  scores[0] = 100
  let _ = scores
}"#,
    );
    assert!(
        fixed.contains("let mut scores = [70, 85]"),
        "the fix must make the binding mutable: {fixed}"
    );
}

#[test]
fn container_let_write_from_read_only_source_keeps_path_help() {
    infer(
        r#"fn source() -> Slice<int> {
  [1, 2]
}
fn main() {
  let xs = source()
  xs[0] = 9
  let _ = xs
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn container_let_write_reports_once_per_binding() {
    infer(
        r#"fn main() {
  let xs = [3, 1, 2]
  xs[0] = 0
  xs[1] = 0
  xs[2] = 0
  let _ = xs
}"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn pointer_compound_write_reports_single_deref_hint() {
    infer(
        r#"fn bump(n: mut Ref<int>) {
  n += 1
}"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn immutable_destructured_binding_gets_no_fix() {
    let result = infer(
        r#"fn main() {
  let (a, b) = (1, 2);
  a = b;
  let _ = (a, b)
}"#,
    );
    assert!(
        result
            .errors
            .iter()
            .all(|diagnostic| diagnostic.suggested_fix().is_none()),
        "`mut` is not spellable in a pattern, so no fix may be offered"
    );
}

#[test]
fn immutable_binding_reports_once_across_uses() {
    infer(
        r#"{
    let n = 1;
    n = 2;
    n = 3;
    let _ = n
  }"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn cannot_append_to_immutable_slice() {
    infer(
        r#"{
    let s = [1, 2, 3];
    s = s.append(4)
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn append_on_mutable_slice_is_allowed() {
    infer(
        r#"{
    let mut s = [1, 2, 3];
    s.append(4)
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn append_in_expression_position_no_mut_required() {
    infer(
        r#"{
    let s = [1, 2, 3];
    let s2 = s.append(4);
    s2
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn append_as_return_value_no_mut_required() {
    infer(
        r#"
fn test(s: Slice<int>) -> Slice<int> {
  s.append(4)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cannot_append_to_immutable_slice_mid_block() {
    infer(
        r#"{
    let s = [1, 2, 3];
    s = s.append(4);
    s
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn append_in_if_branch_no_mut_required() {
    infer(
        r#"
fn test(s: Slice<int>, flag: bool) -> Slice<int> {
  if flag { s.append(4) } else { s }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn append_in_if_branch_let_binding_no_mut_required() {
    infer(
        r#"{
    let s = [1, 2, 3];
    let flag = true;
    let result = if flag { s.append(4) } else { s };
    result
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn append_in_match_arm_no_mut_required() {
    infer(
        r#"
fn test(s: Slice<int>, x: int) -> Slice<int> {
  match x {
    1 => s.append(4),
    _ => s,
  }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cannot_delete_from_immutable_map() {
    infer(
        r#"{
    let m = Map.from([("a", 1)]);
    m.delete("a")
  }"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn delete_on_mutable_map_is_allowed() {
    infer(
        r#"{
    let mut m = Map.from([("a", 1)]);
    m.delete("a")
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn cannot_copy_into_immutable_slice() {
    infer(
        r#"{
    let dst = [0, 0, 0];
    dst.copy_from([1, 2, 3])
  }"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn copy_from_on_mutable_slice_is_allowed() {
    infer(
        r#"{
    let mut dst = [0, 0, 0];
    dst.copy_from([1, 2, 3])
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_value_to_ref_receiver() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn main() {
      let mut foo = Foo { value: 42 };
      foo.increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_struct_literal_receiver() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn main() {
      Foo { value: 42 }.increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_field_access_receiver() {
    infer(
        r#"
    struct Inner { value: int }

    impl Inner {
      fn increment(self: mut Ref<Inner>) { self.value = self.value + 1 }
    }

    struct Outer { inner: Inner }

    fn main() {
      let mut outer = Outer { inner: Inner { value: 42 } };
      outer.inner.increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_slice_index_receiver() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn main() {
      let mut items: mut Slice<Foo> = [Foo { value: 42 }];
      items[0].increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_deref_ref_to_value_receiver() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn get_value(self: Foo) -> int { self.value }
    }

    fn main() -> int {
      let foo = Foo { value: 42 };
      let foo_ref: Ref<Foo> = &foo;
      foo_ref.get_value()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_deref_nested_field() {
    infer(
        r#"
    struct Inner { value: int }

    impl Inner {
      fn get_value(self: Inner) -> int { self.value }
    }

    struct Outer { inner: Inner }

    fn main() -> int {
      let outer = Outer { inner: Inner { value: 42 } };
      let outer_ref: Ref<Outer> = &outer;
      outer_ref.inner.get_value()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn field_read_through_nested_ref_rejected() {
    infer(
        r#"
    struct P { a: int }

    fn field(x: Ref<Ref<P>>) -> int { x.a }
        "#,
    )
    .assert_infer_code("field_through_nested_ref");
}

#[test]
fn tuple_element_through_nested_ref_rejected() {
    infer(
        r#"
    fn first(x: Ref<Ref<Ref<(int, string)>>>) -> int { x.0 }
        "#,
    )
    .assert_infer_code("field_through_nested_ref");
}

#[test]
fn field_read_after_deref_of_nested_ref_allowed() {
    infer(
        r#"
    struct P { a: int }

    fn field(x: Ref<Ref<P>>) -> int { x.*.a }

    fn element(x: Ref<Ref<Ref<(int, string)>>>) -> int { x.*.*.0 }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_function_call_receiver() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn make_foo() -> Foo { Foo { value: 42 } }

    fn main() {
      make_foo().increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_function_call_receiver_with_return() {
    infer(
        r#"
    struct Counter(int)

    impl Counter {
      fn get(self: Ref<Counter>) -> int { self.0 }
    }

    fn make_counter(n: int) -> Counter { Counter(n) }

    fn main() -> int {
      make_counter(1).get()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn no_coercion_needed_when_types_match() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn get_value(self: Foo) -> int { self.value }
    }

    fn main() -> int {
      let foo = Foo { value: 42 };
      foo.get_value()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn no_coercion_needed_ref_matches() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn main() {
      let mut foo = Foo { value: 42 };
      let foo_ref: mut Ref<Foo> = &foo;
      foo_ref.increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn explicit_ref_still_works() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn increment(self: mut Ref<Foo>) { self.value = self.value + 1 }
    }

    fn main() {
      let mut foo = Foo { value: 42 };
      (&foo).increment()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_generic_method() {
    infer(
        r#"
    struct Container<T> { value: T }

    impl<T> Container<T> {
      fn set(self: mut Ref<Container<T>>, v: T) { self.value = v }
    }

    fn main() {
      let mut c = Container { value: 42 };
      c.set(100)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn auto_address_generic_method_with_explicit_type_args() {
    infer(
        r#"
    struct Foo { value: int }

    impl Foo {
      fn convert<T>(self: Ref<Foo>, v: T) -> T { v }
    }

    fn main() -> string {
      let mut foo = Foo { value: 42 };
      foo.convert<string>("hello")
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn equality_on_unbounded_generic_rejected() {
    infer(
        r#"
    fn make_predicate<T>(threshold: T) -> fn(T) -> bool {
      |val| val == threshold
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("param_needs_comparable_bound");
}

#[test]
fn not_equal_on_unbounded_generic_rejected() {
    infer(
        r#"
    fn dedup<T>(items: Slice<T>) -> Slice<T> {
      let mut result: Slice<T> = [];
      for item in items {
        if result.length() == 0 || result[result.length() - 1] != item {
          result.append(item);
        }
      }
      result
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("param_needs_comparable_bound");
}

#[test]
fn arithmetic_on_unbounded_generic_rejected() {
    infer(
        r#"
    fn add_generic<T>(a: T, b: T) -> T {
      a + b
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn float_modulo_rejected() {
    infer(
        r#"
    fn main() {
      let x: float64 = 10.0;
      let y: float64 = 3.0;
      let _ = x % y;
    }
        "#,
    )
    .assert_infer_code("unsupported_modulo");
}

#[test]
fn int_modulo_still_works() {
    infer(
        r#"
    fn main() {
      let x = 10;
      let y = 3;
      let _ = x % y;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn folded_division_by_zero_rejected() {
    infer(
        r#"
    fn main() {
      let _ = 1 / (2 - 2);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn folded_remainder_by_zero_rejected() {
    infer(
        r#"
    fn main() {
      let _ = 1 % (2 - 2);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn folded_nonzero_divisor_valid() {
    infer(
        r#"
    fn main() {
      let _ = 1 / (2 - 1);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn constant_float_division_by_zero_rejected() {
    infer(
        r#"
    fn main() {
      let inf = 1.0 / 0.0;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn constant_float_zero_division_by_zero_rejected() {
    infer(
        r#"
    fn main() {
      let nan = 0.0 / 0.0;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn user_method_named_length_is_not_constant() {
    infer(
        r#"
    struct S(string)
    impl S { fn length(self) -> int { 7 } }
    const S0: S = ""
    fn main() {
      let _ = 1 / S0.length();
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn raw_string_constant_keeps_backslash() {
    infer(
        r#"
    const S = r"\n"
    fn main() {
      let _ = S.byte_at(1);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn nul_escape_is_one_byte() {
    infer(
        r#"
    fn main() {
      let _ = "\0".byte_at(1);
    }
        "#,
    )
    .assert_infer_code("index_out_of_bounds");
}

#[test]
fn local_float32_constant_rounds_to_its_type() {
    infer(
        r#"
    fn main() {
      const A: float32 = 16777217.0
      let _ = 1 / ((A as int) - 16777216);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn package_float32_constant_rounds_to_its_type() {
    infer(
        r#"
    const A: float32 = 16777217.0
    fn main() {
      let _ = 1 / ((A as int) - 16777216);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn package_float_constant_past_u64_keeps_its_value() {
    infer(
        r#"
    const A: float64 = 36893488147419103232
    fn main() {
      let _ = A as uint64;
    }
        "#,
    )
    .assert_infer_code("constant_conversion_overflow");
}

#[test]
fn pattern_literal_past_its_type_rejected() {
    infer(
        r#"
    fn f(x: uint8) -> bool {
      match x {
        256 => true,
        _ => false,
      }
    }
    fn main() {
      let _ = f(1);
    }
        "#,
    )
    .assert_infer_code("integer_literal_overflow");
}

#[test]
fn constant_index_into_string_alias_rejected() {
    infer(
        r#"
    type S = string
    const A: S = ""
    fn main() {
      let _ = A.byte_at(0);
    }
        "#,
    )
    .assert_infer_code("index_out_of_bounds");
}

#[test]
fn double_negated_constant_past_u64_keeps_its_value() {
    infer(
        r#"
    const A: float64 = -(-36893488147419103232)
    fn main() {
      let _ = 1.0 / (A - 36893488147419103232);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn newtype_field_of_constant_is_constant() {
    infer(
        r#"
    struct N(int)
    const Z: N = 0
    fn main() {
      let _ = 1 / Z.0;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn length_of_array_behind_reference_is_constant() {
    infer(
        r#"
    fn f(a: Ref<Array<int, 0>>) -> int {
      1 / a.length()
    }
    fn main() {}
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn length_of_array_with_constant_call_is_constant() {
    infer(
        r#"
    struct S { a: Array<int, 1> }
    fn main() {
      let _ = 1 / (S { a: [min(1, 2)] }.a.length() - 1);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn element_overflow_inside_constant_length_rejected() {
    infer(
        r#"
    struct S { a: Array<uint8, 1> }
    fn main() {
      let _ = S { a: [256] }.a.length();
    }
        "#,
    )
    .assert_infer_code("integer_literal_overflow");
}

#[test]
fn integer_literal_past_512_bits_rejected() {
    infer(
        r#"
    fn f() -> int { 0x100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000 }
    fn main() {
      let _ = f();
    }
        "#,
    )
    .assert_infer_code("constant_too_large");
}

#[test]
fn inclusive_slice_bound_at_i128_max_does_not_crash() {
    infer(
        r#"
    fn f(xs: Slice<int>) -> Slice<int> {
      xs[0..=170141183460469231731687303715884105727]
    }
    fn main() {
      let _ = f([1]);
    }
        "#,
    )
    .assert_infer_code("integer_literal_overflow");
}

#[test]
fn compound_shift_by_negative_count_rejected() {
    infer(
        r#"
    fn main() {
      let mut n = 1;
      n <<= -1;
      let _ = n;
    }
        "#,
    )
    .assert_infer_code("negative_shift");
}

#[test]
fn try_block_two_question_marks_different_t_custom_error() {
    infer(
        r#"
    struct MyError { msg: string }
    impl MyError { fn Error(self) -> string { self.msg } }

    fn get_name() -> Result<string, MyError> { Ok("Alice") }
    fn get_age() -> Result<int, MyError> { Ok(30) }

    fn combine() -> Result<(string, int), MyError> {
      let nr = get_name();
      let ar = get_age();
      let result = try {
        let n = nr?;
        let a = ar?;
        (n, a)
      };
      result
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn try_block_question_marks_inline_custom_error() {
    infer(
        r#"
    struct MyError { msg: string }
    impl MyError { fn Error(self) -> string { self.msg } }

    fn get_name() -> Result<string, MyError> { Ok("Alice") }
    fn get_age() -> Result<int, MyError> { Ok(30) }

    fn combine() -> Result<(string, int), MyError> {
      try {
        let n = get_name()?;
        let a = get_age()?;
        (n, a)
      }
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_function_reference_assigned_to_concrete_fn_type() {
    infer(
        r#"
    interface HasName {
      fn name() -> string
    }

    struct Person { full_name: string }
    impl Person { fn name(self) -> string { self.full_name } }

    fn get_name<T: HasName>(t: T) -> string { t.name() }

    fn main() {
      let p = Person { full_name: "Alice" };
      let name_getter: fn(Person) -> string = get_name;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ref_param_field_write_in_free_function() {
    infer(
        r#"
    struct Point { x: int, y: int }

    fn set_x(p: mut Ref<Point>, val: int) {
      p.*.x = val
    }

    fn main() {
      let mut pt = Point { x: 0, y: 0 };
      set_x(&pt, 42)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn pointer_deref_assignment_no_ice() {
    infer(
        r#"
    fn main() {
      let mut count = 0;
      (&count).* = (&count).* + 1
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ref_binding_field_mutation_through_writable_ref() {
    infer(
        r#"
    struct Point { x: int, y: int }

    fn test() {
      let mut p = Point { x: 1, y: 2 }
      let mut r = &p
      r.x = 50
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn range_variable_slice_index() {
    infer(
        r#"
    fn main() {
      let items = [10, 20, 30, 40, 50];
      let r = 2..5;
      let sliced: Slice<int> = items[r]
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn string_integer_index_errors() {
    infer(r#"{ let s = "hello"; s[3] }"#).assert_infer_code("string_not_indexable");
}

#[test]
fn string_byte_at_returns_byte() {
    infer(r#"{ let s = "hello"; s.byte_at(3) }"#).assert_type(byte_type());
}

#[test]
fn string_rune_at_returns_rune() {
    infer(r#"{ let s = "hello"; s.rune_at(3) }"#).assert_type_char();
}

#[test]
fn defer_in_closure_inside_loop() {
    infer(
        r#"
    fn cleanup() {}

    fn main() {
      for i in 0..3 {
        let f = || {
          defer cleanup()
          42
        };
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn break_value_in_while_rejected() {
    infer(
        r#"
    fn main() {
      let mut n = 0;
      while n < 100 {
        n = n + 1;
        if n > 5 { break n }
      }
    }
        "#,
    )
    .assert_infer_code("break_value_in_non_loop");
}

#[test]
fn break_value_in_for_rejected() {
    infer(
        r#"
    fn main() {
      for i in 0..10 {
        if i == 5 { break i }
      }
    }
        "#,
    )
    .assert_infer_code("break_value_in_non_loop");
}

#[test]
fn const_shadow_with_let_clear_error() {
    infer(
        r#"
    const MY_CONST = 42

    fn main() {
      let MY_CONST = "shadowed"
    }
        "#,
    )
    .assert_infer_code("uppercase_binding");
}

#[test]
fn closure_after_let_on_new_line() {
    infer(
        r#"
    fn make_counter() -> fn() -> int {
      let mut count = 0
      || {
        count = count + 1
        count
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn option_enum_equality_comparable() {
    infer(
        r#"
    enum Color { Red, Green, Blue }

    fn test() -> bool {
      let o1 = Some(Color.Red)
      let o2 = Some(Color.Red)
      o1 == o2
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn slice_index_wrong_type_single_diagnostic() {
    let result = infer(r#"{ let _ = [1,2,3][true] }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn numeric_binary_wrong_type_single_diagnostic() {
    let result = infer(r#"{ let _ = 1 + true }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn assignment_type_mismatch_single_diagnostic() {
    let result = infer(r#"{ let mut x = 0; x = true; let _ = x }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn annotated_map_binding_bad_key_single_diagnostic() {
    let result = infer(
        r#"
    struct Holder { items: Slice<int> }

    fn test() -> int {
      let m: Map<Holder, int> = Map.new()
      m.length()
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_clone_no_error() {
    infer(r#"{ let a = [1, 2]; let mut b = a.clone(); b = b.append(3); let _ = b; let _ = a }"#)
        .assert_no_errors();
}

#[test]
fn mut_binding_from_call_no_error() {
    infer(r#"{ let mut b = Slice.new<int>(); b = b.append(1); let _ = b }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_literal_no_error() {
    infer(r#"{ let mut b = [1, 2]; b = b.append(3); let _ = b }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_subslice_clone_no_error() {
    infer(r#"{ let a = [1, 2, 3]; let mut b = a[1..3].clone(); b[0] = 9; let _ = b; let _ = a }"#)
        .assert_no_errors();
}

#[test]
fn mut_binding_from_subslice_single_diagnostic() {
    let result =
        infer(r#"{ let a = [1, 2, 3]; let mut b = a[1..3]; b[0] = 9; let _ = b; let _ = a }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn immutable_binding_from_binding_no_error() {
    infer(r#"{ let a = [1, 2]; let b = a; let _ = b }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_ref_no_error() {
    infer(r#"{ let a = 1; let r = &a; let mut r2 = r; r2 = &a; let _ = r2 }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_scalar_element_no_error() {
    infer(r#"{ let xs = [1, 2]; let mut x = xs[0]; x += 1; let _ = x }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_binding_single_diagnostic() {
    let result = infer(r#"{ let a = [1, 2]; let mut b = a; b[0] = 99; let _ = b; let _ = a }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_self_shrink_reassignment_no_error() {
    infer(r#"{ let mut it = Slice.new<int>(); it = it[1..]; let _ = it }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_struct_place_single_diagnostic() {
    let result = infer(
        r#"
    struct Doc { tags: Slice<string> }

    fn main() {
      let d1 = Doc { tags: ["x"] }
      let mut d2 = d1
      d2.tags[0] = "y"
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_scalar_struct_no_error() {
    infer(
        r#"
    struct Point { x: int, y: int }

    fn main() {
      let p1 = Point { x: 1, y: 2 }
      let mut p2 = p1
      p2.x = 3
      let _ = p1
      let _ = p2
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_from_tuple_place_single_diagnostic() {
    let result = infer(
        r#"
    fn source() -> (Slice<string>, int) {
      (["x"], 1)
    }
    fn main() {
      let t1 = source()
      let mut t2 = t1
      t2.0[0] = "y"
      let _ = t1
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn tuple_component_write_after_rebind_accepted() {
    infer(
        r#"fn main() {
  let t1 = (["x"], 1)
  let mut t2 = t1
  t2.0[0] = "y"
  let _ = t1
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_from_enum_place_single_diagnostic() {
    let result = infer(
        r#"
    enum Holder { Tags(Slice<string>), Empty }

    fn main() {
      let h1 = Holder.Tags(["x"])
      let mut tags = match h1 { Holder.Tags(t) => t, Holder.Empty => [] }
      tags[0] = "y"
      let _ = h1
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_nested_slice_clone_no_error() {
    infer(r#"{ let a = [[1], [2]]; let mut b = a.clone(); b[0][0] = 9; let _ = a; let _ = b }"#)
        .assert_no_errors();
}

#[test]
fn mut_binding_specialized_clone_opaque_no_error() {
    infer(
        r#"
    struct Box<T> { items: mut Slice<T> }

    impl Box<int> {
      fn clone(self) -> mut Box<int> {
        Box { items: self.items.clone() }
      }
    }

    fn main() {
      let g1 = Box { items: [1] }
      let mut g2 = g1.clone()
      g2.items[0] = 9
      let _ = g1
      let _ = g2
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_specialized_clone_not_trusted_single_diagnostic() {
    let result = infer(
        r#"
    struct Box<T> { items: Slice<T> }

    impl Box<int> {
      fn clone(self) -> Box<int> {
        Box { items: self.items.clone() }
      }
    }

    fn main() {
      let g1 = Box { items: ["x"] }
      let mut g2 = g1
      g2.items[0] = "y"
      let _ = g1
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_shadowing_severing_clone_no_error() {
    infer(
        r#"
    fn test() {
      let a = [[1]]
      {
        let mut a = a.clone()
        a[0][0] = 9
        let _ = a
      }
      let _ = a
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_reassign_own_clone_no_error() {
    infer(r#"{ let mut b = [[1]]; b = b.clone(); let _ = b }"#).assert_no_errors();
}

#[test]
fn mut_binding_user_clone_opaque_no_error() {
    infer(
        r#"
    struct Doc { tags: mut Slice<string> }

    impl Doc {
      fn clone(self) -> mut Doc {
        Doc { tags: self.tags.clone() }
      }
    }

    fn main() {
      let d1 = Doc { tags: ["x"] }
      let mut d2 = d1.clone()
      d2.tags[0] = "y"
      let _ = d1
      let _ = d2
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_user_clone_not_vouched_single_diagnostic() {
    let result = infer(
        r#"
    struct Doc { tags: Slice<string> }

    impl Doc {
      fn clone(self) -> Doc {
        self
      }
    }

    fn main() {
      let d1 = Doc { tags: ["x"] }
      let mut d2 = d1
      d2.tags[0] = "y"
      let _ = d1
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_container_of_user_clone_single_diagnostic() {
    let result = infer(
        r#"
    struct Doc { tags: Slice<string> }

    impl Doc {
      fn clone(self) -> Doc {
        self
      }
    }

    fn main() {
      let docs = [Doc { tags: ["x"] }]
      let mut copy = docs.clone()
      copy[0].tags[0] = "y"
      let _ = docs
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_block_tail_single_diagnostic() {
    let result = infer(r#"{ let a = [1, 2, 3]; let mut b = { a }; b[0] = 9; let _ = a }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_constructor_field_single_diagnostic() {
    let result = infer(
        r#"
    struct Box { items: Slice<int> }

    fn main() {
      let a = [1, 2, 3]
      let mut boxed = Box { items: a }
      boxed.items[0] = 9
      let _ = a
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_tuple_literal_single_diagnostic() {
    let result = infer(r#"{ let a = [1, 2, 3]; let mut p = (a, 0); p.0[0] = 9; let _ = a }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_if_branch_single_diagnostic() {
    let result = infer(
        r#"{ let a = [1, 2, 3]; let c = true; let mut b = if c { a } else { [0] }; b[0] = 9; let _ = a }"#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_slice_literal_element_single_diagnostic() {
    let result = infer(r#"{ let a = [1, 2, 3]; let mut o = [a]; o[0][0] = 9; let _ = a }"#);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_constructor_field_clone_no_error() {
    infer(
        r#"
    struct Box { items: mut Slice<int> }

    fn main() {
      let a = [1, 2, 3]
      let mut boxed = Box { items: a.clone() }
      boxed.items[0] = 9
      let _ = a
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_from_if_branch_clone_no_error() {
    infer(
        r#"{ let a = [1, 2, 3]; let c = true; let mut b = if c { a.clone() } else { [0] }; b[0] = 9; let _ = a }"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_from_scalar_tuple_literal_no_error() {
    infer(r#"{ let mut p = (1, 2); p.0 = 9; let _ = p }"#).assert_no_errors();
}

#[test]
fn mut_binding_from_tuple_struct_constructor_single_diagnostic() {
    let result = infer(
        r#"
    struct Pair(Slice<int>, int)

    fn main() {
      let a = [1, 2, 3]
      let mut p = Pair(a, 0)
      p.0[0] = 9
      let _ = a
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mut_binding_from_block_local_shadow_no_error() {
    infer(
        r#"
    fn main() {
      let x = [1, 2, 3]
      let mut b = { let mut x = [9, 9]; x }
      b[0] = 0
      let _ = x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_reassignment_moves_binding_into_constructor_no_error() {
    infer(
        r#"
    struct Wrap(Slice<int>)

    fn main() {
      let mut w = Wrap([1])
      let p = [2, 3]
      w = Wrap(p)
      let _ = w
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_binding_from_unit_if_no_error() {
    infer(r#"{ let a = [1, 2, 3]; let c = true; let mut b = if c { a }; let _ = b; let _ = a }"#)
        .assert_no_errors();
}

#[test]
fn mut_binding_from_enum_struct_variant_no_error() {
    infer(
        r#"
    enum Holder { Tags { items: Slice<int> }, Empty }

    fn main() {
      let a = [1, 2, 3]
      let mut h = Holder.Tags { items: a }
      let _ = h
      let _ = a
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn float_remainder_by_zero_single_diagnostic() {
    let result = infer(
        r#"
    fn main() {
      let x = 3.5;
      let _ = x % 0.0;
    }
        "#,
    );
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn complex_division_by_zero_rejected() {
    infer(
        r#"
    fn main() {
      let z: complex128 = 1.0 + 2.0i;
      let _ = z / 0.0;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn float_and_imaginary_literals_take_a_complex64_annotation() {
    infer(
        r#"
    type Phase = complex64
    fn main() {
      let a: complex64 = 3 + 4i
      let b: complex64 = 1i
      let c: complex64 = 1.5
      let d: complex64 = -1i
      let e: complex64 = (1 + 2i) * 3i - 1.5
      let f: Phase = 1i
      let _ = (a, b, c)
      let _ = (d, e, f)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn float_literal_arithmetic_takes_a_float32_annotation() {
    infer(
        r#"
    fn main() {
      let a: float32 = 1.5 + 2.5
      let b: float32 = (1.5 + 2.5) * 2.0
      let c: float32 = 1 + 2.5
      let _ = (a, b, c)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mixed_literal_arithmetic_without_an_annotation_is_still_rejected() {
    infer(
        r#"
    fn main() {
      let x = 1 + 2.5
      let _ = x
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn complex64_operands_give_complex64() {
    infer(
        r#"
    fn add(a: complex64, b: complex64) -> complex64 { a + b }
    fn mul(a: complex64, b: complex64) -> complex64 { a * b }
    fn main() {
      let c: complex64 = 3 + 4i
      let _ = (add(1, 2), mul(1, 2))
      let _ = (c * 2 == 6 + 8i, 6 + 8i == c, (6 + 8i) * 2 + c - 1i)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn complex_operands_of_different_widths_are_rejected() {
    infer(
        r#"
    fn mix(a: complex64, b: complex128) -> complex128 { a + b }
    fn main() {
      let _ = mix(1, 2)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn float_plus_imaginary_literal_is_rejected() {
    infer(
        r#"
    fn shift(x: float64) -> complex128 { x + 2i }
    fn main() {
      let _ = shift(1.5)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn float32_times_imaginary_literal_gives_complex64() {
    infer(
        r#"
    fn scale(x: float32) -> complex64 { x * 2i }
    fn main() {
      let _ = scale(1.5)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn literal_expression_overflows_float32_as_a_whole() {
    for source in [
        "let x: float32 = 3e38 + 3e38",
        "let x: complex64 = 3e38i + 3e38i",
        "let x: complex64 = (3e38 + 3e38i) * 2",
    ] {
        infer(&format!("fn main() {{\n  {source}\n  let _ = x\n}}\n"))
            .assert_error_count(1)
            .assert_infer_code("float_literal_overflow");
    }
}

#[test]
fn literal_expression_divides_integer_literals_with_truncation() {
    infer(
        r#"
    fn main() {
      let x: float32 = 1 / 2 * 3e38 * 3
      let _ = x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn literal_expression_divides_float_literals_exactly() {
    infer(
        r#"
    fn main() {
      let x: float32 = 1.0 / 2 * 3e38 * 3
      let _ = x
    }
        "#,
    )
    .assert_infer_code("float_literal_overflow");
}

#[test]
fn float32_times_imaginary_literal_checks_the_coefficient() {
    infer(
        r#"
    fn scale(x: float32) -> complex64 { x * 1e40i }
    fn main() {
      let _ = scale(1)
    }
        "#,
    )
    .assert_infer_code("float_literal_overflow");
}

#[test]
fn rune_literal_joins_a_complex_literal() {
    infer(
        r#"
    fn main() {
      let a = 'a' + 1i
      let b: complex64 = 'a' + 1i
      let _ = (a, b)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn named_complex_types_support_arithmetic() {
    infer(
        r#"
    type Phase = complex64
    fn f(a: Phase, b: Phase) -> Phase { a - b * a / b + 1i }
    fn main() {
      let _ = f(1, 2) == f(2, 1)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn named_complex_types_are_not_ordered() {
    infer(
        r#"
    type Phase = complex64
    fn f(a: Phase, b: Phase) -> bool { a < b }
    fn main() {
      let _ = f(1, 2)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn bitwise_operator_on_named_float_is_rejected() {
    infer(
        r#"
    type Hz = float32
    fn f(a: Hz, b: Hz) -> Hz { a & b }
    fn main() {
      let _ = f(1, 2)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn remainder_on_named_float_is_rejected() {
    infer(
        r#"
    type Hz = float32
    fn f(a: Hz, b: Hz) -> Hz { a % b }
    fn main() {
      let _ = f(1, 2)
    }
        "#,
    )
    .assert_infer_code("unsupported_modulo");
}

#[test]
fn remainder_on_complex_is_rejected() {
    infer(
        r#"
    fn f(a: complex64, b: complex64) -> complex64 { a % b }
    fn main() {
      let _ = f(1, 2)
    }
        "#,
    )
    .assert_infer_code("unsupported_modulo");
}

#[test]
fn imaginary_literal_overflows_complex64() {
    infer(
        r#"
    fn main() {
      let c: complex64 = 1e300i
      let _ = c
    }
        "#,
    )
    .assert_infer_code("float_literal_overflow");
}

fn assert_not_sibling_flagged(source: &str) {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", source);
    let result = infer_package("main", fs);
    assert!(
        !has_code(&result.errors, "infer.reference_aliases_sibling"),
        "must not flag reference_aliases_sibling, got:\n{:?}",
        result.errors
    );
}

#[test]
fn sibling_ref_read_before_ampersand_is_ok() {
    assert_not_sibling_flagged(
        r#"
        struct Options { port: string }
        fn configure(o: mut Ref<Options>) -> bool {
          o.port = "8080"
          true
        }
        fn main() {
          let mut options = Options{ port: "" }
          if options.port.is_empty() && !configure(&options) { () }
        }
        "#,
    );
}

#[test]
fn sibling_ref_to_read_only_parameter_is_ok() {
    assert_not_sibling_flagged(
        r#"
        struct Data { n: int }
        fn inspect(value: Ref<Data>) -> int {
          value.n
        }
        fn main() {
          let data = Data{ n: 1 }
          let pair = (inspect(&data), data)
          let _ = pair
        }
        "#,
    );
}

#[test]
fn sibling_ref_bare_ampersand_before_read_is_ok() {
    assert_not_sibling_flagged(
        r#"
        fn g(p: Ref<int>, v: int) -> int { v }
        fn main() {
          let mut a = 1
          let _ = g(&a, a)
        }
        "#,
    );
}

#[test]
fn sibling_ref_read_inside_closure_is_ok() {
    assert_not_sibling_flagged(
        r#"
        fn h(p: Ref<int>, f: fn() -> int) -> int { f() }
        fn main() {
          let mut a = 1
          let _ = h(&a, || a)
        }
        "#,
    );
}

#[test]
fn sibling_ref_to_read_only_alias_callee_is_ok() {
    assert_not_sibling_flagged(
        r#"
        struct Data { n: int }
        type Inspector = fn(Ref<Data>) -> int
        fn inspect(value: Ref<Data>) -> int {
          value.n
        }
        fn main() {
          let f: Inspector = inspect
          let data = Data{ n: 1 }
          let pair = (f(&data), data)
          let _ = pair
        }
        "#,
    );
}

#[test]
fn sibling_ref_to_writable_alias_callee_is_flagged() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
        struct Data { n: int }
        type Bumper = fn(mut Ref<Data>) -> int
        fn bump(value: mut Ref<Data>) -> int {
          value.n = 9
          value.n
        }
        fn main() {
          let f: Bumper = bump
          let mut data = Data{ n: 1 }
          let pair = (f(&data), data)
          let _ = pair
        }
        "#,
    );
    infer_package("main", fs).assert_infer_code("reference_aliases_sibling");
}

#[test]
fn sibling_ref_ampersand_before_read_in_tuple_is_flagged() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
        fn inc(n: mut Ref<int>) -> int {
          n.* = n.* + 1
          n.*
        }
        fn main() {
          let mut n = 1
          let pair = (inc(&n), n)
          let _ = pair
        }
        "#,
    );
    infer_package("main", fs).assert_infer_code("reference_aliases_sibling");
}

#[test]
fn sibling_ref_ampersand_before_read_in_short_circuit_is_flagged() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
        struct Options { port: string }
        fn configure(o: mut Ref<Options>) -> bool {
          o.port = "8080"
          true
        }
        fn main() {
          let mut options = Options{ port: "" }
          if configure(&options) && options.port.is_empty() { () }
        }
        "#,
    );
    infer_package("main", fs).assert_infer_code("reference_aliases_sibling");
}

#[test]
fn sibling_ref_spread_errors_precede_argument_errors() {
    let mut filesystem = MockFileSystem::new();
    filesystem.add_file(
        "main",
        "main.lis",
        r#"
fn increment(value: mut Ref<int>) -> int {
  value.* = value.* + 1
  value.*
}
fn consume(first: (int, int), rest: VarArgs<(int, int)>) {}
fn main() {
  let mut first = 1
  let mut second = 2
  consume((increment(&first), first), [(increment(&second), second)]...)
}
"#,
    );
    let result = infer_package("main", filesystem);
    let offsets: Vec<_> = result
        .errors
        .iter()
        .filter(|error| error.code_str() == Some("infer.reference_aliases_sibling"))
        .map(|error| error.primary_offset())
        .collect();

    assert_eq!(offsets.len(), 2, "{:?}", result.errors);
    assert!(offsets[0] > offsets[1]);
}

#[test]
fn whole_float_constant_cast_to_int_valid() {
    infer(
        r#"
    const F = 2.0;
    fn main() {
      let _ = F as int;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn complex_division_by_imaginary_zero_rejected() {
    infer(
        r#"
    fn main() {
      let _ = (1.0 + 2.0i) / 0i;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn complex_tuple_struct_cast_to_float_rejected() {
    infer(
        r#"
    struct C(complex128)
    fn main() {
      let c = C(1.0 + 2.0i);
      let _ = c as float64;
    }
        "#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn sibling_reference_aliases_include_fields_and_indices() {
    for source in [
        "struct Point { v: int }; fn write(x: mut Ref<int>) -> int { x.* = 3; 0 }; fn two(a: int, b: int) {}; fn main() { let mut p = Point { v: 1 }; two(write(&p.v), p.v) }",
        "fn write(x: mut Ref<int>) -> int { x.* = 3; 0 }; fn two(a: int, b: int) {}; fn main() { let mut xs: mut Slice<int> = [1]; two(write(&xs[0]), xs[0]) }",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(
            has_code(&errors, "infer.reference_aliases_sibling"),
            "{source}\n{errors:?}"
        );
    }
    let errors = checker_errors(
        "fn read(x: Ref<int>) -> int { x.* }; fn write(x: mut Ref<int>) -> int { x.* = 3; 0 }; fn three(a: int, b: int, c: int) {}; fn main() { let mut x = 1; three(read(&x), x, write(&x)) }",
        &[],
    );
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn lambda_parameter_shadow_does_not_alias_writable_sibling() {
    let source = r#"fn write(x: mut Ref<int>) -> int { x.* = 3; 0 }
fn consume(a: int, f: fn(int) -> int) { let _ = f(a) }
fn main() { let mut x = 1; consume(write(&x), |x: int| x) }"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{source}\n{errors:?}");
}

#[test]
fn newtype_constructor_of_constant_is_constant() {
    infer(
        r#"
    struct N(int)
    fn main() {
      let _ = 1 / N(0).0;
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn float_constant_is_exact() {
    infer(
        r#"
    fn main() {
      let _ = 1.0 / (0.1 + 0.2 - 0.3);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn integer_past_128_bits_inside_expression_checked() {
    infer(
        r#"
    fn main() {
      let _ = ((1 << 127) * 1) as int8;
    }
        "#,
    )
    .assert_infer_code("constant_conversion_overflow");
}

#[test]
fn zero_of_int_is_constant() {
    infer(
        r#"
    fn main() {
      let _ = 1 / zero<int>();
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn real_of_constant_is_constant() {
    infer(
        r#"
    fn main() {
      let _ = 1.0 / real(1i);
    }
        "#,
    )
    .assert_infer_code("division_by_zero");
}

#[test]
fn typed_max_keeps_its_type() {
    infer(
        r#"
    fn f() -> uint8 { max<uint8>(255, 1) + 1 - 1 }
    fn main() {
      let _ = f();
    }
        "#,
    )
    .assert_infer_code("constant_overflow");
}

#[test]
fn large_intermediate_within_512_bits_accepted() {
    infer("{ let x: int = (1 << 511) >> 509; x }").assert_no_errors();
}

#[test]
fn float32_constant_just_below_overflow_accepted() {
    infer("{ let x: float32 = 3.4028235677973366e38; x }").assert_no_errors();
    infer("{ let x: float32 = 3.4028235677973367e38; x }")
        .assert_infer_code("float_literal_overflow");
}

#[test]
#[ignore = "scaling benchmark; run alone with --ignored --nocapture"]
fn struct_literal_check_scales_with_field_count() {
    fn measure(count: usize) -> Duration {
        let fields: Vec<String> = (0..count).map(|i| format!("f{i}: int")).collect();
        let values: Vec<String> = (0..count).map(|i| format!("f{i}: {i}")).collect();
        let source = format!(
            "struct Wide {{ {} }}\nfn main() {{\n  let w = Wide {{ {} }}\n  let _ = w\n}}\n",
            fields.join(", "),
            values.join(", "),
        );
        let start = Instant::now();
        let errors = checker_errors(&source, &[]);
        assert!(errors.is_empty(), "{errors:?}");
        start.elapsed()
    }
    let _warmup = measure(100);
    let small = (0..3).map(|_| measure(2000)).min().unwrap();
    let large = (0..3).map(|_| measure(8000)).min().unwrap();
    eprintln!("2000 fields: {small:?}; 8000 fields: {large:?}");
    assert!(
        large < small * 6,
        "struct literal check no longer scales approximately linearly"
    );
}

#[test]
fn literal_at_start_of_operator_chain_adapts_to_named_operand() {
    infer(
        "import \"go:encoding/json\"\n\nfn test(n: json.Number) -> json.Number { \"2\" + n + n }",
    )
    .assert_no_errors();
}

#[test]
fn full_range_is_not_an_expression_and_its_binding_reports_nothing_more() {
    let errors = checker_errors("fn main() {\n  let r = ..\n  let _ = r\n}\n", &[]);
    let codes: Vec<_> = errors
        .iter()
        .filter(|error| error.is_error())
        .filter_map(|error| error.code_str())
        .collect();
    assert_eq!(codes, ["infer.range_full_not_expression"]);
}

#[test]
fn int_divided_by_alias_of_narrower_type_is_rejected() {
    let source = "type Small = int8\n\nfn main() {\n  let n: int = 7\n  let c: Small = 2\n  let _ = n / c\n}\n";
    let errors = checker_errors(source, &[]);
    assert!(has_code(&errors, "infer.type_mismatch"), "{errors:?}");
}
