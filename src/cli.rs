use std::path::{Path, PathBuf};

use crate::config::{ConfigInitError, ConfigInitializer};
use crate::direnv::Direnv;
use crate::hc::{Hc, HcError};
use crate::herdr::{Herdr, HerdrError};
use crate::sandbox::{SandboxBuilder, SandboxError};
use crate::vcs::Vcs;
use crate::workspace::{Workspace, WorkspaceError};
use clap::{Parser, Subcommand};
use clap_complete::engine::CompletionCandidate;
use clapback::Command;

#[derive(Parser, Debug)]
#[command(name = "aiw", version, about = "AI Workspace Launcher")]
pub struct Cli {
    /// Run agent inside a Fence sandbox
    #[arg(long, global = true, default_value_t = true, action = clap::ArgAction::Set)]
    fence: bool,

    /// Launch agent in permissive (yolo) mode (--dangerously-skip-permissions); requires --fence=true
    #[arg(long, global = true)]
    yolo: bool,

    #[command(subcommand)]
    command: Commands,
}

impl Cli {
    pub fn run() -> Result<(), AppError> {
        let cli = Self::parse();
        cli.execute()
    }

    fn execute(self) -> Result<(), AppError> {
        if !self.fence && self.yolo {
            return Err(AppError::YoloRequiresFence);
        }
        self.command.run(self.fence, self.yolo)
    }
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum Commands {
    /// Launch agy in an isolated Fence sandbox for a workspace
    Agy(AgyCommand),
    /// Launch claude in an isolated Fence sandbox for a workspace
    Claude(ClaudeCommand),
    /// Forget a workspace
    Forget(ForgetCommand),
    /// Manage aiw configuration
    Config(ConfigCommand),
    /// List all available workspaces
    #[command(alias = "ls")]
    List(ListCommand),
    /// Generate shell completion script
    Completion(CompletionCommand),
}

impl Commands {
    fn run(self, fence: bool, yolo: bool) -> Result<(), AppError> {
        match self {
            Commands::Agy(cmd) => cmd.run(fence, yolo),
            Commands::Claude(cmd) => cmd.run(fence, yolo),
            Commands::Forget(cmd) => cmd.run(),
            Commands::Config(cmd) => cmd.run(),
            Commands::List(cmd) => cmd.run(),
            Commands::Completion(cmd) => cmd.run(),
        }
    }
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct ListCommand {}

impl ListCommand {
    fn run(self) -> Result<(), AppError> {
        let current_dir = std::env::current_dir()?;
        let workspaces = Workspace::list_from_dir(&current_dir)?;
        for ws in workspaces {
            println!("{}", ws.name());
        }
        Ok(())
    }
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct CompletionCommand {
    /// Shell to generate completions for
    shell: ShellChoice,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum ShellChoice {
    /// Bourne Again SHell (bash)
    Bash,
    /// Elvish shell
    Elvish,
    /// Friendly Interactive SHell (fish)
    Fish,
    /// PowerShell
    Powershell,
    /// Z SHell (zsh)
    Zsh,
}

impl CompletionCommand {
    fn run(self) -> Result<(), AppError> {
        use clap_complete::env::{Bash, Elvish, EnvCompleter, Fish, Powershell, Zsh};
        let mut stdout = std::io::stdout();
        match self.shell {
            ShellChoice::Bash => {
                Bash.write_registration("COMPLETE", "aiw", "aiw", "aiw", &mut stdout)?
            }
            ShellChoice::Elvish => {
                Elvish.write_registration("COMPLETE", "aiw", "aiw", "aiw", &mut stdout)?
            }
            ShellChoice::Fish => {
                Fish.write_registration("COMPLETE", "aiw", "aiw", "aiw", &mut stdout)?
            }
            ShellChoice::Powershell => {
                Powershell.write_registration("COMPLETE", "aiw", "aiw", "aiw", &mut stdout)?
            }
            ShellChoice::Zsh => {
                Zsh.write_registration("COMPLETE", "aiw", "aiw", "aiw", &mut stdout)?
            }
        }
        Ok(())
    }
}

fn complete_workspaces(current: &std::ffi::OsStr) -> Vec<CompletionCandidate> {
    let current_str = current.to_str().unwrap_or("");
    let Ok(current_dir) = std::env::current_dir() else {
        return Vec::new();
    };
    let Ok(workspaces) = Workspace::list_from_dir(&current_dir) else {
        return Vec::new();
    };
    workspaces
        .into_iter()
        .filter(|ws| ws.name().starts_with(current_str))
        .map(|ws| CompletionCandidate::new(ws.name()))
        .collect()
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct ForgetCommand {
    /// Workspace name under .workspaces/<workspace-name>
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(complete_workspaces))]
    workspace_name: String,
}

impl ForgetCommand {
    fn run(self) -> Result<(), AppError> {
        let current_dir = std::env::current_dir()?;
        let workspace = Workspace::from_dir(&current_dir, &self.workspace_name)?;
        workspace.forget()?;
        Ok(())
    }
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct AgyCommand {
    /// Workspace name under .workspaces/<workspace-name>
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(complete_workspaces))]
    workspace_name: String,

    /// Print generated command without executing
    #[arg(long)]
    dry_run: bool,

    /// Extra arguments forwarded directly to agy
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    extra_args: Vec<String>,
}

#[derive(Command, Debug, Clone, PartialEq, Eq)]
#[command(program = "agy")]
struct AgyPayloadCommand {
    #[arg(long)]
    dangerously_skip_permissions: bool,

    #[arg(trailing_var_arg = true)]
    extra_args: Vec<String>,
}

impl AgyCommand {
    fn build_payload_command(self, fence: bool, yolo: bool) -> Vec<String> {
        let has_explicit_mode = self
            .extra_args
            .iter()
            .any(|a| a == "--mode" || a.starts_with("--mode="));
        let has_explicit_skip_permissions = self
            .extra_args
            .iter()
            .any(|a| a == "--dangerously-skip-permissions");

        // `agy --mode auto` requires nesting agy's own OS terminal sandbox, which cannot
        // initialize inside Fence (Landlock read-only `/proc` and seccomp blocking `mount`
        // on Linux; non-nestable Seatbelt on macOS). Default fenced `agy` launches to
        // `--dangerously-skip-permissions` unless the caller overrides with `--mode`.
        let dangerously_skip_permissions =
            fence && !has_explicit_skip_permissions && (yolo || !has_explicit_mode);

        AgyPayloadCommand {
            dangerously_skip_permissions,
            extra_args: self.extra_args,
        }
        .to_argv()
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect()
    }

    fn run(self, fence: bool, yolo: bool) -> Result<(), AppError> {
        let dry_run = self.dry_run;
        let workspace_name = self.workspace_name.clone();
        let payload = self.build_payload_command(fence, yolo);
        launch_agent(&workspace_name, dry_run, "agy", &payload, fence)
    }
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct ClaudeCommand {
    /// Workspace name under .workspaces/<workspace-name>
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(complete_workspaces))]
    workspace_name: String,

    /// Print generated command without executing
    #[arg(long)]
    dry_run: bool,

    /// Extra arguments forwarded directly to claude
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    extra_args: Vec<String>,
}

#[derive(Command, Debug, Clone, PartialEq, Eq)]
#[command(program = "claude")]
struct ClaudePayloadCommand {
    #[arg(long)]
    permission_mode: Option<String>,

    #[arg(long)]
    dangerously_skip_permissions: bool,

    #[arg(trailing_var_arg = true)]
    extra_args: Vec<String>,
}

impl ClaudeCommand {
    fn build_payload_command(self, fence: bool, yolo: bool) -> Vec<String> {
        let has_explicit_permission_mode = self
            .extra_args
            .iter()
            .any(|a| a == "--permission-mode" || a.starts_with("--permission-mode="));
        let has_explicit_skip_permissions = self
            .extra_args
            .iter()
            .any(|a| a == "--dangerously-skip-permissions");

        let dangerously_skip_permissions = fence && yolo && !has_explicit_skip_permissions;
        let permission_mode =
            (fence && !yolo && !has_explicit_permission_mode && !has_explicit_skip_permissions)
                .then(|| "auto".to_string());

        ClaudePayloadCommand {
            permission_mode,
            dangerously_skip_permissions,
            extra_args: self.extra_args,
        }
        .to_argv()
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect()
    }

    fn run(self, fence: bool, yolo: bool) -> Result<(), AppError> {
        let dry_run = self.dry_run;
        let workspace_name = self.workspace_name.clone();
        let payload = self.build_payload_command(fence, yolo);
        launch_agent(&workspace_name, dry_run, "claude", &payload, fence)
    }
}

fn launch_agent(
    workspace_name: &str,
    dry_run: bool,
    agent_name: &str,
    payload: &[String],
    fence: bool,
) -> Result<(), AppError> {
    let current_dir = std::env::current_dir()?;
    let workspace = Workspace::from_dir(&current_dir, workspace_name)?;
    let repo_root = workspace.repo_root();

    let direnv = Direnv::new(repo_root);
    let is_new_workspace = workspace.ensure()?;

    direnv
        .ensure_workspace_allowed(workspace.path(), is_new_workspace)
        .map_err(AppError::DirenvBlocked)?;

    let builder = SandboxBuilder::for_workspace(&workspace, payload)
        .with_direnv(direnv.is_allowed())
        .with_fence(fence);
    if fence && !builder.has_settings() {
        drop(ConfigInitializer::ensure_user_config());
    }

    if dry_run {
        println!("{builder}");
        Ok(())
    } else if let Some(hc) = Hc::from_env() {
        let cmd = format!("{builder}");
        hc.run_with_in_place(
            workspace_name,
            &cmd,
            agent_name,
            Some(workspace.path()),
            || Ok(builder.run()?),
        )
    } else if let Some(herdr) = Herdr::from_env() {
        let cmd = format!("{builder}");
        herdr.run_with_in_place(
            workspace_name,
            &cmd,
            agent_name,
            Some(workspace.path()),
            || Ok(builder.run()?),
        )
    } else {
        builder.run()?;
        Ok(())
    }
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct ConfigCommand {
    #[command(subcommand)]
    command: ConfigSubcommands,
}

impl ConfigCommand {
    fn run(self) -> Result<(), AppError> {
        match self.command {
            ConfigSubcommands::Init(args) => args.run(),
        }
    }
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum ConfigSubcommands {
    /// Initialize fence.jsonc configuration files
    Init(ConfigInitArgs),
}

#[derive(clap::Args, Debug, PartialEq, Eq)]
struct ConfigInitArgs {
    /// Target configuration to initialize: project (default) or user
    #[command(subcommand)]
    target: Option<ConfigInitSubcommand>,

    /// Overwrite existing configuration files
    #[arg(long, short, global = true)]
    force: bool,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
enum ConfigInitSubcommand {
    /// Initialize project configuration (fence.jsonc) [default]
    Project(ConfigInitProjectSubcommand),
    /// Initialize user configuration (~/.config/aiw/fence.jsonc)
    User(ConfigInitUserSubcommand),
}

#[derive(clap::Args, Debug, Clone, PartialEq, Eq)]
struct ConfigInitProjectSubcommand {
    /// Overwrite existing configuration files
    #[arg(long, short)]
    force: bool,
}

fn warn_already_exists(kind: &str, path: &Path) {
    eprintln!(
        "Warning: {kind} configuration already exists: {}. No files written. Use --force to overwrite existing configurations.",
        path.display()
    );
}

impl ConfigInitProjectSubcommand {
    fn run(self, global_force: bool) -> Result<(), AppError> {
        let force = self.force || global_force;
        let current_dir = std::env::current_dir()?;
        let project_dir = Vcs::from_path(&current_dir)
            .map(|v| v.repo_root().to_path_buf())
            .unwrap_or(current_dir);

        match ConfigInitializer::init_project_config(&project_dir, force) {
            Ok(_) => Ok(()),
            Err(ConfigInitError::AlreadyExists(path)) => {
                warn_already_exists("Project", &path);
                Ok(())
            }
            Err(err) => Err(err.into()),
        }
    }
}

#[derive(clap::Args, Debug, Clone, PartialEq, Eq)]
struct ConfigInitUserSubcommand {
    /// Overwrite existing configuration files
    #[arg(long, short)]
    force: bool,
}

impl ConfigInitUserSubcommand {
    fn run(self, global_force: bool) -> Result<(), AppError> {
        let force = self.force || global_force;
        match ConfigInitializer::init_user_config(force) {
            Ok(_) => Ok(()),
            Err(ConfigInitError::AlreadyExists(path)) => {
                warn_already_exists("User", &path);
                Ok(())
            }
            Err(err) => Err(err.into()),
        }
    }
}

impl ConfigInitArgs {
    fn run(self) -> Result<(), AppError> {
        let force = self.force;
        match self.target {
            Some(ConfigInitSubcommand::User(cmd)) => cmd.run(force),
            Some(ConfigInitSubcommand::Project(cmd)) => cmd.run(force),
            None => ConfigInitProjectSubcommand { force }.run(force),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Workspace(#[from] WorkspaceError),
    #[error("{0}")]
    Sandbox(#[from] SandboxError),
    #[error("{0}")]
    Hc(#[from] HcError),
    #[error("{0}")]
    Herdr(#[from] HerdrError),
    #[error("{0}")]
    Config(#[from] ConfigInitError),
    #[error(
        "Workspace direnv configuration in '{}' is blocked. Review it and run `direnv allow '{}'` before launching.",
        .0.display(),
        .0.display()
    )]
    DirenvBlocked(PathBuf),
    #[error(
        "`--yolo` requires Fence sandbox containment (`--fence=true`). Keep `--fence=true` or explicitly forward `-- --dangerously-skip-permissions`."
    )]
    YoloRequiresFence,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;
    use googletest::prelude::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[googletest::test]
    fn parse_agy_subcommand_minimal_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "agy", "my-workspace"])?;
        expect_that!(cli.fence, is_true());
        expect_that!(cli.yolo, is_false());
        if let Commands::Agy(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("my-workspace"));
            expect_that!(cmd.dry_run, is_false());
            expect_that!(&cmd.extra_args, is_empty());
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_global_yolo_flag_in_all_positions_succeeds() -> TestResult {
        for argv in [
            vec!["aiw", "--yolo", "agy", "my-workspace"],
            vec!["aiw", "agy", "--yolo", "my-workspace"],
            vec!["aiw", "agy", "my-workspace", "--yolo"],
        ] {
            let cli = Cli::try_parse_from(argv)?;
            expect_that!(cli.fence, is_true());
            expect_that!(cli.yolo, is_true());
            if let Commands::Agy(cmd) = cli.command {
                expect_that!(&cmd.workspace_name, eq("my-workspace"));
                expect_that!(&cmd.extra_args, is_empty());
            } else {
                expect_that!(false, is_true());
            }
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_yolo_after_double_dash_forwards_to_extra_args() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "agy", "my-workspace", "--", "--yolo"])?;
        expect_that!(cli.fence, is_true());
        expect_that!(cli.yolo, is_false());
        if let Commands::Agy(cmd) = cli.command {
            expect_that!(&cmd.extra_args, elements_are![eq("--yolo")]);
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn execute_with_yolo_and_fence_false_returns_yolo_requires_fence_error() -> TestResult {
        for argv in [
            vec!["aiw", "--fence", "false", "--yolo", "agy", "my-workspace"],
            vec!["aiw", "agy", "my-workspace", "--fence=false", "--yolo"],
        ] {
            let cli = Cli::try_parse_from(argv)?;
            expect_that!(
                cli.execute(),
                err(matches_pattern!(AppError::YoloRequiresFence))
            );
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_global_fence_flag_in_all_positions_succeeds() -> TestResult {
        for (argv, expected_fence) in [
            (
                vec!["aiw", "--fence", "false", "agy", "my-workspace"],
                false,
            ),
            (vec!["aiw", "--fence=false", "agy", "my-workspace"], false),
            (
                vec!["aiw", "agy", "--fence", "false", "my-workspace"],
                false,
            ),
            (vec!["aiw", "agy", "--fence=false", "my-workspace"], false),
            (
                vec!["aiw", "agy", "my-workspace", "--fence", "false"],
                false,
            ),
            (vec!["aiw", "agy", "my-workspace", "--fence=false"], false),
            (vec!["aiw", "--fence", "true", "agy", "my-workspace"], true),
            (vec!["aiw", "agy", "my-workspace", "--fence=true"], true),
        ] {
            let cli = Cli::try_parse_from(argv)?;
            expect_that!(cli.fence, eq(expected_fence));
            if let Commands::Agy(cmd) = cli.command {
                expect_that!(&cmd.workspace_name, eq("my-workspace"));
                expect_that!(&cmd.extra_args, is_empty());
            } else {
                expect_that!(false, is_true());
            }
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_fence_after_double_dash_forwards_to_extra_args() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "agy", "my-workspace", "--", "--fence", "false"])?;
        expect_that!(cli.fence, is_true());
        if let Commands::Agy(cmd) = cli.command {
            expect_that!(&cmd.extra_args, elements_are![eq("--fence"), eq("false")]);
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn build_payload_command_uses_permissive_flag_by_default_and_respects_overrides() {
        let default_fenced = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "gemini-2.5".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &default_fenced,
            elements_are![
                eq("agy"),
                eq("--dangerously-skip-permissions"),
                eq("--model"),
                eq("gemini-2.5")
            ]
        );

        let explicit_mode_separate = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--mode".to_string(), "plan".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_mode_separate,
            elements_are![eq("agy"), eq("--mode"), eq("plan")]
        );

        let explicit_mode_equals = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--mode=accept-edits".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_mode_equals,
            elements_are![eq("agy"), eq("--mode=accept-edits")]
        );

        let explicit_skip_permissions = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_skip_permissions,
            elements_are![eq("agy"), eq("--dangerously-skip-permissions")]
        );
    }

    #[googletest::test]
    fn build_payload_command_handles_yolo_and_fenceless_modes_correctly() {
        let fenced_yolo = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "gemini-2.5".to_string()],
        }
        .build_payload_command(true, true);
        expect_that!(
            &fenced_yolo,
            elements_are![
                eq("agy"),
                eq("--dangerously-skip-permissions"),
                eq("--model"),
                eq("gemini-2.5")
            ]
        );

        let fenced_yolo_with_explicit_mode = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--mode".to_string(), "plan".to_string()],
        }
        .build_payload_command(true, true);
        expect_that!(
            &fenced_yolo_with_explicit_mode,
            elements_are![
                eq("agy"),
                eq("--dangerously-skip-permissions"),
                eq("--mode"),
                eq("plan")
            ]
        );

        let fenced_yolo_dedup = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(true, true);
        expect_that!(
            &fenced_yolo_dedup,
            elements_are![eq("agy"), eq("--dangerously-skip-permissions")]
        );

        let fenceless = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "gemini-2.5".to_string()],
        }
        .build_payload_command(false, false);
        expect_that!(
            &fenceless,
            elements_are![eq("agy"), eq("--model"), eq("gemini-2.5")]
        );

        let fenceless_explicit_skip = AgyCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(false, false);
        expect_that!(
            &fenceless_explicit_skip,
            elements_are![eq("agy"), eq("--dangerously-skip-permissions")]
        );
    }

    #[googletest::test]
    fn parse_agy_subcommand_with_dry_run_flag_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "agy", "my-workspace", "--dry-run"])?;
        if let Commands::Agy(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("my-workspace"));
            expect_that!(cmd.dry_run, is_true());
            expect_that!(&cmd.extra_args, is_empty());
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_agy_subcommand_with_dry_run_and_extra_args_succeeds() -> TestResult {
        let cli = Cli::try_parse_from([
            "aiw",
            "agy",
            "feature-1",
            "--dry-run",
            "--",
            "--model",
            "gemini-2.5",
        ])?;
        if let Commands::Agy(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("feature-1"));
            expect_that!(cmd.dry_run, is_true());
            expect_that!(
                &cmd.extra_args,
                elements_are![eq("--model"), eq("gemini-2.5")]
            );
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_missing_subcommand_fails_with_missing_subcommand_kind() {
        let res = Cli::try_parse_from(["aiw"]);
        expect_that!(
            res,
            err(predicate(|err: &clap::Error| {
                err.kind() == clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            }))
        );
    }

    #[googletest::test]
    fn parse_missing_workspace_name_fails_with_missing_required_argument_kind() {
        let res = Cli::try_parse_from(["aiw", "agy"]);
        expect_that!(
            res,
            err(predicate(|err: &clap::Error| {
                err.kind() == clap::error::ErrorKind::MissingRequiredArgument
            }))
        );
    }

    #[googletest::test]
    fn parse_forget_subcommand_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "forget", "old-ws"])?;
        if let Commands::Forget(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("old-ws"));
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_forget_missing_workspace_name_fails() {
        let res = Cli::try_parse_from(["aiw", "forget"]);
        expect_that!(
            res,
            err(predicate(|err: &clap::Error| {
                err.kind() == clap::error::ErrorKind::MissingRequiredArgument
            }))
        );
    }

    #[googletest::test]
    fn parse_config_init_default_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "config", "init"])?;
        if let Commands::Config(cmd) = cli.command {
            let ConfigSubcommands::Init(args) = cmd.command;
            expect_that!(args.force, is_false());
            expect_that!(args.target, none());
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_config_init_user_subcommand_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "config", "init", "user"])?;
        if let Commands::Config(cmd) = cli.command {
            let ConfigSubcommands::Init(args) = cmd.command;
            expect_that!(args.force, is_false());
            expect_that!(
                args.target,
                some(eq(&ConfigInitSubcommand::User(ConfigInitUserSubcommand {
                    force: false
                })))
            );
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_config_init_project_with_force_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "config", "init", "--force", "project"])?;
        if let Commands::Config(cmd) = cli.command {
            let ConfigSubcommands::Init(args) = cmd.command;
            expect_that!(args.force, is_true());
            expect_that!(
                args.target,
                some(eq(&ConfigInitSubcommand::Project(
                    ConfigInitProjectSubcommand { force: true }
                )))
            );
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_config_init_project_subcommand_with_own_force_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "config", "init", "project", "-f"])?;
        if let Commands::Config(cmd) = cli.command {
            let ConfigSubcommands::Init(args) = cmd.command;
            expect_that!(
                args.target,
                some(eq(&ConfigInitSubcommand::Project(
                    ConfigInitProjectSubcommand { force: true }
                )))
            );
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_list_subcommand_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "list"])?;
        expect_that!(&cli.command, eq(&Commands::List(ListCommand {})));
        Ok(())
    }

    #[googletest::test]
    fn parse_list_subcommand_alias_ls_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "ls"])?;
        expect_that!(&cli.command, eq(&Commands::List(ListCommand {})));
        Ok(())
    }

    #[googletest::test]
    fn parse_completion_subcommand_succeeds_for_all_shells() -> TestResult {
        let shells = [
            ("bash", ShellChoice::Bash),
            ("elvish", ShellChoice::Elvish),
            ("fish", ShellChoice::Fish),
            ("powershell", ShellChoice::Powershell),
            ("zsh", ShellChoice::Zsh),
        ];
        for (name, expected) in shells {
            let cli = Cli::try_parse_from(["aiw", "completion", name])?;
            expect_that!(
                &cli.command,
                eq(&Commands::Completion(CompletionCommand { shell: expected }))
            );
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_completion_without_shell_fails() {
        let cli = Cli::try_parse_from(["aiw", "completion"]);
        expect_that!(cli, err(anything()));
    }

    #[googletest::test]
    fn parse_completion_invalid_shell_fails() {
        let cli = Cli::try_parse_from(["aiw", "completion", "invalid_shell"]);
        expect_that!(cli, err(anything()));
    }

    #[googletest::test]
    fn parse_claude_subcommand_minimal_succeeds() -> TestResult {
        let cli = Cli::try_parse_from(["aiw", "claude", "my-workspace"])?;
        expect_that!(cli.fence, is_true());
        expect_that!(cli.yolo, is_false());
        if let Commands::Claude(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("my-workspace"));
            expect_that!(cmd.dry_run, is_false());
            expect_that!(&cmd.extra_args, is_empty());
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_claude_subcommand_with_dry_run_and_extra_args_succeeds() -> TestResult {
        let cli = Cli::try_parse_from([
            "aiw",
            "claude",
            "feature-claude",
            "--dry-run",
            "--",
            "--model",
            "sonnet",
        ])?;
        if let Commands::Claude(cmd) = cli.command {
            expect_that!(&cmd.workspace_name, eq("feature-claude"));
            expect_that!(cmd.dry_run, is_true());
            expect_that!(&cmd.extra_args, elements_are![eq("--model"), eq("sonnet")]);
        } else {
            expect_that!(false, is_true());
        }
        Ok(())
    }

    #[googletest::test]
    fn parse_claude_with_global_flags_and_double_dash_succeeds() -> TestResult {
        for argv in [
            vec!["aiw", "--yolo", "claude", "my-workspace"],
            vec!["aiw", "claude", "--yolo", "my-workspace"],
            vec!["aiw", "claude", "my-workspace", "--yolo"],
        ] {
            let cli = Cli::try_parse_from(argv)?;
            expect_that!(cli.fence, is_true());
            expect_that!(cli.yolo, is_true());
            if let Commands::Claude(cmd) = cli.command {
                expect_that!(&cmd.workspace_name, eq("my-workspace"));
                expect_that!(&cmd.extra_args, is_empty());
            } else {
                expect_that!(false, is_true());
            }
        }

        let forwarded = Cli::try_parse_from([
            "aiw",
            "claude",
            "my-workspace",
            "--",
            "--yolo",
            "--fence",
            "false",
        ])?;
        expect_that!(forwarded.fence, is_true());
        expect_that!(forwarded.yolo, is_false());
        if let Commands::Claude(cmd) = forwarded.command {
            expect_that!(
                &cmd.extra_args,
                elements_are![eq("--yolo"), eq("--fence"), eq("false")]
            );
        } else {
            expect_that!(false, is_true());
        }

        let invalid = Cli::try_parse_from(["aiw", "--fence=false", "--yolo", "claude", "ws"])?;
        expect_that!(
            invalid.execute(),
            err(matches_pattern!(AppError::YoloRequiresFence))
        );
        Ok(())
    }

    #[googletest::test]
    fn parse_claude_missing_workspace_name_fails() {
        let res = Cli::try_parse_from(["aiw", "claude"]);
        expect_that!(
            res,
            err(predicate(|err: &clap::Error| {
                err.kind() == clap::error::ErrorKind::MissingRequiredArgument
            }))
        );
    }

    #[googletest::test]
    fn build_claude_payload_command_uses_auto_permission_mode_by_default_and_respects_overrides() {
        let default_fenced = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "sonnet".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &default_fenced,
            elements_are![
                eq("claude"),
                eq("--permission-mode"),
                eq("auto"),
                eq("--model"),
                eq("sonnet")
            ]
        );

        let explicit_mode_separate = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--permission-mode".to_string(), "plan".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_mode_separate,
            elements_are![eq("claude"), eq("--permission-mode"), eq("plan")]
        );

        let explicit_mode_equals = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--permission-mode=acceptEdits".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_mode_equals,
            elements_are![eq("claude"), eq("--permission-mode=acceptEdits")]
        );

        let explicit_skip_permissions = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(true, false);
        expect_that!(
            &explicit_skip_permissions,
            elements_are![eq("claude"), eq("--dangerously-skip-permissions")]
        );
    }

    #[googletest::test]
    fn build_claude_payload_command_enables_permissive_flag_only_with_yolo_and_fence() {
        let fenced_yolo = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "opus".to_string()],
        }
        .build_payload_command(true, true);
        expect_that!(
            &fenced_yolo,
            elements_are![
                eq("claude"),
                eq("--dangerously-skip-permissions"),
                eq("--model"),
                eq("opus")
            ]
        );

        let fenced_yolo_dedup = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(true, true);
        expect_that!(
            &fenced_yolo_dedup,
            elements_are![eq("claude"), eq("--dangerously-skip-permissions")]
        );

        let fenceless = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--model".to_string(), "sonnet".to_string()],
        }
        .build_payload_command(false, false);
        expect_that!(
            &fenceless,
            elements_are![eq("claude"), eq("--model"), eq("sonnet")]
        );

        let fenceless_explicit_skip = ClaudeCommand {
            workspace_name: "ws".to_string(),
            dry_run: false,
            extra_args: vec!["--dangerously-skip-permissions".to_string()],
        }
        .build_payload_command(false, false);
        expect_that!(
            &fenceless_explicit_skip,
            elements_are![eq("claude"), eq("--dangerously-skip-permissions")]
        );
    }
}
