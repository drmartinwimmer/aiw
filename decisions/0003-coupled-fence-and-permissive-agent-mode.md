# 0003: Coupling Permissive Agent Mode to Sandbox Enforcement

- **Status**: Superseded by [0007](0007-auto-mode-default-and-opt-in-yolo.md)

## Context

`aiw`'s default value proposition is autonomous agent velocity without sacrificing host safety: running `agy --dangerously-skip-permissions` is safe specifically because Fence enforces OS-level containment around the process.

However, some development workflows genuinely require host privileges or host resources — such as container daemons, host Unix sockets, or privileged system tools — that would be dangerous to punch holes for in `fence.jsonc` (because weakening `fence.jsonc` would also weaken every autonomous sandboxed session in that repository).

## Decision

1. **Introduce a global `--fence <bool>` flag (default: `true`)** that accepts both `--fence false` and `--fence=false` in any position before `--`.
2. **Tightly couple permissive mode to sandbox enforcement**:
   - When `--fence=true` (default): wrap the command in `fence` and automatically inject `--dangerously-skip-permissions` into the `agy` payload (avoiding duplicates if already supplied).
   - When `--fence=false`: retain workspace provisioning, `direnv` activation, and multiplexer integration, but execute the agent directly without `fence` and **omit** `--dangerously-skip-permissions` so the agent falls back to interactive permission prompts.
3. **Preserve explicit user override**: If a user deliberately passes `--dangerously-skip-permissions` after `--`, `aiw` forwards extra arguments unmodified and does not strip explicit user flags. Any `--fence` tokens appearing after `--` are likewise forwarded to the agent rather than parsed by `aiw`.

## Consequences

- **Keeps `fence.jsonc` strict**: Users have a clean escape hatch for host-privileged tasks without weakening the repository's shared sandbox policy.
- **Safe failure posture**: Disabling OS containment automatically restores human-in-the-loop confirmation prompts, preserving a safety barrier in both modes.
- **Consistent workflow**: Unsandboxed runs still benefit from isolated VCS workspaces, `direnv`, and `hc`/`herdr` tab management.
- **User responsibility on explicit override**: Users who explicitly combine `--fence false` with `-- --dangerously-skip-permissions` opt into unsandboxed autonomous execution intentionally.
