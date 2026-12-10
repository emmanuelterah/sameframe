# Does Cycles render the same image twice?

*A study of thread count and run-to-run variation in Blender's Cycles renderer*

If you render the same Blender scene twice, on the same machine, with the
same settings, you would expect to get the same image back, bit for bit. For
Cycles running on the CPU with more than one thread, you don't. This study
shows where the difference begins and what causes it.

We rendered Blender's *classroom* demo scene twelve times: with 1, 2, 4 and 8
threads, three times each. Every single-threaded render was identical to the
others. The multithreaded renders were not identical to anything, including
each other: the final image came out nine different ways across the twelve
renders. The differences are tiny (about one part in a million), but they
are real, and they start at the very first place a camera ray touches the
scene. Blender's own geometry turned out to be identical at every thread
count, which places the cause inside Cycles. Follow-up experiments pinned it
down: with every mesh shaded flat, so that Cycles has no smooth vertex
normals to compute, the multithreaded renders became bit-identical to the
single-threaded ones, at one sample per pixel and at the full 64. In this
scene, the whole of the run-to-run variation comes from the multithreaded
computation of smooth vertex normals. The behaviour matches a report that is
still open on Blender's tracker ([#101726]).

For `sameframe` this settles the question the study was designed to answer.
A widely used production renderer shows a measurable, reproducible and
localisable divergence, so there is something real for the tool to find, and
the work continues.

[#101726]: https://projects.blender.org/blender/blender/issues/101726

## How the renders were made

All renders used Blender 5.3.1 (build `6dba84d904e6`), the official Windows
build, on a Windows x86-64 machine with eight hardware threads. Cycles ran on
the CPU. The scene file was Blender's `classroom.blend` demo, whose SHA-256
is recorded in `scenes/catalog.toml`.

Before each render, `scripts/blender/sameframe_setup.py` switched off
everything that could make two renders differ for reasons other than the one
we wanted to test. It fixed the random seed, turned off adaptive sampling and
the render time limit, disabled the compositor, the sequencer and the
denoiser, and set the output to 32-bit floating-point multilayer OpenEXR, so
that no difference would be rounded away. Each render traced 64 samples per
pixel at 960 × 540 pixels and saved seventeen separate render passes (depth,
normals, the diffuse and glossy lighting components, and so on) alongside
the final image.

The experiment definition is `experiments/001-cycles-threads.toml`, and the
`sameframe` code that ran it is commit `0a4dd06`.

**A correction about the seed.** Every render in this study asked for seed 0,
but none of them used it. The classroom file animates its own seed: its scene
carries an F-curve on `cycles.seed`, and when Blender evaluates frame 1 for
rendering, that curve overwrites whatever value the setup script set. All the
renders therefore used the seed the file's animation gives, which is 1. We
know this precisely: after the setup script was changed to remove such
animation, a single-threaded render at seed 1 reproduced the earlier renders'
fingerprint bit for bit. The seed was the same in every run, so none of the
study's conclusions change; only the number "0" in the commands was wrong.
The setup script now removes any animation on the settings it pins, and stops
with an error if a pinned value changes when the frame is evaluated.

## What we found

### Single-threaded renders repeat; multithreaded renders don't

The [full audit report](audit.md) compares every pass of every render and
groups renders that are bit-identical. With one thread, all three renders
fell into the same group for every pass. With two, four or eight threads,
almost every render formed a group of its own. The final image (`beauty`),
the surface normals and the glossy passes each split nine ways across the
twelve renders; the diffuse colour and direct diffuse passes split seven
ways.

Several passes never changed at all: depth, ambient occlusion, emission, the
environment, the object index and the per-pixel sample count. Those passes
tell us that the camera, the sampling and the overall shape of the scene are
the same every time; whatever varies is more subtle than that.

One render is worth mentioning. The third four-thread render matched the
single-threaded renders exactly, in every pass. It was also the slowest of
all twelve, slower than any single-threaded render, which suggests its
threads may hardly have overlapped. We did not follow this up.

### The difference starts at the first surface the camera sees

`sameframe bisect` compares two renders pass by pass, in the order a
renderer produces them, and reports the earliest stage at which they
disagree. We ran it on three pairs: one thread against eight, two
eight-thread renders against each other, and one thread against two.

| Renders compared | First stage to differ | Pixels with different normals | Largest difference |
|---|---|--:|--:|
| [1 thread and 8 threads](bisect-1-vs-8-threads.md) | `primary` | 0.59% | 1.0 × 10⁻⁶ |
| [8 threads, two runs](bisect-8-threads-repeats.md) | `primary` | 0.60% | 1.0 × 10⁻⁶ |
| [1 thread and 2 threads](bisect-1-vs-2-threads.md) | `primary` | 0.13% | 1.3 × 10⁻⁷ |

In all three, the first stage to differ was `primary`, the information
Cycles records where each camera ray first hits a surface. Depth was
identical, so the rays were hitting the same points; what differed was the
surface normal at those points, and the colours that depend on it. (The
bisect output also reports differences of up to 16,384 ULPs for the normals.
That figure looks alarming but isn't: the affected components are close to
zero, where a single unit in the last place is an extremely small amount.)

The differences were not spread evenly across the image. They sat almost
entirely on the classroom furniture, the chairs, the desks with their metal
legs, and the wall clock, all of which the scene loads from separate linked
asset files.

![Two eight-thread renders compared. Left: the final image. Right: the same image in grey, with every pixel that differs between the two renders marked in red.](mosaic-beauty-8-threads-repeats.png)

*Figure 1. Two eight-thread renders of the same frame. Most differing pixels
(red) lie on the chairs and desks; a scattering of others appears on the
walls, ceiling and windows.*

Figure 1 also shows something the bisect table does not. About 6% of the
differing pixels lie on the walls, the ceiling and the windows, almost all
in regions where none of the first-hit passes differ. Those pixels most
likely changed because light bouncing off the furniture changed, not
because anything at their own first hit did. This is worth knowing about the tool as well as
about Cycles: `bisect` treats everything after the first differing stage as
a consequence of it, which fits a renderer whose passes are computed from
one another, but describes Cycles only approximately.

### The cause comes before samples are added together

One obvious explanation for differences this small is the order of
addition. Each pixel's colour is the sum of its 64 samples, and when several
threads contribute to the same pixel, the order of that sum can change from
run to run. Floating-point addition is not associative, so a different order
can give a slightly different answer.

To test this, we repeated the experiment with a single sample per pixel,
which leaves nothing to add together ([report](one-sample.md)). The
single-threaded renders were again identical, and the eight-thread renders
again all differed, from one another and from the single-threaded ones, in
the same passes as before. Whatever the order of addition contributes, it
is not what starts these differences.

### Blender's geometry is identical at every thread count

Blender's `-t` option sets the number of threads for all of Blender, not
just for the renderer, so the next suspect was Blender's own preparation of
the scene: applying modifiers to the furniture and computing its normals.
`scripts/blender/geometry_digest.py` loads the scene without rendering it
and computes a fingerprint of every mesh exactly as Cycles receives it,
covering vertex positions, normals, texture coordinates and placement in
the scene. We ran it twice with one thread and twice with eight. All four
runs produced the same fingerprints for all 854 meshes
([fingerprints](geometry-digest.tsv)).

Blender, then, hands Cycles the same geometry every time. The variation
appears afterwards.

## What causes it

Taken together, the evidence narrowed the cause considerably. The rays hit
the same points, but the normals there differ slightly. The differences
appear on the furniture, survive at a single sample per pixel, and are
absent from the geometry Blender passes to Cycles. That leaves Cycles' own
processing of the meshes before rendering, which recomputes quantities such
as smooth vertex normals and the tangents that normal maps rely on. If that
work is spread across threads and accumulates floating-point values in
whatever order the threads happen to finish, each run produces very slightly
different normals. Every later bounce of light then starts from a very
slightly different direction, which accounts for the scattered differences
on the walls and ceiling.

Blender issue [#101726] describes exactly this behaviour in a different
scene: tiny normal differences from multithreaded preprocessing that spread
through the rest of the light path, and an exact match when Blender runs
with a single thread. The developers there suspect the vertex normal and
tangent calculations, and the issue remained open when this study was done.
The fixes proposed in that discussion, such as accumulating in fixed-point
or integer arithmetic so that the order no longer matters, are the same
technique `sameframe`'s own reproducible mode uses.

That left two suspects: the vertex normals, and the tangents that normal
maps rely on. Two follow-up experiments separated them.

### Normal-map tangents play no part

The first experiment (`experiments/003-cycles-no-normal-maps.toml`) repeated the single-sample test with every normal-map node muted, after
first checking every material the renderer would see. It found none to mute:
none of the 78 materials in the rendered scene uses a normal map. The
renders behaved exactly as before
([report](one-sample-no-normal-maps.md)): the single-threaded ones were
identical, and the three eight-thread ones differed from them and from each
other in the same passes. Normal-map tangents therefore play no part in this
scene.

### Smooth vertex normals are the whole cause

The second experiment (`experiments/004-cycles-flat-shading.toml`) shaded
every mesh flat. A flat-shaded face uses its own geometric normal, so Cycles
has no vertex normals to compute or interpolate. Shading the meshes flat
took more than a single setting: text objects, curves and some modifiers
make faces smooth again after the mesh itself is changed, so the setup
script (`scripts/blender/variant_flat_shading.py`) also adds a final
Geometry Nodes step to every object that forces flat faces and removes
custom normals. Before rendering, it checks every mesh as the renderer will
receive it, after all modifiers, and refuses to continue if any face is
still smooth.

With flat shading, all six renders were bit-identical in every pass: the
three with one thread and the three with eight
([report](flat-shading-1-sample.md)). The same matrix with smooth shading
had produced four different results.

One sample per pixel cannot reveal differences that appear only when a
pixel's samples are added together, so we repeated the test at the study's
full 64 samples (`experiments/006-cycles-flat-shading-64-samples.toml`).
Again, every render was identical in every pass, with one thread and with
eight ([report](flat-shading-64-samples.md)).

In this scene, then, nothing else varied between runs. With the vertex
normals out of the picture, Cycles' accumulation of samples, its BVH and its
light transport all repeated exactly at one thread and at eight; the only
source of variation was the multithreaded computation of smooth vertex
normals. Because every later bounce starts from the surface
normal, that one small difference spreads to almost every lighting pass.

Flat shading is a diagnosis, not a workaround: it changes how the scene
looks. The one remedy available to users today is rendering with a single
thread, at a large cost in time: here, 364 seconds per frame against 108
with eight threads. The lasting fix belongs in Cycles, along the lines proposed in
[#101726].

## Every seed behaves the same way

With the seed fixed, `experiments/005-cycles-seeds.toml` rendered the scene
at seeds 0, 1 and 2, with one thread and with eight, twice each, at 16
samples per pixel ([report](seeds.md)). With one thread, each seed repeated
itself exactly, and the three seeds gave three different images, as they
should: even depth and the object index change with the seed, because the
seed also moves where within each pixel the camera rays start. With eight
threads, every render differed from every other, whatever the seed. The
run-to-run variation is not a property of one particular seed.

## Limitations

This is one scene, rendered with one build of Blender, on one machine,
using only the CPU. The results say nothing yet about GPU rendering, other
operating systems or other versions of Blender.

Two gaps in `sameframe` itself also came to light, and both have since been
closed. The runs in this study recorded neither the scene's checksum nor the
CPU model in their manifests; audits now record both. And six passes (the
three transmission passes, the environment, ambient occlusion and the object
index) were not assigned to any stage of the Cycles pipeline, so `bisect`
did not place them; they now are.

## Reproducing the study

Download the classroom scene from
`download.blender.org/demo/test/classroom.zip` and unpack it into
`scenes/cache/classroom/`. Then, from the repository root:

```sh
# the twelve renders and the audit report
cargo run --release -p sameframe-cli -- audit experiments/001-cycles-threads.toml

# where two renders first differ
cargo run --release -p sameframe-cli -- bisect \
    runs/001-cycles-threads-classroom/cpu-t1-s0-r0 \
    runs/001-cycles-threads-classroom/cpu-t8-s0-r0 --pixels

# Blender's geometry, fingerprinted; repeat with -t 1 and compare
blender -b scenes/cache/classroom/classroom.blend -t 8 --python-exit-code 1 \
    --python scripts/blender/geometry_digest.py -- geometry-t8.tsv
```

Each audit report names the `sameframe` commit that produced it. Some of
those commits (`8215dac`, `cc79b90`, `e5affdd`) were later given new hashes
on `main` when their commit messages were reworded; the tag
`audit-provenance` keeps the originals, so every hash in the reports still
resolves. The code in them is unchanged.

The rendered images themselves are not kept in the repository, because
`runs/` is excluded from version control. The reports, bisect results,
figure and fingerprints in this folder are the record of the study.
