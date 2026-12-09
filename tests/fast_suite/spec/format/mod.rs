use crate::assert_format_snapshot;

#[test]
fn assignment_simple() {
    assert_format_snapshot!("fn test() { x = 42 }");
}

#[test]
fn assert_statement() {
    assert_format_snapshot!("fn test() { assert 2 + 2 == 5 }");
}

#[test]
fn let_assert_statement() {
    assert_format_snapshot!("fn test() { let assert Ok(h) = parse(x) }");
}

#[test]
fn binary_addition() {
    assert_format_snapshot!("fn test() { 1 + 2 }");
}

#[test]
fn binary_remainder() {
    assert_format_snapshot!("fn test() { 10 % 3 }");
}

#[test]
fn binary_less_than_or_equal() {
    assert_format_snapshot!("fn test() { a <= b }");
}

#[test]
fn binary_greater_than_or_equal() {
    assert_format_snapshot!("fn test() { a >= b }");
}

#[test]
fn binary_not_equal() {
    assert_format_snapshot!("fn test() { a != b }");
}

#[test]
fn binary_subtraction() {
    assert_format_snapshot!("fn test() { 5 - 3 }");
}

#[test]
fn binary_division() {
    assert_format_snapshot!("fn test() { 10 / 2 }");
}

#[test]
fn binary_less_than() {
    assert_format_snapshot!("fn test() { a < b }");
}

#[test]
fn binary_greater_than() {
    assert_format_snapshot!("fn test() { a > b }");
}

#[test]
fn binary_equal() {
    assert_format_snapshot!("fn test() { a == b }");
}

#[test]
fn binary_and() {
    assert_format_snapshot!("fn test() { a && b }");
}

#[test]
fn binary_or() {
    assert_format_snapshot!("fn test() { a || b }");
}

#[test]
fn binary_no_spaces() {
    assert_format_snapshot!("fn test() { 1+2*3 }");
}

#[test]
fn binary_pipeline_single() {
    assert_format_snapshot!("fn test() { x |> foo() }");
}

#[test]
fn binary_pipeline() {
    assert_format_snapshot!("fn test() { x |> foo() |> bar() }");
}

#[test]
fn binary_with_comment_before_right() {
    assert_format_snapshot!(
        r#"fn test() {
  1 +
  // comment before right operand
  2
}"#
    );
}

#[test]
fn binary_pipeline_with_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  x
  |> foo()
  // comment before bar
  |> bar()
}"#
    );
}

#[test]
fn binary_pipeline_with_comment_before_only_step() {
    assert_format_snapshot!(
        r#"fn test() {
  x
    // comment before foo
    |> foo()
}"#
    );
}

#[test]
fn binary_pipeline_with_end_of_line_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  x
    |> foo() // after foo
    // first line
    // second line
    |> bar()
    |> baz() // after baz
}"#
    );
}

#[test]
fn call_no_args() {
    assert_format_snapshot!("fn test() { foo() }");
}

#[test]
fn chaining_dot_access() {
    assert_format_snapshot!("fn test() { obj.field.nested.value }");
}

#[test]
fn chaining_method_calls() {
    assert_format_snapshot!("fn test() { x.foo().bar().baz() }");
}

#[test]
fn chaining_mixed() {
    assert_format_snapshot!("fn test() { obj.field.method().another.final_call() }");
}

#[test]
fn call_with_args() {
    assert_format_snapshot!("fn test() { add(1, 2, 3) }");
}

#[test]
fn call_with_comment_between_args() {
    assert_format_snapshot!(
        r#"fn test() {
  foo(
    a,
    // comment before b
    b,
    c,
  );
}"#
    );
}

#[test]
fn call_with_type_args() {
    assert_format_snapshot!("fn test() { func<int>(arg) }");
}

#[test]
fn call_with_multiple_type_args() {
    assert_format_snapshot!("fn test() { func<A, B, C>(x, y) }");
}

#[test]
fn type_argument_integer_formats_like_value_literal() {
    assert_format_snapshot!(
        "fn test(a: Array<byte, 0x10>, b: Array<byte, 1_000>, c: Array<byte, 16>) {}"
    );
}

#[test]
fn call_with_single_closure_arg() {
    assert_format_snapshot!("fn test() { map(|x| x + 1) }");
}

#[test]
fn method_call_with_type_args() {
    assert_format_snapshot!("fn test() { obj.method<int>(arg) }");
}

#[test]
fn comment_before_match_arm() {
    assert_format_snapshot!(
        "fn test() {\n    match x {\n        // comment before arm\n        Some(a) => a,\n        None => 0,\n    }\n}"
    );
}

#[test]
fn comment_between_statements() {
    assert_format_snapshot!(
        r#"fn foo() {
  let x = 1;
  // comment between
  let y = 2;
}"#
    );
}

#[test]
fn comment_and_blank_line_before_statement_remain_idempotent() {
    assert_format_snapshot!(
        r#"fn foo() {
  let x = 1;
  // explanation

  let y = 2;
}"#
    );
}

#[test]
fn comment_leading() {
    assert_format_snapshot!("// leading comment\nfn foo() {}");
}

#[test]
fn comment_leading_before_second_def() {
    assert_format_snapshot!(
        r#"fn first() {}

// comment before second
fn second() {}"#
    );
}

#[test]
fn comment_groups_with_blank_line() {
    assert_format_snapshot!(
        r#"// first group

// second group
fn foo() {}"#
    );
}

#[test]
fn comment_on_struct_field() {
    assert_format_snapshot!(
        "struct Point {\n    x: int, // the x coordinate\n    y: int, // the y coordinate\n}"
    );
}

#[test]
fn leading_comment_on_struct_field() {
    assert_format_snapshot!(
        "struct Point {\n  // documentation for x\n  x: int,\n  // documentation for y\n  y: int,\n}"
    );
}

#[test]
fn standalone_comment_between_struct_fields() {
    assert_format_snapshot!(
        "struct Foo {\n  a: int,\n  // a standalone note about the missing field\n  c: string,\n}"
    );
}

#[test]
fn mixed_trailing_and_leading_struct_field_comments() {
    assert_format_snapshot!(
        "struct Mix {\n  a: int, // trailing on a\n  // leading for b\n  b: string,\n}"
    );
}

#[test]
fn comment_trailing() {
    assert_format_snapshot!(
        r#"fn test() {
  let x = 1 // trailing comment
}"#
    );
}

#[test]
fn const_simple() {
    assert_format_snapshot!("const MAX_SIZE = 100");
}

#[test]
fn const_with_type() {
    assert_format_snapshot!("const PI: float = 3.14159");
}

#[test]
fn const_public() {
    assert_format_snapshot!("pub const MAX: int = 100");
}

#[test]
fn const_declaration_without_value() {
    assert_format_snapshot!("pub const NoError: Unknown");
}

#[test]
fn var_simple() {
    assert_format_snapshot!("var ErrNotFound: error");
}

#[test]
fn var_public() {
    assert_format_snapshot!("pub var Stdin: Ref<File>");
}

#[test]
fn continue_simple() {
    assert_format_snapshot!("fn test() { loop { continue } }");
}

#[test]
fn docline_on_function() {
    assert_format_snapshot!("/// This is a docline\nfn foo() {}");
}

#[test]
fn docline_multiline() {
    assert_format_snapshot!("/// First line\n/// Second line\nfn foo() {}");
}

#[test]
fn enum_simple() {
    assert_format_snapshot!("enum Status { Pending, Complete }");
}

#[test]
fn enum_with_data() {
    assert_format_snapshot!("enum Option<T> { Some(T), None }");
}

#[test]
fn enum_empty() {
    assert_format_snapshot!("enum Empty {}");
}

#[test]
fn enum_variant_attribute_moves_to_its_own_line() {
    assert_format_snapshot!("enum Colour { #[json(\"x\")] Red, Green }");
}

#[test]
fn enum_default_variant_moves_to_its_own_line() {
    assert_format_snapshot!("enum Colour { #[default] Red, Green }");
}

#[test]
fn enum_default_variant_keeps_its_doc_comment() {
    assert_format_snapshot!(
        "enum Colour {\n  /// The zero value.\n  #[default]\n  Red,\n  Green,\n}"
    );
}

#[test]
fn for_loop() {
    assert_format_snapshot!("fn test() { for item in items { process(item) } }");
}

#[test]
fn format_string() {
    assert_format_snapshot!("fn test() { f\"hello {name}\" }");
}

#[test]
fn function_empty() {
    assert_format_snapshot!("fn foo() {}");
}

#[test]
fn function_multiline() {
    assert_format_snapshot!(
        r#"fn foo() {
  let x = 1;
  let y = 2;
  x + y
}"#
    );
}

#[test]
fn block_with_blank_line() {
    assert_format_snapshot!(
        r#"fn foo() {
  let x = 1;

  let y = 2;
  x + y
}"#
    );
}

#[test]
fn block_empty_with_comment() {
    assert_format_snapshot!(
        r#"fn foo() {
  // nothing here
}"#
    );
}

#[test]
fn function_public() {
    assert_format_snapshot!("pub fn greet() { \"hello\" }");
}

#[test]
fn function_public_with_attribute() {
    assert_format_snapshot!("#[go(comma_ok)]\npub fn ReadBuildInfo() -> Option<Ref<BuildInfo>>");
}

#[test]
fn function_with_body() {
    assert_format_snapshot!("fn add(a: int, b: int) -> int { a + b }");
}

#[test]
fn function_generic() {
    assert_format_snapshot!("fn identity<T>(x: T) -> T { x }");
}

#[test]
fn function_generic_multiple() {
    assert_format_snapshot!("fn pair<A, B>(a: A, b: B) -> (A, B) { (a, b) }");
}

#[test]
fn function_generic_bounds() {
    assert_format_snapshot!("fn print<T: Display>(x: T) { x.to_string() }");
}

#[test]
fn function_multiple_params() {
    assert_format_snapshot!(
        "fn calculate(a: int, b: int, c: int, d: int) -> int { a + b + c + d }"
    );
}

#[test]
fn if_no_spaces() {
    assert_format_snapshot!("fn test() { if true{1}else{2} }");
}

#[test]
fn if_simple() {
    assert_format_snapshot!("fn test() { if true { 1 } else { 2 } }");
}

#[test]
fn if_else_if_chain() {
    assert_format_snapshot!("fn test() { if a { 1 } else if b { 2 } else if c { 3 } else { 4 } }");
}

#[test]
fn if_else_symmetric_breaking() {
    assert_format_snapshot!(
        "fn medium_branch(items: Slice<int>, id: int) -> Slice<int> { let mut result: Slice<int> = []; for item in items { if item == id { result = result.append(item * 100) } else { result = result.append(item) } }; result }"
    );
}

#[test]
fn if_without_else() {
    assert_format_snapshot!("fn test() { if condition { do_something(); } }");
}

#[test]
fn if_let_simple() {
    assert_format_snapshot!("fn test(opt: Option<int>) { if let Some(x) = opt { use(x); } }");
}

#[test]
fn if_let_with_else() {
    assert_format_snapshot!(
        "fn test(opt: Option<int>) -> int { if let Some(x) = opt { x } else { 0 } }"
    );
}

#[test]
fn if_let_else_if_let() {
    assert_format_snapshot!(
        "fn test(a: Option<int>, b: Option<int>) -> int { if let Some(x) = a { x } else if let Some(y) = b { y } else { 0 } }"
    );
}

#[test]
fn let_else_simple() {
    assert_format_snapshot!(
        "fn test(opt: Option<int>) -> int { let Some(x) = opt else { return 0; }; x }"
    );
}

#[test]
fn let_else_with_result() {
    assert_format_snapshot!(
        "fn test(res: Result<int, string>) -> int { let Ok(x) = res else { return 0; }; x }"
    );
}

#[test]
fn impl_simple() {
    assert_format_snapshot!("impl Point { fn origin() -> Point { Point { x: 0, y: 0 } } }");
}

#[test]
fn impl_empty() {
    assert_format_snapshot!("impl Point {}");
}

#[test]
fn impl_comment_before_method() {
    assert_format_snapshot!("struct Foo {}\n\nimpl Foo {\n  // test\n  fn foo() {}\n}");
}

#[test]
fn impl_comment_after_method() {
    assert_format_snapshot!("struct Foo {}\n\nimpl Foo {\n  fn foo() {}\n  // test\n}");
}

#[test]
fn try_block_comment_after() {
    assert_format_snapshot!("fn foo() {\n  try {}\n  // comment\n}");
}

#[test]
fn recover_block_comment_after() {
    assert_format_snapshot!("fn foo() {\n  recover {}\n  // comment\n}");
}

#[test]
fn import_single() {
    assert_format_snapshot!("import \"go:fmt\"");
}

#[test]
fn import_multiple_sorted() {
    assert_format_snapshot!("import \"go:os\"\nimport \"go:fmt\"\nimport \"go:io\"");
}

#[test]
fn import_sort_with_prefix() {
    assert_format_snapshot!(
        "import \"go:crypto\"\nimport \"go:crypto/ecdh\"\nimport \"go:io\"\nimport \"go:math/big\""
    );
}

#[test]
fn import_with_leading_comments() {
    assert_format_snapshot!(
        "// Generated by bindgen\n// Source: bytes\n\nimport \"go:io\"\nimport \"go:fmt\""
    );
}

#[test]
fn import_go_and_local_grouped() {
    assert_format_snapshot!(
        "import \"commands\"\nimport \"go:fmt\"\nimport \"display\"\nimport \"go:os\""
    );
}

#[test]
fn import_user_grouping_overridden() {
    assert_format_snapshot!(
        "import \"go:fmt\"\n\nimport \"commands\"\n\nimport \"go:os\"\n\nimport \"display\""
    );
}

#[test]
fn import_comment_between_imports() {
    assert_format_snapshot!(
        "// http helpers\nimport \"go:net/http\"\n// json helpers\nimport \"go:encoding/json\"\n\nfn main() {}"
    );
}

#[test]
fn import_comment_on_import_line() {
    assert_format_snapshot!(
        "import \"go:os\" // needed for Exit\nimport \"go:fmt\"\n\nfn main() {}"
    );
}

#[test]
fn import_after_item_is_hoisted() {
    assert_format_snapshot!(
        "// leading note\nimport \"go:os\"\n\n// section note\nfn main() {}\n\n// note before late import\nimport \"go:fmt\""
    );
}

#[test]
fn import_after_item_alone_is_hoisted() {
    assert_format_snapshot!("fn main() {}\n\nimport alias \"go:fmt\"");
}

#[test]
fn import_after_item_keeps_its_line_comment() {
    assert_format_snapshot!("fn main() {}\n\nimport \"go:fmt\" // why");
}

#[test]
fn import_line_comment_stays_with_its_own_import() {
    assert_format_snapshot!("import \"go:a\"; import \"go:b\" // b\nfn main() {}");
}

#[test]
fn import_split_across_lines_keeps_its_line_comment() {
    assert_format_snapshot!("import\n  \"go:fmt\" // why\nfn main() {}");
}

#[test]
fn import_after_item_keeps_line_comments_on_both_imports() {
    assert_format_snapshot!("import \"go:os\" // for Exit\nfn f() {}\nimport \"go:fmt\" // why");
}

#[test]
fn import_only_local() {
    assert_format_snapshot!("import \"display\"\nimport \"commands\"\nimport \"store\"");
}

#[test]
fn import_only_go() {
    assert_format_snapshot!("import \"go:strings\"\nimport \"go:fmt\"\nimport \"go:os\"");
}

#[test]
fn index_access() {
    assert_format_snapshot!("fn test() { arr[0] }");
}

#[test]
fn interface_simple() {
    assert_format_snapshot!(
        r#"interface Display {
  fn fmt() -> string;
}"#
    );
}

#[test]
fn interface_empty() {
    assert_format_snapshot!("interface Empty {}");
}

#[test]
fn interface_method_with_attribute() {
    assert_format_snapshot!(
        r#"interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Value>>
  fn Put(key: string, val: Ref<Value>)
}"#
    );
}

#[test]
fn interface_with_parent() {
    assert_format_snapshot!(
        r#"interface Reader {
  embed Closable;
  fn read() -> string;
}"#
    );
}

#[test]
fn let_binding() {
    assert_format_snapshot!("fn test() { let x = 42 }");
}

#[test]
fn let_mut_binding() {
    assert_format_snapshot!("fn test() { let mut counter = 0 }");
}

#[test]
fn let_with_type() {
    assert_format_snapshot!("fn test() { let x: int = 42 }");
}

#[test]
fn let_with_inferred_type() {
    assert_format_snapshot!("fn test() { let x: _ = 42 }");
}

#[test]
fn line_breaking_long_function_signature() {
    assert_format_snapshot!(
        "fn process(first_argument: string, second_argument: int, third_argument: bool, fourth_argument: float) -> string { first_argument }"
    );
}

#[test]
fn line_breaking_long_call_args() {
    assert_format_snapshot!(
        "fn test() { some_function(first_argument, second_argument, third_argument, fourth_argument, fifth_argument) }"
    );
}

#[test]
fn line_breaking_long_binary_chain() {
    assert_format_snapshot!(
        "fn test() { first_value + second_value + third_value + fourth_value + fifth_value + sixth_value }"
    );
}

#[test]
fn line_breaking_long_if_condition() {
    assert_format_snapshot!(
        "fn check(n: int, label: string) -> string { if n > 10 && n < 100 && label != \"\" && n % 2 == 0 && n != 42 && n != 7 && n > 0 { return \"yes\" } \"no\" }"
    );
}

#[test]
fn line_breaking_long_while_condition() {
    assert_format_snapshot!(
        "fn test(n: int) { while n > 10 && n < 100 && n % 2 == 0 && n != 42 && n != 7 && n > 0 && n < 9999 { n = n + 1 } }"
    );
}

#[test]
fn line_breaking_long_else_if_condition() {
    assert_format_snapshot!(
        "fn test(n: int, m: int) -> string { if n == 1 { \"one\" } else if n > 10 && n < 100 && m != 42 && n % 2 == 0 && m != 7 && n > 0 && m > 3 { \"two\" } else { \"three\" } }"
    );
}

#[test]
fn line_breaking_long_if_let_scrutinee() {
    assert_format_snapshot!(
        "fn test() -> int { if let Some(v) = first_value + second_value + third_value + fourth_value + fifth_value { v } else { 0 } }"
    );
}

#[test]
fn line_breaking_long_match_subject() {
    assert_format_snapshot!(
        "fn test(n: int) -> string { match n > 10 && n < 100 && n % 2 == 0 && n != 42 && n != 7 && n > 0 && n < 9999 { true => \"t\", false => \"f\" } }"
    );
}

#[test]
fn line_breaking_long_for_iterable() {
    assert_format_snapshot!(
        "fn test() { for x in first_sequence + second_sequence + third_sequence + fourth_sequence_here { print(x) } }"
    );
}

#[test]
fn line_breaking_long_if_condition_call_still_breaks() {
    assert_format_snapshot!(
        "fn test() -> int { if some_function(first_argument, second_argument, third_argument, fourth_argument) { 1 } else { 2 } }"
    );
}

#[test]
fn line_breaking_long_slice() {
    assert_format_snapshot!(
        "fn test() { [first_element, second_element, third_element, fourth_element, fifth_element, sixth_element] }"
    );
}

#[test]
fn line_breaking_wide_character_slice() {
    assert_format_snapshot!(
        "fn main() {\n  let weekdays = [\"日曜日\", \"月曜日\", \"火曜日\", \"水曜日\", \"木曜日\", \"金曜日\", \"土曜日\"]\n  let ascii = [\"aaaaaaa\", \"bbbbbbb\", \"ccccccc\", \"ddddddd\", \"eeeeeee\", \"fffffff\", \"ggggggg\"]\n}"
    );
}

#[test]
fn line_breaking_long_tuple() {
    assert_format_snapshot!(
        "fn test() { (first_long_element, second_long_element, third_long_element, fourth_long_element, fifth_long_element) }"
    );
}

#[test]
fn literal_bool() {
    assert_format_snapshot!("fn test() { true }");
}

#[test]
fn literal_float() {
    assert_format_snapshot!("fn test() { 3.14 }");
}

#[test]
fn literal_float_trailing_zero() {
    assert_format_snapshot!("fn test() { 0.0 }");
}

#[test]
fn literal_float_whole_number() {
    assert_format_snapshot!("fn test() { 6.0 }");
}

#[test]
fn literal_float_scientific_notation() {
    assert_format_snapshot!("const MaxFloat64 = 1.7976931348623157e+308");
}

#[test]
fn literal_int() {
    assert_format_snapshot!("fn test() { 42 }");
}

#[test]
fn literal_string() {
    assert_format_snapshot!("fn test() { \"hello world\" }");
}

#[test]
fn literal_string_with_escapes() {
    assert_format_snapshot!("fn test() { \"hello\\nworld\\t!\" }");
}

#[test]
fn literal_char() {
    assert_format_snapshot!("fn test() { 'a' }");
}

#[test]
fn lambda_simple() {
    assert_format_snapshot!("fn test() { let f = |x| x + 1; }");
}

#[test]
fn lambda_no_params() {
    assert_format_snapshot!("fn test() { let f = || 42; }");
}

#[test]
fn lambda_typed() {
    assert_format_snapshot!("fn test() { let f = |x: int| -> int { x + 1 }; }");
}

#[test]
fn lambda_nested() {
    assert_format_snapshot!("fn test() { let f = |x| |y| x + y; }");
}

#[test]
fn lambda_multi_param() {
    assert_format_snapshot!("fn test() { let f = |a, b, c| a + b + c; }");
}

#[test]
fn lambda_as_last_arg() {
    assert_format_snapshot!("fn test() { map(items, |x| x + 1) }");
}

#[test]
fn lambda_with_block() {
    assert_format_snapshot!("fn test() { let f = |x| { let y = x + 1; y * 2 }; }");
}

#[test]
fn lambda_arg_keeps_params_intact_in_overlong_call() {
    assert_format_snapshot!(
        "fn main() {\n  let handler = some_quite_long_method_name_which_causes_weird_formatting(|a_rather_long_parameter_name| a_rather_long_parameter_name + 1)\n}"
    );
}

#[test]
fn lambda_block_arg_keeps_params_intact_in_overlong_call() {
    assert_format_snapshot!(
        "fn main() {\n  let handler = some_quite_long_method_name_which_causes_weird_formatting(|a_rather_long_parameter_name| { a_rather_long_parameter_name + 1 })\n}"
    );
}

#[test]
fn lambda_block_arg_keeps_params_intact_after_leading_args() {
    assert_format_snapshot!(
        "fn main() {\n  let handler = some_quite_long_method_name(items, |a_rather_long_parameter_name| { a_rather_long_parameter_name + 1 })\n}"
    );
}

#[test]
fn lambda_arg_expands_call_instead_of_wrapping_body() {
    assert_format_snapshot!(
        "fn main() {\n  let z = f(first_arg, |x| a_very_long_name_one_here + a_very_long_name_two_here_x)\n}"
    );
}

#[test]
fn match_arg_expands_call_instead_of_wrapping_subject() {
    assert_format_snapshot!(
        "fn main() {\n  let z = f(first_arg, match a_scrutinee_name_one + a_scrutinee_name_two_here_long { 1 => 2, _ => 3 })\n}"
    );
}

#[test]
fn lambda_arg_hugs_through_nested_call() {
    assert_format_snapshot!(
        "fn f(items: Slice<int>, id: int) -> Result<Slice<int>, string> {\n  Ok(items.map(|t| if t.id == id { models.Task { status: models.Status.Done, ..t } } else { t }))\n}"
    );
}

#[test]
fn lambda_match_body_arg_hugs_call_parens() {
    assert_format_snapshot!("fn test() { items.map(|x| match x { Some(v) => v, None => 0 }) }");
}

#[test]
fn lambda_block_arg_hugs_call_parens() {
    assert_format_snapshot!("fn test() { foo(|x| { x + 1 }) }");
}

#[test]
fn lambda_block_arg_hugs_call_parens_after_leading_args() {
    assert_format_snapshot!("fn test() { foo(a, b, |x| { x + 1 }) }");
}

#[test]
fn loop_break() {
    assert_format_snapshot!("fn test() { loop { break } }");
}

#[test]
fn match_multiline() {
    assert_format_snapshot!(
        "fn test() {\n    match x {\n        Some(a) => a,\n        None => 0,\n    }\n}"
    );
}

#[test]
fn match_simple() {
    assert_format_snapshot!("fn test() { match x { Some(a) => a, None => 0 } }");
}

#[test]
fn match_nested() {
    assert_format_snapshot!(
        "fn test() { match x { Some(a) => match a { 1 => \"one\", _ => \"other\" }, None => \"none\" } }"
    );
}

#[test]
fn match_with_pattern_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  match x {
    Pair(
      a,
      // comment before b
      b,
    ) => a + b,
    _ => 0,
  }
}"#
    );
}

#[test]
fn match_pattern_literal() {
    assert_format_snapshot!("fn test() { match x { 1 => \"one\", 2 => \"two\", _ => \"other\" } }");
}

#[test]
fn match_pattern_struct() {
    assert_format_snapshot!("fn test() { match p { Point { x, y } => x + y } }");
}

#[test]
fn match_pattern_struct_empty() {
    assert_format_snapshot!("fn test() { match p { Empty {} => \"empty\" } }");
}

#[test]
fn match_pattern_struct_rest() {
    assert_format_snapshot!(
        "fn test() { match shape { Shape.Circle { radius, .. } => radius, _ => 0 } }"
    );
}

#[test]
fn match_pattern_struct_renamed() {
    assert_format_snapshot!("fn test() { match p { Point { x: a, y: b } => a + b } }");
}

#[test]
fn match_pattern_tuple() {
    assert_format_snapshot!("fn test() { match pair { (a, b) => a + b } }");
}

#[test]
fn match_pattern_unit() {
    assert_format_snapshot!("fn test() { match u { () => \"unit\" } }");
}

#[test]
fn match_pattern_wildcard() {
    assert_format_snapshot!("fn test() { match x { _ => \"anything\" } }");
}

#[test]
fn match_pattern_slice_empty() {
    assert_format_snapshot!("fn test() { match items { [] => \"empty\", _ => \"not empty\" } }");
}

#[test]
fn match_pattern_slice_fixed() {
    assert_format_snapshot!("fn test() { match items { [a, b, c] => a + b + c, _ => 0 } }");
}

#[test]
fn match_pattern_slice_rest() {
    assert_format_snapshot!("fn test() { match items { [first, .. as rest] => first, [] => 0 } }");
}

#[test]
fn match_pattern_slice_rest_discard() {
    assert_format_snapshot!("fn test() { match items { [first, ..] => first, [] => 0 } }");
}

#[test]
fn method_call() {
    assert_format_snapshot!("fn test() { obj.method() }");
}

#[test]
fn package_multiple_definitions() {
    assert_format_snapshot!(
        "struct Point { x: int, y: int }\n\nfn origin() -> Point { Point { x: 0, y: 0 } }\n\nfn add(a: Point, b: Point) -> Point { Point { x: a.x + b.x, y: a.y + b.y } }"
    );
}

#[test]
fn package_imports_and_definitions() {
    assert_format_snapshot!(
        "import \"go:os\"\nimport \"go:fmt\"\n\nfn main() { fmt.Println(\"hello\") }"
    );
}

#[test]
fn package_only_comments() {
    assert_format_snapshot!("// Generated by bindgen\n// Source: crypto/hkdf");
}

#[test]
fn package_trailing_comment() {
    assert_format_snapshot!(
        r#"fn main() {}

// end of file"#
    );
}

#[test]
fn paren_expression() {
    assert_format_snapshot!("fn test() { (1 + 2) * 3 }");
}

#[test]
fn reference() {
    assert_format_snapshot!("fn test() { &value }");
}

#[test]
fn return_simple() {
    assert_format_snapshot!("fn test() { return 42 }");
}

#[test]
fn return_unit() {
    assert_format_snapshot!("fn test() { return }");
}

#[test]
fn select_simple() {
    assert_format_snapshot!(
        "fn test() {\n    select {\n        let x = rx.Receive() => handle(x),\n        _ => default(),\n    }\n}"
    );
}

#[test]
fn select_send() {
    assert_format_snapshot!(
        r#"fn test() {
  select {
    tx.Send(42) => done(),
    _ => timeout(),
  }
}"#
    );
}

#[test]
fn select_match_receive() {
    assert_format_snapshot!(
        r#"fn test() {
  select {
    match ch.receive() {
      Some(v) => process(v),
      None => handle_close(),
    },
    _ => default(),
  }
}"#
    );
}

#[test]
fn select_match_receive_multiline_arms() {
    assert_format_snapshot!(
        r#"fn test() {
  select {
    match ch.receive() {
      Some(msg) => {
        log(msg);
        process(msg);
      },
      None => cleanup(),
    },
    _ => {},
  }
}"#
    );
}

#[test]
fn select_multiple_with_match() {
    assert_format_snapshot!(
        r#"fn test() {
  select {
    let Some(v) = ch1.receive() => handle(v),
    match ch2.receive() {
      Some(x) => process(x),
      None => close(),
    },
    _ => timeout(),
  }
}"#
    );
}

#[test]
fn slice_empty() {
    assert_format_snapshot!("fn test() { [] }");
}

#[test]
fn slice_simple() {
    assert_format_snapshot!("fn test() { [1, 2, 3] }");
}

#[test]
fn slice_nested() {
    assert_format_snapshot!("fn test() { [[1, 2], [3, 4], [5, 6]] }");
}

#[test]
fn slice_with_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  [
    a,
    // comment before b
    b,
    c,
  ]
}"#
    );
}

#[test]
fn attribute_on_struct() {
    assert_format_snapshot!("#[json]\nstruct Person { name: string }");
}

#[test]
fn attribute_multiple_on_struct() {
    assert_format_snapshot!("#[json]\n#[xml]\nstruct Config { value: int }");
}

#[test]
fn attribute_on_enum() {
    assert_format_snapshot!("#[json]\nenum Shape { Circle, Square }");
}

#[test]
fn attribute_on_field() {
    assert_format_snapshot!(
        r#"struct Person {
  #[json("firstName")]
  first_name: string,
}"#
    );
}

#[test]
fn attribute_with_flag() {
    assert_format_snapshot!(
        r#"struct Item {
  #[json(omitempty)]
  value: int,
}"#
    );
}

#[test]
fn attribute_with_negated_flag() {
    assert_format_snapshot!(
        r#"struct Item {
  #[json(!omitempty)]
  value: int,
}"#
    );
}

#[test]
fn attribute_with_multiple_args() {
    assert_format_snapshot!(
        r#"struct Item {
  #[json(snake_case, omitempty)]
  value: int,
}"#
    );
}

#[test]
fn attribute_with_raw_string() {
    assert_format_snapshot!(
        r#"struct User {
  #[tag(`validate:"required,email"`)]
  email: string,
}"#
    );
}

#[test]
fn attribute_struct_and_fields() {
    assert_format_snapshot!(
        r#"#[json]
struct Person {
  #[json("firstName")]
  first_name: string,
  #[json(omitempty)]
  age: int,
}"#
    );
}

#[test]
fn struct_empty() {
    assert_format_snapshot!("struct Empty {}");
}

#[test]
fn struct_empty_with_comment() {
    assert_format_snapshot!(
        r#"struct Empty {
  // no fields yet
}"#
    );
}

#[test]
fn struct_call_empty() {
    assert_format_snapshot!("fn test() { Empty {} }");
}

#[test]
fn struct_instantiation() {
    assert_format_snapshot!("fn test() { Point { x: 1, y: 2 } }");
}

#[test]
fn struct_instantiation_shorthand() {
    assert_format_snapshot!("fn test() { let x = 1; let y = 2; Point { x, y } }");
}

#[test]
fn struct_instantiation_spread() {
    assert_format_snapshot!("fn test() { Point { x: 1, ..other } }");
}

#[test]
fn struct_instantiation_spread_with_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  Point {
    x: 1,
    // inherit the rest
    ..other
  }
}"#
    );
}

#[test]
fn struct_public() {
    assert_format_snapshot!("pub struct Point { x: int, y: int }");
}

#[test]
fn struct_with_fields() {
    assert_format_snapshot!("struct Point { x: int, y: int }");
}

#[test]
fn struct_with_generics() {
    assert_format_snapshot!("struct Container<T> { value: T }");
}

#[test]
fn struct_pub_fields() {
    assert_format_snapshot!("struct Point { pub x: int, pub y: int }");
}

#[test]
fn struct_mixed_visibility_fields() {
    assert_format_snapshot!(
        "struct Config { pub name: string, secret: string, pub enabled: bool }"
    );
}

#[test]
fn struct_tuple() {
    assert_format_snapshot!("pub struct Format(int)");
}

#[test]
fn struct_multiline_no_trailing_space() {
    assert_format_snapshot!(
        "struct Params {\n  pub alpha: Option<Ref<big.Int>>,\n  pub beta: Option<Ref<big.Int>>,\n  pub gamma: Option<Ref<big.Int>>,\n  pub size: int,\n}"
    );
}

#[test]
fn task_launch() {
    assert_format_snapshot!("fn test() { task do_work() }");
}

#[test]
fn defer_simple() {
    assert_format_snapshot!("fn test() { defer cleanup(); }");
}

#[test]
fn defer_block() {
    assert_format_snapshot!(
        r#"fn test() {
  defer {
    cleanup();
  };
}"#
    );
}

#[test]
fn defer_multiple() {
    assert_format_snapshot!(
        r#"fn test() {
  defer {
    first();
  };
  defer {
    second();
  };
  work();
}"#
    );
}

#[test]
fn range_exclusive() {
    assert_format_snapshot!("fn test() { 0..10 }");
}

#[test]
fn range_inclusive() {
    assert_format_snapshot!("fn test() { 0..=10 }");
}

#[test]
fn range_in_for() {
    assert_format_snapshot!("fn test() { for i in 0..3 { print(i) } }");
}

#[test]
fn cast_simple() {
    assert_format_snapshot!("fn test() { x as int }");
}

#[test]
fn cast_with_generic() {
    assert_format_snapshot!("fn test() { value as Option<int> }");
}

#[test]
fn propagate_expression() {
    assert_format_snapshot!("fn test() { fallible()? }");
}

#[test]
fn tuple_simple() {
    assert_format_snapshot!("fn test() { (1, 2, 3) }");
}

#[test]
fn tuple_with_comment() {
    assert_format_snapshot!(
        r#"fn test() {
  (
    a,
    // comment before b
    b,
    c,
  )
}"#
    );
}

#[test]
fn type_alias_generic() {
    assert_format_snapshot!("type Result<T> = Option<T>");
}

#[test]
fn type_alias_simple() {
    assert_format_snapshot!("type UserId = int");
}

#[test]
fn type_alias_function() {
    assert_format_snapshot!("type Handler = fn(int, string) -> bool");
}

#[test]
fn type_alias_function_without_return() {
    assert_format_snapshot!("type Handler = fn(int, string)");
}

#[test]
fn function_type_param_without_return() {
    assert_format_snapshot!("fn a(f: fn(int)) {}");
}

#[test]
fn function_type_param_with_unit_return() {
    assert_format_snapshot!("fn a(f: fn(int) -> ()) {}");
}

#[test]
fn type_alias_opaque() {
    assert_format_snapshot!("type   Point");
}

#[test]
fn type_alias_opaque_generic() {
    assert_format_snapshot!("type  Slice<  T  >");
}

#[test]
fn unary_negation() {
    assert_format_snapshot!("fn test() { -42 }");
}

#[test]
fn unary_not() {
    assert_format_snapshot!("fn test() { !flag }");
}

#[test]
fn unary_deref() {
    assert_format_snapshot!("fn test() { ptr.* }");
}

#[test]
fn unit_literal() {
    assert_format_snapshot!("fn test() { () }");
}

#[test]
fn while_loop() {
    assert_format_snapshot!("fn test() { while condition { do_something() } }");
}

#[test]
fn while_let_simple() {
    assert_format_snapshot!("fn test(opt: Option<int>) { while let Some(x) = opt { use(x); } }");
}

#[test]
fn while_let_tuple_pattern() {
    assert_format_snapshot!(
        "fn test(opt: Option<(int, int)>) { while let Some((a, b)) = opt { use(a + b); } }"
    );
}

#[test]
fn or_pattern_simple() {
    assert_format_snapshot!("fn test() { match x { 1 | 2 | 3 => \"small\", _ => \"other\" } }");
}

#[test]
fn or_pattern_enum() {
    assert_format_snapshot!(
        "fn test() { match color { Red | Green => \"warm\", Blue => \"cool\" } }"
    );
}

#[test]
fn or_pattern_with_binding() {
    assert_format_snapshot!("fn test() { match opt { Some(x) | Some(x) => x, None => 0 } }");
}

#[test]
fn or_pattern_bound_with_as_keeps_parentheses() {
    assert_format_snapshot!(
        r#"fn test() {
  match e {
    (KeyDown(k) | KeyUp(k)) as key => k,
    Some((A | B) as x) => 1,
    _ => 0,
  }
}"#
    );
}

#[test]
fn or_pattern_multiline() {
    assert_format_snapshot!(
        r#"fn test() {
  match x {
    1 | 2 | 3 => "small",
    4 | 5 | 6 => "medium",
    _ => "large",
  }
}"#
    );
}

#[test]
fn or_pattern_strings() {
    assert_format_snapshot!(
        "fn test() { match s { \"yes\" | \"y\" => true, \"no\" | \"n\" => false, _ => false } }"
    );
}

#[test]
fn compound_assignment_add() {
    assert_format_snapshot!("fn test() { x += 5 }");
}

#[test]
fn compound_assignment_sub() {
    assert_format_snapshot!("fn test() { x -= 3 }");
}

#[test]
fn compound_assignment_mul() {
    assert_format_snapshot!("fn test() { x *= 2 }");
}

#[test]
fn compound_assignment_div() {
    assert_format_snapshot!("fn test() { x /= 4 }");
}

#[test]
fn compound_assignment_rem() {
    assert_format_snapshot!("fn test() { x %= 3 }");
}

#[test]
fn compound_assignment_bitand() {
    assert_format_snapshot!("fn test() { x &= 3 }");
}

#[test]
fn compound_assignment_bitor() {
    assert_format_snapshot!("fn test() { x |= 3 }");
}

#[test]
fn compound_assignment_bitxor() {
    assert_format_snapshot!("fn test() { x ^= 3 }");
}

#[test]
fn compound_assignment_bitandnot() {
    assert_format_snapshot!("fn test() { x &^= 3 }");
}

#[test]
fn compound_assignment_shiftleft() {
    assert_format_snapshot!("fn test() { x <<= 2 }");
}

#[test]
fn compound_assignment_shiftright() {
    assert_format_snapshot!("fn test() { x >>= 2 }");
}

#[test]
fn method_chain_two_calls() {
    assert_format_snapshot!(
        "fn test() { let result = Some(42).map(|x: int| -> int { x * 2 }).unwrap_or(0) }"
    );
}

#[test]
fn method_chain_short_stays_inline() {
    assert_format_snapshot!("fn test() { foo.bar().baz() }");
}

#[test]
fn method_chain_comment_between_segments() {
    assert_format_snapshot!(
        "fn test() { let foo = [5, 5, 5].map(|x| x * 2) // .filter(|x| x % 2 == 0)\n.fold(0, |acc, x| acc + x) }"
    );
}

#[test]
fn method_chain_comment_before_single_segment() {
    assert_format_snapshot!(
        "fn test() { let foo = [5, 5, 5] // .map(|x| x * 2)\n// .filter(|x| x % 2 == 0)\n.fold(0, |acc, x| acc + x) }"
    );
}

#[test]
fn method_chain_comment_inside_receiver_slice() {
    assert_format_snapshot!(
        "fn test() { [\"Lilian\", // comment\n\"Lisette\", // comment\n\"Lisa\"].length() }"
    );
}

#[test]
fn method_chain_comment_inside_parenthesized_receiver() {
    assert_format_snapshot!(
        "fn test() { (first_value + // receiver detail\nsecond_value).combine() }"
    );
}

#[test]
fn unit_return_type_annotation() {
    assert_format_snapshot!("fn do_nothing() -> () { () }");
}

#[test]
fn unit_in_result_type_param() {
    assert_format_snapshot!("fn fallible() -> Result<(), string> { Ok(()) }");
}

#[test]
fn unit_in_option_type_param() {
    assert_format_snapshot!("fn maybe() -> Option<()> { Some(()) }");
}

#[test]
fn function_with_mut_parameter() {
    assert_format_snapshot!(
        "fn process(items: mut Slice<int>, count: int) -> Slice<int> { items }"
    );
}

#[test]
fn call_with_spread_arg() {
    assert_format_snapshot!("fn test() { foo(args...) }");
}

#[test]
fn call_with_leading_args_and_spread_arg() {
    assert_format_snapshot!("fn test() { foo(a, b, args...) }");
}

#[test]
fn raw_string_roundtrip() {
    assert_format_snapshot!(r#"fn test() { let x = r"a\nb" }"#);
}

#[test]
fn raw_string_with_regex_roundtrip() {
    assert_format_snapshot!(r#"fn test() { let re = r"([a-zA-Z])(\d)" }"#);
}

#[test]
fn raw_string_with_windows_path_roundtrip() {
    assert_format_snapshot!(r#"fn test() { let p = r"C:\Users\me" }"#);
}

#[test]
fn format_string_multiline_roundtrip() {
    assert_format_snapshot!("fn test() { let s = \"a\nb\"; foo(s) }");
}

#[test]
fn format_raw_string_multiline_roundtrip() {
    assert_format_snapshot!("fn test() { let s = r\"a\nb\"; foo(s) }");
}

#[test]
fn format_fstring_multiline_text_roundtrip() {
    assert_format_snapshot!("fn test() { let s = f\"hello\n{name}\nworld\" }");
}

#[test]
fn format_multiline_string_in_call_forces_arg_wrap() {
    assert_format_snapshot!(
        "fn test() { foo(\"a\nb\", very_long_argument_name_that_should_force_wrapping_because_it_is_extremely_long, another_argument_name_that_is_also_long) }"
    );
}

#[test]
fn format_fstring_long_interpolation_stays_single_line() {
    assert_format_snapshot!(
        "fn test() { let msg = f\"You cannot use another ender pearl for {shared.format_duration(remaining)}.\" }"
    );
}

#[test]
fn format_fstring_interpolation_many_args_stays_single_line() {
    assert_format_snapshot!(
        "fn test() { let msg = f\"result {compute(first_argument, second_argument, third_argument, fourth_argument)}\" }"
    );
}

#[test]
fn format_fstring_struct_call_interpolation_stays_single_line() {
    assert_format_snapshot!(
        "fn test() { let msg = f\"point {Point { x: some_long_value_here, y: another_long_value_here, z: third_value }}\" }"
    );
}

#[test]
fn format_fstring_match_interpolation_stays_single_line() {
    assert_format_snapshot!("fn test() { let m = f\"v {match x { 1 => \"a\", _ => \"b\" }}\" }");
}

#[test]
fn format_fstring_block_interpolation_stays_single_line() {
    assert_format_snapshot!("fn test() { let b = f\"v { { let a = 1; a } }\" }");
}

#[test]
fn format_fstring_empty_block_interpolation_stays_single_line() {
    assert_format_snapshot!("fn test() { let e = f\"v { {} }\" }");
}

#[test]
fn comment_inside_or_pattern() {
    assert_format_snapshot!(
        "fn f(x: int) -> int {\n  match x {\n    1 |\n    // standalone comment\n    2 |\n    3 => 1,\n    _ => 0,\n  }\n}"
    );
}

#[test]
fn comment_between_select_arms() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0,\n    },\n    // between select arms\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_between_fn_params() {
    assert_format_snapshot!("fn f(\n  a: int,\n  // between params\n  b: int,\n) -> int { a + b }");
}

#[test]
fn comment_before_first_fn_param() {
    assert_format_snapshot!(
        "fn f(\n  // before first param\n  a: int,\n  b: int,\n) -> int { a + b }"
    );
}

#[test]
fn comment_between_lambda_params() {
    assert_format_snapshot!(
        "fn f() -> int {\n  let g = |\n    a: int,\n    // between lambda params\n    b: int,\n  | a + b\n  g(1, 2)\n}"
    );
}

#[test]
fn comment_between_enum_variants() {
    assert_format_snapshot!("enum E {\n  A,\n  // between variants\n  B,\n  C,\n}");
}

#[test]
fn comment_trailing_in_enum_body() {
    assert_format_snapshot!("enum E {\n  A,\n  B,\n  // trailing\n}");
}

#[test]
fn comment_before_first_enum_variant() {
    assert_format_snapshot!("enum E {\n  // before A\n  A,\n  B,\n}");
}

#[test]
fn doc_comment_on_enum_variant() {
    assert_format_snapshot!(
        "/// Enum doc\nenum Color {\n  /// Doc for R\n  R,\n  /// Doc for G\n  G,\n  /// Doc for B\n  B,\n}"
    );
}

#[test]
fn comment_between_interface_methods() {
    assert_format_snapshot!("interface I {\n  fn first()\n  // between methods\n  fn second()\n}");
}

#[test]
fn comment_trailing_in_interface_body() {
    assert_format_snapshot!("interface I {\n  fn first()\n  fn second()\n  // trailing\n}");
}

#[test]
fn comment_before_first_interface_method() {
    assert_format_snapshot!("interface I {\n  // before first method\n  fn first()\n}");
}

#[test]
fn comment_between_field_attributes() {
    assert_format_snapshot!(
        "struct S {\n  #[a]\n  // between attributes\n  #[b]\n  pub name: string,\n}"
    );
}

#[test]
fn comment_between_attr_and_struct_definition() {
    assert_format_snapshot!("struct A {}\n\n#[attr]\n// between attr and struct decl\nstruct B {}");
}

#[test]
fn comment_between_attribute_and_type_alias_definition() {
    assert_format_snapshot!("#[go(alias)]\n// alias detail\ntype UserId = int");
}

#[test]
fn comment_between_attr_and_fn_definition() {
    assert_format_snapshot!("#[attr]\n// between attr and fn\nfn f() {}");
}

#[test]
fn comment_trailing_in_fn_body() {
    assert_format_snapshot!("fn f() {\n  let x = 1\n  x\n  // trailing in fn body\n}");
}

#[test]
fn comment_trailing_in_match_block() {
    assert_format_snapshot!(
        "fn f(x: int) -> int {\n  match x {\n    1 => 1,\n    _ => 0,\n    // trailing in match block\n  }\n}"
    );
}

#[test]
fn comment_trailing_in_block_body() {
    assert_format_snapshot!("fn f() -> int {\n  let x = 1\n  // trailing in block\n}");
}

#[test]
fn comment_trailing_in_loop_body() {
    assert_format_snapshot!("fn f() {\n  loop {\n    break\n    // trailing in loop body\n  }\n}");
}

#[test]
fn comment_trailing_in_select_block() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0,\n    },\n    _ => 1,\n    // trailing\n  }\n}"
    );
}

#[test]
fn comment_trailing_same_line_on_top_level_item() {
    assert_format_snapshot!("fn h() {} // trailing\nfn i() {}");
}

#[test]
fn comment_between_attr_and_struct_field() {
    assert_format_snapshot!("struct S {\n  #[a]\n  // between attr and field\n  x: int,\n}");
}

#[test]
fn comment_between_attr_and_interface_method() {
    assert_format_snapshot!("interface I {\n  #[a]\n  // between attr and method\n  fn first()\n}");
}

#[test]
fn comment_blank_line_preserved_between_top_level_comments() {
    assert_format_snapshot!("fn a() {}\n// first\n\n// second\nfn b() {}");
}

#[test]
fn comment_before_interface_parent() {
    assert_format_snapshot!("interface I {\n  // before parent\n  embed A\n  fn first()\n}");
}

#[test]
fn comment_between_interface_parents() {
    assert_format_snapshot!(
        "interface I {\n  embed A\n  // between parents\n  embed B\n  fn first()\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_match_arm() {
    assert_format_snapshot!(
        "fn f(x: int) -> int {\n  match x {\n    1 => 1, // trailing arm\n    2 => 2,\n    _ => 0,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_select_arm() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0,\n    }, // trailing arm\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_enum_variant() {
    assert_format_snapshot!("enum E {\n  A, // trailing variant\n  B,\n  C,\n}");
}

#[test]
fn comment_same_line_trailing_on_interface_parent() {
    assert_format_snapshot!(
        "interface I {\n  embed A // trailing parent\n  embed B\n  fn first()\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_interface_method() {
    assert_format_snapshot!("interface I {\n  fn first() // trailing method\n  fn second()\n}");
}

#[test]
fn comment_blank_line_preserved_between_struct_field_groups() {
    assert_format_snapshot!("struct S {\n  x: int, // trailing\n\n  // second\n  y: int,\n}");
}

#[test]
fn comment_same_line_trailing_on_nested_match_arm_in_select() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v, // trailing nested arm\n      None => 0,\n    },\n  }\n}"
    );
}

#[test]
fn comment_blank_line_below_leading_in_enum() {
    assert_format_snapshot!("enum E {\n  A,\n  // about B\n\n  B,\n}");
}

#[test]
fn comment_blank_line_below_leading_in_match() {
    assert_format_snapshot!(
        "fn f(x: int) -> int {\n  match x {\n    1 => 1,\n    // about 2\n\n    2 => 2,\n    _ => 0,\n  }\n}"
    );
}

#[test]
fn comment_blank_line_below_leading_in_interface() {
    assert_format_snapshot!("interface I {\n  fn first()\n  // about second\n\n  fn second()\n}");
}

#[test]
fn comment_blank_line_below_leading_in_struct() {
    assert_format_snapshot!("struct S {\n  a: int,\n  // about b\n\n  b: int,\n}");
}

#[test]
fn comment_trailing_inside_struct_no_blank() {
    assert_format_snapshot!("struct S {\n  a: int,\n  // trailing\n}");
}

#[test]
fn comment_trailing_inside_struct_with_blank() {
    assert_format_snapshot!("struct S {\n  a: int,\n\n  // trailing\n}");
}

#[test]
fn comment_trailing_inside_nested_match_in_select() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0,\n      // trailing nested block\n    },\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_last_nested_match_arm_in_select() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0, // trailing last nested arm\n    },\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_with_close_brace_inside_nested_match_in_select() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0,\n      // contains } early\n      // still nested\n    },\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_with_close_brace_on_last_nested_match_arm() {
    assert_format_snapshot!(
        "fn f(c: Channel<int>) -> int {\n  select {\n    match c.receive() {\n      Some(v) => v,\n      None => 0, // contains } early\n    },\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_impl_method() {
    assert_format_snapshot!("struct Foo {}\n\nimpl Foo {\n  fn a() {} // trailing\n  fn b() {}\n}");
}

#[test]
fn comment_same_line_trailing_on_tuple_pattern_element() {
    assert_format_snapshot!(
        "fn f(x: (int, int)) -> int {\n  match x {\n    (1, // trailing tuple elem\n    2) => 0,\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_struct_pattern_field() {
    assert_format_snapshot!(
        "struct Point { x: int, y: int }\n\nfn f(p: Point) -> int {\n  match p {\n    Point { x: 1, // trailing struct field\n    y: 2 } => 0,\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_slice_pattern_element() {
    assert_format_snapshot!(
        "fn f() -> int {\n  match [1, 2] {\n    [a, // trailing slice elem\n    b] => a + b,\n    _ => 0,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_enum_variant_pattern_element() {
    assert_format_snapshot!(
        "enum E { Pair(int, int), Other }\n\nfn f(e: E) -> int {\n  match e {\n    Pair(a, // trailing variant payload\n    b) => a + b,\n    Other => 0,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_before_slice_rest_bind() {
    assert_format_snapshot!(
        "fn test() {\n  match items {\n    [first, // trailing\n    .. as rest] => first,\n    [] => 0,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_before_slice_rest_discard() {
    assert_format_snapshot!(
        "fn test() {\n  match items {\n    [first, // trailing\n    ..] => first,\n    [] => 0,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_before_struct_pattern_rest() {
    assert_format_snapshot!(
        "struct Point { x: int, y: int, z: int }\n\nfn f(p: Point) -> int {\n  match p {\n    Point { x: 1, // trailing\n    .. } => 0,\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_before_enum_variant_pattern_rest() {
    assert_format_snapshot!(
        "enum E { Triple(int, int, int), Other }\n\nfn f(e: E) -> int {\n  match e {\n    Triple(1, // trailing\n    ..) => 0,\n    _ => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_trailing_on_only_struct_field() {
    assert_format_snapshot!("struct S {\n  x: int, // trailing\n}");
}

#[test]
fn comment_same_line_trailing_on_last_struct_field() {
    assert_format_snapshot!("struct S {\n  a: int,\n  b: int, // trailing\n}");
}

#[test]
fn comment_same_line_trailing_before_call_spread_arg() {
    assert_format_snapshot!("fn f(args: Slice<int>) {\n  foo(1, // trailing\n  args...)\n}");
}

#[test]
fn comment_same_line_trailing_before_struct_spread() {
    assert_format_snapshot!(
        "struct Point { x: int, y: int }\n\nfn f(other: Point) -> Point {\n  Point { x: 1, // trailing\n  ..other }\n}"
    );
}

#[test]
fn comment_same_line_trailing_between_call_args() {
    assert_format_snapshot!("fn f() {\n  foo(a, // trailing\n  b, c)\n}");
}

#[test]
fn comment_same_line_trailing_before_inlinable_last_arg() {
    assert_format_snapshot!("fn f() {\n  foo(a, b, // trailing\n  |x| { x + 1 })\n}");
}

#[test]
fn struct_embedded_field() {
    assert_format_snapshot!("struct Outer {\n  embed Base,\n  embed Ref<Other>,\n  extra: int,\n}");
}

#[test]
fn comment_same_line_trailing_between_statements() {
    assert_format_snapshot!(
        r#"fn test() {
  let x = 1 // trailing on x
  let y = 2
}"#
    );
}

#[test]
fn comment_same_line_trailing_on_last_of_inline_statements() {
    assert_format_snapshot!(
        r#"fn test() {
  let x = 1; let y = 2; // trailing on y
  let z = 3
}"#
    );
}

#[test]
fn mixed_trailing_and_leading_statement_comments() {
    assert_format_snapshot!(
        r#"fn test() {
  let x = 1 // trailing on x
  // leading for y
  let y = 2
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_statements_with_blank_line() {
    assert_format_snapshot!(
        r#"fn test() {
  let x = 1 // trailing on x

  // leading for y
  let y = 2
}"#
    );
}

#[test]
fn comment_same_line_trailing_after_expression_and_block_statements() {
    assert_format_snapshot!(
        r#"fn test() {
  foo() // trailing on call
  x = 2 // trailing on assignment
  if ready {
    bar() // inside block
  } // trailing on if
  baz()
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_fn_params() {
    assert_format_snapshot!(
        r#"fn test(
  a: int, // trailing on a
  b: int,
) -> int {
  a + b
}"#
    );
}

#[test]
fn mixed_trailing_and_leading_fn_param_comments() {
    assert_format_snapshot!(
        r#"fn test(
  a: int, // trailing on a
  // leading for b
  b: int,
) -> int {
  a + b
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_lambda_params() {
    assert_format_snapshot!(
        r#"fn test() {
  let f = |
    a: int, // trailing on a
    b: int,
  | a + b
  f(1, 2)
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_interface_method_params() {
    assert_format_snapshot!(
        r#"interface Adder {
  fn add(
    a: int, // trailing on a
    b: int,
  ) -> int
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_slice_elements() {
    assert_format_snapshot!(
        r#"fn test() {
  let xs = [
    1, // trailing on first
    // leading for second
    2,
  ]
}"#
    );
}

#[test]
fn comment_same_line_trailing_between_tuple_elements() {
    assert_format_snapshot!(
        r#"fn test() {
  let pair = (
    1, // trailing on first
    // leading for second
    2,
  )
}"#
    );
}

#[test]
fn file_comment_block() {
    assert_format_snapshot!(
        "//! Copyright 2026 Acme Corp.\n//! SPDX-License-Identifier: Apache-2.0\n\nimport \"go:fmt\"\n\nfn main() {\n  fmt.Println(1)\n}"
    );
}

#[test]
fn file_comment_only() {
    assert_format_snapshot!("//! Header only.");
}

#[test]
fn file_comment_with_bare_line() {
    assert_format_snapshot!(
        "//! Copyright 2026 Acme Corp.\n//!\n//! Second paragraph.\n\nfn main() {\n  let _ = 1\n}"
    );
}

#[test]
fn file_comment_before_item_without_imports() {
    assert_format_snapshot!("//! Header.\nfn main() {\n  let _ = 1\n}");
}

#[test]
fn file_comment_followed_by_regular_comment() {
    assert_format_snapshot!("//! Header.\n\n// section note\nfn main() {\n  let _ = 1\n}");
}

#[test]
fn shebang_with_imports() {
    assert_format_snapshot!(
        "#!/usr/bin/env -S lis run\n\nimport \"go:fmt\"\n\nfn main() {\n  fmt.Println(1)\n}"
    );
}

#[test]
fn shebang_gains_a_blank_line_below() {
    assert_format_snapshot!("#!/usr/bin/env -S lis run\nfn main() {\n  let _ = 1\n}");
}

#[test]
fn shebang_above_a_file_comment() {
    assert_format_snapshot!(
        "#!/usr/bin/env -S lis run\n//! A tool.\n\nimport \"go:fmt\"\n\nfn main() {\n  fmt.Println(1)\n}"
    );
}

#[test]
fn shebang_only() {
    assert_format_snapshot!("#!/usr/bin/env -S lis run");
}

#[test]
fn writable_qualifier_types() {
    assert_format_snapshot!(
        "struct Batch { items: mut Slice<int>, tags: Slice<string> }\nfn fill(data: mut Slice<int>) -> mut Slice<int> { data }"
    );
}

#[test]
fn writable_qualifier_nested_type_argument() {
    assert_format_snapshot!("fn rows(data: mut Slice<mut Slice<int>>) -> int { 0 }");
}

#[test]
fn pipeline_breaks_before_step_that_does_not_fit() {
    assert_format_snapshot!(
        "fn test() {\n  let x = some_long_value_name |> transform_with_a_long_function_name(argument_one)\n}"
    );
}

#[test]
fn comment_same_line_as_match_brace_leads_first_arm() {
    assert_format_snapshot!("fn test() {\n  match p { // c\n    a => 1,\n  }\n}");
}

#[test]
fn comment_in_empty_match() {
    assert_format_snapshot!("fn test() {\n  match p {\n    // only\n  }\n}");
}

#[test]
fn comment_in_empty_select() {
    assert_format_snapshot!("fn test() {\n  select {\n    // only\n  }\n}");
}

#[test]
fn comment_in_empty_enum() {
    assert_format_snapshot!("enum E {\n  // only\n}");
}

#[test]
fn comment_in_empty_interface() {
    assert_format_snapshot!("interface I {\n  // only\n}");
}

#[test]
fn comment_in_empty_impl() {
    assert_format_snapshot!("struct S {}\n\nimpl S {\n  // only\n}");
}

#[test]
fn comment_same_line_after_last_let_tuple_pattern_element() {
    assert_format_snapshot!("fn test() {\n  let (a, b // c\n  ) = t\n}");
}

#[test]
fn comment_same_line_after_last_enum_variant_pattern_field() {
    assert_format_snapshot!(
        "fn test() {\n  match p {\n    Some(a // c\n    ) => 1,\n    _ => 2,\n  }\n}"
    );
}

#[test]
fn comment_same_line_after_last_struct_pattern_field() {
    assert_format_snapshot!("fn test() {\n  match p {\n    Point { x, y // c\n    } => 1,\n  }\n}");
}

#[test]
fn comment_same_line_after_last_slice_pattern_element() {
    assert_format_snapshot!(
        "fn test() {\n  match items {\n    [a, b // c\n    ] => 1,\n    _ => 2,\n  }\n}"
    );
}

#[test]
fn comment_same_line_after_slice_pattern_rest_binding() {
    assert_format_snapshot!(
        "fn test() {\n  match items {\n    [a, .. as rest // c\n    ] => 1,\n    _ => 2,\n  }\n}"
    );
}

#[test]
fn comment_same_line_after_struct_pattern_rest() {
    assert_format_snapshot!(
        "fn test() {\n  match p {\n    Point { x, .. // c\n    } => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_after_last_nested_tuple_pattern_element() {
    assert_format_snapshot!(
        "fn test() {\n  match p {\n    (a, (b, c // inner\n    )) => 1,\n  }\n}"
    );
}

#[test]
fn comments_own_line_before_tuple_pattern_close() {
    assert_format_snapshot!(
        "fn test() {\n  match p {\n    (a, // mid\n    b\n    // own line\n\n    // second\n    ) => 1,\n  }\n}"
    );
}

#[test]
fn comment_in_empty_slice_pattern() {
    assert_format_snapshot!(
        "fn test() {\n  match items {\n    [\n      // only\n    ] => 1,\n    _ => 2,\n  }\n}"
    );
}

#[test]
fn method_chain_comment_before_member_with_later_comment() {
    assert_format_snapshot!("fn test() {\n  foo\n    // c\n    .bar() // after\n}");
}

#[test]
fn comment_same_line_on_last_top_level_item() {
    assert_format_snapshot!("fn a() {} // a\n\nfn main() {} // c");
}

#[test]
fn comment_same_line_and_below_last_top_level_item() {
    assert_format_snapshot!("fn main() {} // c\n\n// d");
}

#[test]
fn match_with_no_arms() {
    assert_format_snapshot!("fn test(p: int) {\n  match p {}\n}");
}

#[test]
fn select_with_no_arms() {
    assert_format_snapshot!("fn test() {\n  select {}\n}");
}

#[test]
fn comment_in_empty_enum_variant_pattern() {
    assert_format_snapshot!(
        "fn test(e: E) -> int {\n  match e {\n    A(\n      // c\n    ) => 1,\n    _ => 2,\n  }\n}"
    );
}

#[test]
fn comment_in_empty_struct_pattern() {
    assert_format_snapshot!(
        "fn test(p: P) -> int {\n  match p {\n    P {\n      // c\n    } => 1,\n  }\n}"
    );
}

#[test]
fn comment_in_unit_pattern() {
    assert_format_snapshot!(
        "fn test(u: ()) -> int {\n  match u {\n    (\n      // c\n    ) => 1,\n  }\n}"
    );
}

#[test]
fn comment_same_line_after_last_call_argument() {
    assert_format_snapshot!("fn test() {\n  foo(\n    a,\n    b, // c\n  )\n}");
}

#[test]
fn comment_same_line_after_last_method_call_argument() {
    assert_format_snapshot!(
        "fn test() {\n  x.foo(\n    a,\n    b, // c\n  ).bar(\n    a, // d\n  )\n}"
    );
}

#[test]
fn comment_same_line_after_call_spread_argument() {
    assert_format_snapshot!("fn test() {\n  foo(\n    xs..., // c\n  )\n}");
}

#[test]
fn comment_own_line_before_call_close() {
    assert_format_snapshot!("fn test() {\n  foo(\n    a,\n    // c\n  )\n}");
}

#[test]
fn comment_in_empty_call() {
    assert_format_snapshot!("fn test() {\n  foo(\n    // c\n  )\n}");
}

#[test]
fn comment_same_line_after_last_slice_element() {
    assert_format_snapshot!("fn test() {\n  let s = [\n    1,\n    2, // c\n  ]\n}");
}

#[test]
fn comment_in_empty_slice() {
    assert_format_snapshot!("fn test() {\n  let s = [\n    // c\n  ]\n}");
}

#[test]
fn comment_same_line_after_last_tuple_element() {
    assert_format_snapshot!("fn test() {\n  let t = (\n    1,\n    2, // c\n  )\n}");
}

#[test]
fn comment_in_unit_expression() {
    assert_format_snapshot!("fn test() {\n  let t = (\n    // c\n  )\n}");
}

#[test]
fn comment_same_line_after_last_struct_literal_field() {
    assert_format_snapshot!("fn test() {\n  let p = P {\n    a: 1,\n    b: 2, // c\n  }\n}");
}

#[test]
fn comment_same_line_after_last_function_parameter() {
    assert_format_snapshot!("fn test(\n  a: int,\n  b: fn(int) -> int, // c\n) {}");
}

#[test]
fn comment_in_empty_function_parameters() {
    assert_format_snapshot!("fn test<T>(\n  // c\n) -> int {\n  1\n}");
}

#[test]
fn comment_same_line_after_last_lambda_parameter() {
    assert_format_snapshot!("fn test() {\n  let h = |\n    x: int, // c\n  | x\n}");
}

#[test]
fn comment_same_line_after_last_interface_method_parameter() {
    assert_format_snapshot!(
        "interface I {\n  fn a(\n    x: int, // c\n  ) -> int\n  fn b(\n    // c\n  )\n}"
    );
}

#[test]
fn comment_same_line_after_last_lambda_call_argument() {
    assert_format_snapshot!("fn test() {\n  foo(a, |x| {\n    x\n  }, // c\n  )\n}");
}

#[test]
fn comment_own_line_after_last_lambda_call_argument() {
    assert_format_snapshot!("fn test() {\n  foo(a, |x| {\n    x\n  },\n  // c\n  )\n}");
}

#[test]
fn comment_before_only_call_spread_argument() {
    assert_format_snapshot!("fn test() {\n  foo(\n    // c\n    xs...\n  )\n}");
}

#[test]
fn comment_in_empty_lambda_parameters() {
    assert_format_snapshot!("fn test() {\n  let g = | // c\n  | 1\n}");
}

#[test]
fn comment_in_empty_parameters_after_generic_bound_with_parentheses() {
    assert_format_snapshot!("fn test<F: fn() -> int>(\n  // c\n) {}");
}
