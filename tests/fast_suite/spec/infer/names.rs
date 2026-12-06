use crate::spec::infer::*;

const DEFINITIONS: &str = r#"
pub struct Rec { pub x: int }
pub struct Tup(int)
pub enum E { A, B }
pub interface I { fn f() -> int }
pub type RecAlias = Rec
pub type TupAlias = Tup
pub type IntAlias = int
pub type EAlias = E
pub fn phantom<T>() -> int { 0 }
pub fn identity<T>(x: T) -> T { x }
pub const C = 1
"#;

const NAMES: &[&str] = &[
    "Rec", "Tup", "E", "I", "RecAlias", "TupAlias", "IntAlias", "EAlias", "phantom", "identity",
    "C",
];

const USES: &[&str] = &["let v = {N}\n  let _ = v", "take({N})", "let _ = [{N}]"];

fn infer_codes(name: &str, use_site: &str, qualified: bool) -> Vec<String> {
    let mut fs = MockFileSystem::new();
    fs.add_file("lib", "lib.lis", DEFINITIONS);
    let reference = if qualified {
        format!("lib.{name}")
    } else {
        name.to_string()
    };
    let local_definitions = if qualified { "" } else { DEFINITIONS };
    let use_site = use_site.replace("{N}", &reference);
    let source = format!(
        r#"import "lib"
{local_definitions}
fn take<T>(x: T) {{
  let _ = x
}}

fn main() {{
  let _ = lib.C
  {use_site}
}}
"#
    );
    fs.add_file("main", "main.lis", &source);
    let mut codes: Vec<String> = infer_package("main", fs)
        .errors
        .iter()
        .filter_map(|error| error.code_str())
        .filter(|code| code.starts_with("infer."))
        .map(str::to_string)
        .collect();
    codes.sort();
    codes
}

#[test]
fn a_name_used_as_a_value_is_checked_the_same_in_its_package_and_through_an_import() {
    let mut failures = Vec::new();
    for name in NAMES {
        for use_site in USES {
            let local = infer_codes(name, use_site, false);
            let imported = infer_codes(name, use_site, true);
            if local != imported {
                failures.push(format!(
                    "{name} in `{use_site}`: {local:?} here, {imported:?} through an import"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_imported_enum_type_is_rejected_inside_a_let_value() {
    assert_eq!(
        infer_codes("E", "let _ = [{N}]", true),
        ["infer.type_used_as_value"]
    );
}

#[test]
fn a_name_inside_a_callee_or_receiver_subexpression_is_checked_as_a_value() {
    for (wrapped, count) in [
        ("{ Slice }", 1),
        ("(if true { Slice } else { Slice })", 2),
        ("(match 1 { _ => Slice })", 1),
        ("f\"x{Slice}\"", 1),
    ] {
        infer(&format!("let _ = {wrapped}.length()"))
            .assert_infer_code_count("type_used_as_value", count);
    }
    for (callee, count) in [
        ("({ xs.length })", 1),
        ("(if true { xs.length } else { xs.length })", 2),
    ] {
        infer(&format!("let xs = [1]\nlet _ = {callee}()"))
            .assert_infer_code_count("native_method_value", count);
    }
}
