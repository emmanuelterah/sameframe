# ADR 0001: A Cargo workspace of single-purpose crates

**Status:** accepted, 9 December 2026

## Context

Three kinds of people will use this repository. Some want to audit a
renderer of their own, and need only the audit and bisect tools. Some want
to study our reproducible renderer. And some maintain the project. A single
large crate would make the first group compile a path tracer they will never
use, and would leave everyone unsure where a given change belongs.

## Decision

Each concern gets its own crate in a flat `crates/` directory, named
`sameframe-<concern>` and layered as described in `ARCHITECTURE.md`.
Dependency versions are declared once, in `[workspace.dependencies]`, and
lints once, in `[workspace.lints]`. Repository automation lives in `xtask/`
and is written in Rust rather than shell, so that it behaves the same on
Windows as everywhere else.

## Consequences

A maintainer can find code by the name of what it does: `…-hash`, `…-bvh`,
`…-audit`. The audit and bisect crates can be published without the
renderer. Builds parallelise better and rebuild less after a change.

The cost is more `Cargo.toml` files, which workspace inheritance keeps
short.
