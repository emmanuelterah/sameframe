# Contributing

## Before you open a PR

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask determinism
```

## Where does my change go?

See the code map in [`ARCHITECTURE.md`](ARCHITECTURE.md). Rules of thumb:

- **New renderer?** One file in `crates/sameframe-audit/src/driver/`, one enum
  arm in `plan::DriverConfig`, one example plan in `experiments/`.
- **New CLI subcommand?** One file in `crates/sameframe-cli/src/commands/`,
  one variant in `cli.rs`.
- **New file format?** One file in `crates/sameframe-image/src/io/`.
- **Anything that changes output bits** of the reference tracer (RNG,
  sampling, accumulation, BVH, integrator): explain why in the PR, update the
  relevant ADR or add a new one, and expect golden digests to change.

## Commit style

Conventional commits (`feat(audit): …`, `fix(bvh): …`, `docs: …`). Scope =
crate name without the `sameframe-` prefix.
