# 0008: Fenced Permissive Default for `agy`

- **Status**: Accepted (amends [0007](0007-auto-mode-default-and-opt-in-yolo.md) for `agy`)

## Context

In [0007](0007-auto-mode-default-and-opt-in-yolo.md), `aiw` changed fenced launches from `--dangerously-skip-permissions` to auto mode (`agy --mode auto` and `claude --permission-mode auto`) to preserve agent-level guardrails inside Fence.

However, `agy`'s `--mode auto` strictly requires `agy`'s own OS-level terminal sandbox (`sbox`) to initialize at startup, and automatically falls back to interactive `default` (`request-review`) mode whenever `sbox` cannot start (even if `enableTerminalSandbox` is disabled via `--settings`).

Nesting `agy`'s OS sandbox inside Fence is fundamentally incompatible with Fence's kernel isolation layers:

- **Linux**: Fence applies Landlock with `/proc` read-only (`openat("/proc/<pid>/uid_map", O_RDWR)` fails with `EACCES` during `sbox`'s user-namespace probe, and adding `/proc` to `allowWrite` causes Fence to `--bind /proc /proc` over `bwrap`'s private PID-namespace `/proc`), and Fence's hardcoded seccomp BPF filter unconditionally blocks `mount`, `umount2`, and `pivot_root` with `EPERM`, which `sbox` requires during setup.
- **macOS**: Seatbelt (`sandbox-exec`) sandboxes cannot be nested inside Fence's Seatbelt sandbox.

By contrast, Claude Code's `--permission-mode auto` does not require nesting an inner OS sandbox and continues to work cleanly inside Fence.

## Decision

1. **Default fenced `aiw agy` launches back to `--dangerously-skip-permissions`**:
   - When `--fence=true` and `--yolo` is not set, `aiw agy` injects `--dangerously-skip-permissions` unless the caller already provides `--mode` / `--mode=...` or `--dangerously-skip-permissions` in extra arguments.
   - When `--fence=true` and `--yolo` is set, `aiw agy` injects `--dangerously-skip-permissions` (deduplicated if already supplied), even alongside an explicit `--mode`.
2. **Keep `aiw claude` on `--permission-mode auto` with opt-in `--yolo`**:
   - Fenced `aiw claude` continues to default to `--permission-mode auto` unless overridden via `--permission-mode`, `--dangerously-skip-permissions`, or `--yolo`.
3. **Preserve unsandboxed safety posture**:
   - `--fence=false` continues to omit both `--permission-mode auto` and `--dangerously-skip-permissions` (for both `agy` and `claude`), and `--fence=false --yolo` remains rejected with `AppError::YoloRequiresFence`.

## Consequences

- **Restores zero-friction autonomous `agy` workflows inside Fence**: `aiw agy <workspace>` no longer silently degrades to `request-review` mode on every launch; Fence remains the single OS-level containment boundary.
- **Explicit override preserved**: Passing `-- --mode <mode>` to `aiw agy` still opts out of automatic `--dangerously-skip-permissions` injection unless `--yolo` is also set.
- **Asymmetric defaults between agents**: `aiw agy` defaults to `--dangerously-skip-permissions` inside Fence while `aiw claude` defaults to `--permission-mode auto`. If upstream `agy` later supports Auto mode without requiring a nested OS sandbox, `aiw` can revisit defaulting `agy` back to `--mode auto`.
