import json, os, re
from collections import Counter

base = r'C:\Users\atale\AppData\Local\Temp\mc-jar\data\minecraft\worldgen'
ns = json.load(open(os.path.join(base, 'noise_settings', 'overworld.json'), encoding='utf-8'))
sr = ns['surface_rule']

# block name -> variant map from block.rs canonical arms
bsrc = open(r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\block.rs', encoding='utf-8').read()
canon = {}
for m in re.finditer(r'Block::(\w+) => "(minecraft:[a-z0-9_]+)"', bsrc):
    canon.setdefault(m.group(2), m.group(1))

def blk(name):
    v = canon.get(name)
    assert v, f'no Block variant for {name}'
    return f'Block::{v}'

def anchor(a):
    if isinstance(a, dict):
        if 'above_bottom' in a:
            return f'Anchor::AboveBottom({a["above_bottom"]})'
        if 'below_top' in a:
            return f'Anchor::BelowTop({a["below_top"]})'
        if 'absolute' in a:
            return f'Anchor::Absolute({a["absolute"]})'
        raise ValueError(f'anchor {a}')
    return f'Anchor::Absolute({a})'

noises_used = Counter()
biomes_used = Counter()

def cond(c):
    t = c['type']
    if t == 'minecraft:biome':
        names = c['biome_is']
        for b in names:
            biomes_used[b] += 1
        lst = ', '.join(f'"{b.removeprefix("minecraft:")}"' for b in names)
        return f'SurfaceCond::Biome(&[{lst}])'
    if t == 'minecraft:noise_threshold':
        noises_used[c['noise']] += 1
        return (f'SurfaceCond::NoiseThreshold {{ noise: "{c["noise"].split("/")[-1]}", '
                f'min: {c["min_threshold"]!r}, max: {c["max_threshold"]!r} }}')
    if t == 'minecraft:stone_depth':
        return (f'SurfaceCond::StoneDepth {{ offset: {c["offset"]}, '
                f'add_surface_depth: {str(c["add_surface_depth"]).lower()}, '
                f'secondary_range: {c["secondary_depth_range"]}, '
                f'floor: {str(c["surface_type"] == "floor").lower()} }}')
    if t == 'minecraft:water':
        return (f'SurfaceCond::Water {{ offset: {c["offset"]}, '
                f'multiplier: {c["surface_depth_multiplier"]}, '
                f'add_stone_depth: {str(c["add_stone_depth"]).lower()} }}')
    if t == 'minecraft:y_above':
        return (f'SurfaceCond::YAbove {{ anchor: {anchor(c["anchor"])}, '
                f'multiplier: {c["surface_depth_multiplier"]}, '
                f'add_stone_depth: {str(c["add_stone_depth"]).lower()} }}')
    if t == 'minecraft:steep':
        return 'SurfaceCond::Steep'
    if t == 'minecraft:hole':
        return 'SurfaceCond::Hole'
    if t == 'minecraft:above_preliminary_surface':
        return 'SurfaceCond::AbovePreliminarySurface'
    if t == 'minecraft:temperature':
        return 'SurfaceCond::Temperature'
    if t == 'minecraft:vertical_gradient':
        return (f'SurfaceCond::VerticalGradient {{ random_name: "{c["random_name"]}", '
                f'true_below: {anchor(c["true_at_and_below"])}, '
                f'false_above: {anchor(c["false_at_and_above"])} }}')
    if t == 'minecraft:not':
        return f'SurfaceCond::Not(&{cond(c["invert"])})'
    raise ValueError(f'cond {t}')

def rule(n):
    t = n['type']
    if t == 'minecraft:sequence':
        items = ', '.join(rule(r) for r in n['sequence'])
        return f'SurfaceNode::Sequence(&[{items}])'
    if t == 'minecraft:condition':
        els = rule(n['else_run']) if 'else_run' in n else 'None'
        if els != 'None':
            els = f'Some(&{els})'
        return (f'SurfaceNode::Condition {{ cond: {cond(n["if_true"])}, '
                f'then: &{rule(n["then_run"])}, else_: {els} }}')
    if t == 'minecraft:block':
        return f'SurfaceNode::Block({blk(n["result_state"]["Name"])})'
    if t == 'minecraft:bandlands':
        return 'SurfaceNode::Bandlands'
    raise ValueError(f'rule {t}')

out = []
out.append('// GENERATED from the 1.21.11 jar surface_rule tree by')
out.append('// scripts/gen_surface.py - do not edit by hand.')
out.append('')
out.append('use crate::block::Block;')
out.append('use crate::surface::{Anchor, SurfaceCond, SurfaceNode};')
out.append('')
out.append('pub static SURFACE_RULE: SurfaceNode = ' + rule(sr) + ';')
out.append('')
dest = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\surface_data.rs'
open(dest, 'w', encoding='utf-8').write('\n'.join(out))
print('wrote', dest)
print('noises used:', dict(noises_used))
print('biomes sample:', list(biomes_used)[:8], '... total', len(biomes_used))
