"""
variant_flat_shading.py: the standard audit setup, with every mesh shaded
flat.

Used as `setup_script` in an experiment to test whether Cycles' run-to-run
differences come from smooth vertex normals. A flat-shaded face uses its own
geometric normal, so Cycles has no vertex normals to compute for it.

Linked data cannot be edited, so the script first makes everything local to
this session (the .blend file on disk is not changed). It then shades every
mesh flat and, because modifiers, text and curve objects can make faces
smooth again, adds a final Geometry Nodes modifier to every object that sets
all faces flat and removes custom normals. Finally it checks the evaluated
meshes, after all modifiers, that the renderer will actually see. If any face is still smooth,
it stops with an error instead of rendering a test that would not test
anything.
"""

import os
import runpy

import bpy  # type: ignore  # provided by Blender


def make_everything_local():
    """Make linked objects, data and materials local, in memory only."""
    try:
        bpy.ops.object.make_local(type="ALL")
    except RuntimeError as e:
        print(f"SAMEFRAME_VARIANT make_local operator failed: {e}")
    for coll in (bpy.data.objects, bpy.data.meshes, bpy.data.curves):
        for idb in list(coll):
            if idb.library is not None:
                idb.make_local()


def flat_node_group():
    """A Geometry Nodes group: every face flat, custom normals removed."""
    ng = bpy.data.node_groups.new("sameframe_flat", "GeometryNodeTree")
    ng.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
    ng.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
    nodes, links = ng.nodes, ng.links
    gin = nodes.new("NodeGroupInput")
    gout = nodes.new("NodeGroupOutput")
    flat = nodes.new("GeometryNodeSetShadeSmooth")
    if hasattr(flat, "domain"):
        flat.domain = "FACE"
    flat.inputs["Shade Smooth"].default_value = False
    drop = nodes.new("GeometryNodeRemoveAttribute")
    drop.inputs["Name"].default_value = "custom_normal"
    links.new(gin.outputs[0], flat.inputs["Geometry"])
    links.new(flat.outputs["Geometry"], drop.inputs["Geometry"])
    links.new(drop.outputs["Geometry"], gout.inputs[0])
    return ng


def add_flat_modifier(ng):
    """Append the flat-shading group as the last modifier of every object."""
    added = 0
    for ob in bpy.data.objects:
        if ob.library is not None or ob.type not in {"MESH", "CURVE", "FONT", "SURFACE"}:
            continue
        mod = ob.modifiers.new("sameframe_flat", "NODES")
        mod.node_group = ng
        added += 1
    return added


def smooth_faces_in_render():
    """(object name, smooth face count) for every evaluated mesh still smooth."""
    found = []
    deps = bpy.context.evaluated_depsgraph_get()
    for inst in deps.object_instances:
        ob = inst.object
        if ob.type != "MESH":
            continue
        mesh = ob.to_mesh()
        try:
            flags = [False] * len(mesh.polygons)
            mesh.polygons.foreach_get("use_smooth", flags)
            smooth = sum(flags)
            custom = "custom_normal" in mesh.attributes
            if smooth or custom:
                found.append((ob.name, smooth, custom))
        finally:
            ob.to_mesh_clear()
    return found


def main():
    make_everything_local()
    meshes = 0
    for mesh in bpy.data.meshes:
        if mesh.library is not None:
            continue
        mesh.shade_flat()
        if "custom_normal" in mesh.attributes:
            mesh.attributes.remove(mesh.attributes["custom_normal"])
        meshes += 1

    added = add_flat_modifier(flat_node_group())

    still = smooth_faces_in_render()
    print(f"SAMEFRAME_VARIANT flat_shading: shaded {meshes} meshes flat, "
          f"flat-shading modifier on {added} objects; "
          f"{len(still)} evaluated objects still smooth or with custom normals")
    if still:
        sample = ", ".join(f"{n} ({s} smooth faces{', custom normals' if c else ''})"
                           for n, s, c in sorted(still)[:10])
        raise RuntimeError(
            f"sameframe: {len(still)} objects are still smooth after modifiers, "
            f"e.g. {sample}"
        )

    here = os.path.dirname(os.path.abspath(__file__))
    runpy.run_path(os.path.join(here, "sameframe_setup.py"), run_name="__main__")


main()
