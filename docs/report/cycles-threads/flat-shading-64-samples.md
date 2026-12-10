# Audit report: `runs\006-cycles-flat-shading-64-samples`

renderer **blender-cycles Blender 5.3.1** · scene `classroom` · pipeline `blender-cycles` · sameframe `cc79b90e8cf2`

Cells are equivalence classes: runs sharing a letter produced bit-identical pixels for that pass.

| run | host | ms | ambient_occlusion | beauty | depth | diffuse_color | diffuse_direct | diffuse_indirect | emission | environment | glossy_color | glossy_direct | glossy_indirect | normal | object_index | sample_count | transmission_color | transmission_direct | transmission_indirect |
|---|---|---:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `cpu-t1-s0-r0` | windows-x86_64 | 363617 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r1` | windows-x86_64 | 367299 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t8-s0-r0` | windows-x86_64 | 108054 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t8-s0-r1` | windows-x86_64 | 111215 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |

### Per-pass summary

| pass | classes | divergence rate | run-to-run nondeterministic | explained by |
|---|--:|--:|:-:|---|
| ambient_occlusion | 1 | 0.0% | no | — |
| beauty | 1 | 0.0% | no | — |
| depth | 1 | 0.0% | no | — |
| diffuse_color | 1 | 0.0% | no | — |
| diffuse_direct | 1 | 0.0% | no | — |
| diffuse_indirect | 1 | 0.0% | no | — |
| emission | 1 | 0.0% | no | — |
| environment | 1 | 0.0% | no | — |
| glossy_color | 1 | 0.0% | no | — |
| glossy_direct | 1 | 0.0% | no | — |
| glossy_indirect | 1 | 0.0% | no | — |
| normal | 1 | 0.0% | no | — |
| object_index | 1 | 0.0% | no | — |
| sample_count | 1 | 0.0% | no | — |
| transmission_color | 1 | 0.0% | no | — |
| transmission_direct | 1 | 0.0% | no | — |
| transmission_indirect | 1 | 0.0% | no | — |

Reproduce a row (first run shown):

```sh
blender -b scenes/cache/classroom/classroom.blend -t 1 --python-exit-code 1 --python scripts/blender/variant_flat_shading.py -f 1 -- --cycles-device CPU --seed 0 --samples 64 --denoise 0 --out runs\006-cycles-flat-shading-64-samples\cpu-t1-s0-r0\scratch\frame_ --resolution-percentage 50
```
