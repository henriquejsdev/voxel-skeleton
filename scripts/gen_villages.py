"""Generate src/village_data.rs from mc-jar village templates + pools.

Templates: gzip NBTs parsed; palette (Name+Properties) mapped to our
Block variant ids (by canonical name, with fallback table). Blocks are
packed u32: x(7) | z(7)<<7 | y(8)<<14 | id(9)<<22. Jigsaw blocks are
extracted separately (pos, facing, name/target/pool interned, final
block id). Pools: elements (weight, template idx or -1 empty) + fallback.
"""
import json, os, glob, gzip, struct, re, collections

ROOT = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton'
DATA = r'C:\Users\atale\AppData\Local\Temp\mc-jar\data\minecraft'

# --- NBT reader --------------------------------------------------------
class R:
    def __init__(self, b): self.b = b; self.p = 0
    def u8(self): v = self.b[self.p]; self.p += 1; return v
    def i16(self): v = struct.unpack('>h', self.b[self.p:self.p+2])[0]; self.p += 2; return v
    def i32(self): v = struct.unpack('>i', self.b[self.p:self.p+4])[0]; self.p += 4; return v
    def i64(self): v = struct.unpack('>q', self.b[self.p:self.p+8])[0]; self.p += 8; return v
    def f32(self): v = struct.unpack('>f', self.b[self.p:self.p+4])[0]; self.p += 4; return v
    def f64(self): v = struct.unpack('>d', self.b[self.p:self.p+8])[0]; self.p += 8; return v
    def name(self):
        n = struct.unpack('>H', self.b[self.p:self.p+2])[0]; self.p += 2
        s = self.b[self.p:self.p+n].decode('utf-8', 'replace'); self.p += n; return s

def read_tag(r, t):
    if t == 1: return r.u8()
    if t == 2: return r.i16()
    if t == 3: return r.i32()
    if t == 4: return r.i64()
    if t == 5: return r.f32()
    if t == 6: return r.f64()
    if t == 7:
        n = r.i32(); v = r.b[r.p:r.p+n]; r.p += n; return list(v)
    if t == 8: return r.name()
    if t == 9:
        et = r.u8(); n = r.i32()
        return [read_tag(r, et) for _ in range(n)]
    if t == 10:
        out = {}
        while True:
            nt = r.u8()
            if nt == 0: break
            nm = r.name()
            out[nm] = read_tag(r, nt)
        return out
    if t == 11:
        n = r.i32(); return [r.i32() for _ in range(n)]
    if t == 12:
        n = r.i32(); return [r.i64() for _ in range(n)]
    raise ValueError(t)

def read_root(path):
    data = gzip.decompress(open(path, 'rb').read())
    r = R(data)
    t = r.u8(); r.name()
    return read_tag(r, t)

# --- our block variants -------------------------------------------------
src = open(os.path.join(ROOT, 'src', 'block.rs'), encoding='utf-8').read()
enum_m = re.search(r'pub enum Block \{(.*?)\n\}', src, re.S)
variants = re.findall(r'^\s+(\w+),$', enum_m.group(1), re.M)
var_id = {v: i for i, v in enumerate(variants)}
canon = {}
for m in re.finditer(r'((?:Block::\w+\s*(?:\|\s*)?)+)=>\s*"minecraft:([\w/]+)"', src):
    for v in re.findall(r'Block::(\w+)', m.group(1)):
        canon.setdefault('minecraft:' + m.group(2), v)

def by_variant(name):
    return var_id.get(name)

def first_variant_for(canon_name):
    v = canon.get(canon_name)
    return var_id[v] if v else None

FALLBACK = {
    'farmland': 'Dirt', 'dirt_path': 'Dirt', 'lantern': 'Glowstone', 'soul_lantern': 'Glowstone',
    'composter': 'Planks', 'barrel': 'Planks', 'smithing_table': 'Stone', 'lectern': 'Bookshelf',
    'grindstone': 'Stone', 'stonecutter': 'Stone', 'loom': 'Planks', 'cartography_table': 'Planks',
    'fletching_table': 'Planks', 'bell': 'Glowstone', 'campfire': 'Fire', 'soul_campfire': 'Fire',
    'cauldron': 'IronBlock', 'flower_pot': 'Dirt', 'potted_plant': 'Dirt',
    'beehive': 'Planks', 'bee_nest': 'Planks', 'hay_block': 'HayBale',
    'wheat': 'Dirt', 'carrots': 'Dirt', 'potatoes': 'Dirt', 'beetroots': 'Dirt',
    'melon_stem': 'Dirt', 'pumpkin_stem': 'Dirt', 'attached_melon_stem': 'Dirt', 'attached_pumpkin_stem': 'Dirt',
    'sweet_berry_bush': 'Air', 'cobblestone_wall': 'Cobblestone',
    'oak_wall_sign': 'Air', 'spruce_wall_sign': 'Air', 'birch_wall_sign': 'Air', 'jungle_wall_sign': 'Air',
    'acacia_wall_sign': 'Air', 'dark_oak_wall_sign': 'Air', 'oak_sign': 'Air', 'spruce_sign': 'Air',
    'birch_sign': 'Air', 'jungle_sign': 'Air', 'acacia_sign': 'Air', 'dark_oak_sign': 'Air',
    'white_banner': 'Air', 'white_wall_banner': 'Air', 'skeleton_skull': 'Air', 'skeleton_wall_skull': 'Air',
    'zombie_head': 'Air', 'creeper_head': 'Air', 'dragon_head': 'Air',
    'water_cauldron': 'IronBlock', 'lava_cauldron': 'IronBlock', 'powder_snow_cauldron': 'IronBlock',
    'brewing_stand': 'Stone', 'enchanting_table': 'Bookshelf', 'anvil': 'IronBlock',
    'chipped_anvil': 'IronBlock', 'damaged_anvil': 'IronBlock', 'hopper': 'IronBlock',
    'dispenser': 'Stone', 'dropper': 'Stone', 'observer': 'Stone',
    'smooth_stone': 'Stone', 'smooth_stone_slab': 'Stone', 'smooth_stone_stairs': 'CobbleStairsNorth',
    'cobblestone_slab': 'CobbleSlab', 'cobblestone_stairs': 'CobbleStairsNorth',
    'stone_bricks': 'StoneBricks', 'stone_brick_stairs': 'CobbleStairsNorth', 'stone_brick_slab': 'CobbleSlab',
    'mossy_cobblestone': 'Cobblestone', 'mossy_stone_bricks': 'StoneBricks',
    'spruce_stairs': 'OakStairsNorth', 'birch_stairs': 'OakStairsNorth', 'acacia_stairs': 'OakStairsNorth',
    'dark_oak_stairs': 'OakStairsNorth', 'spruce_slab': 'OakSlab', 'birch_slab': 'OakSlab',
    'acacia_slab': 'OakSlab', 'dark_oak_slab': 'OakSlab', 'spruce_slab_top': 'OakSlabTop',
    'crimson_stairs': 'OakStairsNorth', 'warped_stairs': 'OakStairsNorth',
    'crimson_planks': 'Planks', 'warped_planks': 'Planks',
    'crimson_fence': 'OakFence', 'warped_fence': 'OakFence',
    'mushroom_stem': 'Planks', 'red_mushroom_block': 'Planks', 'brown_mushroom_block': 'Planks',
    'chorus_plant': 'Air', 'chorus_flower': 'Air', 'end_stone_bricks': 'Stone',
    'purpur_block': 'Stone', 'purpur_pillar': 'Stone', 'quartz_block': 'Stone', 'quartz_pillar': 'Stone',
    'sea_lantern': 'Glowstone', 'shroomlight': 'Glowstone',
    'waxed_copper_block': 'CopperBlock', 'copper_block': 'CopperBlock',
    'cut_copper': 'CopperBlock', 'exposed_copper': 'CopperBlock',
    'weathered_copper': 'CopperBlock', 'oxidized_copper': 'CopperBlock',
    'torch': 'RedstoneTorch', 'soul_torch': 'RedstoneTorch', 'wall_torch': 'RedstoneTorch', 'soul_wall_torch': 'RedstoneTorch',
    'lever': 'LeverOff',
    'glass_pane': 'Glass', 'snow': 'SnowBlock', 'smooth_sandstone': 'Sandstone',
    'smooth_sandstone_slab': 'CobbleSlab', 'smooth_sandstone_stairs': 'CobbleStairsNorth',
    'cut_sandstone': 'Sandstone', 'sandstone_slab': 'CobbleSlab', 'sandstone_wall': 'CobblestoneWall',
    'acacia_log': 'Log', 'acacia_planks': 'Planks', 'acacia_wood': 'Log',
    'acacia_fence': 'OakFence', 'acacia_door': 'OakDoorLower',
    'stripped_spruce_log': 'Log', 'stripped_spruce_wood': 'Log',
    'short_grass': 'Air', 'tall_grass': 'Air', 'large_fern': 'Air', 'poppy': 'Air',
    'potted_cactus': 'Dirt',
}

unmapped = collections.Counter()

def map_palette(name, props):
    if '[' in name:
        base, _, rest = name.partition('[')
        if not props:
            props = {}
            for kv in rest.rstrip(']').split(','):
                if '=' in kv:
                    k, v = kv.split('=', 1)
                    props[k.strip()] = v.strip()
        name = base
    short = name.replace('minecraft:', '').split('/')[-1]
    props = props or {}
    # stairs with facing
    if short.endswith('_stairs'):
        facing = props.get('facing', 'north').capitalize()
        # wood prefix: oak_stairs -> OakStairs<Dir>
        prefix = short[:-len('_stairs')]
        camel = ''.join(w.capitalize() for w in prefix.split('_'))
        v = f'{camel}Stairs{facing}'
        if v in var_id:
            return var_id[v]
    if short.endswith('_slab'):
        v = ''.join(w.capitalize() for w in short.split('_')).replace('Slab', 'SlabTop' if props.get('half') == 'top' else 'Slab')
        if v in var_id:
            return var_id[v]
    if short.endswith('_door'):
        # our doors: <Wood>DoorLower
        prefix = short[:-len('_door')]
        camel = ''.join(w.capitalize() for w in prefix.split('_'))
        v = f'{camel}DoorLower'
        if v in var_id:
            return var_id[v]
    if short in ('chest',):
        facing = props.get('facing', 'south').capitalize()
        v = f'Chest{facing}'
        if v in var_id:
            return var_id[v]
    if short == 'trapped_chest':
        facing = props.get('facing', 'south').capitalize()
        v = f'TrappedChest{facing}'
        if v in var_id:
            return var_id[v]
    if short.endswith('_bed'):
        facing = props.get('facing', 'south').capitalize()
        part = ('Foot' if props.get('part') == 'foot' else 'Head')
        prefix = short[:-len('_bed')]
        camel = ''.join(w.capitalize() for w in prefix.split('_'))
        for cand in (f'{camel}Bed{part}{facing}', f'Bed{part}{facing}', f'{camel}Bed{facing}', f'BedWhite{part}{facing}'):
            if cand in var_id:
                return var_id[cand]
        if 'BedWhiteFootNorth' in var_id:
            return var_id[f'BedWhite{part}{facing}']
    # canonical exact
    vid = first_variant_for(name)
    if vid is not None:
        return vid
    # fallback table by short name
    fb = FALLBACK.get(short)
    if fb and fb in var_id:
        return var_id[fb]
    # try stripping common suffixes and retry canonical
    for suf in ('_wall_sign', '_sign', '_hanging_sign'):
        if short.endswith(suf):
            vid = first_variant_for('minecraft:' + short[:-len(suf)])
            if vid is not None:
                return vid
    unmapped[short] += 1
    return var_id.get('Stone', 0)

# --- templates ----------------------------------------------------------
struct_dir = os.path.join(DATA, 'structure')
tmpl_paths = sorted(
    glob.glob(os.path.join(struct_dir, 'village', '**', '*.nbt'), recursive=True)
    + glob.glob(os.path.join(struct_dir, 'igloo', '*.nbt'))
    + glob.glob(os.path.join(struct_dir, 'shipwreck', '*.nbt'))
)
# Only templates reachable from village pools (keep all village ones; unused few)
templates = []  # (name, size, blocks_packed, jigsaws)
names_intern = {}
name_list = []
def intern(s):
    if s not in names_intern:
        names_intern[s] = len(name_list)
        name_list.append(s)
    return names_intern[s]

for p in tmpl_paths:
    rel = os.path.relpath(p, os.path.join(DATA, 'structure')).replace(os.sep, '/')[:-4]
    tname = 'minecraft:' + rel
    root = read_root(p)
    if 'palette' not in root:
        # Legacy format (igloo/shipwreck): state is a name string.
        blks = root.get('blocks', [])
        size = root.get('size')
        if size is None:
            mx = max((b['pos'][0] for b in blks), default=0) + 1
            my = max((b['pos'][1] for b in blks), default=0) + 1
            mz = max((b['pos'][2] for b in blks), default=0) + 1
            size = [mx, my, mz]
        packed = []
        for b in blks:
            st = b.get('state')
            nm = st.split('[')[0] if isinstance(st, str) else ''
            if nm in ('', 'minecraft:air', 'minecraft:cave_air', 'minecraft:void_air', 'minecraft:structure_void'):
                pid = var_id['Air']
            elif nm == 'minecraft:structure_block':
                continue
            else:
                pid = map_palette(nm, {})
                # facing props embedded like [facing=north]
                m2 = re.search(r'\[([^\]]*)\]', st)
                if m2 and pid is not None:
                    props = dict(kv.split('=', 1) for kv in m2.group(1).split(',') if '=' in kv)
                    pid = map_palette(nm, props)
            x, y, z = b['pos']
            packed.append((pid << 22) | (y << 14) | (z << 7) | x)
        templates.append((tname, tuple(size), packed, []))
        continue
    size = root['size']
    pal = root['palette']
    pal_ids = []
    for e in pal:
        nm = e['Name']
        if nm in ('minecraft:jigsaw', 'minecraft:structure_block', 'minecraft:structure_void'):
            pal_ids.append(-1)
        elif nm == 'minecraft:air' or nm == 'minecraft:cave_air' or nm == 'minecraft:void_air':
            pal_ids.append(var_id['Air'])
        else:
            pal_ids.append(map_palette(nm, e.get('Properties')))
    packed = []
    jigs = []
    for b in root.get('blocks', []):
        st = pal[ b['state'] ] if b.get('state') is not None else None
        pid = pal_ids[b['state']] if b.get('state') is not None else var_id['Air']
        x, y, z = b['pos']
        nbt = b.get('nbt') if isinstance(b.get('nbt'), dict) else None
        if pid == -1:
            if nbt and 'name' in nbt:
                props = (st or {}).get('Properties') or {}
                facing = props.get('facing', 'north')
                fmap = {'north': 0, 'south': 1, 'west': 2, 'east': 3, 'up': 4, 'down': 5}
                fs_name = nbt.get('final_state', 'minecraft:air')
                fs_id = map_palette(fs_name, {}) if fs_name not in ('minecraft:air', 'minecraft:cave_air') else var_id['Air']
                jigs.append((x, y, z, fmap.get(facing, 0), intern(nbt.get('name', '')),
                             intern(nbt.get('target', '')), intern(nbt.get('pool', '')),
                             1 if nbt.get('joint') == 'rollable' else 0, fs_id))
            continue
        packed.append((pid << 22) | (y << 14) | (z << 7) | x)
    templates.append((tname, tuple(size), packed, jigs))

tmpl_index = {t[0]: i for i, t in enumerate(templates)}
print('templates:', len(templates), 'blocks:', sum(len(t[2]) for t in templates), 'jigsaws:', sum(len(t[3]) for t in templates))
print('unmapped palette names:', dict(unmapped.most_common(30)))

# --- pools ---------------------------------------------------------------
pool_dir = os.path.join(DATA, 'worldgen', 'template_pool', 'village')
pool_paths = sorted(glob.glob(os.path.join(pool_dir, '**', '*.json'), recursive=True))
pools = []  # (name, fallback_name, [(weight, tmpl_idx)])
pool_index = {}
for p in pool_paths:
    rel = os.path.relpath(p, os.path.join(DATA, 'worldgen', 'template_pool')).replace(os.sep, '/')[:-5]
    pname = 'minecraft:' + rel
    d = json.load(open(p, encoding='utf-8'))
    els = []
    for e in d.get('elements', []):
        el = e.get('element', {})
        et = el.get('element_type', '')
        w = int(e.get('weight', 1))
        if et in ('minecraft:single_pool_element', 'minecraft:legacy_single_pool_element'):
            loc = el.get('location', '')
            idx = tmpl_index.get(loc, -1)
            els.append((w, idx))
        else:
            els.append((w, -1))
    pools.append((pname, d.get('fallback', 'minecraft:empty'), els))
    pool_index[pname] = len(pools) - 1
if 'minecraft:empty' not in pool_index:
    pools.append(('minecraft:empty', 'minecraft:empty', []))
    pool_index['minecraft:empty'] = len(pools) - 1

# --- emit ----------------------------------------------------------------
def rust_str(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'

out = []
out.append('// @generated by scripts/gen_villages.py — do not hand-edit.')
out.append('// Village templates/pools transcoded from the mc-jar: blocks packed')
out.append('// u32 = x(7) | z(7)<<7 | y(8)<<14 | our_block_id(9)<<22; jigsaw')
out.append('// facing 0=N 1=S 2=W 3=E (up/down unused by villages).')
out.append('')
out.append('pub struct VillageJigsaw {')
out.append('    pub pos: [u8; 3],')
out.append('    pub facing: u8,')
out.append('    pub name: u16,')
out.append('    pub target: u16,')
out.append('    pub pool: u16,')
out.append('    pub rollable: bool,')
out.append('    pub final_state: u16,')
out.append('}')
out.append('')
out.append('pub struct VillageTemplate {')
out.append('    pub size: [u8; 3],')
out.append('    pub blocks: &\'static [u32],')
out.append('    pub jigsaws: &\'static [VillageJigsaw],')
out.append('}')
out.append('')
out.append('pub static VILLAGE_TEMPLATE_NAMES: &[&str] = &[')
for tname, _s, _p, _j in templates:
    out.append(f'    {rust_str(tname)},')
out.append('];')
out.append('')
out.append('pub fn template_index(name: &str) -> Option<usize> {')
out.append('    VILLAGE_TEMPLATE_NAMES.iter().position(|&n| n == name)')
out.append('}')
out.append('')
out.append('pub static VILLAGE_NAMES: &[&str] = &[')
for n in name_list:
    out.append(f'    {rust_str(n)},')
out.append('];')
out.append('')
out.append('pub static VILLAGE_TEMPLATES: &[VillageTemplate] = &[')
for tname, size, packed, jigs in templates:
    pk = ','.join(str(v) for v in packed)
    out.append(f'    VillageTemplate {{ size: [{size[0]}, {size[1]}, {size[2]}], blocks: &[{pk}], jigsaws: &[')
    for (x, y, z, facing, nm, tg, pl, roll, fs) in jigs:
        out.append(f'        VillageJigsaw {{ pos: [{x}, {y}, {z}], facing: {facing}, name: {nm}, target: {tg}, pool: {pl}, rollable: {str(bool(roll)).lower()}, final_state: {fs} }},')
    out.append('    ] },')
out.append('];')
out.append('')
out.append('pub struct VillagePoolEl { pub weight: u16, pub template: i32 }')
out.append('pub static VILLAGE_POOLS: &[(&str, i32, &[VillagePoolEl])] = &[')
for pname, fb, els in pools:
    fb_idx = pool_index.get(fb, pool_index['minecraft:empty'])
    els_s = ','.join(f'VillagePoolEl {{ weight: {w}, template: {t} }}' for w, t in els)
    out.append(f'    ({rust_str(pname)}, {fb_idx}, &[{els_s}]),')
out.append('];')
out.append('')

dst = os.path.join(ROOT, 'src', 'village_data.rs')
open(dst, 'w', encoding='utf-8', newline='\n').write('\n'.join(out) + '\n')
print('wrote', dst, os.path.getsize(dst), 'bytes; pools:', len(pools))
