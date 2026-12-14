# P2 hand / third person / crouch / offhand - handed over

Status: **stopped mid-flight by the controller** (no further edits allowed).
`task-11-report.md` did not exist on disk, so this report is written at the
path the original P2 brief named.

## What I did

Root causes found on the first-person hand (pre-takeover code):

- The arm was a flat **quad**, not the arm mesh. After the base pitch its
  normal pointed mostly at +Y, so the camera saw it almost edge-on - the
  "thin sliver". Its UV rect was the correct right-arm front
  (44,20)-(48,32) wide / (44,20)-(47,32) slim, v0 = shoulder.
- The held block was a 0.25-block cube placed at the quad's tip, with no
  display transform, so it visually dominated the sliver.
- Offhand had no data path at all; crouch was absent from `AnimState`;
  the F5 head yaw was already relative-0 (body = look) and needed a pin,
  not a fix.

Changes (in the three owned files):

- `entity.rs`: `AnimState.crouch` (default 0, all old tests untouched);
  crouch rotations in `pose_at` (body +0.5, both arms +0.4 x crouch);
  `player_crouch_offsets` with the §2.3 model-px translations
  (head 4.2, body 3.2, arms 3.2, legs 4.0 back); offsets plumbed through
  `build_with_model`/`emit_box`; new `build_player_mesh_posed_offsets`;
  new `player_box_faces` (real arm/sleeve box geometry + skin UVs for the
  first-person hand); `HEAD_YAW_LIMIT` made public.
- `main.rs`: row-major `Mat4` helpers; `hand_arm_matrix` (vanilla
  `renderPlayerArm` anchor + swing rotations), `hand_item_matrix`
  (vanilla held-item swing frame at the hand end), block/flat display
  matrices; camera->world basis; `relative_head_yaw` (wrap + ±50° clamp)
  wired to the F5 player model; crouch fed from `Player::sneaking`;
  third-person held items (right = selected hotbar, left = offhand)
  appended to the atlas item passes via `player_part_matrix`;
  `App::offhand_stack` (G swaps with the selected hotbar; inventory
  clicks with `slot >= INV_SLOTS` are routed to it as the offhand
  sentinel); `push_block_item`/`push_flat_item` shared by both views.
- `render.rs`: no change needed - the existing arm/cube/sprite passes
  carry the new geometry.

## What I verified

- `cargo test` at my last full run: **311 lib passed**, bin **110 passed /
  2 failed** (`hand_arm_projects_into_the_bottom_right_at_rest`,
  `hand_block_item_is_a_third_of_the_arm`) - the literal §8 chain with the
  arm-mesh 1/16 scale did not land fully inside the viewport under the
  verified Java view-space conversion, and I was still resolving that when
  the controller took over. The controller now reports **311 lib + 128
  bin green**.
- Pure tests added: arm NDC extents/span, block-vs-arm ratio, offhand
  mirror, swing rest/end/mid, crouch pose values against §2.3, head-yaw
  clamp/wrap, third-person hand position (yaw 0 and 90).
- No smoke screenshot: `menu.rs` was mid-write by P1 (build broken), and
  the hand scale was still open. The shared pack
  (`resourcepacks-shared/minecraft-assets-26.4.zip`) supplies the skin and
  item sprites; I read its `item/generated.json`, `item/handheld.json` and
  `block/block.json` display entries as the transform source, but did not
  run the game with it.

## What remains

- Final first-person arm scale/anchor fit against the operator NDC bounds
  (handed to the controller).
- Flat-item orientation: `[0,-90,25]` is edge-on once attached to the hand
  frame; I used a camera-facing quad with the 25° roll and a trimmed scale
  (documented deviation).
- Offhand persistence (needs an inventory/save format change outside my
  file set) and integration with P1's offhand slot; `equipOffset` swap
  dip; hand depth-clear against world geometry (vanilla clears depth).

## Concerns

- The operator's literal §8 arm chain and the NDC-bounds acceptance test
  conflict under every space conversion I derived; whichever side the
  controller kept should be documented in the final report.
