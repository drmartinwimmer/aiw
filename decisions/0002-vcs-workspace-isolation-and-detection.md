# 0002: VCS Workspace Isolation and Auto-Detection

- **Status**: Accepted

## Context

Running multiple autonomous agent sessions against a repository requires each session to have an isolated working copy without forcing full repository clones or disturbing uncommitted edits in the user's primary working tree. Both Jujutsu (`jj` workspaces) and Git (`git worktree`) natively support lightweight secondary working copies that share the underlying object store.

We needed a consistent directory layout, predictable VCS detection (including nested and colocated repositories), and safe workspace lifecycle semantics across both VCS backends.

## Decision

1. **Standardize workspace paths at `<repo_root>/.workspaces/<workspace-name>`**:
   - Keeps all agent working copies grouped inside the project directory without polluting sibling directories on the filesystem.
   - Establishes a fixed relative relationship (`../..`) between any workspace and its repository root, enabling the static Fence base template to grant read-only access to `../..` and controlled write access to `../../.jj/**` and `../../.git/**` without dynamic policy generation per launch.
   - Rejects invalid workspace names (empty, `.`, `..`, or containing `/` or `\`) to guarantee path confinement.
2. **Auto-detect the VCS and always resolve the primary repository root**:
   - Invoking `aiw` from a subdirectory or from inside an existing `.workspaces/<name>` resolves back to the primary repository root (Jujutsu `default` workspace root or Git's primary worktree entry), preventing nested `.workspaces/.workspaces/...` layouts.
   - For nested repositories (e.g., a Git repo inside a Jujutsu repo or vice versa), select the **nearest enclosing** repository.
   - For colocated Jujutsu + Git repositories sharing the same root, **Jujutsu takes precedence**.
3. **Anchor new Jujutsu workspaces explicitly to `@-`**:
   - `jj workspace add` is invoked with `-r @-` so new workspaces consistently branch from the parent of the default working copy across `jj` versions (avoiding `jj >= 0.48`'s default `heads(::@ & immutable())` resolving to empty `root()` in local-only repositories).
4. **Provide idempotent `ensure` and complete `forget`**:
   - `ensure` reuses an existing registered workspace; if a stale unregistered directory remains on disk, it is removed before provisioning.
   - `forget` unregisters the workspace from the VCS and deletes `.workspaces/<name>` from disk (pruning stale Git worktree metadata as needed).
   - `list` reports only valid, existing workspaces under `.workspaces/` (excluding `default` and external worktrees), sorted and deduplicated.

## Consequences

- **Uniform user experience**: Users run the same `aiw` commands regardless of whether a repository uses Jujutsu, colocated Jujutsu/Git, or plain Git.
- **Simple, static sandbox rules**: The fixed two-level depth (`.workspaces/<name>`) allows Fence policies to remain static JSONC files rather than dynamically rendered templates.
- **Repository `.gitignore` expectation**: Projects should ignore `.workspaces/` (or rely on global ignore rules) so VCS status in the primary working copy stays clean.
- **Coupling to VCS CLI tools**: Workspace operations shell out to `jj` and `git` rather than embedding `git2` or `jj-lib`, keeping the Rust binary lightweight and compatible with the user's installed VCS versions.
