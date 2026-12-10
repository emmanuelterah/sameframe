# Contributing

Thank you for helping. This page covers the checks to run before you open a
pull request, where different kinds of change belong, and how to write
commit messages.

## Before you open a pull request

Run these four commands from the repository root. CI runs the same checks,
and a pull request is ready for review once all four pass.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --release -p xtask -- determinism
```

The last one renders the built-in scene at several thread counts and fails
if the reproducible mode gives different pixels at any of them.

## Where your change belongs

[`ARCHITECTURE.md`](ARCHITECTURE.md) has a full map of the code. The most
common changes each touch only a few places:

- **Supporting another renderer** takes one new file in
  `crates/sameframe-audit/src/driver/`, one new arm in `plan::DriverConfig`,
  and an example experiment in `experiments/`.
- **Adding a subcommand** takes one new file in
  `crates/sameframe-cli/src/commands/` and one new variant in `cli.rs`.
- **Reading or writing another file format** takes one new file in
  `crates/sameframe-image/src/io/`.

Changes that alter the reference tracer's output bits need more care. That
includes anything in the random-number generator, sampling, accumulation,
the BVH or the integrator. Explain in the pull request why the change is
needed, update the relevant decision record in `docs/adr/` or add a new one,
and expect the reference fingerprints to change.

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org/), with
the crate name, minus its `sameframe-` prefix, as the scope. For example:
`feat(audit): …`, `fix(bvh): …` or `docs: …`.
