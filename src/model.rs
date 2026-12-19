//! Block-model resolution (`models/block/*.json` + blockstates) and the
//! hardcoded fallback shapes used when no pack model is available.
//!
//! Coordinates are model units (16 per block). Face order everywhere is
//! Down, Up, North, South, West, East.

use serde_json::Value;

use crate::block::{Block, Face};
use crate::texture::TILE_PATHS;
use std::collections::{HashMap, HashSet};

/// A face direction of a model element, in canonical index order:
/// Down, Up, North, South, West, East.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelDir {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl ModelDir {
    /// Unit normal: x = east, y = up, z = south.
    pub fn normal(self) -> [i32; 3] {
        match self {
            ModelDir::Down => [0, -1, 0],
            ModelDir::Up => [0, 1, 0],
            ModelDir::North => [0, 0, -1],
            ModelDir::South => [0, 0, 1],
            ModelDir::West => [-1, 0, 0],
            ModelDir::East => [1, 0, 0],
        }
    }

    /// Parses a vanilla face/`cullface` name (case-insensitive).
    pub fn from_name(name: &str) -> Option<ModelDir> {
        match name.to_ascii_lowercase().as_str() {
            "down" => Some(ModelDir::Down),
            "up" => Some(ModelDir::Up),
            "north" => Some(ModelDir::North),
            "south" => Some(ModelDir::South),
            "west" => Some(ModelDir::West),
            "east" => Some(ModelDir::East),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            ModelDir::Down => "down",
            ModelDir::Up => "up",
            ModelDir::North => "north",
            ModelDir::South => "south",
            ModelDir::West => "west",
            ModelDir::East => "east",
        }
    }

    const ALL: [ModelDir; 6] = [
        ModelDir::Down,
        ModelDir::Up,
        ModelDir::North,
        ModelDir::South,
        ModelDir::West,
        ModelDir::East,
    ];
}

/// One resolved element face. `texture` is already resolved: no leading
/// `#`, no `minecraft:` namespace, no `.png` suffix (e.g. `"block/dirt"`).
/// It is `""` when the referenced texture variable could not be resolved;
/// the mesher then falls back to the block's own tile.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelFace {
    pub uv: [f32; 4],
    pub texture: String,
    pub tintindex: Option<i32>,
    pub cullface: Option<ModelDir>,
    pub rotation: u16,
}

/// One model box. `faces` follows the Down, Up, North, South, West, East
/// index order; a missing face is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelElement {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub faces: [Option<ModelFace>; 6],
}

/// A block model with parent inheritance and texture variables resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedModel {
    pub elements: Vec<ModelElement>,
}

/// State-aware model table: default model per block plus generated
/// per-state overrides. `states` holds variant-table models for states
/// 1..count (state 0 is `base`); `parts` holds multipart model lists for
/// every state (0 included).
#[derive(Clone, Debug, Default)]
pub struct BlockModelSet {
    pub base: HashMap<Block, ResolvedModel>,
    pub states: HashMap<(Block, u8), ResolvedModel>,
    pub parts: HashMap<(Block, u8), Vec<ResolvedModel>>,
}

/// Read access to resolved models used by the mesher. Implemented for a
/// plain `HashMap<Block, ResolvedModel>` (state-blind) and for
/// [`BlockModelSet`] (state-aware).
pub trait ModelSource {
    fn base_model(&self, block: Block) -> Option<&ResolvedModel>;
    fn state_model(&self, _block: Block, _state: u8) -> Option<&ResolvedModel> {
        None
    }
    fn state_parts(&self, _block: Block, _state: u8) -> Option<&[ResolvedModel]> {
        None
    }
    /// Marks every block that has a base model in `out` (indexed by id).
    fn fill_has_model(&self, out: &mut [bool]) {
        for (i, slot) in out.iter_mut().enumerate() {
            if self.base_model(Block::from_id(i as u16)).is_some() {
                *slot = true;
            }
        }
    }
}

impl ModelSource for HashMap<Block, ResolvedModel> {
    fn base_model(&self, block: Block) -> Option<&ResolvedModel> {
        self.get(&block)
    }
    fn fill_has_model(&self, out: &mut [bool]) {
        for b in self.keys() {
            if let Some(slot) = out.get_mut(b.id() as usize) {
                *slot = true;
            }
        }
    }
}

impl ModelSource for BlockModelSet {
    fn base_model(&self, block: Block) -> Option<&ResolvedModel> {
        self.base.get(&block)
    }
    fn state_model(&self, block: Block, state: u8) -> Option<&ResolvedModel> {
        self.states.get(&(block, state))
    }
    fn state_parts(&self, block: Block, state: u8) -> Option<&[ResolvedModel]> {
        self.parts.get(&(block, state)).map(|v| v.as_slice())
    }
    fn fill_has_model(&self, out: &mut [bool]) {
        for b in self.base.keys() {
            if let Some(slot) = out.get_mut(b.id() as usize) {
                *slot = true;
            }
        }
    }
}

/// Strips a resource-location namespace (`minecraft:block/x` -> `block/x`),
/// lowercases, and strips a trailing `.json`/`.png` suffix.
fn normalize_ref_path(raw: &str) -> String {
    let after_ns = match raw.find(':') {
        Some(idx) => &raw[idx + 1..],
        None => raw,
    };
    let lowered = after_ns.trim().trim_start_matches('/').to_lowercase();
    let lowered = lowered
        .strip_suffix(".json")
        .or_else(|| lowered.strip_suffix(".png"))
        .unwrap_or(&lowered)
        .to_string();
    lowered
}

/// Unwraps a texture value: plain string, or object form
/// `{"texture": "..."}` / `{"sprite": "..."}` (the 26.4 zip uses the
/// object form, e.g. for glass).
fn texture_value_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Object(obj) => obj
            .get("texture")
            .or_else(|| obj.get("sprite"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        _ => None,
    }
}

/// Resolves a face texture reference through the merged texture variables.
/// `#var` chains are followed (with cycle protection); an unresolvable
/// variable yields `""`. Non-`#` values are used as-is modulo namespace
/// stripping.
fn resolve_texture(raw: &str, vars: &HashMap<String, String>) -> String {
    if let Some(first) = raw.strip_prefix('#') {
        let mut var = first.to_lowercase();
        let mut seen: HashSet<String> = HashSet::new();
        loop {
            if !seen.insert(var.clone()) {
                return String::new();
            }
            match vars.get(&var) {
                None => return String::new(),
                Some(value) => match value.strip_prefix('#') {
                    Some(next) => var = next.to_lowercase(),
                    None => return normalize_ref_path(value),
                },
            }
        }
    } else {
        normalize_ref_path(raw)
    }
}

/// Rounds a face rotation to the nearest multiple of 90 degrees, in
/// {0, 90, 180, 270} (ties round away from zero, so 45 -> 90).
fn normalize_rotation(degrees: f64) -> u16 {
    if !degrees.is_finite() {
        return 0;
    }
    let quarter = (degrees / 90.0).round() as i64;
    ((((quarter * 90) % 360) + 360) % 360) as u16
}

fn parse_vec3(value: Option<&Value>, default: [f32; 3]) -> [f32; 3] {
    let arr = match value.and_then(|v| v.as_array()) {
        Some(a) if a.len() >= 3 => a,
        _ => return default,
    };
    let mut out = default;
    for (i, component) in arr[..3].iter().enumerate() {
        match component.as_f64() {
            Some(n) => out[i] = n as f32,
            None => return default,
        }
    }
    out
}

/// Default UV when a face carries no `uv`: the element bounds projected
/// onto the face plane, following the vanilla auto-UV convention —
/// up/down use the x/z extents; north/south use x and the inverted y
/// range (`16 - to.y .. 16 - from.y`); east/west use z and the inverted
/// y range. A full 0-16 cube therefore yields `[0, 0, 16, 16]` on every
/// face.
fn default_uv(from: [f32; 3], to: [f32; 3], dir: ModelDir) -> [f32; 4] {
    match dir {
        ModelDir::Down | ModelDir::Up => [from[0], from[2], to[0], to[2]],
        ModelDir::North | ModelDir::South => {
            [from[0], 16.0 - to[1], to[0], 16.0 - from[1]]
        }
        ModelDir::West | ModelDir::East => {
            [from[2], 16.0 - to[1], to[2], 16.0 - from[1]]
        }
    }
}

fn parse_face(
    dir: ModelDir,
    value: &Value,
    from: [f32; 3],
    to: [f32; 3],
    vars: &HashMap<String, String>,
) -> Option<ModelFace> {
    let obj = value.as_object()?;
    let raw_texture = obj
        .get("texture")
        .and_then(texture_value_string)
        .unwrap_or_default();
    let texture = resolve_texture(&raw_texture, vars);
    let uv = match obj.get("uv").and_then(|v| v.as_array()) {
        Some(arr) if arr.len() >= 4 => {
            let mut parsed = [0.0f32; 4];
            let mut ok = true;
            for (i, component) in arr[..4].iter().enumerate() {
                match component.as_f64() {
                    Some(n) => parsed[i] = n as f32,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                parsed
            } else {
                default_uv(from, to, dir)
            }
        }
        _ => default_uv(from, to, dir),
    };
    Some(ModelFace {
        uv,
        texture,
        tintindex: obj
            .get("tintindex")
            .and_then(|v| v.as_i64())
            .map(|n| n as i32),
        cullface: obj
            .get("cullface")
            .and_then(|v| v.as_str())
            .and_then(ModelDir::from_name),
        rotation: obj
            .get("rotation")
            .and_then(|v| v.as_f64())
            .map(normalize_rotation)
            .unwrap_or(0),
    })
}

fn parse_element(value: &Value, vars: &HashMap<String, String>) -> Option<ModelElement> {
    let obj = value.as_object()?;
    let from = parse_vec3(obj.get("from"), [0.0, 0.0, 0.0]);
    let to = parse_vec3(obj.get("to"), [16.0, 16.0, 16.0]);
    let mut faces: [Option<ModelFace>; 6] = std::array::from_fn(|_| None);
    if let Some(face_obj) = obj.get("faces").and_then(|v| v.as_object()) {
        for (idx, dir) in ModelDir::ALL.iter().enumerate() {
            if let Some(face_value) = face_obj.get(dir.name()) {
                faces[idx] = parse_face(*dir, face_value, from, to, vars);
            }
        }
    }
    Some(ModelElement { from, to, faces })
}

/// Facing/half/open properties encoded by a `Block` variant (beta.5.6),
/// for matching blockstate variant keys. Facing comes from the family
/// helpers or the name's last token; half/open from the name shape.
/// `None` = the block does not encode the property (variant keys for it
/// then match as wildcards).
fn block_variant_props(block: Block) -> (Option<&'static str>, Option<&'static str>, Option<bool>) {
    fn dir_name(v: [i32; 3]) -> Option<&'static str> {
        match v {
            [0, 0, -1] => Some("north"),
            [0, 0, 1] => Some("south"),
            [-1, 0, 0] => Some("west"),
            [1, 0, 0] => Some("east"),
            [0, 1, 0] => Some("up"),
            [0, -1, 0] => Some("down"),
            _ => None,
        }
    }
    let facing = block
        .piston_facing()
        .or_else(|| block.repeater_facing())
        .or_else(|| block.comparator_facing())
        .or_else(|| block.chest_facing())
        .or_else(|| block.bed_facing())
        .and_then(dir_name)
        .or_else(|| match block.name().rsplit('_').next() {
            Some(t @ ("north" | "south" | "east" | "west" | "up" | "down")) => Some(t),
            _ => None,
        });
    let name = block.name();
    let half = if name.ends_with("_top") {
        Some("top")
    } else if name.contains("_lower") {
        Some("lower")
    } else if name.contains("_upper") {
        Some("upper")
    } else if name.ends_with("_slab") || name.ends_with("_trapdoor") {
        Some("bottom")
    } else {
        None
    };
    let open = if name.contains("_open") {
        Some(true)
    } else if name.contains("_door") || name.contains("_trapdoor") {
        Some(false)
    } else {
        None
    };
    (facing, half, open)
}

/// The chosen blockstate variant for `block`: its model key plus the
/// x/y rotation steps (multiples of 90°) to apply to the geometry.
struct VariantPick {
    model: String,
    x_steps: u32,
    y_steps: u32,
}

/// Picks the `variants` entry consistent with the properties `block`
/// encodes (beta.5.6): highest number of matching encoded properties
/// wins, ties go to the lexicographically smallest key (the historical
/// fallback). Properties the block does not encode (`powered`, `type`,
/// `part`, `waterlogged`, …) match as wildcards. A variant value that
/// is a list uses its first entry.
fn pick_block_variant(block: Block, blockstate: &Value) -> Option<VariantPick> {
    let variants = blockstate.get("variants")?.as_object()?;
    if variants.is_empty() {
        return None;
    }
    let (facing, half, open) = block_variant_props(block);
    let mut best: Option<(i32, String, &Value)> = None;
    for (key, value) in variants {
        let mut score = 0i32;
        let mut consistent = true;
        if !key.is_empty() {
            for pair in key.split(',') {
                let Some((k, v)) = pair.split_once('=') else {
                    continue;
                };
                let (encoded, want): (bool, Option<&str>) = match k {
                    "facing" => (facing.is_some(), facing),
                    "half" => (half.is_some(), half),
                    "open" => (
                        open.is_some(),
                        open.map(|b| if b { "true" } else { "false" }),
                    ),
                    _ => (false, None),
                };
                if encoded {
                    if want != Some(v) {
                        consistent = false;
                        break;
                    }
                    score += 1;
                }
            }
        }
        if !consistent {
            continue;
        }
        let better = match &best {
            None => true,
            Some((bs, bk, _)) => score > *bs || (score == *bs && key.as_str() < bk.as_str()),
        };
        if better {
            best = Some((score, key.clone(), value));
        }
    }
    let (_, _, value) = best?;
    let obj = match value {
        Value::Array(entries) => entries.first()?,
        other => other,
    };
    let model_ref = obj.get("model")?.as_str()?;
    let normalized = normalize_ref_path(model_ref);
    if normalized.is_empty() {
        return None;
    }
    let steps = |name: &str| -> u32 {
        let deg = obj.get(name).and_then(|v| v.as_f64()).unwrap_or(0.0);
        (((deg / 90.0).round() as i64).rem_euclid(4)) as u32
    };
    Some(VariantPick {
        model: normalized,
        x_steps: steps("x"),
        y_steps: steps("y"),
    })
}

fn rotate_dir_y(d: ModelDir) -> ModelDir {
    match d {
        ModelDir::North => ModelDir::East,
        ModelDir::East => ModelDir::South,
        ModelDir::South => ModelDir::West,
        ModelDir::West => ModelDir::North,
        ModelDir::Up => ModelDir::Up,
        ModelDir::Down => ModelDir::Down,
    }
}

fn rotate_dir_x(d: ModelDir) -> ModelDir {
    match d {
        ModelDir::North => ModelDir::Up,
        ModelDir::Up => ModelDir::South,
        ModelDir::South => ModelDir::Down,
        ModelDir::Down => ModelDir::North,
        ModelDir::East => ModelDir::East,
        ModelDir::West => ModelDir::West,
    }
}

/// Applies a blockstate variant rotation (90° steps about the block
/// centre, y first then x — vanilla order) to resolved elements:
/// corners rotate, face slots and cullfaces remap. Face UV rects ride
/// along with their faces (the non-uvlock semantics); `uvlock`
/// variants keep world-aligned grain in the jar — the difference is
/// texture grain direction only (accepted for beta.5.6).
fn rotate_elements(elements: &mut [ModelElement], x_steps: u32, y_steps: u32) {
    fn rot_y(el: &mut ModelElement) {
        let (f, t) = (el.from, el.to);
        let nf = [16.0 - f[2], f[1], f[0]];
        let nt = [16.0 - t[2], t[1], t[0]];
        el.from = [
            nf[0].min(nt[0]),
            nf[1].min(nt[1]),
            nf[2].min(nt[2]),
        ];
        el.to = [nf[0].max(nt[0]), nf[1].max(nt[1]), nf[2].max(nt[2])];
        let old = el.faces.clone();
        for (i, dir) in ModelDir::ALL.iter().enumerate() {
            let nd = rotate_dir_y(*dir);
            let nidx = ModelDir::ALL.iter().position(|d| *d == nd).unwrap();
            el.faces[nidx] = old[i].clone();
            if let Some(face) = &mut el.faces[nidx] {
                face.cullface = face.cullface.map(rotate_dir_y);
            }
        }
    }
    fn rot_x(el: &mut ModelElement) {
        let (f, t) = (el.from, el.to);
        let nf = [f[0], 16.0 - f[2], f[1]];
        let nt = [t[0], 16.0 - t[2], t[1]];
        el.from = [
            nf[0].min(nt[0]),
            nf[1].min(nt[1]),
            nf[2].min(nt[2]),
        ];
        el.to = [nf[0].max(nt[0]), nf[1].max(nt[1]), nf[2].max(nt[2])];
        let old = el.faces.clone();
        for (i, dir) in ModelDir::ALL.iter().enumerate() {
            let nd = rotate_dir_x(*dir);
            let nidx = ModelDir::ALL.iter().position(|d| *d == nd).unwrap();
            el.faces[nidx] = old[i].clone();
            if let Some(face) = &mut el.faces[nidx] {
                face.cullface = face.cullface.map(rotate_dir_x);
            }
        }
    }
    for el in elements.iter_mut() {
        for _ in 0..y_steps {
            rot_y(el);
        }
        for _ in 0..x_steps {
            rot_x(el);
        }
    }
}

/// Resolves a blockstate JSON against the pack's model JSONs.
///
/// Returns `None` when there is no blockstate, no `variants`, or the chosen
/// variant has no `model` (or that model and all ancestors are missing).
/// A model that defines no elements (e.g. vanilla water) resolves to
/// `Some` with an empty element list — callers fall back to
/// `fallback_elements` in that case. Parent cycles terminate; a
/// missing/broken parent stops inheritance at the last valid ancestor.
/// Normalizes a blockstate variant key (`half=bottom,facing=east` ->
/// `facing=east,half=bottom`) so keys compare independent of the order
/// the jar lists properties in.
pub fn normalized_variant_key(key: &str) -> String {
    let mut pairs: Vec<(&str, &str)> = key
        .split(',')
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    pairs.sort_unstable();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Steps ("x"/"y" 90-degree multiples) from a variant entry object.
fn variant_entry_steps(obj: &Value, name: &str) -> u32 {
    let deg = obj.get(name).and_then(|v| v.as_f64()).unwrap_or(0.0);
    (((deg / 90.0).round() as i64).rem_euclid(4)) as u32
}

/// Resolves the `variants` entry whose normalized key equals
/// `variant_key` (the generated state table's `a=v,b=v` key), applying
/// its x/y rotation. Returns `None` for multipart blockstates (no
/// `variants` object).
pub fn resolve_block_model_variant(
    blockstate_json: Option<&str>,
    models: &HashMap<String, String>,
    variant_key: &str,
) -> Option<ResolvedModel> {
    let blockstate: Value = serde_json::from_str(blockstate_json?).ok()?;
    let variants = blockstate.get("variants")?.as_object()?;
    let want = normalized_variant_key(variant_key);
    let value = variants
        .iter()
        .find(|(key, _)| normalized_variant_key(key) == want)
        .map(|(_, value)| value)?;
    let obj = match value {
        Value::Array(entries) => entries.first()?,
        other => other,
    };
    let model_ref = obj.get("model")?.as_str()?;
    let normalized = normalize_ref_path(model_ref);
    if normalized.is_empty() {
        return None;
    }
    let x_steps = variant_entry_steps(obj, "x");
    let y_steps = variant_entry_steps(obj, "y");
    resolve_model_ref(&normalized, models, x_steps, y_steps)
}

pub fn resolve_block_model(
    blockstate_json: Option<&str>,
    models: &HashMap<String, String>,
    block: Block,
) -> Option<ResolvedModel> {
    let blockstate: Value = serde_json::from_str(blockstate_json?).ok()?;
    let pick = pick_block_variant(block, &blockstate)?;
    resolve_model_ref(&pick.model, models, pick.x_steps, pick.y_steps)
}

/// Resolves a normalized model reference (`block/oak_stairs`) through its
/// parent chain, then applies the x/y 90-degree rotation steps. Shared by
/// [`resolve_block_model`] (variant picked from the block's encoded
/// properties), [`resolve_block_model_variant`] (variant looked up by state
/// key) and multipart part resolution.
pub fn resolve_model_ref(
    start_key: &str,
    models: &HashMap<String, String>,
    x_steps: u32,
    y_steps: u32,
) -> Option<ResolvedModel> {
    let start_key = start_key.to_string();

    // Follow the parent chain leaf -> root, stopping at a missing/broken
    // model or a cycle.
    let mut chain: Vec<Value> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut current = start_key;
    loop {
        if !visited.insert(current.clone()) {
            break;
        }
        let Some(json_text) = models.get(&current) else {
            break;
        };
        let Ok(value) = serde_json::from_str::<Value>(json_text) else {
            break;
        };
        if !value.is_object() {
            break;
        }
        let parent_raw = value
            .get("parent")
            .and_then(|p| p.as_str())
            .map(|s| s.to_string());
        chain.push(value);
        if chain.len() >= 64 {
            break;
        }
        let Some(parent_raw) = parent_raw else {
            break;
        };
        let parent_key = normalize_ref_path(&parent_raw);
        if parent_key.is_empty() {
            break;
        }
        current = parent_key;
    }
    if chain.is_empty() {
        return None;
    }

    // Merge texture variables root-first so the child wins per variable.
    let mut vars: HashMap<String, String> = HashMap::new();
    for model in chain.iter().rev() {
        if let Some(textures) = model.get("textures").and_then(|v| v.as_object()) {
            for (name, value) in textures {
                if let Some(raw) = texture_value_string(value) {
                    vars.insert(name.to_lowercase(), raw);
                }
            }
        }
    }

    // Elements come from the nearest model (leaf first) that defines a
    // non-empty `elements` array; they replace (never merge with) the
    // parent's, per vanilla semantics.
    let mut elements: Vec<ModelElement> = chain
        .iter()
        .find(|m| {
            m.get("elements")
                .and_then(|v| v.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false)
        })
        .map(|m| {
            m.get("elements")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|e| parse_element(e, &vars)).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    if x_steps > 0 || y_steps > 0 {
        rotate_elements(&mut elements, x_steps, y_steps);
    }

    Some(ResolvedModel { elements })
}

/// Texture path (no `.png`) for an atlas tile via the `TILE_PATHS`
/// inverse lookup; `canonical` is used when the tile slot has no path
/// (yet — e.g. tiles 44-47 before they are filled in).
fn tile_path(tile: u16, canonical: &'static str) -> &'static str {
    match TILE_PATHS.get(tile as usize) {
        Some(&Some(path)) => path.strip_suffix(".png").unwrap_or(path),
        _ => canonical,
    }
}

fn std_face(dir: ModelDir, texture: &str) -> ModelFace {
    ModelFace {
        uv: [0.0, 0.0, 16.0, 16.0],
        texture: texture.to_string(),
        tintindex: None,
        cullface: Some(dir),
        rotation: 0,
    }
}

fn bare_face(_dir: ModelDir, texture: &str) -> ModelFace {
    ModelFace {
        uv: [0.0, 0.0, 16.0, 16.0],
        texture: texture.to_string(),
        tintindex: None,
        cullface: None,
        rotation: 0,
    }
}

/// Full 0-16 cube with per-face textures in Down, Up, North, South, West,
/// East order; every face culls against its own direction.
fn cube_element(textures: [&str; 6]) -> ModelElement {
    let mut faces: [Option<ModelFace>; 6] = std::array::from_fn(|_| None);
    for (idx, dir) in ModelDir::ALL.iter().enumerate() {
        faces[idx] = Some(std_face(*dir, textures[idx]));
    }
    ModelElement {
        from: [0.0, 0.0, 0.0],
        to: [16.0, 16.0, 16.0],
        faces,
    }
}

/// One box with a single texture on every face (v0.22 door/trapdoor/
/// candle fallback shapes); faces cull against their own direction.
fn box_element(from: [f32; 3], to: [f32; 3], texture: &str) -> ModelElement {
    let mut faces: [Option<ModelFace>; 6] = std::array::from_fn(|_| None);
    for (idx, dir) in ModelDir::ALL.iter().enumerate() {
        faces[idx] = Some(std_face(*dir, texture));
    }
    ModelElement { from, to, faces }
}

/// Piston head fallback (v0.28): a 4px plate at the facing edge plus
/// the square arm running back through the cell centre.
fn piston_head_elements(block: Block) -> Vec<ModelElement> {
    let tex = tile_path(block.tile(Face::North), "block/piston_side");
    let (plate_from, plate_to) = match block.piston_facing() {
        Some([0, 0, -1]) => ([0.0, 0.0, 0.0], [16.0, 16.0, 4.0]),
        Some([0, 0, 1]) => ([0.0, 0.0, 12.0], [16.0, 16.0, 16.0]),
        Some([-1, 0, 0]) => ([0.0, 0.0, 0.0], [4.0, 16.0, 16.0]),
        Some([0, 1, 0]) => ([0.0, 12.0, 0.0], [16.0, 16.0, 16.0]),
        Some([0, -1, 0]) => ([0.0, 0.0, 0.0], [16.0, 4.0, 16.0]),
        _ => ([12.0, 0.0, 0.0], [16.0, 16.0, 16.0]),
    };
    let (arm_from, arm_to) = match block.piston_facing() {
        Some([0, 0, -1]) | Some([0, 0, 1]) => ([6.0, 6.0, 0.0], [10.0, 10.0, 16.0]),
        Some([-1, 0, 0]) | Some([1, 0, 0]) => ([0.0, 6.0, 6.0], [16.0, 10.0, 10.0]),
        _ => ([6.0, 0.0, 6.0], [10.0, 16.0, 10.0]),
    };
    vec![
        box_element(plate_from, plate_to, tex),
        box_element(arm_from, arm_to, tex),
    ]
}

/// Water surface shape (vanilla): 14/16 height when the cell above is
/// exposed (air), full height when covered by another fluid/block.
/// The mesher's model-less fallback uses this; pack water models with
/// their own elements still win when present.
pub fn water_fallback_elements(exposed: bool) -> Vec<ModelElement> {
    let tex = tile_path(10, "block/water_still");
    let mut el = box_element(
        [0.0, 0.0, 0.0],
        [16.0, if exposed { 14.0 } else { 16.0 }, 16.0],
        tex,
    );
    // Vanilla liquid top face carries no cullface (never culled by the
    // block above); keep the std_face cullfaces on the sides/bottom.
    if let Some(top) = &mut el.faces[1] {
        top.cullface = None;
    }
    vec![el]
}

/// Lava surface shape (vanilla fluid, beta.6.1): same 14/16 exposed
/// shape as water, lava tile.
pub fn lava_fallback_elements(exposed: bool) -> Vec<ModelElement> {
    let tex = tile_path(223, "block/lava_still");
    let mut el = box_element(
        [0.0, 0.0, 0.0],
        [16.0, if exposed { 14.0 } else { 16.0 }, 16.0],
        tex,
    );
    if let Some(top) = &mut el.faces[1] {
        top.cullface = None;
    }
    vec![el]
}

/// Slab fallback (vanilla `block/slab` template): bottom half
/// `[0,0,0]-[16,8,16]` or top half `[0,8,0]-[16,16,16]`; side faces show
/// the texture half that maps to the slab band (no vertical stretch).
fn slab_element(block: Block, top: bool) -> ModelElement {
    let tex = tile_path(block.tile(Face::North), "");
    let (from, to, side_uv) = if top {
        ([0.0, 8.0, 0.0], [16.0, 16.0, 16.0], [0.0, 0.0, 16.0, 8.0])
    } else {
        ([0.0, 0.0, 0.0], [16.0, 8.0, 16.0], [0.0, 8.0, 16.0, 16.0])
    };
    let mut el = box_element(from, to, tex);
    // Face order Down, Up, North, South, West, East.
    for idx in [2usize, 3, 4, 5] {
        if let Some(face) = &mut el.faces[idx] {
            face.uv = side_uv;
        }
    }
    el
}

/// Stairs fallback (vanilla `block/stairs` template, straight shape):
/// bottom slab plus a tall half toward the variant's direction (our
/// variant names encode the ascend direction: `OakStairsEast` has its
/// tall half on the east side). Corner shapes are not modelled (the
/// palette has no corner variants).
fn stairs_elements(block: Block) -> Vec<ModelElement> {
    let tex = tile_path(block.tile(Face::North), "");
    let upper = match block {
        Block::OakStairsNorth | Block::CobbleStairsNorth | Block::JungleStairsNorth => {
            box_element([0.0, 8.0, 0.0], [16.0, 16.0, 8.0], tex)
        }
        Block::OakStairsSouth | Block::CobbleStairsSouth | Block::JungleStairsSouth => {
            box_element([0.0, 8.0, 8.0], [16.0, 16.0, 16.0], tex)
        }
        Block::OakStairsWest | Block::CobbleStairsWest | Block::JungleStairsWest => {
            box_element([0.0, 8.0, 0.0], [8.0, 16.0, 16.0], tex)
        }
        _ => box_element([8.0, 8.0, 0.0], [16.0, 16.0, 16.0], tex),
    };
    vec![slab_element(block, false), upper]
}

/// Fence fallback (vanilla `block/fence_post` + `block/fence_side`):
/// centre post `[6,0,6]-[10,16,10]` plus two bars per direction; the
/// mesher's fence-connection rule emits an arm only toward a fence-like
/// or opaque neighbour. Long faces carry the vanilla sub-rect UVs so
/// the wood grain is not stretched over the thin bars.
fn fence_elements(block: Block) -> Vec<ModelElement> {
    let tex = tile_path(block.tile(Face::North), "");
    let mut els = vec![box_element([6.0, 0.0, 6.0], [10.0, 16.0, 10.0], tex)];
    // (from, to) per bar: north pair, south pair, east pair, west pair.
    let bars: [([f32; 3], [f32; 3]); 8] = [
        ([7.0, 12.0, 0.0], [9.0, 15.0, 9.0]),
        ([7.0, 6.0, 0.0], [9.0, 9.0, 9.0]),
        ([7.0, 12.0, 7.0], [9.0, 15.0, 16.0]),
        ([7.0, 6.0, 7.0], [9.0, 9.0, 16.0]),
        ([0.0, 12.0, 7.0], [9.0, 15.0, 9.0]),
        ([0.0, 6.0, 7.0], [9.0, 9.0, 9.0]),
        ([7.0, 12.0, 7.0], [16.0, 15.0, 9.0]),
        ([7.0, 6.0, 7.0], [16.0, 9.0, 9.0]),
    ];
    for (i, (from, to)) in bars.iter().enumerate() {
        let mut el = box_element(*from, *to, tex);
        // Vanilla fence_side rects: top bar y 1..4, lower bar y 7..10
        // along the bar's long faces; end cap + top/bottom [7,0,9,9].
        let (long_a, long_b, cap): ([f32; 4], [f32; 4], [f32; 4]) = if i % 2 == 0 {
            ([0.0, 1.0, 9.0, 4.0], [0.0, 1.0, 9.0, 4.0], [7.0, 1.0, 9.0, 4.0])
        } else {
            ([0.0, 7.0, 9.0, 10.0], [0.0, 7.0, 9.0, 10.0], [7.0, 7.0, 9.0, 10.0])
        };
        let _ = long_b;
        let topbottom = [7.0, 0.0, 9.0, 9.0];
        // Face order Down, Up, North, South, West, East.
        let rects: [[f32; 4]; 6] = match i / 2 {
            0 => [topbottom, topbottom, cap, long_a, long_a, long_a], // north arm
            1 => [topbottom, topbottom, long_a, cap, long_a, long_a], // south arm
            2 => [topbottom, topbottom, long_a, long_a, cap, long_a], // east arm
            _ => [topbottom, topbottom, long_a, long_a, long_a, cap], // west arm
        };
        for (idx, rect) in rects.iter().enumerate() {
            if let Some(face) = &mut el.faces[idx] {
                face.uv = *rect;
            }
        }
        els.push(el);
    }
    els
}

/// Wall fallback (vanilla `template_wall_post` + `template_wall_side`):
/// post `[4,0,4]-[12,16,12]` plus one tall arm per direction to the cell
/// edge; same mesher connection rule as fences.
fn wall_elements(block: Block) -> Vec<ModelElement> {
    let tex = tile_path(block.tile(Face::North), "");
    vec![
        box_element([4.0, 0.0, 4.0], [12.0, 16.0, 12.0], tex),
        box_element([5.0, 0.0, 0.0], [11.0, 14.0, 8.0], tex),
        box_element([5.0, 0.0, 8.0], [11.0, 14.0, 16.0], tex),
        box_element([0.0, 0.0, 5.0], [8.0, 14.0, 11.0], tex),
        box_element([8.0, 0.0, 5.0], [16.0, 14.0, 11.0], tex),
    ]
}

/// Hardcoded fallback shapes (dimensions/textures/tints from the v0.7
/// research table) used when no pack model resolves for `block`.
/// Face textures are the atlas tile paths for the block's faces (via the
/// `TILE_PATHS` inverse where a path exists, else the canonical research
/// path), resolved without namespace/extension like pack textures.
pub fn fallback_elements(block: Block) -> Vec<ModelElement> {
    match block {
        Block::Air => Vec::new(),
        Block::Grass => {
            // Single bottom_top cube; the 2-element overlay shell of the
            // pack model is pack-path only (composited into tile 1).
            let mut el = cube_element([
                tile_path(block.tile(Face::Bottom), "block/dirt"),
                tile_path(block.tile(Face::Top), "block/grass_block_top"),
                tile_path(block.tile(Face::North), "block/grass_block_side"),
                tile_path(block.tile(Face::South), "block/grass_block_side"),
                tile_path(block.tile(Face::West), "block/grass_block_side"),
                tile_path(block.tile(Face::East), "block/grass_block_side"),
            ]);
            if let Some(top) = &mut el.faces[1] {
                top.tintindex = Some(0);
            }
            vec![el]
        }
        Block::SnowyGrass => vec![cube_element([
            tile_path(block.tile(Face::Bottom), "block/dirt"),
            tile_path(block.tile(Face::Top), "block/snow"),
            tile_path(block.tile(Face::North), "block/grass_block_snow"),
            tile_path(block.tile(Face::South), "block/grass_block_snow"),
            tile_path(block.tile(Face::West), "block/grass_block_snow"),
            tile_path(block.tile(Face::East), "block/grass_block_snow"),
        ])],
        Block::Log => vec![cube_element([
            tile_path(block.tile(Face::Bottom), "block/oak_log_top"),
            tile_path(block.tile(Face::Top), "block/oak_log_top"),
            tile_path(block.tile(Face::North), "block/oak_log"),
            tile_path(block.tile(Face::South), "block/oak_log"),
            tile_path(block.tile(Face::West), "block/oak_log"),
            tile_path(block.tile(Face::East), "block/oak_log"),
        ])],
        Block::Leaves => {
            let mut el = cube_element([tile_path(block.tile(Face::North), "block/oak_leaves"); 6]);
            for face in el.faces.iter_mut().flatten() {
                face.tintindex = Some(0);
            }
            vec![el]
        }
        Block::CraftingTable => vec![cube_element([
            tile_path(4, "block/oak_planks"),
            tile_path(block.tile(Face::Top), "block/crafting_table_top"),
            tile_path(block.tile(Face::North), "block/crafting_table_side"),
            tile_path(block.tile(Face::South), "block/crafting_table_side"),
            tile_path(block.tile(Face::West), "block/crafting_table_front"),
            tile_path(block.tile(Face::East), "block/crafting_table_side"),
        ])],
        Block::Sandstone => vec![cube_element([
            tile_path(46, "block/sandstone_bottom"),
            tile_path(45, "block/sandstone_top"),
            tile_path(block.tile(Face::North), "block/sandstone"),
            tile_path(block.tile(Face::South), "block/sandstone"),
            tile_path(block.tile(Face::West), "block/sandstone"),
            tile_path(block.tile(Face::East), "block/sandstone"),
        ])],
        Block::Deepslate => vec![cube_element([
            tile_path(44, "block/deepslate_top"),
            tile_path(44, "block/deepslate_top"),
            tile_path(block.tile(Face::North), "block/deepslate"),
            tile_path(block.tile(Face::South), "block/deepslate"),
            tile_path(block.tile(Face::West), "block/deepslate"),
            tile_path(block.tile(Face::East), "block/deepslate"),
        ])],
        Block::Fire => {
            // beta.5.4: two crossing flame planes (vanilla fire is a
            // 2-plane cross with animated texture; frame 0 here).
            let tex = tile_path(block.tile(Face::North), "block/fire");
            vec![
                ModelElement {
                    from: [7.5, 0.0, 0.0],
                    to: [8.5, 16.0, 16.0],
                    faces: [
                        None,
                        None,
                        None,
                        None,
                        Some(bare_face(ModelDir::West, tex)),
                        Some(bare_face(ModelDir::East, tex)),
                    ],
                },
                ModelElement {
                    from: [0.0, 0.0, 7.5],
                    to: [16.0, 16.0, 8.5],
                    faces: [
                        None,
                        None,
                        Some(bare_face(ModelDir::North, tex)),
                        Some(bare_face(ModelDir::South, tex)),
                        None,
                        None,
                    ],
                },
            ]
        }
        Block::Cactus => {
            // Vanilla el0 shape: full 0-16 box carrying ONLY the Down/Up
            // caps, plus the two side slabs (research §3.8 bounds) whose
            // side faces carry no cullface and are always emitted. The core
            // has no side faces: they would lie coplanar with the arm side
            // faces (z-fighting) and stretch their UVs differently.
            let side = tile_path(block.tile(Face::North), "block/cactus_side");
            let core = ModelElement {
                from: [0.0, 0.0, 0.0],
                to: [16.0, 16.0, 16.0],
                faces: [
                    Some(std_face(ModelDir::Down, tile_path(47, "block/cactus_bottom"))),
                    Some(std_face(ModelDir::Up, tile_path(block.tile(Face::Top), "block/cactus_top"))),
                    None,
                    None,
                    None,
                    None,
                ],
            };
            let arm_ns = ModelElement {
                from: [0.0, 0.0, 1.0],
                to: [16.0, 16.0, 15.0],
                faces: [
                    None,
                    None,
                    Some(bare_face(ModelDir::North, side)),
                    Some(bare_face(ModelDir::South, side)),
                    None,
                    None,
                ],
            };
            let arm_ew = ModelElement {
                from: [1.0, 0.0, 0.0],
                to: [15.0, 16.0, 16.0],
                faces: [
                    None,
                    None,
                    None,
                    None,
                    Some(bare_face(ModelDir::West, side)),
                    Some(bare_face(ModelDir::East, side)),
                ],
            };
            vec![core, arm_ns, arm_ew]
        }
        Block::Water => vec![cube_element([tile_path(block.tile(Face::North), "block/water_still"); 6])],
        // v0.22: door halves are the vanilla [0,0,0]-[3,16,16] slab
        // (door_bottom_left / door_top_left bounds); trapdoors are the
        // 3px horizontal slab at the bottom (or top) of the cell;
        // candles are one small wax box (1-candle count).
        Block::OakDoorLower
        | Block::OakDoorUpper
        | Block::SpruceDoorLower
        | Block::SpruceDoorUpper
        | Block::BirchDoorLower
        | Block::BirchDoorUpper
        | Block::JungleDoorLower
        | Block::JungleDoorUpper => vec![box_element(
            [0.0, 0.0, 0.0],
            [3.0, 16.0, 16.0],
            tile_path(block.tile(Face::North), "block/oak_door_bottom"),
        )],
        Block::OakTrapdoor | Block::SpruceTrapdoor | Block::BirchTrapdoor | Block::JungleTrapdoor => vec![box_element(
            [0.0, 0.0, 0.0],
            [16.0, 3.0, 16.0],
            tile_path(block.tile(Face::North), "block/oak_planks"),
        )],
        Block::OakTrapdoorTop | Block::SpruceTrapdoorTop | Block::BirchTrapdoorTop | Block::JungleTrapdoorTop => {
            vec![box_element(
                [0.0, 13.0, 0.0],
                [16.0, 16.0, 16.0],
                tile_path(block.tile(Face::North), "block/oak_planks"),
            )]
        }
        Block::Candle | Block::WhiteCandle | Block::OrangeCandle | Block::CandleLit
        | Block::WhiteCandleLit | Block::OrangeCandleLit => vec![box_element(
            [7.0, 0.0, 7.0],
            [9.0, 7.0, 9.0],
            tile_path(block.tile(Face::North), "block/white_wool"),
        )],
        // v0.23 open states: door slab swung to the east edge, trapdoor
        // slab stood vertical at its hinge edge (fallback bounds; the
        // pack's *_open models refine this when present).
        Block::OakDoorLowerOpen
        | Block::OakDoorUpperOpen
        | Block::SpruceDoorLowerOpen
        | Block::SpruceDoorUpperOpen
        | Block::BirchDoorLowerOpen
        | Block::BirchDoorUpperOpen => vec![box_element(
            [13.0, 0.0, 0.0],
            [16.0, 16.0, 16.0],
            tile_path(block.tile(Face::North), "block/oak_door_bottom"),
        )],
        Block::OakTrapdoorOpen | Block::SpruceTrapdoorOpen | Block::BirchTrapdoorOpen => {
            vec![box_element(
                [0.0, 0.0, 0.0],
                [16.0, 16.0, 3.0],
                tile_path(block.tile(Face::North), "block/oak_planks"),
            )]
        }
        Block::OakTrapdoorTopOpen | Block::SpruceTrapdoorTopOpen | Block::BirchTrapdoorTopOpen => {
            vec![box_element(
                [0.0, 0.0, 13.0],
                [16.0, 16.0, 16.0],
                tile_path(block.tile(Face::North), "block/oak_planks"),
            )]
        }
        // v0.25 power blocks: lever = base block + tilted handle stub
        // (one box fallback), redstone torch = thin stick, buttons = a
        // small plate (pressed = thinner, sunk into the cell).
        // Lever (v0.35.3): cobblestone base block + handle box. The
        // ±45° handle tilt needs element rotation (unsupported in
        // fallbacks yet), so the handle stays vertical for now.
        Block::Lever | Block::LeverOn => vec![
            box_element(
                [4.0, 0.0, 4.0],
                [12.0, 4.0, 12.0],
                tile_path(12, "block/cobblestone"),
            ),
            box_element(
                [7.0, 4.0, 7.0],
                [9.0, 11.0, 9.0],
                tile_path(block.tile(Face::North), "block/lever"),
            ),
        ],
        Block::RedstoneTorch => vec![box_element(
            [6.0, 0.0, 6.0],
            [10.0, 10.0, 10.0],
            tile_path(block.tile(Face::North), "item/redstone"),
        )],
        Block::StoneButton | Block::WoodenButton => vec![box_element(
            [4.0, 0.0, 6.0],
            [12.0, 3.0, 10.0],
            tile_path(block.tile(Face::North), "block/stone"),
        )],
        Block::StoneButtonPressed | Block::WoodenButtonPressed => vec![box_element(
            [4.0, 0.0, 6.0],
            [12.0, 1.0, 10.0],
            tile_path(block.tile(Face::North), "block/stone"),
        )],
        // v0.26: dust is a flat red smear on the cell floor; plates are
        // 2px slabs (1px when pressed).
        Block::RedstoneDust => {
            // Flat dust patch with the ground-dust texture (not the
            // item icon); bottom face skipped. Connection-aware wire
            // pieces are a later slice (multipart).
            let mut el = box_element(
                [0.0, 0.0, 0.0],
                [16.0, 1.0, 16.0],
                tile_path(block.tile(Face::North), "block/redstone_dust"),
            );
            el.faces[0] = None;
            vec![el]
        }
        Block::StonePressurePlate | Block::WoodenPressurePlate => vec![box_element(
            [1.0, 0.0, 1.0],
            [15.0, 2.0, 15.0],
            tile_path(block.tile(Face::North), "block/stone"),
        )],
        Block::StonePressurePlatePressed | Block::WoodenPressurePlatePressed => {
            vec![box_element(
                [1.0, 0.0, 1.0],
                [15.0, 1.0, 15.0],
                tile_path(block.tile(Face::North), "block/stone"),
            )]
        }
        // v0.28 piston bases: full cube with per-face piston tiles
        // (pack models carry the arm recess; fallback keeps the cube).
        Block::PistonNorth
        | Block::PistonSouth
        | Block::PistonWest
        | Block::PistonEast
        | Block::PistonUp
        | Block::PistonDown
        | Block::StickyPistonNorth
        | Block::StickyPistonSouth
        | Block::StickyPistonWest
        | Block::StickyPistonEast
        | Block::StickyPistonUp
        | Block::StickyPistonDown => vec![cube_element([
            tile_path(block.tile(Face::Bottom), "block/piston_side"),
            tile_path(block.tile(Face::Top), "block/piston_top"),
            tile_path(block.tile(Face::North), "block/piston_side"),
            tile_path(block.tile(Face::South), "block/piston_side"),
            tile_path(block.tile(Face::West), "block/piston_side"),
            tile_path(block.tile(Face::East), "block/piston_side"),
        ])],
        Block::PistonHeadNorth
        | Block::PistonHeadSouth
        | Block::PistonHeadWest
        | Block::PistonHeadEast
        | Block::PistonHeadUp
        | Block::PistonHeadDown => piston_head_elements(block),
        // v0.35 chest: inset base box + lid box (vanilla ChestModel
        // proportions: 14 wide, 1px inset, lid 5/16 at the top). The
        // latch face follows the variant's facing; lid bottom and
        // base top are hidden inside the closed chest.
        Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast | Block::TrappedChestNorth | Block::TrappedChestSouth | Block::TrappedChestWest | Block::TrappedChestEast => {
            let side = tile_path(117, "block/chest_side");
            let top = tile_path(116, "block/chest_top");
            let front_idx = match block {
                Block::ChestNorth | Block::TrappedChestNorth => 2,
                Block::ChestSouth | Block::TrappedChestSouth => 3,
                Block::ChestWest | Block::TrappedChestWest => 4,
                _ => 5,
            };
            let mut texs = [side; 6];
            texs[1] = top;
            let mut base = cube_element(texs);
            base.faces[0] = Some(std_face(ModelDir::Down, side));
            base.faces[front_idx] = Some(std_face(
                ModelDir::ALL[front_idx],
                tile_path(118, "block/chest_front"),
            ));
            base.from = [1.0, 0.0, 1.0];
            base.to = [15.0, 10.0, 15.0];
            let mut lid = cube_element(texs);
            lid.faces[0] = None;
            lid.faces[front_idx] = Some(std_face(
                ModelDir::ALL[front_idx],
                tile_path(119, "block/chest_lid_front"),
            ));
            lid.from = [1.0, 10.0, 1.0];
            lid.to = [15.0, 15.0, 15.0];
            vec![base, lid]
        }
        // v0.29 repeater + v0.35.3 textures: smooth-stone slab with
        // the repeater circuit texture on top (on/off by variant)
        // and a torch-textured emitter post. Post-layout rotation
        // by facing is a later slice.
        Block::RepeaterNorth
        | Block::RepeaterSouth
        | Block::RepeaterWest
        | Block::RepeaterEast
        | Block::RepeaterNorthOn
        | Block::RepeaterSouthOn
        | Block::RepeaterWestOn
        | Block::RepeaterEastOn => {
            let on = block.is_repeater_on();
            let mut slab = box_element(
                [1.0, 0.0, 1.0],
                [15.0, 2.0, 15.0],
                tile_path(142, "block/smooth_stone"),
            );
            slab.faces[1] = Some(std_face(
                ModelDir::Up,
                tile_path(if on { 144 } else { 143 }, "block/repeater"),
            ));
            let post = if on {
                tile_path(126, "block/redstone_torch")
            } else {
                tile_path(127, "block/redstone_torch_off")
            };
            vec![slab, box_element([6.0, 2.0, 6.0], [10.0, 4.0, 10.0], post)]
        }
        // v0.35.2 comparator fallback (pack models win when present):
        // base slab + two output-end posts + input-end post, rotated
        // from the jar's south-facing (output +z) layout by facing.
        block if block.is_comparator() => {
            fn rot(facing: [i32; 3], from: [f32; 3], to: [f32; 3]) -> ([f32; 3], [f32; 3]) {
                let t = |x: f32, z: f32| match facing {
                    [0, 0, -1] => (16.0 - x, 16.0 - z),
                    [1, 0, 0] => (z, 16.0 - x),
                    [-1, 0, 0] => (16.0 - z, x),
                    _ => (x, z),
                };
                let (x0, z0) = t(from[0], from[2]);
                let (x1, z1) = t(to[0], to[2]);
                (
                    [x0.min(x1), from[1], z0.min(z1)],
                    [x0.max(x1), to[1], z0.max(z1)],
                )
            }
            let facing = block.comparator_facing().unwrap_or([0, 0, 1]);
            let el = |from: [f32; 3], to: [f32; 3], tex: &str| {
                let (f, t) = rot(facing, from, to);
                box_element(f, t, tex)
            };
            let post_on = if block.is_comparator_on() {
                tile_path(126, "block/redstone_torch")
            } else {
                tile_path(127, "block/redstone_torch_off")
            };
            let mut slab = el(
                [0.0, 0.0, 0.0],
                [16.0, 2.0, 16.0],
                tile_path(142, "block/smooth_stone"),
            );
            slab.faces[1] = Some(std_face(
                ModelDir::Up,
                tile_path(block.tile(Face::North), "block/comparator"),
            ));
            vec![
                slab,
                el([4.0, 2.0, 11.0], [6.0, 7.0, 13.0], post_on),
                el([10.0, 2.0, 11.0], [12.0, 7.0, 13.0], post_on),
                el([7.0, 2.0, 2.0], [9.0, 5.0, 4.0], tile_path(127, "block/redstone_torch_off")),
            ]
        }
        // Beds (v0.35.4): mattress slab + pillow box on the head
        // cell at its far end. Base layout faces South (head +z);
        // other facings rotate the pillow (mattress is symmetric).
        block if block.is_bed() => {
            let white = matches!(
                block,
                Block::BedWhiteFootNorth
                    | Block::BedWhiteFootSouth
                    | Block::BedWhiteFootWest
                    | Block::BedWhiteFootEast
                    | Block::BedWhiteHeadNorth
                    | Block::BedWhiteHeadSouth
                    | Block::BedWhiteHeadWest
                    | Block::BedWhiteHeadEast
            );
            let mattress = tile_path(if white { 57 } else { 58 }, "block/white_wool");
            let facing = match block.bed_facing().unwrap_or([0, 0, 1]) {
                [0, 0, -1] => "north",
                [1, 0, 0] => "east",
                [-1, 0, 0] => "west",
                _ => "south",
            };
            bed_fallback_elements(mattress, facing, !block.is_bed_foot())
        }
        Block::OakSlab | Block::CobbleSlab | Block::JungleSlab => vec![slab_element(block, false)],
        Block::OakSlabTop | Block::CobbleSlabTop | Block::JungleSlabTop => vec![slab_element(block, true)],
        Block::OakStairsNorth
        | Block::OakStairsSouth
        | Block::OakStairsWest
        | Block::OakStairsEast
        | Block::CobbleStairsNorth
        | Block::CobbleStairsSouth
        | Block::CobbleStairsWest
        | Block::CobbleStairsEast
        | Block::JungleStairsNorth
        | Block::JungleStairsSouth
        | Block::JungleStairsWest
        | Block::JungleStairsEast => stairs_elements(block),
        Block::OakFence | Block::BirchFence | Block::SpruceFence | Block::JungleFence => fence_elements(block),
        Block::CobblestoneWall => wall_elements(block),
        _ => {
            // Full cube_all blocks (dirt, stone, planks, sand, glass,
            // bedrock, cobblestone, ores, TNT...): per-face textures
            // from block.tile(face) in Down/Up/North/South/West/East
            // order (TNT top/bottom, log end grain, pumpkin tops).
            vec![cube_element([
                tile_path(block.tile(Face::Bottom), ""),
                tile_path(block.tile(Face::Top), ""),
                tile_path(block.tile(Face::North), ""),
                tile_path(block.tile(Face::South), ""),
                tile_path(block.tile(Face::West), ""),
                tile_path(block.tile(Face::East), ""),
            ])]
        }
    }
}

/// Bed fallback geometry: mattress slab (y 3..9) on every cell, plus the
/// pillow box at the head cell's far end. `facing` is the direction from
/// foot to head (vanilla FACING: east/north/south/west).
pub fn bed_fallback_elements(mattress: &str, facing: &str, head: bool) -> Vec<ModelElement> {
    let mut els = vec![box_element([0.0, 3.0, 0.0], [16.0, 9.0, 16.0], mattress)];
    if head {
        let (pf, pt) = match facing {
            "north" => ([3.0, 9.0, 1.0], [13.0, 12.0, 5.0]),
            "east" => ([11.0, 9.0, 3.0], [15.0, 12.0, 13.0]),
            "west" => ([1.0, 9.0, 3.0], [5.0, 12.0, 13.0]),
            _ => ([3.0, 9.0, 11.0], [13.0, 12.0, 15.0]),
        };
        els.push(box_element(pf, pt, mattress));
    }
    els
}

/// Fallback model for a cell taking its state byte into account:
/// generated beds read facing/part from their state table; every other
/// block uses the state-blind [`fallback_elements`].
pub fn fallback_elements_state(block: Block, state: u8) -> Vec<ModelElement> {
    if crate::blockstate::stateful_fallback(block) {
        let facing = crate::blockstate::state_prop(block, state, "facing").unwrap_or("east");
        let head = crate::blockstate::state_prop(block, state, "part") == Some("head");
        let tex = tile_path(block.tile(Face::Top), "block/white_wool");
        return bed_fallback_elements(tex, facing, head);
    }
    fallback_elements(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn cube_json(texture_var_or_path: &str) -> String {
        format!(
            r##"{{"textures":{{"all":"{texture_var_or_path}"}},"elements":[{{"from":[0,0,0],"to":[16,16,16],"faces":{{"down":{{"texture":"#all","cullface":"down"}},"up":{{"texture":"#all","cullface":"up"}},"north":{{"texture":"#all","cullface":"north"}},"south":{{"texture":"#all","cullface":"south"}},"west":{{"texture":"#all","cullface":"west"}},"east":{{"texture":"#all","cullface":"east"}}}}}}]}}"##
        )
    }

    #[test]
    fn model_dir_normals_and_from_name() {
        assert_eq!(ModelDir::Down.normal(), [0, -1, 0]);
        assert_eq!(ModelDir::Up.normal(), [0, 1, 0]);
        assert_eq!(ModelDir::North.normal(), [0, 0, -1]);
        assert_eq!(ModelDir::South.normal(), [0, 0, 1]);
        assert_eq!(ModelDir::West.normal(), [-1, 0, 0]);
        assert_eq!(ModelDir::East.normal(), [1, 0, 0]);
        assert_eq!(ModelDir::from_name("down"), Some(ModelDir::Down));
        assert_eq!(ModelDir::from_name("East"), Some(ModelDir::East));
        assert_eq!(ModelDir::from_name("sideways"), None);
    }

    #[test]
    fn blockstate_empty_variant_wins_over_other_keys() {
        let bs = r#"{"variants":{"axis=y":{"model":"minecraft:block/stone"},"":{"model":"minecraft:block/dirt"}}}"#;
        let map = models(&[
            ("block/dirt", &cube_json("minecraft:block/dirt")),
            ("block/stone", &cube_json("minecraft:block/stone")),
        ]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        assert_eq!(resolved.elements.len(), 1);
        assert_eq!(
            resolved.elements[0].faces[2].as_ref().unwrap().texture,
            "block/dirt"
        );
    }

    #[test]
    fn blockstate_without_empty_variant_picks_smallest_key() {
        let bs = r#"{"variants":{"b=1":{"model":"block/stone"},"a=1":{"model":"block/dirt"}}}"#;
        let map = models(&[
            ("block/dirt", &cube_json("minecraft:block/dirt")),
            ("block/stone", &cube_json("minecraft:block/stone")),
        ]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        assert_eq!(
            resolved.elements[0].faces[1].as_ref().unwrap().texture,
            "block/dirt"
        );
    }

    #[test]
    fn facing_variant_and_y_rotation_applied() {
        // beta.5.6: stairs-style blockstate — the east variant carries
        // y=90, rotating the north-authored geometry to face east.
        let model = r##"{"textures":{"all":"minecraft:block/stone"},"elements":[{"from":[0,0,0],"to":[4,16,16],"faces":{"north":{"texture":"#all","uv":[0,0,4,16]},"east":{"texture":"#all","uv":[0,0,4,16]}}}]}"##;
        let bs = r#"{"variants":{"facing=north":{"model":"block/x"},"facing=east":{"model":"block/x","y":90},"facing=south":{"model":"block/x","y":180},"facing=west":{"model":"block/x","y":270}}}"#;
        let map = models(&[("block/x", model)]);
        let east = resolve_block_model(Some(bs), &map, Block::OakStairsEast)
            .expect("east variant resolves");
        let el = &east.elements[0];
        assert_eq!(el.from, [0.0, 0.0, 0.0]);
        assert_eq!(el.to, [16.0, 16.0, 4.0], "west slab rotated to north slab");
        // North face (idx 2) rotated into the East slot (idx 5) carrying
        // a face; the old east face landed in South (idx 3).
        assert!(el.faces[5].is_some(), "rotated north face sits at east");
        assert!(el.faces[3].is_some(), "rotated east face sits at south");
        assert!(el.faces[2].is_none(), "north slot vacated by rotation");
        // North block: unrotated.
        let north = resolve_block_model(Some(bs), &map, Block::OakStairsNorth)
            .expect("north variant resolves");
        assert_eq!(north.elements[0].to, [4.0, 16.0, 16.0]);
    }

    #[test]
    fn x_rotation_faces_piston_up() {
        // beta.5.6: piston_up variant x=90 tips the north plate upward.
        let model = r##"{"textures":{"all":"minecraft:block/stone"},"elements":[{"from":[0,0,0],"to":[16,16,4],"faces":{"north":{"texture":"#all","uv":[0,0,16,16]},"up":{"texture":"#all","uv":[0,0,16,4]}}}]}"##;
        let bs = r#"{"variants":{"facing=north":{"model":"block/x"},"facing=up":{"model":"block/x","x":90}}}"#;
        let map = models(&[("block/x", model)]);
        let up = resolve_block_model(Some(bs), &map, Block::PistonUp)
            .expect("up variant resolves");
        let el = &up.elements[0];
        assert_eq!(el.from, [0.0, 12.0, 0.0]);
        assert_eq!(el.to, [16.0, 16.0, 16.0], "north plate rotated to top plate");
        assert!(el.faces[1].is_some(), "rotated north face sits at up");
    }

    #[test]
    fn parent_inheritance_child_texture_override_wins() {
        let parent = cube_json("minecraft:block/stone");
        let child = r#"{"parent":"block/cube_all","textures":{"all":"minecraft:block/dirt"}}"#;
        let bs = r#"{"variants":{"":{"model":"minecraft:block/custom"}}}"#;
        let map = models(&[("block/cube_all", &parent), ("block/custom", child)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        assert_eq!(resolved.elements.len(), 1, "elements inherited from parent");
        for face in resolved.elements[0].faces.iter().flatten() {
            assert_eq!(face.texture, "block/dirt", "child texture override wins");
        }
    }

    #[test]
    fn parent_cycle_terminates() {
        let a = r##"{"parent":"block/b","textures":{"all":"minecraft:block/dirt"},"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#all"}}}]}"##;
        let b = r#"{"parent":"block/a"}"#;
        let bs = r#"{"variants":{"":{"model":"block/a"}}}"#;
        let map = models(&[("block/a", a), ("block/b", b)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("cycle must terminate");
        assert_eq!(resolved.elements.len(), 1);
        assert_eq!(
            resolved.elements[0].faces[1].as_ref().unwrap().texture,
            "block/dirt"
        );
    }

    #[test]
    fn missing_texture_variable_yields_empty_texture_without_failing() {
        let model = r##"{"textures":{"all":"minecraft:block/dirt"},"elements":[{"faces":{"down":{"texture":"#all"},"north":{"texture":"#missing"}}}]}"##;
        let bs = r#"{"variants":{"":{"model":"block/x"}}}"#;
        let map = models(&[("block/x", model)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("resolve must not fail");
        assert_eq!(resolved.elements[0].faces[0].as_ref().unwrap().texture, "block/dirt");
        assert_eq!(
            resolved.elements[0].faces[2].as_ref().unwrap().texture,
            "",
            "missing #var resolves to empty texture"
        );
        // Element without from/to uses the full-cube defaults.
        assert_eq!(resolved.elements[0].from, [0.0, 0.0, 0.0]);
        assert_eq!(resolved.elements[0].to, [16.0, 16.0, 16.0]);
    }

    #[test]
    fn object_form_texture_values_are_unwrapped() {
        let model = r##"{"textures":{"all":{"texture":"minecraft:block/glass"},"down":{"sprite":"minecraft:block/stone"}},"elements":[{"faces":{"down":{"texture":"#down"},"up":{"texture":"#all"}}}]}"##;
        let bs = r#"{"variants":{"":{"model":"block/x"}}}"#;
        let map = models(&[("block/x", model)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        assert_eq!(
            resolved.elements[0].faces[0].as_ref().unwrap().texture,
            "block/stone",
            "sprite object form"
        );
        assert_eq!(
            resolved.elements[0].faces[1].as_ref().unwrap().texture,
            "block/glass",
            "texture object form"
        );
    }

    #[test]
    fn uv_default_for_full_cube_is_full_rect_on_all_faces() {
        let model = cube_json("minecraft:block/dirt");
        let bs = r#"{"variants":{"":{"model":"block/x"}}}"#;
        let map = models(&[("block/x", &model)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        for face in resolved.elements[0].faces.iter().flatten() {
            assert_eq!(face.uv, [0.0, 0.0, 16.0, 16.0]);
        }
    }

    #[test]
    fn rotation_45_rounds_to_90() {
        let model = r##"{"textures":{"all":"minecraft:block/dirt"},"elements":[{"faces":{"up":{"texture":"#all","rotation":45}}}]}"##;
        let bs = r#"{"variants":{"":{"model":"block/x"}}}"#;
        let map = models(&[("block/x", model)]);
        let resolved = resolve_block_model(Some(bs), &map, Block::Stone).expect("must resolve");
        assert_eq!(resolved.elements[0].faces[1].as_ref().unwrap().rotation, 90);
    }

    #[test]
    fn fallback_cactus_has_three_boxes_with_research_bounds() {
        let els = fallback_elements(Block::Cactus);
        assert_eq!(els.len(), 3);
        // Core is the vanilla el0 full box; only its Down/Up caps exist
        // (core side faces would duplicate the arm sides coplanar).
        assert_eq!(els[0].from, [0.0, 0.0, 0.0]);
        assert_eq!(els[0].to, [16.0, 16.0, 16.0]);
        for face in &els[0].faces[2..] {
            assert!(face.is_none(), "core side faces must be absent (caps only)");
        }
        assert_eq!(els[1].from, [0.0, 0.0, 1.0]);
        assert_eq!(els[1].to, [16.0, 16.0, 15.0]);
        assert_eq!(els[2].from, [1.0, 0.0, 0.0]);
        assert_eq!(els[2].to, [15.0, 16.0, 16.0]);
        // Core top/bottom textures (full 16x16 caps).
        assert_eq!(
            els[0].faces[1].as_ref().unwrap().texture,
            "block/cactus_top"
        );
        assert_eq!(
            els[0].faces[0].as_ref().unwrap().texture,
            "block/cactus_bottom"
        );
        // Arm side faces carry no cullface.
        for face in [&els[1].faces[2], &els[1].faces[3], &els[2].faces[4], &els[2].faces[5]] {
            let f = face.as_ref().expect("arm side face present");
            assert_eq!(f.texture, "block/cactus_side");
            assert_eq!(f.cullface, None, "arm sides have no cullface");
        }
    }

    #[test]
    fn fallback_crafting_table_west_front_down_planks() {
        let els = fallback_elements(Block::CraftingTable);
        assert_eq!(els.len(), 1);
        // Index order: Down, Up, North, South, West, East.
        assert_eq!(
            els[0].faces[4].as_ref().unwrap().texture,
            "block/crafting_table_front",
            "west face is the front"
        );
        assert_eq!(
            els[0].faces[0].as_ref().unwrap().texture,
            "block/oak_planks",
            "down face is planks"
        );
    }

    #[test]
    fn fallback_deepslate_top_differs_from_side() {
        let els = fallback_elements(Block::Deepslate);
        assert_eq!(els.len(), 1);
        let top = &els[0].faces[1].as_ref().unwrap().texture;
        let side = &els[0].faces[2].as_ref().unwrap().texture;
        assert_ne!(top, side);
        assert_eq!(top, "block/deepslate_top");
        assert_eq!(side, "block/deepslate");
    }

    #[test]
    fn fallback_v022_door_trapdoor_candle_shapes() {
        for b in [Block::OakDoorLower, Block::SpruceDoorUpper, Block::BirchDoorLower] {
            let els = fallback_elements(b);
            assert_eq!(els.len(), 1, "{b:?}");
            assert_eq!(els[0].from, [0.0, 0.0, 0.0], "{b:?}");
            assert_eq!(els[0].to, [3.0, 16.0, 16.0], "{b:?}");
        }
        let bottom = fallback_elements(Block::OakTrapdoor);
        assert_eq!(bottom[0].to, [16.0, 3.0, 16.0]);
        let top = fallback_elements(Block::SpruceTrapdoorTop);
        assert_eq!(top[0].from, [0.0, 13.0, 0.0]);
        assert_eq!(top[0].to, [16.0, 16.0, 16.0]);
        let candle = fallback_elements(Block::Candle);
        assert_eq!(candle[0].from, [7.0, 0.0, 7.0]);
        assert_eq!(candle[0].to, [9.0, 7.0, 9.0]);
    }

    #[test]
    fn fallback_bottom_top_and_column_shapes() {
        // Sandstone: bottom_top with its own top/bottom paths.
        let sand = fallback_elements(Block::Sandstone);
        assert_eq!(sand.len(), 1);
        assert_eq!(sand[0].faces[1].as_ref().unwrap().texture, "block/sandstone_top");
        assert_eq!(sand[0].faces[0].as_ref().unwrap().texture, "block/sandstone_bottom");
        assert_eq!(sand[0].faces[2].as_ref().unwrap().texture, "block/sandstone");

        // Grass: single bottom_top cube (2-element overlay is pack-only).
        let grass = fallback_elements(Block::Grass);
        assert_eq!(grass.len(), 1);
        assert_eq!(grass[0].faces[1].as_ref().unwrap().texture, "block/grass_block_top");
        assert_eq!(grass[0].faces[0].as_ref().unwrap().texture, "block/dirt");
        assert_eq!(grass[0].faces[2].as_ref().unwrap().texture, "block/grass_block_side");

        // Snowy grass: single bottom_top cube, snow top tile path.
        let snowy = fallback_elements(Block::SnowyGrass);
        assert_eq!(snowy.len(), 1);
        assert_eq!(snowy[0].faces[1].as_ref().unwrap().texture, "block/snow");
        assert_eq!(snowy[0].faces[0].as_ref().unwrap().texture, "block/dirt");
        assert_eq!(snowy[0].faces[2].as_ref().unwrap().texture, "block/grass_block_snow");

        // Oak log: column with its own end texture.
        let log = fallback_elements(Block::Log);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].faces[1].as_ref().unwrap().texture, "block/oak_log_top");
        assert_eq!(log[0].faces[2].as_ref().unwrap().texture, "block/oak_log");
    }
}
