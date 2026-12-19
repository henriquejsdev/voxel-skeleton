//! World persistence: `<world>/meta.json` plus `<world>/chunks/<cx>_<cz>.bin`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::world::World;

/// Current save format. v1 = the original single-planar chunk bytes;
/// v2 (v0.32) stamps worlds written at 384-chunk height. Loaders accept
/// 1..=2 (old chunk images are padded on load); summaries flag older
/// versions so the world list can warn instead of hiding the world.
pub const SAVE_FORMAT_VERSION: u32 = 4;

const META_FILE: &str = "meta.json";
const CHUNKS_DIR: &str = "chunks";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedStack {
    pub block: String,
    pub count: u8,
    #[serde(default)]
    pub durability: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPlayer {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub inventory: Vec<Option<SavedStack>>,
    /// Total experience points. Level is derived from the vanilla curve
    /// (`menu::level_from_total_xp`), never stored. Old saves default to 0.
    #[serde(default)]
    pub xp: u32,
    /// Offhand stack (v0.35.6; old saves default to empty).
    #[serde(default)]
    pub offhand: Option<SavedStack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameMode {
    Survival,
    Creative,
}

impl Default for GameMode {
    fn default() -> Self {
        GameMode::Survival
    }
}

fn default_difficulty() -> String {
    "normal".to_string()
}

/// One furnace block's saved state (position key + slots + timers).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedFurnace {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    #[serde(default)]
    pub input: Option<SavedStack>,
    #[serde(default)]
    pub fuel: Option<SavedStack>,
    #[serde(default)]
    pub output: Option<SavedStack>,
    #[serde(default)]
    pub cook_time: f32,
    #[serde(default)]
    pub burn_time: f32,
    #[serde(default)]
    pub burn_max: f32,
}

/// One chest block's saved state (position key + 27 slots).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedChest {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    #[serde(default)]
    pub items: Vec<Option<SavedStack>>,
}

/// One sign's text and styling in the world meta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedSign {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub rotation: u8,
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub glowing: bool,
    #[serde(default)]
    pub waxed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldMeta {
    pub version: u32,
    pub name: String,
    pub seed: u64,
    pub spawn: [f32; 3],
    pub time_of_day: u32,
    pub player: SavedPlayer,
    #[serde(default)]
    pub game_mode: GameMode,
    #[serde(default = "default_difficulty")]
    pub difficulty: String,
    #[serde(default)]
    pub allow_cheats: bool,
    /// Superflat world (v0.13+); old saves default to normal terrain.
    #[serde(default)]
    pub flat: bool,
    #[serde(default)]
    pub furnaces: Vec<SavedFurnace>,
    /// Chest contents (v0.35); old saves default to none.
    #[serde(default)]
    pub chests: Vec<SavedChest>,
    /// Sign text (v1.1.7); old saves default to none.
    #[serde(default)]
    pub signs: Vec<SavedSign>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldSummary {
    pub name: String,
    pub dir: PathBuf,
    pub seed: Option<u64>,
    pub modified: Option<SystemTime>,
    pub game_mode: String,
    pub difficulty: String,
    pub allow_cheats: bool,
    /// Save-format version the world was written with (1 = legacy).
    pub version: u32,
}

/// True when `dir` holds at least one world (a subdir with meta.json).
fn root_has_worlds(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.file_type().map(|t| t.is_dir()).unwrap_or(false)
            && e.path().join("meta.json").exists()
    })
}

pub fn worlds_root() -> PathBuf {
    if let Ok(dir) = std::env::var("VOXEL_WORLDS_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    // Shared folder (v0.32): one worlds home for every install copy /
    // snapshot, instead of a per-exe `saves/`. Legacy per-folder saves
    // keep working: if the shared folder has no worlds yet but the
    // legacy cwd/exe `saves/` does, stay there.
    let legacy = std::env::current_dir()
        .map(|cwd| cwd.join("saves"))
        .ok()
        .filter(|p| root_has_worlds(p));
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.is_empty() {
            let shared = PathBuf::from(profile).join(".voxel-skeleton").join("worlds");
            if root_has_worlds(&shared) || legacy.is_none() {
                return shared;
            }
            return legacy.expect("legacy checked above");
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.join("saves");
        }
    }
    PathBuf::from("saves")
}

/// Slug: 1-32 chars, `[A-Za-z0-9][A-Za-z0-9_-]*`.
pub fn valid_world_name(name: &str) -> bool {
    if !(1..=32).contains(&name.len()) {
        return false;
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn world_dir(root: &Path, name: &str) -> Option<PathBuf> {
    if valid_world_name(name) {
        Some(root.join(name))
    } else {
        None
    }
}

pub fn ensure_world_dir(root: &Path, name: &str) -> io::Result<PathBuf> {
    let dir = world_dir(root, name).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid world name: {name:?}"),
        )
    })?;
    fs::create_dir_all(dir.join(CHUNKS_DIR))?;
    Ok(dir)
}

fn meta_path(dir: &Path) -> PathBuf {
    dir.join(META_FILE)
}

fn chunk_path(dir: &Path, cx: i32, cz: i32) -> PathBuf {
    dir.join(CHUNKS_DIR).join(format!("{cx}_{cz}.bin"))
}

/// Atomic file write: bytes land in a sibling temp file, get synced,
/// then renamed over the target — a crash/power loss mid-save can no
/// longer leave a truncated chunk/meta behind (audit: non-atomic
/// saves corrupt worlds silently).
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("bin.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

pub fn save_dirty_chunks(world: &mut World, dir: &Path) -> io::Result<usize> {
    let dirty = world.dirty_chunks();
    if dirty.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(dir.join(CHUNKS_DIR))?;
    let mut written = 0;
    for (cx, cz) in dirty {
        let Some(bytes) = world.chunk_bytes(cx, cz) else {
            world.mark_clean(cx, cz);
            continue;
        };
        write_atomic(&chunk_path(dir, cx, cz), &bytes)?;
        world.mark_clean(cx, cz);
        written += 1;
    }
    Ok(written)
}

pub fn save_meta(dir: &Path, meta: &WorldMeta) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(meta).map_err(io::Error::other)?;
    write_atomic(&meta_path(dir), text.as_bytes())
}

pub fn load_meta(dir: &Path) -> Option<WorldMeta> {
    let text = fs::read_to_string(meta_path(dir)).ok()?;
    let meta: WorldMeta = serde_json::from_str(&text).ok()?;
    // Accept current and older formats (chunk images migrate on load);
    // a NEWER-than-us version stays invisible rather than corrupting.
    if meta.version == 0 || meta.version > SAVE_FORMAT_VERSION {
        return None;
    }
    Some(meta)
}

pub fn load_chunk_into(world: &mut World, dir: &Path, cx: i32, cz: i32) -> bool {
    match fs::read(chunk_path(dir, cx, cz)) {
        Ok(data) => world.put_chunk_bytes(cx, cz, data),
        Err(_) => false,
    }
}

pub fn chunk_file_names(dir: &Path) -> Vec<(i32, i32)> {
    let mut positions = Vec::new();
    let Ok(entries) = fs::read_dir(dir.join(CHUNKS_DIR)) else {
        return positions;
    };
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_owned()) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(".bin") else {
            continue;
        };
        let Some((cx, cz)) = stem.split_once('_') else {
            continue;
        };
        if let (Ok(cx), Ok(cz)) = (cx.parse::<i32>(), cz.parse::<i32>()) {
            positions.push((cx, cz));
        }
    }
    positions.sort_unstable();
    positions.dedup();
    positions
}

pub fn list_worlds(root: &Path) -> Vec<WorldSummary> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut worlds = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let dir = entry.path();
        let Some(meta) = load_meta(&dir) else {
            continue;
        };
        let folder_name = entry.file_name().to_string_lossy().into_owned();
        let name = if meta.name.trim().is_empty() {
            folder_name
        } else {
            meta.name.clone()
        };
        let modified = fs::metadata(meta_path(&dir))
            .and_then(|m| m.modified())
            .ok()
            .or_else(|| fs::metadata(&dir).and_then(|m| m.modified()).ok());
        worlds.push(WorldSummary {
            name,
            dir,
            seed: Some(meta.seed),
            modified,
            game_mode: match meta.game_mode {
                GameMode::Survival => "survival".to_string(),
                GameMode::Creative => "creative".to_string(),
            },
            difficulty: meta.difficulty.clone(),
            allow_cheats: meta.allow_cheats,
            version: meta.version,
        });
    }
    worlds.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    worlds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::world::{World, DEFAULT_SEED};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "voxel-save-{}-{name}-{n}",
                std::process::id()
            ));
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

    fn sample_meta(name: &str, seed: u64) -> WorldMeta {
        WorldMeta {
            version: SAVE_FORMAT_VERSION,
            name: name.to_string(),
            seed,
            spawn: [1.5, -2.0, 3.25],
            time_of_day: 6000,
            player: SavedPlayer {
                pos: [10.0, 40.0, -5.5],
                yaw: 1.25,
                pitch: -0.5,
                health: 17.5,
                food: 14,
                saturation: 9.5,
                exhaustion: 2.25,
                inventory: vec![
                    Some(SavedStack {
                        block: "Stone".to_string(),
                        count: 7,
                        durability: None,
                    }),
                    None,
                    Some(SavedStack {
                        block: "Glass".to_string(),
                        count: 1,
                        durability: None,
                    }),
                ],
                xp: 17,
                offhand: None,
            },
            game_mode: GameMode::Survival,
            difficulty: "normal".to_string(),
            allow_cheats: false,
            flat: false,
            furnaces: Vec::new(),
            chests: Vec::new(),
            signs: Vec::new(),
        }
    }

    #[test]
    fn generated_chunk_clean_then_set_block_dirty_then_save_cleans() {
        let root = TempDir::new("dirty-save");
        let dir = ensure_world_dir(root.path(), "alpha").expect("ensure alpha");
        assert_eq!(dir, root.path().join("alpha"));
        assert!(dir.join("chunks").is_dir());

        let mut world = World::new(DEFAULT_SEED);
        world.ensure_chunk(0, 0);
        world.ensure_chunk(-1, 0);
        assert!(world.dirty_chunks().is_empty());

        assert!(world.set_block(0, 0, 0, Block::Glass));
        assert!(world.set_block(-1, 10, 0, Block::Stone));
        assert_eq!(world.dirty_chunks(), vec![(-1, 0), (0, 0)]);

        let written = save_dirty_chunks(&mut world, &dir).expect("save dirty");
        assert_eq!(written, 2);
        assert!(world.dirty_chunks().is_empty(), "saved chunks must be clean");
        for name in ["0_0.bin", "-1_0.bin"] {
            let p = dir.join("chunks").join(name);
            assert_eq!(
                std::fs::read(&p).unwrap().len(),
                crate::world::CHUNK_VOLUME * 3,
                "{name}"
            );
        }
        assert_eq!(save_dirty_chunks(&mut world, &dir).unwrap(), 0);
    }

    #[test]
    fn load_chunk_into_restores_edited_block_in_new_world_same_seed() {
        let root = TempDir::new("load-chunk");
        let dir = ensure_world_dir(root.path(), "alpha").unwrap();
        let mut w1 = World::new(DEFAULT_SEED);
        w1.ensure_chunk(0, 0);
        assert!(w1.set_block(0, 0, 0, Block::Glass));
        assert_eq!(save_dirty_chunks(&mut w1, &dir).unwrap(), 1);

        let mut w2 = World::new(DEFAULT_SEED);
        w2.ensure_chunk(0, 0);
        assert_eq!(w2.get_block(0, 0, 0), Block::Bedrock);
        assert!(load_chunk_into(&mut w2, &dir, 0, 0));
        assert_eq!(w2.get_block(0, 0, 0), Block::Glass);
        assert!(w2.dirty_chunks().is_empty());
    }

    #[test]
    fn load_chunk_into_rejects_wrong_size_missing_and_keeps_world() {
        let root = TempDir::new("bad-chunk");
        let dir = ensure_world_dir(root.path(), "alpha").unwrap();
        std::fs::write(dir.join("chunks").join("0_0.bin"), vec![7u8; 100]).unwrap();

        let mut world = World::new(DEFAULT_SEED);
        world.ensure_chunk(0, 0);
        assert!(!load_chunk_into(&mut world, &dir, 0, 0));
        assert_eq!(world.get_block(0, 0, 0), Block::Bedrock);
        assert!(!load_chunk_into(&mut world, &dir, 5, 5));
        assert!(world.dirty_chunks().is_empty());
    }

    #[test]
    fn chunk_file_names_parses_only_cx_cz_bin() {
        let root = TempDir::new("names");
        let dir = ensure_world_dir(root.path(), "alpha").unwrap();
        for name in ["0_0.bin", "-2_3.bin", "junk.txt", "1_2_3.bin", "abc.bin", "4.bin"] {
            std::fs::write(dir.join("chunks").join(name), b"x").unwrap();
        }
        assert_eq!(chunk_file_names(&dir), vec![(-2, 3), (0, 0)]);
        assert!(chunk_file_names(root.path()).is_empty());
    }

    #[test]
    fn meta_roundtrip_complete_and_corrupt_is_none() {
        let root = TempDir::new("meta");
        let dir = ensure_world_dir(root.path(), "beta").unwrap();
        let meta = sample_meta("beta", 424242);
        save_meta(&dir, &meta).expect("save meta");
        let loaded = load_meta(&dir).expect("load meta");
        assert_eq!(loaded, meta);
        assert_eq!(loaded.version, SAVE_FORMAT_VERSION);
        assert_eq!(loaded.seed, 424242);
        assert_eq!(loaded.spawn, [1.5, -2.0, 3.25]);
        assert_eq!(loaded.time_of_day, 6000);
        assert_eq!(loaded.player.xp, 17, "xp survives the meta roundtrip");
        let first = loaded.player.inventory[0].as_ref().unwrap();
        assert_eq!(first.block, "Stone");
        assert_eq!(first.count, 7);
        assert!(loaded.player.inventory[1].is_none());

        std::fs::write(dir.join("meta.json"), b"not json{{{").unwrap();
        assert!(load_meta(&dir).is_none());
        assert!(load_meta(root.path()).is_none());
    }

    #[test]
    fn load_meta_rejects_version_mismatch() {
        let root = TempDir::new("meta-version");
        let dir = ensure_world_dir(root.path(), "gamma").unwrap();
        let mut meta = sample_meta("gamma", 777);
        meta.version = 999;
        save_meta(&dir, &meta).expect("save meta version 999");
        assert!(
            load_meta(&dir).is_none(),
            "a NEWER format version must load as None"
        );
    }

    #[test]
    fn load_meta_accepts_older_version_and_summary_carries_it() {
        // v0.32: v1 worlds stay listed/loadable (with a warning in the
        // UI); only future versions are rejected.
        let root = TempDir::new("meta-v1");
        let dir = ensure_world_dir(root.path(), "oldworld").unwrap();
        let mut meta = sample_meta("oldworld", 31337);
        meta.version = 1;
        save_meta(&dir, &meta).expect("save v1 meta");
        let loaded = load_meta(&dir).expect("v1 meta must load");
        assert_eq!(loaded.version, 1);
        let worlds = list_worlds(root.path());
        assert_eq!(worlds.len(), 1);
        assert_eq!(worlds[0].version, 1, "summary must flag the old version");
    }

    #[test]
    fn meta_roundtrip_preserves_chests_and_old_meta_without_field_loads() {
        let root = TempDir::new("meta-chests");
        let dir = ensure_world_dir(root.path(), "chestworld").unwrap();
        let mut meta = sample_meta("chestworld", 42);
        let mut items: Vec<Option<SavedStack>> = vec![None; 27];
        items[0] = Some(SavedStack {
            block: "minecraft:diamond".to_string(),
            count: 3,
            durability: None,
        });
        items[26] = Some(SavedStack {
            block: "minecraft:chest".to_string(),
            count: 1,
            durability: None,
        });
        meta.chests = vec![SavedChest {
            x: 5,
            y: 70,
            z: -9,
            items,
        }];
        meta.signs = vec![SavedSign {
            x: 5,
            y: 71,
            z: -9,
            lines: vec!["hello".to_string(), String::new(), "world".to_string(), String::new()],
            rotation: 12,
            color: 14,
            glowing: true,
            waxed: false,
        }];
        save_meta(&dir, &meta).expect("save meta with chest");
        let loaded = load_meta(&dir).expect("load meta with chest");
        assert_eq!(loaded.chests, meta.chests);
        assert_eq!(loaded.signs, meta.signs);
        // Pre-chest metas (no `chests` key at all) still load, empty.
        let mut legacy = serde_json::to_value(&sample_meta("chestworld", 42)).unwrap();
        legacy.as_object_mut().unwrap().remove("chests");
        std::fs::write(dir.join("meta.json"), legacy.to_string()).unwrap();
        let loaded = load_meta(&dir).expect("legacy meta without chests loads");
        assert!(loaded.chests.is_empty());
    }

    #[test]
    fn list_worlds_skips_without_meta_and_orders_modified_desc() {
        let root = TempDir::new("list");
        let alpha = ensure_world_dir(root.path(), "alpha").unwrap();
        save_meta(&alpha, &sample_meta("alpha", 111)).unwrap();
        let _gamma = ensure_world_dir(root.path(), "gamma").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let beta = ensure_world_dir(root.path(), "beta").unwrap();
        let mut beta_meta = sample_meta("beta", 222);
        beta_meta.name = "Beta Display".to_string();
        save_meta(&beta, &beta_meta).unwrap();

        let worlds = list_worlds(root.path());
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["Beta Display", "alpha"]);
        assert_eq!(worlds[0].seed, Some(222));
        assert_eq!(worlds[0].dir, beta);
        assert!(worlds[0].modified.is_some());
        assert_eq!(worlds[1].seed, Some(111));

        assert!(list_worlds(&root.path().join("missing")).is_empty());
    }

    #[test]
    fn slug_validation_refuses_traversal() {
        assert!(valid_world_name("a"));
        assert!(valid_world_name("World-1_2"));
        assert!(valid_world_name(&"a".repeat(32)));
        for bad in ["", "../x", "a/b", "a\\b", "-abc", "_abc", "a b", "a.b"] {
            assert!(!valid_world_name(bad), "{bad:?} must be invalid");
        }
        assert!(!valid_world_name(&"a".repeat(33)));

        let root = TempDir::new("slug");
        assert_eq!(world_dir(root.path(), "../x"), None);
        assert_eq!(world_dir(root.path(), "ok-1"), Some(root.path().join("ok-1")));
        assert!(ensure_world_dir(root.path(), "../x").is_err());
        let ok = ensure_world_dir(root.path(), "ok-1").unwrap();
        assert!(ok.join("chunks").is_dir());
    }

    #[test]
    fn old_meta_without_new_fields_parses_with_defaults() {
        let old_json = r#"{
            "version": 1,
            "name": "oldworld",
            "seed": 42,
            "spawn": [0.0, 40.0, 0.0],
            "time_of_day": 6000,
            "player": {
                "pos": [0.0, 40.0, 0.0],
                "yaw": 0.0,
                "pitch": 0.0,
                "health": 20.0,
                "food": 20,
                "saturation": 5.0,
                "exhaustion": 0.0,
                "inventory": []
            }
        }"#;
        let meta: WorldMeta = serde_json::from_str(old_json).expect("old meta must parse");
        assert_eq!(meta.game_mode, GameMode::Survival);
        assert_eq!(meta.difficulty, "normal");
        assert!(!meta.allow_cheats);
        assert_eq!(meta.player.xp, 0, "old saves load with xp 0");
        assert_eq!(GameMode::default(), GameMode::Survival);
    }

    #[test]
    fn meta_roundtrip_preserves_mode_difficulty_and_cheats() {
        let root = TempDir::new("meta-mode");
        let dir = ensure_world_dir(root.path(), "fancy").unwrap();
        let mut meta = sample_meta("fancy", 99);
        meta.game_mode = GameMode::Creative;
        meta.difficulty = "hard".to_string();
        meta.allow_cheats = true;
        save_meta(&dir, &meta).unwrap();
        let text = std::fs::read_to_string(dir.join("meta.json")).unwrap();
        assert!(text.contains("\"creative\""), "serialized mode: {text}");
        let loaded = load_meta(&dir).expect("load fancy meta");
        assert_eq!(loaded, meta);
        assert_eq!(loaded.game_mode, GameMode::Creative);
        assert_eq!(loaded.difficulty, "hard");
        assert!(loaded.allow_cheats);
    }

    #[test]
    fn world_summary_exposes_mode_difficulty_and_cheats() {
        let root = TempDir::new("summary-mode");
        let plain = ensure_world_dir(root.path(), "plain").unwrap();
        save_meta(&plain, &sample_meta("plain", 1)).unwrap();
        let fancy = ensure_world_dir(root.path(), "fancy").unwrap();
        let mut meta = sample_meta("fancy", 2);
        meta.game_mode = GameMode::Creative;
        meta.difficulty = "easy".to_string();
        meta.allow_cheats = true;
        save_meta(&fancy, &meta).unwrap();

        let worlds = list_worlds(root.path());
        let plain_s = worlds.iter().find(|w| w.name == "plain").unwrap();
        assert_eq!(plain_s.game_mode, "survival");
        assert_eq!(plain_s.difficulty, "normal");
        assert!(!plain_s.allow_cheats);
        let fancy_s = worlds.iter().find(|w| w.name == "fancy").unwrap();
        assert_eq!(fancy_s.game_mode, "creative");
        assert_eq!(fancy_s.difficulty, "easy");
        assert!(fancy_s.allow_cheats);
    }

    #[test]
    fn saved_stack_durability_defaults_for_old_saves_and_roundtrips() {
        // Old save shape: no durability field at all (block names still valid).
        let old: SavedStack =
            serde_json::from_str(r#"{"block":"minecraft:dirt","count":5}"#)
                .expect("old SavedStack without durability must parse");
        assert_eq!(old.block, "minecraft:dirt");
        assert_eq!(old.count, 5);
        assert_eq!(old.durability, None);

        // New shape: a worn tool keeps its durability through a roundtrip.
        let worn = SavedStack {
            block: "minecraft:wooden_pickaxe".to_string(),
            count: 1,
            durability: Some(42),
        };
        let text = serde_json::to_string(&worn).expect("serialize worn tool");
        assert!(text.contains("\"durability\":42"), "serialized: {text}");
        let restored: SavedStack =
            serde_json::from_str(&text).expect("worn tool must reparse");
        assert_eq!(restored, worn);
    }

    #[test]
    fn saved_player_xp_defaults_for_old_json_and_roundtrips() {
        // Old save shape: no xp field at all.
        let old: SavedPlayer = serde_json::from_str(
            r#"{"pos":[0.0,40.0,0.0],"yaw":0.0,"pitch":0.0,"health":20.0,
                "food":20,"saturation":5.0,"exhaustion":0.0,"inventory":[]}"#,
        )
        .expect("old SavedPlayer without xp must parse");
        assert_eq!(old.xp, 0);

        // New shape: xp survives a JSON roundtrip.
        let player = SavedPlayer {
            pos: [1.0, 2.0, 3.0],
            yaw: 0.5,
            pitch: -0.25,
            health: 12.0,
            food: 8,
            saturation: 1.5,
            exhaustion: 0.75,
            xp: 1234,
            offhand: None,
            inventory: vec![],
        };
        let text = serde_json::to_string(&player).expect("serialize player");
        assert!(text.contains("\"xp\":1234"), "serialized: {text}");
        let restored: SavedPlayer = serde_json::from_str(&text).expect("reparse player");
        assert_eq!(restored, player);
        assert_eq!(restored.xp, 1234);
    }

    #[test]
    fn worlds_root_uses_env_override() {
        let root = TempDir::new("env-root");
        std::env::set_var("VOXEL_WORLDS_DIR", root.path());
        let got = worlds_root();
        std::env::remove_var("VOXEL_WORLDS_DIR");
        assert_eq!(got, root.path());
    }
}
