"""
variant_no_normal_maps.py: the standard audit setup, with every normal-map
node muted.

Used as `setup_script` in an experiment to test whether Cycles' run-to-run
differences come from the tangents its normal maps need. A muted Normal Map
node passes the unperturbed normal through, so Cycles no longer needs
tangents for it.

Much of a scene can be linked from other .blend files, and linked data
cannot be edited, so the script first makes all linked data local to this
session (the .blend file on disk is not changed). It then checks every
material the renderer will actually see. If any normal-map node in them is
still active, it stops with an error instead of rendering a test that would
not test anything.
"""

import os
import runpy

import bpy  # type: ignore  # provided by Blender


def make_everything_local():
    """Make linked objects, data and materials local, in memory only."""
    try:
        bpy.ops.object.make_local(type="ALL")
    except RuntimeError as e:  # e.g. the operator's context check failed
        print(f"SAMEFRAME_VARIANT make_local operator failed: {e}")
    for coll in (bpy.data.materials, bpy.data.node_groups):
        for idb in list(coll):
            if idb.library is not None:
                idb.make_local()


def normal_map_nodes(tree, seen):
    """Every Normal Map node in a node tree, following node groups."""
    if tree is None or tree.as_pointer() in seen:
        return
    seen.add(tree.as_pointer())
    for node in tree.nodes:
        if node.bl_idname == "ShaderNodeNormalMap":
            yield node
        elif node.bl_idname == "ShaderNodeGroup":
            yield from normal_map_nodes(node.node_tree, seen)


def materials_in_render():
    """The original materials of every object instance the renderer sees."""
    mats = {}
    deps = bpy.context.evaluated_depsgraph_get()
    for inst in deps.object_instances:
        for slot in inst.object.material_slots:
            if slot.material is not None:
                m = slot.material.original
                mats[m.as_pointer()] = m
    return list(mats.values())


def main():
    make_everything_local()
    muted = 0
    seen = set()
    for mat in bpy.data.materials:
        for node in normal_map_nodes(mat.node_tree, seen):
            if not node.mute:
                node.mute = True
                muted += 1

    rendered = materials_in_render()
    still_active = []
    with_normal_maps = 0
    for mat in rendered:
        nodes = list(normal_map_nodes(mat.node_tree, set()))
        if nodes:
            with_normal_maps += 1
        still_active += [f"{mat.name} ({mat.library.filepath if mat.library else 'local'})"
                         for n in nodes if not n.mute]
    print(f"SAMEFRAME_VARIANT no_normal_maps: muted {muted} nodes; "
          f"{with_normal_maps} of {len(rendered)} rendered materials had normal maps")
    if still_active:
        raise RuntimeError(
            "sameframe: normal-map nodes still active in rendered materials: "
            + ", ".join(sorted(set(still_active)))
        )

    here = os.path.dirname(os.path.abspath(__file__))
    runpy.run_path(os.path.join(here, "sameframe_setup.py"), run_name="__main__")


main()
