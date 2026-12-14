# 0001: Fence Sandbox and Standalone Default-Deny Policy

- **Status**: Accepted

## Context

`aiw` runs autonomous coding agents with broad tool execution privileges (`--dangerously-skip-permissions`) to maximize developer velocity. Without OS-level containment, a mistaken or prompt-injected agent could read host secrets (SSH keys, cloud credentials, publish tokens), mutate host configuration or VCS hooks to persist outside the session, escape via host terminal multiplexer sockets, or exfiltrate source code over the network.

Early prototypes invoked Bubblewrap directly, which coupled `aiw` to Linux-specific mount flags, lacked declarative network domain filtering, and made project-specific overrides cumbersome.

Later, extending Fence's built-in `"code"` / `"code-strict"` templates revealed a subtler problem: Fence merges `extends` additively, so inheriting from `"code"` pulled in overly broad host write globs (`~/.config/**`, `~/.local/share/**`) and permissive cloud wildcards (such as `*.amazonaws.com`).

## Decision

1. **Delegate OS-level sandboxing to [Fence](https://github.com/fencesandbox/fence)** instead of maintaining a custom Bubblewrap wrapper, gaining cross-platform containment (Bubblewrap + Landlock on Linux, Seatbelt on macOS), declarative JSONC policies, and domain-scoped outbound network filtering.
2. **Ship a standalone, default-deny-read base policy (`templates/fence.jsonc`)** rather than extending Fence's built-in templates:
   - Enables `"defaultDenyRead": true`, `"allowGitConfig": false`, and `"allowLocalOutbound": false`.
   - Explicitly allowlists only required read/write paths (current workspace, enclosing repository read-only, VCS stores, Nix/toolchains, read-only `direnv`/`gh`/`git`/`jj` config, `~/.gemini`, OS keyring, build caches) and explicitly denies sensitive credential paths.
   - Explicitly write-protects `.envrc`, `.env*`, `fence.json*`, and VCS config/hook/info surfaces at both workspace and repository-root paths so agents cannot plant hooks or rewrite sandbox policies.
   - Denies privilege-escalation commands, package publish commands, destructive GitHub admin commands, and host multiplexer CLIs (`hc`, `herdr`, `tmux`, `zellij`), while permitting normal `git`/`jj` pushes and `gh` PR/Actions workflows.
   - Restricts outbound network domains to Google Antigravity/Gemini endpoints, GitHub/Actions hosts, and standard open-source package registries.
3. **Use a two-layer trusted settings discovery order** that **never** loads settings from inside the agent-writable `.workspaces/<name>` directory:
   1. Repository root (`<repo_root>/fence.jsonc`, then `<repo_root>/fence.json`)
   2. User config (`~/.config/aiw/fence.jsonc`)
   3. System/package data dirs (`$XDG_DATA_DIRS/aiw/fence.jsonc`, `/usr/local/share/aiw/fence.jsonc`, `/usr/share/aiw/fence.jsonc`)
   - If none exist during a fenced launch, `aiw` automatically bootstraps `~/.config/aiw/fence.jsonc` from the embedded template so `fence` never launches without `aiw`'s baseline policy.
4. **Harden the launch boundary around `fence`**:
   - Scrub host terminal multiplexer environment variables (`HC_*`, `HERDR_*`, `TMUX*`, `ZELLIJ*`, `KITTY_LISTEN_ON`, `WEZTERM_UNIX_SOCKET`) before spawning `fence`.
   - Set `TMPDIR` to a dedicated temporary directory outside both the workspace and repository root so Fence runtime artifacts (e.g., `fence-seccomp/*.bpf`, sockets) are never snapshotted into VCS history.

## Consequences

- **Strong defense in depth**: Even if an agent is fully compromised, it cannot read host SSH/cloud secrets, tamper with host VCS hooks or `fence.jsonc`, escape into outer multiplexer panes, or exfiltrate data to arbitrary endpoints.
- **Zero-config default with clean project overrides**: Projects work out of the box and can add repository-specific mounts or domains via `<repo_root>/fence.jsonc` extending `~/.config/aiw/fence.jsonc`.
- **Maintenance responsibility**: Because the base policy is standalone, `aiw` owns keeping its allowed domains, toolchain mounts, and VCS protection paths up to date as `agy`, `jj`, `git`, and Fence evolve.
- **Linux/macOS dependency**: Sandboxed mode requires `fence` to be installed and available on `PATH` (and user namespaces on Linux).
