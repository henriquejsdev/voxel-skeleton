# P3 — Visual parity audit: every visual surface vs Java 1.21.11 (v0.12.1)

Research-only pass. **No source file was edited** (the only file written is this report). One
subagent (this one); no subagents dispatched.

The operator's reference appearance (from their Java screenshots, given in the task) is cited as
**operator ref**. Java mechanics that come from the prior jar-derived research are cited as
**§(report)**. Pack claims are verified against the actual zip entries (**pack**), never against
the procedural fallbacks.

---

## Sources actually read

| Source | What was read |
|---|---|
| `voxel-skeleton/src/menu.rs` | `show_inventory_ui` 4065–4311, `show_recipe_book_panel` 4320–4420, slot geometry 4452–4465, `paint_container_panel` 4616–4647, `paint_empty_slot_frame` 4687–4699, block-icon mesh 4702–5050, `paint_container_slot` 5059–5113, `paint_paper_doll` 5115–5234, `recipe_book_button` 5241–5281, durability bar 5364–5393, slot hover 5395–5411, F3 overlay 1975–2141, HUD 2143–2379, HUD helpers 5616–5786 |
| `voxel-skeleton/src/main.rs` | perspective 126–227, skin resolution 246–380, hand constants 1560–1696, keys 4020–4102, F3 snapshot 4160–4200, inventory click routing 3690–3804, draw/hand/player model 4920–5049, pack list 2103–2172 |
| `voxel-skeleton/src/entity.rs` | `AnimState` 326–351, head clamps 353–357, `pose_at` 391–487, `player_model` 662–760 |
| `voxel-skeleton/src/player.rs` | sneak height/eye/speed 45–49, eye 106–115, sneaking gate 168, edge guard 247–304 |
| `voxel-skeleton/src/render.rs` | pipelines 1077–1135, hand draw 1720–1769, HUD pass 1860–1955 |
| `voxel-skeleton/src/texture.rs` | `atlas_uv` 794–810, `load_atlas_override` 1093–1124, `compose_atlas` 1126–1163 |
| `voxel-skeleton/src/resourcepack.rs` | discovery 7–50, ordering 58–88, key lists 97–199 |
| Prior SDD | `f6-menu-audit-report.md` (v0.12 F6), `anim-research-report.md` §2.3 crouch, §6.3 FP swing, §8 held-item transforms, `entity-models-report.md` §5 |
| Pack | `..\resourcepacks-shared\minecraft-assets-26.4.zip`, read-only: 30,127 entries listed, plus in-memory PNG pixel probes (no file extracted to disk) |

---

## Global facts measured from the pack (base for every "ours" row below)

Pixel-probed in memory from the pack PNGs:

| Fact | Value | Source |
|---|---|---|
| `gui/container/inventory.png` | 256×256 sheet; panel 176×166 at top-left | probe |
| Inventory black model area | **x 26..74, y 8..77** (49×70) | probe |
| Armor column | slot item origins x=8, y=8/26/44/62 | probe |
| Offhand slot | item origin (77,62) | probe |
| 2×2 crafting grid | slot item origins **x=98/116, y=18/36** | probe |
| Crafting result | item origin (154,28) | probe |
| Backpack rows | item origin (8,84), 18 px stride → 84/102/120 | probe |
| Hotbar row inside inventory | item origin (8,142) | probe |
| Slot box vs item origin | the 18×18 slot box starts **1 px left/up** of the item origin (`inventory.png`: dark edge at 7,83; interior 8,84) | probe |
| `gui/container/crafting_table.png` | 256×256; 3×3 grid item origins x=30/48/66, y=17/35/53 | probe |
| `gui/sprites/hud/hotbar.png` | 182×22 | pack |
| `gui/sprites/hud/hotbar_selection.png` | 24×23 | pack |
| `gui/sprites/hud/hotbar_offhand_left.png` | 29×24 | pack |
| `gui/sprites/hud/heart/{container,full,half}.png` | 9×9 | pack |
| `gui/sprites/hud/food_{empty,half,full}.png` | 9×9 | pack |
| `gui/sprites/hud/crosshair.png` | 15×15 | pack |
| `gui/sprites/hud/experience_bar_{background,progress}.png` | 182×5 | pack |
| `gui/sprites/recipe_book/button{,_highlighted}.png` | 20×18 | pack |
| `gui/recipe_book.png` | 256×256 | pack |
| `entity/player/wide/steve.png` | 64×64 | pack |
| `gui/sprites/widget/button.png` | 200×20 (`mcmeta` nine-slice border 3) | pack |

Our atlas: 48 tiles in a 16×3 grid, `atlas_uv` insets half a texel per side
(`texture.rs:800-810`) — correct, no bleeding with NEAREST. `compose_atlas` pastes the top-left
square crop of each pack image, resized to 16×16 (`texture.rs:1126-1163`) — correct for animated
strips (first frame is the square crop).

---

# 1. Per-surface audit

Severity scale used here: **Critical** = the surface is absent or non-functional; **Important** =
present but visibly wrong (layout, wrong asset, wrong behaviour); **Minor** = polish.

## 1.1 Inventory container (`Screen::Inventory` / crafting table)

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| INV1 | 2×2 grid item origins at (98,18)/(116,18)/(98,36)/(116,36) | grid drawn from y=**15** (`menu.rs:4168`, `grid_y = 15.0`), 3 px high | Important | `grid_y = 18.0` for the inventory (the crafting table's 17 is already right) |
| INV2 | Slot box is 18×18 at item-origin − (1,1); the 16×16 item sits exactly on the item origin | Every slot passes the Java **item origin** as the 18×18 box (`tex_slot_rect`, `menu.rs:4606-4608`) and then insets the icon **another** 1 px (`paint_container_slot`, `menu.rs:5079-5081`): bevel and icon are both +1,+1 from Java | Important | Treat the coordinates as the item origin: paint the bevel at `rect.expand(scale)` (or subtract 1 when building the box) and draw the 16×16 icon on `rect` with no extra inset |
| INV3 | Hover highlight is painted **under** the item (operator ref) | Icon first, then `paint_slot_hover` paints 50 % white **over** it: `menu.rs:4260-4264` (backpack/hotbar), 4185-4189 (grid), 4215-4221 (result) | Important | Paint the hover rect before `paint_container_slot` (or before the icon) |
| INV4 | Count is hidden for 1 (and for tools) | `paint_container_slot` paints the count for every non-tool stack, including `1` (`menu.rs:5082-5103`); the hotbar HUD path does guard it (`menu.rs:2331`) | Minor | `if stack.count > 1` around the count text |
| INV5 | Armor slots accept and render armor | Armor frames are `Sense::hover()` only, no armor system (`menu.rs:4120-4129`, comment 4109-4112) | Important | Wire an armor inventory + equipment once the system exists; until then drop the dead frames or mark them |
| INV6 | Recipe book click fills/shows the recipe | Recipe rows only set a local highlight; there is **no** `MenuAction` for a recipe and `main.rs` has no handler (`menu.rs:4320-4340`, 4418; `MenuAction` 923-1000) | Important | Add `MenuAction::RecipeSelected { index }`; `main.rs` fills the grid (or paints the ghost recipe) from `RECIPE_BOOK_ENTRIES` |
| INV7 | Shift-click quick-move, drag distribution, double-click collect | Only left/right click and 1–9 swap (`main.rs:3728-3743`, `menu.rs:4266-4293`) | Minor | Add `SlotButton::ShiftLeft` and the quick-move rules (hotbar ↔ backpack ↔ grid) |
| INV8 | Recipe book panel is 147×166 (`gui/recipe_book.png`) | Panel is 104 px wide and procedural (`menu.rs:4465`, `4320-4420`); `gui/recipe_book.png` is never used | Minor | Use the pack panel (it is a 256×256 sheet, crop 147×166) or keep the narrow one but document it |
| INV9 | Hover uses `button_highlighted.png`; open uses the pressed variant | `recipe_book_button` paints `button.png` then a white/black alpha overlay (`menu.rs:5254-5277`); only `button.png` is requested (`resourcepack.rs:134-137`) | Minor | Add `gui/sprites/recipe_book/button_highlighted.png` to `RECIPE_BOOK_TEXTURE_KEYS` and pick by hover |
| INV10 | No selection outline on the hotbar row inside the inventory | The selected hotbar slot gets a 2 px white stroke (`menu.rs:4259-4261`, 5105-5112) | Minor | Drop `selected` for the inventory screen (keep it for the HUD if ever needed) |
| INV11 | Cursor stack is one slot-sized icon with the bitmap count | Fixed 36 px icon, proportional 14 px count (`menu.rs:1945-1972`) | Minor | Size from the panel slot (`18*scale`) and the shared count painter |
| INV12 | Tooltip is the vanilla nine-sliced sprite (`gui/sprites/tooltip/{background,frame}.png`) | egui `on_hover_text` (`menu.rs:4189`, 4264, 5422-5435) | Minor | Nine-slice the pack tooltip once the mcmeta borders are parsed |
| INV13 | Bitmap font at the slot's GUI scale | egui proportional font everywhere (`menu.rs:2061`, 5088, 2334`) | Minor | Bitmap font pass |
| INV14 | Integer GUI scale; 18 px slots land on whole pixels | `container_panel_scale` is fractional up to 3 (`menu.rs:4083-4087`, helper near 3698-3708 in the F6 numbering) | Minor | Round to an integer scale |
| INV15 | Container screens do not dim the world | Inventory dims (black 110 + daylight ×0.55) (`menu.rs:2393-2396`; `main.rs` draw) | Minor | Drop the dim for container screens |

Verified **correct**: panel is 176×166 and the 256×256 sheet is UV-cropped to the panel
(`menu.rs:4625-4631`); backpack rows at 84/102/120; hotbar row at 142; armor x=8; offhand (77,62);
result (154,28); counts are bottom-right aligned; block items use 3D icons and flat items the
atlas sprite.

## 1.2 Inventory doll

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| DOLL1 | Player rendered inside the black area x26..74, y8..77; entity anchor x=51, feet y=75 | Black rect painted at **x8..75, y8..75** (`menu.rs:5130`), so it covers the whole armor column; height 67 vs 70 | Important | `tex_rect(panel, scale, 26.0, 8.0, 49.0, 70.0)`; keep the doll anchor (51,75) by deriving `unit` from the panel scale, not from `model.height()/67` (`skin_doll_mesh_rect`, `menu.rs:683-693`) |
| DOLL2 | Full player model including the overlay layer (hat/jacket/sleeves/pants) | Base skin only; the overlay parts are deliberately not drawn (`menu.rs:476-488` comment, `skin_doll_parts` 635-663) | Minor | Add the overlay boxes (same pivots, +0.25 px inflation, own UV rows) |
| DOLL3 | Entity render at 30° yaw / pitch; at rest (mouse centred) it is essentially front-on | Fixed 2.5-D approximation: front + right-side parallelogram + head top only (`menu.rs:747-774`) | Minor | Accept, or bake the real 8-corner projection per box |
| DOLL4 | No ground shadow in the GUI entity render | Dark strip under the feet (`menu.rs:5140-5147`) | Minor | Remove |
| DOLL5 | Static unless the mouse moves | Static: `paint_paper_doll` takes no pointer input (`menu.rs:5123-5234`) | **Pass** | None — matches the operator reference. Note: current Java's `renderEntityInInventoryFollowsMouse` does rotate the preview with the mouse; the operator explicitly wants static, so ours is correct against the reference and a deliberate deviation from Java |

## 1.3 Offhand (inventory slot, F swap, first person, third person)

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| OFF1 | Offhand slot in the inventory (accepts an item), `F` swaps main/offhand, offhand item rendered in first person (left arm, mirrored transforms) and attached to the left arm in third person, plus the hotbar offhand slot (`hotbar_offhand_left/right.png`) | **Nothing**: the offhand frame is decorative (`Sense::hover`, `menu.rs:4130-4137`), there is no offhand storage anywhere in `src` (only comments), no `F` handler (`main.rs:4020-4058`), the first-person builder returns a single right-arm quad (`main.rs:3114-3238`), the player model has no item part (`entity.rs:678-750`) | Critical | Phase it: (1) `Inventory.offhand: Option<ItemStack>` + the offhand slot click; (2) `F` swap; (3) the left-hand quad in `build_hand_vertices` (sign −1, anchor x −0.56, mirrored swing); (4) an offhand item part on the third-person left arm; (5) the HUD offhand slot |

## 1.4 First-person hand, empty

| ID | Java (§8.1, §6.3) | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| HAND1 | Hand mesh rendered in its own pass with the **depth buffer cleared**; never clipped by terrain | Arm/item are drawn inside the world pass with depth test (and depth write for the arm/cube) (`render.rs:1720-1769`): the hand disappears inside walls and clips at block edges | Important | Draw the hand after the world in a pass with no depth attachment (or clear depth), like the HUD pass |
| HAND2 | Swing rotation ends with `rotateY(sign·−45°)` so the net yaw is 0 at rest and at the end (`§6.3`) | `hand_rotate` applies `Y(45 − 20·sin(t²π))` with **no closing Y(−45)** (`main.rs:1658-1663`): the arm and item keep a permanent +45° yaw at rest (`t = 1`, `main.rs:3130`) | Important | Append `rot_y_v(p, -45°)` (or subtract 45 from the yaw) |
| HAND3 | Anchor `translate(sign·0.56, −0.52 − 0.6·equip, −0.72)` (`§8.1`) | Anchor `[0.56, −0.42, −0.72]` (`main.rs:1569`) | Minor | `−0.52`; add the 0.6 swap dip if desired |
| HAND4 | Empty hand is a real hand mesh (`renderPlayerArm`, `§8.1`) with 0.75-long arm and a hand box | One flat quad, 0.2 × 0.6, front-face UV only (`main.rs:3140-3165`, 1573-1574) | Minor | Keep as documented approximation, or build the 4-sided arm box |
| HAND5 | Hand bobs with the camera | Bob is applied to the camera only; the hand is anchored to the un-bobbed eye (`main.rs:4746-4768`, 3125-3129) | Minor | Apply the bob offset to the hand anchor too |
| HAND6 | No item → no item pass | Arm quad is drawn even when an item is held (`main.rs:3163-3165`), Java draws the arm **only** for an empty hand | Minor | Skip the arm quad when `selected_stack` is `Some` (unless the operator prefers the sleeve look from the reference) |

## 1.5 First-person hand with item

| ID | Java (§8.1–8.2) | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| HAND7 | Item is placed at the arm anchor and then transformed by the item's display JSON: flat `[0,−90,25]° / +[1.13,3.2,1.13] px / 0.68`, block `[0,45,0]° / 0.40`, tool `[0,−90,25]°` (`§8.2`) | No display transform at all: the item inherits the arm base pitch (−70°) and the swing rotations (`main.rs:3211-3234`); block cube is a 0.25 cube (`half = 0.125`, 3176), flat quad is 0.44 (`h = 0.22`, 3215) | Important | Apply the display rotation/scale per item class at the hand end; block 0.40, flat 0.68 |
| HAND8 | Uses the ITEM/BLOCK arm pose and the use-animation recipes (eat/block/bow) (`§2.4`, `§7`) | Only the walk/swing transform; eating an apple changes no hand pose (`main.rs` eat logic 2898-2908, no pose) | Minor | Add the eat transform while `is_eating_candidate` |
| HAND9 | Item swap has a 0.6-block dip (`equipOffset`, `§8.1`) | No swap dip | Minor | Optional |
| HAND10 | Held block face UVs come from the resolved block model | Held cube faces use `block.tile(face)` and the atlas UV, ignoring the resolved model (`main.rs:3177-3207`) | Minor | Reuse the resolved model elements as the icon mesh already does (`menu.rs:4895+`) |

## 1.6 Held item in third person

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| HELD1 | The main-hand item is attached to the right arm and rotates with the arm (walk swing, attack swing, use poses) | **No item anywhere on the third-person player model**: `player_model` has 12 parts and no item part (`entity.rs:678-750`), `pose_at` never places one (`entity.rs:418-447`), and the draw path only uploads the body mesh (`main.rs:4941-4988`, `render.rs:1686-1702`) | Critical | Add an `item` pseudo-part parented to `right_arm` in the model (or a separate mesh built from the right-arm pivot + pose) with the `thirdperson_righthand` display transform (`§8.2`), drawn with the skin bind group |
| HELD2 | Arms take the ITEM/BLOCK pose while holding (`§2.4`) | Arms only walk/swing (`entity.rs:423-441`) | Minor | Add the ITEM/BLOCK arm pose from `§2.4` |

## 1.7 Crouch

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| CR1 | Crouch pose: `body.xRot = 0.5`, arms `xRot += 0.4`, legs `z += 4` px, `head.y += 4.2`, `body.y += 3.2`, arms `y += 3.2` (`§2.3`); hitbox 1.5, eye 1.27 | Physics only: height 1.5, eye 1.27, speed 1.31 (`player.rs:45-49`, 113-114, 168). The rendered player model stays standing 1.8 tall, upright, head at 1.8 while the box is 1.5 (`entity.rs:405-447`; `main.rs:4941-4988`) | Important | Add `crouch: bool` to `AnimState` and the §2.3 pose (body pitch/offset + head/arm offsets are translations, so the pose contract needs a per-part translation or the documented pitch approximation) |
| CR2 | (same) | `AnimState` has no crouch field at all (`entity.rs:332-351`) | Minor | Same change as CR1 |

Verified correct: sneak speed 1.31, eye 1.27, hitbox 1.5, edge guard, sneak ignored while flying.

## 1.8 HUD (hotbar, hearts, food, XP, crosshair)

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| HUD1 | Hearts/food are 9×9 sprites on the hotbar grid: `icon = 9·gui_scale`, row fully above the hotbar | Icon fixed at **18 px**, step 20, independent of the hotbar frame (`menu.rs:2241-2242`); at 1920 px the hotbar is 864 wide, so vanilla icons would be ~42 px | Important | `icon = frame_w * 9 / 182`, `step = frame_w * 8 / 182` |
| HUD2 | Hunger is drawn from the **right** edge, filling right→left (`i = 0` is the rightmost icon) | `hunger_start_x = right − 10·step + 2` and `i` grows to the right with `half_level(food, i)` (`menu.rs:2276-2278`) → fills left→right, mirrored | Important | `x = right − (i+1)·step` (index from the right) |
| HUD3 | XP bar uses `experience_bar_{background,progress}.png` | `HudSprites.xp_bar` loads those keys (`menu.rs:298-313`) but the loader never delivers them: `HUD_TEXTURE_KEYS` has 9 entries and no experience bar (`resourcepack.rs:107-117`) → always procedural (`menu.rs:2166`) | Important | Add both keys to `HUD_TEXTURE_KEYS` |
| HUD4 | XP bar sits 7 px above the hotbar top (y = height−29 vs hotbar top height−22) | XP bar bottom = hotbar top (`xp_bar_rect`, `menu.rs:5664-5670`) | Minor | Offset by `7·frame_scale` |
| HUD5 | Heart row bottom ≈ 1 px above the XP bar | Row centre = XP top − 16 (`menu.rs:5676-5678`), ~7 px gap with 18 px icons | Minor | Anchor by the row bottom |
| HUD6 | Hotbar item is 16×16 at (+3,+3) of the 20×22 slot | Icon rect is `slot_w−2·inset × slot_h−2·inset` = 16×**18** → 11 % vertical stretch (`menu.rs:2306-2318`) | Minor | Square the icon rect (16/20 of the width on both axes) |
| HUD7 | Selection sprite is 24×23 overhanging the 20×22 slot by 2/1 px | Selection stretched to the slot rect (`menu.rs:2351-2358`) | Minor | Draw at slot ± overhang |
| HUD8 | Damage makes hearts blink; low-health jitter | Only container/full/half are loaded; no blink (`resourcepack.rs:111-113`, `menu.rs:2257-2272`) | Minor | Load `*_blinking.png` and switch on a damage timer |
| HUD9 | Armor bar, air bubbles, attack indicator are drawn when relevant | Absent (`menu.rs:2193-2379`); sprites exist (`armor_*`, `air*`, `crosshair_attack_indicator_*`) | Minor | Draw them when the systems exist (armor bar only after INV5) |
| HUD10 | Crosshair 15×15 with an inverted-colour blend | Plain white sprite; size `15·frame_scale` (~71 px at 1080p vs Java's 60 at scale 4) (`menu.rs:2223-2226`) | Minor | Blend mode + integer GUI scale |
| HUD11 | Level number at the right end of the bar (modern Java) | Centred above the bar (`menu.rs:2168-2186`) | Minor | Right-align (verify against the reference) |
| HUD12 | Hotbar sprite is the pack art | 3-D fallback path (when the pack hotbar is absent) has no counts/durability and only a shade for the selected slot (`render.rs:1919-1955`) | Minor | Reuse the egui count/durability painter |
| HUD13 | Offhand slot left of the hotbar | Absent (no offhand; `hotbar_offhand_left/right.png` unused) | Minor | With OFF1 |
| HUD14 | GUI scale option; all HUD sizes are integer multiples | Everything is a fraction of the window (`menu.rs:810+` `GameOptions`, 2203-2204, 2241) | Minor | Add `gui_scale` and derive all sizes from it (root cause of HUD1/HUD6/HUD10) |
| HUD15 | Hotbar is 182·scale wide, centred | Hotbar is 45 % of the window width (`menu.rs:2203`) | Minor | Same as HUD14 |
| HUD16 | No autosave toast | "Salvando…" toast top-right (`menu.rs:2364-2378`) | Minor | Keep if the option exists, else move to a debug line |

Verified correct: hearts left-aligned at the hotbar's left edge, food right-aligned, XP bar width = hotbar width, pack sprites are 9-slice-free 1:1 blits, hotbar frame aspect 182:22 preserved.

## 1.9 F3 debug overlay

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| F3-1 | Version/Java, dimension, XYZ, block, chunk + chunk-relative, facing, biome, light, local difficulty, time (ticks + day), targeted block/entity, chunks C/L/M | fps, XYZ, chunk, block, facing, biome, target, **seed**, time label, mode, difficulty, light, chunks loaded/meshed (`menu.rs:1991-2059`; `DebugInfo` 1249-1268) | Minor | Add version, dimension, day/ticks, local difficulty, targeted entity, chunk-relative; drop the seed line |
| F3-2 | F3 stays visible over menus | Overlay is painted from the HUD pass only and the snapshot is skipped when a screen is open (`main.rs:5095-5105`; `menu.rs:1511-1524`) | Minor | Paint it from the egui pass regardless of screen |
| F3-3 | Text with a shadow, no panel | Opaque black panel behind the text (`menu.rs:2079-2083`) | Minor | Drop the panel or make it very light |
| F3-4 | F1 hides the HUD, F2 screenshot, F3+B/G/H combos | Only F3/F5/F6 are bound (`main.rs:4033-4058`) | Minor | Add F1/F2 and F3+G at least |
| F3-5 | Bitmap font | Proportional (`menu.rs:2061`) | Minor | Bitmap font pass |

## 1.10 F5 third-person / front view

| ID | Java | Ours (file:line) | Sev | Suggested correction |
|---|---|---|---|---|
| F5-1 | Camera 4 blocks back/front, collision with 0.1 steps | 4.0 blocks, 0.25 steps (`main.rs:152-186`, 194-227) | Minor | 0.1 step for the camera walk |
| F5-2 | The third-person model holds the item/offhand | Missing (see HELD1 / OFF1) | Critical *(same finding as HELD1, counted once)* | See HELD1 |
| F5-3 | Body yaw follows the walk direction; head turns ±50° relative to the body | Body yaw = look yaw, `head_yaw` is always 0 (`main.rs:4967-4968`); the head clamp exists (`entity.rs:353-357`) but is unused here | Minor | Track a smoothed body yaw from movement and feed `head_yaw = wrap(look − body)` |
| F5-4 | Crouch pose in third person | Standing pose (see CR1) | Important *(same finding as CR1, counted once)* | See CR1 |
| F5-5 | Hurt/death tilt on the player | Tilt only applied to mobs (`main.rs:4922-4929`); the player model has no death tilt | Minor | Reuse `tilt_vertices_z` for the player |

Verified correct: F5 cycle order first → back → front (`main.rs:126-150`), camera collision shortens against solid blocks, front view inverts the view direction, the hand is hidden in third person, the player model is hidden on the title/select/create/loading backdrops but kept behind the pause/inventory, slim skins select slim geometry, the walk/swing animation is wired from the live state.

---

# 2. Other bugs / inconsistencies (outside the operator's list)

| ID | Finding | Evidence | Sev |
|---|---|---|---|
| PACK1 | Pack discovery does not canonicalise or deduplicate. With junctions at **both** roots (exe-side and cwd) the same pack is discovered twice → two identical rows in Resource Packs and the pack loaded twice. `order`/`disabled` match by `file_name`, so both copies always move together. | `resourcepack.rs:23-50`, 62-88; `main.rs:2108-2131` | Important |
| PACK2 | Discovery only scans `<exe_dir>/resourcepacks` and `./resourcepacks`. If the process cwd is not the version profile, the profile's junction is invisible (exactly the v0.12 "can't see the shared pack" class). No env override for the pack root (`VOXEL_TEXTURE_DIR` only overrides `atlas.png`). | `resourcepack.rs:7-18`; `texture.rs:1093-1124` | Important |
| PACK3 | Unreadable/missing pack directories are skipped silently (`Err(_) => continue`), and a junction to a missing target looks exactly like "no packs" with no log. | `resourcepack.rs:26-29` | Minor |
| PACK4 | The loader's key lists are narrower than the consumers: no experience bar, no `hotbar_offhand_left/right`, no `heart/*_blinking`, no `gui/sprites/container/slot/*` ghost icons, no `slot_highlight_{back,front}`, no `recipe_book/button_highlighted`, no tooltip sprites, even though all exist in the pack. Features silently degrade to the procedural fallback. | `resourcepack.rs:97-199` vs `menu.rs:247-370`, 2149-2187 | Important |
| PACK5 | `disabled`/`order` are keyed by `file_name`: a folder and a zip with the same name share state, and renaming a pack loses its enabled/order state. | `resourcepack.rs:52-88` | Minor |
| PACK6 | `build_pack_infos` passes an empty disabled list on purpose (disabled packs still listed) but duplicates amplify the two rows. | `main.rs:2108-2109` | Minor |
| PACK7 | No test covers a junction/symlinked or duplicated pack root, the exact regression that hid the shared pack. | `resourcepack.rs` tests | Minor |
| REND1 | The flat held-item sprite is drawn before the transparent chunks with no depth write, so water/glass can blend over it (the arm/cube can also be clipped by terrain, HAND1). | `render.rs:1720-1780` | Important |
| REND2 | 3-D fallback hotbar slots are ~square (0.1 clip x × 0.18 clip y ≈ 96×97 px at 1080p) while Java's slot is 20×22. | `render.rs:1933-1941` | Minor |
| ENT1 | Player legs get an invented 0.005 rad y/z tweak (`pose[8][1..3]`, `pose[10][1..3]`) that is not in the Java formulas. | `entity.rs:427-430` | Minor |
| ENT2 | The player model has no overlay/child-translation mechanism: the crouch pose's translations (head.y, body.y, arms.y, legs.z) are inexpressible with the rotation-only pose contract. | `entity.rs:391-404` (documented contract) | Important (blocks CR1 fully) |
| MENU1 | Recipe book entries are a hard-coded 7-recipe mirror of `crafting::SHAPED`; new recipes silently go missing from the book (a test pins the current mirror). | `menu.rs:4478-4487` | Minor |
| MENU2 | The recipe panel is drawn to the **left** of the container (`menu.rs:4089-4092`); Java's side for the inventory is not verified here — check against the reference screenshot. | `menu.rs:4089-4092` | Minor (verify) |
| MENU3 | Empty slots show no tooltip (good) but dead armor/offhand frames still consume hover and show no explanation. | `menu.rs:4120-4137` | Minor |
| TEX1 | `inventory.png` is 256×256 in the 26.4 pack; our UV crop is correct, but any code that assumes the image is exactly 176×166 would break. Only `paint_container_panel` is guarded. | `menu.rs:4625-4631` | Minor (verified correct today) |
| TEX2 | `load_atlas_override` stretches a legacy 256×32 `atlas.png` to 256×48, silently breaking the tile grid (documented, but it is a data-corruption path). | `texture.rs:1093-1124` | Minor |

---

# 3. Pack assets available per case (from `minecraft-assets-26.4.zip`)

| Case | Pack entries (verified) | Size | Consumed by us today? |
|---|---|---|---|
| Inventory panel | `gui/container/inventory.png` | 256×256 (panel 176×166) | Yes (`menu.rs:4100-4105`) |
| Crafting table panel | `gui/container/crafting_table.png` | 256×256 | Yes |
| Recipe book panel | `gui/recipe_book.png` | 256×256 | No (procedural 104 px panel) |
| Recipe book button | `gui/sprites/recipe_book/button.png`, `button_highlighted.png` | 20×18 | Only `button.png` |
| Armor ghost icons | `gui/sprites/container/slot/{helmet,chestplate,leggings,boots}.png` | 16×16 | No |
| Offhand ghost icon | `gui/sprites/container/slot/shield.png` | 16×16 | No (no offhand) |
| Slot highlight | `gui/sprites/container/slot_highlight_back.png`, `slot_highlight_front.png`, `slot.png` | — | No (procedural 50 % white) |
| Tooltip | `gui/sprites/tooltip/background.png`, `frame.png` | — | No |
| HUD hotbar | `gui/sprites/hud/hotbar.png` | 182×22 | Yes |
| HUD selection | `gui/sprites/hud/hotbar_selection.png` | 24×23 | Yes (stretched) |
| HUD offhand | `gui/sprites/hud/hotbar_offhand_left.png`, `hotbar_offhand_right.png` | 29×24 | No |
| Hearts | `gui/sprites/hud/heart/{container,full,half}.png` (+ `*_blinking`, poisoned, withered, frozen, absorbing, hardcore) | 9×9 | container/full/half only |
| Food | `gui/sprites/hud/food_{empty,half,full}.png` (+ `_hunger`) | 9×9 | Yes |
| XP bar | `gui/sprites/hud/experience_bar_background.png`, `experience_bar_progress.png` | 182×5 | **No** (loader doesn't request them) |
| Armor bar | `gui/sprites/hud/armor_{empty,half,full}.png` | 9×9 | No (no armor system) |
| Air | `gui/sprites/hud/air.png`, `air_empty.png`, `air_bursting.png` | 9×9 | No (no air system) |
| Attack indicator | `gui/sprites/hud/crosshair_attack_indicator_{background,progress,full}.png`, `hotbar_attack_indicator_*` | — | No |
| Crosshair | `gui/sprites/hud/crosshair.png` | 15×15 | Yes |
| Buttons | `gui/sprites/widget/button.png` (+ `_highlighted`, `_disabled`, `.mcmeta` nine-slice) | 200×20 | Yes (hardcoded 4 px margin vs mcmeta 3) |
| Player skin (first person arm + third person + doll) | `entity/player/wide/steve.png` (+ every wide/slim variant, and the overlay is inside the same 64×64 skin) | 64×64 | Yes (`SKIN_TEXTURE_KEYS`) |
| Held item icons (first person) | `item/stick.png`, `item/apple.png`, `item/wooden_pickaxe.png`, `item/stone_pickaxe.png` … | 16×16 | Yes through the atlas (`TILE_PATHS`) |
| Block models (held block, block icons) | `models/block/*.json` | — | Yes (`build_block_models`) |
| Chicken / mobs | `entity/chicken/chicken_temperate.png` (64×32), `entity/pig/pig_temperate.png`, `entity/cow/cow_temperate.png`, `entity/sheep/sheep.png` | — | Yes (F6 preview + mobs) |
| Menu background | `gui/menu_background.png`, `menu_list_background.png`, `inworld_menu_background.png` | — | No (F6 X4) |

Note: there is **no** `gui/container/recipe_book.png` in the pack; the button is
`gui/sprites/recipe_book/button.png` and the panel is `gui/recipe_book.png` (the
`RECIPE_BOOK_TEXTURE_KEYS` comment already documents this).

---

# 4. Prioritized backlog

P0 = operator-visible now, cheap or blocks others. P1 = next. P2 = later / needs a system.
Effort: S < half day, M 1–2 days, L multi-day.

| Pri | Item | Findings | Effort |
|---|---|---|---|
| P0 | Inventory slot convention: item origin = icon rect, bevel at −1; 2×2 grid y=18; hover under the item; hide count 1 | INV1, INV2, INV3, INV4 | S |
| P0 | Inventory doll black rect to x26..74, y8..77 | DOLL1 | S |
| P0 | XP bar textures requested from the loader; hearts scale with the hotbar; hunger right-to-left | HUD1, HUD2, HUD3 | S–M |
| P0 | Hand transform: add the closing `Y(−45°)`, anchor y −0.52; hand drawn in a depth-cleared pass | HAND1, HAND2, HAND3, REND1 | M |
| P0 | Pack discovery: canonicalise + dedupe both roots, log skipped roots, add a junction test | PACK1, PACK2, PACK3, PACK7 | S |
| P1 | Offhand end-to-end: storage, slot, F swap, left-hand first person, third-person left arm, HUD slot | OFF1 | L |
| P1 | Third-person held item (main hand) attached to the right arm with the third-person display transform | HELD1, HELD2 | M |
| P1 | Crouch pose (needs a translation channel in the pose contract) | CR1, CR2, ENT2 | M |
| P1 | First-person item display transforms and sizes (block 0.40, flat 0.68) | HAND7, HAND10 | M |
| P1 | Recipe book interaction (click fills the grid), pack panel width | INV6, INV8, INV9, MENU1 | M |
| P1 | Armor slots wired (or removed) + ghost icons | INV5 | L |
| P2 | HUD polish: xp/row offsets, square hotbar icons, selection overhang, blink, armor/air/attack indicator, crosshair blend, GUI scale | HUD4–HUD16 | M |
| P2 | F3 parity (lines, persists over menus, no panel, F1/F2/combos) | F3-1..F3-5 | M |
| P2 | F5 polish: camera step 0.1, body-yaw/head split, hurt/death tilt | F5-1, F5-3, F5-5 | S–M |
| P2 | Inventory interaction depth: shift-click, drag, double-click, cursor stack scaling | INV7, INV11 | M |
| P2 | Doll fidelity: overlay layer, remove the shadow, true box projection | DOLL2–DOLL5 | M |
| P2 | Tooltip/bitmap-font/panel style | INV12, INV13, INV14 | L |
| P2 | Kill the 0.005 leg tweak, integer GUI scale, atlas override guard | ENT1, INV14, TEX2 | S |

---

# Severity counts

| Severity | Count | IDs |
|---|---|---|
| Critical | 2 | OFF1, HELD1 |
| Important | 17 | INV1, INV2, INV3, INV5, INV6, DOLL1, HAND1, HAND2, HAND7, CR1, HUD1, HUD2, HUD3, PACK1, PACK2, PACK4, REND1 |
| Minor | 55 | INV4, INV7–INV15 (9), DOLL2–DOLL5 (4), HAND3–HAND6 (4), HAND8–HAND10 (3), HELD2, CR2, HUD4–HUD16 (13), F3-1–F3-5 (5), F5-1, F5-3, F5-5, PACK3, PACK5, PACK6, PACK7, REND2, ENT1, MENU1, MENU2, MENU3, TEX1, TEX2 |

(F5-2 and F5-4 are repeats of HELD1 and CR1 in the F5 table; they are counted once.)

Verified passes worth keeping in a regression list: doll static and centred at (51,75); doll
anchored inside the black area; panel UV crop of a 256×256 sheet; backpack/hotbar/armor/offhand/
result coordinates; sneak eye 1.27 / height 1.5 / speed 1.31; F5 cycle order and camera collision;
third-person model hidden on menu backdrops; slim skin geometry on both the doll and F5; hotbar
frame aspect and heart/food anchoring left/right.
