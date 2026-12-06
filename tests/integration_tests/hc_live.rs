use super::common::{init_test_jj_repo, write_test_fence_json};
use googletest::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Debug, Serialize, Deserialize)]
struct TestRpcRequest<P> {
    jsonrpc: String,
    id: u64,
    method: String,
    params: P,
}

#[derive(Debug, Deserialize)]
struct TestRpcResponse<R> {
    result: R,
}

#[derive(Debug, Serialize)]
struct TestDocGetParams<'a> {
    name: &'a str,
}

#[derive(Debug, Deserialize)]
struct TestDocGetResult {
    value: TestDoc,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestDocSetParams {
    name: String,
    version: u64,
    value: TestDoc,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestDoc {
    spaces: Vec<TestSpace>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestSpace {
    id: String,
    name: String,
    folder: String,
    tabs: Vec<TestTab>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestTab {
    id: String,
    name: String,
    root: TestNode,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestNode {
    id: String,
    #[serde(rename = "type")]
    node_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content: Option<TestContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    children: Option<Vec<TestNode>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TestContent {
    terminal: String,
}

#[googletest::test]
fn aiw_in_live_hc_session_spawns_workspace_and_runs_in_place() -> TestResult {
    let Ok(hc_bin) = which::which("hc") else {
        eprintln!("Skipping live hc session test: hc binary unavailable");
        return Ok(());
    };

    let scratch = tempfile::tempdir()?;
    let run_dir = scratch.path().join("run");
    let cfg_dir = scratch.path().join("config");
    let data_dir = scratch.path().join("data");
    let state_dir = scratch.path().join("state");
    let bin_dir = scratch.path().join("bin");
    for d in [&run_dir, &cfg_dir, &data_dir, &state_dir, &bin_dir] {
        std::fs::create_dir_all(d)?;
    }

    let mock_fence = bin_dir.join("fence");
    std::fs::write(
        &mock_fence,
        "#!/bin/sh\necho \"pwd=$(pwd) args=$*\" > .live_hc_marker\n",
    )?;
    std::fs::set_permissions(&mock_fence, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());

    let repo_dir = tempfile::tempdir()?;
    let repo = repo_dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let aiw_exe = env!("CARGO_BIN_EXE_aiw");

    // 1. Launching from a non-workspace hc terminal ("launcher") spawns "live-hc-ws" and attaches.
    let spawn_cmd = format!("{aiw_exe} agy live-hc-ws -- --version");
    let spawn_res = Command::new(&hc_bin)
        .args(["run", "--rm", "--name", "launcher", &spawn_cmd])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env_remove("HC_TERMINAL_ID")
        .env_remove("HC_TERMINAL_SOCKET")
        .env_remove("HC_SCOPE")
        .env("PATH", &test_path)
        .env("HC_BIN_PATH", &hc_bin)
        .env("HC_SESSION", "aiw-it")
        .env("XDG_RUNTIME_DIR", &run_dir)
        .env("XDG_CONFIG_HOME", &cfg_dir)
        .env("XDG_DATA_HOME", &data_dir)
        .env("XDG_STATE_HOME", &state_dir)
        .output();

    // 2. Launching from inside a terminal already named "live-hc-ws" labels it and runs in place.
    let ws_dir = repo.join(".workspaces").join("live-hc-ws");
    let inplace_marker = ws_dir.join(".live_hc_inplace");
    std::fs::write(
        &mock_fence,
        format!(
            "#!/bin/sh\necho \"inplace args=$*\" > {}\n",
            inplace_marker.display()
        ),
    )?;
    let inplace_res = Command::new(&hc_bin)
        .args(["run", "--name", "live-hc-ws", &spawn_cmd])
        .current_dir(repo)
        .env_remove("HERDR_ENV")
        .env_remove("HC_TERMINAL_ID")
        .env_remove("HC_TERMINAL_SOCKET")
        .env_remove("HC_SCOPE")
        .env("PATH", &test_path)
        .env("HC_BIN_PATH", &hc_bin)
        .env("HC_SESSION", "aiw-it")
        .env("XDG_RUNTIME_DIR", &run_dir)
        .env("XDG_CONFIG_HOME", &cfg_dir)
        .env("XDG_DATA_HOME", &data_dir)
        .env("XDG_STATE_HOME", &state_dir)
        .output();

    let inspect_res = Command::new(&hc_bin)
        .args(["get", "--json", "live-hc-ws"])
        .env_remove("HC_TERMINAL_ID")
        .env_remove("HC_TERMINAL_SOCKET")
        .env_remove("HC_SCOPE")
        .env("HC_SESSION", "aiw-it")
        .env("XDG_RUNTIME_DIR", &run_dir)
        .env("XDG_CONFIG_HOME", &cfg_dir)
        .env("XDG_DATA_HOME", &data_dir)
        .env("XDG_STATE_HOME", &state_dir)
        .output();

    drop(
        Command::new(&hc_bin)
            .args(["server", "stop"])
            .env_remove("HC_TERMINAL_ID")
            .env_remove("HC_TERMINAL_SOCKET")
            .env_remove("HC_SCOPE")
            .env("HC_SESSION", "aiw-it")
            .env("XDG_RUNTIME_DIR", &run_dir)
            .env("XDG_CONFIG_HOME", &cfg_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("XDG_STATE_HOME", &state_dir)
            .output(),
    );

    let spawn_out = spawn_res?;
    expect_that!(
        spawn_out.status.success(),
        is_true(),
        "spawn stderr: {}",
        String::from_utf8_lossy(&spawn_out.stderr)
    );
    expect_that!(ws_dir.join(".live_hc_marker").exists(), is_true());

    let inplace_out = inplace_res?;
    expect_that!(
        inplace_out.status.success(),
        is_true(),
        "inplace stderr: {}",
        String::from_utf8_lossy(&inplace_out.stderr)
    );
    expect_that!(inplace_marker.exists(), is_true());

    let inspect_out = inspect_res?;
    expect_that!(inspect_out.status.success(), is_true());
    let inspect_json = String::from_utf8_lossy(&inspect_out.stdout);
    expect_that!(&inspect_json, contains_substring("\"agent\":\"agy\""));
    expect_that!(&inspect_json, contains_substring("\"source\":\"aiw\""));
    expect_that!(
        &inspect_json,
        contains_substring("\"workspace\":\"live-hc-ws\"")
    );

    Ok(())
}

#[googletest::test]
fn aiw_in_live_hc_herdr_space_creates_named_tab_in_doc() -> TestResult {
    let Ok(hc_bin) = which::which("hc") else {
        eprintln!("Skipping live hc Herdr space test: hc binary unavailable");
        return Ok(());
    };

    let scratch = tempfile::tempdir()?;
    let run_dir = scratch.path().join("run");
    let cfg_dir = scratch.path().join("config");
    let data_dir = scratch.path().join("data");
    let state_dir = scratch.path().join("state");
    let bin_dir = scratch.path().join("bin");
    for d in [&run_dir, &cfg_dir, &data_dir, &state_dir, &bin_dir] {
        std::fs::create_dir_all(d)?;
    }

    let mock_fence = bin_dir.join("fence");
    std::fs::write(
        &mock_fence,
        "#!/bin/sh\necho \"pwd=$(pwd) args=$*\" > .remote_space_marker\n",
    )?;
    std::fs::set_permissions(&mock_fence, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());

    let repo_dir = tempfile::tempdir()?;
    let repo = repo_dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let hc_cmd = |args: &[&str]| {
        let mut cmd = Command::new(&hc_bin);
        cmd.args(args)
            .current_dir(repo)
            .env_remove("HERDR_ENV")
            .env_remove("HC_TERMINAL_ID")
            .env_remove("HC_TERMINAL_SOCKET")
            .env_remove("HC_SCOPE")
            .env("PATH", &test_path)
            .env("HC_BIN_PATH", &hc_bin)
            .env("HC_SESSION", "aiw-space-it")
            .env("XDG_RUNTIME_DIR", &run_dir)
            .env("XDG_CONFIG_HOME", &cfg_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("XDG_STATE_HOME", &state_dir);
        cmd
    };

    // Start the isolated hc daemon and seed `"herdr-app"` with a remote space `sp1` and caller tab `tb1`.
    drop(hc_cmd(&["server", "start"]).output());

    let seed_req = TestRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: 1,
        method: "doc.set".to_string(),
        params: TestDocSetParams {
            name: "herdr-app".to_string(),
            version: 0,
            value: TestDoc {
                spaces: vec![TestSpace {
                    id: "sp1".to_string(),
                    name: "aiw".to_string(),
                    folder: repo.display().to_string(),
                    tabs: vec![TestTab {
                        id: "tb1".to_string(),
                        name: String::new(),
                        root: TestNode {
                            id: "tb1".to_string(),
                            node_type: "row".to_string(),
                            content: None,
                            children: Some(vec![TestNode {
                                id: "p1".to_string(),
                                node_type: "block".to_string(),
                                content: Some(TestContent {
                                    terminal: "t1".to_string(),
                                }),
                                children: None,
                            }]),
                        },
                    }],
                }],
            },
        },
    };

    let mut seed_child = hc_cmd(&["connect"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = seed_child.stdin.take() {
        writeln!(stdin, "{}", serde_json::to_string(&seed_req)?)?;
    }
    let seed_out = seed_child.wait_with_output()?;

    // Run `aiw agy remote-ws` from inside a launcher terminal labeled as part of `sp1` / `tb1`.
    let aiw_exe = env!("CARGO_BIN_EXE_aiw");
    let spawn_cmd = format!("{aiw_exe} agy remote-ws -- --version");
    let spawn_res = hc_cmd(&[
        "run",
        "--rm",
        "--label",
        "herdr.space=sp1",
        "--label",
        "herdr.tab=tb1",
        &spawn_cmd,
    ])
    .output();

    // Read `"herdr-app"` back from the live `hc` daemon.
    let get_req = TestRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: 1,
        method: "doc.get".to_string(),
        params: TestDocGetParams { name: "herdr-app" },
    };
    let mut get_child = hc_cmd(&["connect"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = get_child.stdin.take() {
        writeln!(stdin, "{}", serde_json::to_string(&get_req)?)?;
    }
    let doc_get_out = get_child.wait_with_output();

    // Wait briefly for the background `--bg` workspace terminal to write its marker file.
    let marker = repo
        .join(".workspaces")
        .join("remote-ws")
        .join(".remote_space_marker");
    for _ in 0..20 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    drop(hc_cmd(&["server", "stop"]).output());

    expect_that!(seed_out.status.success(), is_true());
    let spawn_out = spawn_res?;
    expect_that!(
        spawn_out.status.success(),
        is_true(),
        "spawn stderr: {}",
        String::from_utf8_lossy(&spawn_out.stderr)
    );
    expect_that!(marker.exists(), is_true());

    let doc_out = doc_get_out?;
    expect_that!(doc_out.status.success(), is_true());
    let doc_resp: TestRpcResponse<TestDocGetResult> = serde_json::from_str(
        String::from_utf8_lossy(&doc_out.stdout)
            .lines()
            .next()
            .unwrap_or("{}"),
    )?;
    let space = doc_resp.result.value.spaces.first();
    expect_that!(space.map(|s| s.tabs.len()), some(eq(2)));
    expect_that!(
        space.and_then(|s| s.tabs.first()).map(|t| t.id.as_str()),
        some(eq("tb1"))
    );
    expect_that!(
        space.and_then(|s| s.tabs.get(1)).map(|t| t.name.as_str()),
        some(eq("remote-ws"))
    );

    Ok(())
}

#[googletest::test]
fn aiw_in_live_hc_herdr_space_preserves_failed_terminal_output() -> TestResult {
    let Ok(hc_bin) = which::which("hc") else {
        eprintln!("Skipping live hc failed terminal test: hc binary unavailable");
        return Ok(());
    };

    let scratch = tempfile::tempdir()?;
    let run_dir = scratch.path().join("run");
    let cfg_dir = scratch.path().join("config");
    let data_dir = scratch.path().join("data");
    let state_dir = scratch.path().join("state");
    let bin_dir = scratch.path().join("bin");
    for d in [&run_dir, &cfg_dir, &data_dir, &state_dir, &bin_dir] {
        std::fs::create_dir_all(d)?;
    }

    let mock_fence = bin_dir.join("fence");
    std::fs::write(
        &mock_fence,
        "#!/bin/sh\necho \"simulated launch failure\" >&2\nexit 1\n",
    )?;
    std::fs::set_permissions(&mock_fence, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());

    let repo_dir = tempfile::tempdir()?;
    let repo = repo_dir.path();
    init_test_jj_repo(repo);
    write_test_fence_json(repo);

    let hc_cmd = |args: &[&str]| {
        let mut cmd = Command::new(&hc_bin);
        cmd.args(args)
            .current_dir(repo)
            .env_remove("HERDR_ENV")
            .env_remove("HC_TERMINAL_ID")
            .env_remove("HC_TERMINAL_SOCKET")
            .env_remove("HC_SCOPE")
            .env_remove("SHELL")
            .env("PATH", &test_path)
            .env("HC_BIN_PATH", &hc_bin)
            .env("HC_SESSION", "aiw-fail-it")
            .env("XDG_RUNTIME_DIR", &run_dir)
            .env("XDG_CONFIG_HOME", &cfg_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("XDG_STATE_HOME", &state_dir);
        cmd
    };

    drop(hc_cmd(&["server", "start"]).output());

    let seed_req = TestRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: 1,
        method: "doc.set".to_string(),
        params: TestDocSetParams {
            name: "herdr-app".to_string(),
            version: 0,
            value: TestDoc {
                spaces: vec![TestSpace {
                    id: "sp1".to_string(),
                    name: "aiw".to_string(),
                    folder: repo.display().to_string(),
                    tabs: vec![TestTab {
                        id: "tb1".to_string(),
                        name: String::new(),
                        root: TestNode {
                            id: "tb1".to_string(),
                            node_type: "row".to_string(),
                            content: None,
                            children: Some(vec![TestNode {
                                id: "p1".to_string(),
                                node_type: "block".to_string(),
                                content: Some(TestContent {
                                    terminal: "t1".to_string(),
                                }),
                                children: None,
                            }]),
                        },
                    }],
                }],
            },
        },
    };

    let mut seed_child = hc_cmd(&["connect"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = seed_child.stdin.take() {
        writeln!(stdin, "{}", serde_json::to_string(&seed_req)?)?;
    }
    let seed_out = seed_child.wait_with_output()?;

    let aiw_exe = env!("CARGO_BIN_EXE_aiw");
    let spawn_cmd = format!("{aiw_exe} agy failing-ws");
    let spawn_res = hc_cmd(&[
        "run",
        "--rm",
        "--label",
        "herdr.space=sp1",
        "--label",
        "herdr.tab=tb1",
        &spawn_cmd,
    ])
    .output();

    // Poll briefly until the failure banner appears in the kept fallback shell.
    let mut read_res = None;
    for _ in 0..30 {
        let out = hc_cmd(&["read", "failing-ws"]).output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let ready = out.status.success() && stdout.contains("[aiw] command exited with status 1");
        read_res = Some(out);
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    let inspect_res = hc_cmd(&["get", "--json", "failing-ws"]).output();

    drop(hc_cmd(&["server", "stop"]).output());

    expect_that!(seed_out.status.success(), is_true());
    let spawn_out = spawn_res?;
    expect_that!(
        spawn_out.status.success(),
        is_true(),
        "spawn stderr: {}",
        String::from_utf8_lossy(&spawn_out.stderr)
    );

    let inspect_out = inspect_res?;
    expect_that!(
        inspect_out.status.success(),
        is_true(),
        "hc get stderr: {}",
        String::from_utf8_lossy(&inspect_out.stderr)
    );
    let inspect_json = String::from_utf8_lossy(&inspect_out.stdout);
    // The terminal must stay `live` in the fallback shell so Herdr Desktop does not auto-close the tab.
    expect_that!(&inspect_json, contains_substring("\"state\":\"live\""));
    expect_that!(&inspect_json, contains_substring("\"rm\":false"));
    expect_that!(&inspect_json, contains_substring("\"keep\":true"));

    let read_out = read_res.ok_or("missing hc read response")?;
    expect_that!(read_out.status.success(), is_true());
    let screen = String::from_utf8_lossy(&read_out.stdout);
    expect_that!(
        screen.as_ref(),
        contains_substring("simulated launch failure")
    );
    expect_that!(
        screen.as_ref(),
        contains_substring("[aiw] command exited with status 1")
    );

    Ok(())
}

#[googletest::test]
fn aiw_in_live_hc_herdr_space_allows_same_workspace_name_across_repositories() -> TestResult {
    let Ok(hc_bin) = which::which("hc") else {
        eprintln!("Skipping live hc cross-repo workspace test: hc binary unavailable");
        return Ok(());
    };

    let scratch = tempfile::tempdir()?;
    let run_dir = scratch.path().join("run");
    let cfg_dir = scratch.path().join("config");
    let data_dir = scratch.path().join("data");
    let state_dir = scratch.path().join("state");
    let bin_dir = scratch.path().join("bin");
    let repo_a = scratch.path().join("repo-a");
    let repo_b = scratch.path().join("repo-b");
    for d in [
        &run_dir, &cfg_dir, &data_dir, &state_dir, &bin_dir, &repo_a, &repo_b,
    ] {
        std::fs::create_dir_all(d)?;
    }

    init_test_jj_repo(&repo_a);
    write_test_fence_json(&repo_a);
    init_test_jj_repo(&repo_b);
    write_test_fence_json(&repo_b);

    // Keep spawned mock fence processes alive briefly so both workspaces are live simultaneously.
    let mock_fence = bin_dir.join("fence");
    std::fs::write(
        &mock_fence,
        "#!/bin/sh\necho \"pwd=$(pwd)\" > .cross_repo_marker\nsleep 30\n",
    )?;
    std::fs::set_permissions(&mock_fence, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());

    let hc_cmd = |cwd: &Path, args: &[&str]| {
        let mut cmd = Command::new(&hc_bin);
        cmd.args(args)
            .current_dir(cwd)
            .env_remove("HERDR_ENV")
            .env_remove("HC_TERMINAL_ID")
            .env_remove("HC_TERMINAL_SOCKET")
            .env_remove("HC_SCOPE")
            .env("PATH", &test_path)
            .env("HC_BIN_PATH", &hc_bin)
            .env("HC_SESSION", "aiw-xrepo-it")
            .env("XDG_RUNTIME_DIR", &run_dir)
            .env("XDG_CONFIG_HOME", &cfg_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("XDG_STATE_HOME", &state_dir);
        cmd
    };

    drop(hc_cmd(&repo_a, &["server", "start"]).output());

    let seed_req = TestRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: 1,
        method: "doc.set".to_string(),
        params: TestDocSetParams {
            name: "herdr-app".to_string(),
            version: 0,
            value: TestDoc {
                spaces: vec![
                    TestSpace {
                        id: "spa".to_string(),
                        name: "repo-a".to_string(),
                        folder: repo_a.display().to_string(),
                        tabs: vec![TestTab {
                            id: "tba".to_string(),
                            name: String::new(),
                            root: TestNode {
                                id: "tba".to_string(),
                                node_type: "row".to_string(),
                                content: None,
                                children: Some(vec![TestNode {
                                    id: "pa".to_string(),
                                    node_type: "block".to_string(),
                                    content: Some(TestContent {
                                        terminal: "t901".to_string(),
                                    }),
                                    children: None,
                                }]),
                            },
                        }],
                    },
                    TestSpace {
                        id: "spb".to_string(),
                        name: "repo-b".to_string(),
                        folder: repo_b.display().to_string(),
                        tabs: vec![TestTab {
                            id: "tbb".to_string(),
                            name: String::new(),
                            root: TestNode {
                                id: "tbb".to_string(),
                                node_type: "row".to_string(),
                                content: None,
                                children: Some(vec![TestNode {
                                    id: "pb".to_string(),
                                    node_type: "block".to_string(),
                                    content: Some(TestContent {
                                        terminal: "t902".to_string(),
                                    }),
                                    children: None,
                                }]),
                            },
                        }],
                    },
                ],
            },
        },
    };

    let mut seed_child = hc_cmd(&repo_a, &["connect"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = seed_child.stdin.take() {
        writeln!(stdin, "{}", serde_json::to_string(&seed_req)?)?;
    }
    let seed_out = seed_child.wait_with_output()?;

    let aiw_exe = env!("CARGO_BIN_EXE_aiw");
    let spawn_cmd = format!("{aiw_exe} agy dependabot");

    // 1. Launch `dependabot` in `repo-a` (space `spa`).
    let spawn_a = hc_cmd(
        &repo_a,
        &[
            "run",
            "--rm",
            "--label",
            "herdr.space=spa",
            "--label",
            "herdr.tab=tba",
            &spawn_cmd,
        ],
    )
    .output();

    // 2. While `repo-a`'s `dependabot` terminal is live, launch `dependabot` in `repo-b` (space `spb`).
    let spawn_b = hc_cmd(
        &repo_b,
        &[
            "run",
            "--rm",
            "--label",
            "herdr.space=spb",
            "--label",
            "herdr.tab=tbb",
            &spawn_cmd,
        ],
    )
    .output();

    let marker_a = repo_a
        .join(".workspaces")
        .join("dependabot")
        .join(".cross_repo_marker");
    let marker_b = repo_b
        .join(".workspaces")
        .join("dependabot")
        .join(".cross_repo_marker");
    for _ in 0..30 {
        if marker_a.exists() && marker_b.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    let get_req = TestRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: 1,
        method: "doc.get".to_string(),
        params: TestDocGetParams { name: "herdr-app" },
    };
    let mut get_child = hc_cmd(&repo_a, &["connect"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = get_child.stdin.take() {
        writeln!(stdin, "{}", serde_json::to_string(&get_req)?)?;
    }
    let doc_get_out = get_child.wait_with_output();

    let ls_out = hc_cmd(
        &repo_a,
        &["ls", "--json", "--label", "workspace=dependabot"],
    )
    .output();

    drop(hc_cmd(&repo_a, &["server", "stop"]).output());

    expect_that!(seed_out.status.success(), is_true());
    let out_a = spawn_a?;
    expect_that!(
        out_a.status.success(),
        is_true(),
        "repo-a stderr: {}",
        String::from_utf8_lossy(&out_a.stderr)
    );
    let out_b = spawn_b?;
    expect_that!(
        out_b.status.success(),
        is_true(),
        "repo-b stderr: {}",
        String::from_utf8_lossy(&out_b.stderr)
    );

    expect_that!(marker_a.exists(), is_true());
    expect_that!(marker_b.exists(), is_true());

    let ls_stdout = String::from_utf8_lossy(&ls_out?.stdout).into_owned();
    expect_that!(&ls_stdout, contains_substring("\"name\":\"dependabot\""));
    expect_that!(
        &ls_stdout,
        contains_substring("\"name\":\"repo-b-dependabot\"")
    );

    let doc_resp: TestRpcResponse<TestDocGetResult> = serde_json::from_str(
        String::from_utf8_lossy(&doc_get_out?.stdout)
            .lines()
            .next()
            .unwrap_or("{}"),
    )?;
    let space_a = doc_resp.result.value.spaces.iter().find(|s| s.id == "spa");
    let space_b = doc_resp.result.value.spaces.iter().find(|s| s.id == "spb");
    expect_that!(space_a.map(|s| s.tabs.len()), some(eq(2)));
    expect_that!(space_b.map(|s| s.tabs.len()), some(eq(2)));
    expect_that!(
        space_a.and_then(|s| s.tabs.get(1)).map(|t| t.name.as_str()),
        some(eq("dependabot"))
    );
    expect_that!(
        space_b.and_then(|s| s.tabs.get(1)).map(|t| t.name.as_str()),
        some(eq("dependabot"))
    );

    Ok(())
}
