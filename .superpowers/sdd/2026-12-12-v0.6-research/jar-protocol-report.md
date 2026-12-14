# Java ↔ Rust protocol compatibility — final-slice research report

Scope: how our clean-room Rust client would talk to a Java Edition server for the
FINAL slice. Sources: (a) in-memory inspection (Python `ZipFile`, names/metadata
only — nothing extracted, copied, or executed) of the local client jar
`C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar`, and
(b) public behavior/architecture documentation on minecraft.wiki. No packet
struct dumps below beyond field *concepts* needed to design Rust modules.
Packet numeric IDs are deliberately not listed: they are version-specific and
must be taken from a frozen 774-era specification at implementation time (see
§5 caveat).

---

## 1. Jar facts (1.21.11 client jar, inspected in memory)

### Identity / version

- File size: 31,152,600 bytes; 28,163 zip entries.
- `META-INF/MANIFEST.MF` begins `Manifest-Version: 1.0` /
  `Main-Class: net.minecraft.client.Main`, followed by a SHA-384 digest entry
  for essentially every file in the jar (28,160 digest lines). The manifest
  itself carries no game/protocol version.
- Version facts are in **`version.json` at the jar root**:

  | field | value |
  |---|---|
  | `id` / `name` | `1.21.11` |
  | `protocol_version` | **774** |
  | `world_version` (data version) | 4671 |
  | `pack_version` | resource 75.0, data 94.1 |
  | `java_version` | 21 |
  | `build_time` | 2025-12-09T12:20:42Z |
  | `stable` | true |

  => **Our local reference line is Minecraft 1.21.11, protocol 774.** This
  matches the wiki's 1.21.11 page (protocol 774, data version 4671).

### Entry inventory (top two levels, counts of files)

Top-level split: `assets/` 10,308 · `data/` 7,557 · obfuscated root `.class`
files 10,201 · `net/minecraft/**` named classes 33 · `META-INF` 4
(MANIFEST, MOJANGCS.SF/.RSA signatures, LICENSE). Total `.class` entries: 10,291.

`data/minecraft/<category>` (7,556 files under the `minecraft` namespace):

| category | count | | category | count |
|---|---|---|---|---|
| advancement | 1,584 | | loot_table | 1,324 |
| recipe | 1,470 | | structure | 1,202 |
| worldgen | 952 | | tags | 625 |
| datapacks | 58 | | painting_variant | 51 |
| damage_type | 50 | | banner_pattern | 43 |
| enchantment | 43 | | trial_spawner | 28 |
| jukebox_song | 21 | | trim_pattern | 18 |
| trim_material | 11 | | cat_variant | 11 |
| wolf_variant | 9 | | instrument | 8 |
| chat_type | 7 | | enchantment_provider | 7 |
| wolf_sound_variant | 7 | | dimension_type | 4 |
| chicken/cow/pig/frog/zombie-nautilus variants | 3/3/3/3/2 | | timeline | 4 |
| dialog | 3 | | test_environment / test_instance | 1 / 1 |

`assets/minecraft/<category>` (10,307 files under `minecraft`):

| category | count | | category | count |
|---|---|---|---|---|
| models | 3,673 | | textures | 3,682 |
| items | 1,505 | | blockstates | 1,168 |
| particles | 104 | | shaders | 93 |
| equipment | 44 | | atlases | 15 |
| font | 7 | | texts | 4 |
| lang | 2 | | waypoint_style | 2 |
| post_effect | 6 | | gpu_warnlist.json, regional_compliancies.json | 1 each |

### `.class` distribution (by top-level package letter groups only)

The jar is **obfuscated**: 10,201 classes sit at the zip root with short
generated names (`aai.class`, `fq$1.class`, …). Grouped by first letter they
spread fairly evenly (a–h ≈ 950–1,220 each; i ≈ 714; j–z ≈ 27–77 each —
the tail letters are mostly short-lived helper names). Only 33 classes keep
readable `net/minecraft/**` names: `client` 5, `server` 9, `util` 16,
`data` 1, `gametest` 1, `obfuscate` 1.

### Does the client jar also carry server classes?

Evidence says **yes — this is the unified jar**, with two caveats:

- `Main-Class` is the *client* main, and readable stubs include both
  `net/minecraft/client/main/Main.class` and `net/minecraft/server/Main.class`
  plus `MinecraftServer` (+ inner classes) — the dedicated/integrated server
  entry points are present in the client jar.
- But because ~99% of classes are obfuscated to root-level names, **entry
  counts cannot prove how many of the 10,201 root classes are server-side
  implementation vs client-only**. For our purposes it doesn't matter: we
  treat the jar purely as an inventory reference (data categories, version
  metadata). No code or assets are taken from it. The one structurally
  important observation is a *negative* one, used in §4: `data/minecraft/`
  contains **no block/block-state registry file** — block states are defined
  in code, not shipped as data JSON (the closest thing in the jar is
  `assets/minecraft/blockstates/*.json`, 1,168 files, which map block *names*
  to models/variants but carry no global state IDs).

### Registry-shaped data present in the jar

- **`data/minecraft/damage_type/*.json` — 50 ids:**
  arrow, bad_respawn_point, cactus, campfire, cramming, dragon_breath, drown,
  dry_out, ender_pearl, explosion, fall, falling_anvil, falling_block,
  falling_stalactite, fireball, fireworks, fly_into_wall, freeze, generic,
  generic_kill, hot_floor, in_fire, in_wall, indirect_magic, lava,
  lightning_bolt, mace_smash, magic, mob_attack, mob_attack_no_aggro,
  mob_projectile, on_fire, out_of_world, outside_border, player_attack,
  player_explosion, sonic_boom, spear, spit, stalagmite, starve, sting,
  sweet_berry_bush, thorns, thrown, trident, unattributed_fireball,
  wind_charge, wither, wither_skull.
  (These are exactly the kind of entries a server re-declares to the client
  during Configuration-phase registry sync — see §2.)
- **`dimension_type` — 4 ids:** `overworld`, `overworld_caves`, `the_nether`,
  `the_end`. Their JSON key sets differ per dimension (e.g. `the_end` adds
  fixed-time/skybox fields, `the_nether` adds cardinal-light), and all carry
  the fields that define a world's vertical extent (`min_y`, `height`,
  `logical_height`, plus skylight/ceiling flags). Design consequence: world
  height and section count are *data*, not constants (see §4).
- `tags/` (625 files) — the same tag data the server pushes via Update Tags.

---

## 2. Connection lifecycle, in order

### Framing (applies underneath everything)

TCP carries a byte stream with **no packet boundaries of its own**: receivers
may get half a packet, several packets, or a length prefix split across reads.
The only framing is the Java protocol's own: each packet on the wire starts
with a **VarInt length prefix** (LEB128-style, 7 bits/byte little-endian
groups, signed 32-bit, max 5 bytes; VarLong max 10 bytes), followed by the
packet-ID VarInt and payload. Everything else (ints, floats, doubles,
strings' bytes) is big-endian. After compression is enabled, an extra
"data length" VarInt is inserted between frame length and payload (below).
After encryption is enabled, the *entire* framed byte stream — length prefixes
included — passes through the cipher. Layering to implement in Rust, outside
in: `TCP bytes → [decrypt if on] → frame split by VarInt length →
[decompress if on and data-length > 0] → packet ID + payload`. Disable
Nagle (`TCP_NODELAY`) on the socket; group same-tick packets into one send.

**Handshake** (first packet, client→server, before any state): protocol
version (VarInt — 774 for us), target host string, port (unsigned short,
big-endian), and *next state* (VarInt: 1 = Status, 2 = Login, 3 = Transfer).
The server compares protocol version and disconnects mismatches with a
version message. Both sides then switch state machine to the requested one.

### Status ping (server-list probe — not needed to join)

Handshake with next-state 1 → Status Request (empty) → Status Response (a JSON
status object: version name+protocol, player count/list, description text,
optional favicon) → optional Ping Request carrying an int64 payload → Pong
Response echoing it → close. **MVP value:** it is the cheapest possible
end-to-end test of framing + the Rust TCP client against a real vanilla
server, before any login complexity. Recommend implementing it first as the
integration gate, even though spawning doesn't need it.

### Login sequence

1. **Login Start** (client→server): player name (≤16 chars). The server
   assigns/derives the UUID depending on mode (see §3).
2. **Encryption Request** (server→client, *optional* — absent on a vanilla
   offline-mode server): server-id string, server RSA public key, a random
   verify token, and (since 1.20.5) a *should-authenticate* flag.
   - If authentication is on: client computes the session-server hash
     `SHA-1(serverId ‖ sharedSecret ‖ publicKey)` (interpreted as a signed
     digest hex string) and registers it via the Mojang session server
     (§3). The server independently calls `hasJoined` to verify.
   - Client generates a random 16-byte shared secret, RSA-encrypts the secret
     and the verify token with the server public key, returns both in
     **Encryption Response**. Both sides then enable **AES-128 CFB8** (one
     cipher per direction), key = IV = shared secret. From this instant every
     byte on the wire is encrypted — including frame lengths. This step is
     identical for online and offline-*encrypted* servers; only the
     session-server call differs (§3).
   - If the server sends no Encryption Request at all, encryption is never
     enabled (vanilla offline mode).
3. **Set Compression** (server→client, optional but sent before Login Success
   whenever compression is on): a threshold VarInt (vanilla default 256).
   From the *next* packet onward framing gains the data-length field:
   if the uncompressed (packet-ID + payload) size is ≥ threshold, the packet
   is zlib-compressed and data-length = uncompressed size; if smaller,
   data-length = 0 and the packet goes raw. A negative threshold disables
   compression again. Chunk packets are large, so in practice the client must
   inflate from Login Success onward. Implement a decompression size cap
   (8 MiB) as a zip-bomb guard.
4. **Login Success** (server→client): the player's profile (UUID, name, skin
   properties). This packet *also* switches the connection to the next state
   once acknowledged.
5. **Login Acknowledged** (client→server): empty packet; both sides switch to
   **Configuration**.

### Configuration phase (the registry handover)

Purpose: before Play, the server tells the client everything data-driven it
must know — which registries exist, in which order, what tags group them, and
whether a resource pack is required. In order:

- Client may send its brand as a plugin message and its **Client Information**
  (locale, view distance, chat visibility/colors, rendered skin parts, main
  hand — behavioral concepts only). Vanilla tolerates absence but expects the
  brand optionally; sending Client Information is cheap and avoids defaults
  puzzles later.
- Optional server brand plugin message; **Feature Flags** (list of enabled
  feature-flag identifiers).
- **Known Packs negotiation:** server lists the data packs it has; client
  replies with the subset it can supply itself. Vanilla only understands the
  built-in `minecraft:core` pack. *Key MVP simplification:* reply with an
  **empty** known-packs list (claim we know nothing). The vanilla server then
  sends registry entries with full inline NBT data instead of bare names —
  more bytes, but it frees our client from needing bundled copies of Mojang's
  registry data. (The server waits for this reply before proceeding, so it
  cannot be skipped.)
- **Registry Data** (repeated, one per synchronized registry — dimension
  types, biomes, damage types, chat types, paintings, wolf/cat/etc. variants,
  enchantments, trim materials/patterns, jukebox songs, instruments,
  trial-spawner configs, timelines, dialogs…): registry identifier, then an
  ordered list of entries (entry identifier + optional NBT data; NBT omitted
  only when covered by negotiated known packs). **Entry order defines the
  numeric registry IDs** every later packet uses (e.g. biome IDs inside chunk
  data and the dimension index in Join Game).
- **Update Tags:** per-registry tag name → list of entry IDs. (Tag data is
  also pushed again in Play; store it, use later.)
- Optional **Add/Remove Resource Pack** (belongs to the shared
  configuration+play packet set): URL, hash, required-flag, optional prompt.
  Client answers with a Resource Pack Response status. MVP behavior: decline
  (and only proceed if not required — a required pack is the server's policy
  decision, not ours to override).
- **Finish Configuration** (server→client) → **Acknowledge Finish
  Configuration** (client→server) → both switch to **Play**. Servers may
  re-enter Configuration mid-session later; defer that.

### Play state essentials

- **Join Game** (Login, play): assigns our entity ID, game mode, the dimension
  registry *index* into the synced `dimension_type` list, view/simulation
  distances, a max-players figure, and misc flags (hardcore, reduced debug,
  portal cooldown…). Store entity ID + dimension index/name + distances.
- **Synchronize Player Position** (formerly "player position and look"): the
  server's authoritative correction — absolute or per-axis-relative XYZ +
  yaw/pitch (relative flags per component possible), plus a teleport ID.
  Client contract: reply **Confirm Teleportation** with that ID immediately,
  adopt the position/rotation, and thereafter report movement back with
  **Set Player Position / Position+Rotation / Rotation** packets (position,
  look, on-ground flag) as the local player moves. The server simulates and
  can re-teleport at any time; our local physics must treat its word as final.
  (Recent versions also have a per-tick Client Tick End packet; include it
  once the play loop ticks — verify against 774 handler expectations when
  implementing.)
- **Game Event "start waiting for chunks"** must arrive before the client is
  allowed to leave the loading screen (together with at least one chunk
  containing the player, or an out-of-world-height spawn, etc.).
- **Chunk sending:** `Set Center Chunk`, then **Chunk Data and Update Light**
  per chunk in range (modern servers wrap these in Chunk Batch start/finish;
  the client answers Chunk Batch Received with the count). Each chunk packet
  carries: chunk X/Z; **heightmaps** (array of {type, packed longs} — one
  entry per column, bits-per-entry = ⌈log₂(worldHeight+1)⌉ — the client may
  skip storing them initially but must *parse past* them); the **chunk data
  byte array** — a sequence of 16×16×16 sections (count = dimension height ÷
  16, derived from the synced dimension type), each section being:
  block-count (short), a **block paletted container**, a biome paletted
  container; then **block entities** (packed x/z byte, y, type registry ID,
  NBT payload without coordinates); then **light data** (sky/block light
  masks + empty-masks + nibble arrays — parse to skip; rendering can start
  flat-lit).
  
  **Paletted containers** are the heart of chunk decode:
  - Bits-per-entry (BPE) VarInt selects the format: **0 = single-valued** (one
    VarInt value fills all 4096 blocks, no data array); **indirect** (blocks
    BPE 4–8, biomes 1–3: palette-length VarInt, that many palette VarInts,
    then 4096 indices bit-packed into longs at BPE bits each — entries never
    straddle a long, leftover bits in each long are padding); **direct**
    (blocks BPE 15, biomes BPE 7: no palette, indices are the values
    themselves). Block palette values — indirect or direct — are **global
    block-state IDs of the pinned protocol version** (§4). Block order inside
    a section is x-fastest, then z, then y.
- **Chunk updates/unload:** Block Update (single block), Update Section
  Blocks (batched per section), Block Entity Data, Chunk Biomes (biome-only
  refresh), **Unload Chunk** (drop from the world map).
- **Entities:** Spawn Entity (entity ID, UUID, type registry ID, XYZ, angles,
  spawn-data, velocity), relative move packets (Update Entity Position —
  deltas in 1/4096-block fixed point; Position+Rotation; Rotation; head
  rotation), Teleport Entity, Entity Velocity, Remove Entities, Entity
  Animation (arm swing etc.), hurt animation, metadata. MVP subset:
  spawn/move/rotation/velocity/remove; treat animation/metadata as
  log-and-drop initially (framing already delimits them).
- **Keep Alive:** in both Configuration and Play, the server sends a random
  int64 ID every ~1–15 s and expects the identical value echoed back in the
  serverbound Keep Alive; if the client goes ~20 s without one after entering
  Play it disconnects itself as timed out, and the server reciprocally drops
  silent clients. This is a hard liveness contract, not a courtesy: echo
  immediately, on its own task, and surface disconnects when it lapses.
- **Disconnect** (exists in login, configuration/play sets): a text-component
  reason; display it and close. Handle in every state.

### Minimum viable subset to spawn in a vanilla world (offline local server)

| phase | must implement | can defer |
|---|---|---|
| framing | VarInt codec, length-prefixed frames over a byte stream, TCP_NODELAY | — |
| handshake | protocol 774, host, port, next-state=2 | transfer state (3) |
| status | (not needed to join; implement as smoke test) | favicon rendering |
| login | Login Start; handle *absent* Encryption Request (offline) | RSA/AES path for §3 step 2 |
| compression | honor Set Compression threshold; inflate ≥threshold packets | sending compressed packets (rarely needed early) |
| login→config | Login Acknowledged | login plugin requests (proxy-only) |
| config | Known Packs reply (empty), Client Information, store Registry Data + Update Tags, Resource-Pack-Response(declined), ack Finish | brand, feature-flag effects, dialogs, cookies |
| play entry | Join Game store; Synchronize Player Position + Confirm Teleportation; Game Event 13 gate | difficulties/abilities/recipes packets (drop) |
| chunks | Chunk Data decode (paletted containers, heightmap skip, block-entity skip/store-raw, light skip), chunk batch ack, Unload Chunk, Block Update | heightmaps, lighting compute, block-entity rendering |
| player loop | position/rotation reporting each tick on change; keep-alive echo | inputs, vehicle, abilities |
| entities | spawn/move/remove for sanity | metadata, animation, equipment |

---

## 3. Authentication decision tree — and what it does to scope

The client decides **solely from what the server sends in Login**, never from
the server's name/address:

```
Login Start ──► Encryption Request received?
├─ NO  ──► Vanilla offline-mode server (online-mode=false)
│          No encryption, no auth, identity = name only.        [MVP path A]
└─ YES ──► Encryption Request.should_authenticate?
   ├─ FALSE ──► Offline-mode WITH encryption (protocol-capable since 1.20.5;
   │            vanilla server.properties cannot select this today)
   │            RSA/AES exchange, NO session-server call.       [MVP path B]
   └─ TRUE ──► Online-mode server
               Client MUST first hold a Minecraft access token for a licensed
               account, register the SHA-1 serverId hash with the session
               server; server verifies via hasJoined.           [separate slice]
```

**Offline path A** (no Encryption Request): connect to a local vanilla server
with `online-mode=false`, send any name, receive Login Success. This is the
test environment that unblocks the entire FINAL slice — no accounts, no
crypto, no network beyond the game socket.

**Offline-encrypted path B**: identical RSA→AES-CFB8 key exchange, but the
client skips the session-server registration and the server skips `hasJoined`.
Worth building together with crypto because the code path is shared; only
the auth *provider* differs.

**Online path** (should-authenticate = true): the client needs a valid
Minecraft access token, obtained via the Microsoft identity chain:

1. Microsoft OAuth 2.0 (Entra ID app, `tenant=consumers`, scope includes
   `XboxLive.signin`) → Microsoft access token (+ refresh token).
2. Xbox Live `user/authenticate` (RPS ticket `d=<MS token>`) → XBL token +
   user hash.
3. XSTS `authorize` for relying party `rp://api.minecraftservices.com/` →
   XSTS token.
4. Minecraft services `login_with_xbox` (XBL3.0 `x=<uhs>;<xsts>` header) →
   Minecraft access token + profile (this call also enforces game ownership).

   Then, per join: compute the serverId hash from the Encryption Request,
   `POST sessionserver.mojang.com/session/minecraft/join` with the access
   token and selected profile, then send Encryption Response. Failure modes
   to design around: no/expired token (refresh-token rotation; only the
   *last* join registration per player counts, so overlapping sessions
   invalidate each other), XBL multiplayer-disabled accounts (403),
   suspended accounts, and Entra apps created after May 2023 needing manual
   approval before `api.minecraftservices.com` will accept their tokens.

**Scope implication:** online auth is a *separate slice*, not a spawn
blocker. It drags in browser-based OAuth (loopback redirect or device flow),
secure refresh-token storage, an HTTPS stack for three external services,
and app-registration/approval overhead. Design seam now, implement later:
an `AuthProvider` trait consulted before Login Start that yields
`Option<(profile, access_token)>`; the crypto module takes the token only
to perform the session-join call and is otherwise auth-agnostic. The UI
must be able to say "this server requires online-mode authentication" rather
than faking it.

---

## 4. Registry-driven design: killing the fixed `Block` enum IDs

**Where we are today** (from the skeleton source): `Block` is a 13-variant
enum whose declaration order *is* the ID space (0–12, stored as `u8` per cell
in `Chunk::data`, `CHUNK_Y = 64`, flat index `(y·16+z)·16+x`), with
`canonical_name()` already mapping our variants to `minecraft:` names
(`grass_block`, `oak_planks`, …). The mesher consumes `Block` directly.

**Why that cannot survive protocol play:** chunk palettes speak in **global
block-state IDs of the pinned protocol version** — thousands of states
(default + property variants of ~1,000+ blocks), assigned by vanilla's
built-in registries in code. Unlike biomes/dimension-types/damage-types,
the block-state registry is **not** in the Configuration sync: both sides
derive it from the shared protocol version. And per §1, the client jar ships
no JSON table of those IDs (blockstates assets give names, not state IDs).
So the 774 block-state table (state-ID → block name + properties) has to
become a **static, version-pinned data asset of our own** — generated once
per target version from public data (data-generator reports / community
protocol datasets), committed as a compact table, and treated exactly like
protocol 774 packet layouts: frozen with the version pin.

**Migration seam (roadmap, no code yet):**

1. **Sectioned chunk storage.** Replace the flat `Vec<u8>` 64-high chunk with
   a list of 16×16×16 sections keyed by dimension `min_y` (overworld:
   `min_y=-64`, height 384 → 24 sections; our current 0..64 world would clip
   both terrain above y=64 and everything below 0, including typical spawn
   heights). Store raw state IDs as `u32` (or `u16` if the table confirms
   <65,536 states — keep `u32` for headroom against modded/proxied servers).
   World Y = `min_y + section·16 + local_y`; block order inside a section
   matches the wire order (§2), so decode is a straight unpack per section.
2. **Block-state table lookup.** `state_id → BlockStateInfo { name,
   properties }` for protocol 774, loaded at startup (embedded). This is the
   *only* place global IDs are interpreted.
3. **Classifier → existing `Block`.** Map `name` (+ later, relevant
   properties like `axis`, `facing`, `half`, `waterlogged`) onto our current
   13 render kinds via the existing canonical names (`minecraft:grass_block`
   → `Block::Grass`, `minecraft:oak_log` → `Block::Log`, …). Properties
   initially collapse to defaults — our log tile already keys off face, so
   axis is a later mesher refinement, not a blocker. Keep a per-chunk
   unknown-state counter/log for diagnostics.
4. **Unknown fallback — visible, not air.** States whose name we don't
   classify (and any ID beyond our table) should render as a dedicated
   "unknown" material: solid, opaque, unmistakable placeholder tile
   (e.g. checker/magenta test texture). Mapping unknowns to `Air` would
   silently excavate terrain and make debugging miserable; only
   `minecraft:air` / `cave_air` / `void_air` become `Air`.
5. **Mesher seam.** Change the mesher's input from `&Chunk` of `u8`s to a
   `ChunkView`/`FnMut`-style accessor `get_block(world_x, world_y, world_z)
   -> Block` fed by (2)+(3), so sectioned network chunks and local generated
   chunks (offline mode) both flow through the same classification. Local/
   single-player generation keeps writing our classic enum IDs internally
   by reverse-mapping through the table's default-state entries.
6. **Synced registries get their own store.** `RegistryData` → ordered
   `Vec<(name, Option<raw NBT>)>` per registry ID; numeric ID = index.
   The client needs, at minimum: `dimension_type` entries parsed far enough to
   extract `min_y`/`height` (a small NBT reader for the handful of integer
   fields — full NBT decoding for every registry is *not* required for spawn,
   thanks to the empty-known-packs strategy in §2 which still only obliges us
   to *store* the bytes), biome names (for palette values; can start as
   name-only), and Update Tags stored for later logic. Dimension index in
   Join Game resolves through this store.

---

## 5. Target-version strategy: pin one version (recommend 1.21.11 / 774)

**Recommendation: build the FINAL slice against protocol 774
(Minecraft 1.21.11), and treat everything else as stretch compatibility.**

| criterion | 1.21.11 / 774 (local jar) | older widely-hosted lines (e.g. 1.21.4 / 769, 1.20.1 / 763) |
|---|---|---|
| Reference artifacts on this machine | ✔ exact jar + `version.json` inventoried here; assets/data match the wire version | ✘ would need separate jars/server jars; our inventory above would not apply |
| Vanilla local test server | ✔ 1.21.11 server available for `online-mode=false` testing | ✔ also available |
| Public server pool | Smaller — 774 is recent; many networks lag a version | Larger — 1.20.1/1.21.x Paper fleets are everywhere |
| Protocol complexity | Configuration phase, chunk batches, offline-encryption capability all present — the modern shape | 1.20.1 predates Configuration (added 1.20.2) and chunk batches — simpler login, but a dead-end shape we'd have to unlearn |
| Docs drift risk | Wiki "current" pages now describe 26.3 / protocol 777 — architecture carries over, but **packet IDs and some fields differ from 774**; must freeze 774 specifics from wiki history / Protocol History rather than live pages | Same problem, plus older revisions |
| Forward path | 774 is the last 1.x.y protocol; 26.1+ (775+) continues the same numbering — a future re-pin is one table+layout refresh | Each older pin is a bigger jump later |

**ViaVersion widens the 774 pool without widening our implementation.**
ViaVersion (server plugin/proxy) translates protocols between clients and
servers on either side: a 774 client can join older servers (e.g. a 1.20.1
Paper server running ViaVersion) and servers can admit mismatched clients —
with the caveat that block/item states get approximated/downgraded in
translation and plugin-heavy lobbies may misbehave. Strategy: implement
**only 774 natively**. Accept ViaVersion-fronted servers opportunistically
(our unknown-state fallback in §4 already absorbs translation artifacts);
test against one if time permits; do not implement multi-version support
ourselves.

Gate discipline: the primary acceptance target is a **vanilla 1.21.11
dedicated server, `online-mode=false`, on localhost**, client logging in,
receiving configuration registries, joining, rendering received chunks, and
staying connected (keep-alive + position reporting). Everything else is bonus.

---

## 6. Module breakdown for the future protocol slice (roadmap)

Dependency order is roughly top→bottom; each module lists its gate.

1. **`codec`** — VarInt/VarLong, big-endian primitives, String, UUID,
   Position, Angle, prefixed arrays/bitsets; minimal NBT *reader* (enough to
   pull integers out of `dimension_type` entries) + opaque-byte passthrough
   for registry/block-entity NBT. *Gate:* unit vectors (known VarInt byte
   patterns incl. negatives; paletted-container examples from the wiki chunk
   format page).
2. **`framing`** — TCP connect, `TCP_NODELAY`, split read/write halves,
   stream reader that reassembles length-prefixed frames across arbitrary
   read boundaries, state-tagged packet dispatch (Handshaking/Status/Login/
   Configuration/Play). *Gate:* Status ping against a real local vanilla
   server (§2) — proves framing before login exists.
3. **`compression`** — threshold state machine toggled by Set Compression,
   zlib inflate/deflate, 8 MiB cap, data-length==0 fast path. Depends on
   `framing`. *Gate:* compressed/uncompressed round-trips at threshold
   boundaries (255/256/257-byte packets at default threshold).
4. **`crypto`** — RSA encrypt (shared secret + verify token), SHA-1 serverId
   hash (signed hex), AES-128-CFB8 stream wrapper spliced between TCP and
   framing. Depends on `framing`. *Gate:* known-answer tests from the wiki
   encryption page; offline-encrypted login against a server that sends
   Encryption Request with should-authenticate=false (path B, §3).
5. **`auth`** — `AuthProvider` trait; `Offline` provider (MVP) and, later,
   `Online` provider (MS OAuth → Xbox Live → XSTS → Minecraft token → session
   join, §3). Depends on `crypto` concepts + an HTTPS client. *Gate (MVP):*
   offline login; online provider gated on token handling only.
6. **`session`** — the state machine: Handshake → Login (Start, optional
   encryption via `auth`+`crypto`, compression via `compression`) → Login
   Acknowledged → Configuration (Client Information, brand, Known Packs
   empty reply, resource-pack decline, Finish ack) → Play. Handles
   Disconnect in every state. Depends on 1–5. *Gate:* reach Play on local
   vanilla 1.21.11 offline server and print Join Game facts.
7. **`registries`** — synchronized-registry store (ordered names + raw NBT),
   tag store, `dimension_type` (min_y/height) extraction; static
   **774 block-state table** + classifier to our `Block` kinds with unknown
   fallback (§4). Depends on `codec` NBT reader. *Gate:* table covers every
   state ID in a captured offline chunk set with zero unknowns outside known
   modded content.
8. **`chunk`** — paletted-container decoder (single/indirect/direct for
   blocks and biomes), section assembly into the sectioned world store,
   heightmap/light parsing (skip-with-storage optional), block-entity
   capture (raw), Chunk Batch ack, Unload/Block Update/Section Blocks
   application. Depends on 1–3, 6, 7. *Gate:* decode a vanilla chunk and
   verify block counts/hashes vs. known terrain (e.g. spawn area screenshot
   or column fingerprints).
9. **`play`** — movement reporting + teleport confirm, keep-alive echo task,
   entity store (spawn/move/velocity/remove), Game Event 13 spawn gate,
   Player Loaded. Depends on 6, 8. *Gate:* 60 s idle soak on the local
   server with zero keep-alive timeouts, walk-and-turn movement accepted.
10. **integration seam** — network task emits world events
    (chunk loaded/unloaded, block updates, entity deltas) over a channel;
    main loop applies them to `World`, marks mesher dirty sets, and steers
    the existing player controller from Synchronize Player Position. No
    renderer changes required beyond the §4 mesher accessor.

Suggested build order: 1 → 2 (+status gate) → 3 → 6-offline-subset (path A:
no crypto/auth yet) → 7+8 (first rendered vanilla chunk) → 9 → 4+5-pathB →
5-online (separate slice).

### Open questions to resolve at implementation time

- Exact 774 packet layouts/IDs: freeze from the wiki's Protocol History and
  the 1.21.11-era revisions of the Packets page (live pages now document 777).
- Block-state table provenance: generate our own 774 table from public
  datasets/data-generator output — a project/legal decision, not a copy of
  jar contents.
- Does vanilla 774 fully honor an empty Known Packs reply and send inline
  NBT registry data (expected yes per §2)? Verify in the first Configuration
  integration test.
- Chunk Batch Received cadence and Client Tick End expectations on 774 —
  confirm against a live server's tolerance (log-and-observe).
- Proxy forwarding (Velocity/BungeeCord login-plugin requests) — explicitly
  out of scope for the FINAL slice; direct server connections only.

---

## Sources (public documentation, paraphrased above)

- Java Edition protocol — https://minecraft.wiki/w/Java_Edition_protocol
- Java Edition protocol/Packets — https://minecraft.wiki/w/Java_Edition_protocol/Packets
- Java Edition protocol/FAQ (login sequence, status ping, spawn gating, keep-alive cadence) — https://minecraft.wiki/w/Java_Edition_protocol/FAQ
- Java Edition protocol/Encryption (AES-CFB8 exchange, session-server auth) — https://minecraft.wiki/w/Java_Edition_protocol/Encryption
- Java Edition protocol/Chunk format (paletted containers, heightmaps) — https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format
- Java Edition protocol/Registries (synchronized registries, known-packs negotiation) — https://minecraft.wiki/w/Java_Edition_protocol/Registries
- Java Edition protocol/Data types (VarInt/VarLong, framing types) — https://minecraft.wiki/w/Java_Edition_protocol/Data_types
- Microsoft authentication (MS → Xbox Live → XSTS → Minecraft token chain) — https://minecraft.wiki/w/Microsoft_authentication
- Java Edition 1.21.11 (protocol 774, data version 4671) — https://minecraft.wiki/w/Java_Edition_1.21.11
- Protocol version / Protocol History (774 sitting between 773 and 775) — https://minecraft.wiki/w/Protocol_version , https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Protocol_History

Jar facts are from local in-memory inspection of
`C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar`
(`version.json`, `META-INF/MANIFEST.MF`, entry-name counts only).
