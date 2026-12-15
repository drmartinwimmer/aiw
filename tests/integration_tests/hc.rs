use super::common::{init_test_jj_repo, write_test_fence_json};
use googletest::prelude::*;
use serde::Deserialize;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;
use tempfile::NamedTempFile;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Debug, Deserialize)]
struct TestRpcRequest<P> {
    params: P,
}

#[derive(Debug, Deserialize)]
struct TestDocSetParams {
    value: TestDoc,
}

#[derive(Debug, Deserialize)]
struct TestDoc {
    spaces: Vec<TestSpace>,
}

#[derive(Debug, Deserialize)]
struct TestSpace {
    tabs: Vec<TestTab>,
}

#[derive(Debug, Deserialize)]
struct TestTab {
    name: String,
    root: TestNode,
}

#[derive(Debug, Deserialize)]
struct TestNode {
    #[serde(default)]
    content: Option<TestContent>,
    #[serde(default)]
    children: Option<Vec<TestNode>>,
}

#[derive(Debug, Deserialize)]
struct TestContent {
    terminal: String,
}

#[googletest::test]
fn aiw_in_hc_creates_workspace_terminal_and_attaches() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-hc-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t1")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring("run --json --bg --no-parent --rm --name my-hc-ws --cwd ")
    );
    expect_that!(
        &logged,
        contains_substring("--label source=aiw --label agent=agy --label workspace=my-hc-ws fence")
    );
    expect_that!(&logged, contains_substring("agy --mode auto"));
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    expect_that!(&logged, contains_substring("attach t10"));
    Ok(())
}

#[googletest::test]
fn aiw_in_hc_reattaches_when_live_workspace_terminal_already_exists() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "existing-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t1")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_REPO", repo)
        .env("HC_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(&logged, not(contains_substring("run --json")));
    expect_that!(&logged, contains_substring("attach t9"));
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_space_creates_kept_terminal_and_writes_named_tab_to_doc() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let hc_log = NamedTempFile::new()?;
    let doc_set_out = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-hc-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t2")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", hc_log.path())
        .env("HC_MOCK_DOC_SET_OUT", doc_set_out.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let hc_logged = std::fs::read_to_string(hc_log.path())?;
    expect_that!(
        &hc_logged,
        contains_substring("run --json --bg --no-parent --keep --name my-hc-ws --cwd ")
    );
    expect_that!(&hc_logged, contains_substring("exec \"${SHELL:-sh}\" -i"));
    expect_that!(&hc_logged, not(contains_substring("--rm")));
    expect_that!(&hc_logged, not(contains_substring("attach ")));

    let doc_set_raw = std::fs::read_to_string(doc_set_out.path())?;
    let rpc: TestRpcRequest<TestDocSetParams> = serde_json::from_str(&doc_set_raw)?;
    let space = rpc.params.value.spaces.first();
    expect_that!(space.map(|s| s.tabs.len()), some(eq(4)));
    let inserted = space.and_then(|s| s.tabs.get(1));
    expect_that!(inserted.map(|t| t.name.as_str()), some(eq("my-hc-ws")));
    let pane = inserted
        .and_then(|t| t.root.children.as_deref())
        .and_then(|children| children.first())
        .and_then(|node| node.content.as_ref());
    expect_that!(pane.map(|c| c.terminal.as_str()), some(eq("t10")));
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_space_places_unplaced_existing_terminal_and_skips_already_open_tab() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let hc_log = NamedTempFile::new()?;
    let doc_set_out = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    // 1. Unplaced live terminal `t9` ("existing-ws") gets marked keep and added to `"herdr-app"`.
    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "existing-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t2")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_REPO", repo)
        .env("HC_MOCK_LOG", hc_log.path())
        .env("HC_MOCK_DOC_SET_OUT", doc_set_out.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let hc_logged = std::fs::read_to_string(hc_log.path())?;
    expect_that!(&hc_logged, contains_substring("keep --json t9"));
    expect_that!(&hc_logged, not(contains_substring("run --json")));
    expect_that!(&hc_logged, not(contains_substring("attach ")));
    let doc_set_raw = std::fs::read_to_string(doc_set_out.path())?;
    expect_that!(&doc_set_raw, contains_substring("\"name\":\"existing-ws\""));
    expect_that!(&doc_set_raw, contains_substring("\"terminal\":\"t9\""));

    // 2. Already-open terminal `t11` ("already-open-ws") is not duplicated in `"herdr-app"`.
    let hc_log_open = NamedTempFile::new()?;
    let rpc_log_open = NamedTempFile::new()?;
    let open_out = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "already-open-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t2")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_REPO", repo)
        .env("HC_MOCK_LOG", hc_log_open.path())
        .env("HC_MOCK_RPC_LOG", rpc_log_open.path())
        .output()?;

    expect_that!(open_out.status.success(), is_true());
    let open_logged = std::fs::read_to_string(hc_log_open.path())?;
    expect_that!(&open_logged, not(contains_substring("keep --json")));
    expect_that!(&open_logged, not(contains_substring("run --json")));
    let open_rpc = std::fs::read_to_string(rpc_log_open.path())?;
    expect_that!(&open_rpc, not(contains_substring("doc.set")));
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_space_runs_in_place_when_in_matching_tab() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let bin_dir = tempfile::tempdir()?;
    let mock_fence = bin_dir.path().join("fence");
    std::fs::write(
        &mock_fence,
        "#!/bin/sh\necho \"args=$* hc_id=$HC_TERMINAL_ID hc_sock=$HC_TERMINAL_SOCKET tmux=$TMUX\" > .desktop_inplace_marker\n",
    )?;
    std::fs::set_permissions(&mock_fence, std::fs::Permissions::from_mode(0o755))?;
    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.path().display());

    let hc_log = NamedTempFile::new()?;
    let rpc_log = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "desktop-tab-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("PATH", &test_path)
        .env("HC_TERMINAL_ID", "t6")
        .env("HC_TERMINAL_SOCKET", "/tmp/secret-hc.sock")
        .env("TMUX", "/tmp/tmux-1000/default,123,0")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_REPO", repo)
        .env("HC_MOCK_LOG", hc_log.path())
        .env("HC_MOCK_RPC_LOG", rpc_log.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let hc_logged = std::fs::read_to_string(hc_log.path())?;
    expect_that!(
        &hc_logged,
        contains_substring("label --json t6 source=aiw agent=agy workspace=desktop-tab-ws")
    );
    expect_that!(&hc_logged, not(contains_substring("run --json")));
    expect_that!(&hc_logged, not(contains_substring("attach ")));

    let rpc_logged = std::fs::read_to_string(rpc_log.path())?;
    expect_that!(&rpc_logged, not(contains_substring("doc.set")));
    let marker_path = repo.join(".workspaces/desktop-tab-ws/.desktop_inplace_marker");
    expect_that!(marker_path.exists(), is_true());
    let marker_content = std::fs::read_to_string(&marker_path)?;
    expect_that!(
        &marker_content,
        contains_substring("hc_id= hc_sock= tmux=\n")
    );
    Ok(())
}

#[googletest::test]
fn aiw_in_hc_with_dry_run_does_not_call_hc() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-hc-ws", "--dry-run"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t1")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(&logged, eq(""));
    Ok(())
}

#[googletest::test]
fn aiw_in_hc_with_fence_false_runs_agent_without_fence_or_permissive_flag() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["--fence", "false", "agy", "my-fenceless-hc-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t1")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring(
            "--label source=aiw --label agent=agy --label workspace=my-fenceless-hc-ws agy"
        )
    );
    expect_that!(&logged, not(contains_substring("fence ")));
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    expect_that!(&logged, contains_substring("attach t10"));
    Ok(())
}

#[googletest::test]
fn aiw_in_herdr_space_fails_fast_without_spawning_tab_when_workspace_envrc_is_blocked() -> TestResult
{
    if which::which("direnv").is_err() {
        eprintln!(
            "Skipping aiw_in_herdr_space_fails_fast_without_spawning_tab_when_workspace_envrc_is_blocked: direnv not found"
        );
        return Ok(());
    }

    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    std::fs::write(repo.join(".envrc"), "export ROOT_VAR=v1\n")?;
    let commit_status = Command::new("jj")
        .args(["--no-pager", "commit", "-m", "add envrc"])
        .current_dir(repo)
        .status()?;
    expect_that!(commit_status.success(), is_true());

    let allow_out = Command::new("direnv")
        .args(["allow"])
        .current_dir(repo)
        .output()?;
    expect_that!(allow_out.status.success(), is_true());

    // Create existing workspace and diverge its .envrc so direnv blocks it.
    let init_out = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-hc-ws", "--dry-run"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env_remove("HC_TERMINAL_ID")
        .output()?;
    expect_that!(init_out.status.success(), is_true());

    let ws_path = repo.join(".workspaces").join("my-hc-ws");
    std::fs::write(ws_path.join(".envrc"), "export ROOT_VAR=v2\n")?;

    let hc_log = NamedTempFile::new()?;
    let rpc_log = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "my-hc-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t2")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", hc_log.path())
        .env("HC_MOCK_RPC_LOG", rpc_log.path())
        .output()?;

    expect_that!(output.status.success(), is_false());
    let stderr = String::from_utf8_lossy(&output.stderr);
    expect_that!(stderr.as_ref(), contains_substring("is blocked"));
    expect_that!(stderr.as_ref(), contains_substring("direnv allow"));

    // Neither `hc run` nor `doc.set` may be called when preflight direnv validation fails.
    expect_that!(std::fs::read_to_string(hc_log.path())?, eq(""));
    expect_that!(std::fs::read_to_string(rpc_log.path())?, eq(""));
    Ok(())
}

#[googletest::test]
fn run_claude_in_hc_creates_workspace_terminal_with_claude_label() -> TestResult {
    let dir = tempfile::tempdir()?;
    let repo = dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let log_file = NamedTempFile::new()?;
    let mock_hc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_hc.sh");

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["claude", "my-hc-ws"])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env("HC_TERMINAL_ID", "t1")
        .env("HC_BIN_PATH", &mock_hc)
        .env("HC_MOCK_LOG", log_file.path())
        .output()?;

    expect_that!(output.status.success(), is_true());
    let logged = std::fs::read_to_string(log_file.path())?;
    expect_that!(
        &logged,
        contains_substring(
            "--label source=aiw --label agent=claude --label workspace=my-hc-ws fence"
        )
    );
    expect_that!(&logged, contains_substring("claude --permission-mode auto"));
    expect_that!(
        &logged,
        not(contains_substring("--dangerously-skip-permissions"))
    );
    expect_that!(&logged, contains_substring("attach t10"));
    Ok(())
}
