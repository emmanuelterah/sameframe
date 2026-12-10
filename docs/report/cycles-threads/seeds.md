# Audit report: `runs\005-cycles-seeds`

renderer **blender-cycles Blender 5.3.1** · scene `classroom` · pipeline `blender-cycles` · sameframe `e5affdd1ca13`

Cells are equivalence classes: runs sharing a letter produced bit-identical pixels for that pass.

| run | host | ms | ambient_occlusion | beauty | depth | diffuse_color | diffuse_direct | diffuse_indirect | emission | environment | glossy_color | glossy_direct | glossy_indirect | normal | object_index | sample_count | transmission_color | transmission_direct | transmission_indirect |
|---|---|---:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `cpu-t1-s0-r0` | windows-x86_64 | 110216 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s0-r1` | windows-x86_64 | 115069 | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A | A |
| `cpu-t1-s1-r0` | windows-x86_64 | 101225 | B | B | B | B | B | B | B | A | B | B | B | B | B | A | B | B | B |
| `cpu-t1-s1-r1` | windows-x86_64 | 99181 | B | B | B | B | B | B | B | A | B | B | B | B | B | A | B | B | B |
| `cpu-t1-s2-r0` | windows-x86_64 | 104911 | C | C | C | C | C | C | C | A | C | C | C | C | C | A | C | C | C |
| `cpu-t1-s2-r1` | windows-x86_64 | 112519 | C | C | C | C | C | C | C | A | C | C | C | C | C | A | C | C | C |
| `cpu-t8-s0-r0` | windows-x86_64 | 36491 | A | D | A | D | D | D | A | A | D | D | D | D | A | A | A | A | A |
| `cpu-t8-s0-r1` | windows-x86_64 | 37338 | A | E | A | E | E | E | A | A | E | E | E | E | A | A | A | D | D |
| `cpu-t8-s1-r0` | windows-x86_64 | 40507 | B | F | B | F | F | F | B | A | F | F | F | F | B | A | B | B | E |
| `cpu-t8-s1-r1` | windows-x86_64 | 34159 | B | G | B | G | G | G | B | A | G | G | G | G | B | A | B | B | E |
| `cpu-t8-s2-r0` | windows-x86_64 | 33423 | C | H | C | H | H | H | C | A | H | H | H | H | C | A | C | E | F |
| `cpu-t8-s2-r1` | windows-x86_64 | 33854 | C | I | C | I | I | I | C | A | C | I | I | I | C | A | C | F | G |

### Per-pass summary

| pass | classes | divergence rate | run-to-run nondeterministic | explained by |
|---|--:|--:|:-:|---|
| ambient_occlusion | 3 | 66.7% | no | seed |
| beauty | 9 | 83.3% | **yes** | none (mixed) |
| depth | 3 | 66.7% | no | seed |
| diffuse_color | 9 | 83.3% | **yes** | none (mixed) |
| diffuse_direct | 9 | 83.3% | **yes** | none (mixed) |
| diffuse_indirect | 9 | 83.3% | **yes** | none (mixed) |
| emission | 3 | 66.7% | no | seed |
| environment | 1 | 0.0% | no | — |
| glossy_color | 8 | 75.0% | **yes** | none (mixed) |
| glossy_direct | 9 | 83.3% | **yes** | none (mixed) |
| glossy_indirect | 9 | 83.3% | **yes** | none (mixed) |
| normal | 9 | 83.3% | **yes** | none (mixed) |
| object_index | 3 | 66.7% | no | seed |
| sample_count | 1 | 0.0% | no | — |
| transmission_color | 3 | 66.7% | no | seed |
| transmission_direct | 6 | 66.7% | **yes** | none (mixed) |
| transmission_indirect | 7 | 75.0% | **yes** | none (mixed) |

Reproduce a row (first run shown):

```sh
blender -b scenes/cache/classroom/classroom.blend -t 1 --python-exit-code 1 --python scripts/blender/sameframe_setup.py -f 1 -- --cycles-device CPU --seed 0 --samples 16 --denoise 0 --out runs\005-cycles-seeds\cpu-t1-s0-r0\scratch\frame_ --resolution-percentage 50
```
