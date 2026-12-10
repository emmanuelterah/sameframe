# Audit report: `runs\001-cycles-threads-classroom`

renderer **blender-cycles Blender 5.3.1** · scene `classroom` · pipeline `blender-cycles` · sameframe `0a4dd06ec9be`

Cells are equivalence classes: runs sharing a letter produced bit-identical pixels for that pass.

| run | host | ms | ambient_occlusion | beauty | depth | diffuse_color | diffuse_direct | diffuse_indirect | emission | environment | glossy_color | glossy_direct | glossy_indirect | normal | object_index | sample_count | transmission_color | transmission_direct | transmission_indirect |
|---|---|---:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `cpu-t1-s0-r0` | windows-x86_64 | 330129 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r1` | windows-x86_64 | 378057 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r2` | windows-x86_64 | 384189 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t2-s0-r0` | windows-x86_64 | 193348 | A | B | A | B | B | B | A | A | B | B | B | B | A | A | A | A | A |
| `cpu-t2-s0-r1` | windows-x86_64 | 228774 | A | C | A | A | A | C | A | A | C | C | C | C | A | A | A | A | A |
| `cpu-t2-s0-r2` | windows-x86_64 | 408124 | A | D | A | A | A | D | A | A | D | D | D | D | A | A | A | A | A |
| `cpu-t4-s0-r0` | windows-x86_64 | 225972 | A | E | A | C | C | E | A | A | E | E | E | E | A | A | A | B | B |
| `cpu-t4-s0-r1` | windows-x86_64 | 272928 | A | F | A | D | D | F | A | A | F | F | F | F | A | A | A | C | C |
| `cpu-t4-s0-r2` | windows-x86_64 | 462621 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t8-s0-r0` | windows-x86_64 | 150705 | A | G | A | E | E | G | A | A | G | G | G | G | A | A | A | D | D |
| `cpu-t8-s0-r1` | windows-x86_64 | 165958 | A | H | A | F | F | H | A | A | H | H | H | H | A | A | A | E | E |
| `cpu-t8-s0-r2` | windows-x86_64 | 181173 | A | I | A | G | G | I | A | A | I | I | I | I | A | A | A | A | A |

### Per-pass summary

| pass | classes | divergence rate | run-to-run nondeterministic | explained by |
|---|--:|--:|:-:|---|
| ambient_occlusion | 1 | 0.0% | no | — |
| beauty | 9 | 66.7% | **yes** | none (mixed) |
| depth | 1 | 0.0% | no | — |
| diffuse_color | 7 | 50.0% | **yes** | none (mixed) |
| diffuse_direct | 7 | 50.0% | **yes** | none (mixed) |
| diffuse_indirect | 9 | 66.7% | **yes** | none (mixed) |
| emission | 1 | 0.0% | no | — |
| environment | 1 | 0.0% | no | — |
| glossy_color | 9 | 66.7% | **yes** | none (mixed) |
| glossy_direct | 9 | 66.7% | **yes** | none (mixed) |
| glossy_indirect | 9 | 66.7% | **yes** | none (mixed) |
| normal | 9 | 66.7% | **yes** | none (mixed) |
| object_index | 1 | 0.0% | no | — |
| sample_count | 1 | 0.0% | no | — |
| transmission_color | 1 | 0.0% | no | — |
| transmission_direct | 5 | 33.3% | **yes** | none (mixed) |
| transmission_indirect | 5 | 33.3% | **yes** | none (mixed) |

Reproduce a row (first run shown):

```sh
blender -b scenes/cache/classroom/classroom.blend -t 1 --python-exit-code 1 --python scripts/blender/sameframe_setup.py -f 1 -- --cycles-device CPU --seed 0 --samples 64 --denoise 0 --out runs\001-cycles-threads-classroom\cpu-t1-s0-r0\scratch\frame_ --resolution-percentage 50
```
