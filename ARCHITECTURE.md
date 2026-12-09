# Architecture

> If you want to change **X**, open **folder Y**. This file is the map.

## Layering

Dependencies only point **downwards**. A crate never imports a crate on its
own level or above. CI enforces this implicitly (Cargo rejects cycles), and
reviewers enforce the *direction*.

```
                    ┌──────────────────────── apps ─────────────────────────┐
                    │  sameframe-cli  (bin: sameframe)        xtask (repo)  │
                    └───────────────────────────────────────────────────────┘
                                   │                    │
        ┌──────────────── product ─┴────────────────────┴───────────────────┐
        │  sameframe-audit   →  sameframe-bisect  →  sameframe-report       │
        │  (render-audit)       (bisect-render)       (tables, mosaics)     │
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── renderers (the "proof") ──────────────────────────┐
        │  sameframe-tracer-cpu          sameframe-tracer-gpu (WGSL + oracles)
        │  sameframe-bvh                 sameframe-scene                     │
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── foundations (no rendering knowledge) ─────────────┐
        │  sameframe-image   sameframe-hash   sameframe-numeric   sameframe-rng
        └───────────────────────────────────────────────────────────────────┘
                                   │
        ┌──────────────── domain vocabulary ────────────────────────────────┐
        │  sameframe-core  (PassName, Pipeline, Variation, RunManifest, Digest)
        └───────────────────────────────────────────────────────────────────┘
```

Key decoupling: **the product layer does not depend on our renderer.** The
audit and bisector work on any renderer that can write AOVs; our tracer is
just one driver (`driver/native.rs`) next to Blender (`driver/blender.rs`).

## Code map — "where do I change…?"

| I want to change… | Go to |
|---|---|
| how a run directory is laid out on disk | `crates/sameframe-audit/src/store.rs` |
| the audit plan TOML schema | `crates/sameframe-audit/src/plan.rs` |
| support for a new renderer (Arnold, RenderMan, Mitsuba, Filament…) | add `crates/sameframe-audit/src/driver/<renderer>.rs` + one arm in `plan::DriverConfig` |
| how Cycles pass names map to canonical names | `crates/sameframe-audit/src/driver/blender.rs::canonical_pass` |
| what Blender settings are forced for an audit | `scripts/blender/sameframe_setup.py` |
| the stage order the bisector walks | `crates/sameframe-core/src/pipeline.rs` |
| the run manifest schema | `crates/sameframe-core/src/manifest.rs` (bump `SCHEMA_VERSION`) |
| what "same value" means (NaN, ±0, tolerance) | `crates/sameframe-hash/src/policy.rs` |
| per-tile localisation | `crates/sameframe-hash/src/tiles.rs`, `crates/sameframe-bisect/src/tiles.rs` |
| stage/pass root-cause logic | `crates/sameframe-bisect/src/stage.rs` |
| ULP statistics / histogram buckets | `crates/sameframe-bisect/src/pixels.rs`, `crates/sameframe-numeric/src/ulp.rs` |
| equivalence classes & "which axis explains the split" | `crates/sameframe-bisect/src/matrix.rs` |
| Markdown report format | `crates/sameframe-report/src/markdown.rs` |
| the diff mosaic image | `crates/sameframe-report/src/mosaic.rs` |
| EXR / PFM / raw reading & writing | `crates/sameframe-image/src/io/` |
| deterministic summation strategies | `crates/sameframe-numeric/src/accumulate/`, `reduce.rs` |
| random-number generation | `crates/sameframe-rng/src/lib.rs` **and** `crates/sameframe-tracer-gpu/shaders/rng.wgsl` (keep in sync) |
| BVH construction / traversal | `crates/sameframe-bvh/src/build.rs`, `traverse.rs` |
| the path-tracing integrator | `crates/sameframe-tracer-cpu/src/integrator.rs` |
| reproducible vs fast film accumulation | `crates/sameframe-tracer-cpu/src/film.rs` |
| tiling / threading of the CPU tracer | `crates/sameframe-tracer-cpu/src/render.rs` |
| GPU kernels | `crates/sameframe-tracer-gpu/shaders/*.wgsl` + their oracles in `src/reference.rs` |
| a CLI flag or subcommand | `crates/sameframe-cli/src/cli.rs` + `src/commands/<name>.rs` |
| CI / cross-OS determinism gate | `.github/workflows/ci.yml`, `xtask/src/main.rs` |
| experiment definitions | `experiments/*.toml` |
| scene sources and hashes | `scenes/catalog.toml` |

## Conventions

- **One concern per crate, one sub-concern per module.** Every `lib.rs` opens
  with a table of its modules and what each owns.
- **Libraries return typed errors** (`thiserror`), **binaries use `anyhow`.**
- **No `unsafe`** (`#![forbid(unsafe_code)]` via workspace lints).
- **Bit-affecting constants are constants**, not runtime options
  (`FRAC_BITS`, `reduce::BLOCK`, `reference::WORKGROUP`, the PCG constants).
  Changing one changes every golden digest and needs an ADR.
- **No transcendental math on reproducible paths** (`sin`, `cos`, `tan`,
  `pow`, `exp`): they are platform-libm dependent. See
  [`docs/determinism-contract.md`](docs/determinism-contract.md).
- **No `target-cpu=native`** (`.cargo/config.toml`): it changes codegen per machine.
- **Iteration order is always defined**: `BTreeMap`, ordered `collect`, sorted
  directory listings. `HashMap` iteration never reaches output.

## Invariants (each one has a test)

| Invariant | Test |
|---|---|
| Reproducible-mode AOVs are identical for 1..N threads | `crates/sameframe-tracer-cpu/tests/determinism.rs` |
| BVH layout identical for any thread count | `sameframe-bvh` `structure_identical_across_thread_counts` |
| Fixed-point and long accumulators are permutation-invariant | property tests in `sameframe-numeric` |
| Fixed-tree reduction identical for any rayon pool size | `sameframe-numeric::reduce` |
| PCG hash pinned to known answers | `sameframe-rng::known_answer` |
| Split 32-bit atomic model equals `i64` sum in any order | `sameframe-tracer-gpu::reference` |
| Reference digests agree across Linux/Windows/macOS | CI job `compare` |
