use clapback::{Command, CommandError};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Command, Debug)]
#[command(ensure_user_path)]
pub(crate) struct HcCli {
    #[command(program)]
    pub(crate) binary: PathBuf,

    #[command(subcommand)]
    pub(crate) subcommand: HcSubcommand,
}

#[derive(clapback::Subcommand, Debug)]
pub(crate) enum HcSubcommand {
    #[command(name = "get", arg = "--json")]
    Get {
        terminal: String,
    },

    #[command(name = "ls", arg = "--json")]
    Ls {
        #[arg(long)]
        label: Vec<String>,
    },

    #[command(name = "label", arg = "--json")]
    Label {
        terminal: String,
        labels: Vec<String>,
    },

    #[command(name = "keep", arg = "--json")]
    Keep {
        terminal: String,
    },

    #[command(name = "run", args = ["--json", "--bg", "--no-parent"])]
    Run {
        #[arg(long)]
        rm: bool,

        #[arg(long)]
        keep: bool,

        #[arg(long)]
        name: Option<String>,

        #[arg(long)]
        cwd: Option<PathBuf>,

        #[arg(long)]
        label: Vec<String>,

        command: String,
    },

    Attach {
        terminal: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum HcError {
    #[error("herdr-core (hc) binary not found: {0}")]
    BinaryNotFound(String),
    #[error("hc command '{command}' failed (exit code {code:?}): {stderr}")]
    CommandFailed {
        command: String,
        code: Option<i32>,
        stderr: String,
    },
    #[error("Failed to parse hc JSON output: {0}")]
    Json(#[from] serde_json::Error),
    #[error("hc API returned error ({kind}): {message}")]
    Api { kind: String, message: String },
    #[error("I/O error while interacting with herdr-core: {0}")]
    Io(#[from] std::io::Error),
}

impl From<CommandError> for HcError {
    fn from(err: CommandError) -> Self {
        match err {
            CommandError::ProgramNotFound(name) => Self::BinaryNotFound(name),
            CommandError::ExecutionFailed {
                program,
                status,
                stdout,
                stderr,
            } => Self::CommandFailed {
                command: program,
                code: status.code(),
                stderr: if stderr.trim().is_empty() {
                    stdout
                } else {
                    stderr
                },
            },
            CommandError::Io(io_err) if io_err.kind() == std::io::ErrorKind::NotFound => {
                Self::BinaryNotFound(io_err.to_string())
            }
            CommandError::Io(io_err) => Self::Io(io_err),
        }
    }
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct TerminalInfo {
    pub(crate) address: String,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) state: String,
    #[serde(default)]
    pub(crate) labels: HashMap<String, String>,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct HcListResponse {
    pub(crate) terminals: Vec<HcListedTerminal>,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct HcListedTerminal {
    pub(crate) address: String,
    #[serde(default)]
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) state: String,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct HcRunResponse {
    pub(crate) address: String,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct HcErrorEnvelope {
    pub(crate) error: Option<HcErrorPayload>,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct HcErrorPayload {
    #[serde(default)]
    pub(crate) kind: String,
    pub(crate) message: String,
}
