# 0006: Declarative External Tool Boundaries and Minimal Public API

- **Status**: Accepted

## Context

`aiw` orchestrates six external CLI tools (`jj`, `git`, `fence`, `direnv`, `hc`, `herdr`) and ships both a binary (`aiw`) and a Rust library crate (`ai-workspace`). Over time, ad-hoc `std::process::Command` construction scattered across modules tends to introduce subtle bugs (missing `--no-pager`, inconsistent `PATH` resolution, shell-quoting errors, and untestable command formatting). Similarly, exposing internal helpers as `pub` expands the SemVer surface area unnecessarily.

Additionally, `aiw` is built and tested both in standard CI environments (where Bubblewrap/Fence user namespaces work) and inside Nix's hermetic build sandbox (`nix flake check` / `nix build`), where nested user-namespace sandboxing is disallowed by the kernel/sandbox.

## Decision

1. **Centralize all external tool invocations in `src/tools/` using `clapback`**:
   - Every external CLI (`jj`, `git`, `fence`, `direnv`, `hc`, `herdr`) is modeled declaratively via `clapback::Command` / `Subcommand` structs.
   - Guarantees consistent `--no-pager` flags (for `jj` and `git`), uniform user `PATH` resolution (`ensure_user_path`), composable command wrapping (`FenceCommand<DirenvExecCommand<PayloadCommand>>`), and safe human-readable `Display` rendering for `--dry-run` and multiplexer commands.
   - Enforced continuously via `purist` AST lints so direct `std::process::Command` calls do not creep back into business logic.
2. **Keep the public Rust library API intentionally minimal and drift-checked**:
   - Export only the core entrypoints (`Cli`, `Workspace`, `Direnv`, `SandboxBuilder`, `ConfigInitializer`, and their typed error enums); keep VCS backends, tool adapters, and multiplexer clients `pub(crate)`.
   - Track both the Rust library surface and the CLI flag/subcommand surface in `API.md`, enforced in CI via `api-manifest check`.
3. **Enforce zero-panic, fail-loud Rust hygiene**:
   - Configure workspace Clippy lints against panics (`unwrap_used`, `indexing_slicing`, `panic`), silent error drops (`unused_result_ok`, `map_err_ignore`), and undocumented suppressions (`allow_attributes_without_reason`), paired with `purist` checks in CI.
4. **Gate nested-sandbox integration tests behind a default Cargo feature (`fence-sandbox-tests`)**:
   - `cargo test` runs all tests including live Fence sandbox integration tests by default.
   - Nix `checkPhase` builds with `checkNoDefaultFeatures = true`, keeping all unit tests and non-nested integration tests (VCS, CLI, `direnv`, mock `hc`/`herdr`) active inside Nix's build sandbox while skipping only tests that require nested user namespaces.

## Consequences

- **High reliability and readability**: External tool contracts are self-documenting, type-checked, and easy to unit-test without spawning real processes.
- **Controlled SemVer evolution**: Internal refactoring of VCS, `hc`, `herdr`, or tool adapters cannot accidentally break downstream Rust library consumers, and intentional API/CLI changes are clearly surfaced in `API.md` diffs.
- **Reliable Nix packaging**: `nix flake check` and `nix build` execute meaningful tests without disabling `doCheck` altogether.
- **Small dependency footprint**: Relies on `clapback` as a focused command-building abstraction rather than pulling in heavy runtime or VCS library bindings.
