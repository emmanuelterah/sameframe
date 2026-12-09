# Scenes

Scenes are **data, not source**: they are never committed. `catalog.toml`
lists where each one comes from; downloads go to `scenes/cache/` (git-ignored).

After downloading, record the file's SHA-256 in `catalog.toml` so every audit
can prove it rendered the same bytes (`sha256sum <file>` / `Get-FileHash <file>`).

Check each scene's licence on its download page before publishing renders.

| id | why it is in the set |
|---|---|
| `builtin:cornell` | in-repo, zero-dependency; used by tests and CI |
| `classroom` | Blender demo file; interior GI, many bounces — indirect-light divergence |
| `barbershop` | Blender demo file; hair, glossy, volumes — many kernels exercised |
| `bmw27` | Blender benchmark classic; glossy/transmission, widely cited timings |
| `sponza-intel` | Intel's updated Sponza; heavy texturing, alpha-tested foliage |
| `bistro` | Amazon Lumberyard Bistro (NVIDIA ORCA); large instanced exterior |
| `moana-island` | Disney's production-scale scene; stress test for BVH build determinism |
