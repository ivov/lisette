use crate::_harness::go::{CompileError, compile_go_test, run_go_build, write_subpackage};
use crate::_harness::go_types::panic_message;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;

use rayon::prelude::*;

pub struct Program {
    pub name: String,
    pub source: String,
}

pub struct Outcome {
    pub ran: BTreeSet<String>,
    pub rejected: BTreeSet<String>,
    pub failures: BTreeMap<String, String>,
}

enum Compiled {
    Written,
    Rejected,
    Failed(String),
}

pub fn run_programs(target: &Path, programs: &[Program], go_typedefs: &[(&str, &str)]) -> Outcome {
    let compiled: Vec<(&Program, Compiled)> = programs
        .par_iter()
        .map(|program| (program, compile(target, program, go_typedefs)))
        .collect();

    let mut go_errors = HashMap::new();
    if let Err(output) = run_go_build(target) {
        assert!(
            record_first_errors(&output, &mut go_errors),
            "go build failed outside any package:\n{output}"
        );
    }
    let runnable: Vec<String> = compiled
        .iter()
        .filter(|(program, compiled)| {
            matches!(compiled, Compiled::Written)
                && !go_errors.contains_key(&package_name(&program.name))
        })
        .map(|(program, _)| format!("./{}", package_name(&program.name)))
        .collect();
    if let Err(output) = run_go_test(target, &runnable) {
        record_first_errors(&output, &mut go_errors);
    }

    let mut outcome = Outcome {
        ran: BTreeSet::new(),
        rejected: BTreeSet::new(),
        failures: BTreeMap::new(),
    };
    for (program, compiled) in &compiled {
        outcome.ran.insert(program.name.clone());
        let error = match compiled {
            Compiled::Rejected => {
                outcome.rejected.insert(program.name.clone());
                continue;
            }
            Compiled::Failed(message) => format!("compiler: {message}"),
            Compiled::Written => match go_errors.get(&package_name(&program.name)) {
                Some(line) => format!("go: {line}"),
                None => continue,
            },
        };
        let repro = target.join(package_name(&program.name)).join("test.lis");
        outcome.failures.insert(
            program.name.clone(),
            format!("{error} (repro: {})", repro.display()),
        );
    }
    outcome
}

fn package_name(program: &str) -> String {
    format!("test_{program}")
}

fn compile(target: &Path, program: &Program, go_typedefs: &[(&str, &str)]) -> Compiled {
    let package_dir = target.join(package_name(&program.name));
    fs::create_dir_all(&package_dir).expect("create package dir");
    fs::write(package_dir.join("test.lis"), &program.source).expect("write test.lis");

    let result = catch_unwind(AssertUnwindSafe(|| {
        compile_go_test(&program.source, &package_name(&program.name), go_typedefs)
    }));
    match result {
        Ok(Ok(emitted)) => {
            write_subpackage(target, &program.name, &emitted.go_code, emitted.entry)
                .expect("write subpackage");
            Compiled::Written
        }
        Ok(Err(CompileError::Inference(_))) => Compiled::Rejected,
        Ok(Err(CompileError::Emit(message))) => Compiled::Failed(message),
        Err(payload) => Compiled::Failed(format!("panic: {}", panic_message(payload.as_ref()))),
    }
}

fn run_go_test(target: &Path, packages: &[String]) -> Result<String, String> {
    if packages.is_empty() {
        return Ok(String::new());
    }
    let output = Command::new("go")
        .arg("test")
        .args(["-timeout", "60s"])
        .args(packages)
        .current_dir(target)
        .env("NO_COLOR", "1")
        .output()
        .expect("spawn go test");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(combined)
    } else {
        Err(combined)
    }
}

fn record_first_errors(output: &str, errors: &mut HashMap<String, String>) -> bool {
    let mut found = false;
    let mut current_failure: Option<String> = None;
    for line in output.lines() {
        let path = line.strip_prefix("./").unwrap_or(line);
        if let Some(rest) = line.strip_prefix("--- FAIL: ") {
            current_failure = Some(rest.to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("FAIL\t") {
            let package = rest
                .split_whitespace()
                .next()
                .and_then(|path| path.rsplit('/').next())
                .unwrap_or_default();
            if package.starts_with("test_") {
                found = true;
                let message = current_failure
                    .take()
                    .unwrap_or_else(|| "go test failed".to_string());
                errors.entry(package.to_string()).or_insert(message);
            }
            continue;
        }
        if let Some(failure) = current_failure.as_mut()
            && line.contains("panic")
        {
            failure.push_str(" | ");
            failure.push_str(line.trim());
        }
        let Some((package, _)) = path.split_once('/') else {
            continue;
        };
        if package.starts_with("test_") {
            found = true;
            errors
                .entry(package.to_string())
                .or_insert_with(|| line.to_string());
        }
    }
    found
}
