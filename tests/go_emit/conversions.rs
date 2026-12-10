use crate::_harness::go::{go_available, prelude_dir, read_go_toolchain, repo_root, write_go_mod};
use crate::_harness::go_types::fresh_dir;
use crate::_harness::lists::FailingList;
use crate::generated::{Program, run_programs};

struct Conversion {
    name: &'static str,
    source: &'static str,
    slot: &'static str,
    value: &'static str,
    zero: &'static str,
    check: &'static str,
}

const CONVERSIONS: &[Conversion] = &[
    Conversion {
        name: "interface",
        source: "Boom",
        slot: "error",
        value: "Boom {}",
        zero: "Boom {}",
        check: "if v.Error() != \"boom\" { panic(\"wrong value\") }",
    },
    Conversion {
        name: "array",
        source: "Array<Boom, 1>",
        slot: "Array<error, 1>",
        value: "[Boom {}]",
        zero: "[Boom {}]",
        check: "if v[0].Error() != \"boom\" { panic(\"wrong value\") }",
    },
    Conversion {
        name: "tuple",
        source: "(Boom, int)",
        slot: "(error, int)",
        value: "(Boom {}, 1)",
        zero: "(Boom {}, 0)",
        check: "if v.0.Error() != \"boom\" { panic(\"wrong value\") }",
    },
    Conversion {
        name: "function",
        source: "fn() -> ()",
        slot: "Unknown",
        value: "unit",
        zero: "unit",
        check: "if fmt.Sprintf(\"%T\", v) != \"func()\" { panic(fmt.Sprintf(\"wrong Go type %T\", v)) }",
    },
    Conversion {
        name: "implicit_some",
        source: "io.Reader",
        slot: "Option<io.Reader>",
        value: "strings.NewReader(\"x\")",
        zero: "None",
        check: "match v { Some(_) => {}, None => panic(\"lost the value\") }",
    },
];

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Value,
    Pair,
}

#[derive(Clone, Copy, PartialEq)]
enum Body {
    Unit,
    Option,
    Result,
}

struct Producer {
    name: &'static str,
    body: Body,
    write: fn(&str) -> String,
}

const PRODUCERS: &[Producer] = &[
    Producer {
        name: "plain",
        body: Body::Unit,
        write: |source| format!("{source}()"),
    },
    Producer {
        name: "paren",
        body: Body::Unit,
        write: |source| format!("({source}())"),
    },
    Producer {
        name: "block",
        body: Body::Unit,
        write: |source| format!("{{ {source}() }}"),
    },
    Producer {
        name: "if",
        body: Body::Unit,
        write: |source| format!("if flag() {{ {source}() }} else {{ {source}() }}"),
    },
    Producer {
        name: "match",
        body: Body::Unit,
        write: |source| format!("match flag() {{ true => {source}(), false => {source}() }}"),
    },
    Producer {
        name: "break",
        body: Body::Unit,
        write: |source| format!("loop {{ break {source}() }}"),
    },
    Producer {
        name: "propagate",
        body: Body::Option,
        write: |source| format!("opt_{source}()?"),
    },
    Producer {
        name: "ok_or",
        body: Body::Result,
        write: |source| format!("opt_{source}().ok_or(\"none\")?"),
    },
    Producer {
        name: "map_err",
        body: Body::Result,
        write: |source| format!("res_{source}().map_err(|e| e)?"),
    },
];

struct Position {
    name: &'static str,
    source: Source,
    returns_slot: bool,
    write: fn(&str, &str) -> String,
}

const POSITIONS: &[Position] = &[
    Position {
        name: "let",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| format!("let x: {slot} = {value}\n  check(x)"),
    },
    Position {
        name: "destructuring",
        source: Source::Pair,
        returns_slot: false,
        write: |slot, value| {
            format!("let (x, n): ({slot}, int) = {value}\n  check(x)\n  fmt.Println(n)")
        },
    },
    Position {
        name: "assignment",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| format!("let mut x: {slot} = initial()\n  x = {value}\n  check(x)"),
    },
    Position {
        name: "field_assignment",
        source: Source::Value,
        returns_slot: false,
        write: |_, value| {
            format!("let mut h = Holder {{ f: initial() }}\n  h.f = {value}\n  check(h.f)")
        },
    },
    Position {
        name: "return",
        source: Source::Value,
        returns_slot: true,
        write: |_, value| format!("if flag() {{\n    return {value}\n  }}\n  initial()"),
    },
    Position {
        name: "tail",
        source: Source::Value,
        returns_slot: true,
        write: |_, value| value.to_string(),
    },
    Position {
        name: "closure_tail",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| format!("let c = || -> {slot} {{ {value} }}\n  check(c())"),
    },
    Position {
        name: "argument",
        source: Source::Value,
        returns_slot: false,
        write: |_, value| format!("check({value})"),
    },
    Position {
        name: "method_argument",
        source: Source::Value,
        returns_slot: false,
        write: |_, value| format!("Taker {{}}.take({value})"),
    },
    Position {
        name: "append",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| {
            format!("let mut s: Slice<{slot}> = []\n  s = s.append({value})\n  check(s[0])")
        },
    },
    Position {
        name: "send",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| {
            format!(
                "let ch = Channel.buffered<{slot}>(1)\n  ch.send({value})\n  match ch.receive() {{ Some(v) => check(v), None => panic(\"empty\") }}"
            )
        },
    },
    Position {
        name: "struct_field",
        source: Source::Value,
        returns_slot: false,
        write: |_, value| format!("let h = Holder {{ f: {value} }}\n  check(h.f)"),
    },
    Position {
        name: "slice_element",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| format!("let s: Slice<{slot}> = [{value}]\n  check(s[0])"),
    },
    Position {
        name: "map_from",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| {
            format!(
                "let m: Map<string, {slot}> = Map.from([(\"a\", {value})])\n  match m.get(\"a\") {{ Some(v) => check(v), None => panic(\"missing\") }}"
            )
        },
    },
    Position {
        name: "some",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| {
            format!(
                "let o: Option<{slot}> = Some({value})\n  match o {{ Some(v) => check(v), None => panic(\"missing\") }}"
            )
        },
    },
    Position {
        name: "tuple_element",
        source: Source::Value,
        returns_slot: false,
        write: |slot, value| format!("let t: ({slot}, int) = ({value}, 1)\n  check(t.0)"),
    },
];

const ASSERT_TYPE_ARGUMENTS: &[(&str, &str)] = &[
    (
        "assert_type__interface",
        r#"import "go:io"
import "go:strings"

fn is_closer(r: io.Reader) -> bool {
  let Some(_c) = assert_type<io.Closer>(r) else {
    return false
  }
  true
}

fn main() {
  if is_closer(strings.NewReader("x")) { panic("a strings.Reader is not an io.Closer") }
}
"#,
    ),
    (
        "assert_type__type_parameter",
        r#"fn as_int<T>(value: T) -> Option<int> {
  assert_type<int>(value)
}

fn main() {
  match as_int(1) { Some(1) => {}, _ => panic("lost the value") }
}
"#,
    ),
    (
        "assert_type__builtin_function",
        r#"fn main() {
  let _ = assert_type<()>(max)
}
"#,
    ),
];

#[test]
fn conversions_give_valid_go() {
    if !go_available() {
        eprintln!("skipping conversions_give_valid_go: `go` not found");
        return;
    }

    let target = repo_root().join("target/go_emit_conversions");
    fresh_dir(&target);
    let go_toolchain = read_go_toolchain().expect("read go-toolchain");
    write_go_mod(&target, &prelude_dir(), &go_toolchain).expect("write go.mod");

    let programs = programs();
    let outcome = run_programs(&target, &programs, &[]);

    eprintln!(
        "{} shapes, {} rejected by Lisette",
        programs.len(),
        outcome.rejected.len()
    );
    FailingList::read("go_emit/failing_conversions.txt").assert_matches(
        &outcome.ran,
        &outcome.failures,
        true,
    );
}

fn programs() -> Vec<Program> {
    let mut programs = Vec::new();
    for conversion in CONVERSIONS {
        for producer in PRODUCERS {
            for position in POSITIONS {
                if position.returns_slot && producer.body != Body::Unit {
                    continue;
                }
                if position.name == "closure_tail" && producer.body != Body::Unit {
                    continue;
                }
                programs.push(Program {
                    name: format!("{}__{}__{}", conversion.name, producer.name, position.name),
                    source: program(conversion, producer, position),
                });
            }
        }
    }
    for (name, source) in ASSERT_TYPE_ARGUMENTS {
        programs.push(Program {
            name: name.to_string(),
            source: source.to_string(),
        });
    }
    programs
}

fn program(conversion: &Conversion, producer: &Producer, position: &Position) -> String {
    let Conversion {
        source,
        slot,
        value,
        zero,
        check,
        ..
    } = conversion;
    let helper = match position.source {
        Source::Value => "value",
        Source::Pair => "pair",
    };
    let written = (producer.write)(helper);
    let statements = (position.write)(slot, &written);
    let (body, entry) = if position.returns_slot {
        (
            format!("fn produce() -> {slot} {{\n  {statements}\n}}"),
            "check(produce())".to_string(),
        )
    } else {
        match producer.body {
            Body::Unit => (
                format!("fn produce() {{\n  {statements}\n}}"),
                "produce()".to_string(),
            ),
            Body::Option => (
                format!("fn produce() -> Option<()> {{\n  {statements}\n  Some(())\n}}"),
                "match produce() { Some(_) => {}, None => panic(\"no value\") }".to_string(),
            ),
            Body::Result => (
                format!("fn produce() -> Result<(), string> {{\n  {statements}\n  Ok(())\n}}"),
                "match produce() { Ok(_) => {}, Err(e) => panic(e) }".to_string(),
            ),
        }
    };
    format!(
        r#"import "go:fmt"
import "go:io"
import "go:strings"

struct Boom {{}}

impl Boom {{
  fn Error(self) -> string {{ "boom" }}
}}

struct Holder {{
  f: {slot},
}}

struct Taker {{}}

impl Taker {{
  fn take(self, v: {slot}) {{ check(v) }}
}}

fn unit() {{}}

fn flag() -> bool {{ true }}

fn reader() -> io.Reader {{ strings.NewReader("x") }}

fn value() -> {source} {{ {value} }}

fn pair() -> ({source}, int) {{ (value(), 1) }}

fn opt_value() -> Option<{source}> {{ Some(value()) }}

fn opt_pair() -> Option<({source}, int)> {{ Some(pair()) }}

fn res_value() -> Result<{source}, string> {{ Ok(value()) }}

fn res_pair() -> Result<({source}, int), string> {{ Ok(pair()) }}

fn initial() -> {slot} {{ {zero} }}

fn check(v: {slot}) {{
  {check}
}}

{body}

fn main() {{
  {entry}
  fmt.Println("ok")
}}
"#
    )
}
