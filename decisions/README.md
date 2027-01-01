# Design Decisions

This directory records major architectural, security, and product design decisions for `aiw` (`ai-workspace`). Each record captures the context, decision, rationale, and consequences so future changes stay aligned with [SPEC.md](../SPEC.md).

## Index

| ID                                                              | Title                                                         | Status             |
| --------------------------------------------------------------- | ------------------------------------------------------------- | ------------------ |
| [0001](0001-fence-sandbox-and-standalone-policy.md)             | Fence Sandbox and Standalone Default-Deny Policy              | Accepted           |
| [0002](0002-vcs-workspace-isolation-and-detection.md)           | VCS Workspace Isolation and Auto-Detection                    | Accepted           |
| [0003](0003-coupled-fence-and-permissive-agent-mode.md)         | Coupling Permissive Agent Mode to Sandbox Enforcement         | Superseded by 0007 |
| [0004](0004-trust-preserving-direnv-propagation.md)             | Trust-Preserving `direnv` Propagation                         | Accepted           |
| [0005](0005-multiplexer-integration-and-hc-layout-sync.md)      | Terminal Multiplexer Integration via `herdr-core` and `Herdr` | Accepted           |
| [0006](0006-external-tool-invocation-and-minimal-public-api.md) | Declarative External Tool Boundaries and Minimal Public API   | Accepted           |
| [0007](0007-auto-mode-default-and-opt-in-yolo.md)               | Auto Mode as Default and Opt-In Yolo Mode                     | Amended by 0008    |
| [0008](0008-agy-fenced-permissive-default.md)                   | Fenced Permissive Default for `agy`                           | Accepted           |
