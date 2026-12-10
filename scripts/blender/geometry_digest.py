"""
geometry_digest.py: a digest of every object's evaluated geometry, as Cycles
would receive it, without rendering.

    blender -b scene.blend -t 8 --python-exit-code 1 --python geometry_digest.py -- out.tsv

One line per mesh object: name, vertex count, then SHA-256 of the evaluated
vertex positions, of the per-corner (loop) normals Cycles shades with, and of
the active UV layer. Running it at different thread counts shows whether
Blender's own geometry evaluation (modifiers, subdivision, normals) changes
with threads, before any ray is traced.
"""

import hashlib
import struct
import sys

import bpy  # type: ignore  # provided by Blender


def digest(values):
    h = hashlib.sha256()
    h.update(struct.pack(f"<{len(values)}f", *values))
    return h.hexdigest()[:16]


def main():
    out = sys.argv[sys.argv.index("--") + 1]
    deps = bpy.context.evaluated_depsgraph_get()
    rows = []
    for inst in deps.object_instances:
        ob = inst.object
        if ob.type != "MESH":
            continue
        mesh = ob.to_mesh()
        try:
            co = [0.0] * (len(mesh.vertices) * 3)
            mesh.vertices.foreach_get("co", co)
            normals = [0.0] * (len(mesh.loops) * 3)
            mesh.corner_normals.foreach_get("vector", normals)
            uv = []
            if mesh.uv_layers.active:
                uv = [0.0] * (len(mesh.loops) * 2)
                mesh.uv_layers.active.data.foreach_get("uv", uv)
            m = [v for row in inst.matrix_world for v in row]
            name = ob.name if not inst.is_instance else f"{inst.parent.name}/{ob.name}"
            rows.append((name, len(mesh.vertices), digest(co), digest(normals),
                         digest(uv), digest(m)))
        finally:
            ob.to_mesh_clear()
    rows.sort()
    with open(out, "w", encoding="utf-8") as f:
        f.write("object\tverts\tpositions\tnormals\tuv\tmatrix\n")
        for r in rows:
            f.write("\t".join(str(x) for x in r) + "\n")
    print(f"SAMEFRAME_GEOMETRY {len(rows)} objects -> {out}")


main()
