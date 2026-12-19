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
ITEMS = os.path.join(MC_JAR, 'items')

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


def is_full_cube(model):
    """True when the resolved model has a 0..16 cube element with all six
    faces (the full-block opaque shape heuristic)."""
    if model is None:
        return False
    for el in model.get('elements') or []:
        if (el.get('from') == [0, 0, 0] and el.get('to') == [16, 16, 16]
                and len(el.get('faces', {})) == 6):
            return True
    return False


def synth_bed_table():
    """BedBlock properties (facing/occupied/part) live in the block class,
    not the jar blockstate JSON (the bed model has no elements; geometry is
    rendered by the bed block-entity renderer), so synthesize the 16-state
    domain here. Models stay empty: Rust renders beds from the
    state-driven fallback shape."""
    props = [('facing', ['east', 'north', 'south', 'west']),
             ('occupied', ['false', 'true']),
             ('part', ['foot', 'head'])]
    return {
        'props': props,
        'models': [],
        'state_model': [0xFFFF] * 16,
        'parts': [],
        'state_mask': [],
        'count': 16,
    }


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


def parse_key(key):
    """'facing=east,half=bottom' -> [('facing', 'east'), ('half', 'bottom')]."""
    out = []
    if not key:
        return out
    for pair in key.split(','):
        if '=' in pair:
            a, b = pair.split('=', 1)
            out.append((a, b))
    return out


def when_props(when, acc):
    """Collects {prop: set(values)} from a multipart `when` clause."""
    if not when:
        return
    if isinstance(when, list):
        for w in when:
            when_props(w, acc)
        return
    for k, v in when.items():
        if k == 'OR':
            when_props(v, acc)
            continue
        vals = set(v.split('|')) if isinstance(v, str) else set(map(str, v))
        acc.setdefault(k, set()).update(vals)


def eval_when(when, assign):
    """True when a multipart `when` clause matches a property assignment."""
    if not when:
        return True
    if isinstance(when, list):
        return all(eval_when(w, assign) for w in when)
    for k, v in when.items():
        if k == 'OR':
            if not any(eval_when(sub, assign) for sub in v):
                return False
            continue
        vals = v.split('|') if isinstance(v, str) else list(map(str, v))
        if assign.get(k) not in vals:
            return False
    return True


def model_ref(entry):
    """(model, x_steps, y_steps) from a blockstate apply/variant dict."""
    model = entry.get('model', '')
    model = model.split(':', 1)[-1]
    x = int(round(entry.get('x', 0) / 90.0)) % 4
    y = int(round(entry.get('y', 0) / 90.0)) % 4
    return (model, x, y)


def complete_domain(values):
    """Full property domain from the values a multipart `when` mentions.

    Blockstate JSON only spells out the values that select a part, so a
    fence only ever says `north: "true"` and a wall only `north: "low"` /
    `"tall"`. Vanilla's property domains are known: booleans complete to
    false+true, wall sides to none/low/tall and redstone connections to
    none/side/up.
    """
    vals = set(values)
    if vals <= {'true', 'false'}:
        return ['false', 'true']
    if vals <= {'low', 'tall'}:
        return ['low', 'none', 'tall']
    if vals <= {'side', 'up'}:
        return ['none', 'side', 'up']
    return sorted(vals)


def state_table(state):
    """State table for one blockstate JSON, in the runtime encoding.

    Property names are sorted; the state index is a mixed-radix number
    over the property values (also sorted), property 0 least significant.
    Variants blocks map each of the `len(variants)` keys onto one of
    `models` (u16 index, 0xFFFF when a combination is missing). Multipart
    blocks instead carry one u64 bitmask per state over `parts`.
    Returns None when the block has a single state (state byte stays 0)
    or needs more than 255 states.
    """
    variants = state.get('variants')
    if variants is not None:
        props = {}
        for key in variants.keys():
            for a, b in parse_key(key):
                props.setdefault(a, set()).add(b)
        if not props:
            return None
        names = sorted(props)
        domains = [sorted(props[n]) for n in names]
        count = 1
        for dom in domains:
            count *= len(dom)
        if count <= 1 or count > 255:
            return None
        by_key = {}
        for key, value in variants.items():
            entry = value[0] if isinstance(value, list) else value
            if isinstance(entry, dict) and 'model' in entry:
                by_key[tuple(sorted(parse_key(key)))] = model_ref(entry)
        models = []
        model_index = {}
        state_model = []
        for combo in _states(names, domains):
            ref = by_key.get(tuple(zip(names, combo)))
            if ref is None:
                state_model.append(0xFFFF)
                continue
            if ref not in model_index:
                model_index[ref] = len(models)
                models.append(ref)
            state_model.append(model_index[ref])
        return {
            'props': list(zip(names, domains)),
            'models': models,
            'state_model': state_model,
            'parts': [],
            'state_mask': [],
            'count': count,
        }
    multipart = state.get('multipart')
    if not multipart:
        return None
    acc = {}
    for case in multipart:
        when_props(case.get('when'), acc)
    names = sorted(acc)
    if not names:
        # Single state made of the always-applied layers.
        props = []
        domains = []
    else:
        props = [(n, complete_domain(acc[n])) for n in names]
        domains = [dom for _, dom in props]
    count = 1
    for dom in domains:
        count *= len(dom)
    if count > 255:
        return None
    parts = []
    part_index = {}
    state_mask = []
    for combo in _states(names, domains):
        assign = dict(zip(names, combo))
        mask = 0
        for case in multipart:
            if not eval_when(case.get('when'), assign):
                continue
            apply = case.get('apply')
            entries = apply if isinstance(apply, list) else [apply]
            for e in entries:
                if not isinstance(e, dict) or 'model' not in e:
                    continue
                ref = model_ref(e)
                if ref not in part_index:
                    part_index[ref] = len(parts)
                    parts.append(ref)
                mask |= 1 << part_index[ref]
        state_mask.append(mask)
    return {
        'props': props,
        'models': [],
        'state_model': [],
        'parts': parts,
        'state_mask': state_mask,
        'count': count,
    }


def _states(names, domains):
    """Value tuples for state indexes 0..count-1: prop 0 least significant
    (index = sum(value_idx * stride), stride_0 = 1)."""
    count = 1
    for dom in domains:
        count *= len(dom)
    out = []
    for idx in range(count):
        combo = []
        stride = 1
        for dom in domains:
            combo.append(dom[(idx // stride) % len(dom)])
            stride *= len(dom)
        out.append(tuple(combo))
    return out


def emit_state_tables(missing, state_rows):
    """Rust source for GENERATED_STATE_TABLES (one entry per generated block)."""
    lines = []
    lines.append('')
    lines.append('/// A blockstate variant model reference: normalized model name')
    lines.append('/// (no namespace) plus its rotation in 90-degree steps.')
    lines.append('#[derive(Clone, Copy, Debug, PartialEq, Eq)]')
    lines.append('pub struct GenModelRef {')
    lines.append("    pub model: &'static str,")
    lines.append('    pub x: u8,')
    lines.append('    pub y: u8,')
    lines.append('}')
    lines.append('')
    lines.append('/// Per-block state table generated from the jar blockstate: property')
    lines.append('/// domain (sorted names and values; state index is mixed-radix with')
    lines.append('/// prop 0 least significant) and either variant models (state_model')
    lines.append('/// indexes `models`, 0xFFFF = fall back to the block default) or')
    lines.append('/// multipart parts (state_mask bit i selects parts[i]).')
    lines.append('pub struct GenStateTable {')
    lines.append("    pub props: &'static [(&'static str, &'static [&'static str])],")
    lines.append("    pub models: &'static [GenModelRef],")
    lines.append("    pub state_model: &'static [u16],")
    lines.append("    pub parts: &'static [GenModelRef],")
    lines.append("    pub state_mask: &'static [u64],")
    lines.append('    pub state_count: u16,')
    lines.append('}')
    lines.append('')
    lines.append('/// State tables for `Block::Other(n)` (None = single-state block).')
    lines.append('pub static GENERATED_STATE_TABLES: &[Option<GenStateTable>] = &[')
    emitted = 0
    for name, table in zip([r['name'] for r in missing], state_rows):
        if table is None:
            lines.append(f'    None, // {name}')
            continue
        emitted += 1
        props = ', '.join(
            '("%s", &[%s])' % (pn, ', '.join('"%s"' % v for v in vals))
            for pn, vals in table['props']
        )
        models = ', '.join(
            'GenModelRef { model: "%s", x: %d, y: %d }' % ref for ref in table['models']
        )
        parts = ', '.join(
            'GenModelRef { model: "%s", x: %d, y: %d }' % ref for ref in table['parts']
        )
        state_model = ', '.join(
            'u16::MAX' if v == 0xFFFF else str(v) for v in table['state_model']
        )
        state_mask = ', '.join(str(m) for m in table['state_mask'])
        lines.append('    Some(GenStateTable {')
        lines.append(f'        props: &[{props}],')
        lines.append(f'        models: &[{models}],')
        lines.append(f'        state_model: &[{state_model}],')
        lines.append(f'        parts: &[{parts}],')
        lines.append(f'        state_mask: &[{state_mask}],')
        lines.append(f'        state_count: {table["count"]},')
        lines.append(f'    }}), // {name}')
    lines.append('];')
    return lines, emitted


def main():
    existing = existing_names()
    emit = len(sys.argv) > 1 and sys.argv[1] == 'emit'
    tile_paths = read_tile_paths()
    tile_index = {}
    for i, p in enumerate(tile_paths):
        if p is not None and p not in tile_index:
            tile_index[p] = i
    rows = []
    state_by_name = {}
    textures = set()
    for name in sorted(os.listdir(BLOCKSTATES)):
        if not name.endswith('.json'):
            continue
        block = name[:-5]
        with open(os.path.join(BLOCKSTATES, name), encoding='utf-8') as f:
            state = json.load(f)
        state_by_name[block] = state_table(state)
        if state_by_name[block] is None and block.endswith('_bed'):
            state_by_name[block] = synth_bed_table()
        model_id = default_model(state)
        model = load_model(model_id) if model_id else None
        faces = face_textures(model)
        if block.endswith('_bed'):
            # Bed models carry only a particle texture (geometry is a
            # block-entity renderer in vanilla): use the colour wool.
            wool = 'block/%s_wool' % block[:-4]
            faces = {f: wool for f in ['Top', 'Bottom', 'North', 'South', 'East', 'West']}
        for key in faces.values():
            textures.add(normalize_tex(key))
        rows.append({
            'name': block,
            'exists': block in existing,
            'model': model_id,
            'faces': {k: normalize_tex(v) for k, v in faces.items()},
            'item': os.path.exists(os.path.join(ITEMS, block + '.json')) or os.path.exists(os.path.join(MODELS, 'item', block + '.json')),
            'full': is_full_cube(model),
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
    lines.append('')
    lines.append('/// Single 0..16 cube default geometry (from the resolved jar model).')
    lines.append('pub static GENERATED_BLOCK_FULL_CUBE: &[bool] = &[')
    for r in missing:
        lines.append(f'    {"true" if r["full"] else "false"}, // {r["name"]}')
    lines.append('];')
    state_lines, state_emitted = emit_state_tables(
        missing, [state_by_name[r['name']] for r in missing])
    lines.extend(state_lines)
    generated = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\block_data.rs'
    open(generated, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
    print(f'emitted state tables for {state_emitted} generated blocks')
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

