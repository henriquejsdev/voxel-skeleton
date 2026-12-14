# Jar assets inventory (1.21.11) — GUI/HUD sprites, fonts, lang, sounds, models

Scope: deeper asset pass over the local 1.21.11 client jar, to map fidelity gaps in
our clean-room menus/HUD. This builds on the prior shallow report
(`2026-12-12-v0.5-crafting/jar-analysis-report.md`) and does not repeat its
recipe/ore tables. Method: entry-name listing and small JSON/text reads in memory
only (`ZipFile`); no asset file was copied or extracted into the project, and no
game code was executed. Texture/model descriptions below are structural summaries
(names, sizes, parent/shape classes, counts), not reproduced artwork.

## 0. Source correction that matters for everything below

- Jar analysed: `…\.minecraft\versions\1.21.11\1.21.11.jar` — 31,152,600 bytes,
  28,163 zip entries.
- **The jar does not contain every client asset.** Two requested items are absent
  from the jar in this version:
  - `assets/minecraft/lang/pt_br.json` — the jar ships only `en_us.json` and
    `deprecated.json` under `lang/` (7,767 keys in `en_us.json`).
  - `assets/minecraft/sounds/` (`.ogg` files) and `assets/minecraft/sounds.json`
    — **zero** entries in the jar.
- Both live in the launcher asset store instead: the version manifest
  (`versions\1.21.11\1.21.11.json`) pins asset index id `29`
  (`assets\indexes\29.json`, 4,585 objects), where `minecraft/lang/pt_br.json`
  (536,515 bytes, 7,820 keys) and `minecraft/sounds.json` (581,030 bytes) are
  content-addressed objects. The EN/PT tables (§5) and the sound counts (§4) were
  therefore read **in memory from that index/store** — names and labels only,
  nothing copied into the project. Practical consequence for our future audio/lang
  slices: a "user-local pack supplies it" loader cannot assume a vanilla jar on
  disk; it must accept the user's own packs/index, or stay procedural.

Asset top-level counts in the jar (`assets/minecraft/`): `textures` 3,682,
`models` 3,673, `items` 1,505 (flat item definitions, §7), `blockstates` 1,168,
`particles` 104, `shaders` 93, `font` 7, `lang` 2, plus 15 `atlases/*.json`
definitions (including `gui.json` and `blocks.json`; contents not audited here).

## 1. GUI texture inventory (`assets/minecraft/textures/gui/` — 565 entries: 523 PNG + 42 `.png.mcmeta`)

Two different eras/styles coexist, which is exactly the split our clone should copy:

1. **Legacy full-panel images** at `gui/container/*.png`, `gui/title/*.png`, root
   files — 256×256 container panels, panorama strips, logo art. Drawn as one
   blitted image with the game knowing where the slots sit inside it.
2. **Modern sprite trees** at `gui/sprites/<group>/*.png` — small, single-purpose
   sprites (often 9×9, 18×18, 200×20) that the UI composes; many carry a `.mcmeta`
   sidecar declaring how to stretch them (§2.3). Our loader already consumes the
   modern style (`gui/sprites/widget/button*.png` via `GUI_BUTTON_TEXTURE_KEYS`
   in `resourcepack.rs`, 9-sliced in `menu.rs`) — the gap list in §8 is mostly
   "extend that same mechanism to the rest of the groups below".

### 1.1 Full inventory, grouped

| Group (under `textures/gui/`) | Entries | Notes |
|---|---:|---|
| *(root files)* | 12 | `menu_background.png`, `menu_list_background.png`, `inworld_menu_background.png`, `inworld_menu_list_background.png`, `recipe_book.png`, `book.png`, `demo_background.png`, `tab_header_background.png`, and 4 separators (`header_`, `footer_`, `inworld_header_`, `inworld_footer_separator.png`) |
| `container/` (legacy panels) | 26 | One 256×256 panel per station: `inventory`, `crafting_table`, `furnace`, `blast_furnace`, `smoker`, `anvil`, `enchanting_table`, `brewing_stand`, `beacon`, `cartography_table`, `crafter`, `dispenser`, `generic_54`, `grindstone`, `hopper`, `horse`, `loom`, `shulker_box`, `smithing`, `stonecutter`, `villager`, `gamemode_switcher`, `nautilus`, + `creative_inventory/tab_*.png` (3) |
| `title/` | 12 | `minecraft.png` logo (1024×256), `minceraft.png` (easter-egg variant), `mojangstudios.png`, `edition.png`, `realms.png`, `background/panorama_0…5.png` + `panorama_overlay.png` |
| `advancements/` | 6 | 5 background art panels + `window.png` |
| `hanging_signs/` | 12 | One per wood type |
| `presets/`, `realms/` | 1 + 9 | World-preset / Realms art — irrelevant to the clone |
| `sprites/hud/` | 87 (84 PNG + 3 mcmeta) | §2.1 — **the HUD gap list** |
| `sprites/widget/` | 47 (32 PNG + 15 mcmeta) | §2.2 — buttons, sliders, checkboxes, text fields, tabs, scrollers |
| `sprites/container/` | 139 (129 PNG + 10 mcmeta) | Per-station small art layered over the legacy panels: e.g. `furnace/burn_progress.png`, `furnace/lit_progress.png`, `slot.png` (18×18 generic slot frame), `slot/<tool>.png` ghost icons, `creative_inventory/tab_*` (28), `enchanting_table/level_*.png` |
| `sprites/icon/` | 25 | `accessibility`, `language`, `search`, `info`, `checkmark`, `link(_highlighted)`, `video_link(_highlighted)`, `ping_1…5`, `ping_unknown`, `new_realm`, `news`, `invite`, `draft_report`, `music_notes`, `trial_available`, `unseen_notification`, `chat_modified` |
| `sprites/recipe_book/` | 30 | Recipe-book button/overlay/filter/page sprites |
| `sprites/server_list/` | 18 | Join/move_up/move_down/ping/incompatible — multiplayer only |
| `sprites/boss_bar/` | 22 | Boss bars (11 colours/styles × background+progress) — no boss system in clone |
| `sprites/toast/` | 15 | Toast icons (`advancement`, `recipe`, `tutorial`, `system`, `now_playing`, …) |
| `sprites/advancements/` | 36 | Advancement-tree frames/tabs |
| `sprites/world_list/` | 8 | `join`, `marked_join`, `warning`, `error` (+highlighted) — select-world row icons |
| `sprites/dialog/`, `sprites/popup/`, `sprites/tooltip/` | 3 + 2 + 4 | Warning-button states; popup background; tooltip background (100×100, nine-slice border 9) + frame |
| `sprites/gamemode_switcher/`, `sprites/notification/`, `sprites/pending_invite/`, `sprites/player_list/`, `sprites/realm_status/`, `sprites/social_interactions/`, `sprites/spectator/`, `sprites/statistics/`, `sprites/transferable_list/` | 2…9 each | Gamemode-switcher (F3+F4) slot/selection, invite accept/reject, player-list ops, spectator teleport, statistics icons, transfer-list move/select — all multiplayer/admin surfaces, out of scope for now |

### 1.2 HUD sprites — the complete relevant set (`gui/sprites/hud/…`, all under `assets/minecraft/textures/`)

Every in-game HUD element we render (or will render) exists as a named sprite.
Sizes verified from PNG headers: icons are 9×9, the hotbar is 182×22, the
selection box 24×23, the crosshair 15×15, XP bar pieces 182×5.

| HUD element | Sprite paths (relative to `textures/`) | Clone status |
|---|---|---|
| Hotbar background | `gui/sprites/hud/hotbar.png` (182×22) | Procedural shaded quads (`render.rs` HUD pass, sentinel shade 0.4/0.9) — **gap** |
| Hotbar selection | `gui/sprites/hud/hotbar_selection.png` (24×23) | Procedural lighter shade on selected slot — **gap** |
| Hotbar attack indicator | `gui/sprites/hud/hotbar_attack_indicator_background.png`, `…_progress.png` | No attack-cooldown system — defer |
| Offhand variants | `gui/sprites/hud/hotbar_offhand_left.png`, `…_right.png` | No offhand — defer |
| Crosshair | `gui/sprites/hud/crosshair.png` (15×15) | Two procedural sentinel quads — **gap** (trivial win) |
| Crosshair attack indicator | `gui/sprites/hud/crosshair_attack_indicator_background.png`, `…_full.png`, `…_progress.png` | Defer with cooldown system |
| Hearts | `gui/sprites/hud/heart/container.png`, `container_blinking.png`, `full.png`, `full_blinking.png`, `half.png`, `half_blinking.png` (all 9×9) | Procedural egui shapes (`draw_heart` in `menu.rs`) — **gap** |
| Heart state variants | `heart/{absorbing,frozen,poisoned,withered,vehicle,hardcore}_*.png` (30 more) | No absorption/poison/etc. systems — stay procedural-defer |
| Food/hunger | `gui/sprites/hud/food_full.png`, `food_half.png`, `food_empty.png` (9×9) + `food_{full,half,empty}_hunger.png` variants | Procedural egui drumstick (`draw_hunger`) — **gap** |
| Armor | `gui/sprites/hud/armor_full.png`, `armor_half.png`, `armor_empty.png` (9×9) | No armor system — defer until armor exists |
| Air bubbles | `gui/sprites/hud/air.png` (full — note: **not** `air_full.png`), `air_empty.png`, `air_bursting.png` | No air/drowning meter yet — defer |
| Experience bar | `gui/sprites/hud/experience_bar_background.png`, `experience_bar_progress.png` (182×5 each) | No XP system — defer |
| Jump bar | `gui/sprites/hud/jump_bar_background.png`, `jump_bar_progress.png`, `jump_bar_cooldown.png` | No mount/jump-charge — ignore |
| Locator bar | `gui/sprites/hud/locator_bar_background.png` (+mcmeta), `locator_bar_arrow_{up,down}.png`, `locator_bar_dot/{bowtie,default_0…3}.png` | Waypoint system — ignore |
| Status-effect icons | `gui/sprites/hud/effect_background.png`, `effect_background_ambient.png` (frames; the effect glyphs themselves live under `textures/mob_effect/`, 40 entries) | No effects system — defer |

Runtime-pack implication: these are consumed exactly like today's button sprites —
add the key strings to the pack loader's consumed set, upload nearest-filtered,
blit with the fallback procedural drawing when a key is absent. The 9×9 heart/food
sprites need no nine-slice (they tile 1:1); `hotbar.png` is a fixed 182×22 blit;
`hotbar_selection.png` is drawn over the selected slot. UV/layout pixel positions
inside the legacy panels were **not** audited in this pass — a UI-polish slice
should measure slot/hotbar geometry from a running reference or from the atlas
definition, not from these file names alone.

### 1.3 Widget sprites (`gui/sprites/widget/…`) and the `.mcmeta` scaling contract

Present (32 PNG): `button.png`, `button_highlighted.png`, `button_disabled.png`
(200×20 each — already consumed), `slider.png`, `slider_highlighted.png`,
`slider_handle.png`, `slider_handle_highlighted.png` (200×20 tracks),
`checkbox.png`, `checkbox_highlighted.png`, `checkbox_selected.png`,
`checkbox_selected_highlighted.png` (20×20), `text_field.png`,
`text_field_highlighted.png` (200×20), `tab.png`, `tab_highlighted.png`,
`tab_selected.png`, `tab_selected_highlighted.png`, `scroller.png`,
`scroller_background.png`, `slot_frame.png`, `cross_button.png`,
`cross_button_highlighted.png`, `page_backward/forward(+_highlighted).png`,
`locked_button(+_highlighted/_disabled).png`, `unlocked_button(+_highlighted/_disabled).png`.

15 of the widget PNGs carry a `.png.mcmeta` sidecar. The sidecars declare a
`gui.scaling` of type `nine_slice` with the sprite's logical `width`/`height` and
a `border` (uniform number, or per-side object). Two verified examples:

- `button.png.mcmeta`: nine-slice, 200×20, border 3.
- `scroller.png.mcmeta`: nine-slice, 6×32, border 1.
- (Same pattern elsewhere: `tooltip/background.png.mcmeta` 100×100 border 9;
  `hud/locator_bar_background.png.mcmeta` 12×5 with asymmetric borders.)

Gap vs clone: our button 9-slice hard-codes a 4px source margin
(`paint_button_sprite_9slice` in `menu.rs`) instead of reading the sidecar border.
Adopting the mcmeta border (defaulting to today's heuristic when absent) is a
small, contained fidelity win and makes slider/tab/text-field sprites safe to add
later. Note the loader currently keeps textures by key only — sidecars would need
to be kept too (they are tiny JSON; keep them out of the PNG decode path).

### 1.4 Legacy container panels & menu backgrounds (what to adopt vs stay procedural)

- `gui/container/inventory.png`, `crafting_table.png`, `furnace.png` (256×256
  each): the classic single-image panels. Our inventory/crafting screens are
  egui slot grids; adopting a pack-supplied panel behind the same slots is the
  cheapest big visual jump, but slot pixel offsets inside the panel must be
  measured before committing (see caveat in §1.2). The furnace panel pairs with
  `sprites/container/furnace/{burn_progress,lit_progress}.png`.
- `gui/menu_background.png` / `menu_list_background.png` (16×16): a tiny tileable
  texture the game darkens/tints to make the dirt-like menu backdrop — i.e. the
  "background" is mostly a translucent black overlay over a repeating tile.
  Stay procedural (dark overlay + our own tile) unless we want pack parity.
- `gui/title/background/panorama_*.png` + `title/minecraft.png` (1024×256 logo):
  **do not adopt** — a clean-room polish slice should draw its own wordmark and a
  procedural backdrop; names are recorded here only so nobody goes hunting for a
  "missing" title sprite. `title/minceraft.png` is the well-known easter egg.

## 2. Fonts (`assets/minecraft/font/` + `textures/font/`)

No TTF/OTF provider exists in the vanilla default font. The whole system is
bitmap sheets plus references:

| File | Structure (own-words summary) |
|---|---|
| `font/default.json` | 3 providers, all `reference` type: `include/space`, `include/default` (with a filter), `include/unifont` |
| `font/include/default.json` | 3 `bitmap` providers — `font/nonlatin_european.png` (ascent 7, 67 glyph rows, 128×536 sheet), `font/accented.png` (height 12, ascent 10, 75 rows, 144×900), `font/ascii.png` (ascent 7, 16 rows, 128×128) |
| `font/include/space.json` | 1 `space` provider: advances {space: 4, zero-width-non-joiner: 0} |
| `font/include/unifont.json` | Empty provider list in the jar — the wide-Unicode fallback is not shipped as glyphs here |
| `font/alt.json`, `font/illageralt.json`, `font/uniform.json` | Alternate bitmap fonts (Galactic-alphabet style `ascii_sga.png` 128×128 ascent 7; enchantment-table `asciillager.png` 128×40) — creative-mode curiosities, ignore |
| `textures/font/*.png` | The 5 sheets above; glyph cells are 8px wide (128px sheet ÷ 16), line height 8 by default, 12 for the accented sheet |

Reading for our future pixel-font decision:

1. **Do not embed or reconstruct the shipped sheets.** They are the game's own
   bitmap font. The *shape* of the system (8×8-ish glyphs, ascent 7, a separate
   taller sheet for accented Latin) is the reusable lesson, not the pixels.
2. Vanilla PT-BR text needs precomposed accented glyphs (á à â ã ç é ê í ó ô õ ú)
   — in vanilla those live in the 12px-tall `accented` sheet. A clean-room font
   must cover at minimum ASCII + Latin-1-ish letters used by our PT labels
   (§5) or text will show `.notdef` boxes.
3. egui's default proportional font is the biggest remaining "not-Minecraft"
   tell in menus. A hand-authored original 8×8 bitmap font (ASCII + PT-BR
   accents, integer-scaled, nearest-neighbour) sized to vanilla metrics
   (space advance 4, glyph height 8, ascent 7) is the right-sized future slice;
   it does not need the reference/space/provider machinery — just a glyph atlas
   and advance table of our own.

## 3. Block/item textures (`textures/block/` 1,210 entries = 1,111 PNG + 99 mcmeta; `textures/item/` 792 PNG)

Counts verified; the full name dump is deliberately omitted. Our current atlas
has 32 tile slots (`TILE_PATHS` in `texture.rs`): indices 0–21 are assigned
(grass top/side, dirt, stone, oak planks/log/log-top/leaves, sand, glass,
water_still, bedrock, cobblestone, stick, wooden/stone pickaxe, crafting-table
top/side/front, wooden/stone axe, apple) and **22–31 are free (10 slots)** —
that budget drives the v0.6 picks below.

### 3.1 Relevant exact filenames for current + planned content

All paths relative to `textures/`. "Faces" = how many atlas slots the block needs
with our per-face `Block::tile(face)` mapping (top/bottom/side/front).

| Block / item | Block textures | Item texture | Slots |
|---|---|---|---|
| Coal ore | `block/coal_ore.png`, `block/deepslate_coal_ore.png` | `item/coal.png`, `item/charcoal.png` | 1 (+1 deepslate) |
| Iron ore / block | `block/iron_ore.png`, `block/deepslate_iron_ore.png`, `block/iron_block.png`, `block/raw_iron_block.png` | `item/raw_iron.png`, `item/iron_ingot.png`, `item/iron_nugget.png` | 1 (+1) |
| Gold ore | `block/gold_ore.png`, `block/deepslate_gold_ore.png`, `block/nether_gold_ore.png`, `block/gold_block.png`, `block/raw_gold_block.png` | `item/raw_gold.png`, `item/gold_ingot.png`, `item/gold_nugget.png` | 1 (+1) |
| Copper ore | `block/copper_ore.png`, `block/deepslate_copper_ore.png`, `block/copper_block.png`, `block/raw_copper_block.png` | `item/raw_copper.png`, `item/copper_ingot.png`, `item/copper_nugget.png` | 1 (+1) |
| Diamond ore | `block/diamond_ore.png`, `block/deepslate_diamond_ore.png`, `block/diamond_block.png` | `item/diamond.png` | 1 (+1) |
| Emerald ore | `block/emerald_ore.png`, `block/deepslate_emerald_ore.png`, `block/emerald_block.png` | `item/emerald.png` | 1 (+1) |
| Redstone ore | `block/redstone_ore.png`, `block/deepslate_redstone_ore.png`, `block/redstone_block.png`, `block/redstone_lamp.png`, `block/redstone_lamp_on.png` | `item/redstone.png` | 1 (+1) |
| Lapis ore — **trap**: file is `lapis_ore.png`, not `lapis_lazuli_ore.png` (absent) | `block/lapis_ore.png`, `block/deepslate_lapis_ore.png`, `block/lapis_block.png` | `item/lapis_lazuli.png` | 1 (+1) |
| Ancient debris (nether tier, later) | `block/ancient_debris_side.png`, `block/ancient_debris_top.png` | `item/netherite_scrap.png`, `item/netherite_ingot.png` | 2 (side/top) |
| Sandstone | `block/sandstone.png` (side), `block/sandstone_top.png`, `block/sandstone_bottom.png`; variants `red_sandstone{,_top,_bottom}.png`, `chiseled_sandstone.png`, `cut_sandstone.png` | — (blocks use block texture as item) | 3 |
| Snow block — **trap**: texture is `block/snow.png`; `block/snow_block.png` does not exist | `block/snow.png`, `block/powder_snow.png`, `block/grass_block_snow.png` (snowy side overlay) | `item/snowball.png` | 1 |
| Cactus | `block/cactus_side.png`, `block/cactus_top.png`, `block/cactus_bottom.png`, `block/cactus_flower.png` | — | 3, **but see §7**: model is not a full cube |
| Furnace | `block/furnace_side.png`, `block/furnace_top.png`, `block/furnace_front.png`, `block/furnace_front_on.png` (lit variant); `blast_furnace_*` equivalents exist | — | 3 (+1 lit) |
| Gravel / clay (v0.6 filler) | `block/gravel.png`, `block/clay.png` (+ `block/suspicious_gravel_{0..3}.png` archaeology, skip) | `item/flint.png` (from gravel) | 1 each |
| Ice family (later biomes) | `block/ice.png`, `block/packed_ice.png`, `block/blue_ice.png`, `block/frosted_ice_{0..3}.png` | — | 1 each |
| Stone-family variants already adjacent to ours | `block/granite.png`, `block/diorite.png`, `block/andesite.png`, `block/tuff.png`, `block/calcite.png`, `block/deepslate.png` (+`_top`), `block/cobbled_deepslate.png`, `block/mossy_cobblestone.png`, `block/stone_bricks.png`, `block/bricks.png`, `block/mud_bricks.png` | — | 1 each |
| Wood set expansion pattern | per species: `<sp>_log.png`, `<sp>_log_top.png`, `<sp>_planks.png`, `<sp>_leaves.png` (mcmeta cutout) for spruce/birch/jungle/acacia/dark_oak/mangrove/cherry/crimson/warped/pale_oak/bamboo | — | 4/species |
| Tools (next tiers) | — | `item/{wooden,stone,copper,iron,golden,diamond,netherite}_{pickaxe,axe,shovel,sword,hoe}.png` (7 materials × 5, all present; `*_spear.png` is a new 1.21.11 tier, skip) | 1/tool |
| Food (adjacent) | — | `item/{bread,beef,cooked_beef,porkchop,cooked_porkchop,chicken,cooked_chicken,mutton,cooked_mutton,cod,cooked_cod,salmon,cooked_salmon}.png`, `item/{carrot,potato,baked_potato,beetroot,wheat}.png`, `item/golden_apple.png`, `item/golden_carrot.png` | 1 each |
| Misc utility items | `block/tnt_{side,top,bottom}.png`, `block/bookshelf.png`, `block/torch.png` (block), `block/lantern`→ item `item/lantern.png`, `item/soul_lantern.png` | `item/bucket.png`, `item/water_bucket.png`, `item/lava_bucket.png`, `item/milk_bucket.png`, `item/bow.png`, `item/arrow.png`, `item/shield.png`, `item/compass_{00..31}.png` (animated, skip), `item/clock_{00..63}.png` (skip), `item/flint_and_steel.png`, `item/paper.png`, `item/book.png`, `item/sugar_cane.png`, `item/bone.png`, `item/bone_meal.png`, `item/string.png`, `item/feather.png`, `item/leather.png`, `item/egg.png`, `item/snowball.png`, `item/experience_bottle.png` | varies |

Notes:

- **10 free atlas slots is the binding constraint.** The 8 stone-ore textures
  (coal/iron/gold/copper/diamond/emerald/redstone/lapis) + sandstone's 3 faces
  already exceed it. Options for the v0.6 texture slice: grow the atlas (the
  32-tile/256×32 layout is ours to change), or defer deepslate ore variants
  (they only pay off once a deepslate layer exists in our compressed world
  height). Texture *names* are ready either way; the decision is slot budget.
- Chest has **no** `textures/block/chest.png`: chest art lives under
  `textures/entity/chest/normal.png` (+left/right halves) — a future chest block
  cannot use the flat-tile path at all (see §7).
- Animated tiles (water/lava/glass/magma/compass/clock…) ship `.png.mcmeta`
  animation sidecars; our atlas is static today, so those filenames are palette
  references, not drop-in animations.

## 4. Sounds — absent from the jar; scoped from the asset index instead

Jar: **0** `.ogg`, no `sounds.json`, no `block/entity/music/ui` tree. The client
downloads sounds through the asset index (`29.json` above): 4,405 `.ogg` objects
sit under `minecraft/sounds/…`, indexed by the 581 KB `sounds.json` with
**1,837 sound events** and 7,428 file references (4,431 unique files). Category
summary (unique `.ogg` objects by first folder):

| Category folder | Unique files | What it holds |
|---|---:|---|
| `mob/` | 1,941 | Creature vocalisations/attacks/deaths (largest bucket) |
| `block/` | 1,502 | Per-material break/hit/place/step/fall sets (e.g. `block.stone.*`, `block.grass.*` — 5 files each: break, fall, hit, place, step) |
| `item/` | 257 | Item use (eat, drink, equip, spyglass…) |
| `ambient/` | 196 | Cave mood, biome loops/additions |
| `entity/` | 185 | Generic entity sounds (player actions: 21 `entity.player.*` events incl. attacks, breath, big/small fall) |
| `music/` | 65 | `music.game`, `music.menu`, creative/nether/end/credits sets (31 `music.*` events) |
| `step/` 59, `random/` 37, `dig/` 36, `liquid/` 24 | — | Legacy generic step/dig/splash pools |
| `ui/` | 16 | UI clicks etc. (10 `ui.*` events; `ui.button.click` is the one we would want first) |
| `records/` 21, `note/` 18, `enchant/` 17, `event/` 7, `fireworks/` 7, `damage/` 5, `minecart/` 5, `portal/`/`fire/`/`tile/` | — | Music discs, note blocks, enchanting, jingles |

Implication for a future audio slice: **scope it from the index, not the jar**,
and keep it user-pack-sourced like textures (never bundle `.ogg` files). The
smallest credible first slice is `ui.button.click` + a handful of
`block.<material>.{break,place,step}` sets — everything else can stay silent
without changing any menu/HUD fidelity numbers in §8.

## 5. Lang labels — EN (jar) × PT-BR (asset index 29), screens we implement

7,767 EN keys in the jar; 7,820 PT-BR keys in the index object. Tables below are
the main-button/title subset only, transcribed as factual UI labels. Areas with
no clone counterpart yet (realms, social, telemetry…) are listed as counts only.

### 5.1 Title screen & pause (“game”) menu — `menu.*` (35 keys)

| Key | EN | PT-BR |
|---|---|---|
| `menu.singleplayer` | Singleplayer | Um jogador |
| `menu.multiplayer` | Multiplayer | Multijogador |
| `menu.options` | Options... | Opções... |
| `menu.quit` | Quit Game | Sair do jogo |
| `menu.returnToGame` | Back to Game | Voltar ao jogo |
| `menu.returnToMenu` | Save and Quit to Title | Salvar e voltar ao menu principal |
| `menu.game` | Game Menu | Menu do jogo |
| `menu.paused` | Game Paused | Jogo pausado |
| `menu.shareToLan` | Open to LAN | Abrir para LAN |
| `menu.playerReporting` | Player Reporting | Denunciar jogador |
| `menu.online` | Minecraft Realms | Minecraft Realms |
| `menu.playdemo` / `menu.resetdemo` | Play Demo World / Reset Demo World | Jogar mundo de demonstração / Recomeçar mundo de demonstração |
| `menu.savingLevel` / `menu.savingChunks` / `menu.working` | Saving world / Saving chunks / Working... | Salvando mundo / Salvando chunks / Processando... |
| `menu.preparingSpawn` | Preparing spawn area: %s%% | Preparando área de nascimento: %s%% |

Clone match notes: our title screen already uses “Um Jogador”, “Opções…”, “Sair
do jogo” — all match. Two corrections worth folding into a label pass:
(a) pause-menu exit should read **“Salvar e voltar ao menu principal”**
(`menu.returnToMenu`, not a literal “Save & Quit to Title”); (b) “Voltar ao jogo”
(`menu.returnToGame`) is the resume button label, distinct from generic Back.

### 5.2 Select world — `selectWorld.*` (123 keys), create tabs — `createWorld.*` (19 keys)

| Key | EN | PT-BR |
|---|---|---|
| `selectWorld.title` | Select World | Selecionar mundo |
| `selectWorld.select` | Play Selected World | Jogar no mundo selecionado |
| `selectWorld.create` | Create New World | Criar novo mundo |
| `selectWorld.newWorld` | New World | Novo mundo |
| `selectWorld.enterName` | World Name | Nome |
| `selectWorld.enterSeed` | Seed for the world generator | Semente para o gerador de mundos |
| `selectWorld.seedInfo` | Leave blank for a random seed | Deixe em branco para uma semente aleatória |
| `selectWorld.gameMode` | Game Mode | Modo |
| `selectWorld.gameMode.survival` | Survival | Sobrevivência |
| `selectWorld.gameMode.creative` | Creative | Criativo |
| `selectWorld.gameMode.adventure` | Adventure | Aventura |
| `selectWorld.gameMode.spectator` | Spectator | Espectador |
| `selectWorld.gameMode.hardcore` | Hardcore | Intenso |
| `selectWorld.moreWorldOptions` | More World Options... | Mais opções do mundo... |
| `selectWorld.mapFeatures` | Generate Structures | Gerar estruturas |
| `selectWorld.allowCommands` | Allow Cheats | Permitir comandos |
| `selectWorld.bonusItems` | Bonus Chest | Baú bônus |
| `selectWorld.delete` / `selectWorld.deleteQuestion` | Delete / Are you sure you want to delete this world? | Apagar / Deseja mesmo apagar esse mundo? |
| `selectWorld.edit` | Edit | Editar |
| `selectWorld.recreate` | Re-Create | Recriar |
| `selectWorld.search` | search for worlds | buscar um mundo |
| `selectWorld.loading_list` | Loading World List | Carregando lista de mundos |
| `selectWorld.dataPacks` | Data Packs | Pacotes de dados |
| `createWorld.tab.game.title` | Game | Jogo |
| `createWorld.tab.world.title` | World | Mundo |
| `createWorld.tab.more.title` | More | Mais |

Clone match notes: “Criar Novo Mundo” should be “Criar novo mundo”
(`selectWorld.create`); delete confirmations use “Apagar” + “Deseja mesmo apagar
esse mundo?” rather than “Excluir…?”; gamemode row labels are short nouns
(Sobrevivência/Criativo/Aventura/Espectador/Intenso) with the long `.info`
sentences as tooltips only.

### 5.3 Options — `options.*` (283 keys); main screen + video subset

| Key | EN | PT-BR |
|---|---|---|
| `options.title` | Options | Opções |
| `options.video` | Video Settings... | Gráficos... |
| `options.videoTitle` | Video Settings | Ajustes gráficos |
| `options.controls` | Controls... | Controles... |
| `options.chat` | Chat Settings... | Chat... |
| `options.language` | Language... | Idioma... |
| `options.resourcepack` | Resource Packs... | Pacotes de recursos... |
| `options.sounds` | Music & Sounds... | Música e sons... |
| `options.accessibility` | Accessibility Settings... | Acessibilidade... |
| `options.skinCustomisation` | Skin Customization... | Personalização da skin... |
| `options.fov` (+`.min`/`.max`) | FOV / Normal / Quake Pro | Campo visual / Padrão / Quake Pro |
| `options.gamma` (+`.min`/`.default`/`.max`) | Brightness / Moody / Default / Bright | Brilho / Sombrio / Padrão / Claro |
| `options.difficulty` (+peaceful/easy/normal/hard/hardcore) | Difficulty / Peaceful / Easy / Normal / Hard / Hardcore | Dificuldade / Pacífica / Fácil / Padrão / Difícil / Intenso |
| `options.graphics` (+fast/fancy/fabulous!/custom) | Graphics / Fast / Fancy / Fabulous! / Custom | Gráficos / Rápida / Detalhada / Fabulosa! / Personalizada |
| `options.renderDistance` | Render Distance | Alcance visual |
| `options.guiScale` (+`.auto`) | GUI Scale / Auto | Tamanho da interface / Auto. |
| `options.fullscreen` | Fullscreen | Tela cheia |
| `options.vsync` | VSync | Sincronização vertical |
| `options.mipmapLevels` | Mipmap Levels | Níveis de mipmap |
| `options.particles` (+all/decreased/minimal) | Particles / All / Decreased / Minimal | Partículas / Todas / Reduzidas / Mínimas |
| `options.entityShadows` | Entity Shadows | Sombras das entidades |
| `options.sensitivity` (+`.min`/`.max`) | Sensitivity / *yawn* / HYPERSPEED!!! | Sensibilidade / *bocejo* / HIPER-RÁPIDA! |
| `options.invertMouse` | Invert Mouse | Inverter mouse |
| `options.video.display.header` | Display | Vídeo |
| `options.video.quality.header` | Quality & Performance | Qualidade e desempenho |
| `options.video.interface.header` | Interface | Interface |
| `options.video.preferences.header` | Preferences | Preferências |

Generic buttons: `gui.done` = Done/**Concluído**, `gui.cancel` = Cancel/**Cancelar**,
`gui.yes`/`gui.no` = Yes/**Sim**, No/**Não**, `gui.toTitle` = Back to Title Screen/**Voltar ao menu principal**.
(On/off option values: `options.on` = ON/**Sim**, `options.off` = OFF/**Não** — note this asymmetry for toggle labels.)

The remaining ~200 `options.*` keys (chat sub-screen, accessibility, narrator,
online/telemetry, per-feature sliders with tooltips) are inventoried by prefix
only; the clone implements a small subset (language, fullscreen, toggles) whose
labels above already match, except “Vídeo…” for the video button — vanilla PT-BR
is **“Gráficos…”** (`options.video`), while “Ajustes gráficos” is the sub-screen
title (`options.videoTitle`).

### 5.4 Multiplayer — `multiplayer.*` (93 keys): title only, for now

The clone has no multiplayer screen; the one label a future menu row needs is
`multiplayer.title` = Play Multiplayer / **Multijogador**. The rest is server-list
status (`multiplayer.status.*`: online/pinging/cannot connect…), disconnect
reasons, and resource-pack prompts — count noted, strings deferred to the
protocol slice.

### 5.5 Death screen — `deathScreen.*` buttons + `death.attack.*` messages (103 keys)

Screen buttons (the whole screen is: title message + cause line + these):

| Key | EN | PT-BR |
|---|---|---|
| `deathScreen.respawn` | Respawn | Renascer |
| `deathScreen.spectate` | Spectate World | Espectar mundo |
| `deathScreen.titleScreen` | Title Screen | Menu principal |

Cause-of-death one-liners relevant to damage types the clone already has
(`%1$s` = player, `%2$s` = killer where present; `.player` variants add
“while fighting …”, `.item` variants add “using …”):

| Key | EN | PT-BR |
|---|---|---|
| `death.attack.generic` | %1$s died | %1$s morreu |
| `death.attack.fall` / `death.fell.accident.generic` | %1$s hit the ground too hard / %1$s fell from a high place | %1$s esbarrou violentamente no chão / %1$s caiu de um lugar alto |
| `death.attack.lava` / `death.attack.hotFloor` | %1$s tried to swim in lava / %1$s discovered the floor was lava | %1$s tentou nadar na lava / %1$s descobriu que o chão era lava |
| `death.attack.drown` | %1$s drowned | %1$s se afogou |
| `death.attack.cactus` | %1$s was pricked to death | Um cacto espetou %1$s até à morte |
| `death.attack.starve` | %1$s starved to death | %1$s morreu de fome |
| `death.attack.onFire` / `death.attack.inFire` | %1$s burned to death / %1$s went up in flames | %1$s queimou até à morte / %1$s ardeu em chamas |
| `death.attack.magic` | %1$s was killed by magic | %1$s morreu com magia |
| `death.attack.freeze` | %1$s froze to death | %1$s congelou até à morte |
| `death.attack.explosion` | %1$s blew up | %1$s explodiu |
| `death.attack.mob` / `death.attack.player` | %1$s was slain by %2$s | %2$s matou %1$s |
| `death.attack.outOfWorld` | %1$s fell out of the world | %1$s caiu para fora do mundo |

(PT-BR death lines are often reworded rather than translated — e.g. mob/player
kills flip the argument order — so a label slice should copy the PT strings
verbatim as data, not re-derive them.) Our current death flow ignores cause
text; adding the cause line is a label-only change once `survival.rs` exposes
the last damage source.

## 6. Models (`models/block/` 2,390 files; `models/item/` 1,283 files) — scoping the future models slice

Our mesher emits full cubes with a per-face tile. Vanilla models are a small
declarative system: a model names a `parent` template, binds texture keys
(`all`, `top`, `side`, `bottom`, `front`, `particle`, …), and may override the
template's box `elements` (from/to boxes with per-face textures). Counts:

Block-model parents (top): **no parent / self-defined boxes 312**,
`block/cube_all` 281, little-written `block/block` (base with own elements) 92,
`cube_column` 75, `cross` 75 (plants: two diagonal quads), `slab`/`slab_top` 58+58,
`stairs` family 54×3, candle templates 34×4, `flower_pot_cross` 30, wall
templates 26×4, `cube_column_horizontal` 25, `crop` 23, **`cube_bottom_top` 20**,
`carpet` 18, door templates 17+. Element-count distribution: 2,063 models define
**zero** elements (pure parent+textures), 135 define 1 box, and the tail
(2…15 boxes) is where non-cube blocks live.

Representative shapes (summarised, no coordinates dumped beyond what the gap
analysis needs):

- `stone`, ores, gravel, clay, ice, snow block: parent `cube_all`, single
  texture key `all`. → our full-cube mesher already matches these exactly.
- `sandstone`, TNT: parent `cube_bottom_top` with `top`/`side`/`bottom` keys.
  → matches our per-face tile mapping (3 slots).
- `grass_block`: parent `block/block` with explicit `bottom/top/side/overlay`
  keys and two stacked elements (the overlay slab on the sides). → explains why
  our grass-side overlay composite exists; no new mesh work needed.
- `crafting_table`: parent `block/cube` with per-direction keys
  (`up`/`down`/`north`/`south`/`east`/`west`, front on north only). → our current
  fixed-north front matches; any player-placed rotation will need the
  `orientable` pattern below.
- `furnace`: parent `block/orientable`, keys `front`/`side`/`top` (front follows
  facing; `furnace_on` swaps in `furnace_front_on`). → 3 tile slots plus a facing
  rule, no new geometry.
- `cactus`: parent `block/block` with **3 elements** — a full central column
  plus shorter side arms. → **not** a cube: with a full-cube mesher the side
  texture reads wrong on the silhouettes. Either accept the approximation
  (cube + cactus_side everywhere) or defer cactus until the mesher can emit
  multi-box models. Snow layers (`snow_height2…14`) and slabs/stairs are the
  same story in miniature (from/to Y extents below 16).
- Item models: 1,089 of 1,283 are parent `item/generated` (flat sprite slightly
  extruded — our atlas-icon approach), 40 are `item/handheld` (tools/swords:
  generated sprite with a hand transform; stick and every pickaxe we use are
  this). The new flat definitions under `assets/minecraft/items/*.json`
  (1,505 files) just point each item id at its model
  (`{"model": {"type": "minecraft:model", "model": "minecraft:item/<id>"}}`) —
  i.e. item→model resolution is one lookup, no logic.

Scoped conclusion: a models slice only needs (1) a parent resolver for
`cube_all` / `cube_bottom_top` / `cube_column` / `orientable` / `cube` (texture
key → face), and (2) optional multi-element support if we ever want cactus arms,
snow layers, slabs or stairs. Everything else (cross/crop/wall/door/candle
templates, rotated elements, per-face UV locks) can stay out until those block
types exist.

## 7. Prioritised fidelity-gap list for our menus/HUD

Ordered by (visibility × cheapness). “Adopt” = consume from the user's local pack
at runtime with a procedural fallback, exactly like today's button sprites;
“stay procedural” = keep drawing our own.

**Adopt in UI-polish slices (pack-supplied, fallback procedural):**

1. **P0 — HUD sprite set.** Crosshair (`hud/crosshair.png`), hotbar +
   selection (`hud/hotbar.png`, `hud/hotbar_selection.png`), hearts
   (`hud/heart/{container,full,half}.png` + blinking variants) and food
   (`hud/food_{full,half,empty}.png`). Replace the sentinel-quad crosshair/
   hotbar in `render.rs` and the egui heart/drumstick shapes in `menu.rs`;
   keep both procedural drawings as the no-pack fallback. Add the keys to the
   pack loader's consumed set alongside `GUI_BUTTON_TEXTURE_KEYS`.
2. **P0 — PT-BR/EN label corrections** from §5: “Criar novo mundo”, delete flow
   (“Apagar” / “Deseja mesmo apagar esse mundo?”), pause exit “Salvar e voltar
   ao menu principal”, resume “Voltar ao jogo”, video button “Gráficos…” /
   title “Ajustes gráficos”, toggle values Sim/Não, death-screen buttons
   Renascer/Espectar mundo/Menu principal. Data-only change (`t(lang, …)` calls).
3. **P1 — Widget contract.** Parse `.png.mcmeta` nine-slice borders when present
   (button border 3 vs our hard-coded 4px margin), and keep mcmeta sidecars in
   the loader. Then sliders (`widget/slider*`, `slider_handle*`), checkboxes
   (`widget/checkbox*`), text fields (`widget/text_field*`) become adoptable
   with the same 9-slice painter; scrollers/tabs follow if lists/tabs grow.
4. **P1 — Container panels.** `gui/container/inventory.png`,
   `crafting_table.png`, `furnace.png` (+ `sprites/container/slot.png`,
   `sprites/container/furnace/{lit,burn}_progress.png`) behind the existing
   egui slot grids — pending one measurement pass for slot offsets (not done
   here). Biggest single-screen visual jump after the HUD.
5. **P2 — Death cause line** (§5.5 strings) once the last damage source is
   exposed; and the `sprites/world_list/*` row icons if the select-world list
   ever gets warning/error states.

**Stay procedural (deliberately):**

6. **Title screen identity**: no panorama strips, no `title/minecraft.png` logo,
   no splash text art. Our own wordmark + a darkened procedural backdrop reads
   clean and avoids shipping anyone's branding/art.
7. **Menu background tile** (`menu_background.png` 16×16): a tinted dark overlay
   over a procedural tile is visually equivalent at menu sizes.
8. **Boss bars, locator/jump bars, armor/air/XP HUD sprites, spectator/
   statistics/social sprites**: no corresponding systems yet; adding the art
   before the systems would be fidelity theatre. Revisit when armor/air/XP
   land (the sprite paths in §1.2 are the shopping list).
9. **Font**: hand-authored original 8×8 bitmap font (ASCII + PT-BR accents,
   §2) instead of egui's proportional default — in a later slice, not bundled
   with the HUD sprite work. Never reconstruct the shipped font sheets.
10. **Audio**: procedural silence until an audio slice exists; then scope from
    the asset index (`ui.button.click` + break/place/step sets first, §4),
    user-pack-sourced, nothing bundled.

## 8. Limits of this pass

- Verified: all counts above; full `gui/sprites/hud` + `widget` inventories;
  PNG dimensions for the key sprites (hotbar 182×22, selection 24×23, crosshair
  15×15, hearts/food/armor/air 9×9, XP 182×5, buttons/sliders/text-fields
  200×20, checkbox 20×20, slot 18×18, panels 256×256, tooltip 100×100);
  nine-slice sidecars for button/scroller/tooltip/locator examples; font
  provider structure and sheet sizes; block-model parent census; representative
  models (stone, grass_block, sandstone, furnace, cactus, crafting_table,
  snow_block, ores, stick/pickaxe); EN keys from the jar and PT-BR/deduped label
  subsets from asset index 29; sound-event/category counts from that index.
- Not verified: pixel layout inside legacy container panels (slot offsets);
  contents of `atlases/gui.json`; per-sprite mcmeta beyond the examples quoted;
  PT-BR strings outside the families in §5; `items/*.json` model types beyond
  the plain-model majority; anything requiring running the game.
- Nothing was executed, decompiled, or copied; asset reads were in-memory
  name/JSON/PNG-header inspections only.
