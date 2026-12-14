# Vanilla entity models — creeper + spider geometry (1.21.11)

Task: exact model part tables for `CreeperModel` and `SpiderModel` for the
clean-room Rust clone, in the format of
`.superpowers/sdd/2026-12-13-v0.10-engine-models/entity-models-report.md`
§§3/4/6 (pig/cow/sheep/chicken). Implementation-ready: a `creeper_model()` /
`spider_model()` in `src/entity.rs` can be transcribed from §§3–4 + §6 below
without re-reading bytecode.

Read-only research: no source file was edited; this report is the only file
written. Anti-loop rule honoured: **one** disassembly pass over each class
(`hea`, `hfl`), no re-runs; ambiguous items are marked TODO with the exact
re-check method in §7, not re-extracted.

## Sources and method

| Source | What was taken from it |
|---|---|
| Local jar `C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar` | Bytecode of `CreeperModel` (obf `hea`) and `SpiderModel` (obf `hfl`); jar texture paths/dimensions (§2.1) [jar-constants]/[pack-texture] |
| Mojang mappings `%LOCALAPPDATA%\Temp\opencode\client-1.21.11.txt` | Obfuscated→named: `CreeperModel`=`hea` (fields `head`→b, `rightHindLeg`→c, `leftHindLeg`→d, `rightFrontLeg`→e, `leftFrontLeg`→f; `createBodyLayer(CubeDeformation)`→`a`, `setupAnim(CreeperRenderState)`→`a`); `SpiderModel`=`hfl` (string constants `BODY_0`→b, `BODY_1`→c, `RIGHT/LEFT_MIDDLE_FRONT_LEG`→d/e, `RIGHT/LEFT_MIDDLE_HIND_LEG`→f/g; fields `head`→h, `rightHindLeg`→i, `leftHindLeg`→j, `rightMiddleHindLeg`→k, `leftMiddleHindLeg`→l, `rightMiddleFrontLeg`→m, `leftMiddleFrontLeg`→n, `rightFrontLeg`→q, `leftFrontLeg`→r; `createSpiderBodyLayer()`→`a`, `setupAnim(LivingEntityRenderState)`→`a`); `CubeListBuilder`=`hdl` (`mirror()`→`a()Lhdl;`, `mirror(boolean)`→`a(Z)`, `texOffs`→`a(II)`, `addBox` overloads→`a(FFFFFF)` / `a(FFFFFFLhdk;)`); `LivingEntityRenderState`=`ieh` fields `yRot`→au, `xRot`→av, `walkAnimationPos`→ax, `walkAnimationSpeed`→ay; `CreeperRenderState`=`icy` adds `swelling`→a, `isPowered`→b [jar-constants] |
| Bytecode walker `%LOCALAPPDATA%\Temp\opencode\disasm.py`, run **once** as `python disasm.py hea hfl` from that temp dir | Every `texOffs`/`addBox`/`PartPose` constant, every `LayerDefinition.create(mesh,W,H)` argument, and the full `setupAnim` instruction streams quoted in §§3–5. `ldc`/push constants are the evidence for every number [jar-constants] |
| Pack zip `..\resourcepacks-shared\minecraft-assets-26.4.zip` (434,193,817 bytes), listed with `tar -tf` filtered on `entity/creeper` / `entity/spider`, PNG IHDR dimensions read from the zip entries | Pack texture key names + dimensions in §2.2 [pack-texture]. Entries live under the outer prefix `minecraft-assets-26.4/assets/minecraft/textures/entity/…` |
| `src/entity.rs` (read before writing §§3–6) | Transcription conventions to mirror: `pig_model()`/`cow_model()` part order (= vanilla creation order), `NO_ROT`/`X_ROT_90` rotation constants, `bx(offset,size,uv_footprint,mirror)` / `bx_deformed(…,deform)` helpers, `EntityKind::texture_size()` / `pack_texture_keys()` match arms, `pose_at()` additive-on-base-rotation contract |

Tagging rule (same as the v0.10 report): **[jar-constants]** = read from jar
bytecode/mappings (or arithmetic directly on those values, e.g. face rects
and footprints derived by the §1 formula), **[pack-texture]** = read from a
texture file (path, pixel dimensions). A section-level tag on a table covers
every datum in that table unless a cell says otherwise.

## 1. Conventions (recap — full text in v0.10 report §1)

- Units are vanilla **model pixels** (16 px = 1 block). A part's
  `PartPose.offset(x,y,z)` / `offsetAndRotation(x,y,z,xRot,yRot,zRot)` is its
  **pivot** + base rotation. Part-space Y points **down**; model front is
  **−Z** for both models here (creeper head/front-legs at z<0, spider head at
  z=−3, front legs at z=−1).
- A box is `addBox(x,y,z,dx,dy,dz[, deform])` after `texOffs(u,v)`:
  `(x,y,z)` is the min corner in part space, `(dx,dy,dz)` the size. Footprint
  rect = `(u, v) − (u+2dz+2dx, v+dz+dy)` in texture px. This footprint is
  exactly what `EntityBox::uv` stores in the Rust clone.
- **Face rect formula** [jar-constants, re-verified in `entity.rs`
  `face_rects_px`]: bottom/DOWN `(u+dz,v)−(u+dz+dx,v+dz)`; top/UP
  `(u+dz+dx,v)−(u+dz+2dx,v+dz)`; WEST `(u,v+dz)−(u+dz,v+dz+dy)`; NORTH/front
  `(u+dz,v+dz)−(u+dz+dx,v+dz+dy)`; EAST `(u+dz+dx,v+dz)−(u+2dz+dx,v+dz+dy)`;
  SOUTH/back `(u+2dz+dx,v+dz)−(u+2dz+2dx,v+dz+dy)`.
- **Mirror** is a builder flag (`mirror()` = `mirror(true)`): it does not
  move the box; the texture is flipped horizontally (Rust: `bx(…, true)`
  flips U inside each face rect).
- **Deform**: effective box min = offset−g, size = size+2g per axis; UVs
  always use the undeformed size. `addBox(FFFFFF)` (6 floats, no deformation
  argument) = deform 0; `addBox(FFFFFFLhdk;)` passes the caller's
  `CubeDeformation` through unchanged.
- All parts of both models are **root children** — no part is a child of
  another part — so the Rust flattening rule used for pig/cow needs no
  offset accumulation: every pivot below is already in root model space.

## 2. Texture inventory

Texture **sizes** are the `LayerDefinition.create(mesh, W, H)` arguments at
the end of each `create*` method [jar-constants]; file dimensions below
corroborate them [pack-texture].

**Both models are 64×32** (creeper `LayerDefinition.create(mesh, 64, 32)` at
bytecode @181–186 of `hea.a(Lhdk;)`; spider `create(mesh, 64, 32)` at @363–368
of `hfl.a()`).

### 2.1 In the 1.21.11 jar [pack-texture]

| Entity | Jar path | Px |
|---|---|---|
| Creeper | `assets/minecraft/textures/entity/creeper/creeper.png` | 64×32 |
| Creeper (charged/armor overlay texture) | `assets/minecraft/textures/entity/creeper/creeper_armor.png` | 64×32 |
| Spider | `assets/minecraft/textures/entity/spider/spider.png` | 64×32 |
| Cave spider | `assets/minecraft/textures/entity/spider/cave_spider.png` | 64×32 |
| Spider eyes (emissive overlay texture) | `assets/minecraft/textures/entity/spider_eyes.png` | 64×32 |

### 2.2 In the clone pack `minecraft-assets-26.4.zip` [pack-texture]

Verified with `tar -tf ..\resourcepacks-shared\minecraft-assets-26.4.zip`
filtered on `entity/creeper` and `entity/spider`. Prefix inside zip:
`minecraft-assets-26.4/assets/minecraft/textures/entity/…`. Loader keys are
the path after `textures/` (the form `EntityKind::pack_texture_keys()`
returns):

| Entity | Pack paths (loader keys) | Px |
|---|---|---|
| Creeper | `entity/creeper/creeper.png`, `entity/creeper/creeper_armor.png` | 64×32 each |
| Spider | `entity/spider/spider.png` | 64×32 |
| Cave spider | `entity/spider/cave_spider.png` | 64×32 |
| Spider eyes | `entity/spider/spider_eyes.png` (pack nests it under `spider/`; the jar keeps it at `entity/spider_eyes.png`) | 64×32 |

So the two primary keys for the clone are **`entity/creeper/creeper.png`**
and **`entity/spider/spider.png`**, both 64×32 — matching the jar
`LayerDefinition` sizes, no UV rescaling needed for the base textures.
Cave-spider geometry/scale was **not** extracted (out of scope; see §7
TODO-4) — only its texture existence/dimensions are verified above.

## 3. Creeper — texture 64×32 [jar-constants]

Registration: `CreeperModel.createBodyLayer(CubeDeformation deform)` (obf
`hea.a(Lhdk;)Lhdm;`) → builds the mesh below → `LayerDefinition.create(mesh,
64, 32)`. Every `addBox` uses the 7-argument overload
`addBox(…, deform)` with the caller's `deform` unchanged. **No `mirror()`
call occurs anywhere in the method** — every box is `mirror=false`. Whether
the vanilla `CREEPER` layer registration passes `CubeDeformation.NONE`
(the expected value) was not read in this pass — see §7 TODO-1. The table
records deform as "param" (= 0 under `NONE`).

Parts, in vanilla creation order (= Rust `parts[]` order, cf. `pig_model()`):

| Part | Parent | Pose (pivot x,y,z) | Base rot (xRot,yRot,zRot) | Boxes: offset (x,y,z) / size (dx,dy,dz) / texOffs (u,v) → footprint rect / mirror / deform |
|---|---|---|---|---|
| `head` | root | (0, 6, 0) | (0,0,0) | (−4,−8,−4) / (8,8,8) / (0,0) → (0,0)-(32,16) / false / param |
| `body` | root | (0, 6, 0) | (0,0,0) | (−4,0,−2) / (8,12,4) / (16,16) → (16,16)-(40,32) / false / param |
| `right_hind_leg` | root | (−2, 18, 4) | (0,0,0) | shared leg builder: (−2,0,−2) / (4,6,4) / (0,16) → (0,16)-(16,26) / false / param |
| `left_hind_leg` | root | (2, 18, 4) | (0,0,0) | same shared builder |
| `right_front_leg` | root | (−2, 18, −4) | (0,0,0) | same shared builder |
| `left_front_leg` | root | (2, 18, −4) | (0,0,0) | same shared builder |

Notes:

- **6 parts, 6 boxes.** No `X_ROT_90` anywhere: unlike the quadrupeds, the
  creeper `body` is built upright (box 8 wide × 12 tall × 4 deep at pivot
  y=6, spanning root y=6..18), head and body share pivot (0,6,0).
- Feet bottom out at root y=18+6=**24**, and head top is at root y=6−8=−2,
  so the existing clone normalisation (`(24−y)/16` above the feet point)
  applies unchanged; model height above feet = (24−(−2))/16 = 1.625 blocks.
- All four legs share **one** builder instance (`astore_3`): one box
  definition, four pivots.

Face rects for the three distinct boxes (formula §1) [jar-constants]:

- Head: bottom (8,0)-(16,8), top (16,0)-(24,8), WEST (0,8)-(8,16), NORTH (8,8)-(16,16), EAST (16,8)-(24,16), SOUTH (24,8)-(32,16).
- Body: bottom (20,16)-(28,20), top (28,16)-(36,20), WEST (16,20)-(20,32), NORTH (20,20)-(28,32), EAST (28,20)-(32,32), SOUTH (32,20)-(40,32).
- Leg: bottom (4,16)-(8,20), top (8,16)-(12,20), WEST (0,20)-(4,26), NORTH (4,20)-(8,26), EAST (8,20)-(12,26), SOUTH (12,20)-(16,26). (Identical to the pig leg rects.)

### 3.1 Constructor field-swap quirk (must read before wiring `setupAnim`)

The `<init>` bytecode assigns part names to fields **crossed** [jar-constants]:

| Literal part fetched in `<init>` | Stored into field (mappings name) | Field obf |
|---|---|---|
| `"right_hind_leg"` | `leftHindLeg` | hea.d |
| `"left_hind_leg"` | `rightHindLeg` | hea.c |
| `"right_front_leg"` | `leftFrontLeg` | hea.f |
| `"left_front_leg"` | `rightFrontLeg` | hea.e |

`setupAnim` then drives legs **by field**, so the phases in §5 are stated
below by *actual part name* (after applying this swap). Transcribing by
part name yields the standard quadruped diagonal pairing; transcribing by
field name literally into a part-name-indexed Rust table would flip the
gait. This is a vanilla quirk to reproduce in effect, not in field naming.

## 4. Spider — texture 64×32 [jar-constants]

Registration: `SpiderModel.createSpiderBodyLayer()` (obf `hfl.a()Lhdm;`,
no arguments) → `LayerDefinition.create(mesh, 64, 32)`. All boxes use the
6-float `addBox(FFFFFF)` overload → **deform 0 everywhere**. A local
`15` is stored at method entry (`istore_2`, @13–15) but every pose below
pushes the literal `15.0`, so no constant needs resolving.

Leg builders [jar-constants]: two builders, both `texOffs(18, 0)`:

- **Right builder** (`astore_3`): `addBox(−15,−1,−1, 16,2,2)` — a flat
  16×2×2 segment extending −X from the pivot. No mirror call. Used for all
  four right legs.
- **Left builder** (stored in local 4 at @179): `mirror()` (@163,
  `hdl.a()Lhdl;` — no-arg `a` in `hdl` is `mirror()` per mappings line 26,
  confirmed by descriptor), then `addBox(−1,−1,−1, 16,2,2)` — the same
  segment extending +X. **`mirror=true` for this builder only**, i.e. all
  four left legs. The mirrored x-offset (−1 vs −15) is geometric; the
  mirror flag additionally flips U per face in the renderer.

Two angle locals are stored before the leg poses: local 5 =
`0.7853981852531433` (π/4) and local 6 = `0.39269909262657166` (π/8)
[fstore @181–187]; poses below write them out as literals.

Parts, in vanilla creation order (= Rust `parts[]` order):

| Part | Parent | Pose (pivot x,y,z) | Base rot (xRot,yRot,zRot) rad | Boxes: offset / size / texOffs → footprint / mirror / deform |
|---|---|---|---|---|
| `head` | root | (0, 15, −3) | (0,0,0) | (−4,−4,−8) / (8,8,8) / (32,4) → (32,4)-(64,20) / false / 0 |
| `body0` | root | (0, 15, 0) | (0,0,0) | (−3,−3,−3) / (6,6,6) / (0,0) → (0,0)-(24,12) / false / 0 |
| `body1` | root | (0, 15, 9) | (0,0,0) | (−5,−4,−6) / (10,8,12) / (0,12) → (0,12)-(44,32) / false / 0 |
| `right_hind_leg` | root | (−4, 15, 2) | (0, 0.7853981852531433, −0.7853981852531433) | right builder (−15,−1,−1) / (16,2,2) / (18,0) → (18,0)-(54,4) / false / 0 |
| `left_hind_leg` | root | (4, 15, 2) | (0, −0.7853981852531433, 0.7853981852531433) | left builder (−1,−1,−1) / (16,2,2) / (18,0) → (18,0)-(54,4) / **true** / 0 |
| `right_middle_hind_leg` | root | (−4, 15, 1) | (0, 0.39269909262657166, −0.5811946392059326) | right builder (same box) / false |
| `left_middle_hind_leg` | root | (4, 15, 1) | (0, −0.39269909262657166, 0.5811946392059326) | left builder (same box) / **true** |
| `right_middle_front_leg` | root | (−4, 15, 0) | (0, −0.39269909262657166, −0.5811946392059326) | right builder / false |
| `left_middle_front_leg` | root | (4, 15, 0) | (0, 0.39269909262657166, 0.5811946392059326) | left builder / **true** |
| `right_front_leg` | root | (−4, 15, −1) | (0, −0.7853981852531433, −0.7853981852531433) | right builder / false |
| `left_front_leg` | root | (4, 15, −1) | (0, 0.7853981852531433, 0.7853981852531433) | left builder / **true** |

Notes:

- **11 parts, 11 boxes** (one box per part). Part-name strings are the
  literals `"body0"`/`"body1"` (@56/@93; mappings constants `BODY_0`/`BODY_1`)
  and `"right_middle_hind_leg"` etc. as tabulated.
- No part uses `X_ROT_90`; head/body0/body1 have zero base rotation. The
  eight legs carry the model's only base rotations, all `(xRot=0, yRot, zRot)`
  pairs: yRot splays the leg fore/aft (±π/4 hind/front pairs, ±π/8 middle
  pairs), zRot raises/drops the segment (±π/4 outer pairs,
  ±0.5811946392059326 middle pairs — literal constant as extracted; do not
  round it to a "nice" angle).
- **Ground-offset caution**: the legs are rotated segments, so no box
  bottom defines a feet plane (contrast creeper/pig/cow above, §7 TODO-2).
  Head/body boxes span root y=11..19.

Face rects for the four distinct boxes (formula §1) [jar-constants]:

- Head (texOffs 32,4; 8×8×8): bottom (40,4)-(48,12), top (48,4)-(56,12), WEST (32,12)-(40,20), NORTH (40,12)-(48,20), EAST (48,12)-(56,20), SOUTH (56,12)-(64,20).
- Body0 (0,0; 6×6×6): bottom (6,0)-(12,6), top (12,0)-(18,6), WEST (0,6)-(6,12), NORTH (6,6)-(12,12), EAST (12,6)-(18,12), SOUTH (18,6)-(24,12).
- Body1 (0,12; 10×8×12): bottom (12,12)-(22,24), top (22,12)-(32,24), WEST (0,24)-(12,32), NORTH (12,24)-(22,32), EAST (22,24)-(32,32), SOUTH (32,24)-(44,32).
- Leg (18,0; 16×2×2, both builders): bottom (20,0)-(36,2), top (36,0)-(52,2), WEST (18,2)-(20,4), NORTH (20,2)-(36,4), EAST (36,2)-(38,4), SOUTH (38,2)-(54,4).

## 5. Pose drives (`setupAnim`) [jar-constants]

Common inputs (both models): `p = walkAnimationPos * 0.6661999821662903`
(bytecode local), `s = walkAnimationSpeed`. Head look is identical in both
models and matches the clone's existing `head_rot` in `pose_at`:
`head.yRot = yRot(deg) * 0.01745329238474369`,
`head.xRot = xRot(deg) * 0.01745329238474369` (putfield `hdg.f` / `hdg.e`
respectively). No other head/body part is touched by either `setupAnim`.

### 5.1 Creeper (`hea.a(Licy;)`, CreeperRenderState)

Legs — `xRot` is **overwritten** (`putfield`, not +=; base rotations are 0
so overwrite ≡ additive here). Stated by actual part name (after the §3.1
field swap; phase grouped by the field each part is stored in):

| Part (actual) | Via field | Formula |
|---|---|---|
| `left_hind_leg` | hea.c | `xRot = cos(p) * 1.399999976158142 * s` |
| `right_front_leg` | hea.f | `xRot = cos(p) * 1.399999976158142 * s` |
| `right_hind_leg` | hea.d | `xRot = cos(p + 3.1415927410125732) * 1.399999976158142 * s` |
| `left_front_leg` | hea.e | `xRot = cos(p + 3.1415927410125732) * 1.399999976158142 * s` |

i.e. the usual quadruped trot: diagonal pairs (left_hind + right_front) in
phase, (right_hind + left_front) antiphase, amplitude 1.4·speed — identical
to the pig/cow/sheep drives already in `pose_at`. `body` is never rotated.

**Fuse/swell is not in `setupAnim`.** `CreeperRenderState` carries
`swelling` (field `a`) and `isPowered` (field `b`) [jar-constants:
mappings], but `CreeperModel.setupAnim` never reads them — the swell
(uniform model scale) and the charged overlay are applied renderer-side.
The clone should scale the whole creeper model by its own swell factor;
the exact renderer formula was not extracted (see §7 TODO-3). There is no
attack animation in creeper `setupAnim` either.

### 5.2 Spider (`hfl.a(Lieh;)`, LivingEntityRenderState)

Eight wave locals are computed first (locals 4–11; `p` as above, note the
**doubled** argument `2p` versus the creeper):

| Local | Formula |
|---|---|
| L4 | `cos(2p − 0) * 0.4000000059604645 * s` |
| L5 | `cos(2p + π) * 0.4… * s` |
| L6 | `cos(2p + π/2) * 0.4… * s` |
| L7 | `cos(2p + 4.71238899230957) * 0.4… * s` (3π/2) |
| L8 | `abs(sin(2p − 0)) * 0.4… * s` |
| L9 | `abs(sin(2p + π)) * 0.4… * s` |
| L10 | `abs(sin(2p + π/2)) * 0.4… * s` |
| L11 | `abs(sin(2p + 4.71238899230957)) * 0.4… * s` |

(π = 3.1415927410125732, π/2 = 1.5707963705062866 as literal `ldc`
constants; multiplication order in bytecode is `trig * 0.4`, then
`Math.abs` for the sin family, then `* speed` — value-identical to the
table above.)

Application — every leg's `yRot` and `zRot` is **adjusted** (`dup; getfield;
fload; fsub/fadd; putfield`), i.e. delta on top of the §4 base rotation,
which is exactly the clone's additive `pose_at` contract (base + pose):

| Leg pair | yRot wave | zRot wave | Right leg | Left leg |
|---|---|---|---|---|
| hind | L4 | L8 | `yRot −= L4`, `zRot −= L8` | `yRot += L4`, `zRot += L8` |
| middle_hind | L5 | L9 | `yRot −= L5`, `zRot −= L9` | `yRot += L5`, `zRot += L9` |
| middle_front | L6 | L10 | `yRot −= L6`, `zRot −= L10` | `yRot += L6`, `zRot += L10` |
| front | L7 | L11 | `yRot −= L7`, `zRot −= L11` | `yRot += L7`, `zRot += L11` |

`xRot` is never touched (stays at base 0); `head` gets yaw/pitch only;
`body0`/`body1` are static. There is no attack animation in spider
`setupAnim`.

## 6. Rust transcription notes (`src/entity.rs` conventions)

Part order = vanilla creation order (§§3–4 tables). Sketch, following
`pig_model()`/`cow_model()` exactly (`part(pivot, rotation, boxes)` +
`bx(offset, size, footprint_uv, mirror)`; footprints are the resolved
rects from the tables, **not** raw texOffs):

```rust
/// Creeper: 64x32, 6 parts, 6 boxes. No base rotations (NO_ROT everywhere;
/// the body is built upright, unlike the quadrupeds' X_ROT_90).
fn creeper_model() -> EntityModel {
    let leg = || bx([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0, 16, 16, 26], false);
    EntityModel { parts: vec![
        part([0.0, 6.0, 0.0], NO_ROT, vec![
            bx([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0, 0, 32, 16], false)]),
        part([0.0, 6.0, 0.0], NO_ROT, vec![
            bx([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16, 16, 40, 32], false)]),
        part([-2.0, 18.0, 4.0], NO_ROT, vec![leg()]), // right_hind_leg
        part([ 2.0, 18.0, 4.0], NO_ROT, vec![leg()]), // left_hind_leg
        part([-2.0, 18.0,-4.0], NO_ROT, vec![leg()]), // right_front_leg
        part([ 2.0, 18.0,-4.0], NO_ROT, vec![leg()]), // left_front_leg
    ]}
}
```

```rust
/// Spider: 64x32, 11 parts, 11 boxes. Leg base rotations are literal
/// (xRot=0) pairs — there is no NO_ROT/X_ROT_90 helper for them; write the
/// arrays out. Right builder box extends -X (mirror=false), left builder
/// extends +X with mirror=true.
fn spider_model() -> EntityModel {
    let right_leg = || bx([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18, 0, 54, 4], false);
    let left_leg  = || bx([ -1.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18, 0, 54, 4], true);
    EntityModel { parts: vec![
        part([0.0, 15.0, -3.0], NO_ROT, vec![
            bx([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], [32, 4, 64, 20], false)]), // head
        part([0.0, 15.0, 0.0], NO_ROT, vec![
            bx([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], [0, 0, 24, 12], false)]), // body0
        part([0.0, 15.0, 9.0], NO_ROT, vec![
            bx([-5.0, -4.0, -6.0], [10.0, 8.0, 12.0], [0, 12, 44, 32], false)]), // body1
        part([-4.0, 15.0, 2.0], [0.0,  0.7853982, -0.7853982], vec![right_leg()]), // right_hind
        part([ 4.0, 15.0, 2.0], [0.0, -0.7853982,  0.7853982], vec![left_leg()]),  // left_hind
        part([-4.0, 15.0, 1.0], [0.0,  0.3926991, -0.5811946], vec![right_leg()]), // right_middle_hind
        part([ 4.0, 15.0, 1.0], [0.0, -0.3926991,  0.5811946], vec![left_leg()]),  // left_middle_hind
        part([-4.0, 15.0, 0.0], [0.0, -0.3926991, -0.5811946], vec![right_leg()]), // right_middle_front
        part([ 4.0, 15.0, 0.0], [0.0,  0.3926991,  0.5811946], vec![left_leg()]),  // left_middle_front
        part([-4.0, 15.0,-1.0], [0.0, -0.7853982, -0.7853982], vec![right_leg()]), // right_front
        part([ 4.0, 15.0,-1.0], [0.0,  0.7853982,  0.7853982], vec![left_leg()]),  // left_front
    ]}
}
```

(Type the float literals from §§4–5 at full precision in the real code;
the sketch rounds them as the existing file rounds its pose constants.
Creeper boxes above assume `deform = NONE` pending TODO-1 — if the
registration turns out to pass a nonzero deformation, switch those `bx`
calls to `bx_deformed(…, g)`; offsets/sizes/UVs do not change.)

Supporting `entity.rs` wiring the tables imply:

- `EntityKind::texture_size()`: both new kinds → `(64, 32)` (join the
  Sheep/Chicken arm).
- `EntityKind::pack_texture_keys()`: creeper →
  `&["entity/creeper/creeper.png"]`; spider →
  `&["entity/spider/spider.png"]` (§2.2, verified).
- `pose_at()` creeper arm: head = shared `head_rot`; legs by part index
  (order above): left_hind(3) & right_front(4) ← `cos(ph)*1.4*s`,
  right_hind(2) & left_front(5) ← `cos(ph+π)*1.4*s`, exactly the existing
  quadruped branch with `ph = walk_pos*0.6662`.
- `pose_at()` spider arm: head = `head_rot`; legs get **y/z deltas** per
  §5.2 (right legs negative, left legs positive, additive on the §4 base
  rotations — the builder already adds pose to base). Do not feed spider
  legs through the quadruped xRot trot.
- Creeper swell: apply a whole-model uniform scale renderer-side from the
  clone's own fuse state (§5.1); no part rotation is involved.

## 7. Confidence, gaps, TODOs

| Item | Confidence | Basis |
|---|---|---|
| Creeper geometry (6 parts/6 boxes, 64×32) | **Extracted** | `hea.a(Lhdk;)` bytecode literal; single leg builder shared by all four legs |
| Creeper walk/head drives | **Extracted** | `hea.a(Licy;)` bytecode literal, phases resolved through the §3.1 field swap (constructor + setupAnim in the same single pass) |
| Spider geometry (11 parts/11 boxes, 64×32) | **Extracted** | `hfl.a()` bytecode literal; leg builders, mirror call (descriptor + `hdl` mappings `mirror()`→`a()`), and both angle locals read directly |
| Spider walk drives | **Extracted** | `hfl.a(Lieh;)` bytecode literal; +=/−= directions and local→leg-pair mapping read from the putfield stream |
| Pack/jar texture keys + dims | **Verified** | `tar -tf` listing of the 26.4 zip + PNG IHDR reads (§2) |

TODOs — each names the exact re-check; none requires re-running the
`hea`/`hfl` extraction:

1. **Creeper deform value.** `createBodyLayer` forwards its
   `CubeDeformation` argument to every box; the `CREEPER` registration in
   `LayerDefinitions` was not read. Re-check: one disassembly pass over
   `LayerDefinitions` (`hdd`) `<clinit>`, find the `CreeperModel.createBodyLayer`
   call for `ModelLayers.CREEPER`, confirm the argument is
   `CubeDeformation.NONE` (expected). Until then the Rust sketch's
   `bx(…)` (deform 0) is an assumption, flagged in §6.
2. **Spider leg Euler order + ground offset in the clone builder.**
   `entity.rs` `rotate_part` applies X, then Y, then Z and its doc argues
   the order is unobservable for single-axis parts — false for spider legs
   (yRot+zRot pairs, §4) and for the §5.2 y/z walk deltas. Re-check: one
   disassembly pass over `ModelPart` (`hdg`) `translateAndRotate` to fix
   vanilla's Euler application order, then set the clone's order to match
   and measure the rotated leg tips' lowest root-y to place the spider's
   feet (do not assume the global `FEET_Y_MODEL=24`).
3. **Creeper swell formula (renderer-side).** §5.1 establishes `setupAnim`
   does not consume `swelling`; the scale curve lives in the creeper
   renderer. Re-check (only if vanilla-exact swell is wanted): one
   disassembly pass over the creeper renderer class, following
   `CreeperRenderState.swelling` into its model scale. The clone's own
   fuse-tick scale needs no jar data.
4. **Cave spider + spider-eyes layers.** Textures verified (§2) but the
   `CAVE_SPIDER` layer registration (same `createSpiderBodyLayer`? scale?)
   and the emissive eyes layer wiring were not extracted. Re-check: follow
   `ModelLayers.CAVE_SPIDER` in `LayerDefinitions` and the spider renderer
   layer list — one pass over each of those classes if needed.
5. **Visual smoke test still recommended** for the spider (leg splay
   directions are the easiest thing to transpose given the mixed
   yRot/zRot signs in §4) — compare against a vanilla screenshot at the
   same yaw. Creeper is low-risk (axis-aligned boxes, pig-identical legs).
