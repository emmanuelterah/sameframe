# Roadmap

Each phase has an **exit criterion** that is a file in this repo, not a feeling.

| Phase | Brief § | Scope | Exit criterion | Status |
|---|---|---|---|---|
| 0 | — | Workspace, CI, determinism contract, reference tracer, audit/bisect skeleton | `cargo test` green on 3 OSes; `000-native-control` report shows the expected split | **done** |
| 1 | 3.1 | Cycles audit, one machine, one scene, thread counts | `runs/001-…/report.md` published; **decision gate** | next |
| 1b | 3.1 | Extend to devices, seeds, machines, Blender versions | `002-…` reports + cross-machine bisects | |
| 2 | 3.2 | Harden CPU tracer: glossy/transmission, textures, OBJ/glTF import, Sobol sampler | Sponza renders; L4 across CI OSes | |
| 3 | 3.3 | `wgpu` backend behind `gpu` feature, `src/device/`; GPU parity vs oracles; reproducible vs fast GPU film | 2 vendors × 2 drivers digest matrix; measured cost | |
| 4 | 3.4 | Bisector v2: kernel-level bisection for instrumented renderers (dump intermediate buffers per kernel launch); `--first-sample` search over sample count | bisect points at a kernel in our GPU tracer for an injected fault | |
| 5 | 3.5 | Report: divergence rates, cost of determinism, source attribution; every table tied to scene SHA + commit + command | `docs/report/` + talk/poster submission | |

## Phase-1 checklist (the two-week experiment)

- [ ] Install Blender 4.x LTS; note exact version string.
- [ ] Download `classroom` (see `scenes/README.md`); fill `sha256` in `scenes/catalog.toml`.
- [ ] `sameframe audit experiments/001-cycles-threads.toml --dry-run` — read every command.
- [ ] Run for real. Commit `runs/001-…/report.md` (not the pixels).
- [ ] For any split: `sameframe bisect <A> <B> --pixels --mosaic-pass beauty`.
- [ ] Decide: proceed / publish null result.

## Ideas parked for later

- Perceptual severity alongside bit-equality (NVIDIA FLIP has a Rust binding, `nv-flip`).
- A `render-audit` GitHub Action for engine/renderer CI.
- USD/Hydra driver so any Hydra delegate can be audited.
- Denoiser-in-scope study: OIDN CPU vs GPU, with and without deterministic flags.
