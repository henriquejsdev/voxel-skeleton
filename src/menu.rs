//! egui menus/HUD for the binary (declared as `mod menu;` in `main.rs`,
//! not part of the library, so no public lib signature changes).
//!
//! Classic Java-inspired screens (v0.4): title with splash, select world
//! (search/rename/delete), create world, dirt-tile loading, pause and the
//! multi-page options screen (Main/Video/Controls/Language/Accessibility).
//! Buttons are painted by the vanilla-style painter (`mc_button`): a
//! procedural gray bevel by default, or the three pack-GUI button sprites
//! when the user's local resource pack provides all of them at runtime
//! (see [`gui_buttons_from_pack`]; nothing sprite-based is ever bundled).
//! Fixed labels go through [`t`] with [`Lang`] (PT default, EN optional);
//! world data (mode/difficulty/cheats) arrives as canonical strings in
//! `WorldSummary` / [`MenuAction::NewWorldData`].
//!
//! `GameOptions::sensitivity` is the multiplier shown in the slider
//! (0.5-2.5x of [`BASE_SENSITIVITY`]); the legacy rad/px form (< 0.1) is
//! converted in [`GameOptions::clamped`].
//!
//! API drift vs. earlier references (resolved here only):
//! `egui_winit::State::new` also takes a display target and
//! `take_egui_input`/`on_window_event` take the `Window`, so `GameMenu`
//! stores an `Arc<Window>`; `egui_wgpu::ScreenDescriptor` is
//! `{ size_in_pixels, pixels_per_point }` (no `format`) and the upload
//! call is `Renderer::update_buffers`. egui is 0.31 (wgpu-24 aligned).
//!
//! Splash approach: the splash *index* is drawn once at `GameMenu`
//! construction (time/pid mix, no rand crate); the phrase comes from the
//! active pack's `texts/splashes.txt` when present, else from the
//! parallel PT/EN lists by the *current* language. It is painted exactly
//! like Java's `SplashRenderer`: measured at the 8 px font, rotated
//! -20 deg around the vanilla (w/2+123, 69) anchor, with the
//! `1.8 - |sin(ms % 1000 / 1000 * 2pi) * 0.1|` scale pulse and shadow.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Align2, Color32, Context, Key, Pos2, Rect, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use voxel_skeleton::block::{Block, Face};
use voxel_skeleton::crafting::match_recipe;
use voxel_skeleton::inventory::{Inventory, Item, ItemStack};
use voxel_skeleton::model::{fallback_elements, ModelDir, ModelElement, ResolvedModel};
use voxel_skeleton::save::WorldSummary;
use voxel_skeleton::texture::{atlas_uv, AtlasImage, TILE_PATHS};
use voxel_skeleton::world::Biome;
use winit::window::Window;

/// Base mouse sensitivity: factor 1.0 in the options slider.
pub const BASE_SENSITIVITY: f32 = 0.0025;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Pt,
    En,
}

impl Default for Lang {
    fn default() -> Self {
        Lang::Pt
    }
}

/// Picks the fixed label for `lang` (PT string, EN string).
pub fn t(lang: Lang, pt: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Pt => pt,
        Lang::En => en,
    }
}

/// Optional pack-GUI button sprites (all three or none; loaded at runtime
/// from the user's local pack by [`gui_buttons_from_pack`], never bundled).
/// Human-readable build label shown in the F3 debug overlay (kept in
/// sync with the `versions/<v>/` ship folder).
pub const VERSION_LABEL: &str = "Voxel Skeleton 1.1.26";

pub struct GuiButtons {
    pub normal: egui::TextureHandle,
    pub hover: egui::TextureHandle,
    pub disabled: egui::TextureHandle,
    /// Pack `gui/menu_background.png` (the vanilla dirt tile). Optional:
    /// the loader only delivers it when `needed_texture_keys` in
    /// `resourcepack.rs` asks for it, so today it is usually absent and
    /// the world screens fall back to the atlas dirt tile.
    pub background: Option<egui::TextureHandle>,
    /// Pack `gui/menu_list_background.png` behind list widgets
    /// (optional, same delivery caveat as `background`).
    pub list_background: Option<egui::TextureHandle>,
    /// Title bottom-row glyphs (15x15 `gui/sprites/icon/language.png` /
    /// `accessibility.png` in the jar), painted centered in their 20px
    /// square buttons instead of text. Independent optionals: a pack
    /// without them keeps the PT/EN text (language) / empty (accessibility).
    pub language_icon: Option<egui::TextureHandle>,
    pub accessibility_icon: Option<egui::TextureHandle>,
    /// Create-world tab sprites (130x24 `gui/sprites/widget/tab*.png`).
    pub tab: Option<egui::TextureHandle>,
    pub tab_selected: Option<egui::TextureHandle>,
    pub tab_highlighted: Option<egui::TextureHandle>,
    /// Title wordmark (`gui/title/minecraft.png`) + edition badge
    /// (`gui/title/edition.png`); painted on the title screen when the
    /// pack ships them, else the text logo stands.
    pub title_logo: Option<egui::TextureHandle>,
    pub title_edition: Option<egui::TextureHandle>,
    /// `gui/title/background/panorama_overlay.png`: the vignette Java
    /// stretches over the panorama backdrop (1x1 in the 1.21.11 jar).
    pub panorama_overlay: Option<egui::TextureHandle>,
    /// Source size (px) of the normal sprite; hover/disabled are assumed
    /// to share it. Drives the 9-slice button background.
    pub size: Vec2,
}

/// Builds the button-sprite handles from a pack-texture map, looking up
/// `gui/sprites/widget/button.png`, `.../button_highlighted.png` and
/// `.../button_disabled.png`. Returns `Some` only when **all three**
/// exist; each is uploaded nearest-filtered under its own name.
/// Loads the boot-splash wordmark (`voxel_mojang_branco.png`, else
/// `voxel.png`/`logo.png`/`image.png`) from beside the exe or the cwd,
/// if the operator placed one there. None = text-only splash.
fn load_boot_logo_file(ctx: &Context) -> Option<egui::TextureHandle> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                dirs.push(parent.to_path_buf());
            }
        }
    }
    dirs.push(std::path::PathBuf::from("."));
    for name in ["voxel_mojang_branco.png", "voxel.png", "logo.png", "image.png"] {
        for dir in &dirs {
            let path = dir.join(name);
            if let Ok(img) = image::open(&path) {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width() as usize, rgba.height() as usize);
                let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba.into_raw());
                return Some(ctx.load_texture(
                    "boot-logo",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }
    // Embedded fallback (repo-root wordmark, always available).
    let embedded = include_bytes!("../voxel_mojang_branco.png");
    if let Ok(img) = image::load_from_memory(embedded) {
        let rgba = img.to_rgba8();
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba.into_raw());
        return Some(ctx.load_texture(
            "boot-logo-embedded",
            image,
            egui::TextureOptions::LINEAR,
        ));
    }
    None
}

pub fn gui_buttons_from_pack(
    ctx: &egui::Context,
    textures: &std::collections::HashMap<String, image::DynamicImage>,
) -> Option<GuiButtons> {
    let normal_img = textures.get("gui/sprites/widget/button.png")?;
    let hover_img = textures.get("gui/sprites/widget/button_highlighted.png")?;
    let disabled_img = textures.get("gui/sprites/widget/button_disabled.png")?;
    // Captured before conversion; hover/disabled assumed same size.
    let size = Vec2::new(normal_img.width() as f32, normal_img.height() as f32);
    let load = |name: &str, img: &image::DynamicImage| -> Option<egui::TextureHandle> {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(name, image, egui::TextureOptions::NEAREST))
    };
    Some(GuiButtons {
        normal: load("gui/sprites/widget/button.png", normal_img)?,
        hover: load(
            "gui/sprites/widget/button_highlighted.png",
            hover_img,
        )?,
        disabled: load(
            "gui/sprites/widget/button_disabled.png",
            disabled_img,
        )?,
        background: textures
            .get("gui/menu_background.png")
            .and_then(|img| load("gui/menu_background.png", img)),
        list_background: textures
            .get("gui/menu_list_background.png")
            .and_then(|img| load("gui/menu_list_background.png", img)),
        language_icon: textures
            .get("gui/sprites/icon/language.png")
            .and_then(|img| load("gui/sprites/icon/language.png", img)),
        accessibility_icon: textures
            .get("gui/sprites/icon/accessibility.png")
            .and_then(|img| load("gui/sprites/icon/accessibility.png", img)),
        tab: textures
            .get("gui/sprites/widget/tab.png")
            .and_then(|img| load("gui/sprites/widget/tab.png", img)),
        tab_selected: textures
            .get("gui/sprites/widget/tab_selected.png")
            .and_then(|img| load("gui/sprites/widget/tab_selected.png", img)),
        tab_highlighted: textures
            .get("gui/sprites/widget/tab_highlighted.png")
            .and_then(|img| load("gui/sprites/widget/tab_highlighted.png", img)),
        title_logo: textures
            .get("gui/title/minecraft.png")
            .and_then(|img| load("gui/title/minecraft.png", img)),
        title_edition: textures
            .get("gui/title/edition.png")
            .and_then(|img| load("gui/title/edition.png", img)),
        panorama_overlay: textures
            .get("gui/title/background/panorama_overlay.png")
            .and_then(|img| {
                // Linear: the overlay is a 1x1 tint (or a tiny gradient in
                // older packs) stretched to the whole screen.
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                if w == 0 || h == 0 {
                    return None;
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                Some(ctx.load_texture(
                    "gui/title/background/panorama_overlay.png",
                    image,
                    egui::TextureOptions::LINEAR,
                ))
            }),
        size,
    })
}

/// Draws a button sprite as a 3x3 nine-slice into `rect` so the corners
/// are not stretched: the source corner margin is the vanilla widget
/// border 3px, clamped to <=25% of the source dims; the destination
/// corner size is that margin scaled by `dest_h / src_h`, clamped to
/// <=45% of the destination w/h. Falls back to a full-rect stretch when
/// the source size is unknown/tiny (or the destination is degenerate).
fn paint_button_sprite_9slice(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    src_size: Vec2,
) {
    let full_uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
    let (src_w, src_h) = (src_size.x, src_size.y);
    if !src_w.is_finite()
        || !src_h.is_finite()
        || src_w < 9.0
        || src_h < 9.0
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        painter.image(tex_id, rect, full_uv, Color32::WHITE);
        return;
    }
    let src_mx = 3.0_f32.min(0.25 * src_w);
    let src_my = 3.0_f32.min(0.25 * src_h);
    let scale = rect.height() / src_h;
    let dst_cx = (src_mx * scale).min(0.45 * rect.width());
    let dst_cy = (src_my * scale).min(0.45 * rect.height());
    let dst_xs = [
        rect.left(),
        rect.left() + dst_cx,
        rect.right() - dst_cx,
        rect.right(),
    ];
    let dst_ys = [
        rect.top(),
        rect.top() + dst_cy,
        rect.bottom() - dst_cy,
        rect.bottom(),
    ];
    let us = [0.0, src_mx / src_w, 1.0 - src_mx / src_w, 1.0];
    let vs = [0.0, src_my / src_h, 1.0 - src_my / src_h, 1.0];
    for row in 0..3 {
        for col in 0..3 {
            let dst = Rect::from_min_max(
                Pos2::new(dst_xs[col], dst_ys[row]),
                Pos2::new(dst_xs[col + 1], dst_ys[row + 1]),
            );
            let uv = Rect::from_min_max(
                Pos2::new(us[col], vs[row]),
                Pos2::new(us[col + 1], vs[row + 1]),
            );
            painter.image(tex_id, dst, uv, Color32::WHITE);
        }
    }
}

/// Optional HUD sprite pair for the hotbar (background + selection frame;
/// both or none, loaded at runtime from the user's local pack).
pub struct HudHotbarSprites {
    pub background: egui::TextureHandle,
    pub selection: egui::TextureHandle,
}

/// Optional XP-bar sprite pair (track + progress fill; both or none,
/// loaded at runtime from the user's local pack).
pub struct HudXpBarSprites {
    pub background: egui::TextureHandle,
    pub progress: egui::TextureHandle,
}

/// Optional HUD sprite groups (each group all-or-none; see
/// [`hud_sprites_from_pack`]). `Default` is every group `None`, which
/// keeps the procedural/3D HUD paths exactly as before.
#[derive(Default)]
pub struct HudSprites {
    pub crosshair: Option<egui::TextureHandle>,
    pub hotbar: Option<HudHotbarSprites>,
    /// `[container, full, half]`.
    pub hearts: Option<[egui::TextureHandle; 3]>,
    /// `[empty, half, full]`.
    pub food: Option<[egui::TextureHandle; 3]>,
    /// XP bar pair: `gui/sprites/hud/experience_bar_background.png` +
    /// `gui/sprites/hud/experience_bar_progress.png`.
    pub xp_bar: Option<HudXpBarSprites>,
    /// `[full, empty, bursting]` air bubbles (jar
    /// `gui/sprites/hud/air.png` / `air_empty.png` / `air_bursting.png`).
    pub air: Option<[egui::TextureHandle; 3]>,
    /// `[background, progress, full]` crosshair attack indicator (jar
    /// `gui/sprites/hud/crosshair_attack_indicator_*.png`).
    pub attack_indicator: Option<[egui::TextureHandle; 3]>,
}

/// Builds the HUD sprite handles from a pack-texture map. Each group is
/// present only when **all** of its keys exist (crosshair alone; the
/// hotbar pair; the heart trio; the food trio), and every sprite is
/// uploaded nearest-filtered under its own key name.
pub fn hud_sprites_from_pack(
    ctx: &egui::Context,
    textures: &std::collections::HashMap<String, image::DynamicImage>,
) -> HudSprites {
    fn load(
        ctx: &egui::Context,
        textures: &std::collections::HashMap<String, image::DynamicImage>,
        key: &str,
    ) -> Option<egui::TextureHandle> {
        let img = textures.get(key)?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(key, image, egui::TextureOptions::NEAREST))
    }

    let crosshair = load(ctx, textures, "gui/sprites/hud/crosshair.png");

    let hotbar = if textures.contains_key("gui/sprites/hud/hotbar.png")
        && textures.contains_key("gui/sprites/hud/hotbar_selection.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/hotbar.png"),
            load(ctx, textures, "gui/sprites/hud/hotbar_selection.png"),
        ) {
            (Some(background), Some(selection)) => Some(HudHotbarSprites {
                background,
                selection,
            }),
            _ => None,
        }
    } else {
        None
    };

    let hearts = if textures.contains_key("gui/sprites/hud/heart/container.png")
        && textures.contains_key("gui/sprites/hud/heart/full.png")
        && textures.contains_key("gui/sprites/hud/heart/half.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/heart/container.png"),
            load(ctx, textures, "gui/sprites/hud/heart/full.png"),
            load(ctx, textures, "gui/sprites/hud/heart/half.png"),
        ) {
            (Some(container), Some(full), Some(half)) => Some([container, full, half]),
            _ => None,
        }
    } else {
        None
    };

    let food = if textures.contains_key("gui/sprites/hud/food_empty.png")
        && textures.contains_key("gui/sprites/hud/food_half.png")
        && textures.contains_key("gui/sprites/hud/food_full.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/food_empty.png"),
            load(ctx, textures, "gui/sprites/hud/food_half.png"),
            load(ctx, textures, "gui/sprites/hud/food_full.png"),
        ) {
            (Some(empty), Some(half), Some(full)) => Some([empty, half, full]),
            _ => None,
        }
    } else {
        None
    };

    let xp_bar = if textures.contains_key("gui/sprites/hud/experience_bar_background.png")
        && textures.contains_key("gui/sprites/hud/experience_bar_progress.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/experience_bar_background.png"),
            load(ctx, textures, "gui/sprites/hud/experience_bar_progress.png"),
        ) {
            (Some(background), Some(progress)) => Some(HudXpBarSprites {
                background,
                progress,
            }),
            _ => None,
        }
    } else {
        None
    };

    let air = if textures.contains_key("gui/sprites/hud/air.png")
        && textures.contains_key("gui/sprites/hud/air_empty.png")
        && textures.contains_key("gui/sprites/hud/air_bursting.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/air.png"),
            load(ctx, textures, "gui/sprites/hud/air_empty.png"),
            load(ctx, textures, "gui/sprites/hud/air_bursting.png"),
        ) {
            (Some(full), Some(empty), Some(bursting)) => Some([full, empty, bursting]),
            _ => None,
        }
    } else {
        None
    };

    let attack_indicator = if textures
        .contains_key("gui/sprites/hud/crosshair_attack_indicator_background.png")
        && textures.contains_key("gui/sprites/hud/crosshair_attack_indicator_progress.png")
        && textures.contains_key("gui/sprites/hud/crosshair_attack_indicator_full.png")
    {
        match (
            load(ctx, textures, "gui/sprites/hud/crosshair_attack_indicator_background.png"),
            load(ctx, textures, "gui/sprites/hud/crosshair_attack_indicator_progress.png"),
            load(ctx, textures, "gui/sprites/hud/crosshair_attack_indicator_full.png"),
        ) {
            (Some(background), Some(progress), Some(full)) => Some([background, progress, full]),
            _ => None,
        }
    } else {
        None
    };

    HudSprites {
        crosshair,
        hotbar,
        hearts,
        food,
        xp_bar,
        air,
        attack_indicator,
    }
}

/// Optional container panel textures (each independent; loaded at runtime
/// from the user's local pack by [`container_sprites_from_pack`], never
/// bundled). `Default` is all `None`, which keeps the procedural
/// light-gray container panels and the procedural recipe book.
#[derive(Default)]
pub struct ContainerSprites {
    pub inventory: Option<egui::TextureHandle>,
    pub crafting_table: Option<egui::TextureHandle>,
    pub furnace: Option<egui::TextureHandle>,
    /// Chest panel texture (v0.35): `generic_3x9.png` when the pack
    /// ships it, else a 176x166 3-row panel composed from the 26.x
    /// `generic_54.png` sheet (see `chest_panel_from_generic54`).
    pub chest: Option<egui::TextureHandle>,
    /// Recipe-book button texture (first present candidate of
    /// `voxel_skeleton::resourcepack::RECIPE_BOOK_TEXTURE_KEYS`).
    pub recipe_book: Option<egui::TextureHandle>,
    /// Recipe-book panel sprites (`RECIPE_SPRITE_KEYS` in resourcepack.rs):
    /// tab backgrounds, slot state frames, pagination arrows and the
    /// craftable-only overlay button.
    pub recipe_tab: Option<egui::TextureHandle>,
    pub recipe_tab_selected: Option<egui::TextureHandle>,
    pub recipe_page_fwd: Option<egui::TextureHandle>,
    pub recipe_page_bwd: Option<egui::TextureHandle>,
    pub recipe_slot_ok: Option<egui::TextureHandle>,
    pub recipe_slot_bad: Option<egui::TextureHandle>,
    pub recipe_slot_hl: Option<egui::TextureHandle>,
    pub recipe_overlay: Option<egui::TextureHandle>,
    pub recipe_overlay_hl: Option<egui::TextureHandle>,
    /// Craftable-only filter toggle sprites (26x16 jar sprites:
    /// `filter_enabled/disabled[_highlighted].png`).
    pub recipe_filter_on: Option<egui::TextureHandle>,
    pub recipe_filter_off: Option<egui::TextureHandle>,
    pub recipe_filter_on_hl: Option<egui::TextureHandle>,
    pub recipe_filter_off_hl: Option<egui::TextureHandle>,
    /// Recipe-book panel sheet (`gui/recipe_book.png`, 147x166 panel
    /// slice at the sheet's top-left).
    pub recipe_panel: Option<egui::TextureHandle>,
    /// Furnace progress sprites (jar `gui/sprites/container/furnace/`:
    /// 14x14 lit flame, 24x16 burn arrow).
    pub furnace_lit: Option<egui::TextureHandle>,
    pub furnace_burn: Option<egui::TextureHandle>,
    /// Empty armor-slot ghost icons by slot index (helmet, chestplate,
    /// leggings, boots; jar `gui/sprites/container/slot/*.png`, 16x16)
    /// plus the offhand shield ghost.
    pub slot_ghost_armor: [Option<egui::TextureHandle>; 4],
    pub slot_ghost_offhand: Option<egui::TextureHandle>,
    /// Creative-inventory panel sheets (195x136 on a 256x256 sheet):
    /// `tab_items.png` for the item-group tabs and `tab_item_search.png`
    /// for the Search tab (`CREATIVE_INVENTORY_TEXTURE_KEYS`).
    pub creative_items_panel: Option<egui::TextureHandle>,
    pub creative_search_panel: Option<egui::TextureHandle>,
    /// Creative scrollbar thumb (12x15) and its disabled variant.
    pub creative_scroller: Option<egui::TextureHandle>,
    pub creative_scroller_disabled: Option<egui::TextureHandle>,
    /// Creative tab sprites (26x32) by column 1..=7 (index 0..7): the top
    /// strip (Search, Building Blocks, ...) and the bottom strip (Tools,
    /// Combat, Food, ...), selected and unselected variants.
    pub creative_tab_top_selected: [Option<egui::TextureHandle>; 7],
    pub creative_tab_top_unselected: [Option<egui::TextureHandle>; 7],
    pub creative_tab_bottom_selected: [Option<egui::TextureHandle>; 7],
    pub creative_tab_bottom_unselected: [Option<egui::TextureHandle>; 7],
    /// Base slot frame + hover highlights (jar
    /// `gui/sprites/container/slot.png` 18x18 and
    /// `slot_highlight_back/front.png` 24x24). Painted when present;
    /// the procedural bevel/white wash stands in otherwise.
    pub slot: Option<egui::TextureHandle>,
    pub slot_highlight_back: Option<egui::TextureHandle>,
    pub slot_highlight_front: Option<egui::TextureHandle>,
}

/// Composes the 176x166 three-row chest panel from the 26.x merged
/// generic-container sheet (`generic_54.png`, verified against the jar
/// pixels: slot-frame top edges at y=17,35,53,... for the six chest
/// rows, player backpack frames at y=139,157,175, hotbar frame at
/// y=197, panel bottom at y=222). The three-row panel is rows
/// 0..72 (title + first three chest rows) stacked over rows
/// 128..222 (player label zone, backpack, hotbar, bottom border):
/// backpack item rows land at y=84,102,120 and the hotbar at y=142,
/// exactly the survival inventory geometry this panel reuses.
/// Returns `None` for sheets smaller than the six-row panel.
pub fn chest_panel_from_generic54(
    img: &image::DynamicImage,
) -> Option<image::DynamicImage> {
    use image::GenericImage;
    if img.width() < 176 || img.height() < 222 {
        return None;
    }
    let mut panel = image::DynamicImage::new_rgba8(176, 166);
    panel.copy_from(&img.crop_imm(0, 0, 176, 72), 0, 0).ok()?;
    panel
        .copy_from(&img.crop_imm(0, 128, 176, 222 - 128), 0, 72)
        .ok()?;
    Some(panel)
}

/// Builds the container-sprite handles from a pack-texture map, looking up
/// `gui/container/inventory.png`, `gui/container/crafting_table.png` and
/// the recipe-book button candidates
/// (`voxel_skeleton::resourcepack::RECIPE_BOOK_TEXTURE_KEYS`, first present
/// wins). Each is independent: an absent (or empty) texture stays `None`
/// without affecting the others; present ones are uploaded
/// nearest-filtered under their own key name.
pub fn container_sprites_from_pack(
    ctx: &egui::Context,
    textures: &std::collections::HashMap<String, image::DynamicImage>,
) -> ContainerSprites {
    fn load(
        ctx: &egui::Context,
        textures: &std::collections::HashMap<String, image::DynamicImage>,
        key: &str,
    ) -> Option<egui::TextureHandle> {
        let img = textures.get(key)?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(key, image, egui::TextureOptions::NEAREST))
    }

    /// Chest panel: dedicated `generic_3x9.png` when present, else the
    /// three-row panel composed from the merged `generic_54.png`.
    fn load_chest_panel(
        ctx: &egui::Context,
        textures: &std::collections::HashMap<String, image::DynamicImage>,
    ) -> Option<egui::TextureHandle> {
        if let Some(tex) = load(ctx, textures, "gui/container/generic_3x9.png") {
            return Some(tex);
        }
        let panel = chest_panel_from_generic54(textures.get("gui/container/generic_54.png")?)?;
        let rgba = panel.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture("gui/container/chest.png", image, egui::TextureOptions::NEAREST))
    }

    ContainerSprites {
        inventory: load(ctx, textures, "gui/container/inventory.png"),
        crafting_table: load(ctx, textures, "gui/container/crafting_table.png"),
        furnace: load(ctx, textures, "gui/container/furnace.png"),
        chest: load_chest_panel(ctx, textures),
        recipe_book: voxel_skeleton::resourcepack::RECIPE_BOOK_TEXTURE_KEYS
            .iter()
            .find_map(|key| load(ctx, textures, key)),
        recipe_tab: load(ctx, textures, "gui/sprites/recipe_book/tab.png"),
        recipe_tab_selected: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/tab_selected.png",
        ),
        recipe_page_fwd: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/page_forward.png",
        ),
        recipe_page_bwd: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/page_backward.png",
        ),
        recipe_slot_ok: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/slot_craftable.png",
        ),
        recipe_slot_bad: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/slot_uncraftable.png",
        ),
        recipe_slot_hl: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/slot_highlight_front.png",
        ),
        recipe_overlay: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/crafting_overlay.png",
        ),
        recipe_overlay_hl: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/crafting_overlay_highlighted.png",
        ),
        recipe_filter_on: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/filter_enabled.png",
        ),
        recipe_filter_off: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/filter_disabled.png",
        ),
        recipe_filter_on_hl: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/filter_enabled_highlighted.png",
        ),
        recipe_filter_off_hl: load(
            ctx,
            textures,
            "gui/sprites/recipe_book/filter_disabled_highlighted.png",
        ),
        recipe_panel: load(ctx, textures, "gui/recipe_book.png"),
        furnace_lit: load(
            ctx,
            textures,
            "gui/sprites/container/furnace/lit_progress.png",
        ),
        furnace_burn: load(
            ctx,
            textures,
            "gui/sprites/container/furnace/burn_progress.png",
        ),
        slot_ghost_armor: [
            load(ctx, textures, "gui/sprites/container/slot/helmet.png"),
            load(ctx, textures, "gui/sprites/container/slot/chestplate.png"),
            load(ctx, textures, "gui/sprites/container/slot/leggings.png"),
            load(ctx, textures, "gui/sprites/container/slot/boots.png"),
        ],
        slot_ghost_offhand: load(ctx, textures, "gui/sprites/container/slot/shield.png"),
        creative_items_panel: load(
            ctx,
            textures,
            "gui/container/creative_inventory/tab_items.png",
        ),
        creative_search_panel: load(
            ctx,
            textures,
            "gui/container/creative_inventory/tab_item_search.png",
        ),
        creative_scroller: load(
            ctx,
            textures,
            "gui/sprites/container/creative_inventory/scroller.png",
        ),
        creative_scroller_disabled: load(
            ctx,
            textures,
            "gui/sprites/container/creative_inventory/scroller_disabled.png",
        ),
        creative_tab_top_selected: creative_tab_sprites(ctx, textures, "top", "selected"),
        creative_tab_top_unselected: creative_tab_sprites(ctx, textures, "top", "unselected"),
        creative_tab_bottom_selected: creative_tab_sprites(ctx, textures, "bottom", "selected"),
        creative_tab_bottom_unselected: creative_tab_sprites(ctx, textures, "bottom", "unselected"),
        slot: load(ctx, textures, "gui/sprites/container/slot.png"),
        slot_highlight_back: load(
            ctx,
            textures,
            "gui/sprites/container/slot_highlight_back.png",
        ),
        slot_highlight_front: load(
            ctx,
            textures,
            "gui/sprites/container/slot_highlight_front.png",
        ),
    }
}

/// Loads one creative tab-sprite strip (`tab_{row}_{state}_1..=7.png`,
/// 26x32 each) from the pack map; absent columns stay `None`.
fn creative_tab_sprites(
    ctx: &egui::Context,
    textures: &std::collections::HashMap<String, image::DynamicImage>,
    row: &str,
    state: &str,
) -> [Option<egui::TextureHandle>; 7] {
    std::array::from_fn(|column| {
        let key = format!(
            "gui/sprites/container/creative_inventory/tab_{row}_{state}_{}.png",
            column + 1
        );
        let img = textures.get(&key)?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let image =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(key, image, egui::TextureOptions::NEAREST))
    })
}

/// Player skin keys tried by [`skin_from_pack`], in priority order.
/// Single source of truth is `voxel_skeleton::resourcepack::SKIN_TEXTURE_KEYS`
/// (the loader must keep the same list to deliver the files at all);
/// re-exported here so `skin_from_pack` and main.rs's
/// `menu::SKIN_TEXTURE_KEYS` import share the one definition.
pub use voxel_skeleton::resourcepack::SKIN_TEXTURE_KEYS;

fn upload_skin_texture(
    ctx: &egui::Context,
    name: &str,
    img: &image::DynamicImage,
) -> Option<egui::TextureHandle> {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
    Some(ctx.load_texture(name, image, egui::TextureOptions::NEAREST))
}

/// Uploads one decoded skin image as a nearest-filtered egui texture
/// (the file-fallback counterpart of [`skin_from_pack`]; the caller
/// decodes `skin.png` itself, e.g. via [`load_skin_file`]). Returns
/// `None` for an empty image.
pub fn skin_texture_from_image(
    ctx: &egui::Context,
    img: &image::DynamicImage,
) -> Option<egui::TextureHandle> {
    upload_skin_texture(ctx, "player/skin.png", img)
}

/// Builds the player-skin handle from a pack-texture map, trying
/// [`SKIN_TEXTURE_KEYS`] in order (wide steve first, the vanilla
/// default). Returns `None` when no listed key is present (or every
/// candidate is empty), which keeps the painted fallback doll.
pub fn skin_from_pack(
    ctx: &egui::Context,
    textures: &std::collections::HashMap<String, image::DynamicImage>,
) -> Option<egui::TextureHandle> {
    for key in SKIN_TEXTURE_KEYS {
        if let Some(img) = textures.get(key) {
            if let Some(handle) = upload_skin_texture(ctx, key, img) {
                return Some(handle);
            }
        }
    }
    None
}

/// Decodes a skin file from disk (`skin.png`), `None` when missing or
/// undecodable. Kept separate from the upload so the caller (main)
/// owns the path search and the egui context wiring stays in menu.
/// Classic 64x32 skins are not converted: they decode and upload as-is, so the 64x64-layout UVs sample misaligned rows (no fallback is triggered).
pub fn load_skin_file(path: &Path) -> Option<image::DynamicImage> {
    image::open(path).ok()
}

/// Ordered loose-`skin.png` candidates for the given discovery roots:
/// exe-dir root first, then cwd (the same root order as pack discovery,
/// `discover_resourcepacks`), and inside each root the historic bare
/// `skin.png` before `resourcepacks/skin.png` — the location the launcher
/// writes (`<profile>/resourcepacks/skin.png`, launched with cwd set to
/// the profile dir), so a launcher-managed skin is found from the cwd
/// root whenever no bare file shadows it. Pure (no IO) so the order is
/// testable without touching the real exe dir or cwd.
fn skin_file_candidates(exe_dir: Option<&Path>, cwd_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::with_capacity(4);
    if let Some(exe_dir) = exe_dir {
        out.push(exe_dir.join("skin.png"));
        out.push(exe_dir.join("resourcepacks").join("skin.png"));
    }
    out.push(cwd_dir.join("skin.png"));
    out.push(cwd_dir.join("resourcepacks").join("skin.png"));
    out
}

/// Finds a loose `skin.png` (see [`skin_file_candidates`] for the order:
/// exe-dir bare, exe-dir `resourcepacks/`, cwd bare, cwd `resourcepacks/`).
/// `None` when no candidate exists.
pub fn find_skin_file() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let cwd_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut candidates = skin_file_candidates(exe_dir.as_deref(), &cwd_dir);
    // v0.32: shared packs folder last (before the launcher's own
    // profile-local copies win via exe/cwd roots above).
    if let Some(shared) = voxel_skeleton::resourcepack::shared_resourcepacks_dir() {
        candidates.push(shared.join("skin.png"));
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

/// Whether the skin file at `skin_path` is flagged slim by the launcher
/// convention: a `skin-model.txt` **next to** the found `skin.png` whose
/// trimmed, case-insensitive content is `slim`. A missing or garbled flag
/// (or `wide`) resolves wide.
pub fn skin_file_is_slim(skin_path: &Path) -> bool {
    let flag_path = skin_path.with_file_name("skin-model.txt");
    matches!(
        std::fs::read_to_string(flag_path),
        Ok(text) if text.trim().eq_ignore_ascii_case("slim")
    )
}

/// One box of the vanilla player model used by the inventory doll:
/// `Head`, `Torso` (the `body` box), arms and legs. Overlay layers
/// (hat/jacket/sleeves/pants) are not drawn — the doll shows the base
/// skin only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinPart {
    Head,
    Torso,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

/// A box face by its skin-layout segment name (research report §5):
/// `Front` = NORTH (the eyes segment), `Right` = EAST (3rd segment),
/// `Left` = WEST (1st segment), `Top` = UP, `Bottom` = DOWN,
/// `Back` = SOUTH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinFace {
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
}

/// Face rect of one part in the classic 64x64 skin, in texture px
/// (`(u0, v0)-(u1, v1)`, origin top-left, y down), wide layout. This is
/// the `slim = false` case of [`skin_face_rect_px_for`], kept as the
/// historic entry point.
pub fn skin_face_rect_px(part: SkinPart, face: SkinFace) -> Rect {
    skin_face_rect_px_for(part, face, false)
}

/// Face rect of one part for the given player variant. Slim differs from
/// wide only in the arm rows (research §5 slim table: right arm front
/// (44,20)-(47,32) at 3px wide instead of wide (44,20)-(48,32); left arm
/// front (36,52)-(39,64) instead of (36,52)-(40,64) — all twelve slim
/// arm/sleeve rects are the §5 slim face-rect rows, the other 24 rects
/// (head/torso/legs) are identical to wide). Slim-ness itself is model
/// metadata (pack key / `skin-model.txt`, resolved in main), carried
/// alongside the texture by `GameMenu::set_skin_slim`.
pub fn skin_face_rect_px_for(part: SkinPart, face: SkinFace, slim: bool) -> Rect {
    if slim {
        let slim_rect: Option<(f32, f32, f32, f32)> = match (part, face) {
            // Right arm slim rows (§5 slim table).
            (SkinPart::RightArm, SkinFace::Top) => Some((47.0, 16.0, 50.0, 20.0)),
            (SkinPart::RightArm, SkinFace::Bottom) => Some((44.0, 16.0, 47.0, 20.0)),
            (SkinPart::RightArm, SkinFace::Front) => Some((44.0, 20.0, 47.0, 32.0)),
            (SkinPart::RightArm, SkinFace::Back) => Some((51.0, 20.0, 54.0, 32.0)),
            (SkinPart::RightArm, SkinFace::Left) => Some((40.0, 20.0, 44.0, 32.0)),
            (SkinPart::RightArm, SkinFace::Right) => Some((47.0, 20.0, 51.0, 32.0)),
            // Left arm slim rows (§5 slim table).
            (SkinPart::LeftArm, SkinFace::Top) => Some((39.0, 48.0, 42.0, 52.0)),
            (SkinPart::LeftArm, SkinFace::Bottom) => Some((36.0, 48.0, 39.0, 52.0)),
            (SkinPart::LeftArm, SkinFace::Front) => Some((36.0, 52.0, 39.0, 64.0)),
            (SkinPart::LeftArm, SkinFace::Back) => Some((43.0, 52.0, 46.0, 64.0)),
            (SkinPart::LeftArm, SkinFace::Left) => Some((32.0, 52.0, 36.0, 64.0)),
            (SkinPart::LeftArm, SkinFace::Right) => Some((39.0, 52.0, 43.0, 64.0)),
            _ => None,
        };
        if let Some((u0, v0, u1, v1)) = slim_rect {
            return Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
        }
    }
    use SkinFace::*;
    use SkinPart::*;
    // (u0, v0, u1, v1) per entity-models-report.md §5 wide table.
    let (u0, v0, u1, v1) = match (part, face) {
        (Head, Top) => (16.0, 0.0, 24.0, 8.0),
        (Head, Bottom) => (8.0, 0.0, 16.0, 8.0),
        (Head, Front) => (8.0, 8.0, 16.0, 16.0),
        (Head, Back) => (24.0, 8.0, 32.0, 16.0),
        (Head, Left) => (0.0, 8.0, 8.0, 16.0),
        (Head, Right) => (16.0, 8.0, 24.0, 16.0),
        (Torso, Top) => (28.0, 16.0, 36.0, 20.0),
        (Torso, Bottom) => (20.0, 16.0, 28.0, 20.0),
        (Torso, Front) => (20.0, 20.0, 28.0, 32.0),
        (Torso, Back) => (32.0, 20.0, 40.0, 32.0),
        (Torso, Left) => (16.0, 20.0, 20.0, 32.0),
        (Torso, Right) => (28.0, 20.0, 32.0, 32.0),
        (RightArm, Top) => (48.0, 16.0, 52.0, 20.0),
        (RightArm, Bottom) => (44.0, 16.0, 48.0, 20.0),
        (RightArm, Front) => (44.0, 20.0, 48.0, 32.0),
        (RightArm, Back) => (52.0, 20.0, 56.0, 32.0),
        (RightArm, Left) => (40.0, 20.0, 44.0, 32.0),
        (RightArm, Right) => (48.0, 20.0, 52.0, 32.0),
        (LeftArm, Top) => (40.0, 48.0, 44.0, 52.0),
        (LeftArm, Bottom) => (36.0, 48.0, 40.0, 52.0),
        (LeftArm, Front) => (36.0, 52.0, 40.0, 64.0),
        (LeftArm, Back) => (44.0, 52.0, 48.0, 64.0),
        (LeftArm, Left) => (32.0, 52.0, 36.0, 64.0),
        (LeftArm, Right) => (40.0, 52.0, 44.0, 64.0),
        (RightLeg, Top) => (8.0, 16.0, 12.0, 20.0),
        (RightLeg, Bottom) => (4.0, 16.0, 8.0, 20.0),
        (RightLeg, Front) => (4.0, 20.0, 8.0, 32.0),
        (RightLeg, Back) => (12.0, 20.0, 16.0, 32.0),
        (RightLeg, Left) => (0.0, 20.0, 4.0, 32.0),
        (RightLeg, Right) => (8.0, 20.0, 12.0, 32.0),
        (LeftLeg, Top) => (24.0, 48.0, 28.0, 52.0),
        (LeftLeg, Bottom) => (20.0, 48.0, 24.0, 52.0),
        (LeftLeg, Front) => (20.0, 52.0, 24.0, 64.0),
        (LeftLeg, Back) => (28.0, 52.0, 32.0, 64.0),
        (LeftLeg, Left) => (16.0, 52.0, 20.0, 64.0),
        (LeftLeg, Right) => (24.0, 52.0, 28.0, 64.0),
    };
    Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1))
}

/// Normalized UV rect of one skin face for a skin texture of
/// `skin_size` px. Regions are defined in classic 64x64 space and HD
/// skins are proportional scalings of that layout, so the rect is
/// first scaled into the real texture's pixels (`rect * size/64`) and
/// then divided by the real size — the two cancel to `rect/64`, which
/// is exactly why a 128x128 skin yields the same normalized UVs as a
/// 64x64 one. (Dividing the 64-space rect by the real size directly
/// would halve every UV on an HD skin.) A non-positive size falls
/// back to the classic 64x64.
pub fn skin_face_uv(part: SkinPart, face: SkinFace, skin_size: Vec2) -> Rect {
    skin_face_uv_for(part, face, skin_size, false)
}

/// [`skin_face_uv`] for the given player variant (slim arm rects from
/// [`skin_face_rect_px_for`] when `slim`).
pub fn skin_face_uv_for(part: SkinPart, face: SkinFace, skin_size: Vec2, slim: bool) -> Rect {
    let size = if skin_size.x > 0.0 && skin_size.y > 0.0 {
        skin_size
    } else {
        Vec2::splat(64.0)
    };
    let scale = Vec2::new(size.x / 64.0, size.y / 64.0);
    let r = skin_face_rect_px_for(part, face, slim);
    Rect::from_min_max(
        Pos2::new(r.min.x * scale.x / size.x, r.min.y * scale.y / size.y),
        Pos2::new(r.max.x * scale.x / size.x, r.max.y * scale.y / size.y),
    )
}

/// Vanilla box of one doll part in model px (report §5 base parts:
/// pivot + box offset/size, y down): model x range `x0..x1`, y range
/// `y0..y1` (head top -8, feet 24).
struct SkinPartBox {
    part: SkinPart,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
}

/// Doll parts in painter order (legs, torso, arms, head — later parts
/// paint over earlier side slants). Wide arms (4px): right arm pivot
/// (-5,2,0) box (-3,-2,-2)/(4,12,4); left arm pivot (5,2,0) box
/// (-1,-2,-2)/(4,12,4), mirror=false in both variants (§5). The slim
/// table ([`SKIN_DOLL_PARTS_SLIM`]) differs only in the arm x-ranges:
/// right arm -7..-4 (box x -2, width 3), left arm 4..7 (box x -1, width
/// 3) — §5 slim boxes, same pivots.
const SKIN_DOLL_PARTS: [SkinPartBox; 6] = [
    // right_leg: pivot (-1.9,12,0), box (-2,0,-2)/(4,12,4)
    SkinPartBox { part: SkinPart::RightLeg, x0: -3.9, x1: 0.1, y0: 12.0, y1: 24.0 },
    // left_leg: pivot (1.9,12,0), box (-2,0,-2)/(4,12,4), mirror=false
    SkinPartBox { part: SkinPart::LeftLeg, x0: -0.1, x1: 3.9, y0: 12.0, y1: 24.0 },
    // body: pivot (0,0,0), box (-4,0,-2)/(8,12,4)
    SkinPartBox { part: SkinPart::Torso, x0: -4.0, x1: 4.0, y0: 0.0, y1: 12.0 },
    // right_arm (wide): pivot (-5,2,0), box (-3,-2,-2)/(4,12,4)
    SkinPartBox { part: SkinPart::RightArm, x0: -8.0, x1: -4.0, y0: 0.0, y1: 12.0 },
    // left_arm (wide): pivot (5,2,0), box (-1,-2,-2)/(4,12,4), mirror=false
    SkinPartBox { part: SkinPart::LeftArm, x0: 4.0, x1: 8.0, y0: 0.0, y1: 12.0 },
    // head: pivot (0,0,0), box (-4,-8,-4)/(8,8,8)
    SkinPartBox { part: SkinPart::Head, x0: -4.0, x1: 4.0, y0: -8.0, y1: 0.0 },
];

/// Slim doll parts: identical to [`SKIN_DOLL_PARTS`] except the arms are
/// 3 units wide (research §5 slim boxes at the same pivots): right arm
/// pivot (-5,2,0) box (-2,-2,-2)/(3,12,4) -> x -7..-4; left arm pivot
/// (5,2,0) box (-1,-2,-2)/(3,12,4) -> x 4..7.
const SKIN_DOLL_PARTS_SLIM: [SkinPartBox; 6] = [
    SkinPartBox { part: SkinPart::RightLeg, x0: -3.9, x1: 0.1, y0: 12.0, y1: 24.0 },
    SkinPartBox { part: SkinPart::LeftLeg, x0: -0.1, x1: 3.9, y0: 12.0, y1: 24.0 },
    SkinPartBox { part: SkinPart::Torso, x0: -4.0, x1: 4.0, y0: 0.0, y1: 12.0 },
    // right_arm (slim 3px): pivot (-5,2,0), box (-2,-2,-2)/(3,12,4)
    SkinPartBox { part: SkinPart::RightArm, x0: -7.0, x1: -4.0, y0: 0.0, y1: 12.0 },
    // left_arm (slim 3px): pivot (5,2,0), box (-1,-2,-2)/(3,12,4), mirror=false
    SkinPartBox { part: SkinPart::LeftArm, x0: 4.0, x1: 7.0, y0: 0.0, y1: 12.0 },
    SkinPartBox { part: SkinPart::Head, x0: -4.0, x1: 4.0, y0: -8.0, y1: 0.0 },
];

fn skin_doll_parts(slim: bool) -> &'static [SkinPartBox; 6] {
    if slim {
        &SKIN_DOLL_PARTS_SLIM
    } else {
        &SKIN_DOLL_PARTS
    }
}

/// Rect of the player doll inside the preview box, in screen px: the
/// vanilla anchor (Java `InventoryScreen`: the player is rendered at GUI
/// x=51 with its feet on y=75, scale 30 times the living renderer's
/// 0.9375, so the 16x32 model units become 28.125x56.25 texture px).
/// The doll is centered on x=51 and fixed to the panel - nothing about
/// it depends on the pointer.
fn player_doll_rect(panel: Rect, scale: f32) -> Rect {
    let size = Vec2::new(28.125 * scale, 56.25 * scale);
    Rect::from_min_size(
        Pos2::new(
            panel.left() + 51.0 * scale - size.x * 0.5,
            panel.top() + 75.0 * scale - size.y,
        ),
        size,
    )
}

/// Front face rect of one part's second (overlay) skin layer in the 64x64
/// layout, texture px: hat over the head, jacket over the torso, sleeves
/// over the arms, pants over the legs. Overlay pixels are mostly
/// transparent except where the skin has a second layer, so the mesh
/// blends them over the base exactly like Java's overlay layer. Slim
/// variants use the 3px-wide sleeve rows (right 44..47, left 52..55).
fn skin_overlay_front_rect_px(part: SkinPart, slim: bool) -> Rect {
    let (u0, v0, u1, v1) = match part {
        SkinPart::Head => (40.0, 8.0, 48.0, 16.0),
        SkinPart::Torso => (20.0, 36.0, 28.0, 48.0),
        SkinPart::RightArm if slim => (44.0, 36.0, 47.0, 48.0),
        SkinPart::RightArm => (44.0, 36.0, 48.0, 48.0),
        SkinPart::LeftArm if slim => (52.0, 52.0, 55.0, 64.0),
        SkinPart::LeftArm => (52.0, 52.0, 56.0, 64.0),
        SkinPart::RightLeg => (4.0, 36.0, 8.0, 48.0),
        SkinPart::LeftLeg => (4.0, 52.0, 8.0, 64.0),
    };
    Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1))
}

/// Normalized UV of an overlay front face for a `skin_size` texture (same
/// proportional-layout rule as [`skin_face_uv_for`]).
fn skin_overlay_front_uv(part: SkinPart, skin_size: Vec2, slim: bool) -> Rect {
    let size = if skin_size.x > 0.0 && skin_size.y > 0.0 {
        skin_size
    } else {
        Vec2::splat(64.0)
    };
    let scale = Vec2::new(size.x / 64.0, size.y / 64.0);
    let r = skin_overlay_front_rect_px(part, slim);
    Rect::from_min_max(
        Pos2::new(r.min.x * scale.x / size.x, r.min.y * scale.y / size.y),
        Pos2::new(r.max.x * scale.x / size.x, r.max.y * scale.y / size.y),
    )
}

/// Whether a skin has the modern 64x64 layout, i.e. a second (overlay)
/// layer. Legacy 64x32 skins do not: their rows stop at v=32, so sampling
/// v=36..64 would read base pixels - the overlay quads are skipped there.
fn skin_has_overlay_layer(skin_size: Vec2) -> bool {
    skin_size.y >= skin_size.x * 0.9
}

/// Builds the textured doll mesh inside `doll` (the same rect the
/// painted fallback doll uses): the front face of each vanilla part, in
/// painter order (legs, torso, arms, head), so the figure reads as the
/// front-facing paper doll of the Java inventory. Model proportions and
/// pivots are the vanilla ones in [`SKIN_DOLL_PARTS`]; total height 32
/// model units (-8..24) maps onto `doll`'s height, width 16 units centered.
/// Face segments are blitted as laid out in the texture (the report's
/// left arm/leg are mirror=false; no per-face U flip is applied).
fn build_skin_doll_mesh(
    tex_id: egui::TextureId,
    doll: Rect,
    skin_size: Vec2,
) -> egui::epaint::Mesh {
    build_skin_doll_mesh_for(tex_id, doll, skin_size, false)
}

/// [`build_skin_doll_mesh`] for the given player variant: slim arms are
/// 3 units wide and sample the §5 slim arm rects.
fn build_skin_doll_mesh_for(
    tex_id: egui::TextureId,
    doll: Rect,
    skin_size: Vec2,
    slim: bool,
) -> egui::epaint::Mesh {
    let mut mesh = egui::epaint::Mesh::with_texture(tex_id);
    if doll.width() <= 0.0 || doll.height() <= 0.0 {
        return mesh;
    }
    let ppu = doll.height() / 32.0;
    let cx = doll.center().x;
    let top = doll.top();
    let point = |mx: f32, my: f32| Pos2::new(cx + mx * ppu, top + (my + 8.0) * ppu);
    let mut quad = |corners: [Pos2; 4], uv: Rect, color: Color32| {
        let base = mesh.vertices.len() as u32;
        let uvs = [
            Pos2::new(uv.min.x, uv.min.y),
            Pos2::new(uv.max.x, uv.min.y),
            Pos2::new(uv.max.x, uv.max.y),
            Pos2::new(uv.min.x, uv.max.y),
        ];
        for i in 0..4 {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: corners[i],
                uv: uvs[i],
                color,
            });
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for part in skin_doll_parts(slim) {
        let tl = point(part.x0, part.y0);
        let tr = point(part.x1, part.y0);
        let br = point(part.x1, part.y1);
        let bl = point(part.x0, part.y1);
        // Front face, unshaded, in vanilla painter order.
        quad(
            [tl, tr, br, bl],
            skin_face_uv_for(part.part, SkinFace::Front, skin_size, slim),
            Color32::WHITE,
        );
    }
    // Second skin layer (hat/jacket/sleeves/pants) over the base fronts,
    // like Java's overlay model: transparent pixels leave the base visible.
    // Legacy 64x32 skins have no second layer (see skin_has_overlay_layer).
    if skin_has_overlay_layer(skin_size) {
        for part in skin_doll_parts(slim) {
            let tl = point(part.x0, part.y0);
            let tr = point(part.x1, part.y0);
            let br = point(part.x1, part.y1);
            let bl = point(part.x0, part.y1);
            quad(
                [tl, tr, br, bl],
                skin_overlay_front_uv(part.part, skin_size, slim),
                Color32::WHITE,
            );
        }
    }
    mesh
}

/// Rect of the held item at the doll's right hand (the front view mirrors
/// the model: the right arm is the left arm on screen), in model units
/// 6x5 anchored at the hand's bottom.
fn doll_hand_rect(doll: Rect) -> Rect {
    let ppu = doll.height() / 32.0;
    Rect::from_min_size(
        Pos2::new(doll.center().x - 8.0 * ppu, doll.top() + 15.0 * ppu),
        Vec2::new(6.0 * ppu, 5.0 * ppu),
    )
}

fn default_fov() -> u32 {
    70
}

/// Render-distance option bounds (chunks, Chebyshev radius). The default
/// (5, `default_render_distance`) is intentionally inside the range so
/// existing `options.json` values keep loading unchanged; the wider
/// ceiling (v0.10 T9) is governed end-to-end by the option: load radius
/// is `render + 1`, mesh-scan/draw radius is `render` (see main.rs).
pub const MIN_RENDER_DISTANCE: i32 = 2;
pub const MAX_RENDER_DISTANCE: i32 = 16;

fn default_render_distance() -> i32 {
    5
}

fn default_sensitivity() -> f32 {
    1.0
}

fn default_graphics() -> String {
    "beautiful".to_string()
}

fn default_brightness() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

/// Full options set (persisted by main as `options.json`). Every field has
/// a serde default so partial/old files keep the rest; `sensitivity` is
/// the 0.5-2.5 multiplier, `max_fps` 0 means unlimited.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameOptions {
    #[serde(default = "default_fov")]
    pub fov: u32,
    #[serde(default = "default_render_distance")]
    pub render_distance: i32,
    #[serde(default = "default_sensitivity")]
    pub sensitivity: f32,
    #[serde(default)]
    pub invert_x: bool,
    #[serde(default)]
    pub invert_y: bool,
    #[serde(default = "default_brightness")]
    pub brightness: f32,
    #[serde(default)]
    pub max_fps: u32,
    #[serde(default = "default_true")]
    pub vsync: bool,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default = "default_true")]
    pub view_bobbing: bool,
    #[serde(default = "default_true")]
    pub fov_effects: bool,
    #[serde(default = "default_true")]
    pub autosave_indicator: bool,
    /// Graphics profile ("fast" | "beautiful" | "fabulous"), vanilla
    /// Video Settings. Stored as a string so unknown/manual values
    /// degrade to Beautiful in `clamped` instead of failing the load.
    #[serde(default = "default_graphics")]
    pub graphics: String,
    /// Vanilla GUI scale (0 = Auto): menus lay out in GUI pixels scaled
    /// by `calculate_gui_scale`. Persisted like every other option.
    #[serde(default)]
    pub gui_scale: u32,
    #[serde(default)]
    pub lang: Lang,
    #[serde(default)]
    pub disabled_packs: Vec<String>,
    #[serde(default)]
    pub pack_order: Vec<String>,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            fov: default_fov(),
            render_distance: default_render_distance(),
            sensitivity: default_sensitivity(),
            invert_x: false,
            invert_y: false,
            brightness: default_brightness(),
            max_fps: 0,
            vsync: true,
            fullscreen: false,
            view_bobbing: true,
            fov_effects: true,
            autosave_indicator: true,
            graphics: default_graphics(),
            gui_scale: 0,
            lang: Lang::Pt,
            disabled_packs: Vec::new(),
            pack_order: Vec::new(),
        }
    }
}

impl GameOptions {
    /// Clamps every field into its UI range. A `sensitivity` below 0.1 is
    /// the legacy rad/px format and is converted to a multiplier.
    pub fn clamped(mut self) -> Self {
        self.fov = self.fov.clamp(30, 110);
        self.render_distance = self
            .render_distance
            .clamp(MIN_RENDER_DISTANCE, MAX_RENDER_DISTANCE);
        self.sensitivity = if self.sensitivity.is_finite() && self.sensitivity > 0.0 && self.sensitivity < 0.1 {
            (self.sensitivity / BASE_SENSITIVITY).clamp(0.5, 2.5)
        } else if self.sensitivity.is_finite() && self.sensitivity > 0.0 {
            self.sensitivity.clamp(0.5, 2.5)
        } else {
            1.0
        };
        self.brightness = if self.brightness.is_finite() {
            self.brightness.clamp(0.5, 2.0)
        } else {
            1.0
        };
        // The jar's Max Framerate slider is continuous 0..=260 (0 = VSync).
        self.max_fps = self.max_fps.min(260);
        self.graphics = match self.graphics.trim().to_ascii_lowercase().as_str() {
            "fast" => "fast".to_string(),
            "fabulous" | "fabulous!" => "fabulous".to_string(),
            _ => "beautiful".to_string(),
        };
        self
    }

    /// Normalized graphics profile: "fast" | "beautiful" | "fabulous".
    pub fn graphics_mode(&self) -> &'static str {
        match self.graphics.as_str() {
            "fast" => "fast",
            "fabulous" => "fabulous",
            _ => "beautiful",
        }
    }

    /// Fast profile drops the cloud layer; Beautiful/Fabulous keep it.
    pub fn graphics_clouds(&self) -> bool {
        self.graphics_mode() != "fast"
    }

    /// Fast profile meshes without ambient occlusion (plain face
    /// shade); Beautiful/Fabulous keep smooth lighting.
    pub fn graphics_ao(&self) -> bool {
        self.graphics_mode() != "fast"
    }

    /// Fabulous! draws chunk transparents unculled (vanilla's proper
    /// translucency pass, at a fill cost).
    pub fn graphics_fabulous(&self) -> bool {
        self.graphics_mode() == "fabulous"
    }

    /// Live-particle cap per profile (Fast bounds the per-frame
    /// particle rebuild; oldest particles drop first).
    pub fn particle_cap(&self) -> usize {
        if self.graphics_mode() == "fast" {
            192
        } else {
            1024
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Staged-boot splash (rust-orange, VOXEL wordmark, thin bar):
    /// shown until all boot stages finish, then replaced.
    Boot,
    Title,
    SelectWorld,
    CreateWorld,
    Loading,
    Paused,
    Inventory,
    /// Sign text editor (v1.1.7): four lines of front text.
    SignEditor,
    Dead,
    Multiplayer,
}

/// Tabs of the Create New World screen (vanilla Jogo/Mundo/Mais).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CreateTab {
    #[default]
    Game,
    World,
    More,
}

/// Which mouse button a slot click used (cursor-stack editing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotButton {
    Left,
    Right,
    /// Shift+click: quick-move the stack to the other side of the
    /// container (or hotbar <-> backpack without one).
    QuickMove,
}

/// One chat line (player message or system feedback), stamped with the
/// menu clock (seconds, monotonic within a session) for fade-out.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub text: String,
    pub kind: ChatKind,
    pub at: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    System,
    Player,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    None,
    ContinueSelected,
    LoadWorld(PathBuf),
    NewWorld { name: String, seed: Option<u64> },
    NewWorldData {
        name: String,
        seed: Option<u64>,
        game_mode: String,
        difficulty: String,
        allow_cheats: bool,
        flat: bool,
    },
    DeleteWorld(PathBuf),
    RenameWorld { dir: PathBuf, new_name: String },
    SetDifficulty(String),
    SaveWorld,
    ExitToTitle,
    Respawn,
    Quit,
    OptionsChanged(GameOptions),
    InventorySlotClick { slot: usize, button: SlotButton },
    /// Chat line submitted by the player (plain text or `/command`).
    ChatSend(String),
    /// Furnace slot press (0=input, 1=fuel, 2=output).
    FurnaceSlotClick { which: u8, button: SlotButton },
    /// Chest slot press (0..27, left-to-right, top-to-bottom).
    ChestSlotClick { slot: usize, button: SlotButton },
    /// Pause menu: open the LAN listener for one peer.
    OpenLan,
    /// Multiplayer screen: connect to a LAN host at this address.
    ConnectLan(String),
    /// Multiplayer screen: connect to a Java-protocol server at this
    /// address ("auto" = discover a Java LAN host by multicast).
    ConnectJava(String),
    /// Multiplayer screen: (re)scan the local network for LAN hosts.
    LanRefresh,
    /// Creative palette pick: put this stack on the cursor (infinite
    /// source, nothing is decremented).
    CreativePick(ItemStack),
    /// Sign editor closed with Done: write the lines back to the sign.
    CloseSignEditor,
    /// Sign editor closed without saving.
    CancelSignEditor,
    CraftSlotClick { cell: usize, button: SlotButton },
    CraftResultClick,
    InventoryHotkey { slot: usize, hotkey: usize },
    OpenResourcePacksFolder,
    ResourcePacksChanged {
        disabled: Vec<String>,
        order: Vec<String>,
    },
}

/// One installed resource pack as shown on the Resource Packs page
/// (filled by main; `enabled` mirrors the current pack state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackInfo {
    pub name: String,
    pub description: Option<String>,
    pub enabled: bool,
}

pub struct MenuUiState<'a> {
    pub worlds: Vec<WorldSummary>,
    pub inventory: &'a Inventory,
    pub health: f32,
    pub food: i32,
    /// Remaining air supply in ticks (vanilla max 300; the HUD bubble
    /// row shows only below max). main fills it from `Player::air_supply`.
    pub air_supply: i32,
    /// Melee attack-strength charge 0..1 (1 = fully charged, the
    /// vanilla attack indicator's full state). main derives it from
    /// its attack ticker; 1.0 when never attacked.
    pub attack_progress: f32,
    /// A living mob sits under the crosshair at full charge (jar
    /// `Gui.renderCrosshair`: the "full" attack-indicator sprite shows
    /// only then — beta.5.6 fix for it painting permanently).
    pub attack_target_living: bool,
    /// Total-XP level and progress into it (0..1), derived by
    /// [`level_from_total_xp`]; drives the HUD XP bar.
    pub xp_level: u32,
    pub xp_progress: f32,
    pub fov: u32,
    pub render_distance: i32,
    pub sensitivity: f32,
    pub options: GameOptions,
    pub loading: Option<(u8, String)>,
    /// Boot fade-out overlay alpha (v0.35): 1.0 = the rust splash is
    /// fully opaque over the title, 0.0 = no overlay. Main drives it
    /// from the vanilla `LoadingOverlay` fade-out clock (1000 ms);
    /// the menu paints the splash colour + wordmark over the title
    /// screen at this alpha and swallows actions while it fades.
    pub boot_fade_alpha: f32,
    pub creative: bool,
    pub show_autosave_toast: bool,
    pub in_world: bool,
    pub difficulty: String,
    /// True when the inventory was opened from a crafting table (3x3
    /// grid); false for the plain 2x2 player grid.
    pub crafting_table: bool,
    /// Furnace GUI open (inventory screen shows furnace slots instead of
    /// the crafting grid); stacks/progress are copies for painting.
    pub furnace: bool,
    /// Chest GUI open (v0.35): the 27 chest slots when a chest screen
    /// is up (`Some`), else `None`. Live reference into the world's
    /// chest state; clicks come back as `ChestSlotClick` actions.
    pub chest: Option<&'a [Option<ItemStack>; voxel_skeleton::inventory::CHEST_SLOTS]>,
    /// The open chest-mode container is a barrel (title text).
    pub chest_is_barrel: bool,
    pub furnace_input: Option<ItemStack>,
    pub furnace_fuel: Option<ItemStack>,
    pub furnace_output: Option<ItemStack>,
    pub furnace_cook: f32,
    pub furnace_burn: f32,
    /// Crafting cells owned by the App (2x2 uses cells 0..4, 3x3 all 9).
    pub craft_grid: &'a [Option<ItemStack>; 9],
    /// Stack currently held on the mouse cursor, drawn at the pointer.
    pub cursor: Option<&'a ItemStack>,
    /// Installed resource packs, in display order (main fills this; the
    /// Resource Packs page copies it into an editable draft).
    pub packs: Vec<PackInfo>,
    /// Discovered LAN servers (motd, dial address) from the UDP scan.
    pub lan_servers: Vec<(String, String)>,
    /// Java LAN hosts heard on multicast 224.0.2.60:4445 (motd, addr).
    pub java_servers: Vec<(String, String)>,
    /// True while a discovery scan window is still open.
    pub lan_scanning: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionsPage {
    Main,
    Video,
    Controls,
    Mouse,
    Language,
    Accessibility,
    ResourcePacks,
    Credits,
}

/// Parallel splash lists (same index = same joke in both languages).
const SPLASHES_PT: [&str; 6] = [
    "100% Rust!",
    "Feito com wgpu!",
    "Cuidado com creepers!",
    "Agora com salvamento!",
    "Blocos e mais blocos!",
    "Feito em Rust puro!",
];

const SPLASHES_EN: [&str; 6] = [
    "100% Rust!",
    "Made with wgpu!",
    "Watch out for creepers!",
    "Now with saving!",
    "Blocks and more blocks!",
    "Made in pure Rust!",
];

fn splash_text(lang: Lang, index: usize) -> &'static str {
    let i = index % SPLASHES_PT.len();
    match lang {
        Lang::Pt => SPLASHES_PT[i],
        Lang::En => SPLASHES_EN[i],
    }
}

fn pick_splash_index() -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9);
    let mixed = nanos ^ (std::process::id() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (mixed % SPLASHES_PT.len() as u64) as usize
}

/// Vanilla GUI scale (`Window.calculateScale` in 1.21.11): the largest
/// scale whose GUI still fits 320x240, never above `requested` (0 =
/// Auto). Computed from the screen size in egui points; on a DPI-scaled
/// window the points/scale ratio reproduces the same physical GUI size
/// Java gets from its logical window size.
fn calculate_gui_scale(requested: u32, screen_size: Vec2) -> u32 {
    let w = screen_size.x.floor().max(1.0) as i64;
    let h = screen_size.y.floor().max(1.0) as i64;
    let mut s: i64 = 1;
    while s != requested as i64 && s < w && s < h && w / (s + 1) >= 320 && h / (s + 1) >= 240 {
        s += 1;
    }
    s.clamp(1, 64) as u32
}

/// Points per GUI pixel: one vanilla GUI px spans `calculate_gui_scale`
/// egui points.
fn gui_points_per_px(requested: u32, screen_size: Vec2) -> f32 {
    calculate_gui_scale(requested, screen_size) as f32
}

/// Vanilla `TitleScreen` widget geometry in GUI pixels (`gsd.bg_`), for
/// a GUI-space size. Pure so the layout is unit-tested against the
/// decompiled constants.
#[derive(Debug, Clone, Copy)]
struct TitleLayout {
    logo: Rect,
    edition: Rect,
    splash_anchor: Pos2,
    singleplayer: Rect,
    multiplayer: Rect,
    realms: Rect,
    language: Rect,
    options: Rect,
    quit: Rect,
    accessibility: Rect,
}

fn title_layout(gui_size: Vec2) -> TitleLayout {
    let (w, h) = (gui_size.x.max(0.0), gui_size.y.max(0.0));
    let cx = w / 2.0;
    // `int j = this.height / 4 + 48;` then one 200x20 button per 24 px,
    // and the Options/Quit/Language/Accessibility row 36 px below.
    let menu_y = h / 4.0 + 48.0;
    TitleLayout {
        logo: Rect::from_min_size(Pos2::new(cx - 128.0, 30.0), Vec2::new(256.0, 44.0)),
        edition: Rect::from_min_size(Pos2::new(cx - 64.0, 67.0), Vec2::new(128.0, 14.0)),
        splash_anchor: Pos2::new(cx + 123.0, 69.0),
        singleplayer: Rect::from_min_size(
            Pos2::new(cx - 100.0, menu_y),
            Vec2::new(200.0, 20.0),
        ),
        multiplayer: Rect::from_min_size(
            Pos2::new(cx - 100.0, menu_y + 24.0),
            Vec2::new(200.0, 20.0),
        ),
        realms: Rect::from_min_size(
            Pos2::new(cx - 100.0, menu_y + 48.0),
            Vec2::new(200.0, 20.0),
        ),
        language: Rect::from_min_size(
            Pos2::new(cx - 124.0, menu_y + 84.0),
            Vec2::new(20.0, 20.0),
        ),
        options: Rect::from_min_size(
            Pos2::new(cx - 100.0, menu_y + 84.0),
            Vec2::new(98.0, 20.0),
        ),
        quit: Rect::from_min_size(
            Pos2::new(cx + 2.0, menu_y + 84.0),
            Vec2::new(98.0, 20.0),
        ),
        accessibility: Rect::from_min_size(
            Pos2::new(cx + 104.0, menu_y + 84.0),
            Vec2::new(20.0, 20.0),
        ),
    }
}

/// Vanilla splash pulse (`gkm.render`):
/// `1.8 - |sin((ms % 1000) / 1000 * 2pi) * 0.1|`.
fn splash_pulse(millis: f64) -> f32 {
    let phase = (millis.rem_euclid(1000.0) / 1000.0 * std::f64::consts::TAU).sin();
    1.8 - (phase.abs() as f32) * 0.1
}

/// Vanilla splash scale: `pulse * 100 / (textWidth + 32)` in GUI px.
fn splash_scale(pulse: f32, text_width_gui: f32) -> f32 {
    pulse * 100.0 / (text_width_gui + 32.0)
}

/// GUI scale factor shared by the full-screen menu layouts (same
/// width-based 854px reference as the title bottom row).
fn menu_ui_scale(screen: Rect) -> f32 {
    (screen.width() / 854.0).clamp(0.7, 1.6)
}

/// Width of the centered widget column on the world screens (Select
/// World / Create World): 420 units at scale 1, never wider than the
/// screen minus its side margins.
fn menu_column_width(screen: Rect, s: f32) -> f32 {
    (420.0 * s)
        .min(screen.width() - 40.0 * s)
        .max(200.0 * s)
}

/// Tiling count for a background tile: `(columns, rows)` such that
/// `cols*tile >= rect.width()` and `rows*tile >= rect.height()` (at
/// least one of each). `(0, 0)` for a degenerate tile size.
fn dirt_tile_count(rect: Rect, tile: f32) -> (usize, usize) {
    if !tile.is_finite() || tile <= 0.0 || !rect.width().is_finite() || !rect.height().is_finite()
    {
        return (0, 0);
    }
    let cols = ((rect.width() / tile).ceil() as usize).max(1);
    let rows = ((rect.height() / tile).ceil() as usize).max(1);
    (cols, rows)
}

/// Truncates `text` to at most `max_chars` characters, ending with an
/// ellipsis when it was cut. Counts chars, so a multi-byte PT-accents
/// name never splits mid-codepoint.
fn ellipsize(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// Vanilla-ish Select World geometry at scale `s`: title line, search
/// field, world list, then (bottom-up) Back; Delete + Re-Create;
/// Create + Edit; Play Selected World. Pure so the ordering and the
/// screen bounds are unit-tested.
#[derive(Debug, Clone, Copy)]
struct SelectWorldLayout {
    title_center: Pos2,
    search: Rect,
    list: Rect,
    play: Rect,
    create: Rect,
    edit: Rect,
    delete: Rect,
    recreate: Rect,
    back: Rect,
}

fn select_world_layout(screen: Rect) -> SelectWorldLayout {
    let s = menu_ui_scale(screen);
    let col_w = menu_column_width(screen, s);
    let x = screen.center().x - col_w * 0.5;
    let h = 26.0 * s;
    let gap = 6.0 * s;
    let margin = 14.0 * s;
    let half = ((col_w - gap) * 0.5).max(1.0);
    let title_center = Pos2::new(screen.center().x, screen.top() + 18.0 * s);
    let search = Rect::from_min_size(
        Pos2::new(x, screen.top() + 34.0 * s),
        Vec2::new(col_w, 24.0 * s),
    );
    let back = Rect::from_min_size(
        Pos2::new(x, screen.bottom() - margin - h),
        Vec2::new(col_w, h),
    );
    let row2_y = back.top() - gap - h;
    let row1_y = row2_y - gap - h;
    let play_y = row1_y - gap - h;
    let list_bottom = (play_y - 8.0 * s).max(search.bottom() + 8.0 * s);
    SelectWorldLayout {
        title_center,
        search,
        list: Rect::from_min_max(
            Pos2::new(x, search.bottom() + 8.0 * s),
            Pos2::new(x + col_w, list_bottom),
        ),
        play: Rect::from_min_size(Pos2::new(x, play_y), Vec2::new(col_w, h)),
        create: Rect::from_min_size(Pos2::new(x, row1_y), Vec2::new(half, h)),
        edit: Rect::from_min_size(Pos2::new(x + half + gap, row1_y), Vec2::new(half, h)),
        delete: Rect::from_min_size(Pos2::new(x, row2_y), Vec2::new(half, h)),
        recreate: Rect::from_min_size(Pos2::new(x + half + gap, row2_y), Vec2::new(half, h)),
        back,
    }
}

/// Vanilla-ish Create World geometry at scale `s`: title line, three tab
/// buttons (Jogo/Mundo/Mais), the tab content area, and the bottom
/// Create + Cancel pair.
#[derive(Debug, Clone, Copy)]
struct CreateWorldLayout {
    title_center: Pos2,
    tabs: [Rect; 3],
    content: Rect,
    create: Rect,
    cancel: Rect,
}

fn create_world_layout(screen: Rect) -> CreateWorldLayout {
    let s = menu_ui_scale(screen);
    let col_w = menu_column_width(screen, s);
    let x = screen.center().x - col_w * 0.5;
    let h = 26.0 * s;
    let gap = 6.0 * s;
    let margin = 14.0 * s;
    let half = ((col_w - gap) * 0.5).max(1.0);
    let title_center = Pos2::new(screen.center().x, screen.top() + 18.0 * s);
    let tabs_y = screen.top() + 34.0 * s;
    let tab_w = ((col_w - 2.0 * gap) / 3.0).max(1.0);
    let tabs = [0, 1, 2].map(|i| {
        Rect::from_min_size(
            Pos2::new(x + i as f32 * (tab_w + gap), tabs_y),
            Vec2::new(tab_w, h),
        )
    });
    let cancel = Rect::from_min_size(
        Pos2::new(x + half + gap, screen.bottom() - margin - h),
        Vec2::new(half, h),
    );
    let create = Rect::from_min_size(
        Pos2::new(x, screen.bottom() - margin - h),
        Vec2::new(half, h),
    );
    let content_top = tabs_y + h + 8.0 * s;
    let content_bottom = (create.top() - 8.0 * s).max(content_top);
    CreateWorldLayout {
        title_center,
        tabs,
        content: Rect::from_min_max(
            Pos2::new(x, content_top),
            Pos2::new(x + col_w, content_bottom),
        ),
        create,
        cancel,
    }
}


/// Snapshot for the F3 debug overlay, built per frame by `main` only
/// while the overlay is open (see `GameMenu::set_debug`). Display-ready
/// localized strings (`cardinal`, `biome_label`, `mode_label`,
/// `difficulty_label`, `time_label`) are filled by the caller with the
/// *current* language, so a language switch applies on the next frame;
/// `target` is the aimed block's canonical name without the
/// `minecraft:` namespace (`None` paints as `—`).
/// `difficulty_label` is empty in Creative (not applicable).
/// `frame_times_ms` is the frametime ring-buffer (oldest first, last
/// ~120 frame durations in ms) behind the overlay minigraph.
#[derive(Debug, Clone)]
pub struct DebugInfo {
    pub fps: f32,
    pub frame_ms: f32,
    pub frame_times_ms: Vec<f32>,
    pub pos: [f32; 3],
    pub chunk: (i32, i32),
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub cardinal: &'static str,
    pub biome_label: String,
    pub target: Option<String>,
    pub seed: u64,
    pub time_label: String,
    pub mode_label: String,
    pub difficulty_label: String,
    pub light_sky: u8,
    pub light_block: u8,
    pub chunks_loaded: usize,
    pub chunks_meshed: usize,
}

/// 8-wind facing label for a player yaw in degrees, localized.
///
/// Yaw convention (pinned by test): `Player::look_dir` uses yaw 0 =
/// +Z (`[sin(yaw), _, cos(yaw)]`), and the world convention is
/// +X east / +Z south / -Z north / -X west — so 0°=south, 90°=east,
/// 180°=north, 270°=west. Each wind owns a 45° sector centered on its
/// heading (south spans [337.5°, 360°) ∪ [0°, 22.5°)); any finite yaw
/// (negative or multi-turn from accumulated mouse motion) wraps.
pub fn cardinal_label(lang: Lang, yaw_deg: f32) -> &'static str {
    const PT: [&str; 8] = [
        "sul", "sudeste", "leste", "nordeste", "norte", "noroeste", "oeste", "sudoeste",
    ];
    const EN: [&str; 8] = [
        "south", "southeast", "east", "northeast", "north", "northwest", "west", "southwest",
    ];
    if !yaw_deg.is_finite() {
        return t(lang, PT[0], EN[0]);
    }
    let yaw = yaw_deg.rem_euclid(360.0);
    let idx = (((yaw + 22.5) / 45.0).floor() as i32).rem_euclid(8) as usize;
    t(lang, PT[idx], EN[idx])
}

/// Portuguese facing label for a player yaw in degrees (see
/// [`cardinal_label`] for the pinned convention).
pub fn cardinal_from_yaw(yaw_deg: f32) -> &'static str {
    cardinal_label(Lang::Pt, yaw_deg)
}

/// PT/EN display name for a world biome (the `world::Biome` variants
/// are the only biome naming the game code carries today).
pub fn biome_label(lang: Lang, biome: Biome) -> String {
    match biome {
        Biome::Plains => t(lang, "Planície", "Plains"),
        Biome::Desert => t(lang, "Deserto", "Desert"),
        Biome::SnowyPlains => t(lang, "Planície Nevada", "Snowy Plains"),
        Biome::Taiga => t(lang, "Taiga", "Taiga"),
        Biome::Jungle => t(lang, "Selva", "Jungle"),
        Biome::Forest => t(lang, "Floresta", "Forest"),
        Biome::Ocean => t(lang, "Oceano", "Ocean"),
    }
    .to_string()
}

pub struct GameMenu {
    winit_state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    atlas_texture: egui::TextureHandle,
    /// Boot-splash wordmark (`voxel_mojang_branco.png`), loaded in
    /// `new()`; None when no logo file sits beside the exe.
    boot_logo: Option<egui::TextureHandle>,
    gui_buttons: Option<GuiButtons>,
    hud_sprites: HudSprites,
    container_sprites: ContainerSprites,
    /// Player skin texture for the inventory doll (pack or `skin.png`
    /// file, see [`skin_from_pack`] / [`skin_texture_from_image`]);
    /// `None` keeps the painted fallback doll.
    skin: Option<egui::TextureHandle>,
    /// Slim-model flag for the skin above (resolved in main from the
    /// winning pack key or the sibling `skin-model.txt`; `false` = wide).
    /// Selects the slim doll geometry (§5 slim arms); irrelevant when
    /// `skin` is `None` (the painted doll is unchanged).
    skin_slim: bool,
    /// Pack-resolved block models cloned from the App at boot/reload
    /// (see `set_block_models`); block items absent here (or with an
    /// empty element list) paint from `model::fallback_elements`.
    block_models: std::collections::HashMap<Block, ResolvedModel>,
    window: Arc<Window>,
    screen: Option<Screen>,
    splash_index: usize,
    /// Pack-provided language strings (`lang/en_us.json` /
    /// `lang/pt_br.json`) and splash lines (`texts/splashes.txt`).
    /// Empty maps keep the built-in PT/EN pairs; an empty splash list
    /// keeps the built-in PT/EN splashes.
    lang_en: std::collections::HashMap<String, String>,
    lang_pt: std::collections::HashMap<String, String>,
    splashes: Vec<String>,
    // Select World sub-state (delete confirm is internal, not a Screen).
    search_text: String,
    selected_world: Option<PathBuf>,
    rename_editing: bool,
    rename_target: Option<PathBuf>,
    rename_text: String,
    delete_confirm: bool,
    delete_target: Option<PathBuf>,
    // Create World form.
    new_world_name: String,
    new_seed_text: String,
    create_initialized: bool,
    create_creative: bool,
    create_flat: bool,
    create_difficulty: String,
    create_allow_cheats: bool,
    /// Active tab of the Create New World screen (vanilla Jogo/Mundo/Mais).
    create_tab: CreateTab,
    // Options overlay (draft copy edited until Done emits OptionsChanged).
    show_options: bool,
    options_page: OptionsPage,
    options_return: Screen,
    opt: GameOptions,
    /// Last difficulty this menu emitted/entered with; the options screen
    /// cycles from here (the state contract carries no difficulty field).
    current_difficulty: String,
    // Resource Packs subpage draft (copied from `MenuUiState.packs` on
    // open; discarded on Cancel, emitted on Done).
    packs_draft: Vec<PackInfo>,
    packs_return_page: OptionsPage,
    /// F3 debug overlay (see `DebugInfo`): toggled by main via
    /// `toggle_debug`, refreshed per frame via `set_debug`, painted by
    /// `paint_hud` only while no screen is open.
    debug_overlay: bool,
    debug_info: Option<DebugInfo>,
    /// Recipe-book side panel open (toggled by the book button); the
    /// selected row index is display-only (see `RECIPE_BOOK_ENTRIES`).
    recipe_book_open: bool,
    recipe_selected: Option<usize>,
    recipe_query: String,
    recipe_tab: RecipeTab,
    recipe_page: usize,
    recipe_only_available: bool,
    creative_query: String,
    creative_tab: CreativeTab,
    creative_page: usize,
    creative_scroll_acc: f32,
    /// Offhand stack drawn in the inventory's offhand slot; main owns the
    /// real one (it holds the cursor) and pushes it with `set_offhand`.
    offhand: Option<ItemStack>,
    /// F1 (vanilla): hides the HUD body (crosshair, hearts/food, XP bar,
    /// hotbar, autosave toast). The F3 debug overlay still paints. Set by
    /// main each frame through `set_hud_hidden`.
    hud_hidden: bool,
    /// Chat log + input state (T opens; vanilla fade after 10 s).
    chat: Vec<ChatMessage>,
    chat_clock: f32,
    chat_open: bool,
    /// A text field held egui focus last frame (search boxes,
    /// chat): gameplay/screen keys stay silent while set.
    text_focused: bool,
    chat_draft: String,
    /// Multiplayer screen state: typed server address + status line.
    mp_address: String,
    mp_status: String,
    mp_servers: Vec<String>,
    mp_selected: Option<usize>,
    /// Sign editor (v1.1.7): cell being edited, its four front lines and
    /// the focused line (Enter advances).
    sign_edit_pos: Option<(i32, i32, i32)>,
    sign_lines: [String; 4],
    sign_line_active: usize,
}

/// Runtime font: prefer the jar's own bitmap font, synthesized into a
/// TTF at boot from the active pack's sheets (`font_ttf` + the pack
/// font JSONs) so the GUI renders in real Minecraft glyphs. Falls
/// back to a TTF/OTF shipped by a folder pack, else Consolas from
/// Windows Fonts. Never panics: any failure keeps the egui built-ins.
fn setup_runtime_font(ctx: &Context) {
    let bytes = minecraft_bitmap_font_bytes().or_else(find_runtime_font_bytes);
    let Some(bytes) = bytes else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "mc-runtime".to_owned(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&fam) {
            list.insert(0, "mc-runtime".to_owned());
        }
    }
    ctx.set_fonts(fonts);
}

/// Synthesizes the Minecraft bitmap font from the discovered packs'
/// `font/include/default.json` providers + sheets. `None` when no
/// pack ships a usable bitmap font.
fn minecraft_bitmap_font_bytes() -> Option<Vec<u8>> {
    let packs = voxel_skeleton::resourcepack::discover_resourcepacks();
    let font = voxel_skeleton::resourcepack::load_pack_font(&packs)?;
    let glyphs = voxel_skeleton::font_ttf::build_glyphs(
        &font.providers,
        &font.space_advances,
        &font.images,
    );
    if glyphs.is_empty() {
        return None;
    }
    voxel_skeleton::font_ttf::synthesize(&glyphs)
}

fn find_runtime_font_bytes() -> Option<Vec<u8>> {
    fn walk(dir: &std::path::Path, depth: u32) -> Option<Vec<u8>> {
        if depth > 4 {
            return None;
        }
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(b) = walk(&path, depth + 1) {
                    return Some(b);
                }
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf") {
                    if let Ok(b) = std::fs::read(&path) {
                        return Some(b);
                    }
                }
            }
        }
        None
    }
    for pack in voxel_skeleton::resourcepack::discover_resourcepacks() {
        if pack.is_dir() {
            if let Some(b) = walk(&pack, 0) {
                return Some(b);
            }
        }
    }
    for cand in [
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\DejaVuSansMono.ttf",
    ] {
        if let Ok(b) = std::fs::read(cand) {
            return Some(b);
        }
    }
    None
}

impl GameMenu {
    pub fn new(
        ctx: &Context,
        atlas: &AtlasImage,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        window: Arc<Window>,
        gui_buttons: Option<GuiButtons>,
        hud_sprites: HudSprites,
        container_sprites: ContainerSprites,
    ) -> Self {
        setup_runtime_font(ctx);
        let winit_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1, false);
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [atlas.width as usize, atlas.height as usize],
            &atlas.rgba,
        );
        let atlas_texture = ctx.load_texture("atlas", image, egui::TextureOptions::NEAREST);
        let boot_logo = load_boot_logo_file(ctx);
        Self {
            winit_state,
            renderer,
            atlas_texture,
            boot_logo,
            gui_buttons,
            hud_sprites,
            container_sprites,
            skin: None,
            skin_slim: false,
            block_models: std::collections::HashMap::new(),
            window,
            screen: None,
            splash_index: pick_splash_index(),
            lang_en: std::collections::HashMap::new(),
            lang_pt: std::collections::HashMap::new(),
            splashes: Vec::new(),
            search_text: String::new(),
            selected_world: None,
            rename_editing: false,
            rename_target: None,
            rename_text: String::new(),
            delete_confirm: false,
            delete_target: None,
            new_world_name: String::new(),
            new_seed_text: String::new(),
            create_initialized: false,
            create_creative: false,
            create_flat: false,
            create_difficulty: "normal".to_string(),
            create_allow_cheats: false,
            create_tab: CreateTab::Game,
            show_options: false,
            options_page: OptionsPage::Main,
            options_return: Screen::Title,
            opt: GameOptions::default(),
            current_difficulty: "normal".to_string(),
            packs_draft: Vec::new(),
            packs_return_page: OptionsPage::Main,
            debug_overlay: false,
            debug_info: None,
            recipe_book_open: false,
            recipe_selected: None,
            recipe_query: String::new(),
            recipe_tab: RecipeTab::All,
            recipe_page: 0,
            recipe_only_available: false,
            creative_query: String::new(),
            creative_tab: CreativeTab::default(),
            creative_page: 0,
            creative_scroll_acc: 0.0,
            offhand: None,
            hud_hidden: false,
            chat: Vec::new(),
            chat_clock: 0.0,
            chat_open: false,
            text_focused: false,
            chat_draft: String::new(),
            mp_address: String::new(),
            mp_status: String::new(),
            mp_servers: Vec::new(),
            mp_selected: None,
        sign_edit_pos: None,
        sign_lines: Default::default(),
        sign_line_active: 0,
        }
    }

    /// Replaces the pack-composed atlas texture (pack reload), using the
    /// same conversion as `new`.
    pub fn set_atlas(&mut self, ctx: &egui::Context, atlas: &AtlasImage) {
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [atlas.width as usize, atlas.height as usize],
            &atlas.rgba,
        );
        self.atlas_texture = ctx.load_texture("atlas", image, egui::TextureOptions::NEAREST);
    }

    /// Replaces the HUD sprite groups (pack reload; see `set_gui_buttons`).
    pub fn set_hud_sprites(&mut self, hud_sprites: HudSprites) {
        self.hud_sprites = hud_sprites;
    }

    pub fn hud_sprites(&self) -> &HudSprites {
        &self.hud_sprites
    }

    /// Replaces the container panel sprites (pack reload).
    pub fn set_container_sprites(&mut self, container_sprites: ContainerSprites) {
        self.container_sprites = container_sprites;
    }

    /// Replaces the player skin texture used by the inventory doll
    /// (boot and pack reload; `None` restores the painted doll).
    /// Boot stage 2 swap-in (v0.31): replace the placeholder atlas +
    /// sprite sets (created at `resumed` so the splash can paint)
    /// with the real pack-derived assets, keeping this menu's egui
    /// renderer and its font-texture allocation alive.
    pub fn set_boot_assets(
        &mut self,
        ctx: &Context,
        atlas: &AtlasImage,
        gui_buttons: Option<GuiButtons>,
        hud_sprites: HudSprites,
        container_sprites: ContainerSprites,
    ) {
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [atlas.width as usize, atlas.height as usize],
            &atlas.rgba,
        );
        self.atlas_texture = ctx.load_texture("atlas", image, egui::TextureOptions::NEAREST);
        self.gui_buttons = gui_buttons;
        self.hud_sprites = hud_sprites;
        self.container_sprites = container_sprites;
        // Refresh the runtime font with the (possibly changed) pack set.
        setup_runtime_font(ctx);
    }

    pub fn set_skin(&mut self, skin: Option<egui::TextureHandle>) {
        self.skin = skin;
    }

    pub fn skin(&self) -> Option<&egui::TextureHandle> {
        self.skin.as_ref()
    }

    /// Sets the slim-model flag for the current skin texture (boot and
    /// pack reload, alongside [`set_skin`]); `true` draws the doll with
    /// the §5 slim 3px arms.
    pub fn set_skin_slim(&mut self, slim: bool) {
        self.skin_slim = slim;
    }

    pub fn skin_slim(&self) -> bool {
        self.skin_slim
    }

    /// Replaces the pack-resolved block-model map used for the 3D
    /// block-item icons (clone of the App's map at boot and on pack
    /// reload, alongside the other setters; the App keeps its own copy
    /// for meshing). An empty map — or a block absent from it — paints
    /// from `model::fallback_elements`.
    pub fn set_block_models(
        &mut self,
        models: std::collections::HashMap<Block, ResolvedModel>,
    ) {
        self.block_models = models;
    }

    /// Stores the latest F3 snapshot (called by main per frame only
    /// while the overlay is open).
    pub fn set_debug(&mut self, info: DebugInfo) {
        self.debug_info = Some(info);
    }

    /// Whether the F3 overlay is currently toggled on.
    pub fn debug_overlay(&self) -> bool {
        self.debug_overlay
    }

    /// Flips the F3 overlay; returns the new state. No-op (returns the
    /// current state) while any screen is open, so F3 keeps the same
    /// guard as the other gameplay keys (main also only forwards F3
    /// with no screen open). Turning off drops the snapshot so a stale
    /// frame can never paint.
    pub fn toggle_debug(&mut self) -> bool {
        if self.screen.is_some() {
            return self.debug_overlay;
        }
        self.debug_overlay = !self.debug_overlay;
        if !self.debug_overlay {
            self.debug_info = None;
        }
        self.debug_overlay
    }

    /// F1 (vanilla): hide the HUD body (crosshair, hearts/food, XP bar,
    /// hotbar, autosave toast). The F3 debug overlay keeps painting, as in
    /// vanilla. main owns the F1 key and calls this each frame next to
    /// `set_offhand`.
    pub fn set_hud_hidden(&mut self, hidden: bool) {
        self.hud_hidden = hidden;
    }

    /// Whether the HUD body is currently hidden by F1.
    pub fn hud_hidden(&self) -> bool {
        self.hud_hidden
    }

    pub fn container_sprites(&self) -> &ContainerSprites {
        &self.container_sprites
    }

    /// Replaces the pack-GUI button sprites (pack reload).
    pub fn set_gui_buttons(&mut self, gui_buttons: Option<GuiButtons>) {
        self.gui_buttons = gui_buttons;
    }

    /// Installs the pack-provided language maps + splash lines (runtime
    /// only; an empty [`PackLang`] keeps the built-in PT/EN pairs and
    /// splash lists standing).
    pub fn set_title_strings(&mut self, lang: voxel_skeleton::resourcepack::PackLang) {
        self.lang_en = lang.en;
        self.lang_pt = lang.pt;
        self.splashes = lang.splashes;
    }

    pub fn screen(&self) -> Option<Screen> {
        self.screen
    }

    pub fn set_screen(&mut self, screen: Option<Screen>) {
        self.screen = screen;
        self.show_options = false;
        // The F3 overlay belongs to a loaded world only: entering a
        // non-world screen (title/select/create/loading) turns it off.
        if matches!(
            screen,
            Some(
                Screen::Title | Screen::SelectWorld | Screen::CreateWorld | Screen::Loading
            )
        ) {
            self.debug_overlay = false;
            self.debug_info = None;
        }
        match screen {
            Some(Screen::SelectWorld) => {
                self.selected_world = None;
                self.rename_editing = false;
                self.rename_target = None;
                self.delete_confirm = false;
                self.delete_target = None;
            }
            Some(Screen::CreateWorld) => self.reset_create_form(),
            _ => {
                self.rename_editing = false;
                self.rename_target = None;
                self.delete_confirm = false;
                self.delete_target = None;
            }
        }
    }

    fn goto(&mut self, screen: Screen) {
        self.set_screen(Some(screen));
    }

    fn reset_create_form(&mut self) {
        self.new_world_name.clear();
        self.new_seed_text.clear();
        self.create_initialized = false;
        self.create_creative = false;
        self.create_difficulty = "normal".to_string();
        self.create_allow_cheats = false;
        self.create_tab = CreateTab::Game;
    }

    /// Vanilla-style button spanning the available width (~26px tall).
    /// Clicks register only when enabled; tooltips are the caller's job
    /// (`response.on_hover_text(...)`), including on disabled buttons.
    fn mc_button(&self, ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
        let width = ui.available_width();
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            200.0
        };
        self.mc_button_sized(ui, label, enabled, Vec2::new(width, 26.0))
    }

    /// Vanilla-style button with an explicit allocated size: pack sprite
    /// background per state (normal/hover/disabled) when `gui_buttons` is
    /// present, otherwise a procedural gray bevel (vertical gradient,
    /// black border, light top wire, dark bottom shadow; hover lightens,
    /// disabled darkens). Text is white with a 1px shadow (gray when
    /// disabled). Clicks register only when enabled.
    fn mc_button_sized(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        enabled: bool,
        size: Vec2,
    ) -> egui::Response {
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let hovered = enabled && response.hovered();
        self.paint_mc_button(ui.painter(), rect, label, enabled, hovered);
        response
    }

    /// Vanilla-style button at an explicit rect (manual allocation, used
    /// by the title bottom row so the group can be centered on the full
    /// screen width regardless of the surrounding container width).
    /// Clicks register only when enabled; tooltips are the caller's job.
    fn mc_button_at(
        &self,
        ui: &mut egui::Ui,
        id: egui::Id,
        rect: Rect,
        label: &str,
        enabled: bool,
    ) -> egui::Response {
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        let hovered = enabled && response.hovered();
        self.paint_mc_button(ui.painter(), rect, label, enabled, hovered);
        response
    }

    /// Paints one vanilla button into `rect` (pack sprite 9-slice per
    /// state, else the procedural gray bevel) plus its shadowed label.
    /// Paints one vanilla button background into `rect`: the pack sprite
    /// 9-slice per state (normal/hover/disabled) when `gui_buttons` is
    /// present, otherwise the procedural gray bevel (vertical gradient,
    /// black border, light top wire, dark bottom shadow; hover lightens,
    /// disabled darkens).
    fn paint_button_bg(&self, painter: &egui::Painter, rect: Rect, enabled: bool, hovered: bool) {
        if let Some(sprites) = &self.gui_buttons {
            let tex_id = if !enabled {
                sprites.disabled.id()
            } else if hovered {
                sprites.hover.id()
            } else {
                sprites.normal.id()
            };
            paint_button_sprite_9slice(painter, tex_id, rect, sprites.size);
        } else {
            let (top, bottom): (i32, i32) = if !enabled {
                (96, 78)
            } else if hovered {
                (172, 140)
            } else {
                (152, 120)
            };
            let strips = 16;
            for i in 0..strips {
                let mid = (i as f32 + 0.5) / strips as f32;
                let shade = (top as f32 + (bottom - top) as f32 * mid).round() as u8;
                let y0 = rect.top() + rect.height() * (i as f32 / strips as f32);
                let y1 = rect.top() + rect.height() * ((i + 1) as f32 / strips as f32);
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(rect.left(), y0),
                        Pos2::new(rect.right(), y1),
                    ),
                    egui::CornerRadius::ZERO,
                    Color32::from_gray(shade),
                );
            }
            // Light wire on top, shadow underneath.
            let wire = if enabled {
                Color32::from_gray(215)
            } else {
                Color32::from_gray(150)
            };
            painter.rect_filled(
                Rect::from_min_size(
                    rect.min + Vec2::new(1.0, 1.0),
                    Vec2::new((rect.width() - 2.0).max(0.0), 1.0),
                ),
                egui::CornerRadius::ZERO,
                wire,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.left() + 1.0, rect.bottom() - 2.0),
                    Vec2::new((rect.width() - 2.0).max(0.0), 1.0),
                ),
                egui::CornerRadius::ZERO,
                Color32::from_gray(48),
            );
            painter.rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                Stroke::new(1.0_f32, Color32::BLACK),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// Vanilla GUI-scaled button (`gje`): the shared sprite/bevel
    /// background plus an 8 GUI px label with the 1 px shadow Java draws.
    /// `g` is points per GUI pixel, so the label font is `10*g` points
    /// (our synthesized font is 10 px units per em; vanilla glyphs are
    /// 8 px tall). Empty labels paint only the background (square icon
    /// buttons draw their glyph separately).
    fn title_button(
        &self,
        ui: &mut egui::Ui,
        id: egui::Id,
        rect: Rect,
        label: &str,
        enabled: bool,
        g: f32,
    ) -> egui::Response {
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        let hovered = enabled && response.hovered();
        self.paint_button_bg(ui.painter(), rect, enabled, hovered);
        if !label.is_empty() {
            let font = egui::FontId::proportional(10.0 * g);
            ui.painter().text(
                rect.center() + Vec2::splat(g),
                Align2::CENTER_CENTER,
                label,
                font.clone(),
                Color32::BLACK,
            );
            let color = if enabled {
                Color32::WHITE
            } else {
                Color32::from_gray(160)
            };
            ui.painter()
                .text(rect.center(), Align2::CENTER_CENTER, label, font, color);
        }
        response
    }

    fn paint_mc_button(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        enabled: bool,
        hovered: bool,
    ) {
        self.paint_button_bg(painter, rect, enabled, hovered);
        let font_size = (rect.height() * 0.55).clamp(11.0, 16.0);
        let font = egui::FontId::proportional(font_size);
        painter.text(
            rect.center() + Vec2::new(1.0, 1.0),
            Align2::CENTER_CENTER,
            label,
            font.clone(),
            Color32::BLACK,
        );
        let text_color = if enabled {
            Color32::WHITE
        } else {
            Color32::from_gray(160)
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            text_color,
        );
    }

    /// Centered options-page title painted like the other in-game titles
    /// (white proportional text with the displaced black shadow used by
    /// the title logo and `paint_mc_button`), instead of the native
    /// `ui.heading`. Size 20 matches the loading-screen title.
    fn mc_options_title(&self, ui: &mut egui::Ui, text: &str) {
        let width = ui.available_width();
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            200.0
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::hover());
        let painter = ui.painter();
        let font = egui::FontId::proportional(20.0);
        painter.text(
            rect.center() + Vec2::new(2.0, 2.0),
            Align2::CENTER_CENTER,
            text,
            font.clone(),
            Color32::BLACK,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            Color32::WHITE,
        );
    }

    /// Vanilla-style slider painted exactly like an `mc_button` (same
    /// 26px rect and `paint_mc_button` painter, pack sprite when
    /// present), with the full `"<label>: <value>"` text centered. The
    /// caller formats `label` from the current value each frame, so
    /// each slider keeps its existing format (Normal/Quake Pro, `×`,
    /// `%`, `chunks`). Width follows `mc_button` (available width),
    /// capped at the 340px options column so sliders align with the
    /// toggle rows beside them. Only a horizontal drag changes the
    /// value — pointer position over the rect, snapped by `step` and
    /// clamped to `min..=max`; like vanilla, a click jumps to the
    /// clicked position and dragging follows the pointer.
    /// Returns `true` if the value changed.
    fn mc_slider(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        step: f32,
    ) -> bool {
        let width = ui.available_width();
        let width = if width.is_finite() && width > 0.0 {
            width.min(340.0)
        } else {
            200.0
        };
        self.mc_slider_sized(ui, label, value, min, max, step, width)
    }

    fn mc_slider_sized(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        step: f32,
        width: f32,
    ) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::click_and_drag());
        let before = *value;
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        // Vanilla AbstractSliderButton jumps to the click position as
        // well as following drags; a plain click sets the value too.
        if response.dragged() || response.clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                if rect.width() > 0.0 {
                    let frac = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    let raw = lo + frac * (hi - lo);
                    let snapped = if step.is_finite() && step > 0.0 {
                        lo + ((raw - lo) / step).round() * step
                    } else {
                        raw
                    };
                    *value = snapped.clamp(lo, hi);
                }
            }
        }
        let hovered = response.hovered() || response.dragged();
        self.paint_mc_button(ui.painter(), rect, label, true, hovered);
        *value != before
    }

    fn toggle_button(
        &self,
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        on: bool,
        width: f32,
    ) -> bool {
        let state_text = if on {
            t(lang, "Sim", "ON")
        } else {
            t(lang, "Não", "OFF")
        };
        self.mc_button_sized(
            ui,
            &format!("{label}: {state_text}"),
            true,
            Vec2::new(width, 26.0),
        )
        .clicked()
    }

    /// Language for fixed labels: the options draft while options are open
    /// (language radio applies immediately), else the state's options.
    fn effective_lang(&self, state: &MenuUiState) -> Lang {
        if self.show_options {
            self.opt.lang
        } else {
            state.options.lang
        }
    }

    /// Delegates to the egui-winit `State`; returns whether egui consumed
    /// the event. The caller only forwards events while a screen is open
    /// (plus every resize, so egui tracks the window size).
    pub fn handle_event(
        &mut self,
        _ctx: &Context,
        event: &winit::event::WindowEvent,
    ) -> bool {
        self.winit_state
            .on_window_event(&self.window, event)
            .consumed
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        size: [u32; 2],
        state: &MenuUiState,
        encoder: &mut wgpu::CommandEncoder,
    ) -> MenuAction {
        self.current_difficulty = state.difficulty.clone();
        let raw_input = self.winit_state.take_egui_input(&self.window);
        ctx.begin_pass(raw_input);
        self.text_focused = ctx.memory(|m| m.focused().is_some());

        let mut action = match self.screen {
            Some(screen) => self.show_screen(ctx, screen, state),
            None => {
                self.paint_hud(ctx, state);
                self.paint_chat(ctx).unwrap_or(MenuAction::None)
            }
        };
        // Boot fade-out (v0.35, vanilla `LoadingOverlay`): while the
        // splash fades over the (already-rendered) title panorama,
        // paint it as a translucent foreground overlay and swallow
        // actions so nothing is clickable under the veil.
        if state.boot_fade_alpha > 0.0 {
            self.paint_boot_fade(ctx, state.boot_fade_alpha);
            action = MenuAction::None;
        }
        if self.screen == Some(Screen::Inventory) {
            self.draw_cursor_stack(ctx, state);
        }

        let full_output = ctx.end_pass();
        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        for (id, image_delta) in &full_output.textures_delta.set {
            self.renderer.update_texture(device, queue, *id, image_delta);
        }
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: full_output.pixels_per_point,
        };
        // Records into the caller's encoder (single submit/frame).
        let _callback_buffers = self.renderer.update_buffers(
            device,
            queue,
            &mut *encoder,
            &paint_jobs,
            &screen_descriptor,
        );
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui-menu-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.renderer
                .render(&mut pass.forget_lifetime(), &paint_jobs, &screen_descriptor);
        }
        // Submitting is the caller's job (shared encoder).
        action
    }

    /// Draws the cursor-held stack (icon + count) centered on the pointer,
    /// on the foreground layer so it sits above the inventory window. The
    /// icon is one 16x16 GUI item at the panel scale, exactly like Java's
    /// carried stack.
    fn draw_cursor_stack(&self, ctx: &Context, state: &MenuUiState) {
        let Some(cursor) = state.cursor else {
            return;
        };
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos())) else {
            return;
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("cursor_stack"),
        ));
        let scale = container_panel_scale(ctx.screen_rect());
        let rect = Rect::from_center_size(pos, Vec2::splat(SLOT_ITEM_SIZE * scale));
        paint_item_icon(
            &painter,
            self.atlas_texture.id(),
            rect,
            *cursor,
            &self.block_models,
        );
        if cursor.item.is_tool() {
            paint_durability_bar(&painter, rect, *cursor);
            return;
        }
        let corner = rect.right_bottom() - Vec2::new(1.0 * scale, 1.0 * scale);
        let font = egui::FontId::proportional((rect.height() * 0.5).clamp(9.0, 24.0));
        painter.text(
            corner + Vec2::new(1.0, 1.0),
            Align2::RIGHT_BOTTOM,
            cursor.count.to_string(),
            font.clone(),
            Color32::BLACK,
        );
        painter.text(
            corner,
            Align2::RIGHT_BOTTOM,
            cursor.count.to_string(),
            font,
            Color32::WHITE,
        );
    }

    /// F3 debug overlay: left column of white shadowed text (Java F3
    /// layout) over a translucent black panel, with the frametime
    /// minigraph strip at the bottom of the column. Painted from the
    /// HUD pass, so it only ever shows with no screen open.
    fn paint_debug_overlay(&self, painter: &egui::Painter, screen: Rect, _lang: Lang) {
        // Vanilla DebugScreenOverlay strings are hardcoded English in
        // the jar (not lang keys), so this overlay stays English at
        // any menu language, like the real F3 screen.
        if !self.debug_overlay {
            return;
        }
        let Some(info) = &self.debug_info else {
            return;
        };
        let block_xyz = [
            info.pos[0].floor() as i32,
            info.pos[1].floor() as i32,
            info.pos[2].floor() as i32,
        ];
        let mut lines: Vec<String> = vec![
            // Vanilla's first debug line is the game version string.
            VERSION_LABEL.to_string(),
            format!("{:.0} fps ({:.1} ms)", info.fps, info.frame_ms),
            format!(
                "XYZ: {:.2} / {:.2} / {:.2}",
                info.pos[0], info.pos[1], info.pos[2]
            ),
            format!("Chunk: {} {}", info.chunk.0, info.chunk.1),
            format!(
                "Block: {} {} {}",
                block_xyz[0], block_xyz[1], block_xyz[2]
            ),
            format!(
                "Facing: {} ({:.1}°, {:.1}°)",
                info.cardinal,
                info.yaw_deg,
                info.pitch_deg
            ),
            format!("Biome: {}", info.biome_label),
            format!(
                "Targeted Block: {}",
                info.target.as_deref().unwrap_or("—")
            ),
            format!("Seed: {}", info.seed),
            format!("Time: {}", info.time_label),
            format!("Mode: {}", info.mode_label),
        ];
        if !info.difficulty_label.is_empty() {
            lines.push(format!("Difficulty: {}", info.difficulty_label));
        }
        lines.push(format!(
            "Light (sky/block): {} / {}",
            info.light_sky, info.light_block
        ));
        lines.push(format!(
            "Chunks (loaded/meshed): {} / {}",
            info.chunks_loaded, info.chunks_meshed
        ));

        let font = egui::FontId::proportional(13.0);
        let galleys: Vec<_> = lines
            .iter()
            .map(|line| painter.layout_no_wrap(line.clone(), font.clone(), Color32::WHITE))
            .collect();
        let pad = Vec2::new(8.0, 8.0);
        let line_h = 16.0;
        let graph_h = 40.0;
        let graph_gap = 6.0;
        let text_w = galleys
            .iter()
            .map(|g| g.size().x)
            .fold(0.0f32, f32::max)
            .max(170.0);
        let col_w = text_w + pad.x * 2.0;
        let col_h = pad.y * 2.0 + galleys.len() as f32 * line_h + graph_gap + graph_h;
        let origin = Pos2::new(screen.left() + 10.0, screen.top() + 10.0);
        let panel = Rect::from_min_size(origin, Vec2::new(col_w, col_h));
        painter.rect_filled(
            panel,
            egui::CornerRadius::ZERO,
            Color32::from_black_alpha(170),
        );

        let text_origin = origin + pad;
        for (i, galley) in galleys.iter().enumerate() {
            let pos = Pos2::new(text_origin.x, text_origin.y + i as f32 * line_h);
            painter.galley(pos + Vec2::new(1.0, 1.0), (*galley).clone(), Color32::BLACK);
            painter.galley(pos, (*galley).clone(), Color32::WHITE);
        }

        // Frametime minigraph: last ~120 samples, older left, baseline
        // scaled to the worst sample (at least one 60 fps frame).
        let graph = Rect::from_min_size(
            Pos2::new(
                text_origin.x,
                text_origin.y + galleys.len() as f32 * line_h + graph_gap,
            ),
            Vec2::new(col_w - pad.x * 2.0, graph_h),
        );
        painter.rect_stroke(
            graph,
            egui::CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_white_alpha(90)),
            egui::StrokeKind::Inside,
        );
        let samples = &info.frame_times_ms;
        if samples.len() >= 2 {
            let max_ms = samples
                .iter()
                .copied()
                .fold(16.7f32, f32::max)
                .max(16.7);
            let y_for = |ms: f32| {
                let frac = (ms / max_ms).clamp(0.0, 1.0);
                graph.bottom() - frac * graph.height()
            };
            // 16.7 ms (60 fps) reference line when the scale exceeds it.
            if max_ms > 16.7 {
                painter.line_segment(
                    [
                        Pos2::new(graph.left(), y_for(16.7)),
                        Pos2::new(graph.right(), y_for(16.7)),
                    ],
                    Stroke::new(1.0, Color32::from_white_alpha(70)),
                );
            }
            let stroke = Stroke::new(1.0, Color32::from_rgb(90, 230, 90));
            let step_x = graph.width() / (samples.len() - 1) as f32;
            for (i, pair) in samples.windows(2).enumerate() {
                let x0 = graph.left() + i as f32 * step_x;
                painter.line_segment(
                    [
                        Pos2::new(x0, y_for(pair[0])),
                        Pos2::new(x0 + step_x, y_for(pair[1])),
                    ],
                    stroke,
                );
            }
        }
    }

    /// XP bar + level number above the hotbar. The pack sprite pair wins
    /// when present (progress fill clipped by UV fraction); otherwise the
    /// procedural dark track with the bright green fill. The level number
    /// is the classic centred-above layout in vanilla's yellow-green with
    /// a 1 px dark shadow, drawn only from level 1 up (vanilla hides it at
    /// 0).
    fn paint_xp_bar(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        level: u32,
        progress: f32,
        full_uv: Rect,
    ) {
        let frac = progress.clamp(0.0, 1.0);
        match &self.hud_sprites.xp_bar {
            Some(xp) => {
                painter.image(xp.background.id(), rect, full_uv, Color32::WHITE);
                if frac > 0.0 {
                    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(frac, 1.0));
                    painter.image(xp.progress.id(), rect, uv, Color32::WHITE);
                }
            }
            None => draw_xp_bar(painter, rect, frac),
        }
        if level > 0 {
            let font = egui::FontId::proportional((rect.height() * 1.6).clamp(9.0, 20.0));
            let pos = Pos2::new(rect.center().x, rect.top() - 1.0);
            let text = level.to_string();
            painter.text(
                pos + Vec2::new(1.0, 1.0),
                Align2::CENTER_BOTTOM,
                text.clone(),
                font.clone(),
                Color32::BLACK,
            );
            painter.text(
                pos,
                Align2::CENTER_BOTTOM,
                text,
                font,
                Color32::from_rgb(128, 255, 32),
            );
        }
    }

    /// HUD overlay for the playing screen (no menu open): sprite groups
    /// from the pack when present, with the previous procedural/3D paths
    /// as per-group fallback. The 3D pass still draws the hotbar/crosshair
    /// when no hotbar sprite is present (main suppresses it otherwise).
    fn paint_hud(&self, ctx: &Context, state: &MenuUiState) {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.screen_rect();
        let full_uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        let center = screen.center();

        // F1 (vanilla): the HUD body disappears, the F3 debug overlay does
        // not. The autosave toast is HUD chrome and hides with the body.
        if self.hud_hidden {
            self.paint_debug_overlay(&painter, screen, state.options.lang);
            return;
        }

        // Hotbar frame geometry: the 3D hotbar occupies clip x -0.45..0.45
        // (9 slots x 0.1), i.e. 45% of the screen width centered, with its
        // bottom edge at the screen bottom. The 182x22 sprite keeps that
        // target width and its own aspect.
        let frame_w = screen.width() * 0.45;
        let frame_scale = frame_w / 182.0;
        let hotbar_rect = self.hud_sprites.hotbar.as_ref().map(|_| {
            let h = frame_w * 22.0 / 182.0;
            Rect::from_min_size(
                Pos2::new(center.x - frame_w * 0.5, screen.bottom() - h),
                Vec2::new(frame_w, h),
            )
        });
        // Anchor for the heart/food rows in BOTH modes: the sprite frame
        // when present, otherwise the procedural 3D hotbar rect (same 45%
        // width centered at the base; its top edge is the bottom 9% of
        // the screen, clip y -1..-0.82 in render.rs).
        let anchor_rect = hud_anchor_rect(screen, hotbar_rect);

        // Crosshair: pack sprite (15 logical px x frame scale) centered;
        // otherwise, when the hotbar sprite suppresses the 3D HUD pass in
        // main, two thin procedural rects (mirroring the 3D geometry:
        // clip +-0.02 length, +-0.0025 thickness). With no hotbar sprite
        // the 3D pass draws the crosshair itself.
        if let Some(crosshair) = &self.hud_sprites.crosshair {
            let size = (15.0 * frame_scale).max(1.0);
            let rect = Rect::from_center_size(center, Vec2::splat(size));
            painter.image(crosshair.id(), rect, full_uv, Color32::WHITE);
        } else if hotbar_rect.is_some() {
            let h_rect = Rect::from_center_size(
                center,
                Vec2::new(screen.width() * 0.02, screen.height() * 0.0025),
            );
            let v_rect = Rect::from_center_size(
                center,
                Vec2::new(screen.width() * 0.0025, screen.height() * 0.02),
            );
            painter.rect_filled(h_rect, egui::CornerRadius::ZERO, Color32::WHITE);
            painter.rect_filled(v_rect, egui::CornerRadius::ZERO, Color32::WHITE);
        }

        // Attack indicator (vanilla, survival only): while attack
        // strength charges, a 16x4 bar fills below the crosshair; at
        // full charge the 16x16 full sprite marks the crosshair.
        if !state.creative {
            let progress = state.attack_progress.clamp(0.0, 1.0);
            let u = frame_scale.max(0.1);
            match &self.hud_sprites.attack_indicator {
                Some([background, progress_tex, full]) => {
                    if progress >= 1.0 && state.attack_target_living {
                        let rect = Rect::from_center_size(center, Vec2::splat(16.0 * u));
                        painter.image(full.id(), rect, full_uv, Color32::WHITE);
                    } else {
                        let bar = Rect::from_min_size(
                            Pos2::new(center.x - 8.0 * u, center.y + 8.0 * u),
                            Vec2::new(16.0 * u, 4.0 * u),
                        );
                        painter.image(background.id(), bar, full_uv, Color32::WHITE);
                        if progress > 0.0 {
                            let fill = Rect::from_min_size(
                                bar.min,
                                Vec2::new(bar.width() * progress, bar.height()),
                            );
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(progress, 1.0));
                            painter.image(progress_tex.id(), fill, uv, Color32::WHITE);
                        }
                    }
                }
                None => {
                    if progress < 1.0 {
                        let bar = Rect::from_min_size(
                            Pos2::new(center.x - 8.0 * u, center.y + 8.0 * u),
                            Vec2::new(16.0 * u, 4.0 * u),
                        );
                        painter.rect_filled(bar, egui::CornerRadius::ZERO, Color32::from_black_alpha(160));
                        if progress > 0.0 {
                            let fill = Rect::from_min_size(
                                bar.min,
                                Vec2::new(bar.width() * progress, bar.height()),
                            );
                            painter.rect_filled(fill, egui::CornerRadius::ZERO, Color32::from_rgb(255, 255, 255));
                        }
                    }
                }
            }
        }

        if !state.creative {
            let (icon, _) = hud_icon_metrics(anchor_rect);
            // Vertical stack above the hotbar: XP bar directly on top of
            // the hotbar anchor, then the hearts/food row one frame px
            // above the bar. Vanilla geometry: 9x9 icons on an 8 px
            // stride, hearts starting at the hotbar's left edge and food
            // mirrored from its right edge.
            let xp_rect = xp_bar_rect(anchor_rect);
            self.paint_xp_bar(&painter, xp_rect, state.xp_level, state.xp_progress, full_uv);
            let row_y = hud_row_center_y(anchor_rect);

            let health_units = (state.health.ceil() as i32).clamp(0, 20);
            for i in 0..10usize {
                let icon_center = heart_icon_center(anchor_rect, row_y, i);
                let level = half_level(health_units, i as i32);
                match &self.hud_sprites.hearts {
                    Some([container, full, half]) => {
                        let rect = Rect::from_center_size(icon_center, Vec2::splat(icon));
                        painter.image(container.id(), rect, full_uv, Color32::WHITE);
                        match level {
                            2 => {
                                painter.image(full.id(), rect, full_uv, Color32::WHITE);
                            }
                            1 => {
                                painter.image(half.id(), rect, full_uv, Color32::WHITE);
                            }
                            _ => {}
                        }
                    }
                    None => draw_heart(&painter, icon_center, icon, level),
                }
            }

            // Food fills right-to-left from the hotbar's right edge
            // (vanilla): index 0 is the rightmost icon, so the first eaten
            // half-drumstick disappears first.
            let food_units = state.food.clamp(0, 20);
            for i in 0..10usize {
                let icon_center = food_icon_center(anchor_rect, row_y, i);
                let level = half_level(food_units, i as i32);
                match &self.hud_sprites.food {
                    // `[empty, half, full]`: empty is the base layer.
                    Some([empty, half, full]) => {
                        let rect = Rect::from_center_size(icon_center, Vec2::splat(icon));
                        painter.image(empty.id(), rect, full_uv, Color32::WHITE);
                        match level {
                            2 => {
                                painter.image(full.id(), rect, full_uv, Color32::WHITE);
                            }
                            1 => {
                                painter.image(half.id(), rect, full_uv, Color32::WHITE);
                            }
                            _ => {}
                        }
                    }
                    None => draw_hunger(&painter, icon_center, icon, level),
                }
            }

            // Air-bubble row (vanilla): only while air is below max,
            // one 9x9 row above the hunger icons, filled right-to-left
            // like food. Pack sprites win; pale rings are the fallback.
            if state.air_supply < HUD_MAX_AIR {
                let air_center_y = row_y - icon - anchor_rect.width() / 182.0;
                for i in 0..10usize {
                    let bubble = air_bubble(state.air_supply, i);
                    let center = food_icon_center(anchor_rect, air_center_y, i);
                    match &self.hud_sprites.air {
                        Some([full, empty, bursting]) => {
                            let tex = match bubble {
                                AirBubble::Full => full,
                                AirBubble::Empty => empty,
                                AirBubble::Bursting => bursting,
                            };
                            let rect = Rect::from_center_size(center, Vec2::splat(icon));
                            painter.image(tex.id(), rect, full_uv, Color32::WHITE);
                        }
                        None => {
                            let (fill, ring) = match bubble {
                                AirBubble::Full => (Color32::from_rgb(170, 220, 255), Color32::from_rgb(230, 245, 255)),
                                AirBubble::Empty => (Color32::from_black_alpha(40), Color32::from_gray(120)),
                                AirBubble::Bursting => (Color32::from_rgb(255, 220, 170), Color32::from_rgb(255, 240, 210)),
                            };
                            painter.circle_filled(center, icon * 0.32, fill);
                            painter.circle_stroke(center, icon * 0.42, Stroke::new(1.0, ring));
                        }
                    }
                }
            }
        }

        // Hotbar sprite: frame, slot icons from the atlas on top, then the
        // selection frame over the selected slot. The 182x22 vanilla sprite
        // is 9 slots of 20x20 at (1, 1) with a 16x16 item at +2,+2 and a
        // 24x24 selection frame around the slot.
        if let (Some(hotbar), Some(frame)) = (&self.hud_sprites.hotbar, hotbar_rect) {
            painter.image(hotbar.background.id(), frame, full_uv, Color32::WHITE);
            let selected = state.inventory.selected.min(8);
            for i in 0..9 {
                let (slot_rect, icon_rect) = hotbar_slot_rects(frame, i);
                if let Some(stack) = state.inventory.slots[i] {
                    // Block items paint as the 3D model icon; everything
                    // else keeps its flat atlas sprite (paint_item_icon).
                    paint_item_icon(
                        &painter,
                        self.atlas_texture.id(),
                        icon_rect,
                        stack,
                        &self.block_models,
                    );
                    if stack.item.is_tool() {
                        paint_durability_bar(&painter, icon_rect, stack);
                    } else if stack.count > 1 {
                        let pos = item_count_pos(icon_rect);
                        let font =
                            egui::FontId::proportional((icon_rect.height() * 0.5).clamp(7.0, 24.0));
                        painter.text(
                            pos + Vec2::new(1.0, 1.0),
                            Align2::RIGHT_BOTTOM,
                            stack.count.to_string(),
                            font.clone(),
                            Color32::BLACK,
                        );
                        painter.text(
                            pos,
                            Align2::RIGHT_BOTTOM,
                            stack.count.to_string(),
                            font,
                            Color32::WHITE,
                        );
                    }
                }
                if i == selected {
                    painter.image(
                        hotbar.selection.id(),
                        slot_rect.expand(frame.width() / 182.0 * 2.0),
                        full_uv,
                        Color32::WHITE,
                    );
                }
            }
        }

        self.paint_debug_overlay(&painter, screen, state.options.lang);

        if state.show_autosave_toast && state.options.autosave_indicator {
            let text = t(state.options.lang, "Salvando mundo", "Saving world");
            let galley =
                painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
            let pad = Vec2::new(10.0, 6.0);
            let rect = Rect::from_min_size(
                Pos2::new(
                    screen.right() - galley.size().x - pad.x * 2.0 - 10.0,
                    screen.top() + 10.0,
                ),
                galley.size() + pad * 2.0,
            );
            painter.rect_filled(rect, egui::CornerRadius::same(6), Color32::from_black_alpha(180));
            painter.galley(rect.min + pad, galley, Color32::WHITE);
        }
    }

    fn show_screen(&mut self, ctx: &Context, screen: Screen, state: &MenuUiState) -> MenuAction {
        // Full-screen classic layouts painted straight over the screen
        // (dirt background, no centered window): Loading, Title without
        // options, Select World and Create World.
        match screen {
            Screen::Boot => return self.show_boot_screen(ctx, state),
            Screen::Loading => return self.show_loading_screen(ctx, state),
            Screen::Title if !self.show_options => return self.show_title_screen(ctx, state),
            Screen::SelectWorld => return self.show_select_world_screen(ctx, state),
            Screen::CreateWorld => return self.show_create_world_screen(ctx, state),
            Screen::Multiplayer => return self.show_multiplayer_screen(ctx, state),
            _ => {}
        }

        // Dim the 3D view behind the translucent central window.
        // Vanilla container screens (inventory/crafting/furnace) do
        // NOT dim the world; the death screen tints it red instead.
        if screen != Screen::Inventory {
            let dim = if screen == Screen::Dead {
                Color32::from_rgba_unmultiplied(140, 10, 10, 110)
            } else {
                Color32::from_black_alpha(110)
            };
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(dim))
                .show(ctx, |_ui| {});
        }

        let in_options = self.show_options && matches!(screen, Screen::Title | Screen::Paused);
        // Inventory/crafting-table is the centered container panel itself
        // (pack texture or procedural light-gray panel), not a dark
        // framed window: no min/max width forcing, no frame padding.
        let is_inventory_panel = screen == Screen::Inventory && !in_options;
        let (min_w, max_w) = if in_options {
            (380.0, 420.0)
        } else {
            match screen {
                Screen::Inventory => (500.0, 540.0),
                Screen::SelectWorld => (470.0, 510.0),
                Screen::CreateWorld => (420.0, 460.0),
                _ => (320.0, 380.0),
            }
        };

        let mut action = MenuAction::None;
        egui::Window::new("menu-window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .auto_sized()
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            // No window box (vanilla): title + sprite buttons float over
            // the dimmed game behind (inventory keeps its own panel).
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if !is_inventory_panel {
                    ui.set_min_width(min_w);
                    ui.set_max_width(max_w);
                    ui.add_space(10.0);
                }
                if in_options {
                    action = self.show_options_ui(ui, state);
                } else {
                    action = match screen {
                        // Title without options is handled full-screen above.
                        Screen::Title => MenuAction::None,
                        // SelectWorld/CreateWorld are full-screen layouts
                        // handled before this centered window.
                        Screen::SelectWorld | Screen::CreateWorld => MenuAction::None,
                        Screen::Loading | Screen::Boot => MenuAction::None,
                        Screen::Multiplayer => MenuAction::None,
                        Screen::Paused => self.show_paused_ui(ui, state),
                        Screen::Inventory => self.show_inventory_ui(ui, ctx, state),
                        Screen::SignEditor => self.show_sign_editor(ui, state),
                        Screen::Dead => self.show_dead_ui(ui, state),
                    };
                }
            });
        action
    }

    /// Opens the sign editor on `pos` with the sign's current front text.
    pub fn open_sign_editor(&mut self, pos: (i32, i32, i32), lines: [String; 4]) {
        self.sign_edit_pos = Some(pos);
        self.sign_lines = lines;
        self.sign_line_active = 0;
    }

    /// Takes the editor target + text when the editor closes (None when
    /// it was already consumed or the editor was cancelled).
    pub fn take_sign_edit(&mut self) -> Option<((i32, i32, i32), [String; 4])> {
        let pos = self.sign_edit_pos.take()?;
        let lines = std::mem::take(&mut self.sign_lines);
        Some((pos, lines))
    }

    fn show_sign_editor(&mut self, ui: &mut egui::Ui, state: &MenuUiState) -> MenuAction {
        let lang = state.options.lang;
        let mut action = MenuAction::None;
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(t(lang, "Editar placa", "Edit Sign"))
                .size(18.0)
                .strong(),
        );
        ui.add_space(6.0);
        for i in 0..4 {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.sign_lines[i])
                    .hint_text(format!("{} {}", t(lang, "Linha", "Line"), i + 1))
                    .char_limit(15)
                    .desired_width(f32::INFINITY),
            );
            if resp.gained_focus() {
                self.sign_line_active = i;
            }
            if resp.lost_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                self.sign_line_active = (i + 1).min(3);
            }
            if i == self.sign_line_active && ui.memory(|m| m.focused().is_none()) {
                resp.request_focus();
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(t(lang, "Feito", "Done")).clicked() {
                action = MenuAction::CloseSignEditor;
            }
            if ui.button(t(lang, "Cancelar", "Cancel")).clicked() {
                action = MenuAction::CancelSignEditor;
            }
        });
        action
    }

    fn open_options(&mut self, return_screen: Screen, page: OptionsPage, state: &MenuUiState) {
        self.options_return = return_screen;
        self.options_page = page;
        self.show_options = true;
        self.opt = state.options.clone().clamped();
    }

    fn emit_options(&self) -> MenuAction {
        MenuAction::OptionsChanged(self.opt.clone().clamped())
    }

    /// Paints the vanilla menu dirt background over `rect`: the pack's
    /// `gui/menu_background.png` when the loader delivered it, else the
    /// atlas dirt tile (tile 2 = `block/dirt.png`). Tiles at 32 logical px
    /// (a 16px texture at GUI scale 2). The pack tile is painted untinted
    /// (its dimming is baked in), the atlas fallback is darkened to
    /// approximate it, and there is no extra black overlay (Java has none).
    fn paint_menu_dirt(&self, painter: &egui::Painter, rect: Rect) {
        let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let (tex_id, uv, tint) = if let Some(bg) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.background.as_ref())
        {
            (bg.id(), full_uv, Color32::WHITE)
        } else {
            let (u0, v0, u1, v1) = atlas_uv(2);
            (
                self.atlas_texture.id(),
                Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1)),
                Color32::from_gray(150),
            )
        };
        const TILE: f32 = 32.0;
        let (cols, rows) = dirt_tile_count(rect, TILE);
        let clipped = painter.with_clip_rect(rect);
        for row in 0..rows {
            for col in 0..cols {
                let tile_rect = Rect::from_min_size(
                    Pos2::new(
                        rect.left() + col as f32 * TILE,
                        rect.top() + row as f32 * TILE,
                    ),
                    Vec2::splat(TILE),
                );
                clipped.image(tex_id, tile_rect, uv, tint);
            }
        }
    }

    /// Paints the widget-list backdrop (world list): the pack's
    /// `gui/menu_list_background.png` when delivered, else a translucent
    /// black fill.
    fn paint_menu_list_background(&self, painter: &egui::Painter, rect: Rect) {
        if let Some(bg) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.list_background.as_ref())
        {
            // Vanilla tiles the 16px list tile (32 logical px) instead
            // of stretching one tile over the whole list rect.
            let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            const TILE: f32 = 32.0;
            let (cols, rows) = dirt_tile_count(rect, TILE);
            let clipped = painter.with_clip_rect(rect);
            for row in 0..rows {
                for col in 0..cols {
                    let tile_rect = Rect::from_min_size(
                        Pos2::new(rect.left() + col as f32 * TILE, rect.top() + row as f32 * TILE),
                        Vec2::splat(TILE),
                    );
                    clipped.image(bg.id(), tile_rect, full_uv, Color32::WHITE);
                }
            }
        } else {
            painter.rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_black_alpha(120));
        }
    }

    /// Boot splash (v0.31): solid rust-orange field, centered white
    /// VOXEL wordmark (`voxel_mojang_branco.png` beside the exe, when
    /// present), thin white progress bar — the Java loading-overlay
    /// composition (`state.loading.0` = percent 0..=100 from boot stages).
    fn show_boot_screen(&mut self, ctx: &Context, state: &MenuUiState) -> MenuAction {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scr = ctx.screen_rect();
                let painter = ui.painter();
                painter.rect_filled(
                    scr,
                    egui::CornerRadius::ZERO,
                    Color32::from_rgb(198, 88, 38),
                );
                let center = scr.center();
                let logo_y = scr.top() + scr.height() * 0.40;
                if let Some(logo) = &self.boot_logo {
                    painter.image(
                        logo.id(),
                        Self::boot_logo_rect(scr, logo.size_vec2()),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    let font = egui::FontId::proportional(scr.height() * 0.055);
                    painter.text(
                        Pos2::new(center.x, logo_y),
                        Align2::CENTER_CENTER,
                        "VOXEL SKELETON",
                        font,
                        Color32::WHITE,
                    );
                }
                let progress = state
                    .loading
                    .as_ref()
                    .map(|(p, _)| *p as f32 / 100.0)
                    .unwrap_or(0.05)
                    .clamp(0.0, 1.0);
                // Vanilla Mojang loading bar (operator reference): a
                // thin white outline track low on the splash, white
                // fill from the left, no percent text. Width ~52% of
                // the screen, height ~1.6% (clamped), centered at 80%
                // of the screen height.
                let bar_w = (scr.width() * 0.52).min(720.0);
                let bar_h = (scr.height() * 0.016).clamp(5.0, 9.0);
                let bar_min = Pos2::new(
                    center.x - bar_w * 0.5,
                    scr.top() + scr.height() * 0.80 - bar_h * 0.5,
                );
                let bar_rect = Rect::from_min_size(bar_min, Vec2::new(bar_w, bar_h));
                painter.rect_stroke(
                    bar_rect,
                    egui::CornerRadius::ZERO,
                    Stroke::new(1.5, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
                let fill_w = (bar_w - 3.0) * progress;
                if fill_w > 0.0 {
                    painter.rect_filled(
                        Rect::from_min_size(
                            bar_min + Vec2::new(1.5, 1.5),
                            Vec2::new(fill_w, bar_h - 3.0),
                        ),
                        egui::CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                }
            });
        MenuAction::None
    }

    /// Splash wordmark rect: 44% of screen width (max 640 px), centered
    /// on the splash axis 40% down the screen. Shared by the opaque
    /// boot screen and the fade-out overlay so the logo does not jump
    /// when the fade starts.
    fn boot_logo_rect(scr: Rect, img: Vec2) -> Rect {
        let w = (scr.width() * 0.44).min(640.0);
        let h = if img.x > 0.0 {
            w * img.y / img.x
        } else {
            scr.height() * 0.30
        };
        let center = scr.center();
        let logo_y = scr.top() + scr.height() * 0.40;
        Rect::from_min_size(
            Pos2::new(center.x - w * 0.5, logo_y - h * 0.5),
            Vec2::new(w, h),
        )
    }

    /// Boot fade-out overlay (v0.35): the rust splash colour (and the
    /// wordmark, when present) painted on the foreground layer at
    /// `alpha` over the title screen — the vanilla `LoadingOverlay`
    /// fade-out, which blends the whole overlay (logo included) with
    /// `replaceAlpha` over the revealed scene.
    fn paint_boot_fade(&self, ctx: &Context, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 0 {
            return;
        }
        let scr = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("boot_fade"),
        ));
        painter.rect_filled(
            scr,
            egui::CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(198, 88, 38, a),
        );
        if let Some(logo) = &self.boot_logo {
            painter.image(
                logo.id(),
                Self::boot_logo_rect(scr, logo.size_vec2()),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, a),
            );
        }
    }

    fn show_loading_screen(&mut self, ctx: &Context, state: &MenuUiState) -> MenuAction {
        let lang = self.effective_lang(state);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scr = ctx.screen_rect();
                self.paint_menu_dirt(ui.painter(), scr);
                // Vanilla has no bar and no percent on this screen: one
                // centered status line only (multiplayer.downloadingTerrain).
                let s = menu_ui_scale(scr);
                let text = t(lang, "Carregando terreno...", "Loading terrain...");
                let font = egui::FontId::proportional(20.0 * s);
                let pos = Pos2::new(scr.center().x, scr.top() + scr.height() * 0.35);
                let painter = ui.painter();
                painter.text(
                    pos + Vec2::new(2.0, 2.0),
                    Align2::CENTER_CENTER,
                    text,
                    font.clone(),
                    Color32::BLACK,
                );
                painter.text(
                    pos,
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    Color32::WHITE,
                );
                // Thick progress bar + percent/stage under the status
                // line (operator call: the bare text line read as an
                // empty screen). Progress comes from the streaming
                // state (`state.loading`); absent = indeterminate look
                // with an empty track.
                let (pct, stage) = state
                    .loading
                    .as_ref()
                    .map(|(p, s)| (*p, s.as_str()))
                    .unwrap_or((0, ""));
                let progress = pct as f32 / 100.0;
                let bar_w = (scr.width() * 0.62).min(900.0);
                let bar_h = (scr.height() * 0.055).clamp(26.0, 44.0);
                let bar_min = Pos2::new(
                    scr.center().x - bar_w * 0.5,
                    pos.y + (scr.height() * 0.10).max(52.0),
                );
                let bar_rect = Rect::from_min_size(bar_min, Vec2::new(bar_w, bar_h));
                // Dark backing so the white track reads on the dirt.
                painter.rect_filled(
                    bar_rect.expand(4.0),
                    egui::CornerRadius::ZERO,
                    Color32::from_black_alpha(120),
                );
                painter.rect_stroke(
                    bar_rect,
                    egui::CornerRadius::ZERO,
                    Stroke::new(3.0, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
                let fill_w = (bar_w - 6.0) * progress;
                if fill_w > 0.0 {
                    painter.rect_filled(
                        Rect::from_min_size(
                            bar_min + Vec2::new(3.0, 3.0),
                            Vec2::new(fill_w, bar_h - 6.0),
                        ),
                        egui::CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                }
                let label = if stage.is_empty() {
                    format!("{}%", pct)
                } else {
                    format!("{} {}%", stage, pct)
                };
                let small_font =
                    egui::FontId::proportional((scr.height() * 0.028).clamp(13.0, 20.0));
                let label_pos = Pos2::new(scr.center().x, bar_rect.bottom() + 20.0);
                painter.text(
                    label_pos + Vec2::new(2.0, 2.0),
                    Align2::CENTER_CENTER,
                    &label,
                    small_font.clone(),
                    Color32::BLACK,
                );
                painter.text(
                    label_pos,
                    Align2::CENTER_CENTER,
                    &label,
                    small_font,
                    Color32::WHITE,
                );
            });
        MenuAction::None
    }

    fn show_title_screen(&mut self, ctx: &Context, state: &MenuUiState) -> MenuAction {
        let mut action = MenuAction::None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                action = self.show_title_content(ui, ctx, state);
            });
        action
    }

    /// Vanilla title screen (`gsd`): logo + edition badge + splash over the
    /// panorama backdrop, the three 200x20 main buttons, the
    /// Options/Quit row with the language/accessibility square buttons,
    /// and the version/credits captions. Every position is vanilla GUI
    /// geometry scaled by the GUI scale for the current window.
    fn show_title_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Context,
        state: &MenuUiState,
    ) -> MenuAction {
        let lang = self.effective_lang(state);
        let scr = ctx.screen_rect();
        let g = gui_points_per_px(state.options.gui_scale, scr.size());
        let gui_size = Vec2::new(scr.width() / g, scr.height() / g);
        let lay = title_layout(gui_size);
        let to_pts = |r: Rect| Rect::from_min_size(scr.min + r.min.to_vec2() * g, r.size() * g);
        let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let painter = ui.painter().clone();
        let font8 = egui::FontId::proportional(10.0 * g);
        let mut action = MenuAction::None;

        // Panorama vignette: vanilla blits `panorama_overlay` over the
        // panorama before any widget.
        if let Some(overlay) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.panorama_overlay.as_ref())
        {
            painter.image(overlay.id(), scr, full_uv, Color32::WHITE);
        }

        // Logo (256x44) + edition badge (128x14), both from the pack.
        let logo_rect = to_pts(lay.logo);
        if let Some(tex) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.title_logo.as_ref())
        {
            painter.image(tex.id(), logo_rect, full_uv, Color32::WHITE);
        } else {
            let font = egui::FontId::proportional(34.0 * g);
            painter.text(
                logo_rect.center() + Vec2::new(2.0, 2.0),
                Align2::CENTER_CENTER,
                "VOXEL SKELETON",
                font.clone(),
                Color32::BLACK,
            );
            painter.text(
                logo_rect.center(),
                Align2::CENTER_CENTER,
                "VOXEL SKELETON",
                font,
                Color32::WHITE,
            );
        }
        if let Some(tex) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.title_edition.as_ref())
        {
            painter.image(tex.id(), to_pts(lay.edition), full_uv, Color32::WHITE);
        }

        // Splash: rotated -20 deg at (w/2+123, 69), pulsing scale.
        let time = ctx.input(|i| i.time);
        let splash = self.splash_line(lang, self.splash_index);
        draw_splash(
            &painter,
            scr.min + lay.splash_anchor.to_vec2() * g,
            &splash,
            time,
            g,
        );

        let base_id = ui.id();
        if self
            .title_button(
                ui,
                base_id.with("title-singleplayer"),
                to_pts(lay.singleplayer),
                &self.tr(lang, "menu.singleplayer", "Um jogador", "Singleplayer"),
                true,
                g,
            )
            .clicked()
        {
            self.goto(Screen::SelectWorld);
        }
        if self
            .title_button(
                ui,
                base_id.with("title-multiplayer"),
                to_pts(lay.multiplayer),
                &self.tr(lang, "menu.multiplayer", "Multijogador", "Multiplayer"),
                true,
                g,
            )
            .clicked()
        {
            self.goto(Screen::Multiplayer);
        }
        // Realms has no backend here: drawn disabled with a tooltip,
        // like Java's title when online services are unavailable.
        self.title_button(
            ui,
            base_id.with("title-realms"),
            to_pts(lay.realms),
            &self.tr(lang, "menu.online", "Minecraft Realms", "Minecraft Realms"),
            false,
            g,
        )
        .on_hover_text(self.tr(
            lang,
            "realms.unavailable",
            "Minecraft Realms não está disponível nesta versão",
            "Minecraft Realms is not available in this version",
        ));

        // Options/Quit row with the square language/accessibility icons.
        let lang_rect = to_pts(lay.language);
        let lang_resp = self.title_button(ui, base_id.with("title-lang"), lang_rect, "", true, g);
        if let Some(icon) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.language_icon.as_ref())
        {
            painter.image(
                icon.id(),
                Rect::from_center_size(lang_rect.center(), Vec2::splat(15.0 * g)),
                full_uv,
                Color32::WHITE,
            );
        }
        if lang_resp
            .on_hover_text(self.tr(lang, "options.language", "Idioma...", "Language..."))
            .clicked()
        {
            self.open_options(Screen::Title, OptionsPage::Language, state);
        }
        if self
            .title_button(
                ui,
                base_id.with("title-options"),
                to_pts(lay.options),
                &self.tr(lang, "menu.options", "Opções...", "Options..."),
                true,
                g,
            )
            .clicked()
        {
            self.open_options(Screen::Title, OptionsPage::Main, state);
        }
        if self
            .title_button(
                ui,
                base_id.with("title-quit"),
                to_pts(lay.quit),
                &self.tr(lang, "menu.quit", "Sair do jogo", "Quit Game"),
                true,
                g,
            )
            .clicked()
        {
            action = MenuAction::Quit;
        }
        let access_rect = to_pts(lay.accessibility);
        let access_resp = self.title_button(
            ui,
            base_id.with("title-accessibility"),
            access_rect,
            "",
            true,
            g,
        );
        if let Some(icon) = self
            .gui_buttons
            .as_ref()
            .and_then(|b| b.accessibility_icon.as_ref())
        {
            painter.image(
                icon.id(),
                Rect::from_center_size(access_rect.center(), Vec2::splat(15.0 * g)),
                full_uv,
                Color32::WHITE,
            );
        }
        if access_resp
            .on_hover_text(self.tr(
                lang,
                "options.accessibility",
                "Acessibilidade...",
                "Accessibility Settings...",
            ))
            .clicked()
        {
            self.open_options(Screen::Title, OptionsPage::Accessibility, state);
        }

        // Version bottom-left (vanilla: "Minecraft " + version) and the
        // credits button bottom-right, both 8 px shadowed text.
        let version = "Minecraft 1.21.11";
        let version_pos = scr.min + Vec2::new(2.0, gui_size.y - 10.0) * g;
        painter.text(
            version_pos + Vec2::splat(g),
            Align2::LEFT_TOP,
            version,
            font8.clone(),
            Color32::BLACK,
        );
        painter.text(
            version_pos,
            Align2::LEFT_TOP,
            version,
            font8.clone(),
            Color32::WHITE,
        );
        let credits = self.tr(
            lang,
            "title.credits",
            "Direitos autorais da Mojang AB. Não distribua!",
            "Copyright Mojang AB. Do not distribute!",
        );
        let credits_galley =
            painter.layout_no_wrap(credits.clone(), font8.clone(), Color32::WHITE);
        let credits_w = credits_galley.size().x / g;
        let credits_rect = to_pts(Rect::from_min_size(
            Pos2::new(gui_size.x - credits_w - 2.0, gui_size.y - 10.0),
            Vec2::new(credits_w, 10.0),
        ));
        let credits_resp = ui.interact(
            credits_rect,
            base_id.with("title-credits"),
            egui::Sense::click(),
        );
        painter.text(
            credits_rect.min + Vec2::splat(g),
            Align2::LEFT_TOP,
            &credits,
            font8.clone(),
            Color32::BLACK,
        );
        painter.text(
            credits_rect.min,
            Align2::LEFT_TOP,
            &credits,
            font8,
            Color32::WHITE,
        );
        if credits_resp.clicked() {
            self.open_options(Screen::Title, OptionsPage::Credits, state);
        }
        action
    }

    /// Splash for the current language: the pack's `texts/splashes.txt`
    /// when present, else the built-in PT/EN lists at `index`.
    fn splash_line(&self, lang: Lang, index: usize) -> String {
        if !self.splashes.is_empty() {
            return self.splashes[index % self.splashes.len()].clone();
        }
        splash_text(lang, index).to_string()
    }

    /// Pack language string for `key` (`lang/en_us.json` /
    /// `lang/pt_br.json` from the active packs), else the built-in pair.
    fn tr(&self, lang: Lang, key: &str, pt: &str, en: &str) -> String {
        let map = match lang {
            Lang::Pt => &self.lang_pt,
            Lang::En => &self.lang_en,
        };
        map.get(key)
            .cloned()
            .unwrap_or_else(|| match lang {
                Lang::Pt => pt,
                Lang::En => en,
            }
            .to_string())
    }

    /// Full-screen Select World (vanilla layout): dirt background, centred
    /// title, search field, world list (icon + name + date + mode rows) and
    /// the button grid Play Selected World / Create New World+Edit /
    /// Delete+Re-Create / Back. Rename and delete stay as modal overlays.
    fn show_select_world_screen(
        &mut self,
        ctx: &Context,
        state: &MenuUiState,
    ) -> MenuAction {
        let lang = self.effective_lang(state);
        let mut action = MenuAction::None;
        let layout = select_world_layout(ctx.screen_rect());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scr = ctx.screen_rect();
                let s = menu_ui_scale(scr);
                self.paint_menu_dirt(ui.painter(), scr);

                let painter = ui.painter();
                let title = t(lang, "Selecionar mundo", "Select World");
                let title_font = egui::FontId::proportional(20.0 * s);
                painter.text(
                    layout.title_center + Vec2::new(2.0, 2.0),
                    Align2::CENTER_CENTER,
                    title,
                    title_font.clone(),
                    Color32::BLACK,
                );
                painter.text(
                    layout.title_center,
                    Align2::CENTER_CENTER,
                    title,
                    title_font,
                    Color32::WHITE,
                );

                ui.put(
                    layout.search,
                    egui::TextEdit::singleline(&mut self.search_text)
                        .hint_text(t(lang, "buscar mundos", "search for worlds"))
                        .desired_width(layout.search.width()),
                );

                let query = self.search_text.trim().to_lowercase();
                let matches_world = |w: &WorldSummary| {
                    query.is_empty()
                        || w.name.to_lowercase().contains(&query)
                        || folder_name(&w.dir).to_lowercase().contains(&query)
                };

                self.paint_menu_list_background(ui.painter(), layout.list);
                let inner = layout.list.shrink(2.0 * s);
                let tex_id = self.atlas_texture.id();
                let (gu0, gv0, gu1, gv1) = atlas_uv(Block::Grass.tile(Face::North));
                let grass_uv = Rect::from_min_max(Pos2::new(gu0, gv0), Pos2::new(gu1, gv1));
                let mut clicked_dir: Option<PathBuf> = None;
                let mut double_dir: Option<PathBuf> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(inner.height())
                        .show(ui, |ui| {
                            let mut any = false;
                            let row_h = 48.0 * s;
                            for world in &state.worlds {
                                if !matches_world(world) {
                                    continue;
                                }
                                any = true;
                                let width = ui.available_width();
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(width, row_h),
                                    egui::Sense::click(),
                                );
                                let is_selected =
                                    self.selected_world.as_ref() == Some(&world.dir);
                                let row_painter = ui.painter();
                                if is_selected {
                                    row_painter.rect_filled(
                                        rect,
                                        egui::CornerRadius::ZERO,
                                        Color32::from_white_alpha(45),
                                    );
                                    row_painter.rect_stroke(
                                        rect,
                                        egui::CornerRadius::ZERO,
                                        Stroke::new(1.0_f32, Color32::WHITE),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if resp.hovered() {
                                    row_painter.rect_filled(
                                        rect,
                                        egui::CornerRadius::ZERO,
                                        Color32::from_white_alpha(22),
                                    );
                                }
                                let icon_rect = Rect::from_min_size(
                                    Pos2::new(rect.left() + 4.0 * s, rect.center().y - 16.0 * s),
                                    Vec2::splat(32.0 * s),
                                );
                                row_painter.image(
                                    tex_id,
                                    icon_rect,
                                    grass_uv,
                                    Color32::WHITE,
                                );
                                let text_x = icon_rect.right() + 6.0 * s;
                                let max_chars = (((rect.right() - text_x - 4.0 * s)
                                    / (7.0 * s))
                                    .max(4.0)) as usize;
                                row_painter.text(
                                    Pos2::new(text_x, rect.top() + 5.0 * s),
                                    Align2::LEFT_TOP,
                                    ellipsize(&world.name, max_chars),
                                    egui::FontId::proportional(14.0 * s),
                                    Color32::WHITE,
                                );
                                let date = world
                                    .modified
                                    .map(format_system_time)
                                    .unwrap_or_else(|| {
                                        t(lang, "data desconhecida", "unknown date")
                                            .to_string()
                                    });
                                row_painter.text(
                                    Pos2::new(text_x, rect.top() + 22.0 * s),
                                    Align2::LEFT_TOP,
                                    ellipsize(
                                        &format!("{} • {}", folder_name(&world.dir), date),
                                        max_chars,
                                    ),
                                    egui::FontId::proportional(11.0 * s),
                                    Color32::LIGHT_GRAY,
                                );
                                let mut mode_line = format!(
                                    "{} • {}",
                                    game_mode_label(lang, &world.game_mode),
                                    difficulty_label(lang, &world.difficulty)
                                );
                                if world.allow_cheats {
                                    mode_line.push_str(&format!(
                                        " • {}",
                                        t(lang, "Trapaças", "Cheats")
                                    ));
                                }
                                let old_version = world.version < 2;
                                if old_version {
                                    mode_line.push_str(&format!(
                                        " • {}",
                                        t(
                                            lang,
                                            "versão antiga — pode causar bugs",
                                            "old version — may cause bugs"
                                        )
                                    ));
                                }
                                row_painter.text(
                                    Pos2::new(text_x, rect.top() + 35.0 * s),
                                    Align2::LEFT_TOP,
                                    ellipsize(&mode_line, max_chars),
                                    egui::FontId::proportional(10.0 * s),
                                    if old_version {
                                        Color32::from_rgb(255, 220, 120)
                                    } else {
                                        Color32::GRAY
                                    },
                                );
                                if resp.double_clicked() {
                                    double_dir = Some(world.dir.clone());
                                } else if resp.clicked() {
                                    clicked_dir = Some(world.dir.clone());
                                }
                            }
                            if !any {
                                ui.add_space(4.0 * s);
                                ui.label(
                                    egui::RichText::new(t(
                                        lang,
                                        "Nenhum mundo encontrado.",
                                        "No worlds found.",
                                    ))
                                    .color(Color32::LIGHT_GRAY),
                                );
                            }
                        });
                });

                if let Some(dir) = double_dir {
                    // Double-click exits any in-progress rename, then plays.
                    self.rename_editing = false;
                    self.rename_target = None;
                    self.selected_world = Some(dir.clone());
                    if let Some(world) = state.worlds.iter().find(|w| w.dir == dir) {
                        self.current_difficulty = world.difficulty.clone();
                    }
                    action = MenuAction::LoadWorld(dir);
                } else if let Some(dir) = clicked_dir {
                    // While renaming, a click on another world must not
                    // switch the rename target (the captured target stays).
                    if !self.rename_editing {
                        self.selected_world = Some(dir);
                    }
                }

                let has_selection = match &self.selected_world {
                    Some(sel) => state.worlds.iter().any(|w| &w.dir == sel && matches_world(w)),
                    None => false,
                };
                let base_id = ui.id();
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("sw-play"),
                        layout.play,
                        t(lang, "Jogar no mundo selecionado", "Play Selected World"),
                        has_selection,
                    )
                    .clicked()
                {
                    if let Some(dir) = self.selected_world.clone() {
                        if let Some(world) = state.worlds.iter().find(|w| w.dir == dir) {
                            self.current_difficulty = world.difficulty.clone();
                        }
                        action = MenuAction::LoadWorld(dir);
                    }
                }
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("sw-create"),
                        layout.create,
                        t(lang, "Criar novo mundo", "Create New World"),
                        true,
                    )
                    .clicked()
                {
                    self.goto(Screen::CreateWorld);
                }
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("sw-edit"),
                        layout.edit,
                        t(lang, "Editar", "Edit"),
                        has_selection && !self.rename_editing,
                    )
                    .clicked()
                {
                    if let Some(sel) = self.selected_world.clone() {
                        self.rename_text = state
                            .worlds
                            .iter()
                            .find(|w| w.dir == sel)
                            .map(|w| w.name.clone())
                            .unwrap_or_else(|| folder_name(&sel));
                        self.rename_target = Some(sel);
                        self.rename_editing = true;
                    }
                }
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("sw-delete"),
                        layout.delete,
                        t(lang, "Apagar", "Delete"),
                        has_selection,
                    )
                    .clicked()
                {
                    self.delete_target = self.selected_world.clone();
                    self.delete_confirm = true;
                    self.rename_editing = false;
                    self.rename_target = None;
                }
                // No Re-Create flow exists yet (it needs a copy-world
                // action in main): the vanilla slot is kept, disabled.
                self.mc_button_at(
                    ui,
                    base_id.with("sw-recreate"),
                    layout.recreate,
                    t(lang, "Recriar", "Re-Create"),
                    false,
                )
                .on_hover_text(t(
                    lang,
                    "Ainda não implementado",
                    "Not implemented yet",
                ));
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("sw-back"),
                        layout.back,
                        t(lang, "Voltar", "Back"),
                        true,
                    )
                    .clicked()
                {
                    self.goto(Screen::Title);
                }
            });

        if self.delete_confirm {
            if self.delete_target.is_none() {
                self.delete_confirm = false;
            } else if let Some(delete_action) = self.show_delete_world_confirm(ctx, state, lang) {
                action = delete_action;
            }
        } else if self.rename_editing {
            if self.rename_target.is_none() {
                self.rename_editing = false;
            } else if let Some(rename_action) = self.show_rename_world_editor(ctx, lang) {
                action = rename_action;
            }
        }
        action
    }

    /// Modal delete confirmation over the world list (vanilla wording:
    /// `selectWorld.deleteQuestion` + `selectWorld.deleteWarning`).
    fn show_delete_world_confirm(
        &mut self,
        ctx: &Context,
        state: &MenuUiState,
        lang: Lang,
    ) -> Option<MenuAction> {
        let target = self.delete_target.clone()?;
        let name = state
            .worlds
            .iter()
            .find(|w| w.dir == target)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| folder_name(&target));
        let mut action = None;
        egui::Window::new("delete-world-confirm")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_black_alpha(235))
                    .corner_radius(egui::CornerRadius::same(0))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(
                    egui::RichText::new(t(lang, "Apagar mundo", "Delete World"))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.label(t(
                    lang,
                    "Deseja mesmo apagar esse mundo?",
                    "Are you sure you want to delete this world?",
                ));
                ui.label(format!(
                    "\"{name}\" {}",
                    t(
                        lang,
                        "será perdido para sempre! (É muito tempo!)",
                        "will be lost forever! (A long time!)"
                    )
                ));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if self
                        .mc_button_sized(
                            ui,
                            t(lang, "Apagar", "Delete"),
                            true,
                            Vec2::new(160.0, 26.0),
                        )
                        .clicked()
                    {
                        self.delete_confirm = false;
                        self.delete_target = None;
                        if self.selected_world.as_ref() == Some(&target) {
                            self.selected_world = None;
                        }
                        action = Some(MenuAction::DeleteWorld(target.clone()));
                    }
                    if self
                        .mc_button_sized(
                            ui,
                            t(lang, "Cancelar", "Cancel"),
                            true,
                            Vec2::new(160.0, 26.0),
                        )
                        .clicked()
                    {
                        self.delete_confirm = false;
                        self.delete_target = None;
                    }
                });
            });
        action
    }

    /// Inline rename editor (the existing Select World "Edit" path), as a
    /// modal so the full-screen list stays visible behind it.
    fn show_rename_world_editor(&mut self, ctx: &Context, lang: Lang) -> Option<MenuAction> {
        let target = self.rename_target.clone()?;
        let mut action = None;
        egui::Window::new("rename-world-editor")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_black_alpha(235))
                    .corner_radius(egui::CornerRadius::same(0))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(t(lang, "Renomear mundo:", "Rename world:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rename_text)
                        .desired_width(320.0),
                );
                let trimmed = self.rename_text.trim().to_string();
                let valid = !trimmed.is_empty()
                    && trimmed.chars().count() <= 64
                    && trimmed.chars().any(|c| c.is_alphanumeric());
                if !valid && !trimmed.is_empty() {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        t(
                            lang,
                            "O nome precisa de letras ou números",
                            "The name needs letters or numbers",
                        ),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if self
                        .mc_button_sized(
                            ui,
                            t(lang, "Salvar", "Save"),
                            valid,
                            Vec2::new(160.0, 26.0),
                        )
                        .clicked()
                    {
                        self.rename_editing = false;
                        self.rename_target = None;
                        action = Some(MenuAction::RenameWorld {
                            dir: target.clone(),
                            new_name: trimmed.clone(),
                        });
                    }
                    if self
                        .mc_button_sized(
                            ui,
                            t(lang, "Cancelar", "Cancel"),
                            true,
                            Vec2::new(160.0, 26.0),
                        )
                        .clicked()
                    {
                        self.rename_editing = false;
                        self.rename_target = None;
                    }
                });
            });
        action
    }

    /// Full-screen Create World (vanilla layout): dirt background, centred
    /// title, Jogo/Mundo/Mais tabs, the active tab's fields as full-width
    /// vanilla buttons, and Create New World + Cancel at the bottom. All
    /// prior behavior is kept (slug preview, seed parsing, cheats,
    /// mode/difficulty logic).
    fn show_multiplayer_screen(&mut self, ctx: &Context, state: &MenuUiState) -> MenuAction {
        let lang = self.effective_lang(state);
        let mut action = MenuAction::None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scr = ctx.screen_rect();
                let s = menu_ui_scale(scr);
                self.paint_menu_dirt(ui.painter(), scr);
                let painter = ui.painter().clone();
                ui.add_space(14.0 * s);
                self.mc_options_title(ui, t(lang, "Multijogador", "Play Multiplayer"));
                ui.add_space(10.0 * s);
                ui.vertical_centered(|ui| {
                    // Vanilla server list frame (dark inset + borders);
                    // rows are the LAN addresses added with Add Server.
                    let list_w = (420.0 * s).min(scr.width() - 32.0 * s);
                    let list_h = (scr.height() * 0.34).max(90.0 * s);
                    let (list_rect, _) = ui.allocate_exact_size(
                        Vec2::new(list_w, list_h),
                        egui::Sense::hover(),
                    );
                    self.paint_menu_list_background(&painter, list_rect);
                    painter.rect_stroke(
                        list_rect,
                        egui::CornerRadius::ZERO,
                        Stroke::new(1.0 * s, Color32::GRAY),
                        egui::StrokeKind::Inside,
                    );
                    // Rows: discovered LAN hosts first (real UDP scan),
                    // then manually added addresses. Click selects (and
                    // fills the address field); selected row highlights.
                    let mut rows: Vec<(String, String, String)> = state
                        .lan_servers
                        .iter()
                        .map(|(motd, addr)| (motd.clone(), addr.clone(), addr.clone()))
                        .collect();
                    for (motd, addr) in &state.java_servers {
                        rows.push((
                            motd.clone(),
                            t(lang, "Servidor LAN (Java)", "Java LAN server").to_string(),
                            addr.clone(),
                        ));
                    }
                    for server in &self.mp_servers {
                        rows.push((
                            server.rsplit('@').next().unwrap_or(server).to_string(),
                            t(lang, "Servidor LAN", "LAN server").to_string(),
                            server.clone(),
                        ));
                    }
                    let mut row_y = list_rect.top() + 6.0 * s;
                    for (idx, (title, sub, addr)) in rows.iter().enumerate() {
                        let row_rect = Rect::from_min_size(
                            Pos2::new(list_rect.left() + 4.0 * s, row_y),
                            Vec2::new(list_rect.width() - 8.0 * s, 32.0 * s),
                        );
                        let resp = ui.interact(
                            row_rect,
                            egui::Id::new(("mp-server-row", idx)),
                            egui::Sense::click(),
                        );
                        if self.mp_selected == Some(idx) {
                            painter.rect_filled(
                                row_rect,
                                egui::CornerRadius::ZERO,
                                Color32::from_white_alpha(38),
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(
                                row_rect,
                                egui::CornerRadius::ZERO,
                                Color32::from_white_alpha(18),
                            );
                        }
                        if resp.clicked() {
                            self.mp_selected = Some(idx);
                            self.mp_address = addr.clone();
                        }
                        painter.text(
                            Pos2::new(list_rect.left() + 10.0 * s, row_y + 8.0 * s),
                            Align2::LEFT_CENTER,
                            title,
                            egui::FontId::proportional((12.0 * s).clamp(9.0, 18.0)),
                            Color32::WHITE,
                        );
                        painter.text(
                            Pos2::new(list_rect.left() + 10.0 * s, row_y + 22.0 * s),
                            Align2::LEFT_CENTER,
                            sub,
                            egui::FontId::proportional((10.0 * s).clamp(8.0, 15.0)),
                            Color32::LIGHT_GRAY,
                        );
                        row_y += 34.0 * s;
                        if row_y > list_rect.bottom() - 30.0 * s {
                            break;
                        }
                    }
                    // LAN scan line, only while a scan window is open.
                    if state.lan_scanning {
                        let dots =
                            ".".repeat(1 + ((ctx.input(|i| i.time) * 2.0) as usize % 3));
                        let scanning = format!(
                            "{}{dots}",
                            t(
                                lang,
                                "Procurando jogos na rede local",
                                "Scanning for games on your local network"
                            )
                        );
                        painter.text(
                            Pos2::new(list_rect.center().x, list_rect.bottom() - 14.0 * s),
                            Align2::CENTER_CENTER,
                            scanning,
                            egui::FontId::proportional((12.0 * s).clamp(9.0, 18.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(10.0 * s);
                    // Direct-connection address field (Join/Direct below
                    // dial whatever is typed here), labeled like vanilla's
                    // Direct Connection screen (`addServer.enterIp`).
                    ui.label(t(lang, "Endereço do servidor", "Server Address"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mp_address)
                            .desired_width(320.0 * s)
                            .hint_text("127.0.0.1:25565"),
                    );
                    if !self.mp_status.is_empty() {
                        let failed = self.mp_status.starts_with("Falha")
                            || self.mp_status.starts_with("Failed");
                        ui.label(
                            egui::RichText::new(&self.mp_status).color(if failed {
                                Color32::LIGHT_RED
                            } else {
                                Color32::LIGHT_GRAY
                            }),
                        );
                    }
                    ui.add_space(10.0 * s);
                    let addr = self.mp_address.trim().to_string();
                    let can_connect = !addr.is_empty();
                    let btn_h = 24.0 * s;
                    let col_w = (420.0 * s).min(scr.width() - 32.0 * s);
                    let gap = 4.0 * s;
                    let w3 = (col_w - 2.0 * gap) / 3.0;
                    let w2 = (col_w - gap) / 2.0;
                    // Centered button rows (v0.35.1 fix): egui's
                    // `horizontal_centered` centers on the CROSS axis
                    // (vertical), so a plain horizontal inside
                    // `vertical_centered` sticks to the left edge —
                    // the reported crooked multiplayer screen. Allocate
                    // the exact row width first (the centered layout
                    // centers the allocation), then lay the buttons
                    // out inside that rect.
                    let row_w = 3.0 * w3 + 2.0 * gap;
                    let (row_rect, _) = ui.allocate_exact_size(
                        Vec2::new(row_w, btn_h),
                        egui::Sense::hover(),
                    );
                    ui.allocate_ui_at_rect(row_rect, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                            if self
                                .mc_button_sized(ui, t(lang, "Entrar no servidor", "Join Server"), can_connect, Vec2::new(w3, btn_h))
                                .clicked()
                            {
                                self.mp_status = t(lang, "Conectando ao servidor...", "Connecting to the server...").to_string();
                                action = MenuAction::ConnectLan(addr.clone());
                            }
                            if self
                                .mc_button_sized(ui, t(lang, "Conexão direta", "Direct Connection"), can_connect, Vec2::new(w3, btn_h))
                                .clicked()
                            {
                                self.mp_status = t(lang, "Conectando ao servidor...", "Connecting to the server...").to_string();
                                action = MenuAction::ConnectLan(addr.clone());
                            }
                            if self
                                .mc_button_sized(ui, t(lang, "Adicionar servidor", "Add Server"), can_connect, Vec2::new(w3, btn_h))
                                .clicked()
                            {
                                if !self.mp_servers.contains(&addr) {
                                    self.mp_servers.push(addr.clone());
                                }
                                self.mp_status = t(lang, "Servidor adicionado", "Server added").to_string();
                            }
                        });
                    });
                    let (row_rect, _) = ui.allocate_exact_size(
                        Vec2::new(row_w, btn_h),
                        egui::Sense::hover(),
                    );
                    ui.allocate_ui_at_rect(row_rect, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                            self.mc_button_sized(ui, t(lang, "Editar", "Edit"), false, Vec2::new(w3, btn_h));
                            self.mc_button_sized(ui, t(lang, "Excluir", "Delete"), false, Vec2::new(w3, btn_h));
                            if self
                                .mc_button_sized(ui, t(lang, "Atualizar", "Refresh"), true, Vec2::new(w3, btn_h))
                                .clicked()
                            {
                                self.mp_status.clear();
                                action = MenuAction::LanRefresh;
                            }
                        });
                    });
                    ui.add_space(6.0 * s);
                    let (jrow_rect, _) = ui.allocate_exact_size(
                        Vec2::new(row_w, btn_h),
                        egui::Sense::hover(),
                    );
                    ui.allocate_ui_at_rect(jrow_rect, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                            if self
                                .mc_button_sized(ui, t(lang, "Servidor Java", "Java Server"), can_connect, Vec2::new(w2, btn_h))
                                .clicked()
                            {
                                self.mp_status = t(lang, "Conectando ao servidor Java...", "Connecting to the Java server...").to_string();
                                action = MenuAction::ConnectJava(addr.clone());
                            }
                            if self
                                .mc_button_sized(ui, t(lang, "LAN do Java (auto)", "Java LAN (auto)"), true, Vec2::new(w2, btn_h))
                                .clicked()
                            {
                                self.mp_status = t(lang, "Procurando servidor Java na LAN...", "Searching for a Java LAN server...").to_string();
                                action = MenuAction::ConnectJava("auto".to_string());
                            }
                        });
                    });
                    ui.add_space(6.0 * s);
                    if self
                        .mc_button_sized(ui, t(lang, "Voltar", "Back"), true, Vec2::new(w2, btn_h))
                        .clicked()
                    {
                        self.goto(Screen::Title);
                    }
                });
            });
        action
    }

    fn show_create_world_screen(
        &mut self,
        ctx: &Context,
        state: &MenuUiState,
    ) -> MenuAction {
        let lang = self.effective_lang(state);
        if !self.create_initialized {
            if self.new_world_name.trim().is_empty() {
                self.new_world_name = t(lang, "Novo mundo", "New World").to_string();
            }
            self.create_initialized = true;
        }
        let mut action = MenuAction::None;
        let layout = create_world_layout(ctx.screen_rect());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scr = ctx.screen_rect();
                let s = menu_ui_scale(scr);
                self.paint_menu_dirt(ui.painter(), scr);

                let title = t(lang, "Criar novo mundo", "Create New World");
                let title_font = egui::FontId::proportional(20.0 * s);
                let painter = ui.painter();
                painter.text(
                    layout.title_center + Vec2::new(2.0, 2.0),
                    Align2::CENTER_CENTER,
                    title,
                    title_font.clone(),
                    Color32::BLACK,
                );
                painter.text(
                    layout.title_center,
                    Align2::CENTER_CENTER,
                    title,
                    title_font,
                    Color32::WHITE,
                );

                let base_id = ui.id();
                let tabs = [
                    (CreateTab::Game, t(lang, "Jogo", "Game")),
                    (CreateTab::World, t(lang, "Mundo", "World")),
                    (CreateTab::More, t(lang, "Mais", "More")),
                ];
                // Vanilla tabs are widget tab sprites (130x24): selected
                // tab merges into the content, hover highlights. Without
                // the pack sprites the buttons + white underline remain.
                let tab_sprites = self.gui_buttons.as_ref().map(|b| {
                    (
                        b.tab.clone(),
                        b.tab_selected.clone(),
                        b.tab_highlighted.clone(),
                    )
                });
                let use_tab_sprites = tab_sprites
                    .as_ref()
                    .is_some_and(|(normal, selected, _)| normal.is_some() || selected.is_some());
                for (i, (tab, label)) in tabs.iter().enumerate() {
                    let rect = layout.tabs[i];
                    let active = self.create_tab == *tab;
                    let clicked = if use_tab_sprites {
                        let (normal, selected, highlighted) = tab_sprites.as_ref().unwrap();
                        let resp = ui.interact(
                            rect,
                            base_id.with(("cw-tab", i)),
                            egui::Sense::click(),
                        );
                        let tex = if active {
                            selected.as_ref().or(normal.as_ref())
                        } else if resp.hovered() {
                            highlighted.as_ref().or(normal.as_ref())
                        } else {
                            normal.as_ref()
                        };
                        match tex {
                            Some(tex) => {
                                ui.painter().image(
                                    tex.id(),
                                    rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                let font = egui::FontId::proportional(
                                    (rect.height() * 0.55).clamp(11.0, 16.0),
                                );
                                ui.painter().text(
                                    rect.center() + Vec2::new(1.0, 1.0),
                                    Align2::CENTER_CENTER,
                                    *label,
                                    font.clone(),
                                    Color32::BLACK,
                                );
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    *label,
                                    font,
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                self.paint_mc_button(ui.painter(), rect, label, true, resp.hovered());
                            }
                        }
                        resp.clicked()
                    } else {
                        self.mc_button_at(ui, base_id.with(("cw-tab", i)), rect, label, true)
                            .clicked()
                    };
                    if clicked {
                        self.create_tab = *tab;
                    }
                }
                let active = match self.create_tab {
                    CreateTab::Game => 0,
                    CreateTab::World => 1,
                    CreateTab::More => 2,
                };
                if !use_tab_sprites {
                    let active_rect = layout.tabs[active];
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(active_rect.left(), active_rect.bottom()),
                            Vec2::new(active_rect.width(), 2.0 * s),
                        ),
                        egui::CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                }

                let mut submit = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(layout.content), |ui| {
                    let col_w = layout.content.width();
                    let h = 26.0 * s;
                    match self.create_tab {
                        CreateTab::Game => {
                            ui.label(t(lang, "Nome do mundo", "World Name"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_world_name)
                                    .desired_width(col_w),
                            );
                            let slug = slug_preview(&self.new_world_name, &state.worlds);
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    t(lang, "Será salvo em:", "Will be saved in:"),
                                    slug
                                ))
                                .small()
                                .color(Color32::LIGHT_GRAY),
                            );
                            ui.add_space(4.0 * s);
                            let mode_label_now = game_mode_button_label(
                                lang,
                                if self.create_creative {
                                    "creative"
                                } else {
                                    "survival"
                                },
                            );
                            if self
                                .mc_button_sized(
                                    ui,
                                    &format!(
                                        "{}: {}",
                                        t(lang, "Modo de jogo", "Game Mode"),
                                        mode_label_now
                                    ),
                                    true,
                                    Vec2::new(col_w, h),
                                )
                                .clicked()
                            {
                                self.create_creative = !self.create_creative;
                            }
                            // Vanilla hides difficulty in Creative (it has
                            // no effect there) instead of disabling it.
                            if !self.create_creative
                                && self
                                    .mc_button_sized(
                                        ui,
                                        &format!(
                                            "{}: {}",
                                            t(lang, "Dificuldade", "Difficulty"),
                                            difficulty_label(
                                                lang,
                                                &self.create_difficulty
                                            )
                                        ),
                                        true,
                                        Vec2::new(col_w, h),
                                    )
                                    .clicked()
                            {
                                self.create_difficulty =
                                    next_difficulty(&self.create_difficulty).to_string();
                            }
                            let cheats = format!(
                                "{}: {}",
                                t(lang, "Permitir comandos", "Allow Commands"),
                                if self.create_allow_cheats {
                                    t(lang, "Sim", "ON")
                                } else {
                                    t(lang, "Não", "OFF")
                                }
                            );
                            if self
                                .mc_button_sized(ui, &cheats, true, Vec2::new(col_w, h))
                                .clicked()
                            {
                                self.create_allow_cheats = !self.create_allow_cheats;
                            }
                        }
                        CreateTab::World => {
                            ui.label(t(lang, "Semente", "Seed"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_seed_text)
                                    .hint_text(t(
                                        lang,
                                        "Deixe em branco para uma semente aleatória",
                                        "Leave blank for a random seed",
                                    ))
                                    .desired_width(col_w),
                            );
                            let seed_text = self.new_seed_text.trim();
                            let seed_valid = seed_text.is_empty()
                                || parse_world_seed(seed_text).is_some();
                            if !seed_valid {
                                ui.colored_label(
                                    Color32::LIGHT_RED,
                                    t(
                                        lang,
                                        "Semente inválida: use um número inteiro.",
                                        "Invalid seed: use an integer.",
                                    ),
                                );
                            }
                            ui.add_space(4.0 * s);
                            let flat_now = self.create_flat;
                            if self
                                .mc_button_sized(
                                    ui,
                                    &format!(
                                        "{}: {}",
                                        t(lang, "Tipo de mundo", "World Type"),
                                        if flat_now {
                                            t(lang, "Plano", "Flat")
                                        } else {
                                            t(lang, "Normal", "Normal")
                                        }
                                    ),
                                    true,
                                    Vec2::new(col_w, h),
                                )
                                .clicked()
                            {
                                self.create_flat = !self.create_flat;
                            }
                        }
                        CreateTab::More => {
                            self.mc_button_sized(
                                ui,
                                t(lang, "Experimentos", "Experiments"),
                                false,
                                Vec2::new(col_w, h),
                            )
                            .on_hover_text(t(lang, "Em breve", "Coming soon"));
                            self.mc_button_sized(
                                ui,
                                t(lang, "Pacotes de dados", "Data Packs"),
                                false,
                                Vec2::new(col_w, h),
                            )
                            .on_hover_text(t(lang, "Em breve", "Coming soon"));
                        }
                    }
                });

                let name_valid = !slug_base(self.new_world_name.trim()).is_empty();
                let seed_text = self.new_seed_text.trim();
                let seed: Option<u64> = parse_world_seed(seed_text);
                let seed_valid = seed_text.is_empty() || seed.is_some();
                let can_create = name_valid && seed_valid;
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("cw-create"),
                        layout.create,
                        t(lang, "Criar novo mundo", "Create New World"),
                        can_create,
                    )
                    .clicked()
                {
                    submit = true;
                }
                if self
                    .mc_button_at(
                        ui,
                        base_id.with("cw-cancel"),
                        layout.cancel,
                        t(lang, "Cancelar", "Cancel"),
                        true,
                    )
                    .clicked()
                {
                    if state.worlds.is_empty() {
                        self.goto(Screen::Title);
                    } else {
                        self.goto(Screen::SelectWorld);
                    }
                }

                if submit {
                    let mode_str = if self.create_creative {
                        "creative"
                    } else {
                        "survival"
                    };
                    self.current_difficulty = self.create_difficulty.clone();
                    action = MenuAction::NewWorldData {
                        name: self.new_world_name.trim().to_string(),
                        seed,
                        game_mode: mode_str.to_string(),
                        difficulty: self.create_difficulty.clone(),
                        allow_cheats: self.create_allow_cheats,
                        flat: self.create_flat,
                    };
                }
            });
        action
    }

    fn show_options_ui(&mut self, ui: &mut egui::Ui, state: &MenuUiState) -> MenuAction {
        let mut action = MenuAction::None;
        match self.options_page {
            OptionsPage::Main => {
                action = self.show_options_main(ui, state);
            }
            OptionsPage::Video => {
                // Jar order (`VideoSettingsScreen.o()` in 1.21.11): three
                // groups with headers, two columns per row. Options we do
                // not implement yet stay in their jar slot, disabled.
                let lang = self.opt.lang;
                self.mc_options_title(ui, t(lang, "Ajustes gráficos", "Video Settings"));
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let col_w = ui.available_width().min(420.0).max(200.0);
                let pair_w = (col_w - 4.0) * 0.5;
                let h = 26.0;
                let soon = t(lang, "Ainda não suportado", "Not supported yet");

                ui.label(egui::RichText::new(t(lang, "Tela", "Display")).strong());
                ui.horizontal(|ui| {
                    let fps_text = if self.opt.max_fps == 0 {
                        t(lang, "VSync", "VSync").to_string()
                    } else {
                        self.opt.max_fps.to_string()
                    };
                    let mut fps = self.opt.max_fps as f32;
                    if self.mc_slider_sized(
                        ui,
                        &format!("{}: {}", t(lang, "FPS máximo", "Max Framerate"), fps_text),
                        &mut fps,
                        0.0,
                        260.0,
                        10.0,
                        pair_w,
                    ) {
                        self.opt.max_fps = fps.round() as u32;
                    }
                    if self.toggle_button(
                        ui,
                        lang,
                        t(lang, "Sincronização vertical", "VSync"),
                        self.opt.vsync,
                        pair_w,
                    ) {
                        self.opt.vsync = !self.opt.vsync;
                    }
                });
                ui.horizontal(|ui| {
                    self.mc_button_sized(
                        ui,
                        &format!(
                            "{}: {}",
                            t(lang, "Limite de FPS por inatividade", "Inactivity FPS Limit"),
                            t(lang, "Minimizado", "Minimized")
                        ),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                    let max_gui_scale = calculate_gui_scale(0, ui.ctx().screen_rect().size());
                    let gui_scale_value = if self.opt.gui_scale == 0 {
                        self.tr(lang, "options.guiScale.auto", "Automático", "Auto")
                    } else {
                        self.opt.gui_scale.to_string()
                    };
                    if self
                        .mc_button_sized(
                            ui,
                            &format!(
                                "{}: {}",
                                t(lang, "Escala da interface", "GUI Scale"),
                                gui_scale_value
                            ),
                            true,
                            Vec2::new(pair_w, h),
                        )
                        .clicked()
                    {
                        self.opt.gui_scale = if self.opt.gui_scale >= max_gui_scale {
                            0
                        } else {
                            self.opt.gui_scale + 1
                        };
                    }
                });
                ui.horizontal(|ui| {
                    if self.toggle_button(
                        ui,
                        lang,
                        t(lang, "Tela cheia", "Fullscreen"),
                        self.opt.fullscreen,
                        pair_w,
                    ) {
                        self.opt.fullscreen = !self.opt.fullscreen;
                    }
                    let mut percent =
                        (((self.opt.brightness - 0.5) / 1.5) * 100.0).round().clamp(0.0, 100.0) as i32;
                    let mut percent_value = percent as f32;
                    let brightness_text = match percent {
                        0 => t(lang, "Sombrio", "Moody").to_string(),
                        50 => t(lang, "Padrão", "Default").to_string(),
                        100 => t(lang, "Claro", "Bright").to_string(),
                        v => format!("{v}%"),
                    };
                    if self.mc_slider_sized(
                        ui,
                        &format!("{}: {}", t(lang, "Brilho", "Brightness"), brightness_text),
                        &mut percent_value,
                        0.0,
                        100.0,
                        1.0,
                        pair_w,
                    ) {
                        percent = percent_value.round().clamp(0.0, 100.0) as i32;
                    }
                    self.opt.brightness = 0.5 + (percent as f32 / 100.0) * 1.5;
                });

                ui.add_space(2.0);
                ui.label(egui::RichText::new(t(lang, "Qualidade", "Quality")).strong());
                ui.horizontal(|ui| {
                    let graphics_text = match self.opt.graphics_mode() {
                        "fast" => "Fast",
                        "fabulous" => "Fabulous!",
                        _ => "Fancy",
                    };
                    if self
                        .mc_button_sized(
                            ui,
                            &format!("{}: {}", t(lang, "Gráficos", "Graphics"), graphics_text),
                            true,
                            Vec2::new(pair_w, h),
                        )
                        .clicked()
                    {
                        self.opt.graphics = next_graphics(self.opt.graphics_mode()).to_string();
                    }
                    self.mc_button_sized(
                        ui,
                        &format!("{}: 0", t(lang, "Mistura de biomas", "Biome Blend")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                ui.horizontal(|ui| {
                    let mut render_distance = self.opt.render_distance as f32;
                    if self.mc_slider_sized(
                        ui,
                        &format!(
                            "{}: {}",
                            t(lang, "Distância de renderização", "Render Distance"),
                            self.opt.render_distance
                        ),
                        &mut render_distance,
                        MIN_RENDER_DISTANCE as f32,
                        MAX_RENDER_DISTANCE as f32,
                        1.0,
                        pair_w,
                    ) {
                        self.opt.render_distance = render_distance.round().clamp(
                            MIN_RENDER_DISTANCE as f32,
                            MAX_RENDER_DISTANCE as f32,
                        ) as i32;
                    }
                    self.mc_button_sized(
                        ui,
                        &format!(
                            "{}: {}",
                            t(lang, "Priorizar atualização de chunks", "Prioritize Chunk Updates"),
                            t(lang, "Jogador", "Player")
                        ),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                ui.horizontal(|ui| {
                    self.mc_button_sized(
                        ui,
                        &format!(
                            "{}: {}",
                            t(lang, "Distância de simulação", "Simulation Distance"),
                            self.opt.render_distance
                        ),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                    let ao_text = if self.opt.graphics_ao() { "ON" } else { "OFF" };
                    self.mc_button_sized(
                        ui,
                        &format!("{}: {ao_text}", t(lang, "Oclusão de ambiente", "Ambient Occlusion")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                ui.horizontal(|ui| {
                    let clouds_text = if self.opt.graphics_clouds() { "ON" } else { "OFF" };
                    self.mc_button_sized(
                        ui,
                        &format!("{}: {clouds_text}", t(lang, "Nuvens", "Clouds")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                    self.mc_button_sized(
                        ui,
                        &format!("{}: {}", t(lang, "Partículas", "Particles"), t(lang, "Todas", "All")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                for (left, right) in [
                    ("Mipmap Levels", "Entity Shadows"),
                    ("Entity Distance", "Menu Background Blurriness"),
                    ("Cloud Range", "Cutout Leaves"),
                    ("Improved Transparency", "Texture Filtering"),
                    ("Anisotropic Filtering", "Weather Radius"),
                ] {
                    let (lp, le) = left.split_once(' ').unwrap_or((left, ""));
                    let (rp, re) = right.split_once(' ').unwrap_or((right, ""));
                    let llabel = format!("{} {}", self.tr(lang, "", lp, lp), if le.is_empty() { String::new() } else { format!("{}", le) });
                    let rlabel = format!("{} {}", self.tr(lang, "", rp, rp), if re.is_empty() { String::new() } else { format!("{}", re) });
                    ui.horizontal(|ui| {
                        self.mc_button_sized(ui, llabel.trim(), false, Vec2::new(pair_w, h))
                            .on_hover_text(soon);
                        self.mc_button_sized(ui, rlabel.trim(), false, Vec2::new(pair_w, h))
                            .on_hover_text(soon);
                    });
                }

                ui.add_space(2.0);
                ui.label(egui::RichText::new(t(lang, "Preferências", "Preferences")).strong());
                ui.horizontal(|ui| {
                    if self.toggle_button(
                        ui,
                        lang,
                        t(lang, "Indicador de Autosalvamento", "Autosave Indicator"),
                        self.opt.autosave_indicator,
                        pair_w,
                    ) {
                        self.opt.autosave_indicator = !self.opt.autosave_indicator;
                    }
                    self.mc_button_sized(
                        ui,
                        &format!("{}: ON", t(lang, "Vinheta", "Vignette")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                ui.horizontal(|ui| {
                    self.mc_button_sized(
                        ui,
                        &format!("{}: ON", t(lang, "Indicador de ataque", "Attack Indicator")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                    self.mc_button_sized(
                        ui,
                        &format!("{}: {}", t(lang, "Transição de chunks", "Chunk Fade"), t(lang, "Nenhuma", "None")),
                        false,
                        Vec2::new(pair_w, h),
                    )
                    .on_hover_text(soon);
                });
                ui.add_space(6.0);
                if self
                    .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(200.0, 28.0))
                    .clicked()
                {
                    action = self.emit_options();
                    self.options_page = OptionsPage::Main;
                }
            }
            OptionsPage::Credits => {
                let lang = self.opt.lang;
                self.mc_options_title(
                    ui,
                    t(lang, "Créditos e atribuição", "Credits & Attribution"),
                );
                ui.separator();
                ui.label(t(
                    lang,
                    "Voxel Skeleton — um jogo voxel em Rust, recriado do zero (clean-room).",
                    "Voxel Skeleton — a voxel game in Rust, recreated from scratch (clean-room).",
                ));
                ui.label(t(
                    lang,
                    "Nenhum código ou asset da Mojang está incluído neste repositório. Resource packs são arquivos locais seus, lidos em runtime; sem pack, texturas e telas são procedurais.",
                    "No Mojang code or assets are included in this repository. Resource packs are your own local files, read at runtime; without a pack, textures and screens are procedural.",
                ));
                ui.label(t(
                    lang,
                    "Sprites de telas e botões vêm do seu pack quando presente, nas posições do Minecraft.",
                    "Screen and button sprites come from your pack when present, at the Minecraft positions.",
                ));
                ui.label("Rust • wgpu • egui");
                if self
                    .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(340.0, 28.0))
                    .clicked()
                {
                    self.options_page = OptionsPage::Main;
                }
            }
            OptionsPage::Controls => {
                let lang = self.opt.lang;
                self.mc_options_title(ui, t(lang, "Controles", "Controls"));
                ui.separator();
                // Vanilla Controls screen: Mouse Settings button up top,
                // then the (here read-only) key-bind list. Sensitivity
                // and axis inversion live on the Mouse page, as vanilla.
                if self
                    .mc_button_sized(
                        ui,
                        t(lang, "Configurações do mouse...", "Mouse Settings..."),
                        true,
                        Vec2::new(340.0, 26.0),
                    )
                    .clicked()
                {
                    self.options_page = OptionsPage::Mouse;
                }
                for (pt, en) in [
                    ("Andar para a frente: W", "Walk Forward: W"),
                    ("Andar para trás: S", "Walk Backward: S"),
                    ("Desviar para a esquerda: A", "Strafe Left: A"),
                    ("Desviar para a direita: D", "Strafe Right: D"),
                    ("Pular: Espaço", "Jump: Space"),
                    (
                        "Correr: Ctrl esquerdo (ou W duas vezes)",
                        "Sprint: Left Ctrl (or double-tap W)",
                    ),
                    (
                        "Abaixar (descer no voo): Shift esquerdo",
                        "Sneak (fly down): Left Shift",
                    ),
                    ("Abrir/fechar inventário: E", "Open/Close Inventory: E"),
                    ("Pausar: Esc", "Pause: Esc"),
                    ("Alternar voo (Criativo): F", "Toggle fly (Creative): F"),
                    ("Abrir bate-papo: T", "Open Chat: T"),
                    (
                        "Atacar/destruir: botão esquerdo (segurar)",
                        "Attack/Destroy: Left Button (hold)",
                    ),
                    (
                        "Usar item/colocar bloco: botão direito",
                        "Use Item/Place Block: Right Button",
                    ),
                    (
                        "Selecionar slot: 1–9 ou rodinha do mouse",
                        "Select slot: 1–9 or mouse wheel",
                    ),
                ] {
                    ui.label(t(lang, pt, en));
                }
                ui.label(
                    egui::RichText::new(t(
                        lang,
                        "Reconfigurar teclas chegará depois.",
                        "Key rebinding is coming later.",
                    ))
                    .small()
                    .color(Color32::LIGHT_GRAY),
                );
                if self
                    .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(340.0, 28.0))
                    .clicked()
                {
                    action = self.emit_options();
                    self.options_page = OptionsPage::Main;
                }
            }
            OptionsPage::Mouse => {
                let lang = self.opt.lang;
                self.mc_options_title(ui, t(lang, "Configurações do mouse", "Mouse Settings"));
                ui.separator();
                // Vanilla sensitivity readout: percent normally, with
                // joke labels at the extremes (`*yawn*` / `HYPERSPEED!!!`).
                let mut sensitivity = self.opt.sensitivity;
                let sens_text = if sensitivity <= 0.5 {
                    "*yawn*".to_string()
                } else if sensitivity >= 2.5 {
                    "HYPERSPEED!!!".to_string()
                } else {
                    format!("{}%", (sensitivity * 100.0).round() as i32)
                };
                if self.mc_slider(
                    ui,
                    &format!(
                        "{}: {}",
                        t(lang, "Sensibilidade", "Sensitivity"),
                        sens_text
                    ),
                    &mut sensitivity,
                    0.5,
                    2.5,
                    0.05,
                ) {
                    self.opt.sensitivity = sensitivity;
                }
                if self.toggle_button(
                    ui,
                    lang,
                    t(lang, "Inverter Mouse X", "Invert Mouse X"),
                    self.opt.invert_x,
                    340.0,
                ) {
                    self.opt.invert_x = !self.opt.invert_x;
                }
                if self.toggle_button(
                    ui,
                    lang,
                    t(lang, "Inverter Mouse Y", "Invert Mouse Y"),
                    self.opt.invert_y,
                    340.0,
                ) {
                    self.opt.invert_y = !self.opt.invert_y;
                }
                if self
                    .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(340.0, 28.0))
                    .clicked()
                {
                    action = self.emit_options();
                    self.options_page = OptionsPage::Controls;
                }
            }
            OptionsPage::Language => {
                self.mc_options_title(ui, t(self.opt.lang, "Idioma", "Language"));
                ui.separator();
                // Vanilla language list rows (native name, selected row
                // highlighted): our two languages as full-width buttons,
                // the active one painted in the disabled (dimmer) plate.
                for (value, label) in [(Lang::Pt, "Português (Brasil)"), (Lang::En, "English (US)")] {
                    let active = self.opt.lang == value;
                    if self
                        .mc_button_sized(ui, label, !active, Vec2::new(340.0, 26.0))
                        .clicked()
                    {
                        self.opt.lang = value;
                    }
                }
                ui.label(
                    egui::RichText::new(t(
                        self.opt.lang,
                        "(As traduções dos idiomas podem não ser 100% precisas)",
                        "(Language translations may not be 100% accurate)",
                    ))
                    .small()
                    .color(Color32::LIGHT_GRAY),
                );
                if self
                    .mc_button_sized(
                        ui,
                        t(self.opt.lang, "Concluído", "Done"),
                        true,
                        Vec2::new(340.0, 28.0),
                    )
                    .clicked()
                {
                    action = self.emit_options();
                    self.options_page = OptionsPage::Main;
                }
            }
            OptionsPage::Accessibility => {
                // Jar order (`AccessibilityOptionsScreen.a(gfo)` 1.21.11).
                // Ours toggle for real; the rest stay disabled in place.
                let lang = self.opt.lang;
                self.mc_options_title(ui, t(lang, "Acessibilidade", "Accessibility"));
                ui.add_space(4.0);
                let col_w = ui.available_width().min(420.0).max(200.0);
                let h = 26.0;
                let soon = t(lang, "Ainda não suportado", "Not supported yet");
                let mut disabled = |ui: &mut egui::Ui, label: &str| {
                    ui.add_space(2.0);
                    ui.add_sized(
                        Vec2::new(col_w, h),
                        egui::Button::new(label).sense(egui::Sense::hover()),
                    )
                    .on_hover_text(soon);
                };
                if self.toggle_button(ui, lang, t(lang, "Balanço da câmera", "View Bobbing"), self.opt.view_bobbing, col_w) {
                    self.opt.view_bobbing = !self.opt.view_bobbing;
                }
                if self.toggle_button(ui, lang, t(lang, "Efeitos de FOV", "FOV Effects"), self.opt.fov_effects, col_w) {
                    self.opt.fov_effects = !self.opt.fov_effects;
                }
                for (pt, en) in [
                    ("Narrador", "Narrator"),
                    ("Mostrar legendas", "Show Subtitles"),
                    ("Alto contraste", "High Contrast"),
                    ("Desfoque do fundo do menu", "Menu Background Blurriness"),
                    ("Opacidade do fundo do texto", "Text Background Opacity"),
                    ("Fundo do texto", "Text Background"),
                    ("Opacidade do chat", "Chat Opacity"),
                    ("Espaçamento das linhas do chat", "Chat Line Spacing"),
                    ("Atraso do chat", "Chat Delay"),
                    ("Duração das notificações", "Notification Display Time"),
                    ("Escala dos efeitos de tela", "Screen Effect Scale"),
                    ("Escala do efeito de escuridão", "Darkness Effect Scale"),
                    ("Velocidade do brilho", "Glint Speed"),
                    ("Ocultar relâmpagos", "Hide Lightning Flashes"),
                    ("Fundo escuro da Mojang", "Dark Mojang Studios Background"),
                    ("Velocidade do panorama", "Panorama Speed"),
                    ("Ocultar textos de splash", "Hide Splash Texts"),
                    ("Atalho do narrador", "Narrator Hotkey"),
                    ("Girar com o carrinho", "Rotate With Minecart"),
                    ("Contorno de blocos em alto contraste", "High Contrast Block Outline"),
                ] {
                    disabled(ui, t(lang, pt, en));
                }
                ui.add_space(6.0);
                if self
                    .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(200.0, 28.0))
                    .clicked()
                {
                    action = self.emit_options();
                    self.options_page = OptionsPage::Main;
                }
            }
            OptionsPage::ResourcePacks => {
                action = self.show_resource_packs_ui(ui, state);
            }
        }
        action
    }

    /// Resource Packs subpage: edits a draft copied from
    /// `MenuUiState.packs` when the page is opened. Done emits the
    /// disabled names (in displayed order) and the full top-to-bottom
    /// order; Cancel discards the draft and returns to the page that
    /// opened this subpage.
    fn show_resource_packs_ui(&mut self, ui: &mut egui::Ui, _state: &MenuUiState) -> MenuAction {
        let lang = self.opt.lang;
        let mut action = MenuAction::None;
        self.mc_options_title(ui, t(lang, "Selecionar pacotes de recursos", "Select Resource Packs"));
        ui.separator();

        if self.packs_draft.is_empty() {
            ui.label(t(
                lang,
                "Nenhum pacote de recursos instalado.",
                "No resource packs installed.",
            ));
        }

        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let count = self.packs_draft.len();
        egui::ScrollArea::vertical()
            .max_height(280.0)
            .show(ui, |ui| {
                for i in 0..count {
                    let name = self.packs_draft[i].name.clone();
                    let description = self.packs_draft[i].description.clone();
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.packs_draft[i].enabled, name);
                        let up =
                            self.mc_button_sized(ui, "↑", i > 0, Vec2::new(26.0, 22.0));
                        up.clone()
                            .on_hover_text(t(lang, "Mover para cima", "Move up"));
                        if up.clicked() {
                            move_up = Some(i);
                        }
                        let down = self.mc_button_sized(
                            ui,
                            "↓",
                            i + 1 < count,
                            Vec2::new(26.0, 22.0),
                        );
                        down.clone()
                            .on_hover_text(t(lang, "Mover para baixo", "Move down"));
                        if down.clicked() {
                            move_down = Some(i);
                        }
                    });
                    if let Some(description) = description {
                        ui.label(
                            egui::RichText::new(description)
                                .small()
                                .color(Color32::LIGHT_GRAY),
                        );
                    }
                }
            });
        if let Some(i) = move_up {
            if i > 0 && i < self.packs_draft.len() {
                self.packs_draft.swap(i, i - 1);
            }
        }
        if let Some(i) = move_down {
            if i + 1 < self.packs_draft.len() {
                self.packs_draft.swap(i, i + 1);
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Abrir pasta de pacotes", "Open Pack Folder"),
                    true,
                    Vec2::new(104.0, 26.0),
                )
                .clicked()
            {
                action = MenuAction::OpenResourcePacksFolder;
            }
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Cancelar", "Cancel"),
                    true,
                    Vec2::new(104.0, 26.0),
                )
                .clicked()
            {
                self.packs_draft.clear();
                self.options_page = self.packs_return_page;
            }
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Concluído", "Done"),
                    true,
                    Vec2::new(104.0, 26.0),
                )
                .clicked()
            {
                let disabled: Vec<String> = self
                    .packs_draft
                    .iter()
                    .filter(|pack| !pack.enabled)
                    .map(|pack| pack.name.clone())
                    .collect();
                let order: Vec<String> =
                    self.packs_draft.iter().map(|pack| pack.name.clone()).collect();
                self.opt.disabled_packs = disabled.clone();
                self.opt.pack_order = order.clone();
                action = MenuAction::ResourcePacksChanged { disabled, order };
                self.options_page = self.packs_return_page;
            }
        });
        action
    }

    fn show_options_main(&mut self, ui: &mut egui::Ui, state: &MenuUiState) -> MenuAction {
        let lang = self.opt.lang;
        let mut action = MenuAction::None;
        self.mc_options_title(ui, t(lang, "Opções", "Options"));
        ui.add_space(4.0);
        // Vanilla two-column layout (1.21.11 OptionsScreen): FOV slider +
        // Online, Skin + Music, Video + Controls, Language + Chat,
        // Resource Packs + Accessibility, Telemetry + Credits, Done.
        // Settings without a vanilla home here live where vanilla puts
        // them: mouse (Controls), fullscreen (Video), difficulty (pause).
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let col_w = ui.available_width().min(420.0).max(200.0);
        let pair_w = (col_w - 4.0) * 0.5;
        let soon = t(lang, "Em breve", "Coming soon");

        let fov_text = match self.opt.fov {
            70 => format!("{} (70)", t(lang, "Normal", "Normal")),
            110 => format!("{} (110)", t(lang, "Quake Pro", "Quake Pro")),
            v => v.to_string(),
        };
        ui.horizontal(|ui| {
            let mut fov = self.opt.fov as f32;
            if self.mc_slider_sized(
                ui,
                &format!("FOV: {fov_text}"),
                &mut fov,
                30.0,
                110.0,
                1.0,
                pair_w,
            ) {
                self.opt.fov = fov.round().clamp(30.0, 110.0) as u32;
            }
            self.mc_button_sized(ui, t(lang, "Online...", "Online..."), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
        });
        ui.horizontal(|ui| {
            self.mc_button_sized(
                ui,
                t(lang, "Personalizar skin...", "Skin Customization..."),
                false,
                Vec2::new(pair_w, 26.0),
            )
            .on_hover_text(t(
                lang,
                "A skin vem do pack ou da página Skin do launcher",
                "The skin comes from the pack or the launcher's Skin page",
            ));
            self.mc_button_sized(
                ui,
                t(lang, "Música e sons...", "Music & Sounds..."),
                false,
                Vec2::new(pair_w, 26.0),
            )
            .on_hover_text(soon);
        });

        // Difficulty lives in the pause menu; invert mouse + sensitivity
        // in Controls; fullscreen in Video Settings (vanilla placement).

        ui.horizontal(|ui| {
            if self
                .mc_button_sized(ui, t(lang, "Gráficos...", "Video Settings..."), true, Vec2::new(pair_w, 26.0))
                .clicked()
            {
                self.options_page = OptionsPage::Video;
            }
            if self
                .mc_button_sized(ui, t(lang, "Controles...", "Controls..."), true, Vec2::new(pair_w, 26.0))
                .clicked()
            {
                self.options_page = OptionsPage::Controls;
            }
        });
        ui.horizontal(|ui| {
            if self
                .mc_button_sized(ui, t(lang, "Idioma...", "Language..."), true, Vec2::new(pair_w, 26.0))
                .clicked()
            {
                self.options_page = OptionsPage::Language;
            }
            self.mc_button_sized(ui, t(lang, "Config. do chat...", "Chat Settings..."), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
        });
        ui.horizontal(|ui| {
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Pacotes de recursos...", "Resource Packs..."),
                    true,
                    Vec2::new(pair_w, 26.0),
                )
                .clicked()
            {
                self.packs_draft = state.packs.clone();
                self.packs_return_page = self.options_page;
                self.options_page = OptionsPage::ResourcePacks;
            }
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Acessibilidade...", "Accessibility Settings..."),
                    true,
                    Vec2::new(pair_w, 26.0),
                )
                .clicked()
            {
                self.options_page = OptionsPage::Accessibility;
            }
        });
        ui.horizontal(|ui| {
            self.mc_button_sized(ui, t(lang, "Dados de telemetria...", "Telemetry Data..."), false, Vec2::new(pair_w, 26.0));
            if self
                .mc_button_sized(
                    ui,
                    t(lang, "Créditos e atribuição...", "Credits & Attribution..."),
                    true,
                    Vec2::new(pair_w, 26.0),
                )
                .clicked()
            {
                self.options_page = OptionsPage::Credits;
            }
        });

        ui.horizontal_centered(|ui| {
            if self
                .mc_button_sized(ui, t(lang, "Concluído", "Done"), true, Vec2::new(204.0, 26.0))
                .clicked()
            {
                action = self.emit_options();
                self.show_options = false;
                self.screen = Some(self.options_return);
            }
        });
        action
    }

    /// Appends a chat line (main pushes system/player messages here).
    pub fn set_mp_status(&mut self, status: String) {
        self.mp_status = status;
    }

    pub fn push_chat(&mut self, text: String, kind: ChatKind) {
        self.chat.push(ChatMessage {
            text,
            kind,
            at: self.chat_clock,
        });
        if self.chat.len() > 100 {
            self.chat.remove(0);
        }
    }

    pub fn clear_chat(&mut self) {
        self.chat.clear();
    }

    pub fn chat_open(&self) -> bool {
        self.chat_open
    }

    pub fn text_focused(&self) -> bool {
        self.text_focused
    }

    /// Chat overlay for the in-world HUD: T opens the input (vanilla),
    /// Enter submits, Esc closes. Messages fade 7–10 s after arrival
    /// while closed; all stay while open. Returns the send action.
    fn paint_chat(&mut self, ctx: &Context) -> Option<MenuAction> {
        self.chat_clock += ctx.input(|i| i.predicted_dt);
        let t_pressed = ctx.input(|i| i.key_pressed(egui::Key::T));
        if t_pressed && !self.chat_open {
            self.chat_open = true;
        }
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let font = egui::FontId::proportional(14.0);
        let line_h = 16.0;
        let shown: Vec<&ChatMessage> = self
            .chat
            .iter()
            .filter(|m| self.chat_open || self.chat_clock - m.at < 10.0)
            .collect();
        let visible = &shown[shown.len().saturating_sub(if self.chat_open { 20 } else { 10 })..];
        let base_y = screen.bottom() - 78.0 - if self.chat_open { 26.0 } else { 0.0 };
        for (i, m) in visible.iter().enumerate() {
            let age = self.chat_clock - m.at;
            let alpha = if self.chat_open {
                1.0
            } else {
                (1.0 - ((age - 7.0) / 3.0).clamp(0.0, 1.0)).clamp(0.12, 1.0)
            };
            let col = match m.kind {
                ChatKind::System => Color32::from_rgb(255, 214, 64),
                ChatKind::Player => Color32::WHITE,
            };
            let col = col.gamma_multiply(alpha * 0.92);
            let pos = Pos2::new(4.0, base_y - (visible.len() - i) as f32 * line_h);
            painter.text(
                pos + Vec2::new(1.0, 1.0),
                Align2::LEFT_TOP,
                &m.text,
                font.clone(),
                Color32::BLACK.gamma_multiply(alpha * 0.7),
            );
            painter.text(pos, Align2::LEFT_TOP, &m.text, font.clone(), col);
        }
        if !self.chat_open {
            return None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.chat_open = false;
            self.chat_draft.clear();
            return None;
        }
        let mut sent = None;
        egui::Area::new(egui::Id::new("chat-input-area"))
            .fixed_pos(Pos2::new(4.0, screen.bottom() - 52.0))
            .show(ctx, |ui| {
                ui.set_max_width((screen.width() * 0.6).min(520.0));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.chat_draft)
                        .text_color(Color32::WHITE)
                        .background_color(Color32::from_black_alpha(160)),
                );
                if resp.lost_focus()
                    && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter))
                {
                    let text = std::mem::take(&mut self.chat_draft);
                    if !text.trim().is_empty() {
                        sent = Some(MenuAction::ChatSend(text));
                    }
                    self.chat_open = false;
                }
                if !resp.has_focus() {
                    // Chat captures the keyboard while open (vanilla).
                    resp.request_focus();
                }
            });
        sent
    }

    fn show_paused_ui(&mut self, ui: &mut egui::Ui, state: &MenuUiState) -> MenuAction {
        let lang = self.effective_lang(state);
        let mut action = MenuAction::None;
        self.mc_options_title(ui, t(lang, "Menu do jogo", "Game Menu"));
        ui.add_space(6.0);
        // One MC column: full buttons and pairs share the same edge
        // offsets (pairs were a hardcoded 166px, narrower than the
        // full-width buttons — the crooked look).
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let col_w = ui.available_width().min(420.0).max(200.0);
        let pair_w = (col_w - 4.0) * 0.5;
        let soon = t(lang, "Em breve", "Coming soon");
        if self
            .mc_button_sized(ui, t(lang, "Voltar ao jogo", "Back to Game"), true, Vec2::new(col_w, 26.0))
            .clicked()
        {
            action = MenuAction::ContinueSelected;
        }
        ui.horizontal(|ui| {
            self.mc_button_sized(ui, t(lang, "Progressos", "Advancements"), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
            self.mc_button_sized(ui, t(lang, "Estatísticas", "Statistics"), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
        });
        ui.horizontal(|ui| {
            self.mc_button_sized(ui, t(lang, "Feedback...", "Feedback..."), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
            self.mc_button_sized(ui, t(lang, "Informar erros", "Report Bugs"), false, Vec2::new(pair_w, 26.0))
                .on_hover_text(soon);
        });
        ui.horizontal(|ui| {
            if self
                .mc_button_sized(ui, t(lang, "Opções...", "Options..."), true, Vec2::new(pair_w, 26.0))
                .clicked()
            {
                self.open_options(Screen::Paused, OptionsPage::Main, state);
            }
            if self
                .mc_button_sized(ui, t(lang, "Abrir em LAN", "Open to LAN"), true, Vec2::new(pair_w, 26.0))
                .clicked()
            {
                action = MenuAction::OpenLan;
            }
        });
        ui.vertical_centered(|ui| {
            self.mc_button_sized(ui, t(lang, "Mods", "Mods"), false, Vec2::new(col_w, 26.0))
                .on_hover_text(t(
                    lang,
                    "Mods chegam numa versão futura",
                    "Mods arrive in a future version",
                ));
        });
        // Vanilla pause has no Difficulty row (set at world creation).
        if self
            .mc_button_sized(
                ui,
                t(lang, "Salvar e voltar ao menu principal", "Save and Quit to Title"),
                true,
                Vec2::new(col_w, 26.0),
            )
            .clicked()
        {
            action = MenuAction::ExitToTitle;
        }
        action
    }

    fn show_dead_ui(&mut self, ui: &mut egui::Ui, state: &MenuUiState) -> MenuAction {
        let lang = self.effective_lang(state);
        let mut action = MenuAction::None;
        ui.colored_label(
            Color32::from_rgb(170, 0, 0),
            egui::RichText::new(t(lang, "Você morreu!", "You died!"))
                .size(24.0)
                .strong(),
        );
        ui.separator();
        // Vanilla DeathScreen: two centered 200px buttons (Respawn,
        // Title Screen) stacked below the dark-red title.
        ui.vertical_centered(|ui| {
            if self
                .mc_button_sized(ui, t(lang, "Renascer", "Respawn"), true, Vec2::new(200.0, 26.0))
                .clicked()
            {
                action = MenuAction::Respawn;
            }
            if self
                .mc_button_sized(ui, t(lang, "Tela inicial", "Title Screen"), true, Vec2::new(200.0, 26.0))
                .clicked()
            {
                action = MenuAction::ExitToTitle;
            }
        });
        action
    }

    fn show_inventory_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Context,
        state: &MenuUiState,
    ) -> MenuAction {
        let lang = self.effective_lang(state);
        let resources = InventoryResources {
            atlas: self.atlas_texture.id(),
            container: if state.chest.is_some() {
                self.container_sprites.chest.as_ref()
            } else if state.furnace {
                self.container_sprites.furnace.as_ref()
            } else if state.crafting_table {
                self.container_sprites.crafting_table.as_ref()
            } else {
                self.container_sprites.inventory.as_ref()
            },
            recipe_book: self.container_sprites.recipe_book.as_ref(),
            recipe_tab: self.container_sprites.recipe_tab.as_ref(),
            recipe_tab_selected: self.container_sprites.recipe_tab_selected.as_ref(),
            recipe_page_fwd: self.container_sprites.recipe_page_fwd.as_ref(),
            recipe_page_bwd: self.container_sprites.recipe_page_bwd.as_ref(),
            recipe_slot_ok: self.container_sprites.recipe_slot_ok.as_ref(),
            recipe_slot_bad: self.container_sprites.recipe_slot_bad.as_ref(),
            recipe_slot_hl: self.container_sprites.recipe_slot_hl.as_ref(),
            recipe_overlay: self.container_sprites.recipe_overlay.as_ref(),
            recipe_overlay_hl: self.container_sprites.recipe_overlay_hl.as_ref(),
            recipe_filter_on: self.container_sprites.recipe_filter_on.as_ref(),
            recipe_filter_off: self.container_sprites.recipe_filter_off.as_ref(),
            recipe_filter_on_hl: self.container_sprites.recipe_filter_on_hl.as_ref(),
            recipe_filter_off_hl: self.container_sprites.recipe_filter_off_hl.as_ref(),
            recipe_panel: self.container_sprites.recipe_panel.as_ref(),
            furnace_lit: self.container_sprites.furnace_lit.as_ref(),
            furnace_burn: self.container_sprites.furnace_burn.as_ref(),
            slot_ghost_armor: &self.container_sprites.slot_ghost_armor,
            slot_ghost_offhand: self.container_sprites.slot_ghost_offhand.as_ref(),
            slot: self.container_sprites.slot.as_ref(),
            slot_highlight_back: self.container_sprites.slot_highlight_back.as_ref(),
            slot_highlight_front: self.container_sprites.slot_highlight_front.as_ref(),
            creative_items_panel: self.container_sprites.creative_items_panel.as_ref(),
            creative_search_panel: self.container_sprites.creative_search_panel.as_ref(),
            creative_scroller: self.container_sprites.creative_scroller.as_ref(),
            creative_scroller_disabled: self
                .container_sprites
                .creative_scroller_disabled
                .as_ref(),
            creative_tab_top_selected: &self.container_sprites.creative_tab_top_selected,
            creative_tab_top_unselected: &self.container_sprites.creative_tab_top_unselected,
            creative_tab_bottom_selected: &self
                .container_sprites
                .creative_tab_bottom_selected,
            creative_tab_bottom_unselected: &self
                .container_sprites
                .creative_tab_bottom_unselected,
            skin: self.skin.as_ref(),
            skin_slim: self.skin_slim,
            block_models: &self.block_models,
            lang,
        };
        let mut ui_state = InventoryUiState {
            recipe_book_open: self.recipe_book_open,
            recipe_selected: self.recipe_selected,
            recipe_query: std::mem::take(&mut self.recipe_query),
            recipe_tab: self.recipe_tab,
            recipe_page: self.recipe_page,
            recipe_only_available: self.recipe_only_available,
            creative_query: std::mem::take(&mut self.creative_query),
            creative_tab: self.creative_tab,
            creative_page: self.creative_page,
            creative_scroll_acc: self.creative_scroll_acc,
            offhand: self.offhand,
        };
        let action = show_inventory_panel(ui, ctx, state, &resources, &mut ui_state);
        self.recipe_book_open = ui_state.recipe_book_open;
        self.recipe_selected = ui_state.recipe_selected;
        self.recipe_query = ui_state.recipe_query;
        self.recipe_tab = ui_state.recipe_tab;
        self.recipe_page = ui_state.recipe_page;
        self.recipe_only_available = ui_state.recipe_only_available;
        self.creative_query = ui_state.creative_query;
        self.creative_tab = ui_state.creative_tab;
        self.creative_page = ui_state.creative_page;
        self.creative_scroll_acc = ui_state.creative_scroll_acc;
        action
    }

    /// Replaces the offhand stack shown in the inventory's offhand slot.
    /// main owns the real offhand (it must, to swap with the cursor) and
    /// pushes it here on every frame; see `OFFHAND_SLOT_INDEX`.
    #[allow(dead_code)] // main.rs wiring is documented in the P1 inventory report
    pub fn set_offhand(&mut self, offhand: Option<ItemStack>) {
        self.offhand = offhand;
    }

    #[allow(dead_code)] // main.rs wiring is documented in the P1 inventory report
    pub fn offhand(&self) -> Option<ItemStack> {
        self.offhand
    }
}

// ---------------------------------------------------------------------
// Container screen. Free functions (not `GameMenu` methods) so the whole
// screen, hit rects and paint order can be driven in headless egui tests.
// ---------------------------------------------------------------------

/// Draw resources of the container panel (textures, block models, language).
struct InventoryResources<'a> {
    /// Atlas texture for flat item sprites and 3D block icons.
    atlas: egui::TextureId,
    /// Pack `gui/container/inventory.png` (or `crafting_table.png`).
    container: Option<&'a egui::TextureHandle>,
    /// Pack recipe-book button texture.
    recipe_book: Option<&'a egui::TextureHandle>,
    /// Pack recipe-book panel sprites (tabs, slots, arrows, overlay).
    recipe_tab: Option<&'a egui::TextureHandle>,
    recipe_tab_selected: Option<&'a egui::TextureHandle>,
    recipe_page_fwd: Option<&'a egui::TextureHandle>,
    recipe_page_bwd: Option<&'a egui::TextureHandle>,
    recipe_slot_ok: Option<&'a egui::TextureHandle>,
    recipe_slot_bad: Option<&'a egui::TextureHandle>,
    recipe_slot_hl: Option<&'a egui::TextureHandle>,
    recipe_overlay: Option<&'a egui::TextureHandle>,
    recipe_overlay_hl: Option<&'a egui::TextureHandle>,
    /// Recipe-book filter toggle sprites (26x16) + panel sheet slice.
    recipe_filter_on: Option<&'a egui::TextureHandle>,
    recipe_filter_off: Option<&'a egui::TextureHandle>,
    recipe_filter_on_hl: Option<&'a egui::TextureHandle>,
    recipe_filter_off_hl: Option<&'a egui::TextureHandle>,
    recipe_panel: Option<&'a egui::TextureHandle>,
    /// Furnace progress sprites + empty-slot ghost icons.
    furnace_lit: Option<&'a egui::TextureHandle>,
    furnace_burn: Option<&'a egui::TextureHandle>,
    slot_ghost_armor: &'a [Option<egui::TextureHandle>; 4],
    slot_ghost_offhand: Option<&'a egui::TextureHandle>,
    /// Base slot frame + hover highlight sprites (see ContainerSprites).
    slot: Option<&'a egui::TextureHandle>,
    slot_highlight_back: Option<&'a egui::TextureHandle>,
    slot_highlight_front: Option<&'a egui::TextureHandle>,
    /// Pack creative-inventory panel sheets (items / search variants).
    creative_items_panel: Option<&'a egui::TextureHandle>,
    creative_search_panel: Option<&'a egui::TextureHandle>,
    /// Pack creative scrollbar thumb (+ disabled variant).
    creative_scroller: Option<&'a egui::TextureHandle>,
    creative_scroller_disabled: Option<&'a egui::TextureHandle>,
    /// Pack creative tab sprites (26x32) by column, per strip/state.
    creative_tab_top_selected: &'a [Option<egui::TextureHandle>; 7],
    creative_tab_top_unselected: &'a [Option<egui::TextureHandle>; 7],
    creative_tab_bottom_selected: &'a [Option<egui::TextureHandle>; 7],
    creative_tab_bottom_unselected: &'a [Option<egui::TextureHandle>; 7],
    /// Player skin for the preview doll (`None` keeps the painted doll).
    skin: Option<&'a egui::TextureHandle>,
    skin_slim: bool,
    block_models: &'a std::collections::HashMap<Block, ResolvedModel>,
    lang: Lang,
}

/// Menu-owned UI state of the container panel that outlives one frame.
#[derive(Default)]
struct InventoryUiState {
    recipe_book_open: bool,
    recipe_selected: Option<usize>,
    recipe_query: String,
    recipe_tab: RecipeTab,
    recipe_page: usize,
    recipe_only_available: bool,
    creative_query: String,
    creative_tab: CreativeTab,
    creative_page: usize,
    /// Wheel accumulator (beta.5.3): pages turn only after enough
    /// accumulated scroll — the raw per-frame delta used to flip
    /// several pages per notch.
    creative_scroll_acc: f32,
    /// Offhand stack. main owns the real offhand (it holds the cursor) and
    /// pushes it here; see [`OFFHAND_SLOT_INDEX`].
    offhand: Option<ItemStack>,
}

/// Screen rects of one laid-out slot: `(18x18 frame, 16x16 item area)`.
fn slot_screen_rects(panel: Rect, scale: f32, slot: InvSlot) -> (Rect, Rect) {
    (
        tex_slot_frame(panel, scale, slot.item.min.x, slot.item.min.y),
        tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y),
    )
}

/// Paints the container panel and routes its slot presses. Returns the
/// first slot action of the frame (at most one slot can be under the
/// pointer), or `MenuAction::None`.
fn show_inventory_panel(
    ui: &mut egui::Ui,
    ctx: &Context,
    state: &MenuUiState,
    res: &InventoryResources,
    ui_state: &mut InventoryUiState,
) -> MenuAction {
    let crafting_table = state.crafting_table;
    // Creative inventory: palette replaces doll/crafting/book/main rows
    // (the crafting-table screen keeps the survival layout, like vanilla).
    let chest_mode = state.chest.is_some();
    let creative_palette = state.creative && !crafting_table && !state.furnace && !chest_mode;
    let furnace_mode = state.furnace;
    let screen = ctx.screen_rect();
    // Container panel (Java-style): native 176x166 texture px, drawn at up
    // to ~3x and clamped to the screen, or the procedural light-gray panel
    // with identical geometry when the pack has no container texture for
    // this screen. With the recipe book open the scale also reserves the
    // side panel's width so both fit.
    // Creative uses the vanilla 195x136 panel inside a 195x192 footprint
    // (the two tab strips stand 28 px proud of the panel); the survival
    // container keeps its 176x166 panel. The recipe book reserves width
    // beside either panel while open (it has no button in creative, so a
    // stuck-open book is ignored there, like vanilla).
    let show_book = ui_state.recipe_book_open && !creative_palette;
    let scale = if creative_palette {
        panel_scale_dims(screen, CREATIVE_PANEL_W, CREATIVE_FOOTPRINT_H, 0.0)
    } else if show_book {
        container_panel_scale_reserving(screen, RECIPE_BOOK_PANEL_W + 2.0)
    } else {
        container_panel_scale(screen)
    };
    let mut action = MenuAction::None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0 * scale;
        if show_book {
            show_recipe_book_panel(ui, state, scale, res, ui_state);
        }
        let footprint_size = if creative_palette {
            Vec2::new(CREATIVE_PANEL_W * scale, CREATIVE_FOOTPRINT_H * scale)
        } else {
            Vec2::new(CONTAINER_PANEL_W * scale, CONTAINER_PANEL_H * scale)
        };
        let (footprint, _panel_response) =
            ui.allocate_exact_size(footprint_size, egui::Sense::hover());
        // The creative panel rect sits 28 texture px below the footprint
        // top, leaving room for the strip of top tabs above it.
        let panel = if creative_palette {
            Rect::from_min_size(
                footprint.min + Vec2::new(0.0, CREATIVE_TAB_PROUD_H * scale),
                Vec2::new(CREATIVE_PANEL_W * scale, CREATIVE_PANEL_H * scale),
            )
        } else {
            footprint
        };
        // Creative paints its own panel (tab sheet for the active tab)
        // inside show_creative_palette, in vanilla draw order (unselected
        // tabs, panel, selected tab); it reports whether the procedural
        // bevel fallback is in use for the hotbar row below.
        let mut bevel = !creative_palette
            && !paint_container_panel(ui.painter(), panel, res.container, scale);

        if creative_palette {
            let (picked, creative_bevel) =
                show_creative_palette(ui, panel, scale, res, ui_state);
            bevel = creative_bevel;
            if let Some(stack) = picked {
                action = MenuAction::CreativePick(stack);
            }
        }

        if !crafting_table && !creative_palette && !furnace_mode && !chest_mode {
            let held = state.inventory.slots[state.inventory.selected.min(35)];
            paint_player_preview(
                ui.painter(),
                panel,
                scale,
                res.skin,
                res.skin_slim,
                held,
                res.atlas,
                res.block_models,
            );
        }

        // Recipe-book button: vanilla inventory position (x=152, y=62,
        // 20x18, right of the panel content); crafting table keeps its
        // v0.9 position left of the 3x3 grid. Click toggles the recipe
        // panel beside the container.
        if !creative_palette && !furnace_mode && !chest_mode {
        let (book_x, book_y) = if crafting_table {
            (8.0, 17.0)
        } else {
            (152.0, 62.0)
        };
        let book_rect = tex_rect(panel, scale, book_x, book_y, 20.0, 18.0);
        if recipe_book_button(ui, book_rect, res.lang, res.recipe_book, ui_state.recipe_book_open)
        {
            ui_state.recipe_book_open = !ui_state.recipe_book_open;
        }
        }

        // Crafting grid (2x2 plain, 3x3 on a crafting table) + result slot.
        // The 2x2 grid lives in craft_grid cells 0..4; the 3x3 in 0..9.
        let width = if crafting_table { 3usize } else { 2usize };
        let result = match_recipe(&state.craft_grid[..width * width], width);

        // Every slot in vanilla draw order (Java `AbstractContainerScreen`:
        // slot background, then the hover highlight, then the item and its
        // decorations). Presses act on press, like Java's slotClicked.
        for slot in inventory_slots(crafting_table) {
            // Creative palette owns the upper panel: only the hotbar row
            // (Inventory 0..9) stays interactive below it.
            if creative_palette
                && !matches!(slot.kind, InvSlotKind::Inventory(0..=8))
            {
                continue;
            }
            if (furnace_mode || chest_mode) && !matches!(slot.kind, InvSlotKind::Inventory(_)) {
                continue;
            }
            // In the creative panel the hotbar row is the baked row at
            // texture y=111 (item area y=112), not the survival y=142.
            let (frame, item) = if creative_palette {
                if let InvSlotKind::Inventory(index) = slot.kind {
                    let x = 9.0 + CONTAINER_SLOT * index as f32;
                    (
                        tex_slot_frame(panel, scale, x, 112.0),
                        tex_item_rect(panel, scale, x, 112.0),
                    )
                } else {
                    slot_screen_rects(panel, scale, slot)
                }
            } else {
                slot_screen_rects(panel, scale, slot)
            };
            let stack = match slot.kind {
                InvSlotKind::Inventory(index) => state.inventory.slots[index],
                InvSlotKind::Craft(cell) => state.craft_grid[cell],
                InvSlotKind::Result => result,
                InvSlotKind::Offhand => ui_state.offhand,
                InvSlotKind::Armor(_) => None,
            };
            let response = ui.interact(
                item,
                egui::Id::new(("inv-cell", slot.kind)),
                egui::Sense::click(),
            );
            // Press/hover are measured on the 16x16 item area (never the
            // 18x18 frame border), and purely geometrically, so a tooltip
            // above the slot never removes the highlight or swallows the
            // press.
            let hovered = pointer_over(ui, item);
            if bevel {
                paint_beveled_slot(ui.painter(), frame, scale, res.slot);
            }
            paint_slot_hover(ui.painter(), item, hovered, res.slot_highlight_back, res.slot_highlight_front);
            paint_slot_stack(ui.painter(), item, res.atlas, stack, res.block_models);
            // Empty armor/offhand slots carry their vanilla ghost icons
            // (helmet/chestplate/leggings/boots/shield slot sprites).
            if stack.is_none() {
                let ghost = match slot.kind {
                    InvSlotKind::Armor(index) => res.slot_ghost_armor[index.min(3)].as_ref(),
                    InvSlotKind::Offhand => res.slot_ghost_offhand,
                    _ => None,
                };
                if let Some(tex) = ghost {
                    ui.painter().image(tex.id(), item, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            }
            paint_stack_hover(&response, res.lang, stack);
            if slot.kind == InvSlotKind::Result && stack.is_none() {
                response
                    .clone()
                    .on_hover_text(t(res.lang, "Sem receita", "No recipe"));
            }
            if let Some(button) = pressed_slot_button(ui, item) {
                // An empty crafting result is a no-op (Java slotClicked).
                let pressed = if slot.kind == InvSlotKind::Result && result.is_none() {
                    MenuAction::None
                } else {
                    inventory_slot_action(slot.kind, button)
                };
                if action == MenuAction::None && pressed != MenuAction::None {
                    action = pressed;
                }
            }
            // 1-9 hotkey swap only with an empty cursor (cursor-stack
            // editing owns the mouse otherwise), on inventory slots.
            if let InvSlotKind::Inventory(index) = slot.kind {
                if hovered && state.cursor.is_none() && action == MenuAction::None {
                    for hotkey in 0..9 {
                        if let Some(key) = digit_key(hotkey) {
                            if ctx.input(|i| i.key_pressed(key)) {
                                action = MenuAction::InventoryHotkey { slot: index, hotkey };
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Furnace slots + progress sprites (input/fuel/output cells sit
        // outside `inventory_slots`); the main-inventory rows above stay
        // interactive in furnace mode, like vanilla.
        if furnace_mode {
            if let Some(furnace_action) = show_furnace_slots(ui, panel, scale, res, state) {
                if action == MenuAction::None {
                    action = furnace_action;
                }
            }
        }

        // Chest slots (27-cell grid above the player inventory); the
        // inventory rows above stay interactive in chest mode too.
        if chest_mode {
            if let Some(chest_action) = show_chest_slots(ui, panel, scale, res, state) {
                if action == MenuAction::None {
                    action = chest_action;
                }
            }
        }

        // Labels vanilla paints over the slots (`renderLabels`): the
        // "Crafting" title above the 2x2 grid and, only on the procedural
        // fallback panel, the arrow between the grid and the result slot
        // (the pack's inventory.png / crafting_table.png already contain
        // their arrows, so painting one over them would double it).
        let painter = ui.painter();
        let font = egui::FontId::proportional((8.0 * scale).clamp(7.0, 18.0));
        if !crafting_table && !creative_palette && !furnace_mode && !chest_mode {
            painter.text(
                tex_rect(panel, scale, 98.0, 5.0, 0.0, 0.0).min,
                Align2::LEFT_TOP,
                t(res.lang, "Criação", "Crafting"),
                font.clone(),
                Color32::from_rgb(64, 64, 64),
            );
        }
        // Container titles vanilla paints at (8,6) for block containers:
        // the crafting table and the furnace show their block name.
        let container_title = if chest_mode {
            Some(block_name(
                res.lang,
                if state.chest_is_barrel {
                    Block::Barrel
                } else {
                    Block::ChestSouth
                },
            ))
        } else if furnace_mode {
            Some(block_name(res.lang, Block::Furnace))
        } else if crafting_table {
            Some(block_name(res.lang, Block::CraftingTable))
        } else {
            None
        };
        if let Some(title_text) = container_title {
            painter.text(
                tex_rect(panel, scale, 8.0, 6.0, 0.0, 0.0).min,
                Align2::LEFT_TOP,
                title_text,
                font,
                Color32::from_rgb(64, 64, 64),
            );
        }
        // Vanilla chest screen also labels the player section
        // (`playerInventoryTitle` at (8, imageHeight-97) = y=71 for
        // the 3-row panel, just above the backpack rows at y=84).
        if chest_mode {
            painter.text(
                tex_rect(panel, scale, 8.0, 73.0, 0.0, 0.0).min,
                Align2::LEFT_TOP,
                t(res.lang, "Inventário", "Inventory"),
                egui::FontId::proportional((8.0 * scale).clamp(7.0, 18.0)),
                Color32::from_rgb(64, 64, 64),
            );
        }
        if bevel && !creative_palette && !furnace_mode && !chest_mode {
            let (shaft, head) = craft_arrow_geometry(crafting_table);
            // Mid gray, distinct from the 55 slot bevel so it stays
            // identifiable in tests.
            let arrow = Color32::from_rgb(90, 90, 90);
            let shaft = tex_rect(panel, scale, shaft.min.x, shaft.min.y, shaft.width(), shaft.height());
            painter.rect_filled(shaft, egui::CornerRadius::ZERO, arrow);
            let point = |p: Pos2| tex_rect(panel, scale, p.x, p.y, 0.0, 0.0).min;
            painter.add(egui::Shape::convex_polygon(
                head.iter().map(|&p| point(p)).collect(),
                arrow,
                Stroke::NONE,
            ));
        }
    });
    action
}

/// Procedural crafting arrow in texture px: `(shaft rect, head triangle)`
/// for the player inventory (between the 2x2 grid at x=98..132 and the
/// result at 154,28) and for the crafting table (between the 3x3 grid at
/// x=30..84 and the result at 124,35). Vanilla's arrow sprite is 22x15;
/// these stay clear of both result item areas. Pure geometry so both
/// coordinate sets are unit-tested.
fn craft_arrow_geometry(crafting_table: bool) -> (Rect, [Pos2; 3]) {
    if crafting_table {
        (
            Rect::from_min_size(Pos2::new(90.0, 41.0), Vec2::new(14.0, 3.0)),
            [Pos2::new(104.0, 36.0), Pos2::new(112.0, 42.5), Pos2::new(104.0, 49.0)],
        )
    } else {
        (
            Rect::from_min_size(Pos2::new(135.0, 37.0), Vec2::new(11.0, 3.0)),
            [Pos2::new(145.0, 33.0), Pos2::new(152.0, 38.5), Pos2::new(145.0, 44.0)],
        )
    }
}

/// Recipe-book side panel (left of the container, like the Java recipe
/// book): one clickable row per entry of [`RECIPE_BOOK_ENTRIES`], tinted
/// by ingredient availability (inventory + crafting grid) and outlined
/// when selected. Clicking a row only selects/highlights it: filling
/// the crafting grid is owned by the App (main.rs), which `menu.rs`
/// cannot mutate through `MenuUiState` (read-only grid), so no
/// `MenuAction` is emitted here.
/// Creative-inventory tabs, one per vanilla Java 1.21.11 group
/// (`CreativeModeTabs`): building/colored/natural/functional/redstone on
/// the top strip, tools/combat/food/ingredients/spawn eggs/operator on the
/// bottom strip, search right-aligned on the top strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CreativeTab {
    #[default]
    Building,
    Colored,
    Natural,
    Functional,
    Redstone,
    Tools,
    Combat,
    Food,
    Ingredients,
    Eggs,
    Op,
    Search,
}

impl CreativeTab {
    const ALL: [CreativeTab; 12] = [
        CreativeTab::Building,
        CreativeTab::Colored,
        CreativeTab::Natural,
        CreativeTab::Functional,
        CreativeTab::Redstone,
        CreativeTab::Tools,
        CreativeTab::Combat,
        CreativeTab::Food,
        CreativeTab::Ingredients,
        CreativeTab::Eggs,
        CreativeTab::Op,
        CreativeTab::Search,
    ];
}

fn creative_tab_name(lang: Lang, tab: CreativeTab) -> &'static str {
    match tab {
        CreativeTab::Building => t(lang, "Blocos de construção", "Building Blocks"),
        CreativeTab::Colored => t(lang, "Blocos coloridos", "Colored Blocks"),
        CreativeTab::Natural => t(lang, "Blocos naturais", "Natural Blocks"),
        CreativeTab::Functional => t(lang, "Blocos funcionais", "Functional Blocks"),
        CreativeTab::Redstone => t(lang, "Redstone", "Redstone Blocks"),
        CreativeTab::Tools => t(lang, "Ferramentas e utilidades", "Tools & Utilities"),
        CreativeTab::Combat => t(lang, "Combate", "Combat"),
        CreativeTab::Food => t(lang, "Comida e bebida", "Food & Drinks"),
        CreativeTab::Ingredients => t(lang, "Ingredientes", "Ingredients"),
        CreativeTab::Eggs => t(lang, "Ovos de invocação", "Spawn Eggs"),
        CreativeTab::Op => t(lang, "Utilitários de operador", "Operator Utilities"),
        CreativeTab::Search => t(lang, "Pesquisar itens", "Search Items"),
    }
}

/// Jar-style creative group for one placeable block, by registry name.
/// The vanilla grouping is the decompiled `CreativeModeTabs` item lists;
/// this is the name-shaped approximation over our registry.
fn block_creative_tab(block: Block) -> CreativeTab {
    let full = block.canonical_name();
    let name = full.strip_prefix("minecraft:").unwrap_or(full);
    let has = |needles: &[&str]| needles.iter().any(|n| name.contains(n));
    if matches!(
        name,
        "barrier"
            | "command_block"
            | "chain_command_block"
            | "repeating_command_block"
            | "structure_block"
            | "jigsaw"
            | "light"
    ) {
        return CreativeTab::Op;
    }
    if has(&[
        "wool",
        "carpet",
        "bed",
        "candle",
        "stained_glass",
        "terracotta",
        "concrete",
        "banner",
        "shulker_box",
        "glazed",
    ]) {
        return CreativeTab::Colored;
    }
    if has(&[
        "redstone",
        "repeater",
        "comparator",
        "piston",
        "observer",
        "lamp",
        "note_block",
        "lever",
        "tripwire",
        "target",
        "daylight_detector",
        "sculk_sensor",
        "calibrated",
        "lightning_rod",
        "button",
        "pressure_plate",
        "rail",
    ]) {
        return CreativeTab::Redstone;
    }
    if has(&[
        "crafting_table",
        "furnace",
        "chest",
        "barrel",
        "door",
        "trapdoor",
        "ladder",
        "sign",
        "bookshelf",
        "anvil",
        "cauldron",
        "campfire",
        "lantern",
        "grindstone",
        "stonecutter",
        "brewing",
        "enchanting",
        "beacon",
        "hopper",
        "dispenser",
        "dropper",
        "cartography",
        "fletching",
        "smithing",
        "loom",
        "composter",
        "lectern",
        "bell",
        "flower_pot",
        "decorated_pot",
        "spawner",
        "end_portal",
        "respawn_anchor",
        "conduit",
        "beehive",
        "bee_nest",
        "jukebox",
        "chain",
        "iron_bars",
        "scaffolding",
        "end_rod",
        "torch",
    ]) {
        return CreativeTab::Functional;
    }
    if has(&[
        "_log",
        "_wood",
        "leaves",
        "sapling",
        "grass_block",
        "dirt",
        "sand",
        "gravel",
        "ore",
        "flower",
        "mushroom",
        "cactus",
        "snow",
        "ice",
        "clay",
        "mud",
        "moss",
        "vine",
        "kelp",
        "seagrass",
        "coral",
        "bamboo",
        "sugar_cane",
        "lily_pad",
        "crimson",
        "warped",
        "netherrack",
        "soul_sand",
        "soul_soil",
        "magma",
        "obsidian",
        "calcite",
        "tuff",
        "dripstone",
        "amethyst",
        "budding",
        "sculk",
        "glow_lichen",
        "hanging_roots",
        "dripleaf",
        "azalea",
        "spore_blossom",
        "cave_vines",
        "roots",
        "pumpkin",
        "melon",
        "cocoa",
        "chorus",
        "nylium",
        "basalt",
        "blackstone",
        "prismarine",
        "sea_pickle",
        "dead_bush",
        "fern",
        "tall_grass",
        "wheat",
        "carrots",
        "potatoes",
        "beetroots",
        "sweet_berry",
        "nether_wart",
        "farmland",
        "podzol",
        "mycelium",
    ]) {
        return CreativeTab::Natural;
    }
    CreativeTab::Building
}

/// Creative group of one non-block item (vanilla `CreativeModeTabs`
/// grouping: tools/utilities, combat, food, ingredients, spawn eggs).
fn item_creative_tab(item: Item) -> CreativeTab {
    match item {
        Item::SpawnEgg(_) => CreativeTab::Eggs,
        Item::WoodenPickaxe
        | Item::StonePickaxe
        | Item::IronPickaxe
        | Item::DiamondPickaxe
        | Item::GoldenPickaxe
        | Item::WoodenAxe
        | Item::StoneAxe
        | Item::IronAxe
        | Item::DiamondAxe
        | Item::GoldenAxe
        | Item::WoodenShovel
        | Item::StoneShovel
        | Item::IronShovel
        | Item::DiamondShovel
        | Item::GoldenShovel
        | Item::WoodenHoe
        | Item::StoneHoe
        | Item::IronHoe
        | Item::DiamondHoe
        | Item::GoldenHoe
        | Item::FlintAndSteel => CreativeTab::Tools,
        Item::WoodenSword
        | Item::StoneSword
        | Item::IronSword
        | Item::DiamondSword
        | Item::GoldenSword
        | Item::Bow
        | Item::Arrow => CreativeTab::Combat,
        Item::Apple
        | Item::RottenFlesh
        | Item::RawPorkchop
        | Item::RawBeef
        | Item::RawChicken
        | Item::RawMutton
        | Item::CookedPorkchop
        | Item::CookedBeef
        | Item::CookedChicken
        | Item::CookedMutton
        | Item::SpiderEye => CreativeTab::Food,
        Item::Block(_) => CreativeTab::Building,
        _ => CreativeTab::Ingredients,
    }
}

/// Every non-block item the game knows (spawn eggs expand per species).
fn creative_items() -> Vec<Item> {
    vec![
        Item::Stick,
        Item::WoodenPickaxe,
        Item::StonePickaxe,
        Item::WoodenAxe,
        Item::StoneAxe,
        Item::Apple,
        Item::Coal,
        Item::RawIron,
        Item::RawCopper,
        Item::RawGold,
        Item::Redstone,
        Item::Lapis,
        Item::Diamond,
        Item::Emerald,
        Item::WoodenSword,
        Item::StoneSword,
        Item::Bow,
        Item::Arrow,
        Item::RottenFlesh,
        Item::Bone,
        Item::StringItem,
        Item::Gunpowder,
        Item::Leather,
        Item::Feather,
        Item::RawPorkchop,
        Item::RawBeef,
        Item::RawChicken,
        Item::RawMutton,
        Item::IronIngot,
        Item::CopperIngot,
        Item::GoldIngot,
        Item::Charcoal,
        Item::IronPickaxe,
        Item::IronAxe,
        Item::IronSword,
        Item::DiamondPickaxe,
        Item::DiamondAxe,
        Item::DiamondSword,
        Item::FlintAndSteel,
        Item::WoodenShovel,
        Item::WoodenHoe,
        Item::StoneShovel,
        Item::StoneHoe,
        Item::IronShovel,
        Item::IronHoe,
        Item::GoldenShovel,
        Item::GoldenHoe,
        Item::DiamondShovel,
        Item::DiamondHoe,
        Item::GoldenPickaxe,
        Item::GoldenAxe,
        Item::GoldenSword,
        Item::CookedPorkchop,
        Item::CookedBeef,
        Item::CookedChicken,
        Item::CookedMutton,
        Item::Honeycomb,
        Item::SlimeBall,
        Item::Quartz,
        Item::Flint,
        Item::TripWireHook,
        Item::EnderPearl,
        Item::Snowball,
        Item::BlazeRod,
        Item::GhastTear,
        Item::PhantomMembrane,
        Item::SpiderEye,
        Item::PrismarineShard,
    ]
}

/// Creative palette contents for a tab + search query (localized name
/// match): blocks grouped like the jar, then non-block items, then spawn
/// eggs. The Search tab holds everything. Pure; pinned by
/// `creative_palette_tabs_and_search`.
fn creative_palette(tab: CreativeTab, query: &str, lang: Lang) -> Vec<ItemStack> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<ItemStack> = Vec::new();
    let mut push = |item: Item, out: &mut Vec<ItemStack>| {
        if q.is_empty() || item_name(lang, item).to_lowercase().contains(&q) {
            out.push(ItemStack::new(item, if item.is_tool() { 1 } else { 64 }));
        }
    };
    // Blocks in vanilla registry order (the jar's `Blocks` declaration
    // order, see `block_order`), which is the order creative tabs list
    // them in.
    let mut blocks: Vec<Block> = voxel_skeleton::block::item_blocks()
        // Redstone wire is placed by the redstone ITEM (vanilla): the
        // block item would be a second redstone entry in the menu.
        .filter(|b| *b != Block::RedstoneDust)
        .filter(|b| tab == CreativeTab::Search || block_creative_tab(*b) == tab)
        .collect();
    blocks.sort_by_key(|b| voxel_skeleton::block_order::vanilla_index(b.canonical_name()));
    for b in blocks {
        push(Item::Block(b), &mut out);
    }
    for item in creative_items() {
        if tab == CreativeTab::Search || item_creative_tab(item) == tab {
            push(item, &mut out);
        }
    }
    for kind in voxel_skeleton::inventory::SPAWN_EGG_KINDS {
        if tab == CreativeTab::Search || tab == CreativeTab::Eggs {
            push(Item::SpawnEgg(kind), &mut out);
        }
    }
    out
}

/// Chest GUI slots (v0.35): the 3x9 grid at item (8+18c, 18+18r) —
/// vanilla `ChestMenu` slot coordinates inside the 176x166 panel
/// (title at (8,6), player backpack rows at y=84 like every other
/// container). Returns the slot action for this frame.
fn show_chest_slots(
    ui: &mut egui::Ui,
    panel: Rect,
    scale: f32,
    res: &InventoryResources,
    state: &MenuUiState,
) -> Option<MenuAction> {
    let Some(chest) = state.chest else {
        return None;
    };
    let painter = ui.painter().clone();
    let bevel = res.container.is_none();
    let mut action = None;
    for slot in 0..voxel_skeleton::inventory::CHEST_SLOTS {
        let col = (slot % 9) as f32;
        let row = (slot / 9) as f32;
        let x = 8.0 + CONTAINER_SLOT * col;
        let y = 18.0 + CONTAINER_SLOT * row;
        let frame = tex_rect(panel, scale, x - 1.0, y - 1.0, 18.0, 18.0);
        let item = tex_rect(panel, scale, x, y, 16.0, 16.0);
        if bevel {
            paint_beveled_slot(&painter, frame, scale, res.slot);
        }
        let response = ui.interact(
            item,
            egui::Id::new(("chest-cell", slot)),
            egui::Sense::click(),
        );
        paint_slot_hover(&painter, item, pointer_over(ui, item), res.slot_highlight_back, res.slot_highlight_front);
        paint_slot_stack(&painter, item, res.atlas, chest[slot], res.block_models);
        paint_stack_hover(&response, res.lang, chest[slot]);
        if let Some(button) = pressed_slot_button(ui, item) {
            action = Some(MenuAction::ChestSlotClick { slot, button });
        }
    }
    action
}

/// Furnace GUI slots (input top, fuel bottom-left, output right) plus
/// flame/arrow progress fills painted from the jar progress sprites
/// (`gui/sprites/container/furnace/lit_progress.png` 14x14 at panel
/// (56,36) growing upward from the bottom, `burn_progress.png` 24x16
/// at (79,34) filling left-to-right; placements verified pixel-exact
/// against the baked outlines in `gui/container/furnace.png`).
/// Returns the slot action for this frame.
fn show_furnace_slots(
    ui: &mut egui::Ui,
    panel: Rect,
    scale: f32,
    res: &InventoryResources,
    state: &MenuUiState,
) -> Option<MenuAction> {
    let painter = ui.painter().clone();
    let bevel = res.container.is_none();
    let cells: [(u8, f32, f32, Option<ItemStack>); 3] = [
        (0, 56.0, 17.0, state.furnace_input),
        (1, 56.0, 53.0, state.furnace_fuel),
        (2, 116.0, 35.0, state.furnace_output),
    ];
    let mut action = None;
    for (which, x, y, stack) in cells {
        let frame = tex_rect(panel, scale, x - 1.0, y - 1.0, 18.0, 18.0);
        let item = tex_rect(panel, scale, x, y, 16.0, 16.0);
        if bevel {
            paint_beveled_slot(&painter, frame, scale, res.slot);
        }
        let response = ui.interact(
            item,
            egui::Id::new(("furnace-cell", which)),
            egui::Sense::click(),
        );
        paint_slot_hover(&painter, item, pointer_over(ui, item), res.slot_highlight_back, res.slot_highlight_front);
        paint_slot_stack(&painter, item, res.atlas, stack, res.block_models);
        paint_stack_hover(&response, res.lang, stack);
        if let Some(button) = pressed_slot_button(ui, item) {
            action = Some(MenuAction::FurnaceSlotClick { which, button });
        }
    }
    // Lit flame: 14x14 at (56,36), height = burn fraction, anchored to
    // the bottom (sprite UV cropped to its bottom slice).
    let burn = state.furnace_burn.clamp(0.0, 1.0);
    if burn > 0.0 {
        let full = tex_rect(panel, scale, 56.0, 36.0, 14.0, 14.0);
        let shown = Rect::from_min_max(
            Pos2::new(full.left(), full.bottom() - full.height() * burn),
            full.right_bottom(),
        );
        match res.furnace_lit {
            Some(tex) => {
                let uv = Rect::from_min_max(
                    Pos2::new(0.0, 1.0 - burn),
                    Pos2::new(1.0, 1.0),
                );
                painter.image(tex.id(), shown, uv, Color32::WHITE);
            }
            None => {
                // Procedural flame: orange teardrop polygon clipped to
                // the shown height (the panel outline sits behind it).
                let clipped = painter.with_clip_rect(shown);
                let cx = full.center().x;
                let flame = vec![
                    Pos2::new(cx - 4.0 * scale, full.bottom()),
                    Pos2::new(cx - 5.0 * scale, full.bottom() - 6.0 * scale),
                    Pos2::new(cx - 1.0 * scale, full.bottom() - 10.0 * scale),
                    Pos2::new(cx + 1.5 * scale, full.bottom() - 7.0 * scale),
                    Pos2::new(cx + 4.0 * scale, full.bottom() - 4.0 * scale),
                    Pos2::new(cx + 3.0 * scale, full.bottom()),
                ];
                clipped.add(egui::Shape::convex_polygon(
                    flame,
                    Color32::from_rgb(255, 140, 0),
                    Stroke::NONE,
                ));
            }
        }
    }
    // Burn arrow: 24x16 at (79,34), width = cook fraction (sprite UV
    // cropped to its left slice).
    let cook = state.furnace_cook.clamp(0.0, 1.0);
    if cook > 0.0 {
        let full = tex_rect(panel, scale, 79.0, 34.0, 24.0, 16.0);
        let shown = Rect::from_min_size(
            full.min,
            Vec2::new(full.width() * cook, full.height()),
        );
        match res.furnace_burn {
            Some(tex) => {
                let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(cook, 1.0));
                painter.image(tex.id(), shown, uv, Color32::WHITE);
            }
            None => {
                // Procedural arrow (shaft + head) clipped to the shown
                // width, matching the baked panel outline.
                let clipped = painter.with_clip_rect(shown);
                let (sx, sy) = (full.min.x, full.min.y);
                let u = |x: f32| sx + x * scale;
                let v = |y: f32| sy + y * scale;
                let shaft = Rect::from_min_max(Pos2::new(u(1.0), v(7.0)), Pos2::new(u(17.0), v(10.0)));
                clipped.rect_filled(shaft, egui::CornerRadius::ZERO, Color32::from_rgb(104, 104, 104));
                clipped.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(u(15.0), v(1.0)),
                        Pos2::new(u(23.0), v(8.0)),
                        Pos2::new(u(15.0), v(15.0)),
                    ],
                    Color32::from_rgb(104, 104, 104),
                    Stroke::NONE,
                ));
            }
        }
    }
    action
}

/// Vanilla (Java 1.21.11 `CreativeModeInventoryScreen`) placement of one
/// creative tab, in panel texture px: `(top_strip, column, tab_index,
/// right_aligned)` with column 0-based and tab_index 1-based (the `_N`
/// sprite suffix). Our tabs keep their enum semantics and map onto
/// vanilla slots: All = Search (top, right aligned like Java), Blocks =
/// Building Blocks (top column 0), Tools = Tools & Utilities (bottom
/// column 0), Eggs = Spawn Eggs (bottom column 1), Food = Food & Drinks
/// (bottom column 2).
/// Vanilla (`CreativeModeInventoryScreen`) placement of one creative tab
/// on the tab strips: `(top_strip, column, right_aligned)` with the
/// column 0-based. The `_N` tab sprite is `column + 1` (`getTabX` /
/// `getTabY` in the jar).
fn creative_tab_placement(tab: CreativeTab) -> (bool, usize, bool) {
    match tab {
        CreativeTab::Building => (true, 0, false),
        CreativeTab::Colored => (true, 1, false),
        CreativeTab::Natural => (true, 2, false),
        CreativeTab::Functional => (true, 3, false),
        CreativeTab::Redstone => (true, 4, false),
        CreativeTab::Search => (true, 6, true),
        CreativeTab::Tools => (false, 0, false),
        CreativeTab::Combat => (false, 1, false),
        CreativeTab::Food => (false, 2, false),
        CreativeTab::Ingredients => (false, 3, false),
        CreativeTab::Eggs => (false, 4, false),
        CreativeTab::Op => (false, 5, false),
    }
}

/// Tab sprite rect (26x32) in panel texture px. Vanilla `getTabX`:
/// left tabs `x = 27 * column`; right-aligned tabs
/// `x = 195 - 27 * (7 - column) + 1`. Y: top strip at panel y-32,
/// bottom strip at panel y+136 (Java `getTabY`), so the strips sit
/// fully outside the panel.
fn creative_tab_rect(panel: Rect, scale: f32, tab: CreativeTab) -> Rect {
    let (top, column, right) = creative_tab_placement(tab);
    let x = if right {
        CREATIVE_PANEL_W - 27.0 * (7.0 - column as f32) + 1.0
    } else {
        27.0 * column as f32
    };
    let y = if top { -28.0 } else { CREATIVE_PANEL_H - 4.0 };
    tex_rect(panel, scale, x, y, 26.0, 32.0)
}

/// Paints the creative panel sheet (195x136 top-left slice of its
/// 256x256 sheet, or the full image for a trimmed pack sheet), or the
/// procedural light-gray panel with identical geometry when the pack
/// has no sheet for this tab. Returns true when a texture was drawn
/// (the baked slot grid then needs no bevel cells).
fn paint_creative_panel(
    painter: &egui::Painter,
    panel: Rect,
    tex: Option<&egui::TextureHandle>,
    scale: f32,
) -> bool {
    if let Some(tex) = tex {
        let src = tex.size_vec2();
        if src.x > 0.0 && src.y > 0.0 {
            let (u1, v1) = if src.x >= CREATIVE_PANEL_W && src.y >= CREATIVE_PANEL_H {
                (CREATIVE_PANEL_W / src.x, CREATIVE_PANEL_H / src.y)
            } else {
                (1.0, 1.0)
            };
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(u1, v1));
            painter.image(tex.id(), panel, uv, Color32::WHITE);
            return true;
        }
    }
    painter.rect_filled(
        panel,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(198, 198, 198),
    );
    painter.rect_stroke(
        panel,
        egui::CornerRadius::ZERO,
        Stroke::new(scale.clamp(1.0, 3.0), Color32::from_rgb(85, 85, 85)),
        egui::StrokeKind::Inside,
    );
    false
}

/// Paints one creative tab: its pack sprite (selected variant for the
/// active tab) or the procedural plate when the pack lacks the sprite,
/// plus the tab's representative item icon at the vanilla offset
/// (x+5, y+7 on the top strip, x+5, y+9 on the bottom strip, 16x16).
/// The Search tab's compass has no `Item` variant here, so it keeps
/// the procedural compass glyph; the other tabs draw their real item
/// icons (building blocks = stone bricks, tools = iron pickaxe,
/// food = apple).
fn paint_creative_tab(
    painter: &egui::Painter,
    panel: Rect,
    scale: f32,
    res: &InventoryResources,
    tab: CreativeTab,
    active: bool,
) {
    let rect = creative_tab_rect(panel, scale, tab);
    let (top, column, _right) = creative_tab_placement(tab);
    let index = column + 1;
    let sprite = match (top, active) {
        (true, true) => res.creative_tab_top_selected[index - 1].as_ref(),
        (true, false) => res.creative_tab_top_unselected[index - 1].as_ref(),
        (false, true) => res.creative_tab_bottom_selected[index - 1].as_ref(),
        (false, false) => res.creative_tab_bottom_unselected[index - 1].as_ref(),
    };
    if !paint_sprite_opt(painter, sprite, rect, Color32::WHITE) {
        painter.rect_filled(
            rect,
            egui::CornerRadius::ZERO,
            if active {
                Color32::from_rgb(198, 198, 198)
            } else {
                Color32::from_rgb(139, 139, 139)
            },
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::ZERO,
            Stroke::new(scale.clamp(1.0, 3.0), Color32::from_rgb(85, 85, 85)),
            egui::StrokeKind::Inside,
        );
    }
    let icon_y = if top { 7.0 } else { 9.0 };
    let icon = Rect::from_min_size(
        rect.min + Vec2::new(5.0, icon_y) * scale,
        Vec2::splat(16.0) * scale,
    );
    match tab {
        CreativeTab::Search => {
            paint_recipe_tab_icon(painter, RecipeTab::All, icon.center(), scale * 0.8)
        }
        CreativeTab::Building => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::StoneBricks), 1),
            res.block_models,
        ),
        CreativeTab::Colored => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::Candle), 1),
            res.block_models,
        ),
        CreativeTab::Natural => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::Grass), 1),
            res.block_models,
        ),
        CreativeTab::Functional => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::CraftingTable), 1),
            res.block_models,
        ),
        CreativeTab::Redstone => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::RedstoneDust), 1),
            res.block_models,
        ),
        CreativeTab::Tools => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::IronPickaxe, 1),
            res.block_models,
        ),
        CreativeTab::Combat => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::IronSword, 1),
            res.block_models,
        ),
        CreativeTab::Food => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Apple, 1),
            res.block_models,
        ),
        CreativeTab::Ingredients => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::IronIngot, 1),
            res.block_models,
        ),
        CreativeTab::Eggs => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(
                Item::SpawnEgg(voxel_skeleton::entity::EntityKind::Zombie),
                1,
            ),
            res.block_models,
        ),
        CreativeTab::Op => paint_item_icon(
            painter,
            res.atlas,
            icon,
            ItemStack::new(Item::Block(Block::Bedrock), 1),
            res.block_models,
        ),
    }
}

/// Creative inventory screen in vanilla 1.21.11 layout, measured from
/// the pack sheets (`tab_items.png` / `tab_item_search.png`, 195x136):
/// two tab strips (top: Search/Building, bottom: Tools/Food) around
/// the panel, the group title at panel (8,6) (or the search field at
/// (82,6,80x9) on the Search tab, over the sheet's baked recess at
/// (80,4,90x12)), a baked 9x5 slot grid with item areas at
/// (9+18c, 18+18r), the scrollbar track at x=175 (y 18..130, thumb
/// 12x15 travelling 95 px), and the player's hotbar row baked at
/// frame y=111 (painted/interacted by the slot loop). Draw order is
/// vanilla: unselected tabs, panel sheet, search/title, grid items,
/// scrollbar thumb, selected tab. Returns the picked stack for this
/// frame's click (if any) and whether the procedural bevel fallback
/// is in use (no panel sheet in the pack). Paging is by scrollbar
/// (click/drag) and mouse wheel over the grid, like vanilla; the
/// search query and page reset on tab/search changes as before.
fn show_creative_palette(
    ui: &mut egui::Ui,
    panel: Rect,
    scale: f32,
    res: &InventoryResources,
    ui_state: &mut InventoryUiState,
) -> (Option<ItemStack>, bool) {
    let lang = res.lang;
    let painter = ui.painter().clone();
    let active_tab = ui_state.creative_tab;

    // Tab buttons (full 26x32 sprite rects; vanilla hit test).
    let mut clicked_tab = None;
    for (i, tab) in CreativeTab::ALL.iter().enumerate() {
        let rect = creative_tab_rect(panel, scale, *tab);
        let resp = ui.interact(
            rect,
            egui::Id::new(("creative-tab", i)),
            egui::Sense::click(),
        );
        if resp.clicked() {
            clicked_tab = Some(*tab);
        }
        resp.on_hover_text(creative_tab_name(lang, *tab));
    }
    if let Some(tab) = clicked_tab {
        ui_state.creative_tab = tab;
        ui_state.creative_page = 0;
    }
    let active_tab = ui_state.creative_tab;

    // Unselected tabs first (the panel sheet covers their merged edge).
    for tab in CreativeTab::ALL {
        if tab != active_tab {
            paint_creative_tab(&painter, panel, scale, res, tab, false);
        }
    }

    // Panel sheet for the active tab (Search tab = search sheet).
    let panel_tex = if active_tab == CreativeTab::Search {
        res.creative_search_panel
    } else {
        res.creative_items_panel
    };
    let bevel = !paint_creative_panel(&painter, panel, panel_tex, scale);

    // Title (item-group tabs) or search field (Search tab), vanilla spots.
    if active_tab == CreativeTab::Search {
        let field = tex_rect(panel, scale, 82.0, 6.0, 80.0, 9.0);
        if bevel {
            // Procedural fallback: the dark recess the sheet bakes in.
            let recess = tex_rect(panel, scale, 80.0, 4.0, 90.0, 12.0);
            painter.rect_filled(
                recess,
                egui::CornerRadius::ZERO,
                Color32::from_rgb(139, 139, 139),
            );
            painter.rect_stroke(
                recess,
                egui::CornerRadius::ZERO,
                Stroke::new(scale.clamp(1.0, 3.0), Color32::from_rgb(55, 55, 55)),
                egui::StrokeKind::Inside,
            );
        }
        let query_resp = ui.put(
            field,
            egui::TextEdit::singleline(&mut ui_state.creative_query)
                .hint_text(t(lang, "Pesquisar itens", "Search Items"))
                .text_color(Color32::WHITE)
                .background_color(Color32::TRANSPARENT)
                .frame(false),
        );
        if query_resp.changed() {
            ui_state.creative_page = 0;
        }
    } else {
        let font = egui::FontId::proportional((8.0 * scale).clamp(7.0, 18.0));
        painter.text(
            tex_rect(panel, scale, 8.0, 6.0, 0.0, 0.0).min,
            Align2::LEFT_TOP,
            creative_tab_name(lang, active_tab),
            font,
            Color32::from_rgb(64, 64, 64),
        );
    }

    // Palette grid: 9x5 baked cells (item areas at (9+18c, 18+18r)).
    let items = creative_palette(ui_state.creative_tab, &ui_state.creative_query, lang);
    let pages = items.len().div_ceil(45).max(1);
    if ui_state.creative_page >= pages {
        ui_state.creative_page = pages - 1;
    }
    // Procedural fallback only: bevel recesses under the icons (with a
    // pack sheet the cells are already baked into the panel art).
    if bevel {
        for slot_i in 0..45usize {
            let col = (slot_i % 9) as f32;
            let row = (slot_i / 9) as f32;
            let cell = tex_rect(
                panel,
                scale,
                8.0 + 18.0 * col,
                17.0 + 18.0 * row,
                18.0,
                18.0,
            );
            paint_beveled_slot(&painter, cell, scale, res.slot);
        }
    }
    let mut picked = None;
    for (slot_i, stack) in items
        .iter()
        .skip(ui_state.creative_page * 45)
        .take(45)
        .enumerate()
    {
        let col = (slot_i % 9) as f32;
        let row = (slot_i / 9) as f32;
        let cell = tex_rect(
            panel,
            scale,
            8.0 + 18.0 * col,
            17.0 + 18.0 * row,
            18.0,
            18.0,
        );
        let resp = ui.interact(
            cell,
            egui::Id::new(("creative-cell", slot_i)),
            egui::Sense::click(),
        );
        if resp.hovered() {
            painter.rect_filled(cell, egui::CornerRadius::ZERO, Color32::from_white_alpha(60));
        }
        let icon = tex_rect(
            panel,
            scale,
            9.0 + 18.0 * col,
            18.0 + 18.0 * row,
            16.0,
            16.0,
        );
        paint_item_icon(&painter, res.atlas, icon, *stack, res.block_models);
        if resp.clicked() {
            picked = Some(*stack);
        }
        resp.on_hover_text(item_name(lang, stack.item));
    }

    // Scrollbar: track x=175, y 18..130 (112 tall); thumb 12x15 at
    // x=175 travelling 95 px (112-17). Vanilla drag centres the thumb
    // on the pointer (offset 7.5, travel 97). Click/drag on the track
    // pages; the wheel over the grid pages one page per notch.
    let track = tex_rect(panel, scale, 175.0, 18.0, 12.0, 112.0);
    let frac = if pages > 1 {
        ui_state.creative_page as f32 / (pages - 1) as f32
    } else {
        0.0
    };
    let thumb = tex_rect(panel, scale, 175.0, 18.0 + 95.0 * frac, 12.0, 15.0);
    let thumb_tex = if pages > 1 {
        res.creative_scroller
    } else {
        res.creative_scroller_disabled
    };
    if !paint_sprite_opt(&painter, thumb_tex, thumb, Color32::WHITE) {
        painter.rect_filled(
            thumb,
            egui::CornerRadius::ZERO,
            if pages > 1 {
                Color32::from_rgb(198, 198, 198)
            } else {
                Color32::from_rgb(139, 139, 139)
            },
        );
        painter.rect_stroke(
            thumb,
            egui::CornerRadius::ZERO,
            Stroke::new(scale.clamp(1.0, 3.0), Color32::from_rgb(85, 85, 85)),
            egui::StrokeKind::Inside,
        );
    }
    if pages > 1 {
        let track_resp = ui.interact(
            track,
            egui::Id::new("creative-scrollbar"),
            egui::Sense::click_and_drag(),
        );
        if track_resp.clicked() || track_resp.dragged() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let rel_y = (pos.y - panel.min.y) / scale;
                let drag_frac = ((rel_y - 18.0 - 7.5) / 97.0).clamp(0.0, 1.0);
                ui_state.creative_page =
                    (drag_frac * (pages - 1) as f32).round() as usize;
            }
        }
        let grid = tex_rect(panel, scale, 8.0, 17.0, 162.0, 90.0);
        if pointer_over(ui, grid) {
            // Accumulated wheel travel: one page per 100 units of
            // smooth scroll (a single notch used to blow through
            // several pages across the smoothing frames).
            ui_state.creative_scroll_acc += ui.input(|i| i.smooth_scroll_delta.y);
            ui_state.creative_scroll_acc =
                ui_state.creative_scroll_acc.clamp(-150.0, 150.0);
            while ui_state.creative_scroll_acc >= 100.0 {
                if ui_state.creative_page > 0 {
                    ui_state.creative_page -= 1;
                }
                ui_state.creative_scroll_acc -= 100.0;
            }
            while ui_state.creative_scroll_acc <= -100.0 {
                if ui_state.creative_page + 1 < pages {
                    ui_state.creative_page += 1;
                }
                ui_state.creative_scroll_acc += 100.0;
            }
        }
    }

    // Selected tab last, over the panel edge (its open side merges).
    paint_creative_tab(&painter, panel, scale, res, active_tab, true);

    (picked, bevel)
}

fn show_recipe_book_panel(
    ui: &mut egui::Ui,
    state: &MenuUiState,
    scale: f32,
    res: &InventoryResources,
    ui_state: &mut InventoryUiState,
) {
    let lang = res.lang;
    let (panel, _panel_response) = ui.allocate_exact_size(
        Vec2::new(RECIPE_BOOK_PANEL_W * scale, CONTAINER_PANEL_H * scale),
        egui::Sense::hover(),
    );
    let painter = ui.painter().clone();
    // Vanilla recipe-book panel: the pack's `gui/recipe_book.png`
    // 147x166 panel slice (28px tab column to its left) when present,
    // else the procedural light bevel + dark inner field.
    let panel_tex_painted = match res.recipe_panel {
        Some(tex) => {
            painter.rect_filled(
                panel,
                egui::CornerRadius::ZERO,
                Color32::from_rgb(198, 198, 198),
            );
            let slice = Rect::from_min_size(
                panel.min + Vec2::new(28.0 * scale, 0.0),
                Vec2::new(147.0 * scale, CONTAINER_PANEL_H * scale),
            );
            let src = tex.size_vec2();
            let uv = if src.x >= 148.0 && src.y >= 167.0 {
                Rect::from_min_max(
                    Pos2::ZERO,
                    Pos2::new(148.0 / src.x, 167.0 / src.y),
                )
            } else {
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
            };
            painter.image(tex.id(), slice, uv, Color32::WHITE);
            true
        }
        None => false,
    };
    if !panel_tex_painted {
        painter.rect_filled(
            panel,
            egui::CornerRadius::ZERO,
            Color32::from_rgb(198, 198, 198),
        );
        let field = Rect::from_min_size(
            panel.min + Vec2::splat(3.0 * scale),
            Vec2::new(
                (RECIPE_BOOK_PANEL_W - 6.0) * scale,
                (CONTAINER_PANEL_H - 6.0) * scale,
            ),
        );
        painter.rect_filled(
            field,
            egui::CornerRadius::ZERO,
            Color32::from_rgb(56, 56, 56),
        );
    }
    // Category tabs down the left edge (vanilla order: search/all, tools,
    // building blocks, survival, redstone).
    for (i, tab) in RecipeTab::ALL.iter().enumerate() {
        let rect = tex_rect(panel, scale, 0.0, 8.0 + 30.0 * i as f32, 28.0, 28.0);
        let active = ui_state.recipe_tab == *tab;
        let resp = ui.interact(
            rect,
            egui::Id::new(("recipe-tab", i)),
            egui::Sense::click(),
        );
        let tab_tex = if active {
            res.recipe_tab_selected
        } else {
            res.recipe_tab
        };
        if !paint_sprite_opt(&painter, tab_tex, rect, Color32::WHITE) {
            painter.rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                if active {
                    Color32::from_rgb(150, 150, 150)
                } else {
                    Color32::from_rgb(198, 198, 198)
                },
            );
            painter.rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                Stroke::new(1.0, Color32::from_rgb(85, 85, 85)),
                egui::StrokeKind::Inside,
            );
        }
        paint_recipe_tab_icon(&painter, *tab, rect.center(), scale);
        if resp.clicked() {
            ui_state.recipe_tab = *tab;
            ui_state.recipe_page = 0;
        }
        resp.on_hover_text(recipe_tab_name(lang, *tab));
    }
    // Search field (dark, white text) and the craftable-only toggle
    // (red X; vanilla draws the filter item beside it).
    let search_rect = tex_rect(panel, scale, 36.0, 8.0, 92.0, 18.0);
    painter.rect_filled(
        search_rect,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(16, 16, 16),
    );
    // Magnifier glyph at the field's left (vanilla search icon spot).
    {
        let c = search_rect.left_center() + Vec2::new(8.0 * scale, -1.0 * scale);
        let ink = Color32::from_rgb(160, 200, 255);
        painter.circle_stroke(c, 3.5 * scale, Stroke::new(1.5 * scale, ink));
        painter.line_segment(
            [
                c + Vec2::new(2.5 * scale, 2.5 * scale),
                c + Vec2::new(6.0 * scale, 6.0 * scale),
            ],
            Stroke::new(1.5 * scale, ink),
        );
    }
    let search_text_rect = Rect::from_min_size(
        search_rect.min + Vec2::new(16.0 * scale, 0.0),
        Vec2::new(search_rect.width() - 16.0 * scale, search_rect.height()),
    );
    let query_resp = ui.put(
        search_text_rect,
        egui::TextEdit::singleline(&mut ui_state.recipe_query)
            .hint_text(t(lang, "Pesquisar...", "Search..."))
            .text_color(Color32::WHITE)
            .background_color(Color32::from_rgb(16, 16, 16)),
    );
    if query_resp.changed() {
        ui_state.recipe_page = 0;
    }
    let toggle_rect = tex_rect(panel, scale, 132.0, 8.0, 26.0, 16.0);
    let toggle_resp = ui.interact(
        toggle_rect,
        egui::Id::new("recipe-only-available"),
        egui::Sense::click(),
    );
    // Vanilla filter button sprites are exactly 26x16
    // (`filter_enabled/disabled[_highlighted]`); the 24x24 crafting
    // overlay is only a fallback for packs missing the filter set.
    let filter_tex = if ui_state.recipe_only_available {
        if toggle_resp.hovered() {
            res.recipe_filter_on_hl.or(res.recipe_filter_on)
        } else {
            res.recipe_filter_on
        }
    } else if toggle_resp.hovered() {
        res.recipe_filter_off_hl.or(res.recipe_filter_off)
    } else {
        res.recipe_filter_off
    };
    let overlay_tex = filter_tex.or(if ui_state.recipe_only_available || toggle_resp.hovered() {
        res.recipe_overlay_hl.or(res.recipe_overlay)
    } else {
        res.recipe_overlay
    });
    if !paint_sprite_opt(&painter, overlay_tex, toggle_rect, Color32::WHITE) {
        painter.rect_filled(
            toggle_rect,
            egui::CornerRadius::ZERO,
            Color32::from_rgb(56, 56, 56),
        );
        painter.rect_stroke(
            toggle_rect,
            egui::CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_rgb(85, 85, 85)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            toggle_rect.left_center() + Vec2::new(4.0 * scale, 0.0),
            Align2::LEFT_CENTER,
            "x",
            egui::FontId::proportional((12.0 * scale).clamp(8.0, 18.0)),
            Color32::from_rgb(255, 64, 48),
        );
        if ui_state.recipe_only_available {
            painter.rect_stroke(
                toggle_rect,
                egui::CornerRadius::ZERO,
                Stroke::new((2.0 * scale).clamp(1.0, 4.0), Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
    }
    if toggle_resp.clicked() {
        ui_state.recipe_only_available = !ui_state.recipe_only_available;
        ui_state.recipe_page = 0;
    }
    // Recipe grid: 5×4 slots per page on the dark field. Border tint
    // follows vanilla: light when the ingredients are all present,
    // dark red when they are not; the selected recipe gets a white rim.
    let visible = recipe_book_visible(
        ui_state.recipe_tab,
        &ui_state.recipe_query,
        ui_state.recipe_only_available,
        lang,
        &state.inventory,
        &state.craft_grid,
    );
    let pages = recipe_book_pages(visible.len());
    if ui_state.recipe_page >= pages {
        ui_state.recipe_page = pages - 1;
    }
    let start = ui_state.recipe_page * RECIPE_BOOK_PAGE_SIZE;
    for (slot_i, &index) in visible
        .iter()
        .skip(start)
        .take(RECIPE_BOOK_PAGE_SIZE)
        .enumerate()
    {
        let entry = &RECIPE_BOOK_ENTRIES[index];
        let col = (slot_i % 5) as f32;
        let row_i = (slot_i / 5) as f32;
        let cell = tex_rect(
            panel,
            scale,
            52.0 + 18.0 * col,
            34.0 + 18.0 * row_i,
            18.0,
            18.0,
        );
        let response = ui.interact(
            cell,
            egui::Id::new(("recipe-book-cell", index)),
            egui::Sense::click(),
        );
        let available = recipe_available(entry, &state.inventory, &state.craft_grid);
        let is_selected = ui_state.recipe_selected == Some(index);
        let slot_tex = if available {
            res.recipe_slot_ok
        } else {
            res.recipe_slot_bad
        };
        if !paint_sprite_opt(&painter, slot_tex, cell, Color32::WHITE) {
            painter.rect_filled(
                cell,
                egui::CornerRadius::ZERO,
                Color32::from_rgb(84, 84, 84),
            );
            painter.rect_stroke(
                cell,
                egui::CornerRadius::ZERO,
                Stroke::new(
                    1.0,
                    if available {
                        Color32::from_rgb(216, 216, 216)
                    } else {
                        Color32::from_rgb(143, 47, 35)
                    },
                ),
                egui::StrokeKind::Inside,
            );
        }
        if response.hovered() {
            painter.rect_filled(cell, egui::CornerRadius::ZERO, Color32::from_white_alpha(40));
        }
        if is_selected
            && !paint_sprite_opt(&painter, res.recipe_slot_hl, cell, Color32::WHITE)
        {
            painter.rect_stroke(
                cell,
                egui::CornerRadius::ZERO,
                Stroke::new((2.0 * scale).clamp(1.0, 4.0), Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
        let icon = Rect::from_min_size(
            cell.min + Vec2::splat(1.0 * scale),
            Vec2::splat(16.0 * scale),
        );
        paint_item_icon(
            &painter,
            res.atlas,
            icon,
            ItemStack::new(entry.result, entry.result_count),
            res.block_models,
        );
        if response.clicked() {
            ui_state.recipe_selected = Some(index);
        }
        response.on_hover_text(recipe_tooltip(lang, entry, available));
    }
    // Pagination: "page/total" centered, triangle arrows on both sides
    // (vanilla draws the left one only past the first page).
    let page_font = egui::FontId::proportional((10.0 * scale).clamp(7.0, 16.0));
    let page_rect = tex_rect(panel, scale, 52.0, 144.0, 110.0, 16.0);
    painter.text(
        page_rect.center(),
        Align2::CENTER_CENTER,
        format!("{}/{}", ui_state.recipe_page + 1, pages),
        page_font,
        Color32::WHITE,
    );
    let arrow = |rect: Rect, right: bool, enabled: bool, painter: &egui::Painter| {
        let (x0, x1) = if right {
            (rect.left() + 3.0 * scale, rect.right() - 3.0 * scale)
        } else {
            (rect.right() - 3.0 * scale, rect.left() + 3.0 * scale)
        };
        let fill = if enabled {
            Color32::WHITE
        } else {
            Color32::from_gray(110)
        };
        painter.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(x0, rect.center().y - 5.0 * scale),
                Pos2::new(x1, rect.center().y),
                Pos2::new(x0, rect.center().y + 5.0 * scale),
            ],
            fill,
            Stroke::NONE,
        ));
    };
    if ui_state.recipe_page > 0 {
        let rect = tex_rect(panel, scale, 58.0, 144.0, 18.0, 16.0);
        if !paint_sprite_opt(&painter, res.recipe_page_bwd, rect, Color32::WHITE) {
            arrow(rect, false, true, &painter);
        }
        if ui.interact(rect, egui::Id::new("recipe-page-prev"), egui::Sense::click()).clicked() {
            ui_state.recipe_page -= 1;
        }
    }
    let next_rect = tex_rect(panel, scale, 146.0, 144.0, 18.0, 16.0);
    let has_next = ui_state.recipe_page + 1 < pages;
    if !paint_sprite_opt(
        &painter,
        res.recipe_page_fwd,
        next_rect,
        if has_next {
            Color32::WHITE
        } else {
            Color32::from_gray(110)
        },
    ) {
        arrow(next_rect, true, has_next, &painter);
    }
    if has_next
        && ui
            .interact(next_rect, egui::Id::new("recipe-page-next"), egui::Sense::click())
            .clicked()
    {
        ui_state.recipe_page += 1;
    }
}
/// Recipe-book category tabs (vanilla order: search/all, tools,
/// building blocks, survival, redstone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum RecipeTab {
    #[default]
    All,
    Tools,
    Blocks,
    Survival,
    Redstone,
}

impl RecipeTab {
    const ALL: [RecipeTab; 5] = [
        RecipeTab::All,
        RecipeTab::Tools,
        RecipeTab::Blocks,
        RecipeTab::Survival,
        RecipeTab::Redstone,
    ];
}

fn recipe_tab_name(lang: Lang, tab: RecipeTab) -> &'static str {
    match tab {
        RecipeTab::All => t(lang, "Tudo", "All"),
        RecipeTab::Tools => t(lang, "Ferramentas", "Tools"),
        RecipeTab::Blocks => t(lang, "Blocos", "Building blocks"),
        RecipeTab::Survival => t(lang, "Sobrevivência", "Survival"),
        RecipeTab::Redstone => t(lang, "Redstone", "Redstone"),
    }
}

/// Paints a pack sprite stretched over `rect` when present; returns
/// false (painting nothing) when absent so callers keep their fallback.
fn paint_sprite_opt(
    painter: &egui::Painter,
    tex: Option<&egui::TextureHandle>,
    rect: Rect,
    tint: Color32,
) -> bool {
    match tex {
        Some(t) => {
            painter.image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
            true
        }
        None => false,
    }
}

/// Procedural tab glyphs (compass / crossed tools / block / apple /
/// redstone diamond), shaded to read on the light tab plates.
fn paint_recipe_tab_icon(painter: &egui::Painter, tab: RecipeTab, center: Pos2, scale: f32) {
    let s = scale;
    let dark = Color32::from_rgb(40, 40, 40);
    match tab {
        RecipeTab::All => {
            painter.circle_stroke(center, 7.0 * s, Stroke::new(1.5 * s, dark));
            painter.line_segment(
                [
                    center - Vec2::new(3.0 * s, 3.0 * s),
                    center + Vec2::new(4.0 * s, -4.0 * s),
                ],
                Stroke::new(1.5 * s, Color32::from_rgb(200, 40, 40)),
            );
            painter.circle_filled(center, 1.5 * s, dark);
        }
        RecipeTab::Tools => {
            let d = 7.0 * s;
            painter.line_segment(
                [
                    center + Vec2::new(-d, d),
                    center + Vec2::new(d, -d),
                ],
                Stroke::new(2.5 * s, Color32::from_rgb(140, 100, 60)),
            );
            painter.line_segment(
                [
                    center + Vec2::new(-d, -d),
                    center + Vec2::new(d, d),
                ],
                Stroke::new(2.5 * s, Color32::from_rgb(110, 110, 110)),
            );
        }
        RecipeTab::Blocks => {
            let rect = Rect::from_center_size(center, Vec2::splat(14.0 * s));
            painter.rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                Color32::from_rgb(150, 110, 64),
            );
            painter.rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                Stroke::new(1.5 * s, dark),
                egui::StrokeKind::Inside,
            );
        }
        RecipeTab::Survival => {
            painter.circle_filled(
                center + Vec2::new(0.0, 2.0 * s),
                6.0 * s,
                Color32::from_rgb(200, 40, 40),
            );
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -3.0 * s),
                    center + Vec2::new(1.0 * s, -8.0 * s),
                ],
                Stroke::new(1.5 * s, Color32::from_rgb(100, 70, 40)),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(1.0 * s, -8.0 * s),
                    center + Vec2::new(7.0 * s, -7.0 * s),
                    center + Vec2::new(2.0 * s, -4.0 * s),
                ],
                Color32::from_rgb(70, 170, 60),
                Stroke::NONE,
            ));
        }
        RecipeTab::Redstone => {
            let d = 7.0 * s;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(0.0, -d),
                    center + Vec2::new(d, 0.0),
                    center + Vec2::new(0.0, d),
                    center + Vec2::new(-d, 0.0),
                ],
                Color32::from_rgb(255, 0, 0),
                Stroke::NONE,
            ));
        }
    }
}

/// Indices of the entries shown for a tab/query/filter combination, in
/// book order. Pure: availability comes from [`recipe_available`].
fn recipe_book_visible(
    tab: RecipeTab,
    query: &str,
    only_available: bool,
    lang: Lang,
    inventory: &Inventory,
    craft_grid: &[Option<ItemStack>; 9],
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    RECIPE_BOOK_ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, e)| tab == RecipeTab::All || e.tab == tab)
        .filter(|(_, e)| {
            q.is_empty() || item_name(lang, e.result).to_lowercase().contains(&q)
        })
        .filter(|(_, e)| !only_available || recipe_available(e, inventory, craft_grid))
        .map(|(i, _)| i)
        .collect()
}

/// Page count for `count` visible recipes (at least 1, like vanilla).
fn recipe_book_pages(count: usize) -> usize {
    count.div_ceil(RECIPE_BOOK_PAGE_SIZE).max(1)
}

/// Vanilla splash text (`gkm.render`): measured at the 8 px font, then
/// drawn rotated -20 deg with the pulsing scale, anchored at `anchor`
/// (already in points). `g` is points per GUI pixel. The shadow is the
/// vanilla quarter-brightness yellow, drawn in the rotated space.
fn draw_splash(painter: &egui::Painter, anchor: Pos2, text: &str, time: f64, g: f32) {
    let base = 10.0 * g; // the 8 px vanilla font
    let measured = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(base),
        Color32::YELLOW,
    );
    let width_gui = measured.size().x / g;
    let scale = splash_scale(splash_pulse(time * 1000.0), width_gui);
    let angle = -0.349_065_84_f32;
    let rot = egui::emath::Rot2::from_angle(angle);
    let pos = anchor + rot * Vec2::new(-width_gui / 2.0, -8.0) * (g * scale);
    let shadow = Color32::from_rgb(0x3F, 0x3F, 0x00);
    for (offset, color) in [
        (Vec2::splat(g * scale), shadow),
        (Vec2::ZERO, Color32::YELLOW),
    ] {
        let galley = painter.layout_no_wrap(
            text.to_string(),
            egui::FontId::proportional(base * scale),
            color,
        );
        let shape: egui::Shape = egui::epaint::TextShape::new(pos + rot * offset, galley, color)
            .with_angle(angle)
            .into();
        painter.add(shape);
    }
}

fn digit_key(index: usize) -> Option<Key> {
    match index {
        0 => Some(Key::Num1),
        1 => Some(Key::Num2),
        2 => Some(Key::Num3),
        3 => Some(Key::Num4),
        4 => Some(Key::Num5),
        5 => Some(Key::Num6),
        6 => Some(Key::Num7),
        7 => Some(Key::Num8),
        8 => Some(Key::Num9),
        _ => None,
    }
}

/// Native logical size (texture px) of the inventory / crafting-table
/// container panels; slot coordinates below are in this space.
const CONTAINER_PANEL_W: f32 = 176.0;
const CONTAINER_PANEL_H: f32 = 166.0;
/// Native logical size (texture px) of the creative-inventory panel
/// (vanilla `CreativeModeInventoryScreen` image 195x136; the sheet is
/// 256x256 and the panel is its top-left slice).
const CREATIVE_PANEL_W: f32 = 195.0;
const CREATIVE_PANEL_H: f32 = 136.0;
/// Height (texture px) a top creative tab stands proud of the panel
/// (tab sprite 26x32 drawn at panel y-28, 4 px overlapping the panel);
/// the bottom strip mirrors it at panel y+132. The allocated creative
/// footprint is therefore 195 x (136 + 2*28).
const CREATIVE_TAB_PROUD_H: f32 = 28.0;
const CREATIVE_FOOTPRINT_H: f32 = CREATIVE_PANEL_H + 2.0 * CREATIVE_TAB_PROUD_H;
/// Slot pitch in texture px (18x18 slot frames on an 18 stride).
const CONTAINER_SLOT: f32 = 18.0;
/// Item area of one slot, texture px: the vanilla 16x16 inside the
/// 18x18 frame (frame origin = item origin - 1).
const SLOT_ITEM_SIZE: f32 = 16.0;
/// Armor slot item rows (texture px x=8): y=8/26/44/62 (18px stride,
/// vanilla `InventoryMenu` armor slots).
const INVENTORY_ARMOR_Y: [f32; 4] = [8.0, 26.0, 44.0, 62.0];
/// Offhand slot item position (texture px), right of the player preview
/// (vanilla `InventoryMenu`: x=77, y=62).
const INVENTORY_OFFHAND: (f32, f32) = (77.0, 62.0);
/// Black player-preview box in texture px `(x, y, w, h)`: vanilla draws it
/// from x=26 to x=75, y=8 to y=75 (49x67), i.e. *right* of the armor
/// column, so the armor slots sit on the panel and not on the preview.
const PLAYER_PREVIEW: (f32, f32, f32, f32) = (26.0, 8.0, 49.0, 67.0);
/// Recipe-book button size in texture px (vanilla `RecipeBookButton`).
const RECIPE_BOOK_BUTTON: Vec2 = Vec2::new(20.0, 18.0);
/// Total footprint (texture px) of the recipe book beside the container
/// while open: 28 px tab column + the vanilla 147 px dark panel.
const RECIPE_BOOK_PANEL_W: f32 = 175.0;
/// Slots shown per recipe-book page (vanilla: 5 columns × 4 rows).
const RECIPE_BOOK_PAGE_SIZE: usize = 20;

/// One entry of the recipe book: the same pattern legend as
/// `crafting.rs` (`P` planks, `C` cobblestone, `S` stick, `_` empty) plus
/// `L` for a lone log (the game's shapeless log -> planks recipe).
/// Mirrors `crafting::SHAPED` + the shapeless branch; the mirror is
/// pinned to the real matcher by `recipe_book_entries_mirror_crafting`.
struct RecipeBookEntry {
    pattern: &'static [&'static str],
    result: Item,
    result_count: u8,
    tab: RecipeTab,
}

/// The game's 7 recipes in display form (see [`RecipeBookEntry`]).
const RECIPE_BOOK_ENTRIES: [RecipeBookEntry; 63] = [
    RecipeBookEntry { pattern: &["L"], result: Item::Block(Block::Planks), result_count: 4, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["P", "P"], result: Item::Stick, result_count: 4, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["PP", "PP"], result: Item::Block(Block::CraftingTable), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PPP", "_S_", "_S_"], result: Item::WoodenPickaxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["CCC", "_S_", "_S_"], result: Item::StonePickaxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["PP", "PS", "_S"], result: Item::WoodenAxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["CC", "CS", "_S"], result: Item::StoneAxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["P", "P", "S"], result: Item::WoodenSword, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["C", "C", "S"], result: Item::StoneSword, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["III", "_S_", "_S_"], result: Item::IronPickaxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["II", "IS", "_S"], result: Item::IronAxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["I", "I", "S"], result: Item::IronSword, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["DDD", "_S_", "_S_"], result: Item::DiamondPickaxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["DD", "DS", "_S"], result: Item::DiamondAxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["D", "D", "S"], result: Item::DiamondSword, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["_I", "IN"], result: Item::FlintAndSteel, result_count: 1, tab: RecipeTab::Tools },
    // beta.5.5: golden tier + shovels/hoes.
    RecipeBookEntry { pattern: &["AAA", "_S_", "_S_"], result: Item::GoldenPickaxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["AA", "AS", "_S"], result: Item::GoldenAxe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["A", "A", "S"], result: Item::GoldenSword, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["P", "S", "S"], result: Item::WoodenShovel, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["C", "S", "S"], result: Item::StoneShovel, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["I", "S", "S"], result: Item::IronShovel, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["A", "S", "S"], result: Item::GoldenShovel, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["D", "S", "S"], result: Item::DiamondShovel, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["PP", "_S", "_S"], result: Item::WoodenHoe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["CC", "_S", "_S"], result: Item::StoneHoe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["II", "_S", "_S"], result: Item::IronHoe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["AA", "_S", "_S"], result: Item::GoldenHoe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["DD", "_S", "_S"], result: Item::DiamondHoe, result_count: 1, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["P__", "PP_", "PPP"], result: Item::Block(Block::OakStairsSouth), result_count: 4, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["C__", "CC_", "CCC"], result: Item::Block(Block::CobbleStairsSouth), result_count: 4, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PPP"], result: Item::Block(Block::OakSlab), result_count: 6, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["CCC"], result: Item::Block(Block::CobbleSlab), result_count: 6, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PSP", "PSP"], result: Item::Block(Block::OakFence), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["BSB", "BSB"], result: Item::Block(Block::BirchFence), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["FSF", "FSF"], result: Item::Block(Block::SpruceFence), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["CCC", "CCC"], result: Item::Block(Block::CobblestoneWall), result_count: 6, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PP", "PP", "PP"], result: Item::Block(Block::OakDoorLower), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["BB", "BB", "BB"], result: Item::Block(Block::BirchDoorLower), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["FF", "FF", "FF"], result: Item::Block(Block::SpruceDoorLower), result_count: 3, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PPP", "PPP"], result: Item::Block(Block::OakTrapdoor), result_count: 2, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["BBB", "BBB"], result: Item::Block(Block::BirchTrapdoor), result_count: 2, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["FFF", "FFF"], result: Item::Block(Block::SpruceTrapdoor), result_count: 2, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["T", "H"], result: Item::Block(Block::Candle), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["C", "S"], result: Item::Block(Block::Lever), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["R", "S"], result: Item::Block(Block::RedstoneTorch), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["K"], result: Item::Block(Block::StoneButton), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["P"], result: Item::Block(Block::WoodenButton), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["R"], result: Item::Block(Block::RedstoneDust), result_count: 4, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["KK"], result: Item::Block(Block::StonePressurePlate), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PP"], result: Item::Block(Block::WoodenPressurePlate), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["PPP", "CIC", "CRC"], result: Item::Block(Block::PistonNorth), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["Q", "X"], result: Item::Block(Block::StickyPistonNorth), result_count: 1, tab: RecipeTab::Blocks },
    RecipeBookEntry { pattern: &["RGR", "_c_", "_S_"], result: Item::Block(Block::RepeaterNorth), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["_G_", "GZG", "KKK"], result: Item::Block(Block::ComparatorNorth), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["_R_", "RWR", "_R_"], result: Item::Block(Block::RedstoneLamp), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["PVP", "P_P", "PVP"], result: Item::Block(Block::Barrel), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["www", "PPP"], result: Item::Block(Block::BedWhiteFootNorth), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["rrr", "PPP"], result: Item::Block(Block::BedRedFootNorth), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["CCC", "C_C", "CCC"], result: Item::Block(Block::Furnace), result_count: 1, tab: RecipeTab::Blocks },
        RecipeBookEntry { pattern: &["_ST", "S_T", "_ST"], result: Item::Bow, result_count: 1, tab: RecipeTab::Tools },
        RecipeBookEntry { pattern: &["N", "S", "Y"], result: Item::Arrow, result_count: 4, tab: RecipeTab::Tools },
    RecipeBookEntry { pattern: &["PPP", "P_P", "PPP"], result: Item::Block(Block::ChestSouth), result_count: 1, tab: RecipeTab::Blocks },
];

/// Item for one pattern character (`L` = log, the shapeless recipe's
/// single ingredient); `_` and unknown cells are empty.
fn recipe_legend_item(ch: char) -> Option<Item> {
    match ch {
        'P' => Some(Item::Block(Block::Planks)),
        'C' => Some(Item::Block(Block::Cobblestone)),
        'S' => Some(Item::Stick),
        'L' => Some(Item::Block(Block::Log)),
        'I' => Some(Item::IronIngot),
        'D' => Some(Item::Diamond),
        'A' => Some(Item::GoldIngot),
        'B' => Some(Item::Block(Block::BirchPlanks)),
        'F' => Some(Item::Block(Block::SprucePlanks)),
        'T' => Some(Item::StringItem),
        'H' => Some(Item::Honeycomb),
        'R' => Some(Item::Redstone),
        'K' => Some(Item::Block(Block::Stone)),
        'Q' => Some(Item::SlimeBall),
        'X' => Some(Item::Block(Block::PistonNorth)),
        'c' => Some(Item::Block(Block::CobbleSlab)),
        'G' => Some(Item::Block(Block::RedstoneTorch)),
        'V' => Some(Item::Block(Block::OakSlab)),
        'N' => Some(Item::Flint),
        'Y' => Some(Item::Feather),
        'w' => Some(Item::Block(Block::WhiteWool)),
        'r' => Some(Item::Block(Block::RedWool)),
        'Z' => Some(Item::Quartz),
        'W' => Some(Item::Block(Block::Glowstone)),
        _ => None,
    }
}

/// Distinct ingredients of `entry` with how many units the pattern needs
/// (repeated cells summed: a pickaxe is 3 planks + 2 sticks).
fn recipe_ingredients(entry: &RecipeBookEntry) -> Vec<(Item, u32)> {
    let mut needed: Vec<(Item, u32)> = Vec::new();
    for row in entry.pattern {
        for ch in row.chars() {
            let Some(item) = recipe_legend_item(ch) else {
                continue;
            };
            match needed.iter_mut().find(|(known, _)| *known == item) {
                Some((_, count)) => *count += 1,
                None => needed.push((item, 1)),
            }
        }
    }
    needed
}

/// Units of `item` available to craft with: every inventory slot plus the
/// crafting-grid cells (the recipe book draws from both).
fn available_item_count(
    inventory: &Inventory,
    craft_grid: &[Option<ItemStack>; 9],
    item: Item,
) -> u32 {
    let in_inventory: u32 = inventory
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.item == item)
        .map(|stack| u32::from(stack.count))
        .sum();
    let in_grid: u32 = craft_grid
        .iter()
        .flatten()
        .filter(|stack| stack.item == item)
        .map(|stack| u32::from(stack.count))
        .sum();
    in_inventory + in_grid
}

/// Whether every ingredient of `entry` is available at the needed count
/// (see [`available_item_count`]).
fn recipe_available(
    entry: &RecipeBookEntry,
    inventory: &Inventory,
    craft_grid: &[Option<ItemStack>; 9],
) -> bool {
    recipe_ingredients(entry)
        .iter()
        .all(|&(item, count)| available_item_count(inventory, craft_grid, item) >= count)
}

/// Hover text for a recipe row: result name plus each ingredient and
/// whether the inventory can supply it.
fn recipe_tooltip(lang: Lang, entry: &RecipeBookEntry, available: bool) -> String {
    let mut text = format!(
        "{} × {}",
        item_name(lang, entry.result),
        entry.result_count
    );
    for (item, count) in recipe_ingredients(entry) {
        text.push('\n');
        text.push_str(&format!("{}× {}", count, item_name(lang, item)));
    }
    text.push('\n');
    text.push_str(if available {
        t(lang, "Ingredientes disponíveis", "Ingredients available")
    } else {
        t(lang, "Faltam itens", "Missing items")
    });
    text
}

/// Panel draw scale: ~3x the native 176x166, clamped so the panel fits
/// the screen (34px reserved below for the HUD/tooltip margin). Pure
/// geometry so the clamp can be unit-tested.
fn container_panel_scale(screen: Rect) -> f32 {
    container_panel_scale_reserving(screen, 0.0)
}

/// [`container_panel_scale`] with `extra_w` texture px reserved beside the
/// panel (the recipe-book side panel while it is open), so opening the
/// book shrinks the pair instead of pushing it off screen.
fn container_panel_scale_reserving(screen: Rect, extra_w: f32) -> f32 {
    panel_scale_dims(screen, CONTAINER_PANEL_W, CONTAINER_PANEL_H, extra_w)
}

/// [`container_panel_scale_reserving`] for an arbitrary panel footprint
/// (`w` x `h` texture px, e.g. the 195x192 creative footprint including
/// its tab strips).
fn panel_scale_dims(screen: Rect, w: f32, h: f32, extra_w: f32) -> f32 {
    let avail_h = (screen.height() - 34.0).max(40.0);
    let s = 3.0_f32
        .min(screen.width() / (w + extra_w.max(0.0)))
        .min(avail_h / h);
    if s.is_finite() && s > 0.0 {
        s
    } else {
        1.0
    }
}

/// Texture-px rect -> screen rect inside the drawn panel.
fn tex_rect(panel: Rect, scale: f32, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(
        panel.min + Vec2::new(x * scale, y * scale),
        Vec2::new(w * scale, h * scale),
    )
}

/// The 16x16 item area of one slot whose item origin is texture (x, y).
fn tex_item_rect(panel: Rect, scale: f32, x: f32, y: f32) -> Rect {
    tex_rect(panel, scale, x, y, SLOT_ITEM_SIZE, SLOT_ITEM_SIZE)
}

/// The 18x18 slot frame around that item area (vanilla: frame at item - 1).
fn tex_slot_frame(panel: Rect, scale: f32, x: f32, y: f32) -> Rect {
    tex_rect(
        panel,
        scale,
        x - 1.0,
        y - 1.0,
        CONTAINER_SLOT,
        CONTAINER_SLOT,
    )
}

/// Inventory index used for the offhand slot in
/// [`MenuAction::InventorySlotClick`]: one past the last inventory slot.
/// main currently ignores it (`slot >= INV_SLOTS` returns early), so the
/// offhand click is a no-op until main routes this index to its offhand
/// stack (the required wiring is in the P1 inventory report).
pub const OFFHAND_SLOT_INDEX: usize = voxel_skeleton::inventory::INV_SLOTS;

/// What one cell of the container panel addresses when clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum InvSlotKind {
    /// Armor column slot (paint-only for now: no armor system).
    Armor(usize),
    /// Offhand slot, addressed by [`OFFHAND_SLOT_INDEX`].
    Offhand,
    /// Crafting-grid cell (index into `MenuUiState::craft_grid`).
    Craft(usize),
    /// Crafting result.
    Result,
    /// Inventory slot index: 0..9 hotbar, 9..36 backpack rows.
    Inventory(usize),
}

/// One cell of the container panel: what it addresses and where its
/// 16x16 item area sits in texture px inside the 176x166 panel.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InvSlot {
    kind: InvSlotKind,
    item: Rect,
}

/// Every cell of the container panel in texture px, in paint order,
/// matching the Java `InventoryMenu` / `CraftingMenu` slot coordinates
/// (the operator reference: armor column x=8 at y=8/26/44/62, player
/// preview x=26..75, crafting 2x2 at (98,15), result at (154,28),
/// offhand (77,62), backpack 9x3 at (8,84), hotbar at (8,142); the
/// crafting table uses its 3x3 grid at (30,17) and result (124,35)).
fn inventory_slots(crafting_table: bool) -> Vec<InvSlot> {
    let item = |x: f32, y: f32| {
        Rect::from_min_size(Pos2::new(x, y), Vec2::splat(SLOT_ITEM_SIZE))
    };
    let mut slots = Vec::with_capacity(46);
    if !crafting_table {
        for (index, &y) in INVENTORY_ARMOR_Y.iter().enumerate() {
            slots.push(InvSlot {
                kind: InvSlotKind::Armor(index),
                item: item(8.0, y),
            });
        }
        slots.push(InvSlot {
            kind: InvSlotKind::Offhand,
            item: item(INVENTORY_OFFHAND.0, INVENTORY_OFFHAND.1),
        });
    }
    let width = if crafting_table { 3 } else { 2 };
    let (grid_x, grid_y) = if crafting_table { (30.0, 17.0) } else { (98.0, 15.0) };
    for cell in 0..width * width {
        let col = (cell % width) as f32;
        let row = (cell / width) as f32;
        slots.push(InvSlot {
            kind: InvSlotKind::Craft(cell),
            item: item(grid_x + CONTAINER_SLOT * col, grid_y + CONTAINER_SLOT * row),
        });
    }
    let (result_x, result_y) = if crafting_table { (124.0, 35.0) } else { (154.0, 28.0) };
    slots.push(InvSlot {
        kind: InvSlotKind::Result,
        item: item(result_x, result_y),
    });
    // Backpack rows on top (slots 9..36), hotbar (0..9) on bottom.
    for row in 0..3 {
        for col in 0..9 {
            slots.push(InvSlot {
                kind: InvSlotKind::Inventory(9 + row * 9 + col),
                item: item(8.0 + CONTAINER_SLOT * col as f32, 84.0 + CONTAINER_SLOT * row as f32),
            });
        }
    }
    for index in 0..9 {
        slots.push(InvSlot {
            kind: InvSlotKind::Inventory(index),
            item: item(8.0 + CONTAINER_SLOT * index as f32, 142.0),
        });
    }
    slots
}

/// Menu action a press on one slot emits. Hotbar and backpack cells share
/// `InventorySlotClick` (main owns the cursor semantics); crafting cells
/// and the result have their own actions; the offhand is addressed by
/// [`OFFHAND_SLOT_INDEX`]; armor is paint-only.
fn inventory_slot_action(kind: InvSlotKind, button: SlotButton) -> MenuAction {
    match kind {
        InvSlotKind::Inventory(slot) => MenuAction::InventorySlotClick { slot, button },
        InvSlotKind::Craft(cell) => MenuAction::CraftSlotClick { cell, button },
        InvSlotKind::Result => MenuAction::CraftResultClick,
        InvSlotKind::Offhand => MenuAction::InventorySlotClick {
            slot: OFFHAND_SLOT_INDEX,
            button,
        },
        InvSlotKind::Armor(_) => MenuAction::None,
    }
}

/// Raw pointer position inside `rect`: pure geometry, independent of
/// widget layering, so a hover tooltip painted above a slot never hides
/// the slot under it (egui's `Response::hovered`/`contains_pointer` do
/// consult the layer stack and go false under a tooltip).
fn pointer_over(ui: &egui::Ui, rect: Rect) -> bool {
    ui.input(|i| i.pointer.interact_pos().is_some_and(|pos| rect.contains(pos)))
}

/// The mouse button pressed this frame while the pointer is inside
/// `frame`. Java container clicks act on *press* (the picked stack follows
/// the cursor immediately); egui's `Response::clicked` only fires on
/// release and is lost when the pointer moves between press and release -
/// exactly the "cannot pick up a stack with LMB and move it" bug. The check
/// is pure geometry (raw pointer position against the slot rect) so a
/// hover tooltip above the slot can never swallow the press.
fn pressed_slot_button(ui: &egui::Ui, frame: Rect) -> Option<SlotButton> {
    if !pointer_over(ui, frame) {
        return None;
    }
    ui.input(|i| {
        if i.modifiers.shift
            && (i.pointer.button_pressed(egui::PointerButton::Primary)
                || i.pointer.button_pressed(egui::PointerButton::Secondary))
        {
            Some(SlotButton::QuickMove)
        } else if i.pointer.button_pressed(egui::PointerButton::Primary) {
            Some(SlotButton::Left)
        } else if i.pointer.button_pressed(egui::PointerButton::Secondary) {
            Some(SlotButton::Right)
        } else {
            None
        }
    })
}

/// Paints the container panel background: the pack texture (cropped to
/// the logical 176x166 top-left when the sheet is the usual 256x256,
/// full image when the pack ships a trimmed panel) scaled to `panel`,
/// or the procedural light-gray `#C6C6C6` panel with a gray border.
/// Returns true when a texture was drawn (slots then sit on the texture
/// art and take no bevel; false means procedural bevel slots).
fn paint_container_panel(
    painter: &egui::Painter,
    panel: Rect,
    tex: Option<&egui::TextureHandle>,
    scale: f32,
) -> bool {
    if let Some(tex) = tex {
        let src = tex.size_vec2();
        if src.x > 0.0 && src.y > 0.0 {
            let (u1, v1) = if src.x >= CONTAINER_PANEL_W && src.y >= CONTAINER_PANEL_H {
                (CONTAINER_PANEL_W / src.x, CONTAINER_PANEL_H / src.y)
            } else {
                (1.0, 1.0)
            };
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(u1, v1));
            painter.image(tex.id(), panel, uv, Color32::WHITE);
            return true;
        }
    }
    painter.rect_filled(
        panel,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(198, 198, 198),
    );
    painter.rect_stroke(
        panel,
        egui::CornerRadius::ZERO,
        Stroke::new(scale.clamp(1.0, 3.0), Color32::from_rgb(85, 85, 85)),
        egui::StrokeKind::Inside,
    );
    false
}

/// Procedural slot background on the light-gray panel: gray fill with a
/// bevel — dark top/left edges, light bottom/right edges (1 texture px).
fn paint_beveled_slot(
    painter: &egui::Painter,
    rect: Rect,
    scale: f32,
    slot_tex: Option<&egui::TextureHandle>,
) {
    // Jar slot sprite (18x18) when the pack ships it; the procedural
    // bevel below is the no-pack fallback.
    if let Some(tex) = slot_tex {
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(139, 139, 139),
    );
    let b = (1.0 * scale).max(1.0);
    let dark = Color32::from_rgb(55, 55, 55);
    painter.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), b)),
        egui::CornerRadius::ZERO,
        dark,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(b, rect.height())),
        egui::CornerRadius::ZERO,
        dark,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left(), rect.bottom() - b),
            Vec2::new(rect.width(), b),
        ),
        egui::CornerRadius::ZERO,
        Color32::WHITE,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.right() - b, rect.top()),
            Vec2::new(b, rect.height()),
        ),
        egui::CornerRadius::ZERO,
        Color32::WHITE,
    );
}

/// --- 3D block-item icons (hotbar + inventory/crafting slots) ---
///
/// In the Java inventory a block item is its 3D model seen in
/// perspective, while a non-block item is a flat 2D sprite. These
/// helpers reproduce that split with an orthographic `epaint::Mesh`
/// per block slot: the resolved model's elements (or
/// `model::fallback_elements` when the map has no entry), textured
/// from the egui atlas, backfaces culled for opaque blocks only,
/// faces painted far-to-near.
///
/// View angles (degrees, fixed here and pinned by the tests): model
/// space is x=east, y=up, z=south. The icon rotation applies a yaw
/// about Y, then a pitch about X. Yaw -30 with pitch 30 puts the
/// viewer south-east-above the block, so the visible faces are Up,
/// South and East — South wider than East, the asymmetric 3/4 view
/// of the vanilla inventory icon (the plan's yaw -30 and the vanilla
/// GUI pitch of 30 degrees; the vanilla display Euler pair is a
/// different composition yielding the same three visible faces).
pub const BLOCK_ICON_YAW_DEG: f32 = -30.0;
pub const BLOCK_ICON_PITCH_DEG: f32 = 30.0;

/// Yaw-then-pitch rotation for block icons, with the normalization
/// bound of the full 0..16 cube under the same rotation: dividing by
/// it keeps every element's projection inside [-1, 1]^2 at one shared
/// scale (a small element must not grow to fill the slot).
struct BlockIconRotation {
    sin_yaw: f32,
    cos_yaw: f32,
    sin_pitch: f32,
    cos_pitch: f32,
    bound: f32,
}

impl BlockIconRotation {
    fn new(yaw_deg: f32, pitch_deg: f32) -> Self {
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let rotation = Self {
            sin_yaw: yaw.sin(),
            cos_yaw: yaw.cos(),
            sin_pitch: pitch.sin(),
            cos_pitch: pitch.cos(),
            bound: 1.0,
        };
        // Normalization bound: the maximum |x'| / |y'| over the centered
        // unit cube [-1,1]^3. Each is a linear form in (cx, cy, cz), and
        // the max of |linear form| over the cube is the sum of its
        // absolute coefficients (attained at a corner):
        //   x' = cx*cos_yaw + cz*sin_yaw
        //   y' = cx*sin_pitch*sin_yaw + cy*cos_pitch - cz*sin_pitch*cos_yaw
        let bound_x = rotation.cos_yaw.abs() + rotation.sin_yaw.abs();
        let bound_y = (rotation.sin_pitch * rotation.sin_yaw).abs()
            + rotation.cos_pitch.abs()
            + (rotation.sin_pitch * rotation.cos_yaw).abs();
        Self {
            bound: bound_x.max(bound_y),
            ..rotation
        }
    }

    /// Applies yaw then pitch to a centered vector (each component in
    /// [-1, 1] for block points): returns [right, up, toward-viewer].
    fn apply(&self, v: [f32; 3]) -> [f32; 3] {
        let x1 = v[0] * self.cos_yaw + v[2] * self.sin_yaw;
        let z1 = -v[0] * self.sin_yaw + v[2] * self.cos_yaw;
        let y2 = v[1] * self.cos_pitch - z1 * self.sin_pitch;
        let z2 = v[1] * self.sin_pitch + z1 * self.cos_pitch;
        [x1, y2, z2]
    }

    /// Rotates a model-space point (0..16 units): recenters on the
    /// block center and scales to [-1, 1] per axis first.
    fn rotate_point(&self, p: [f32; 3]) -> [f32; 3] {
        self.apply([
            (p[0] - 8.0) / 8.0,
            (p[1] - 8.0) / 8.0,
            (p[2] - 8.0) / 8.0,
        ])
    }
}

/// Pure projection helper (testable without egui, and the exact
/// function the mesh builder routes through): rotates the 8 corners
/// of a model box (`from`/`to` in 0..16 model units) by the declared
/// yaw/pitch and projects orthographically to normalized 2D
/// coordinates in [-1, 1]^2 — x right, **y up** (the painter flips y
/// when mapping into a slot rect). Corner order is x fastest, then y,
/// then z (index bits x=1, y=2, z=4). Normalization uses the bound of
/// the full 0..16 cube under the same rotation, so any element box
/// shares the block's scale and stays inside the square.
fn project_model_box(from: [f32; 3], to: [f32; 3], yaw_deg: f32, pitch_deg: f32) -> [[f32; 2]; 8] {
    let rot = BlockIconRotation::new(yaw_deg, pitch_deg);
    let mut corners = [[0.0f32; 2]; 8];
    for (i, corner) in corners.iter_mut().enumerate() {
        let p = [
            if i & 1 == 0 { from[0] } else { to[0] },
            if i & 2 == 0 { from[1] } else { to[1] },
            if i & 4 == 0 { from[2] } else { to[2] },
        ];
        let r = rot.rotate_point(p);
        *corner = [r[0] / rot.bound, r[1] / rot.bound];
    }
    corners
}

/// Face definitions for icon elements, in `ModelElement` index order
/// (Down, Up, North, South, West, East): the atlas face for tile
/// fallback, the mesher's shade for that direction (top 1.0, east/
/// west 0.8, north/south 0.65, bottom 0.55 — the same table as
/// `mesher.rs` `FACES`), and the unit-cube corners in the mesher's
/// counter-clockwise-from-outside order (scaled by each element's
/// from/to like the mesher does), so icon textures sit upright the
/// same way world textures do.
const BLOCK_ICON_FACE_DIRS: [ModelDir; 6] = [
    ModelDir::Down,
    ModelDir::Up,
    ModelDir::North,
    ModelDir::South,
    ModelDir::West,
    ModelDir::East,
];

const BLOCK_ICON_FACE_DEFS: [(Face, f32, [[f32; 3]; 4]); 6] = [
    (Face::Bottom, 0.55, [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]),
    (Face::Top, 1.0, [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
    (Face::North, 0.65, [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
    (Face::South, 0.65, [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]]),
    (Face::West, 0.8, [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]]),
    (Face::East, 0.8, [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]),
];

/// Atlas tile for one element face: reverse `TILE_PATHS` lookup of
/// the resolved texture path (bare or `.png`, optional namespace),
/// falling back to the block's own tile for that direction when the
/// texture is empty or unknown — the same rule the mesher applies.
fn block_icon_tile(block: Block, dir_face: Face, texture: &str) -> u16 {
    if texture.is_empty() {
        return block.tile(dir_face);
    }
    let key = texture.strip_prefix("minecraft:").unwrap_or(texture);
    for (i, path) in TILE_PATHS.iter().enumerate() {
        let Some(path) = path else { continue };
        if *path == key || path.strip_suffix(".png") == Some(key) {
            return i as u16;
        }
    }
    block.tile(dir_face)
}

/// Sub-rectangle `(u0, v0, u1, v1)` of `face_uv` (0..16 model units,
/// clamped) inside `tile`'s cell of the atlas, via the same
/// `atlas_uv` rectangle the flat icons use — a full `[0,0,16,16]`
/// face UV keeps exactly the tile's `atlas_uv` edges.
fn block_icon_face_uv(tile: u16, face_uv: [f32; 4]) -> (f32, f32, f32, f32) {
    let (u0, v0, u1, v1) = atlas_uv(tile);
    let frac = |value: f32| value.clamp(0.0, 16.0) / 16.0;
    (
        u0 + frac(face_uv[0]) * (u1 - u0),
        v0 + frac(face_uv[1]) * (v1 - v0),
        u0 + frac(face_uv[2]) * (u1 - u0),
        v0 + frac(face_uv[3]) * (v1 - v0),
    )
}

/// UV corners paired with the mesher's face corners, applying the
/// face `rotation` (0/90/180/270) permutation exactly like the
/// mesher's `rotated_uv_corners`.
fn block_icon_uv_corners(rect: (f32, f32, f32, f32), rotation: u16) -> [[f32; 2]; 4] {
    let (u0, v0, u1, v1) = rect;
    let base = [[0.0f32, 0.0f32], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let mut corners = [[0.0f32; 2]; 4];
    for (i, [s, t]) in base.iter().enumerate() {
        let (s, t) = match rotation % 360 {
            90 => (1.0 - t, *s),
            180 => (1.0 - s, 1.0 - t),
            270 => (*t, 1.0 - s),
            _ => (*s, *t),
        };
        corners[i] = [u0 + s * (u1 - u0), v0 + t * (v1 - v0)];
    }
    corners
}

/// Builds the textured `epaint::Mesh` for one block icon inside
/// `rect`: every present element face whose rotated normal faces the
/// viewer (backfaces culled for opaque blocks, as a depth-tested
/// render would hide them; non-opaque blocks keep all faces so their
/// far sides show through, depth-sorted in the blended mesh), shaded
/// by direction, UVs in the atlas tile sub-rectangle, faces sorted by
/// mean rotated depth — depth_away (negative toward-viewer z)
/// descending, i.e. farthest first (painter's algorithm). Returns
/// `None` when nothing paints (empty/degenerate elements), so the
/// caller keeps the flat sprite.
fn build_block_icon_mesh(
    block: Block,
    elements: &[ModelElement],
    rect: Rect,
    tex_id: egui::TextureId,
) -> Option<egui::epaint::Mesh> {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let rot = BlockIconRotation::new(BLOCK_ICON_YAW_DEG, BLOCK_ICON_PITCH_DEG);
    struct IconFace {
        depth_away: f32,
        vertices: [egui::epaint::Vertex; 4],
    }
    let mut faces: Vec<IconFace> = Vec::new();
    // Uniform fit: the normalized square maps onto the rect's short
    // side so the cube keeps its proportions in non-square slots.
    let half = rect.width().min(rect.height()) * 0.5;
    let center = rect.center();
    for element in elements {
        if element.from[0] >= element.to[0]
            || element.from[1] >= element.to[1]
            || element.from[2] >= element.to[2]
        {
            continue;
        }
        let size = [
            element.to[0] - element.from[0],
            element.to[1] - element.from[1],
            element.to[2] - element.from[2],
        ];
        // 2D corner positions via the shared production projection
        // helper (same function the tests pin), once per element box.
        let projected = project_model_box(
            element.from,
            element.to,
            BLOCK_ICON_YAW_DEG,
            BLOCK_ICON_PITCH_DEG,
        );
        for (idx, model_face) in element.faces.iter().enumerate() {
            let Some(model_face) = model_face else {
                continue;
            };
            let (dir_face, shade, unit_corners) = BLOCK_ICON_FACE_DEFS[idx];
            let normal = BLOCK_ICON_FACE_DIRS[idx].normal();
            // Backface culling, opaque blocks only: the rotated normal
            // must point at the viewer. Non-opaque blocks (glass,
            // water) keep every face — their far sides stay visible
            // through the block in the depth-sorted blended mesh.
            if block.is_opaque() {
                let rotated_normal =
                    rot.apply([normal[0] as f32, normal[1] as f32, normal[2] as f32]);
                if rotated_normal[2] <= 1e-6 {
                    continue;
                }
            }
            let tile = block_icon_tile(block, dir_face, &model_face.texture);
            let uv_rect = block_icon_face_uv(tile, model_face.uv);
            let uv_corners = block_icon_uv_corners(uv_rect, model_face.rotation);
            let color = Color32::from_gray((shade * 255.0).round() as u8);
            let mut vertices = [egui::epaint::Vertex {
                pos: Pos2::ZERO,
                uv: Pos2::ZERO,
                color,
            }; 4];
            for i in 0..4 {
                let unit = unit_corners[i];
                // Box-corner index for this unit corner (x fastest,
                // then y, then z — `project_model_box`'s order).
                let bit = |u: f32| if u >= 0.5 { 1usize } else { 0usize };
                let corner = projected[bit(unit[0]) | (bit(unit[1]) << 1) | (bit(unit[2]) << 2)];
                vertices[i] = egui::epaint::Vertex {
                    // y is up-positive in projection space; slot space
                    // is y-down, so flip when mapping into the rect.
                    pos: center + Vec2::new(corner[0] * half, -corner[1] * half),
                    uv: Pos2::new(uv_corners[i][0], uv_corners[i][1]),
                    color,
                };
            }
            // Mean corner depth under a linear rotation equals the
            // depth of the face center (element center pushed half
            // the size along the face normal).
            let face_center = [
                (element.from[0] + element.to[0]) * 0.5 + normal[0] as f32 * size[0] * 0.5,
                (element.from[1] + element.to[1]) * 0.5 + normal[1] as f32 * size[1] * 0.5,
                (element.from[2] + element.to[2]) * 0.5 + normal[2] as f32 * size[2] * 0.5,
            ];
            faces.push(IconFace {
                depth_away: -rot.rotate_point(face_center)[2],
                vertices,
            });
        }
    }
    if faces.is_empty() {
        return None;
    }
    faces.sort_by(|a, b| {
        b.depth_away
            .partial_cmp(&a.depth_away)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut mesh = egui::epaint::Mesh::with_texture(tex_id);
    for face in faces {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend_from_slice(&face.vertices);
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Some(mesh)
}

/// Paints the 3D model icon for `block` into `rect` using the
/// resolved model from `models` (falling back to
/// `model::fallback_elements` when the map has no entry or an empty
/// element list, like the mesher). Returns `false` when nothing
/// painted (air / empty model), so the caller keeps the flat sprite.
fn paint_block_icon(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    block: Block,
    models: &std::collections::HashMap<Block, ResolvedModel>,
) -> bool {
    if block == Block::Air {
        return false;
    }
    let fallback: Vec<ModelElement>;
    let elements: &[ModelElement] = match models.get(&block) {
        Some(model) if !model.elements.is_empty() => &model.elements,
        _ => {
            fallback = fallback_elements(block);
            &fallback
        }
    };
    match build_block_icon_mesh(block, elements, rect, tex_id) {
        Some(mesh) => {
            painter.add(egui::Shape::mesh(mesh));
            true
        }
        None => false,
    }
}

/// Paints one item stack's icon into `rect`: the 3D model icon for
/// block items, the flat atlas sprite for everything else (sticks,
/// food, tools — untouched), and the flat sprite again when a block
/// icon builds no mesh.
fn paint_item_icon(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    stack: ItemStack,
    models: &std::collections::HashMap<Block, ResolvedModel>,
) {
    if let Item::Block(block) = stack.item {
        // Flat blocks (redstone wire, rails, plates...) have a 3D model no
        // thicker than one pixel: drawn as a model icon it degenerates to
        // an invisible sliver. Vanilla gives them a flat item sprite, so
        // fall through to the atlas sprite for those.
        let flat = voxel_skeleton::shapes::outline_boxes(block, 0)
            .map(|boxes| {
                !boxes.is_empty()
                    && boxes
                        .iter()
                        .all(|b| b[4] - b[1] <= 1.0 / 16.0 + 1e-6)
            })
            .unwrap_or(false);
        if !flat && paint_block_icon(painter, tex_id, rect, block, models) {
            return;
        }
    }
    let (u0, v0, u1, v1) = atlas_uv(stack.item.icon_tile());
    let uv = Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
    painter.image(tex_id, rect, uv, Color32::WHITE);
}

/// Position of the item count text: right-bottom aligned 1 texture px
/// outside the item area, matching Java `GuiGraphics.renderItemDecorations`
/// (`x + 19 - 2 - textWidth`, i.e. the right edge at item x + 17, baseline
/// at the item bottom).
fn item_count_pos(item: Rect) -> Pos2 {
    Pos2::new(item.right() + item.width() / SLOT_ITEM_SIZE, item.bottom())
}

/// Item and decorations of one container slot, drawn on top of the hover
/// highlight: the icon filling the 16x16 item area (3D model icon for
/// block items, flat atlas sprite otherwise), then the count at the
/// bottom-right or the durability bar for tools.
fn paint_slot_stack(
    painter: &egui::Painter,
    item: Rect,
    tex_id: egui::TextureId,
    stack: Option<ItemStack>,
    block_models: &std::collections::HashMap<Block, ResolvedModel>,
) {
    let Some(stack) = stack else { return };
    paint_item_icon(painter, tex_id, item, stack, block_models);
    if stack.item.is_tool() {
        paint_durability_bar(painter, item, stack);
        return;
    }
    if stack.count <= 1 {
        return;
    }
    let pos = item_count_pos(item);
    let font = egui::FontId::proportional((item.height() * 0.5).clamp(7.0, 24.0));
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        Align2::RIGHT_BOTTOM,
        stack.count.to_string(),
        font.clone(),
        Color32::BLACK,
    );
    painter.text(
        pos,
        Align2::RIGHT_BOTTOM,
        stack.count.to_string(),
        font,
        Color32::WHITE,
    );
}

/// Player preview of the inventory panel: the black box at texture
/// x=26..75, y=8..75 (vanilla) plus the front-facing Steve doll at the
/// vanilla anchor (see [`player_doll_rect`]) holding the selected hotbar
/// stack at its right hand. With a skin texture the doll is the textured
/// paper doll from [`build_skin_doll_mesh_for`]; without one it is the
/// painted classic Steve. Both are fixed to the panel: nothing here reads
/// the pointer, so the figure never follows the mouse.
fn paint_player_preview(
    painter: &egui::Painter,
    panel: Rect,
    scale: f32,
    skin_texture: Option<&egui::TextureHandle>,
    skin_slim: bool,
    held: Option<ItemStack>,
    atlas: egui::TextureId,
    block_models: &std::collections::HashMap<Block, ResolvedModel>,
) {
    let (x, y, w, h) = PLAYER_PREVIEW;
    let preview = tex_rect(panel, scale, x, y, w, h);
    painter.rect_filled(preview, egui::CornerRadius::ZERO, Color32::BLACK);
    let doll = player_doll_rect(panel, scale);
    if let Some(skin_texture) = skin_texture {
        let mesh = build_skin_doll_mesh_for(
            skin_texture.id(),
            doll,
            skin_texture.size_vec2(),
            skin_slim,
        );
        painter.add(egui::Shape::mesh(mesh));
    } else {
        paint_paper_doll(painter, doll);
    }
    // Held item at the right hand, like Java's inventory figure.
    if let Some(held) = held {
        paint_item_icon(painter, atlas, doll_hand_rect(doll), held, block_models);
    }
}

/// Painted fallback doll: the classic 16x32 Steve model, front view, in
/// `doll` (model x centered on the rect, y from -8 to 24 at the feet).
/// Flat colours of the default skin; the textured path replaces it when a
/// skin texture is available.
fn paint_paper_doll(painter: &egui::Painter, doll: Rect) {
    let ppu = doll.height() / 32.0;
    let cx = doll.center().x;
    let top = doll.top();
    let cell = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(
            Pos2::new(cx + x * ppu, top + (y + 8.0) * ppu),
            Vec2::new(w * ppu, h * ppu),
        )
    };
    let fill = |rect: Rect, color: Color32| {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, color)
    };
    let skin = Color32::from_rgb(178, 133, 102);
    let hair = Color32::from_rgb(78, 52, 32);
    let shirt = Color32::from_rgb(0, 153, 170);
    let pants = Color32::from_rgb(46, 48, 145);
    let shoe = Color32::from_rgb(64, 48, 32);
    // Ground shadow under the feet.
    fill(
        Rect::from_min_size(
            Pos2::new(cx - 5.0 * ppu, doll.bottom() - 0.5 * ppu),
            Vec2::new(10.0 * ppu, 0.8 * ppu),
        ),
        Color32::from_rgb(35, 35, 35),
    );
    for side in [-1.0_f32, 1.0] {
        // Legs: 4x12 pants with a 4x3 shoe strip at the feet.
        let leg_x = if side < 0.0 { -4.0 } else { 0.0 };
        fill(cell(leg_x, 12.0, 4.0, 12.0), pants);
        fill(cell(leg_x, 21.0, 4.0, 3.0), shoe);
        // Arms: 4x12 sleeves over 4x4 skin forearms.
        let arm_x = if side < 0.0 { -8.0 } else { 4.0 };
        fill(cell(arm_x, 0.0, 4.0, 12.0), shirt);
        fill(cell(arm_x, 8.0, 4.0, 4.0), skin);
    }
    // Torso 8x12.
    fill(cell(-4.0, 0.0, 8.0, 12.0), shirt);
    // Head 8x8: skin, 2-row hair cap, two eyes.
    fill(cell(-4.0, -8.0, 8.0, 8.0), skin);
    fill(cell(-4.0, -8.0, 8.0, 2.0), hair);
    for eye_x in [-3.0_f32, 1.5] {
        fill(cell(eye_x, -4.5, 1.5, 1.0), Color32::from_rgb(40, 40, 96));
    }
}

/// Recipe-book button at `rect`: the pack texture's top-left 20x18 region
/// when one resolved (the vanilla button sprite is exactly 20x18), else
/// the procedural beveled book. Clickable; returns true when clicked (the
/// caller toggles the recipe panel). Hover lightens the button, an open
/// book shows a pressed (darker) overlay.
fn recipe_book_button(
    ui: &mut egui::Ui,
    rect: Rect,
    lang: Lang,
    texture: Option<&egui::TextureHandle>,
    open: bool,
) -> bool {
    let response = ui.interact(
        rect,
        egui::Id::new("recipe_book_button"),
        egui::Sense::click(),
    );
    let painter = ui.painter().clone();
    match texture {
        Some(tex) => {
            let src = tex.size_vec2();
            if src.x > 0.0 && src.y > 0.0 {
                // The button is the top-left 20x18 of whatever recipe-book
                // texture the pack supplies (exact for the 20x18 vanilla
                // button sprite; a corner crop of a full panel otherwise).
                let uv = Rect::from_min_max(
                    Pos2::ZERO,
                    Pos2::new(
                        (RECIPE_BOOK_BUTTON.x / src.x).min(1.0),
                        (RECIPE_BOOK_BUTTON.y / src.y).min(1.0),
                    ),
                );
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
        }
        None => paint_procedural_recipe_book(&painter, rect),
    }
    if open {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_black_alpha(60));
    } else if response.hovered() {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, Color32::from_white_alpha(50));
    }
    response
        .on_hover_text(t(lang, "Livro de receitas", "Recipe book"))
        .clicked()
}

/// Procedural recipe-book button (no pack texture): a small gray beveled
/// square with a drawn book (green rect + darker cover spine + pale page
/// edge and title line).
fn paint_procedural_recipe_book(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(150, 150, 150),
    );
    let b = (rect.height() / 18.0).max(1.0);
    painter.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), b)),
        egui::CornerRadius::ZERO,
        Color32::from_rgb(215, 215, 215),
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left(), rect.bottom() - b),
            Vec2::new(rect.width(), b),
        ),
        egui::CornerRadius::ZERO,
        Color32::from_rgb(70, 70, 70),
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        Stroke::new(1.0_f32, Color32::BLACK),
        egui::StrokeKind::Inside,
    );

    // Book icon: green cover, darker spine on the left, pale page edge
    // on the right, and a pale title line on the cover.
    let cover = Rect::from_min_size(
        rect.min + Vec2::new(rect.width() * 0.22, rect.height() * 0.16),
        Vec2::new(rect.width() * 0.56, rect.height() * 0.68),
    );
    painter.rect_filled(
        cover,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(54, 146, 74),
    );
    painter.rect_stroke(
        cover,
        egui::CornerRadius::ZERO,
        Stroke::new(1.0_f32, Color32::from_rgb(30, 80, 40)),
        egui::StrokeKind::Inside,
    );
    let spine_w = cover.width() * 0.18;
    painter.rect_filled(
        Rect::from_min_size(cover.min, Vec2::new(spine_w, cover.height())),
        egui::CornerRadius::ZERO,
        Color32::from_rgb(34, 105, 48),
    );
    let page_w = cover.width() * 0.16;
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(cover.right() - page_w, cover.top()),
            Vec2::new(page_w, cover.height()),
        ),
        egui::CornerRadius::ZERO,
        Color32::from_rgb(238, 238, 200),
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(
                cover.left() + spine_w + cover.width() * 0.08,
                cover.top() + cover.height() * 0.32,
            ),
            Vec2::new(
                cover.width() * 0.38,
                (cover.height() * 0.10).max(1.0),
            ),
        ),
        egui::CornerRadius::ZERO,
        Color32::from_rgb(238, 238, 200),
    );
}

/// Java `ItemStack.isBarVisible`: the durability bar only shows on a
/// damaged item (current durability below max); a pristine item hides it.
fn durability_bar_visible(stack: ItemStack) -> bool {
    let Some(max) = stack.item.max_durability() else {
        return false;
    };
    stack.durability.unwrap_or(max).min(max) < max
}

/// Fraction of durability left (0..=1), clamped; 1.0 for non-tools.
fn durability_frac(stack: ItemStack) -> f32 {
    let Some(max) = stack.item.max_durability() else {
        return 1.0;
    };
    if max == 0 {
        return 0.0;
    }
    stack.durability.unwrap_or(max).min(max) as f32 / max as f32
}

/// Geometry of the durability bar inside a 16x16 item area: the vanilla
/// 13x2 track at (2, 13) and the 1px-tall fill of `frac` of it
/// (`GuiGraphics.renderItemDecorations`). Pure so the proportions are
/// pinned for any GUI scale.
fn durability_bar_rects(item: Rect, frac: f32) -> (Rect, Rect) {
    let unit_x = item.width() / SLOT_ITEM_SIZE;
    let unit_y = item.height() / SLOT_ITEM_SIZE;
    let track = Rect::from_min_size(
        Pos2::new(item.left() + 2.0 * unit_x, item.bottom() - 3.0 * unit_y),
        Vec2::new(13.0 * unit_x, 2.0 * unit_y),
    );
    let fill = Rect::from_min_size(
        track.min,
        Vec2::new(track.width() * frac.clamp(0.0, 1.0), unit_y.max(1.0)),
    );
    (track, fill)
}

/// Small durability bar under a tool icon, only on damaged items (see
/// [`durability_bar_visible`]): black 13x2 track at (2,13) of the item
/// area with a 1px coloured fill ∝ durability/max on top, green at full
/// fading to red. All offsets are fractions of `rect`, so the bar scales
/// with the GUI scale. No-op for non-tools and pristine tools.
fn paint_durability_bar(painter: &egui::Painter, rect: Rect, stack: ItemStack) {
    if !durability_bar_visible(stack) {
        return;
    }
    let frac = durability_frac(stack);
    let (track, fill) = durability_bar_rects(rect, frac);
    painter.rect_filled(track, egui::CornerRadius::ZERO, Color32::BLACK);
    // Green at full, red when nearly spent (single-hue lerp).
    let r = ((1.0 - frac) * 220.0) as u8;
    let g = (60.0 + frac * 160.0) as u8;
    painter.rect_filled(fill, egui::CornerRadius::ZERO, Color32::from_rgb(r, g, 60));
}

/// Vanilla slot highlight: exactly the 16x16 item area, ~40% white (the
/// operator's 1.21.10 capture; older vanilla used `0x80FFFFFF`).
fn slot_highlight_rect(item: Rect) -> Rect {
    item
}

/// Paints [`slot_highlight_rect`] over a hovered slot (no-op otherwise).
/// Must be called BEFORE the slot's item so the highlight stays under it,
/// like Java's per-slot `renderSlot` order.
fn paint_slot_hover(
    painter: &egui::Painter,
    item: Rect,
    hovered: bool,
    back_tex: Option<&egui::TextureHandle>,
    front_tex: Option<&egui::TextureHandle>,
) {
    if !hovered {
        return;
    }
    let rect = slot_highlight_rect(item);
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    // Back highlight under the item (jar `slot_highlight_back.png`
    // 24x24), else the translucent wash.
    if let Some(tex) = back_tex {
        painter.image(tex.id(), rect, full, Color32::WHITE);
    } else {
        painter.rect_filled(
            rect,
            egui::CornerRadius::ZERO,
            Color32::from_white_alpha(102),
        );
    }
    // Front highlight: painted now (before the item) because its centre
    // is transparent — the item lands inside the frame, exactly like
    // Java's back -> item -> front sandwich.
    if let Some(tex) = front_tex {
        painter.image(tex.id(), rect, full, Color32::WHITE);
    }
}

/// Name + count hover text for a cell (tools: name + durability/current-max
/// instead of the always-1 count). Empty cells show nothing, like vanilla.
/// `response` must outlive the call in the caller's scope only — the
/// tooltip registers on its clone.
fn paint_stack_hover(response: &egui::Response, lang: Lang, stack: Option<ItemStack>) {
    match stack {
        Some(stack) if stack.item.is_tool() => {
            let max = stack.item.max_durability().unwrap_or(0);
            let current = stack.durability.unwrap_or(max);
            response.clone().on_hover_text(format!(
                "{} ({} {}/{})",
                item_name(lang, stack.item),
                t(lang, "durabilidade", "durability"),
                current,
                max
            ));
        }
        Some(stack) => {
            response.clone().on_hover_text(format!(
                "{} × {}",
                item_name(lang, stack.item),
                stack.count
            ));
        }
        None => {}
    }
}

fn item_name(lang: Lang, item: Item) -> &'static str {
    match item {
        Item::Block(block) => block_name(lang, block),
        Item::Stick => t(lang, "Graveto", "Stick"),
        Item::WoodenPickaxe => t(lang, "Picareta de madeira", "Wooden Pickaxe"),
        Item::StonePickaxe => t(lang, "Picareta de pedra", "Stone Pickaxe"),
        Item::WoodenAxe => t(lang, "Machado de madeira", "Wooden Axe"),
        Item::StoneAxe => t(lang, "Machado de pedra", "Stone Axe"),
        Item::Apple => t(lang, "Maçã", "Apple"),
        Item::Coal => t(lang, "Carvão", "Coal"),
        Item::RawIron => t(lang, "Ferro bruto", "Raw Iron"),
        Item::RawCopper => t(lang, "Cobre bruto", "Raw Copper"),
        Item::RawGold => t(lang, "Ouro bruto", "Raw Gold"),
        Item::Redstone => t(lang, "Redstone", "Redstone"),
        Item::Lapis => t(lang, "Lápis-lazúli", "Lapis Lazuli"),
        Item::Diamond => t(lang, "Diamante", "Diamond"),
        Item::Emerald => t(lang, "Esmeralda", "Emerald"),
        Item::WoodenSword => t(lang, "Espada de madeira", "Wooden Sword"),
        Item::StoneSword => t(lang, "Espada de pedra", "Stone Sword"),
        Item::Bow => t(lang, "Arco", "Bow"),
        Item::Arrow => t(lang, "Flecha", "Arrow"),
        Item::RottenFlesh => t(lang, "Carne podre", "Rotten Flesh"),
        Item::Bone => t(lang, "Osso", "Bone"),
        Item::StringItem => t(lang, "Barbante", "String"),
        Item::Gunpowder => t(lang, "Pólvora", "Gunpowder"),
        Item::Leather => t(lang, "Couro", "Leather"),
        Item::Feather => t(lang, "Pena", "Feather"),
        Item::RawPorkchop => t(lang, "Carne de porco crua", "Raw Porkchop"),
        Item::RawBeef => t(lang, "Carne bovina crua", "Raw Beef"),
        Item::RawChicken => t(lang, "Frango cru", "Raw Chicken"),
        Item::RawMutton => t(lang, "Carneiro cru", "Raw Mutton"),
        Item::IronIngot => t(lang, "Lingote de ferro", "Iron Ingot"),
        Item::CopperIngot => t(lang, "Lingote de cobre", "Copper Ingot"),
        Item::GoldIngot => t(lang, "Lingote de ouro", "Gold Ingot"),
        Item::Charcoal => t(lang, "Carvão", "Charcoal"),
        Item::IronPickaxe => t(lang, "Picareta de ferro", "Iron Pickaxe"),
        Item::IronAxe => t(lang, "Machado de ferro", "Iron Axe"),
        Item::IronSword => t(lang, "Espada de ferro", "Iron Sword"),
        Item::DiamondPickaxe => t(lang, "Picareta de diamante", "Diamond Pickaxe"),
        Item::DiamondAxe => t(lang, "Machado de diamante", "Diamond Axe"),
        Item::DiamondSword => t(lang, "Espada de diamante", "Diamond Sword"),
        Item::FlintAndSteel => t(lang, "Isqueiro", "Flint and Steel"),
        Item::GoldenPickaxe => t(lang, "Picareta de ouro", "Golden Pickaxe"),
        Item::GoldenAxe => t(lang, "Machado de ouro", "Golden Axe"),
        Item::GoldenSword => t(lang, "Espada de ouro", "Golden Sword"),
        Item::WoodenShovel => t(lang, "Pá de madeira", "Wooden Shovel"),
        Item::WoodenHoe => t(lang, "Enxada de madeira", "Wooden Hoe"),
        Item::StoneShovel => t(lang, "Pá de pedra", "Stone Shovel"),
        Item::StoneHoe => t(lang, "Enxada de pedra", "Stone Hoe"),
        Item::IronShovel => t(lang, "Pá de ferro", "Iron Shovel"),
        Item::IronHoe => t(lang, "Enxada de ferro", "Iron Hoe"),
        Item::GoldenShovel => t(lang, "Pá de ouro", "Golden Shovel"),
        Item::GoldenHoe => t(lang, "Enxada de ouro", "Golden Hoe"),
        Item::DiamondShovel => t(lang, "Pá de diamante", "Diamond Shovel"),
        Item::DiamondHoe => t(lang, "Enxada de diamante", "Diamond Hoe"),
        Item::CookedPorkchop => t(lang, "Carne de porco cozida", "Cooked Porkchop"),
        Item::CookedBeef => t(lang, "Bife cozido", "Cooked Beef"),
        Item::CookedChicken => t(lang, "Frango cozido", "Cooked Chicken"),
        Item::CookedMutton => t(lang, "Carneiro cozido", "Cooked Mutton"),
        Item::Honeycomb => t(lang, "Favo de mel", "Honeycomb"),
        Item::SlimeBall => t(lang, "Bola de slime", "Slime Ball"),
        Item::Quartz => t(lang, "Quartzo", "Quartz"),
        Item::Flint => t(lang, "Sílex", "Flint"),
        Item::TripWireHook => t(lang, "Gancho de armadilha", "Tripwire Hook"),
        Item::EnderPearl => t(lang, "Pérola do Ender", "Ender Pearl"),
        Item::Snowball => t(lang, "Bola de neve", "Snowball"),
        Item::BlazeRod => t(lang, "Vara de Blaze", "Blaze Rod"),
        Item::GhastTear => t(lang, "Lágrima de Ghast", "Ghast Tear"),
        Item::PhantomMembrane => t(lang, "Membrana de Phantom", "Phantom Membrane"),
        Item::SpiderEye => t(lang, "Olho de Aranha", "Spider Eye"),
        Item::PrismarineShard => t(lang, "Fragmento de Prismarinho", "Prismarine Shard"),
        Item::SpawnEgg(kind) => match kind {
            voxel_skeleton::entity::EntityKind::Pig => {
                t(lang, "Ovo de Porco", "Pig Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Cow => {
                t(lang, "Ovo de Vaca", "Cow Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Sheep => {
                t(lang, "Ovo de Ovelha", "Sheep Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Chicken => {
                t(lang, "Ovo de Galinha", "Chicken Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Zombie => {
                t(lang, "Ovo de Zumbi", "Zombie Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Skeleton => {
                t(lang, "Ovo de Esqueleto", "Skeleton Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Creeper => {
                t(lang, "Ovo de Creeper", "Creeper Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Spider => {
                t(lang, "Ovo de Aranha", "Spider Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Husk => {
                t(lang, "Ovo de Husk", "Husk Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Drowned => {
                t(lang, "Ovo de Afogado", "Drowned Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Stray => {
                t(lang, "Ovo de Stray", "Stray Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Bogged => {
                t(lang, "Ovo de Bogged", "Bogged Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::WitherSkeleton => {
                t(lang, "Ovo de Esqueleto Wither", "Wither Skeleton Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::CaveSpider => {
                t(lang, "Ovo de Aranha da Caverna", "Cave Spider Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Enderman => {
                t(lang, "Ovo de Enderman", "Enderman Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Witch => {
                t(lang, "Ovo de Bruxa", "Witch Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Pillager => {
                t(lang, "Ovo de Pillager", "Pillager Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Vindicator => {
                t(lang, "Ovo de Vindicator", "Vindicator Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Evoker => {
                t(lang, "Ovo de Evocador", "Evoker Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Slime => {
                t(lang, "Ovo de Slime", "Slime Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::MagmaCube => {
                t(lang, "Ovo de Cubo de Magma", "Magma Cube Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Phantom => {
                t(lang, "Ovo de Phantom", "Phantom Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Warden => {
                t(lang, "Ovo de Warden", "Warden Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Wolf => {
                t(lang, "Ovo de Lobo", "Wolf Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Villager => {
                t(lang, "Ovo de Vilager", "Villager Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::IronGolem => {
                t(lang, "Ovo de Golem de Ferro", "Iron Golem Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Fox => {
                t(lang, "Ovo de Raposa", "Fox Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Rabbit => {
                t(lang, "Ovo de Coelho", "Rabbit Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Bat => {
                t(lang, "Ovo de Morcego", "Bat Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Bee => {
                t(lang, "Ovo de Abelha", "Bee Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Squid => {
                t(lang, "Ovo de Lula", "Squid Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::PolarBear => {
                t(lang, "Ovo de Urso Polar", "Polar Bear Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Goat => {
                t(lang, "Ovo de Cabra", "Goat Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Parrot => {
                t(lang, "Ovo de Papagaio", "Parrot Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Turtle => {
                t(lang, "Ovo de Tartaruga", "Turtle Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::Dolphin => {
                t(lang, "Ovo de Golfinho", "Dolphin Spawn Egg")
            }
            voxel_skeleton::entity::EntityKind::PlayerWide => {
                t(lang, "Ovo de Jogador", "Player Spawn Egg")
            }
        },
    }
}

fn block_name(lang: Lang, block: Block) -> &'static str {
    match block {
        Block::Air => t(lang, "Ar", "Air"),
        Block::Grass => t(lang, "Grama", "Grass Block"),
        Block::Dirt => t(lang, "Terra", "Dirt"),
        Block::Stone => t(lang, "Pedra", "Stone"),
        Block::Planks => t(lang, "Tábuas", "Oak Planks"),
        Block::Log => t(lang, "Tronco", "Oak Log"),
        Block::Leaves => t(lang, "Folhas", "Oak Leaves"),
        Block::Sand => t(lang, "Areia", "Sand"),
        Block::Glass => t(lang, "Vidro", "Glass"),
        Block::Water => t(lang, "Água", "Water"),
        Block::Lava => t(lang, "Lava", "Lava"),
        Block::SnowBlock => t(lang, "Bloco de neve", "Snow Block"),
        Block::CoarseDirt => t(lang, "Terra grossa", "Coarse Dirt"),
        Block::PackedIce => t(lang, "Gelo compactado", "Packed Ice"),
        Block::PowderSnow => t(lang, "Neve fofa", "Powder Snow"),
        Block::Ice => t(lang, "Gelo", "Ice"),
        Block::Terracotta => t(lang, "Terracota", "Terracotta"),
        Block::WhiteTerracotta => t(lang, "Terracota branca", "White Terracotta"),
        Block::OrangeTerracotta => t(lang, "Terracota laranja", "Orange Terracotta"),
        Block::YellowTerracotta => t(lang, "Terracota amarela", "Yellow Terracotta"),
        Block::RedTerracotta => t(lang, "Terracota vermelha", "Red Terracotta"),
        Block::BrownTerracotta => t(lang, "Terracota marrom", "Brown Terracotta"),
        Block::LightGrayTerracotta => t(lang, "Terracota cinza-clara", "Light Gray Terracotta"),
        Block::Mud => t(lang, "Lama", "Mud"),
        Block::Podzol => t(lang, "Podzol", "Podzol"),
        Block::Mycelium => t(lang, "Micélio", "Mycelium"),
        Block::DeepslateIronOre => t(lang, "Minério de ferro de ardósia", "Deepslate Iron Ore"),
        Block::RawIronBlock => t(lang, "Bloco de ferro bruto", "Raw Iron Block"),
        Block::RawCopperBlock => t(lang, "Bloco de cobre bruto", "Raw Copper Block"),
        Block::DeepslateCoalOre => t(lang, "Minério de carvão de ardósia", "Deepslate Coal Ore"),
        Block::DeepslateCopperOre => t(lang, "Minério de cobre de ardósia", "Deepslate Copper Ore"),
        Block::DeepslateGoldOre => t(lang, "Minério de ouro de ardósia", "Deepslate Gold Ore"),
        Block::DeepslateRedstoneOre => t(lang, "Minério de redstone de ardósia", "Deepslate Redstone Ore"),
        Block::DeepslateLapisOre => t(lang, "Minério de lápis-lazúli de ardósia", "Deepslate Lapis Lazuli Ore"),
        Block::DeepslateDiamondOre => t(lang, "Minério de diamante de ardósia", "Deepslate Diamond Ore"),
        Block::DeepslateEmeraldOre => t(lang, "Minério de esmeralda de ardósia", "Deepslate Emerald Ore"),
        Block::InfestedStone => t(lang, "Pedra infestada", "Infested Stone"),
        Block::InfestedDeepslate => t(lang, "Ardósia infestada", "Infested Deepslate"),
        Block::DarkOakPlanks => t(lang, "Tábuas de carvalho escuro", "Dark Oak Planks"),
        Block::DarkOakFence => t(lang, "Cerca de carvalho escuro", "Dark Oak Fence"),
        Block::Rail => t(lang, "Trilho", "Rail"),
        Block::Cobweb => t(lang, "Teia de aranha", "Cobweb"),
        Block::GlowLichen => t(lang, "Líquen brilhante", "Glow Lichen"),
        Block::PointedDripstone => t(lang, "Dripstone pontiagudo", "Pointed Dripstone"),
        Block::AmethystBlock => t(lang, "Bloco de ametista", "Block of Amethyst"),
        Block::BuddingAmethyst => t(lang, "Ametista brotando", "Budding Amethyst"),
        Block::AmethystCluster => t(lang, "Cacho de ametista", "Amethyst Cluster"),
        Block::SmallAmethystBud => t(lang, "Broto de ametista pequeno", "Small Amethyst Bud"),
        Block::MediumAmethystBud => t(lang, "Broto de ametista médio", "Medium Amethyst Bud"),
        Block::LargeAmethystBud => t(lang, "Broto de ametista grande", "Large Amethyst Bud"),
        Block::SmoothBasalt => t(lang, "Basalto liso", "Smooth Basalt"),
        Block::ChiseledSandstone => t(lang, "Arenito talhado", "Chiseled Sandstone"),
        Block::CutSandstone => t(lang, "Arenito cortado", "Cut Sandstone"),
        Block::SandstoneStairsNorth => t(lang, "Escada de arenito (N)", "Sandstone Stairs"),
        Block::SandstoneStairsSouth => t(lang, "Escada de arenito (S)", "Sandstone Stairs"),
        Block::SandstoneStairsWest => t(lang, "Escada de arenito (O)", "Sandstone Stairs"),
        Block::SandstoneStairsEast => t(lang, "Escada de arenito (L)", "Sandstone Stairs"),
        Block::SandstoneSlab => t(lang, "Laje de arenito", "Sandstone Slab"),
        Block::SandstoneSlabTop => t(lang, "Laje de arenito (topo)", "Sandstone Slab"),
        Block::Bedrock => t(lang, "Rocha-mãe", "Bedrock"),
        Block::Cobblestone => t(lang, "Pedregulho", "Cobblestone"),
        Block::CraftingTable => t(lang, "Mesa de trabalho", "Crafting Table"),
        Block::Sandstone => t(lang, "Arenito", "Sandstone"),
        Block::SnowyGrass => t(lang, "Bloco de neve", "Snow Block"),
        Block::Cactus => t(lang, "Cacto", "Cactus"),
        Block::Deepslate => t(lang, "Ardósia profunda", "Deepslate"),
        Block::Sculk => t(lang, "Sculk", "Sculk"),
        Block::MossBlock => t(lang, "Bloco de musgo", "Moss Block"),
        Block::DripstoneBlock => t(lang, "Bloco de dripstone", "Dripstone Block"),
        Block::Fire => t(lang, "Fogo", "Fire"),
        Block::JungleLog => t(lang, "Tronco de selva", "Jungle Log"),
        Block::JungleWood => t(lang, "Madeira de selva", "Jungle Wood"),
        Block::JunglePlanks => t(lang, "Tábuas de selva", "Jungle Planks"),
        Block::JungleStairsNorth => t(lang, "Escada de selva", "Jungle Stairs"),
        Block::JungleStairsSouth => t(lang, "Escada de selva", "Jungle Stairs"),
        Block::JungleStairsWest => t(lang, "Escada de selva", "Jungle Stairs"),
        Block::JungleStairsEast => t(lang, "Escada de selva", "Jungle Stairs"),
        Block::JungleSlab => t(lang, "Laje de selva", "Jungle Slab"),
        Block::JungleSlabTop => t(lang, "Laje de selva", "Jungle Slab"),
        Block::JungleFence => t(lang, "Cerca de selva", "Jungle Fence"),
        Block::JungleDoorLower => t(lang, "Porta de selva", "Jungle Door"),
        Block::JungleDoorUpper => t(lang, "Porta de selva", "Jungle Door"),
        Block::JungleTrapdoor => t(lang, "Alçapão de selva", "Jungle Trapdoor"),
        Block::JungleTrapdoorTop => t(lang, "Alçapão de selva", "Jungle Trapdoor"),
        Block::Granite => t(lang, "Granito", "Granite"),
        Block::PolishedGranite => t(lang, "Granito polido", "Polished Granite"),
        Block::Diorite => t(lang, "Diorito", "Diorite"),
        Block::PolishedDiorite => t(lang, "Diorito polido", "Polished Diorite"),
        Block::Andesite => t(lang, "Andesito", "Andesite"),
        Block::PolishedAndesite => t(lang, "Andesito polido", "Polished Andesite"),
        Block::Tuff => t(lang, "Tufo", "Tuff"),
        Block::Calcite => t(lang, "Calcita", "Calcite"),
        Block::RedSand => t(lang, "Areia vermelha", "Red Sand"),
        Block::RedSandstone => t(lang, "Arenito vermelho", "Red Sandstone"),
        Block::SmoothStone => t(lang, "Pedra lisa", "Smooth Stone"),
        Block::CobbedDeepslate => t(lang, "Ardósia profunda de pedregulho", "Cobbled Deepslate"),
        Block::PolishedDeepslate => t(lang, "Ardósia profunda polida", "Polished Deepslate"),
        Block::DeepslateBricks => t(lang, "Tijolos de ardósia profunda", "Deepslate Bricks"),
        Block::DeepslateTiles => t(lang, "Azulejos de ardósia profunda", "Deepslate Tiles"),
        Block::CoalOre => t(lang, "Minério de carvão", "Coal Ore"),
        Block::IronOre => t(lang, "Minério de ferro", "Iron Ore"),
        Block::CopperOre => t(lang, "Minério de cobre", "Copper Ore"),
        Block::GoldOre => t(lang, "Minério de ouro", "Gold Ore"),
        Block::RedstoneOre => t(lang, "Minério de redstone", "Redstone Ore"),
        Block::LapisOre => t(lang, "Minério de lápis-lazúli", "Lapis Lazuli Ore"),
        Block::DiamondOre => t(lang, "Minério de diamante", "Diamond Ore"),
        Block::EmeraldOre => t(lang, "Minério de esmeralda", "Emerald Ore"),
        Block::StoneBricks => t(lang, "Tijolos de pedra", "Stone Bricks"),
        Block::Pumpkin => t(lang, "Abóbora", "Pumpkin"),
        Block::Melon => t(lang, "Melão", "Melon"),
        Block::Bookshelf => t(lang, "Estante de livros", "Bookshelf"),
        Block::HayBale => t(lang, "Fardo de feno", "Hay Bale"),
        Block::Terracotta => t(lang, "Terracota", "Terracotta"),
        Block::WhiteWool => t(lang, "Lã branca", "White Wool"),
        Block::RedWool => t(lang, "Lã vermelha", "Red Wool"),
        Block::Glowstone => t(lang, "Glowstone", "Glowstone"),
        Block::QuartzBlock => t(lang, "Bloco de quartzo", "Quartz Block"),
        Block::PurpurBlock => t(lang, "Bloco de púrpura", "Purpur Block"),
        Block::EndStone => t(lang, "Pedra do fim", "End Stone"),
        Block::Obsidian => t(lang, "Obsidiana", "Obsidian"),
        Block::Netherrack => t(lang, "Netherrack", "Netherrack"),
        Block::SoulSand => t(lang, "Areia da alma", "Soul Sand"),
        Block::Gravel => t(lang, "Cascalho", "Gravel"),
        Block::Clay => t(lang, "Argila", "Clay"),
        Block::Tnt => t(lang, "TNT", "TNT"),
        Block::BirchLog => t(lang, "Tronco de bétula", "Birch Log"),
        Block::BirchPlanks => t(lang, "Tábuas de bétula", "Birch Planks"),
        Block::SpruceLog => t(lang, "Tronco de abeto", "Spruce Log"),
        Block::SprucePlanks => t(lang, "Tábuas de abeto", "Spruce Planks"),
        Block::Ice => t(lang, "Gelo", "Ice"),
        Block::Furnace => t(lang, "Fornalha", "Furnace"),
        Block::OakStairsNorth
        | Block::OakStairsSouth
        | Block::OakStairsWest
        | Block::OakStairsEast => t(lang, "Escada de carvalho", "Oak Stairs"),
        Block::CobbleStairsNorth
        | Block::CobbleStairsSouth
        | Block::CobbleStairsWest
        | Block::CobbleStairsEast => t(lang, "Escada de pedra", "Cobblestone Stairs"),
        Block::OakSlab | Block::OakSlabTop => t(lang, "Laje de carvalho", "Oak Slab"),
        Block::CobbleSlab | Block::CobbleSlabTop => t(lang, "Laje de pedra", "Cobblestone Slab"),
        Block::OakFence => t(lang, "Cerca de carvalho", "Oak Fence"),
        Block::BirchFence => t(lang, "Cerca de bétula", "Birch Fence"),
        Block::SpruceFence => t(lang, "Cerca de abeto", "Spruce Fence"),
        Block::CobblestoneWall => t(lang, "Muro de pedra", "Cobblestone Wall"),
        Block::OakDoorLower | Block::OakDoorUpper | Block::OakDoorLowerOpen | Block::OakDoorUpperOpen => t(lang, "Porta de carvalho", "Oak Door"),
        Block::SpruceDoorLower | Block::SpruceDoorUpper | Block::SpruceDoorLowerOpen | Block::SpruceDoorUpperOpen => t(lang, "Porta de abeto", "Spruce Door"),
        Block::BirchDoorLower | Block::BirchDoorUpper | Block::BirchDoorLowerOpen | Block::BirchDoorUpperOpen => t(lang, "Porta de bétula", "Birch Door"),
        Block::OakTrapdoor | Block::OakTrapdoorTop | Block::OakTrapdoorOpen | Block::OakTrapdoorTopOpen => t(lang, "Alçapão de carvalho", "Oak Trapdoor"),
        Block::SpruceTrapdoor | Block::SpruceTrapdoorTop | Block::SpruceTrapdoorOpen | Block::SpruceTrapdoorTopOpen => t(lang, "Alçapão de abeto", "Spruce Trapdoor"),
        Block::BirchTrapdoor | Block::BirchTrapdoorTop | Block::BirchTrapdoorOpen | Block::BirchTrapdoorTopOpen => t(lang, "Alçapão de bétula", "Birch Trapdoor"),
        Block::Candle | Block::CandleLit => t(lang, "Vela", "Candle"),
        Block::WhiteCandle | Block::WhiteCandleLit => t(lang, "Vela branca", "White Candle"),
        Block::OrangeCandle | Block::OrangeCandleLit => t(lang, "Vela laranja", "Orange Candle"),
        Block::Lever | Block::LeverOn => t(lang, "Alavanca", "Lever"),
        Block::RedstoneTorch => t(lang, "Tocha de redstone", "Redstone Torch"),
        Block::StoneButton | Block::StoneButtonPressed => t(lang, "Botão de pedra", "Stone Button"),
        Block::WoodenButton | Block::WoodenButtonPressed => t(lang, "Botão de madeira", "Oak Button"),
        Block::RedstoneDust => t(lang, "Poeira de redstone", "Redstone Dust"),
        Block::StonePressurePlate | Block::StonePressurePlatePressed => t(lang, "Placa de pedra", "Stone Pressure Plate"),
        Block::WoodenPressurePlate | Block::WoodenPressurePlatePressed => t(lang, "Placa de madeira", "Oak Pressure Plate"),
        Block::PistonNorth | Block::PistonSouth | Block::PistonWest | Block::PistonEast | Block::PistonUp | Block::PistonDown => t(lang, "Pistão", "Piston"),
        Block::StickyPistonNorth | Block::StickyPistonSouth | Block::StickyPistonWest | Block::StickyPistonEast | Block::StickyPistonUp | Block::StickyPistonDown => t(lang, "Pistão grudento", "Sticky Piston"),
        Block::PistonHeadNorth | Block::PistonHeadSouth | Block::PistonHeadWest | Block::PistonHeadEast | Block::PistonHeadUp | Block::PistonHeadDown => t(lang, "Cabeça de pistão", "Piston Head"),
        Block::RepeaterNorth | Block::RepeaterNorthOn | Block::RepeaterSouth | Block::RepeaterSouthOn | Block::RepeaterWest | Block::RepeaterWestOn | Block::RepeaterEast | Block::RepeaterEastOn => t(lang, "Repetidor de redstone", "Redstone Repeater"),
        Block::ComparatorNorth | Block::ComparatorNorthOn | Block::ComparatorNorthSubtract | Block::ComparatorNorthSubtractOn | Block::ComparatorSouth | Block::ComparatorSouthOn | Block::ComparatorSouthSubtract | Block::ComparatorSouthSubtractOn | Block::ComparatorWest | Block::ComparatorWestOn | Block::ComparatorWestSubtract | Block::ComparatorWestSubtractOn | Block::ComparatorEast | Block::ComparatorEastOn | Block::ComparatorEastSubtract | Block::ComparatorEastSubtractOn => t(lang, "Comparador de redstone", "Redstone Comparator"),
        Block::RedstoneLamp | Block::RedstoneLampOn => t(lang, "Lâmpada de redstone", "Redstone Lamp"),
        Block::ChestNorth | Block::ChestSouth | Block::ChestWest | Block::ChestEast => t(lang, "Baú", "Chest"),
        Block::Barrel => t(lang, "Barril", "Barrel"),
        Block::TrappedChestNorth | Block::TrappedChestSouth | Block::TrappedChestWest | Block::TrappedChestEast => t(lang, "Baú com armadilha", "Trapped Chest"),
        Block::BedWhiteFootNorth | Block::BedWhiteFootSouth | Block::BedWhiteFootWest | Block::BedWhiteFootEast | Block::BedWhiteHeadNorth | Block::BedWhiteHeadSouth | Block::BedWhiteHeadWest | Block::BedWhiteHeadEast => t(lang, "Cama branca", "White Bed"),
        Block::BedRedFootNorth | Block::BedRedFootSouth | Block::BedRedFootWest | Block::BedRedFootEast | Block::BedRedHeadNorth | Block::BedRedHeadSouth | Block::BedRedHeadWest | Block::BedRedHeadEast => t(lang, "Cama vermelha", "Red Bed"),
        // Generated registry tail: raw name until the pack language
        // strings are wired into this label.
        Block::Other(n) => voxel_skeleton::block_data::GENERATED_BLOCK_NAMES
            .get(n as usize)
            .copied()
            .unwrap_or("minecraft:air")
            .strip_prefix("minecraft:")
            .unwrap_or("air"),
    }
}

pub(crate) fn game_mode_label(lang: Lang, mode: &str) -> String {
    match mode {
        "creative" => t(lang, "Criativo", "Creative").to_string(),
        "survival" => t(lang, "Sobrevivência", "Survival").to_string(),
        other => other.to_string(),
    }
}

/// Create-world mode button readout: vanilla uses the `gameMode.*`
/// keys ("Survival Mode" / "Creative Mode"), unlike the world-list
/// rows which use the shorter `selectWorld.gameMode.*` names.
fn game_mode_button_label(lang: Lang, mode: &str) -> String {
    match mode {
        "creative" => t(lang, "Modo Criativo", "Creative Mode").to_string(),
        "survival" => t(lang, "Modo Sobrevivência", "Survival Mode").to_string(),
        other => other.to_string(),
    }
}

pub(crate) fn difficulty_label(lang: Lang, difficulty: &str) -> String {
    match difficulty {
        "peaceful" => t(lang, "Pacífica", "Peaceful").to_string(),
        "easy" => t(lang, "Fácil", "Easy").to_string(),
        "hard" => t(lang, "Difícil", "Hard").to_string(),
        "normal" => t(lang, "Padrão", "Normal").to_string(),
        other => other.to_string(),
    }
}

fn next_difficulty(current: &str) -> &'static str {
    match current {
        "peaceful" => "easy",
        "easy" => "normal",
        "normal" => "hard",
        _ => "peaceful",
    }
}

fn next_graphics(current: &str) -> &'static str {
    match current {
        "fast" => "beautiful",
        "beautiful" => "fabulous",
        _ => "fast",
    }
}

fn next_max_fps(current: u32) -> u32 {
    match current {
        30 => 60,
        60 => 120,
        120 => 0,
        _ => 30,
    }
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.to_string_lossy().into_owned())
}

/// Create-world seed parsing, vanilla semantics: a signed decimal
/// parses as-is; anything else is hashed with Java's
/// `String.hashCode` over UTF-16 code units (`h = 31*h + unit`,
/// sign-extended to long). Empty text = random (`None`). This makes
/// every non-empty seed text valid, like the jar (audit: string and
/// negative seeds were rejected).
fn parse_world_seed(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(v) = text.parse::<i64>() {
        return Some(v as u64);
    }
    let mut h: i32 = 0;
    for unit in text.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    Some(h as i64 as u64)
}

/// Folder slug for a display name (lowercase, non `[a-z0-9_-]` runs become
/// `-`, edges trimmed). Empty when the name has no slug characters at all.
fn slug_base(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if ch == '_' || ch == '-' {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches(|c| c == '-' || c == '_').to_string()
}

fn truncate_slug(slug: &str, max: usize) -> String {
    slug.chars()
        .take(max)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string()
}

/// Preview of the folder the world will be created in: slugified name,
/// truncated to 32 chars, with `-2`, `-3`, ... appended on collision with
/// an existing world folder (main owns the real creation rule in T3).
fn slug_preview(name: &str, worlds: &[WorldSummary]) -> String {
    let base = slug_base(name);
    let base = if base.is_empty() {
        "mundo".to_string()
    } else {
        base
    };
    let taken = |candidate: &str| {
        worlds
            .iter()
            .any(|w| folder_name(&w.dir) == candidate)
    };
    let candidate = truncate_slug(&base, 32);
    if !candidate.is_empty() && !taken(&candidate) {
        return candidate;
    }
    for n in 2.. {
        let suffix = format!("-{n}");
        let keep = 32usize.saturating_sub(suffix.len());
        let mut candidate = truncate_slug(&base, keep.max(1));
        if candidate.is_empty() {
            candidate = "mundo".to_string();
        }
        candidate.push_str(&suffix);
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

/// `YYYY-MM-DD HH:MM:SS` (UTC) from a `SystemTime`, no chrono dependency.
fn format_system_time(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (hh, mm, ss) = (tod / 3600, (tod % 3600) / 60, tod % 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 146_097 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02} {hh:02}:{mm:02}:{ss:02}")
}

/// Hotbar rect the HUD rows anchor to: the drawn sprite frame when the
/// hotbar sprite is active, otherwise the procedural 3D hotbar rect
/// (45% of the screen width centered at the base, top edge at the bottom
/// 9% of the screen). Pure geometry so the anchor can be unit-tested.
fn hud_anchor_rect(screen: Rect, sprite_frame: Option<Rect>) -> Rect {
    if let Some(frame) = sprite_frame {
        return frame;
    }
    let w = screen.width() * 0.45;
    Rect::from_min_size(
        Pos2::new(
            screen.center().x - w * 0.5,
            screen.bottom() - screen.height() * 0.09,
        ),
        Vec2::new(w, screen.height() * 0.09),
    )
}

/// XP required to advance from `level` to `level + 1` (vanilla curve:
/// `2L+7` below 16, `5L-38` for 16..=30, `9L-158` above). Saturating so
/// an absurd level can never overflow.
pub fn xp_for_next_level(level: u32) -> u32 {
    match level {
        0..=15 => level * 2 + 7,
        16..=30 => level * 5 - 38,
        _ => level.saturating_mul(9).saturating_sub(158),
    }
}

/// Splits a total XP amount into `(level, progress_fraction)` with the
/// vanilla curve; the fraction is into the current level (0.0 at an exact
/// level boundary, never 1.0).
pub fn level_from_total_xp(total: u32) -> (u32, f32) {
    let mut level = 0u32;
    let mut remaining = total;
    loop {
        let need = xp_for_next_level(level);
        if remaining < need {
            return (level, remaining as f32 / need as f32);
        }
        remaining -= need;
        level += 1;
    }
}

/// One hotbar sprite cell: `(20x20 slot, 16x16 item area)` at logical
/// scale `u = frame.width() / 182` (the vanilla 182x22 hotbar sprite: nine
/// 20x20 slots starting at (1, 1), item at slot + 2, selection frame 24x24
/// centered on the slot). Pure geometry so the mapping can be tested.
fn hotbar_slot_rects(frame: Rect, index: usize) -> (Rect, Rect) {
    let u = frame.width() / 182.0;
    let slot = Rect::from_min_size(
        frame.min + Vec2::new((1.0 + 20.0 * index as f32) * u, u),
        Vec2::splat(20.0 * u),
    );
    let item = Rect::from_min_size(slot.min + Vec2::splat(2.0 * u), Vec2::splat(16.0 * u));
    (slot, item)
}

/// XP bar rect: directly above the hotbar anchor, same width and left
/// edge, height at the vanilla 5/182 proportion of the bar width (5
/// logical px of the 182-px hotbar sprite).
fn xp_bar_rect(anchor: Rect) -> Rect {
    let h = anchor.width() * 5.0 / 182.0;
    Rect::from_min_size(
        Pos2::new(anchor.left(), anchor.top() - h),
        Vec2::new(anchor.width(), h),
    )
}

/// Vanilla maximum air supply (ticks): the bubble row appears only
/// below this (`Player::air_supply` in player.rs uses the same 300).
pub const HUD_MAX_AIR: i32 = 300;

/// One air-bubble icon state for the HUD row: full bubble, empty
/// (air lost), or bursting (the last full bubble at an exact multiple
/// of 30 ticks of air, vanilla `Gui.renderAirBubbles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AirBubble {
    Full,
    Empty,
    Bursting,
}

/// Bubble state for icon `index_from_right` (0 = rightmost, above the
/// hunger row) at `air` ticks remaining. Vanilla shows one bubble per
/// started 30-tick unit (`ceil(air/30)`, clamped to 10 icons); the
/// last full bubble bursts at exact 30-tick boundaries.
fn air_bubble(air: i32, index_from_right: usize) -> AirBubble {
    let air = air.clamp(0, HUD_MAX_AIR);
    let full_count = ((air + 29) / 30).min(10) as usize;
    if index_from_right < full_count {
        if air > 0 && air % 30 == 0 && index_from_right == full_count - 1 {
            AirBubble::Bursting
        } else {
            AirBubble::Full
        }
    } else {
        AirBubble::Empty
    }
}

/// Vanilla HUD icon metrics derived from the 182-px hotbar frame:
/// `(icon, stride)` = the 9x9 heart/food sprite and its 8-px pitch, both
/// scaled by `anchor.width() / 182` (icons overlap by one frame px, as in
/// vanilla). Never a fixed pixel size: the row tracks the hotbar.
fn hud_icon_metrics(anchor: Rect) -> (f32, f32) {
    let scale = anchor.width() / 182.0;
    (9.0 * scale, 8.0 * scale)
}

/// Centre of heart icon `index` (0 = leftmost): the row starts flush with
/// the hotbar's left edge.
fn heart_icon_center(anchor: Rect, center_y: f32, index: usize) -> Pos2 {
    let (icon, stride) = hud_icon_metrics(anchor);
    Pos2::new(anchor.left() + icon * 0.5 + index as f32 * stride, center_y)
}

/// Centre of food icon `index` counted from the RIGHT (0 = rightmost):
/// the row starts flush with the hotbar's right edge and fills
/// right-to-left, so `half_level(food, index)` empties from the right.
fn food_icon_center(anchor: Rect, center_y: f32, index: usize) -> Pos2 {
    let (icon, stride) = hud_icon_metrics(anchor);
    Pos2::new(anchor.right() - icon * 0.5 - index as f32 * stride, center_y)
}

/// Centre y of the hearts/food icon row: one frame px above the XP bar
/// top, so the 9-px icons sit fully above the 182x5 bar (vanilla stacks
/// hotbar -> XP bar -> heart row with a 1-px gap).
fn hud_row_center_y(anchor: Rect) -> f32 {
    let (icon, _) = hud_icon_metrics(anchor);
    let scale = anchor.width() / 182.0;
    xp_bar_rect(anchor).top() - scale - icon * 0.5
}

/// Procedural XP bar: near-black track (#1c1c1c) inside a thin darker
/// border with a bright green (#80ff20) fill scaled to `frac`.
fn draw_xp_bar(painter: &egui::Painter, rect: Rect, frac: f32) {
    let border = Color32::from_rgb(8, 8, 8);
    let track = Color32::from_rgb(28, 28, 28);
    let fill = Color32::from_rgb(128, 255, 32);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, border);
    let inset = (rect.height() * 0.25).clamp(0.5, 2.0);
    let inner = rect.shrink(inset);
    if inner.width() <= 0.0 || inner.height() <= 0.0 {
        return;
    }
    painter.rect_filled(inner, egui::CornerRadius::ZERO, track);
    let w = inner.width() * frac.clamp(0.0, 1.0);
    if w > 0.0 {
        painter.rect_filled(
            Rect::from_min_size(inner.min, Vec2::new(w, inner.height())),
            egui::CornerRadius::ZERO,
            fill,
        );
    }
}

/// Half-heart units (0..=20) for icon `index` of 10: 2 full, 1 half, 0 empty.
fn half_level(units: i32, index: i32) -> i32 {
    (units - index * 2).clamp(0, 2)
}

fn draw_heart_shape(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.30;
    painter.circle_filled(center + Vec2::new(-size * 0.22, -size * 0.12), r, color);
    painter.circle_filled(center + Vec2::new(size * 0.22, -size * 0.12), r, color);
    let triangle = vec![
        Pos2::new(center.x - size * 0.48, center.y - size * 0.02),
        Pos2::new(center.x + size * 0.48, center.y - size * 0.02),
        Pos2::new(center.x, center.y + size * 0.48),
    ];
    painter.add(egui::Shape::convex_polygon(triangle, color, Stroke::NONE));
}

fn draw_heart(painter: &egui::Painter, center: Pos2, size: f32, level: i32) {
    let full = Color32::from_rgb(232, 48, 48);
    let empty = Color32::from_rgb(72, 26, 26);
    match level {
        2 => draw_heart_shape(painter, center, size, full),
        1 => {
            draw_heart_shape(painter, center, size, empty);
            let clip = Rect::from_min_size(
                center - Vec2::new(size * 0.55, size * 0.55),
                Vec2::new(size * 0.55, size * 1.1),
            );
            let clipped = painter.with_clip_rect(clip);
            draw_heart_shape(&clipped, center, size, full);
        }
        _ => draw_heart_shape(painter, center, size, empty),
    }
}

fn draw_hunger_shape(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    meat: Color32,
    bone: Color32,
) {
    // Simplified drumstick: brown circle with a pale bone sticking out.
    painter.circle_filled(
        center + Vec2::new(-size * 0.06, -size * 0.06),
        size * 0.32,
        meat,
    );
    let bone_rect = Rect::from_center_size(
        center + Vec2::new(size * 0.20, size * 0.16),
        Vec2::new(size * 0.30, size * 0.12),
    );
    painter.rect_filled(bone_rect, egui::CornerRadius::same(2), bone);
    painter.circle_filled(
        center + Vec2::new(size * 0.34, size * 0.08),
        size * 0.10,
        bone,
    );
    painter.circle_filled(
        center + Vec2::new(size * 0.26, size * 0.26),
        size * 0.10,
        bone,
    );
}

fn draw_hunger(painter: &egui::Painter, center: Pos2, size: f32, level: i32) {
    let full_meat = Color32::from_rgb(168, 110, 52);
    let empty_meat = Color32::from_rgb(74, 54, 36);
    let full_bone = Color32::from_rgb(238, 225, 190);
    let empty_bone = Color32::from_rgb(105, 90, 68);
    match level {
        2 => draw_hunger_shape(painter, center, size, full_meat, full_bone),
        1 => {
            draw_hunger_shape(painter, center, size, empty_meat, empty_bone);
            let clip = Rect::from_min_size(
                center - Vec2::new(size * 0.55, size * 0.55),
                Vec2::new(size * 0.55, size * 1.1),
            );
            let clipped = painter.with_clip_rect(clip);
            draw_hunger_shape(&clipped, center, size, full_meat, full_bone);
        }
        _ => draw_hunger_shape(painter, center, size, empty_meat, empty_bone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_seed_parses_numbers_and_hashes_strings_like_java() {
        assert_eq!(parse_world_seed(""), None);
        assert_eq!(parse_world_seed("  "), None);
        assert_eq!(parse_world_seed("1337"), Some(1337));
        assert_eq!(parse_world_seed("-42"), Some((-42i64) as u64));
        // Java "hello".hashCode() == 99162322 (31*h + c over UTF-16).
        assert_eq!(parse_world_seed("hello"), Some(99162322));
        assert_eq!(parse_world_seed(" 42 "), Some(42));
    }

    #[test]
    fn boot_logo_rect_is_stable_between_splash_and_fade() {
        // The fade overlay reuses this rect, so the wordmark must sit
        // at the same place/width in both paints: 44% of screen width
        // (capped at 640), centered horizontally, axis at 40% height.
        for width in [854.0, 1280.0, 1920.0, 3840.0] {
            let screen = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(width, 720.0));
            let rect = GameMenu::boot_logo_rect(screen, Vec2::new(512.0, 128.0));
            let expect_w = (width * 0.44).min(640.0);
            assert!((rect.width() - expect_w).abs() < 0.01, "width {width}");
            assert!((rect.center().x - screen.center().x).abs() < 0.01);
            assert!((rect.center().y - 720.0 * 0.40).abs() < 0.01, "width {width}");
            assert!((rect.height() - expect_w * 0.25).abs() < 0.01);
        }
    }

    #[test]
    fn chest_panel_composites_generic54_at_verified_offsets() {
        // Synthetic sheet whose red channel encodes the source row:
        // the composed 176x166 panel must be rows 0..72 over
        // 128..222 of the sheet (jar pixel-verified offsets).
        use image::{GenericImage as _, GenericImageView as _};
        let mut img = image::DynamicImage::new_rgba8(256, 256);
        for y in 0..256u32 {
            for x in 0..256u32 {
                img.put_pixel(x, y, image::Rgba([y as u8, x as u8, 0, 255]));
            }
        }
        let panel = chest_panel_from_generic54(&img).expect("256px sheet composes");
        assert_eq!((panel.width(), panel.height()), (176, 166));
        let row = |y: u32| panel.get_pixel(3, y)[0] as u32;
        assert_eq!(row(0), 0);
        assert_eq!(row(71), 71);
        assert_eq!(row(72), 128);
        assert_eq!(row(165), 221);
        // Backpack item row 84 and hotbar 142 in the panel come from
        // sheet rows 140 and 198 (the jar's own slot rows).
        assert_eq!(row(84), 140);
        assert_eq!(row(142), 198);
        let small = image::DynamicImage::new_rgba8(64, 64);
        assert!(chest_panel_from_generic54(&small).is_none());
    }

    #[test]
    fn gui_scale_matches_vanilla_calculate_scale() {
        // Vanilla `Window.calculateScale`: largest scale fitting 320x240.
        assert_eq!(calculate_gui_scale(0, Vec2::new(854.0, 480.0)), 2);
        assert_eq!(calculate_gui_scale(0, Vec2::new(1280.0, 720.0)), 3);
        assert_eq!(calculate_gui_scale(0, Vec2::new(1920.0, 1080.0)), 4);
        assert_eq!(calculate_gui_scale(0, Vec2::new(2560.0, 1440.0)), 6);
        // Manual values clamp to what fits the window.
        assert_eq!(calculate_gui_scale(1, Vec2::new(1920.0, 1080.0)), 1);
        assert_eq!(calculate_gui_scale(2, Vec2::new(1280.0, 720.0)), 2);
        assert_eq!(calculate_gui_scale(4, Vec2::new(1280.0, 720.0)), 3);
        // Minimum 320x240 window stays at scale 1.
        assert_eq!(calculate_gui_scale(0, Vec2::new(320.0, 240.0)), 1);
    }

    #[test]
    fn title_layout_matches_vanilla_geometry() {
        // 854x480 is the 2x reference GUI: height/4 + 48 = 168.
        let lay = title_layout(Vec2::new(854.0, 480.0));
        assert_eq!(
            lay.singleplayer,
            Rect::from_min_size(Pos2::new(327.0, 168.0), Vec2::new(200.0, 20.0))
        );
        assert_eq!(lay.multiplayer.min, Pos2::new(327.0, 192.0));
        assert_eq!(lay.realms.min, Pos2::new(327.0, 216.0));
        assert_eq!(
            lay.options,
            Rect::from_min_size(Pos2::new(327.0, 252.0), Vec2::new(98.0, 20.0))
        );
        assert_eq!(lay.quit.min, Pos2::new(429.0, 252.0));
        assert_eq!(lay.language.min, Pos2::new(303.0, 252.0));
        assert_eq!(lay.accessibility.min, Pos2::new(531.0, 252.0));
        assert_eq!(lay.logo.min, Pos2::new(299.0, 30.0));
        assert_eq!(lay.edition.min, Pos2::new(363.0, 67.0));
        assert_eq!(lay.splash_anchor, Pos2::new(550.0, 69.0));
        // Every widget stays on screen and in order at the minimum GUI.
        for (w, h) in [(320.0, 240.0), (426.0, 240.0), (854.0, 480.0), (640.0, 360.0)] {
            let lay = title_layout(Vec2::new(w, h));
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            for r in [
                lay.singleplayer,
                lay.multiplayer,
                lay.realms,
                lay.options,
                lay.quit,
                lay.language,
                lay.accessibility,
            ] {
                assert!(screen.contains_rect(r), "widget {r:?} off screen at {w}x{h}");
            }
            assert!(lay.singleplayer.bottom() <= lay.multiplayer.top());
            assert!(lay.multiplayer.bottom() <= lay.realms.top());
            assert!(lay.realms.bottom() <= lay.options.top());
            assert!(lay.logo.bottom() <= lay.singleplayer.top());
        }
    }

    #[test]
    fn splash_pulse_and_scale_follow_vanilla_formula() {
        // sin(0) = 0 -> 1.8; quarter period -> 1.7; full period -> 1.8.
        assert!((splash_pulse(0.0) - 1.8).abs() < 1e-6);
        assert!((splash_pulse(250.0) - 1.7).abs() < 1e-6);
        assert!((splash_pulse(2000.0) - 1.8).abs() < 1e-6);
        assert!((splash_scale(1.8, 100.0) - 180.0 / 132.0).abs() < 1e-6);
    }

    #[test]
    fn hud_anchor_rect_matches_both_hotbar_modes() {
        let screen = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1000.0, 800.0));
        // Procedural: 45% wide centered, bottom 9% of the screen.
        let anchor = hud_anchor_rect(screen, None);
        assert!((anchor.width() - 450.0).abs() < 0.01);
        assert!((anchor.center().x - screen.center().x).abs() < 0.01);
        assert!((anchor.bottom() - screen.bottom()).abs() < 0.01);
        assert!((anchor.height() - 72.0).abs() < 0.01);
        // Sprite mode: the drawn frame wins verbatim.
        let frame = Rect::from_min_size(Pos2::new(275.0, 739.0), Vec2::new(450.0, 61.0));
        assert_eq!(hud_anchor_rect(screen, Some(frame)), frame);
    }

    #[test]
    fn air_bubbles_follow_vanilla_ceil_and_burst_rules() {
        // Full supply: bubbles 0..9 full; at exactly 300 the last one
        // satisfies the burst boundary, but the caller hides the whole
        // row at max air so it never paints.
        for i in 0..9 {
            assert_eq!(air_bubble(HUD_MAX_AIR, i), AirBubble::Full);
        }
        assert_eq!(air_bubble(HUD_MAX_AIR, 9), AirBubble::Bursting);
        // 285 ticks: ceil(285/30) = 10 full bubbles, last not bursting
        // (285 % 30 != 0).
        assert_eq!(air_bubble(285, 9), AirBubble::Full);
        // 270 ticks: 9 full, but the last full one bursts (270 % 30 == 0)
        // and index 9 (rightmost counted from right... 0-based from the
        // right edge) is empty.
        assert_eq!(air_bubble(270, 8), AirBubble::Bursting);
        assert_eq!(air_bubble(270, 9), AirBubble::Empty);
        // 0 air: all empty; negative (drown cycle) clamps to empty.
        assert_eq!(air_bubble(0, 0), AirBubble::Empty);
        assert_eq!(air_bubble(-19, 0), AirBubble::Empty);
        // 1 tick: one full bubble.
        assert_eq!(air_bubble(1, 0), AirBubble::Full);
        assert_eq!(air_bubble(1, 1), AirBubble::Empty);
    }

    #[test]
    fn xp_curve_matches_vanilla_formula_at_boundaries() {
        // L < 16: 2L+7
        assert_eq!(xp_for_next_level(0), 7);
        assert_eq!(xp_for_next_level(1), 9);
        assert_eq!(xp_for_next_level(7), 21);
        assert_eq!(xp_for_next_level(15), 37);
        // 16 <= L < 31: 5L-38
        assert_eq!(xp_for_next_level(16), 42);
        assert_eq!(xp_for_next_level(30), 112);
        // L >= 31: 9L-158
        assert_eq!(xp_for_next_level(31), 121);
        assert_eq!(xp_for_next_level(100), 742);
        // Saturating at absurd levels: no overflow panic.
        assert!(xp_for_next_level(u32::MAX) > 0);
    }

    #[test]
    fn level_from_total_xp_walks_the_curve_exactly() {
        assert_eq!(level_from_total_xp(0), (0, 0.0));
        let (level, frac) = level_from_total_xp(3);
        assert_eq!(level, 0);
        assert!((frac - 3.0 / 7.0).abs() < 1e-6);
        assert_eq!(level_from_total_xp(6).0, 0);
        assert_eq!(level_from_total_xp(7), (1, 0.0));
        // Level 15 starts at sum(2L+7, L=0..14) = 315.
        assert_eq!(level_from_total_xp(315), (15, 0.0));
        // One xp short of 15: level 14, 34/35 into it (level 14 needs 35).
        let (level, frac) = level_from_total_xp(314);
        assert_eq!(level, 14);
        assert!((frac - 34.0 / 35.0).abs() < 1e-6);
        // Level 16 starts at 315 + 37 = 352 (curve switches to 5L-38).
        assert_eq!(level_from_total_xp(352), (16, 0.0));
        // Level 30 starts at 352 + sum(5L-38, L=16..29) = 352 + 1043 = 1395.
        assert_eq!(level_from_total_xp(1395), (30, 0.0));
        // One xp short of 30: level 29, 106/107 into it (level 29 needs 107).
        let (level, frac) = level_from_total_xp(1394);
        assert_eq!(level, 29);
        assert!((frac - 106.0 / 107.0).abs() < 1e-6);
        // Level 31 starts at 1395 + 112 = 1507.
        assert_eq!(level_from_total_xp(1507), (31, 0.0));
        // Level 32 starts at 1507 + 121 = 1628 (curve switches to 9L-158).
        assert_eq!(level_from_total_xp(1628), (32, 0.0));
        // Large: u32::MAX lands on a consistent (level, fraction).
        let (level, frac) = level_from_total_xp(u32::MAX);
        assert!(level > 30);
        assert!((0.0..1.0).contains(&frac));
        let consumed: u64 = (0..level).map(|l| xp_for_next_level(l) as u64).sum();
        assert!(consumed <= u32::MAX as u64);
        assert!((u32::MAX as u64 - consumed) < xp_for_next_level(level) as u64);
    }

    #[test]
    fn hearts_and_food_use_vanilla_9px_icons_and_8px_stride_from_the_frame() {
        let screen = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1000.0, 800.0));
        let sprite_frame = Rect::from_min_size(Pos2::new(275.0, 739.0), Vec2::new(450.0, 61.0));
        for anchor in [hud_anchor_rect(screen, None), hud_anchor_rect(screen, Some(sprite_frame))] {
            let scale = anchor.width() / 182.0;
            let (icon, stride) = hud_icon_metrics(anchor);
            // Vanilla numbers, scaled by the hotbar frame: 9x9 icons on an
            // 8-px pitch (never the old fixed 18 px).
            assert!((icon - 9.0 * scale).abs() < 0.01);
            assert!((stride - 8.0 * scale).abs() < 0.01);
            // Hearts: leftmost icon flush with the hotbar's left edge.
            let heart0 = heart_icon_center(anchor, 0.0, 0);
            assert!((heart0.x - icon * 0.5 - anchor.left()).abs() < 0.01);
            // Food: index 0 flush with the right edge, striding left.
            let food0 = food_icon_center(anchor, 0.0, 0);
            let food1 = food_icon_center(anchor, 0.0, 1);
            assert!((food0.x + icon * 0.5 - anchor.right()).abs() < 0.01);
            assert!((food0.x - food1.x - stride).abs() < 0.01);
            // XP bar directly on the hotbar; the icon row one frame px
            // above it and never overlapping.
            let bar = xp_bar_rect(anchor);
            assert!((bar.left() - anchor.left()).abs() < 0.01);
            assert!((bar.width() - anchor.width()).abs() < 0.01);
            assert!((bar.bottom() - anchor.top()).abs() < 0.01);
            assert!((bar.height() - anchor.width() * 5.0 / 182.0).abs() < 0.01);
            let row_y = hud_row_center_y(anchor);
            assert!((row_y + icon * 0.5 - (bar.top() - scale)).abs() < 0.01);
            assert!(row_y + icon * 0.5 <= bar.top(), "icon overlaps the xp bar");
        }
    }

    #[test]
    fn debug_cardinal_matches_player_yaw_convention() {
        // Player convention (player.rs `look_dir`): yaw is radians with
        // yaw 0 = +Z. World convention (world.rs): +X east, +Z south,
        // -Z north, -X west. So in degrees: 0=south, 90=east,
        // 180=north, 270=west; diagonals sit halfway between.
        assert_eq!(cardinal_from_yaw(0.0), "sul");
        assert_eq!(cardinal_from_yaw(90.0), "leste");
        assert_eq!(cardinal_from_yaw(180.0), "norte");
        assert_eq!(cardinal_from_yaw(270.0), "oeste");
        assert_eq!(cardinal_from_yaw(45.0), "sudeste");
        assert_eq!(cardinal_from_yaw(135.0), "nordeste");
        assert_eq!(cardinal_from_yaw(225.0), "noroeste");
        assert_eq!(cardinal_from_yaw(315.0), "sudoeste");
        // Sector edges: south spans [337.5, 360) + [0, 22.5).
        assert_eq!(cardinal_from_yaw(22.4), "sul");
        assert_eq!(cardinal_from_yaw(22.5), "sudeste");
        assert_eq!(cardinal_from_yaw(67.5), "leste");
        assert_eq!(cardinal_from_yaw(337.5), "sul");
        assert_eq!(cardinal_from_yaw(337.4), "sudoeste");
        // Wrapping and accumulated mouse yaw (negative / multi-turn).
        assert_eq!(cardinal_from_yaw(360.0), "sul");
        assert_eq!(cardinal_from_yaw(-90.0), "oeste");
        assert_eq!(cardinal_from_yaw(-10.0), "sul");
        assert_eq!(cardinal_from_yaw(765.0), "sudeste");
        // English labels mirror the Portuguese sectors.
        assert_eq!(cardinal_label(Lang::En, 0.0), "south");
        assert_eq!(cardinal_label(Lang::En, 90.0), "east");
        assert_eq!(cardinal_label(Lang::En, 180.0), "north");
        assert_eq!(cardinal_label(Lang::En, 270.0), "west");
        assert_eq!(cardinal_label(Lang::En, 225.0), "northwest");
    }

    #[test]
    fn container_panel_scale_clamps_to_three_and_fits_screen() {
        let big = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1920.0, 1080.0));
        assert!((container_panel_scale(big) - 3.0).abs() < 0.01);
        // Small screen sized so both ratios agree at scale 2 (width
        // 352 = 176*2, height 366 = 166*2 + 34 reserve): the scaled panel
        // exactly fits the width and the reserved height.
        let small = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(352.0, 366.0));
        let s = container_panel_scale(small);
        assert!((CONTAINER_PANEL_W * s - 352.0).abs() < 0.01);
        assert!((CONTAINER_PANEL_H * s - (366.0 - 34.0)).abs() < 0.01);
    }

    #[test]
    fn container_tex_rect_scales_texture_px_to_panel() {
        let panel = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(352.0, 332.0));
        let scale = 2.0;
        // The 16x16 item area sits exactly at the vanilla item origin and
        // the 18x18 frame one texture px up-left of it (the pack texture's
        // slot border is at item - 1, so the icon never covers it).
        let item = tex_item_rect(panel, scale, 8.0, 84.0);
        assert_eq!(item.min, Pos2::new(100.0 + 16.0, 50.0 + 168.0));
        assert_eq!(item.size(), Vec2::splat(32.0));
        let frame = tex_slot_frame(panel, scale, 8.0, 84.0);
        assert_eq!(frame.min, item.min - Vec2::splat(scale));
        assert_eq!(frame.size(), Vec2::splat(36.0));
        // Armor slot 4 at texture (8, 62) ends above backpack row 1
        // (texture px: 62+16 = 78 < 84).
        let armor = tex_item_rect(panel, scale, 8.0, INVENTORY_ARMOR_Y[3]);
        assert!(armor.max.y < item.min.y);
        // Hotbar item row at texture y=142.
        let hotbar = tex_item_rect(panel, scale, 8.0 + 18.0 * 8.0, 142.0);
        assert_eq!(hotbar.min, Pos2::new(100.0 + 304.0, 50.0 + 284.0));
        // Crafting table result at texture (124, 35).
        let result = tex_item_rect(panel, scale, 124.0, 35.0);
        assert_eq!(result.min, Pos2::new(100.0 + 248.0, 50.0 + 70.0));
    }

    #[test]
    fn block_icon_projection_full_cube_fits_and_top_above_base() {
        // Documented vanilla-inventory angles (constants must not drift).
        assert_eq!(BLOCK_ICON_YAW_DEG, -30.0);
        assert_eq!(BLOCK_ICON_PITCH_DEG, 30.0);
        let corners = project_model_box(
            [0.0, 0.0, 0.0],
            [16.0, 16.0, 16.0],
            BLOCK_ICON_YAW_DEG,
            BLOCK_ICON_PITCH_DEG,
        );
        for c in corners {
            assert!(
                c[0].abs() <= 1.001 && c[1].abs() <= 1.001,
                "corner {c:?} outside [-1,1]^2"
            );
        }
        let max_abs = corners
            .iter()
            .flat_map(|c| [c[0].abs(), c[1].abs()])
            .fold(0.0f32, f32::max);
        assert!((max_abs - 1.0).abs() < 0.02, "normalized bound {max_abs}");
        // Corner order: x fastest, then y, then z — indices 2,3,6,7 are
        // the y=to (top) corners, 0,1,4,5 the y=from (base) corners.
        // y is up-positive, so every top corner sits above every base one.
        let top_min = [2, 3, 6, 7]
            .iter()
            .map(|&i| corners[i][1])
            .fold(f32::INFINITY, f32::min);
        let base_max = [0, 1, 4, 5]
            .iter()
            .map(|&i| corners[i][1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(top_min > base_max, "top {top_min} must be above base {base_max}");
    }

    #[test]
    fn block_icon_mesh_paints_visible_faces_far_to_near_with_shade() {
        use voxel_skeleton::model::fallback_elements;
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(48.0));
        let mesh = build_block_icon_mesh(
            Block::Dirt,
            &fallback_elements(Block::Dirt),
            rect,
            egui::TextureId::default(),
        )
        .expect("dirt cube must build an icon mesh");
        // Yaw -30/pitch 30 shows only Up/South/East (backfaces culled):
        // 3 faces x 4 vertices, 2 triangles per face.
        assert_eq!(mesh.vertices.len(), 12);
        assert_eq!(mesh.indices.len(), 18);
        // Painter's algorithm far->near: East (0.8), Up (1.0), South (0.65).
        let face_colors: Vec<Color32> = mesh
            .vertices
            .chunks(4)
            .map(|chunk| chunk[0].color)
            .collect();
        assert_eq!(
            face_colors,
            vec![
                Color32::from_gray(204),
                Color32::from_gray(255),
                Color32::from_gray(166)
            ]
        );
        let (u0, v0, u1, v1) = atlas_uv(Block::Dirt.tile(Face::North));
        for vertex in &mesh.vertices {
            assert!(
                vertex.uv.x >= u0 - 1e-6
                    && vertex.uv.x <= u1 + 1e-6
                    && vertex.uv.y >= v0 - 1e-6
                    && vertex.uv.y <= v1 + 1e-6,
                "uv {:?} outside dirt tile",
                vertex.uv
            );
            assert!(
                vertex.pos.x >= rect.left()
                    && vertex.pos.x <= rect.right()
                    && vertex.pos.y >= rect.top()
                    && vertex.pos.y <= rect.bottom(),
                "pos {:?} outside slot rect",
                vertex.pos
            );
        }
    }

    #[test]
    fn skin_face_rects_match_research_player_layout() {
        // All 36 wide face rects (6 parts x 6 faces), transcribed from
        // entity-models-report.md §5 wide table (lines 154-164):
        // (u0, v0, u1, v1) in 64x64 texture px.
        use SkinFace::{Back, Bottom, Front, Left, Right, Top};
        use SkinPart::{Head, LeftArm, LeftLeg, RightArm, RightLeg, Torso};
        let table: [(SkinPart, SkinFace, (f32, f32, f32, f32)); 36] = [
            // head (report line 154)
            (Head, Top, (16.0, 0.0, 24.0, 8.0)),
            (Head, Bottom, (8.0, 0.0, 16.0, 8.0)),
            (Head, Front, (8.0, 8.0, 16.0, 16.0)),
            (Head, Back, (24.0, 8.0, 32.0, 16.0)),
            (Head, Left, (0.0, 8.0, 8.0, 16.0)),
            (Head, Right, (16.0, 8.0, 24.0, 16.0)),
            // body/torso (line 156)
            (Torso, Top, (28.0, 16.0, 36.0, 20.0)),
            (Torso, Bottom, (20.0, 16.0, 28.0, 20.0)),
            (Torso, Front, (20.0, 20.0, 28.0, 32.0)),
            (Torso, Back, (32.0, 20.0, 40.0, 32.0)),
            (Torso, Left, (16.0, 20.0, 20.0, 32.0)),
            (Torso, Right, (28.0, 20.0, 32.0, 32.0)),
            // right_arm, wide (line 158)
            (RightArm, Top, (48.0, 16.0, 52.0, 20.0)),
            (RightArm, Bottom, (44.0, 16.0, 48.0, 20.0)),
            (RightArm, Front, (44.0, 20.0, 48.0, 32.0)),
            (RightArm, Back, (52.0, 20.0, 56.0, 32.0)),
            (RightArm, Left, (40.0, 20.0, 44.0, 32.0)),
            (RightArm, Right, (48.0, 20.0, 52.0, 32.0)),
            // left_arm, wide (line 160)
            (LeftArm, Top, (40.0, 48.0, 44.0, 52.0)),
            (LeftArm, Bottom, (36.0, 48.0, 40.0, 52.0)),
            (LeftArm, Front, (36.0, 52.0, 40.0, 64.0)),
            (LeftArm, Back, (44.0, 52.0, 48.0, 64.0)),
            (LeftArm, Left, (32.0, 52.0, 36.0, 64.0)),
            (LeftArm, Right, (40.0, 52.0, 44.0, 64.0)),
            // right_leg (line 162)
            (RightLeg, Top, (8.0, 16.0, 12.0, 20.0)),
            (RightLeg, Bottom, (4.0, 16.0, 8.0, 20.0)),
            (RightLeg, Front, (4.0, 20.0, 8.0, 32.0)),
            (RightLeg, Back, (12.0, 20.0, 16.0, 32.0)),
            (RightLeg, Left, (0.0, 20.0, 4.0, 32.0)),
            (RightLeg, Right, (8.0, 20.0, 12.0, 32.0)),
            // left_leg (line 164)
            (LeftLeg, Top, (24.0, 48.0, 28.0, 52.0)),
            (LeftLeg, Bottom, (20.0, 48.0, 24.0, 52.0)),
            (LeftLeg, Front, (20.0, 52.0, 24.0, 64.0)),
            (LeftLeg, Back, (28.0, 52.0, 32.0, 64.0)),
            (LeftLeg, Left, (16.0, 52.0, 20.0, 64.0)),
            (LeftLeg, Right, (24.0, 52.0, 28.0, 64.0)),
        ];
        assert_eq!(table.len(), 36);
        for (part, face, expected) in table {
            let r = skin_face_rect_px(part, face);
            assert_eq!(
                (r.min.x, r.min.y, r.max.x, r.max.y),
                expected,
                "{part:?}/{face:?}"
            );
        }
    }

    #[test]
    fn skin_face_uv_normalizes_by_real_texture_size() {
        // 64x64: head front is (8/64, 8/64)-(16/64, 16/64).
        let uv = skin_face_uv(
            SkinPart::Head,
            SkinFace::Front,
            Vec2::new(64.0, 64.0),
        );
        assert!((uv.min.x - 0.125).abs() < 1e-6);
        assert!((uv.min.y - 0.125).abs() < 1e-6);
        assert!((uv.max.x - 0.25).abs() < 1e-6);
        assert!((uv.max.y - 0.25).abs() < 1e-6);
        // HD 128x128 skin: same normalized rect (regions are proportional).
        let uv_hd = skin_face_uv(
            SkinPart::Head,
            SkinFace::Front,
            Vec2::new(128.0, 128.0),
        );
        assert_eq!(uv, uv_hd);
        // Torso front on a 128-wide skin: 20/64 = 0.3125 .. 28/64 = 0.4375.
        let torso = skin_face_uv(
            SkinPart::Torso,
            SkinFace::Front,
            Vec2::new(128.0, 128.0),
        );
        assert!((torso.min.x - 0.3125).abs() < 1e-6);
        assert!((torso.max.x - 0.4375).abs() < 1e-6);
    }

    #[test]
    fn skin_doll_mesh_is_the_front_faces_plus_overlays() {
        let doll = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(39.0, 60.0));
        let mesh = build_skin_doll_mesh(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 64.0),
        );
        // Front-facing paper doll: one front quad per part (6) plus the
        // second skin layer (hat/jacket/sleeves/pants, 6), all unshaded.
        assert_eq!(mesh.vertices.len(), 12 * 4);
        assert_eq!(mesh.indices.len(), 12 * 6);
        for vertex in &mesh.vertices {
            assert_eq!(vertex.color, Color32::WHITE);
            assert!(
                (0.0..=1.0).contains(&vertex.uv.x) && (0.0..=1.0).contains(&vertex.uv.y),
                "uv {:?} outside [0,1]^2",
                vertex.uv
            );
            assert!(
                doll.expand(0.01).contains(vertex.pos),
                "vertex {:?} outside doll rect",
                vertex.pos
            );
        }
        // The overlay quads reuse the base corners (same rect) and sample
        // the overlay segments (hat front is 40/64..48/64).
        let head_front = &mesh.vertices[20..24]; // 6th part (head) base front
        let hat_front = &mesh.vertices[20 + 24..20 + 28]; // head overlay
        assert_eq!(head_front[0].pos, hat_front[0].pos);
        assert!((head_front[0].uv.x - 8.0 / 64.0).abs() < 1e-6);
        assert!((hat_front[0].uv.x - 40.0 / 64.0).abs() < 1e-6);
    }

    #[test]
    fn slim_arm_face_rects_match_research_slim_table() {
        use SkinFace::{Back, Bottom, Front, Left, Right, Top};
        use SkinPart::{Head, LeftArm, LeftLeg, RightArm, RightLeg, Torso};
        // Research §5 slim rows (entity-models-report slim table): only the
        // arm rows differ from wide; rects are (u0,v0)-(u1,v1) in the 64x64
        // skin. Right arm slim is 3px wide (front 44..47, not wide 44..48).
        let right_slim: [(SkinFace, (f32, f32, f32, f32)); 6] = [
            (Top, (47.0, 16.0, 50.0, 20.0)),
            (Bottom, (44.0, 16.0, 47.0, 20.0)),
            (Front, (44.0, 20.0, 47.0, 32.0)),
            (Back, (51.0, 20.0, 54.0, 32.0)),
            (Left, (40.0, 20.0, 44.0, 32.0)),
            (Right, (47.0, 20.0, 51.0, 32.0)),
        ];
        for (face, expected) in right_slim {
            let r = skin_face_rect_px_for(RightArm, face, true);
            assert_eq!(
                (r.min.x, r.min.y, r.max.x, r.max.y),
                expected,
                "slim right_arm {face:?}"
            );
        }
        let left_slim: [(SkinFace, (f32, f32, f32, f32)); 6] = [
            (Top, (39.0, 48.0, 42.0, 52.0)),
            (Bottom, (36.0, 48.0, 39.0, 52.0)),
            (Front, (36.0, 52.0, 39.0, 64.0)),
            (Back, (43.0, 52.0, 46.0, 64.0)),
            (Left, (32.0, 52.0, 36.0, 64.0)),
            (Right, (39.0, 52.0, 43.0, 64.0)),
        ];
        for (face, expected) in left_slim {
            let r = skin_face_rect_px_for(LeftArm, face, true);
            assert_eq!(
                (r.min.x, r.min.y, r.max.x, r.max.y),
                expected,
                "slim left_arm {face:?}"
            );
        }
        // Non-arm parts: slim rects are identical to wide for every face.
        for part in [Head, Torso, RightLeg, LeftLeg] {
            for face in [Top, Bottom, Front, Back, Left, Right] {
                assert_eq!(
                    skin_face_rect_px_for(part, face, true),
                    skin_face_rect_px(part, face),
                    "slim {part:?}/{face:?} must equal wide"
                );
            }
        }
        // The wide entry point is unchanged (right arm front stays 4px: 44..48).
        let wide_front = skin_face_rect_px(RightArm, Front);
        assert_eq!(
            (wide_front.min.x, wide_front.min.y, wide_front.max.x, wide_front.max.y),
            (44.0, 20.0, 48.0, 32.0)
        );
        // Normalized UV for the slim right-arm front on a 64x64 skin.
        let uv = skin_face_uv_for(RightArm, Front, Vec2::new(64.0, 64.0), true);
        assert!((uv.min.x - 44.0 / 64.0).abs() < 1e-6, "uv min x {}", uv.min.x);
        assert!((uv.max.x - 47.0 / 64.0).abs() < 1e-6, "uv max x {}", uv.max.x);
        assert!((uv.min.y - 20.0 / 64.0).abs() < 1e-6, "uv min y {}", uv.min.y);
        assert!((uv.max.y - 32.0 / 64.0).abs() < 1e-6, "uv max y {}", uv.max.y);
    }

    #[test]
    fn slim_doll_mesh_arms_are_three_units_wide() {
        let doll = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(39.0, 60.0));
        // Painter order: right_leg, left_leg, torso, right_arm, left_arm,
        // head (one front quad each). Right-arm front is quad 3 (vertex
        // 12), left-arm front is quad 4 (vertex 16); ppu = 60/32.
        let ppu = 60.0_f32 / 32.0;
        let front_width = |mesh: &egui::epaint::Mesh, first: usize| -> f32 {
            (mesh.vertices[first + 1].pos.x - mesh.vertices[first].pos.x).abs()
        };
        let slim = build_skin_doll_mesh_for(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 64.0),
            true,
        );
        assert_eq!(slim.vertices.len(), 12 * 4);
        assert_eq!(slim.indices.len(), 12 * 6);
        assert!(
            (front_width(&slim, 12) - 3.0 * ppu).abs() < 1e-4,
            "slim right arm doll width {}",
            front_width(&slim, 12)
        );
        assert!(
            (front_width(&slim, 16) - 3.0 * ppu).abs() < 1e-4,
            "slim left arm doll width {}",
            front_width(&slim, 16)
        );
        // Slim right-arm front samples the 3px rect (44/64..47/64).
        assert!((slim.vertices[12].uv.x - 44.0 / 64.0).abs() < 1e-6);
        assert!((slim.vertices[13].uv.x - 47.0 / 64.0).abs() < 1e-6);
        // Overlay (sleeve) quads follow the six base fronts: right sleeve
        // is quad 9 (vertex 36), left sleeve quad 10 (vertex 40), also 3px
        // wide on slim and sampling the slim sleeve rows.
        assert!(
            (front_width(&slim, 36) - 3.0 * ppu).abs() < 1e-4,
            "slim right sleeve width {}",
            front_width(&slim, 36)
        );
        assert!(
            (front_width(&slim, 40) - 3.0 * ppu).abs() < 1e-4,
            "slim left sleeve width {}",
            front_width(&slim, 40)
        );
        assert!((slim.vertices[36].uv.x - 44.0 / 64.0).abs() < 1e-6);
        assert!((slim.vertices[37].uv.x - 47.0 / 64.0).abs() < 1e-6);
        assert!((slim.vertices[40].uv.x - 52.0 / 64.0).abs() < 1e-6);
        assert!((slim.vertices[41].uv.x - 55.0 / 64.0).abs() < 1e-6);
        // Wide unchanged: 4px arms, and the legacy builder agrees with slim=false.
        let wide = build_skin_doll_mesh_for(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 64.0),
            false,
        );
        assert!((front_width(&wide, 12) - 4.0 * ppu).abs() < 1e-4);
        assert!((front_width(&wide, 16) - 4.0 * ppu).abs() < 1e-4);
        assert!((front_width(&wide, 36) - 4.0 * ppu).abs() < 1e-4);
        assert!((front_width(&wide, 40) - 4.0 * ppu).abs() < 1e-4);
        assert!((wide.vertices[36].uv.x - 44.0 / 64.0).abs() < 1e-6);
        assert!((wide.vertices[37].uv.x - 48.0 / 64.0).abs() < 1e-6);
        let legacy = build_skin_doll_mesh(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 64.0),
        );
        assert_eq!(legacy.vertices.len(), wide.vertices.len());
        assert_eq!(legacy.vertices[12].pos, wide.vertices[12].pos);
    }

    #[test]
    fn skin_file_is_slim_reads_sibling_model_flag() {
        // Temp-dir pattern from the resourcepack tests (no tempfile dep):
        // unique dir per process+name, removed on drop.
        struct Tmp(std::path::PathBuf);
        impl Tmp {
            fn new(name: &str) -> Self {
                let path = std::env::temp_dir()
                    .join(format!("voxel-skint-{}-{name}", std::process::id()));
                let _ = std::fs::remove_dir_all(&path);
                std::fs::create_dir_all(&path).expect("create temp dir");
                Self(path)
            }
        }
        impl Drop for Tmp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let tmp = Tmp::new("flag");
        let dir = tmp.0.join("resourcepacks");
        std::fs::create_dir_all(&dir).expect("create resourcepacks dir");
        let skin = dir.join("skin.png");
        std::fs::write(&skin, b"png").expect("write dummy skin.png");
        // Missing flag file -> wide.
        assert!(!skin_file_is_slim(&skin), "missing flag must be wide");
        for (content, expected) in [
            ("slim", true),
            ("wide", false),
            ("banana", false),
            (" Slim\n", true),
            ("SLIM", true),
            ("", false),
        ] {
            std::fs::write(dir.join("skin-model.txt"), content).expect("write flag");
            assert_eq!(skin_file_is_slim(&skin), expected, "flag {content:?}");
        }
    }

    #[test]
    fn skin_file_candidates_order_exe_bare_then_rp_then_cwd() {
        let exe = std::path::Path::new("exe-dir");
        let cwd = std::path::Path::new("cwd-dir");
        // Root order (exe before cwd, same as pack discovery); inside each
        // root the historic bare skin.png wins over resourcepacks/skin.png
        // (the launcher's <profile>/resourcepacks/skin.png location).
        assert_eq!(
            skin_file_candidates(Some(exe), cwd),
            vec![
                exe.join("skin.png"),
                exe.join("resourcepacks").join("skin.png"),
                cwd.join("skin.png"),
                cwd.join("resourcepacks").join("skin.png"),
            ]
        );
        assert_eq!(
            skin_file_candidates(None, cwd),
            vec![
                cwd.join("skin.png"),
                cwd.join("resourcepacks").join("skin.png"),
            ]
        );
    }

    #[test]
    fn graphics_profile_parses_defaults_and_clamps() {
        let mut o = GameOptions::default();
        assert_eq!(o.graphics_mode(), "beautiful");
        assert!(o.graphics_clouds() && o.graphics_ao() && !o.graphics_fabulous());
        assert_eq!(o.particle_cap(), 1024);
        o.graphics = "FAST".into();
        o = o.clamped();
        assert_eq!(o.graphics_mode(), "fast");
        assert!(!o.graphics_clouds() && !o.graphics_ao() && !o.graphics_fabulous());
        assert_eq!(o.particle_cap(), 192);
        o.graphics = "fabulous!".into();
        o = o.clamped();
        assert_eq!(o.graphics_mode(), "fabulous");
        assert!(o.graphics_fabulous() && o.graphics_clouds() && o.graphics_ao());
        o.graphics = "ultra".into();
        o = o.clamped();
        assert_eq!(o.graphics_mode(), "beautiful");
        assert_eq!(next_graphics("fast"), "beautiful");
        assert_eq!(next_graphics("beautiful"), "fabulous");
        assert_eq!(next_graphics("fabulous"), "fast");
    }

    #[test]
    fn render_distance_clamp_spans_2_to_16_and_preserves_saved_values() {
        // v0.10 T9 bounds: the slider/`clamped()` must agree on 2..=16
        // while the historical default (5) and every value an existing
        // options.json could hold under the old 3..=8 range survive
        // unchanged.
        assert_eq!(MIN_RENDER_DISTANCE, 2);
        assert_eq!(MAX_RENDER_DISTANCE, 16);
        assert_eq!(GameOptions::default().render_distance, 5);
        for saved in [2, 3, 5, 8, 12, 16] {
            let options = GameOptions {
                render_distance: saved,
                ..GameOptions::default()
            }
            .clamped();
            assert_eq!(options.render_distance, saved, "saved {saved} must pass through");
        }
        assert_eq!(
            GameOptions {
                render_distance: 1,
                ..GameOptions::default()
            }
            .clamped()
            .render_distance,
            2
        );
        assert_eq!(
            GameOptions {
                render_distance: 0,
                ..GameOptions::default()
            }
            .clamped()
            .render_distance,
            2
        );
        assert_eq!(
            GameOptions {
                render_distance: -4,
                ..GameOptions::default()
            }
            .clamped()
            .render_distance,
            2
        );
        assert_eq!(
            GameOptions {
                render_distance: 17,
                ..GameOptions::default()
            }
            .clamped()
            .render_distance,
            16
        );
        assert_eq!(
            GameOptions {
                render_distance: 99,
                ..GameOptions::default()
            }
            .clamped()
            .render_distance,
            16
        );
    }

    #[test]
    fn block_icon_mesh_keeps_all_faces_for_transparent_block() {
        use voxel_skeleton::model::fallback_elements;
        assert!(!Block::Glass.is_opaque());
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(48.0));
        let mesh = build_block_icon_mesh(
            Block::Glass,
            &fallback_elements(Block::Glass),
            rect,
            egui::TextureId::default(),
        )
        .expect("glass cube must build an icon mesh");
        // Non-opaque blocks skip backface culling: far-side faces stay
        // visible through the block, so all 6 faces paint (depth-sorted).
        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
    }

    #[test]
    fn slot_highlight_rect_covers_the_item_area() {
        let panel = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(352.0, 332.0));
        let item = tex_item_rect(panel, 2.0, 8.0, 84.0);
        let highlight = slot_highlight_rect(item);
        // The highlight is exactly the 16x16 item area (40% white today,
        // older vanilla 0x80FFFFFF), never the 18px frame border.
        assert_eq!(highlight, item);
        assert_eq!(highlight.size(), Vec2::splat(32.0));
        let frame = tex_slot_frame(panel, 2.0, 8.0, 84.0);
        assert_eq!(frame.size(), Vec2::splat(36.0));
        assert!(frame.contains_rect(highlight));
    }

    #[test]
    fn inventory_slot_layout_matches_java_reference() {
        let slots = inventory_slots(false);
        let find = |kind: InvSlotKind| {
            slots
                .iter()
                .find(|slot| slot.kind == kind)
                .unwrap_or_else(|| panic!("missing {kind:?}"))
                .item
        };
        // Vanilla InventoryMenu positions (operator reference).
        for (index, &y) in INVENTORY_ARMOR_Y.iter().enumerate() {
            assert_eq!(find(InvSlotKind::Armor(index)), Rect::from_min_size(Pos2::new(8.0, y), Vec2::splat(16.0)), "armor {index}");
        }
        assert_eq!(find(InvSlotKind::Offhand).min, Pos2::new(77.0, 62.0));
        assert_eq!(find(InvSlotKind::Craft(0)).min, Pos2::new(98.0, 15.0));
        assert_eq!(find(InvSlotKind::Craft(3)).min, Pos2::new(116.0, 33.0));
        assert_eq!(find(InvSlotKind::Result).min, Pos2::new(154.0, 28.0));
        assert_eq!(find(InvSlotKind::Inventory(9)).min, Pos2::new(8.0, 84.0));
        assert_eq!(find(InvSlotKind::Inventory(35)).min, Pos2::new(152.0, 120.0));
        assert_eq!(find(InvSlotKind::Inventory(0)).min, Pos2::new(8.0, 142.0));
        assert_eq!(find(InvSlotKind::Inventory(8)).min, Pos2::new(152.0, 142.0));
        // Every cell is inside the 176x166 panel, on the 18px grid, and no
        // two item areas (or their frames) overlap.
        let panel = Rect::from_min_size(Pos2::ZERO, Vec2::new(CONTAINER_PANEL_W, CONTAINER_PANEL_H));
        for slot in &slots {
            assert!(panel.contains_rect(slot.item), "{:?} outside panel", slot.kind);
            assert!(panel.contains_rect(slot.item.expand(1.0)), "{:?} frame outside panel", slot.kind);
        }
        for (i, a) in slots.iter().enumerate() {
            for b in &slots[i + 1..] {
                // Frames of adjacent slots share their edge exactly, so
                // only a positive-area intersection is an overlap.
                let overlap = a.item.expand(1.0).intersect(b.item.expand(1.0));
                assert!(
                    overlap.width() <= 0.0 || overlap.height() <= 0.0,
                    "{:?} overlaps {:?}: {overlap:?}",
                    a.kind,
                    b.kind
                );
            }
        }
        // The black preview box starts after the armor column (no overlap).
        let preview = tex_rect(panel, 1.0, PLAYER_PREVIEW.0, PLAYER_PREVIEW.1, PLAYER_PREVIEW.2, PLAYER_PREVIEW.3);
        for slot in &slots {
            assert!(
                !preview.intersects(slot.item.expand(1.0)),
                "preview overlaps {:?}",
                slot.kind
            );
        }
        // The crafting table swaps the 2x2 grid/result and drops the armor
        // column + offhand, keeping the same 36 inventory cells.
        let table = inventory_slots(true);
        assert_eq!(table.len(), 9 + 1 + 36);
        assert!(table.iter().all(|slot| !matches!(slot.kind, InvSlotKind::Armor(_) | InvSlotKind::Offhand)));
        assert_eq!(
            table.iter().find(|s| s.kind == InvSlotKind::Craft(0)).unwrap().item.min,
            Pos2::new(30.0, 17.0)
        );
        assert_eq!(
            table.iter().find(|s| s.kind == InvSlotKind::Result).unwrap().item.min,
            Pos2::new(124.0, 35.0)
        );
    }

    #[test]
    fn craft_arrow_geometry_stays_between_grid_and_result() {
        for crafting_table in [false, true] {
            let (shaft, head) = craft_arrow_geometry(crafting_table);
            let (grid_end, result) = if crafting_table {
                (
                    30.0 + 2.0 * CONTAINER_SLOT + SLOT_ITEM_SIZE,
                    Rect::from_min_size(Pos2::new(124.0, 35.0), Vec2::splat(SLOT_ITEM_SIZE)),
                )
            } else {
                (
                    98.0 + CONTAINER_SLOT + SLOT_ITEM_SIZE,
                    Rect::from_min_size(Pos2::new(154.0, 28.0), Vec2::splat(SLOT_ITEM_SIZE)),
                )
            };
            let head_min_x = head.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
            let head_max_x = head.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
            let head_min_y = head.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let head_max_y = head.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let arrow = Rect::from_min_max(
                Pos2::new(shaft.left().min(head_min_x), head_min_y.min(shaft.top())),
                Pos2::new(head_max_x, head_max_y.max(shaft.bottom())),
            );
            // Right of the grid, left of the result slot, and never over the
            // result item area (the reported bug).
            assert!(shaft.left() > grid_end, "table={crafting_table}: arrow starts over the grid");
            let overlap = arrow.intersect(result);
            assert!(
                overlap.width() <= 0.0 || overlap.height() <= 0.0,
                "table={crafting_table}: arrow {arrow:?} overlaps result {result:?}"
            );
            // Vertically centred on the result row.
            assert!((shaft.center().y - result.center().y).abs() <= 5.0);
        }
    }

    #[test]
    fn durability_bar_only_shows_on_damaged_items_with_java_geometry() {
        let pick = ItemStack::new(Item::WoodenPickaxe, 1);
        let max = Item::WoodenPickaxe.max_durability().unwrap();
        // Pristine: no bar (Java ItemStack.isBarVisible = damaged only).
        assert!(!durability_bar_visible(pick));
        let damaged = ItemStack {
            durability: Some(max / 2),
            ..pick
        };
        assert!(durability_bar_visible(damaged));
        assert!((durability_frac(damaged) - 0.5).abs() < 0.02);
        // Nearly broken still shows the bar.
        let broken = ItemStack {
            durability: Some(1),
            ..pick
        };
        assert!(durability_bar_visible(broken));
        // Non-tools never have a bar.
        assert!(!durability_bar_visible(ItemStack::new(Item::Block(Block::Dirt), 1)));
        // Geometry: 13x2 track at (2,13) of the item area, 1px fill.
        let item = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::splat(16.0));
        let (track, fill) = durability_bar_rects(item, 0.5);
        assert_eq!(track.min, Pos2::new(12.0, 33.0));
        assert_eq!(track.size(), Vec2::new(13.0, 2.0));
        assert_eq!(fill.size(), Vec2::new(6.5, 1.0));
        // Scaled 3x: same proportions inside the 48px slot item.
        let item3 = Rect::from_min_size(Pos2::ZERO, Vec2::splat(48.0));
        let (track3, _) = durability_bar_rects(item3, 1.0);
        assert_eq!(track3.min, Pos2::new(6.0, 39.0));
        assert_eq!(track3.size(), Vec2::new(39.0, 6.0));
    }

    #[test]
    fn item_count_sits_one_px_outside_the_item_area() {
        let item = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::splat(16.0));
        assert_eq!(item_count_pos(item), Pos2::new(27.0, 36.0));
        let item3 = Rect::from_min_size(Pos2::ZERO, Vec2::splat(48.0));
        assert_eq!(item_count_pos(item3), Pos2::new(51.0, 48.0));
    }

    #[test]
    fn legacy_skin_has_no_overlay_quads() {
        assert!(skin_has_overlay_layer(Vec2::new(64.0, 64.0)));
        assert!(skin_has_overlay_layer(Vec2::new(128.0, 128.0)));
        assert!(!skin_has_overlay_layer(Vec2::new(64.0, 32.0)));
        assert!(!skin_has_overlay_layer(Vec2::new(128.0, 64.0)));
        let doll = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(39.0, 60.0));
        // Legacy 64x32: no second layer, so no overlay quads (their v rows
        // would sample base pixels).
        let legacy = build_skin_doll_mesh_for(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 32.0),
            false,
        );
        assert_eq!(legacy.vertices.len(), 6 * 4);
        let modern = build_skin_doll_mesh_for(
            egui::TextureId::default(),
            doll,
            Vec2::new(64.0, 64.0),
            false,
        );
        assert_eq!(modern.vertices.len(), 12 * 4);
    }

    #[test]
    fn inventory_slot_action_routes_every_cell() {
        assert_eq!(
            inventory_slot_action(InvSlotKind::Inventory(7), SlotButton::Left),
            MenuAction::InventorySlotClick { slot: 7, button: SlotButton::Left }
        );
        assert_eq!(
            inventory_slot_action(InvSlotKind::Inventory(20), SlotButton::Right),
            MenuAction::InventorySlotClick { slot: 20, button: SlotButton::Right }
        );
        assert_eq!(
            inventory_slot_action(InvSlotKind::Craft(2), SlotButton::Right),
            MenuAction::CraftSlotClick { cell: 2, button: SlotButton::Right }
        );
        assert_eq!(
            inventory_slot_action(InvSlotKind::Result, SlotButton::Left),
            MenuAction::CraftResultClick
        );
        assert_eq!(
            inventory_slot_action(InvSlotKind::Offhand, SlotButton::Left),
            MenuAction::InventorySlotClick { slot: OFFHAND_SLOT_INDEX, button: SlotButton::Left }
        );
        assert_eq!(OFFHAND_SLOT_INDEX, 36, "one past the 36 inventory slots");
        assert_eq!(
            inventory_slot_action(InvSlotKind::Armor(0), SlotButton::Left),
            MenuAction::None,
            "armor is paint-only"
        );
    }

    #[test]
    fn hotbar_slot_rects_map_the_vanilla_sprite() {
        let frame = Rect::from_min_size(Pos2::new(100.0, 700.0), Vec2::new(364.0, 44.0));
        // u = 2: the 182x22 sprite is drawn at 364x44.
        let (slot0, item0) = hotbar_slot_rects(frame, 0);
        assert_eq!(slot0, Rect::from_min_size(Pos2::new(102.0, 702.0), Vec2::splat(40.0)));
        assert_eq!(item0, Rect::from_min_size(Pos2::new(106.0, 706.0), Vec2::splat(32.0)));
        let (slot8, _) = hotbar_slot_rects(frame, 8);
        assert_eq!(slot8.left(), 102.0 + 8.0 * 40.0);
        assert!(frame.contains_rect(slot8));
        // The item never leaves its 20x20 slot.
        for index in 0..9 {
            let (slot, item) = hotbar_slot_rects(frame, index);
            assert!(slot.contains_rect(item), "item {index} outside slot");
        }
    }

    #[test]
    fn container_panel_scale_reserving_shrinks_for_recipe_book() {
        let big = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1920.0, 1080.0));
        assert!((container_panel_scale(big) - 3.0).abs() < 0.01);
        // At 3x the panel plus the book still fits a 1920 screen.
        assert!(
            (container_panel_scale_reserving(big, RECIPE_BOOK_PANEL_W + 2.0) - 3.0).abs() < 0.01
        );
        // On a screen exactly as wide as the bare panel, opening the book
        // shrinks the pair instead of pushing the book off screen.
        let narrow = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(352.0, 400.0));
        let plain = container_panel_scale(narrow);
        let with_book = container_panel_scale_reserving(narrow, RECIPE_BOOK_PANEL_W + 2.0);
        assert!(with_book < plain, "{with_book} must be below {plain}");
        assert!(
            (with_book - 352.0 / (CONTAINER_PANEL_W + RECIPE_BOOK_PANEL_W + 2.0)).abs() < 0.01,
            "width-bound scale, got {with_book}"
        );
        // Zero reserve is exactly the historic scale.
        assert_eq!(container_panel_scale_reserving(narrow, 0.0), plain);
    }

    #[test]
    fn player_doll_rect_matches_vanilla_anchor_and_fits_preview() {
        let panel = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(352.0, 332.0));
        let scale = 2.0;
        let preview = tex_rect(
            panel,
            scale,
            PLAYER_PREVIEW.0,
            PLAYER_PREVIEW.1,
            PLAYER_PREVIEW.2,
            PLAYER_PREVIEW.3,
        );
        // Vanilla: black box right of the armor column, x=26..75 y=8..75.
        assert_eq!(preview.min, Pos2::new(100.0 + 52.0, 50.0 + 16.0));
        assert_eq!(preview.max, Pos2::new(100.0 + 150.0, 50.0 + 150.0));
        let doll = player_doll_rect(panel, scale);
        // Vanilla anchor: centered on texture x=51, feet on y=75.
        assert!((doll.center().x - (panel.left() + 51.0 * scale)).abs() < 1e-4);
        assert!((doll.bottom() - (panel.top() + 75.0 * scale)).abs() < 1e-4);
        // 16x32 model units at scale 30 x living 0.9375.
        assert!((doll.width() - 28.125 * scale).abs() < 1e-4);
        assert!((doll.height() - 56.25 * scale).abs() < 1e-4);
        // The doll is horizontally centered in the preview box and fully
        // inside it (the figure is fixed, never at the pointer).
        assert!((doll.center().x - preview.center().x).abs() <= 1.0);
        assert!(preview.contains_rect(doll));
        // The textured front-facing mesh (base + overlay) stays inside
        // the preview box.
        let mesh =
            build_skin_doll_mesh(egui::TextureId::default(), doll, Vec2::new(64.0, 64.0));
        assert_eq!(mesh.vertices.len(), 12 * 4);
        for vertex in &mesh.vertices {
            assert!(
                preview.contains(vertex.pos),
                "vertex {:?} outside preview rect {:?}",
                vertex.pos,
                preview
            );
        }
    }

    /// Row-major 3x3 grid for `pattern` placed at the top-left, using
    /// the recipe-book legend (the shapes crafting.rs matches).
    fn recipe_grid(pattern: &[&str]) -> [Option<ItemStack>; 9] {
        let mut grid = [None; 9];
        for (row, line) in pattern.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                grid[row * 3 + col] = recipe_legend_item(ch).map(|item| ItemStack::new(item, 1));
            }
        }
        grid
    }

    #[test]
    fn recipe_book_entries_mirror_crafting() {
        // The panel lists the game's 7 recipes and every mirrored pattern
        // really matches through the real crafting matcher.
        assert_eq!(RECIPE_BOOK_ENTRIES.len(), 63, "the game has 63 recipes");
        for entry in &RECIPE_BOOK_ENTRIES {
            let grid = recipe_grid(entry.pattern);
            assert_eq!(
                match_recipe(&grid, 3),
                Some(ItemStack::new(entry.result, entry.result_count)),
                "pattern {:?} must match",
                entry.pattern
            );
        }
    }

    #[test]
    fn creative_palette_tabs_and_search() {
        // Every tab is populated from our registry and the Search tab is
        // exactly the union of the others (blocks + items + eggs).
        let mut union = 0usize;
        for tab in CreativeTab::ALL {
            if tab == CreativeTab::Search {
                continue;
            }
            let items = creative_palette(tab, "", Lang::Pt);
            assert!(!items.is_empty(), "{tab:?} has contents");
            union += items.len();
        }
        let search = creative_palette(CreativeTab::Search, "", Lang::Pt);
        assert_eq!(search.len(), union, "search is the union of the tabs");
        assert_eq!(search[0].count, 64);
        // Blocks come in vanilla registry order (Blocks declaration order).
        let idx: Vec<usize> = search
            .iter()
            .filter_map(|s| match s.item {
                Item::Block(b) => Some(voxel_skeleton::block_order::vanilla_index(
                    b.canonical_name(),
                )),
                _ => None,
            })
            .collect();
        assert!(
            idx.windows(2).all(|w| w[0] <= w[1]),
            "blocks must be in registry order"
        );
        assert_eq!(
            search[0].item,
            Item::Block(Block::Stone),
            "stone is the first item block in registry order"
        );

        let eggs = creative_palette(CreativeTab::Eggs, "", Lang::Pt);
        assert_eq!(
            eggs.len(),
            voxel_skeleton::inventory::SPAWN_EGG_KINDS.len(),
            "one spawn egg per modelled species"
        );
        assert_eq!(
            eggs[0].item,
            Item::SpawnEgg(voxel_skeleton::entity::EntityKind::Pig)
        );
        assert_eq!(
            eggs[eggs.len() - 1].item,
            Item::SpawnEgg(voxel_skeleton::entity::EntityKind::Dolphin),
            "dolphin closes the eggs tab"
        );
        let tools = creative_palette(CreativeTab::Tools, "", Lang::Pt);
        assert!(tools.iter().any(|s| s.item == Item::IronPickaxe));
        assert!(tools
            .iter()
            .all(|s| item_creative_tab(s.item) == CreativeTab::Tools));

        // Blocks are grouped by name: stairs building, wool colored,
        // logs natural, doors functional, buttons redstone.
        let has_block = |tab: CreativeTab, name: &str| {
            creative_palette(tab, "", Lang::Pt).iter().any(|s| match s.item {
                Item::Block(b) => b.canonical_name() == format!("minecraft:{name}"),
                _ => false,
            })
        };
        assert!(has_block(CreativeTab::Building, "acacia_stairs"));
        assert!(has_block(CreativeTab::Colored, "white_wool"));
        assert!(has_block(CreativeTab::Natural, "acacia_log"));
        assert!(has_block(CreativeTab::Functional, "acacia_door"));
        assert!(has_block(CreativeTab::Redstone, "acacia_button"));
        assert!(!has_block(CreativeTab::Building, "white_wool"));

        let hits = creative_palette(CreativeTab::Search, "tijolos", Lang::Pt);
        assert_eq!(hits.len(), 2, "stone bricks + deepslate bricks (beta.5.5)");
        assert_eq!(hits[0].item, Item::Block(Block::StoneBricks));
        assert_eq!(hits[1].item, Item::Block(Block::DeepslateBricks));
    }

    #[test]
    fn creative_tab_rects_match_vanilla_layout() {
        // Panel at (100, 50), scale 1. Jar getTabX: left tabs 27*column,
        // right-aligned tabs 195-27*(7-column)+1 (search at column 6 ->
        // 169); getTabY: top strip at y-28, bottom strip at y+132, every
        // sprite 26x32.
        let panel = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(195.0, 136.0));
        let search = creative_tab_rect(panel, 1.0, CreativeTab::Search);
        assert_eq!(search.min, Pos2::new(269.0, 22.0));
        assert_eq!(search.size(), Vec2::new(26.0, 32.0));
        let building = creative_tab_rect(panel, 1.0, CreativeTab::Building);
        assert_eq!(building.min, Pos2::new(100.0, 22.0));
        let redstone = creative_tab_rect(panel, 1.0, CreativeTab::Redstone);
        assert_eq!(redstone.min, Pos2::new(208.0, 22.0));
        let tools = creative_tab_rect(panel, 1.0, CreativeTab::Tools);
        assert_eq!(tools.min, Pos2::new(100.0, 182.0));
        let op = creative_tab_rect(panel, 1.0, CreativeTab::Op);
        assert_eq!(op.min, Pos2::new(235.0, 182.0));
        // No two tab rects overlap, and none overlaps the search field
        // (82,6,80x9 relative).
        let rects: Vec<Rect> = CreativeTab::ALL
            .iter()
            .map(|t| creative_tab_rect(panel, 1.0, *t))
            .collect();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects[i].intersects(rects[j]),
                    "tabs {i} and {j} overlap"
                );
            }
        }
        let search_field = tex_rect(panel, 1.0, 82.0, 6.0, 80.0, 9.0);
        assert!(rects.iter().all(|r| !r.intersects(search_field)));
    }

    #[test]
    fn recipe_book_visible_filters_by_tab_query_and_availability() {
        let inventory = Inventory::new();
        let grid = [None; 9];
        // All tab, no query: every entry in book order.
        assert_eq!(
            recipe_book_visible(RecipeTab::All, "", false, Lang::Pt, &inventory, &grid),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62]
        );
        // Blocks tab: tábuas (0) + mesa de trabalho (2) + v0.22.. blocks
        // (índices >= 29 deslocados pelas 13 receitas beta.5.5 em 16-28).
        assert_eq!(
            recipe_book_visible(RecipeTab::Blocks, "", false, Lang::Pt, &inventory, &grid),
            vec![0, 2, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 62]
        );
        // Tools tab: graveto + picaretas/machados/espadas + pá/enxada.
        assert_eq!(
            recipe_book_visible(RecipeTab::Tools, "", false, Lang::En, &inventory, &grid),
            vec![1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 60, 61]
        );
        // Tabs without recipes in this game show nothing.
        assert!(recipe_book_visible(
            RecipeTab::Survival,
            "",
            false,
            Lang::Pt,
            &inventory,
            &grid
        )
        .is_empty());
        assert!(recipe_book_visible(
            RecipeTab::Redstone,
            "",
            false,
            Lang::Pt,
            &inventory,
            &grid
        )
        .is_empty());
        // Query matches the localized result name ("Picareta de madeira").
        assert_eq!(
            recipe_book_visible(
                RecipeTab::All,
                "picareta de madeira",
                false,
                Lang::Pt,
                &inventory,
                &grid
            ),
            vec![3]
        );
        // Craftable-only with an empty inventory: nothing.
        assert!(recipe_book_visible(
            RecipeTab::All,
            "",
            true,
            Lang::Pt,
            &inventory,
            &grid
        )
        .is_empty());
    }

    #[test]
    fn recipe_book_pages_rounds_up_with_minimum_one() {
        assert_eq!(recipe_book_pages(0), 1);
        assert_eq!(recipe_book_pages(1), 1);
        assert_eq!(recipe_book_pages(20), 1);
        assert_eq!(recipe_book_pages(21), 2);
        assert_eq!(recipe_book_pages(200), 10);
    }

    #[test]
    fn recipe_availability_counts_inventory_and_grid() {
        let mut inventory = Inventory::new();
        let empty_grid = [None; 9];
        // Entry 1 is the vertical 2-plank stick recipe.
        let stick = &RECIPE_BOOK_ENTRIES[1];
        assert_eq!(
            recipe_ingredients(stick),
            vec![(Item::Block(Block::Planks), 2)]
        );
        assert!(!recipe_available(stick, &inventory, &empty_grid));
        inventory.slots[0] = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        assert!(
            !recipe_available(stick, &inventory, &empty_grid),
            "one plank is not enough"
        );
        inventory.slots[0] = Some(ItemStack::new(Item::Block(Block::Planks), 2));
        assert!(recipe_available(stick, &inventory, &empty_grid));
        // The crafting grid counts too.
        inventory.slots[0] = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        let mut grid = [None; 9];
        grid[0] = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        assert!(recipe_available(stick, &inventory, &grid));
        // Ingredient units sum across slots and stacks.
        inventory.slots[0] = None;
        inventory.slots[1] = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        inventory.slots[2] = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        assert!(recipe_available(stick, &inventory, &empty_grid));
        // A different item never substitutes.
        inventory.slots[1] = Some(ItemStack::new(Item::Block(Block::Cobblestone), 64));
        assert!(!recipe_available(stick, &inventory, &empty_grid));
    }

    #[test]
    fn select_world_layout_keeps_every_widget_on_screen_in_order() {
        for (w, h) in [
            (854.0, 480.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (320.0, 240.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let l = select_world_layout(screen);
            for (name, r) in [
                ("search", l.search),
                ("list", l.list),
                ("play", l.play),
                ("create", l.create),
                ("edit", l.edit),
                ("delete", l.delete),
                ("recreate", l.recreate),
                ("back", l.back),
            ] {
                assert!(
                    screen.contains_rect(r),
                    "{w}x{h}: {name} {r:?} outside {screen:?}"
                );
            }
            assert!(screen.contains(l.title_center), "{w}x{h}: title");
            assert!(l.search.bottom() <= l.list.top(), "{w}x{h}: search/list");
            assert!(l.list.bottom() <= l.play.top(), "{w}x{h}: list/play");
            assert!(l.play.bottom() <= l.create.top(), "{w}x{h}: play/create");
            assert!(l.create.bottom() <= l.delete.top(), "{w}x{h}: create/delete");
            assert!(l.delete.bottom() <= l.back.top(), "{w}x{h}: delete/back");
            assert!(l.create.right() <= l.edit.left(), "{w}x{h}: create/edit");
            assert!(l.delete.right() <= l.recreate.left(), "{w}x{h}: delete/recreate");
        }
    }

    #[test]
    fn create_world_layout_tabs_and_footer_stay_on_screen() {
        for (w, h) in [
            (854.0, 480.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (320.0, 240.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let l = create_world_layout(screen);
            for tab in l.tabs {
                assert!(screen.contains_rect(tab), "{w}x{h}: tab {tab:?}");
            }
            assert!(l.tabs[0].right() <= l.tabs[1].left());
            assert!(l.tabs[1].right() <= l.tabs[2].left());
            assert!(l.tabs[0].bottom() <= l.content.top());
            assert!(l.content.bottom() <= l.create.top());
            assert!(l.create.right() <= l.cancel.left());
            assert!(screen.contains_rect(l.create) && screen.contains_rect(l.cancel));
            assert!(screen.contains(l.title_center));
        }
    }

    #[test]
    fn dirt_tile_count_covers_rect() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 50.0));
        let (cols, rows) = dirt_tile_count(rect, 32.0);
        assert_eq!((cols, rows), (4, 2));
        assert!(cols as f32 * 32.0 >= rect.width());
        assert!(rows as f32 * 32.0 >= rect.height());
        // Degenerate tile size paints nothing instead of looping forever.
        assert_eq!(dirt_tile_count(rect, 0.0), (0, 0));
        assert_eq!(dirt_tile_count(rect, f32::NAN), (0, 0));
    }

    #[test]
    fn ellipsize_counts_chars_not_bytes() {
        assert_eq!(ellipsize("Mundo", 10), "Mundo");
        assert_eq!(ellipsize("Mundo longo", 8), "Mundo l…");
        // Multi-byte accents: three chars kept, no split codepoint.
        assert_eq!(ellipsize("Ação", 3), "Aç…");
        assert_eq!(ellipsize("abc", 0), "");
    }

    #[test]
    fn difficulty_labels_follow_vanilla_pt() {
        assert_eq!(difficulty_label(Lang::Pt, "normal"), "Padrão");
        assert_eq!(difficulty_label(Lang::En, "normal"), "Normal");
        assert_eq!(difficulty_label(Lang::Pt, "peaceful"), "Pacífica");
        assert_eq!(difficulty_label(Lang::Pt, "hard"), "Difícil");
    }

    // --- Headless container-screen harness -----------------------------
    //
    // Drives the real container screen (same centered auto-sized egui
    // window as `show_screen`) in a headless `Context`, feeding pointer
    // events like the winit loop does: one `pass` = one frame. The shapes
    // the screen paints are returned alongside the emitted action, so hit
    // rects, paint order and icon bounds are all asserted end to end.

    /// Minimal `MenuUiState` for the harness (no worlds, no cursor pack).
    fn container_state<'a>(
        inventory: &'a Inventory,
        craft_grid: &'a [Option<ItemStack>; 9],
        cursor: Option<&'a ItemStack>,
    ) -> MenuUiState<'a> {
        MenuUiState {
            worlds: Vec::new(),
            inventory,
            health: 20.0,
            food: 20,
            air_supply: HUD_MAX_AIR,
            attack_progress: 1.0,
            attack_target_living: false,
            xp_level: 0,
            xp_progress: 0.0,
            fov: 70,
            render_distance: 5,
            sensitivity: BASE_SENSITIVITY,
            options: GameOptions::default(),
            loading: None,
            boot_fade_alpha: 0.0,
            chest: None,
            chest_is_barrel: false,
            creative: false,
            show_autosave_toast: false,
            in_world: true,
            difficulty: "normal".to_string(),
            crafting_table: false,
            furnace: false,
            furnace_input: None,
            furnace_fuel: None,
            furnace_output: None,
            furnace_cook: 0.0,
            furnace_burn: 0.0,
            craft_grid,
            cursor,
            packs: Vec::new(),
            lan_servers: Vec::new(),
            java_servers: Vec::new(),
            lan_scanning: false,
        }
    }

    struct ContainerHarness {
        ctx: Context,
        screen: Rect,
        ui_state: InventoryUiState,
        models: std::collections::HashMap<Block, ResolvedModel>,
        skin: Option<egui::TextureHandle>,
        container: Option<egui::TextureHandle>,
        /// egui hides an `Area` for its first frame (sizing pass, all shapes
        /// `Noop`); the harness swallows that pass so every returned frame
        /// is a painted one.
        warmed: bool,
    }

    impl ContainerHarness {
        fn new() -> Self {
            let ctx = Context::default();
            ctx.set_fonts(egui::FontDefinitions::empty());
            // No fade-in animation: a window is fully painted on its second
            // pass, so two passes are one visible frame of the real screen.
            ctx.style_mut(|style| style.animation_time = 0.0);
            Self {
                ctx,
                screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0)),
                ui_state: InventoryUiState::default(),
                models: std::collections::HashMap::new(),
                skin: None,
                container: None,
                warmed: false,
            }
        }

        /// One frame of the container screen inside the same centered
        /// auto-sized window `show_screen` uses for the inventory.
        fn pass(
            &mut self,
            events: Vec<egui::Event>,
            state: &MenuUiState,
        ) -> (MenuAction, Vec<egui::epaint::ClippedShape>) {
            if !self.warmed {
                self.warmed = true;
                let _ = self.pass_raw(Vec::new(), state);
            }
            self.pass_raw(events, state)
        }

        fn pass_raw(
            &mut self,
            events: Vec<egui::Event>,
            state: &MenuUiState,
        ) -> (MenuAction, Vec<egui::epaint::ClippedShape>) {
            let ctx = self.ctx.clone();
            let mut action = MenuAction::None;
            let input = egui::RawInput {
                screen_rect: Some(self.screen),
                events,
                ..Default::default()
            };
            let no_creative_tabs: [Option<egui::TextureHandle>; 7] =
                [None, None, None, None, None, None, None];
            let no_slot_ghosts: [Option<egui::TextureHandle>; 4] = [None, None, None, None];
            let resources = InventoryResources {
                atlas: egui::TextureId::default(),
                container: self.container.as_ref(),
                recipe_book: None,
                recipe_tab: None,
                recipe_tab_selected: None,
                recipe_page_fwd: None,
                recipe_page_bwd: None,
                recipe_slot_ok: None,
                recipe_slot_bad: None,
                recipe_slot_hl: None,
                recipe_overlay: None,
                recipe_overlay_hl: None,
                recipe_filter_on: None,
                recipe_filter_off: None,
                recipe_filter_on_hl: None,
                recipe_filter_off_hl: None,
                recipe_panel: None,
                furnace_lit: None,
                furnace_burn: None,
                slot_ghost_armor: &no_slot_ghosts,
                slot_ghost_offhand: None,
                slot: None,
                slot_highlight_back: None,
                slot_highlight_front: None,
                creative_items_panel: None,
                creative_search_panel: None,
                creative_scroller: None,
                creative_scroller_disabled: None,
                creative_tab_top_selected: &no_creative_tabs,
                creative_tab_top_unselected: &no_creative_tabs,
                creative_tab_bottom_selected: &no_creative_tabs,
                creative_tab_bottom_unselected: &no_creative_tabs,
                skin: self.skin.as_ref(),
                skin_slim: false,
                block_models: &self.models,
                lang: Lang::En,
            };
            let ui_state = &mut self.ui_state;
            ctx.begin_pass(input);
            egui::Window::new("menu-window")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .auto_sized()
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(egui::Frame::NONE)
                .show(&ctx, |ui| {
                    action = show_inventory_panel(ui, &ctx, state, &resources, ui_state);
                });
            let output = ctx.end_pass();
            (action, output.shapes)
        }

        /// Move the pointer, press and release one button (one frame per
        /// event, like the real loop). Returns the action of the press.
        fn press(
            &mut self,
            pos: Pos2,
            button: egui::PointerButton,
            state: &MenuUiState,
        ) -> MenuAction {
            let _ = self.pass(vec![egui::Event::PointerMoved(pos)], state);
            let press = egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            };
            let action = self.pass(vec![press], state).0;
            let release = egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            };
            let _ = self.pass(vec![release], state);
            action
        }
    }

    /// Screen rect of the drawn container panel: the largest filled rect in
    /// the procedural panel colour (or, when the pack supplies a container
    /// texture, the largest textured rect).
    fn container_panel_rect(shapes: &[egui::epaint::ClippedShape]) -> Rect {
        let largest = |rects: Vec<Rect>| {
            rects.into_iter().max_by(|a, b| {
                (a.width() * a.height())
                    .partial_cmp(&(b.width() * b.height()))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        };
        let procedural = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill == Color32::from_rgb(198, 198, 198) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        if let Some(rect) = largest(procedural) {
            return rect;
        }
        let textured = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect),
                _ => None,
            })
            .collect();
        largest(textured).expect("container panel rect must be painted")
    }

    /// Center of one laid-out slot's 16x16 item area on screen.
    fn slot_center(panel: Rect, scale: f32, kind: InvSlotKind, crafting_table: bool) -> Pos2 {
        let slot = inventory_slots(crafting_table)
            .into_iter()
            .find(|slot| slot.kind == kind)
            .unwrap_or_else(|| panic!("missing {kind:?}"));
        tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y).center()
    }

    /// Index of the hover overlay covering `item`, if painted.
    fn hover_shape_index(shapes: &[egui::epaint::ClippedShape], item: Rect) -> Option<usize> {
        shapes.iter().position(|clipped| {
            matches!(&clipped.shape,
                egui::Shape::Rect(rect)
                    if rect.fill == Color32::from_white_alpha(102) && rect.rect == item)
        })
    }

    #[test]
    fn container_press_routes_every_slot_kind() {
        let mut harness = ContainerHarness::new();
        let inventory = Inventory::new();
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);

        for kind in [
            InvSlotKind::Inventory(0),
            InvSlotKind::Inventory(8),
            InvSlotKind::Inventory(9),
            InvSlotKind::Inventory(35),
            InvSlotKind::Craft(0),
            InvSlotKind::Craft(3),
            InvSlotKind::Offhand,
            InvSlotKind::Armor(2),
        ] {
            let expected_left = inventory_slot_action(kind, SlotButton::Left);
            let expected_right = inventory_slot_action(kind, SlotButton::Right);
            let pos = slot_center(panel, scale, kind, false);
            assert_eq!(
                harness.press(pos, egui::PointerButton::Primary, &state),
                expected_left,
                "LMB {kind:?}"
            );
            assert_eq!(
                harness.press(pos, egui::PointerButton::Secondary, &state),
                expected_right,
                "RMB {kind:?}"
            );
        }
        // A press outside every slot emits nothing (panel gap between the
        // preview and the crafting grid).
        let empty = Pos2::new(panel.left() + 88.0 * scale, panel.top() + 50.0 * scale);
        assert_eq!(
            harness.press(empty, egui::PointerButton::Primary, &state),
            MenuAction::None
        );
        // Press/hover live on the 16x16 item area, not the 18x18 frame:
        // half a texture px outside the item area is inside the frame but
        // must not route.
        let slot = inventory_slots(false)
            .into_iter()
            .find(|slot| slot.kind == InvSlotKind::Inventory(9))
            .unwrap();
        let item = tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y);
        let frame_edge = item.min - Vec2::splat(scale * 0.5);
        assert!(tex_slot_frame(panel, scale, slot.item.min.x, slot.item.min.y).contains(frame_edge));
        assert_eq!(
            harness.press(frame_edge, egui::PointerButton::Primary, &state),
            MenuAction::None,
            "the frame border is not a click target"
        );
    }

    #[test]
    fn container_left_press_still_routes_while_a_cursor_stack_is_held() {
        let mut harness = ContainerHarness::new();
        let inventory = Inventory::new();
        let grid = [None; 9];
        let held = ItemStack::new(Item::Block(Block::Dirt), 12);
        let state = container_state(&inventory, &grid, Some(&held));
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let pos = slot_center(panel, scale, InvSlotKind::Inventory(20), false);
        // The cursor being occupied must not swallow the click: Java
        // places/swaps the carried stack on the target slot.
        assert_eq!(
            harness.press(pos, egui::PointerButton::Primary, &state),
            MenuAction::InventorySlotClick {
                slot: 20,
                button: SlotButton::Left
            }
        );
    }

    #[test]
    fn chest_slots_route_clicks_at_vanilla_coordinates() {
        let mut harness = ContainerHarness::new();
        let inventory = Inventory::new();
        let grid = [None; 9];
        let mut chest = [None; voxel_skeleton::inventory::CHEST_SLOTS];
        chest[10] = Some(ItemStack::new(Item::Block(Block::Dirt), 7));
        chest[26] = Some(ItemStack::new(Item::Apple, 2));
        let mut state = container_state(&inventory, &grid, None);
        state.chest = Some(&chest);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        // Slot 10 = row 1, col 1 -> item (26, 36); slot 26 = row 2,
        // col 8 -> item (152, 54). Presses land on the item-center.
        let center = |slot: usize| {
            let x = 8.0 + CONTAINER_SLOT * (slot % 9) as f32 + 8.0;
            let y = 18.0 + CONTAINER_SLOT * (slot / 9) as f32 + 8.0;
            tex_rect(panel, scale, x, y, 0.0, 0.0).min
        };
        assert_eq!(
            harness.press(center(10), egui::PointerButton::Primary, &state),
            MenuAction::ChestSlotClick { slot: 10, button: SlotButton::Left }
        );
        assert_eq!(
            harness.press(center(26), egui::PointerButton::Secondary, &state),
            MenuAction::ChestSlotClick { slot: 26, button: SlotButton::Right }
        );
        // Player inventory rows stay interactive under the chest grid.
        let pos = slot_center(panel, scale, InvSlotKind::Inventory(20), false);
        assert_eq!(
            harness.press(pos, egui::PointerButton::Primary, &state),
            MenuAction::InventorySlotClick { slot: 20, button: SlotButton::Left }
        );
    }

    #[test]
    fn container_hover_is_under_the_item_and_covers_the_item_area() {
        let mut harness = ContainerHarness::new();
        let mut inventory = Inventory::new();
        inventory.slots[20] = Some(ItemStack::new(Item::Block(Block::Dirt), 3));
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let pos = slot_center(panel, scale, InvSlotKind::Inventory(20), false);
        let shapes = harness.pass(vec![egui::Event::PointerMoved(pos)], &state).1;
        let slot = inventory_slots(false)
            .into_iter()
            .find(|slot| slot.kind == InvSlotKind::Inventory(20))
            .unwrap();
        let item = tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y);
        let hover = hover_shape_index(&shapes, item).expect("hover overlay on the item area");
        // The item icon (a textured mesh for a block) is painted after the
        // highlight, never under it.
        let icon = shapes
            .iter()
            .position(|clipped| {
                matches!(&clipped.shape,
                    egui::Shape::Mesh(mesh)
                        if mesh.vertices.iter().all(|v| item.contains(v.pos)))
            })
            .expect("block icon mesh inside the slot");
        assert!(hover < icon, "hover {hover} must precede icon {icon}");
    }

    #[test]
    fn container_block_icon_never_leaves_its_slot() {
        let mut harness = ContainerHarness::new();
        let mut inventory = Inventory::new();
        // Every hotbar/backpack cell holds a block: the 3D icon must stay
        // inside the 16x16 item area (the old off-by-one painted it over
        // the slot's right/bottom border).
        for (index, slot) in inventory.slots.iter_mut().enumerate() {
            *slot = Some(ItemStack::new(Item::Block(Block::Stone), (index % 5 + 1) as u8));
        }
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let mut checked = 0;
        for slot in inventory_slots(false) {
            let InvSlotKind::Inventory(index) = slot.kind else { continue };
            let item = tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y);
            let mesh = shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh)
                        if mesh.vertices.iter().all(|v| item.contains(v.pos)) =>
                    {
                        Some(mesh)
                    }
                    _ => None,
                });
            assert!(mesh.is_some(), "no icon fully inside inventory slot {index}");
            checked += 1;
        }
        assert_eq!(checked, 36);
    }

    #[test]
    fn container_doll_is_fixed_centered_and_pointer_independent() {
        let mut harness = ContainerHarness::new();
        // A skin texture exercises the textured doll mesh.
        let skin = harness.ctx.load_texture(
            "skin",
            egui::ColorImage::new([64, 64], Color32::from_rgb(200, 120, 80)),
            egui::TextureOptions::NEAREST,
        );
        let skin_id = skin.id();
        harness.skin = Some(skin);
        let inventory = Inventory::new();
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);

        // All doll-mesh vertices for a frame with the pointer at `pointer`.
        let mut doll_vertices = |harness: &mut ContainerHarness, pointer: Pos2| -> Vec<Pos2> {
            let _ = harness.pass(vec![egui::Event::PointerMoved(pointer)], &state);
            let shapes = harness.pass(Vec::new(), &state).1;
            shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == skin_id => {
                        Some(mesh.vertices.iter().map(|v| v.pos))
                    }
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let left = doll_vertices(&mut harness, Pos2::new(380.0, 200.0));
        let right = doll_vertices(&mut harness, Pos2::new(900.0, 600.0));
        assert!(!left.is_empty(), "textured doll must paint");
        // Same vertices for two very different pointer positions: the
        // figure is fixed to the panel, it never follows the mouse.
        assert_eq!(left, right, "doll must not depend on the pointer");
        // Vanilla anchor: centered on texture x=51, feet on y=75. The mesh
        // is asymmetric (right-side slants only), so the *front* spans the
        // doll width from its left edge exactly and the feet sit on its
        // bottom edge.
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let doll = player_doll_rect(panel, scale);
        let xs = left.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let xe = left.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        let ye = left.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        assert!((xs - doll.left()).abs() < 1e-3);
        assert!((xe - doll.right()).abs() < 1e-3, "front view spans the doll width");
        assert!((ye - doll.bottom()).abs() < 1e-3);
    }

    #[test]
    fn container_hotkey_swaps_with_hotbar_when_cursor_is_empty() {
        let mut harness = ContainerHarness::new();
        let mut inventory = Inventory::new();
        inventory.slots[20] = Some(ItemStack::new(Item::Block(Block::Planks), 5));
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let pos = slot_center(panel, scale, InvSlotKind::Inventory(20), false);
        let _ = harness.pass(vec![egui::Event::PointerMoved(pos)], &state);
        let key = egui::Event::Key {
            key: Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        let (action, _) = harness.pass(vec![key], &state);
        assert_eq!(action, MenuAction::InventoryHotkey { slot: 20, hotkey: 1 });
    }

    #[test]
    fn container_craft_result_emits_only_when_a_recipe_matches() {
        let mut harness = ContainerHarness::new();
        let inventory = Inventory::new();
        let empty = [None; 9];
        let state = container_state(&inventory, &empty, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let pos = slot_center(panel, scale, InvSlotKind::Result, false);
        assert_eq!(
            harness.press(pos, egui::PointerButton::Primary, &state),
            MenuAction::None,
            "an empty result slot is a no-op, like Java"
        );
        // Two vertical planks match the stick recipe in the 2x2 grid.
        let planks = Some(ItemStack::new(Item::Block(Block::Planks), 1));
        let mut grid = [None; 9];
        grid[0] = planks;
        grid[2] = planks;
        let state = container_state(&inventory, &grid, None);
        assert_eq!(
            harness.press(pos, egui::PointerButton::Primary, &state),
            MenuAction::CraftResultClick
        );
    }

    #[test]
    fn container_offhand_stack_paints_inside_its_slot() {
        let mut harness = ContainerHarness::new();
        harness.ui_state.offhand = Some(ItemStack::new(Item::Block(Block::Dirt), 1));
        let inventory = Inventory::new();
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let shapes = harness.pass(Vec::new(), &state).1;
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let slot = inventory_slots(false)
            .into_iter()
            .find(|slot| slot.kind == InvSlotKind::Offhand)
            .unwrap();
        let item = tex_item_rect(panel, scale, slot.item.min.x, slot.item.min.y);
        assert!(
            shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::Shape::Mesh(mesh) if mesh.vertices.iter().all(|v| item.contains(v.pos)))),
            "offhand block icon must paint inside its 16x16 slot"
        );
    }

    #[test]
    fn container_arrow_is_procedural_only() {
        let inventory = Inventory::new();
        let grid = [None; 9];
        let state = container_state(&inventory, &grid, None);
        let arrow = Color32::from_rgb(90, 90, 90);
        let shaft_of = |shapes: &[egui::epaint::ClippedShape]| {
            shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill == arrow => Some(rect.rect),
                _ => None,
            })
        };
        // Procedural panel: the arrow is painted at the reference spot.
        let mut harness = ContainerHarness::new();
        let shapes = harness.pass(Vec::new(), &state).1;
        let shaft = shaft_of(&shapes).expect("procedural arrow shaft");
        let panel = container_panel_rect(&shapes);
        let scale = container_panel_scale(harness.screen);
        let (expected, _) = craft_arrow_geometry(false);
        assert_eq!(
            shaft,
            tex_rect(panel, scale, expected.min.x, expected.min.y, expected.width(), expected.height())
        );
        // Pack panel art already contains its arrow: nothing extra.
        let mut harness = ContainerHarness::new();
        let texture = harness.ctx.load_texture(
            "container",
            egui::ColorImage::new([176, 166], Color32::from_rgb(198, 198, 198)),
            egui::TextureOptions::NEAREST,
        );
        harness.container = Some(texture);
        let shapes = harness.pass(Vec::new(), &state).1;
        assert!(
            shaft_of(&shapes).is_none(),
            "no procedural arrow over the pack's own arrow"
        );
    }
}
