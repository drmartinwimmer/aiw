# 0005: Terminal Multiplexer Integration via `herdr-core` and `Herdr`

- **Status**: Accepted

## Context

Users frequently manage multiple parallel AI workspaces inside terminal multiplexers — specifically `herdr-core` (`hc`) (both headless and backing Herdr Desktop spaces, including remote SSH machines connected via `hc machine add`) and legacy `herdr`.

Launching an agent from a repository tab should ideally open or focus a dedicated, labeled workspace tab/terminal rather than hijacking the caller's shell, while launching from inside a tab already dedicated to that workspace should run directly in place. Several edge cases arise in practice:

- Remote SSH hosts running `hc` do not have the `herdr-app` desktop binary installed, yet still synchronize UI layout through `hc`'s `"herdr-app"` shared document.
- Multiple repositories on the same machine may use identical workspace names (e.g., `main-fix`, `spec`), risking accidental reuse or name collisions.
- In Herdr Desktop, a tab closes immediately when its process transitions to `finished`, which hides stderr when a launch command fails (e.g., `fence` error, missing binary, or `direnv` issue).

## Decision

1. **Detect multiplexers in strict precedence order**:
   - Prefer `herdr-core` (`HC_TERMINAL_ID` non-empty), then legacy `herdr` (`HERDR_ENV=1`), and fall back to synchronous direct execution when neither is active.
2. **Support in-place execution, live terminal reuse, and new terminal creation**:
   - If the caller terminal/tab already belongs to the target workspace (matching label, normalized/repo-qualified terminal name, or Herdr tab name **and** compatible working directory), update agent metadata (`source=aiw`, `agent=agy`, `workspace=<name>`) and execute directly in place without shell round-tripping.
   - If another live terminal for the same workspace and repository already exists, ensure it is placed in the current Herdr space (or `hc attach` in headless mode) rather than spawning a duplicate.
   - Otherwise, spawn a new independent `hc` terminal (`--bg --no-parent`) with agent/workspace labels.
3. **Synchronize Herdr Desktop tabs via `hc connect` JSON-RPC (`"herdr-app"` document)**:
   - Read and update the `"herdr-app"` document directly via `doc.get` / `doc.set` with compare-and-swap version retries, requiring no `herdr-app` binary on remote servers.
   - Preserve unknown Herdr Desktop fields, styling metadata, and non-terminal mod panes losslessly across round-trips (`#[serde(flatten)]`).
   - Fall back to `herdr.space` / `herdr.tab` labels when the space does not yet exist in `"herdr-app"`.
4. **Scope terminal matching and naming by repository path**:
   - Require working-directory compatibility before treating a terminal as matching a workspace, preventing cross-repo collisions.
   - Normalize workspace names into valid `hc` identifiers (avoiding terminal-ID shapes like `t7`), falling back to `<repo>-<workspace>` when the unqualified name is held by a live terminal in another repository.
5. **Preserve failed Herdr Desktop tab launches for inspection**:
   - Wrap commands launched in Herdr Desktop space tabs so a non-zero exit prints the exit status and `exec`s an interactive shell, while a clean `0` exit closes the tab normally.
   - Create Herdr Desktop space terminals with `--keep` (and without `--rm`) so diagnostics remain inspectable even if the fallback shell fails.

## Consequences

- **Works locally and over SSH**: Remote `hc` sessions seamlessly create named tabs in Herdr Desktop without server-side GUI dependencies.
- **Multi-repo safety**: Identical workspace names across different repositories stay isolated.
- **Debuggable failures**: Launch failures in Herdr Desktop tabs leave an open terminal showing the error instead of silently vanishing.
- **Protocol coupling**: `aiw` maintains a typed schema for the `"herdr-app"` layout document and `hc`/`herdr` CLI contracts, mitigated by lossless field preservation and mock-based unit/integration tests.
