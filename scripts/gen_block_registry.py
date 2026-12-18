"""Inventory the 1.21.11 block registry from the client jar.

Reads every blockstate JSON under Temp/mc-jar, resolves its default
variant model through the model parent chain, and collects the texture
each block needs (the first face texture, else particle). Emits
Temp/opencode/block-registry.json (one row per block type) and prints a
summary: total blocks, how many already exist in src/block.rs, and how
many unique block textures the atlas would need.

Run with the Lumi venv python. Read-only with respect to the repository.
"""
import json
import os
import re
import sys

MC_JAR = r'C:\Users\atale\AppData\Local\Temp\mc-jar\assets\minecraft'
OUT = r'C:\Users\atale\AppData\Local\Temp\opencode\block-registry.json'
BLOCK_RS = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\block.rs'

BLOCKSTATES = os.path.join(MC_JAR, 'blockstates')
MODELS = os.path.join(MC_JAR, 'models')

FACE_ORDER = ['north', 'south', 'west', 'east', 'up', 'down', 'particle']


def load_model(model_id, seen=None):
    """Resolved model dict (parent chain merged) or None."""
    seen = seen or set()
    key = model_id.split(':', 1)[1] if ':' in model_id else model_id
    if key in seen:
        return None
    seen.add(key)
    path = os.path.join(MODELS, key + '.json')
    if not os.path.exists(path):
        return None
    with open(path, encoding='utf-8') as f:
        model = json.load(f)
    parent = model.get('parent')
    if parent:
        base = load_model(parent, seen)
        if base:
            merged = dict(base)
            merged.update({k: v for k, v in model.items() if k != 'parent'})
            tex = dict(base.get('textures', {}))
            tex.update(model.get('textures', {}))
            merged['textures'] = tex
            return merged
    return model


def texture_of(model, depth=0):
    """First concrete face texture of a resolved model, else particle."""
    if model is None or depth > 6:
        return None
    textures = model.get('textures', {})
    elements = model.get('elements')
    if elements:
        faces = elements[0].get('faces', {})
        for face in ['north', 'south', 'west', 'east', 'up', 'down']:
            v = faces.get(face, {}).get('texture')
            if v:
                return resolve_texture(textures, v)
    for key in FACE_ORDER:
        v = textures.get(key)
        if v:
            resolved = resolve_texture(textures, v)
            if resolved:
                return resolved
    return None


def resolve_texture(textures, value):
    seen = 0
    while value and value.startswith('#') and seen < 6:
        value = textures.get(value[1:])
        seen += 1
    if not value or value.startswith('#'):
        return None
    return value


def default_model(blockstate):
    """Model id of the default/first variant (handles multipart)."""
    variants = blockstate.get('variants')
    if variants:
        # Prefer an unrotated single model, else the first entry.
        for key, value in variants.items():
            if isinstance(value, list):
                value = value[0]
            if isinstance(value, dict) and 'model' in value:
                if 'x' not in value and 'y' not in value and key in ('', 'normal'):
                    return value['model']
        for value in variants.values():
            if isinstance(value, list):
                value = value[0]
            if isinstance(value, dict) and 'model' in value:
                return value['model']
    multipart = blockstate.get('multipart')
    if multipart:
        for case in multipart:
            apply = case.get('apply')
            if isinstance(apply, list):
                apply = apply[0]
            if isinstance(apply, dict) and 'model' in apply:
                return apply['model']
    return None


def existing_names():
    with open(BLOCK_RS, encoding='utf-8') as f:
        src = f.read()
    return set(re.findall(r'=>\s*"minecraft:([a-z0-9_/]+)"', src))


def face_textures(model):
    """{face: texture key} for our six faces (Top, Bottom, North, South,
    East, West), resolved through the model's texture variables."""
    out = {}
    if model is None:
        return out
    textures = model.get('textures', {})
    elements = model.get('elements') or []
    wanted = [('top', 'Top'), ('down', 'Bottom'), ('north', 'North'),
              ('south', 'South'), ('east', 'East'), ('west', 'West')]
    for jar_face, ours in wanted:
        for el in elements:
            faces = el.get('faces', {})
            if jar_face in faces:
                v = faces[jar_face].get('texture')
                resolved = resolve_texture(textures, v)
                if resolved:
                    out[ours] = resolved
                    break
    # Any face left: fall back to the first resolved face texture.
    fallback = next(iter(out.values()), None)
    if fallback is None:
        fallback = texture_of(model)
    for _, ours in wanted:
        if ours not in out and fallback:
            out[ours] = fallback
    return out


def normalize_tex(tex):
    key = tex.split(':', 1)[-1]
    if not key.endswith('.png'):
        key += '.png'
    return key


def read_tile_paths():
    """Current TILE_PATHS entries in order (None for unused slots)."""
    with open(r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\texture.rs',
              encoding='utf-8') as f:
        src = f.read()
    start = src.index('pub const TILE_PATHS')
    body_start = src.index('[', start) + 1
    end = src.index('];', body_start)
    body = src[body_start:end]
    entries = []
    for m in re.finditer(r'(Some\("([^"]+)"\)|None)\s*,', body):
        entries.append(m.group(2))
    return entries


def main():
    existing = existing_names()
    emit = len(sys.argv) > 1 and sys.argv[1] == 'emit'
    tile_paths = read_tile_paths()
    tile_index = {}
    for i, p in enumerate(tile_paths):
        if p is not None and p not in tile_index:
            tile_index[p] = i
    rows = []
    textures = set()
    for name in sorted(os.listdir(BLOCKSTATES)):
        if not name.endswith('.json'):
            continue
        block = name[:-5]
        with open(os.path.join(BLOCKSTATES, name), encoding='utf-8') as f:
            state = json.load(f)
        model_id = default_model(state)
        model = load_model(model_id) if model_id else None
        faces = face_textures(model)
        for key in faces.values():
            textures.add(normalize_tex(key))
        rows.append({
            'name': block,
            'exists': block in existing,
            'model': model_id,
            'faces': {k: normalize_tex(v) for k, v in faces.items()},
            'item': os.path.exists(os.path.join(MODELS, 'item', block + '.json')),
        })
    json.dump(rows, open(OUT, 'w', encoding='utf-8'), indent=1)
    missing = [r for r in rows if not r['exists']]
    print(f'blocks in jar: {len(rows)}')
    print(f'already in block.rs: {len(rows) - len(missing)}')
    print(f'new: {len(missing)}')
    print(f'unique block textures needed: {len(textures)}')
    no_tex = [r['name'] for r in rows if not r['faces']]
    print(f'blocks without a resolved texture: {len(no_tex)} {no_tex[:8]}')
    print(f'new blocks with an item model: {sum(1 for r in missing if r["item"])}')
    for family in ['wool', 'carpet', 'bed', 'stairs', 'slab', 'fence', 'leaves', 'log', 'sapling', 'planks']:
        fam = [r for r in rows if family in r['name']]
        print(f'{family}: {len(fam)} (new {sum(1 for r in fam if not r["exists"])})')

    if not emit:
        return
    # Assign a tile index to every texture: existing slots first, then
    # append new ones after the current table.
    next_index = len(tile_paths)
    appended = []
    for tex in sorted(textures):
        if tex not in tile_index:
            tile_index[tex] = next_index
            appended.append(tex)
            next_index += 1
    total_slots = 2048
    if next_index > total_slots:
        raise SystemExit(f'atlas too small: {next_index} tiles > {total_slots}')
    face_order = ['Top', 'Bottom', 'North', 'South', 'East', 'West']
    lines = []
    lines.append('// @generated by scripts/gen_block_registry.py - do not hand-edit.')
    lines.append('// Blocks appended after the hand-written registry: canonical')
    lines.append('// 1.21.11 blockstate name, per-face atlas tile (Top, Bottom, North,')
    lines.append('// South, East, West) and whether the block has an item.')
    lines.append('')
    lines.append('/// Canonical name for `Block::Other(n)`.')
    lines.append('pub static GENERATED_BLOCK_NAMES: &[&str] = &[')
    for r in missing:
        lines.append(f'    "minecraft:{r["name"]}",')
    lines.append('];')
    lines.append('')
    lines.append('/// Face tiles for `Block::Other(n)` (Top, Bottom, North, South, East, West).')
    lines.append('pub static GENERATED_BLOCK_TILES: &[[u16; 6]] = &[')
    for r in missing:
        tiles = [tile_index[r['faces'].get(f, 'block/stone.png')] for f in face_order]
        lines.append(f'    [{", ".join(str(t) for t in tiles)}], // {r["name"]}')
    lines.append('];')
    lines.append('')
    lines.append('/// Whether `Block::Other(n)` has an item (item model in the jar).')
    lines.append('pub static GENERATED_BLOCK_HAS_ITEM: &[bool] = &[')
    for r in missing:
        lines.append(f'    {"true" if r["item"] else "false"}, // {r["name"]}')
    lines.append('];')
    generated = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\block_data.rs'
    open(generated, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
    tail = []
    for tex in appended:
        tail.append(f'    Some("{tex}"),')
    for _ in range(total_slots - next_index):
        tail.append('    None,')
    tail_path = r'C:\Users\atale\AppData\Local\Temp\opencode\tile_paths_tail.txt'
    open(tail_path, 'w', encoding='utf-8', newline='\n').write('\n'.join(tail) + '\n')
    print(f'emitted block_data.rs ({len(missing)} blocks) and {len(appended)} new tile paths '
          f'({next_index} of {total_slots} slots used)')


if __name__ == '__main__':
    main()
