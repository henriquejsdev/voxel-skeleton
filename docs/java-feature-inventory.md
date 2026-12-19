# Java 1.21.11 feature inventory vs voxel-skeleton

Sources: `1.21.11.jar` decompiled with CFR 0.152 into `%TEMP%\opencode\mcjar_all`, real names from the Mojang client mappings (`client-1.21.11.txt`), Rust status from grepping `voxel-skeleton/src/*.rs`. Registry totals are counted from the decompiled registry classes (`Blocks`, `Items`, `EntityType`, `MobEffects`, `Enchantments`, `MenuType`, `Biome`, `ParticleTypes`, `SoundEvents`, ...).

Status vocabulary:

| status | meaning |
|---|---|
| implemented | behaviour exists in Rust code and is exercised by a function/enum/test |
| partial | a subset exists (some ids, some states, or only placement/state logic) |
| name-only | the id exists as registry/protocol data (mostly generated tables) but has no behaviour |
| missing | no trace in the Rust sources |
| broken-looking | code exists but is visibly incomplete/placeholder |

Totals at a glance:

| registry | Java 1.21.11 | Rust |
|---|---|---|
| Blocks | 1116 | all 1116 names; 256 hand-written `Block` variants + `Other(u16)` + 1019 names in the generated registry (sets overlap) |
| Items | 1370 | ~70 hand-written item variants + `Item::Block` for block items |
| Entity types | 157 | 23 mob kinds (+ player, item, arrow/snowball/egg/pearl/TNT projectiles) |
| Mob effects | 40 | 3 (poison, wither, slowness) |
| Enchantments | 43 | 0 |
| Potions | 46 | 0 |
| Menu types | 25 | 4 (inventory, crafting, furnace, chest) |
| Biomes | 65 | 7 generation profiles (25 jar names explicitly folded) |
| Particles | 115 | 7 placeholder kinds |
| Data components | 104 | 0 (own ItemStack model) |
| Attributes | 35 | 0 (hardcoded constants) |
| Sound events | 1637 | 0 (no audio backend) |
| GUI screens | 201 classes | 10 |
| Commands | ~80 | 8 |
| Dimensions | 3 (overworld, nether, end) | 1 (overworld) |
| Game rules | 59 | 0 |

---

## Priority gaps (20 most user-visible, by impact)

1. **No audio at all.** No audio dependency, no sound playback; all 1637 sound events, music and ambient loops are unused. Every action is silent.
2. **Mob roster and AI.** 23 of 157 entity types; no villagers, iron/snow golems, pets, horses, bosses (ender dragon), fish, or ambient mobs. There is no A* pathfinding or goal-selector - mobs steer straight at the target and jump obstacles (`mob_move_axis`, `mob_tick`).
3. **GUI coverage.** 10 screens (Boot, Title, SelectWorld, CreateWorld, Loading, Paused, Inventory, SignEditor, Dead, Multiplayer) vs 201 Java screen classes. No advancements, statistics, social, telemetry, server-list, or container screens for anvil/enchanting/brewing/beacon/shulker/hopper/etc.
4. **Dimensions and portals.** Overworld only; no Nether or End, no portal travel. Nether/End blocks exist as names only.
5. **Equipment and armor.** No armor slots, no armor points, no offhand/shield (`main.rs`: "no armor system exists"). Only weapons/tools in hand.
6. **Enchanting, anvil, brewing, potions.** None of these systems exist; enchanting table, anvil, brewing stand, grindstone, smithing table are decorative names. Only 3 player effects exist.
7. **Redstone automation.** No hopper, dispenser, dropper, observer, note block, daylight detector, target, tripwire, rails with minecarts, copper bulb, crafter, sculk sensor. Dust/repeater/comparator/piston/buttons/plates/lever/lamp/chest do work.
8. **Farming and breeding.** No crop planting/growth, no bone meal, no hoes tilling, no animal breeding/taming; `main.rs`: breeding "lands with the breeding slice".
9. **Weather.** No rain, thunder, lightning or snowfall; no weather command.
10. **Villages and trading.** Village structures generate, but there are no villager entities, trading UI, professions, raids or iron golem.
11. **Vehicles and fishing.** No boats/chest boats, minecarts, saddles, or fishing rod.
12. **Commands.** 8 (`/gamemode /give /kill /seed /slim /summon /time /tp`) vs ~80 Java commands.
13. **Advancements, statistics, scoreboard, teams, bossbar.** All absent.
14. **World compatibility.** Custom chunk/meta save format (no Anvil/.mca, no NBT `level.dat`); no datapack support. Java worlds cannot be opened.
15. **Biomes.** 7 local generation profiles vs 65 biomes; multi-noise names exist but 25 jar names are folded explicitly and the rest default.
16. **Structures.** 7 structure types (mineshaft, village, desert pyramid, swamp hut, igloo, shipwreck, buried treasure) vs ~30; no stronghold, nether fortress, end city, ocean monument, woodland mansion, pillager outpost, ancient city, trial chambers, trail ruins, ruined portal, ocean ruins.
17. **Feature types.** Ore, lake, spring (plus trees/vegetation in `world.rs`) vs ~70 configured feature types (geode, dripstone, sculk patch, huge fungus, chorus, ice, fossil, ...).
18. **Recipes.** ~60 shaped/shapeless crafting recipes and 14 furnace smelts vs >1000 data-driven recipes; no stonecutting, smithing, brewing, campfire, blast furnace, smoker, or recipe book/unlocking.
19. **Interactive block behaviour.** Anvil, beacon, enchanting table, brewing stand, shulker box, hopper, dispenser/dropper, note block, jukebox, daylight detector, cauldron, composter, lectern, loom, stonecutter, cartography table, smithing table, grindstone, bell, respawn anchor are non-functional names.
20. **Particles.** 7 placeholder kinds (Heart, Poof, BlockDebris, Flame, Smoke, Bubble, Splash) vs 115, and no particle textures exist - placeholder atlas tiles stand in.

---

## Blocks

1116 registered blocks. The Rust registry carries every 1.21.11 block name (`block_data.rs` is generated from the jar registry) and 256 hand-written `Block` variants plus `Other(u16)`; behaviour beyond shape/state is limited to the families listed.

| Java block family | count | Rust status | notes |
|---|---|---|---|
| stone, deepslate, granite/diorite/andesite/tuff/calcite families | ~40 | partial | base blocks exist as variants; no infested-host behaviour (silverfish missing) |
| dirt, grass_block, podzol, mycelium, coarse_dirt, mud, farmland, dirt_path | 8 | partial | blocks exist; no grass spread/decay, no farmland moisture |
| sand, red_sand, gravel, clay, suspicious_* | 6 | partial | no falling-block gravity |
| ores (overworld + deepslate) | 18 | partial | exist, drop items, harvest-tier gated (`inventory.rs` drop tables); no fortune/silk |
| nether/end ores (nether_gold, nether_quartz, ancient_debris) | 3 | name-only | no Nether dimension |
| logs/wood/planks (all species incl. crimson/warped) | ~70 | partial | oak/birch/spruce/jungle hand-written; others generated names |
| leaves | 12 | partial | 4 species; no decay, no biome tint |
| stairs | 60+ | partial | generated state placement (`placement.rs`); a few hand-written |
| slabs | 60+ | partial | same |
| fences / fence gates / walls / iron bars | ~90 | partial | placement-state logic for generated blocks |
| doors | 17 | partial | oak/spruce/birch/jungle functional (both halves, open state); rest name-only |
| trapdoors | 17 | partial | oak/spruce/birch functional; rest name-only |
| buttons | 14 | partial | stone/wooden functional; coloured/blackstone name-only |
| pressure plates | 14 | partial | stone/wooden functional; weighted plates name-only |
| levers | 1 | implemented | powers adjacent blocks |
| candles / candle cakes | 17+17 | partial | candle, white, orange variants; no candle cake |
| beds | 16 | partial | white and red only; sleeping at night works |
| chests, trapped chests, barrels | 6 | implemented | container state, comparator signal, save/load |
| furnaces | 1 | implemented | `FurnaceState`, 14 smelts, fuel tables |
| blast furnace, smoker | 2 | name-only | |
| crafting table | 1 | implemented | 3x3 grid, recipe match |
| shulker boxes | 17 | name-only | no block entity or menu |
| signs (standing/wall/hanging) | 24 | partial | standing/wall signs editable and saved; hanging signs name-only |
| banners | 32 | name-only | |
| copper family (bulb, golem statue, lightning rod, grate, chest, chiseled, etc.) | ~60 | name-only | |
| coral | ~25 | name-only | |
| sculk family (sensor, shrieker, catalyst, vein) | 6 | name-only | sculk block exists as cave filler |
| amethyst (block/budding/cluster/buds) | 5 | partial | blocks exist; no growth |
| mushroom blocks | 5 | partial | huge mushroom blocks exist as variants |
| nether/end decorative (netherrack, soul sand, glowstone, quartz, purpur, end stone, obsidian) | ~40 | partial | base deco blocks exist; no dimensions |
| water / lava | 2 | partial | static blocks; no flow or spread ticks |
| fire | 1 | partial | places from flint-and-steel; `block.rs`: "Burnout/spread land later" |
| snow, ice, packed ice, powder snow | 4 | partial | no snow accumulation or freezing |
| rails (rail, powered, detector, activator) | 4 | partial | flat rail block only; no carts |
| redstone components | see Redstone section | partial | |
| spawner, command block, structure block, jigsaw, barrier, light, dragon egg, end portal frame | 8 | name-only | |
| anvil, beacon, conduit, bell, lectern, loom, stonecutter, smithing table, grindstone, cartography table, fletching table, composter, cauldron, respawn anchor | 14 | name-only | |
| beehive/bee nest | 2 | name-only | |
| pumpkin, melon, cactus, sugar cane, kelp, bamboo | 6 | partial | blocks exist; no growth/stems |
| glass, stained glass, panes | 32 | partial | Glass only; stained panes name-only |
| wool, carpet, concrete, terracotta, glazed terracotta | ~100 | partial | White/Red wool + terracotta hand-written; rest generated |

Other notes: generated blocks use `Block::Other(u16)`; placement rules are transcribed for stairs, slabs, fences, gates, walls, iron bars, doors, trapdoors, buttons, face-attached blocks, beds and pillars (`placement.rs`). Not modelled there: redstone `powered`/`lit` and waterlogging.

---

## Redstone

| Java component | Rust status | notes |
|---|---|---|
| redstone_wire (dust) | implemented | power propagation + decay (`dust_power`, `recompute_dust_around`) |
| redstone torch / wall torch | implemented | as power source |
| lever, stone/wooden button, stone/wooden pressure plate | implemented | |
| weighted pressure plates (light/heavy) | name-only | |
| repeater | implemented | 1-4 tick delay, facing |
| comparator | implemented | compare/subtract, container signal (chest/trapped chest) |
| redstone lamp | implemented | |
| piston / sticky piston / piston head / moving piston | implemented | extend/retract, push limit |
| observer | name-only | |
| dispenser, dropper | name-only | no menus or behaviours |
| hopper | name-only | no item transfer |
| note block, jukebox, daylight detector, target block | name-only | |
| tripwire / tripwire hook | name-only | hook item exists |
| sculk sensor / calibrated sculk sensor / sculk shrieker / sculk catalyst | name-only | |
| crafter | name-only | |
| copper bulb (all weathering stages) | name-only | |
| lightning rod (all stages) | name-only | |
| powered rail / detector rail / activator rail | name-only | plain rail block only |
| redstone ore (lit state) | partial | ore block exists; no glow-on-touch |

---

## Items

1370 registered items. Rust has ~70 hand-written `Item` variants plus `Item::Block(Block)` for every block.

| Java item family | count | Rust status | notes |
|---|---|---|---|
| swords / pickaxes / axes / shovels / hoes (6 tiers) | 30 | partial | wooden, stone, iron, golden, diamond = 25; netherite missing |
| bow, arrow, spectral arrow | 3 | partial | bow + arrow implemented (`fire_player_arrow`) |
| crossbow, trident, mace, spear, wind charge | 5 | missing | |
| armor (leather/chain/iron/golden/diamond/netherite/turtle), elytra, shield | 26 | missing | no armor system at all |
| food (apple, bread, carrot, cooked meats, golden apple, stews, cake, ...) | ~40 | partial | apple, raw/cooked pork/beef/chicken/mutton, rotten flesh |
| buckets (empty/water/lava/milk/powder snow/fish) | 6 | missing | |
| boats + chest boats + rafts | 22 | missing | |
| minecarts (6) | 6 | missing | |
| potions / splash / lingering / tipped arrows | 4 item forms | missing | |
| music discs | ~20 | missing | |
| dyes | 16 | missing | |
| spawn eggs | 157 kinds | partial | 23 kinds (`SpawnEgg(EntityKind)`) |
| materials (coal, iron/copper/gold ingot, lapis, diamond, emerald, quartz, flint, string, leather, feather, gunpowder, bone, slimeball, honeycomb, ender pearl, snowball, blaze rod, ghast tear, phantom membrane, spider eye, prismarine shard) | ~25 | implemented | |
| raw ores | 3 | implemented | |
| flint and steel | 1 | implemented | lights fire, primes TNT |
| book / written book / map / compass / clock / spyglass / goat horn / bundle / name tag / saddle / lead | ~12 | missing | |
| totem of undying, end crystal, ender eye, experience bottle | 4 | missing | |
| horse armor, wolf armor, smithing templates, banner patterns, pottery sherds | ~40 | missing | |
| shears | 1 | missing | |

---

## Entities

157 entity types, from `EntityType` + MobCategory. Rust implements 23 mob kinds (`EntityKind`): pig, cow, sheep, chicken, zombie, skeleton, creeper, spider, husk, drowned, stray, bogged, wither skeleton, cave spider, enderman, witch, pillager, vindicator, evoker, slime, magma cube, phantom, warden - plus the player, item entities, arrows, snowballs, eggs, ender pearls and primed TNT.

| category | Java entities | Rust status |
|---|---|---|
| monster (44) | blaze, bogged, breeze, camel_husk, cave_spider, creaking, creeper, drowned, elder_guardian, enderman, endermite, ender_dragon, evoker, ghast, giant, guardian, hoglin, husk, illusioner, magma_cube, parched, phantom, piglin, piglin_brute, pillager, ravager, shulker, silverfish, skeleton, slime, spider, stray, vex, vindicator, warden, witch, wither, wither_skeleton, zoglin, zombie, zombie_horse, zombie_nautilus, zombie_villager, zombified_piglin | partial: 19 exist as simple AI mobs (chase/melee/explode); ender_dragon, wither boss mechanics, elder_guardian, ghast, shulker, piglin family, zoglin etc. missing |
| creature (31) | allay, armadillo, bee, camel, cat, chicken, cow, donkey, fox, frog, happy_ghast, goat, horse, llama, mooshroom, mule, ocelot, panda, parrot, pig, polar_bear, rabbit, sheep, skeleton_horse, sniffer, strider, tadpole, trader_llama, turtle, wandering_trader, wolf | partial: chicken, cow, pig, sheep only; no breeding/taming |
| water_ambient (4), water_creature (3), underground_water_creature (1), axolotls (1), ambient (1) | cod, pufferfish, salmon, tropical_fish, dolphin, nautilus, squid, glow_squid, axolotl, bat | missing |
| misc (72) | boats/rafts (22), minecarts (7), player, item, experience_orb, falling_block, tnt, arrow, spectral_arrow, snowball, egg, ender_pearl, eye_of_ender, experience_bottle, fireball family (5), shulker_bullet, llama_spit, wind_charge/breeze_wind_charge, evoker_fangs, wither_skull, firework_rocket, splash/lingering potion, fishing_bobber, trident, item_frame/glow_item_frame, painting, leash_knot, armor_stand, display entities (3), interaction, marker, mannequin, copper_golem, iron_golem, snow_golem, villager, ominous_item_spawner, end_crystal, area_effect_cloud, lightning_bolt | partial: player, item, arrow, snowball, egg, ender_pearl, tnt; the rest missing (no boats, minecarts, villagers, golems, frames, paintings, stands, fishing) |

### AI goals (74 classes in `net.minecraft.world.entity.ai.goal`)

No goal-selector system exists; `mob_tick` is a hardcoded state machine (Wander, Follow, Flee, Chase, Fuse, Idle, Graze) with direct steering and obstacle jumping, no pathfinding.

| status | goal classes |
|---|---|
| implemented | SwellGoal (creeper fuse) |
| partial | MeleeAttackGoal, ZombieAttackGoal, MoveTowardsTargetGoal, NearestAttackableTargetGoal, PanicGoal, AvoidEntityGoal, RangedAttackGoal, RangedBowAttackGoal, RandomStrollGoal, WaterAvoidingRandomStrollGoal |
| missing | Goal, GoalSelector, WrappedGoal, BegGoal, BoatGoals, BreakDoorGoal, BreathAirGoal, BreedGoal, CatLieOnBedGoal, CatSitOnBlockGoal, ClimbOnTopOfPowderSnowGoal, DolphinJumpGoal, DoorInteractGoal, EatBlockGoal, FleeSunGoal, FloatGoal, FollowBoatGoal, FollowFlockLeaderGoal, FollowMobGoal, FollowOwnerGoal, FollowParentGoal, GolemRandomStrollInVillageGoal, InteractGoal, JumpGoal, LandOnOwnersShoulderGoal, LeapAtTargetGoal, LlamaFollowCaravanGoal, LookAtPlayerGoal, LookAtTradingPlayerGoal, MoveBackToVillageGoal, MoveThroughVillageGoal, MoveToBlockGoal, MoveTowardsRestrictionGoal, OcelotAttackGoal, OfferFlowerGoal, OpenDoorGoal, PathfindToRaidGoal, RandomLookAroundGoal, RandomStandGoal, RandomSwimmingGoal, RemoveBlockGoal, RestrictSunGoal, RunAroundLikeCrazyGoal, SitWhenOrderedToGoal, SpearUseGoal, StrollThroughVillageGoal, TemptGoal, TradeWithPlayerGoal, TryFindWaterGoal, UseItemGoal, WaterAvoidingRandomFlyingGoal, target.DefendVillageTargetGoal, target.HurtByTargetGoal, target.NearestAttackableWitchTargetGoal, target.NearestHealableRaiderTargetGoal, target.NonTameRandomTargetGoal, target.OwnerHurtByTargetGoal, target.OwnerHurtTargetGoal, target.ResetUniversalAngerTargetGoal, target.TargetGoal |

Brain/behaviour system (`entity.ai.behavior` 119 classes, `sensing` 27, `memory` 6, `schedule` 2): missing - no brain-based mobs (piglin, hoglin, warden brain).

---

## Status effects (MobEffects, 40)

Rust implements exactly three player effects (`PlayerEffects` in `main.rs`): **poison** (implemented, floors at 1 hp), **wither** (implemented, lethal), **slowness** (implemented, movement multiplier). All others missing: speed, haste, mining_fatigue, strength, instant_health, instant_damage, jump_boost, nausea, **regeneration** (partial: witch heals mobs), resistance (mob-side only), fire_resistance, water_breathing, invisibility, blindness, night_vision, hunger, weakness, health_boost, absorption, saturation, glowing, levitation, luck, unluck, slow_falling, conduit_power, dolphins_grace, bad_omen, hero_of_the_village, darkness, trial_omen, raid_omen, wind_charged, weaving, oozing, infested, breath_of_the_nautilus.

---

## Enchantments (43)

All missing - there is no enchantment system, no enchanted book, no enchanting table UI, no anvil combining. Names in 1.21.11: protection, fire_protection, feather_falling, blast_protection, projectile_protection, respiration, aqua_affinity, thorns, depth_strider, frost_walker, binding_curse, soul_speed, swift_sneak, sharpness, smite, bane_of_arthropods, knockback, fire_aspect, looting, sweeping_edge, efficiency, silk_touch, unbreaking, fortune, power, punch, flame, infinity, luck_of_the_sea, lure, loyalty, impaling, riptide, channeling, multishot, quick_charge, piercing, density, breach, wind_burst, lunge, mending, vanishing_curse.

---

## Potions and brewing (46 potions)

All missing. No potion items, no brewing stand behaviour, no splash/lingering forms. Base potions (water, mundane, thick, awkward) and all effect potions exist only as Java data.

---

## Inventory and menus

| MenuType (25) | Rust status |
|---|---|
| generic_9x1..9x6 (chest sizes) | partial: single chest (27) only |
| generic_3x3, crafter_3x3 | name-only |
| crafting | implemented |
| furnace | implemented |
| blast_furnace, smoker | name-only |
| anvil, beacon, brewing_stand, enchantment, grindstone, hopper, lectern, loom, merchant, shulker_box, smithing, cartography_table, stonecutter | name-only |
| inventory (player) | implemented: hotbar, backpack, 2x2/3x3 crafting, creative palette |

Slot interactions implemented: left/right click, shift-click quick move, number-key hotkey, cursor stack, creative pick, furnace/chest/crafting slots. Missing: drag-distribution, double-click gather, armor/offhand slots, merchant/enchant/anvil logic, container horse inventory, ender chest.

---

## GUI screens

201 top-level screen classes in `net.minecraft.client.gui.screens` (359 including inner classes). Rust has 10 `Screen` variants: Boot, Title, SelectWorld, CreateWorld, Loading, Paused, Inventory, SignEditor, Dead, Multiplayer.

| Java screen group (count) | Rust status | notes |
|---|---|---|
| Title, options (17), accessibility onboarding | partial | Title + Options pages Main/Video/Controls/Mouse/Language/Accessibility/ResourcePacks/Credits |
| World selection (18), CreateWorld variants (CreateBuffetWorld, CreateFlatWorld, ...) | partial | SelectWorld/CreateWorld with Game/World/More tabs; no buffet/flat/debug presets beyond superflat toggle; Re-Create disabled ("Not implemented yet") |
| Inventory container screens (59) | partial | Inventory, Furnace, Chest only; no anvil/enchant/brewing/beacon/shulker/hopper/merchant/stonecutter/loom/cartography/smithing/grindstone/crafter |
| Recipe book (13) | partial | Recipe tab in inventory |
| Advancements (6) | missing | |
| Statistics / achievements (2) | missing | |
| Multiplayer (7), realms/transfer, ConnectScreen, DisconnectedScreen | partial | LAN discovery + direct Java-server connect; no server list editing, no realms |
| Options subpages (17): Video, Controls, Language, Chat, Skin, Pack selection, Sounds, Mouse | partial | several pages exist but audio/skin/chat settings limited |
| Debug screens (3): DebugOptions, GameModeSwitcher | missing | no F3 debug screen UI (a `DebugInfo` struct drives a HUD overlay) |
| Dialog screens (17), telemetry (3), social (5), reporting (9), packs (4) | missing | no dialogs, telemetry consent, social interactions or reporting |
| DeathScreen, PauseScreen, ChatScreen, SignEditor | implemented | |
| CreditsAndAttribution, DemoIntro, DatapackLoadFailure, AccessibilityOnboarding, Confirm/Alert | partial | Credits page only |

---

## Crafting and recipes

| Java recipe system | Rust status | notes |
|---|---|---|
| Crafting (shaped/shapeless/transmute), special crafting | partial | `crafting.rs`: ~60 hardcoded shaped/shapeless recipes |
| Smelting | partial | 14 furnace inputs (`smelt_result`), fuel table subset |
| Blasting / Smoking / Campfire cooking | missing | |
| Stonecutting | missing | |
| Smithing transform / trim | missing | |
| Brewing | missing | |
| Recipe book, unlocking, `RecipeType` registry | missing | |

---

## Worldgen

| Java system | Rust status | notes |
|---|---|---|
| Noise router / density functions | implemented | vanilla density graph data (`density_data.rs`, `density.rs`) |
| Climate / multi-noise biome source | partial | climate sampler + `local_biome` folding 25 jar names into 7 profiles |
| Aquifers | implemented | `aquifer.rs` (jar `euc$c`) |
| Surface rules | implemented | `surface.rs` / `surface_data.rs` |
| Carvers (cave, canyon, nether cave, underwater cave) | partial | two ImprovedNoise fields, interim cave carving |
| Feature types (~70) | partial | Ore, Lake, Spring in `features.rs`; trees/vegetation in `world.rs` |
| Placement modifiers (~40) | partial | count, rarity, in_square, height range/heightmap, biome |
| Structure types (~30) | partial | see Structures |
| Structure sets / jigsaw pools | partial | villages use the jar jigsaw pool data (`village_data.rs`, 1.5 MB) |
| Noise settings / dimension types | partial | overworld only |
| Flat / debug / buffet generators | partial | superflat only |

### Biomes

65 registered biomes. Rust has 7 local profiles (Ocean, Desert, SnowyPlains, Taiga, Jungle, Forest, Plains) with 25 jar biome names explicitly mapped in `local_biome`; the remaining 40 fall to the default profile. Missing per-biome vegetation, mob spawns, colours and structure placement beyond the folded profiles.

---

## Dimensions

| Java dimension | Rust status |
|---|---|
| Overworld (`overworld`, `overworld_caves` dimension types) | implemented (single world, Y -64..319, 384 tall, sea-level constant 127 in `world.rs`) |
| The Nether (`the_nether`) | missing - netherrack/soul sand/glowstone exist as blocks only |
| The End (`the_end`) | missing - end stone/purpur exist as blocks only |
| Portal travel (`NetherPortalBlock`, `EndPortalBlock`), respawn anchors | missing - textures only |

---

## Structures

Java structure types: buried_treasure, desert_pyramid, end_city, igloo, jigsaw (villages, outposts, ancient city, trail ruins, bastion, ...), jungle_temple, mineshaft, nether_fortress, nether_fossil, ocean_monument, ocean_ruin, ruined_portal, shipwreck, stronghold, swamp_hut, woodland_mansion, plus Trial Chambers.

Rust implements: mineshaft, village, desert pyramid, swamp hut, igloo, shipwreck, buried treasure. Missing: stronghold, nether fortress, end city, ocean monument, ocean ruins, woodland mansion, pillager outpost, ancient city, trial chambers, trail ruins, ruined portal, jungle temple, nether fossil, bastion remnant, bogged dungeon etc. Loot tables in structures are approximated/skipped.

---

## Game modes, difficulty, game rules

| Java feature | Rust status |
|---|---|
| survival / creative / adventure / spectator | partial - survival and creative only (`save.rs::GameMode`) |
| difficulty: peaceful / easy / normal / hard | implemented (`survival.rs::Difficulty`, starve floors) |
| hardcore | missing |
| demo mode | missing |
| game rules (59) | missing - no `/gamerule`; world creation exposes flat, cheats, difficulty, gamemode only |

---

## Commands

~80 Java commands (100 command classes). Rust: `/gamemode /give /kill /seed /summon /time /tp` plus the non-vanilla `/slim`, gated by the world's cheats flag.

| Java command | Rust | | Java command | Rust |
|---|---|---|---|---|
| advancement | missing | | list | missing |
| attribute | missing | | locate | missing |
| ban / ban-ip / banlist / pardon / pardon-ip / whitelist / op / deop / kick | missing | | loot | missing |
| bossbar | missing | | msg / teammsg / tellraw | missing |
| chase | missing | | particle | missing |
| clear | missing | | perf | missing |
| clone | missing | | place | missing |
| damage | missing | | play sound | missing |
| data | missing | | publish | missing |
| datapack | missing | | raid | missing |
| debug / debugconfig / debugmobspawning / debugpath | missing | | random | missing |
| defaultgamemode | missing | | recipe | missing |
| dialog | missing | | reload | missing |
| difficulty | partial (menu only) | | return | missing |
| effect | missing | | ride | missing |
| emote | missing | | rotate | missing |
| enchant | missing | | save-all / save-on / save-off | missing |
| execute | missing | | say | partial (chat text exists) |
| experience | missing | | schedule | missing |
| fetchprofile | missing | | scoreboard | missing |
| fill | missing | | seed | implemented |
| fillbiome | missing | | setblock | missing |
| forceload | missing | | setidletimeout | missing |
| function | missing | | setspawn / setworldspawn | missing |
| gamemode | implemented | | spawnarmortrims | missing |
| gamerule | missing | | spectate | missing |
| give | implemented | | spreadplayers / teleport / tp | tp implemented |
| help | missing | | stop | missing |
| in | missing | | stopsound | missing |
| item | missing | | stopwatch | missing |
| jfr | missing | | summon | implemented |
| kill | implemented | | tag / team / title / tick / time / transfer / trigger / version / warden_spawn_tracker / waypoint / weather / worldborder | time implemented; rest missing |

---

## Network protocol and multiplayer

189 packet classes in `protocol.game` (55 serverbound, 125 clientbound, 9 shared), plus login/status/configuration protocols. Rust implements a working subset of protocol 774 (1.21.11): a Java-protocol client (`java_client.rs`), a dedicated server (`javaproto.rs::run_server`, `voxel-server` binary), and a LAN protocol (`net.rs`). Covered: handshake/login (offline UUID, encryption request path in the client), configuration, join, chunk streaming (external mode), movement, chat, inventory sync, entity spawn/move subset, keep-alive, disconnect. Not covered: the full packet surface (scoreboard, boss bars, advancements, commands, titles, maps, book/sign editing over the wire, player list, resource pack negotiation, chat signing/reporting, transfer, realms).

| Java network system | Rust status |
|---|---|
| Status (MOTD/ping) | implemented |
| Login (offline-mode; online-mode auth) | partial - offline UUID only |
| Encryption / compression | implemented (RSA path, zlib framing) |
| Configuration phase | implemented |
| Play packets (189) | partial subset |
| Chat signing / reporting | missing |
| Resource pack push | missing |
| Server list (multiple servers), realms | missing |
| LAN discovery (multicast) | implemented |
| Dedicated server, whitelist/ops/bans, RCON/query | partial - server exists, no admin surfaces |

---

## Server

`net.minecraft.server` (71 classes in `server.level` alone): dedicated server, MinecraftServer, ServerLevel, ServerPlayer, chunk ticket system, player list, whitelist, bans, RCON, query, game profile cache, server GUI.

Rust: `voxel-server` binary + `javaproto::run_server` (world mutex, client list, view distance clamped 1..8, entity ids). Missing: player list/whitelist/ops, bans, RCON, query, tick loop configuration, server.properties equivalent, admin commands, save/stop lifecycle, dedicated GUI.

---

## Data components and registries

104 data components in `DataComponents` (custom_data, max_stack_size, damage, enchantments, attribute_modifiers, food, tool, container, banner_patterns, potion_contents, charged_projectiles, etc.). Rust uses its own `ItemStack` (item + count + durability) and ignores NBT components entirely - 0 of 104 implemented.

Registries: Java has 80+ dynamic registries (block, item, entity_type, biome, dimension_type, damage_type, enchantment, jukebox_song, painting_variant, trim_material, wolf_variant, ...). Rust uses generated static tables for blocks/items/entity types and hardcoded enums elsewhere; no registry abstraction, no datapack-driven entries.

---

## Attributes (35)

All missing as a system: armor, armor_toughness, attack_damage, attack_knockback, attack_speed, block_break_speed, block_interaction_range, burning_time, camera_distance, explosion_knockback_resistance, entity_interaction_range, fall_damage_multiplier, flying_speed, follow_range, gravity, jump_strength, knockback_resistance, luck, max_absorption, max_health, mining_efficiency, movement_efficiency, movement_speed, oxygen_bonus, safe_fall_distance, scale, sneaking_speed, spawn_reinforcements, step_height, submerged_mining_speed, sweeping_damage_ratio, tempt_range, water_movement_efficiency, waypoint_transmit_range, waypoint_receive_range. Rust hardcodes per-species constants (`mob_max_health`, speeds).

---

## Sounds

1637 sound event ids: block 778, entity 774, item 62, ui 9, ambient 6, weather 3, event 3, enchant 1. Rust has no audio backend at all - 0 implemented. The only sound-related code is the menu label "Music & Sounds..." and the wolf sound-variant protocol field.

---

## Particles

115 particle types. Rust has 7 placeholder kinds with atlas stand-ins (`particle_tile`): Heart, Poof, BlockDebris, Flame, Smoke, Bubble, Splash. All other particles (campfire smoke, lava droplets, explosions, portal, end rod, note, crit, enchanted hit, dragon breath, sculk soul, shriek, wax on/off, dust, dust colour transition, falling dust, item pickup, totem, spit, squid ink, glow, trial spawner/flame/omen, vault connection, infested, ominous spawning, sonic boom, tinted leaves, etc.) are missing, as are the PCAP particle textures (placeholder art only).

---

## Rendering

Java `client.renderer` has 901 classes (entity 287, item 63, block entity 58, texture 33, block 32, debug 28, ...). Rust has a custom wgpu renderer (`render.rs`) with one WGSL shader (world + HUD entry points), chunk meshing with per-vertex light and fog, model loading from resource packs (`model.rs`), a texture atlas (`texture.rs`), TTF font rendering (`font_ttf.rs`), hand-written entity models for the 23 mobs (`entity.rs`), item/HUD sprites, and 7 particle kinds.

| Java rendering system | Rust status |
|---|---|
| Chunk/block meshing, culling, block models | implemented (custom) |
| Entity renderers (287) | partial - 23 hand-built mob models |
| Block entity renderers (58) | partial - chests/furnaces as block models; sign model rotates by stored rotation, sign text not drawn in-world |
| Item rendering (63) | partial - held items, HUD icons |
| Shaders / post-processing / shadows | missing - single forward shader, no shadow, bloom, SSAO or tonemapping |
| Particles/textures | partial - placeholder art |
| Fonts (default + unicode) | partial - TTF pack fonts + built-in |
| Screen widgets (buttons, lists, edits, toasts) | partial - egui-based menus with MC-style buttons |
| Text effects, tooltips, advancement toasts | partial (tooltips) / missing (toasts) |

---

## Resources and packs

| Java system | Rust status |
|---|---|
| ResourceLocation / ResourceKey / registry keys (`net.minecraft.resources`) | partial - `"minecraft:x"` strings in generated tables and enums; no registry-key abstraction |
| Registry / RegistryAccess / Holder / HolderLookup | partial - hardcoded static tables (`Block::from_id`, `ENTITY_TYPE_NAMES`, ...) |
| TagKey / tags | missing - no tag registry |
| Pack metadata (`pack.mcmeta`, MetadataSection) | partial - pack description read |
| Resource pack discovery, ordering, filtering | implemented (`resourcepack.rs`) |
| Pack textures, models, fonts, lang | implemented |
| Built-in pack + mod-provided packs | partial |
| Data packs (recipes, loot, tags, worldgen JSON) | missing |
| Tags (block/item/entity/...) | missing - no tag registry |
| Loot tables (data.loot 25 classes) | missing - hardcoded drops |
| Advancements data | missing |
| Sounds.json / audio | missing |
| Shader assets | missing |

---

## Combat, health, hunger, XP

| System | Rust status | notes |
|---|---|---|
| Health, damage, knockback, invulnerability window | implemented | `invulnerable_time`, `last_hurt`, vanilla knockback constants |
| Hunger, saturation, exhaustion, natural regen/starve | implemented | `survival.rs` |
| Fall damage | implemented | `fall_damage_for` |
| XP: orbs, levels, bar | partial | XP granted by ores/mobs/smelting; no experience orb entity |
| Attack strength/cooldown | implemented | attack indicator |
| Critical hits | partial | crit particle burst only; no crit damage multiplier found |
| Armor mitigation | missing | |
| Shield blocking | missing | |
| Bow (full draw) | implemented | arrows damage/kill mobs |
| Crossbow / trident | missing | |
| Sweeping attack | missing | |
| Drowning / air supply | partial | air supply drains underwater (`player.rs`), bubble HUD |
| Fire/lava damage | partial | undead daylight burning; fire block exists but no spread; no lava contact damage found |

---

## Advancements, statistics, scoreboard, teams, bossbar

All missing. Java has 83 criterion classes, `Stats` registry, scoreboard objectives/teams/boss events. Rust has none of these systems; the only mentions are menu strings and the Java protocol NBT in `javaproto_data.rs`.

---

## Save and world storage

| Java system | Rust status |
|---|---|
| Anvil region files (.mca), NBT, level.dat | missing |
| Custom chunk format | implemented (`save.rs`, SAVE_FORMAT_VERSION 4, own meta/settings format) |
| Datapack functions / structure templates (nbt) | missing |
| Player data (inventory, position, gamemode) | implemented (custom) |
| World import/export | missing |

---

## Summary of systems where the Rust project is ahead or at parity

For completeness: the Rust project is a working client + Java-protocol server with terrain generation from the vanilla density/climate/aquifer/surface data, redstone basics (dust/repeater/comparator/pistons/buttons/plates/lever/lamp), chests/furnaces/crafting, beds and sleeping, signs, resource-pack loading, LAN + Java-protocol multiplayer, a dedicated server binary, and a full 1.21.11 block/item/entity-type registry data set for protocol compatibility. Everything above marked missing/name-only is the gap surface.
