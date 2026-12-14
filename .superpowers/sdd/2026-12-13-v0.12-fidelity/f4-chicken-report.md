# F4 report — chicken texture + foot (entity slice)

Status: done for everything inside `src/entity.rs` and `src/resourcepack.rs`.
Two findings are deferred: light sampling (F4b, `main.rs` owned by another
agent) and the vanilla-sparse leg texture (not a defect).

## Root causes / findings

### 1. Pack texture key: no mismatch (the hint's assumed cause does not apply)

`EntityKind::Chicken::pack_texture_keys()` already uses the 26.4 pack name
`entity/chicken/chicken_temperate.png` (not the jar's
`temperate_chicken.png`). Verified directly in
`..\resourcepacks-shared\minecraft-assets-26.4.zip` and with a temporary
integration probe (removed after the run) against the real zip:

```
PROBE chicken_temperate = 64x32; entity keys present:
["entity/pig/pig_temperate.png", "entity/player/wide/alex.png",
 "entity/sheep/sheep.png", "entity/cow/cow_temperate.png",
 "entity/sheep/sheep_wool.png", "entity/chicken/chicken_temperate.png",
 "entity/player/slim/alex.png", "entity/player/slim/steve.png",
 "entity/player/wide/steve.png"]
```

So the chicken is not falling back to the flat tint on this pack.

The jar-name fallback was deliberately **not** appended to the key list:
`main.rs:346-370` (`upload_entity_textures`) reads key index 1 as the sheep
wool layer and uploads the procedural fallback tint for any key the pack
lacks. A second chicken key would either upload as wool or overwrite the
loaded base texture with the flat tint. The positional contract is now
documented at `entity.rs:102-107` and guarded by a test.

### 2. Foot: emitted, but a thin sliver in vanilla art

The leg parts (root y 19..24) are emitted and reach the feet plane
(`y = 0` relative). The reason the foot is nearly invisible is the vanilla
texture itself: in the leg footprint `(26,0)-(38,8)` only **12 of 96 texels
are opaque** (top face 7/9 + one column of the south face 5/15;
bottom/west/north/east faces are fully transparent). Checked pixel-wise:
the 1.21.11 jar `temperate_chicken.png` and the 26.4 pack
`chicken_temperate.png` are **pixel-identical across the whole 64x32 image
(0 diffs)** and both are 4-bit palette PNGs with a tRNS entry. That is
vanilla behaviour, not a mesher bug; the UV rects were left untouched and a
doc note at `entity.rs:539-546` warns against "fixing" them.

### 3. Chicken UV table vs research §7: no transcription error

Every constant was re-derived from the 1.21.11 bytecode with an independent
class-file parser (`hag.class` = `ChickenModel`, `createBaseChickenModel`),
decoding the float operands:

| Part | texOffs | box offset / size | pose |
|---|---|---|---|
| head | (0,0) | (−2,−6,−2)/(4,6,3) | (0,15,−4) |
| beak | (14,0) | (−2,−4,−4)/(4,2,2) | ZERO (child) |
| red_thing | (14,4) | (−1,−2,−3)/(2,2,2) | ZERO (child) |
| body | (0,9) | (−3,−4,−3)/(6,8,6) | offsetAndRotation(0,16,0, π/2,0,0) |
| right_leg / left_leg | (26,0) | (−1,0,−3)/(3,5,3) | (−2,19,1) / (1,19,1) |
| right_wing | (24,13) | (0,0,−3)/(1,4,6) | (−4,13,0) |
| left_wing | (24,13) | (−1,0,−3)/(1,4,6) | (4,13,0) |

`createBodyLayer` = `LayerDefinition.create(mesh, 64, 32)` (64x32 confirmed).
`setupAnim` was also decoded: legs `cos(walkAnimationPos·0.6662)·1.4·walkSpeed`
(exactly what `pose_at` does) and wings `±(sin(flap)+1)·flapSpeed` (also
matched). Field names were confirmed against the official 1.21.11 mappings
(`ChickenRenderState.flap/flapSpeed`, `LivingEntityRenderState.walkAnimation
Pos/Speed`, `Mth.sin = a`, `Mth.cos = b`).

## Pack entries verified (26.4 zip)

Under `minecraft-assets-26.4/assets/minecraft/textures/entity/chicken/`:
`chicken_temperate.png` (64x32, used), `chicken_temperate_baby.png` (16x16,
unused — the clone has no baby mobs), `chicken_warm.png`, `chicken_warm_baby
.png`, `chicken_cold.png`, `chicken_cold_baby.png`, `_list.json`.
There is no `temperate_chicken.png` (the jar spelling) in the pack.

## Changes (file:line)

- `resourcepack.rs:158-171` `entity_texture_keys()` derives the entity key
  list from `EntityKind::ALL` + `pack_texture_keys()` instead of the
  hardcoded `ENTITY_TEXTURE_KEYS` const, so the loader filter can never
  drift from the names the entity upload requests.
- `resourcepack.rs:197` `needed_texture_keys()` consumes it.
- `entity.rs:102-107` positional-contract doc on `pack_texture_keys`
  (only sheep may have two keys; renamed textures are replaced, not
  appended).
- `entity.rs:539-546` leg-texture note on `chicken_model`.

## Tests

- `entity.rs`: `only_sheep_has_a_second_wool_texture_key`,
  `chicken_leg_box_matches_research_and_fits_the_texture` (pivot/offset/
  size/UV pinned, UV inside 64x32, feet bottom = root y 24),
  `chicken_foot_is_emitted_below_the_body` (mesh has vertices strictly below
  the body bottom, all with leg-footprint UVs, min y = 0).
- `resourcepack.rs`: `needed_texture_keys_cover_every_entity_pack_key`,
  `folder_and_zip_pack_chicken_entity_texture_is_kept` (folder + zip packs
  keep the chicken key at 64x32).
- Full `cargo test` after the final edits: **lib 309 passed** (was 304),
  **bin 103 passed**, 0 doc tests, 0 failed (412 total).

## Deferred — F4b (main.rs, another owner)

Light sampling explains a dark chicken: `main.rs:4648-4656` (preview) and
`main.rs:4681-4689` (mobs) sample light at `floor(pos.y)` of the feet cell.
A mob whose feet settle at e.g. 63.999 floors into the ground block
(sky light 0) and renders dark, while the F6 preview (`entity_preview_feet`
returns `height_at + 1` exactly) stays bright. Suggested fix: sample at
`pos.y + 0.5` (body centre) or take the max of the feet cell and the cell
above. The chicken is hit hardest because its legs are already a sliver
and a dark tint reads as "no foot at all".

## Concerns

- No GPU in this environment: no screenshot. Verified by unit tests plus a
  CPU raster of the chicken model against the real texture (the foot shows
  as thin sticks, the body/head/wings read correctly).
- At full walk speed the chicken leg swings ±1.4 rad (80°, vanilla), which
  turns the painted sliver nearly edge-on; part of "the foot disappears" is
  therefore vanilla. The amplitude was confirmed against the bytecode and
  left unchanged.
- `chicken_temperate.png` decodes through the `image` crate as palette+tRNS;
  the probe loaded it at 64x32 through the real loader, so the decode path is
  exercised end to end.
