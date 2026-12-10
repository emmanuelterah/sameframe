# Roadmap

The work is divided into milestones, each of which ends with something
concrete in this repository: a passing test, a published report, a measured
number. A milestone is finished when that thing exists, not when it feels
finished. The "Brief" column points to the section of the project brief each
milestone answers.

| Milestone | Brief | What it covers | Finished when | Status |
|---|---|---|---|---|
| **Foundations** | — | the workspace, CI, the determinism contract, the reference tracer, and working audit and bisect commands | `cargo test` passes on Linux, Windows and macOS, and the control experiment (`000-native-control`) shows the expected split | done |
| **Cycles thread-count study** | §3.1 | one machine, one scene, Cycles on the CPU at several thread counts; the decision whether to continue | a published report, and a decision | done: [report](report/cycles-threads/README.md); the decision was to continue |
| **Broader Cycles audit** | §3.1 | more devices, seeds, machines and Blender versions | reports from `002-…` and comparisons across machines | next |
| **A sturdier CPU tracer** | §3.2 | glossy and transmissive materials, textures, OBJ and glTF import, a Sobol sampler | Sponza renders, and agrees bit for bit across the CI operating systems (level L4) | done |
| **GPU backend** | §3.3 | a `wgpu` backend behind a `gpu` feature in `src/device/`; GPU results checked against the CPU models; reproducible and fast GPU films | fingerprints compared across two vendors and two drivers each, with the cost measured | |
| **Bisector, second version** | §3.4 | finding the divergent kernel in renderers we can instrument, by saving intermediate buffers after each kernel launch; searching over the sample count for the first sample that differs | `bisect` names the right kernel in our GPU tracer for a deliberately injected fault | |
| **The report** | §3.5 | divergence rates, the cost of determinism and the sources of divergence, with every table tied to a scene checksum, a commit and a command | a report in `docs/report/`, and a talk or poster submission | |

## What the Cycles thread-count study did

The study set out to answer one question before any further building:
does a widely used renderer actually fail to repeat itself? It did. These
were its steps.

- [x] Install Blender and record its exact version (5.3.1, build `6dba84d904e6`).
- [x] Download the `classroom` scene and record its SHA-256 in `scenes/catalog.toml`.
- [x] Preview the experiment with `--dry-run` and read every command.
- [x] Run it, and keep the report (in `docs/report/cycles-threads/`, since `runs/` is not committed).
- [x] Bisect the renders that differ.
- [x] Decide: continue.

Two follow-ups found the cause. Normal-map tangents play no part (the
classroom has none), and with every mesh shaded flat the multithreaded
renders become bit-identical to the single-threaded ones, at 1 and at 64
samples. In this scene, Cycles' multithreaded computation of smooth vertex
normals is the whole cause.

## Ideas for later

- Report how visible a difference is, not only whether the bits match.
  NVIDIA's FLIP metric would suit, and it has a Rust binding, `nv-flip`.
- A GitHub Action that runs `sameframe audit` in a renderer's or engine's
  own CI.
- A USD/Hydra driver, so that any Hydra render delegate can be audited.
- A study of denoisers: OIDN on CPU and GPU, with and without its
  deterministic settings.
