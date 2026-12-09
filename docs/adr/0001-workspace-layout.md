# ADR 0001 — Cargo workspace of single-concern crates

**Status:** accepted · 2026-12-09

## Context
The project has three audiences: people auditing *their* renderer (only need
audit/bisect), people studying our reproducible renderer, and maintainers.
A monolithic crate would force every user to compile a path tracer, and would
blur where changes belong.

## Decision
A flat `crates/` directory, one crate per concern, named `sameframe-<concern>`,
layered as in `ARCHITECTURE.md`. Shared dependency versions live in
`[workspace.dependencies]`; lints in `[workspace.lints]`. Automation lives in
`xtask/` (Rust, not shell) so it runs identically on Windows.

## Consequences
+ A maintainer finds code by concern name (`…-hash`, `…-bvh`, `…-audit`).
+ The product crates can be published without the renderer.
+ Compile parallelism and incremental builds improve.
− More `Cargo.toml` files; mitigated by workspace inheritance.
