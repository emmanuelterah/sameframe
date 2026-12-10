"""
sameframe_setup.py — run inside Blender before rendering an audit frame.

    blender -b scene.blend -t 8 --python-exit-code 1 \
            --python scripts/blender/sameframe_setup.py -f 1 -- \
            --cycles-device CPU --seed 0 --samples 64 --denoise 0 --out runs/x/frame_

Everything this script changes is a *confound* for a reproducibility audit:
  * fixed seed, animated seed OFF            (otherwise seed varies per frame)
  * adaptive sampling OFF, time limit 0      (stopping rule depends on noise/time)
  * compositor + sequencer OFF               (post-processing is out of scope)
  * every light-path AOV ON                  (so divergence can be localised)
  * 32-bit float, lossless ZIP multilayer EXR (half floats / lossy DWAA hide diffs)
The effective settings are printed as one JSON line prefixed with SAMEFRAME_SETTINGS
so they can be captured in the run manifest.
"""

import argparse
import json
import os
import sys

import bpy  # type: ignore  # provided by Blender


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    p = argparse.ArgumentParser(prog="sameframe_setup")
    p.add_argument("--cycles-device", default="CPU")  # also consumed by Cycles itself
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--samples", type=int, default=64)
    p.add_argument("--denoise", type=int, default=0)
    p.add_argument("--out", required=True)
    p.add_argument("--resolution-percentage", type=int, default=None)
    args, _unknown = p.parse_known_args(argv)
    return args


def set_if(obj, attr, value):
    """Set attribute when this Blender version has it; return whether it was set."""
    if hasattr(obj, attr):
        setattr(obj, attr, value)
        return True
    return False


def enum_ids(obj, prop):
    """The identifiers this Blender accepts for an enum property."""
    return [i.identifier for i in obj.bl_rna.properties[prop].enum_items]


def use_multilayer_exr(s):
    """Multilayer OpenEXR output, as each Blender version spells it.

    Up to 4.x it is a file format of its own, `OPEN_EXR_MULTILAYER`. From 5.0
    multilayer is a media type chosen first, which then leaves that format as
    the only one.
    Fails loudly rather than writing single-layer files, which would hide
    every pass but one from the audit.
    """
    # Try it: `file_format`'s listed items are the full static set, wider
    # than what a given Blender accepts.
    try:
        s.file_format = "OPEN_EXR_MULTILAYER"
        return "OPEN_EXR_MULTILAYER"
    except TypeError:
        pass
    if "media_type" in s.bl_rna.properties:
        multi = [m for m in enum_ids(s, "media_type") if "MULTI" in m]
        if len(multi) == 1:
            # The media type comes first; it narrows the formats to the
            # multilayer one, which keeps the identifier OPEN_EXR_MULTILAYER.
            s.media_type = multi[0]
            if s.file_format != "OPEN_EXR_MULTILAYER":
                s.file_format = "OPEN_EXR_MULTILAYER"
            if s.media_type != multi[0] or s.file_format != "OPEN_EXR_MULTILAYER":
                raise RuntimeError(
                    f"sameframe: asked for OPEN_EXR_MULTILAYER ({multi[0]}), "
                    f"got {s.file_format} ({s.media_type})"
                )
            return f"OPEN_EXR_MULTILAYER ({multi[0]})"
        raise RuntimeError(
            "sameframe: no single multilayer media type in "
            f"{enum_ids(s, 'media_type')}"
        )
    raise RuntimeError(
        f"sameframe: no multilayer OpenEXR in {enum_ids(s, 'file_format')}"
    )


# Every setting this script pins, as a data path on the scene.
PINNED = (
    "cycles.seed", "cycles.use_animated_seed", "cycles.samples",
    "cycles.use_adaptive_sampling", "cycles.time_limit", "cycles.use_denoising",
    "cycles.device", "render.resolution_percentage", "render.use_compositing",
    "render.use_sequencer", "render.use_persistent_data",
)


def scene_fcurves(action):
    """(collection, F-curve) for every F-curve of an action, old or layered."""
    if hasattr(action, "layers"):  # Blender 4.4+: layers, strips, channel bags
        for layer in action.layers:
            for strip in layer.strips:
                for bag in getattr(strip, "channelbags", []):
                    for fc in list(bag.fcurves):
                        yield bag.fcurves, fc
    if hasattr(action, "fcurves"):  # older Blender
        for fc in list(action.fcurves):
            yield action.fcurves, fc


def remove_animation_on_pinned(scene):
    """Remove F-curves and drivers that would override a pinned setting.

    A scene can animate its own settings. The classroom demo file, for one,
    keys `cycles.seed`, so at render time the animation overwrote whatever
    seed this script set. Returns the data paths removed.
    """
    removed = []
    ad = scene.animation_data
    if ad is None:
        return removed
    for drv in list(ad.drivers):
        if drv.data_path in PINNED:
            removed.append(f"driver {drv.data_path}")
            ad.drivers.remove(drv)
    if ad.action is not None:
        for curves, fc in scene_fcurves(ad.action):
            if fc.data_path in PINNED:
                removed.append(f"F-curve {fc.data_path}")
                curves.remove(fc)
    return removed


def check_pinned(scene, expected):
    """Evaluate the current frame, as rendering will, and confirm nothing moved."""
    scene.frame_set(scene.frame_current)
    moved = {path: (want, scene.path_resolve(path))
             for path, want in expected.items() if scene.path_resolve(path) != want}
    if moved:
        raise RuntimeError(f"sameframe: settings changed when the frame was evaluated: {moved}")


def main():
    a = parse_args()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    c = scene.cycles
    removed = remove_animation_on_pinned(scene)

    # --- sampling: remove every data-dependent or time-dependent stopping rule ---
    c.seed = a.seed
    set_if(c, "use_animated_seed", False)
    c.samples = a.samples
    set_if(c, "use_adaptive_sampling", False)
    set_if(c, "time_limit", 0.0)
    c.use_denoising = bool(a.denoise)
    c.device = "CPU" if a.cycles_device.upper() == "CPU" else "GPU"

    # --- passes ---
    enabled = []
    for vl in scene.view_layers:
        for attr in (
            "use_pass_combined", "use_pass_z", "use_pass_normal",
            "use_pass_diffuse_direct", "use_pass_diffuse_indirect", "use_pass_diffuse_color",
            "use_pass_glossy_direct", "use_pass_glossy_indirect", "use_pass_glossy_color",
            "use_pass_transmission_direct", "use_pass_transmission_indirect",
            "use_pass_emit", "use_pass_environment",
        ):
            if set_if(vl, attr, True):
                enabled.append(attr)
        set_if(vl.cycles, "denoising_store_passes", bool(a.denoise))
        set_if(vl.cycles, "pass_debug_sample_count", True)

    # --- output ---
    r = scene.render
    r.use_compositing = False
    r.use_sequencer = False
    set_if(r, "use_persistent_data", False)
    if a.resolution_percentage:
        r.resolution_percentage = a.resolution_percentage
    s = r.image_settings
    exr = use_multilayer_exr(s)
    s.color_depth = "32"
    s.exr_codec = "ZIP"
    # Absolute, from the directory Blender was started in: Blender 5 reads a
    # bare relative output path from the root of the drive on Windows
    # (runs/x/frame_ became C:\runs\x\frame_0001.exr).
    r.filepath = os.path.abspath(a.out)
    r.use_file_extension = True

    check_pinned(scene, {"cycles.seed": a.seed, "cycles.samples": a.samples})

    print("SAMEFRAME_SETTINGS " + json.dumps({
        "blender": bpy.app.version_string,
        "seed": c.seed,
        "samples": c.samples,
        "device": c.device,
        "denoise": c.use_denoising,
        "output": exr,
        "filepath": r.filepath,
        "threads_mode": r.threads_mode,
        "threads": r.threads,
        "resolution": [r.resolution_x, r.resolution_y, r.resolution_percentage],
        "passes": sorted(set(enabled)),
        "removed_animation": removed,
    }, sort_keys=True))


main()
