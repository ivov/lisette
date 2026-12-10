use crate::_harness::go::{
    GO_MODULE, go_available, prelude_dir, read_go_toolchain, repo_root, write_go_mod,
};
use crate::_harness::go_types::fresh_dir;
use crate::generated::{Program, run_programs};

use std::collections::BTreeSet;
use std::fs;
use std::iter;

struct Method {
    call: &'static str,
    expected: &'static str,
    helpers: &'static str,
}

struct Shape {
    name: &'static str,
    imports: &'static [&'static str],
    declarations: &'static str,
    constructor: &'static str,
    ty: &'static str,
    field_ty: &'static str,
    value: &'static str,
    other_value: &'static str,
    measure: &'static str,
    expected: &'static str,
    other_expected: &'static str,
    helpers: &'static str,
    clonable: bool,
    method: Option<Method>,
    extra_arguments: &'static str,
    extra_patterns: &'static str,
    lisette_impl: bool,
}

const BASE: Shape = Shape {
    name: "",
    imports: &[],
    declarations: "",
    constructor: "",
    ty: "",
    field_ty: "",
    value: "",
    other_value: "",
    measure: "{x}",
    expected: "",
    other_expected: "",
    helpers: "",
    clonable: false,
    method: None,
    extra_arguments: "",
    extra_patterns: "",
    lisette_impl: false,
};

const NT: &[&str] = &["go:lisette/go_tests/nt"];

const SHAPES: &[Shape] = &[
    Shape {
        name: "go_duration",
        imports: &["go:time"],
        constructor: "time.Duration",
        ty: "time.Duration",
        field_ty: "int64",
        value: "5",
        other_value: "7",
        expected: "5",
        other_expected: "7",
        method: Some(Method {
            call: "n.String()",
            expected: r#""5ns""#,
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_dir",
        imports: &["go:net/http"],
        constructor: "http.Dir",
        ty: "http.Dir",
        field_ty: "string",
        value: r#""a""#,
        other_value: r#""b""#,
        expected: r#""a""#,
        other_expected: r#""b""#,
        ..BASE
    },
    Shape {
        name: "go_flag",
        imports: &["go:encoding/asn1"],
        constructor: "asn1.Flag",
        ty: "asn1.Flag",
        field_ty: "bool",
        value: "true",
        other_value: "false",
        expected: "true",
        other_expected: "false",
        ..BASE
    },
    Shape {
        name: "go_int_slice",
        imports: &["go:sort"],
        constructor: "sort.IntSlice",
        ty: "sort.IntSlice",
        field_ty: "Slice<int>",
        value: "[3, 1, 2]",
        other_value: "[1]",
        measure: "({x}).length()",
        expected: "3",
        other_expected: "1",
        clonable: true,
        method: Some(Method {
            call: "n.Len()",
            expected: "3",
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_ip",
        imports: &["go:net"],
        constructor: "net.IP",
        ty: "net.IP",
        field_ty: "Slice<byte>",
        value: "[1, 2, 3, 4]",
        other_value: "[1]",
        measure: "({x}).length()",
        expected: "4",
        other_expected: "1",
        clonable: true,
        method: Some(Method {
            call: "n.String()",
            expected: r#""1.2.3.4""#,
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_values",
        imports: &["go:net/url"],
        constructor: "url.Values",
        ty: "url.Values",
        field_ty: "Map<string, Slice<string>>",
        value: "one_entry()",
        other_value: "two_entries()",
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        helpers: r#"fn one_entry() -> Map<string, Slice<string>> {
  let mut m = Map.new()
  m["k"] = ["v"]
  m
}

fn two_entries() -> Map<string, Slice<string>> {
  let mut m = Map.new()
  m["a"] = ["1"]
  m["b"] = ["2"]
  m
}"#,
        clonable: true,
        method: Some(Method {
            call: "n.Encode()",
            expected: r#""k=v""#,
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_map_fs",
        imports: &["go:testing/fstest"],
        constructor: "fstest.MapFS",
        ty: "fstest.MapFS",
        field_ty: "Map<string, Ref<fstest.MapFile>>",
        value: "one_file()",
        other_value: "two_files()",
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        helpers: r#"fn one_file() -> mut Map<string, mut Ref<fstest.MapFile>> {
  let mut m = Map.new()
  m["f"] = &fstest.MapFile { Data: "x".bytes(), Mode: 0, ModTime: zero(), Sys: 0 }
  m
}

fn two_files() -> mut Map<string, mut Ref<fstest.MapFile>> {
  let mut m = one_file()
  m["g"] = &fstest.MapFile { Data: "y".bytes(), Mode: 0, ModTime: zero(), Sys: 0 }
  m
}"#,
        clonable: true,
        ..BASE
    },
    Shape {
        name: "go_crc_table",
        imports: &["go:hash/crc32"],
        constructor: "crc32.Table",
        ty: "crc32.Table",
        field_ty: "Array<uint32, 256>",
        value: "crc32.MakeTable(crc32.IEEE as uint32).0",
        other_value: "crc32.MakeTable(crc32.Castagnoli as uint32).0",
        measure: "({x})[1]",
        expected: "ieee_second()",
        other_expected: "castagnoli_second()",
        helpers: r#"fn ieee_second() -> uint32 {
  let table = crc32.MakeTable(crc32.IEEE as uint32)
  table.0[1]
}

fn castagnoli_second() -> uint32 {
  let table = crc32.MakeTable(crc32.Castagnoli as uint32)
  table.0[1]
}"#,
        ..BASE
    },
    Shape {
        name: "go_handler_func",
        imports: &["go:net/http", "go:net/http/httptest"],
        constructor: "http.HandlerFunc",
        ty: "http.HandlerFunc",
        field_ty: "fn(http.ResponseWriter, mut Ref<http.Request>) -> ()",
        value: "|w: http.ResponseWriter, _r: Ref<http.Request>| { w.WriteHeader(204) }",
        other_value: "|w: http.ResponseWriter, _r: Ref<http.Request>| { w.WriteHeader(202) }",
        measure: "status_of({x})",
        expected: "204",
        other_expected: "202",
        helpers: r#"fn status_of(f: fn(http.ResponseWriter, mut Ref<http.Request>) -> ()) -> int {
  let mut rec = httptest.NewRecorder()
  f(rec, httptest.NewRequest("GET", "/", None))
  rec.Code
}"#,
        method: Some(Method {
            call: "status_after_serve(n)",
            expected: "204",
            helpers: r#"fn status_after_serve(h: http.HandlerFunc) -> int {
  let mut rec = httptest.NewRecorder()
  h.ServeHTTP(rec, httptest.NewRequest("GET", "/", None))
  rec.Code
}"#,
        }),
        ..BASE
    },
    Shape {
        name: "go_expvar_func",
        imports: &["go:expvar"],
        constructor: "expvar.Func",
        ty: "expvar.Func",
        field_ty: "fn() -> Unknown",
        value: "|| -> Unknown { 5 }",
        other_value: "|| -> Unknown { 6 }",
        measure: "fmt.Sprint(({x})())",
        expected: r#""5""#,
        other_expected: r#""6""#,
        method: Some(Method {
            call: "n.String()",
            expected: r#""5""#,
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_error_list",
        imports: &["go:go/scanner"],
        constructor: "scanner.ErrorList",
        ty: "scanner.ErrorList",
        field_ty: "Slice<Ref<scanner.Error>>",
        value: r#"[&scanner.Error { Msg: "a", .. }]"#,
        other_value: r#"[&scanner.Error { Msg: "a", .. }, &scanner.Error { Msg: "b", .. }]"#,
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        clonable: true,
        method: Some(Method {
            call: "n.Len()",
            expected: "1",
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_local_pointer",
        imports: NT,
        constructor: "nt.Ptr",
        ty: "nt.Ptr",
        field_ty: "Ref<nt.Node>",
        value: "&nt.Node { V: 3 }",
        other_value: "&nt.Node { V: 4 }",
        measure: "({x}).V",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "go_local_nilable_pointer",
        imports: NT,
        constructor: "nt.Handle",
        ty: "nt.Handle",
        field_ty: "Option<Ref<nt.Node>>",
        value: "Some(&nt.Node { V: 3 })",
        other_value: "None",
        measure: "({x}).map(|p| p.V).unwrap_or(0)",
        expected: "3",
        other_expected: "0",
        ..BASE
    },
    Shape {
        name: "go_local_array",
        imports: NT,
        constructor: "nt.Arr",
        ty: "nt.Arr",
        field_ty: "Array<int, 3>",
        value: "[1, 2, 3]",
        other_value: "[4, 5, 6]",
        measure: "({x})[1]",
        expected: "2",
        other_expected: "5",
        ..BASE
    },
    Shape {
        name: "go_local_channel",
        imports: NT,
        constructor: "nt.Chan",
        ty: "nt.Chan",
        field_ty: "Channel<int>",
        value: "nt.NewChan().0",
        other_value: "nt.NewChan().0",
        measure: "({x}).capacity()",
        expected: "1",
        other_expected: "1",
        ..BASE
    },
    Shape {
        name: "go_local_map",
        imports: NT,
        constructor: "nt.IntMap",
        ty: "nt.IntMap",
        field_ty: "Map<string, int>",
        value: "one_int()",
        other_value: "two_ints()",
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        helpers: r#"fn one_int() -> mut Map<string, int> {
  let mut m = Map.new()
  m["a"] = 1
  m
}

fn two_ints() -> mut Map<string, int> {
  let mut m = one_int()
  m["b"] = 2
  m
}"#,
        clonable: true,
        ..BASE
    },
    Shape {
        name: "go_local_nested",
        imports: NT,
        constructor: "nt.Nested",
        ty: "nt.Nested",
        field_ty: "Slice<string>",
        value: r#"["a"]"#,
        other_value: r#"["a", "b"]"#,
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        clonable: true,
        ..BASE
    },
    Shape {
        name: "go_local_pointer_slice",
        imports: NT,
        constructor: "nt.PtrSlice",
        ty: "nt.PtrSlice",
        field_ty: "Slice<Ref<nt.Node>>",
        value: "[&nt.Node { V: 1 }]",
        other_value: "[&nt.Node { V: 1 }, &nt.Node { V: 2 }]",
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        clonable: true,
        ..BASE
    },
    Shape {
        name: "go_local_number",
        imports: NT,
        constructor: "nt.Num",
        ty: "nt.Num",
        field_ty: "int",
        value: "5",
        other_value: "6",
        expected: "5",
        other_expected: "6",
        method: Some(Method {
            call: "n.Double().0",
            expected: "10",
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "go_local_generic",
        imports: NT,
        constructor: "nt.Stack",
        ty: "nt.Stack<int>",
        field_ty: "Slice<int>",
        value: "[1, 2]",
        other_value: "[1]",
        measure: "({x}).length()",
        expected: "2",
        other_expected: "1",
        clonable: true,
        method: Some(Method {
            call: "n.Size()",
            expected: "2",
            helpers: "",
        }),
        ..BASE
    },
    Shape {
        name: "int",
        declarations: "struct NInt(int)",
        lisette_impl: true,
        constructor: "NInt",
        ty: "NInt",
        field_ty: "int",
        value: "3",
        other_value: "4",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "string",
        declarations: "struct NString(string)",
        lisette_impl: true,
        constructor: "NString",
        ty: "NString",
        field_ty: "string",
        value: r#""a""#,
        other_value: r#""b""#,
        expected: r#""a""#,
        other_expected: r#""b""#,
        ..BASE
    },
    Shape {
        name: "slice",
        declarations: "struct NSlice(Slice<int>)",
        lisette_impl: true,
        constructor: "NSlice",
        ty: "NSlice",
        field_ty: "Slice<int>",
        value: "[3, 1, 2]",
        other_value: "[1]",
        measure: "({x}).length()",
        expected: "3",
        other_expected: "1",
        clonable: true,
        ..BASE
    },
    Shape {
        name: "map",
        declarations: "struct NMap(Map<string, int>)",
        lisette_impl: true,
        constructor: "NMap",
        ty: "NMap",
        field_ty: "Map<string, int>",
        value: r#"Map.from([("a", 1)])"#,
        other_value: r#"Map.from([("a", 1), ("b", 2)])"#,
        measure: "({x}).length()",
        expected: "1",
        other_expected: "2",
        clonable: true,
        ..BASE
    },
    Shape {
        name: "function",
        declarations: "struct NFn(fn(int) -> int)",
        lisette_impl: true,
        constructor: "NFn",
        ty: "NFn",
        field_ty: "fn(int) -> int",
        value: "|v: int| v * 2",
        other_value: "|v: int| v + 1",
        measure: "({x})(2)",
        expected: "4",
        other_expected: "3",
        ..BASE
    },
    Shape {
        name: "unit_function",
        declarations: "struct NFnUnit(fn(int) -> ())",
        lisette_impl: true,
        constructor: "NFnUnit",
        ty: "NFnUnit",
        field_ty: "fn(int) -> ()",
        value: "|_v: int| {}",
        other_value: "|_w: int| {}",
        measure: "call_unit({x})",
        expected: "1",
        other_expected: "1",
        helpers: "fn call_unit(f: fn(int) -> ()) -> int {\n  f(1)\n  1\n}",
        ..BASE
    },
    Shape {
        name: "option",
        declarations: "struct NOpt(Option<int>)",
        lisette_impl: true,
        constructor: "NOpt",
        ty: "NOpt",
        field_ty: "Option<int>",
        value: "Some(3)",
        other_value: "None",
        measure: "({x}).unwrap_or(0)",
        expected: "3",
        other_expected: "0",
        ..BASE
    },
    Shape {
        name: "result",
        declarations: "struct NRes(Result<int, string>)",
        lisette_impl: true,
        constructor: "NRes",
        ty: "NRes",
        field_ty: "Result<int, string>",
        value: "Ok(3)",
        other_value: r#"Err("e")"#,
        measure: "({x}).unwrap_or(0)",
        expected: "3",
        other_expected: "0",
        ..BASE
    },
    Shape {
        name: "pointer",
        declarations: "struct P { v: int }\n\nstruct NRef(Ref<P>)",
        lisette_impl: true,
        constructor: "NRef",
        ty: "NRef",
        field_ty: "Ref<P>",
        value: "&P { v: 3 }",
        other_value: "&P { v: 4 }",
        measure: "({x}).v",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "option_pointer",
        declarations: "struct P { v: int }\n\nstruct NOptRef(Option<Ref<P>>)",
        lisette_impl: true,
        constructor: "NOptRef",
        ty: "NOptRef",
        field_ty: "Option<Ref<P>>",
        value: "Some(&P { v: 3 })",
        other_value: "None",
        measure: "({x}).map(|p| p.v).unwrap_or(0)",
        expected: "3",
        other_expected: "0",
        ..BASE
    },
    Shape {
        name: "tuple",
        declarations: "struct NTuple((int, string))",
        lisette_impl: true,
        constructor: "NTuple",
        ty: "NTuple",
        field_ty: "(int, string)",
        value: r#"(3, "a")"#,
        other_value: r#"(4, "b")"#,
        measure: "({x}).0",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "nested",
        declarations: "struct NInt(int)\n\nstruct NNested(NInt)",
        lisette_impl: true,
        constructor: "NNested",
        ty: "NNested",
        field_ty: "NInt",
        value: "NInt(3)",
        other_value: "NInt(4)",
        measure: "({x}).0",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "generic",
        declarations: "struct Wrap<V>(V)",
        constructor: "Wrap",
        ty: "Wrap<int>",
        field_ty: "int",
        value: "3",
        other_value: "4",
        expected: "3",
        other_expected: "4",
        ..BASE
    },
    Shape {
        name: "two_fields",
        declarations: "struct Pair(int, string)",
        lisette_impl: true,
        constructor: "Pair",
        ty: "Pair",
        field_ty: "int",
        value: "3",
        other_value: "4",
        expected: "3",
        other_expected: "4",
        extra_arguments: r#", "z""#,
        extra_patterns: ", _",
        ..BASE
    },
];

#[derive(PartialEq)]
enum Needs {
    Nothing,
    Clone,
    Method,
    LisetteImpl,
}

struct Operation {
    name: &'static str,
    declarations: &'static str,
    body: &'static str,
    needs: Needs,
}

const fn operation(
    name: &'static str,
    declarations: &'static str,
    body: &'static str,
) -> Operation {
    Operation {
        name,
        declarations,
        body,
        needs: Needs::Nothing,
    }
}

const OPERATIONS: &[Operation] = &[
    operation(
        "construct_read",
        "",
        "let n = {C}\n  expect({M:n.0} == {E1})",
    ),
    operation(
        "read_through_ref",
        "",
        "let n = {C}\n  let r = &n\n  expect({M:r.0} == {E1})",
    ),
    operation(
        "read_call_result",
        "fn make() -> {T} { {C} }",
        "expect({M:make().0} == {E1})",
    ),
    operation(
        "reassign",
        "",
        "let mut n = {C}\n  expect({M:n.0} == {E1})\n  n = {C2}\n  expect({M:n.0} == {E2})",
    ),
    operation("let_pattern", "", "let {P} = {C}\n  expect({M:x} == {E1})"),
    operation(
        "let_pattern_from_binding",
        "",
        "let n = {C}\n  let {P} = n\n  expect({M:x} == {E1})",
    ),
    operation(
        "match_pattern",
        "",
        "match {C} {\n    {P} => { expect({M:x} == {E1}) },\n  }",
    ),
    operation(
        "match_guard",
        "",
        "let n = {C}\n  let mut hit = false\n  match n {\n    {P} if {M:x} == {E1} => { hit = true },\n    _ => {},\n  }\n  expect(hit)",
    ),
    operation(
        "match_through_ref",
        "",
        "let n = {C}\n  let r = &n\n  match r.* {\n    {P} => { expect({M:x} == {E1}) },\n  }",
    ),
    operation(
        "if_let_pattern",
        "",
        "if let {P} = {C} {\n    expect({M:x} == {E1})\n  }",
    ),
    operation(
        "option_pattern",
        "",
        "match Some({C}) {\n    Some({P}) => { expect({M:x} == {E1}) },\n    None => {},\n  }",
    ),
    operation(
        "tuple_pattern",
        "",
        "let ({P}, _) = ({C}, 1)\n  expect({M:x} == {E1})",
    ),
    operation(
        "for_pattern",
        "",
        "for {P} in [{C}] {\n    expect({M:x} == {E1})\n  }",
    ),
    operation(
        "for_read",
        "",
        "for n in [{C}] {\n    expect({M:n.0} == {E1})\n  }",
    ),
    operation(
        "param_return",
        "fn pass(n: {T}) -> {T} { n }",
        "expect({M:pass({C}).0} == {E1})",
    ),
    operation(
        "field_return",
        "fn get(n: {T}) -> {U} { n.0 }",
        "expect({M:get({C})} == {E1})",
    ),
    operation(
        "ref_param",
        "fn read(n: Ref<{T}>) -> {U} { n.0 }",
        "let n = {C}\n  expect({M:read(&n)} == {E1})",
    ),
    operation(
        "slice_element",
        "",
        "let s = [{C}]\n  expect({M:s[0].0} == {E1})",
    ),
    operation(
        "struct_field",
        "struct Holder { n: {T} }",
        "let h = Holder { n: {C} }\n  expect({M:h.n.0} == {E1})",
    ),
    operation(
        "closure_capture",
        "",
        "let n = {C}\n  let get = || n.0\n  expect({M:get()} == {E1})",
    ),
    operation(
        "closure_param",
        "",
        "let get = |n: {T}| n.0\n  expect({M:get({C})} == {E1})",
    ),
    operation(
        "option_map",
        "",
        "let o = Some({C}).map(|n| n.0)\n  match o {\n    Some(v) => { expect({M:v} == {E1}) },\n    None => { expect(false) },\n  }",
    ),
    operation(
        "tuple_destructure",
        "",
        "let (a, _) = ({C}, 1)\n  expect({M:a.0} == {E1})",
    ),
    operation(
        "generic_identity",
        "fn id<V>(v: V) -> V { v }",
        "expect({M:id({C}).0} == {E1})",
    ),
    operation(
        "zero_value",
        "struct Box { n: {T} }",
        "let z: {T} = zero()\n  let b = Box { n: zero() }\n  let _ = fmt.Sprint(z, b.n)",
    ),
    operation(
        "map_value",
        "",
        "let mut m: mut Map<string, {T}> = Map.new()\n  m[\"k\"] = {C}\n  match m.get(\"k\") {\n    Some(v) => { expect({M:v.0} == {E1}) },\n    None => { expect(false) },\n  }",
    ),
    operation(
        "unknown_value",
        "",
        "let u: Unknown = {C}\n  let _ = fmt.Sprint(u)",
    ),
    Operation {
        needs: Needs::Clone,
        ..operation(
            "clone_field",
            "",
            "let n = {C}\n  let c = n.0.clone()\n  expect({M:c} == {E1})",
        )
    },
    Operation {
        needs: Needs::Method,
        ..operation(
            "method",
            "",
            "let n = {C}\n  expect({METHOD} == {METHOD_E1})",
        )
    },
    Operation {
        needs: Needs::LisetteImpl,
        ..operation(
            "impl_method",
            "impl {T} {\n  fn inner(self) -> {U} { self.0 }\n}",
            "let n = {C}\n  expect({M:n.inner()} == {E1})",
        )
    },
    operation(
        "cast_to_field",
        "",
        "let n = {C}\n  let u = n as {U}\n  expect({M:u} == {E1})",
    ),
    operation(
        "cast_from_field",
        "",
        "let u: {U} = {C}.0\n  let n = u as {T}\n  expect({M:n.0} == {E1})",
    ),
    operation(
        "assign_from_field",
        "",
        "let u: {U} = {C}.0\n  let n: {T} = u\n  expect({M:n.0} == {E1})",
    ),
];

const REJECTED_BY_CHECKER: &[&str] = &[
    "function__zero_value",
    "generic__assign_from_field",
    "generic__cast_from_field",
    "generic__cast_to_field",
    "go_dir__assign_from_field",
    "go_duration__assign_from_field",
    "go_expvar_func__zero_value",
    "go_flag__assign_from_field",
    "go_handler_func__zero_value",
    "go_local_channel__zero_value",
    "go_local_map__zero_value",
    "go_local_nilable_pointer__assign_from_field",
    "go_local_number__assign_from_field",
    "go_local_pointer__assign_from_field",
    "go_local_pointer__zero_value",
    "go_map_fs__zero_value",
    "go_values__zero_value",
    "int__assign_from_field",
    "map__zero_value",
    "nested__assign_from_field",
    "option__assign_from_field",
    "option_pointer__assign_from_field",
    "pointer__assign_from_field",
    "pointer__impl_method",
    "pointer__zero_value",
    "result__assign_from_field",
    "result__zero_value",
    "string__assign_from_field",
    "two_fields__assign_from_field",
    "two_fields__cast_from_field",
    "two_fields__cast_to_field",
    "unit_function__zero_value",
];

#[test]
fn newtypes_give_valid_go() {
    if !go_available() {
        eprintln!("skipping newtypes_give_valid_go: `go` not found");
        return;
    }

    let target = repo_root().join("target/go_emit_newtypes");
    fresh_dir(&target);
    fs::create_dir_all(target.join("nt")).expect("create nt package dir");
    let go_toolchain = read_go_toolchain().expect("read go-toolchain");
    write_go_mod(&target, &prelude_dir(), &go_toolchain).expect("write go.mod");
    fs::write(
        target.join("nt/nt.go"),
        include_str!("fixtures/newtypes/nt.go"),
    )
    .expect("write nt.go");

    let programs = programs();
    let typedef_package = format!("go:{GO_MODULE}/nt");
    let outcome = run_programs(
        &target,
        &programs,
        &[(
            typedef_package.as_str(),
            include_str!("fixtures/newtypes/nt.d.lis"),
        )],
    );

    let expected_rejections: BTreeSet<String> = REJECTED_BY_CHECKER
        .iter()
        .map(|name| name.to_string())
        .collect();
    let failures: Vec<String> = outcome
        .failures
        .iter()
        .map(|(name, error)| format!("{name}: {error}"))
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} newtype programs failed:\n{}",
        failures.len(),
        programs.len(),
        failures.join("\n")
    );
    assert_eq!(
        outcome.rejected, expected_rejections,
        "the checker rejected a different set of newtype programs"
    );
}

fn programs() -> Vec<Program> {
    let mut programs = Vec::new();
    for shape in SHAPES {
        for operation in OPERATIONS {
            let included = match operation.needs {
                Needs::Nothing => true,
                Needs::Clone => shape.clonable,
                Needs::Method => shape.method.is_some(),
                Needs::LisetteImpl => shape.lisette_impl,
            };
            if included {
                programs.push(Program {
                    name: format!("{}__{}", shape.name, operation.name),
                    source: program(shape, operation),
                });
            }
        }
    }
    programs
}

fn program(shape: &Shape, operation: &Operation) -> String {
    let value = format!(
        "{}({}{})",
        shape.constructor, shape.value, shape.extra_arguments
    );
    let other_value = format!(
        "{}({}{})",
        shape.constructor, shape.other_value, shape.extra_arguments
    );
    let pattern = format!("{}(x{})", shape.constructor, shape.extra_patterns);
    let fill = |template: &str| {
        let mut text = expand_measures(template, shape.measure)
            .replace("{C2}", &other_value)
            .replace("{C}", &value)
            .replace("{T}", shape.ty)
            .replace("{U}", shape.field_ty)
            .replace("{P}", &pattern)
            .replace("{E1}", shape.expected)
            .replace("{E2}", shape.other_expected);
        if let Some(method) = &shape.method {
            text = text
                .replace("{METHOD}", method.call)
                .replace("{METHOD_E1}", method.expected);
        }
        text
    };

    let mut sections = vec![
        iter::once("go:fmt")
            .chain(shape.imports.iter().copied())
            .map(|import| format!("import \"{import}\""))
            .collect::<Vec<_>>()
            .join("\n"),
        shape.declarations.to_string(),
        shape.helpers.to_string(),
    ];
    if operation.needs == Needs::Method
        && let Some(method) = &shape.method
    {
        sections.push(method.helpers.to_string());
    }
    sections.push(fill(operation.declarations));
    sections
        .push("fn expect(ok: bool) {\n  if !ok {\n    panic(\"wrong value\")\n  }\n}".to_string());
    sections.push(format!(
        "fn main() {{\n  {}\n  fmt.Println(\"ok\")\n}}",
        fill(operation.body)
    ));
    let mut source = sections
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    source.push('\n');
    source
}

fn expand_measures(template: &str, measure: &str) -> String {
    let mut expanded = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{M:") {
        expanded.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        let end = closing_brace(after);
        expanded.push_str(&measure.replace("{x}", &after[..end]));
        rest = &after[end + 1..];
    }
    expanded.push_str(rest);
    expanded
}

fn closing_brace(text: &str) -> usize {
    let mut depth = 0;
    for (index, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth == 0 => return index,
            '}' => depth -= 1,
            _ => {}
        }
    }
    panic!("unclosed measure in {text}")
}
