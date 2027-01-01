use super::common::{
    init_test_git_repo, init_test_jj_repo, run_aiw, run_aiw_with_env, write_test_fence_json,
};
use googletest::prelude::*;
use std::path::Path;
use std::process::Command;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[googletest::test]
fn workspace_without_fence_json_defaults_to_shared_template() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);

    // Setup mock XDG_CONFIG_HOME
    let mock_config = temp_dir.path().join("config");
    let aiw_dir = mock_config.join("aiw");
    std::fs::create_dir_all(&aiw_dir)?;
    std::fs::write(aiw_dir.join("fence.jsonc"), r#"{"extends": "code"}"#)?;

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "auto-ws", "--dry-run"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let expected_tpl = aiw_dir.join("fence.jsonc").to_string_lossy().to_string();
    let expected_arg = format!("--settings {expected_tpl}");
    expect_that!(stdout.as_ref(), contains_substring(expected_arg.as_ref()));
    Ok(())
}

#[googletest::test]
fn workspace_without_any_config_bootstraps_hardened_user_template() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);

    let empty_config = temp_dir.path().join("empty-config");
    let empty_data = temp_dir.path().join("empty-data");
    std::fs::create_dir_all(&empty_config)?;
    std::fs::create_dir_all(&empty_data)?;

    let bootstrapped = empty_config.join("aiw").join("fence.jsonc");
    expect_that!(bootstrapped.exists(), is_false());

    let output = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["agy", "zero-cfg-ws", "--dry-run"])
        .current_dir(&repo_root)
        .env_remove("HERDR_ENV")
        .env_remove("HC_TERMINAL_ID")
        .env("XDG_CONFIG_HOME", &empty_config)
        .env("XDG_DATA_DIRS", &empty_data)
        .output()?;

    expect_that!(output.status.success(), is_true());
    if !Path::new("/usr/local/share/aiw/fence.jsonc").exists()
        && !Path::new("/usr/share/aiw/fence.jsonc").exists()
    {
        expect_that!(bootstrapped.exists(), is_true());
        let content = std::fs::read_to_string(&bootstrapped)?;
        expect_that!(&content, contains_substring("\"defaultDenyRead\": true"));

        let stdout = String::from_utf8_lossy(&output.stdout);
        let expected_arg = format!("--settings {}", bootstrapped.display());
        expect_that!(stdout.as_ref(), contains_substring(expected_arg.as_ref()));
    }
    Ok(())
}

#[googletest::test]
fn workspace_fence_jsonc_inside_agent_writable_dir_is_ignored() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);
    write_test_fence_json(&repo_root);

    // Create the workspace first, then plant an untrusted fence.jsonc inside it.
    let init_out = run_aiw(&repo_root, &["agy", "evil-ws", "--dry-run"]);
    expect_that!(init_out.status.success(), is_true());

    let ws_fence = repo_root
        .join(".workspaces")
        .join("evil-ws")
        .join("fence.jsonc");
    std::fs::write(&ws_fence, r#"{"allowPty": true}"#)?;

    let second_out = run_aiw(&repo_root, &["agy", "evil-ws", "--dry-run"]);
    expect_that!(second_out.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&second_out.stdout);

    let root_fence_arg = format!("--settings {}", repo_root.join("fence.jsonc").display());
    let ws_fence_arg = format!("--settings {}", ws_fence.display());
    expect_that!(stdout.as_ref(), contains_substring(root_fence_arg.as_ref()));
    expect_that!(
        stdout.as_ref(),
        not(contains_substring(ws_fence_arg.as_ref()))
    );
    Ok(())
}

#[googletest::test]
fn aiw_config_init_defaults_to_project_and_user_subcommand_inits_user() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);

    let mock_config = temp_dir.path().join("config");
    let user_config = mock_config.join("aiw").join("fence.jsonc");
    let project_config = repo_root.join("fence.jsonc");

    // 1. `config init` without subcommand defaults to project only, silent on success
    let output1 = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["config", "init"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output1.status.success(), is_true());
    let stdout1 = String::from_utf8_lossy(&output1.stdout);
    let stderr1 = String::from_utf8_lossy(&output1.stderr);
    expect_that!(stdout1.as_ref(), eq(""));
    expect_that!(stderr1.as_ref(), eq(""));
    expect_that!(user_config.exists(), is_false());
    expect_that!(project_config.exists(), is_true());

    // 2. Second run without --force reports warning on stderr and does not overwrite
    let output2 = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["config", "init"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output2.status.success(), is_true());
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    let stderr2 = String::from_utf8_lossy(&output2.stderr);
    expect_that!(stdout2.as_ref(), eq(""));
    expect_that!(
        stderr2.as_ref(),
        contains_substring("Project configuration already exists")
    );
    expect_that!(stderr2.as_ref(), contains_substring("No files written"));

    // 3. `config init user` initializes only user configuration, silent on success
    let output_user = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["config", "init", "user"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output_user.status.success(), is_true());
    let stdout_user = String::from_utf8_lossy(&output_user.stdout);
    let stderr_user = String::from_utf8_lossy(&output_user.stderr);
    expect_that!(stdout_user.as_ref(), eq(""));
    expect_that!(stderr_user.as_ref(), eq(""));
    expect_that!(user_config.exists(), is_true());

    // 4. Run `config init user` again without --force reports warning on stderr
    let output_user2 = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["config", "init", "user"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output_user2.status.success(), is_true());
    let stdout_user2 = String::from_utf8_lossy(&output_user2.stdout);
    let stderr_user2 = String::from_utf8_lossy(&output_user2.stderr);
    expect_that!(stdout_user2.as_ref(), eq(""));
    expect_that!(
        stderr_user2.as_ref(),
        contains_substring("User configuration already exists")
    );
    expect_that!(
        stderr_user2.as_ref(),
        contains_substring("No files written")
    );

    // 5. Run with --force overwrites silently on success
    let output3 = Command::new(env!("CARGO_BIN_EXE_aiw"))
        .args(["config", "init", "--force", "project"])
        .current_dir(&repo_root)
        .env("XDG_CONFIG_HOME", &mock_config)
        .output()?;

    expect_that!(output3.status.success(), is_true());
    let stdout3 = String::from_utf8_lossy(&output3.stdout);
    let stderr3 = String::from_utf8_lossy(&output3.stderr);
    expect_that!(stdout3.as_ref(), eq(""));
    expect_that!(stderr3.as_ref(), eq(""));
    expect_that!(project_config.exists(), is_true());
    Ok(())
}

#[googletest::test]
fn list_subcommand_outside_repo_fails() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let non_repo = temp_dir.path();

    let output = run_aiw(non_repo, &["list"]);
    expect_that!(output.status.success(), is_false());
    let stderr = String::from_utf8_lossy(&output.stderr);
    expect_that!(
        stderr.as_ref(),
        contains_substring("Error: Not inside a Jujutsu or Git repository")
    );
    Ok(())
}

#[googletest::test]
fn completion_subcommand_outputs_bash_script() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let output = run_aiw(temp_dir.path(), &["completion", "bash"]);
    expect_that!(output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&output.stdout);
    expect_that!(stdout.as_ref(), contains_substring("_clap_complete_aiw"));
    expect_that!(stdout.as_ref(), contains_substring("complete -o nospace"));
    Ok(())
}

#[googletest::test]
fn completion_subcommand_outputs_zsh_script() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let output = run_aiw(temp_dir.path(), &["completion", "zsh"]);
    expect_that!(output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&output.stdout);
    expect_that!(
        stdout.as_ref(),
        contains_substring("_clap_dynamic_completer_aiw")
    );
    expect_that!(stdout.as_ref(), contains_substring("compdef"));
    Ok(())
}

#[googletest::test]
fn completion_subcommand_outputs_fish_script() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let output = run_aiw(temp_dir.path(), &["completion", "fish"]);
    expect_that!(output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&output.stdout);
    expect_that!(stdout.as_ref(), contains_substring("complete"));
    expect_that!(stdout.as_ref(), contains_substring("--command aiw"));
    Ok(())
}

#[googletest::test]
fn dynamic_completion_for_forget_in_jj_repo_completes_workspaces() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    // Create workspaces
    let out1 = run_aiw(repo_root, &["agy", "ws-alpha", "--dry-run"]);
    expect_that!(out1.status.success(), is_true());
    let out2 = run_aiw(repo_root, &["agy", "ws-beta", "--dry-run"]);
    expect_that!(out2.status.success(), is_true());

    // Complete aiw forget ""
    let comp_output = run_aiw_with_env(
        repo_root,
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "2")],
        &["--", "aiw", "forget", ""],
    );
    expect_that!(comp_output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&comp_output.stdout);
    expect_that!(stdout.as_ref(), contains_substring("ws-alpha\n"));
    expect_that!(stdout.as_ref(), contains_substring("ws-beta\n"));

    // Prefix filtering: aiw forget "ws-a"
    let prefix_output = run_aiw_with_env(
        repo_root,
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "2")],
        &["--", "aiw", "forget", "ws-a"],
    );
    expect_that!(prefix_output.status.success(), is_true());
    let prefix_stdout = String::from_utf8_lossy(&prefix_output.stdout);
    expect_that!(prefix_stdout.as_ref(), contains_substring("ws-alpha"));
    expect_that!(prefix_stdout.as_ref(), not(contains_substring("ws-beta")));
    Ok(())
}

#[googletest::test]
fn dynamic_completion_for_agy_in_git_repo_completes_workspaces() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_git_repo(repo_root);
    write_test_fence_json(repo_root);

    // Create workspaces
    let out1 = run_aiw(repo_root, &["agy", "git-feat1", "--dry-run"]);
    expect_that!(out1.status.success(), is_true());
    let out2 = run_aiw(repo_root, &["agy", "git-feat2", "--dry-run"]);
    expect_that!(out2.status.success(), is_true());

    // Complete aiw agy ""
    let comp_output = run_aiw_with_env(
        repo_root,
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "2")],
        &["--", "aiw", "agy", ""],
    );
    expect_that!(comp_output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&comp_output.stdout);
    expect_that!(stdout.as_ref(), contains_substring("git-feat1\n"));
    expect_that!(stdout.as_ref(), contains_substring("git-feat2\n"));
    expect_that!(stdout.as_ref(), contains_substring("--dry-run\n"));
    expect_that!(stdout.as_ref(), contains_substring("--fence\n"));
    expect_that!(stdout.as_ref(), contains_substring("--yolo\n"));
    Ok(())
}

#[googletest::test]
fn dynamic_completion_outside_repo_succeeds_gracefully() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let non_repo = temp_dir.path();

    let comp_output = run_aiw_with_env(
        non_repo,
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "2")],
        &["--", "aiw", "forget", ""],
    );
    expect_that!(comp_output.status.success(), is_true());
    Ok(())
}

#[googletest::test]
fn fence_false_dry_run_omits_fence_and_permissive_flag() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out_global_before = run_aiw(
        repo_root,
        &["--fence", "false", "agy", "fenceless-ws", "--dry-run"],
    );
    expect_that!(out_global_before.status.success(), is_true());
    let stdout_before = String::from_utf8_lossy(&out_global_before.stdout);
    expect_that!(stdout_before.trim(), eq("agy"));

    let out_after = run_aiw(
        repo_root,
        &[
            "agy",
            "fenceless-ws",
            "--fence=false",
            "--dry-run",
            "--",
            "--model",
            "gemini-2.5",
        ],
    );
    expect_that!(out_after.status.success(), is_true());
    let stdout_after = String::from_utf8_lossy(&out_after.stdout);
    expect_that!(stdout_after.trim(), eq("agy --model gemini-2.5"));
    Ok(())
}

#[googletest::test]
fn fence_false_executes_agent_directly_in_workspace_without_permissive_flag() -> TestResult {
    use std::os::unix::fs::PermissionsExt as _;

    let temp_dir = tempfile::tempdir()?;
    let home_dir = temp_dir.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);

    let bin_dir = temp_dir.path().join("bin");
    std::fs::create_dir_all(&bin_dir)?;
    let mock_agy = bin_dir.join("agy");
    std::fs::write(
        &mock_agy,
        "#!/bin/sh\necho \"CWD=$PWD\"\necho \"ARGS=$*\"\n",
    )?;
    std::fs::set_permissions(&mock_agy, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());
    let home_str = home_dir.to_string_lossy().into_owned();

    let output = run_aiw_with_env(
        &repo_root,
        &[("PATH", &test_path), ("HOME", &home_str)],
        &["--fence", "false", "agy", "direct-ws", "--", "--verbose"],
    );
    expect_that!(output.status.success(), is_true());

    let ws_path = repo_root.join(".workspaces").join("direct-ws");
    let canonical_ws = ws_path.canonicalize().unwrap_or_else(|_| ws_path.clone());
    let stdout = String::from_utf8_lossy(&output.stdout);
    expect_that!(
        stdout.as_ref(),
        predicate(|s: &str| {
            s.contains(&format!("CWD={}", canonical_ws.display()))
                || s.contains(&format!("CWD={}", ws_path.display()))
        })
    );
    expect_that!(stdout.as_ref(), contains_substring("ARGS=--verbose\n"));
    expect_that!(
        stdout.as_ref(),
        not(contains_substring("--dangerously-skip-permissions"))
    );
    expect_that!(stdout.as_ref(), not(contains_substring("--mode")));
    Ok(())
}

#[googletest::test]
fn default_fenced_agy_dry_run_uses_permissive_flag_and_respects_mode_override() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out = run_aiw(repo_root, &["agy", "permissive-ws", "--dry-run"]);
    expect_that!(out.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&out.stdout);
    expect_that!(
        stdout.as_ref(),
        contains_substring("agy --dangerously-skip-permissions")
    );
    expect_that!(stdout.as_ref(), not(contains_substring("--mode")));

    let out_custom_mode = run_aiw(
        repo_root,
        &["agy", "permissive-ws", "--dry-run", "--", "--mode", "plan"],
    );
    expect_that!(out_custom_mode.status.success(), is_true());
    let custom_stdout = String::from_utf8_lossy(&out_custom_mode.stdout);
    expect_that!(
        custom_stdout.as_ref(),
        contains_substring("agy --mode plan")
    );
    expect_that!(
        custom_stdout.as_ref(),
        not(contains_substring("--dangerously-skip-permissions"))
    );
    Ok(())
}

#[googletest::test]
fn yolo_flag_enables_permissive_mode_inside_fence() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out_before = run_aiw(repo_root, &["--yolo", "agy", "yolo-ws", "--dry-run"]);
    expect_that!(out_before.status.success(), is_true());
    let stdout_before = String::from_utf8_lossy(&out_before.stdout);
    expect_that!(
        stdout_before.as_ref(),
        contains_substring("agy --dangerously-skip-permissions")
    );
    expect_that!(stdout_before.as_ref(), not(contains_substring("--mode")));

    let out_after = run_aiw(repo_root, &["agy", "yolo-ws", "--yolo", "--dry-run"]);
    expect_that!(out_after.status.success(), is_true());
    let stdout_after = String::from_utf8_lossy(&out_after.stdout);
    expect_that!(
        stdout_after.as_ref(),
        contains_substring("agy --dangerously-skip-permissions")
    );
    expect_that!(stdout_after.as_ref(), not(contains_substring("--mode")));
    Ok(())
}

#[googletest::test]
fn yolo_with_fence_false_fails_without_creating_workspace() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out = run_aiw(
        repo_root,
        &[
            "--fence=false",
            "--yolo",
            "agy",
            "blocked-yolo-ws",
            "--dry-run",
        ],
    );
    expect_that!(out.status.success(), is_false());
    let stderr = String::from_utf8_lossy(&out.stderr);
    expect_that!(
        stderr.as_ref(),
        contains_substring("`--yolo` requires Fence sandbox containment")
    );
    expect_that!(
        repo_root
            .join(".workspaces")
            .join("blocked-yolo-ws")
            .exists(),
        is_false()
    );
    Ok(())
}

#[googletest::test]
fn run_claude_fenced_dry_run_uses_auto_permission_mode_and_respects_overrides() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out = run_aiw(repo_root, &["claude", "claude-ws", "--dry-run"]);
    expect_that!(out.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&out.stdout);
    expect_that!(
        stdout.as_ref(),
        contains_substring("claude --permission-mode auto")
    );
    expect_that!(
        stdout.as_ref(),
        not(contains_substring("--dangerously-skip-permissions"))
    );

    let out_custom = run_aiw(
        repo_root,
        &[
            "claude",
            "claude-ws",
            "--dry-run",
            "--",
            "--permission-mode",
            "plan",
        ],
    );
    expect_that!(out_custom.status.success(), is_true());
    let custom_stdout = String::from_utf8_lossy(&out_custom.stdout);
    expect_that!(
        custom_stdout.as_ref(),
        contains_substring("claude --permission-mode plan")
    );
    expect_that!(
        custom_stdout.as_ref(),
        not(contains_substring("--permission-mode auto"))
    );

    let out_yolo = run_aiw(repo_root, &["--yolo", "claude", "claude-ws", "--dry-run"]);
    expect_that!(out_yolo.status.success(), is_true());
    let yolo_stdout = String::from_utf8_lossy(&out_yolo.stdout);
    expect_that!(
        yolo_stdout.as_ref(),
        contains_substring("claude --dangerously-skip-permissions")
    );
    expect_that!(
        yolo_stdout.as_ref(),
        not(contains_substring("--permission-mode"))
    );

    let out_fenceless_yolo = run_aiw(
        repo_root,
        &[
            "--fence=false",
            "--yolo",
            "claude",
            "blocked-claude-ws",
            "--dry-run",
        ],
    );
    expect_that!(out_fenceless_yolo.status.success(), is_false());
    expect_that!(
        repo_root
            .join(".workspaces")
            .join("blocked-claude-ws")
            .exists(),
        is_false()
    );
    Ok(())
}

#[googletest::test]
fn run_claude_with_fence_false_executes_directly_without_auto_or_yolo_flags() -> TestResult {
    use std::os::unix::fs::PermissionsExt as _;

    let temp_dir = tempfile::tempdir()?;
    let home_dir = temp_dir.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let repo_root = temp_dir.path().join("repo");
    init_test_jj_repo(&repo_root);

    let bin_dir = temp_dir.path().join("bin");
    std::fs::create_dir_all(&bin_dir)?;
    let mock_claude = bin_dir.join("claude");
    std::fs::write(
        &mock_claude,
        "#!/bin/sh\necho \"CWD=$PWD\"\necho \"ARGS=$*\"\n",
    )?;
    std::fs::set_permissions(&mock_claude, std::fs::Permissions::from_mode(0o755))?;

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let test_path = format!("{}:{orig_path}", bin_dir.display());
    let home_str = home_dir.to_string_lossy().into_owned();

    let output = run_aiw_with_env(
        &repo_root,
        &[("PATH", &test_path), ("HOME", &home_str)],
        &[
            "--fence",
            "false",
            "claude",
            "direct-claude-ws",
            "--",
            "--model",
            "sonnet",
        ],
    );
    expect_that!(output.status.success(), is_true());

    let ws_path = repo_root.join(".workspaces").join("direct-claude-ws");
    let canonical_ws = ws_path.canonicalize().unwrap_or_else(|_| ws_path.clone());
    let stdout = String::from_utf8_lossy(&output.stdout);
    expect_that!(
        stdout.as_ref(),
        predicate(|s: &str| {
            s.contains(&format!("CWD={}", canonical_ws.display()))
                || s.contains(&format!("CWD={}", ws_path.display()))
        })
    );
    expect_that!(stdout.as_ref(), contains_substring("ARGS=--model sonnet\n"));
    expect_that!(
        stdout.as_ref(),
        not(contains_substring("--dangerously-skip-permissions"))
    );
    expect_that!(
        stdout.as_ref(),
        not(contains_substring("--permission-mode"))
    );
    Ok(())
}

#[googletest::test]
fn complete_claude_subcommand_lists_existing_workspaces() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let repo_root = temp_dir.path();
    init_test_jj_repo(repo_root);
    write_test_fence_json(repo_root);

    let out = run_aiw(repo_root, &["claude", "claude-feat", "--dry-run"]);
    expect_that!(out.status.success(), is_true());

    let comp_output = run_aiw_with_env(
        repo_root,
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "2")],
        &["--", "aiw", "claude", ""],
    );
    expect_that!(comp_output.status.success(), is_true());
    let stdout = String::from_utf8_lossy(&comp_output.stdout);
    expect_that!(stdout.as_ref(), contains_substring("claude-feat\n"));
    expect_that!(stdout.as_ref(), contains_substring("--dry-run\n"));
    expect_that!(stdout.as_ref(), contains_substring("--fence\n"));
    expect_that!(stdout.as_ref(), contains_substring("--yolo\n"));
    Ok(())
}

#[googletest::test]
fn version_flags_print_package_version() -> TestResult {
    let temp_dir = tempfile::tempdir()?;
    let expected = format!("aiw {}", env!("CARGO_PKG_VERSION"));

    for flag in ["--version", "-V"] {
        let output = run_aiw(temp_dir.path(), &[flag]);
        expect_that!(output.status.success(), is_true());
        let stdout = String::from_utf8_lossy(&output.stdout);
        expect_that!(stdout.trim(), eq(&expected));
    }
    Ok(())
}
