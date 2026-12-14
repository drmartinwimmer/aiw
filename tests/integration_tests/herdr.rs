use super::common::{init_test_jj_repo, write_test_fence_json};
use googletest::prelude::*;
use std::path::Path;
use std::process::Command;
use tempfile::NamedTempFile;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[googletest::test]
fn aiw_in_herdr_creates_workspace_tab_informs_agent_and_executes() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_herdr = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_herdr.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-herdr-ws"])
        .current_dir(repo)
        .env_remove("HC_TERMINAL_ID")
        .env("HERDR_ENV", "1")
        .env("HERDR_BIN_PATH", &mock_herdr)
        .env("HERDR_WORKSPACE_ID", "w1")
        .env("HERDR_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring("tab create --label my-herdr-ws --focus")
    );
    expect_that!(
        &logged,
        contains_substring("pane report-agent --source aiw --agent agy --state working w1:p10")
    );
    expect_that!(&logged, contains_substring("pane run w1:p10 fence"));
    expect_that!(&logged, contains_substring("agy --mode auto; exit"));
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_with_dry_run_does_not_call_herdr() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_herdr = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_herdr.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-herdr-ws", "--dry-run"])
        .current_dir(repo)
        .env_remove("HC_TERMINAL_ID")
        .env("HERDR_ENV", "1")
        .env("HERDR_BIN_PATH", &mock_herdr)
        .env("HERDR_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(&logged, eq(""));
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_with_fence_false_runs_agent_without_fence_or_permissive_flag() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_herdr = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_herdr.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["--fence", "false", "agy", "my-fenceless-herdr-ws"])
        .current_dir(repo)
        .env_remove("HC_TERMINAL_ID")
        .env("HERDR_ENV", "1")
        .env("HERDR_BIN_PATH", &mock_herdr)
        .env("HERDR_WORKSPACE_ID", "w1")
        .env("HERDR_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring("tab create --label my-fenceless-herdr-ws --focus")
    );
    expect_that!(&logged, contains_substring("pane run w1:p10 agy; exit"));
    expect_that!(&logged, not(contains_substring("fence ")));
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    Ok(())
}

#[googletest::test]
fn run_claude_in_herdr_creates_workspace_tab_and_reports_claude_agent() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_herdr = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_herdr.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["claude", "my-herdr-ws"])
        .current_dir(repo)
        .env_remove("HC_TERMINAL_ID")
        .env("HERDR_ENV", "1")
        .env("HERDR_BIN_PATH", &mock_herdr)
        .env("HERDR_WORKSPACE_ID", "w1")
        .env("HERDR_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring("tab create --label my-herdr-ws --focus")
    );
    expect_that!(
        &logged,
        contains_substring("pane report-agent --source aiw --agent claude --state working w1:p10")
    );
    expect_that!(
        &logged,
        contains_substring("claude --permission-mode auto; exit")
    );
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    Ok(())
}
