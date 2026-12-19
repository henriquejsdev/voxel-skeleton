use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use image::DynamicImage;

/// The shared resource-packs folder (v0.32): one home for every
/// install/snapshot next to the shared worlds folder, instead of each
/// snapshot exe needing its own `resourcepacks/` copy. Honors
/// `VOXEL_RESOURCEPACKS_DIR` when set.
pub fn shared_resourcepacks_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("VOXEL_RESOURCEPACKS_DIR") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    let profile = std::env::var("USERPROFILE").ok()?;
    if profile.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(profile)
            .join(".voxel-skeleton")
            .join("resourcepacks"),
    )
}

/// Discovers resource packs in order: shared folder first, then next
/// to the executable, then `./resourcepacks` (cwd entries come last
/// so they override exe-side entries; later packs win per texture).
/// Snapshot exes under `versions/` have no local `resourcepacks/`,
/// which is exactly why the shared folder exists.
/// The official Minecraft Java resourcepacks folder (read-only use):
/// where the operator's pack actually lives for Java, so the clone
/// finds it without copying. `%APPDATA%\.minecraft\resourcepacks`,
/// falling back to `%USERPROFILE%\AppData\Roaming\.minecraft\...`.
pub fn minecraft_resourcepacks_dir() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return Some(
                PathBuf::from(appdata)
                    .join(".minecraft")
                    .join("resourcepacks"),
            );
        }
    }
    let profile = std::env::var("USERPROFILE").ok()?;
    if profile.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(profile)
            .join("AppData")
            .join("Roaming")
            .join(".minecraft")
            .join("resourcepacks"),
    )
}

pub fn discover_resourcepacks() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push_dir = |dirs: &mut Vec<PathBuf>, d: PathBuf| {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    };
    if let Some(shared) = shared_resourcepacks_dir() {
        push_dir(&mut dirs, shared);
    }
    if let Some(mc) = minecraft_resourcepacks_dir() {
        push_dir(&mut dirs, mc);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            push_dir(&mut dirs, parent.join("resourcepacks"));
            // Launcher profiles of THIS snapshot exe (cwd is usually
            // the profile dir, but be explicit when it isn't).
            push_profile_pack_dirs(parent, &mut dirs);
            // Sibling snapshots (versions/<v>/ layout): every other
            // version's packs are visible too — dedup by file name in
            // discover_from_dirs keeps the shared/MC copy winning.
            if let Some(versions_dir) = parent.parent() {
                push_profile_pack_dirs(versions_dir, &mut dirs);
                if let Ok(entries) = std::fs::read_dir(versions_dir) {
                    for entry in entries.flatten() {
                        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            let sib = entry.path();
                            if sib != parent {
                                push_dir(&mut dirs, sib.join("resourcepacks"));
                                push_profile_pack_dirs(&sib, &mut dirs);
                            }
                        }
                    }
                }
            }
        }
    }
    push_dir(&mut dirs, PathBuf::from("resourcepacks"));
    discover_from_dirs(&dirs)
}

/// `<root>/profiles/*/resourcepacks` for launcher-managed snapshots.
fn push_profile_pack_dirs(root: &Path, dirs: &mut Vec<PathBuf>) {
    let profiles = root.join("profiles");
    let Ok(entries) = std::fs::read_dir(&profiles) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            let d = entry.path().join("resourcepacks");
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
}

/// Scans each directory in order: `*.zip` files (extension case-insensitive)
/// and folders not starting with `.`, sorted by file name within a directory.
/// Missing/unreadable directories yield no entries.
fn discover_from_dirs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for dir in dirs {
        let read_dir = match std::fs::read_dir(dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let mut paths: Vec<PathBuf> = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !name.starts_with('.') {
                    paths.push(path);
                }
            } else if path.is_file() && is_zip_path(&path) {
                paths.push(path);
            }
        }
        paths.sort_by_key(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        });
        for p in paths {
            // First root wins per pack name (shared folder has priority
            // over exe-local/profile/sibling copies of the same pack).
            let key = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if seen_names.insert(key) {
                out.push(p);
            }
        }
    }
    out
}

fn pack_file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Removes packs whose `file_name` (lossy) is in `disabled`, then orders the
/// rest: packs named in `order` come first, in list order, followed by the
/// remaining packs in discovery order (stable). A repeated name in `order`
/// is ignored after its first occurrence.
pub fn order_and_filter_packs(
    packs: Vec<PathBuf>,
    disabled: &[String],
    order: &[String],
) -> Vec<PathBuf> {
    let mut remaining: Vec<PathBuf> = packs
        .into_iter()
        .filter(|pack| !disabled.iter().any(|name| name == &pack_file_name(pack)))
        .collect();
    let mut out: Vec<PathBuf> = Vec::with_capacity(remaining.len());
    let mut seen_order: HashSet<&str> = HashSet::new();
    for name in order {
        if !seen_order.insert(name.as_str()) {
            continue;
        }
        let mut i = 0;
        while i < remaining.len() {
            if pack_file_name(&remaining[i]) == *name {
                out.push(remaining.remove(i));
            } else {
                i += 1;
            }
        }
    }
    out.extend(remaining);
    out
}

fn is_zip_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
}

/// GUI button sprite keys consumed by the menu, in addition to the tile
/// textures in `crate::texture::TILE_PATHS`.
const GUI_BUTTON_TEXTURE_KEYS: [&'static str; 13] = [
    "gui/sprites/widget/button.png",
    "gui/sprites/widget/button_highlighted.png",
    "gui/sprites/widget/button_disabled.png",
    // Title-screen bottom-row glyphs (15x15, jar `gui/sprites/icon/`).
    "gui/sprites/icon/language.png",
    "gui/sprites/icon/accessibility.png",
    // Create-world tab sprites (130x24 widget tabs).
    "gui/sprites/widget/tab.png",
    "gui/sprites/widget/tab_selected.png",
    "gui/sprites/widget/tab_highlighted.png",
    // Menu dirt backgrounds (16x16 tiles, tiled by the painter) — the
    // menu reads them but the loader never asked, so they were always
    // absent (audit finding: GuiButtons.background always None).
    "gui/menu_background.png",
    "gui/menu_list_background.png",
    // Title wordmark + edition badge (jar `gui/title/`).
    "gui/title/minecraft.png",
    "gui/title/edition.png",
    // Panorama vignette stretched over the title backdrop
    // (`hor.renderPanorama` blits it full-screen after the cubemap).
    "gui/title/background/panorama_overlay.png",
];

/// HUD sprite keys consumed by the menu's sprite HUD (crosshair, hotbar
/// frame + selection, heart trio, food trio, XP bar track + progress).
/// Both XP entries verified present in `minecraft-assets-26.4.zip` under
/// `assets/minecraft/textures/gui/sprites/hud/` (182x5 each).
const HUD_TEXTURE_KEYS: [&'static str; 17] = [
    "gui/sprites/hud/crosshair.png",
    "gui/sprites/hud/hotbar.png",
    "gui/sprites/hud/hotbar_selection.png",
    "gui/sprites/hud/heart/container.png",
    "gui/sprites/hud/heart/full.png",
    "gui/sprites/hud/heart/half.png",
    "gui/sprites/hud/food_empty.png",
    "gui/sprites/hud/food_half.png",
    "gui/sprites/hud/food_full.png",
    "gui/sprites/hud/experience_bar_background.png",
    "gui/sprites/hud/experience_bar_progress.png",
    // Air-bubble row (jar `gui/sprites/hud/air*.png`, 9x9 each).
    "gui/sprites/hud/air.png",
    "gui/sprites/hud/air_empty.png",
    "gui/sprites/hud/air_bursting.png",
    // Crosshair attack indicator (jar `gui/sprites/hud/crosshair_attack_indicator_*.png`).
    "gui/sprites/hud/crosshair_attack_indicator_background.png",
    "gui/sprites/hud/crosshair_attack_indicator_progress.png",
    "gui/sprites/hud/crosshair_attack_indicator_full.png",
];

/// Container panel texture keys consumed by the menu's inventory /
/// crafting-table screens (`container_sprites_from_pack` in menu.rs).
const CONTAINER_TEXTURE_KEYS: [&'static str; 15] = [
    "gui/container/inventory.png",
    "gui/container/crafting_table.png",
    "gui/container/furnace.png",
    // Chest panel: pre-26.x packs ship `generic_3x9.png` (176x168);
    // the 26.x jar merges all generic containers into
    // `generic_54.png` (256x256 sheet, 176x222 six-row panel at the
    // top-left) — menu.rs composites a 3-row panel from it.
    "gui/container/generic_3x9.png",
    "gui/container/generic_54.png",
    // Furnace progress sprites (jar `gui/sprites/container/furnace/`:
    // lit flame 14x14, burn arrow 24x16).
    "gui/sprites/container/furnace/lit_progress.png",
    "gui/sprites/container/furnace/burn_progress.png",
    // Empty armor/offhand slot ghost icons (jar slot sprites, 16x16).
    "gui/sprites/container/slot/helmet.png",
    "gui/sprites/container/slot/chestplate.png",
    "gui/sprites/container/slot/leggings.png",
    "gui/sprites/container/slot/boots.png",
    "gui/sprites/container/slot/shield.png",
    // Base slot frame + hover highlights (jar `gui/sprites/container/`:
    // slot.png 18x18, slot_highlight_back/front.png 24x24). The menu
    // previously painted all three procedurally.
    "gui/sprites/container/slot.png",
    "gui/sprites/container/slot_highlight_back.png",
    "gui/sprites/container/slot_highlight_front.png",
];

/// Creative-inventory textures consumed by the menu's creative palette
/// (`container_sprites_from_pack` in menu.rs), verified present in
/// minecraft-assets-26.4.zip under `assets/minecraft/textures/`:
/// the two 195x136 panel sheets (`tab_items.png` for item-group tabs,
/// `tab_item_search.png` for the Search tab, each stored on a 256x256
/// sheet), the 12x15 scrollbar thumb (+ disabled variant), and the
/// 26x32 tab sprites for both strips (`tab_top_*` / `tab_bottom_*`,
/// selected and unselected, columns 1..7). Each key is independent;
/// the menu keeps its procedural panel/tabs only for a key that is
/// absent from the active pack.
pub const CREATIVE_INVENTORY_TEXTURE_KEYS: [&'static str; 32] = [
    "gui/container/creative_inventory/tab_items.png",
    "gui/container/creative_inventory/tab_item_search.png",
    "gui/sprites/container/creative_inventory/scroller.png",
    "gui/sprites/container/creative_inventory/scroller_disabled.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_1.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_2.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_3.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_4.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_5.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_6.png",
    "gui/sprites/container/creative_inventory/tab_top_selected_7.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_1.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_2.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_3.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_4.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_5.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_6.png",
    "gui/sprites/container/creative_inventory/tab_top_unselected_7.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_1.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_2.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_3.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_4.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_5.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_6.png",
    "gui/sprites/container/creative_inventory/tab_bottom_selected_7.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_1.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_2.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_3.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_4.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_5.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_6.png",
    "gui/sprites/container/creative_inventory/tab_bottom_unselected_7.png",
];

/// Recipe-book button texture keys, in priority order. The first is the
/// path named by the F1 brief (`gui/container/recipe_book.png`); the
/// 26.4 pack actually ships the vanilla 20x18 button sprite under
/// `gui/sprites/recipe_book/button.png` (verified in
/// minecraft-assets-26.4.zip: there is no `gui/container/recipe_book.png`,
/// and `gui/recipe_book.png` is the 147x166 panel), so that is the second
/// candidate. menu.rs draws the top-left 20x18 region of whichever
/// resolves and falls back to the procedural book when none does.
pub const RECIPE_BOOK_TEXTURE_KEYS: [&'static str; 2] = [
    "gui/container/recipe_book.png",
    "gui/sprites/recipe_book/button.png",
];

/// Recipe-book panel sprites (verified in minecraft-assets-26.4.zip):
/// category tab backgrounds, slot state frames, the craftable-only
/// overlay button and the pagination arrows. Each is independent; the
/// menu paints the procedural fallback when a sprite is absent.
pub const RECIPE_SPRITE_KEYS: [&'static str; 14] = [
    "gui/sprites/recipe_book/tab.png",
    "gui/sprites/recipe_book/tab_selected.png",
    "gui/sprites/recipe_book/page_forward.png",
    "gui/sprites/recipe_book/page_backward.png",
    "gui/sprites/recipe_book/slot_craftable.png",
    "gui/sprites/recipe_book/slot_uncraftable.png",
    "gui/sprites/recipe_book/slot_highlight_front.png",
    "gui/sprites/recipe_book/crafting_overlay.png",
    "gui/sprites/recipe_book/crafting_overlay_highlighted.png",
    // Craftable-only filter toggle (jar sprites are 26x16, exactly the
    // vanilla RecipeBookComponent filter button) and the 147x166 panel
    // sheet slice of `gui/recipe_book.png`.
    "gui/sprites/recipe_book/filter_enabled.png",
    "gui/sprites/recipe_book/filter_disabled.png",
    "gui/sprites/recipe_book/filter_enabled_highlighted.png",
    "gui/sprites/recipe_book/filter_disabled_highlighted.png",
    "gui/recipe_book.png",
];

/// Player skin keys consumed by the menu's inventory doll
/// (`skin_from_pack` in menu.rs). Single source of truth for the
/// list, in priority order (wide steve first, slim last): the loader
/// keeps exactly these keys, and menu.rs re-exports this const
/// (`pub use`) so the bin and main.rs share the one definition.
/// Research report §2.2 puts the real pack entries under
/// `textures/entity/player/wide/steve.png` (+ alex/slim variants), so
/// those wide paths are the ones that actually resolve in the pack;
/// the flattened `entity/player/steve.png` / `entity/player/alex.png`
/// spellings are kept too for packs that ship the skin unnested.
pub const SKIN_TEXTURE_KEYS: [&'static str; 6] = [
    "entity/player/wide/steve.png",
    "entity/player/steve.png",
    "entity/player/wide/alex.png",
    "entity/player/alex.png",
    "entity/player/slim/steve.png",
    "entity/player/slim/alex.png",
];

/// Temperate passive-entity texture keys consumed by the F6 entity preview,
/// derived from `EntityKind::pack_texture_keys` in `crate::entity` so the
/// loader filter can never drift from the names the entity upload actually
/// requests (a key missing here silently degrades that mob to its flat
/// procedural fallback tint). Sheep contributes both its base skin and the
/// wool layer texture. The 26.4 pack ships these under
/// `assets/minecraft/textures/entity/...` (e.g. chicken
/// `entity/chicken/chicken_temperate.png`, verified 64x32 in
/// minecraft-assets-26.4.zip).
fn entity_texture_keys() -> impl Iterator<Item = &'static str> {
    // Beta.5.3: ALL kinds (hostiles included — they were never
    // loaded before) plus the 26.x aliases for temperate animals.
    crate::entity::EntityKind::ALL_KINDS
        .iter()
        .flat_map(|kind| {
            kind.pack_texture_keys()
                .iter()
                .copied()
                .chain(kind.pack_texture_aliases().iter().copied())
        })
}

/// The consumed texture keys: every tile path in
/// `crate::texture::TILE_PATHS`, the crack/sky companion keys in
/// `crate::texture::AUX_TEXTURE_KEYS` (destroy stages, sun, moon, clouds),
/// plus the grass-side overlay
/// (`block/grass_block_side_overlay.png`, composited over tile 1 by
/// `crate::texture::compose_atlas`), the GUI button sprites, the
/// container panel textures, and `block/water.png` (the tile-10 fallback
/// used by `compose_atlas` when `block/water_still.png` is absent).
/// Computed from `TILE_PATHS` at runtime so the tile list is never
/// duplicated here.
fn needed_texture_keys() -> HashSet<&'static str> {
    let mut keys: HashSet<&'static str> = crate::texture::TILE_PATHS
        .iter()
        .flatten()
        .copied()
        .collect();
    keys.extend(crate::texture::AUX_TEXTURE_KEYS.iter().copied());
    keys.insert("block/grass_block_side_overlay.png");
    keys.insert("block/water.png");
    // Chest entity sheet, cut into block tiles 116-119 by compose_atlas.
    keys.insert("entity/chest/normal.png");
    // Emissive eyes layers, composited over the base sheet at upload
    // (upload_entity_textures): enderman + phantom (beta.5.6).
    keys.insert("entity/enderman/enderman_eyes.png");
    keys.insert("entity/phantom_eyes.png");
    keys.insert("entity/phantom/phantom_eyes.png");
    keys.extend(GUI_BUTTON_TEXTURE_KEYS.iter().copied());
    keys.extend(HUD_TEXTURE_KEYS.iter().copied());
    keys.extend(CONTAINER_TEXTURE_KEYS.iter().copied());
    keys.extend(CREATIVE_INVENTORY_TEXTURE_KEYS.iter().copied());
    keys.extend(RECIPE_BOOK_TEXTURE_KEYS.iter().copied());
    keys.extend(RECIPE_SPRITE_KEYS.iter().copied());
    keys.extend(SKIN_TEXTURE_KEYS.iter().copied());
    keys.extend(entity_texture_keys());
    keys
}

/// Loads textures from every pack source in order (later sources win). Within
/// each pack, namespaces other than `minecraft` are processed first and
/// `minecraft` last, so it wins on duplicate keys. Keys are the path after
/// `textures/`, normalized with `/` separators and lowercase. Only consumed
/// keys are returned (the tile textures, the `block/water.png` fallback,
/// the grass overlay, GUI button sprites, HUD sprites, and container
/// panel textures, player skins and temperate entity textures — see
/// `needed_texture_keys`); all other textures are
/// skipped without decoding,
/// so a full game-assets pack costs name scans only, not 30k PNG decodes.
/// Undecodable PNGs and invalid packs are skipped without panicking.
pub fn load_pack_textures(packs: &[PathBuf]) -> HashMap<String, DynamicImage> {
    let mut map: HashMap<String, DynamicImage> = HashMap::new();
    for source in packs {
        let mut collected: Vec<(String, String, DynamicImage)> = if source.is_dir() {
            collect_folder_pack_textures(source)
        } else if source.is_file() {
            match std::fs::read(source) {
                Ok(bytes) => collect_zip_pack_textures(&bytes),
                Err(e) => {
                    eprintln!("skipping unreadable resource pack {}: {e}", source.display());
                    continue;
                }
            }
        } else {
            continue;
        };
        // Stable sort: non-minecraft namespaces first, minecraft last (wins).
        collected.sort_by_key(|item| item.0 == "minecraft");
        for (_namespace, key, image) in collected {
            map.insert(key, image);
        }
    }
    map
}

/// Reads `pack.mcmeta` (folder or zip), preferring the string
/// `pack.description`, otherwise `pack.pack_format` as a string.
pub fn read_pack_description(source: &Path) -> Option<String> {
    let text = if source.is_dir() {
        std::fs::read_to_string(source.join("pack.mcmeta")).ok()?
    } else if source.is_file() {
        let bytes = std::fs::read(source).ok()?;
        read_mcmeta_from_zip(&bytes)?
    } else {
        return None;
    };
    parse_mcmeta_description(&text)
}

fn parse_mcmeta_description(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let pack = value.get("pack")?;
    if let Some(description) = pack.get("description") {
        if let Some(s) = description.as_str() {
            return Some(s.to_string());
        }
    }
    match pack.get("pack_format") {
        Some(v) if v.is_number() => Some(v.to_string()),
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

fn read_mcmeta_from_zip(bytes: &[u8]) -> Option<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).ok()?;
    if let Ok(mut file) = archive.by_name("pack.mcmeta") {
        let mut text = String::new();
        if file.read_to_string(&mut text).is_ok() {
            return Some(text);
        }
    }
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let name = file.name().replace('\\', "/");
        if name == "pack.mcmeta" || name.ends_with("/pack.mcmeta") {
            let mut text = String::new();
            if file.read_to_string(&mut text).is_ok() {
                return Some(text);
            }
        }
    }
    None
}

/// Parses `assets/<namespace>/textures/<key>.png` into `(namespace, key)`,
/// with the key normalized to `/` separators and lowercase. Tolerates wrapper
/// folders (e.g. GitHub-zip packs) by searching for the first `assets/`
/// segment anywhere in the path.
fn parse_namespace_and_key(rel_slash_path: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = rel_slash_path.split('/').collect();
    if parts.len() < 4 {
        return None;
    }
    if !parts[parts.len() - 1].to_lowercase().ends_with(".png") {
        return None;
    }
    for i in 0..parts.len() {
        if !parts[i].eq_ignore_ascii_case("assets") {
            continue;
        }
        // Need i+1 (namespace), i+2 (textures), i+3.. (at least the file name).
        if i + 3 >= parts.len() {
            continue;
        }
        if !parts[i + 2].eq_ignore_ascii_case("textures") {
            continue;
        }
        let namespace = parts[i + 1].to_lowercase();
        if namespace.is_empty() {
            continue;
        }
        let key = parts[i + 3..].join("/").to_lowercase();
        return Some((namespace, key));
    }
    None
}

fn relative_slash_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn walk_png_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let read_dir = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut entries: Vec<_> = read_dir.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            walk_png_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn collect_folder_pack_textures(root: &Path) -> Vec<(String, String, DynamicImage)> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = Vec::new();
    walk_png_files(root, &mut files);
    files.sort_by_key(|p| relative_slash_path(root, p));
    let needed = needed_texture_keys();
    let mut collected = Vec::new();
    for path in files {
        let rel = relative_slash_path(root, &path);
        let Some((namespace, key)) = parse_namespace_and_key(&rel) else {
            continue;
        };
        if !needed.contains(key.as_str()) {
            continue;
        }
        match image::open(&path) {
            Ok(image) => collected.push((namespace, key, image)),
            Err(e) => {
                eprintln!("skipping undecodable texture {}: {e}", path.display());
            }
        }
    }
    collected
}

fn collect_zip_pack_textures(bytes: &[u8]) -> Vec<(String, String, DynamicImage)> {
    let mut archive = match zip::ZipArchive::new(Cursor::new(bytes.to_vec())) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("skipping invalid resource pack zip: {e}");
            return Vec::new();
        }
    };
    let needed = needed_texture_keys();
    let mut collected = Vec::new();
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let raw_name = file.name().to_string();
        if raw_name.ends_with('/') {
            continue;
        }
        let normalized = raw_name.replace('\\', "/");
        let Some((namespace, key)) = parse_namespace_and_key(&normalized) else {
            continue;
        };
        if !needed.contains(key.as_str()) {
            continue;
        }
        let mut data = Vec::new();
        if file.read_to_end(&mut data).is_err() {
            eprintln!("skipping unreadable texture {raw_name} in zip pack");
            continue;
        }
        match image::load_from_memory(&data) {
            Ok(image) => collected.push((namespace, key, image)),
            Err(e) => {
                eprintln!("skipping undecodable texture {raw_name} in zip pack: {e}");
            }
        }
    }
    collected
}

/// Loads block-model and blockstate JSONs from every pack in order (later
/// packs overwrite the same key). Returns `(models, blockstates)`:
///
/// - models: entries with a `models/block/` segment at any depth (zip
///   root-wrapper folders included); the key is the path after the
///   `models/` segment without `.json`, normalized with `/` and lowercase
///   (e.g. `"block/grass_block"`, `"block/cube_all"`).
/// - blockstates: entries with a `blockstates/` segment at any depth; the
///   key is the path after that segment without `.json` (e.g.
///   `"grass_block"`).
///
/// Segment and file-name matching is case-insensitive. Unreadable or
/// unparseable JSON is skipped with a log line, never a panic.
pub fn load_pack_models(packs: &[PathBuf]) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut models: HashMap<String, String> = HashMap::new();
    let mut blockstates: HashMap<String, String> = HashMap::new();
    for source in packs {
        if source.is_dir() {
            collect_folder_pack_models(source, &mut models, &mut blockstates);
        } else if source.is_file() {
            match std::fs::read(source) {
                Ok(bytes) => collect_zip_pack_models(&bytes, &mut models, &mut blockstates),
                Err(e) => {
                    eprintln!("skipping unreadable resource pack {}: {e}", source.display());
                    continue;
                }
            }
        }
    }
    (models, blockstates)
}

/// Bitmap-font data collected from the active packs for the runtime
/// Minecraft font (`crate::font_ttf`): the bitmap providers declared
/// in `font/include/default.json`, the space advances from
/// `font/include/space.json`, and the referenced sheet images keyed
/// by their path after `textures/` (`font/ascii.png` etc). Later
/// packs in the slice win per file, like every other pack loader.
pub struct PackFontData {
    pub providers: Vec<crate::font_ttf::BitmapFontProvider>,
    pub space_advances: Vec<(char, f32)>,
    pub images: HashMap<String, DynamicImage>,
}

/// Parses the bitmap providers out of a `font/include/default.json`
/// document (other provider types are ignored here).
fn parse_bitmap_font_providers(json_text: &str) -> Vec<crate::font_ttf::BitmapFontProvider> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return Vec::new();
    };
    let Some(providers) = value.get("providers").and_then(|p| p.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for provider in providers {
        if provider.get("type").and_then(|t| t.as_str()) != Some("bitmap") {
            continue;
        }
        let Some(file) = provider.get("file").and_then(|f| f.as_str()) else {
            continue;
        };
        let file_key = file.strip_prefix("minecraft:").unwrap_or(file).to_string();
        let height = provider
            .get("height")
            .and_then(|h| h.as_f64())
            .unwrap_or(8.0) as f32;
        let ascent = provider
            .get("ascent")
            .and_then(|a| a.as_f64())
            .unwrap_or((height - 1.0) as f64) as f32;
        let rows: Vec<String> = provider
            .get("chars")
            .and_then(|c| c.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| r.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if !rows.is_empty() {
            out.push(crate::font_ttf::BitmapFontProvider {
                file_key,
                height,
                ascent,
                rows,
            });
        }
    }
    out
}

/// Parses space advances (`" ": 4` etc) from a font JSON document.
fn parse_font_space_advances(json_text: &str) -> Vec<(char, f32)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(providers) = value.get("providers").and_then(|p| p.as_array()) {
        for provider in providers {
            if provider.get("type").and_then(|t| t.as_str()) != Some("space") {
                continue;
            }
            if let Some(advances) = provider.get("advances").and_then(|a| a.as_object()) {
                for (key, advance) in advances {
                    if let (Some(ch), Some(v)) = (key.chars().next(), advance.as_f64()) {
                        out.push((ch, v as f32));
                    }
                }
            }
        }
    }
    out
}

/// Collects font JSONs/sheets from one pack source (folder or zip);
/// later sources overwrite earlier ones per file.
fn collect_font_entries(
    source: &Path,
    default_json: &mut Option<String>,
    space_json: &mut Option<String>,
    images: &mut HashMap<String, DynamicImage>,
) {
    fn handle(
        normalized: &str,
        bytes: &[u8],
        default_json: &mut Option<String>,
        space_json: &mut Option<String>,
        images: &mut HashMap<String, DynamicImage>,
    ) {
        let lower = normalized.to_lowercase();
        if lower.ends_with("font/include/default.json") {
            if let Ok(text) = std::str::from_utf8(bytes) {
                *default_json = Some(text.to_string());
            }
        } else if lower.ends_with("font/include/space.json") {
            if let Ok(text) = std::str::from_utf8(bytes) {
                *space_json = Some(text.to_string());
            }
        } else if lower.ends_with(".png") {
            if let Some(idx) = lower.find("textures/font/") {
                let key = &lower[idx + "textures/".len()..];
                if let Ok(img) = image::load_from_memory(bytes) {
                    images.insert(key.to_string(), img);
                }
            }
        }
    }
    if source.is_dir() {
        let mut files: Vec<PathBuf> = Vec::new();
        walk_all_files(source, &mut files);
        files.sort_by_key(|p| relative_slash_path(source, p));
        for path in files {
            let rel = relative_slash_path(source, &path);
            let lower = rel.to_lowercase();
            let is_font_file = lower.ends_with("font/include/default.json")
                || lower.ends_with("font/include/space.json")
                || (lower.contains("textures/font/") && lower.ends_with(".png"));
            if !is_font_file {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                handle(&rel, &bytes, default_json, space_json, images);
            }
        }
    } else if source.is_file() {
        let Ok(bytes) = std::fs::read(source) else {
            return;
        };
        let mut archive = match zip::ZipArchive::new(Cursor::new(bytes)) {
            Ok(a) => a,
            Err(_) => return,
        };
        for i in 0..archive.len() {
            let mut file = match archive.by_index(i) {
                Ok(f) => f,
                Err(_) => continue,
            };
            if file.is_dir() {
                continue;
            }
            let normalized = file.name().replace('\\', "/");
            let lower = normalized.to_lowercase();
            let is_font_file = lower.ends_with("font/include/default.json")
                || lower.ends_with("font/include/space.json")
                || (lower.contains("textures/font/") && lower.ends_with(".png"));
            if !is_font_file {
                continue;
            }
            let mut buf: Vec<u8> = Vec::new();
            if file.read_to_end(&mut buf).is_err() {
                continue;
            }
            handle(&normalized, &buf, default_json, space_json, images);
        }
    }
}

/// Loads the bitmap font (providers + space advances + sheets) from
/// the given packs, in order (later wins). `None` when no pack ships
/// a usable bitmap provider.
pub fn load_pack_font(packs: &[PathBuf]) -> Option<PackFontData> {
    let mut default_json: Option<String> = None;
    let mut space_json: Option<String> = None;
    let mut images: HashMap<String, DynamicImage> = HashMap::new();
    for source in packs {
        collect_font_entries(source, &mut default_json, &mut space_json, &mut images);
    }
    let providers = parse_bitmap_font_providers(default_json.as_deref()?);
    if providers.is_empty() {
        return None;
    }
    let space_advances = space_json
        .as_deref()
        .map(parse_font_space_advances)
        .unwrap_or_default();
    Some(PackFontData {
        providers,
        space_advances,
        images,
    })
}

/// Vanilla language data + splash lines read from the active packs at
/// runtime (`lang/en_us.json`, `lang/pt_br.json`, `texts/splashes.txt`).
/// Empty maps/vec when no pack ships them: the menu's built-in PT/EN
/// label pairs and splash lists stand.
#[derive(Default)]
pub struct PackLang {
    pub en: HashMap<String, String>,
    pub pt: HashMap<String, String>,
    pub splashes: Vec<String>,
}

/// Loads [`PackLang`] from the given packs, in order (later packs win).
/// Non-string language values (modern `en_us.json` carries a few array
/// values for variant keys) are skipped.
pub fn load_pack_lang(packs: &[PathBuf]) -> PackLang {
    let mut out = PackLang::default();
    for source in packs {
        if source.is_dir() {
            let mut files: Vec<PathBuf> = Vec::new();
            walk_all_files(source, &mut files);
            files.sort_by_key(|p| relative_slash_path(source, p));
            for path in files {
                let rel = relative_slash_path(source, &path);
                if !is_lang_file(&rel) && !is_splash_file(&rel) {
                    continue;
                }
                if let Ok(bytes) = std::fs::read(&path) {
                    merge_lang_entry(&rel, &bytes, &mut out);
                }
            }
        } else if source.is_file() {
            let Ok(bytes) = std::fs::read(source) else {
                continue;
            };
            let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
                continue;
            };
            for i in 0..archive.len() {
                let Ok(mut file) = archive.by_index(i) else {
                    continue;
                };
                if file.is_dir() {
                    continue;
                }
                let normalized = file.name().replace('\\', "/");
                if !is_lang_file(&normalized) && !is_splash_file(&normalized) {
                    continue;
                }
                let mut buf: Vec<u8> = Vec::new();
                if file.read_to_end(&mut buf).is_ok() {
                    merge_lang_entry(&normalized, &buf, &mut out);
                }
            }
        }
    }
    out
}

fn is_lang_file(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.ends_with("lang/en_us.json") || lower.ends_with("lang/pt_br.json")
}

fn is_splash_file(path: &str) -> bool {
    path.to_lowercase().ends_with("texts/splashes.txt")
}

fn merge_lang_entry(path: &str, bytes: &[u8], out: &mut PackLang) {
    let lower = path.to_lowercase();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    if lower.ends_with("lang/en_us.json") || lower.ends_with("lang/pt_br.json") {
        let map = if lower.ends_with("lang/en_us.json") {
            &mut out.en
        } else {
            &mut out.pt
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
            return;
        };
        let Some(obj) = value.as_object() else {
            return;
        };
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(k.clone(), s.to_string());
            }
        }
    } else if is_splash_file(path) {
        let lines: Vec<String> = text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();
        if !lines.is_empty() {
            out.splashes = lines;
        }
    }
}

/// Key from the path segments after a matched segment prefix: lowercased,
/// `/`-joined, with the trailing `.json` stripped from the file name.
fn normalized_json_key(parts: &[&str]) -> Option<String> {
    let last = parts.last()?;
    if !last.to_lowercase().ends_with(".json") {
        return None;
    }
    let mut owned: Vec<String> = parts.iter().map(|p| p.to_lowercase()).collect();
    let last_idx = owned.len() - 1;
    let stripped = owned[last_idx].strip_suffix(".json")?.to_string();
    if stripped.is_empty() {
        return None;
    }
    owned[last_idx] = stripped;
    Some(owned.join("/"))
}

/// Model key for a path containing a `models/block/` segment sequence at
/// any depth: the key starts at the `block` segment, so a model at
/// `.../models/block/cube_all.json` keys as `"block/cube_all"`.
fn model_key_from_path(rel_slash_path: &str) -> Option<String> {
    let parts: Vec<&str> = rel_slash_path.split('/').collect();
    if parts.len() < 3 {
        return None;
    }
    for i in 0..parts.len() - 1 {
        if parts[i].eq_ignore_ascii_case("models")
            && parts[i + 1].eq_ignore_ascii_case("block")
        {
            if i + 2 >= parts.len() {
                return None;
            }
            return normalized_json_key(&parts[i + 1..]);
        }
    }
    None
}

/// Blockstate key for a path containing a `blockstates/` segment at any
/// depth: the path after that segment without `.json` (e.g. `"dirt"`).
fn blockstate_key_from_path(rel_slash_path: &str) -> Option<String> {
    let parts: Vec<&str> = rel_slash_path.split('/').collect();
    for i in 0..parts.len() {
        if parts[i].eq_ignore_ascii_case("blockstates") {
            if i + 1 >= parts.len() {
                return None;
            }
            return normalized_json_key(&parts[i + 1..]);
        }
    }
    None
}

fn insert_model_json(
    rel_slash_path: &str,
    text: String,
    models: &mut HashMap<String, String>,
    blockstates: &mut HashMap<String, String>,
) {
    let model_key = model_key_from_path(rel_slash_path);
    let blockstate_key = if model_key.is_none() {
        blockstate_key_from_path(rel_slash_path)
    } else {
        None
    };
    if model_key.is_none() && blockstate_key.is_none() {
        return;
    }
    if serde_json::from_str::<serde_json::Value>(&text).is_err() {
        eprintln!("skipping invalid JSON model entry {rel_slash_path}");
        return;
    }
    match (model_key, blockstate_key) {
        (Some(key), _) => {
            models.insert(key, text);
        }
        (None, Some(key)) => {
            blockstates.insert(key, text);
        }
        (None, None) => unreachable!(),
    }
}

fn walk_all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let read_dir = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut entries: Vec<_> = read_dir.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            walk_all_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn collect_folder_pack_models(
    root: &Path,
    models: &mut HashMap<String, String>,
    blockstates: &mut HashMap<String, String>,
) {
    if !root.is_dir() {
        return;
    }
    let mut files: Vec<PathBuf> = Vec::new();
    walk_all_files(root, &mut files);
    files.sort_by_key(|p| relative_slash_path(root, p));
    for path in files {
        let rel = relative_slash_path(root, &path);
        if model_key_from_path(&rel).is_none() && blockstate_key_from_path(&rel).is_none() {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => insert_model_json(&rel, text, models, blockstates),
            Err(e) => {
                eprintln!("skipping unreadable model file {}: {e}", path.display());
            }
        }
    }
}

fn collect_zip_pack_models(
    bytes: &[u8],
    models: &mut HashMap<String, String>,
    blockstates: &mut HashMap<String, String>,
) {
    let mut archive = match zip::ZipArchive::new(Cursor::new(bytes.to_vec())) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("skipping invalid resource pack zip: {e}");
            return;
        }
    };
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(_) => continue,
        };
        if file.is_dir() {
            continue;
        }
        let normalized = file.name().replace('\\', "/");
        if model_key_from_path(&normalized).is_none()
            && blockstate_key_from_path(&normalized).is_none()
        {
            continue;
        }
        let mut text = String::new();
        if file.read_to_string(&mut text).is_err() {
            eprintln!("skipping unreadable model entry {normalized} in zip pack");
            continue;
        }
        insert_model_json(&normalized, text, models, blockstates);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::{compose_atlas, generate_atlas};
    use std::io::{Cursor, Write};
    use std::path::PathBuf as TestPathBuf;

    const MAGENTA: [u8; 4] = [255, 0, 255, 255];
    const CYAN: [u8; 4] = [0, 255, 255, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const YELLOW: [u8; 4] = [255, 255, 0, 255];

    struct TempDir(TestPathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("voxel-pack-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn solid_image(w: u32, h: u32, rgba: [u8; 4]) -> DynamicImage {
        DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(w, h, image::Rgba(rgba)))
    }

    fn png_bytes(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        solid_image(w, h, rgba)
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("encode png");
        buf.into_inner()
    }

    fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        solid_image(w, h, rgba)
            .save(path)
            .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
    }

    fn pixel(img: &DynamicImage, x: u32, y: u32) -> [u8; 4] {
        img.to_rgba8().get_pixel(x, y).0
    }

    fn atlas_pixel(atlas: &crate::texture::AtlasImage, tile: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * atlas.width + tile * 16 + x) * 4) as usize;
        [
            atlas.rgba[i],
            atlas.rgba[i + 1],
            atlas.rgba[i + 2],
            atlas.rgba[i + 3],
        ]
    }

    fn make_zip(path: &Path, entries: &[(&str, Vec<u8>)]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn folder_pack_minecraft_and_outro_dirt(base: &Path) -> PathBuf {
        let pack = base.join("pack");
        write_png(
            &pack.join("assets/minecraft/textures/block/dirt.png"),
            16,
            16,
            MAGENTA,
        );
        write_png(
            &pack.join("assets/outro/textures/block/dirt.png"),
            16,
            16,
            CYAN,
        );
        pack
    }

    #[test]
    fn minecraft_namespace_wins_over_other_namespaces_in_folder_pack() {
        let tmp = TempDir::new("ns-priority");
        let pack = folder_pack_minecraft_and_outro_dirt(tmp.path());
        let map = load_pack_textures(&[pack]);
        let dirt = map
            .get("block/dirt.png")
            .expect("dirt texture must be loaded");
        assert_eq!(pixel(dirt, 0, 0), MAGENTA, "minecraft namespace must win");
        assert_eq!(pixel(dirt, 15, 15), MAGENTA);
    }

    #[test]
    fn discover_includes_shared_dir_via_env_override() {
        // v0.32: shared packs folder (snapshots carry no local
        // resourcepacks/); VOXEL_RESOURCEPACKS_DIR points at it here.
        let tmp = TempDir::new("shared-packs");
        let shared = tmp.path().join("shared");
        std::fs::create_dir_all(shared.join("MyPack")).expect("mkdir");
        std::env::set_var("VOXEL_RESOURCEPACKS_DIR", &shared);
        assert_eq!(
            shared_resourcepacks_dir(),
            Some(shared.clone()),
            "env override must win over USERPROFILE default"
        );
        let found = discover_resourcepacks();
        std::env::remove_var("VOXEL_RESOURCEPACKS_DIR");
        assert!(
            found.iter().any(|p| p.ends_with("MyPack")),
            "shared pack must be discovered: {found:?}"
        );
    }

    #[test]
    fn zip_pack_texture_and_description() {
        let tmp = TempDir::new("zip-pack");
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[
                (
                    "assets/minecraft/textures/block/cobblestone.png",
                    png_bytes(16, 16, GREEN),
                ),
                (
                    "pack.mcmeta",
                    br#"{"pack":{"description":"Test Pack","pack_format":15}}"#
                        .to_vec(),
                ),
            ],
        );
        let map = load_pack_textures(&[zip_path.clone()]);
        let cobble = map
            .get("block/cobblestone.png")
            .expect("cobblestone from zip must be loaded");
        assert_eq!(pixel(cobble, 0, 0), GREEN);
        assert_eq!(
            read_pack_description(&zip_path),
            Some("Test Pack".to_string())
        );
    }

    #[test]
    fn later_pack_overrides_earlier_pack() {
        let tmp = TempDir::new("pack-order");
        let p1 = tmp.path().join("p1");
        let p2 = tmp.path().join("p2");
        write_png(&p1.join("assets/minecraft/textures/block/dirt.png"), 16, 16, RED);
        write_png(&p2.join("assets/minecraft/textures/block/dirt.png"), 16, 16, BLUE);
        let map = load_pack_textures(&[p1, p2]);
        assert_eq!(pixel(map.get("block/dirt.png").unwrap(), 0, 0), BLUE);
    }

    #[test]
    fn compose_uses_pack_texture_and_keeps_procedural_elsewhere() {
        let tmp = TempDir::new("compose-pack");
        let pack = folder_pack_minecraft_and_outro_dirt(tmp.path());
        let map = load_pack_textures(&[pack]);
        let atlas = compose_atlas(1337, &map);
        assert_eq!((atlas.width, atlas.height), (256, 2048));
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(atlas_pixel(&atlas, 2, x, y), MAGENTA, "dirt tile magenta");
            }
        }
        let procedural = generate_atlas(1337);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    atlas_pixel(&atlas, 3, x, y),
                    atlas_pixel(&procedural, 3, x, y),
                    "stone tile must stay procedural"
                );
            }
        }
    }

    #[test]
    fn compose_handles_32x32_square_and_animated_strip() {
        let tmp = TempDir::new("compose-sizes");
        let pack = tmp.path().join("pack");
        write_png(&pack.join("assets/minecraft/textures/block/dirt.png"), 32, 32, RED);
        write_png(&pack.join("assets/minecraft/textures/block/stone.png"), 16, 64, BLUE);
        let map = load_pack_textures(&[pack]);
        let atlas = compose_atlas(1337, &map);
        assert_eq!((atlas.width, atlas.height), (256, 2048));
        assert_eq!(atlas.rgba.len(), 256 * 2048 * 4);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(atlas_pixel(&atlas, 2, x, y), RED, "32x32 dirt resized");
                assert_eq!(atlas_pixel(&atlas, 3, x, y), BLUE, "strip first frame");
            }
        }
    }

    #[test]
    fn corrupt_zip_and_corrupt_png_are_skipped_without_panic() {
        let tmp = TempDir::new("corrupt");
        let garbage = tmp.path().join("garbage.zip");
        std::fs::write(&garbage, b"this is not a zip file at all").unwrap();

        let pack = tmp.path().join("pack");
        let dirt = pack.join("assets/minecraft/textures/block/dirt.png");
        std::fs::create_dir_all(dirt.parent().unwrap()).unwrap();
        std::fs::write(&dirt, b"not a png").unwrap();
        write_png(&pack.join("assets/minecraft/textures/block/stone.png"), 16, 16, GREEN);

        let missing = tmp.path().join("does-not-exist");
        let map = load_pack_textures(&[garbage.clone(), pack, missing.clone()]);
        assert!(!map.contains_key("block/dirt.png"), "corrupt png must be skipped");
        assert_eq!(pixel(map.get("block/stone.png").unwrap(), 0, 0), GREEN);
        assert_eq!(read_pack_description(&garbage), None);
        assert_eq!(read_pack_description(&missing), None);
    }

    #[test]
    fn read_pack_description_folder_format_fallback_and_invalid() {
        let tmp = TempDir::new("mcmeta");
        let fmt_only = tmp.path().join("fmt");
        std::fs::create_dir_all(&fmt_only).unwrap();
        std::fs::write(
            fmt_only.join("pack.mcmeta"),
            br#"{"pack":{"pack_format":15}}"#,
        )
        .unwrap();
        assert_eq!(read_pack_description(&fmt_only), Some("15".to_string()));

        let object_desc = tmp.path().join("obj");
        std::fs::create_dir_all(&object_desc).unwrap();
        std::fs::write(
            object_desc.join("pack.mcmeta"),
            br#"{"pack":{"description":{"text":"hi"},"pack_format":7}}"#,
        )
        .unwrap();
        assert_eq!(read_pack_description(&object_desc), Some("7".to_string()));

        let invalid = tmp.path().join("invalid");
        std::fs::create_dir_all(&invalid).unwrap();
        std::fs::write(invalid.join("pack.mcmeta"), b"not json").unwrap();
        assert_eq!(read_pack_description(&invalid), None);

        let absent = tmp.path().join("absent");
        std::fs::create_dir_all(&absent).unwrap();
        assert_eq!(read_pack_description(&absent), None);
    }

    #[test]
    fn discover_from_dirs_sorts_filters_and_tolerates_missing_dirs() {
        let tmp = TempDir::new("discover");
        let exe_rp = tmp.path().join("exe/resourcepacks");
        let cwd_rp = tmp.path().join("cwd/resourcepacks");
        std::fs::create_dir_all(exe_rp.join("bpack")).unwrap();
        std::fs::create_dir_all(exe_rp.join(".hidden")).unwrap();
        std::fs::write(exe_rp.join("aPack.zip"), b"x").unwrap();
        std::fs::write(exe_rp.join("UPPER.ZIP"), b"x").unwrap();
        std::fs::write(exe_rp.join("notes.txt"), b"x").unwrap();
        std::fs::write(exe_rp.join("pack.mcmeta"), b"x").unwrap();
        std::fs::create_dir_all(cwd_rp.join("cpak")).unwrap();

        let found = discover_from_dirs(&[exe_rp.clone(), cwd_rp.clone()]);
        assert_eq!(
            found,
            vec![
                exe_rp.join("aPack.zip"),
                exe_rp.join("bpack"),
                exe_rp.join("UPPER.ZIP"),
                cwd_rp.join("cpak"),
            ]
        );

        let missing = tmp.path().join("nope/resourcepacks");
        assert!(discover_from_dirs(&[missing]).is_empty());
    }

    #[test]
    fn texture_keys_are_normalized_lowercase_with_slashes() {
        let tmp = TempDir::new("normalize-keys");
        let pack = tmp.path().join("pack");
        write_png(&pack.join("assets/Minecraft/textures/Block/Dirt.PNG"), 16, 16, YELLOW);
        let map = load_pack_textures(&[pack]);
        let dirt = map
            .get("block/dirt.png")
            .expect("key must be normalized to block/dirt.png");
        assert_eq!(pixel(dirt, 0, 0), YELLOW);
    }

    #[test]
    fn zip_pack_with_wrapper_folder_loads_textures() {
        let tmp = TempDir::new("zip-wrapper");
        let zip_path = tmp.path().join("minecraft-assets-26.4.zip");
        make_zip(
            &zip_path,
            &[(
                "minecraft-assets-26.4/assets/minecraft/textures/block/dirt.png",
                png_bytes(16, 16, MAGENTA),
            )],
        );
        let map = load_pack_textures(&[zip_path]);
        let dirt = map
            .get("block/dirt.png")
            .expect("dirt from wrapper-prefixed zip must be loaded");
        assert_eq!(pixel(dirt, 0, 0), MAGENTA);
    }

    #[test]
    fn folder_pack_with_wrapper_subfolder_loads_textures() {
        let tmp = TempDir::new("folder-wrapper");
        let pack = tmp.path().join("pack");
        write_png(
            &pack.join("wrapper/assets/minecraft/textures/block/stone.png"),
            16,
            16,
            GREEN,
        );
        let map = load_pack_textures(&[pack]);
        let stone = map
            .get("block/stone.png")
            .expect("stone from wrapper-subfolder pack must be loaded");
        assert_eq!(pixel(stone, 0, 0), GREEN);
    }

    #[test]
    fn folder_pack_unrelated_texture_is_excluded() {
        let tmp = TempDir::new("folder-unrelated");
        let pack = tmp.path().join("pack");
        write_png(&pack.join("assets/minecraft/textures/block/dirt.png"), 16, 16, MAGENTA);
        write_png(
            &pack.join("assets/minecraft/textures/block/unrelated_thing.png"),
            16,
            16,
            RED,
        );
        let map = load_pack_textures(&[pack]);
        let dirt = map
            .get("block/dirt.png")
            .expect("needed dirt texture must be loaded");
        assert_eq!(pixel(dirt, 0, 0), MAGENTA);
        assert!(
            !map.contains_key("block/unrelated_thing.png"),
            "unrelated texture must be excluded without decoding"
        );
    }

    #[test]
    fn zip_pack_unrelated_texture_is_excluded_but_gui_button_kept() {
        let tmp = TempDir::new("zip-unrelated");
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[
                (
                    "assets/minecraft/textures/block/dirt.png",
                    png_bytes(16, 16, MAGENTA),
                ),
                (
                    "assets/minecraft/textures/block/unrelated_thing.png",
                    png_bytes(16, 16, RED),
                ),
                (
                    "assets/minecraft/textures/gui/sprites/widget/button.png",
                    png_bytes(16, 16, GREEN),
                ),
            ],
        );
        let map = load_pack_textures(&[zip_path]);
        let dirt = map
            .get("block/dirt.png")
            .expect("needed dirt texture must be loaded");
        assert_eq!(pixel(dirt, 0, 0), MAGENTA);
        assert!(
            !map.contains_key("block/unrelated_thing.png"),
            "unrelated texture must be excluded without decoding"
        );
        let button = map
            .get("gui/sprites/widget/button.png")
            .expect("gui button sprite must be kept");
        assert_eq!(pixel(button, 0, 0), GREEN);
    }

    #[test]
    fn needed_texture_keys_cover_every_entity_pack_key() {
        // Single-source-of-truth guard: the loader filter must keep every
        // key `EntityKind::pack_texture_keys` can ask for (F4 chicken).
        let needed = needed_texture_keys();
        for kind in crate::entity::EntityKind::ALL {
            for key in kind.pack_texture_keys() {
                assert!(
                    needed.contains(key),
                    "{kind:?} pack key {key} missing from needed_texture_keys"
                );
            }
        }
    }

    #[test]
    fn hud_texture_keys_request_the_xp_bar_pair() {
        // F1 v0.12.1: menu.rs `hud_sprites_from_pack` consumes the XP bar
        // pair, but the loader only delivers keys listed here. Both names
        // were verified in minecraft-assets-26.4.zip.
        let needed = needed_texture_keys();
        for key in [
            "gui/sprites/hud/experience_bar_background.png",
            "gui/sprites/hud/experience_bar_progress.png",
        ] {
            assert!(needed.contains(key), "missing XP bar key {key}");
        }
    }

    #[test]
    fn folder_and_zip_pack_chicken_entity_texture_is_kept() {
        // F4: the chicken draws from `entity/chicken/temperate_chicken.png`
        // (1.21.11 jar name). If the loader filter ever drops it, the chicken
        // silently renders as its flat fallback tint.
        let key = crate::entity::EntityKind::Chicken.pack_texture_keys()[0];
        assert_eq!(key, "entity/chicken/temperate_chicken.png");
        let tmp = TempDir::new("entity-chicken");
        let folder_entry = format!("assets/minecraft/textures/{key}");
        let pack = tmp.path().join("pack");
        write_png(&pack.join(&folder_entry), 64, 32, MAGENTA);
        let map = load_pack_textures(&[pack]);
        let img = map
            .get(key)
            .expect("chicken texture must be kept from folder pack");
        assert_eq!((img.width(), img.height()), (64, 32));

        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[(folder_entry.as_str(), png_bytes(64, 32, GREEN))],
        );
        let map = load_pack_textures(&[zip_path]);
        let img = map
            .get(key)
            .expect("chicken texture must be kept from zip pack");
        assert_eq!(pixel(img, 0, 0), GREEN);
    }

    #[test]
    fn folder_and_zip_pack_container_textures_are_kept() {
        // Folder pack: both container keys must survive the loader filter
        // (regression: `needed_texture_keys` omitted `gui/container/*`, so
        // the menu never received the pack panels and always fell back).
        let tmp = TempDir::new("folder-container");
        let pack = tmp.path().join("pack");
        write_png(
            &pack.join("assets/minecraft/textures/gui/container/inventory.png"),
            16,
            16,
            MAGENTA,
        );
        write_png(
            &pack.join("assets/minecraft/textures/gui/container/crafting_table.png"),
            16,
            16,
            GREEN,
        );
        let map = load_pack_textures(&[pack]);
        let inventory = map
            .get("gui/container/inventory.png")
            .expect("container inventory texture must be kept from folder pack");
        assert_eq!(pixel(inventory, 0, 0), MAGENTA);
        let table = map
            .get("gui/container/crafting_table.png")
            .expect("container crafting-table texture must be kept from folder pack");
        assert_eq!(pixel(table, 0, 0), GREEN);

        // Zip pack: same keys must survive there too.
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[
                (
                    "assets/minecraft/textures/gui/container/inventory.png",
                    png_bytes(16, 16, RED),
                ),
                (
                    "assets/minecraft/textures/gui/container/crafting_table.png",
                    png_bytes(16, 16, YELLOW),
                ),
            ],
        );
        let map = load_pack_textures(&[zip_path]);
        let inventory = map
            .get("gui/container/inventory.png")
            .expect("container inventory texture must be kept from zip pack");
        assert_eq!(pixel(inventory, 0, 0), RED);
        let table = map
            .get("gui/container/crafting_table.png")
            .expect("container crafting-table texture must be kept from zip pack");
        assert_eq!(pixel(table, 0, 0), YELLOW);
    }

    #[test]
    fn folder_and_zip_pack_recipe_book_texture_is_kept() {
        // Both recipe-book button candidates must survive the loader
        // filter: menu.rs draws the first present (the F1-brief path wins,
        // else the 26.4 button sprite).
        let tmp = TempDir::new("folder-recipe-book");
        let pack = tmp.path().join("pack");
        write_png(
            &pack.join("assets/minecraft/textures/gui/container/recipe_book.png"),
            16,
            16,
            MAGENTA,
        );
        write_png(
            &pack.join("assets/minecraft/textures/gui/sprites/recipe_book/button.png"),
            20,
            18,
            GREEN,
        );
        let map = load_pack_textures(&[pack]);
        let named = map
            .get("gui/container/recipe_book.png")
            .expect("operator-named recipe-book texture must be kept");
        assert_eq!(pixel(named, 0, 0), MAGENTA);
        let sprite = map
            .get("gui/sprites/recipe_book/button.png")
            .expect("26.4 recipe-book button sprite must be kept");
        assert_eq!(pixel(sprite, 0, 0), GREEN);

        // Zip pack: the button sprite survives there too.
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[(
                "assets/minecraft/textures/gui/sprites/recipe_book/button.png",
                png_bytes(20, 18, RED),
            )],
        );
        let map = load_pack_textures(&[zip_path]);
        let sprite = map
            .get("gui/sprites/recipe_book/button.png")
            .expect("recipe-book button sprite must be kept from zip pack");
        assert_eq!(pixel(sprite, 0, 0), RED);
    }

    #[test]
    fn folder_and_zip_pack_skin_textures_are_kept() {
        // Folder pack: the wide steve path (report §2.2) and the flattened
        // brief spelling must both survive the loader filter; other
        // player skins in the pack stay excluded unless listed.
        let tmp = TempDir::new("folder-skin");
        let pack = tmp.path().join("pack");
        write_png(
            &pack.join("assets/minecraft/textures/entity/player/wide/steve.png"),
            64,
            64,
            MAGENTA,
        );
        write_png(
            &pack.join("assets/minecraft/textures/entity/player/steve.png"),
            64,
            64,
            GREEN,
        );
        write_png(
            &pack.join("assets/minecraft/textures/entity/player/wide/noor.png"),
            64,
            64,
            RED,
        );
        write_png(
            &pack.join("assets/minecraft/textures/entity/player/slim/steve.png"),
            64,
            64,
            CYAN,
        );
        write_png(
            &pack.join("assets/minecraft/textures/entity/player/slim/alex.png"),
            64,
            64,
            BLUE,
        );
        let map = load_pack_textures(&[pack]);
        assert_eq!(
            pixel(
                map.get("entity/player/wide/steve.png")
                    .expect("wide steve skin must be kept"),
                0,
                0
            ),
            MAGENTA
        );
        assert_eq!(
            pixel(
                map.get("entity/player/steve.png")
                    .expect("flattened steve skin must be kept"),
                0,
                0
            ),
            GREEN
        );
        assert_eq!(
            pixel(
                map.get("entity/player/slim/steve.png")
                    .expect("slim steve skin must be kept"),
                0,
                0
            ),
            CYAN
        );
        assert_eq!(
            pixel(
                map.get("entity/player/slim/alex.png")
                    .expect("slim alex skin must be kept"),
                0,
                0
            ),
            BLUE
        );
        assert!(
            !map.contains_key("entity/player/wide/noor.png"),
            "unlisted skins must be excluded without decoding"
        );

        // Zip pack: same keys must survive there too.
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[
                (
                    "assets/minecraft/textures/entity/player/wide/alex.png",
                    png_bytes(64, 64, YELLOW),
                ),
                (
                    "assets/minecraft/textures/entity/player/alex.png",
                    png_bytes(64, 64, BLUE),
                ),
                (
                    "assets/minecraft/textures/entity/player/slim/steve.png",
                    png_bytes(64, 64, MAGENTA),
                ),
                (
                    "assets/minecraft/textures/entity/player/slim/alex.png",
                    png_bytes(64, 64, RED),
                ),
            ],
        );
        let map = load_pack_textures(&[zip_path]);
        assert_eq!(
            pixel(
                map.get("entity/player/wide/alex.png")
                    .expect("wide alex skin must be kept from zip pack"),
                0,
                0
            ),
            YELLOW
        );
        assert_eq!(
            pixel(
                map.get("entity/player/alex.png")
                    .expect("flattened alex skin must be kept from zip pack"),
                0,
                0
            ),
            BLUE
        );
        assert_eq!(
            pixel(
                map.get("entity/player/slim/steve.png")
                    .expect("slim steve skin must be kept from zip pack"),
                0,
                0
            ),
            MAGENTA
        );
        assert_eq!(
            pixel(
                map.get("entity/player/slim/alex.png")
                    .expect("slim alex skin must be kept from zip pack"),
                0,
                0
            ),
            RED
        );
    }

    #[test]
    fn order_and_filter_packs_disabling_removes_only_named() {
        let packs = vec![
            PathBuf::from("a.zip"),
            PathBuf::from("b.zip"),
            PathBuf::from("c.zip"),
        ];
        let out = order_and_filter_packs(packs, &["b.zip".to_string()], &[]);
        assert_eq!(out, vec![PathBuf::from("a.zip"), PathBuf::from("c.zip")]);
    }

    #[test]
    fn order_and_filter_packs_explicit_order_reverses_discovery() {
        let packs = vec![
            PathBuf::from("a.zip"),
            PathBuf::from("b.zip"),
            PathBuf::from("c.zip"),
        ];
        let order = vec!["c.zip".to_string(), "b.zip".to_string(), "a.zip".to_string()];
        let out = order_and_filter_packs(packs, &[], &order);
        assert_eq!(
            out,
            vec![
                PathBuf::from("c.zip"),
                PathBuf::from("b.zip"),
                PathBuf::from("a.zip")
            ]
        );
    }

    #[test]
    fn order_and_filter_packs_unlisted_follow_preserving_relative_order() {
        let packs = vec![
            PathBuf::from("a.zip"),
            PathBuf::from("b.zip"),
            PathBuf::from("c.zip"),
            PathBuf::from("d.zip"),
        ];
        let order = vec!["c.zip".to_string()];
        let out = order_and_filter_packs(packs, &[], &order);
        assert_eq!(
            out,
            vec![
                PathBuf::from("c.zip"),
                PathBuf::from("a.zip"),
                PathBuf::from("b.zip"),
                PathBuf::from("d.zip")
            ]
        );
    }

    #[test]
    fn order_and_filter_packs_duplicate_in_order_does_not_duplicate_pack() {
        let packs = vec![PathBuf::from("a.zip"), PathBuf::from("b.zip")];
        let order = vec![
            "b.zip".to_string(),
            "b.zip".to_string(),
            "a.zip".to_string(),
        ];
        let out = order_and_filter_packs(packs, &[], &order);
        assert_eq!(out, vec![PathBuf::from("b.zip"), PathBuf::from("a.zip")]);
    }

    #[test]
    fn folder_pack_with_only_water_png_loads_and_composes_into_tile_10() {
        // Loader-level regression: a pack containing ONLY
        // block/water.png (no water_still.png) must not be starved by
        // needed_texture_keys, and tile 10 must take its solid color.
        const WATER: [u8; 4] = [12, 34, 200, 180];
        let tmp = TempDir::new("water-only-loader");
        let pack = tmp.path().join("pack");
        write_png(
            &pack.join("assets/minecraft/textures/block/water.png"),
            16,
            16,
            WATER,
        );
        let map = load_pack_textures(&[pack]);
        assert_eq!(map.len(), 1, "only the water.png texture is in the pack");
        let water = map
            .get("block/water.png")
            .expect("loader must keep block/water.png fallback texture");
        assert_eq!(pixel(water, 0, 0), WATER);
        let atlas = compose_atlas(1337, &map);
        // Tile 10 from the pack is multiplied by the biome water tint
        // (#3F76E4, v0.9 T4): WATER [12,34,200] -> [3,16,179], alpha kept.
        let tinted_water: [u8; 4] = [3, 16, 179, 180];
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    atlas_pixel(&atlas, 10, x, y),
                    tinted_water,
                    "tile 10 must fall back to pack block/water.png (biome-tinted)"
                );
            }
        }
    }

    #[test]
    fn load_pack_models_zip_with_root_wrapper_and_broken_json_skipped() {
        let tmp = TempDir::new("model-loader-zip");
        let zip_path = tmp.path().join("pack.zip");
        make_zip(
            &zip_path,
            &[
                (
                    "wrap/models/block/dirt.json",
                    br#"{"textures":{"all":"minecraft:block/dirt"}}"#.to_vec(),
                ),
                (
                    "wrap/blockstates/dirt.json",
                    br#"{"variants":{"":{"model":"minecraft:block/dirt"}}}"#.to_vec(),
                ),
                ("wrap/models/block/broken.json", b"not json".to_vec()),
            ],
        );
        let (models, blockstates) = load_pack_models(&[zip_path]);
        assert_eq!(
            models.get("block/dirt").map(|s| s.as_str()),
            Some(r#"{"textures":{"all":"minecraft:block/dirt"}}"#),
            "model key is the path after models/, without .json"
        );
        assert_eq!(
            blockstates.get("dirt").map(|s| s.as_str()),
            Some(r#"{"variants":{"":{"model":"minecraft:block/dirt"}}}"#),
            "blockstate key is the bare block name"
        );
        assert!(
            !models.contains_key("block/broken"),
            "unparseable JSON must be skipped"
        );
    }

    #[test]
    fn load_pack_models_folder_with_wrapper_and_case_insensitive_names() {
        let tmp = TempDir::new("model-loader-folder");
        let pack = tmp.path().join("pack");
        let stone_model = pack.join("wrapper/Models/Block/Stone.json");
        std::fs::create_dir_all(stone_model.parent().unwrap()).unwrap();
        std::fs::write(&stone_model, br#"{"textures":{"all":"minecraft:block/stone"}}"#).unwrap();
        let dirt_state = pack.join("wrapper/BlockStates/Dirt.JSON");
        std::fs::create_dir_all(dirt_state.parent().unwrap()).unwrap();
        std::fs::write(
            &dirt_state,
            br#"{"variants":{"":{"model":"minecraft:block/dirt"}}}"#,
        )
        .unwrap();
        let (models, blockstates) = load_pack_models(&[pack]);
        assert!(
            models.contains_key("block/stone"),
            "segment and file names match case-insensitively, keys lowercased"
        );
        assert!(
            blockstates.contains_key("dirt"),
            "blockstate segment matches case-insensitively, key lowercased"
        );
    }

    #[test]
    fn load_pack_models_later_pack_overrides_earlier() {
        let tmp = TempDir::new("model-loader-order");
        let p1 = tmp.path().join("p1.zip");
        let p2 = tmp.path().join("p2.zip");
        make_zip(
            &p1,
            &[(
                "assets/minecraft/models/block/dirt.json",
                br#"{"textures":{"all":"minecraft:block/dirt"}}"#.to_vec(),
            )],
        );
        make_zip(
            &p2,
            &[(
                "assets/minecraft/models/block/dirt.json",
                br#"{"textures":{"all":"minecraft:block/stone"}}"#.to_vec(),
            )],
        );
        let (models, _) = load_pack_models(&[p1, p2]);
        assert_eq!(
            models.get("block/dirt").map(|s| s.as_str()),
            Some(r#"{"textures":{"all":"minecraft:block/stone"}}"#),
            "later pack wins on the same key"
        );
    }
}
