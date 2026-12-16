import os, json

base = r"C:\Users\atale\AppData\Local\Temp\mc-jar\data\minecraft\worldgen"
ns = json.load(open(os.path.join(base, "noise_settings", "overworld.json"), encoding="utf-8"))
router = ns.get("noise_router", {})

def load(rel):
    with open(os.path.join(base, rel), encoding="utf-8") as f:
        return json.load(f)

# named density trees (name -> json), final_density taken from the router
named = {
    "sloped_cheese": load("density_function/overworld/sloped_cheese.json"),
    "factor": load("density_function/overworld/factor.json"),
    "jaggedness": load("density_function/overworld/jaggedness.json"),
    "depth": load("density_function/overworld/depth.json"),
    "offset": load("density_function/overworld/offset.json"),
    "continents": load("density_function/overworld/continents.json"),
    "erosion": load("density_function/overworld/erosion.json"),
    "ridges": load("density_function/overworld/ridges.json"),
    "ridges_folded": load("density_function/overworld/ridges_folded.json"),
    "temperature": load("density_function/overworld/temperature.json") if os.path.exists(os.path.join(base, "density_function/overworld/temperature.json")) else None,
    "vegetation": load("density_function/overworld/vegetation.json") if os.path.exists(os.path.join(base, "density_function/overworld/vegetation.json")) else None,
    "base_3d_noise": load("density_function/overworld/base_3d_noise.json"),
    "shift_x": load("density_function/shift_x.json"),
    "shift_z": load("density_function/shift_z.json"),
    # beta.5 cave densities (density_function/overworld/caves/*).
    "entrances": load("density_function/overworld/caves/entrances.json"),
    "noodle": load("density_function/overworld/caves/noodle.json"),
    "pillars": load("density_function/overworld/caves/pillars.json"),
    "spaghetti_2d": load("density_function/overworld/caves/spaghetti_2d.json"),
    "spaghetti_2d_thickness_modulator": load("density_function/overworld/caves/spaghetti_2d_thickness_modulator.json"),
    "spaghetti_roughness_function": load("density_function/overworld/caves/spaghetti_roughness_function.json"),
}
# Builtin densities registered in code (eux): "y" is a clamped
# identity gradient [-384, 382] (esh.e*2=-384, esh.d*2=382 with
# matching values); "zero" is constant 0.
named["y"] = {"type": "minecraft:y_clamped_gradient", "from_y": -384, "from_value": -384.0, "to_y": 382, "to_value": 382.0}
named["zero"] = 0.0
named = {k: v for k, v in named.items() if v is not None}
final_density = router["final_density"]
# beta.5.5: the jar's NoiseChunk samples the whole final_density on the
# 4x8 corner grid; the noodle branch (argument2 of the outer min) has no
# data-level `interpolated` wrapper, so per-block evaluation slices its
# strands into 1-block floaters. Wrap it the way the chunk interpolant
# effectively does (corner results lerped per block).
assert final_density.get("type") == "minecraft:min", final_density.get("type")
_noodle_arg = final_density["argument2"]
assert isinstance(_noodle_arg, str) and "noodle" in _noodle_arg, _noodle_arg
final_density["argument2"] = {"type": "minecraft:interpolated", "argument": _noodle_arg}

def num(x):
    if isinstance(x, int):
        return repr(float(x))
    return repr(x)

counter = [0]
def fresh(prefix):
    counter[0] += 1
    return f"{prefix}_{counter[0]}"

# We emit a function returning the tree via named statics per node is
# overkill; instead emit nested const expressions using references
# (&NODE) which Rust promotes. Spline point values that are densities
# become &DensityNode::... expressions inline.

def emit(node):
    # returns Rust expression string for a DensityNode value (not ref)
    if isinstance(node, (int, float)):
        return f"DensityNode::Const({num(node)})"
    if isinstance(node, str):
        # reference to another named density
        raw = node.rsplit("/", 1)[-1]
        name = raw[len("minecraft:"):] if raw.startswith("minecraft:") else raw
        return f'DensityNode::Ref("{name}")'
    if isinstance(node, list):
        raise ValueError(f"unexpected list node: {node}")
    t = node.get("type", "")
    def arg(*keys):
        for k in keys:
            if k in node:
                return node[k]
        raise KeyError(f"{t} missing {keys} in {node}")
    def e(*keys):
        return emit(arg(*keys))
    def fnum(*keys):
        v = arg(*keys)
        return num(v)
    if t == "minecraft:add":
        return f"DensityNode::Add(&{e('argument1','left')}, &{e('argument2','right')})"
    if t == "minecraft:mul":
        return f"DensityNode::Mul(&{e('argument1','left')}, &{e('argument2','right')})"
    if t == "minecraft:min":
        return f"DensityNode::Min(&{e('argument1','left')}, &{e('argument2','right')})"
    if t == "minecraft:max":
        return f"DensityNode::Max(&{e('argument1','left')}, &{e('argument2','right')})"
    if t == "minecraft:abs":
        return f"DensityNode::Abs(&{e('argument','input')})"
    if t == "minecraft:invert":
        return f"DensityNode::Neg(&{e('argument','input')})"
    if t == "minecraft:clamp":
        return f"DensityNode::Clamp(&{e('input','argument')}, &{e('min')}, &{e('max')})"
    if t == "minecraft:squeeze":
        return f"DensityNode::Squeeze(&{e('argument','input')})"
    if t == "minecraft:square":
        return f"DensityNode::Square(&{e('argument','input')})"
    if t == "minecraft:cube":
        return f"DensityNode::Cube(&{e('argument','input')})"
    if t == "minecraft:quarter_negative":
        return f"DensityNode::QuarterNegative(&{e('argument','input')})"
    if t == "minecraft:half_negative":
        return f"DensityNode::HalfNegative(&{e('argument','input')})"
    if t == "minecraft:lerp":
        return f"DensityNode::Lerp(&{e('alpha')}, &{e('first')}, &{e('second')})"
    if t in ("minecraft:y_clamped_gradient", "minecraft:gradient"):
        return (
            f"DensityNode::Gradient {{ from_y: {fnum('from_y')}, from_value: {fnum('from_value')}, "
            f"to_y: {fnum('to_y')}, to_value: {fnum('to_value')} }}"
        )
    if t == "minecraft:range_choice":
        return (
            f"DensityNode::RangeChoice {{ input: &{e('input')}, min: {fnum('min_inclusive')}, "
            f"max: {fnum('max_exclusive')}, when_in: &{e('when_in_range')}, when_out: &{e('when_out_of_range')} }}"
        )
    if t == "minecraft:spline" or (not t and "coordinate" in node and "points" in node):
        sp = node["spline"] if t == "minecraft:spline" else node
        coord = emit(sp["coordinate"])
        pts = []
        for p in sp["points"]:
            val = emit(p["value"])
            pts.append(
                f"SplinePoint {{ location: {num(p['location'])}, value: &{val}, derivative: {num(p.get('derivative', 0.0))} }}"
            )
        return f"DensityNode::Spline {{ coordinate: &{coord}, points: &[{', '.join(pts)}] }}"
    if t == "minecraft:noise":
        noise_name = str(arg("noise")).split(":")[-1]
        return (
            f'DensityNode::Noise {{ field: "{noise_name}", xz_scale: {fnum("xz_scale")}, '
            f'y_scale: {fnum("y_scale")} }}'
        )
    if t == "minecraft:shifted_noise":
        noise_name = str(arg("noise")).split(":")[-1]
        sx = node.get("shift_x")
        sy = node.get("shift_y", 0.0)
        sz = node.get("shift_z")
        sx_e = emit(sx) if isinstance(sx, (dict, str)) else f"DensityNode::Const({num(sx)})"
        sz_e = emit(sz) if isinstance(sz, (dict, str)) else f"DensityNode::Const({num(sz)})"
        sy_e = emit(sy) if isinstance(sy, (dict, str)) else f"DensityNode::Const({num(sy)})"
        return (
            f'DensityNode::ShiftedNoise {{ field: "{noise_name}", xz_scale: {fnum("xz_scale")}, '
            f'y_scale: {fnum("y_scale")}, shift_x: &{sx_e}, shift_y: &{sy_e}, shift_z: &{sz_e} }}'
        )
    if t == "minecraft:old_blended_noise":
        return (
            f"DensityNode::Blended {{ xz_scale: {fnum('xz_scale')}, y_scale: {fnum('y_scale')}, "
            f"xz_factor: {fnum('xz_factor')}, y_factor: {fnum('y_factor')}, "
            f"smear: {fnum('smear_scale_multiplier')} }}"
        )
    if t == "minecraft:blend_density":
        return f"DensityNode::BlendDensity(&{e('input','argument')})"
    if t == "minecraft:blend_alpha":
        return "DensityNode::BlendAlpha"
    if t == "minecraft:blend_offset":
        return "DensityNode::BlendOffset"
    if t == "minecraft:interpolated":
        return f"DensityNode::Interpolated(&{e('input','argument')})"
    if t in ("minecraft:cache", "minecraft:flat_cache", "minecraft:cache_2d", "minecraft:cache_once"):
        return e("input", "argument")
    if t == "minecraft:shift_a":
        fname = str(arg("argument", "input", "noise")).split(":")[-1]
        return f'DensityNode::ShiftA("{fname}")'
    if t == "minecraft:shift_b":
        fname = str(arg("argument", "input", "noise")).split(":")[-1]
        return f'DensityNode::ShiftB("{fname}")'
    if t == "minecraft:weird_scaled_sampler":
        # CFR-exact (euk$aa): s = rarity_mapper(input); s * |field(x/s, y/s, z/s)|
        # at holder scales 1.0; type_1 -> eux$a.b (max 2.0), type_2 -> eux$a.a (max 3.0).
        fname = str(arg("noise")).split(":")[-1]
        mapper = 1 if str(arg("rarity_value_mapper")) == "type_1" else 2
        return (
            f'DensityNode::WeirdScaled {{ input: &{e("input")}, field: "{fname}", '
            f"mapper_type: {mapper} }}"
        )
    if t == "minecraft:find_top_surface":
        return (
            f"DensityNode::FindTopSurface {{ density: &{e('density')}, upper: &{e('upper_bound')}, "
            f"lower: {num(arg('lower_bound'))} as i32, cell_height: {num(arg('cell_height'))} as i32 }}"
        )
    raise ValueError(f"unsupported node type {t!r} in {json.dumps(node)[:200]}")

out = []
out.append("// GENERATED from the 1.21.11 jar data files (mc-jar) by")
out.append("// scripts/gen_density.py — do not edit by hand. Tree shape")
out.append("// and numeric constants only; the evaluator lives in density.rs.")
out.append("")
out.append("use crate::density::{DensityNode, SplinePoint};")
out.append("")
out.append("pub static FINAL_DENSITY: DensityNode = " + emit(final_density) + ";")
out.append("")

# The cave range_choice inside final_density (input sloped_cheese;
# when_in guards entrances near the surface, when_out is the full
# cheese/spaghetti/pillars combination). Emitted standalone so the
# chunk generator carves exactly where the jar's final density
# goes non-positive underground.
def find_cave_range(node):
    if isinstance(node, dict):
        if node.get("type") == "minecraft:range_choice" and "caves/entrances" in json.dumps(node):
            return node
        for v in node.values():
            r = find_cave_range(v)
            if r is not None:
                return r
    elif isinstance(node, list):
        for v in node:
            r = find_cave_range(v)
            if r is not None:
                return r
    return None

cave_range = find_cave_range(final_density)
assert cave_range is not None, "cave range_choice not found in final_density"
out.append("pub static CAVE_RANGE: DensityNode = " + emit(cave_range) + ";")
out.append("")
# beta.6.1: preliminary surface level + aquifer router trees
# (barrier / fluid_level_floodedness / fluid_level_spread / lava).
for key, label in [
    ("preliminary_surface_level", "PRELIMINARY_SURFACE_LEVEL"),
    ("barrier", "AQUIFER_BARRIER"),
    ("fluid_level_floodedness", "AQUIFER_FLOODEDNESS"),
    ("fluid_level_spread", "AQUIFER_SPREAD"),
    ("lava", "AQUIFER_LAVA"),
    ("vein_toggle", "VEIN_TOGGLE"),
    ("vein_ridged", "VEIN_RIDGED"),
    ("vein_gap", "VEIN_GAP"),
]:
    out.append(f"pub static {label}: DensityNode = " + emit(router[key]) + ";")
    out.append("")
out.append("")
for name, tree in named.items():
    out.append(f"pub static NODE_{name.upper()}: DensityNode = " + emit(tree) + ";")
out.append("")
pairs = ", ".join(f'("{n}", &NODE_{n.upper()})' for n in named.keys())
out.append(f"pub static NAMED_NODES: &[(&str, &DensityNode)] = &[{pairs}];")
out.append("")

dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "src", "density_data.rs")
# script lives in Temp; write to project src explicitly
dest = r"C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\density_data.rs"
with open(dest, "w", encoding="utf-8") as f:
    f.write("\n".join(out))
print("wrote", dest, "nodes named:", list(named.keys()))
