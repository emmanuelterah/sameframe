# ADR 0005: Bisect by pipeline stage, then by tile, then by pixel

**Status:** accepted, 9 December 2026

## Context

Image-comparison tools such as `idiff`, pixelmatch and FLIP-based testers
can tell you that two images differ, and by how much. None of them can tell
you where in the rendering pipeline the difference was born.

## Decision

Renderers already expose an order of cause and effect through their render
passes: what the camera sees first, then direct light, then indirect light,
then the assembled film, then denoising. A `Pipeline` records that order as
a directed graph of stages. The bisector finds the first stage that differs
while everything before it agrees, and marks its differing passes as the
**root** of the divergence. Differing passes in later stages are treated as
**fallout**. Within the root passes it then narrows the search to tiles,
using the stored tile fingerprints alone, and finally to pixels, with ULP
statistics.

Across many runs, renders that came out identical are grouped, and each
setting is tested to see whether it explains the grouping. A split that the
repeat number alone explains proves that the renderer varies from run to
run; a split explained by the thread count points to accumulation whose
result depends on order.

## Consequences

The method needs nothing from a renderer beyond its render passes, so it
works on renderers we cannot modify. The same approach will extend to
renderers that can save intermediate buffers after each kernel launch, which
the bisector's second version plans to use.

Its resolution is limited to what a renderer exposes as passes. We therefore
say a difference is localised "to a pass", never "to a line of code".

The Cycles thread-count study (`docs/report/cycles-threads/`) found a limit
of the root-and-fallout model as well. In Cycles some later passes also
diverge on their own, not only because an earlier one did. The model holds
exactly for renderers whose passes are computed from one another, and only
approximately for Cycles.
