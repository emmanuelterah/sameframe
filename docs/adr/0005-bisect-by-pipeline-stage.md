# ADR 0005 — Bisect by pipeline stage, then tile, then pixel

**Status:** accepted · 2026-12-09

## Context
"The final hash differs" is the state of the art for image-comparison tools
(idiff, pixelmatch, FLIP-based testers). They don't say *where in the
pipeline* the difference was born.

## Decision
Renderers expose a natural causal order through their AOVs (geometry/primary
→ direct → indirect → film → denoise). A `Pipeline` encodes that order as a
DAG of stages. The bisector marks the first differing stage whose ancestors
all agree as a **root**; differing stages downstream are **fallout**. Within
roots it narrows to tiles (digests only) and pixels (ULP stats).

Across many runs, equivalence classes are tested against each variation axis;
a split that `repeat` alone explains proves run-to-run nondeterminism, a split
explained by `threads` points at order-dependent accumulation.

## Consequences
+ Works on unmodified renderers (AOVs only).
+ The same algorithm applies to kernel-level dumps in phase 4.
− Resolution is limited to what the renderer exposes as passes; documented as
  "localised to a pass", never "to a line of code".
