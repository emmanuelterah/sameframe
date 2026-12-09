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


def main():
    a = parse_args()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    c = scene.cycles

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
    s.file_format = "OPEN_EXR_MULTILAYER"
    s.color_depth = "32"
    s.exr_codec = "ZIP"
    r.filepath = a.out
    r.use_file_extension = True

    print("SAMEFRAME_SETTINGS " + json.dumps({
        "blender": bpy.app.version_string,
        "seed": c.seed,
        "samples": c.samples,
        "device": c.device,
        "denoise": c.use_denoising,
        "threads_mode": r.threads_mode,
        "threads": r.threads,
        "resolution": [r.resolution_x, r.resolution_y, r.resolution_percentage],
        "passes": sorted(set(enabled)),
    }, sort_keys=True))


main()
