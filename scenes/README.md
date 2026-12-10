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

Small example scenes that are part of the repository live in
`scenes/examples/`. `cornell-spheres/` is the built-in scene
`builtin:cornell-spheres` written out as an OBJ model with its MTL materials,
and a JSON file that adds the camera:

```sh
cargo run --release -p sameframe-cli -- render --scene scenes/examples/cornell-spheres/scene.json
```

It renders exactly the same pixels as the built-in scene, which a test
checks. Any `.obj` file can also be rendered directly; it then gets a
camera that frames the whole model from the front.

`sponza/scene.json` frames Crytek Sponza down the length of its atrium and
lights it with a sky and a low afternoon sun, since the model has no lights
of its own. It expects the model in `scenes/cache/crytek-sponza/` (see
`catalog.toml`):

```sh
cargo run --release -p sameframe-cli -- render --scene scenes/examples/sponza/scene.json --out runs/sponza
```

`sponza-gltf/scene.json` is the same view of Khronos's glTF copy of the
model (`khronos-sponza` in `catalog.toml`), which uses JPEG textures and
metres. The importer prints what it approximates, such as normal maps,
which are not applied yet.

CI renders the OBJ Sponza on Linux, Windows and macOS and checks that the
results agree bit for bit. Its `sponza` job downloads the archive, checks
it and the model against the SHA-256 values in `catalog.toml`, and passes
the files to the other jobs. To run the same check locally:

```sh
cargo run --release -p xtask -- determinism --scene scenes/examples/sponza/scene.json
```

| Scene | Why it is here |
|---|---|
| `builtin:cornell` | built into the repository, with no downloads; used by the tests and CI |
| `classroom` | a Blender demo file: an interior lit mostly by indirect light, with many bounces, so small differences have room to spread |
| `barbershop` | a Blender demo file with hair, glossy surfaces and volumes, so it exercises many different kernels |
| `bmw27` | the classic Blender benchmark: glossy and transmissive materials, with widely published timings |
| `crytek-sponza` | the classic Sponza atrium as OBJ and MTL (Crytek, via Morgan McGuire's archive, CC BY 3.0): 262,267 triangles, textures and alpha-masked foliage; the reference tracer's first real-world model |
| `sponza-intel` | Intel's updated Sponza: heavy texturing, and foliage that uses alpha testing |
| `bistro` | the Amazon Lumberyard Bistro (NVIDIA ORCA): a large exterior built from many instances |
| `moana-island` | Disney's production-scale scene: a stress test for building the BVH deterministically |
