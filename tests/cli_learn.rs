#![expect(clippy::print_stderr)]

#[expect(clippy::allow_attributes)]
#[allow(dead_code, unused_imports)]
mod _harness;

use _harness::go::go_available;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

fn lis(repo: &Path, cwd: &Path) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "-p", "lisette", "--quiet", "--manifest-path"])
        .arg(repo.join("Cargo.toml"))
        .arg("--")
        .current_dir(cwd)
        .env("NO_COLOR", "1");
    command
}

#[test]
fn tutorial_project_passes_lis_test() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();

    let temp = TempDir::new().expect("failed to create temp dir");

    let learn = lis(repo, temp.path())
        .arg("learn")
        .output()
        .expect("failed to run lis learn");
    assert!(
        learn.status.success(),
        "lis learn failed:\n{}",
        String::from_utf8_lossy(&learn.stderr)
    );

    let project = temp.path().join("learn-lisette");
    assert!(
        project.join("lisette.toml").exists() && project.join("src/main.lis").exists(),
        "lis learn did not scaffold the expected src/ layout"
    );

    let check = lis(repo, repo)
        .args(["check", "--output", "unix"])
        .arg(&project)
        .output()
        .expect("failed to run lis check");
    let check_stdout = String::from_utf8_lossy(&check.stdout);
    assert!(
        check.status.success() && check_stdout.trim().is_empty(),
        "lis check reported issues on the scaffolded learn project:\n{}{}",
        check_stdout,
        String::from_utf8_lossy(&check.stderr)
    );

    let format = lis(repo, repo)
        .args(["format", "--check"])
        .arg(&project)
        .output()
        .expect("failed to run lis format --check");
    assert!(
        format.status.success(),
        "lis format --check reported unformatted files in the scaffolded learn project:\n{}{}",
        String::from_utf8_lossy(&format.stdout),
        String::from_utf8_lossy(&format.stderr)
    );

    if !go_available() {
        eprintln!("skipping `lis test` step of cli_learn: `go` not found");
        return;
    }

    let test = lis(repo, repo)
        .arg("test")
        .arg(&project)
        .output()
        .expect("failed to run lis test");
    let test_output = format!(
        "{}{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );
    assert!(
        test.status.success(),
        "lis test failed on the scaffolded learn project:\n{test_output}"
    );
    assert!(
        test_output.contains("passed") && !test_output.contains("No tests found"),
        "lis test did not run the scaffolded tests:\n{test_output}"
    );
}
