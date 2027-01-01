# AI Workspace (`aiw`)

> **An easy-to-use, opinionated tool for creating sandboxed AI workspaces.**

[![CI](https://github.com/drmartinwimmer/aiw/actions/workflows/ci.yml/badge.svg)](https://github.com/drmartinwimmer/aiw/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/ai-workspace.svg)](https://crates.io/crates/ai-workspace)
[![Docs.rs](https://docs.rs/ai-workspace/badge.svg)](https://docs.rs/ai-workspace)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)

**AI Workspace** (`aiw`) streamlines running autonomous AI coding agents (such as Google Antigravity / `agy` and Claude Code / `claude`) in dedicated, secure, and isolated development environments. It pairs the isolated workflow of [Jujutsu (`jj`)](https://github.com/martinvonz/jj) workspaces and [Git](https://git-scm.com/) worktrees with OS-level containment powered by [Fence](https://github.com/fencesandbox/fence), automatic [direnv](https://direnv.net/) environment propagation, and seamless `herdr-core` (`hc`) and [Herdr](https://github.com/herdr/herdr) multiplexer integration.

---

> [!IMPORTANT]
> **Disclaimer**: This is a personal project and does not represent the author's current or past employer.

---

## Why AI Workspace?

Running autonomous coding agents directly inside your primary working copy carries risks:

- Agents can accidentally modify uncommitted files or unrelated project modules.
- Overly broad filesystem and network access can lead to unintended changes or data leakage.
- Prompting for every single tool invocation hampers agent autonomy and workflow speed.

`aiw` provides an **opinionated, zero-friction workflow**:

1. **Isolated Workspaces (Jujutsu & Git)**: Automatically provisions lightweight working copies under `.workspaces/<workspace-name>` using `jj workspace add` (for Jujutsu repositories) or `git worktree add` (for Git repositories), keeping your primary working tree pristine.
2. **Fence Sandbox Containment**: Executes the agent inside a sandbox powered by [Fence](https://github.com/fencesandbox/fence)—a lightweight, container-free sandbox tool that enforces network filtering and filesystem boundaries (backed by Bubblewrap and Landlock on Linux, and Seatbelt on macOS).
3. **Safe Agent Autonomy**: Launches `agy` with `--dangerously-skip-permissions` (backed by Fence's OS-level containment, since `agy --mode auto` cannot nest its own OS sandbox inside Fence) and `claude` with `--permission-mode auto` (with an explicit `--yolo` flag available when `--dangerously-skip-permissions` is needed).
4. **Automated `direnv` Support**: Automatically discovers and authorizes `.envrc` in newly spawned workspaces if the root repository has direnv active and allowed, prepending `direnv exec .` inside the sandbox.
5. **Native `herdr-core` (`hc`) & `herdr` Integration**: If you run inside a `herdr-core` (`hc`) or [Herdr](https://github.com/herdr/herdr) terminal multiplexer session, `aiw` automatically creates or attaches to workspace terminals/tabs and records workspace and agent metadata.

---

## Prerequisites

- **[Fence](https://github.com/fencesandbox/fence)**: Lightweight command sandbox providing network filtering and filesystem isolation (supports Linux and macOS)
- **[Jujutsu (`jj`)](https://github.com/martinvonz/jj)** or **[Git](https://git-scm.com/)**: Version control system for workspace management (`aiw` automatically detects whether your project uses Jujutsu or Git)
- **AI Agent CLI**: `agy` (Antigravity CLI) and/or `claude` (Claude Code CLI)
- _(Optional)_ **[direnv](https://direnv.net/)**: Directory-based environment variable management
- _(Optional)_ **`herdr-core` (`hc`)** or **[Herdr](https://github.com/herdr/herdr)**: Terminal multiplexer with agent status and label support

---

## Installation

### From crates.io

```bash
cargo install ai-workspace
aiw config init user
```

### From Source (Cargo)

Ensure you have Rust and Cargo installed (edition 2024 supported):

```bash
git clone https://github.com/drmartinwimmer/aiw.git
cd aiw
cargo install --path .
aiw config init user
```

### With Nix / Flakes

If using [Nix](https://nixos.org/):

```bash
# Enter development shell with all dependencies
nix develop

# Build the package
nix build

# Run directly
nix run github:drmartinwimmer/aiw -- agy my-workspace --dry-run
```

---

## Usage

### 1. Launch an AI Workspace

To create (or resume) an isolated workspace and launch an agent (`agy` or `claude`) inside a sandbox:

```bash
aiw agy <workspace-name>
aiw claude <workspace-name>
```

For example:

```bash
aiw agy feature-login
aiw claude feature-login
```

This command:

- Checks for an existing workspace named `feature-login` or provisions `.workspaces/feature-login` using `jj workspace add` (in Jujutsu repositories) or `git worktree add` (in Git repositories).
- Authorizes and activates `direnv` if active in the repository root.
- Wraps the agent inside `fence` using trusted settings from the repository root or user/system configuration (never from inside the agent-writable workspace directory), scrubbing host multiplexer environment variables before spawn.
- Automatically handles terminal/tab creation, attachment, and agent metadata if running inside `herdr-core` (`hc`) or Herdr.

### 2. Dry Run Mode

To inspect the generated `fence` command without actually executing it, use `--dry-run`:

```bash
aiw agy feature-login --dry-run
aiw claude feature-login --dry-run
```

Output example:

```text
fence --settings /path/to/repo/fence.jsonc -- direnv exec . agy --dangerously-skip-permissions
fence --settings /path/to/repo/fence.jsonc -- direnv exec . claude --permission-mode auto
```

### 3. Forward Arguments to the Agent

Pass additional flags to the underlying agent CLI after `--`:

```bash
aiw agy feature-login -- --model gemini-2.5-pro --verbose
aiw claude feature-login -- --model sonnet --verbose
```

If you pass an explicit mode flag (`--mode` for `agy`, `--permission-mode` for `claude`) or `--dangerously-skip-permissions` after `--`, `aiw` preserves your explicit flag and does not inject its default autonomy flag.

### 4. Opt Into Yolo Mode (`--yolo`)

For `claude`, permissive ("yolo") mode (`--dangerously-skip-permissions`) requires explicit opt-in via `--yolo` (defaulting to `--permission-mode auto`). For `agy`, fenced launches already default to `--dangerously-skip-permissions` because `agy --mode auto` requires nesting `agy`'s own OS terminal sandbox inside Fence; passing `--yolo` with `agy` also forces `--dangerously-skip-permissions` alongside an explicit `--mode`:

```bash
aiw --yolo claude feature-login
aiw --yolo agy feature-login -- --mode plan
# Or after the subcommand:
aiw claude feature-login --yolo
aiw agy feature-login --yolo -- --mode plan
```

`--yolo` requires Fence sandbox containment (`--fence=true`); combining `--yolo` with `--fence=false` fails with an error.

### 5. Run Without Fence (`--fence false`)

For workflows requiring host privileges or resources that are too dangerous to expose broadly in `fence.jsonc` (such as container daemons, host sockets, or privileged system operations), pass `--fence false` (or `--fence=false`):

```bash
aiw --fence false agy feature-infra
aiw --fence false claude feature-infra
# Or after the subcommand:
aiw agy feature-infra --fence=false
aiw claude feature-infra --fence=false
```

When `--fence false` is set, `aiw` still provisions the isolated VCS workspace, activates `direnv`, and integrates with `hc` / `herdr`, but executes the agent directly without `fence` and omits both `--permission-mode auto` and `--dangerously-skip-permissions` so the agent uses its own host-level permission behavior.

### 6. Forget / Clean Up a Workspace

When work in a workspace is completed and merged, forget and delete it:

```bash
aiw forget <workspace-name>
```

This cleans up the workspace registration (`jj workspace forget` for Jujutsu or `git worktree remove` for Git) and removes `.workspaces/<workspace-name>` from disk.

### 7. List Available Workspaces

To list all currently provisioned workspaces in the repository:

```bash
aiw list
```

This displays all active workspaces located under `.workspaces/` (one per line). You can also use the shorthand alias:

```bash
aiw ls
```

### 8. Initialize Configuration

To initialize starter configuration files:

```bash
# Initialize project fence.jsonc in current repo root (default)
aiw config init
# Or explicitly:
aiw config init project

# Initialize user-level template in ~/.config/aiw/fence.jsonc
aiw config init user
```

This command:

- `aiw config init` (or `aiw config init project`): Creates `fence.jsonc` in the current project root, extending your user `~/.config/aiw/fence.jsonc`.
- `aiw config init user`: Creates `~/.config/aiw/fence.jsonc` with the recommended base template.

Pass `--force` (or `-f`) to overwrite existing files.

### 9. Shell Completion

`aiw` supports shell completion with dynamic workspace name resolution for `aiw forget`, `aiw agy`, and `aiw claude`, as well as full completion for subcommands and flags.

Generate and source completion scripts for your shell:

```bash
# Bash
source <(aiw completion bash)
# Or permanently:
aiw completion bash > ~/.local/share/bash-completion/completions/aiw

# Zsh
source <(aiw completion zsh)
# Or permanently:
aiw completion zsh > ~/.zfunc/_aiw

# Fish
aiw completion fish > ~/.config/fish/completions/aiw.fish
```

When installed via Nix, shell completions are automatically packaged in `$out/share/bash-completion/completions/aiw`, `$out/share/zsh/site-functions/_aiw`, and `$out/share/fish/vendor_completions.d/aiw.fish`.

---

## Configuration

`aiw` uses a clean, two-layer configuration model powered by [Fence](https://github.com/fencesandbox/fence):

### 1. Global AI Workspace Template (`fence.jsonc`)

The base template defines a standalone, default-deny-read Fence policy tailored for `aiw` workspaces. It resides in your user configuration directory at `~/.config/aiw/fence.jsonc` (or system/package share at `<data_dir>/aiw/fence.jsonc`):

```bash
aiw config init user
```

_(When installing via Nix/Home Manager, it is installed in `$out/share/aiw/fence.jsonc` and discovered via `$XDG_DATA_DIRS`. When installing via `cargo install`, `aiw agy` and `aiw claude` automatically bootstrap `~/.config/aiw/fence.jsonc` on first run if no project or system config exists, or you can initialize it explicitly with `aiw config init user`.)_

- **Zero-Config Workspaces**: When no `fence.jsonc` or `fence.json` exists in the repository root, `aiw` discovers `~/.config/aiw/fence.jsonc` (or `$XDG_DATA_DIRS/aiw/fence.jsonc`), initializing the hardened user template automatically if needed so `fence` never launches without `aiw`'s policy.
- **Default-Deny Host Reads & Writes**: Sets `"defaultDenyRead": true` without inheriting broad `allowWrite` globs (`~/.config/**`, `~/.local/share/**`) from Fence's general-purpose `code` template. Only explicit toolchain, Nix, VCS, `direnv`, `gh`, `~/.gemini`, and `~/.claude` / `~/.claude.json` / `~/.local/share/claude` paths are mounted into the sandbox, while SSH private keys, cloud credentials, and package publish tokens remain blocked.
- **Persistence & Escape Prevention**: Sets `"allowGitConfig": false`, write-protects `.git/hooks`, `.git/config`, `.git/info`, `.jj/repo/config.toml`, `.jj/repo/store/git/{hooks,config,info}`, `.envrc`, and `fence.jsonc` at both the workspace and repository root, mounts `~/.config/direnv`, `~/.local/share/direnv`, `~/.config/git`, `~/.config/jj`, and `~/.config/gh` read-only, and blocks multiplexer escape binaries (`hc`, `herdr`, `tmux`, `zellij`).
- **GitHub CLI (`gh`) & Package Registry Access**: Restricts outbound network access (`allowLocalOutbound: false`) to Google Antigravity/Gemini endpoints, Anthropic/Claude Code endpoints (`api.anthropic.com`, `claude.ai`, `platform.claude.com`, etc.), GitHub (`github.com`, `api.github.com`, `*.actions.githubusercontent.com`, raw/object/release hosts), and standard package registries (`crates.io`, `npmjs`, `pypi`, `golang`), enabling `git`/`jj` pushes, PR creation, and CI log debugging via `gh` while denying destructive repository/secret admin subcommands.
- **Jujutsu, Git & `direnv` Support**: Grants write access to `.jj/**` and `.git/**` (excluding hooks, config, and info metadata), points `$TMPDIR` to a temporary directory outside the working tree (preventing Fence runtime files like `fence-seccomp/*.bpf` from being snapshotted by `jj`/`git`) alongside a private `tmpfs` `/tmp`, and preserves Antigravity state in `~/.gemini/**`, Claude Code state in `~/.claude/**` and `~/.claude*`, and keyring credentials in `~/.local/share/keyrings/**`.

### 2. Project-Specific Overrides (`fence.jsonc`)

If a repository requires project-specific settings (such as exposing an SDK or custom read/write directory), place `fence.jsonc` at your repository root:

```jsonc
{
  "$schema": "https://raw.githubusercontent.com/fencesandbox/fence/main/docs/schema/fence.schema.json",
  "extends": "~/.config/aiw/fence.jsonc",
  "filesystem": {
    "allowRead": ["/nix"],
  },
}
```

---

## Multiplexer Integration (`herdr-core` & `Herdr`)

`aiw` features built-in support for both `herdr-core` (`hc`) and [Herdr](https://github.com/herdr/herdr):

### `herdr-core` (`hc`) & Herdr Desktop Spaces

When running inside a `herdr-core` terminal (`HC_TERMINAL_ID` is set), including remote SSH servers connected to Herdr Desktop via `hc machine add`:

- **Herdr Space Tab Creation**: When executed inside a Herdr space (`herdr.space`), `aiw` spawns an independent auto-removing `hc` terminal (`hc run --bg --no-parent --rm --keep`) named after the workspace, labels it (`source=aiw`, `agent=<agent>`, `workspace=<name>`), and atomically adds a named `<workspace>` tab to the server's `"herdr-app"` layout document via `hc connect`—with no `herdr-app` binary required on the server. When the agent exits, the terminal and tab close automatically.
- **Headless Terminal Attachment**: In plain headless `hc` sessions outside a Herdr space, `aiw` attaches directly to the workspace terminal (`hc attach`). Detaching (`Ctrl+\`) leaves the sandboxed agent running in the background.
- **Live Terminal Reuse**: If a live terminal for the workspace already exists, `aiw` ensures its tab is present in the Herdr space (or reattaches to it in headless `hc`) instead of spawning a duplicate.
- **In-Place Execution**: If already inside the workspace's terminal or a Herdr tab named after the workspace, `aiw` labels the terminal with agent metadata (`hc label`) and runs the sandbox directly in place.

### `Herdr`

When running inside a [Herdr](https://github.com/herdr/herdr) pane (`HERDR_ENV=1`):

- **Automatic Tab Creation**: When executed outside the workspace tab, `aiw` opens a new tab labeled after the workspace and launches the sandbox inside it.
- **Agent Lifecycle Reporting**: Reports `working` state directly to Herdr via `herdr pane report-agent`.
- **In-Place Execution**: If already inside a tab named after the workspace, `aiw` executes directly in place without creating duplicate tabs.

---

## Contributing

Contributions, bug reports, and suggestions are welcome! Please feel free to open an issue or submit a pull request.

---

## License

This project is licensed under the [MIT License](LICENSE).

---

> [!NOTE]
> **Disclaimer**: This is a personal project and does not represent the author's current or past employer.
