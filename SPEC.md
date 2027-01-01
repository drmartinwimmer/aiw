# AI Workspace (`aiw`) Specification

## 1. Purpose

**AI Workspace (`aiw`)** is an opinionated launcher for running autonomous AI coding agents (Google Antigravity / `agy` and Claude Code / `claude`) inside isolated version-control workspaces backed by OS-level sandbox containment, trust-preserving environment loading, and optional terminal multiplexer integration.

`aiw` exists to resolve the tension between **agent autonomy** and **host safety**:

- Running autonomous agents directly in a primary working tree risks clobbering uncommitted work or mutating unrelated files.
- Prompting the user for every tool invocation destroys autonomous workflow velocity.
- Granting unrestricted host filesystem and network access exposes credentials, SSH keys, and host services to prompt injection or agent mistakes.

`aiw` pairs lightweight working-copy isolation (Jujutsu workspaces or Git worktrees) with a default-deny OS sandbox ([Fence](https://github.com/fencesandbox/fence)), allowing the agent to run autonomously inside a tightly bounded environment.

---

## 2. Goals and Non-Goals

### Goals

- **Zero-friction, safe-by-default launches**: Running `aiw agy <workspace>` or `aiw claude <workspace>` should provision or resume an isolated workspace, load project tooling, apply a hardened sandbox policy, and launch the agent with a single command.
- **OS-level containment for autonomous execution**: Autonomous/permissive agent flags are backed by kernel-enforced filesystem, command, and network boundaries rather than prompt-level trust.
- **First-class Jujutsu and Git support**: Automatically detect the repository's VCS and manage isolated workspaces uniformly under a predictable directory convention.
- **Trust-preserving environment propagation**: Integrate with `direnv` so workspaces inherit project environments automatically without silently trusting modified or untrusted environment scripts.
- **Seamless multiplexer integration**: Integrate automatically with `herdr-core` (`hc`) / Herdr Desktop spaces and legacy `herdr` when present, while remaining fully functional in any plain terminal.
- **Minimal, disciplined surface area**: Keep the CLI, public Rust library API, and dependency tree small, explicit, and verified against drift.

### Non-Goals

- **Not a VCS workflow wrapper**: Committing, rebasing, merging, pushing, and branch/bookmark management remain standard `jj` or `git` operations.
- **Not a container or VM runtime**: `aiw` delegates OS-level isolation to Fence (Bubblewrap + Landlock on Linux, Seatbelt on macOS) rather than managing OCI images or virtual machines.
- **Not a multi-agent orchestrator**: `aiw` manages single workspace launches; higher-level task orchestration is out of scope.
- **Not a secrets manager**: `aiw` never creates, distributes, or publishes host credentials or registry tokens.

---

## 3. Core Concepts

### Workspaces

Every `aiw`-managed workspace corresponds to a VCS working copy located at:

```text
<repo_root>/.workspaces/<workspace-name>
```

- In Jujutsu repositories, each workspace is a `jj` workspace registered under `<workspace-name>`.
- In Git repositories, each workspace is a `git worktree` rooted at `<repo_root>/.workspaces/<workspace-name>`.

### Execution Modes

`aiw` supports three launch modes controlled by the global `--fence <bool>` flag (default: `true`) and the global `--yolo` flag (default: `false`):

1. **Sandboxed default mode (`--fence=true`, default)**: Executes the agent inside Fence using a trusted policy. For `agy`, launches with `--dangerously-skip-permissions` (since `agy --mode auto` requires nesting `agy`'s own OS terminal sandbox, which cannot initialize inside Fence) unless the caller supplies an explicit `--mode` or `--dangerously-skip-permissions` in extra arguments. For `claude`, launches with `--permission-mode auto` unless the caller supplies an explicit `--permission-mode` or `--dangerously-skip-permissions`.
2. **Sandboxed yolo mode (`--fence=true --yolo`)**: Executes the agent inside Fence and enables the agent's permissive execution mode (`--dangerously-skip-permissions`) — opting `claude` out of `--permission-mode auto`, and ensuring permissive execution for `agy` even alongside an explicit `--mode`.
3. **Unsandboxed interactive mode (`--fence=false`)**: Provisions the isolated VCS workspace and environment as usual, but executes the agent directly on the host without Fence and **without** auto-enabling `--permission-mode auto` or `--dangerously-skip-permissions`. Combining `--yolo` with `--fence=false` is rejected.

### Two-Layer Sandbox Policy

Fence policies follow a two-layer configuration model:

1. **Base policy template**: A standalone, default-deny-read `fence.jsonc` installed at user scope (`~/.config/aiw/fence.jsonc`) or system/package data scope (`$XDG_DATA_DIRS/aiw/fence.jsonc`).
2. **Optional project override**: A repository-root `fence.jsonc` (or `fence.json`) that extends the base policy to grant project-specific paths or domains.

### CLI & Library Surface

The CLI exposes workspace lifecycle and configuration commands (`agy`, `claude`, `list`/`ls`, `forget`, `config init`, `completion`) alongside a minimal Rust library crate (`ai-workspace` / `aiw`) whose public API and CLI schema are tracked in [API.md](API.md).

---

## 4. System Invariants

All changes to `aiw` must uphold the following invariants.

### 4.1 Workspace & VCS Invariants

1. **Strict workspace confinement**: Managed workspaces always live at `<repo_root>/.workspaces/<workspace-name>`. Workspace names must be non-empty single path segments — `.`, `..`, `/`, and `\` are always rejected.
2. **Canonical repository root resolution**: Invoking `aiw` from any subdirectory — including from inside an existing `.workspaces/<name>` directory — always resolves to the primary repository root rather than nesting workspaces inside workspaces.
3. **Deterministic VCS selection**:
   - When repositories are nested (e.g., a Git repo inside a Jujutsu repo or vice versa), the nearest enclosing repository wins.
   - When Jujutsu and Git are colocated at the same repository root, Jujutsu takes precedence.
4. **Idempotent provisioning and clean teardown**:
   - Provisioning an already-registered, existing workspace is a no-op that preserves its state; stale unregistered directories at the target path are cleaned up before re-creating.
   - Forgetting a workspace unregisters it from the VCS and deletes its directory on disk.
   - Listing workspaces returns only valid, existing workspaces under `.workspaces/` (excluding the primary `default` workspace / main worktree), sorted and deduplicated.

### 4.2 Security & Containment Invariants

1. **Default-deny baseline policy**: Sandboxed launches must always apply a Fence policy built on `defaultDenyRead: true` and `allowGitConfig: false`. When no project or system policy exists, `aiw` bootstraps the embedded hardened user template rather than launching Fence unconstrained.
2. **Trusted policy origin**: Fence settings are resolved exclusively from trusted locations outside the agent-writable workspace — explicit override, repository root (`fence.jsonc` / `fence.json`), user config, or system data directories — **never** from inside `.workspaces/<name>`.
3. **Containment-coupled agent autonomy**: Sandboxed launches (`--fence=true`) default to `--dangerously-skip-permissions` for `agy` (unless overridden via `--mode` without `--yolo`) and `--permission-mode auto` for `claude` (with `--yolo` switching `claude` to `--dangerously-skip-permissions`). Combining `--yolo` with `--fence=false` fails fast with an error, and disabling Fence (`--fence=false`) omits both `--permission-mode auto` and `--dangerously-skip-permissions` unless the caller explicitly forwards them after `--`.
4. **Host multiplexer and escape isolation**: Before spawning `fence`, `aiw` strips host terminal multiplexer environment variables (`HC_*`, `HERDR_*`, `TMUX*`, `ZELLIJ*`, `KITTY_LISTEN_ON`, `WEZTERM_UNIX_SOCKET`) and blocks multiplexer and privilege-escalation binaries in the default policy.
5. **Persistence and VCS tampering prevention**: The default sandbox policy write-protects `.envrc`, `.env*`, `fence.json`, `fence.jsonc`, and VCS execution/configuration surfaces (`.git/{hooks,config,config.worktree,info}`, `.jj/repo/config.toml`, `.jj/workspace-config.toml`, `.jj/repo/store/git/{hooks,config,config.worktree,info}`) at both the workspace and repository root.
6. **Clean VCS working trees**: Sandboxed runs receive a dedicated `TMPDIR` outside both the workspace and enclosing repository so Fence runtime artifacts (e.g., seccomp filters, sockets) are never captured by `jj` or `git`.

### 4.3 Environment (`direnv`) Invariants

1. **Repository-root trust anchor**: `direnv exec .` is activated for a workspace only when `direnv` is active and already allowed at the repository root.
2. **Fail-closed authorization for existing workspaces**:
   - Newly provisioned workspaces may be auto-authorized via `direnv allow` when the repository root is allowed.
   - Pre-existing workspaces whose `.envrc` or `.env` is blocked are auto-authorized **only** if their `.envrc` and `.env` files are byte-identical to those at the allowed repository root.
   - Any diverged or newly introduced unapproved `.envrc`/`.env` in an existing workspace must abort the launch with an error instructing the user to review and manually authorize it.

### 4.4 Multiplexer Integration Invariants

1. **Precedence and graceful fallback**: Multiplexer detection checks `herdr-core` (`HC_TERMINAL_ID`) first, then legacy `herdr` (`HERDR_ENV=1`), and falls back to synchronous local execution when neither is active.
2. **In-place detection**: When invoked from a terminal or tab already associated with the target workspace in the same repository, `aiw` updates agent metadata and runs directly in place without spawning duplicate tabs or terminals.
3. **Repository-scoped identity**: Live terminal reuse, in-place matching, and fallback terminal naming are scoped to the workspace's repository path so identically named workspaces in different repositories never collide or hijack each other.
4. **Lossless layout updates**: Updating Herdr Desktop's `"herdr-app"` shared layout document uses optimistic concurrency (compare-and-swap with retries) and preserves unknown fields, panes, and styling attributes untouched.
5. **Observable failures**: Spawned Herdr Desktop space tabs keep failed commands open in an interactive shell with exit-status diagnostics so stderr is never lost to automatic tab closure.

### 4.5 Quality & Compatibility Invariants

1. **Minimal, stable public API**: Public Rust crate items and CLI definitions are explicitly audited via `API.md` (`api-manifest check`).
2. **No silent failures or panics**: Production code propagates errors explicitly via typed error enums and enforces strict Clippy and Purist lints against panics, silent drops, and ad-hoc external command calls.
3. **Hermetic verification**: Non-sandbox tests must pass inside restricted build environments (such as Nix's build sandbox) without requiring nested user namespaces.

---

## 5. High-Level Architecture

`aiw` is organized into focused, single-responsibility layers:

- **CLI & Orchestration**: Parses arguments, coordinates workspace provisioning, `direnv` checks, policy bootstrapping, dry-run formatting, and dispatch to either a multiplexer or direct execution.
- **Workspace & VCS**: Abstracts workspace lifecycle (`ensure`, `exists`, `list`, `forget`) over auto-detected Jujutsu and Git backends.
- **Environment (`direnv`)**: Evaluates repository trust and enforces fail-closed authorization for workspace `.envrc`/`.env` files.
- **Configuration**: Embeds and bootstraps the hardened default `fence.jsonc` template and generates project override configs.
- **Sandbox Execution**: Resolves trusted Fence settings, composes the command pipeline (`fence` → `direnv exec .` → agent payload), isolates `TMPDIR`, and scrubs host multiplexer variables.
- **Tool Adapters & Multiplexers**: Encapsulates all external CLI invocations (`jj`, `git`, `fence`, `direnv`, `hc`, `herdr`) behind typed declarative command definitions and structured output parsers.

---

## 6. Design Decisions

Major architectural and security trade-offs are documented individually in [`decisions/`](decisions/README.md):

- [0001: Fence Sandbox and Standalone Default-Deny Policy](decisions/0001-fence-sandbox-and-standalone-policy.md)
- [0002: VCS Workspace Isolation and Auto-Detection](decisions/0002-vcs-workspace-isolation-and-detection.md)
- [0003: Coupling Permissive Agent Mode to Sandbox Enforcement](decisions/0003-coupled-fence-and-permissive-agent-mode.md) _(superseded by 0007)_
- [0004: Trust-Preserving `direnv` Propagation](decisions/0004-trust-preserving-direnv-propagation.md)
- [0005: Terminal Multiplexer Integration via `herdr-core` and `Herdr`](decisions/0005-multiplexer-integration-and-hc-layout-sync.md)
- [0006: Declarative External Tool Boundaries and Minimal Public API](decisions/0006-external-tool-invocation-and-minimal-public-api.md)
- [0007: Auto Mode as Default and Opt-In Yolo Mode](decisions/0007-auto-mode-default-and-opt-in-yolo.md) _(amended by 0008)_
- [0008: Fenced Permissive Default for `agy`](decisions/0008-agy-fenced-permissive-default.md)
