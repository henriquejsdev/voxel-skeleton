# Vanilla entity models — geometry + player skin layout (1.21.11)

Task 1 of game v0.10. Implementation-ready tables for the clean-room Rust clone.
Read-only research: no source file was edited.

## Sources and method

| Source | What was taken from it |
|---|---|
| Local jar `C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar` (31,152,600 bytes; `version.json` inside: id/name `1.21.11`, world version 4671, protocol 774) [jar-constants] | All class/method identification and every box/pose/texture-size number below |
| Official Mojang mappings for that exact jar, `client.txt` sha1 `031a68bebf55d824f66d6573d8c752f0e1bf232a`, URL + sha1 taken from the local `versions\1.21.11\1.21.11.json` `downloads.client_mappings` entry (download verified byte-for-byte, sha1 matches) [jar-constants] | Obfuscated→named mapping: PigModel=`hch`, CowModel=`hak`, SheepModel=`hco`, SheepFurModel=`hcn`, ChickenModel=`hag`, PlayerModel=`hht`, HumanoidModel=`gzo`, QuadrupedModel=`gzq`, CubeListBuilder=`hdl`, PartPose=`hdi`, PartDefinition=`hdq`, MeshDefinition=`hdo`, LayerDefinition=`hdm`, CubeDefinition=`hdj`, ModelPart$Cube=`hdg$a`, LayerDefinitions=`hdd`, ModelLayers=`hdf` |
| Bytecode of the classes above, decoded with a custom Python class-file parser (constant pool + `Code` attribute walker written for this task) [jar-constants] | The `create*` methods quoted per entity. Tooling note: no JDK/`javap` is on PATH on this machine (only the Oracle JRE `java.exe` launcher was found), so constants were extracted mechanically from bytecode, not by eyeballing a decompiler. `ldc`/push constants and invoke descriptors in those methods are the evidence for every number |
| Pack zip `versions\v0.3.0-menus\profiles\default\resourcepacks\minecraft-assets-26.4.zip` (434,193,817 bytes; identical byte size for the v0.9 profile copy, which was locked/in-use during listing) — entries listed, PNG IHDR dimensions read [pack-texture] | Texture paths/dimensions in §2. Entries live under the outer folder prefix `minecraft-assets-26.4/assets/minecraft/…` inside the zip |
| Jar-bundled assets `assets/minecraft/textures/entity/…` inside the 1.21.11 jar, IHDR dims read [pack-texture] | The 1.21.11-native texture filenames (they differ slightly from the 26.4 pack names; sizes are identical) |
| `.superpowers/sdd/2026-12-12-v0.6-research/` (jar-assets/protocol/worldgen reports) and `2026-12-12-v0.5-crafting/jar-analysis-report.md` | Checked first: they corroborate the jar path/version only. They contain **no** entity-model geometry (v0.6 assets report counts `textures/entity` entries; v0.5 only notes 631 entity texture entries). Nothing in the tables below comes from them |
| Classic 64×64 skin template naming (top/bottom/front/back/left/right segment names) | Label convention only, §5. The rects themselves are computed from jar texOffs+size, and the front-segment identification was verified against actual pixels in the pack's `wide/steve.png` (eye whites/pupils sit in the NORTH segment at y=12) [pack-texture] |

Tagging rule used throughout: **[jar-constants]** = read from jar bytecode/mappings (or arithmetic directly on those values, e.g. face rects from texOffs+size via the verified Cube formula), **[pack-texture]** = read from a texture file (path, pixel dimensions, pixel colours), **[public-layout]** = naming/convention only. A section-level tag on a table covers every datum in that table unless a cell says otherwise.

## 1. Conventions (all [jar-constants] unless noted)

- Units are vanilla **model pixels** (16 px = 1 block). A part's `PartPose.offset(x,y,z)` is its **pivot**; all base rotations are zero except where a table says `offsetAndRotation(..., xRot=π/2)`. Runtime animation (head pitch/yaw, limb swing) rotates parts around that pivot — e.g. QuadrupedModel setupAnim sets `head.xRot = renderState.xRot * 0.01745329238474369` (deg→rad), applied at the head pivot.
- Part-space Y points **down** (bigger y = lower on the model; quadruped/chicken feet end at y=24, player feet at y=24). Model-space front is **−Z** for the animals below (head pose z<0, front legs z=−5, hind legs z=+7); the `body` part carries the base rotation `xRot = +π/2` (1.5707963705062866f) which lays its box (built long in Z) along the body axis. Player front faces the NORTH-segment texture (see §5).
- A box is `addBox(x, y, z, dx, dy, dz[, deform][, mirror])` after `texOffs(u, v)`: `(x,y,z)` is the min corner in part space, `(dx,dy,dz)` the size. `texOffs` is the box's UV origin in texture px; the box footprint rect is `(u, v) − (u+2dz+2dx, v+dz+dy)` [jar-constants: CubeListBuilder stores texOffs per-cube, CubeDefinition.bake passes them to ModelPart$Cube].
- **CubeDeformation `grow` g** (constructor `new CubeDeformation(g)` = uniform grow on all axes; `NONE` = 0): effective box min = `(x−g, y−g, z−g)`, max = `(x+dx+g, y+dy+g, z+dz+g)`. Verified in ModelPart$Cube constructor (min = origin−grow, max = origin+size+grow, per axis) [jar-constants]. `deform.extend(a)` adds `a` to the deformation (hat/sleeves/pants/jacket use `deform.extend(0.5)` / `extend(0.25)` on the NONE base) [jar-constants].
- **Mirror**: a builder-level flag (`create().mirror()` = `mirror(true)`; `mirror(false)` switches it back off mid-builder). It does **not** move the box — ModelPart$Cube swaps its minX/maxX locals when mirror is set, i.e. the box extent is unchanged and the texture is flipped horizontally [jar-constants]. Tables below record the flag per box; an implementation must flip U inside each face rect for mirrored boxes.
- **Face rect formula** (texture px, origin top-left, y down), verified instruction-by-instruction in ModelPart$Cube (locals `U+dz`, `U+dz+dx`, `U+dz+2dx`, `U+2dz+dx`, `U+2dz+2dx`, `V+dz`, `V+dz+dy` feed the six `Direction` polygons) [jar-constants]:

  | Face (Direction) | Rect (u0,v0)-(u1,v1) |
  |---|---|
  | bottom (DOWN) | (u+dz, v) − (u+dz+dx, v+dz) |
  | top (UP) | (u+dz+dx, v) − (u+dz+2dx, v+dz) |
  | left segment (WEST) | (u, v+dz) − (u+dz, v+dz+dy) |
  | front segment (NORTH) | (u+dz, v+dz) − (u+dz+dx, v+dz+dy) |
  | right segment (EAST) | (u+dz+dx, v+dz) − (u+2dz+dx, v+dz+dy) |
  | back segment (SOUTH) | (u+2dz+dx, v+dz) − (u+2dz+2dx, v+dz+dy) |

  Segment widths along the middle row are `dz, dx, dz, dx`. Skin-layout names in §5 map: top=UP, bottom=DOWN, front=NORTH, back=SOUTH, left=WEST (1st segment), right=EAST (3rd segment) [public-layout naming; rects jar-constants].
- `addOrReplaceChild(name, builder, pose)` **replaces** any earlier part of the same name (Pig/Sheep heads and bodies below are replacements of the generic QuadrupedModel parts — implement only the replacement). Children added to a part that later gets replaced are discarded with it (matters for ColdChicken, §8). Part names are the literal strings in the bytecode (`"head"`, `"right_hind_leg"`, …) [jar-constants]. A few cow boxes carry a comment string as first addBox arg (`"right_horn"`/`"left_horn"`) — labels only, not parts.

## 2. Texture inventory

Texture **sizes** are the `LayerDefinition.create(mesh, W, H)` arguments in the model classes [jar-constants]; file dimensions below corroborate them [pack-texture].

### 2.1 In the 1.21.11 jar (authoritative names for this jar) [pack-texture]

| Entity | Jar path | Px |
|---|---|---|
| Pig (temperate/cold/warm) | `assets/minecraft/textures/entity/pig/temperate_pig.png`, `cold_pig.png`, `warm_pig.png` | 64×64 each |
| Cow (temperate/cold/warm + mooshroom) | `assets/minecraft/textures/entity/cow/temperate_cow.png`, `cold_cow.png`, `warm_cow.png`, `red_mooshroom.png`, `brown_mooshroom.png` | 64×64 each |
| Sheep | `assets/minecraft/textures/entity/sheep/sheep.png`, `sheep_wool.png`, `sheep_wool_undercoat.png` | 64×32 each |
| Chicken (temperate/cold/warm) | `assets/minecraft/textures/entity/chicken/temperate_chicken.png`, `cold_chicken.png`, `warm_chicken.png` | 64×32 each |
| Player | `assets/minecraft/textures/entity/player/wide/{steve,alex,ari,efe,kai,makena,noor,sunny,zuri}.png` and the same 9 under `slim/` | 64×64 each |

No `*_baby.png` files for pig/cow/sheep/chicken exist in the 1.21.11 jar [pack-texture: jar chicken/sheep/pig/cow folders contain only the files above] — babies reuse the adult texture with a pose transformer (§9).

### 2.2 In the clone pack `minecraft-assets-26.4.zip` [pack-texture]

Prefix inside zip: `minecraft-assets-26.4/assets/minecraft/textures/entity/…`. Filenames changed in 26.4 (`pig_temperate.png` vs jar `temperate_pig.png`); dimensions match the jar for adults.

| Entity | Pack paths (adult) | Px | Pack baby variants | Px |
|---|---|---|---|---|
| Pig | `pig/pig_temperate.png`, `pig/pig_cold.png`, `pig/pig_warm.png` | 64×64 | `pig/pig_temperate_baby.png` (+cold/warm baby) | **32×32** |
| Cow | `cow/cow_temperate.png`, `cow/cow_cold.png`, `cow/cow_warm.png`, `cow/mooshroom_red.png`, `cow/mooshroom_brown.png` | 64×64 | `cow/cow_temperate_baby.png` (+cold/warm, mooshroom baby) | 64×64 |
| Sheep | `sheep/sheep.png`, `sheep/sheep_wool.png`, `sheep/sheep_wool_undercoat.png` | 64×32 | `sheep/sheep_baby.png`, `sheep/sheep_wool_baby.png`, `sheep/sheep_wool_undercoat_baby?` — pack lists `sheep_baby.png`, `sheep_wool_baby.png`, `sheep_wool_undercoat.png` (no undercoat-baby file found) | 64×32 |
| Chicken | `chicken/chicken_temperate.png`, `chicken/chicken_cold.png`, `chicken/chicken_warm.png` | 64×32 | `chicken/chicken_temperate_baby.png` (+cold/warm baby) | **16×16** |
| Player | `player/wide/steve.png` (+8 more skins), `player/slim/steve.png` (+8 more) | 64×64 | — | — |

⚠ Implementation note: if the clone loads the 26.4 pack baby textures (pig 32×32, chicken 16×16), UV coordinates must be scaled by `filePx / textureSize` (pig baby ×0.5, chicken baby ×0.25) or normalized `uv/textureSize` from the jar constants must be used — do not apply jar px rects directly to those files [pack-texture dims vs jar-constants sizes].

## 3. Pig (temperate) — texture 64×64 [jar-constants]

Registration: `PIG = PigModel.createBodyLayer(CubeDeformation.NONE)` → `createBasePigModel(deform)` → `QuadrupedModel.createBodyMesh(6, true, false, deform)`, then head replacement. `PIG_SADDLE` = same call with `new CubeDeformation(0.5)` (every box inflated 0.5) [jar-constants: LayerDefinitions clinit]. QuadrupedModel helper geometry with legSize=6: generic head pose `(0, 18−6=12, −6)`, body pose `(0, 17−6=11, 2, xRot=π/2)`, legs at y=`24−6=18` [jar-constants arithmetic on bytecode constants 18/17/24 − legSize].

Parts (pivot = PartPose):

| Part | Parent | Pose (x,y,z) | Base rot | Boxes: offset (x,y,z) / size (dx,dy,dz) / texOffs (u,v) → footprint rect / mirror / deform |
|---|---|---|---|---|
| `head` (replaces helper head) | root | (0, 12, −6) | — | A: (−4,−4,−8) / (8,8,8) / (0,0) → (0,0)-(32,16) / false / deform |
| | | | | B "snout": (−2,0,−9) / (4,3,1) / (16,16) → (16,16)-(26,20) / false / deform |
| `body` (helper) | root | (0, 11, 2) | xRot=π/2 | (−5,−10,−7) / (10,16,8) / (28,8) → (28,8)-(64,32) / false / deform |
| `right_hind_leg` | root | (−3, 18, 7) | — | (−2,0,−2) / (4,6,4) / (0,16) → (0,16)-(16,26) / **false** / deform |
| `left_hind_leg` | root | (3, 18, 7) | — | same box / **true** / deform |
| `right_front_leg` | root | (−3, 18, −5) | — | same box / false / deform |
| `left_front_leg` | root | (3, 18, −5) | — | same box / true / deform |

Mirror derivation [jar-constants]: createBodyMesh passes its two booleans `(true, false)` to createLegs as `(bool1, bool2)`; builder1 (used for right legs) gets `mirror(bool2=false)`, builder2 (left legs) gets `mirror(bool1=true)`.

Face rects for the four distinct boxes (formula §1) [jar-constants]:

- Head box A: bottom (8,0)-(16,8), top (16,0)-(24,8), left/WEST (0,8)-(8,16), front/NORTH (8,8)-(16,16), right/EAST (16,8)-(24,16), back/SOUTH (24,8)-(32,16).
- Snout B: bottom (17,16)-(21,17), top (21,16)-(25,17), WEST (16,17)-(17,20), NORTH (17,17)-(21,20), EAST (21,17)-(22,20), SOUTH (22,17)-(26,20).
- Body: bottom (36,8)-(46,16), top (46,8)-(56,16), WEST (28,16)-(36,32), NORTH (36,16)-(46,32), EAST (46,16)-(54,32), SOUTH (54,16)-(64,32).
- Leg: bottom (4,16)-(8,20), top (8,16)-(12,20), WEST (0,20)-(4,26), NORTH (4,20)-(8,26), EAST (8,20)-(12,26), SOUTH (12,20)-(16,26).

Textures: jar `textures/entity/pig/temperate_pig.png` 64×64 [pack-texture]; pack `pig/pig_temperate.png` 64×64 [pack-texture]. Warm pig: no separate model class exists in 1.21.11 mappings (`WarmPigModel` absent) → same geometry, `warm_pig.png`/`pig_warm.png` texture [jar-constants]. Cold pig differs — §8.

## 4. Cow (temperate) — texture 64×64 [jar-constants]

Registration: `COW = CowModel.createBodyLayer()` → `createBaseCowModel()` (fully custom, does not use the QuadrupedModel helper; `LEG_SIZE` field inlined as leg height 12). Mooshroom textures reuse this slot in the pack (no `MooshroomModel` class in 1.21.11 mappings) [jar-constants].

| Part | Parent | Pose | Base rot | Boxes: offset / size / texOffs → footprint / mirror |
|---|---|---|---|---|
| `head` | root | (0, 4, −8) | — | (−4,−4,−6) / (8,8,6) / (0,0) → (0,0)-(28,14) / false |
| | | | | "nose" (−3,1,−7) / (6,3,1) / (1,33) → (1,33)-(15,37) / false |
| | | | | "right_horn" (−5,−5,−5) / (1,3,1) / (22,0) → (22,0)-(26,4) / false |
| | | | | "left_horn" (4,−5,−5) / (1,3,1) / (22,0) → (22,0)-(26,4) / false |
| `body` | root | (0, 5, 2) | xRot=π/2 | (−6,−10,−7) / (12,18,10) / (18,4) → (18,4)-(62,32) / false |
| | | | | "tail" (−2,2,−8) / (4,6,1) / (52,0) → (52,0)-(62,7) / false |
| `right_hind_leg` | root | (−4, 12, 7) | — | (−2,0,−2) / (4,12,4) / (0,16) → (0,16)-(16,32) / false² |
| `left_hind_leg` | root | (4, 12, 7) | — | same box / **true**² |
| `right_front_leg` | root | (−4, 12, −5) | — | same / false² |
| `left_front_leg` | root | (4, 12, −5) | — | same / true² |

² Leg builders [jar-constants]: builder stored first is `create().mirror()` (true) and is used for the **left** legs; the second builder (no mirror) is used for the **right** legs.

**Horns/ears answer for temperate cow:** horns **are** separate boxes inside the `head` part (1×3×1 at (−5,−5,−5) and (4,−5,−5), both texOffs (22,0)) [jar-constants]. **Ears are not boxes** in temperate CowModel — there is no ear box/child part; ears are painted in the head texture [jar-constants for absence in createBaseCowModel; pack-texture: `cow_temperate.png` 64×64]. Cold/Warm cows *do* add ear/horn geometry — §8.

Face rects (distinct boxes) [jar-constants]: head bottom (6,0)-(14,6), top (14,0)-(22,6), WEST (0,6)-(6,14), NORTH (6,6)-(14,14), EAST (14,6)-(20,14), SOUTH (20,6)-(28,14); nose bottom (2,33)-(8,34), top (8,33)-(14,34), WEST (1,34)-(2,37), NORTH (2,34)-(8,37), EAST (8,34)-(9,37), SOUTH (9,34)-(15,37); horn bottom (23,0)-(24,1), top (24,0)-(25,1), WEST (22,1)-(23,4), NORTH (23,1)-(24,4), EAST (24,1)-(25,4), SOUTH (25,1)-(26,4); body bottom (28,4)-(40,14), top (40,4)-(52,14), WEST (18,14)-(28,32), NORTH (28,14)-(40,32), EAST (40,14)-(50,32), SOUTH (50,14)-(62,32); tail bottom (53,0)-(57,1), top (57,0)-(61,1), WEST (52,1)-(53,7), NORTH (53,1)-(57,7), EAST (57,1)-(58,7), SOUTH (58,1)-(62,7); leg: as pig leg but dy=12 → bottom (4,16)-(8,20), top (8,16)-(12,20), WEST (0,20)-(4,32), NORTH (4,20)-(8,32), EAST (8,20)-(12,32), SOUTH (12,20)-(16,32).

Textures: jar `cow/temperate_cow.png` 64×64 [pack-texture]; pack `cow/cow_temperate.png` 64×64 [pack-texture].

## 5. Player (classic Steve, wide + slim) — texture 64×64 [jar-constants]

Registration [jar-constants: LayerDefinitions clinit]: `PLAYER = LayerDefinition.create(PlayerModel.createMesh(CubeDeformation.NONE, false), 64, 64)`; `PLAYER_SLIM = ...(NONE, true)…).createMesh(deform, slim)` first calls `HumanoidModel.createMesh(deform, 0.0f)` (yOffset 0), then replaces arms/left_leg per variant and adds overlay children. PlayerModelType enum has exactly `SLIM`/`WIDE` [jar-constants: mappings ddp].

Base parts (HumanoidModel.createMesh with deform=NONE, yOffset=0) [jar-constants]:

| Part | Parent | Pose (pivot) | Box offset / size / texOffs → footprint | Notes |
|---|---|---|---|---|
| `head` | root | (0,0,0) | (−4,−8,−4) / (8,8,8) / (0,0) → (0,0)-(32,16) | same both variants |
| `hat` | `head` | (0,0,0) ZERO | (−4,−8,−4) / (8,8,8) / (32,0) → (32,0)-(64,16), deform extend +0.5 | overlay layer 1 |
| `body` | root | (0,0,0) | (−4,0,−2) / (8,12,4) / (16,16) → (16,16)-(40,32) | |
| `jacket` | `body` | (0,0,0) ZERO | (−4,0,−2) / (8,12,4) / (16,32) → (16,32)-(40,48), deform +0.25 | overlay |
| `right_arm` | root | (−5,2,0) | wide: (−3,−2,−2)/(4,12,4)/(40,16)→(40,16)-(56,32) · slim: (−2,−2,−2)/(3,12,4)/(40,16)→(40,16)-(54,32) | wide keeps Humanoid original; slim replaces it |
| `right_sleeve` | `right_arm` | ZERO | wide: (−3,−2,−2)/(4,12,4)/(40,32)→(40,32)-(56,48) · slim: (−2,−2,−2)/(3,12,4)/(40,32)→(40,32)-(54,48), deform +0.25 | overlay |
| `left_arm` | root | (5,2,0) | wide: (−1,−2,−2)/(4,12,4)/(32,48)→(32,48)-(48,64) · slim: (−1,−2,−2)/(3,12,4)/(32,48)→(32,48)-(46,64), **mirror=false both** | PlayerModel replaces the Humanoid left arm (which was mirrored) with a fresh unmirrored builder in both variants [jar-constants] |
| `left_sleeve` | `left_arm` | ZERO | wide: (−1,−2,−2)/(4,12,4)/(48,48)→(48,48)-(64,64) · slim: (−1,…)/(3,12,4)/(48,48)→(48,48)-(62,64), deform +0.25 | overlay |
| `right_leg` | root | (−1.9,12,0) | (−2,0,−2)/(4,12,4)/(0,16)→(0,16)-(16,32) | Humanoid original kept, both variants |
| `right_pants` | `right_leg` | ZERO | (−2,0,−2)/(4,12,4)/(0,32)→(0,32)-(16,48), deform +0.25 | overlay |
| `left_leg` | root | (1.9,12,0) | (−2,0,−2)/(4,12,4)/(16,48)→(16,48)-(32,64), mirror=false | replaced (Humanoid's mirrored (0,16) original discarded); same both variants |
| `left_pants` | `left_leg` | ZERO | (−2,0,−2)/(4,12,4)/(0,48)→(0,48)-(16,64), deform +0.25 | overlay |

Slim-vs-wide summary [jar-constants]: only the two arms (and their sleeves) change — width 4→3, with box x adjusted so the arm stays anchored at the shoulder (right arm box x −3→−2 at pose −5; left arm box x stays −1 at pose +5, so slim left arm spans pose-relative −1..2 vs wide −1..3). Head/body/legs/hat/jacket/pants are identical. The 4th texture column of each arm region is simply unused by the slim boxes (footprint ends at u=54 / 46 / 62 instead of 56 / 48 / 64).

### Skin layout table — face rects in the 64×64 texture [jar-constants rects; names public-layout]

Format per cell: `(u0,v0)-(u1,v1)`. Columns: top=UP, bottom=DOWN, front=NORTH, back=SOUTH, left=WEST (1st segment), right=EAST (3rd segment).

Wide (classic):

| Part | top | bottom | front | back | left | right |
|---|---|---|---|---|---|---|
| head | (16,0)-(24,8) | (8,0)-(16,8) | **(8,8)-(16,16)** | (24,8)-(32,16) | (0,8)-(8,16) | (16,8)-(24,16) |
| hat | (48,0)-(56,8) | (40,0)-(48,8) | (40,8)-(48,16) | (56,8)-(64,16) | (32,8)-(40,16) | (48,8)-(56,16) |
| body | (28,16)-(36,20) | (20,16)-(28,20) | (20,20)-(28,32) | (32,20)-(40,32) | (16,20)-(20,32) | (28,20)-(32,32) |
| jacket | (28,32)-(36,36) | (20,32)-(28,36) | (20,36)-(28,48) | (32,36)-(40,48) | (16,36)-(20,48) | (28,36)-(32,48) |
| right_arm | (48,16)-(52,20) | (44,16)-(48,20) | (44,20)-(48,32) | (52,20)-(56,32) | (40,20)-(44,32) | (48,20)-(52,32) |
| right_sleeve | (48,32)-(52,36) | (44,32)-(48,36) | (44,36)-(48,48) | (52,36)-(56,48) | (40,36)-(44,48) | (48,36)-(52,48) |
| left_arm | (40,48)-(44,52) | (36,48)-(40,52) | (36,52)-(40,64) | (44,52)-(48,64) | (32,52)-(36,64) | (40,52)-(44,64) |
| left_sleeve | (56,48)-(60,52) | (52,48)-(56,52) | (52,52)-(56,64) | (60,52)-(64,64) | (48,52)-(52,64) | (56,52)-(60,64) |
| right_leg | (8,16)-(12,20) | (4,16)-(8,20) | (4,20)-(8,32) | (12,20)-(16,32) | (0,20)-(4,32) | (8,20)-(12,32) |
| right_pants | (8,32)-(12,36) | (4,32)-(8,36) | (4,36)-(8,48) | (12,36)-(16,48) | (0,36)-(4,48) | (8,36)-(12,48) |
| left_leg | (24,48)-(28,52) | (20,48)-(24,52) | (20,52)-(24,64) | (28,52)-(32,64) | (16,52)-(20,64) | (24,52)-(28,64) |
| left_pants | (8,48)-(12,52) | (4,48)-(8,52) | (4,52)-(8,64) | (12,52)-(16,64) | (0,52)-(4,64) | (8,52)-(12,64) |

Slim — only arm/sleeve rows differ (all other rows identical to wide) [jar-constants]:

| Part | top | bottom | front | back | left | right |
|---|---|---|---|---|---|---|
| right_arm (3 wide) | (47,16)-(50,20) | (44,16)-(47,20) | (44,20)-(47,32) | (51,20)-(54,32) | (40,20)-(44,32) | (47,20)-(51,32) |
| right_sleeve | (47,32)-(50,36) | (44,32)-(47,36) | (44,36)-(47,48) | (51,36)-(54,48) | (40,36)-(44,48) | (47,36)-(51,48) |
| left_arm (3 wide) | (39,48)-(42,52) | (36,48)-(39,52) | (36,52)-(39,64) | (43,52)-(46,64) | (32,52)-(36,64) | (39,52)-(43,64) |
| left_sleeve | (55,48)-(58,52) | (52,48)-(55,52) | (52,52)-(55,64) | (59,52)-(62,64) | (48,52)-(52,64) | (55,52)-(59,64) |

Corroboration [pack-texture]: in pack `player/wide/steve.png` (64×64), row y=12 segments WEST/NORTH/EAST/SOUTH = hair-side / skin+eyes (white sclera + blue iris at segment offsets 1-2 and 5-6) / hair-side / all-hair — confirming front=NORTH segment (8,8)-(16,16) and back=SOUTH. Slim steve head rows are pixel-identical (head unchanged), as the geometry requires.

Textures: jar `player/wide/steve.png` + `player/slim/steve.png` 64×64 [pack-texture]; pack same names under `minecraft-assets-26.4/assets/minecraft/textures/entity/player/{wide,slim}/` 64×64 [pack-texture]. Legacy 64×32 skins are **not** handled by this geometry (texture size is hard-coded 64×64 in the layer registration) [jar-constants] — if the clone accepts 64×32 skins it needs its own conversion to the layout above [public-layout].

Optional extra layer found (not core skin): `PLAYER_EARS` (`PlayerEarsModel.createEarsLayer()`): wide player mesh cleared, then `left_ear`/`right_ear` children of head, shared builder texOffs (24,0), box (−3,−6,−1)/(6,6,1) deform 1.0, poses (−6,−6,0) and (6,−6,0), texture 64×64 [jar-constants]. A `PLAYER_CAPE` layer also exists [jar-constants] — cape geometry not extracted (out of scope).

## 6. Sheep (base) + wool/fur layer — texture 64×32 [jar-constants]

Registration [jar-constants]: `SHEEP = SheepModel.createBodyLayer()` → `QuadrupedModel.createBodyMesh(12, false, true, NONE)`, then head and body replaced. Legs come from the helper with legSize=12 (leg y = 24−12 = 12, box height 12); right-leg builder mirror=true (bool2), left-leg builder mirror=false (bool1).

| Part | Parent | Pose | Base rot | Boxes: offset / size / texOffs → footprint / mirror / deform |
|---|---|---|---|---|
| `head` (replaced) | root | (0, 6, −8) | — | (−3,−4,−6) / (6,6,8) / (0,0) → (0,0)-(28,14) / false / NONE |
| `body` (replaced) | root | (0, 5, 2) | xRot=π/2 | (−4,−10,−7) / (8,16,6) / (28,8) → (28,8)-(56,30) / false / NONE |
| `right_hind_leg` | root | (−3, 12, 7) | — | (−2,0,−2) / (4,12,4) / (0,16) → (0,16)-(16,32) / true |
| `left_hind_leg` | root | (3, 12, 7) | — | same / false |
| `right_front_leg` | root | (−3, 12, −5) | — | same / true |
| `left_front_leg` | root | (3, 12, −5) | — | same / false |

Face rects [jar-constants]: head bottom (8,0)-(14,8), top (14,0)-(20,8), WEST (0,8)-(8,14), NORTH (8,8)-(14,14), EAST (14,8)-(22,14), SOUTH (22,8)-(28,14); body bottom (34,8)-(42,14), top (42,8)-(50,14), WEST (28,14)-(34,30), NORTH (34,14)-(42,30), EAST (42,14)-(48,30), SOUTH (48,14)-(56,30); leg as cow leg (dy=12) above.

### Wool layer (`sheep_wool.png`) and undercoat (`sheep_wool_undercoat.png`) [jar-constants]

Two distinct geometry slots, both rendered with `SheepFurModel` parts:

- `SHEEP_WOOL = SheepFurModel.createFurLayer()` (texture 64×32) — the inflated wool geometry:
  - `head` pose (0,6,−8): box (−3,−4,−4)/(6,6,6)/(0,0)→(0,0)-(24,12), **deform 0.6** (effective min (−3.6,−4.6,−4.6), size 7.2³).
  - `body` pose (0,5,2), xRot=π/2: box (−4,−10,−7)/(8,16,6)/(28,8)→(28,8)-(56,30), **deform 1.75** (effective size (11.5,19.5,9.5)).
  - legs (one shared builder, mirror=false): box (−2,0,−2)/(4,6,4)/(0,16)→(0,16)-(16,26), **deform 0.5**, poses (±3,12,7)/(±3,12,−5). Note leg box height is 6 here (vs 12 base) — with deform the effective leg is 7 tall; the fur layer only covers the upper leg.
  - Face rects are computed from the **undeformed** texOffs/size per §1 (deform does not change UVs) [jar-constants]: fur head bottom (6,0)-(12,6), top (12,0)-(18,6), WEST (0,6)-(6,12), NORTH (6,6)-(12,12), EAST (12,6)-(18,12), SOUTH (18,6)-(24,12); fur leg = pig leg rects (dy=6).
- `SHEEP_WOOL_UNDERCOAT = SheepModel.createBodyLayer()` — i.e. the **base (uninflated) sheep geometry above**, rendered with `sheep_wool_undercoat.png` [jar-constants: LayerDefinitions local-slot mapping; SheepWoolUndercoatLayer bakes ModelLayers.SHEEP_WOOL_UNDERCOAT with a SheepFurModel instance]. Do not inflate the undercoat.
- Render behaviour separating them [jar-constants: SheepWoolLayer/SheepWoolUndercoatLayer bytecode]: wool layer hidden when sheared, tinted by wool colour; undercoat layer is the dark layer shown instead. Clone may simplify, but geometry must stay as above.

Textures: jar `sheep/sheep.png`, `sheep/sheep_wool.png`, `sheep/sheep_wool_undercoat.png`, all 64×32 [pack-texture]; pack same names 64×32 [pack-texture]. (Task wording "sheep_fur" = the wool texture/layer above; the file is `sheep_wool.png`, the model class is SheepFurModel.)

## 7. Chicken (temperate) — texture 64×32 [jar-constants]

Registration: `CHICKEN = ChickenModel.createBodyLayer()` → `createBaseChickenModel()`, texture (64,32). ChickenModel does **not** extend QuadrupedModel; part names are fetched in its constructor (`head`, `right_leg`, `left_leg`, `right_wing`, `left_wing` — `body`/`beak`/`red_thing` stay reachable as tree children) [jar-constants].

| Part | Parent | Pose (pivot) | Base rot | Boxes: offset / size / texOffs → footprint |
|---|---|---|---|---|
| `head` | root | (0, 15, −4) | — | (−2,−6,−2) / (4,6,3) / (0,0) → (0,0)-(14,9) |
| `beak` | `head` | (0,0,0) ZERO | — | (−2,−4,−4) / (4,2,2) / (14,0) → (14,0)-(26,4) |
| `red_thing` (wattle) | `head` | (0,0,0) ZERO | — | (−1,−2,−3) / (2,2,2) / (14,4) → (14,4)-(22,8) |
| `body` | root | (0, 16, 0) | xRot=π/2 | (−3,−4,−3) / (6,8,6) / (0,9) → (0,9)-(24,23) |
| `right_leg` | root | (−2, 19, 1) | — | shared builder: (−1,0,−3) / (3,5,3) / (26,0) → (26,0)-(38,8) |
| `left_leg` | root | (1, 19, 1) | — | same shared builder |
| `right_wing` | root | (−4, 13, 0) | — | (0,0,−3) / (1,4,6) / (24,13) → (24,13)-(38,23) |
| `left_wing` | root | (4, 13, 0) | — | (−1,0,−3) / (1,4,6) / (24,13) → (24,13)-(38,23) (same texOffs, no mirror; box offset mirrors the geometry) |

All chicken builders: mirror=false, deform=NONE [jar-constants].

Face rects [jar-constants]: head bottom (3,0)-(7,3), top (7,0)-(11,3), WEST (0,3)-(3,9), NORTH (3,3)-(7,9), EAST (7,3)-(10,9), SOUTH (10,3)-(14,9); beak bottom (16,0)-(20,2), top (20,0)-(24,2), WEST (14,2)-(16,4), NORTH (16,2)-(20,4), EAST (20,2)-(22,4), SOUTH (22,2)-(26,4); red_thing bottom (16,4)-(18,6), top (18,4)-(20,6), WEST (14,6)-(16,8), NORTH (16,6)-(18,8), EAST (18,6)-(20,8), SOUTH (20,6)-(22,8); body bottom (6,9)-(12,15), top (12,9)-(18,15), WEST (0,15)-(6,23), NORTH (6,15)-(12,23), EAST (12,15)-(18,23), SOUTH (18,15)-(24,23); leg bottom (29,0)-(32,3), top (32,0)-(35,3), WEST (26,3)-(29,8), NORTH (29,3)-(32,8), EAST (32,3)-(35,8), SOUTH (35,3)-(38,8); wing bottom (30,13)-(31,19), top (31,13)-(32,19), WEST (24,19)-(30,23), NORTH (30,19)-(31,23), EAST (31,19)-(37,23), SOUTH (37,19)-(38,23).

Textures: jar `chicken/temperate_chicken.png` 64×32 [pack-texture]; pack `chicken/chicken_temperate.png` 64×32 [pack-texture]. Warm chicken: no `WarmChickenModel` class in 1.21.11 mappings → temperate geometry with `warm_chicken.png`/`chicken_warm.png` [jar-constants]. Cold chicken differs — §8.

## 8. Variant deltas (1.21.11 adds cold/warm biome variants) [jar-constants]

- **ColdPig** (`ColdPigModel.createBodyLayer(NONE)`, 64×64): base pig mesh, then `body` **replaced** (pose (0,11,2), xRot=π/2 as base) with two boxes: (−5,−10,−7)/(10,16,8)/(28,8)→(28,8)-(64,32) deform NONE, plus (−5,−10,−7)/(10,16,8)/(28,32)→(28,32)-(64,56) deform 0.5 (inflated outer shell using the lower texture half). Head/legs = base pig.
- **WarmCow** (`WarmCowModel.createBodyLayer()`, 64×64): base cow mesh, `head` replaced (pose (0,4,−8)) with boxes: (−4,−4,−6)/(8,8,6)/(0,0); (−3,1,−7)/(6,3,1)/(1,33) nose; (−8,−3,−5)/(4,2,2)/(27,0) ear; (−8,−5,−5)/(2,2,2)/(39,0) horn tip; then `mirror()` ON: (4,−3,−5)/(4,2,2)/(27,0) ear, (6,−5,−5)/(2,2,2)/(39,0) horn tip; then `mirror(false)`. So warm cow has **ear boxes (4×2×2) + horn-tip boxes (2×2×2) inside the head part**, the right pair mirrored. Body/legs = base cow.
- **ColdCow** (`ColdCowModel.createBodyLayer()`, 64×64): base cow mesh; `body` replaced (pose (0,5,2), xRot=π/2): (−6,−10,−7)/(12,18,10)/(20,32)→(20,32)-(64,52) deform 0.5, (−6,−10,−7)/(12,18,10)/(18,4)→(18,4)-(62,32), tail (−2,2,−8)/(4,6,1)/(52,0). `head` replaced (pose (0,4,−8)): (−4,−4,−6)/(8,8,6)/(0,0), nose (−3,1,−7)/(6,3,1)/(9,33). **Horns become child parts of head**: `right_horn` pose offsetAndRotation(−4.5,−2.5,−3.5, xRot=1.5708,0,0), box (−1.5,−4.5,−0.5)/(2,6,2)/(0,40)→(0,40)-(8,48); `left_horn` pose offsetAndRotation(5.5,−2.5,−5, xRot=1.5708,0,0), box (−1.5,−3,−0.5)/(2,6,2)/(0,32)→(0,32)-(8,40). Legs = base cow.
- **ColdChicken** (`ColdChickenModel.createBodyLayer()`, 64×32): base chicken mesh; `body` replaced (pose (0,16,0), xRot=π/2): (−3,−4,−3)/(6,8,6)/(0,9) plus a second box **(0,3,−1)/(0,3,5)/(38,9)** — dx=0 as extracted (degenerate flat box; see gaps). `head` replaced (pose (0,15,−4)): (−2,−6,−2)/(4,6,3)/(0,0), (−3,−7,−2.015)/(6,3,4)/(44,0). ⚠ Replacement discards the base head's `beak`/`red_thing` children (they were children of the replaced part) — cold chicken renders beak/wattle from the head texture boxes only, in vanilla [jar-constants]. Legs/wings = base chicken.

## 9. Babies (note only — out of v0.10 scope) [jar-constants]

Baby layers are **not** separate geometry: `*_BABY = <base LayerDefinition>.apply(<Model>.BABY_TRANSFORMER)` (MeshTransformer scaling part poses), same texture size as adult. Extracted transformer constants (constructor args; semantics not derived here): Pig `(false, 4.0, 4.0, {"head"})`; Cow `(false, 8.0, 6.0, {"head"})`; Sheep `(false, 8.0, 4.0, 2.0, 2.0, 24.0, {"head"})`; Chicken `(false, 5.0, 2.0, 2.0, 1.99, 24.0, {"head","beak","red_thing"})` [jar-constants: <clinit> bytecode]. Chicken/Sheep baby wool/undercoat layers apply the same transformer to the wool/undercoat definitions [jar-constants]. Confirms §2 warning about pack baby texture sizes.

## 10. Confidence, gaps, concerns

Per-entity confidence:

| Entity | Confidence | Basis |
|---|---|---|
| Player (wide+slim) | **Extracted** | Full bytecode of HumanoidModel.createMesh + PlayerModel.createMesh + LayerDefinitions registration (deform NONE, slim flag); face-rect formula verified in ModelPart$Cube constructor; front segment corroborated by steve.png pixels [pack-texture] |
| Pig | **Extracted** | createBasePigModel + QuadrupedModel helper bytecode; all constants literal |
| Cow | **Extracted** | createBaseCowModel bytecode literal |
| Sheep + fur/undercoat | **Extracted** | SheepModel + SheepFurModel + LayerDefinitions slot mapping for the two wool layers |
| Chicken | **Extracted** | createBaseChickenModel bytecode literal |
| ColdPig/ColdCow/WarmCow/ColdChicken | **Extracted** | Their own createBodyLayer bytecode read in full |

Gaps / what would confirm further:

1. **No decompiler was available** (no JDK/`javap` on PATH). Extraction used a hand-written bytecode walker; numbers are mechanical, but branch/mirror semantics were read by hand from the instruction stream. A visual smoke test in the clone (especially Steve front/back orientation and one mirrored leg) is the cheapest confirmation. Front=eyes segment is already pixel-corroborated [pack-texture].
2. **ColdChicken dx=0 box** `(0,3,-1)/(0,3,5)/(38,9)` [jar-constants] — reproduced exactly as in bytecode; degenerate width may be intentional (flat tail plane) or a vanilla quirk. Confirm visually if cold chicken is implemented; do not "fix" silently.
3. **WarmCow mirror toggles** are recorded per box [jar-constants]; if the clone's builder API lacks mid-builder mirror switching, bake the flag per-cube.
4. **Runtime animation not extracted** beyond pivots: head pitch/yaw, limb swing phases, sheep eat head offset, chicken wing/head anim, player arm pose logic live in setupAnim/renderer classes — only geometry was in scope. PartPose offsets in the tables are the pivots those animations rotate around [jar-constants].
5. **Mooshroom**: no model class in mappings; pack/jar ship mooshroom textures at cow size [pack-texture]. Which layer the mooshroom renderer bakes was not traced — assumed CowModel slot, **unverified**.
6. **Pack name drift**: 26.4 pack renames textures (`pig_temperate.png` vs jar `temperate_pig.png`, chicken likewise) and adds reduced-size baby textures [pack-texture]. Geometry/texture-size constants above are 1.21.11-jar values; the clone should resolve textures by its pack profile and normalize UVs by the jar texture_size (64×64 / 64×32), scaling for baby files if used.
7. The v0.9 profile pack copy could not be opened during listing (file locked, same byte size 434,193,817 as the v0.3 copy read successfully) [pack-texture] — re-list it if the v0.9 build must be the source of truth.
