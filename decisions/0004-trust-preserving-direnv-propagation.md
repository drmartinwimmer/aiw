# 0004: Trust-Preserving `direnv` Propagation

- **Status**: Accepted

## Context

Many repositories (especially Nix flake projects) rely on `direnv` (`.envrc` / `.env`) to provide compilers, linters, and toolchains. Because `aiw` launches agents in newly created `.workspaces/<name>` directories, `direnv` treats each workspace's `.envrc` as a new path that has not yet been authorized, causing `direnv exec .` to fail unless authorized.

At the same time, blindly running `direnv allow` on every workspace launch would create a serious security hole: a modified `.envrc` inside an existing workspace (for example, checked out from an untrusted branch or modified outside the sandbox) would be silently trusted and executed.

Additionally, `direnv`'s `status` command output format changed across versions (plain text in `direnv < 2.37.1` vs. `--json` in `direnv >= 2.37.1`, with `allowed` encoded as either integer `0`/`1` or boolean `true`/`false`).

## Decision

1. **Use the repository root as the trust anchor**:
   - Inspect `direnv status` at `<repo_root>` once before launching.
   - Only enable `direnv exec .` inside the sandbox if `direnv` is active and already allowed at the repository root.
2. **Apply fail-closed workspace authorization**:
   - **Newly created workspace**: When the repository root is allowed and the new workspace contains `.envrc` or `.env`, run `direnv allow` on the workspace so the user does not need a manual step.
   - **Pre-existing workspace**: Check whether the workspace is already allowed. If blocked, auto-authorize it **only** if its `.envrc` and `.env` files are byte-identical to those at the allowed repository root (covering cases such as a re-allowed root or refreshed direnv state).
   - **Diverged or unexpected rc files**: If an existing workspace's `.envrc` or `.env` differs from the repository root (including an extra `.env` file not present at the root), **do not** run `direnv allow`; abort the launch with `AppError::DirenvBlocked` instructing the user to review and manually run `direnv allow`.
3. **Run `direnv exec .` inside the sandbox with read-only direnv state**:
   - Execute `direnv exec . <payload>` inside `fence` rather than exporting host environment variables directly, so workspace-specific paths resolve cleanly inside the sandbox.
   - Mount `~/.config/direnv` and `~/.local/share/direnv` read-only in the default Fence policy so `direnv` can verify allowlists inside the sandbox without allowing the agent to authorize new `.envrc` files.
4. **Support both JSON and legacy text `direnv status` formats**:
   - Attempt `direnv status --json` first and fall back to parsing plain-text `Found RC allowed` output, avoiding confusion with `Loaded RC allowed`.

## Consequences

- **Zero-friction Nix/devShell onboarding**: New workspaces in `direnv`-enabled repositories immediately inherit the project's toolchain.
- **No silent trust escalation**: Untrusted or diverged `.envrc`/`.env` changes in existing workspaces are blocked until explicitly reviewed by the user.
- **Broad `direnv` compatibility**: Works reliably across older and newer `direnv` releases without requiring a minimum version.
- **Extra check on launch**: Adds lightweight `direnv status` probes during launch when `.envrc`/`.env` is present.
