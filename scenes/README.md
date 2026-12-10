# Scenes

Scenes are data, not source code, so they are never committed. The file
`catalog.toml` records where each scene comes from; downloads go into
`scenes/cache/`, which git ignores.

After downloading a scene, record its SHA-256 in `catalog.toml`
(`sha256sum <file>` on Linux and macOS, `Get-FileHash <file>` in
PowerShell). Audits can then show that every render used exactly the same
bytes.

Check each scene's licence on its download page before publishing any
renders of it.

| Scene | Why it is here |
|---|---|
| `builtin:cornell` | built into the repository, with no downloads; used by the tests and CI |
| `classroom` | a Blender demo file: an interior lit mostly by indirect light, with many bounces, so small differences have room to spread |
| `barbershop` | a Blender demo file with hair, glossy surfaces and volumes, so it exercises many different kernels |
| `bmw27` | the classic Blender benchmark: glossy and transmissive materials, with widely published timings |
| `sponza-intel` | Intel's updated Sponza: heavy texturing, and foliage that uses alpha testing |
| `bistro` | the Amazon Lumberyard Bistro (NVIDIA ORCA): a large exterior built from many instances |
| `moana-island` | Disney's production-scale scene: a stress test for building the BVH deterministically |
