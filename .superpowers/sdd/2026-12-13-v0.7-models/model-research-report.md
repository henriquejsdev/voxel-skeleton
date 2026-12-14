# Block-model research — 25 blocks + 14 items (minecraft-assets-26.4.zip / 1.21.11.jar)

Method: read-only, in-memory `ZipFile` reads only; no asset files copied into the project.
Zip entries are prefixed `minecraft-assets-26.4/…` and werepreferred; the jar was used as
cross-check/fallback.

## Sources and cross-check

- Zip: `voxel-skeleton/versions/v0.3.0-menus/profiles/default/resourcepacks/minecraft-assets-26.4.zip` (30,127 entries).
- Jar: `AppData/Roaming/.minecraft/versions/1.21.11/1.21.11.jar`.
- Every blockstate, model and texture named below exists in the zip; **no jar fallback was
  needed**. Byte-comparing all relevant JSONs in both archives: identical **except**
  `models/block/glass.json` — zip uses the object form
  `{"force_translucent": true, "sprite": "minecraft:block/glass"}`, jar uses the plain
  string `"minecraft:block/glass"`. A pack-driven loader must accept both forms.
- Conventions below: coordinates are model units (1/16 block). `uv=auto` means the face
  carries no `uv` field — the engine derives it from the element bounds, which for a full
  0–16 cube is the full `[0,0,16,16]` rect. Face order in tables: **N/S/E/W/U/D**
  (north, south, east, west, up, down). `rot=0` means no face `rotation`. `cull=self`
  means `cullface` equals the face's own direction.
- No element `rotation` occurs in any default model. All face rotations are multiples of
  90° (all 0 except one non-default case, oak_log horizontal, noted below).
- No multipart blockstates: all 25 are `variants`. There is no `snowy_grass.json`
  blockstate (see §3.9).

## 1. Summary table (all 25)

Tile indices are our `texture.rs::TILE_PATHS` indices (see §5 for the full map).
"Atlas faces" gives the tile each face *should* get pack-driven (N/S/E/W/U/D).

| Block | Default variant → model | Parent chain (leaf → root) | Shape / elements | Bounds ≠ 0–16? | Tinted faces (tintindex 0) | Cullface | Atlas faces N/S/E/W/U/D |
|---|---|---|---|---|---|---|---|
| dirt | `''` → `block/dirt` | dirt → cube_all → `block/cube` → `block/block` | full cube, 1 el | no | none | cull=self, all 6 | 2/2/2/2/2/2 |
| grass_block | `snowy=false` → `block/grass_block` | grass_block → `block/block` (bespoke) | **2 overlapping full cubes**, 2 el | no | U (el0); N/S/E/W (el1 overlay) | cull=self; el1 sides cull=self, no U/D faces on el1 | 1(+overlay)/1/1/1/0/2 |
| stone | `''` → `block/stone` | stone → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 3/3/3/3/3/3 |
| cobblestone | `''` → `block/cobblestone` | cobblestone → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 12/12/12/12/12/12 |
| oak_planks | `''` → `block/oak_planks` | oak_planks → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 4/4/4/4/4/4 |
| oak_log | `axis=y` → `block/oak_log` | oak_log → cube_column → cube → block | column (bottom_top variant), 1 el | no | none | cull=self, all 6 | 5/5/5/5/6/6 |
| oak_leaves | `''` → `block/oak_leaves` | oak_leaves → `block/leaves` → `block/block` | full cube, 1 el (leaves template) | no | **all 6** | cull=self, all 6 | 7/7/7/7/7/7 |
| sand | `''` → `block/sand` | sand → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 8/8/8/8/8/8 |
| glass | `''` → `block/glass` | glass → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 9/9/9/9/9/9 |
| water | `''` → `block/water` | water only (**no parent, no elements**) | **fluid special-case, 0 el** | n/a | none | none (no faces) | particle=`water_still` (tile 10); no face textures in model |
| bedrock | `''` → `block/bedrock` | bedrock → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 11/11/11/11/11/11 |
| crafting_table | `''` → `block/crafting_table` | crafting_table → `minecraft:block/cube` → `block/block` | full cube, 1 el (cube template, custom face textures) | no | none | cull=self, all 6 | **18/17/17/18/16/4** (see §3.6 — differs from current hardcoded `block.rs`) |
| sandstone | `''` → `block/sandstone` | sandstone → cube_bottom_top → cube → block | bottom_top, 1 el | no | none | cull=self, all 6 | 22/22/22/22/⚠top/⚠bottom |
| snowy_grass | no own blockstate; `grass_block` `snowy=true` → `block/grass_block_snow` | grass_block_snow → cube_bottom_top → cube → block | bottom_top, 1 el | no | none | cull=self, all 6 | 24/24/24/24/**0**/2 (⚠ current code uses snow tile 23 on top — hybrid, §3.9) |
| cactus | `''` → `block/cactus` | cactus → `block/block` (bespoke) | **custom 3-box, 3 el** | **yes — §3.8** | none | el0 U/D cull=self; **el1/el2 sides: no cullface** | 25/25/25/25/26/⚠bottom |
| deepslate | `axis=y` → `block/deepslate` | deepslate → cube_column → cube → block | column, 1 el | no | none | cull=self, all 6 | 27/27/27/27/⚠end/⚠end |
| coal_ore | `''` → `block/coal_ore` | coal_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 28 all faces |
| iron_ore | `''` → `block/iron_ore` | iron_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 29 all faces |
| copper_ore | `''` → `block/copper_ore` | copper_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 30 all faces |
| gold_ore | `''` → `block/gold_ore` | gold_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 31 all faces |
| redstone_ore | `''` → `block/redstone_ore` | redstone_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 32 all faces |
| lapis_ore | `''` → `block/lapis_ore` | lapis_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 33 all faces |
| diamond_ore | `''` → `block/diamond_ore` | diamond_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 34 all faces |
| emerald_ore | `''` → `block/emerald_ore` | emerald_ore → cube_all → cube → block | full cube, 1 el | no | none | cull=self, all 6 | 35 all faces |

⚠ = texture referenced by the model but **not present in our `TILE_PATHS` atlas** (§5).

Count check: 25 blocks listed. 24 have elements in their default model; water is the
exception (elementless fluid model in both archives, byte-identical).

## 2. Template elements the chains share

- `block/cube` (elements live here for most): 1 element `[0,0,0]→[16,16,16]`, no rotation;
  six faces `#down/#up/#north/#south/#west/#east`, `uv=auto`, `rot=0`, no tintindex,
  each `cullface` = its own direction.
- `cube_all` adds texture aliases `down/up/north/east/south/west ← #all`, `particle ← #all`.
- `cube_bottom_top` aliases `down←#bottom, up←#top, sides←#side`.
- `cube_column` aliases `down/up←#end, sides←#side`.
- `block/leaves` defines its own single full-cube element: all faces `#all`,
  `uv=[0,0,16,16]`, `rot=0`, **`tintindex=0` on every face**, cull=self.
- `cube_mirrored` / `cube_mirrored_all`: same cube but `uv=[16,0,0,16]` on all faces
  (U-flipped). Used only by the mirrored variant entries of stone/bedrock/deepslate —
  not the default pick (§4.3).

## 3. Per-block detail

### 3.1 cube_all group (dirt, stone, cobblestone, oak_planks, sand, glass, bedrock, coal/iron/copper/gold/redstone/lapis/diamond/emerald ores — 15 blocks)

Identical shape for all: blockstate `''` → `block/<name>` → `cube_all` → `block/cube` →
`block/block`; one element `[0,0,0]→[16,16,16]`, no element rotation. Every face
(N/S/E/W/U/D): texture var `#<face>` → `#all` → `minecraft:block/<name>` →
`textures/block/<name>.png`; `uv=auto` (= full `[0,0,16,16]` by auto-derivation),
`rot=0`, no tintindex, `cullface`=self. Glass is the same except its `#all` value is the
object form `{"force_translucent":true,"sprite":"minecraft:block/glass"}` in the zip
(plain string in the jar) — resolver must unwrap `sprite`.

Variant-list wrinkles (engine picks randomly; geometry unaffected for our purposes):

- dirt, sand: 4 entries of the same model with blockstate `y`=0/90/180/270.
- stone, bedrock: 4 entries alternating `block/<name>` and `block/<name>_mirrored`
  (mirrored = `cube_mirrored_all`, UV `[16,0,0,16]`), with/without `y=180`.
- cobblestone, oak_planks, glass, all 8 ores: single entry, no rotation.

### 3.2 grass_block (bespoke, 2 elements)

Blockstate: `snowy=false` → `block/grass_block` (×4 with `y`=0/90/180/270 random);
`snowy=true` → `block/grass_block_snow` (§3.9). Model parent is only `block/block`;
the model defines both elements itself. No element rotations.

- el0 `[0,0,0]→[16,16,16]`: N/S/E/W `#side`→`textures/block/grass_block_side.png`;
  U `#top`→`textures/block/grass_block_top.png`, **tintindex 0**;
  D `#bottom`→`textures/block/dirt.png`. All `uv=[0,0,16,16]`, `rot=0`, cull=self.
- el1 `[0,0,0]→[16,16,16]` (coplanar overlay shell): N/S/E/W
  `#overlay`→`textures/block/grass_block_side_overlay.png`, **tintindex 0**,
  `uv=[0,0,16,16]`, `rot=0`, cull=self; **no U/D faces**.

Our current approach (composite overlay into tile 1, GRASS_TINT on tile 0/overlay) is
the right fallback equivalent — el1 must not be emitted as separate coplanar geometry.

### 3.3 oak_log (column)

Blockstate: `axis=y` (default) → `block/oak_log`; `axis=x` → `block/oak_log_horizontal`
with blockstate rotation `{x:90,y:90}`; `axis=z` → same horizontal model `{x:90}`.
Default chain: oak_log → `cube_column` → `block/cube` → `block/block`; 1 element
`[0,0,0]→[16,16,16]`. Faces: N/S/E/W `#side`→`textures/block/oak_log.png`;
U/D `#end`→`textures/block/oak_log_top.png`; `uv=auto`, `rot=0`, no tint, cull=self.
(Non-default horizontal model goes through `cube_column_horizontal`, which defines the
element itself and sets U face `rotation=180` — the only non-zero face rotation anywhere
in this set; ignore unless axis variants are ever supported.)

### 3.4 oak_leaves (leaves template)

Blockstate `''` → `block/oak_leaves` → `block/leaves` → `block/block`. One full-cube
element; all six faces `#all`→`textures/block/oak_leaves.png`, `uv=[0,0,16,16]`,
`rot=0`, **`tintindex=0` on all six faces**, cull=self. Pack-driven mesher should apply
the foliage tint (our `FOLIAGE_TINT` path) to tinted faces rather than baking it away.

### 3.5 water (fluid special-case — unresolved from models, by design)

Blockstate `''` → `block/water`. The model (byte-identical in zip and jar) contains
**only** `"textures": {"particle": "block/water_still"}` — no parent, **no elements, no
faces**. `textures/block/water_flowing.png` does not exist in the zip and is not
referenced by the model. Actual fluid geometry (surface height, flow sides) is engine
logic, not in these JSONs; nothing in the assets resolves it. Pack-driven path must
special-case elementless models (§6).

### 3.6 crafting_table (single cube, custom face map — not bespoke geometry)

Blockstate `''` → `block/crafting_table` → `minecraft:block/cube` → `block/block`.
One element `[0,0,0]→[16,16,16]` from the cube template; faces `uv=auto`, `rot=0`,
no tint, cull=self, but the texture aliases differ from `block.rs::tile()` today:

| Face | Texture var → resolved path | Tile | Current code |
|---|---|---|---|
| U | `#up` → `textures/block/crafting_table_top.png` | 16 | 16 ✓ |
| D | `#down` → `textures/block/oak_planks.png` | **4** | 17 ✗ |
| N | `#north` → `textures/block/crafting_table_front.png` | 18 | 18 ✓ |
| W | `#west` → `textures/block/crafting_table_front.png` | **18** | 17 ✗ |
| S | `#south` → `textures/block/crafting_table_side.png` | 17 | 17 ✓ |
| E | `#east` → `textures/block/crafting_table_side.png` | 17 | 17 ✓ |

So the front texture wraps **two** adjacent faces (N and W), and the underside is plain
planks. `particle` = front texture.

### 3.7 sandstone (cube_bottom_top)

Blockstate `''` → `block/sandstone` → `cube_bottom_top` → `block/cube`. One full-cube
element, all faces `uv=auto`, `rot=0`, no tint, cull=self. N/S/E/W `#side` →
`textures/block/sandstone.png` (tile 22); U `#top` → `textures/block/sandstone_top.png`
(**not in TILE_PATHS**); D `#bottom` → `textures/block/sandstone_bottom.png`
(**not in TILE_PATHS**).

### 3.8 cactus (bespoke 3-element — the only non-cube shape)

Blockstate `''` → `block/cactus` → `block/block`. Textures: `side`→`cactus_side.png`
(tile 25), `top`→`cactus_top.png` (tile 26), `bottom`→`cactus_bottom.png`
(**not in TILE_PATHS**), `particle`=`#side`. All faces `uv=[0,0,16,16]`, `rot=0`, no tint.

| El | from → to | Faces present | Cullface |
|---|---|---|---|
| 0 | `[0,0,0]→[16,16,16]` | U `#top`, D `#bottom` only (no sides) | U/D cull=self |
| 1 | `[0,0,1]→[16,16,15]` | N, S `#side` only | **none** |
| 2 | `[1,0,0]→[15,16,16]` | E, W `#side` only | **none** |

Union shape: side walls inset 1 unit on every horizontal side (effective 14×16×14
core), but top/bottom caps span the full 16×16. Note the side elements' UVs are the
full `[0,0,16,16]` rect even though each box is 14 deep in one axis — the texture is
stretched, not cropped. Side faces having **no cullface** means they are never
cull-tested against neighbours; a faithful mesher must not cull el1/el2 faces via the
usual opaque-neighbour rule.

### 3.9 snowy_grass (ambiguous name — two vanilla candidates; our code is a hybrid of both)

There is no `snowy_grass` blockstate/model. Candidates found:

1. **`grass_block` with `snowy=true` → `block/grass_block_snow`** — the true
   "snowy grass block". Chain: → `cube_bottom_top` → `block/cube`, 1 full-cube element,
   `uv=auto`, `rot=0`, no tint, cull=self. Faces: sides `#side` →
   `textures/block/grass_block_snow.png` (tile 24); U `#top` →
   `textures/block/grass_block_top.png` (**tile 0**, grass top — *not* snow);
   D `#bottom` → `textures/block/dirt.png` (tile 2).
2. **`snow_block` → `block/snow_block`** → `cube_all`: all faces `#all` →
   `textures/block/snow.png` (tile 23). (`block/snow` as a model name does not exist.)

Our `Block::SnowyGrass` (`canonical_name() = minecraft:snow_block`, tiles
top=23/side=24/bottom=2 per `block.rs`) matches **neither** vanilla model: sides+bottom
follow candidate 1, top follows candidate 2. A faithful pack-driven implementation using
candidate 1 changes only the top face (23 → 0). Decide explicitly; do not silently mix.

### 3.10 deepslate (column — not cube_all)

Blockstate: `axis=y` (default) → `block/deepslate`; `axis=x`/`axis=z` add blockstate
rotations (90° steps). Entries also alternate `deepslate` / `deepslate_mirrored`
(mirrored UV `[16,0,0,16]`). Chain: deepslate → `cube_column` → `block/cube`.
One full-cube element. Sides `#side`→`textures/block/deepslate.png` (tile 27);
U/D `#end`→`textures/block/deepslate_top.png` (**not in TILE_PATHS**).
`uv=auto`, `rot=0`, no tint, cull=self.

## 4. Item models (14) — one line each

All found in the zip (jar identical). `layer0` resolves as
`minecraft:item/<name>` → `textures/item/<name>.png`; every one maps to an existing
`TILE_PATHS` slot.

| Item | Parent chain | layer0 texture | Tile |
|---|---|---|---|
| stick | item/stick → **item/handheld** → item/generated → builtin/generated | textures/item/stick.png | 13 |
| wooden_pickaxe | → **item/handheld** → item/generated → builtin/generated | textures/item/wooden_pickaxe.png | 14 |
| stone_pickaxe | → **item/handheld** → item/generated → builtin/generated | textures/item/stone_pickaxe.png | 15 |
| wooden_axe | → **item/handheld** → item/generated → builtin/generated | textures/item/wooden_axe.png | 19 |
| stone_axe | → **item/handheld** → item/generated → builtin/generated | textures/item/stone_axe.png | 20 |
| apple | → item/generated → builtin/generated | textures/item/apple.png | 21 |
| coal | → item/generated → builtin/generated | textures/item/coal.png | 36 |
| raw_iron | → item/generated → builtin/generated | textures/item/raw_iron.png | 37 |
| raw_copper | → item/generated → builtin/generated | textures/item/raw_copper.png | 38 |
| raw_gold | → item/generated → builtin/generated | textures/item/raw_gold.png | 39 |
| redstone | → item/generated → builtin/generated | textures/item/redstone.png | 40 |
| lapis_lazuli | → item/generated → builtin/generated | textures/item/lapis_lazuli.png | 41 |
| diamond | → item/generated → builtin/generated | textures/item/diamond.png | 42 |
| emerald | → item/generated → builtin/generated | textures/item/emerald.png | 43 |

Notes: stick is `handheld`, not `generated`. `builtin/generated` has no model file in
either archive (engine builtin) — chain resolution must stop there gracefully.
A mesher/icon path only needs parent kind (flat sprite either way) + `layer0`.

## 5. Texture-variable → TILE_PATHS mapping

Reverse map (path under `textures/` → tile index), from `texture.rs::TILE_PATHS`:
`block/grass_block_top.png`→0, `block/grass_block_side.png`→1, `block/dirt.png`→2,
`block/stone.png`→3, `block/oak_planks.png`→4, `block/oak_log.png`→5,
`block/oak_log_top.png`→6, `block/oak_leaves.png`→7, `block/sand.png`→8,
`block/glass.png`→9, `block/water_still.png`→10, `block/bedrock.png`→11,
`block/cobblestone.png`→12, `item/stick.png`→13, `item/wooden_pickaxe.png`→14,
`item/stone_pickaxe.png`→15, `block/crafting_table_top.png`→16,
`block/crafting_table_side.png`→17, `block/crafting_table_front.png`→18,
`item/wooden_axe.png`→19, `item/stone_axe.png`→20, `item/apple.png`→21,
`block/sandstone.png`→22, `block/snow.png`→23, `block/grass_block_snow.png`→24,
`block/cactus_side.png`→25, `block/cactus_top.png`→26, `block/deepslate.png`→27,
`block/coal_ore.png`→28, `block/iron_ore.png`→29, `block/copper_ore.png`→30,
`block/gold_ore.png`→31, `block/redstone_ore.png`→32, `block/lapis_ore.png`→33,
`block/diamond_ore.png`→34, `block/emerald_ore.png`→35, `item/coal.png`→36,
`item/raw_iron.png`→37, `item/raw_copper.png`→38, `item/raw_gold.png`→39,
`item/redstone.png`→40, `item/lapis_lazuli.png`→41, `item/diamond.png`→42,
`item/emerald.png`→43. Tiles 44–47 are `None` (free).

Special (not a tile): `block/grass_block_side_overlay.png` — composited onto tile 1 at
atlas-compose time in `texture.rs` (`GRASS_SIDE_OVERLAY_PATH`); keep that treatment.

**Referenced by default models but NOT in the atlas** (all exist in the zip):

| Texture | Used by | Suggested fallback tile |
|---|---|---|
| `block/sandstone_top.png` | sandstone U | 22 (side) |
| `block/sandstone_bottom.png` | sandstone D | 22 (side) |
| `block/deepslate_top.png` | deepslate U/D | 27 (side) |
| `block/cactus_bottom.png` | cactus el0 D | 26 (top/end texture) |

Observation: exactly 4 unmapped textures and exactly 4 free slots (44–47) — filling
44/45/46/47 with sandstone_top/sandstone_bottom/deepslate_top/cactus_bottom would make
the atlas cover every face of all 25 blocks. (Decision for the mesher owner, not done here.)

## 6. Implementation mapping for the Rust mesher

### 6.1 Hardcoded fallback shapes (no pack model)

Express each block as a small element list: `from/to` in 1/16 units, per-face
(tile index via existing `Block::tile(Face)` or explicit per-face tile, tint flag,
cullface). Faithful fallbacks:

- **Full cube `[0,0,0]→[16,16,16]`, all faces, cull=self** — dirt, stone, cobblestone,
  oak_planks, oak_leaves (tint all faces), sand, glass, bedrock, all 8 ores, water
  (see below), crafting_table (with corrected face tiles: U16/D4/N18/W18/S17/E17).
- **Column** (sides one tile, U/D end tile) — oak_log (5 sides / 6 ends);
  deepslate (27 sides / 27 ends fallback, or new tile 46 for ends).
- **Bottom_top** — sandstone (22 sides / 22 ends fallback); snowy_grass —
  decide candidate (§3.9): faithful grass_block_snow = sides 24 / U 0 / D 2;
  current hybrid = sides 24 / U 23 / D 2.
- **Grass (2 elements, but emit 1)** — base cube sides 1 / U 0 (tint) / D 2;
  overlay element is **not** emitted as geometry; it is already composited into tile 1.
- **Cactus (3 elements, emit literally)** — el0 `[0,0,0]→[16,16,16]` U/D only
  (26 / fallback 26 for bottom), el1 `[0,0,1]→[16,16,15]` N/S only (25, no cullface —
  always emit), el2 `[1,0,0]→[15,16,16]` E/W only (25, no cullface). Mesher must gain
  per-element emission and per-face cullface handling; a full-cube approximation is
  geometrically wrong (sides would sit 1/16 flush instead of inset).
- **Water** — keep the current full-cube tile-10 fallback. The model gives no geometry;
  do **not** derive a 14/16 surface from these JSONs (engine fluid logic, §3.5).

### 6.2 Pack-driven path must resolve

1. **Blockstate → default model:** pick variant `''` if present, else the variant with
   default property values (`snowy=false`, `axis=y`). Take the **first** entry of its
   list (skip later `y`-rotation and `*_mirrored` entries, or handle them explicitly —
   see 4). No multipart handling needed for these 25.
2. **Parent recursion:** walk `parent` to the root, merging `textures` child-first
   (child wins), taking `elements` from the nearest ancestor that defines them.
   Stop gracefully at `builtin/generated` (items) / parentless roots (cactus, grass,
   water, leaves-chain ends at `block/block`).
3. **Texture values:** accept both string (`"minecraft:block/x"`, `"block/x"`) and the
   26.4 object form (`{"sprite": …, "force_translucent": …}` → use `sprite`).
   Normalize to `textures/<path>.png` (namespace prefix stripped for `minecraft:`).
4. **Variable resolution:** face `texture` values like `#north` resolve through the
   merged map, possibly chained (`#north → #all → minecraft:block/dirt`,
   `#down → #bottom → …`). Resolve until a non-`#` value.
5. **Element geometry:** `from/to` ÷ 16 → block-local floats. Element `rotation`:
   absent in all 25 defaults; if encountered, rotate about `origin` on `axis`
   (support 90° multiples; reject/ignore rescale initially — none present).
6. **Faces:** missing face = not emitted (cactus el0 sides, el1/el2). `uv` absent →
   auto-derive from element bounds (full cube ⇒ full tile). Explicit `uv` (incl.
   mirrored `[16,0,0,16]`, cactus full-rect on 14-deep boxes) maps into the tile rect;
   U-flipped rects need reversed U interpolation. Face `rotation` (all 0 in defaults;
   180 on horizontal-log U) rotates UV corners in 90° steps.
7. **Tint:** `tintindex` present (grass U + overlay sides, leaves all faces) ⇒ apply
   the existing grass/foliage tint at atlas compose (tile level), not per-vertex.
8. **Cullface:** face is culled iff the neighbour block in the `cullface` direction is
   opaque (full-cube semantics generalise: for full cubes this equals today's
   `!neighbour.is_opaque()` test). Faces **without** cullface (cactus el1/el2 sides)
   are always emitted. Coplanar duplicates (grass el0/el1) must be de-duplicated by
   the fallback/composite route, not drawn twice.
9. **Tile lookup:** resolved `textures/…` path → `TILE_PATHS` index via reverse map
   (§5). Unmapped paths (the 4 in §5) fall back per the table there — or extend
   tiles 44–47. `particle` texture is irrelevant to meshing.
10. **Elementless model (water):** treat as "fall back to hardcoded shape", never as
    zero faces.

## 7. Explicitly unresolved / caveats

- **Water geometry** is not in the model JSONs in either archive (elementless model,
  particle only). Fluid surface/flow rendering is engine-side; approximated by the
  current full-cube fallback.
- **snowy_grass naming:** no such blockstate/model exists. Resolved via
  `grass_block[snowy=true]` → `grass_block_snow`, with `snow_block` documented as the
  alternative our current canonical name points at (§3.9). Owner decision required.
- **Randomised variant entries** (dirt/sand/grass y-rotations; stone/bedrock/deepslate
  mirrored alternation): which entry the engine picks per placement is not in the JSONs.
  Default pick = first entry documented in §3; mirrored geometry is only a U-flip.
- **`builtin/generated`** (item parent root) has no file in either archive — engine builtin.
- **`block/water_flowing.png`** absent from the zip (and unreferenced by `block/water`).
- **Zip vs jar divergence:** exactly one relevant file differs — `block/glass.json`
  texture object form (§Sources). Everything else above is byte-identical across sources.
- No element rotations and no non-90° face rotations exist in any default model, so a
  pack mesher supporting only axis-aligned boxes + 0/90/180/270 UV rotation covers all 25.
