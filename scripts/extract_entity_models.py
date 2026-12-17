"""Generate src/entity_model_data.rs from the 1.21.11 client jar.

The Java entity models are code, not assets: this script recovers the exact
official geometry without running the game.

Pipeline (all names below are the 1.21.11 obfuscated ids, verified by hand):

  1. constant-pool reference graph of every class in the client jar;
  2. model classes = classes referencing the cube builder (`hdl`) and
     `PartPose` (`hdi`);
  3. bake class = the one class referencing (almost) all model classes
     (`hdd`, Java's LayerDefinitions: `Map<ModelLayerLocation, LayerDefinition>`);
  4. `hdf` (ModelLayers) maps fields to layer names ("zombie", "zombie_baby", ...);
  5. `hdd` maps each layer to a mesh expression + texture size;
  6. the mesh method (e.g. `gzo.a(hdk, float)` = HumanoidModel.createMesh)
     is parsed from CFR output: part tree, cube boxes with texture offsets,
     mirror, dilation and PartPose offsets.

Decompiled sources are cached under Temp/cfr-models (CFR, one class per run).

Run with the Lumi venv python, from anywhere.
"""
import json
import os
import re
import struct
import subprocess
import sys
import zipfile

JAR = r'C:\Users\atale\AppData\Local\Temp\client-1.21.11.jar'
JAVA = r'C:\Users\atale\AppData\Roaming\.minecraft\runtime\java-runtime-delta\windows-x64\java-runtime-delta\bin\java.exe'
CFR = r'C:\Users\atale\AppData\Local\Temp\cfr.jar'
WORK = r'C:\Users\atale\AppData\Local\Temp\opencode\entity-models'
DECOMPILED = os.path.join(WORK, 'decompiled')
CLASSES = os.path.join(WORK, 'classes')
REFS_CACHE = os.path.join(WORK, 'refs.json')
OUT = r'C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\src\entity_model_data.rs'

# Obfuscated ids, 1.21.11.
CUBE_BUILDER = 'hdl'   # CubeListBuilder
PART_POSE = 'hdi'      # PartPose
PART_DEF = 'hdq'       # PartDefinition
MESH_DEF = 'hdo'       # MeshDefinition
MESH_PART = 'hdg'      # ModelPart
DEFORMATION = 'hdk'    # CubeDeformation
LAYERS = 'hdf'         # ModelLayers
BAKE = 'hdd'           # LayerDefinitions

for d in (WORK, DECOMPILED, CLASSES):
    os.makedirs(d, exist_ok=True)


# ---------------------------------------------------------------------------
# 1. reference graph
# ---------------------------------------------------------------------------

def parse_class_refs(data):
    if data[:4] != b'\xca\xfe\xba\xbe':
        return set()
    count = struct.unpack('>H', data[8:10])[0]
    utf8 = {}
    class_idx = []
    pos = 10
    i = 1
    while i < count:
        tag = data[pos]
        pos += 1
        if tag == 1:
            ln = struct.unpack('>H', data[pos:pos + 2])[0]
            pos += 2
            utf8[i] = data[pos:pos + ln].decode('utf-8', 'replace')
            pos += ln
        elif tag == 7:
            class_idx.append(struct.unpack('>H', data[pos:pos + 2])[0])
            pos += 2
        elif tag in (8, 16, 19, 20):
            pos += 2
        elif tag == 15:
            pos += 3
        elif tag in (3, 4, 9, 10, 11, 12, 17, 18):
            pos += 4
        elif tag in (5, 6):
            pos += 8
            i += 1
        else:
            raise ValueError(f'bad constant tag {tag}')
        i += 1
    return {utf8.get(idx, '') for idx in class_idx}


def load_refs():
    if os.path.exists(REFS_CACHE):
        return json.load(open(REFS_CACHE))
    refs = {}
    with zipfile.ZipFile(JAR) as z:
        for n in z.namelist():
            if n.endswith('.class'):
                refs[n[:-6]] = sorted(parse_class_refs(z.read(n)))
    json.dump(refs, open(REFS_CACHE, 'w'))
    return refs


# ---------------------------------------------------------------------------
# 2. decompilation (cached)
# ---------------------------------------------------------------------------

def decompile(cls):
    """CFR source of `cls` (cached). Returns the source text or None."""
    out = os.path.join(DECOMPILED, cls.replace('$', '_') + '.java')
    if os.path.exists(out):
        return open(out, encoding='utf-8', errors='replace').read()
    with zipfile.ZipFile(JAR) as z:
        name = cls + '.class'
        if name not in z.namelist():
            return None
        raw = z.read(name)
    src = os.path.join(CLASSES, name)
    open(src, 'wb').write(raw)
    subprocess.run(
        [JAVA, '-Xmx1G', '-jar', CFR, src, '--outputdir', DECOMPILED, '--silent', 'true'],
        capture_output=True, timeout=300,
    )
    if not os.path.exists(out):
        return None
    return open(out, encoding='utf-8', errors='replace').read()


def strip_comments(text):
    lines = []
    for line in text.splitlines():
        s = line.strip()
        if s.startswith(('*', '/*', 'import ', '//', 'package ')):
            continue
        lines.append(line)
    return '\n'.join(lines)


# ---------------------------------------------------------------------------
# 3. layer names (hdf) and bake table (hdd)
# ---------------------------------------------------------------------------

def parse_layer_names():
    src = strip_comments(decompile(LAYERS) or '')
    fields = {}
    for m in re.finditer(
            r'public static final h(?:de|vk<hde>) (\w+) = hdf\.([ab])\("([^"]+)"(?:,\s*"([^"]+)")?\);',
            src):
        field, kind, name, layer = m.groups()
        fields[field] = (name, layer or 'main', kind)
    return fields


def split_args(text):
    """Split a Java argument list on top-level commas."""
    args, depth, cur = [], 0, []
    for ch in text:
        if ch in '([{':
            depth += 1
        elif ch in ')]}':
            depth -= 1
        if ch == ',' and depth == 0:
            args.append(''.join(cur).strip())
            cur = []
        else:
            cur.append(ch)
    if ''.join(cur).strip():
        args.append(''.join(cur).strip())
    return args


def parse_statements(src):
    """Join statements (one per `;`) tolerant of nested parens; `src` is a
    method body (no enclosing braces of its own)."""
    stmts, cur, depth = [], [], 0
    for line in src.splitlines():
        for ch in line:
            cur.append(ch)
            if ch in '([{':
                depth += 1
            elif ch in ')]}':
                depth -= 1
            elif ch == ';' and depth == 0:
                stmts.append(''.join(cur[:-1]).strip())
                cur = []
        cur.append('\n')
    return stmts


def method_body(src, pattern):
    """Body text of the first method whose header matches `pattern`."""
    m = re.search(pattern, src, re.S)
    if not m:
        return None
    start = src.index('{', m.start())
    depth = 0
    for i in range(start, len(src)):
        if src[i] == '{':
            depth += 1
        elif src[i] == '}':
            depth -= 1
            if depth == 0:
                return src[start + 1:i]
    return None


def find_call(text, pos):
    """`name(args)` call starting at pos (name = identifier chars)."""
    m = re.match(r'[A-Za-z_$][\w$]*', text[pos:])
    if not m:
        return None
    name = m.group(0)
    p = pos + len(name)
    if p >= len(text) or text[p] != '(':
        return None
    depth = 0
    for q in range(p, len(text)):
        if text[q] == '(':
            depth += 1
        elif text[q] == ')':
            depth -= 1
            if depth == 0:
                return name, text[p + 1:q], q + 1
    return None


def resolve_var(expr, env):
    """Follow simple `$$n` aliases."""
    seen = set()
    while expr in env and expr not in seen:
        seen.add(expr)
        expr = env[expr]
    return expr


def resolve_expr(expr, env):
    """Resolve a leading `$$n` and keep any chained suffix
    (`$$37.a(gzw.b)` -> `<definition of $$37>.a(gzw.b)`)."""
    expr = expr.strip()
    m = re.match(r'(\$\$\w+)(.*)$', expr, re.S)
    if m:
        return resolve_var(m.group(1), env) + m.group(2)
    return expr


def strip_casts(expr):
    expr = expr.strip()
    while expr.startswith('('):
        depth = 0
        end = None
        for i, ch in enumerate(expr):
            if ch == '(':
                depth += 1
            elif ch == ')':
                depth -= 1
                if depth == 0:
                    end = i
                    break
        if end is None:
            break
        expr = expr[end + 1:].strip()
    return expr


def find_mesh(expr):
    """First real factory call in `expr` (skipping casts and the
    LayerDefinition wrapper), with its raw argument list."""
    expr = strip_casts(expr)
    m = re.match(r'([A-Za-z_$][\w$]*)\.([a-z])\(', expr)
    if not m:
        return None, ''
    cls, meth = m.group(1), m.group(2)
    call = find_call(expr, len(cls) + 1)
    args = call[1] if call else ''
    if cls in ('hdm', 'hvk'):
        parts = split_args(args)
        if parts:
            return find_mesh(parts[0])
        return None, ''
    if not re.fullmatch(r'[a-z]{1,3}', cls):
        # a local variable (`$$02.a(...)`): a transform over an already
        # parsed mesh, not a factory
        return None, ''
    return f'{cls}.{meth}', args


def find_texture_size(expr, depth=0):
    """Texture size of the LayerDefinition built by `expr` (following
    static factory methods when the definition is returned by one)."""
    if depth > 6:
        return None
    size = re.search(
        r'hdm\.a\(.*?,\s*(?:\(int\))?(\d+),\s*(?:\(int\))?(\d+)\)', expr, re.S)
    if size:
        return (int(size.group(1)), int(size.group(2)))
    m = re.search(r'([A-Za-z_$][\w$]*)\.([a-z])\(([^()]*)\)', expr)
    if m:
        src = strip_comments(decompile(m.group(1)) or '')
        body = method_body(
            src, r'(?:public|private|protected) static (?:hdm|hvk<hdo>) '
            + re.escape(m.group(2)) + r'\(')
        if body:
            return find_texture_size(body, depth + 1)
    return None


def resolve_definition(expr, depth=0):
    """(mesh_call "cls.method", (tex_w, tex_h), mesh args) for a layer
    definition expression."""
    expr = expr.strip()
    mesh, args = find_mesh(expr)
    return mesh, find_texture_size(expr), args
def parse_bake_table():
    """entity layer -> {mesh_call, tex_w, tex_h} from hdd.a()."""
    src = strip_comments(decompile(BAKE) or '')
    body = method_body(src, r'public static Map<hde, hdm> a\(\)')
    if body is None:
        return {}
    env = {}
    puts = {}
    for stmt in parse_statements(body):
        m = re.match(r'h(?:dm|vk) (\$\$\w+) = (.*)$', stmt, re.S)
        if m:
            env[m.group(1)] = m.group(2).strip()
            continue
        m = re.match(
            r'\$\$\d+\.put\(\(Object\)hdf\.(\w+), \(Object\)(.*)\)$', stmt)
        if m:
            puts[m.group(1)] = m.group(2)
    layers = parse_layer_names()
    table = {}
    for field, var in puts.items():
        if field not in layers:
            continue
        name, layer, kind = layers[field]
        expr = resolve_expr(var, env)
        mesh, size, mesh_args = resolve_definition(expr)
        table[(name, layer)] = {
            'field': field,
            'kind': kind,
            'mesh_call': mesh,
            'mesh_args': mesh_args,
            'texture_size': list(size) if size else None,
            'expr': expr,
        }
    return table


# ---------------------------------------------------------------------------
# 4. mesh parsing
# ---------------------------------------------------------------------------

def eval_number(text, bindings):
    """Evaluate a Java numeric literal/expression with `$$n` bindings.

    Handles the shapes vanilla model code uses: literals with `f` suffix,
    casts, and simple arithmetic over bound constructor parameters
    (`(float)(0.0f + $$1)`)."""
    text = re.sub(r'\((?:float|double|int)\)', '', text)
    text = text.replace('f', '') if re.fullmatch(r'[\d.]+f', text.strip()) else text
    text = re.sub(r'(\d)f\b', r'\1', text)
    for name, value in bindings.items():
        text = text.replace(name, repr(value))
    if not re.fullmatch(r'[\d\s.+\-*/()eE]+', text):
        raise ValueError(text)
    return float(eval(text, {'__builtins__': {}}, {}))


def parse_float(text, bindings=None):
    """Java float/double literal (CFR prints the `f`/`d` suffix and casts)."""
    if bindings:
        return eval_number(text, bindings)
    text = re.sub(r'\((?:float|double|int)\)', '', text).strip()
    if text.endswith(('f', 'F', 'd', 'D')):
        text = text[:-1]
    return float(text)


def parse_pose(text, bindings=None):
    text = text.strip()
    if text == 'hdi.a':
        return (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    m = re.match(r'hdi\.([ab])\((.*)\)$', text, re.S)
    if not m:
        return None
    kind = m.group(1)
    args = split_args(m.group(2))
    vals = []
    for a in args:
        try:
            vals.append(parse_float(a, bindings))
        except (ValueError, SyntaxError):
            return ('expr', vals, a)
    if kind == 'b':
        # PartPose.rotation(rx, ry, rz)
        if len(vals) == 3:
            return (0.0, 0.0, 0.0, vals[0], vals[1], vals[2])
        return None
    if len(vals) == 3:
        return (vals[0], vals[1], vals[2], 0.0, 0.0, 0.0)
    if len(vals) == 6:
        return tuple(vals)
    return None


def parse_cubes(text, bindings=None):
    """Parse `hdl.c().a(u,v).a().a(x,y,z,w,h,d,...)` chains.

    A cube list may hold several boxes, each with its own texture offset
    and mirror flag, so every `addBox` records the current state."""
    text = text.strip()
    m = re.match(r'hdl\.([a-z])\(\)', text)
    if not m:
        return None
    pos = m.end()
    tex = None
    mirror = False
    boxes = []
    while pos < len(text):
        if not text.startswith('.', pos):
            return None
        call = find_call(text, pos + 1)
        if call is None:
            return None
        name, args, pos = call
        args = split_args(args)
        if name != 'a':
            return None
        if len(args) == 0:
            mirror = True
            continue
        # texOffs(u, v): exactly two integer literals
        if (len(args) == 2 and all(re.fullmatch(r'\d+', a) for a in args)
                and not args[0].startswith('"')):
            tex = (int(args[0]), int(args[1]))
            continue
        # addBox([name,] x, y, z, w, h, d [, deform] [, u, v])
        named = args[0].startswith('"')
        coords = args[1:7] if named else args[:6]
        if len(coords) < 6:
            return None
        vals = [parse_float(a, bindings) for a in coords]
        rest = args[7:] if named else args[6:]
        grow = 0.0
        box_tex = tex
        box_mirror = mirror
        if rest:
            if (len(rest) >= 2 and re.fullmatch(r'\d+', rest[-1])
                    and re.fullmatch(r'\d+', rest[-2])):
                box_tex = (int(rest[-2]), int(rest[-1]))
                tex = box_tex
                rest = rest[:-2]
            if rest:
                extra = rest[0].strip()
                if extra in ('true', 'false'):
                    box_mirror = extra == 'true'
                else:
                    dm = re.search(r'\.a\((-?[\d.]+)f?\)', extra)
                    nm = re.search(r'new hdk\((-?[\d.]+)f?\)', extra)
                    if dm:
                        grow = float(dm.group(1))
                    elif nm:
                        grow = float(nm.group(1))
        boxes.append({
            'tex': box_tex,
            'mirror': box_mirror,
            'origin': vals[:3],
            'size': vals[3:],
            'grow': grow,
        })
    return {'boxes': boxes}


def parse_mesh_method(cls, method_name, args_text=''):
    """Parse a mesh factory method into a part tree.

    `args_text` is the call-site argument list (binds `$$n` constructor
    parameters so poses like `0.0f + $$1` evaluate).

    Returns parts: [{name, parent, pose, tex, mirror, boxes}].
    """
    src = strip_comments(decompile(cls) or '')
    calls = split_args(args_text) if args_text else []
    # find the overload by parameter count
    headers = list(re.finditer(
        r'(?:public|protected|private) (?:static )?(?:hdo|hdm) '
        + re.escape(method_name) + r'\((.*?)\) \{', src, re.S))
    chosen = None
    for m in headers:
        if len(split_args(m.group(1))) == len(calls) or not calls:
            chosen = m
            break
    if chosen is None:
        return None
    # body = balanced braces from the opening brace
    start = src.index('{', chosen.start())
    depth = 0
    end = start
    for i in range(start, len(src)):
        if src[i] == '{':
            depth += 1
        elif src[i] == '}':
            depth -= 1
            if depth == 0:
                end = i + 1
                break
    body = src[start + 1:end - 1]

    bindings = {}
    for param, value in zip(split_args(chosen.group(1)), calls):
        pm = re.search(r'(\$\$\w+)$', param.strip())
        if not pm:
            continue
        try:
            bindings[pm.group(1)] = parse_float(value)
        except (ValueError, SyntaxError):
            continue

    parts = []
    part_names = {}
    cube_vars = {}
    for stmt in parse_statements(body):
        stmt = stmt.strip()
        if not stmt:
            continue
        m = re.match(r'hdq (\$\$\w+) = (\$\$\w+)\.a\(\)$', stmt)
        if m:
            part_names[m.group(1)] = part_names.get(m.group(2), 'root')
            continue
        # cube list kept in a variable: `hdl $$2 = hdl.c()...;`
        m = re.match(r'hdl (\$\$\w+) = (.*)$', stmt, re.S)
        if m:
            cube_vars[m.group(1)] = m.group(2)
            continue
        # extension of another mesh factory: `hdo $$1 = Base.a(args);`
        m = re.match(
            r'hdo (\$\$\w+) = ([A-Za-z_$][\w$]*)\.([a-z])\((.*)\)$', stmt, re.S)
        if m:
            mesh_var, cls2, meth2, arg_text = m.groups()
            if (cls2, meth2) != (cls, method_name):
                sub_args = ', '.join(
                    repr(bindings[a]) if a.strip() in bindings else a
                    for a in split_args(arg_text))
                sub = parse_mesh_method(cls2, meth2, sub_args)
                if sub:
                    parts.extend(sub)
            part_names[mesh_var] = 'root'
            continue
        # Part chain: `[hdq $$N = ]$$M.a("name", CUBES, POSE)[.a("name2", ...)]`
        m = re.match(r'(hdq (\$\$\w+) = )?(\$\$\w+)\.a\(', stmt)
        if m:
            child_var = m.group(2)
            parent_name = part_names.get(m.group(3), 'root')
            pos = m.end() - 1
            first = True
            while pos is not None:
                depth = 0
                end = None
                for i in range(pos, len(stmt)):
                    if stmt[i] == '(':
                        depth += 1
                    elif stmt[i] == ')':
                        depth -= 1
                        if depth == 0:
                            end = i
                            break
                if end is None:
                    break
                inner = stmt[pos + 1:end]
                nm = re.match(r'"([^"]+)", (.*)$', inner, re.S)
                if not nm:
                    break
                name = nm.group(1)
                args = split_args(nm.group(2))
                if len(args) >= 2:
                    pose = (parse_pose(args[-1], bindings)
                            if args[-1].strip().startswith('hdi') else None)
                    cube_expr = ', '.join(args[:-1])
                    for var, val in cube_vars.items():
                        cube_expr = cube_expr.replace(var, val)
                    try:
                        cube = parse_cubes(cube_expr, bindings)
                    except Exception as exc:  # noqa: BLE001 - report and keep going
                        print(f'CUBE FAIL {name}: {exc}; stmt={stmt[:220]!r}',
                              file=sys.stderr)
                        cube = None
                    parts.append({
                        'name': name,
                        'parent': parent_name,
                        'pose': pose,
                        'cube': cube,
                    })
                    if first and child_var:
                        part_names[child_var] = name
                    first = False
                pos = end + 1
                if not stmt.startswith('.a(', pos):
                    pos = None
                else:
                    pos += 2
            continue
    return parts


def build_models():
    """Resolve every baked layer into a parsed part tree.

    Returns [(entity, layer, texture_size, parts)] for the layers that
    parse; layers with unparseable meshes are reported and skipped."""
    table = parse_bake_table()
    models = []
    skipped = []
    for (name, layer), info in sorted(table.items()):
        if not info['mesh_call'] or not info['texture_size']:
            skipped.append((name, layer, 'no mesh/size'))
            continue
        cls, meth = info['mesh_call'].split('.')
        parts = parse_mesh_method(cls, meth, info['mesh_args'])
        if not parts:
            skipped.append((name, layer, info['mesh_call']))
            continue
        models.append((name, layer, info['texture_size'], parts))
    return models, skipped


def fmt_f(v):
    if isinstance(v, float) and v.is_integer():
        return f'{v:.1}'
    return f'{v}'


def emit_rust(models, path):
    lines = []
    lines.append('// @generated by scripts/extract_entity_models.py - do not hand-edit.')
    lines.append('// Entity model geometry recovered from the 1.21.11 client jar')
    lines.append('// (LayerDefinitions -> model mesh factories). Coordinates are Java')
    lines.append('// model space: Y grows downward, origins are box min corners.')
    lines.append('')
    lines.append('pub struct EntityBoxDef {')
    lines.append('    pub tex: [u16; 2],')
    lines.append('    pub mirror: bool,')
    lines.append('    pub origin: [f32; 3],')
    lines.append('    pub size: [f32; 3],')
    lines.append('    pub grow: f32,')
    lines.append('}')
    lines.append('')
    lines.append('pub struct EntityPartDef {')
    lines.append('    pub name: &\'static str,')
    lines.append('    pub parent: &\'static str,')
    lines.append('    /// (x, y, z, pitch, yaw, roll) in model px / radians.')
    lines.append('    pub pose: [f32; 6],')
    lines.append('    pub boxes: &\'static [EntityBoxDef],')
    lines.append('}')
    lines.append('')
    lines.append('pub struct EntityModelDef {')
    lines.append('    pub entity: &\'static str,')
    lines.append('    pub layer: &\'static str,')
    lines.append('    pub texture: [u16; 2],')
    lines.append('    pub parts: &\'static [EntityPartDef],')
    lines.append('}')
    lines.append('')
    lines.append('pub static ENTITY_MODEL_DEFS: &[EntityModelDef] = &[')
    for name, layer, tex, parts in models:
        lines.append('    EntityModelDef {')
        lines.append(f'        entity: "{name}",')
        lines.append(f'        layer: "{layer}",')
        lines.append(f'        texture: [{tex[0]}, {tex[1]}],')
        lines.append('        parts: &[')
        for p in parts:
            pose = p['pose']
            if pose is None or (isinstance(pose, tuple) and len(pose) == 3):
                pose = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
            lines.append('            EntityPartDef {')
            lines.append(f'                name: "{p["name"]}",')
            lines.append(f'                parent: "{p["parent"]}",')
            lines.append(
                '                pose: ['
                + ', '.join(fmt_f(float(v)) for v in pose[:3])
                + ', '
                + ', '.join(fmt_f(float(v)) for v in pose[3:6]) + '],')
            boxes = (p['cube'] or {}).get('boxes', [])
            if boxes:
                lines.append('                boxes: &[')
                for b in boxes:
                    uv = b['tex'] or (0, 0)
                    lines.append(
                        '                    EntityBoxDef { tex: [%d, %d], mirror: %s, '
                        'origin: [%s], size: [%s], grow: %s },'
                        % (uv[0], uv[1], str(b['mirror']).lower(),
                           ', '.join(fmt_f(v) for v in b['origin']),
                           ', '.join(fmt_f(v) for v in b['size']),
                           fmt_f(b['grow'])))
                lines.append('                ],')
            else:
                lines.append('                boxes: &[],')
            lines.append('            },')
        lines.append('        ],')
        lines.append('    },')
    lines.append('];')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines) + '\n')


def main():
    refs = load_refs()
    table = parse_bake_table()
    if len(sys.argv) > 1 and sys.argv[1] == 'emit':
        models, skipped = build_models()
        out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(WORK, 'entity_model_data.rs')
        emit_rust(models, out)
        print(f'emitted {len(models)} models to {out} ({len(skipped)} skipped)')
        for s in skipped[:20]:
            print('  skip', s)
        return
    if len(sys.argv) > 1 and sys.argv[1] == 'discover':
        for (name, layer), info in sorted(table.items()):
            print(f'{name:32s} {layer:22s} {info["mesh_call"]} {info["texture_size"]}')
        return
    if len(sys.argv) > 2 and sys.argv[1] == 'mesh':
        cls, method = sys.argv[2].split('.')
        table = parse_bake_table()
        args_text = ''
        for info in table.values():
            if info['mesh_call'] == f'{cls}.{method}':
                args_text = info['mesh_args']
                break
        parts = parse_mesh_method(cls, method, args_text)
        if parts is None:
            print('method not found')
            return
        for p in parts:
            print(p['name'], '<-', p['parent'], 'pose', p['pose'])
            if p['cube']:
                for b in p['cube']['boxes']:
                    print('   tex', b['tex'], 'mirror', b['mirror'], 'box',
                          b['origin'], b['size'], 'grow', b['grow'])
        return
    print('usage: extract_entity_models.py discover | mesh <class.method>')


if __name__ == '__main__':
    main()
