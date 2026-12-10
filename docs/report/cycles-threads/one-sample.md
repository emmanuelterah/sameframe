# Audit report: `runs\probe-spp1`

renderer **blender-cycles Blender 5.3.1** · scene `classroom` · pipeline `blender-cycles` · sameframe `0a4dd06ec9be`

Cells are equivalence classes: runs sharing a letter produced bit-identical pixels for that pass.

| run | host | ms | ambient_occlusion | beauty | depth | diffuse_color | diffuse_direct | diffuse_indirect | emission | environment | glossy_color | glossy_direct | glossy_indirect | normal | object_index | sample_count | transmission_color | transmission_direct | transmission_indirect |
|---|---|---:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `cpu-t1-s0-r0` | windows-x86_64 | 12352 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r1` | windows-x86_64 | 10733 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r2` | windows-x86_64 | 10706 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t8-s0-r0` | windows-x86_64 | 4762 | A | B | A | B | B | B | A | A | B | B | B | B | A | A | A | A | B |
| `cpu-t8-s0-r1` | windows-x86_64 | 5575 | A | C | A | C | C | C | A | A | C | C | C | C | A | A | A | A | A |
| `cpu-t8-s0-r2` | windows-x86_64 | 6065 | A | D | A | D | D | D | A | A | D | D | D | D | A | A | A | A | A |

### Per-pass summary

| pass | classes | divergence rate | run-to-run nondeterministic | explained by |
|---|--:|--:|:-:|---|
| ambient_occlusion | 1 | 0.0% | no | — |
| beauty | 4 | 50.0% | **yes** | none (mixed) |
| depth | 1 | 0.0% | no | — |
| diffuse_color | 4 | 50.0% | **yes** | none (mixed) |
| diffuse_direct | 4 | 50.0% | **yes** | none (mixed) |
| diffuse_indirect | 4 | 50.0% | **yes** | none (mixed) |
| emission | 1 | 0.0% | no | — |
| environment | 1 | 0.0% | no | — |
| glossy_color | 4 | 50.0% | **yes** | none (mixed) |
| glossy_direct | 4 | 50.0% | **yes** | none (mixed) |
| glossy_indirect | 4 | 50.0% | **yes** | none (mixed) |
| normal | 4 | 50.0% | **yes** | none (mixed) |
| object_index | 1 | 0.0% | no | — |
| sample_count | 1 | 0.0% | no | — |
| transmission_color | 1 | 0.0% | no | — |
| transmission_direct | 1 | 0.0% | no | — |
| transmission_indirect | 2 | 16.7% | **yes** | none (mixed) |

Reproduce a row (first run shown):

```sh
blender -b scenes/cache/classroom/classroom.blend -t 1 --python-exit-code 1 --python scripts/blender/sameframe_setup.py -f 1 -- --cycles-device CPU --seed 0 --samples 1 --denoise 0 --out runs\probe-spp1\cpu-t1-s0-r0\scratch\frame_ --resolution-percentage 50
```
