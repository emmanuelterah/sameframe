# sameframe

**Same scene, same pixels.** Prove, measure and localise why renderers fail
to reproduce the same frame twice — then show what it costs to fix.

![Control experiment: left, the render; right, pixels that changed between two identical 8-thread runs (red), concentrated on tile seams where float atomics race.](docs/img/control-mosaic.png)

| Tool | What it does |
|---|---|
| `sameframe audit` (`render-audit`) | Renders a scene under a matrix of thread counts, seeds, devices and repeats with an **unmodified** renderer (Blender/Cycles today) and hashes every AOV. |
| `sameframe bisect` (`bisect-render`) | Given two runs, reports the **first pipeline stage** that diverged, which passes are root causes vs fallout, a tile mask, ULP statistics and a diff mosaic. |
| `sameframe render` | A reference CPU path tracer with a **reproducible mode**: bit-identical output for any thread count (tested), with a cross-OS CI gate for Linux, Windows and macOS. |

## Quick start

```sh
# build & test (Rust stable ≥ 1.85)
cargo test --workspace

# 1. see the problem on the built-in scene (fast film = float atomics)
cargo run --release -p sameframe-cli -- audit experiments/000-native-control.toml
cat runs/000-native-control-fast/report.md

# 2. localise it
cargo run --release -p sameframe-cli -- bisect \
    runs/000-native-control-fast/cpu-t8-s0-r0 runs/000-native-control-fast/cpu-t8-s0-r1 \
    --pixels --mosaic-pass beauty

# 3. the decision-gate experiment on Blender/Cycles (needs Blender + scene, see scenes/README.md)
cargo run --release -p sameframe-cli -- audit experiments/001-cycles-threads.toml --dry-run
cargo run --release -p sameframe-cli -- audit experiments/001-cycles-threads.toml

# cost of determinism, and the cross-thread determinism gate
cargo xtask bench
cargo xtask determinism
```

## Repository map

```
sameframe/
├── crates/
│   ├── sameframe-core/        domain vocabulary: passes, pipelines, variations, manifests, digests
│   ├── sameframe-numeric/     fixed-point atomics, exact long accumulator, fixed-tree reductions, ULP
│   ├── sameframe-rng/         counter-based RNG (CPU twin of shaders/rng.wgsl)
│   ├── sameframe-hash/        canonical AOV digests + per-tile digests
│   ├── sameframe-image/       AOV buffers; EXR / PFM / raw / PPM I/O
│   ├── sameframe-scene/       deterministic math, triangles, camera, built-in scenes
│   ├── sameframe-bvh/         deterministic parallel binned-SAH BVH
│   ├── sameframe-tracer-cpu/  reference path tracer (reproducible vs fast film)
│   ├── sameframe-tracer-gpu/  WGSL kernels + bit-exact CPU oracles (wgpu backend: phase 3)
│   ├── sameframe-audit/       render-audit: plans, renderer drivers, run store
│   ├── sameframe-bisect/      bisect-render: stage → tile → pixel, equivalence classes
│   ├── sameframe-report/      Markdown hash matrices, diff mosaics
│   └── sameframe-cli/         the `sameframe` binary (one file per subcommand)
├── xtask/                     cargo xtask determinism | compare-digests | bench
├── experiments/               audit plans (TOML) — each one is a reproducible experiment
├── scripts/blender/           setup script run inside Blender for audits
├── scenes/                    scene catalogue (sources + sha256); downloads are git-ignored
├── docs/
│   ├── research.md            first-principles analysis, prior art, baselines, references
│   ├── determinism-contract.md  levels L1–L5 and what each component claims
│   ├── roadmap.md             phases with exit criteria
│   └── adr/                   architecture decision records
├── ARCHITECTURE.md            layering + "where do I change X?" code map
└── .github/workflows/ci.yml   fmt, clippy, tests, cross-OS determinism gate
```

Read [`ARCHITECTURE.md`](ARCHITECTURE.md) before changing code, and
[`docs/research.md`](docs/research.md) for the reasoning behind it.

## Status

Phase 0 complete: workspace, reference tracer, audit + bisect + report working
end-to-end on the built-in scene. **Next:** phase 1, the Cycles audit
(`experiments/001-cycles-threads.toml`) — the project's decision gate.

## Licence

MIT — see [`LICENSE`](LICENSE).
