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
    return set(re.findall(r'"minecraft:([a-z0-9_/]+)"', src))


def main():
    existing = existing_names()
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
        tex = texture_of(model)
        tex_key = None
        if tex:
            tex_key = tex.split(':', 1)[-1]
            if not tex_key.startswith('block/'):
                tex_key = tex_key  # item/... textures stay as-is
            if not tex_key.endswith('.png'):
                tex_key += '.png'
            textures.add(tex_key)
        rows.append({
            'name': block,
            'exists': block in existing,
            'model': model_id,
            'texture': tex_key,
        })
    json.dump(rows, open(OUT, 'w', encoding='utf-8'), indent=1)
    missing = [r for r in rows if not r['exists']]
    print(f'blocks in jar: {len(rows)}')
    print(f'already in block.rs: {len(rows) - len(missing)}')
    print(f'new: {len(missing)}')
    print(f'unique block textures needed: {len(textures)}')
    no_tex = [r['name'] for r in rows if not r['texture']]
    print(f'blocks without a resolved texture: {len(no_tex)} {no_tex[:8]}')
    for family in ['wool', 'carpet', 'bed', 'stairs', 'slab', 'fence', 'leaves', 'log', 'sapling', 'planks']:
        fam = [r for r in rows if family in r['name']]
        print(f'{family}: {len(fam)} (new {sum(1 for r in fam if not r["exists"])})')


if __name__ == '__main__':
    main()
