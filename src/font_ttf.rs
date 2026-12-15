//! Minimal TrueType synthesis from Minecraft bitmap font providers.
//!
//! The jar ships only bitmap font sheets (`textures/font/*.png` plus
//! provider JSONs describing which codepoint lives in which cell), and
//! egui can only consume TTF/OTF outlines. This module converts those
//! sheets into a small `glyf` font at runtime: every ink pixel becomes
//! a rectilinear outline contour (boundary tracing on the pixel grid),
//! advances follow the vanilla metrics (trimmed ink width + 1px, the
//! space provider's explicit advance for `U+0020`), and all providers
//! share one baseline. Nothing Mojang is embedded: glyphs are traced
//! from the active pack's own images on every boot/pack change.
//!
//! Metrics: 100 font units per bitmap pixel, `unitsPerEm = 1000`
//! (one bitmap pixel = em/10), ascender 700 (7px), descender -200.
//! Providers with `height != 8` (accented, 12) are scaled by `8/height`
//! so every provider shares the same em.

use std::collections::{BTreeMap, HashMap};

/// Font units per bitmap pixel (before provider scaling).
pub const PX_UNITS: i32 = 100;
/// Units per em (10 bitmap pixels at height 8).
pub const UNITS_PER_EM: u16 = 1000;

/// One bitmap font provider as declared in the pack's font JSON
/// (`font/include/default.json`): which sheet, its cell height in
/// pixels (default 8), baseline ascent in pixels, and the char rows
/// (16 codepoints per row, row-major over the sheet).
#[derive(Clone, Debug)]
pub struct BitmapFontProvider {
    /// Texture key after `textures/` (`font/ascii.png`).
    pub file_key: String,
    pub height: f32,
    pub ascent: f32,
    pub rows: Vec<String>,
}

/// One synthesized glyph: codepoint, advance in font units, and
/// outline contours (points in font units, y-up from the baseline).
#[derive(Clone, Debug)]
pub struct GlyphSpec {
    pub codepoint: u32,
    pub advance: u16,
    pub contours: Vec<Vec<(i32, i32)>>,
}

/// Builds glyph specs from parsed providers + space advances + sheet
/// images (keyed by `BitmapFontProvider::file_key`). Providers are
/// consulted in order (first glyph for a codepoint wins, like the
/// vanilla font stack); space advances are inserted first (the space
/// provider precedes the bitmap ones in `font/default.json`).
pub fn build_glyphs(
    providers: &[BitmapFontProvider],
    space_advances: &[(char, f32)],
    images: &HashMap<String, image::DynamicImage>,
) -> Vec<GlyphSpec> {
    let mut by_codepoint: BTreeMap<u32, GlyphSpec> = BTreeMap::new();
    for (ch, advance_px) in space_advances {
        by_codepoint.insert(
            *ch as u32,
            GlyphSpec {
                codepoint: *ch as u32,
                advance: (advance_px * PX_UNITS as f32).round().clamp(0.0, u16::MAX as f32) as u16,
                contours: Vec::new(),
            },
        );
    }
    for provider in providers {
        let Some(image) = images.get(&provider.file_key) else {
            continue;
        };
        let rgba = image.to_rgba8();
        let (tex_w, tex_h) = (rgba.width() as i32, rgba.height() as i32);
        let cols: i32 = 16;
        let cell_w = (tex_w / cols).max(1);
        let cell_h = provider.height.round().max(1.0) as i32;
        let scale = 8.0 / provider.height;
        for (row_idx, row) in provider.rows.iter().enumerate() {
            for (col_idx, ch) in row.chars().enumerate() {
                let codepoint = ch as u32;
                if codepoint == 0 || by_codepoint.contains_key(&codepoint) {
                    continue;
                }
                let x0 = col_idx as i32 * cell_w;
                let y0 = row_idx as i32 * cell_h;
                if x0 >= tex_w || y0 >= tex_h {
                    continue;
                }
                // Ink mask + trimmed width (rightmost ink column + 1).
                let mut ink_w = 0i32;
                let mut mask: Vec<Vec<bool>> = Vec::with_capacity(cell_h as usize);
                for cy in 0..cell_h {
                    let mut row_mask = Vec::with_capacity(cell_w as usize);
                    for cx in 0..cell_w {
                        let (px, py) = (x0 + cx, y0 + cy);
                        let ink = px < tex_w
                            && py < tex_h
                            && rgba.get_pixel(px as u32, py as u32)[3] > 0;
                        row_mask.push(ink);
                        if ink {
                            ink_w = ink_w.max(cx + 1);
                        }
                    }
                    mask.push(row_mask);
                }
                if ink_w == 0 {
                    continue;
                }
                let contours_px = trace_contours(&mask, provider.ascent);
                let contours: Vec<Vec<(i32, i32)>> = contours_px
                    .into_iter()
                    .map(|contour| {
                        contour
                            .into_iter()
                            .map(|(x, y)| {
                                (
                                    (x as f32 * scale * PX_UNITS as f32).round() as i32,
                                    (y as f32 * scale * PX_UNITS as f32).round() as i32,
                                )
                            })
                            .collect()
                    })
                    .collect();
                by_codepoint.insert(
                    codepoint,
                    GlyphSpec {
                        codepoint,
                        advance: (((ink_w + 1) as f32 * scale) * PX_UNITS as f32)
                            .round()
                            .clamp(0.0, u16::MAX as f32) as u16,
                        contours,
                    },
                );
            }
        }
    }
    by_codepoint.into_values().collect()
}

/// Traces filled-pixel boundaries into closed contours on the pixel
/// lattice. `mask[cy][cx]` is row-major from the top; `ascent` (px
/// from the cell top to the baseline) maps pixel (cx, cy) to the
/// y-up rectangle `[cx, cx+1] x [ascent-1-cy, ascent-cy]`. Edges keep
/// the filled side on the left, so outer contours wind CCW (positive
/// signed area, y-up) and holes CW — a valid nonzero fill either way.
fn trace_contours(mask: &[Vec<bool>], ascent: f32) -> Vec<Vec<(i32, i32)>> {
    let cell_h = mask.len() as i32;
    let cell_w = mask.first().map(|r| r.len() as i32).unwrap_or(0);
    let filled = |cx: i32, cy: i32| -> bool {
        cx >= 0 && cy >= 0 && cx < cell_w && cy < cell_h && mask[cy as usize][cx as usize]
    };
    let ascent_i = ascent.round() as i32;
    // Directed edges keyed by start point: (end, from-direction).
    let mut edges: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut push_edge = |edges: &mut HashMap<(i32, i32), Vec<(i32, i32)>>, a: (i32, i32), b: (i32, i32)| {
        edges.entry(a).or_default().push(b);
    };
    for cy in 0..cell_h {
        for cx in 0..cell_w {
            if !filled(cx, cy) {
                continue;
            }
            let yb = ascent_i - 1 - cy;
            let yt = ascent_i - cy;
            if !filled(cx, cy + 1) {
                push_edge(&mut edges, (cx, yb), (cx + 1, yb));
            }
            if !filled(cx, cy - 1) {
                push_edge(&mut edges, (cx + 1, yt), (cx, yt));
            }
            if !filled(cx - 1, cy) {
                push_edge(&mut edges, (cx, yt), (cx, yb));
            }
            if !filled(cx + 1, cy) {
                push_edge(&mut edges, (cx + 1, yb), (cx + 1, yt));
            }
        }
    }
    let mut contours = Vec::new();
    while let Some((&start, ends)) = edges.iter().find(|(_, v)| !v.is_empty()) {
        let first_end = ends[0];
        let mut contour: Vec<(i32, i32)> = vec![start];
        let mut prev = start;
        let mut cur = first_end;
        remove_edge(&mut edges, prev, cur);
        loop {
            contour.push(cur);
            if cur == start {
                contour.pop();
                break;
            }
            let dir = (cur.0 - prev.0, cur.1 - prev.1);
            // Preference at a vertex: right turn, straight, left, back
            // (keeps the filled side on the left at saddle points).
            let prefs = [
                (dir.1, -dir.0),
                dir,
                (-dir.1, dir.0),
                (-dir.0, -dir.1),
            ];
            let mut next: Option<(i32, i32)> = None;
            for d in prefs {
                let cand = (cur.0 + d.0, cur.1 + d.1);
                if edges.get(&cur).is_some_and(|v| v.contains(&cand)) {
                    next = Some(cand);
                    break;
                }
            }
            let Some(n) = next else { break };
            remove_edge(&mut edges, cur, n);
            prev = cur;
            cur = n;
        }
        if contour.len() >= 3 {
            contours.push(simplify_collinear(contour));
        }
    }
    contours
}

fn remove_edge(edges: &mut HashMap<(i32, i32), Vec<(i32, i32)>>, from: (i32, i32), to: (i32, i32)) {
    if let Some(v) = edges.get_mut(&from) {
        if let Some(pos) = v.iter().position(|&e| e == to) {
            v.swap_remove(pos);
        }
    }
}

/// Drops lattice points that lie straight between their neighbours.
fn simplify_collinear(contour: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    let n = contour.len();
    if n <= 2 {
        return contour;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = contour[(i + n - 1) % n];
        let cur = contour[i];
        let next = contour[(i + 1) % n];
        let d1 = (cur.0 - prev.0, cur.1 - prev.1);
        let d2 = (next.0 - cur.0, next.1 - cur.1);
        if d1 == d2 {
            continue;
        }
        out.push(cur);
    }
    if out.len() >= 3 { out } else { contour }
}

// ---------------------------------------------------------------------
// Minimal TTF writer (tables: cmap, glyf, head, hhea, hmtx, loca,
// maxp, name, post, OS/2). Glyph 0 is an empty .notdef; the given
// glyphs (sorted by codepoint by the caller) follow in order.

fn be_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn be_i16(v: &mut Vec<u8>, x: i16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn be_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn be_i32(v: &mut Vec<u8>, x: i32) {
    v.extend_from_slice(&x.to_be_bytes());
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 4 <= data.len() {
        sum = sum.wrapping_add(u32::from_be_bytes([
            data[i], data[i + 1], data[i + 2], data[i + 3],
        ]));
        i += 4;
    }
    if i < data.len() {
        let mut tail = [0u8; 4];
        tail[..data.len() - i].copy_from_slice(&data[i..]);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

/// Synthesizes a complete TrueType font from `glyphs` (any order;
/// sorted by codepoint here). Returns `None` only for an empty set.
pub fn synthesize(glyphs: &[GlyphSpec]) -> Option<Vec<u8>> {
    if glyphs.is_empty() {
        return None;
    }
    let mut sorted: Vec<&GlyphSpec> = glyphs.iter().collect();
    sorted.sort_by_key(|g| g.codepoint);
    // Glyph 0 (.notdef) + the rest, in codepoint order.
    let num_glyphs = (sorted.len() + 1) as u16;

    // ---- glyf + loca -------------------------------------------------
    let mut glyf_data: Vec<u8> = Vec::new();
    let mut loca: Vec<u16> = Vec::with_capacity(num_glyphs as usize + 1);
    let mut hmtx: Vec<u8> = Vec::new();
    let mut max_points: u16 = 0;
    let mut max_contours: u16 = 0;
    let mut advance_max: u16 = 0;
    let mut x_max_extent: i16 = 0;
    let mut global_bbox = (0i16, -200i16, 0i16, 700i16);

    let mut encode_glyph = |contours: &[Vec<(i32, i32)>], advance: u16, glyf_data: &mut Vec<u8>| {
        loca.push((glyf_data.len() / 2) as u16);
        hmtx.extend_from_slice(&advance.to_be_bytes());
        hmtx.extend_from_slice(&0i16.to_be_bytes());
        advance_max = advance_max.max(advance);
        if contours.is_empty() {
            return;
        }
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        let mut points: Vec<(i16, i16)> = Vec::new();
        let mut end_pts: Vec<u16> = Vec::new();
        for contour in contours {
            for &(x, y) in contour {
                let (x, y) = (x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                              y.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
                points.push((x, y));
                min_x = min_x.min(x as i32);
                min_y = min_y.min(y as i32);
                max_x = max_x.max(x as i32);
                max_y = max_y.max(y as i32);
            }
            end_pts.push((points.len() - 1) as u16);
        }
        max_points = max_points.max(points.len() as u16);
        max_contours = max_contours.max(contours.len() as u16);
        global_bbox = (
            global_bbox.0.min(min_x as i16),
            global_bbox.1.min(min_y as i16),
            global_bbox.2.max(max_x as i16),
            global_bbox.3.max(max_y as i16),
        );
        x_max_extent = x_max_extent.max(max_x as i16);
        be_i16(glyf_data, contours.len() as i16);
        be_i16(glyf_data, min_x as i16);
        be_i16(glyf_data, min_y as i16);
        be_i16(glyf_data, max_x as i16);
        be_i16(glyf_data, max_y as i16);
        for ep in &end_pts {
            be_u16(glyf_data, *ep);
        }
        be_u16(glyf_data, 0); // instructionLength
        for _ in &points {
            glyf_data.push(0x01); // on-curve, delta i16 coords follow
        }
        // TrueType stores coordinates as deltas from the previous point
        // (starting at the origin), NOT absolute positions.
        let mut prev_x = 0i16;
        for &(x, _) in &points {
            be_i16(glyf_data, x.wrapping_sub(prev_x));
            prev_x = x;
        }
        let mut prev_y = 0i16;
        for &(_, y) in &points {
            be_i16(glyf_data, y.wrapping_sub(prev_y));
            prev_y = y;
        }
        if glyf_data.len() % 2 == 1 {
            glyf_data.push(0);
        }
    };
    encode_glyph(&[], 600, &mut glyf_data);
    for glyph in &sorted {
        encode_glyph(&glyph.contours, glyph.advance, &mut glyf_data);
    }
    loca.push((glyf_data.len() / 2) as u16);

    // ---- cmap (format 4, delta-only segments) ------------------------
    let mut segments: Vec<(u32, u32, u16)> = Vec::new(); // start, end, first gid
    for (i, glyph) in sorted.iter().enumerate() {
        let gid = (i + 1) as u32;
        if let Some(last) = segments.last_mut() {
            if last.1 + 1 == glyph.codepoint && last.2 as u32 + (last.1 - last.0) + 1 == gid {
                last.1 = glyph.codepoint;
                continue;
            }
        }
        segments.push((glyph.codepoint, glyph.codepoint, gid as u16));
    }
    segments.push((0xFFFF, 0xFFFF, 0));
    let seg_count = segments.len() as u16;
    let mut cmap4: Vec<u8> = Vec::new();
    let seg_count_x2 = seg_count * 2;
    let pow2_exp = 31 - (seg_count as u32).leading_zeros(); // floor(log2(seg))
    let search_range = (1u16 << pow2_exp) * 2;
    let entry_selector = pow2_exp as u16;
    let range_shift = seg_count_x2 - search_range;
    be_u16(&mut cmap4, 4);
    be_u16(&mut cmap4, 0); // length patched below
    be_u16(&mut cmap4, 0); // language
    be_u16(&mut cmap4, seg_count_x2);
    be_u16(&mut cmap4, search_range);
    be_u16(&mut cmap4, entry_selector);
    be_u16(&mut cmap4, range_shift);
    for &(_, end, _) in &segments {
        be_u16(&mut cmap4, end.min(0xFFFF) as u16);
    }
    be_u16(&mut cmap4, 0); // reservedPad
    for &(start, _, _) in &segments {
        be_u16(&mut cmap4, start.min(0xFFFF) as u16);
    }
    for &(start, _, gid) in &segments {
        be_i16(&mut cmap4, (gid as i32 - start as i32) as i16);
    }
    for _ in &segments {
        be_u16(&mut cmap4, 0); // idRangeOffset: delta-only
    }
    let cmap4_len = cmap4.len() as u16;
    cmap4[2..4].copy_from_slice(&cmap4_len.to_be_bytes());

    let mut cmap: Vec<u8> = Vec::new();
    be_u16(&mut cmap, 0); // version
    be_u16(&mut cmap, 2); // numTables
    be_u16(&mut cmap, 3); // platformID (Windows)
    be_u16(&mut cmap, 1); // encodingID (Unicode BMP)
    be_u32(&mut cmap, 20); // offset to subtable
    be_u16(&mut cmap, 0); // platformID (Unicode)
    be_u16(&mut cmap, 3); // encodingID (BMP)
    be_u32(&mut cmap, 20);
    cmap.extend_from_slice(&cmap4);

    // ---- head ---------------------------------------------------------
    let mut head: Vec<u8> = Vec::new();
    be_u32(&mut head, 0x0001_0000);
    be_u32(&mut head, 0x0001_0000);
    be_u32(&mut head, 0); // checkSumAdjustment (patched at the end)
    be_u32(&mut head, 0x5F0F_3CF5);
    be_u16(&mut head, 0x0003); // flags
    be_u16(&mut head, UNITS_PER_EM);
    be_i32(&mut head, 0); // created
    be_i32(&mut head, 0);
    be_i32(&mut head, 0); // modified
    be_i32(&mut head, 0);
    be_i16(&mut head, global_bbox.0);
    be_i16(&mut head, global_bbox.1);
    be_i16(&mut head, global_bbox.2);
    be_i16(&mut head, global_bbox.3);
    be_u16(&mut head, 0); // macStyle
    be_u16(&mut head, 8); // lowestRecPPEM
    be_i16(&mut head, 2); // fontDirectionHint
    be_i16(&mut head, 0); // indexToLocFormat: short
    be_i16(&mut head, 0); // glyphDataFormat

    // ---- hhea ---------------------------------------------------------
    let mut hhea: Vec<u8> = Vec::new();
    be_u32(&mut hhea, 0x0001_0000);
    be_i16(&mut hhea, 700);
    be_i16(&mut hhea, -200);
    be_i16(&mut hhea, 0); // lineGap
    be_u16(&mut hhea, advance_max);
    be_i16(&mut hhea, 0);
    be_i16(&mut hhea, 0);
    be_i16(&mut hhea, x_max_extent);
    be_i16(&mut hhea, 1);
    be_i16(&mut hhea, 0);
    be_i16(&mut hhea, 0);
    for _ in 0..4 {
        be_i16(&mut hhea, 0);
    }
    be_i16(&mut hhea, 0);
    be_u16(&mut hhea, num_glyphs);

    // ---- maxp ---------------------------------------------------------
    let mut maxp: Vec<u8> = Vec::new();
    be_u32(&mut maxp, 0x0001_0000);
    be_u16(&mut maxp, num_glyphs);
    be_u16(&mut maxp, max_points);
    be_u16(&mut maxp, max_contours);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 1);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);
    be_u16(&mut maxp, 0);

    // ---- loca ----------------------------------------------------------
    let mut loca_data: Vec<u8> = Vec::new();
    for &off in &loca {
        be_u16(&mut loca_data, off);
    }

    // ---- name (empty) ---------------------------------------------------
    let mut name: Vec<u8> = Vec::new();
    be_u16(&mut name, 0);
    be_u16(&mut name, 0);
    be_u16(&mut name, 6);

    // ---- post (format 3.0) ---------------------------------------------
    let mut post: Vec<u8> = Vec::new();
    be_u32(&mut post, 0x0003_0000);
    be_i32(&mut post, 0); // italicAngle (Fixed)
    be_i16(&mut post, -100); // underlinePosition
    be_i16(&mut post, 50); // underlineThickness
    be_u32(&mut post, 0); // isFixedPitch
    be_u32(&mut post, 0);
    be_u32(&mut post, 0);
    be_u32(&mut post, 0);
    be_u32(&mut post, 0);

    // ---- OS/2 (version 0, minimal) --------------------------------------
    let mut os2: Vec<u8> = Vec::new();
    be_u16(&mut os2, 2); // version (96-byte v2 layout below)
    be_i16(&mut os2, 600); // xAvgCharWidth
    be_u16(&mut os2, 400); // usWeightClass
    be_u16(&mut os2, 5); // usWidthClass
    be_i16(&mut os2, 0); // fsType
    be_i16(&mut os2, 0); // ySubscriptXSize
    be_i16(&mut os2, 0); // ySubscriptYSize
    be_i16(&mut os2, 0); // ySubscriptXOffset
    be_i16(&mut os2, 0); // ySubscriptYOffset
    be_i16(&mut os2, 0); // ySuperscriptXSize
    be_i16(&mut os2, 0); // ySuperscriptYSize
    be_i16(&mut os2, 0); // ySuperscriptXOffset
    be_i16(&mut os2, 0); // ySuperscriptYOffset
    be_i16(&mut os2, 0); // yStrikeoutSize
    be_i16(&mut os2, 0); // yStrikeoutPosition
    be_i16(&mut os2, 0); // sFamilyClass
    for _ in 0..10 {
        os2.push(0); // panose (10 bytes)
    }
    be_u32(&mut os2, 0); // ulUnicodeRange1
    be_u32(&mut os2, 0);
    be_u32(&mut os2, 0);
    be_u32(&mut os2, 0);
    for _ in 0..4 {
        os2.push(0); // achVendID
    }
    be_u16(&mut os2, 0x0020); // fsSelection: bit5 = REGULAR
    be_u16(&mut os2, 0); // usFirstCharIndex
    be_u16(&mut os2, 0); // usLastCharIndex
    be_i16(&mut os2, 700); // sTypoAscender
    be_i16(&mut os2, -200); // sTypoDescender
    be_i16(&mut os2, 0); // sTypoLineGap
    be_u16(&mut os2, 700); // usWinAscent
    be_u16(&mut os2, 200); // usWinDescent
    be_u32(&mut os2, 0); // ulCodePageRange1
    be_u32(&mut os2, 0); // ulCodePageRange2
    be_i16(&mut os2, 500); // sxHeight
    be_i16(&mut os2, 700); // sCapHeight
    be_u16(&mut os2, 0); // usDefaultChar
    be_u16(&mut os2, 32); // usBreakChar
    be_u16(&mut os2, 0); // usMaxContext

    // ---- assemble -------------------------------------------------------
    let tables: [(&str, Vec<u8>); 10] = [
        ("OS/2", os2),
        ("cmap", cmap),
        ("glyf", glyf_data),
        ("head", head),
        ("hhea", hhea),
        ("hmtx", hmtx),
        ("loca", loca_data),
        ("maxp", maxp),
        ("name", name),
        ("post", post),
    ];
    let num_tables = tables.len() as u16;
    let header_len = 12 + 16 * tables.len();
    let mut font: Vec<u8> = Vec::new();
    be_u32(&mut font, 0x0001_0000);
    be_u16(&mut font, num_tables);
    let max_pow2_tables = 1u16 << (15 - num_tables.leading_zeros());
    be_u16(&mut font, max_pow2_tables * 16);
    be_u16(&mut font, (16 - num_tables.leading_zeros()) as u16 - 1);
    be_u16(&mut font, num_tables * 16 - max_pow2_tables * 16);

    let mut offset = header_len as u32;
    let mut directory: Vec<u8> = Vec::new();
    let mut head_offset = 0usize;
    for (tag, data) in &tables {
        if *tag == "head" {
            head_offset = offset as usize;
        }
        let mut tag_bytes = [0u8; 4];
        tag_bytes[..tag.len()].copy_from_slice(tag.as_bytes());
        directory.extend_from_slice(&tag_bytes);
        // head checksum is computed with checkSumAdjustment = 0 (already).
        directory.extend_from_slice(&table_checksum(data).to_be_bytes());
        directory.extend_from_slice(&offset.to_be_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_be_bytes());
        offset += data.len() as u32;
        if offset % 4 != 0 {
            offset += 4 - offset % 4;
        }
    }
    font.extend_from_slice(&directory);
    for (_, data) in &tables {
        font.extend_from_slice(data);
        while font.len() % 4 != 0 {
            font.push(0);
        }
    }
    // checkSumAdjustment.
    let sum = table_checksum(&font);
    let adjustment = 0xB1B0_AFBau32.wrapping_sub(sum);
    font[head_offset + 8..head_offset + 12].copy_from_slice(&adjustment.to_be_bytes());
    Some(font)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(cp: u32, advance: u16, contours: Vec<Vec<(i32, i32)>>) -> GlyphSpec {
        GlyphSpec {
            codepoint: cp,
            advance,
            contours,
        }
    }

    fn table_dir(font: &[u8], tag: &[u8; 4]) -> (usize, usize) {
        let num = u16::from_be_bytes([font[4], font[5]]) as usize;
        for i in 0..num {
            let base = 12 + i * 16;
            if &font[base..base + 4] == tag {
                let off = u32::from_be_bytes(font[base + 8..base + 12].try_into().unwrap()) as usize;
                let len = u32::from_be_bytes(font[base + 12..base + 16].try_into().unwrap()) as usize;
                return (off, len);
            }
        }
        panic!("table {tag:?} missing");
    }

    #[test]
    fn synthesized_font_maps_codepoints_and_traces_holes() {
        // 'A' = filled 3x3 ring (outer square + hole), space advance 400.
        let a = glyph(
            'A' as u32,
            500,
            vec![
                vec![(0, 0), (300, 0), (300, 300), (0, 300)],
                vec![(100, 100), (100, 200), (200, 200), (200, 100)],
            ],
        );
        let sp = glyph(' ' as u32, 400, vec![]);
        let font = synthesize(&[a, sp]).expect("font must synthesize");
        assert_eq!(&font[0..4], &[0x00, 0x01, 0x00, 0x00]);
        // unitsPerEm at head+18.
        let (head_off, _) = table_dir(&font, b"head");
        assert_eq!(
            u16::from_be_bytes([font[head_off + 18], font[head_off + 19]]),
            UNITS_PER_EM
        );
        // cmap format 4: ' ' (0x20) -> gid 1, 'A' (0x41) -> gid 2.
        let (cmap_off, _) = table_dir(&font, b"cmap");
        let sub = cmap_off + 20;
        assert_eq!(u16::from_be_bytes([font[sub], font[sub + 1]]), 4);
        let seg_count = u16::from_be_bytes([font[sub + 6], font[sub + 7]]) as usize / 2;
        let end_base = sub + 14;
        let start_base = end_base + seg_count * 2 + 2;
        let delta_base = start_base + seg_count * 2;
        let lookup = |cp: u16| -> u16 {
            for s in 0..seg_count {
                let end = u16::from_be_bytes([
                    font[end_base + s * 2],
                    font[end_base + s * 2 + 1],
                ]);
                let start = u16::from_be_bytes([
                    font[start_base + s * 2],
                    font[start_base + s * 2 + 1],
                ]);
                if cp >= start && cp <= end {
                    let delta = i16::from_be_bytes([
                        font[delta_base + s * 2],
                        font[delta_base + s * 2 + 1],
                    ]);
                    return cp.wrapping_add(delta as u16);
                }
            }
            0
        };
        assert_eq!(lookup(' ' as u16), 1);
        assert_eq!(lookup('A' as u16), 2);
        // glyf: glyph 2 ('A') has 2 contours.
        let (glyf_off, _) = table_dir(&font, b"glyf");
        let (loca_off, _) = table_dir(&font, b"loca");
        let a_off = glyf_off
            + 2 * u16::from_be_bytes([font[loca_off + 4], font[loca_off + 5]]) as usize;
        assert_eq!(
            i16::from_be_bytes([font[a_off], font[a_off + 1]]),
            2,
            "ring glyph must have outer + hole contours"
        );
        // Advances in hmtx (4 bytes/glyph: gid0=.notdef 600, gid1=space
        // 400, gid2='A' 500; each entry is advance+lsb).
        let (hmtx_off, _) = table_dir(&font, b"hmtx");
        assert_eq!(
            u16::from_be_bytes([font[hmtx_off], font[hmtx_off + 1]]),
            600
        );
        assert_eq!(
            u16::from_be_bytes([font[hmtx_off + 4], font[hmtx_off + 5]]),
            400
        );
        assert_eq!(
            u16::from_be_bytes([font[hmtx_off + 8], font[hmtx_off + 9]]),
            500
        );
    }

    #[test]
    fn ab_glyph_reads_synthesized_font() {
        use ab_glyph::{Font as _, GlyphId, OutlineCurve};
        let glyphs = vec![
            glyph(
                'A' as u32,
                500,
                vec![
                    vec![(0, 0), (300, 0), (300, 300), (0, 300)],
                    vec![(100, 100), (100, 200), (200, 200), (200, 100)],
                ],
            ),
            glyph(' ' as u32, 400, vec![]),
        ];
        let bytes = synthesize(&glyphs).expect("synthesize");
        let font = ab_glyph::FontRef::try_from_slice(&bytes)
            .expect("ab_glyph must parse the synthesized font");
        assert_eq!(font.units_per_em().unwrap_or(0.0), UNITS_PER_EM as f32);
        let id_a = font.glyph_id('A');
        let id_space = font.glyph_id(' ');
        assert_ne!(id_a, GlyphId::default(), "'A' must map to a real glyph");
        assert_ne!(id_space, GlyphId::default(), "space must map");
        assert_eq!(font.h_advance_unscaled(id_a), 500.0);
        assert_eq!(font.h_advance_unscaled(id_space), 400.0);

        let outline = font.outline(id_a).expect("A outline");
        eprintln!(
            "ab_glyph A bounds min={:?} max={:?} curves={:?}",
            outline.bounds.min, outline.bounds.max, outline.curves
        );
        // Two closed contours -> at least 8 line segments.
        let line_count = outline
            .curves
            .iter()
            .filter(|c| matches!(c, OutlineCurve::Line(..)))
            .count();
        assert!(line_count >= 8, "expected >=8 segments, got {line_count}");
        for curve in &outline.curves {
            let pts = match curve {
                OutlineCurve::Line(a, b) => vec![*a, *b],
                other => panic!("unexpected curve kind: {other:?}"),
            };
            for p in pts {
                assert!((0.0..=300.0).contains(&p.x), "x={}", p.x);
                assert!((0.0..=300.0).contains(&p.y), "y={}", p.y);
            }
        }
    }

    #[test]
    fn trace_full_block_is_one_contour() {
        let mask = vec![vec![true, true], vec![true, true]];
        let contours = trace_contours(&mask, 7.0);
        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].len(), 4, "2x2 block simplifies to a square");
    }

    #[test]
    fn trace_ring_has_hole_contour() {
        let mask = vec![
            vec![true, true, true],
            vec![true, false, true],
            vec![true, true, true],
        ];
        let contours = trace_contours(&mask, 7.0);
        assert_eq!(contours.len(), 2, "outer + hole: {contours:?}");
    }

    #[test]
    fn decoded_glyph_points_match_traced_outline() {
        // Build via the real build_glyphs path (image -> mask -> trace
        // -> scale), synthesize, then decode the 'A' glyf exactly like
        // a rasterizer would (loca, endPts, flags, absolute i16 coords)
        // and require every point inside the glyph cell.
        let mut img = image::RgbaImage::new(128, 128);
        // 'A' block letter in cell (1,0) of a 16x16-cell sheet: rows
        // (top-down) as bitmap, drawn at pixel offset (8, 0).
        let rows = [
            "01111110",
            "11000011",
            "11000011",
            "11111111",
            "11000011",
            "11000011",
            "11000011",
            "00000000",
        ];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '1' {
                    img.put_pixel(8 + x as u32, y as u32, image::Rgba([255, 255, 255, 255]));
                }
            }
        }
        let provider = BitmapFontProvider {
            file_key: "font/ascii.png".to_string(),
            height: 8.0,
            ascent: 7.0,
            rows: vec!["\0A\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_string()],
        };
        let mut images = HashMap::new();
        images.insert(
            "font/ascii.png".to_string(),
            image::DynamicImage::from(img),
        );
        let glyphs = build_glyphs(&[provider], &[], &images);
        let a = glyphs
            .iter()
            .find(|g| g.codepoint == 'A' as u32)
            .expect("A must be built");
        eprintln!("A contours: {:?}", a.contours);
        let font = synthesize(&glyphs).expect("synthesize");
        let (glyf_off, _) = table_dir(&font, b"glyf");
        let (loca_off, _) = table_dir(&font, b"loca");
        let gid = glyphs.iter().position(|g| g.codepoint == 'A' as u32).unwrap() + 1;
        let g_off = glyf_off
            + 2 * u16::from_be_bytes([
                font[loca_off + gid * 2],
                font[loca_off + gid * 2 + 1],
            ]) as usize;
        let n_contours = i16::from_be_bytes([font[g_off], font[g_off + 1]]);
        assert!(n_contours >= 1, "A contours: {n_contours}");
        let mut p = g_off + 10;
        let mut end_pts = Vec::new();
        for _ in 0..n_contours {
            end_pts.push(u16::from_be_bytes([font[p], font[p + 1]]) as usize);
            p += 2;
        }
        let total = end_pts.last().copied().unwrap_or(0) + 1;
        let instr_len = u16::from_be_bytes([font[p], font[p + 1]]) as usize;
        p += 2 + instr_len;
        let flags: Vec<u8> = font[p..p + total].to_vec();
        assert!(flags.iter().all(|&f| f == 0x01), "flags: {flags:?}");
        p += total;
        let mut xs = Vec::new();
        let mut acc = 0i16;
        for _ in 0..total {
            acc = acc.wrapping_add(i16::from_be_bytes([font[p], font[p + 1]]));
            xs.push(acc);
            p += 2;
        }
        let mut ys = Vec::new();
        let mut acc = 0i16;
        for _ in 0..total {
            acc = acc.wrapping_add(i16::from_be_bytes([font[p], font[p + 1]]));
            ys.push(acc);
            p += 2;
        }
        eprintln!("A decoded xs={xs:?} ys={ys:?}");
        for &x in &xs {
            assert!((0..=800).contains(&x), "x out of cell: {x}");
        }
        for &y in &ys {
            assert!((-200..=700).contains(&y), "y out of cell: {y}");
        }
    }
}
