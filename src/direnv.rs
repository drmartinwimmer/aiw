use std::path::{Path, PathBuf};

use crate::tools::DirenvCommand;

/// Encapsulates direnv detection and authorization state for a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direnv {
    repo_root: PathBuf,
    allowed: bool,
}

impl Direnv {
    /// Inspects the given repository root once and determines whether direnv is active and allowed.
    #[must_use]
    pub fn new(repo_root: &Path) -> Self {
        let allowed = Self::is_dir_allowed(repo_root);
        Self {
            repo_root: repo_root.to_path_buf(),
            allowed,
        }
    }

    /// Returns `true` if direnv is active and allowed for the repository root.
    #[must_use]
    pub fn is_allowed(&self) -> bool {
        self.allowed
    }

    /// Checks if a directory contains a `.envrc` or `.env` file.
    #[must_use]
    fn has_envrc(dir: &Path) -> bool {
        dir.join(".envrc").exists() || dir.join(".env").exists()
    }

    /// Checks if `direnv` is allowed in the specified directory by inspecting `direnv status`.
    ///
    /// Supports both structured JSON output (`direnv status --json`, direnv >= 2.37.1)
    /// and standard human-readable text output (`Found RC allowed 0` or `true`, direnv < 2.37.1).
    #[must_use]
    pub fn is_dir_allowed(dir: &Path) -> bool {
        if !Self::has_envrc(dir) {
            return false;
        }

        DirenvCommand::new()
            .current_dir(dir)
            .status()
            .ok()
            .and_then(|s| s.allowed)
            .unwrap_or_default()
    }

    /// If the directory contains `.envrc` or `.env`, runs `direnv allow` on that directory.
    fn allow_dir(dir: &Path) {
        if Self::has_envrc(dir) {
            drop(DirenvCommand::new().current_dir(dir).allow());
        }
    }

    /// If direnv is allowed for the repository and the workspace directory contains an `.envrc` or `.env`,
    /// runs `direnv allow` on the workspace directory.
    pub fn allow_workspace(&self, workspace_path: &Path) {
        if self.allowed {
            Self::allow_dir(workspace_path);
        }
    }

    fn file_bytes_match(first: &Path, second: &Path) -> bool {
        match (std::fs::read(first), std::fs::read(second)) {
            (Ok(bytes_a), Ok(bytes_b)) => bytes_a == bytes_b,
            (Err(err_a), Err(err_b)) => {
                err_a.kind() == std::io::ErrorKind::NotFound
                    && err_b.kind() == std::io::ErrorKind::NotFound
            }
            _ => false,
        }
    }

    fn matches_repo_rc_files(&self, workspace_path: &Path) -> bool {
        Self::file_bytes_match(
            &self.repo_root.join(".envrc"),
            &workspace_path.join(".envrc"),
        ) && Self::file_bytes_match(&self.repo_root.join(".env"), &workspace_path.join(".env"))
    }

    /// Ensures `direnv exec .` can run in `workspace_path` when direnv is active for the repository.
    ///
    /// - If direnv is not active for the repository root, or the workspace has no `.envrc`/`.env`,
    ///   returns `Ok(())`.
    /// - If the workspace was newly created, authorizes it via `direnv allow`.
    /// - If the workspace already existed and its `.envrc`/`.env` is blocked, auto-allows it only
    ///   when its rc files are byte-identical to the already-allowed repository root; otherwise
    ///   returns `Err(workspace_path)` without calling `direnv allow`.
    pub(crate) fn ensure_workspace_allowed(
        &self,
        workspace_path: &Path,
        is_new_workspace: bool,
    ) -> Result<(), PathBuf> {
        if !self.allowed || !Self::has_envrc(workspace_path) {
            return Ok(());
        }

        if is_new_workspace {
            Self::allow_dir(workspace_path);
        }

        if Self::is_dir_allowed(workspace_path) {
            return Ok(());
        }

        if !is_new_workspace && self.matches_repo_rc_files(workspace_path) {
            Self::allow_dir(workspace_path);
            if Self::is_dir_allowed(workspace_path) {
                return Ok(());
            }
        }

        Err(workspace_path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use googletest::prelude::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[googletest::test]
    fn has_envrc_detects_envrc_and_env() -> TestResult {
        let temp_dir = tempfile::tempdir()?;
        let path = temp_dir.path();
        expect_that!(Direnv::has_envrc(path), is_false());

        std::fs::write(path.join(".env"), "A=1\n")?;
        expect_that!(Direnv::has_envrc(path), is_true());

        std::fs::remove_file(path.join(".env"))?;
        std::fs::write(path.join(".envrc"), "export A=1\n")?;
        expect_that!(Direnv::has_envrc(path), is_true());
        Ok(())
    }

    #[googletest::test]
    fn is_direnv_allowed_returns_false_for_directory_without_envrc() -> TestResult {
        let temp_dir = tempfile::tempdir()?;
        expect_that!(Direnv::is_dir_allowed(temp_dir.path()), is_false());
        Ok(())
    }

    #[googletest::test]
    fn is_direnv_allowed_checks_authorization_status() -> TestResult {
        if which::which("direnv").is_err() {
            return Ok(());
        }
        let temp_dir = tempfile::tempdir()?;
        let envrc = temp_dir.path().join(".envrc");
        std::fs::write(&envrc, "export TEST_VAR=1\n")?;

        // Before allow, should be false
        expect_that!(Direnv::is_dir_allowed(temp_dir.path()), is_false());

        // Allow it
        DirenvCommand::new().current_dir(temp_dir.path()).allow()?;

        // After allow, should be true
        expect_that!(Direnv::is_dir_allowed(temp_dir.path()), is_true());
        Ok(())
    }

    #[googletest::test]
    fn direnv_struct_encapsulates_state_and_allows_workspace() -> TestResult {
        if which::which("direnv").is_err() {
            return Ok(());
        }
        let temp_dir = tempfile::tempdir()?;
        let repo_root = temp_dir.path().join("repo");
        let ws_dir = temp_dir.path().join("ws");
        std::fs::create_dir_all(&repo_root)?;
        std::fs::create_dir_all(&ws_dir)?;

        let repo_envrc = repo_root.join(".envrc");
        std::fs::write(&repo_envrc, "export R=1\n")?;
        let ws_envrc = ws_dir.join(".envrc");
        std::fs::write(&ws_envrc, "export W=1\n")?;

        // When repo is unallowed:
        let unallowed_direnv = Direnv::new(&repo_root);
        expect_that!(unallowed_direnv.is_allowed(), is_false());
        unallowed_direnv.allow_workspace(&ws_dir);
        expect_that!(Direnv::is_dir_allowed(&ws_dir), is_false());

        // Allow repo:
        DirenvCommand::new().current_dir(&repo_root).allow()?;

        // When repo is allowed:
        let allowed_direnv = Direnv::new(&repo_root);
        expect_that!(allowed_direnv.is_allowed(), is_true());
        allowed_direnv.allow_workspace(&ws_dir);
        expect_that!(Direnv::is_dir_allowed(&ws_dir), is_true());
        Ok(())
    }

    #[googletest::test]
    fn ensure_workspace_allowed_handles_matching_and_diverged_existing_envrc() -> TestResult {
        if which::which("direnv").is_err() {
            return Ok(());
        }
        let temp_dir = tempfile::tempdir()?;
        let repo_root = temp_dir.path().join("repo");
        let matching_ws = temp_dir.path().join("ws-matching");
        let diverged_ws = temp_dir.path().join("ws-diverged");
        let extra_env_ws = temp_dir.path().join("ws-extra-env");
        let no_rc_ws = temp_dir.path().join("ws-no-rc");
        for dir in [
            &repo_root,
            &matching_ws,
            &diverged_ws,
            &extra_env_ws,
            &no_rc_ws,
        ] {
            std::fs::create_dir_all(dir)?;
        }

        std::fs::write(repo_root.join(".envrc"), "export ROOT=1\n")?;
        std::fs::write(matching_ws.join(".envrc"), "export ROOT=1\n")?;
        std::fs::write(diverged_ws.join(".envrc"), "export ROOT=2\n")?;
        std::fs::write(extra_env_ws.join(".envrc"), "export ROOT=1\n")?;
        std::fs::write(extra_env_ws.join(".env"), "SECRET=1\n")?;

        // When repo is not allowed, existing workspaces are untouched and Ok(()) is returned.
        let unallowed = Direnv::new(&repo_root);
        expect_that!(
            unallowed.ensure_workspace_allowed(&matching_ws, false),
            ok(anything())
        );
        expect_that!(Direnv::is_dir_allowed(&matching_ws), is_false());

        // Allow repo root.
        DirenvCommand::new().current_dir(&repo_root).allow()?;
        let allowed = Direnv::new(&repo_root);
        expect_that!(allowed.is_allowed(), is_true());

        // Workspace without .envrc inherits repo_root and succeeds.
        expect_that!(
            allowed.ensure_workspace_allowed(&no_rc_ws, false),
            ok(anything())
        );

        // Existing workspace with byte-identical .envrc is safely auto-allowed.
        expect_that!(Direnv::is_dir_allowed(&matching_ws), is_false());
        expect_that!(
            allowed.ensure_workspace_allowed(&matching_ws, false),
            ok(anything())
        );
        expect_that!(Direnv::is_dir_allowed(&matching_ws), is_true());

        // Existing workspace with diverged .envrc is NOT auto-allowed and returns Err(path).
        expect_that!(
            allowed.ensure_workspace_allowed(&diverged_ws, false),
            err(eq(&diverged_ws))
        );
        expect_that!(Direnv::is_dir_allowed(&diverged_ws), is_false());

        // Existing workspace with matching .envrc plus an extra .env is NOT auto-allowed.
        expect_that!(
            allowed.ensure_workspace_allowed(&extra_env_ws, false),
            err(eq(&extra_env_ws))
        );
        expect_that!(Direnv::is_dir_allowed(&extra_env_ws), is_false());
        Ok(())
    }
}
