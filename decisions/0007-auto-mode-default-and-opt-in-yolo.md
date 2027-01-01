# 0007: Auto Mode as Default and Opt-In Yolo Mode

- **Status**: Amended by [0008](0008-agy-fenced-permissive-default.md) (supersedes [0003](0003-coupled-fence-and-permissive-agent-mode.md))

## Context

In [0003](0003-coupled-fence-and-permissive-agent-mode.md), `aiw` automatically injected `--dangerously-skip-permissions` ("yolo mode") on every sandboxed (`--fence=true`) `agy` launch because interactive per-tool approval prompts severely disrupted autonomous workflows.

Since then, `agy`'s built-in `--mode auto` has become reliable enough to sustain autonomous workflows with minimal disruption while still preserving agent-level safety checks. Continuing to bypass all agent permission checks by default removes an unnecessary layer of defense in depth when Fence is active.

## Decision

1. **Default sandboxed launches to `--mode auto`**:
   - When `--fence=true` and `--yolo` is not set (default), `aiw agy` passes `--mode auto` to `agy`, unless the caller already provides `--mode` / `--mode=...` or `--dangerously-skip-permissions` in extra arguments.
2. **Deprecate yolo mode as a default and gate it behind a global `--yolo` flag**:
   - Add a global boolean `--yolo` switch (default: `false`) usable before or after the subcommand.
   - When `--fence=true` and `--yolo` is set, `aiw agy` injects `--dangerously-skip-permissions` (deduplicated if already supplied) and omits `--mode auto`.
   - Any `--yolo` token appearing after `--` is forwarded verbatim to the agent rather than parsed by `aiw`.
3. **Preserve containment coupling from 0003**:
   - `--yolo` requires `--fence=true`. Combining `--yolo` with `--fence=false` fails fast with an error (`AppError::YoloRequiresFence`) before provisioning a workspace or spawning any command.
   - Unsandboxed launches (`--fence=false` without `--yolo`) continue to omit both `--mode auto` and `--dangerously-skip-permissions`, running plain interactive `agy` unless the caller explicitly forwards flags after `--`.

## Consequences

- **Stronger defense in depth by default**: Sandboxed launches now combine OS-level Fence containment with `agy`'s `--mode auto` guardrails rather than disabling all agent-level checks automatically.
- **Smooth escape hatch**: Users who still want unrestricted tool auto-approval inside Fence can explicitly opt in with `--yolo` without runtime warning noise.
- **Consistent unsandboxed posture**: `--fence=false` keeps the interactive safety barrier intact and rejects accidental `--fence=false --yolo` combinations while still respecting explicit `-- --dangerously-skip-permissions` overrides.
- **Breaking CLI default change**: Workflows relying on `aiw agy <workspace>` automatically passing `--dangerously-skip-permissions` must now pass `--yolo`.
