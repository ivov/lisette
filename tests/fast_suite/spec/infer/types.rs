use crate::_harness::assert_completes_within;
use crate::_harness::infer::checker_errors;
use crate::_harness::infer::has_code;
use crate::spec::infer::*;
use std::time::Duration;

#[test]
fn simple_struct_instantiation() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    Point { x: 1, y: 2 }
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn struct_with_different_field_types() {
    infer(
        r#"{
    struct Person {
      name: string,
      age: int,
      active: bool,
    }
    Person { name: "Alice", age: 30, active: true }
    }"#,
    )
    .assert_type_struct("Person");
}

#[test]
fn struct_with_single_field() {
    infer(
        r#"{
    struct Container {
      value: int,
    }
    Container { value: 42 }
    }"#,
    )
    .assert_type_struct("Container");
}

#[test]
fn struct_field_access() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let p = Point { x: 10, y: 20 };
    p.x
    }"#,
    )
    .assert_type_int();
}

#[test]
fn struct_field_access_different_types() {
    infer(
        r#"{
    struct Person {
      name: string,
      age: int,
    }
    let person = Person { name: "Bob", age: 25 };
    person.name
    }"#,
    )
    .assert_type_string();
}

#[test]
fn struct_in_let_binding() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let p = Point { x: 5, y: 10 };
    p
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn struct_field_in_expression() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let p = Point { x: 5, y: 10 };
    p.x + p.y
    }"#,
    )
    .assert_type_int();
}

#[test]
fn struct_as_function_argument() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let get_x = |p: Point| -> int { p.x };
    get_x(Point { x: 10, y: 20 })
    }"#,
    )
    .assert_type_int();
}

#[test]
fn struct_as_function_return() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let make_point = || -> Point { Point { x: 1, y: 2 } };
    make_point()
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn struct_with_expression_fields() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    Point { x: 1 + 2, y: 3 * 4 }
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn struct_with_variable_fields() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    let a = 10;
    let b = 20;
    Point { x: a, y: b }
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn nested_struct() {
    infer(
        r#"{
    struct Inner {
      value: int,
    }
    struct Outer {
      inner: Inner,
    }
    Outer { inner: Inner { value: 42 } }
    }"#,
    )
    .assert_type_struct("Outer");
}

#[test]
fn nested_struct_field_access() {
    infer(
        r#"{
    struct Inner {
      value: int,
    }
    struct Outer {
      inner: Inner,
    }
    let o = Outer { inner: Inner { value: 42 } };
    o.inner.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn struct_wrong_field_type() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    Point { x: "wrong", y: 2 }
    }"#,
    )
    .assert_type_mismatch();
}

#[test]
fn struct_undefined() {
    infer("UndefinedStruct { x: 1 }").assert_resolve_code("struct_not_found");
}

#[test]
fn struct_undefined_field() {
    infer(
        r#"{
    struct Point {
      x: int,
      y: int,
    }
    Point { x: 1, y: 2, z: 3 }
    }"#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn generic_struct_single_type_param() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    Container { value: 42 }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![int_type()]);
}

#[test]
fn generic_struct_string_param() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    Container { value: "hello" }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![string_type()]);
}

#[test]
fn generic_struct_bool_param() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    Container { value: true }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![bool_type()]);
}

#[test]
fn generic_struct_two_type_params() {
    infer(
        r#"{
    struct Pair<K, V> {
      key: K,
      value: V,
    }
    Pair { key: "name", value: 42 }
    }"#,
    )
    .assert_type_struct_generic("Pair", vec![string_type(), int_type()]);
}

#[test]
fn generic_struct_same_type_params() {
    infer(
        r#"{
    struct Pair<K, V> {
      key: K,
      value: V,
    }
    Pair { key: 1, value: 2 }
    }"#,
    )
    .assert_type_struct_generic("Pair", vec![int_type(), int_type()]);
}

#[test]
fn generic_struct_field_access() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let c = Container { value: 42 };
    c.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_struct_field_access_string() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let c = Container { value: "test" };
    c.value
    }"#,
    )
    .assert_type_string();
}

#[test]
fn generic_struct_multiple_fields_access() {
    infer(
        r#"{
    struct Pair<K, V> {
      key: K,
      value: V,
    }
    let p = Pair { key: "id", value: 123 };
    p.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_struct_in_let_binding() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let c = Container { value: 10 };
    c
    }"#,
    )
    .assert_type_struct_generic("Container", vec![int_type()]);
}

#[test]
fn generic_struct_field_in_expression() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let c = Container { value: 5 };
    c.value + 10
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_struct_as_function_argument() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let get_value = |c: Container<int>| -> int { c.value };
    get_value(Container { value: 42 })
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_struct_as_function_return() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let make_container = || -> Container<int> { Container { value: 42 } };
    make_container()
    }"#,
    )
    .assert_type_struct_generic("Container", vec![int_type()]);
}

#[test]
fn generic_struct_with_expression_field() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    Container { value: 1 + 2 }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![int_type()]);
}

#[test]
fn generic_struct_with_variable_field() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    let x = 10;
    Container { value: x }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![int_type()]);
}

#[test]
fn nested_generic_struct() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    struct Outer<T> {
      inner: Container<T>,
    }
    Outer { inner: Container { value: 42 } }
    }"#,
    )
    .assert_type_struct_generic("Outer", vec![int_type()]);
}

#[test]
fn nested_generic_struct_field_access() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    struct Outer<T> {
      inner: Container<T>,
    }
    let o = Outer { inner: Container { value: 42 } };
    o.inner.value
    }"#,
    )
    .assert_type_int();
}

#[test]
fn generic_struct_wrong_field_type() {
    infer(
        r#"{
    struct Container<T> {
      value: T,
    }
    fn needs_int_container(c: Container<int>) -> int {
      return c.value;
    }
    needs_int_container(Container { value: "wrong" })
    }"#,
    )
    .assert_type_mismatch();
}

#[test]
fn generic_struct_mismatched_type_params() {
    infer(
        r#"{
    struct Pair<K, V> {
      first: K,
      second: K,
    }
    Pair { first: 1, second: "wrong" }
    }"#,
    )
    .assert_type_mismatch();
}

#[test]
fn static_method_declares_without_errors() {
    infer(
        r#"
    struct Counter {
      value: int,
    }

    impl Counter {
      fn static_test() -> int {
        return 42;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn static_method_with_parameters() {
    infer(
        r#"
    struct Math {}

    impl Math {
      fn add(a: int, b: int) -> int {
        return a + b;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn instance_method_explicit_self() {
    infer(
        r#"
    struct Counter {
      value: int,
    }

    impl Counter {
      fn get(self: Counter) -> int {
        return self.value;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn instance_method_field_access() {
    infer(
        r#"
    struct Point {
      x: int,
      y: int,
    }

    impl Point {
      fn get_x(self: Point) -> int {
        return self.x;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn instance_method_multiple_fields() {
    infer(
        r#"
    struct Point {
      x: int,
      y: int,
    }

    impl Point {
      fn sum(self: Point) -> int {
        return self.x + self.y;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn instance_method_with_parameters() {
    infer(
        r#"
    struct Counter {
      value: int,
    }

    impl Counter {
      fn add(self: Counter, amount: int) -> int {
        return self.value + amount;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn multiple_methods_in_impl() {
    infer(
        r#"
    struct Counter {
      value: int,
    }

    impl Counter {
      fn get(self: Counter) -> int {
        return self.value;
      }

      fn double(self: Counter) -> int {
        return self.value + self.value;
      }

      fn static_default() -> int {
        return 0;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_struct_impl() {
    infer(
        r#"
    struct Container<T> {
      value: T,
    }

    impl<T> Container<T> {
      fn get(self: Container<T>) -> T {
        return self.value;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_impl_multiple_methods() {
    infer(
        r#"
    struct Box<T> {
      item: T,
    }

    impl<T> Box<T> {
      fn get(self: Box<T>) -> T {
        return self.item;
      }

      fn set(self: Box<T>, new_item: T) -> Box<T> {
        return Box { item: new_item };
      }

      fn is_empty(self: Box<T>) -> bool {
        return false;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_impl_with_static_constructor() {
    infer(
        r#"
    struct Wrapper<T> {
      value: T,
    }

    impl<T> Wrapper<T> {
      fn new(value: T) -> Wrapper<T> {
        return Wrapper { value: value };
      }

      fn unwrap(self: Wrapper<T>) -> T {
        return self.value;
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_method_call_on_concrete_instance() {
    infer(
        r#"
    struct Box<T> {
      value: T,
    }

    impl<T> Box<T> {
      fn get(self: Box<T>) -> T {
        self.value
      }
    }

    fn main() -> int {
      let b = Box { value: 42 };
      b.get()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_method_call_infers_correct_return_type() {
    infer(
        r#"
    struct Container<T> {
      item: T,
    }

    impl<T> Container<T> {
      fn get(self: Container<T>) -> T {
        self.item
      }
    }

    fn main() -> string {
      let c = Container { item: "hello" };
      c.get()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn static_method_call() {
    infer(
        r#"
    struct Point { x: int, y: int }

    impl Point {
      fn new(x: int, y: int) -> Point {
        Point { x: x, y: y }
      }
    }

    fn main() -> int {
      let p = Point.new(1, 2);
      p.x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn static_method_with_instance_method() {
    infer(
        r#"
    struct Counter { value: int }

    impl Counter {
      fn new(start: int) -> Counter {
        Counter { value: start }
      }

      fn get(self: Counter) -> int {
        self.value
      }
    }

    fn main() -> int {
      let c = Counter.new(10);
      c.get()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn multiple_static_methods() {
    infer(
        r#"
    struct Point { x: int, y: int }

    impl Point {
      fn new(x: int, y: int) -> Point {
        Point { x: x, y: y }
      }

      fn origin() -> Point {
        Point { x: 0, y: 0 }
      }
    }

    fn main() -> int {
      let p1 = Point.new(1, 2);
      let p2 = Point.origin();
      p1.x + p2.x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn static_method_called_on_self_is_error() {
    infer(
        r#"
        struct Foo {}
        impl Foo {
          fn bar() {}
          fn baz(self) {
            self.bar()
          }
        }
        "#,
    )
    .assert_infer_code("static_method_on_instance");
}

#[test]
fn static_method_called_on_instance_binding_is_error() {
    infer(
        r#"
        struct Counter { value: int }
        impl Counter {
          fn new(start: int) -> Counter {
            Counter { value: start }
          }
        }
        fn main() {
          let c = Counter.new(1)
          c.new(2)
        }
        "#,
    )
    .assert_infer_code("static_method_on_instance");
}

#[test]
fn static_method_called_on_type_alias_still_works() {
    infer(
        r#"
        struct Counter { value: int }
        type CounterAlias = Counter
        impl Counter {
          fn new(start: int) -> Counter {
            Counter { value: start }
          }
        }
        fn main() {
          let _ = CounterAlias.new(1)
        }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_option_some() {
    infer(
        r#"{
    Some(42)
    }"#,
    )
    .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn generic_result_with_both_types() {
    infer(
        r#"{
    let test = |success: bool| -> Result<int, string> {
      if success { Ok(42) } else { Err("error") }
    };
    test
    }"#,
    )
    .assert_function_type(
        vec![bool_type()],
        con_type("Result", vec![int_type(), string_type()]),
    );
}

#[test]
fn nested_generic_option_of_result() {
    infer(
        r#"{
    let result: Option<Result<int, string>> = Some(Ok(42));
    result
    }"#,
    )
    .assert_type_struct_generic(
        "Option",
        vec![con_type("Result", vec![int_type(), string_type()])],
    );
}

#[test]
fn nested_generic_result_of_option() {
    infer(
        r#"{
    let result: Result<Option<int>, string> = Ok(Some(42));
    result
    }"#,
    )
    .assert_type_struct_generic(
        "Result",
        vec![con_type("Option", vec![int_type()]), string_type()],
    );
}

#[test]
fn nested_generic_option_of_option() {
    infer(
        r#"{
    Some(Some(42))
    }"#,
    )
    .assert_type_struct_generic("Option", vec![con_type("Option", vec![int_type()])]);
}

#[test]
fn triple_nested_generic() {
    infer(
        r#"{
    Some(Some(Some(42)))
    }"#,
    )
    .assert_type_struct_generic(
        "Option",
        vec![con_type(
            "Option",
            vec![con_type("Option", vec![int_type()])],
        )],
    );
}

#[test]
fn deeply_nested_mixed_generics() {
    infer(
        r#"{
    let nested: Option<Result<Option<int>, string>> = Some(Ok(Some(42)));
    nested
    }"#,
    )
    .assert_type_struct_generic(
        "Option",
        vec![con_type(
            "Result",
            vec![con_type("Option", vec![int_type()]), string_type()],
        )],
    );
}

#[test]
fn generic_struct_containing_generic() {
    infer(
        r#"{
    struct Container<T> { value: T }
    Container { value: Some(42) }
    }"#,
    )
    .assert_type_struct_generic("Container", vec![con_type("Option", vec![int_type()])]);
}

#[test]
fn generic_struct_containing_option_field_access() {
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
fn function_with_generic_param() {
    infer(
        r#"{
    let unwrap = |opt: Option<int>| -> int {
      match opt {
        Some(x) => x,
        None => 0,
      }
    };
    unwrap
    }"#,
    )
    .assert_function_type(vec![con_type("Option", vec![int_type()])], int_type());
}

#[test]
fn function_with_nested_generic_param() {
    infer(
        r#"{
    let process = |opt: Option<Option<int>>| -> int {
      match opt {
        Some(Some(x)) => x,
        Some(None) => 0,
        None => 0,
      }
    };
    process
    }"#,
    )
    .assert_function_type(
        vec![con_type(
            "Option",
            vec![con_type("Option", vec![int_type()])],
        )],
        int_type(),
    );
}

#[test]
fn function_returning_nested_generic() {
    infer(
        r#"{
    let wrap_twice = |x: int| -> Option<Option<int>> { Some(Some(x)) };
    wrap_twice
    }"#,
    )
    .assert_function_type(
        vec![int_type()],
        con_type("Option", vec![con_type("Option", vec![int_type()])]),
    );
}

#[test]
fn generic_inference_through_variable() {
    infer(
        r#"{
    let x = 42;
    Some(x)
    }"#,
    )
    .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn nested_generic_inference_through_variable() {
    infer(
        r#"{
    let inner = Some(42);
    Some(inner)
    }"#,
    )
    .assert_type_struct_generic("Option", vec![con_type("Option", vec![int_type()])]);
}

#[test]
fn two_generic_params_both_inferred() {
    infer(
        r#"{
    struct Pair<K, V> { key: K, value: V }
    Pair { key: "name", value: 42 }
    }"#,
    )
    .assert_type_struct_generic("Pair", vec![string_type(), int_type()]);
}

#[test]
fn two_generic_params_with_nesting() {
    infer(
        r#"{
    struct Pair<K, V> { key: K, value: V }
    Pair { key: Some("name"), value: Some(42) }
    }"#,
    )
    .assert_type_struct_generic(
        "Pair",
        vec![
            con_type("Option", vec![string_type()]),
            con_type("Option", vec![int_type()]),
        ],
    );
}

#[test]
fn generic_function_call() {
    infer(
        r#"{
    let get_some = |x: int| -> Option<int> { Some(x) };
    get_some(42)
    }"#,
    )
    .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn nested_generic_function_call() {
    infer(
        r#"{
    let wrap = |x: int| -> Option<int> { Some(x) };
    let wrap_twice = |x: int| -> Option<Option<int>> { Some(wrap(x)) };
    wrap_twice(42)
    }"#,
    )
    .assert_type_struct_generic("Option", vec![con_type("Option", vec![int_type()])]);
}

#[test]
fn generic_function_with_single_bound_type_error() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn print_value<T: Display>(value: T) -> int {
      return 42;
    }

    fn test() {
      let f: string = print_value;
    }
        "#,
    )
    .assert_type_mismatch();
}

#[test]
fn generic_function_with_multiple_bounds_type_error() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    interface Clone {
      fn clone() -> int;
    }

    fn process<T: Display + Clone>(value: T) -> T {
      return value;
    }

    fn test() {
      let f: int = process;
    }
        "#,
    )
    .assert_type_mismatch();
}

#[test]
fn nested_generic_pattern_match() {
    infer(
        r#"{
    let nested = Some(Some(42));
    match nested {
      Some(Some(x)) => x,
      Some(None) => 0,
      None => 0,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn nested_generic_pattern_match_different_types() {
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
fn immutable_let_assignment_fails() {
    infer(
        r#"{
    let x = 42;
    x = 10;
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn mutable_let_assignment_succeeds() {
    infer(
        r#"{
    let mut x = 42;
    x = 10;
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn mutable_let_multiple_assignments() {
    infer(
        r#"{
    let mut x = 1;
    x = 2;
    x = 3;
    x = 4;
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn match_pattern_binding_immutable() {
    infer(
        r#"{
    match Some(42) {
      Some(x) => { x = 10; },
      None => {}
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn match_multiple_patterns_all_immutable() {
    infer(
        r#"{
    match Some(42) {
      Some(x) => { x = 1; },
      None => {}
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn match_struct_pattern_immutable() {
    infer(
        r#"{
    struct Point { x: int, y: int }
    let p = Point { x: 10, y: 20 };
    match p {
      Point { x, y } => { x = 5; }
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn mutable_in_nested_block() {
    infer(
        r#"{
    let mut x = 42;
    {
      x = 10;
    }
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn immutable_in_nested_block_fails() {
    infer(
        r#"{
    let x = 42;
    {
      x = 10;
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn shadowing_changes_mutability() {
    infer(
        r#"{
    let x = 42;
    let mut x = x + 1;
    x = 10;
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn immutable_shadow_does_not_inherit_outer_mutability() {
    infer(
        r#"{
    let mut x = 42;
    {
      let x = x + 1;
      x = 10;
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn function_parameter_immutable() {
    infer(
        r#"{
    fn foo(x: int) {
      x = 10;
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn struct_field_update_on_immutable_fails() {
    infer(
        r#"{
    struct Point { x: int, y: int }
    let p = Point { x: 10, y: 20 };
    p.x = 5;
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn struct_field_update_on_mutable_succeeds() {
    infer(
        r#"{
    struct Point { x: int, y: int }
    let mut p = Point { x: 10, y: 20 };
    p.x = 5;
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_index_update_on_immutable_fails() {
    infer(
        r#"{
    let xs = [1, 2, 3];
    xs[0] = 10;
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn slice_index_update_on_mutable_succeeds() {
    infer(
        r#"{
    let mut xs = [1, 2, 3];
    xs[0] = 10;
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_exclusive_returns_slice() {
    infer(
        r#"{
    let xs = [1, 2, 3, 4, 5];
    let sub: Slice<int> = xs[1..4];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_inclusive_returns_slice() {
    infer(
        r#"{
    let xs = [1, 2, 3, 4, 5];
    let sub: Slice<int> = xs[1..=4];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_from_returns_slice() {
    infer(
        r#"{
    let xs = [1, 2, 3, 4, 5];
    let tail: Slice<int> = xs[2..];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_to_returns_slice() {
    infer(
        r#"{
    let xs = [1, 2, 3, 4, 5];
    let head: Slice<int> = xs[..3];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_full_returns_slice() {
    infer(
        r#"{
    let xs = [1, 2, 3, 4, 5];
    let copy: Slice<int> = xs[..];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn slice_range_preserves_element_type() {
    infer(
        r#"{
    let xs = ["a", "b", "c"];
    let sub: Slice<string> = xs[0..2];
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn string_substring_returns_string() {
    infer(
        r#"{
    let s = "hello world";
    let sub: string = s.substring(0..5);
  }"#,
    )
    .assert_no_errors();
}

#[test]
fn string_range_slice_rejected() {
    infer(
        r#"{
    let s = "hello world";
    let _ = s[0..5];
  }"#,
    )
    .assert_infer_code("string_not_sliceable");
}

#[test]
fn const_is_immutable() {
    infer(
        r#"
    const X: int = 42

    fn test() {
      X = 10;
    }
    "#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn for_loop_binding_immutable() {
    infer(
        r#"{
    let xs = [1, 2, 3];
    for x in xs {
      x = 10;
    }
  }"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn field_assignment_checks_mutability() {
    infer(
        r#"
    struct Point {
      x: int,
      y: int,
    }

    fn test() {
      let p = Point { x: 1, y: 2 };
      p.x = 5;
    }
        "#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn field_assignment_through_deref_allowed() {
    infer(
        r#"
    struct Point { x: int, y: int }

    fn set_field(p: mut Ref<Point>) {
      p.*.x = p.*.x + 1
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn option_qualified_some() {
    infer("{ Option.Some(42) }").assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn option_qualified_none() {
    infer("{ let x: Option<int> = Option.None; x }")
        .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn result_qualified_ok() {
    infer("{ let x: Result<int, string> = Result.Ok(42); x }")
        .assert_type_struct_generic("Result", vec![int_type(), string_type()]);
}

#[test]
fn result_qualified_err() {
    infer(r#"{ let x: Result<int, string> = Result.Err("oops"); x }"#)
        .assert_type_struct_generic("Result", vec![int_type(), string_type()]);
}

#[test]
fn prelude_prefix_option_annotation() {
    infer("{ let x: prelude.Option<int> = prelude.Some(42); x }")
        .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn prelude_prefix_option_none() {
    infer("{ let x: prelude.Option<int> = prelude.None; x }")
        .assert_type_struct_generic("Option", vec![int_type()]);
}

#[test]
fn generic_bounds_unsatisfied_produces_error() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn print_display<T: Display>(value: T) -> string {
      return value.show();
    }

    fn main() {
      print_display(42);
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn generic_bounds_method_call_on_bounded_generic() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    struct Person {
      name: string,
    }

    impl Person {
      fn show(self: Person) -> string {
        return self.name;
      }
    }

    fn print_value<T: Display>(value: T) -> string {
      return value.show();
    }

    fn main() {
      print_value(Person { name: "Ada" });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_bounds_satisfied_passes() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    struct Person {
      name: string,
    }

    impl Person {
      fn show(self: Person) -> string {
        return self.name;
      }
    }

    fn print_value<T: Display>(value: T) {}

    fn main() {
      print_value(Person { name: "Ada" });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_interface_with_type_parameter_satisfied() {
    infer(
        r#"
    interface Iterable<T> {
      fn next() -> T;
    }

    struct Counter { value: int }

    impl Counter {
      fn next(self: Counter) -> int {
        return self.value + 1;
      }
    }

    fn use_iter<T: Iterable<int>>(v: T) -> int {
      v.next()
    }

    fn main() {
      use_iter(Counter { value: 0 });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_impl_satisfies_interface_for_matching_instantiation() {
    infer(
        r#"
interface IntGetter { fn get() -> int }
struct Box<T> { value: T }
impl<T> Box<T> { fn get(self) -> T { self.value } }
fn want(g: IntGetter) -> int { g.get() }
fn main() {
  let b: Box<int> = Box { value: 1 }
  let _ = want(b)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_impl_mismatched_instantiation_rejected() {
    infer(
        r#"
interface IntGetter { fn get() -> int }
struct Box<T> { value: T }
impl<T> Box<T> { fn get(self) -> T { self.value } }
fn want(g: IntGetter) -> int { g.get() }
fn main() {
  let b: Box<string> = Box { value: "hello" }
  let _ = want(b)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn builtin_type_satisfies_empty_interface() {
    infer(
        r#"
interface Marker {}
fn tag(m: Marker) -> Marker { m }
fn main() {
  let _ = tag([1, 2, 3])
  let _ = [1, 2] as Marker
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_value_narrowed_with_assert_type_satisfies_concrete_positions() {
    infer(
        r#"
struct FooError {}
impl FooError { fn Error(self) -> string { "foo failed" } }
struct Holder { inner: FooError }
fn take(f: FooError) -> string { f.Error() }
fn unwrap(e: error) -> Option<FooError> { assert_type<FooError>(e) }
fn main() {
  let e: error = FooError {}
  let concrete = assert_type<FooError>(e).unwrap_or(FooError {})
  let held = Holder { inner: concrete }
  let _ = take(held.inner)
  let _ = unwrap(e)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn failed_cast_to_interface_reports_single_error() {
    infer(
        r#"
interface Sized { fn length() -> int }
fn main() {
  let _ = [1, 2, 3] as Sized
}
"#,
    )
    .assert_infer_code_once("interface_not_implemented")
    .assert_infer_code_count("invalid_conversion", 0);
}

#[test]
fn cast_of_read_only_ref_to_interface_needs_writable() {
    infer(
        r#"
interface Writer { fn write(s: string) }
struct Buf { text: string }
impl Buf {
  fn write(self: mut Ref<Buf>, s: string) { self.text = self.text + s }
}
fn sneak(b: Ref<Buf>) {
  let _ = b as Writer
}
"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn cast_of_value_to_interface_with_ref_receiver_rejected() {
    infer(
        r#"
interface Writer { fn write(s: string) }
struct Buf { text: string }
impl Buf {
  fn write(self: mut Ref<Buf>, s: string) { self.text = self.text + s }
}
fn main() {
  let b = Buf { text: "" }
  let _ = b as Writer
}
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn cast_of_writable_ref_to_interface_accepted() {
    infer(
        r#"
interface Writer { fn write(s: string) }
struct Buf { text: string }
impl Buf {
  fn write(self: mut Ref<Buf>, s: string) { self.text = self.text + s }
}
fn main() {
  let mut b = Buf { text: "" }
  let w = &b as Writer
  w.write("x")
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_value_assigns_to_alias_of_unknown() {
    infer(
        r#"
type Value = Unknown
interface Named { fn name() -> string }
fn store(n: Named) -> Value {
  let v: Value = n
  v
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn alias_of_mut_unknown_rejects_read_only_value() {
    infer(
        r#"
type W = mut Unknown
fn sink(x: W) {
  let _ = x
}
fn main() {
  let s = [1, 2]
  sink(s)
}
"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn generic_impl_mismatched_param_position_rejected() {
    infer(
        r#"
interface IntSetter { fn set(v: int) }
struct Box<T> { value: T }
impl<T> Box<T> { fn set(self, v: T) {} }
fn want(s: IntSetter) { s.set(1) }
fn main() {
  let b: Box<string> = Box { value: "hi" }
  want(b)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn constrained_generic_impl_receiver_mismatch_rejected() {
    infer(
        r#"
interface Same { fn same() -> int }
struct Pair<A, B> { a: A, b: B }
impl<A> Pair<A, A> { fn same(self) -> int { 1 } }
fn want(s: Same) -> int { s.same() }
fn main() {
  let p: Pair<int, string> = Pair { a: 1, b: "x" }
  let _ = want(p)
}
"#,
    )
    .assert_infer_code("specialized_impl_cannot_satisfy_interface");
}

#[test]
fn partial_impl_receiver_cannot_satisfy_interface() {
    infer(
        r#"
interface Same { fn same() -> int }
struct Pair<A, B> { a: A, b: B }
impl<A> Pair<A, A> { fn same(self) -> int { 1 } }
fn want(s: Same) -> int { s.same() }
fn main() {
  let p: Pair<int, int> = Pair { a: 1, b: 2 }
  let _ = want(p)
}
"#,
    )
    .assert_infer_code("specialized_impl_cannot_satisfy_interface");
}

#[test]
fn partial_impl_on_enum_cannot_satisfy_interface() {
    infer(
        r#"
interface Same { fn same() -> int }
enum Pair<A, B> { Both(A, B) }
impl<T> Pair<T, T> { fn same(self) -> int { 1 } }
fn want(s: Same) -> int { s.same() }
fn main() {
  let p: Pair<int, int> = Pair.Both(1, 2)
  let _ = want(p)
}
"#,
    )
    .assert_infer_code("specialized_impl_cannot_satisfy_interface");
}

#[test]
fn generic_method_on_nongeneric_receiver_cannot_satisfy_interface() {
    infer(
        r#"
interface IntId { fn id(x: int) -> int }
struct S {}
impl S { fn id<T>(self, x: T) -> T { x } }
fn want(i: IntId) -> int { i.id(1) }
fn main() {
  let _ = want(S {})
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn alias_partial_impl_method_value_rejected() {
    infer(
        r#"
struct Pair<A, B> { a: A, b: B }
impl<T> Pair<T, T> { fn first(self) -> T { self.a } }
type IntPair = Pair<int, int>
fn main() {
  let p: IntPair = Pair { a: 1, b: 2 }
  let f = p.first
  let _ = f()
}
"#,
    )
    .assert_infer_code("taking_value_of_ufcs_method");
}

#[test]
fn alias_specialized_impl_method_value_rejected() {
    infer(
        r#"
struct Box<T> { value: T }
impl Box<int> { fn only_int(self) -> int { self.value } }
type IntBox = Box<int>
fn main() {
  let b: IntBox = Box { value: 1 }
  let f = b.only_int
  let _ = f()
}
"#,
    )
    .assert_infer_code("taking_value_of_ufcs_method");
}

#[test]
fn alias_partial_impl_cannot_satisfy_interface() {
    infer(
        r#"
interface Same { fn same() -> int }
struct Pair<A, B> { a: A, b: B }
impl<T> Pair<T, T> { fn same(self) -> int { 1 } }
type IntPair = Pair<int, int>
fn want(s: Same) -> int { s.same() }
fn main() {
  let p: IntPair = Pair { a: 1, b: 2 }
  let _ = want(p)
}
"#,
    )
    .assert_infer_code("specialized_impl_cannot_satisfy_interface");
}

#[test]
fn alias_specialized_impl_cannot_satisfy_interface() {
    infer(
        r#"
interface OnlyInt { fn only_int() -> int }
struct Box<T> { value: T }
impl Box<int> { fn only_int(self) -> int { self.value } }
type IntBox = Box<int>
fn want(x: OnlyInt) -> int { x.only_int() }
fn main() {
  let b: IntBox = Box { value: 1 }
  let _ = want(b)
}
"#,
    )
    .assert_infer_code("specialized_impl_cannot_satisfy_interface");
}

#[test]
fn one_letter_type_in_impl_target_resolves_to_declared_type() {
    infer(
        r#"
struct P { x: int }
struct Box<T> { x: T }
impl Box<P> {
  fn get(self) -> P { self.x }
}
fn main() {
  let b = Box { x: P { x: 1 } }
  let _ = b.get().x
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_impl_satisfies_generic_interface_for_matching_instantiation() {
    infer(
        r#"
interface Getter<U> { fn get() -> U }
struct Box<T> { value: T }
impl<T> Box<T> { fn get(self) -> T { self.value } }
fn want(g: Getter<string>) -> string { g.get() }
fn main() {
  let b: Box<string> = Box { value: "hi" }
  let _ = want(b)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn unconstrained_bounded_type_param_produces_error() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn require_display<T: Display>() {}

    fn main() {
      require_display();
    }
        "#,
    )
    .assert_infer_code("unconstrained_type_param");
}

#[test]
fn interface_cycles_normalize_identity_and_erasing_aliases() {
    for source in [
        "type Id<T> = T; interface Stream<T> { fn rest() -> Stream<Id<T>> }; fn main() {}",
        "type Id<T> = T; interface Stream<T> { fn rest() -> Stream<Id<Id<T>>> }; fn main() {}",
        "type Id<T> = T; type Again<T> = Id<T>; interface Stream<T> { fn rest() -> Stream<Again<T>> }; fn main() {}",
        "type Ignore<T> = int; interface Stream<T> { fn rest() -> Stream<Ignore<Slice<T>>> }; fn main() {}",
        "interface Stream<T> { fn boxed() -> Holder<T> }; struct Holder<T> { inner: Option<Stream<T>> }; fn main() {}",
        "interface Stream<T> { fn boxed() -> Holder<T> }; enum Holder<T> { Empty, Next(Stream<T>) }; fn main() {}",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(errors.is_empty(), "{source}\n{errors:?}");
    }
}

#[test]
fn interface_cycles_include_alias_struct_and_enum_paths() {
    for source in [
        "type Wrap<T> = Stream<Slice<T>>; interface Stream<T> { fn rest() -> Wrap<T> }; fn main() {}",
        "interface Stream<T> { fn boxed() -> Holder<T> }; struct Holder<T> { inner: Option<Stream<Slice<T>>> }; fn main() {}",
        "interface Stream<T> { fn boxed() -> Holder<T> }; enum Holder<T> { Empty, Next(Stream<Slice<T>>) }; fn main() {}",
        "type Id<T> = T; interface Stream<T> { fn rest() -> Stream<Ref<Id<T>>> }; fn main() {}",
        "type Wrap<T> = Holder<T>; interface Stream<T> { fn boxed() -> Wrap<T> }; struct Holder<T> { inner: Option<Stream<Slice<T>>> }; fn main() {}",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(
            has_code(&errors, "infer.instantiation_cycle"),
            "{source}\n{errors:?}"
        );
    }
}

#[test]
fn growing_interface_instantiations_are_rejected_before_go() {
    for source in [
        "interface Chain<T> { fn link() -> Chain<Ref<T>> }; fn main() {}",
        "interface A<T> { fn next() -> B<Ref<T>> }; interface B<T> { fn next() -> A<T> }; fn main() {}",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(
            has_code(&errors, "infer.instantiation_cycle"),
            "{source}\n{errors:?}"
        );
    }
    let errors = checker_errors(
        "interface Chain<T> { fn link() -> Chain<T> }; fn main() {}",
        &[],
    );
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn polymorphic_recursion_growing_slice_produces_error() {
    infer(
        r#"
    fn depth<T>(x: T, n: int) -> int {
      if n > 0 { depth([x], n - 1) } else { 0 }
    }

    fn main() {
      let _ = depth(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn polymorphic_recursion_growing_option_produces_error() {
    infer(
        r#"
    fn nest<T>(x: T, n: int) -> int {
      if n > 0 { nest(Some(x), n - 1) } else { 0 }
    }

    fn main() {
      let _ = nest(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn polymorphic_recursion_explicit_type_args_produces_error() {
    infer(
        r#"
    fn explicit<T>(x: T, n: int) -> int {
      if n > 0 { explicit<Slice<T>>([x], n - 1) } else { 0 }
    }

    fn main() {
      let _ = explicit(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn polymorphic_recursion_through_reference_produces_error() {
    infer(
        r#"
    fn indirect<T>(x: T, n: int) -> int {
      if n > 0 {
        let recurse: fn(Slice<T>, int) -> int = indirect
        recurse([x], n - 1)
      } else {
        0
      }
    }

    fn main() {
      let _ = indirect(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn mutual_polymorphic_recursion_produces_error() {
    infer(
        r#"
    fn ping<T>(x: T, n: int) -> int {
      if n > 0 { pong([x], n - 1) } else { 0 }
    }

    fn pong<U>(x: U, n: int) -> int {
      ping(x, n)
    }

    fn main() {
      let _ = ping(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn polymorphic_recursion_growing_swap_produces_error() {
    infer(
        r#"
    fn grow<A, B>(a: A, b: B, n: int) -> int {
      if n > 0 { grow(b, [a], n - 1) } else { 0 }
    }

    fn main() {
      let _ = grow(1, "x", 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_recursion_with_fixed_type_args_is_valid() {
    infer(
        r#"
    fn countdown<T>(x: T, n: int) -> int {
      if n > 0 { countdown(x, n - 1) } else { 0 }
    }

    fn main() {
      let _ = countdown("a", 3)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_recursion_with_swapped_type_args_is_valid() {
    infer(
        r#"
    fn swap_rec<A, B>(a: A, b: B, n: int) -> int {
      if n > 0 { swap_rec(b, a, n - 1) } else { 0 }
    }

    fn main() {
      let _ = swap_rec(1, "x", 3)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn one_way_growing_generic_call_is_valid() {
    infer(
        r#"
    fn wrap_once<T>(x: T, n: int) -> int {
      measure([x], n)
    }

    fn measure<U>(x: U, n: int) -> int {
      if n > 0 { measure(x, n - 1) } else { 0 }
    }

    fn main() {
      let _ = wrap_once(1, 3)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_method_polymorphic_recursion_produces_error() {
    infer(
        r#"
    struct Counter {}

    impl Counter {
      fn depth<T>(self, x: T, n: int) -> int {
        if n > 0 { self.depth([x], n - 1) } else { 0 }
      }
    }

    fn main() {
      let c = Counter {}
      let _ = c.depth(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn static_method_polymorphic_recursion_produces_error() {
    infer(
        r#"
    struct Tool {}

    impl Tool {
      fn measure<T>(x: T, n: int) -> int {
        if n > 0 { Tool.measure([x], n - 1) } else { 0 }
      }
    }

    fn main() {
      let _ = Tool.measure(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn impl_receiver_growth_recursion_produces_error() {
    infer(
        r#"
    struct Box<U> { value: U }

    impl<U> Box<U> {
      fn deep(self, n: int) -> int {
        if n > 0 {
          let bigger = Box { value: self }
          bigger.deep(n - 1)
        } else {
          0
        }
      }
    }

    fn main() {
      let b = Box { value: 1 }
      let _ = b.deep(3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_method_recursion_with_fixed_receiver_is_valid() {
    infer(
        r#"
    struct Box<U> { value: U }

    impl<U> Box<U> {
      fn count(self, n: int) -> int {
        if n > 0 { self.count(n - 1) } else { 0 }
      }
    }

    fn main() {
      let b = Box { value: 1 }
      let _ = b.count(3)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn nested_function_shadowed_generic_produces_no_cycle_error() {
    infer(
        r#"
    fn outer<T>(x: T, n: int) -> int {
      fn helper<T>(y: T) -> int {
        outer([y], 1)
      }
      n
    }

    fn main() {
      let _ = outer(1, 3)
    }
        "#,
    )
    .assert_infer_code("nested_function")
    .assert_infer_code_count("instantiation_cycle", 0);
}

#[test]
fn static_method_recursion_through_alias_produces_error() {
    infer(
        r#"
    struct Tool {}

    type Gadget = Tool

    impl Tool {
      fn measure<T>(x: T, n: int) -> int {
        if n > 0 { Gadget.measure([x], n - 1) } else { 0 }
      }
    }

    fn main() {
      let _ = Tool.measure(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn imported_package_polymorphic_recursion_produces_error() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "helpers",
        "lib.lis",
        r#"
pub fn tally<T>(x: T, n: int) -> int {
  if n > 0 { tally([x], n - 1) } else { 0 }
}
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "helpers"

fn main() {
  let _ = helpers.tally(1, 3)
}
"#,
    );

    infer_package("main", fs).assert_infer_code_once("instantiation_cycle");
}

#[test]
fn function_method_polymorphic_recursion_cycle_produces_error() {
    infer(
        r#"
    struct Helper {}

    impl Helper {
      fn bounce<T>(self, x: T, n: int) -> int {
        trampoline(x, n)
      }
    }

    fn trampoline<T>(x: T, n: int) -> int {
      if n > 0 { Helper {}.bounce([x], n - 1) } else { 0 }
    }

    fn main() {
      let _ = trampoline(1, 3)
    }
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn constrained_bounded_type_param_is_valid() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    struct Person { name: string }

    impl Person {
      fn show(self: Person) -> string {
        return self.name;
      }
    }

    fn require_display<T: Display>(value: T) {}

    fn main() {
      require_display(Person { name: "Ada" });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn impl_bound_is_enforced_on_method_call() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    struct Box<T: Display> { value: T }

    impl<T: Display> Box<T> {
      fn describe(self: Box<T>) -> string {
        return "desc";
      }
    }

    fn main() {
      let b: Box<int> = Box { value: 1 };
      let s = b.describe();
    }
        "#,
    )
    .assert_infer_code_count("interface_not_implemented", 2);
}

#[test]
fn impl_bound_is_satisfied_when_type_implements_interface() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    struct Box<T: Display> { value: T }

    impl<T: Display> Box<T> {
      fn describe(self: Box<T>) -> string {
        return "desc";
      }
    }

    struct Person { name: string }

    impl Person {
      fn show(self: Person) -> string {
        return self.name;
      }
    }

    fn main() {
      let b: Box<Person> = Box { value: Person { name: "Ada" } };
      let s = b.describe();
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn impl_bound_propagated_to_method_return_type() {
    infer(
        r#"
    interface Printable {
      fn to_str() -> string
    }

    struct Box<T: Printable> { value: T }

    impl<T: Printable> Box<T> {
      fn clone_box(self) -> Box<T> {
        Box { value: self.value }
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_bounds_tuple_cannot_satisfy_interface() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn print_value<T: Display>(value: T) -> string {
      return value.show();
    }

    fn main() {
      let tuple = (1, 2);
      print_value(tuple);
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn generic_bounds_function_type_cannot_satisfy_interface() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn print_value<T: Display>(value: T) -> string {
      return value.show();
    }

    fn some_func(x: int) -> int {
      return x;
    }

    fn main() {
      print_value(some_func);
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn type_parameter_does_not_get_methods_from_same_name_interface() {
    infer(
        r#"
    interface T {
      fn foo() -> int;
    }

    fn call_foo<T>(x: T) -> int {
      x.foo()
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn never_as_bottom_type_coerces_to_any() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test() -> int {
      diverges()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn never_as_expected_rejects_inhabited_type() {
    infer(
        r#"
    fn returns_int_as_never() -> Never {
      1
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn never_in_let_rejects_inhabited_type() {
    infer(
        r#"
    fn main() {
      let x: Never = 1;
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn never_in_generic_expected_position_rejects_inhabited() {
    infer(
        r#"
    enum MyResult<T, E> {
      MyOk(T),
      MyErr(E),
    }

    fn main() {
      let x: MyResult<Never, int> = MyResult.MyOk(1);
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn never_call_as_generic_argument_rejected() {
    infer(
        r#"
    enum MyResult<T, E> {
      MyOk(T),
      MyErr(E),
    }

    fn diverges() -> Never {
      return diverges();
    }

    fn test() -> MyResult<int, int> {
      MyResult.MyOk(diverges())
    }
        "#,
    )
    .assert_infer_code("never_call_in_expression");
}

#[test]
fn never_first_in_match_does_not_poison_result_type() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test(x: bool) -> int {
      match x {
        true => diverges(),
        false => 42,
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn never_in_if_then_branch_does_not_poison_result_type() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test(x: bool) -> int {
      if x {
        diverges()
      } else {
        42
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn never_in_if_let_success_branch_does_not_poison_result_type() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test(opt: Option<int>) -> int {
      if let Some(_) = opt {
        diverges()
      } else {
        42
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn multiple_never_arms_before_concrete_does_not_poison_result_type() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test(x: int) -> int {
      match x {
        1 => diverges(),
        2 => diverges(),
        _ => 42,
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn never_last_in_match_still_works() {
    infer(
        r#"
    fn diverges() -> Never {
      return diverges();
    }

    fn test(x: bool) -> int {
      match x {
        true => 42,
        false => diverges(),
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_struct_zero_field() {
    infer(
        r#"{
    struct Marker()
    Marker()
    }"#,
    )
    .assert_type_struct("Marker");
}

#[test]
fn tuple_struct_single_field() {
    infer(
        r#"{
    struct UserId(int)
    UserId(42)
    }"#,
    )
    .assert_type_struct("UserId");
}

#[test]
fn tuple_struct_multi_field() {
    infer(
        r#"{
    struct Point(int, int)
    Point(10, 20)
    }"#,
    )
    .assert_type_struct("Point");
}

#[test]
fn tuple_struct_field_access_single() {
    infer(
        r#"{
    struct UserId(int)
    let id = UserId(42);
    id.0
    }"#,
    )
    .assert_type_int();
}

#[test]
fn tuple_struct_field_access_multi() {
    infer(
        r#"{
    struct Point(int, int)
    let p = Point(10, 20);
    p.0 + p.1
    }"#,
    )
    .assert_type_int();
}

#[test]
fn tuple_struct_generic() {
    infer(
        r#"{
    struct Wrapper<T>(T)
    Wrapper(42)
    }"#,
    )
    .assert_type_struct_generic("Wrapper", vec![int_type()]);
}

#[test]
fn tuple_struct_generic_field_access() {
    infer(
        r#"{
    struct Wrapper<T>(T)
    let w: Wrapper<string> = Wrapper("hello");
    w.0
    }"#,
    )
    .assert_type_string();
}

#[test]
fn tuple_struct_pattern_match() {
    infer(
        r#"{
    struct Point(int, int)
    let p = Point(10, 20);
    match p {
      Point(x, y) => x + y,
    }
    }"#,
    )
    .assert_type_int();
}

#[test]
fn tuple_struct_in_function_param() {
    infer(
        r#"
    struct UserId(int)

    fn get_raw(id: UserId) -> int {
      id.0
    }

    fn test() -> int {
      get_raw(UserId(42))
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_struct_in_function_return() {
    infer(
        r#"
    struct Point(int, int)

    fn make_point(x: int, y: int) -> Point {
      Point(x, y)
    }

    fn test() -> int {
      let p = make_point(10, 20);
      p.0 + p.1
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn const_pattern_or_pattern_succeeds() {
    let source = r#"
import "go:example.com/weekday"

fn is_weekend(day: weekday.Weekday) -> bool {
  match day {
    weekday.Sunday | weekday.Saturday => true,
    _ => false,
  }
}
"#;

    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/weekday",
            r#"
pub struct Weekday(int)
pub const Sunday: Weekday = 0
pub const Monday: Weekday = 1
pub const Tuesday: Weekday = 2
pub const Wednesday: Weekday = 3
pub const Thursday: Weekday = 4
pub const Friday: Weekday = 5
pub const Saturday: Weekday = 6
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn const_pattern_requires_catch_all() {
    let source = r#"
import "go:example.com/weekday"

fn get_name(day: weekday.Weekday) -> string {
  match day {
    weekday.Sunday => "Sunday",
    weekday.Monday => "Monday",
  }
}
"#;

    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/weekday",
            r#"
pub struct Weekday(int)
pub const Sunday: Weekday = 0
pub const Monday: Weekday = 1
"#,
        )],
    )
    .assert_exhaustiveness_error();
}

#[test]
fn const_pattern_with_catch_all_succeeds() {
    let source = r#"
import "go:example.com/weekday"

fn get_name(day: weekday.Weekday) -> string {
  match day {
    weekday.Sunday => "Sunday",
    weekday.Monday => "Monday",
    _ => "Unknown",
  }
}
"#;

    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/weekday",
            r#"
pub struct Weekday(int)
pub const Sunday: Weekday = 0
pub const Monday: Weekday = 1
"#,
        )],
    )
    .assert_no_errors();
}

fn weekday_typedef() -> &'static str {
    r#"
pub struct Weekday(int)
pub const Sunday: Weekday = 0
pub const Monday: Weekday = 1
pub const Friday: Weekday = 5
"#
}

#[test]
fn const_pattern_type_mismatch() {
    let source = r#"
import "go:example.com/weekday"
import "go:example.com/time"

fn get_name(day: weekday.Weekday) -> string {
  match day {
    time.Second => "second",
    _ => "other",
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[
            ("go:example.com/weekday", weekday_typedef()),
            (
                "go:example.com/time",
                "pub struct Duration(int64)\npub const Second: Duration = 1000000000\n",
            ),
        ],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn const_pattern_duplicate_arm_redundant() {
    let source = r#"
import "go:example.com/weekday"

fn get_name(day: weekday.Weekday) -> string {
  match day {
    weekday.Friday => "fri",
    weekday.Friday => "again",
    _ => "other",
  }
}
"#;
    infer_with_go_typedefs(source, &[("go:example.com/weekday", weekday_typedef())])
        .assert_infer_code("redundant_arm");
}

#[test]
fn const_pattern_alias_same_value_redundant() {
    let source = r#"
import "go:example.com/codes"

fn name(c: codes.Code) -> string {
  match c {
    codes.A => "a",
    codes.B => "b",
    _ => "other",
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/codes",
            r#"
pub struct Code(int)
pub const A: Code = 1
pub const B: Code = 1
"#,
        )],
    )
    .assert_infer_code("redundant_arm");
}

#[test]
fn const_pattern_unknown_value_no_string_collision() {
    let source = r#"
import "go:example.com/codes"

fn name(c: codes.Code) -> int {
  match c {
    codes.UNKNOWN => 1,
    "__const__codes.UNKNOWN" => 2,
    _ => 0,
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/codes",
            r#"
pub struct Code(string)
pub const UNKNOWN: Code
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn const_pattern_unknown_value_same_symbol_redundant() {
    let source = r#"
import "go:example.com/codes"

fn name(c: codes.Code) -> int {
  match c {
    codes.UNKNOWN => 1,
    codes.UNKNOWN => 2,
    _ => 0,
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/codes",
            r#"
pub struct Code(string)
pub const UNKNOWN: Code
"#,
        )],
    )
    .assert_infer_code("redundant_arm");
}

#[test]
fn const_pattern_in_let_rejected() {
    let source = r#"
import "go:example.com/weekday"

fn test() {
  let weekday.Friday = weekday.Monday
}
"#;
    infer_with_go_typedefs(source, &[("go:example.com/weekday", weekday_typedef())])
        .assert_infer_code("const_pattern_outside_match_arm");
}

#[test]
fn const_pattern_non_const_target_rejected() {
    let source = r#"
import "go:example.com/lib"

fn name(day: lib.Weekday) -> string {
  match day {
    lib.Today => "today",
    _ => "other",
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/lib",
            "pub struct Weekday(int)\npub fn Today() -> Weekday\n",
        )],
    )
    .assert_infer_code("const_pattern_not_eligible");
}

#[test]
fn const_pattern_sentinel_var_ok() {
    let source = r#"
import "go:example.com/io"

fn handle() -> int {
  match io.read() {
    Ok(n) => n,
    Err(io.EOF) => 0,
    Err(_) => -1,
  }
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/io",
            "pub var EOF: error\npub fn read() -> Result<int, error>\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn bare_const_pattern_succeeds() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify(n: int) -> string {
  match n {
    MAX_SIZE => "max",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_const_pattern_from_sibling_file_succeeds() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "limits.lis", "const MAX_SIZE = 1024\n");
    let source = r#"
fn classify(n: int) -> string {
  match n {
    MAX_SIZE => "max",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_const_pattern_with_constexpr_initializer_succeeds() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const BASE = 512
const DOUBLED = BASE * 2

fn classify(n: int) -> string {
  match n {
    DOUBLED => "doubled",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_const_pattern_requires_catch_all() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify(n: int) -> string {
  match n {
    MAX_SIZE => "max",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_exhaustiveness_error();
}

#[test]
fn bare_const_pattern_before_its_literal_is_redundant() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify(n: int) -> string {
  match n {
    MAX_SIZE => "max",
    1024 => "also max",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_redundancy_error();
}

#[test]
fn bare_const_pattern_type_mismatch() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify(s: string) -> string {
  match s {
    MAX_SIZE => "max",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_type_mismatch();
}

#[test]
fn bare_const_pattern_in_if_let_rejected() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify(n: int) -> string {
  if let MAX_SIZE = n {
    "max"
  } else {
    "other"
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_infer_code("const_pattern_outside_match_arm");
}

#[test]
fn match_arm_binding_with_block_constant_name_rejected() {
    let mut fs = MockFileSystem::new();
    let source = r#"
fn choose(x: int) -> int {
  const _TEXT = 1
  match x {
    _TEXT if x > 0 => 10,
    _ => 20,
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_infer_code_once("pattern_binding_hides_constant");
}

#[test]
fn while_let_binding_with_constant_name_rejected() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const _TEXT = 1

fn drain(values: Slice<int>) {
  let mut index = 0
  while let Some(_TEXT) = values.get(index) {
    index += 1
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_infer_code_once("pattern_binding_hides_constant");
}

#[test]
fn match_arm_binding_hides_local_that_hides_constant() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const _TEXT = 1

fn choose(x: int) -> int {
  let _TEXT = 5
  match x {
    _TEXT if x > _TEXT => 10,
    _ => 20,
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn let_and_parameter_with_constant_name_accepted() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const _TEXT = 1

fn helper(_TEXT: int) -> int {
  _TEXT
}

fn main() {
  let _TEXT = helper(2)
  let _ = _TEXT
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_const_name_in_let_still_reports_uppercase_binding() {
    let mut fs = MockFileSystem::new();
    let source = r#"
const MAX_SIZE = 1024

fn classify() -> int {
  let MAX_SIZE = 5
  MAX_SIZE
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_infer_code("uppercase_binding");
}

#[test]
fn bare_prelude_variant_outranks_const_pattern() {
    let mut fs = MockFileSystem::new();
    let source = r#"
fn unwrap_or_zero(o: Option<int>) -> int {
  match o {
    Some(n) => n,
    None => 0,
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_enum_variant_outranks_same_named_const() {
    let mut fs = MockFileSystem::new();
    let source = r#"
enum Color {
  RED,
  GREEN,
}

const RED = 1

fn shade(c: Color) -> string {
  match c {
    RED => "red",
    _ => "other",
  }
}

fn size() -> int {
  RED
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn bare_function_name_pattern_reports_variant_not_found() {
    let mut fs = MockFileSystem::new();
    let source = r#"
fn Today() -> int {
  1
}

fn name(n: int) -> string {
  match n {
    Today => "today",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_resolve_code("variant_not_found");
}

#[test]
fn const_holding_a_variant_is_rejected() {
    let mut fs = MockFileSystem::new();
    let source = r#"
interface Shape {}

enum Color {
  RED,
  GREEN,
}

const RED: Color = Color.RED

fn describe(s: Shape) -> int {
  match s {
    RED => 0,
    _ => 1,
  }
}

fn shade(c: Color) -> int {
  match c {
    RED => 0,
    _ => 1,
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs).assert_infer_code("const_requires_simple_expression");
}

#[test]
fn bare_function_name_in_if_let_is_not_called_a_constant() {
    let mut fs = MockFileSystem::new();
    let source = r#"
fn Today() -> int {
  1
}

fn name(n: int) -> string {
  if let Today = n {
    "today"
  } else {
    "other"
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs)
        .assert_resolve_code("variant_not_found")
        .assert_infer_code_count("const_pattern_outside_match_arm", 0);
}

#[test]
fn bare_tuple_struct_pattern_without_payload_still_rejected() {
    let mut fs = MockFileSystem::new();
    let source = r#"
struct UserId(int)

fn name(n: int) -> string {
  match n {
    UserId => "user",
    _ => "other",
  }
}
"#;
    fs.add_file("main", "main.lis", source);
    infer_package("main", fs)
        .assert_infer_code("arg_count_mismatch")
        .assert_infer_code("type_mismatch");
}

#[test]
fn named_primitive_method_preserved() {
    let source = r#"
import "go:example.com/time"

fn describe(d: time.Duration) -> string {
  let _ = d.Seconds()
  d.String()
}
"#;
    infer_with_go_typedefs(
        source,
        &[(
            "go:example.com/time",
            r#"
pub struct Duration(int64)
pub const Second: Duration = 1000000000
impl Duration {
  pub fn Seconds(self: Duration) -> float64
  pub fn String(self: Duration) -> string
}
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn pointer_to_struct_satisfies_interface() {
    infer(
        r#"
    import "go:fmt"

    interface Describer {
      fn describe() -> string
    }

    struct Cat {
      name: string,
    }

    impl Cat {
      fn describe(self: Cat) -> string {
        self.name
      }
    }

    fn show(d: Describer) {
      let desc = d.describe();
      fmt.Print(f"{desc}\n");
    }

    fn main() {
      let cat = Cat { name: "Whiskers" };
      show(&cat);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn native_ref_keeps_its_structural_identity_during_interface_conformance() {
    infer(
        r#"
interface Reader {
  fn read() -> int
}

struct Buffer { value: int }

impl Buffer {
  fn read(self: Ref<Buffer>) -> int { self.value }
}

fn consume(reader: Reader) -> int { reader.read() }

fn run(buffer: Ref<Buffer>) -> int { consume(buffer) }
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_satisfied_by_receiver_method() {
    infer(
        r#"
    interface Greetable {
      fn greet() -> string
    }

    struct Person { name: string }

    impl Person {
      fn greet(self) -> string { self.name }
    }

    fn print_greeting(g: Greetable) -> string {
      g.greet()
    }

    fn main() {
      let p = Person { name: "Alice" };
      print_greeting(p);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_satisfied_when_method_names_a_later_struct() {
    infer(
        r#"
    interface Handler {
      fn serve(r: mut Ref<Request>)
    }

    struct Request { pub tags: mut Slice<string> }

    struct Mux {}

    impl Mux {
      fn serve(self: Ref<Mux>, r: mut Ref<Request>) {
        r.tags = Slice.make<string>(0)
      }
    }

    fn take(h: Handler) -> Handler { h }

    fn main() {
      let mux = Mux {}
      let _ = take(&mux)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn mut_without_effect_demotes_a_later_struct_the_same_way() {
    infer(
        r#"
    struct C0 {}

    impl C0 {
      fn m0(self: Ref<C0>, r: mut Ref<mut S0>) {}
    }

    interface I0 {
      fn m0(r: mut Ref<mut S0>)
    }

    struct S0 {
      pub f0: Slice<string>,
    }

    fn take0(h: I0) -> I0 { h }

    fn use0() {
      let c = C0 {}
      let _ = take0(&c)
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_count("mut_without_effect", 2)
    .assert_infer_code_count("interface_not_implemented", 0);
}

#[test]
fn go_servemux_satisfies_go_handler() {
    infer(
        r#"
    import "go:net/http"

    fn take(h: http.Handler) -> http.Handler { h }

    fn main() {
      let mux = http.NewServeMux()
      let _ = take(mux)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn none_rejected_for_go_interface_parameter() {
    infer(
        r#"
    import "go:context"

    fn main() {
      let (_, cancel) = context.WithCancel(None)
      cancel()
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn option_value_rejected_for_go_interface_parameter() {
    infer(
        r#"
    import "go:io"
    import "go:strings"

    fn main() {
      let reader: Option<mut Ref<strings.Reader>> = None
      let _ = io.ReadAll(reader)
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn none_rejected_for_go_interface_return() {
    infer(
        r#"
    import "go:context"

    fn parent() -> context.Context {
      None
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn none_and_some_accepted_for_nilable_go_interface_parameter() {
    infer(
        r#"
    import "go:net/http"

    fn main() {
      let _ = http.ListenAndServe(":8080", None)
      let _ = http.ListenAndServe(":8080", Some(http.NewServeMux()))
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_unstarted_server_client_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:net/http/httptest"

    fn main() {
      let server = httptest.NewUnstartedServer(None)
      fmt.Println(server.Client().Timeout)
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_packet_listener_remote_addr_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:net"

    fn main() {
      let Ok(conn) = net.ListenUDP("udp", None) else {
        return
      }
      fmt.Println(conn.RemoteAddr().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_type_name_without_type_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let name = types.NewTypeName(token.NoPos, None, "T", None)
      fmt.Println(name.Type().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_incomplete_alias_rhs_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let mut name = types.NewTypeName(token.NoPos, None, "A", None)
      let alias = types.NewAlias(name, None)
      fmt.Println(alias.Rhs().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_unalias_of_incomplete_alias_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let mut name = types.NewTypeName(token.NoPos, None, "A", None)
      let mut alias = types.NewAlias(name, None)
      fmt.Println(types.Unalias(alias).String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_named_without_underlying_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let mut name = types.NewTypeName(token.NoPos, None, "N", None)
      let mut named = types.NewNamed(name, None, [])
      fmt.Println(named.Underlying().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_alias_of_named_without_underlying_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let mut n_name = types.NewTypeName(token.NoPos, None, "N", None)
      let mut named = types.NewNamed(n_name, None, [])
      let mut a_name = types.NewTypeName(token.NoPos, None, "A", None)
      let mut alias = types.NewAlias(a_name, Some(named))
      fmt.Println(alias.Underlying().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_type_param_without_constraint_is_option() {
    infer(
        r#"
    import "go:fmt"
    import "go:go/token"
    import "go:go/types"

    fn main() {
      let mut name = types.NewTypeName(token.NoPos, None, "P", None)
      let param = types.NewTypeParam(name, None)
      fmt.Println(param.Constraint().String())
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn go_binary_search_keeps_insertion_position() {
    infer(
        r#"
    import "go:slices"
    import "go:sort"

    fn main() {
      let sorted = [10, 20, 30]
      let (position, found): (int, bool) = slices.BinarySearch(sorted, 25)
      let (custom, matched): (int, bool) = slices.BinarySearchFunc(sorted, 25, |e, t| e - t)
      let (index, hit): (int, bool) = sort.Find(3, |i| 25 - sorted[i])
      let _ = (position, found, custom)
      let _ = (matched, index, hit)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_profile_keeps_record_count() {
    infer(
        r#"
    import "go:runtime"

    fn main() {
      let (records, fits): (int, bool) = runtime.GoroutineProfile([])
      let _ = (records, fits)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_missing_method_keeps_method_and_wrong_type() {
    infer(
        r#"
    import "go:go/types"

    fn check(v: types.Type, t: Ref<types.Interface>) {
      let (method, wrong_type): (Option<Ref<types.Func>>, bool) = types.MissingMethod(v, t, true)
      let _ = (method, wrong_type)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_try_recv_keeps_value_without_ok() {
    infer(
        r#"
    import "go:reflect"

    fn check(v: reflect.Value) {
      let (value, ok): (reflect.Value, bool) = v.TryRecv()
      let _ = (value, ok)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_nil_accepting_func_and_chan_params_take_option() {
    infer(
        r#"
    import "go:bytes"
    import "go:go/ast"
    import "go:go/importer"
    import "go:go/parser"
    import "go:go/scanner"
    import "go:go/token"
    import "go:go/types"
    import "go:net/http"
    import "go:net/rpc"
    import "go:os"

    fn check(
      t: types.Type,
      obj: types.Object,
      sel: Ref<types.Selection>,
      sig: Ref<types.Signature>,
      pkg: Ref<types.Package>,
      file: Ref<token.File>,
      files: Map<string, Ref<ast.File>>,
      conn: mut Ref<http.ClientConn>,
      client: mut Ref<rpc.Client>,
    ) {
      let mut buf = bytes.Buffer {}
      let _ = types.TypeString(t, None)
      let _ = types.TypeString(t, Some(types.RelativeTo(pkg)))
      let _ = types.ObjectString(obj, None)
      let _ = types.SelectionString(sel, None)
      types.WriteType(&buf, t, None)
      types.WriteSignature(&buf, sig, None)
      let mut fset = token.NewFileSet()
      let _ = ast.Fprint(os.Stdout, Some(fset), obj, None)
      let _ = ast.NewPackage(fset, files, None, None)
      let _ = importer.For("gc", None)
      let _ = importer.ForCompiler(fset, "source", None)
      let _ = parser.ParseDir(fset, ".", None, 0)
      let mut s = scanner.Scanner { ErrorCount: 0 }
      s.Init(file, [], None, 0)
      conn.SetStateHook(None)
      let mut reply = 0
      let _ = client.Go("S.M", 1, &reply, None)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_nil_accepting_func_param_rejects_bare_value() {
    infer(
        r#"
    import "go:go/types"

    fn check(t: types.Type, pkg: Ref<types.Package>) {
      let _ = types.TypeString(t, types.RelativeTo(pkg))
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn go_scalar_out_param_takes_option_of_writable_ref() {
    infer(
        r#"
    import "go:syscall"

    fn reap(pid: int) {
      let mut status: syscall.WaitStatus = 0
      let _ = syscall.Wait4(pid, Some(&status), 0, None)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn go_scalar_out_param_rejects_bare_ref() {
    infer(
        r#"
    import "go:syscall"

    fn reap(pid: int) {
      let mut status: syscall.WaitStatus = 0
      let _ = syscall.Wait4(pid, &status, 0, None)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn generic_static_method_infers_type_param_from_int() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn new(value: T) -> Box<T> {
        Box { value: value }
      }

      fn get(self: Box<T>) -> T {
        self.value
      }
    }

    fn main() -> int {
      let b = Box.new(42);
      b.get()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_static_method_infers_type_param_from_string() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn new(value: T) -> Box<T> {
        Box { value: value }
      }

      fn get(self: Box<T>) -> T {
        self.value
      }
    }

    fn main() -> string {
      let s = Box.new("hello");
      s.get()
    }
        "#,
    )
    .assert_no_errors();
}

fn duration_typedef() -> &'static str {
    r#"
pub struct Duration(int64)
pub const Nanosecond: Duration = 1
pub const Microsecond: Duration = 1000
pub const Millisecond: Duration = 1000000
pub const Second: Duration = 1000000000
"#
}

#[test]
fn numeric_alias_t_plus_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second + time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_minus_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second - time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_times_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second * time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_times_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second * 5
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_times_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  5 * time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_div_t_yields_named() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second / time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_div_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second / 2
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_rem_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second % 3
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_unary_neg() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  -time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_lt_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Millisecond < time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_gt_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second > 1000
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_lt_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  1000 < time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_eq_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second == time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_eq_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second == 1000000000
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_neq_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second != 0
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_div_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  100 / time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_rem_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  100 % time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_typed_primitive_divides_named_primitive_rejected() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() {
  let n: int = 100;
  let x = n / time.Second;
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_with_variable_rejected() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  let n: int = 5;
  time.Second * n
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_with_variable_cast() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  let n: int = 5;
  time.Second * (n as time.Duration)
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_compared_with_wider_number_rejected() {
    infer(
        r#"
type Small = int8

fn test() -> bool {
  let s: Small = 1
  let big: int64 = 257
  s == big
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_combined_with_wider_number_rejected() {
    infer(
        r#"
type Small = int8

fn test() -> Small {
  let n: Small = 3
  let k: int = 2
  n & k
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_with_wider_float_rejected() {
    infer(
        r#"
type Ratio = float32

fn test() -> Ratio {
  let r: Ratio = 1.5
  let f: float64 = 2.5
  r + f
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_with_number_of_same_width_accepted() {
    infer(
        r#"
type Small = int8

type Meters = float64

fn test() -> bool {
  let s: Small = 1
  let n: int8 = 2
  let m: Meters = 2.5
  let f: float64 = 1.5
  s < n && m + f > 3.0
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_with_narrower_number_rejected() {
    infer(
        r#"
type Big = int64

fn test() -> Big {
  let b: Big = 300
  let n: int8 = 2
  b * n
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_chained_ops() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second * 2 + time.Millisecond * 500
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_in_function_param() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn sleep(d: time.Duration) {}

fn test() {
  sleep(time.Second * 2);
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_in_return() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn get_delay(multiplier: int) -> time.Duration {
  time.Millisecond * (multiplier as time.Duration)
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_rem_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  time.Second % time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_lte_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second <= 2000000000
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_t_gte_u() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.Second >= 500000000
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_eq_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  1000000000 == time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_u_neq_t() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  0 != time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_cross_family_error() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() {
  let x = time.Second * 1.5;
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn numeric_alias_different_named_types_error() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() {
  let x = time.SecondA + time.SecondB;
}
"#,
        &[(
            "go:example.com/time",
            r#"
pub struct DurationA(int64)
pub struct DurationB(int64)
pub const SecondA: DurationA = 1000000000
pub const SecondB: DurationB = 1000000000
"#,
        )],
    )
    .assert_infer_code("incompatible_named_types");
}

#[test]
fn numeric_alias_compare_different_named_types_error() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> bool {
  time.SecondA == time.SecondB
}
"#,
        &[(
            "go:example.com/time",
            r#"
pub struct DurationA(int64)
pub struct DurationB(int64)
pub const SecondA: DurationA = 1000000000
pub const SecondB: DurationB = 1000000000
"#,
        )],
    )
    .assert_infer_code("incompatible_named_types");
}

#[test]
fn alias_backed_named_primitive_rejects_typed_primitive() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  let n: int64 = 5;
  time.Second * n
}
"#,
        &[(
            "go:example.com/time",
            r#"
type Base = int64
pub struct Duration(Base)
pub const Second: Duration = 1000000000
"#,
        )],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn uintptr_backed_named_primitive_rejects_typed_primitive() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() {
  let n = sys.current()
  sys.needs(n)
}
"#,
        &[(
            "go:example.com/sys",
            r#"
pub struct Errno(uintptr)
pub const EPERM: Errno = 1
pub fn current() -> uintptr
pub fn needs(e: Errno)
"#,
        )],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn uintptr_backed_named_primitive_cast_escape_hatch() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() {
  let n = sys.current()
  sys.needs(n as sys.Errno)
}
"#,
        &[(
            "go:example.com/sys",
            r#"
pub struct Errno(uintptr)
pub const EPERM: Errno = 1
pub fn current() -> uintptr
pub fn needs(e: Errno)
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn uintptr_backed_named_primitive_member_and_const_ok() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() {
  sys.needs(sys.EPERM)
  sys.needs(sys.ENOENT)
}
"#,
        &[(
            "go:example.com/sys",
            r#"
pub struct Errno(uintptr)
pub const EPERM: Errno = 1
pub const ENOENT: Errno = 2
pub fn needs(e: Errno)
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_complex_chained() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> time.Duration {
  let base = time.Second * 2;
  let extra = time.Millisecond * 500;
  base + extra - time.Millisecond
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_parenthesized_ratio() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() -> int64 {
  // T / T yields the named type now; cast to the underlying for a raw ratio
  let ratio: int64 = (time.Second / time.Millisecond) as int64;
  ratio
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn numeric_alias_assignment_from_expression() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

fn test() {
  let d: time.Duration = time.Second * 2;
  let ratio: int64 = (time.Second / time.Millisecond) as int64;
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn qualified_method_call_keeps_receiver_type_check() {
    infer(
        r#"
    struct Counter { n: int }

    impl Counter {
      fn get(self) -> int { self.n }
      fn add(self: mut Ref<Counter>, k: int) { self.n += k }
    }

    fn main() {
      let mut c = Counter { n: 1 }
      Counter.add(c, 2)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn qualified_method_call_keeps_value_receiver_type_check() {
    infer(
        r#"
    struct Counter { n: int }

    impl Counter {
      fn get(self) -> int { self.n }
    }

    fn main() {
      let c = Counter { n: 1 }
      let r = &c
      let _ = Counter.get(r)
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn qualified_method_call_keeps_write_permission_check() {
    infer(
        r#"
    struct Counter { n: int }

    impl Counter {
      fn add(self: mut Ref<Counter>, k: int) { self.n += k }
    }

    fn main() {
      let c = Counter { n: 1 }
      Counter.add(&c, 2)
    }
        "#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn failed_qualified_method_call_undoes_its_branch_joins() {
    infer(
        r#"
    struct Counter {}

    impl Counter {
      fn pick<T>(self, a: T, b: T) -> T { a }
    }

    fn main() {
      let c = Counter {}
      let flag = true
      let xs = []
      let ys = []
      let _ = Counter.pick(c, if flag { xs } else { ys }, match flag {
        true => [1],
        false => ["a"],
      })
      let a: Slice<bool> = xs
      let b: Slice<bool> = ys
      let _ = a
      let _ = b
    }
        "#,
    )
    .assert_infer_code_count("complex_sub_expression", 2)
    .assert_infer_code_count("type_mismatch", 3)
    .assert_error_count(5);
}

#[test]
fn ufcs_method_infers_closure_param_type() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn map<U>(self, f: fn(T) -> U) -> Box<U> {
        Box { value: f(self.value) }
      }
    }

    fn main() {
      let b: Box<int> = Box { value: 42 };
      let _mapped = b.map(|x| x * 2);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ufcs_method_infers_closure_param_type_chained() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn map<U>(self, f: fn(T) -> U) -> Box<U> {
        Box { value: f(self.value) }
      }
    }

    fn main() {
      let b: Box<int> = Box { value: 42 };
      let _mapped = b.map(|x| x * 2).map(|y| y + 1);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ufcs_method_infers_tuple_pattern_types() {
    infer(
        r#"
    struct Pair<A, B> { first: A, second: B }

    impl<A> Pair<A, A> {
      fn zip<B>(self, other: Pair<B, B>) -> Pair<(A, B), (A, B)> {
        Pair {
          first: (self.first, other.first),
          second: (self.second, other.second),
        }
      }
    }

    fn main() -> int {
      let a: Pair<int, int> = Pair { first: 1, second: 2 };
      let b: Pair<string, string> = Pair { first: "a", second: "b" };
      let zipped = a.zip(b);
      let (x, _y) = zipped.first;
      x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn option_map_infers_closure_param() {
    infer(
        r#"
    fn main() {
      let opt: Option<int> = Some(42);
      let _mapped = opt.map(|x| x * 2);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn option_and_then_infers_closure_param() {
    infer(
        r#"
    fn main() {
      let opt: Option<int> = Some(10);
      let _result = opt.and_then(|x| if x > 5 { Some(x * 2) } else { None });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn result_map_infers_closure_param() {
    infer(
        r#"
    fn main() {
      let res: Result<int, string> = Ok(50);
      let _mapped = res.map(|x| x * 2);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn result_and_then_infers_closure_param() {
    infer(
        r#"
    fn main() {
      let res: Result<int, string> = Ok(10);
      let _result = res.and_then(|x| if x > 5 { Ok(x * 10) } else { Err("too small") });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn option_zip_infers_tuple_pattern() {
    infer(
        r#"
    fn main() -> int {
      let a: Option<int> = Some(40);
      let b: Option<int> = Some(60);
      let zipped = a.zip(b);
      match zipped {
        Some((x, y)) => x + y,
        None => 0,
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ufcs_method_with_explicit_type_args() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn map<U>(self, f: fn(T) -> U) -> Box<U> {
        Box { value: f(self.value) }
      }
    }

    fn main() {
      let b: Box<int> = Box { value: 42 };
      // Explicit type args: T is int (from receiver), U is string
      let _mapped = b.map<int, string>(|x| "hello");
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ufcs_method_with_method_only_type_args() {
    infer(
        r#"
    struct Box<T> { value: T }

    impl<T> Box<T> {
      fn map<U>(self, f: fn(T) -> U) -> Box<U> {
        Box { value: f(self.value) }
      }
    }

    fn main() {
      let b: Box<int> = Box { value: 42 };
      // Only provide U (method-own generic); T is inferred from receiver
      let _mapped = b.map<string>(|x| "hello");
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn partial_impl_method_only_type_args_accepted() {
    infer(
        r#"
struct Pair<A, B> { a: A, b: B }
impl<T> Pair<T, T> { fn keep<U>(self, x: U) -> U { x } }
fn main() {
  let p = Pair { a: 1, b: 2 }
  let _ = p.keep<string>("ok")
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn phantom_type_param_method_call_without_type_args_rejected() {
    infer(
        r#"
struct Box<T> { value: T }
impl Box<int> { fn tag<U>(self) -> int { 1 } }
fn main() {
  let b = Box { value: 1 }
  let _ = b.tag()
}
"#,
    )
    .assert_infer_code("missing_type_argument");
}

#[test]
fn partial_impl_phantom_type_param_method_call_without_type_args_rejected() {
    infer(
        r#"
struct Pair<A, B> { a: A, b: B }
impl<T> Pair<T, T> { fn tag<U>(self) -> int { 1 } }
fn main() {
  let p = Pair { a: 1, b: 2 }
  let _ = p.tag()
}
"#,
    )
    .assert_infer_code("missing_type_argument");
}

#[test]
fn phantom_type_param_function_call_without_type_args_rejected() {
    infer(
        r#"
fn weird<T>() -> int { 1 }
fn main() {
  let _ = weird()
}
"#,
    )
    .assert_infer_code("missing_type_argument");
}

#[test]
fn phantom_type_param_static_method_call_without_type_args_rejected() {
    infer(
        r#"
struct Box {}
impl Box { fn weird<T>() -> int { 1 } }
fn main() {
  let _ = Box.weird()
}
"#,
    )
    .assert_infer_code("missing_type_argument");
}

#[test]
fn enum_instance_method_basic() {
    infer(
        r#"
    enum Color {
      Red,
      Green,
      Blue,
    }

    impl Color {
      fn to_string(self) -> string {
        match self {
          Color.Red => "red",
          Color.Green => "green",
          Color.Blue => "blue",
        }
      }
    }

    fn main() -> string {
      let c = Color.Red;
      c.to_string()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn enum_instance_method_with_explicit_self_type() {
    infer(
        r#"
    enum Status {
      Active,
      Inactive,
    }

    impl Status {
      fn is_active(self: Status) -> bool {
        match self {
          Status.Active => true,
          Status.Inactive => false,
        }
      }
    }

    fn main() -> bool {
      let s = Status.Active;
      s.is_active()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn enum_instance_method_with_parameters() {
    infer(
        r#"
    enum Level {
      Low,
      High,
    }

    impl Level {
      fn add_offset(self, offset: int) -> int {
        match self {
          Level.Low => 0 + offset,
          Level.High => 100 + offset,
        }
      }
    }

    fn main() -> int {
      let l = Level.High;
      l.add_offset(5)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn enum_static_method() {
    infer(
        r#"
    enum Direction {
      Up,
      Down,
    }

    impl Direction {
      fn default() -> Direction {
        Direction.Up
      }
    }

    fn main() {
      let _d = Direction.default();
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn enum_multiple_methods() {
    infer(
        r#"
    enum State {
      On,
      Off,
    }

    impl State {
      fn toggle(self) -> State {
        match self {
          State.On => State.Off,
          State.Off => State.On,
        }
      }

      fn is_on(self) -> bool {
        match self {
          State.On => true,
          State.Off => false,
        }
      }

      fn new() -> State {
        State.Off
      }
    }

    fn main() -> bool {
      let s = State.new();
      let toggled = s.toggle();
      toggled.is_on()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_enum_instance_method() {
    infer(
        r#"
    enum Maybe<T> {
      Just(T),
      Nothing,
    }

    impl<T> Maybe<T> {
      fn is_just(self) -> bool {
        match self {
          Maybe.Just(_) => true,
          Maybe.Nothing => false,
        }
      }
    }

    fn main() -> bool {
      let m = Maybe.Just(42);
      m.is_just()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_enum_method_using_type_param() {
    infer(
        r#"
    enum Maybe<T> {
      Just(T),
      Nothing,
    }

    impl<T> Maybe<T> {
      fn unwrap_or(self, fallback: T) -> T {
        match self {
          Maybe.Just(x) => x,
          Maybe.Nothing => fallback,
        }
      }
    }

    fn main() -> int {
      let m = Maybe.Just(42);
      m.unwrap_or(0)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn enum_method_does_not_conflict_with_variant() {
    infer(
        r#"
    enum Color {
      Red,
      Green,
    }

    impl Color {
      fn red(self) -> bool {
        match self {
          Color.Red => true,
          Color.Green => false,
        }
      }
    }

    fn main() {
      let c = Color.Red;        // Variant access
      let is_red = c.red();     // Method call - should not conflict
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn static_method_on_value_should_not_resolve() {
    infer(
        r#"
    enum Color {
      Red,
      Green,
    }

    impl Color {
      fn new() -> Color {
        Color.Red
      }
    }

    fn main() {
      let c = Color.Green;
      let x = c.new();  // BUG: This should be an error, not valid
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn tuple_struct_constructor_in_impl_block() {
    infer(
        r#"
    struct Wrapper(int)

    impl Wrapper {
      fn make(n: int) -> Wrapper {
        Wrapper(n)
      }

      fn doubled(self) -> Wrapper {
        let v = self.0 * 2;
        Wrapper(v)
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn map_with_slice_key_rejected() {
    infer(
        r#"
    fn main() {
      let m: Map<Slice<int>, string> = Map.new();
    }
        "#,
    )
    .assert_infer_code("non_comparable_map_key");
}

#[test]
fn map_alias_with_slice_key_reports_one_error_on_the_annotation() {
    let errors = checker_errors("type Key = Map<Slice<int>, int>\n\nfn main() {}\n", &[]);
    let map_key_errors: Vec<_> = errors
        .iter()
        .filter(|error| error.code_str() == Some("infer.non_comparable_map_key"))
        .collect();
    assert_eq!(map_key_errors.len(), 1, "{errors:?}");
    assert_eq!(map_key_errors[0].primary_offset(), 11);
}

#[test]
fn map_with_function_key_rejected() {
    infer(
        r#"
    fn main() {
      let m: Map<fn(int) -> int, string> = Map.new();
    }
        "#,
    )
    .assert_infer_code("non_comparable_map_key");
}

// A Go array is comparable iff its element is, so an array of a non-comparable
// element (here a slice) is rejected as a map key, recursing into the element.
#[test]
fn map_with_array_of_non_comparable_element_key_rejected() {
    infer(
        r#"
    fn main() {
      let m: Map<Array<Slice<int>, 2>, string> = Map.new();
    }
        "#,
    )
    .assert_infer_code("non_comparable_map_key");
}

#[test]
fn map_with_string_key_allowed() {
    infer(
        r#"
    fn main() {
      let mut m = Map.new<string, int>();
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_generic_instantiation_rejected() {
    infer(
        r#"
    struct Box<T> {
      value: T,
    }

    impl<T> Box<T> {
      fn wrap(self) -> Box<Box<T>> {
        Box { value: self }
      }
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn non_recursive_generic_method_allowed() {
    infer(
        r#"
    struct Box<T> {
      value: T,
    }

    impl<T> Box<T> {
      fn map<U>(self, f: fn(T) -> U) -> Box<U> {
        Box { value: f(self.value) }
      }
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn constant_negative_to_unsigned_cast_rejected() {
    infer(
        r#"
    fn main() {
      let x = -1 as uint;
    }
        "#,
    )
    .assert_infer_code("constant_conversion_overflow");
}

#[test]
fn runtime_negative_to_unsigned_cast_allowed() {
    infer(
        r#"
    fn main() {
      let neg: int = -1;
      let x = neg as uint;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_struct_without_ref_rejected() {
    infer(
        r#"
    struct BadRecursive {
      value: int,
      next: Option<BadRecursive>,
    }

    fn main() {
      let b = BadRecursive { value: 1, next: None };
    }
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn recursive_struct_through_array_rejected() {
    // A fixed-size array stores its element inline, so it is direct containment
    // (like a tuple), recursion through it is infinite-size, not indirection.
    infer(
        r#"
    struct Node {
      kids: Array<Node, 2>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn recursive_struct_through_option_self_rejected() {
    infer(
        r#"
    struct Node {
      pub value: int,
      pub next: Option<Node>,
    }

    fn main() {
      let n = Node { value: 1, next: Some(Node { value: 2, next: None }) };
    }
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn recursive_struct_with_ref_allowed() {
    infer(
        r#"
    struct Node {
      value: int,
      next: Option<Ref<Node>>,
    }

    fn main() {
      let n = Node { value: 1, next: None };
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_struct_indirect_rejected() {
    infer(
        r#"
    struct A {
      b: B,
    }

    struct B {
      a: Option<A>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn recursive_struct_with_slice_allowed() {
    infer(
        r#"
    struct Node<T> {
      pub value: T,
      pub children: Slice<Node<T>>,
    }

    fn main() {
      let n = Node { value: 1, children: [] };
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_struct_with_map_allowed() {
    infer(
        r#"
    struct TreeNode {
      pub name: string,
      pub children: Map<string, TreeNode>,
    }

    fn main() {
      let n = TreeNode { name: "root", children: Map.new() };
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_enum_through_generic_struct_allowed() {
    infer(
        r#"
    struct Box<T> { value: T }

    enum Tree {
      Leaf(int),
      Node(Box<Tree>, Box<Tree>),
    }

    fn main() {
      let t = Tree.Node(Box { value: Tree.Leaf(1) }, Box { value: Tree.Leaf(2) });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_to_unused_generic_param_allowed() {
    infer(
        r#"
    struct Foo<T> {}

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {
      let b = Bar { foo: Foo {} };
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_behind_ref_in_generic_allowed() {
    infer(
        r#"
    struct Foo<T> {
      parent: Option<Ref<T>>,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_behind_slice_in_generic_allowed() {
    infer(
        r#"
    struct Foo<T> {
      items: Slice<T>,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_stored_inline_rejected() {
    infer(
        r#"
    struct Foo<T> {
      value: T,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_stored_inline_transitively_rejected() {
    infer(
        r#"
    struct Inner<U> {
      value: U,
    }

    struct Foo<T> {
      inner: Inner<T>,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_inline_in_second_instantiation_rejected() {
    infer(
        r#"
    struct Holder<T> {
      value: T,
    }

    struct Bar {
      a: Holder<int>,
      b: Holder<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_in_indirect_position_allowed() {
    infer(
        r#"
    struct Env<K, V> {
      keys: Slice<K>,
      current: V,
    }

    struct Bar {
      env: Env<Bar, int>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_in_inline_position_rejected() {
    infer(
        r#"
    struct Env<K, V> {
      keys: Slice<K>,
      current: V,
    }

    struct Bar {
      env: Env<int, Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_to_unused_enum_param_allowed() {
    infer(
        r#"
    enum Marker<T> {
      On,
      Off,
    }

    struct Bar {
      marker: Marker<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_to_enum_payload_rejected() {
    infer(
        r#"
    enum Wrapper<T> {
      Empty,
      Full(T),
    }

    struct Bar {
      wrapper: Wrapper<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_behind_slice_alias_in_generic_allowed() {
    infer(
        r#"
    type Stack<T> = Slice<T>

    struct Foo<T> {
      items: Stack<T>,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_through_inline_alias_rejected() {
    infer(
        r#"
    struct Box<T> {
      value: T,
    }

    type Boxed<T> = Box<T>

    struct Foo<T> {
      inner: Boxed<T>,
    }

    struct Bar {
      foo: Foo<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_to_generic_interface_allowed() {
    infer(
        r#"
    interface Producer<T> {
      fn produce() -> T
    }

    struct Bar {
      producer: Producer<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn channel_of_self_allowed() {
    infer(
        r#"
    struct Bar {
      peers: Channel<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_before_generic_definition_allowed() {
    infer(
        r#"
    struct Bar {
      foo: Foo<Bar>,
    }

    struct Foo<T> {}

    fn main() {
      let b = Bar { foo: Foo {} };
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_across_files_allowed() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "a.lis",
        r#"
struct Bar {
  pub foo: Foo<Bar>,
}

fn main() {
  let _b = Bar { foo: Foo {} }
}
"#,
    );
    fs.add_file(
        "main",
        "b.lis",
        r#"
struct Foo<T> {}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn self_type_argument_to_opaque_go_type_rejected() {
    let typedef = r#"
pub type Registry<T>
"#;
    let input = r#"
import "go:example.com/reg"

struct Bar {
  r: reg.Registry<Bar>,
}

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/reg", typedef)])
        .assert_infer_code("recursive_type");
}

#[test]
fn recursive_enum_cycle_struct_declared_first_allowed() {
    infer(
        r#"
    struct Pair {
      l: Tree,
      r: Tree,
    }

    enum Tree {
      Leaf(int),
      Node(Pair),
    }

    fn main() {
      let t = Tree.Node(Pair { l: Tree.Leaf(1), r: Tree.Leaf(2) });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_enum_two_hop_chain_allowed() {
    infer(
        r#"
    enum Expr {
      Lit(int),
      Add(Operands),
    }

    struct Operands {
      wrap: Inner,
    }

    struct Inner {
      l: Expr,
      r: Expr,
    }

    fn main() {
      let e = Expr.Add(Operands { wrap: Inner { l: Expr.Lit(1), r: Expr.Lit(2) } });
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_struct_through_alias_rejected() {
    infer(
        r#"
    type BarAlias = Bar

    struct Bar {
      x: Option<BarAlias>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn recursive_enum_through_array_payload_allowed() {
    infer(
        r#"
    enum Tree {
      Leaf(int),
      Node(Array<Tree, 2>),
    }

    fn main() {
      let t = Tree.Node([Tree.Leaf(1), Tree.Leaf(2)]);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_through_function_alias_allowed() {
    infer(
        r#"
    type Callback<T> = fn(T)

    struct Holder<T> {
      cb: Callback<T>,
    }

    struct Bar {
      h: Holder<Bar>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_behind_wrapped_enum_payload_allowed() {
    infer(
        r#"
    enum Cycle<T> {
      End,
      Next(Link<T>),
    }

    struct Link<T> {
      value: T,
      next: Cycle<T>,
    }

    struct Root {
      c: Cycle<Root>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn self_type_argument_in_unwrapped_payload_rejected() {
    infer(
        r#"
    enum Mixed<T> {
      Value(T),
      Chain(Link<T>),
    }

    struct Link<T> {
      next: Mixed<T>,
    }

    struct Root {
      m: Mixed<Root>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_type");
}

#[test]
fn self_type_argument_through_mutual_enum_cycle_allowed() {
    infer(
        r#"
    enum First<T> {
      Stop,
      Go(Left<T>),
    }

    struct Left<T> {
      x: Second<T>,
    }

    enum Second<T> {
      Halt,
      Run(Right<T>),
    }

    struct Right<T> {
      y: First<T>,
    }

    struct Root {
      f: First<Root>,
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_struct_cycle_reported_once() {
    infer(
        r#"
    struct A {
      b: B,
    }

    struct B {
      a: Option<A>,
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("recursive_type");
}

#[test]
fn recursive_newtype_through_slice_rejected() {
    infer(
        r#"
    struct Items(Slice<Items>)

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_newtype");
}

#[test]
fn recursive_newtype_through_containers_rejected() {
    for field in [
        "Ref<A>",
        "Map<string, A>",
        "(int, Slice<A>)",
        "fn(A) -> int",
        "Option<Slice<A>>",
        "Result<Slice<A>, string>",
        "Slice<Option<A>>",
    ] {
        infer(&format!("struct A({field})\n\nfn main() {{}}"))
            .assert_infer_code("recursive_newtype");
    }
}

#[test]
fn recursive_newtype_through_alias_rejected() {
    infer(
        r#"
    type Items = Slice<Tree>

    struct Tree(Items)

    fn main() {}
        "#,
    )
    .assert_infer_code("recursive_newtype");
}

#[test]
fn recursive_newtype_cycle_reported_once() {
    infer(
        r#"
    struct A(Slice<B>)

    struct B(A)

    fn main() {}
        "#,
    )
    .assert_infer_code_once("recursive_newtype");
}

#[test]
fn recursive_newtype_through_option_reports_infinite_size_only() {
    infer(
        r#"
    struct A(Option<A>)

    fn main() {}
        "#,
    )
    .assert_infer_code_once("recursive_type")
    .assert_infer_code_count("recursive_newtype", 0);
}

#[test]
fn newtype_through_record_struct_allowed() {
    infer(
        r#"
    struct Holder<T> { value: T }

    struct A(Slice<Holder<A>>)

    struct Node { kids: Slice<B> }

    struct B(Node)

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn recursive_enum_direct_self_reference_allowed() {
    infer(
        r#"
    enum Tree {
      Leaf(int),
      Node(Tree, Tree),
    }

    fn main() {
      let t = Tree.Node(Tree.Leaf(1), Tree.Leaf(2));
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_self_embedding_rejected() {
    infer(
        r#"
    interface Z {
      embed Z
      fn z_method() -> string
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("interface_cycle");
}

#[test]
fn interface_mutual_cycle_rejected() {
    infer(
        r#"
    interface P {
      embed Q
      fn p_method() -> string
    }

    interface Q {
      embed P
      fn q_method() -> string
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("interface_cycle");
}

#[test]
fn interface_cycle_suppresses_conflicts_on_every_member() {
    infer(
        r#"
    interface P {
      embed Q
      fn shared() -> string
    }

    interface Q {
      embed P
      fn shared() -> int
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("interface_cycle")
    .assert_infer_code_count("interface_method_conflict", 0);
}

#[test]
fn interface_three_way_cycle_rejected() {
    infer(
        r#"
    interface R {
      embed S
      fn r_method() -> string
    }

    interface S {
      embed T
      fn s_method() -> string
    }

    interface T {
      embed R
      fn t_method() -> string
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("interface_cycle");
}

#[test]
fn interface_cycle_with_dot_access_does_not_crash() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface P {
  embed Q
  fn foo() -> int
}

interface Q {
  embed P
  fn bar() -> int
}

fn use_it(p: P) -> int { p.foo() }

fn main() {}
"#,
    );
    infer_package("main", fs).assert_infer_code("interface_cycle");
}

#[test]
fn interface_cycle_with_satisfaction_does_not_crash() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface P {
  embed Q
  fn foo() -> int
}

interface Q {
  embed P
  fn bar() -> int
}

struct S {}

impl S {
  fn foo(self) -> int { 1 }
  fn bar(self) -> int { 2 }
}

fn take(p: P) {}

fn main() { take(S {}) }
"#,
    );
    infer_package("main", fs).assert_infer_code("interface_cycle");
}

#[test]
fn transforming_interface_cycle_with_bound_check_terminates() {
    infer(
        r#"
interface Required {
  fn required()
}

interface A<T> {
  embed B<Slice<T>>
}

interface B<T> {
  embed A<Slice<T>>
}

interface Holder<T: Required> {}

interface Uses<T: Holder<U>, U: A<int>> {}
"#,
    )
    .assert_infer_code("interface_cycle")
    .assert_infer_code("missing_transitive_bound");
}

#[test]
fn concrete_generic_argument_must_satisfy_user_interface_bound() {
    infer(
        r#"
interface Shower {
  fn show() -> string
}

interface Need<T: Shower> {}

struct Plain {}

interface Uses<T: Need<Plain>> {}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn nested_impl_receiver_argument_keeps_its_bound_check() {
    infer(
        r#"
struct Inner<T: Comparable> {}

struct Pair<A, B> {}

impl<T> Pair<Inner<T>, int> {
  fn value(self) -> int { 0 }
}
"#,
    )
    .assert_infer_code("missing_transitive_bound");
}

#[test]
fn interface_diamond_conflicting_type_args_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface Base<T> {
  fn get() -> T
}

interface A {
  embed Base<int>
}

interface B {
  embed Base<string>
}

interface C {
  embed A
  embed B
}

struct S {}

impl S {
  fn get(self) -> int { 1 }
}

fn take(c: C) {}

fn main() { take(S {}) }
"#,
    );
    infer_package("main", fs).assert_infer_code("interface_method_conflict");
}

#[test]
fn pointer_receiver_through_same_named_parent_interface_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "shapes",
        "lib.lis",
        r#"
pub interface Worker {
  fn work() -> int
}
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "shapes"

interface Worker {
  embed shapes.Worker
  fn name() -> string
}

struct MyWorker {}

impl MyWorker {
  fn name(self) -> string { "x" }
  fn work(self: Ref<MyWorker>) -> int { 0 }
}

fn test() { let _w: Worker = MyWorker {} }

fn main() {}
"#,
    );
    infer_package("main", fs).assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_method_conflict_rejected() {
    infer(
        r#"
    interface HasName {
      fn name() -> string
    }

    interface HasNameInt {
      fn name() -> int
    }

    interface HasBoth {
      embed HasName
      embed HasNameInt
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("interface_method_conflict");
}

#[test]
fn interface_embedding_no_conflict_across_a_struct_declaration() {
    infer(
        r#"
    interface Early {
      fn serve(r: mut Ref<Request>)
    }

    struct Request { pub tags: mut Slice<string> }

    interface Late {
      fn serve(r: mut Ref<Request>)
    }

    interface Merged {
      embed Early
      embed Late
    }

    fn take(m: Merged) -> Merged { m }

    fn main() {
      let _ = take
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_embedding_no_conflict_when_the_struct_comes_last() {
    infer(
        r#"
    interface Early {
      fn serve(r: mut Ref<Request>)
    }

    interface Late {
      fn serve(r: mut Ref<mut Request>)
    }

    interface Merged {
      embed Early
      embed Late
    }

    struct Request { pub tags: mut Slice<string> }

    fn take(m: Merged) -> Merged { m }

    fn main() {
      let _ = take
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_embedding_no_conflict_from_a_generic_parent() {
    infer(
        r#"
    struct Request { pub tags: mut Slice<string> }

    interface Holder<T> {
      fn take(r: mut Ref<T>)
    }

    interface Direct {
      fn take(r: mut Ref<Request>)
    }

    interface Merged {
      embed Holder<Request>
      embed Direct
    }

    fn use_it(m: Merged) -> Merged { m }

    fn main() {
      let _ = use_it
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_conflict_inside_a_go_typedef_is_reported() {
    let typedef = r#"
pub interface HasName {
  fn name() -> string
}

pub interface HasNameInt {
  fn name() -> int
}

pub interface Merged {
  embed HasName
  embed HasNameInt
}
"#;
    let input = r#"
import "go:example.com/names"

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/names", typedef)])
        .assert_infer_code("interface_method_conflict");
}

#[test]
fn interface_embedding_conflict_across_a_struct_declaration() {
    infer(
        r#"
    interface Early {
      fn serve(r: mut Ref<Request>)
    }

    struct Request { pub tags: mut Slice<string> }

    interface Late {
      fn serve(r: Ref<Request>)
    }

    interface Merged {
      embed Early
      embed Late
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("interface_method_conflict");
}

#[test]
fn interface_embedding_no_conflict() {
    infer(
        r#"
    interface HasName {
      fn name() -> string
    }

    interface HasAge {
      fn age() -> int
    }

    interface Person {
      embed HasName
      embed HasAge
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn interface_embedding_unresolved_parent_survives_conformance_check() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface Child {
  embed Undefined
}

struct Foo {}

fn take(_c: Child) -> int { 1 }

fn main() {
  let _ = take(Foo {})
}
"#,
    );
    infer_package("main", fs).assert_resolve_code_once("type_not_found");
}

#[test]
fn interface_embedding_builtin_rejected() {
    infer(
        r#"
    interface Child {
      embed int
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("embed_non_interface");
}

#[test]
fn interface_embedding_struct_rejected() {
    infer(
        r#"
    struct Base {}

    impl Base {
      fn ping(self) -> int { 1 }
    }

    interface Child {
      embed Base
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("embed_non_interface");
}

#[test]
fn interface_embedding_type_parameter_rejected() {
    infer(
        r#"
    interface Child<T> {
      embed T
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("embed_non_interface");
}

#[test]
fn interface_embedding_function_type_rejected() {
    infer(
        r#"
    interface Child {
      embed fn() -> int
    }

    fn main() {}
        "#,
    )
    .assert_infer_code_once("embed_non_interface");
}

#[test]
fn interface_embedding_ref_to_interface_reports_ref_only() {
    infer(
        r#"
    interface Parent {
      fn ping() -> int
    }

    interface Child {
      embed Ref<Parent>
    }

    fn main() {}
        "#,
    )
    .assert_infer_code("ref_of_interface")
    .assert_infer_code_count("embed_non_interface", 0);
}

#[test]
fn interface_embedding_prelude_error_accepted() {
    infer(
        r#"
    interface Failure {
      embed error
      fn code() -> int
    }

    struct MyError {}

    impl MyError {
      fn Error(self) -> string { "boom" }
      fn code(self) -> int { 1 }
    }

    fn describe(f: Failure) -> string { f.Error() }

    fn main() {
      let _ = describe(MyError {})
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn byte_uint8_alias_direct_assignment() {
    infer(
        r#"
    fn main() {
      let b: byte = 66;
      let u: uint8 = b;
      let b2: byte = u;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn rune_int32_alias_direct_assignment() {
    infer(
        r#"
    fn main() {
      let r: rune = 'A';
      let i: int32 = r;
      let r2: rune = i;
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn byte_uint8_alias_in_generic_type() {
    infer(
        r#"
    fn takes_bytes(s: Slice<uint8>) {}

    fn main() {
      let data = "hello" as Slice<byte>;
      takes_bytes(data);
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn byte_uint8_alias_in_interface_method_signature() {
    infer(
        r#"
    import "go:encoding"

    struct Widget { id: int }

    impl Widget {
      fn MarshalText(self) -> Result<Slice<byte>, error> {
        Ok("custom-text" as Slice<byte>)
      }
    }

    fn main() {
      let w = Widget { id: 7 }
      let _: encoding.TextMarshaler = w
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn impl_block_generic_bound_struct_field_method() {
    infer(
        r#"
    interface Displayable {
      fn display() -> string
    }

    struct Wrapper<T: Displayable> {
      inner: T,
    }

    impl<T: Displayable> Wrapper<T> {
      fn show(self) -> string {
        self.inner.display()
      }
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn impl_block_generic_bound_enum_pattern_match() {
    infer(
        r#"
    interface Displayable {
      fn display() -> string
    }

    enum Boxed<T: Displayable> {
      Val(T),
      Empty,
    }

    impl<T: Displayable> Boxed<T> {
      fn show(self) -> string {
        match self {
          Boxed.Val(inner) => inner.display(),
          Boxed.Empty => "empty",
        }
      }
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn impl_block_generic_bound_with_ref() {
    infer(
        r#"
    interface Describable {
      fn describe() -> string
    }

    struct Container<T: Describable> {
      item: Ref<T>,
    }

    impl<T: Describable> Container<T> {
      fn describe_item(self) -> string {
        self.item.*.describe()
      }
    }

    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ref_method_on_immutable_binding_fails() {
    infer(
        r#"
    struct Counter { value: int }

    impl Counter {
      fn increment(self: mut Ref<Counter>) { self.value = self.value + 1 }
    }

    fn main() {
      let c = Counter { value: 0 };
      c.increment()
    }
        "#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn ref_method_on_nested_field_through_ref_receiver() {
    infer(
        r#"
    struct Counter { count: int }
    impl Counter {
      fn increment(self: mut Ref<Counter>) { self.count = self.count + 1 }
    }

    struct Wrapper { inner: Counter }
    impl Wrapper {
      fn increment_inner(self: mut Ref<Wrapper>) {
        self.inner.increment()
      }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn specialized_impl_method_type_checks() {
    infer(
        r#"
    struct Wrapper<T> { value: T }
    impl Wrapper<string> {
      fn greet(self) -> string { "hello" }
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn specialized_impl_method_rejected_on_wrong_type() {
    infer(
        r#"
    struct Wrapper<T> { value: T }
    impl Wrapper<string> {
      fn greet(self) -> string { "hello" }
    }
    fn test() -> string {
      let w = Wrapper { value: 42 };
      w.greet()
    }
        "#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn slice_string_join_type_checks() {
    infer(
        r#"{
    let items: Slice<string> = ["a", "b", "c"];
    items.join(", ")
    }"#,
    )
    .assert_type_string();
}

#[test]
fn slice_int_join_rejected() {
    let result = infer(
        r#"{
    let nums = [1, 2, 3];
    nums.join(", ")
    }"#,
    );
    assert!(
        !result.errors.is_empty(),
        "Expected type error for join on Slice<int>, but no errors were raised"
    );
}

#[test]
fn none_for_lisette_interface_still_rejected() {
    infer(
        r#"
    interface Display {
      fn show() -> string;
    }

    fn print_it(d: Display) -> string {
      d.show()
    }

    fn main() {
      print_it(None);
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_covariant_return_rejected() {
    infer(
        r#"
interface Maker { fn make() -> Maker }
struct Widget {}
impl Widget { fn make(self) -> Widget { Widget {} } }
fn test() { let _m: Maker = Widget {} }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_generic_covariant_return_rejected() {
    infer(
        r#"
interface Container<T> {
  fn with(val: T) -> Container<T>
  fn get() -> T
}
struct Box<T> { value: T }
impl<T> Box<T> {
  fn with(self, val: T) -> Box<T> { Box { value: val } }
  fn get(self) -> T { self.value }
}
fn test() { let _c: Container<int> = Box { value: 0 } }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_cross_interface_return_rejected() {
    infer(
        r#"
interface Readable { fn read_val() -> string }
interface Source {
  fn name() -> string
  fn reader() -> Readable
}
struct TextReader { content: string }
impl TextReader { fn read_val(self) -> string { self.content } }
struct FileSource { filename: string, data: string }
impl FileSource {
  fn name(self) -> string { self.filename }
  fn reader(self) -> TextReader { TextReader { content: self.data } }
}
fn test() { let _s: Source = FileSource { filename: "f", data: "d" } }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_contravariant_param_rejected() {
    infer(
        r#"
interface Processable {
  fn value() -> int
  fn apply(f: fn(Processable) -> int) -> int
}
struct Data { n: int }
impl Data {
  fn value(self) -> int { self.n }
  fn apply(self, f: fn(Data) -> int) -> int { f(self) }
}
fn test() { let _p: Processable = Data { n: 1 } }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_pointer_receiver_rejected() {
    infer(
        r#"
interface Worker {
  fn name() -> string
  fn work() -> int
}
struct MyWorker { label: string, count: int }
impl MyWorker {
  fn name(self) -> string { self.label }
  fn work(self: Ref<MyWorker>) -> int { self.count }
}
fn test() { let _w: Worker = MyWorker { label: "t", count: 0 } }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_value_bound_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: T) { x.bump() }
fn main() { let c = Counter { n: 0 }; use_bound(c) }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_ref_bound_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: Ref<T>) { x.bump() }
fn main() { let mut c = Counter { n: 0 }; use_bound(&c) }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_value_bound_function_value_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: T) { x.bump() }
fn apply(f: fn(Counter)) { f(Counter { n: 0 }) }
fn main() { apply(use_bound) }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_ref_bound_function_value_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: Ref<T>) { x.bump() }
fn apply(f: fn(Ref<Counter>)) { let mut c = Counter { n: 0 }; f(&c) }
fn main() { apply(use_bound) }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_mixed_value_and_ref_bound_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: T, y: Ref<T>) { x.bump(); y.bump() }
fn main() {
  let c = Counter { n: 0 }
  let mut d = Counter { n: 0 }
  use_bound(c, &d)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_repeated_ref_bound_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: Ref<T>, y: Ref<T>) { x.bump(); y.bump() }
fn main() {
  let mut c = Counter { n: 0 }
  let mut d = Counter { n: 0 }
  use_bound(&c, &d)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn pointer_receiver_through_ref_bound_returning_the_value_rejected() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(x: Ref<T>) -> T { x.bump(); x.* }
fn main() {
  let mut c = Counter { n: 0 }
  let _ = use_bound(&c)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn reference_parameters_keep_the_bound_on_the_type_argument() {
    for (signature, call) in [
        ("slot: Ref<T>", "&c"),
        ("slot: mut Ref<T>", "&c"),
        ("slot: Pointer<T>", "&c"),
        ("slot: BoundedPointer<T>", "&c"),
        ("slot: Slice<Ref<T>>", "[&c]"),
    ] {
        let source = format!(
            r#"
interface Bumper {{ fn bump() }}
struct Counter {{ n: int }}
impl Counter {{ fn bump(self: Ref<Counter>) {{ let _ = self.n }} }}
type Pointer<U> = Ref<U>
type BoundedPointer<U: Bumper> = Ref<U>
fn use_bound<T: Bumper>({signature}) {{ let _ = slot }}
fn main() {{ let mut c = Counter {{ n: 0 }}; use_bound({call}) }}
"#
        );
        infer(&source).assert_infer_code("interface_not_implemented");
    }
}

#[test]
fn bounded_generic_accepts_a_reference_as_its_type_argument() {
    infer(
        r#"
interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self: Ref<Counter>) { let _ = self.n } }
fn use_bound<T: Bumper>(value: T) { value.bump() }
fn invoke<T>(f: fn(T), value: T) { f(value) }
fn main() {
  let c = Counter { n: 0 }
  use_bound(&c)
  use_bound<Ref<Counter>>(&c)
  let f: fn(Ref<Counter>) = use_bound
  f(&c)
  invoke(f, &c)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_bounds_do_not_inherit_methods_through_multiple_references() {
    for body in [
        "show(borrow(borrow(&p)))",
        "show<Ref<Ref<Person>>>(borrow(borrow(&p)))",
        "let f: fn(Ref<Ref<Ref<Person>>>) = show; f(borrow(borrow(&p)))",
    ] {
        let source = format!(
            r#"
interface Speaker {{ fn speak() -> string }}
struct Person {{}}
impl Person {{ fn speak(self: Ref<Person>) -> string {{ "p" }} }}
fn borrow<U>(value: U) -> Ref<U> {{ &value }}
fn show<T: Speaker>(slot: Ref<T>) {{ let _ = slot.speak() }}
fn main() {{ let p = Person {{}}; {body} }}
"#
        );
        infer(&source).assert_infer_code("interface_not_implemented");
    }
}

#[test]
fn reference_parameters_preserve_value_bounds_in_function_bodies() {
    for body in [
        "let value = slot.*; let _ = value.speak()",
        "let _ = consume(slot.*)",
        "let _ = slot.* as Speaker",
        "let _values: Slice<Container<T>> = []",
        "let _value = Container { item: slot.* }",
        "let f: fn(T) -> string = consume; let _ = f(slot.*)",
    ] {
        let source = format!(
            r#"
interface Speaker {{ fn speak() -> string }}
struct Container<U: Speaker> {{ item: U }}
fn consume<U: Speaker>(value: U) -> string {{ value.speak() }}
fn use_bound<T: Speaker>(slot: Ref<T>) {{ {body} }}
"#
        );
        infer(&source).assert_no_errors();
    }
}

#[test]
fn bounded_callback_accepts_an_argument_inferred_after_it() {
    infer(
        r#"
interface Speaker { fn speak() -> string }
struct Loud {}
impl Loud { fn speak(self) -> string { "hi" } }
fn bounded<T: Speaker>(slot: Ref<T>) { let _ = slot.speak() }
fn apply<T>(f: fn(Ref<T>), slot: Ref<T>) { f(slot) }
fn main() { let value = Loud {}; apply(bounded, &value) }
"#,
    )
    .assert_no_errors();
}

#[test]
fn deferred_generic_bound_rejects_an_invalid_callback_argument() {
    infer(
        r#"
interface Speaker { fn speak() -> string }
struct Silent {}
fn bounded<T: Speaker>(slot: Ref<T>) { let _ = slot.speak() }
fn apply<T>(f: fn(Ref<T>), slot: Ref<T>) { f(slot) }
fn main() { let value = Silent {}; apply(bounded, &value) }
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn cast_to_type_alias_to_interface() {
    infer(
        r#"
interface Named {
  fn Name() -> string
}
type MyNamed = Named
struct Dog { name: string }
impl Dog {
  fn Name(self: Dog) -> string { self.name }
}
fn test() -> MyNamed {
  Dog { name: "Rex" } as MyNamed
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn ref_of_type_alias_to_interface_is_rejected() {
    infer(
        r#"
interface Named {
  fn Name() -> string
}
type MyNamed = Named
fn takes_ref(_r: Ref<MyNamed>) {}
"#,
    )
    .assert_infer_code("ref_of_interface");
}

#[test]
fn generic_type_alias_to_generic_interface_substitutes_methods() {
    infer(
        r#"
interface Container<T> {
  fn Get() -> T
}
type MyContainer<T> = Container<T>
struct IntBox { n: int }
impl IntBox {
  fn Get(self: IntBox) -> int { self.n }
}
fn take_int(c: MyContainer<int>) -> int {
  c.Get()
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn distinct_aliases_unify_inside_option() {
    infer(
        r#"
type T1 = int
type T2 = int

fn main() {
  let _: Option<T1> = Some(1 as T2)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn distinct_aliases_unify_inside_nested_option() {
    infer(
        r#"
type T1 = int
type T2 = int

fn make() -> T2 { 1 }

fn main() {
  let _: Option<Option<T1>> = Some(Some(make()))
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn distinct_aliases_unify_inside_map_value() {
    infer(
        r#"
type T1 = int
type T2 = int

fn make() -> T2 { 1 }

fn main() {
  let _: Map<string, T1> = Map.from([("a", make())])
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn aliases_of_different_underlying_types_inside_option_error() {
    infer(
        r#"
type T1 = int
type T2 = string

fn main() {
  let _: Option<T1> = Some("hello" as T2)
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn cast_through_slice_with_alias_arg() {
    infer(
        r#"
type UserId = int

fn main() {
  let _ = [1, 2, 3] as Slice<UserId>
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_through_tuple_with_alias_elements() {
    infer(
        r#"
type T1 = int

fn main() {
  let _ = (1, 2) as (T1, T1)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_alias_destructure() {
    infer(
        r#"
type Pair = (int, string)

fn main() {
  let p: Pair = (1, "x")
  let (a, b) = p
  let _: int = a
  let _: string = b
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_alias_destructure_arity_mismatch() {
    infer(
        r#"
type Pair = (int, int)

fn main() {
  let p: Pair = (1, 2)
  let (a, b, c) = p
}
"#,
    )
    .assert_infer_code("tuple_element_count_mismatch");
}

#[test]
fn cast_through_generic_alias_to_underlying_generic() {
    infer(
        r#"
type MyOpt<T> = Option<T>
type T1 = int

fn main() {
  let _ = Some(1) as MyOpt<T1>
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_through_slice_with_distinct_underlying_alias_rejected() {
    infer(
        r#"
type T2 = string

fn main() {
  let _ = [1] as Slice<T2>
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_to_unknown_accepted() {
    infer(
        r#"
fn main() {
  let n = 1
  let _ = n as Unknown
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_between_newtype_of_string_and_byte_or_rune_slice_accepted() {
    infer(
        r#"
struct Name(string)

fn main() {
  let n = Name("yo")
  let _ = n as Slice<byte>
  let _ = n as Slice<rune>
  let _ = [104 as byte, 105] as Name
  let _ = ['h', 'i'] as Name
  let _ = 'x' as Name
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_between_pointers_with_identical_underlying_base_types_accepted() {
    infer(
        r#"
struct N(int)

fn main() {
  let n = N(1)
  let r = &n as Ref<int>
  let _ = r as Ref<N>
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_between_structs_with_same_fields_accepted() {
    infer(
        r#"
struct P { x: int, pub y: string }
struct Q { x: int, pub y: string }

fn main() {
  let _ = P { x: 1, y: "a" } as Q
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_between_structs_with_different_field_visibility_rejected() {
    infer(
        r#"
struct P { x: int }
struct Q { pub x: int }

fn main() {
  let _ = P { x: 1 } as Q
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_between_structs_with_different_field_names_rejected() {
    infer(
        r#"
struct P { x: int }
struct Q { y: int }

fn main() {
  let _ = P { x: 1 } as Q
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_from_inclusive_to_exclusive_range_rejected() {
    infer(
        r#"
fn main() {
  let _ = (1..=4) as Range<int>
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_from_inclusive_range_reference_to_exclusive_range_reference_rejected() {
    infer(
        r#"
fn main() {
  let r = 1..=4
  let _ = &r as Ref<Range<int>>
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_from_inclusive_range_to_struct_with_same_field_names_rejected() {
    infer(
        r#"
struct Bounds { pub start: int, pub end: int }

fn main() {
  let _ = (1..=4) as Bounds
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_between_serialized_and_plain_struct_with_private_fields_rejected() {
    infer(
        r#"
#[json]
struct A { x: int }
struct B { x: int }

fn main() {
  let _ = A { x: 1 } as B
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_between_serialized_and_plain_tuple_struct_accepted() {
    infer(
        r#"
#[json]
struct A(int, int)
struct B(int, int)

fn main() {
  let _ = A(1, 4) as B
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_from_exclusive_range_to_struct_with_same_field_names_accepted() {
    infer(
        r#"
struct Bounds { pub start: int, pub end: int }

fn main() {
  let _ = (1..4) as Bounds
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_from_slice_to_array_with_same_element_type_accepted() {
    infer(
        r#"
fn main() {
  let s = [1, 2]
  let _ = s as Array<int, 2>
  let _ = s as Ref<Array<int, 2>>
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_from_slice_to_array_with_different_element_type_rejected() {
    infer(
        r#"
fn main() {
  let s = [1, 2]
  let _ = s as Array<int64, 2>
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_from_rune_to_ordered_type_parameter_accepted() {
    infer(
        r#"
fn widen<T: Ordered>(r: rune) -> T {
  r as T
}

fn main() {
  let _: string = widen('a')
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_from_int_to_ordered_type_parameter_rejected() {
    infer(
        r#"
fn widen<T: Ordered>(n: int) -> T {
  n as T
}

fn main() {
  let _: int64 = widen(1)
}
"#,
    )
    .assert_infer_code("invalid_conversion");
}

#[test]
fn cast_from_rune_to_byte_accepted() {
    infer(
        r#"
type MyRune = rune
type MyByte = byte

fn main() {
  let r: rune = 'A'
  let m: MyRune = 'A'
  let _ = r as byte
  let _ = r as uint8
  let _ = m as byte
  let _ = r as MyByte
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cast_of_rune_constant_past_byte_range_rejected() {
    infer(
        r#"
const R = '\u{10FFFF}'

fn main() {
  let _ = '\u{10FFFF}' as byte
  let _ = R as uint8
}
"#,
    )
    .assert_infer_code_count("constant_conversion_overflow", 2);
}

#[test]
fn cast_between_complex_types_accepted() {
    infer(
        r#"
fn main() {
  let c: complex128 = 1.0 + 2.0i
  let d = c as complex64
  let _ = d as complex128
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn assign_to_imported_pub_var_succeeds() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/config"

fn main() {
  config.Threshold = 42
}
"#,
        &[(
            "go:example.com/config",
            r#"
pub var Threshold: int
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn assign_to_aliased_imported_pub_var_succeeds() {
    infer_with_go_typedefs(
        r#"
import c "go:example.com/config"

fn main() {
  c.Threshold = 99
}
"#,
        &[(
            "go:example.com/config",
            r#"
pub var Threshold: int
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn ref_self_method_call_through_imported_pub_var_succeeds() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/metrics"

fn main() {
  let _ = metrics.Counters.Hits.Value()
}
"#,
        &[(
            "go:example.com/metrics",
            r#"
pub struct Counter {
  pub n: int64,
}

impl Counter {
  fn Value(self: Ref<Counter>) -> int64
}

pub struct Counters_struct {
  pub Hits: Counter,
}

pub var Counters: Counters_struct
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn struct_field_forward_references_fn_alias() {
    infer(
        r#"
struct Cmd {
  pub v: Option<Validator>,
}

type Validator = fn(int) -> Result<(), error>

fn check(_x: int) -> Result<(), error> {
  Ok(())
}

fn main() {
  let _c = Cmd { v: Some(check) }
  let _ = _c.v
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn imported_struct_field_forward_references_fn_alias() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/cli"

fn validate(_cmd: Ref<cli.Command>, _args: Slice<string>) -> Result<(), error> {
  Ok(())
}

fn main() {
  let _c = cli.Command { Args: Some(validate) }
  let _ = _c.Args
}
"#,
        &[(
            "go:example.com/cli",
            r#"
pub struct Command {
  pub Args: Option<PositionalArgs>,
}

pub type PositionalArgs = fn(Ref<Command>, Slice<string>) -> Result<(), error>
"#,
        )],
    )
    .assert_no_errors();
}

#[test]
fn imported_tuple_struct_alias_uses_the_underlying_constructor() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "models",
        "models.lis",
        r#"
pub struct Identifier(int)
pub type Id = Identifier
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "models"

fn main() {
  let _id = models.Id(1)
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn struct_field_via_two_alias_hops_to_fn() {
    infer(
        r#"
type Inner = fn(int) -> int
type Outer = Inner

struct Wrap {
  pub f: Option<Outer>,
}

fn dbl(x: int) -> int { x * 2 }

fn main() {
  let _w = Wrap { f: Some(dbl) }
  let _ = _w.f
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn covariance_lifts_ref_return_for_go_interface() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Option<Ref<Widget>>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox { value: ui.Widget }

impl MyBox {
  fn GetWidget(self: Ref<MyBox>) -> Ref<ui.Widget> { &self.value }
}

fn use_it(_: ui.HasWidget) {}

fn main() {
  let b = MyBox { value: ui.Widget { id: 0 } }
  use_it(&b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)]).assert_no_errors();
}

#[test]
fn strict_option_match_satisfies_go_interface() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Option<Ref<Widget>>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox {}

impl MyBox {
  fn GetWidget(self: Ref<MyBox>) -> Option<Ref<ui.Widget>> { None }
}

fn use_it(_: ui.HasWidget) {}

fn main() {
  use_it(&MyBox {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)]).assert_no_errors();
}

#[test]
fn covariance_does_not_apply_to_user_interfaces() {
    infer(
        r#"
    struct Widget { id: int }

    interface HasWidget {
      fn GetWidget() -> Option<Ref<Widget>>;
    }

    struct MyBox { value: Widget }

    impl MyBox {
      fn GetWidget(self: Ref<MyBox>) -> Ref<Widget> { return &self.value; }
    }

    fn use_it(_: HasWidget) {}

    fn main() {
      let b = MyBox { value: Widget { id: 0 } };
      use_it(&b);
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn covariance_excludes_comma_ok_interface_methods() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
}
"#;
    let input = r#"
import "go:example.com/cache"

struct MyCache {}

impl MyCache {
  fn Get(self: Ref<MyCache>, key: string) -> Ref<cache.Session> {
    &cache.Session { key: key }
  }
}

fn use_it(_: cache.Cache) {}

fn main() { use_it(&MyCache {}) }
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn covariance_rejects_reverse_direction() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Ref<Widget>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox {}

impl MyBox {
  fn GetWidget(self: Ref<MyBox>) -> Option<Ref<ui.Widget>> { None }
}

fn use_it(_: ui.HasWidget) {}

fn main() { use_it(&MyBox {}) }
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn covariance_lifts_interface_return_for_go_interface() {
    let typedef = r#"
pub interface Stringer {
  fn String() -> string
}

pub interface Source {
  fn Get() -> Option<Stringer>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyStr {}

impl MyStr {
  fn String(self: Ref<MyStr>) -> string { "" }
}

struct MySource { value: MyStr }

impl MySource {
  fn Get(self: Ref<MySource>) -> ui.Stringer { &self.value }
}

fn use_it(_: ui.Source) {}

fn main() {
  let s = MySource { value: MyStr {} }
  use_it(&s)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)]).assert_no_errors();
}

#[test]
fn strict_option_interface_satisfies_go_interface() {
    let typedef = r#"
pub interface Stringer {
  fn String() -> string
}

pub interface Source {
  fn Get() -> Option<Stringer>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MySource {}

impl MySource {
  fn Get(self: Ref<MySource>) -> Option<ui.Stringer> { None }
}

fn use_it(_: ui.Source) {}

fn main() {
  use_it(&MySource {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)]).assert_no_errors();
}

#[test]
fn value_placeholder_for_forward_reference_resolves() {
    infer(
        r#"{
        struct Holder {
          inner: Later,
        }

        struct Later {
          n: int,
        }

        Holder { inner: Later { n: 1 } }
        }"#,
    )
    .assert_type_struct("Holder");
}

#[test]
fn interface_covariance_rejects_reverse_direction() {
    let typedef = r#"
pub interface Stringer {
  fn String() -> string
}

pub interface Source {
  fn Get() -> Stringer
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MySource {}

impl MySource {
  fn Get(self: Ref<MySource>) -> Option<ui.Stringer> { None }
}

fn use_it(_: ui.Source) {}

fn main() { use_it(&MySource {}) }
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn newtype_division_with_typed_primitive_rejected() {
    infer(
        r#"
struct Meters(int)
fn test(m: Meters) {
  let n: int = 100
  let _x = n / m
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn alias_to_named_primitive_rejects_typed_primitive_in_operator() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

type D = time.Duration

fn test() {
  let x: D = time.Second
  let n: int64 = 2
  let _y = x * n
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn alias_to_named_primitive_rejects_typed_primitive_in_comparison() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

type D = time.Duration

fn test() -> bool {
  let x: D = time.Second
  let n: int64 = 2
  x == n
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn alias_to_named_primitive_with_underlying_value_ok() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/time"

type D = time.Duration

fn test() -> D {
  let x: D = time.Second
  let _ = x == time.Second
  x * time.Second
}
"#,
        &[("go:example.com/time", duration_typedef())],
    )
    .assert_no_errors();
}

#[test]
fn alias_backed_uintptr_named_primitive_rejects_typed_primitive() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() {
  let n = sys.current()
  sys.needs(n)
}
"#,
        &[(
            "go:example.com/sys",
            r#"
type Base = uintptr
pub struct Errno(Base)
pub const EPERM: Errno = 1
pub fn current() -> uintptr
pub fn needs(e: Errno)
"#,
        )],
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn uintptr_backed_named_primitive_adapts_integer_literal() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() {
  let _e: sys.Errno = 1
  let _ = sys.EPERM == 0
  sys.needs(2)
}
"#,
        &[(
            "go:example.com/sys",
            "pub struct Errno(uintptr)\npub const EPERM: Errno = 1\npub fn needs(e: Errno)\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn uintptr_backed_named_primitive_arithmetic_accepted() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() -> sys.Errno {
  sys.EPERM + 1
}
"#,
        &[(
            "go:example.com/sys",
            "pub struct Errno(uintptr)\npub const EPERM: Errno = 1\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn uintptr_backed_named_primitive_ordering_accepted() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/sys"

fn test() -> bool {
  sys.EPERM < 10
}
"#,
        &[(
            "go:example.com/sys",
            "pub struct Errno(uintptr)\npub const EPERM: Errno = 1\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn bare_uintptr_arithmetic_accepted() {
    infer(
        r#"
fn test() {
  let a: uintptr = 5
  let b: uintptr = 3
  let _ = a + b
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn bare_uintptr_ordering_accepted() {
    infer(
        r#"
fn test() {
  let a: uintptr = 5
  let b: uintptr = 3
  let _ = a < b
}
"#,
    )
    .assert_no_errors();
}

fn code_typedef() -> &'static str {
    r#"
pub struct Code(string)
pub const NotFound: Code = "not found"
pub const Timeout: Code = "timeout"
pub fn needs(c: Code)
"#
}

fn infer_code_main(body: &str) -> InferResult {
    infer_with_go_typedefs(
        &format!("import \"go:example.com/status\"\n\nfn test() {{\n{body}\n}}\n"),
        &[("go:example.com/status", code_typedef())],
    )
}

#[test]
fn string_named_primitive_adapts_string_literal() {
    infer_code_main(
        r#"
  let _c: status.Code = "not found"
  let _eq = status.NotFound == "timeout"
  status.needs("timeout")
"#,
    )
    .assert_no_errors();
}

#[test]
fn string_named_primitive_same_type_operators_ok() {
    infer_code_main(
        r#"
  let _eq = status.NotFound == status.Timeout
  let _lt = status.NotFound < status.Timeout
  let _cat: status.Code = status.NotFound + "!"
"#,
    )
    .assert_no_errors();
}

#[test]
fn string_named_primitive_rejects_typed_string_in_assignment() {
    infer_code_main(
        r#"
  let s: string = "x"
  let _c: status.Code = s
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn string_named_primitive_rejects_named_to_string_assignment() {
    infer_code_main(
        r#"
  let _s: string = status.NotFound
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn string_named_primitive_rejects_typed_string_in_comparison() {
    infer_code_main(
        r#"
  let s: string = "x"
  let _eq = status.NotFound == s
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn string_named_primitive_rejects_typed_string_in_concat() {
    infer_code_main(
        r#"
  let s: string = "x"
  let _cat = status.NotFound + s
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn string_named_primitive_cast_escape_hatch() {
    infer_code_main(
        r#"
  let s: string = "x"
  let _to: status.Code = s as status.Code
  let _from: string = status.NotFound as string
"#,
    )
    .assert_no_errors();
}

#[test]
fn composite_newtype_identical_underlying_cast_ok() {
    infer(
        r#"
struct Bytes(Slice<byte>)
struct Mask(Slice<byte>)

fn test(b: Bytes) {
  let _m = b as Mask
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn newtype_struct_rejects_typed_primitive() {
    infer(
        r#"
struct Meters(int)
fn need(_m: Meters) {}
fn test() {
  let n: int = 5
  need(n)
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn newtype_struct_adapts_literal_and_casts() {
    infer(
        r#"
struct Meters(int)
fn need(_m: Meters) {}
fn test() {
  let _m: Meters = 5
  let n: int = 5
  need(n as Meters)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn composite_newtype_transparent_to_unnamed_underlying() {
    infer(
        r#"
struct Bytes(Slice<byte>)
fn test(raw: Slice<byte>) {
  let b: Bytes = raw
  let _back: Slice<byte> = b
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn distinct_composite_newtypes_not_assignable() {
    infer(
        r#"
struct Bytes(Slice<byte>)
struct Mask(Slice<byte>)
fn test(b: Bytes) {
  let _m: Mask = b
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn bool_newtype_adapts_literal_and_logical_ops() {
    infer(
        r#"
struct Flag(bool)
fn test(f: Flag) -> Flag {
  let _g: Flag = true
  let _neg: Flag = !true
  let _eq = f == true
  let _and = f && true
  let _and_neg = f && !true
  !f
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn bool_newtype_rejects_typed_bool() {
    infer(
        r#"
struct Flag(bool)
fn test(f: Flag) -> bool {
  let b: bool = true
  f == b
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn bool_newtype_ordering_rejected() {
    infer(
        r#"
struct Flag(bool)
fn test(f: Flag, g: Flag) -> bool {
  f < g
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn bool_newtype_in_conditions() {
    infer(
        r#"
struct Flag(bool)
fn pick(f: Flag) -> int {
  if f { 1 } else { 0 }
}
fn negated(f: Flag) -> int {
  if !f { 1 } else { 0 }
}
fn loops(start: Flag) {
  let mut f = start
  while f { f = !f }
}
fn guarded(f: Flag, x: int) -> int {
  match x {
    _ if f => 1,
    _ => 0,
  }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn go_const_named_unknown_does_not_shadow_builtin_unknown_type() {
    let typedef = r#"
pub struct Locale(int)

pub const Unknown: Locale = 0

pub var Marshal: fn(Unknown) -> Result<Slice<byte>, error>
pub var Logger: fn(int, int, string, VarArgs<Unknown>) -> ()
"#;
    let input = r#"
import "go:example.com/discord"

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/discord", typedef)]).assert_no_errors();
}

#[test]
fn go_const_named_never_does_not_shadow_builtin_never_type() {
    let typedef = r#"
pub struct Status(int)

pub const Never: Status = 0

pub var Abort: fn() -> Never
"#;
    let input = r#"
import "go:example.com/api"

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/api", typedef)]).assert_no_errors();
}

#[test]
fn go_value_in_type_position_without_shadowed_type_still_errors() {
    let typedef = r#"
pub struct Status(int)

pub const Pending: Status = 0

pub var Read: fn() -> Pending
"#;
    let input = r#"
import "go:example.com/api"

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/api", typedef)])
        .assert_resolve_code("value_in_type_position");
}

#[test]
fn go_local_type_shadowing_prelude_unknown_resolves_locally_before_its_definition() {
    let typedef = r#"
pub struct Holder {
  pub value: Unknown
}

pub struct Unknown {
  pub id: int
}
"#;
    let input = r#"
import "go:example.com/api"

fn read_id(holder: api.Holder) -> int {
  holder.value.id
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/api", typedef)]).assert_no_errors();
}

#[test]
fn embed_bare_builtin_rejected() {
    infer(
        r#"
struct S { embed int }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_alias_to_builtin_rejected() {
    infer(
        r#"
type N = int
struct S { embed N }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_pointer_to_interface_rejected() {
    infer(
        r#"
interface Greeter { fn hello() -> string }
struct S { embed Ref<Greeter> }
fn main() {}
"#,
    )
    .assert_infer_code("ref_of_interface");
}

#[test]
fn embed_nested_ref_rejected() {
    infer(
        r#"
pub struct Base { pub id: int }
struct S { embed Ref<Ref<Base>> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_nested_ref");
}

#[test]
fn embed_pointer_backed_newtype_rejected() {
    infer(
        r#"
pub struct Base { pub id: int }
struct P(Ref<Base>)
struct S { embed P }
fn main() {}
"#,
    )
    .assert_infer_code("embed_pointer_backed_newtype");
}

#[test]
fn embed_option_target_rejected() {
    infer(
        r#"
pub struct Base { pub id: int }
struct S { embed Option<Base> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_option_target");
}

#[test]
fn embed_slice_rejected() {
    infer(
        r#"
struct S { embed Slice<int> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_map_rejected() {
    infer(
        r#"
struct S { embed Map<string, int> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_pointer_to_compound_rejected() {
    infer(
        r#"
struct S { embed Ref<Slice<int>> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_ref_to_pointer_backed_newtype_rejected() {
    infer(
        r#"
pub struct Base { pub id: int }
struct P(Ref<Base>)
struct S { embed Ref<P> }
fn main() {}
"#,
    )
    .assert_infer_code("embed_pointer_backed_newtype");
}

#[test]
fn embed_empty_struct_rejected() {
    infer(
        r#"
struct Empty {}
struct S { embed Empty }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_empty_interface_rejected() {
    infer(
        r#"
interface EmptyI {}
struct S { embed EmptyI }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_local_newtype_rejected() {
    infer(
        r#"
struct Age(int)
impl Age { pub fn bump(self) -> int { 1 } }
struct S { embed Age }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type");
}

#[test]
fn embed_marker_with_only_methods_accepted() {
    infer(
        r#"
struct Marker {}
impl Marker { pub fn mark(self) -> int { 1 } }
struct S { embed Marker }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_interface_empty_through_parent_rejected() {
    infer(
        r#"
interface Empty {}
interface AlsoEmpty { embed Empty }
struct S { embed AlsoEmpty }
fn main() {}
"#,
    )
    .assert_infer_code("embed_no_surface");
}

#[test]
fn embed_multi_field_tuple_struct_rejected() {
    infer(
        r#"
struct Pair(int, int)
struct S { embed Pair }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type");
}

#[test]
fn embed_generic_instantiation_promotes() {
    infer(
        r#"
pub struct Wrapper<T> { pub value: T }
struct S { embed Wrapper<int> }
fn read(s: S) -> int { s.value }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_generic_alias_to_storage_accepted() {
    infer(
        r#"
pub struct Base { pub id: int }
type P<T> = Ref<T>
struct S { embed P<Base> }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_generic_alias_under_ref_accepted() {
    infer(
        r#"
pub struct Base { pub id: int }
type P<T> = T
struct S { embed Ref<P<Base>> }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_imported_generic_named_ref_not_confused_with_wrapper() {
    let typedef = r#"
pub struct Base { pub id: int }
pub struct Ref<T> { pub value: T }
"#;
    let input = r#"
import "go:example.com/ref"
struct S { embed ref.Ref<ref.Base> }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ref", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn generic_embed_promotes_method_to_instantiated_return() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl<T> Box<T> { pub fn get(self) -> T { self.value } }
struct Outer { embed Box<string> }
fn use_it(o: Outer) -> string { o.get() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_embed_method_return_is_the_instantiated_type() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl<T> Box<T> { pub fn get(self) -> T { self.value } }
struct Outer { embed Box<int> }
fn use_it(o: Outer) -> string { o.get() }
fn main() {}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn generic_embedder_promotes_with_flowed_param() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl<T> Box<T> { pub fn get(self) -> T { self.value } }
struct Outer<U> { embed Box<U> }
fn use_it(o: Outer<int>) -> int { o.get() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_embed_promotes_method_of_impl_with_renamed_param() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl<V> Box<V> { pub fn get(self) -> V { self.value } }
struct Outer { embed Box<int> }
fn call(o: Outer) -> int { o.get() }
fn value(o: Outer) -> int {
  let g = o.get
  g()
}
fn through_type(o: Outer) -> int { Outer.get(o) }
fn type_value(o: Outer) -> int {
  let g = Outer.get
  g(o)
}
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn specialized_impl_method_not_promoted_onto_other_instantiation() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl Box<int> { pub fn only_int(self) -> int { 0 } }
struct Outer { embed Box<string> }
fn use_it(o: Outer) -> int { o.only_int() }
fn main() {}
"#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn specialized_impl_method_not_promoted_onto_matching_instantiation() {
    infer(
        r#"
pub struct Box<T> { pub value: T }
impl Box<int> { pub fn only_int(self) -> int { 0 } }
struct Outer { embed Box<int> }
fn use_it(o: Outer) -> int { o.only_int() }
fn main() {}
"#,
    )
    .assert_infer_code("method_not_promoted");
}

#[test]
fn embedded_specialized_impl_method_cannot_satisfy_interface() {
    infer(
        r#"
pub interface OnlyInt { fn only_int() -> int }
pub struct Box<T> { pub value: T }
impl Box<int> { pub fn only_int(self) -> int { self.value } }
struct Outer { embed Box<int> }
fn want(x: OnlyInt) -> int { x.only_int() }
fn main() {
  let o = Outer { Box: Box { value: 1 } }
  let _ = want(o)
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn generic_method_with_extra_type_params_not_promoted() {
    infer(
        r#"
struct Box<T> { value: T }
impl<T> Box<T> { fn mapped<U>(self, f: fn(T) -> U) -> U { f(self.value) } }
struct Outer { embed Box<int> }
fn use_it(o: Outer) -> int { o.mapped(|x| x + 1) }
fn main() {}
"#,
    )
    .assert_infer_code("method_not_promoted");
}

#[test]
fn generic_method_on_nongeneric_embedded_receiver_not_promoted() {
    infer(
        r#"
struct S {}
impl S { fn id<T>(self, x: T) -> T { x } }
struct Outer { embed S }
fn use_it(o: Outer) -> int { o.id(1) }
fn main() {}
"#,
    )
    .assert_infer_code("method_not_promoted");
}

#[test]
fn embed_imported_flat_struct_promotes_method() {
    let typedef = r#"
pub struct NopHandler {}
impl NopHandler { pub fn Handle(self: NopHandler) -> int }
"#;
    let input = r#"
import "go:example.com/handler"
struct Mine { embed handler.NopHandler }
fn use_it(m: Mine) -> int { m.Handle() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/handler", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_flat_struct_promotes_field() {
    let typedef = r#"
pub struct Ref { pub id: int }
impl Ref { pub fn Get(self: Ref) -> int }
"#;
    let input = r#"
import "go:example.com/ref"
struct UsesRef { embed ref.Ref }
fn id_of(u: UsesRef) -> int { u.id }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ref", typedef)]).assert_no_errors();
}

#[test]
fn embed_stdlib_struct_promotes() {
    infer(
        r#"
import "go:image"
struct Marker { embed image.Point }
fn x_of(m: Marker) -> int { m.X }
fn label_of(m: Marker) -> string { m.String() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_imported_hidden_embed_struct_rejected() {
    let typedef = r#"
#[go(hidden_embed)]
pub struct Host { pub X: int }

impl Host {
  fn Secret(self) -> int
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Host }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn hidden_embed_struct_direct_access_preserved() {
    let typedef = r#"
#[go(hidden_embed)]
pub struct Host { pub X: int }

impl Host {
  fn Secret(self) -> int
}
"#;
    let input = r#"
import "go:example.com/lib"
fn read(h: lib.Host) -> int { h.X }
fn call(h: lib.Host) -> int { h.Secret() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn promote_method_through_unexported_embed() {
    let typedef = r#"
#[go(unexported)]
pub type conn
impl conn {
  fn Read(self) -> int
}

pub struct IPConn { embed conn }
"#;
    let input = r#"
import "go:example.com/lib"
fn read(c: lib.IPConn) -> int { c.Read() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_type_with_unexported_embed_promotes() {
    let typedef = r#"
#[go(unexported)]
pub type conn
impl conn {
  fn Read(self) -> int
}

pub struct IPConn { embed conn }
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.IPConn }
fn read(m: Mine) -> int { m.Read() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn name_unexported_imported_type_rejected() {
    let typedef = r#"
#[go(unexported)]
pub type conn
impl conn {
  fn Read(self) -> int
}

pub struct IPConn { embed conn }
"#;
    let input = r#"
import "go:example.com/lib"
fn use_conn(c: lib.conn) -> int { c.Read() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_resolve_code("type_not_found");
}

// A method promoted through an unexported embed sits at its true depth (2 from
// User), so it ties with an equally-deep faithful competitor and gc rejects
// `u.M()` as ambiguous, rather than the unexported one wrongly winning at depth 1.
#[test]
fn promotion_through_unexported_embed_keeps_faithful_depth() {
    let typedef = r#"
#[go(unexported)]
pub type conn
impl conn {
  fn M(self) -> int
}

pub struct IPConn { embed conn }

pub struct Inner {}
impl Inner {
  fn M(self) -> int
}

pub struct Mid { embed Inner }
"#;
    let input = r#"
import "go:example.com/lib"
struct User {
  embed lib.IPConn,
  embed lib.Mid,
}
fn use_m(u: User) -> int { u.M() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("ambiguous_selector");
}

#[test]
fn embed_imported_skipped_exported_embed_rejected() {
    let typedef = r#"
#[go(hidden_embed)]
pub struct Widget {
  // SKIPPED field "Engine": internal-package-ref
  pub X: int,
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Widget }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn embed_imported_alias_keeps_alias_name() {
    let typedef = r#"
pub struct Base { pub X: int }
impl Base { pub fn M(self: Base) -> int }
pub type Alias = Base
pub struct Host {
  embed Alias,
}
"#;
    let input = r#"
import "go:example.com/lib"
fn use_x(h: lib.Host) -> int { h.X }
fn use_m(h: lib.Host) -> int { h.M() }
fn use_a(h: lib.Host) -> lib.Alias { h.Alias }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_alias_rejects_rhs_name() {
    let typedef = r#"
pub struct Base { pub X: int }
pub type Alias = Base
pub struct Host {
  embed Alias,
}
"#;
    let input = r#"
import "go:example.com/lib"
fn bad(h: lib.Host) -> int { h.Base.X }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("member_not_found");
}

#[test]
fn imported_typedef_embed_promotes_on_direct_access() {
    let typedef = r#"
pub struct Inner { pub id: int }
impl Inner { pub fn Get(self: Inner) -> int }
pub struct Wrapper {
  embed Inner,
}
"#;
    let input = r#"
import "go:example.com/wrap"
fn get_id(w: wrap.Wrapper) -> int { w.id }
fn get_via(w: wrap.Wrapper) -> int { w.Get() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wrap", typedef)]).assert_no_errors();
}

#[test]
fn imported_typedef_pointer_embed_promotes_on_direct_access() {
    let typedef = r#"
pub struct Inner { pub id: int }
impl Inner { pub fn Get(self: Inner) -> int }
pub struct Wrapper {
  embed Ref<Inner>,
}
"#;
    let input = r#"
import "go:example.com/wrap"
fn get_id(w: wrap.Wrapper) -> int { w.id }
fn get_via(w: wrap.Wrapper) -> int { w.Get() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wrap", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_nested_faithful_struct_promotes() {
    let typedef = r#"
pub struct Inner { pub id: int }
impl Inner { pub fn Get(self: Inner) -> int }
pub struct Wrapper {
  embed Inner,
}
"#;
    let input = r#"
import "go:example.com/wrap"
struct Mine { embed wrap.Wrapper }
fn use_id(m: Mine) -> int { m.id }
fn use_get(m: Mine) -> int { m.Get() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wrap", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_nested_hidden_embed_in_graph_rejected() {
    let typedef = r#"
#[go(hidden_embed)]
pub struct Inner { pub id: int }
impl Inner { pub fn Secret(self) -> int }
pub struct Wrapper {
  embed Inner,
}
"#;
    let input = r#"
import "go:example.com/wrap"
struct Mine { embed wrap.Wrapper }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wrap", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn embed_imported_interface_promotes() {
    let typedef = r#"
pub interface Reader {
  fn Read() -> int
}
"#;
    let input = r#"
import "go:example.com/io"
struct Mine { embed io.Reader }
fn read_it(m: Mine) -> int { m.Read() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/io", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_newtype_promotes() {
    let typedef = r#"
pub struct Count(int)
impl Count { pub fn Value(self: Count) -> int }
"#;
    let input = r#"
import "go:example.com/metric"
struct Mine { embed metric.Count }
fn value_of(m: Mine) -> int { m.Value() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/metric", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_newtype_without_methods_rejected() {
    let typedef = r#"
pub struct Empty(int)
"#;
    let input = r#"
import "go:example.com/metric"
struct Mine { embed metric.Empty }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/metric", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn embed_imported_opaque_method_bearing_admitted() {
    let typedef = r#"
pub type Mutex

impl Mutex {
  fn Lock(self: Ref<Mutex>) -> int
}
"#;
    let input = r#"
import "go:example.com/sync"
struct Guarded { embed sync.Mutex }
fn lock_it(g: Ref<Guarded>) -> int { g.Lock() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/sync", typedef)]).assert_no_errors();
}

#[test]
fn embed_imported_opaque_hidden_embed_rejected() {
    let typedef = r#"
#[go(hidden_embed)]
pub type IPConn

impl IPConn {
  fn Read(self: Ref<IPConn>) -> int
}
"#;
    let input = r#"
import "go:example.com/net"
struct Mine { embed net.IPConn }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/net", typedef)])
        .assert_infer_code("embed_imported_target");
}

#[test]
fn embed_imported_nested_through_opaque_leaf_admitted() {
    let typedef = r#"
pub type Leaf

impl Leaf {
  fn Ping(self: Ref<Leaf>) -> int
}

pub struct Wrapper {
  embed Leaf,
}
"#;
    let input = r#"
import "go:example.com/wrap"
struct Mine { embed wrap.Wrapper }
fn use_ping(m: Ref<Mine>) -> int { m.Ping() }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wrap", typedef)]).assert_no_errors();
}

#[test]
fn embed_stdlib_opaque_mixin_and_unexported_embed_admitted() {
    infer(
        r#"
import "go:strings"
struct WithBuilder { embed strings.Builder }
fn main() {}
"#,
    )
    .assert_no_errors();

    infer(
        r#"
import "go:net"
struct WithConn { embed net.IPConn }
fn main() {}
"#,
    )
    .assert_no_errors();

    infer(
        r#"
import "go:reflect"
struct BadEmbed { embed reflect.Value }
fn main() {}
"#,
    )
    .assert_infer_code("embed_imported_target");
}

#[test]
fn go_partially_hidden_struct_autofill_admitted() {
    let typedef = r#"
#[go(hidden_fields)]
pub struct Command {
  pub Use: string,
  pub Short: string,
}
"#;
    let input = r#"
import "go:example.com/cli"
fn make_command(use: string) -> cli.Command {
  cli.Command { Use: use, .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cli", typedef)]).assert_no_errors();
}

#[test]
fn go_stdlib_zero_unsafe_struct_literal_rejected() {
    infer(
        r#"
import "go:encoding/csv"

fn test() {
  let mut w = csv.Writer { Comma: ',', .. }
  let _ = w.Write(["a", "b"])
}
"#,
    )
    .assert_infer_code("hidden_state_no_zero");
}

#[test]
fn go_zero_unsafe_struct_literal_rejected() {
    let typedef = r#"
#[go(hidden_fields)]
#[go(zero_unsafe)]
pub struct Broken {
  pub Name: string,
}
"#;
    let input = r#"
import "go:example.com/res"
fn make_broken() -> res.Broken {
  res.Broken { Name: "x", .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/res", typedef)])
        .assert_infer_code("hidden_state_no_zero");
}

#[test]
fn go_zero_unsafe_field_blocks_wrapper_autofill() {
    let typedef = r#"
#[go(hidden_fields)]
#[go(zero_unsafe)]
pub struct Broken {
  pub Name: string,
}
"#;
    let input = r#"
import "go:example.com/res"
struct Wrapper { b: res.Broken }
fn make_wrapper() -> Wrapper {
  Wrapper { .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/res", typedef)])
        .assert_infer_code("field_no_zero");
}

#[test]
fn go_struct_with_unexported_embed_autofill_admitted() {
    let typedef = r#"
#[go(unexported)]
pub type inner

pub struct Outer {
  embed inner,
  pub Name: string,
}
"#;
    let input = r#"
import "go:example.com/lib"
fn make_outer() -> lib.Outer {
  lib.Outer { Name: "x", .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn go_struct_with_only_hidden_embed_needs_curation() {
    let typedef = r#"
#[go(unexported)]
pub type inner

pub struct Handle {
  embed inner,
}
"#;
    let input = r#"
import "go:example.com/lib"
fn make_handle() -> lib.Handle {
  lib.Handle { .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("hidden_state_no_zero");
}

#[test]
fn go_struct_with_only_hidden_embed_admitted_when_zero_safe() {
    let typedef = r#"
#[go(unexported)]
pub type inner

#[go(zero_safe)]
pub struct Handle {
  embed inner,
}
"#;
    let input = r#"
import "go:example.com/lib"
fn make_handle() -> lib.Handle {
  lib.Handle { .. }
}
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_comma_ok_interface_via_promoted_method_adapted() {
    let typedef = r#"
pub interface Lookup {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}

pub struct Base {
  pub X: int,
}
impl Base {
  fn Get(self: Base) -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Base }
fn as_lookup(m: Mine) -> lib.Lookup { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_comma_ok_interface_via_declared_method_ok() {
    let typedef = r#"
pub interface Lookup {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { pub x: int }
impl Mine { fn Get(self: Mine) -> Option<int> { Some(self.x) } }
fn as_lookup(m: Mine) -> lib.Lookup { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_comma_ok_interface_via_promoted_comma_ok_method_ok() {
    let typedef = r#"
pub interface Lookup {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}

pub struct Base {}
impl Base {
  #[go(comma_ok)]
  fn Get(self: Base) -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Base }
fn as_lookup(m: Mine) -> lib.Lookup { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_comma_ok_interface_via_imported_declared_method_rejected() {
    let typedef = r#"
pub interface Lookup {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}

pub struct Base {}
impl Base {
  fn Get(self: Base) -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
fn as_lookup(b: lib.Base) -> lib.Lookup { b }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("comma_ok_abi_mismatch");
}

#[test]
fn satisfy_comma_ok_interface_inverse_plain_target_rejected() {
    let typedef = r#"
pub interface Lookup {
  fn Get() -> Option<int>
}

pub struct Base {}
impl Base {
  #[go(comma_ok)]
  fn Get(self: Base) -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
fn as_lookup(b: lib.Base) -> lib.Lookup { b }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("comma_ok_abi_mismatch");
}

#[test]
fn satisfy_comma_ok_interface_via_promoted_inherited_method_ok() {
    let typedef = r#"
pub interface Parent {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}

pub interface Child { embed Parent }

pub interface Target {
  #[go(comma_ok)]
  fn Get() -> Option<int>
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Child }
fn as_target(m: Mine) -> lib.Target { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_sealed_interface_via_plain_impl_rejected() {
    let typedef = r#"
pub interface Sealed {
  fn Do() -> int
  #[go(unexported)]
  fn private()
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine {}
impl Mine {
  fn Do(self: Mine) -> int { 0 }
}
fn as_sealed(m: Mine) -> lib.Sealed { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("sealed_interface");
}

#[test]
fn satisfy_sealed_interface_via_embed_ok() {
    let typedef = r#"
pub interface Sealed {
  fn Do() -> int
  #[go(unexported)]
  fn private()
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Sealed }
fn as_sealed(m: Mine) -> lib.Sealed { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_sealed_interface_via_embedded_implementer_ok() {
    let typedef = r#"
pub interface Sealed {
  fn Do() -> int
  #[go(unexported)]
  fn private()
}

pub type SealedImpl
impl SealedImpl {
  fn Do(self) -> int
  #[go(unexported)]
  fn private(self)
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.SealedImpl }
fn as_sealed(m: Mine) -> lib.Sealed { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_sealed_interface_via_matching_identity_ok() {
    let typedef = r#"
pub interface Sealed {
  fn Do() -> int
  #[go(unexported, "lib.private(int)")]
  fn private()
}

pub type Impl
impl Impl {
  fn Do(self) -> int
  #[go(unexported, "lib.private(int)")]
  fn private(self)
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Impl }
fn as_sealed(m: Mine) -> lib.Sealed { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn satisfy_sealed_interface_via_mismatched_signature_rejected() {
    let typedef = r#"
pub interface Sealed {
  fn Do() -> int
  #[go(unexported, "lib.private(int)")]
  fn private()
}

pub type Impl
impl Impl {
  fn Do(self) -> int
  #[go(unexported, "lib.private()")]
  fn private(self)
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine { embed lib.Impl }
fn as_sealed(m: Mine) -> lib.Sealed { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("sealed_interface");
}

#[test]
fn satisfy_internal_type_sealed_interface_via_go_implementer_ok() {
    let lib = r#"
pub interface Content {
  #[go(unexported, "AttachContent(*example.com/lib/internal/surface.Conn)")]
  fn AttachContent()
  fn Title() -> string
}
pub fn Show(c: Option<Content>)
"#;
    let ui = r#"
pub fn New() -> mut Ref<View>
pub type View
impl View {
  #[go(unexported, "AttachContent(*example.com/lib/internal/surface.Conn)")]
  fn AttachContent(self: mut Ref<View>)
  fn Title(self: Ref<View>) -> string
}
"#;
    let input = r#"
import "go:example.com/lib"
import "go:example.com/lib/ui"
fn main() {
  let content: lib.Content = ui.New()
  lib.Show(Some(content))
}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", lib), ("go:example.com/lib/ui", ui)],
    )
    .assert_no_errors();
}

#[test]
fn satisfy_internal_type_sealed_interface_via_plain_impl_rejected() {
    let typedef = r#"
pub interface Content {
  #[go(unexported, "AttachContent(*example.com/lib/internal/surface.Conn)")]
  fn AttachContent()
  fn Title() -> string
}
"#;
    let input = r#"
import "go:example.com/lib"
struct Mine {}
impl Mine {
  fn AttachContent(self) {}
  fn Title(self) -> string { "" }
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("sealed_interface");
}

const INTERNAL_TYPE_SEALED_TYPEDEF: &str = r#"
pub interface Content {
  #[go(unexported, "AttachContent(*example.com/lib/internal/surface.Conn)")]
  fn AttachContent()
  fn Title() -> string
}

pub type View
impl View {
  #[go(unexported, "AttachContent(*example.com/lib/internal/surface.Conn)")]
  fn AttachContent(self: mut Ref<View>)
  fn Title(self: Ref<View>) -> string
}

pub interface Base {
  fn AttachContent()
}

pub interface Other {
  embed Base
}

pub type Spelled
impl Spelled {
  fn Attach_Content(self: Ref<Spelled>)
}
"#;

#[test]
fn satisfy_internal_type_sealed_interface_via_embedded_implementer_ok() {
    let input = r#"
import "go:example.com/lib"
struct Mine { embed mut Ref<lib.View> }
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_no_errors();
}

#[test]
fn internal_type_seal_shadowed_by_own_method_rejected() {
    let input = r#"
import "go:example.com/lib"
struct Mine { embed mut Ref<lib.View> }
impl Mine {
  pub fn attach_content(self) {}
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_infer_code("sealed_interface");
}

#[test]
fn internal_type_seal_shadowed_by_own_field_rejected() {
    let input = r#"
import "go:example.com/lib"
struct Mine {
  embed mut Ref<lib.View>,
  pub attach_content: int,
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_infer_code("sealed_interface");
}

#[test]
fn internal_type_seal_shadowed_by_inherited_interface_method_rejected() {
    let input = r#"
import "go:example.com/lib"
struct Mine {
  embed mut Ref<lib.View>,
  embed lib.Other,
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_infer_code("sealed_interface");
}

#[test]
fn internal_type_seal_not_shadowed_by_free_function_method_ok() {
    let input = r#"
import "go:example.com/lib"
struct Mine { embed mut Ref<lib.View> }
impl Mine {
  pub fn attach_content<T>(self, x: T) {}
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_no_errors();
}

#[test]
fn internal_type_seal_not_shadowed_by_underscored_go_method_ok() {
    let input = r#"
import "go:example.com/lib"
struct Mine {
  embed mut Ref<lib.View>,
  embed lib.Spelled,
}
fn as_content(m: Mine) -> lib.Content { m }
fn main() {}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/lib", INTERNAL_TYPE_SEALED_TYPEDEF)],
    )
    .assert_no_errors();
}

#[test]
fn embed_local_enum_rejected() {
    infer(
        r#"
enum E { A }
impl E { pub fn mark(self) -> int { 1 } }
struct S { embed E }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type");
}

#[test]
fn embed_defined_type_over_struct_rejected() {
    infer(
        r#"
struct Base { x: int }
struct P(Base)
struct S { embed P }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type");
}

#[test]
fn embed_defined_type_over_interface_rejected() {
    infer(
        r#"
interface I { fn m() -> int }
struct P(I)
struct S { embed P }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type");
}

#[test]
fn embed_recursive_newtype_rejected() {
    infer(
        r#"
struct A(B)
struct B(A)
struct S { embed A }
fn main() {}
"#,
    )
    .assert_infer_code("embed_defined_type")
    .assert_infer_code("recursive_type");
}

#[test]
fn embed_qualified_prelude_ref_names_target() {
    infer(
        r#"
pub struct Base { pub id: int }
struct S { embed prelude.Ref<Base> }
fn read(s: S) -> Ref<Base> { s.Base }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_display_only_type_accepted() {
    infer(
        r#"
#[display]
struct Marker {}
struct S { embed Marker }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_of_public_type_is_accessible_across_packages() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub struct Base { pub id: int }
pub struct Outer { embed Base }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "types"
fn main() {
  let o = types.Outer { Base: types.Base { id: 1 } }
  let _ = o.Base
}
"#,
    );
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn embed_of_private_type_not_accessible_across_packages() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "types",
        "lib.lis",
        r#"
struct Base { pub id: int }
pub struct Outer { embed Base }
pub fn make() -> Outer { Outer { Base: Base { id: 1 } } }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "types"
fn main() {
  let o = types.make()
  let _ = o.Base
}
"#,
    );
    infer_package("main", fs).assert_resolve_code("private_field_access");
}

#[test]
fn promoted_member_resolves_across_packages() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
pub struct Outer { embed Base }
pub fn make() -> Outer { Outer { Base: Base { id: 1 } } }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "types"
fn main() {
  let o = types.make()
  let _ = o.describe()
  let _ = o.id
}
"#,
    );
    infer_package("main", fs).assert_no_errors();
}

#[test]
fn embed_value_struct_accepted() {
    infer(
        r#"
pub struct Base { pub id: int }
struct S { embed Base }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_transparent_alias_to_ref_accepted() {
    infer(
        r#"
pub struct Base { pub id: int }
type P = Ref<Base>
struct S { embed P }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_field_named_embed_still_parses() {
    infer(
        r#"
struct S { embed: int }
fn main() {
  let _ = S { embed: 1 }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_embed_keyword_alias_satisfies() {
    infer(
        r#"
pub interface Reader { fn read() -> int }
pub interface ReadWriter { embed Reader }
struct File { name: string }
impl File { pub fn read(self) -> int { 0 } }
fn use_rw(rw: ReadWriter) -> int { rw.read() }
fn main() {
  let _ = use_rw(File { name: "x" })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_method_resolves_through_value_embed() {
    infer(
        r#"
struct Base { pub id: int }
impl Base { fn describe(self) -> string { "b" } }
struct Outer { embed Base }
fn use_it(o: Outer) -> string { o.describe() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_method_expression_resolves() {
    infer(
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
struct Outer { embed Base }
fn use_it(o: Outer) -> string {
  let f = Outer.describe
  f(o)
}
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_private_method_expression_is_rejected() {
    infer(
        r#"
struct Base { pub id: int }
impl Base { fn describe(self) -> string { "b" } }
struct Outer { embed Base }
fn use_it() {
  let _ = Outer.describe
}
fn main() {}
"#,
    )
    .assert_infer_code("private_method_expression");
}

#[test]
fn cross_package_promoted_private_method_expression_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Base { pub id: int }
impl Base { fn secret(self) -> string { "s" } }
pub struct Outer { embed Base }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "lib"

fn use_it() {
  let _ = lib.Outer.secret
}
"#,
    );

    infer_package("main", fs).assert_resolve_code("private_method_access");
}

#[test]
fn cross_package_promoted_public_method_expression_resolves() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
pub struct Outer { embed Base }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "lib"

fn use_it(o: lib.Outer) -> string {
  let f = lib.Outer.describe
  f(o)
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn own_method_expression_still_resolves() {
    infer(
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
fn use_it(b: Base) -> string {
  let f = Base.describe
  f(b)
}
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_field_resolves_through_value_embed() {
    infer(
        r#"
struct Base { pub id: int }
struct Outer { embed Base, pub tag: string }
fn read_id(o: Outer) -> int { o.id }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_member_resolves_two_levels_deep() {
    infer(
        r#"
struct Leaf { pub value: int }
impl Leaf { fn shout(self) -> string { "x" } }
struct Mid { embed Leaf }
struct Top { embed Mid }
fn use_it(t: Top) -> string { t.shout() }
fn read(t: Top) -> int { t.value }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn own_method_shadows_promoted() {
    infer(
        r#"
struct Base { pub id: int }
impl Base { fn name(self) -> string { "base" } }
struct Outer { embed Base }
impl Outer { fn name(self) -> string { "outer" } }
fn use_it(o: Outer) -> string { o.name() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn diamond_promotion_is_ambiguous() {
    infer(
        r#"
struct A { pub x: int }
impl A { fn m(self) -> string { "a" } }
struct B { embed A }
struct C { embed A }
struct D { embed B, embed C }
fn use_it(d: D) -> string { d.m() }
fn main() {}
"#,
    )
    .assert_infer_code("ambiguous_selector");
}

#[test]
fn ambiguous_field_and_method_collision() {
    infer(
        r#"
struct A { pub x: int }
struct B {}
impl B { fn x(self) -> string { "b" } }
struct Outer { embed A, embed B }
fn use_it(o: Outer) -> int { o.x }
fn main() {}
"#,
    )
    .assert_infer_code("ambiguous_selector");
}

#[test]
fn value_embed_satisfies_interface_via_promotion() {
    infer(
        r#"
pub interface Speaker { fn speak() -> string }
struct Base {}
impl Base { pub fn speak(self) -> string { "hi" } }
struct Outer { embed Base }
fn take(s: Speaker) -> string { s.speak() }
fn main() {
  let _ = take(Outer { Base: Base {} })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn pointer_embed_promotes_pointer_receiver_method_as_value_callable() {
    infer(
        r#"
pub interface Bumper { fn bump() -> int }
struct Counter { pub n: int }
impl Counter { pub fn bump(self: Ref<Counter>) -> int { self.n } }
struct Holder { embed Ref<Counter> }
fn take(b: Bumper) -> int { b.bump() }
fn main() {
  let _ = take(Holder { Counter: &Counter { n: 0 } })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_method_through_alias_to_ref_embed() {
    infer(
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
type P = Ref<Base>
struct S { embed P }
fn use_it(s: S) -> string { s.describe() }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_local_method_conflicts_with_parent() {
    infer(
        r#"
interface P { fn m() -> string }
interface Q {
  embed P
  fn m() -> int
}
fn main() {}
"#,
    )
    .assert_infer_code("interface_method_conflict");
}

#[test]
fn ambiguous_selector_through_ref_receiver() {
    infer(
        r#"
struct A { pub x: int }
impl A { fn m(self) -> string { "a" } }
struct B { embed A }
struct C { embed A }
struct D { embed B, embed C }
fn f(r: Ref<D>) -> string { r.m() }
fn main() {}
"#,
    )
    .assert_infer_code("ambiguous_selector");
}

#[test]
fn generic_own_method_through_embedder_keeps_receiver_return_link() {
    infer(
        r#"
struct Base { pub id: int }
struct Outer<T> { embed Base, pub value: T }
impl<T> Outer<T> { fn get(self) -> T { self.value } }
fn f() -> int {
  let o = Outer { Base: Base { id: 1 }, value: "s" }
  o.get()
}
fn main() {}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn promoted_method_on_distinct_generic_instantiations() {
    infer(
        r#"
struct Base { pub id: int }
impl Base { fn describe(self) -> string { "b" } }
struct Outer<T> { embed Base, pub value: T }
fn main() {
  let oi = Outer { Base: Base { id: 1 }, value: 1 }
  let os = Outer { Base: Base { id: 1 }, value: "s" }
  let _ = oi.describe()
  let _ = os.describe()
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn interface_diamond_matching_type_args_is_fine() {
    infer(
        r#"
interface Base<T> { fn get() -> T }
interface Left { embed Base<int> }
interface Right { embed Base<int> }
interface Q {
  embed Left
  embed Right
}
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_member_through_alias_to_embedder() {
    infer(
        r#"
pub struct Base { pub id: int }
impl Base { pub fn describe(self) -> string { "b" } }
struct Outer { embed Base, pub tag: string }
type A = Outer
fn promoted_method(a: A) -> string { a.describe() }
fn promoted_field(a: A) -> int { a.id }
fn main() {}
"#,
    )
    .assert_no_errors();
}

#[test]
fn cross_package_promoted_private_method_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "types",
        "lib.lis",
        r#"
struct Base { pub id: int }
impl Base { fn secret(self) -> int { 1 } }
pub struct Outer { embed Base }
pub fn make() -> Outer { Outer { Base: Base { id: 1 } } }
"#,
    );
    fs.add_file(
        "main",
        "main.lis",
        r#"
import "types"
fn main() {
  let o = types.make()
  let _ = o.secret()
}
"#,
    );
    infer_package("main", fs).assert_resolve_code("private_method_access");
}

#[test]
fn value_embed_of_pointer_receiver_method_does_not_satisfy_by_value() {
    // The promoted `bump` keeps its pointer receiver, so a value `Holder` is not
    // in the interface's value method set; only `Ref<Holder>` satisfies.
    infer(
        r#"
pub interface Bumper { fn bump() -> int }
struct Counter { pub n: int }
impl Counter { pub fn bump(self: Ref<Counter>) -> int { self.n } }
struct Holder { embed Counter }
fn take(b: Bumper) -> int { b.bump() }
fn main() {
  let _ = take(Holder { Counter: Counter { n: 0 } })
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn go_prelude_named_type_does_not_shadow_prelude() {
    let typedef = r#"
pub fn TakeField(f: VarArgs<Field>)

pub interface Field {
  fn Update() -> Result<(), error>
  fn WithWidth(n: int) -> Option<Field>
}

pub struct Input {}

impl Input {
  fn Update(self: Ref<Input>) -> Result<(), error>
  fn WithWidth(self: Ref<Input>, w: int) -> Field
}

pub struct Option<T: Comparable> { pub Key: string, pub Value: T }

pub fn NewOption<T: Comparable>(key: string, value: T) -> sample.Option<T>

impl<T: Comparable> sample.Option<T> {
  fn Selected(self, selected: bool) -> sample.Option<T>
}
"#;
    let input = r#"
import "go:example.com/sample"

fn main() {
  let input = sample.Input {}
  sample.TakeField(&input)

  let opt = sample.NewOption("k", 1)
  let _ = opt.Selected(true)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/sample", typedef)]).assert_no_errors();
}

#[test]
fn go_qualified_imported_option_resolves_to_import() {
    let optlib = r#"
pub struct Option<T> { pub held: T }

pub fn wrap<T>(value: T) -> optlib.Option<T>
"#;
    let input = r#"
import "go:example.com/optlib"

fn main() {
  let imported = optlib.wrap(1)
  let _ = imported.held

  let native: Option<int> = Some(2)
  let _ = native.unwrap_or(0)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/optlib", optlib)]).assert_no_errors();
}

#[test]
fn go_self_qualified_option_coexists_with_import() {
    let dep = r#"
pub struct Thing { pub n: int }
"#;
    let app = r#"
import "go:example.com/dep"

pub struct Option<T> { pub held: T }

pub fn keep<T>(value: T) -> app.Option<T>

pub fn maybe() -> Option<dep.Thing>
"#;
    let input = r#"
import "go:example.com/app"

fn main() {
  let local = app.keep(1)
  let _ = local.held

  if let Some(thing) = app.maybe() {
    let _ = thing.n
  }
}
"#;
    infer_with_go_typedefs(
        input,
        &[("go:example.com/dep", dep), ("go:example.com/app", app)],
    )
    .assert_no_errors();
}

#[test]
fn go_self_qualified_array_type_coexists_with_builtin() {
    let pgtype = r#"
pub struct Array<T> {
  pub Elements: Slice<T>,
  pub Valid: bool,
}

pub struct Holder {
  pub Ints: pgtype.Array<int>,
  pub Digest: Array<byte, 16>,
}

pub fn MakeArray<T>(seed: T) -> pgtype.Array<T>

pub fn Digest() -> Array<byte, 16>

impl<T> pgtype.Array<T> {
  fn Len(self) -> int
}
"#;
    let input = r#"
import "go:example.com/pgtype"

fn main(h: pgtype.Holder) {
  let arr = pgtype.MakeArray(1)
  let _ = arr.Len()
  let _ = h.Ints
  let _ = h.Digest
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/pgtype", pgtype)]).assert_no_errors();
}

#[test]
fn go_self_qualified_map_type_coexists_with_builtin() {
    let ordered = r#"
pub struct Map<K: Comparable, V> {
  pub Keys: Slice<K>,
  pub Values: Slice<V>,
}

pub struct Holder {
  pub Index: ordered.Map<string, int>,
  pub Counts: Map<string, int>,
}

impl<K: Comparable, V> ordered.Map<K, V> {
  fn Len(self) -> int
}
"#;
    let input = r#"
import "go:example.com/ordered"

fn main(h: ordered.Holder) {
  let _ = h.Index.Len()
  let _ = h.Index.Keys
  let counts: Map<string, int> = h.Counts
  let _ = counts["a"]
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ordered", ordered)]).assert_no_errors();
}

const INCOMPARABLE_TYPEDEF: &str = r#"
#[go(hidden_fields)]
#[go(incomparable)]
pub struct Buffer {
  pub Size: int,
}

#[go(incomparable)]
pub type Handle

#[go(hidden_fields)]
pub struct Point {
  pub X: int,
}

#[go(hidden_fields)]
#[go(comparable_if, "T")]
pub struct Box<T> {
  pub Label: string,
}

#[go(comparable_if, "T")]
pub type Cell<T>

pub type BufferAlias = Buffer

#[go(unexported)]
#[go(incomparable)]
pub type hidden

pub struct Public {
  embed mut hidden,
}
"#;

#[test]
fn go_incomparable_struct_rejects_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Buffer, b: buf.Buffer) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_incomparable_opaque_type_rejects_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Handle, b: buf.Handle) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_incomparable_struct_field_rejects_equality() {
    let input = r#"
import "go:example.com/buf"

struct Pair {
  left: buf.Buffer,
}

fn main(a: Pair, b: Pair) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_incomparable_struct_fails_comparable_bound() {
    let input = r#"
import "go:example.com/buf"

fn same<T: Comparable>(a: T, b: T) -> bool {
  a == b
}

fn main(a: buf.Buffer, b: buf.Buffer) -> bool {
  same(a, b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("not_comparable_bound");
}

const CONSTRAINT_TYPEDEF: &str = r#"
#[go(constraint)]
pub interface Key {
  fn Hash() -> uint64
}

#[go(constraint)]
pub type Number

pub type KeyAlias = Key

#[go(constraint)]
pub struct ErrorKey(error)
"#;

#[test]
fn go_constraint_interface_rejected_as_value_type() {
    let input = r#"
import "go:example.com/keys"

fn first(values: Slice<keys.Key>) -> Option<keys.Key> {
  values.get(0)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/keys", CONSTRAINT_TYPEDEF)])
        .assert_infer_code_count("bound_only_in_value_position", 2);
}

#[test]
fn go_constraint_without_methods_rejected_as_value_type() {
    let input = r#"
import "go:example.com/keys"

fn total(value: keys.Number) {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/keys", CONSTRAINT_TYPEDEF)])
        .assert_infer_code("bound_only_in_value_position");
}

#[test]
fn go_constraint_alias_and_newtype_rejected_as_value_types() {
    let input = r#"
import "go:example.com/keys"

fn check(alias: keys.KeyAlias, error_key: keys.ErrorKey) {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/keys", CONSTRAINT_TYPEDEF)])
        .assert_infer_code_count("bound_only_in_value_position", 2);
}

#[test]
fn go_constraint_alias_allowed_in_typedef() {
    let typedef = r#"
import "go:cmp"

pub type Ordered = cmp.Ordered

pub fn Count() -> int
"#;
    let input = r#"
import "go:example.com/sorting"

fn smallest<T: sorting.Ordered>(a: T, b: T) -> T {
  if a < b { a } else { b }
}

fn main() {
  let _ = sorting.Count()
  let _ = smallest(1, 2)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/sorting", typedef)]).assert_no_errors();
}

#[test]
fn go_constraint_alias_rejected_as_value_type() {
    let typedef = r#"
import "go:cmp"

pub type Ordered = cmp.Ordered
"#;
    let input = r#"
import "go:example.com/sorting"

fn first(value: sorting.Ordered) {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/sorting", typedef)])
        .assert_infer_code("bound_only_in_value_position");
}

#[test]
fn go_constraint_interface_allowed_as_bound() {
    let input = r#"
import "go:example.com/keys"

fn digest<T: keys.Key>(key: T) -> uint64 {
  key.Hash()
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/keys", CONSTRAINT_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn go_incomparable_alias_and_opaque_embed_reject_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.BufferAlias, b: buf.BufferAlias, index: Map<buf.Public, int>) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code_count("type_mismatch", 1)
        .assert_infer_code_count("non_comparable_map_key", 1);
}

#[test]
fn go_struct_with_comparable_hidden_fields_allows_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Point, b: buf.Point) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn go_generic_struct_with_comparable_argument_allows_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Box<int>, b: buf.Box<int>, c: buf.Cell<string>, d: buf.Cell<string>) -> bool {
  a == b && c == d
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn go_generic_struct_with_incomparable_argument_rejects_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Box<Slice<int>>, b: buf.Box<Slice<int>>) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_generic_opaque_type_with_incomparable_argument_rejects_equality() {
    let input = r#"
import "go:example.com/buf"

fn main(a: buf.Cell<Map<string, int>>, b: buf.Cell<Map<string, int>>) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_generic_struct_with_incomparable_argument_fails_comparable_bound() {
    let input = r#"
import "go:example.com/buf"

fn same<T: Comparable>(a: T, b: T) -> bool {
  a == b
}

fn main(a: buf.Box<Slice<int>>, b: buf.Box<Slice<int>>) -> bool {
  same(a, b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/buf", INCOMPARABLE_TYPEDEF)])
        .assert_infer_code("not_comparable_bound");
}

#[test]
fn go_generic_struct_checks_argument_past_sixteen_parameters() {
    let typedef = r#"
#[go(hidden_fields)]
#[go(comparable_if, "R")]
pub struct Wide<A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R> {
  pub Label: string,
}
"#;
    let input = r#"
import "go:example.com/wide"

fn main(a: wide.Wide<int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, Slice<int>>, b: wide.Wide<int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, Slice<int>>) -> bool {
  a == b
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/wide", typedef)])
        .assert_infer_code("type_mismatch");
}

#[test]
fn go_self_qualified_nongeneric_array_type_resolves() {
    let goty = r#"
pub type Array

impl goty.Array {
  fn Len(self: Ref<goty.Array>) -> int64
}

pub fn NewArray() -> Ref<goty.Array>
"#;
    let input = r#"
import "go:example.com/goty"

fn main() {
  let a = goty.NewArray()
  let _ = a.Len()
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/goty", goty)]).assert_no_errors();
}

#[test]
fn go_bare_array_reference_binds_to_fixed_size_builtin() {
    let typedef = r#"
pub struct Array<T> {
  pub Valid: bool,
}

impl<T> Array<T> {
  fn Len(self) -> int
}
"#;
    let input = r#"
import "go:example.com/pgtype"

fn main(a: pgtype.Array<int>) {
  let _ = a.Valid
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/pgtype", typedef)])
        .assert_infer_code("array_type_arity");
}

#[test]
fn versioned_go_modules_do_not_falsely_conflict_when_typedefs_missing() {
    let webrtc = r#"// Package: webrtc

import "go:example.com/sdp/v3"
import "go:example.com/dtls/v3"

pub struct PeerConnection {}
"#;
    let input = r#"
import "go:example.com/webrtc/v4"

fn main() {
  let _ = webrtc.PeerConnection {}
}
"#;
    let result = infer_with_go_typedefs(input, &[("go:example.com/webrtc/v4", webrtc)]);
    assert!(
        !has_code(&result.errors, "resolve.import_conflict"),
        "expected no import conflict for distinct `/vN` packages, got: {:?}",
        result.errors
    );
}

#[test]
fn versioned_go_modules_resolve_to_preceding_segment_without_directive() {
    let sdp = r#"
pub struct SessionDescription {}
"#;
    let dtls = r#"
pub struct Config {}
"#;
    let input = r#"
import "go:example.com/sdp/v3"
import "go:example.com/dtls/v3"

fn main() {
  let _ = sdp.SessionDescription {}
  let _ = dtls.Config {}
}
"#;
    infer_with_go_typedefs(
        input,
        &[
            ("go:example.com/sdp/v3", sdp),
            ("go:example.com/dtls/v3", dtls),
        ],
    )
    .assert_no_errors();
}

#[test]
fn ref_alias_unifies_with_bare_ref() {
    infer(
        r#"
    struct File {}
    type FileRef = Ref<File>

    fn open(f: Ref<File>) -> FileRef { f }

    fn run(f: Ref<File>) {
      let x: Ref<File> = open(f)
      let _ = x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn method_resolves_through_ref_alias() {
    infer(
        r#"
    struct File {}
    type FileRef = Ref<File>

    impl File {
      fn close(self) {}
    }

    fn open(f: Ref<File>) -> FileRef { f }

    fn run(f: Ref<File>) {
      let file = open(f)
      file.close()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn field_resolves_through_ref_alias() {
    infer(
        r#"
    struct Point { x: int }
    type PointRef = Ref<Point>

    fn at(p: Ref<Point>) -> PointRef { p }

    fn run(p: Ref<Point>) -> int {
      let r = at(p)
      r.x
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn ref_alias_match_arm_resolves_receiver() {
    infer(
        r#"
    struct File {}
    type FileRef = Ref<File>

    impl File {
      fn close(self) {}
    }

    fn open(f: Ref<File>) -> FileRef { f }

    fn run(cond: bool, f: Ref<File>, g: Ref<File>) {
      let file = match cond {
        true => open(f),
        false => g,
      }
      file.close()
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn pointer_backed_newtype_stays_opaque() {
    infer(
        r#"
    struct File {}

    impl File {
      fn close(self) {}
    }

    struct Handle(Ref<File>)

    fn run(h: Handle) {
      h.close()
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn ref_alias_satisfies_interface_with_pointer_receiver() {
    infer(
        r#"
    interface Worker {
      fn name() -> string
      fn work() -> int
    }

    struct MyWorker { label: string, count: int }

    impl MyWorker {
      fn name(self) -> string { self.label }
      fn work(self: Ref<MyWorker>) -> int { self.count }
    }

    type WorkerRef = Ref<MyWorker>

    fn use_worker(w: Worker) -> string { w.name() }

    fn run(w: WorkerRef) {
      let _ = use_worker(w)
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn integer_in_type_position_is_rejected() {
    infer(r#"{ let x: Slice<3> = [] }"#).assert_infer_code("integer_in_type_position");
}

#[test]
fn integer_in_type_position_not_duplicated_in_annotation() {
    infer(r#"{ let x: Slice<int, 3> = [] }"#)
        .assert_infer_code_once("integer_in_type_position")
        .assert_infer_code_once("type_arg_count_mismatch");
}

#[test]
fn integer_in_type_position_not_duplicated_in_call() {
    infer(
        r#"
fn f<T>() {}
fn main() {
  f<int, 3>()
}
"#,
    )
    .assert_infer_code_once("integer_in_type_position")
    .assert_infer_code_once("type_arg_count_mismatch");
}

#[test]
fn interface_method_return_expands_alias_from_sibling_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "aliases.lis", "pub type MyInt = int\n");
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface Bar {
  fn value() -> MyInt
}

fn baz(value: Bar) {
  let _: int = value.value()
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn struct_field_expands_alias_from_sibling_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "aliases.lis", "pub type MyInt = int\n");
    fs.add_file(
        "main",
        "main.lis",
        r#"
struct Holder {
  value: MyInt,
}

fn read(h: Holder) {
  let _: int = h.value
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn interface_method_return_expands_chained_alias_across_files() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "base.lis", "pub type B = int\n");
    fs.add_file("main", "middle.lis", "pub type A = B\n");
    fs.add_file(
        "main",
        "main.lis",
        r#"
interface Bar {
  fn value() -> A
}

fn baz(value: Bar) {
  let _: int = value.value()
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn interface_method_return_expands_chained_alias_declared_out_of_order() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"
type A = B
type B = int

interface Bar {
  fn value() -> A
}

fn baz(value: Bar) {
  let _: int = value.value()
}
"#,
    );

    infer_package("main", fs).assert_no_errors();
}

#[test]
fn snake_case_method_satisfies_go_interface() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Ref<Widget>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox { value: ui.Widget }

impl MyBox {
  pub fn get_widget(self: Ref<MyBox>) -> Ref<ui.Widget> { &self.value }
}

fn use_it(_: ui.HasWidget) {}

fn main() {
  let b = MyBox { value: ui.Widget { id: 0 } }
  use_it(&b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)]).assert_no_errors();
}

#[test]
fn private_snake_case_method_does_not_satisfy_go_interface() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Ref<Widget>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox { value: ui.Widget }

impl MyBox {
  fn get_widget(self: Ref<MyBox>) -> Ref<ui.Widget> { &self.value }
}

fn use_it(_: ui.HasWidget) {}

fn main() {
  let b = MyBox { value: ui.Widget { id: 0 } }
  use_it(&b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn snake_case_method_satisfies_pascal_case_lisette_interface() {
    infer(
        r#"
    pub interface Runner {
      fn Run() -> int;
    }

    struct Job {}

    impl Job {
      pub fn run(self) -> int { 1 }
    }

    fn use_it(_: Runner) {}

    fn main() {
      use_it(Job {});
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn pascal_case_method_satisfies_snake_case_public_interface() {
    infer(
        r#"
    pub interface Runner {
      fn run() -> int;
    }

    struct Job {}

    impl Job {
      pub fn Run(self) -> int { 1 }
    }

    fn use_it(_: Runner) {}

    fn main() {
      use_it(Job {});
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn private_lisette_interface_requires_source_name_match() {
    infer(
        r#"
    interface Runner {
      fn Run() -> int;
    }

    struct Job {}

    impl Job {
      pub fn run(self) -> int { 1 }
    }

    fn use_it(_: Runner) {}

    fn main() {
      use_it(Job {});
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn initialism_method_does_not_satisfy_go_interface() {
    let typedef = r#"
pub interface Handler {
  fn ServeHTTP(code: int)
}
"#;
    let input = r#"
import "go:example.com/web"

struct MyHandler {}

impl MyHandler {
  pub fn serve_http(self, _code: int) {}
}

fn use_it(_: web.Handler) {}

fn main() {
  use_it(MyHandler {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/web", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn snake_case_pointer_receiver_method_rejected_for_value_coercion() {
    let typedef = r#"
pub struct Widget { pub id: int }

pub interface HasWidget {
  fn GetWidget() -> Ref<Widget>
}
"#;
    let input = r#"
import "go:example.com/ui"

struct MyBox { value: ui.Widget }

impl MyBox {
  pub fn get_widget(self: Ref<MyBox>) -> Ref<ui.Widget> { &self.value }
}

fn use_it(_: ui.HasWidget) {}

fn main() {
  let b = MyBox { value: ui.Widget { id: 0 } }
  use_it(b)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/ui", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn snake_case_method_satisfies_comma_ok_go_interface() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
}
"#;
    let input = r#"
import "go:example.com/cache"

struct MyCache {}

impl MyCache {
  pub fn get(self: Ref<MyCache>, key: string) -> Option<Ref<cache.Session>> { None }
}

fn use_it(_: cache.Cache) {}

fn main() { use_it(&MyCache {}) }
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)]).assert_no_errors();
}

#[test]
fn exact_source_name_match_preferred_over_emitted_match() {
    infer(
        r#"
    pub interface Runner {
      fn Run() -> int;
    }

    struct Job {}

    impl Job {
      pub fn Run(self) -> int { 1 }
      pub fn run(self) -> int { 2 }
    }

    fn use_it(_: Runner) {}

    fn main() {
      use_it(Job {});
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_snake_case_method_satisfies_go_interface() {
    let typedef = r#"
pub interface Named {
  fn Describe() -> string
}
"#;
    let input = r#"
import "go:example.com/reg"

pub struct Base {}
impl Base {
  pub fn describe(self) -> string { "base" }
}
struct Outer { embed Base }

fn use_it(_: reg.Named) {}

fn main() {
  use_it(Outer { Base: Base {} })
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/reg", typedef)]).assert_no_errors();
}

#[test]
fn promoted_private_snake_case_method_does_not_satisfy_go_interface() {
    let typedef = r#"
pub interface Named {
  fn Describe() -> string
}
"#;
    let input = r#"
import "go:example.com/reg"

pub struct Base {}
impl Base {
  fn describe(self) -> string { "base" }
}
struct Outer { embed Base }

fn use_it(_: reg.Named) {}

fn main() {
  use_it(Outer { Base: Base {} })
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/reg", typedef)])
        .assert_infer_code("interface_not_implemented");
}

#[test]
fn promoted_snake_case_method_adapted_for_comma_ok_go_interface() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
}
"#;
    let input = r#"
import "go:example.com/cache"

pub struct Base {}
impl Base {
  pub fn get(self, _key: string) -> Option<Ref<cache.Session>> { None }
}
struct Outer { embed Base }

fn main() {
  let _ = Outer { Base: Base {} } as cache.Cache
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)]).assert_no_errors();
}

#[test]
fn aliased_receiver_snake_case_method_satisfies_go_interface() {
    let typedef = r#"
pub interface Named {
  fn Describe() -> string
}
"#;
    let input = r#"
import "go:example.com/reg"

pub struct Base {}
impl Base {
  pub fn describe(self) -> string { "base" }
}
pub type Wrap = Base

fn use_it(_: reg.Named) {}

fn main() {
  let w: Wrap = Base {}
  use_it(w)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/reg", typedef)]).assert_no_errors();
}

#[test]
fn direct_snake_case_method_shadows_promoted_pascal_case() {
    infer(
        r#"
    pub struct Base {}
    impl Base {
      pub fn Describe(self) -> int { 1 }
    }
    struct Outer { embed Base }
    impl Outer {
      pub fn describe(self) -> string { "outer" }
    }
    pub interface Named {
      fn Describe() -> string
    }
    fn use_it(n: Named) -> string { n.Describe() }
    fn main() {
      let _ = use_it(Outer { Base: Base {} })
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn shadowing_direct_method_rejected_when_incompatible() {
    infer(
        r#"
    pub struct Base {}
    impl Base {
      pub fn Describe(self) -> string { "base" }
    }
    struct Outer { embed Base }
    impl Outer {
      pub fn describe(self) -> int { 1 }
    }
    pub interface Named {
      fn Describe() -> string
    }
    fn use_it(_n: Named) {}
    fn main() {
      use_it(Outer { Base: Base {} })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn interface_value_rejected_for_comma_ok_go_interface() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
}
"#;
    let input = r#"
import "go:example.com/cache"

pub interface MyCache {
  fn Get(key: string) -> Option<Ref<cache.Session>>
}

fn coerce(c: MyCache) {
  let _ = c as cache.Cache
}

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)])
        .assert_infer_code("comma_ok_abi_mismatch");
}

#[test]
fn mixed_promoted_method_adapted_for_comma_ok_go_interface() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
  fn Put(key: string, s: Ref<Session>)
}
"#;
    let input = r#"
import "go:example.com/cache"

pub struct Base {}
impl Base {
  pub fn put(self, _key: string, _s: Ref<cache.Session>) {}
}
struct S { embed Base }
impl S {
  pub fn get(self, _key: string) -> Option<Ref<cache.Session>> { None }
}

fn main() {
  let _ = S { Base: Base {} } as cache.Cache
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)]).assert_no_errors();
}

#[test]
fn interface_value_rejected_for_user_comma_ok_interface() {
    infer(
        r#"
    pub struct Entry { pub name: string }
    pub interface Cache {
      #[go(comma_ok)]
      fn Get(key: string) -> Option<Ref<Entry>>
    }
    pub interface Impl {
      fn Get(key: string) -> Option<Ref<Entry>>
    }
    fn coerce(i: Impl) {
      let _ = i as Cache
    }
    fn main() {}
        "#,
    )
    .assert_infer_code("comma_ok_abi_mismatch");
}

#[test]
fn inherited_interface_method_satisfies_pascal_case_requirement() {
    infer(
        r#"
    pub interface Parent {
      fn describe() -> string
    }
    pub interface Child {
      embed Parent
    }
    pub interface Named {
      fn Describe() -> string
    }
    fn coerce(c: Child) {
      let _ = c as Named
    }
    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn bounded_parameter_snake_case_bound_method_satisfies_pascal_requirement() {
    infer(
        r#"
    pub interface Describer {
      fn describe() -> string
    }
    pub interface Named {
      fn Describe() -> string
    }
    fn needs_named<T: Named>(_v: T) {}
    fn outer<U: Describer>(v: U) {
      needs_named(v)
    }
    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn equal_depth_promoted_go_name_ambiguity_rejected() {
    infer(
        r#"
    pub struct A {}
    impl A {
      pub fn get_item(self) -> string { "a" }
    }
    pub struct B {}
    impl B {
      pub fn getItem(self) -> string { "b" }
    }
    struct Outer { embed A, embed B }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn use_it(_g: Getter) {}
    fn main() {
      use_it(Outer { A: A {}, B: B {} })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn field_claiming_go_selector_shadows_promoted_method() {
    infer(
        r#"
    pub struct Base {}
    impl Base {
      pub fn getItem(self) -> string { "base" }
    }
    struct Outer { embed Base, pub get_item: string }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn use_it(_g: Getter) {}
    fn main() {
      use_it(Outer { Base: Base {}, get_item: "f" })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn promoted_field_selector_shadows_promoted_method() {
    infer(
        r#"
    pub struct FieldSide { pub get_item: string }
    pub struct MethodSide {}
    impl MethodSide {
      pub fn getItem(self) -> string { "m" }
    }
    struct Outer { embed FieldSide, embed MethodSide }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn use_it(_g: Getter) {}
    fn main() {
      use_it(Outer { FieldSide: FieldSide { get_item: "f" }, MethodSide: MethodSide {} })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn shallowest_field_claiming_go_selector_shadows_promoted_method() {
    infer(
        r#"
    pub struct Deep { pub get_item: string }
    pub struct Mid { embed Deep }
    pub struct MethodSide {}
    impl MethodSide {
      pub fn getItem(self) -> string { "m" }
    }
    struct Outer { pub get_item: string, embed MethodSide, embed Mid }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn use_it(_g: Getter) {}
    fn main() {
      use_it(Outer { get_item: "f", MethodSide: MethodSide {}, Mid: Mid { Deep: Deep { get_item: "d" } } })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn serialized_field_export_shadows_promoted_method() {
    infer(
        r#"
    #[json]
    pub struct FieldSide { get_item: string }
    pub struct MethodSide {}
    impl MethodSide {
      pub fn getItem(self) -> string { "m" }
    }
    struct Outer { embed FieldSide, embed MethodSide }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn use_it(_g: Getter) {}
    fn main() {
      use_it(Outer { FieldSide: FieldSide { get_item: "f" }, MethodSide: MethodSide {} })
    }
        "#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn constraint_intersection_merges_shared_go_selector() {
    infer(
        r#"
    pub interface A {
      fn get_item() -> string
    }
    pub interface B {
      fn getItem() -> string
    }
    pub interface Getter {
      fn GetItem() -> string
    }
    fn needs_getter<T: Getter>(_v: T) {}
    fn outer<U: A + B>(v: U) {
      needs_getter(v)
    }
    fn main() {}
        "#,
    )
    .assert_no_errors();
}

#[test]
fn generic_receiver_method_wins_over_specialized_ufcs_selector() {
    infer(
        r#"
    pub struct Box<T> { pub value: T }
    impl Box<int> {
      pub fn Describe(self) -> string { "int box" }
    }
    impl<T> Box<T> {
      pub fn describe(self) -> string { "any box" }
    }
    pub interface Named {
      fn Describe() -> string
    }
    fn use_it(n: Named) -> string { n.Describe() }
    fn main() {
      let _ = use_it(Box { value: 1 })
    }
        "#,
    )
    .assert_no_errors();
}

#[test]
fn comma_ok_interface_value_rejected_for_plain_user_interface() {
    let typedef = r#"
pub struct Session { pub key: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Session>>
}
"#;
    let input = r#"
import "go:example.com/cache"

pub interface Plain {
  fn Get(key: string) -> Option<Ref<cache.Session>>
}

fn coerce(c: cache.Cache) {
  let _ = c as Plain
}

fn main() {}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/cache", typedef)])
        .assert_infer_code("comma_ok_abi_mismatch");
}

#[test]
fn go_type_names_its_import_path_not_a_derived_package_name() {
    let typedef = r#"// Package: yaml

pub struct Decoder { pub Strict: bool }
"#;
    let input = r#"
import yaml "go:gopkg.in/yaml.v3"

fn run() {
  let _: int = yaml.Decoder { Strict: true }
}
"#;
    infer_with_go_typedefs(input, &[("go:gopkg.in/yaml.v3", typedef)])
        .assert_error_contains("gopkg.in/yaml.v3.Decoder");
}

#[test]
fn write_permission_check_expands_nested_uses_of_one_generic_alias() {
    infer(
        r#"
type Nested<T> = (int, T)
type Writable = mut Ref<int>

fn take(value: Unknown) {
  let _ = assert_type<Nested<Nested<fn() -> Writable>>>(value)
}
"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn generic_function_alias_that_recurses_with_other_arguments_is_circular() {
    infer(
        r#"
type G<T> = fn() -> Option<G<Slice<T>>>

fn test(g: G<int>) -> G<int> { g }
"#,
    )
    .assert_circular_type();
}

#[test]
fn mutually_recursive_generic_aliases_with_other_arguments_are_circular() {
    infer(
        r#"
type B<T> = Option<A<Slice<T>>>
type A<T> = fn() -> B<T>

fn test(a: A<int>) -> A<int> { a }
"#,
    )
    .assert_circular_type();
}

#[test]
fn mutually_recursive_generic_function_aliases_with_same_arguments_are_circular() {
    infer(
        r#"
type Step<T> = fn(T) -> Option<Walk<T>>
type Walk<T> = fn(T) -> Option<Step<T>>

fn test(s: Step<int>) -> Option<Walk<int>> { s(1) }
"#,
    )
    .assert_circular_type();
}

#[test]
fn recursive_function_alias_is_circular() {
    infer(
        r#"
type State = fn(int) -> Option<State>

fn stop(_n: int) -> Option<State> { None }
"#,
    )
    .assert_circular_type();
}

#[test]
fn function_alias_over_nested_uses_of_a_generic_alias_checks() {
    infer(
        r#"
type Items<T> = Slice<T>
type MatrixFactory<T> = fn() -> Items<Items<T>>

fn test(make: MatrixFactory<int>) -> int { make()[0][0] }
"#,
    )
    .assert_no_errors();
}

#[test]
fn go_ast_visitor_rejects_bare_node() {
    infer(
        r#"
    import "go:go/ast"

    struct Printer {}

    impl Printer {
      fn Visit(self, node: ast.Node) -> Option<ast.Visitor> {
        Some(self)
      }
    }

    fn walk() {
      ast.Walk(Printer {}, ast.NewIdent("x"))
    }
        "#,
    )
    .assert_infer_code_count("interface_not_implemented", 2);
}

#[test]
fn go_proxy_from_environment_rejects_bare_url() {
    infer(
        r#"
    import "go:net/http"

    fn proxy(req: mut Ref<http.Request>) -> string {
      match http.ProxyFromEnvironment(req) {
        Ok(u) => u.String(),
        Err(e) => e.Error(),
      }
    }
        "#,
    )
    .assert_infer_code("member_not_found");
}

#[test]
fn generic_receiver_methods_reject_growing_parameter_types() {
    infer("struct N<T> { v: T }; impl<T> N<T> { fn consume(self, other: N<Slice<T>>) { let _ = other } }; fn main() {}")
        .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_receiver_methods_reject_growing_return_types() {
    infer("struct N<T> { v: T }; impl<T> N<T> { fn wrap(self) -> Option<N<Slice<T>>> { None } }; fn main() {}")
        .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_receiver_methods_reject_growing_body_types() {
    infer("struct N<T> { v: T }; impl<T> N<T> { fn wrap(self) { let _ = N { v: [self.v] } } }; fn main() {}")
        .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_receiver_methods_map_renamed_impl_parameters() {
    infer("struct N<T> { v: T }; impl<X> N<X> { fn wrap(self) -> N<Slice<X>> { N { v: [self.v] } } }; fn main() {}")
        .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_receiver_method_cycles_include_interfaces() {
    infer(
        r#"
interface Stream<T> { fn next() -> Option<T> }
struct Box<T> { v: T }
impl<T> Box<T> { fn deeper(self) -> Stream<Slice<T>> { Box { v: [self.v] } } }
impl<T> Box<T> { fn next(self) -> Option<T> { None } }
fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn generic_receiver_methods_allow_fixed_nested_instantiations() {
    infer("struct N<T> { v: T }; impl<T> N<T> { fn fixed(self) -> N<N<int>> { N { v: N { v: 1 } } } }; fn main() {}")
        .assert_no_errors();
}

#[test]
fn unused_alias_arguments_still_instantiate_nested_named_types() {
    for source in [
        "type Phantom<T> = int; struct N<T> { v: T, x: Phantom<N<Option<T>>> }; fn main() {}",
        "type Ignore<T> = int; interface S<T> { fn rest() -> Ignore<S<Slice<T>>> }; fn main() {}",
        "type Erase<T> = int; interface Stream<T> { fn rest() -> Stream<Erase<Stream<Slice<T>>>> }; fn main() {}",
    ] {
        infer(source).assert_infer_code_once("instantiation_cycle");
    }
}

#[test]
fn long_alias_chains_do_not_recurse_on_the_checker_stack() {
    assert_completes_within(Duration::from_secs(2), || {
        let mut source = (0..1999)
            .map(|i| format!("type A{i}<T> = A{}<T>\n", i + 1))
            .collect::<String>();
        source.push_str("type A1999<T> = Option<T>\nstruct N<T> { v: T, x: Option<Ref<N<A0<T>>>> }\nfn main() {}\n");
        infer(&source).assert_infer_code_once("instantiation_cycle");
    });
}

#[test]
fn growing_type_cycles_report_once_per_component() {
    for source in [
        "struct N<T> { v: T }; impl<T> N<T> { fn a(self) -> Option<N<Option<T>>> { None }; fn b(self) -> Option<N<Slice<T>>> { None } }; fn main() {}",
        "struct A<T> { b: Option<Ref<B<Option<T>>>> }; struct B<T> { a: Option<Ref<A<Option<T>>>> }; fn main() {}",
    ] {
        infer(source).assert_infer_code_once("instantiation_cycle");
    }
    let errors = checker_errors(
        "struct A<T> { a: Option<Ref<A<Option<T>>>> }; struct B<T> { b: Option<Ref<B<Slice<T>>>> }; fn main() {}",
        &[],
    );
    assert_eq!(
        errors
            .iter()
            .filter(|e| e.code_str() == Some("infer.instantiation_cycle"))
            .count(),
        2
    );
}

#[test]
fn invalid_alias_impls_do_not_add_type_cycle_diagnostics() {
    for source in [
        "struct N<T> { v: T }; type A<X> = N<X>; impl<U> A<U> { fn pair(self) -> N<Option<U>> { N { v: Some(self.v) } } }; fn main() {}",
        "struct Tree<K, V> { k: K, v: V }; type Swap<A, B> = Tree<B, A>; impl<K, V> Swap<K, V> { fn grow(self) -> Tree<Option<K>, V> { Tree { k: None, v: self.v } } }; fn main() {}",
    ] {
        let errors = checker_errors(source, &[]);
        assert!(has_code(&errors, "infer.impl_on_type_alias"), "{errors:?}");
        assert!(
            !has_code(&errors, "infer.instantiation_cycle"),
            "{errors:?}"
        );
    }
}

#[test]
fn struct_variant_through_alias_of_generic_enum_accepted() {
    infer(
        r#"
enum Shape<T> {
  Dot(T),
  Rect { w: T, h: T },
}

type IntShape = Shape<int>

fn test() -> IntShape {
  IntShape.Rect { w: 2, h: 3 }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn struct_variant_through_alias_of_generic_enum_checks_field_types() {
    infer(
        r#"
enum Shape<T> {
  Dot(T),
  Rect { w: T, h: T },
}

type IntShape = Shape<int>

fn test() -> IntShape {
  IntShape.Rect { w: "a", h: 3 }
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn struct_variant_through_specialized_alias_accepted() {
    infer(
        r#"
enum Shape<T> {
  Dot(T),
  Rect { w: T, h: T },
}

type Floats = Shape<float64>
type Strings = Shape<string>

fn test() -> Strings {
  let s: Floats = Floats.Rect { w: 1.5, h: 2.0 }
  let _ = s
  Strings.Rect { w: "a", h: "b" }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn struct_variant_pattern_through_alias_of_generic_enum_accepted() {
    infer(
        r#"
enum Shape<T> {
  Dot(T),
  Rect { w: T, h: T },
}

type IntShape = Shape<int>

fn area(s: IntShape) -> int {
  match s {
    IntShape.Rect { w, h } => w * h,
    IntShape.Dot(n) => n,
  }
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn ref_of_underlying_type_does_not_fit_ref_of_newtype() {
    infer(
        r#"
struct Wrap(Slice<int>)

fn get(s: Slice<int>) -> Ref<Wrap> {
  let mut w = s
  &w
}

fn main() { let _ = get([1]) }
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn slice_of_underlying_type_does_not_fit_slice_of_newtype() {
    infer(
        r#"
struct Wrap(Slice<int>)
fn get(s: Slice<Slice<int>>) -> Slice<Wrap> { s }
fn main() { let _ = get([[1]]) }
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn option_of_underlying_type_does_not_fit_option_of_newtype() {
    infer(
        r#"
struct Wrap(Slice<int>)
fn get(s: Option<Slice<int>>) -> Option<Wrap> { s }
fn main() { let _ = get(None) }
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn map_of_underlying_type_does_not_fit_map_of_newtype() {
    infer(
        r#"
struct Wrap(Slice<int>)
fn get(s: Map<string, Slice<int>>) -> Map<string, Wrap> { s }
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn function_of_underlying_parameter_does_not_fit_function_of_newtype() {
    infer(
        r#"
struct Wrap(Slice<int>)
fn apply(f: fn(Wrap) -> int) -> int { f(Wrap([1])) }
fn main() { let _ = apply(|s: Slice<int>| s.length()) }
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn ref_of_concrete_type_does_not_fit_ref_of_unknown() {
    infer(
        r#"
fn f(r: Ref<Unknown>) { let _ = r }
fn main() {
  let x = 1
  f(&x)
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn slice_of_never_returning_functions_does_not_fit_slice_of_returning_functions() {
    infer(
        r#"
fn die() -> Never { panic("x") }
fn make() -> Slice<fn() -> int> {
  let fs = [die]
  fs
}
"#,
    )
    .assert_infer_code_once("type_mismatch");
}

#[test]
fn closure_with_untyped_parameters_is_not_inferred() {
    infer(
        r#"
import "go:fmt"

fn main() {
  let g = |x, y| x * y
  fmt.Println(g)
}
"#,
    )
    .assert_error_count(1)
    .assert_infer_code_once("type_not_inferred");
}

#[test]
fn discarded_closure_with_untyped_parameter_is_not_inferred() {
    infer(
        r#"
fn main() {
  let _ = |x| x
}
"#,
    )
    .assert_error_count(1)
    .assert_infer_code_once("type_not_inferred");
}

fn infer_two_packages(library: &str, main: &str) -> InferResult {
    let mut fs = MockFileSystem::new();
    fs.add_file("p", "lib.lis", library);
    fs.add_file("main", "main.lis", main);
    infer_package("main", fs)
}

const PRIVATE_GET_LIBRARY: &str = r#"
pub struct X { pub v: int }
impl X {
  fn get(self) -> int { self.v }
}
"#;

#[test]
fn private_method_from_other_package_does_not_satisfy_interface() {
    let result = infer_two_packages(
        PRIVATE_GET_LIBRARY,
        r#"
import "p"
interface G { fn get() -> int }
fn use_it(g: G) -> int { g.get() }
fn main() { let _ = use_it(p.X { v: 1 }) }
"#,
    );
    let errors = format!("{:?}", result.errors);
    assert!(
        errors.contains("`get` is private to package `p`. Add `pub` to it to satisfy this"),
        "expected the private method hint, got: {errors}"
    );
    result.assert_infer_code_once("interface_not_implemented");
}

#[test]
fn private_method_from_other_package_ignores_unrelated_public_interface() {
    infer_two_packages(
        PRIVATE_GET_LIBRARY,
        r#"
import "p"
interface G { fn get() -> int }
fn use_it(g: G) -> int { g.get() }
fn main() { let _ = use_it(p.X { v: 1 }) }
pub interface Unrelated { fn get() -> int }
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn private_method_from_other_package_does_not_satisfy_public_interface() {
    infer_two_packages(
        PRIVATE_GET_LIBRARY,
        r#"
import "p"
pub interface G { fn get() -> int }
fn use_it(g: G) -> int { g.get() }
fn main() { let _ = use_it(p.X { v: 1 }) }
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn private_method_from_other_package_does_not_satisfy_bound() {
    infer_two_packages(
        PRIVATE_GET_LIBRARY,
        r#"
import "p"
interface G { fn get() -> int }
fn use_it<T: G>(g: T) -> int { g.get() }
fn main() { let _ = use_it(p.X { v: 1 }) }
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn promoted_private_method_from_other_package_does_not_satisfy_interface() {
    infer_two_packages(
        PRIVATE_GET_LIBRARY,
        r#"
import "p"
interface G { fn get() -> int }
struct Outer { embed p.X }
fn use_it(g: G) -> int { g.get() }
fn main() { let _ = use_it(Outer { X: p.X { v: 1 } }) }
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn private_method_satisfies_interface_of_its_own_package() {
    infer_two_packages(
        r#"
pub interface G { fn get() -> int }
pub struct X { pub v: int }
impl X {
  fn get(self) -> int { self.v }
}
"#,
        r#"
import "p"
fn main() {
  let g: p.G = p.X { v: 1 }
  let _ = g.get()
}
"#,
    )
    .assert_no_errors();
}

const PRIVATE_INTERFACE_LIBRARY: &str = r#"
interface G { fn get() -> int }
pub fn use_it(g: G) -> int { g.get() }
"#;

#[test]
fn unexported_go_method_does_not_satisfy_interface_of_other_package() {
    infer_two_packages(
        PRIVATE_INTERFACE_LIBRARY,
        r#"
import "p"
struct T { v: int }
impl T {
  fn get(self) -> int { self.v }
}
fn main() { let _ = p.use_it(T { v: 1 }) }
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn exported_go_method_satisfies_interface_of_other_package() {
    infer_two_packages(
        PRIVATE_INTERFACE_LIBRARY,
        r#"
import "p"
struct T { v: int }
impl T {
  fn get(self) -> int { self.v }
}
fn main() { let _ = p.use_it(T { v: 1 }) }
pub interface Unrelated { fn get() -> int }
"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_ref_receiver_method_does_not_satisfy_interface_for_value() {
    infer(
        r#"
interface Getter { fn get() -> int }
struct Bar<S> { x: S }
impl<S> Bar<S> { fn get(self: Ref<Bar<S>>) -> int { 1 } }
fn read(g: Getter) -> int { g.get() }
fn main() {
  let b = Bar { x: 1 }
  let _ = read(b)
}
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn ref_alias_satisfies_interface_through_promoted_method() {
    infer(
        r#"
interface Show { fn show() -> string }
struct Item { n: int }
impl Item {
  fn show(self) -> string { "item" }
}
struct Outer { embed Item }
type RO = Ref<Outer>
fn q(s: Show) -> string { s.show() }
fn main() {
  let mut o = Outer { Item: Item { n: 4 } }
  let a: Ref<Outer> = &o
  let _ = q(a)
  let r: RO = &o
  let _ = q(r)
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn go_union_constraint_rejects_a_type_outside_the_union() {
    for argument in ["2.5", "true", "\"x\"", "5 as float32", "Name(\"x\")"] {
        let source = format!(
            "import \"go:fmt\"\nimport \"go:math/rand/v2\"\nstruct Name(string)\nfn main() {{ fmt.Println(rand.N({argument})) }}\n"
        );
        let errors = checker_errors(&source, &[]);
        assert!(
            has_code(&errors, "infer.type_outside_constraint"),
            "{argument}\n{errors:?}"
        );
        assert_eq!(errors.len(), 1, "{argument}\n{errors:?}");
    }
}

#[test]
fn go_union_constraint_accepts_named_types_over_a_tilde_term() {
    let source = r#"
import "go:fmt"
import "go:math/rand/v2"
import "go:time"

struct Seconds(int64)
struct Wrapped(Seconds)
type Small = int8

fn main() {
  let small: Small = 3
  let f: fn(uint16) -> uint16 = rand.N
  fmt.Println(rand.N(5), rand.N(5 as uint8), rand.N(5 as byte), rand.N(5 as rune), rand.N(5 as uintptr))
  fmt.Println(rand.N(Seconds(5)), rand.N(Wrapped(Seconds(5))), rand.N(10 * time.Second), rand.N(small), f(3))
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn go_union_constraint_checks_type_parameter_arguments_by_their_type_set() {
    let source = r#"
import "go:math/rand/v2"

fn ordered<T: Ordered>(x: T) -> T { rand.N(x) }
fn unbounded<T>(x: T) -> T { rand.N(x) }
fn comparable<T: Comparable>(x: T) -> T { rand.N(x) }
"#;
    let errors = checker_errors(source, &[]);
    let count = errors
        .iter()
        .filter(|e| e.code_str() == Some("infer.type_outside_constraint"))
        .count();
    assert_eq!(count, 3, "{errors:?}");

    let typedef = r#"
#[go(type_terms, "T: ~int | ~int8 | ~int16 | ~int32 | ~int64 | ~uint | ~uint8 | ~uint16 | ~uint32 | ~uint64 | ~uintptr | ~float32 | ~float64 | ~string")]
pub fn Max<T>(a: T, b: T) -> T
"#;
    let source = r#"
import "go:example.com/pick"

fn biggest<T: Ordered>(a: T, b: T) -> T { pick.Max(a, b) }
"#;
    let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn go_union_constraint_terms_cover_composite_and_exact_types() {
    let typedef = r#"
#[go(type_terms, "T: ~Slice<byte> | ~string; K: int | Map<string, int>")]
pub fn Pair<T, K>(t: T, k: K) -> int
"#;
    let accepted = r#"
import "go:example.com/pick"
struct Bytes(Slice<byte>)
struct Text(string)
fn main() {
  let _ = pick.Pair([1 as byte], 1)
  let _ = pick.Pair(Bytes([1]), 1)
  let _ = pick.Pair(Text("a"), Map.new<string, int>())
}
"#;
    let errors = checker_errors(accepted, &[("go:example.com/pick", typedef)]);
    assert!(errors.is_empty(), "{errors:?}");

    for call in [
        "pick.Pair([1], 1)",
        "pick.Pair(\"a\", Count(1))",
        "pick.Pair(\"a\", 1 as int64)",
        "pick.Pair(\"a\", Map.new<string, int8>())",
    ] {
        let source = format!(
            "import \"go:example.com/pick\"\nstruct Count(int)\nfn main() {{ let _ = {call} }}\n"
        );
        let errors = checker_errors(&source, &[("go:example.com/pick", typedef)]);
        assert!(
            has_code(&errors, "infer.type_outside_constraint"),
            "{call}\n{errors:?}"
        );
    }
}

#[test]
fn go_union_constraint_without_a_bound_can_key_a_map() {
    let typedef = r#"
#[go(type_terms, "K: ~int | ~string")]
pub fn Keys<K>(m: Map<K, int>) -> Slice<K>
"#;
    let source =
        "import \"go:example.com/pick\"\nfn main() { let _ = pick.Keys(Map.new<string, int>()) }\n";
    let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn invalid_go_type_terms_are_reported() {
    let typedef = r#"
#[go(type_terms, "T ~int")]
pub fn Bad<T>(t: T) -> int
"#;
    let source = "import \"go:example.com/pick\"\nfn main() { let _ = pick.Bad(1) }\n";
    let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
    assert!(
        has_code(&errors, "attribute.invalid_go_type_terms"),
        "{errors:?}"
    );
}

#[test]
fn go_union_constraint_function_value_needs_a_type_argument() {
    let source = r#"
import "go:math/rand/v2"

fn main() {
  let f = rand.N
  let _ = f
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(
        errors
            .iter()
            .any(|e| e.code_str() == Some("infer.cannot_infer_bounded_function_reference")),
        "{errors:?}"
    );

    let source = r#"
import "go:math/rand/v2"

fn main() {
  let f: fn(int) -> int = rand.N
  let _ = f
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn go_union_constraint_rejects_a_parameter_bound_by_a_go_constraint() {
    let typedef = r#"
#[go(constraint)]
pub interface Number {}

#[go(constraint)]
pub interface Bool {}

#[go(type_terms, "T: ~int | ~float64")]
pub fn Direct<T>(x: T) -> T
"#;
    for source in [
        "import \"go:example.com/pick\"\nfn narrow<T: Ordered + pick.Number>(x: T) -> T { pick.Direct(x) }",
        "import \"go:example.com/pick\"\nfn wide<T: pick.Bool>(x: T) -> T { pick.Direct(x) }",
    ] {
        let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
        assert!(
            errors
                .iter()
                .any(|e| e.code_str() == Some("infer.type_outside_constraint")),
            "{errors:?}"
        );
    }
}

#[test]
fn growing_enum_variant_is_rejected() {
    infer(
        r#"
enum E<T> {
  A(T),
  B(E<Slice<T>>),
}

fn show(e: E<int>) -> int {
  match e {
    E.A(_) => 0,
    E.B(_) => 1,
  }
}

fn main() {
  let e: E<int> = E.A(1)
  let _ = show(e)
}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_in_a_generic_function_called_from_a_method_is_rejected() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    g(self.v)
  }
}

fn g<T>(x: T) -> int {
  let _ = x
  let b: Option<Box<Slice<T>>> = None
  let _ = b
  0
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_two_calls_away_from_a_method_is_rejected() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    h(self.v)
  }
}

fn h<T>(x: T) -> int {
  f(x)
}

fn f<T>(x: T) -> int {
  let _ = x
  let b: Option<Box<Option<T>>> = None
  let _ = b
  0
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_reached_from_an_enum_method_is_rejected() {
    infer(
        r#"
enum E<T> {
  A(T),
  B,
}

impl<T> E<T> {
  fn m(self) -> int {
    match self {
      E.A(v) => g(v),
      E.B => 0,
    }
  }
}

fn g<T>(x: T) -> int {
  let e: E<Slice<T>> = E.B
  let _ = x
  let _ = e
  0
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_in_a_static_method_called_from_a_method_is_rejected() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    Box.s(self.v)
  }

  fn s(v: T) -> int {
    let _ = v
    let b: Option<Box<Ref<T>>> = None
    let _ = b
    0
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_in_a_parameter_type_reached_from_a_method_is_rejected() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    g(self.v, None)
  }
}

fn g<T>(x: T, b: Option<Box<Slice<T>>>) -> int {
  let _ = x
  let _ = b
  0
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn static_method_that_nests_its_own_type_is_rejected() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn nest(v: T) -> Box<Box<T>> {
    Box { v: Box { v } }
  }

  fn m(self) -> int {
    let _ = Box.nest(self.v)
    0
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn growth_in_a_function_that_no_method_reaches_is_valid() {
    let source = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    k(self.v)
  }
}

fn k<T>(x: T) -> int {
  let _ = x
  0
}

fn g<T>(x: T) -> int {
  let b: Option<Box<Slice<T>>> = None
  let _ = b
  k(x)
}

fn main() {
  let _ = g(1)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn method_called_on_a_box_of_a_slice_is_valid() {
    let source = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn get(self) -> T {
    self.v
  }
}

fn f<T>(x: T) -> int {
  let _ = Box { v: [x] }.get()
  0
}

fn main() {
  let _ = f(1)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn nesting_static_method_called_from_main_is_valid() {
    let source = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn nest(v: T) -> Box<Box<T>> {
    Box { v: Box { v } }
  }
}

fn main() {
  let _ = Box.nest(1)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn generic_method_called_with_a_slice_of_the_receiver_type_is_valid() {
    let source = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn deep<U>(self, u: U) -> int {
    let _ = u
    0
  }

  fn m(self) -> int {
    self.deep([self.v])
  }
}

fn main() {
  let _ = Box { v: 1 }.m()
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn recursion_through_a_reference_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<T>(x: T, n: int) -> int {
  if n > 0 { f(&x, n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_through_a_closure_result_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<T>(x: T, n: int) -> int {
  if n > 0 { f(|| x, n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_through_a_closure_parameter_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<T>(x: T, n: int) -> int {
  if n > 0 {
    f(|y: T| y, n - 1)
  } else {
    let _ = x
    0
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_through_a_tuple_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<T>(x: T, n: int) -> int {
  if n > 0 { f((x, x), n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_through_a_struct_field_is_an_instantiation_cycle() {
    infer(
        r#"
struct U<T> { p: Option<T> }

fn f<T>(x: T, n: int) -> int {
  if n > 0 { f(U { p: Some(x) }, n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn method_that_wraps_its_own_type_is_an_instantiation_cycle() {
    infer(
        r#"
struct U<T> { v: T }

impl<T> U<T> {
  fn m(self) {
    let _ = U { v: Some(self.v) }
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_that_rotates_and_wraps_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<A, B, C, D, E>(a: A, b: B, c: C, d: D, e: E, n: int) -> int {
  if n > 0 { f(b, c, d, e, Some(a), n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn struct_field_that_wraps_its_own_type_is_an_instantiation_cycle() {
    infer(
        r#"
struct A<T> { a: Option<Ref<A<Ref<T>>>> }

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn adapter_method_that_wraps_its_own_type_is_an_instantiation_cycle() {
    infer(
        r#"
interface Fooer {
  fn Foo()
}

struct Fooable<F: Fooer> { ptr: F }

struct FooerImpl<F: Fooer> { f: Option<F> }

impl<F: Fooer> FooerImpl<F> {
  fn Foo(self) {}
}

impl<F: Fooer> Fooable<F> {
  fn Adapter(self) -> Fooable<FooerImpl<F>> {
    Fooable { ptr: FooerImpl { f: None } }
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_through_a_boxed_argument_is_an_instantiation_cycle() {
    infer(
        r#"
struct Box<A> { value: A }

fn nest<A>(b: Box<A>, n: int) -> int {
  if n == 0 { return 0 }
  nest(Box { value: b }, n - 1)
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn recursion_with_the_same_type_argument_is_valid() {
    let source = r#"
fn f<T>(x: T, n: int) -> int {
  if n > 0 { f(x, n - 1) } else { 0 }
}

fn main() {
  let _ = f(1, 2)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn recursion_that_rotates_type_arguments_is_valid() {
    let source = r#"
fn f<T, U, V>(t: T, u: U, v: V, n: int) -> int {
  if n > 0 { f(u, v, t, n - 1) + f(v, t, u, n - 1) } else { 0 }
}

fn main() {
  let _ = f(1, 2, 3, 4)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn struct_that_rotates_its_type_arguments_is_valid() {
    let source = r#"
struct Ring<A, B, C> {
  l: Option<Ref<Ring<B, C, A>>>,
  r: Option<Ref<Ring<C, A, B>>>,
  a: Option<A>,
}

fn main() {
  let _: Ring<int, int, int> = Ring { l: None, r: None, a: None }
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn growth_through_an_alias_that_ignores_its_parameter_is_valid() {
    let source = r#"
type Ignore<T> = int

struct N<T> { v: T, x: Option<Ref<N<Ignore<Slice<T>>>>> }

fn main() {
  let _ = N { v: 1, x: None }
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn call_that_grows_two_type_arguments_is_reported_once() {
    infer(
        r#"
fn f<A, B>(a: A, b: B, n: int) -> int {
  if n > 0 { f([a], [b], n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn explicit_type_argument_that_grows_is_an_instantiation_cycle() {
    infer(
        r#"
fn f<T>(n: int) -> int {
  if n > 0 { f<Slice<T>>(n - 1) } else { 0 }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn explicit_type_argument_of_a_go_function_that_grows_is_an_instantiation_cycle() {
    infer(
        r#"
import "go:reflect"

struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) {
    let _ = reflect.TypeFor<Box<Slice<T>>>()
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn bound_that_grows_its_own_type_is_an_instantiation_cycle() {
    infer(
        r#"
interface I<T> {}

struct B<T: I<B<Slice<T>>>> { v: T }

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn explicit_method_type_arguments_with_receiver_parameters_are_an_instantiation_cycle() {
    infer(
        r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m<U>(self, n: int) {
    if n > 0 { self.m<T, Slice<U>>(n - 1) }
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn explicit_method_type_arguments_with_receiver_parameters_are_valid() {
    let source = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn m<U>(self, u: U, n: int) {
    if n > 0 { Box { v: [u] }.m<Slice<U>, int>(1, n - 1) }
  }
}

fn main() {}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn interface_bound_that_grows_its_own_type_is_valid() {
    let source = r#"
interface I<T: I<Slice<T>>> {}

fn main() {}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn alias_argument_in_a_closure_type_is_an_instantiation_cycle() {
    infer(
        r#"
type Ignore<T> = int

struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) {
    g(self.v)
  }
}

fn g<T>(x: T) {
  let _: fn(Ignore<Box<Slice<T>>>) -> int = |x| x
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn impl_bound_that_grows_a_type_is_an_instantiation_cycle() {
    infer(
        r#"
interface I<T> {}

struct B<T> { v: T }

struct C<T> { v: T }

impl<T> C<T> {
  fn c(self) {
    B { v: [self.v] }.m()
  }
}

impl<T: I<C<Slice<T>>>> B<Slice<T>> {
  fn m(self) {}
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn alias_argument_in_a_body_counts_even_when_the_alias_ignores_it() {
    infer(
        r#"
type Ignore<T> = int

struct Box<T> { v: T }

impl<T> Box<T> {
  fn m(self) -> int {
    g(self.v)
  }
}

fn g<T>(_x: T) -> int {
  let token: Ignore<Box<Slice<T>>> = 1
  token
}

fn main() {
  let _ = Box { v: 1 }.m()
}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn alias_argument_in_a_function_value_type_is_an_instantiation_cycle() {
    infer(
        r#"
type Ignore<T> = int

struct Box<T> { v: T }

fn id<U>(x: U) -> U {
  x
}

impl<T> Box<T> {
  fn m(self) {
    let _: fn(Ignore<Box<Slice<T>>>) -> int = id
  }
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn interface_bound_on_another_interface_is_an_instantiation_cycle() {
    infer(
        r#"
interface J<T> {}

interface I<T: J<B<Slice<T>>>> {}

struct B<T> { v: I<T> }

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn receiver_bound_on_an_associated_function_is_an_instantiation_cycle() {
    infer(
        r#"
interface I<T> {}

struct B<T: I<C<Slice<T>>>> { v: T }

struct C<T> { v: T }

impl<T> C<T> {
  fn c(self) {
    B.m(self.v)
  }
}

impl<T> B<T> {
  fn m(_x: T) {}
}

fn main() {}
"#,
    )
    .assert_infer_code_once("instantiation_cycle");
}

#[test]
fn option_of_never_into_option_of_int_is_rejected() {
    infer(
        r#"
fn wrap<T>(c: bool, f: fn() -> T) -> Option<T> {
  if c { Some(f()) } else { None }
}

fn pick(c: bool) -> Option<int> {
  let o = wrap(c, || { panic("boom") })
  if c { return o }
  Some(1)
}

fn main() {
  let _ = pick(false)
}
"#,
    )
    .assert_infer_code("type_mismatch");
}

#[test]
fn value_method_through_pointer_embed_satisfies_interface_by_value() {
    infer(
        r#"
pub interface Namer { fn name() -> string }
struct Inner { pub n: int }
impl Inner { pub fn name(self) -> string { "inner" } }
struct Holder { embed Ref<Inner> }
fn take(x: Namer) -> string { x.name() }
fn main() {
  let _ = take(Holder { Inner: &Inner { n: 0 } })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn pointer_method_through_three_value_embeds_does_not_satisfy_by_value() {
    infer(
        r#"
pub interface Bumper { fn bump() -> int }
struct N0 { pub n: int }
impl N0 { pub fn bump(self: Ref<N0>) -> int { self.n } }
struct N1 { embed N0 }
struct N2 { embed N1 }
struct N3 { embed N2 }
fn take(b: Bumper) -> int { b.bump() }
fn main() {
  let _ = take(N3 { N2: N2 { N1: N1 { N0: N0 { n: 0 } } } })
}
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn pointer_embed_mid_path_lets_value_satisfy_pointer_method_interface() {
    infer(
        r#"
pub interface Bumper { fn bump() -> int }
struct N0 { pub n: int }
impl N0 { pub fn bump(self: Ref<N0>) -> int { self.n } }
struct N1 { embed N0 }
struct N2 { embed Ref<N1> }
struct N3 { embed N2 }
fn take(b: Bumper) -> int { b.bump() }
fn main() {
  let _ = take(N3 { N2: N2 { N1: &N1 { N0: N0 { n: 0 } } } })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn value_method_promotes_three_levels_deep() {
    infer(
        r#"
pub interface Namer { fn name() -> string }
struct N0 { pub n: int }
impl N0 { pub fn name(self) -> string { "n0" } }
struct N1 { embed N0 }
struct N2 { embed N1 }
struct N3 { embed N2 }
fn take(x: Namer) -> string { x.name() }
fn main() {
  let n3 = N3 { N2: N2 { N1: N1 { N0: N0 { n: 0 } } } }
  let _ = take(n3)
  let _: string = n3.name()
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn shallower_embed_shadows_deeper_copy_of_same_type() {
    infer(
        r#"
struct N0 { pub n: int }
impl N0 { pub fn name(self) -> string { "n0" } }
struct N1 { embed N0 }
struct N3 { embed N0, embed N1 }
fn main() {
  let n3 = N3 { N0: N0 { n: 0 }, N1: N1 { N0: N0 { n: 1 } } }
  let _: string = n3.name()
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn own_method_shadows_promoted_method_with_other_return_type() {
    infer(
        r#"
struct Base { pub id: int }
impl Base { fn name(self) -> int { self.id } }
struct Outer { embed Base }
impl Outer { fn name(self) -> string { "outer" } }
fn use_it(o: Outer) -> string { o.name() }
fn main() {
  let _ = use_it(Outer { Base: Base { id: 1 } })
}
"#,
    )
    .assert_no_errors();
}

#[test]
fn embed_cycle_through_ref_resolves_members_in_both_directions() {
    infer(
        r#"
struct N0 { embed Ref<N1> }
impl N0 { fn a(self) -> int { 1 } }
struct N1 { embed N0, pub v: int }
impl N1 { fn bb(self) -> string { "b" } }
fn f(n0: N0, n1: N1) {
  let _: int = n0.a()
  let _: string = n0.bb()
  let _: int = n1.a()
  let _ = n0.absent()
}
fn main() {}
"#,
    )
    .assert_infer_code_once("member_not_found");
}

#[test]
fn diamond_method_is_missing_from_the_method_set() {
    infer(
        r#"
pub interface Namer { fn m() -> string }
struct A { pub x: int }
impl A { fn m(self) -> string { "a" } }
struct B { embed A }
struct C { embed A }
struct D { embed B, embed C }
fn take(x: Namer) -> string { x.m() }
fn main() {
  let d = D { B: B { A: A { x: 1 } }, C: C { A: A { x: 2 } } }
  let _ = take(d)
}
"#,
    )
    .assert_infer_code_once("interface_not_implemented");
}

#[test]
fn specialized_slice_impl_method_is_not_promoted() {
    infer(
        r#"
struct Box<T> { pub value: T }
impl<V> Box<Slice<V>> { fn weird(self) -> V { self.value[0] } }
struct Outer { embed Box<int> }
fn f(o: Outer) -> int { o.weird() }
fn main() {
  let _ = f(Outer { Box: Box { value: 1 } })
}
"#,
    )
    .assert_infer_code_once("member_not_found");
}

#[test]
fn go_package_resolves_to_longest_declared_path_prefix() {
    infer_with_go_typedefs(
        r#"
import yaml "go:gopkg.in/yaml"
import yaml3 "go:gopkg.in/yaml.v3"

fn line(n: yaml3.Node) -> int { n.Line }
fn other(_o: yaml.Other) {}
fn main() {}
"#,
        &[
            ("go:gopkg.in/yaml", "pub struct Other {}\n"),
            ("go:gopkg.in/yaml.v3", "pub struct Node { pub Line: int }\n"),
        ],
    )
    .assert_no_errors();
}

#[test]
fn impl_receiver_does_not_outlive_its_impl_block() {
    infer(
        r#"
struct S {}
impl S {
  fn make() -> Self { S {} }
}
fn other() -> Self {
  S {}
}
fn main() {
  let _ = S.make()
  let _ = other()
}
"#,
    )
    .assert_resolve_code_once("self_type_not_supported");
}

#[test]
fn default_variant_in_typedef_is_reported() {
    let typedef = r#"
pub enum Mode {
  #[default]
  Fast,
  Slow,
}

pub fn Current() -> Mode
"#;
    let source = "import \"go:example.com/pick\"\nfn main() { let _ = pick.Current() }\n";
    let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
    assert!(
        has_code(&errors, "attribute.default_variant_in_typedef"),
        "{errors:?}"
    );
}

#[test]
fn invalid_go_type_recipe_is_reported() {
    let typedef = r#"
#[go(collapsed_type_params, "!!")]
pub fn Bad<T>(t: T) -> int
"#;
    let source = "import \"go:example.com/pick\"\nfn main() { let _ = pick.Bad(1) }\n";
    let errors = checker_errors(source, &[("go:example.com/pick", typedef)]);
    assert!(
        has_code(&errors, "attribute.invalid_go_type_recipe"),
        "{errors:?}"
    );
}
