use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use diagnostics::LisetteDiagnostic;
use emit::{EmitOptions, OutputFile, Planner};
use semantics::Loader;
use semantics::analyze;
use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile, ProjectKind, RecoverTarget};
use stdlib::PRELUDE_GO_MODULE;
use stdlib::{Target, get_go_stdlib_typedef};
use syntax::ast::Expression;
use syntax::lex::Lexer;
use syntax::package_id::strip_go_prefix;
use syntax::parse::Parser;
use syntax::program::{EmitInput, File};

use crate::_harness::pipeline::TestPipeline;
use std::io;

pub const GO_MODULE: &str = "lisette/go_tests";

pub fn gofmt(code: &str) -> Result<String, String> {
    let failed_to_run = |error: io::Error| format!("Failed to run `gofmt`: {error}");
    let mut child = Command::new("gofmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed_to_run)?;
    let mut stdin = child.stdin.take().expect("gofmt has a stdin");
    stdin.write_all(code.as_bytes()).map_err(failed_to_run)?;
    drop(stdin);
    let output = child.wait_with_output().map_err(failed_to_run)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`gofmt` error: {stderr}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn formatted_go(file: &OutputFile) -> String {
    gofmt(&file.to_go_unformatted()).unwrap_or_else(|error| panic!("{error}"))
}

/// Whether a working `go` command is on the path.
pub fn go_available() -> bool {
    Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success())
}

pub struct EmittedTest {
    pub go_code: String,
    pub entry: Option<EntryPoint>,
}

#[derive(Copy, Clone)]
pub enum EntryPoint {
    TestWrapper,
    Test,
    Main,
}

impl EntryPoint {
    pub fn as_go_name(self) -> &'static str {
        match self {
            EntryPoint::TestWrapper => "__test__",
            EntryPoint::Test => "test",
            EntryPoint::Main => "main",
        }
    }
}

pub enum CompileError {
    Inference(String),
    Emit(String),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            CompileError::Inference(message) | CompileError::Emit(message) => f.write_str(message),
        }
    }
}

pub fn compile_go_test(
    input: &str,
    package_name: &str,
    go_typedefs: &[(&str, &str)],
) -> Result<EmittedTest, CompileError> {
    let mut pipeline = TestPipeline::new(input).wrapped().go_test_mode();
    for (name, source) in go_typedefs {
        pipeline = pipeline.with_go_typedef(name, source);
    }
    let compiled = pipeline.compile();
    let result = compiled.run_inference();

    if !result.errors.is_empty() {
        return Err(CompileError::Inference(format!(
            "type inference failed: {} error(s); first: {:?}",
            result.errors.len(),
            result.errors.first()
        )));
    }

    let file = File {
        id: 0,
        package_id: result.package_id.clone(),
        parse_status: syntax::FileParseStatus::Clean,
        name: "test.lis".to_string(),
        display_path: "test.lis".to_string(),
        source_path: None,
        source: String::new(),
        items: result.ast,
        file_comment: None,
    };

    let mut input = EmitInput {
        checked_bodies: result.checked_bodies,
        files: result
            .typedef_files
            .into_iter()
            .chain([(0, file)])
            .collect(),
        definitions: result.definitions,
        entry_package_id: result.package_id,
        unused_imports: result.unused_imports,
        bindings: result.bindings,
        equality_index: result.equality_index,
        go_package_names: result.go_package_names,
        go_package_ids: result.go_package_ids,
        files_with_unspellable_types: result.files_with_unspellable_types,
        pattern_positions: result.pattern_positions,
        go_method_policy: result.go_method_policy,
        exposed_private_types: result.exposed_private_types,
        ..Default::default()
    };
    let options = EmitOptions {
        sourcemap: false,
        sourcemap_base: None,
        emit_tests: false,
    };
    let mut emitted_files = Planner::emit(&mut input, GO_MODULE, "main", options)
        .map_err(|diagnostics| CompileError::Emit(format!("Emission failed: {diagnostics:?}")))?;

    if emitted_files.is_empty() {
        return Err(CompileError::Emit("emitter produced no files".to_string()));
    }

    let mut output = emitted_files.remove(0);
    output.package_name = package_name.to_string();

    let go_code = gofmt(&output.to_go_unformatted()).map_err(CompileError::Emit)?;
    let entry = detect_entry(&go_code);

    Ok(EmittedTest { go_code, entry })
}

pub fn detect_entry(go_code: &str) -> Option<EntryPoint> {
    if go_code.contains("func __test__()") {
        Some(EntryPoint::TestWrapper)
    } else if go_code.contains("func test()") {
        Some(EntryPoint::Test)
    } else if go_code.contains("func main()") {
        Some(EntryPoint::Main)
    } else {
        None
    }
}

pub fn extract_imports(go_code: &str) -> Vec<String> {
    let mut imports = Vec::new();
    let mut in_block = false;
    for line in go_code.lines() {
        let line = line.trim();
        if line.starts_with("import (") {
            in_block = true;
            continue;
        }
        if in_block {
            if line == ")" {
                in_block = false;
                continue;
            }
            if let Some(path) = parse_import_line(line) {
                imports.push(path);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("import ")
            && let Some(path) = parse_import_line(rest)
        {
            imports.push(path);
        }
    }
    imports
}

fn parse_import_line(s: &str) -> Option<String> {
    let s = s.trim();
    let quote_start = s.find('"')?;
    let after = &s[quote_start + 1..];
    let quote_end = after.find('"')?;
    Some(after[..quote_end].to_string())
}

pub fn skip_reason_for_imports(input: &str, go_code: &str) -> Option<String> {
    for path in extract_imports(go_code) {
        if path == PRELUDE_GO_MODULE {
            continue;
        }
        let first = path.split('/').next().unwrap_or("");
        if first.contains('.') {
            return Some(format!("non-stdlib import: {path}"));
        }
    }
    let lexed = Lexer::new(input, 0).lex();
    let parsed = Parser::new(lexed.tokens, input).parse();
    parsed.ast.iter().find_map(|item| {
        let Expression::PackageImport { name, .. } = item else {
            return None;
        };
        let path = strip_go_prefix(name)?;
        get_go_stdlib_typedef(path, Target::host())
            .is_none()
            .then(|| format!("non-stdlib import: {path}"))
    })
}

pub struct HarvestedTest {
    pub name: String,
    pub input: String,
    pub snap_body: String,
}

pub fn harvest_snapshots(snapshots_dir: &Path) -> Vec<HarvestedTest> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(snapshots_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("snap") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(input) = parse_description_input(&content) else {
            continue;
        };
        let snap_body = parse_snap_body(&content).unwrap_or_default();
        out.push(HarvestedTest {
            name: stem.to_string(),
            input,
            snap_body,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

// Limitation: assumes the snap body itself does not contain a `---` separator.
// Insta-emitted snaps for Go code do not, so this is safe for our use.
pub fn parse_snap_body(snap: &str) -> Option<String> {
    let mut parts = snap.splitn(3, "---");
    parts.next()?;
    parts.next()?;
    Some(parts.next()?.trim_start_matches('\n').to_string())
}

fn parse_description_input(snap: &str) -> Option<String> {
    let header = snap.split("---").nth(1)?;
    let mut lines = header.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("description:") else {
            continue;
        };
        let rest = rest.trim();
        let description = if let Some(indicator) = rest.strip_prefix('|') {
            parse_literal_block(indicator, &mut lines)
        } else if let Some(quoted) = rest.strip_prefix('"') {
            unescape_yaml(quoted.strip_suffix('"')?)
        } else {
            rest.to_string()
        };
        return Some(description);
    }
    None
}

fn parse_literal_block(indicator: &str, lines: &mut std::str::Lines) -> String {
    let mut content = String::new();
    for line in lines {
        if let Some(stripped) = line.strip_prefix("  ") {
            content.push_str(stripped);
            content.push('\n');
        } else if line.trim().is_empty() {
            content.push('\n');
        } else {
            break;
        }
    }
    match indicator {
        "-" => content.trim_end_matches('\n').to_string(),
        _ => content,
    }
}

fn unescape_yaml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('0') => out.push('\0'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub fn write_subpackage(
    target_dir: &Path,
    name: &str,
    go_code: &str,
    entry: Option<EntryPoint>,
) -> io::Result<()> {
    let pkg_dir = target_dir.join(format!("test_{name}"));
    fs::create_dir_all(&pkg_dir)?;
    fs::write(pkg_dir.join("test.go"), go_code)?;

    if let Some(entry) = entry {
        let entry_name = entry.as_go_name();
        let runner = format!(
            "package test_{name}\n\nimport \"testing\"\n\nfunc TestRun(t *testing.T) {{\n\tdefer func() {{\n\t\tif r := recover(); r != nil {{\n\t\t\tt.Fatalf(\"panic: %v\", r)\n\t\t}}\n\t}}()\n\t{entry_name}()\n}}\n"
        );
        fs::write(pkg_dir.join("test_test.go"), runner)?;
    }
    Ok(())
}

pub fn write_go_mod(target_dir: &Path, prelude_path: &Path, go_toolchain: &str) -> io::Result<()> {
    let abs = prelude_path.canonicalize()?;
    let content = format!(
        "module {GO_MODULE}\n\ngo {go_toolchain}\n\nrequire {PRELUDE_GO_MODULE} v0.0.0\n\nreplace {PRELUDE_GO_MODULE} => {}\n",
        abs.display()
    );
    fs::write(target_dir.join("go.mod"), content)
}

pub fn run_go_test(target_dir: &Path, timeout_per_pkg: &str) -> Result<String, String> {
    let output = Command::new("go")
        .args(["test", "-timeout", timeout_per_pkg, "./..."])
        .current_dir(target_dir)
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| format!("failed to spawn go: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let combined = format!("{stdout}{stderr}");
    if output.status.success() {
        Ok(combined)
    } else {
        Err(combined)
    }
}

pub fn run_go_build(target_dir: &Path) -> Result<String, String> {
    let output = Command::new("go")
        .args(["build", "./..."])
        .current_dir(target_dir)
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| format!("failed to spawn go build: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let combined = format!("{stdout}{stderr}");
    if output.status.success() {
        Ok(combined)
    } else {
        Err(combined)
    }
}

pub fn run_go_vet(target_dir: &Path) -> Result<String, String> {
    let output = Command::new("go")
        .args(["vet", "-unreachable=false", "./..."])
        .current_dir(target_dir)
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| format!("failed to spawn go vet: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let combined = format!("{stdout}{stderr}");
    if output.status.success() {
        Ok(combined)
    } else {
        Err(combined)
    }
}

pub fn run_gofmt_simplify(target_dir: &Path) -> Result<String, String> {
    let output = Command::new("gofmt")
        .args(["-s", "-l", "."])
        .current_dir(target_dir)
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| format!("failed to spawn gofmt: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        return Err(format!("{stdout}{stderr}"));
    }
    if stdout.trim().is_empty() {
        Ok(stdout)
    } else {
        Err(stdout)
    }
}

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tests crate must have parent")
        .to_path_buf()
}

pub fn snapshots_dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fast_suite/spec")
        .join(kind)
        .join("snapshots")
}

pub fn prelude_dir() -> PathBuf {
    repo_root().join("prelude")
}

pub fn target_dir() -> PathBuf {
    repo_root().join("target/go_emit")
}

pub fn read_go_toolchain() -> io::Result<String> {
    let v = fs::read_to_string(repo_root().join("go-toolchain"))?;
    let trimmed = v.trim();
    let mut parts = trimmed.split('.');
    let major = parts.next().unwrap_or("1");
    let minor = parts.next().unwrap_or("25");
    Ok(format!("{major}.{minor}"))
}

pub struct EmittedProgram {
    pub errors: Vec<LisetteDiagnostic>,
    pub output: Vec<OutputFile>,
}

pub fn emit_program(
    source: &str,
    filename: &str,
    go_module: &str,
    scope: AnalysisScope,
    loader: &dyn Loader,
    locator: &deps::TypedefLocator,
) -> EmittedProgram {
    let mut analysis = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: !matches!(&scope, AnalysisScope::Script { .. }),
        scope,
        loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            filename.to_string(),
            filename.to_string(),
        )),
        locator,
        compile_phase: CompilePhase::Emit {
            emit_build: emit::BUILD_HASH,
        },
        project_kind: ProjectKind::Binary,
        go_module,
        disable_cache: true,
        recover_target: RecoverTarget::None,
    });
    if analysis.failed() {
        return EmittedProgram {
            errors: analysis.errors().to_vec(),
            output: Vec::new(),
        };
    }
    let options = EmitOptions {
        sourcemap: false,
        sourcemap_base: None,
        emit_tests: false,
    };
    match Planner::emit(&mut analysis.emit_input, go_module, "main", options) {
        Ok(output) => EmittedProgram {
            errors: Vec::new(),
            output,
        },
        Err(diagnostics) => EmittedProgram {
            errors: diagnostics.into_iter().filter(|d| d.is_error()).collect(),
            output: Vec::new(),
        },
    }
}
