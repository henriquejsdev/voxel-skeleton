# Vanilla animation parameters + first-person held-item transforms (1.21.11)

Task 1 of game v0.11. Implementation-ready runtime-animation tables for the clean-room Rust clone, to be applied on the literal geometry/pivots in `.superpowers/sdd/2026-12-13-v0.10-engine-models/entity-models-report.md` (its §10 gap 4 is what this report closes).

## Sources and method

| Source | What was taken from it |
|---|---|
| Local jar `C:\Users\atale\AppData\Roaming\.minecraft\versions\1.21.11\1.21.11.jar` (31,152,600 bytes) [jar-constants] | All bytecode constants/formulas below, plus the asset JSON display transforms in §8 (same jar) |
| Official Mojang mappings for that jar (`client-1.21.11.txt`, local copy in `%LOCALAPPDATA%\Temp\opencode\`) | Obfuscated→named classes/methods/fields; render-state field names (`walkAnimationPos=ax`, `xRot=av`, `yRot=au`, `ageScale=aA`, `attackTime=m`, `rightArmPose=f`, `leftArmPose=i`, …) |
| Bytecode decoded with a hand-written Python class-file walker (constant pool + `Code` attribute disassembler; no JDK/`javap` on this machine, same limitation as the v0.10 research) [jar-constants] | Instruction streams of `HumanoidModel.setupAnim/poseRightArm/poseLeftArm/setupAttackAnimation/quadraticArmUpdate`, `QuadrupedModel.setupAnim`, `SheepModel/SheepFurModel.setupAnim`, `ChickenModel.setupAnim`, `PlayerModel.setupAnim`, `LivingEntity` (`updateWalkAnimation`, `calculateEntityAnimation`, `swing`, `updateSwingTime`, `getAttackAnim`, `tickHeadTurn`, `getCurrentSwingDuration`, `tickDeath`, `animateHurt`), `WalkAnimationState`, `Sheep` (`getHeadEat*Scale`, `aiStep`, `handleEntityEvent`), `EatBlockGoal`, `Chicken.aiStep`, `LivingEntityRenderer.extractRenderState/setupRotations`, `HumanoidMobRenderer.extractHumanoidRenderState`, `ArmedEntityRenderState.extractArmedEntityRenderState`, `ChickenRenderer/SheepRenderer.extractRenderState`, `ItemInHandRenderer` (`renderArmWithItem`, `renderPlayerArm`, `applyEatTransform`, `applyItemArmTransform`, `applyItemArmAttackTransform`, `swingArm`, `applyBrushTransform`), `Ease.outQuart`, `AnimationUtils.bobModelPart`, `SpearAnimations.thirdPersonAttackHand/progress`, `SwingAnimation` (record), `ItemTransforms$Deserializer` |
| Pack zip `versions\v0.3.0-menus\profiles\default\resourcepacks\minecraft-assets-26.4.zip` — model JSONs read | [pack-texture] Corroboration of the §8 display transforms (`models/block/block.json`, `models/item/generated.json` first-person entries are byte-identical values to the jar) |
| Well-known vanilla behaviour stated from knowledge | [public] — used only where labelled (food use duration 32 ticks, entity pitch clamp ±90°, Euler order of item display rotations, baby ageScale ≈0.5) |

Tagging: **[jar-constants]** = literal in jar bytecode or jar asset JSON (or arithmetic directly on those values), **[pack-texture]** = value read from the pack zip, **[public]** = stated-from-knowledge vanilla constant, **not** re-extracted. A section-level tag covers its tables unless a cell says otherwise.

Method caveat (transparency, does not affect any number): the walker's mnemonic for the float→double conversion opcode (0x8d, feeding `Mth.cos(D)`/`Mth.sin(D)`) is mislabelled in its table; formulas below were reconstructed from operand stack types and call descriptors, and every constant is a literal `ldc`/push operand.

## Conventions [jar-constants]

- Model-space angles in the model classes are **radians**, applied to `ModelPart.xRot/yRot/zRot` (rotation about the part pivot from the v0.10 geometry report). Render-state `xRot`/`yRot` are **degrees**; models convert with `* 0.01745329238474369` (π/180, as a float literal).
- `walkAnimationPos` (render) = `WalkAnimationState.position(partialTick)`, `walkAnimationSpeed` = `WalkAnimationState.speed(partialTick)` — see §1. All limb formulas use these two blended values, **plus** the in-model factor `0.6661999821662903` on position and amplitude `1.4` (legs) / `2·0.5` (humanoid arms).
- `ageInTicks` = render-state `L` (float ticks since spawn, interpolated). `ageScale` = `aA` (adult 1.0; baby smaller [public]).
- `tickCountFloat` = `tickCount + partialTick` (continuous interpolated age used by the chicken flap lerp, §5).
- **Absolute vs delta:** every model-part rotation/pivot value below is an **absolute per-frame assignment from the geometry base pose** (the model resets each frame, then setupAnim overwrites fields) unless written as `+=`, which is a delta added on top of the current value in the same pass. Attack pivot offsets (§6) are absolute root-space assignments (≈ the geometry pivots at yaw 0), not deltas.
- **Part-name map:** this report uses the jar's camelCase (`rightArm`, `rightLeg`, `head`, `body`…); the v0.10 geometry report uses snake_case (`right_arm`, `right_leg`…). Same parts. Overlay parts (hat/jacket/sleeves/pants) are children that follow their parent boxes' transforms and have no separate animation of their own.

## 1. Shared walk-cycle engine (all species) [jar-constants]

Per-tick update (client side, in `LivingEntity.baseTick` → `calculateEntityAnimation(this instanceof FlyingAnimal)`):

```
dist = length(x - xo, includeY ? (y - yo) : 0, z - zo)        // blocks moved this tick; xo/yo/zo = previous position
                                                              // includeY = entity instanceof FlyingAnimal: true for chicken (and player-ish flying animals), false for pig/cow/sheep/walking player
if (isPassenger || !isAlive) walkAnimation.stop()             // speedOld=speed=position=0
else updateWalkAnimation(dist)
```

`updateWalkAnimation(p)`:

```
targetSpeed  = min(p * 4.0, 1.0)
positionScale = isBaby ? 3.0 : 1.0
walkAnimation.update(targetSpeed, 0.4, positionScale)          // speed lerp factor 0.4/tick
```

`WalkAnimationState.update(target, lerpFactor, scale)`:

```
speedOld = speed
speed   += (target - speed) * lerpFactor                       // 0.4 → settles in ~5 ticks
position += speed                                              // per tick, unscaled
positionScale = scale
```

Render interpolation with partial tick `pt ∈ [0,1)`:

```
walkAnimationSpeed = min( lerp(pt, speedOld, speed), 1.0 )
walkAnimationPos   = (position - speed * (1 - pt)) * positionScale
isMoving()         = speed > 0.00001
```

Consequences for the clone's `AnimState`:

- Store `pos`/`speed` exactly as above (per game tick, 20 ticks/s). At full speed (`speed=1`, adult), `position` advances **+1.0/tick**; limb phase `pos*0.6662` completes one gait cycle (2π) in **2π/0.6662 ≈ 9.43 ticks ≈ 0.47 s** (two steps/cycle).
- `positionScale` 3.0 for babies makes their legs cycle 3× faster at the same speed value (same cadence as an adult moving 3× farther per tick) [jar-constants].
- Target speed saturates at distance ≥ 0.25 blocks/tick (4.0 multiplier) [jar-constants]; normal walk ≈0.1–0.13 blocks/tick gives target ≈0.4–0.55 for bipeds/quadrupeds, sprint ≈0.28 gives ≈1.0 clamp [public speeds, jar multiplier].

## 2. Player (HumanoidModel; wide and slim identical) [jar-constants]

`PlayerModel.setupAnim` only toggles overlay-part visibility and calls `HumanoidModel.setupAnim` — **wide/slim share every animation number below** [jar-constants]. `speedValue` (render-state `ac`) defaults to 1.0; only while fall-flying (elytra) is it `max(1, (velocityLengthSqr/0.2)³)` (`HumanoidMobRenderer.extractHumanoidRenderState`) [jar-constants]; it divides all four limb formulas.

### 2.1 Limbs, head, body — normal walk

Slots: `P = walkAnimationPos`, `S = walkAnimationSpeed`.

| Part | Formula (xRot unless noted) | Phase |
|---|---|---|
| `rightArm` | `cos(P*0.6662 + π) * 2 * S * 0.5 / speedValue` = `cos(P*0.6662+π) * S / speedValue` | antiphase to right leg |
| `leftArm` | `cos(P*0.6662) * S / speedValue` | antiphase to left leg |
| `rightLeg` | `cos(P*0.6662) * 1.4 * S / speedValue` | phase 0 |
| `leftLeg` | `cos(P*0.6662 + π) * 1.4 * S / speedValue` | phase π |
| `rightLeg.yRot` | `+0.005` (constant, rad) | — |
| `leftLeg.yRot` | `-0.005` | — |
| `rightLeg.zRot` | `+0.005` | — |
| `leftLeg.zRot` | `-0.005` | — |
| `head.xRot` | `renderXRotDeg * π/180`; if fall-flying: `= -0.7853982` (−π/4, hard set); else if `swimAmount>0`: `rotLerpRad(swimAmount, xRot, -π/4)` | — |
| `head.yRot` | `renderYRotDeg * π/180` (relative yaw, see §2.2) | — |
| `body` | **no walk bob/pitch in setupAnim** — body.rotation stays 0 except attack (§6) and crouch (§2.3). Vertical bob exists only as arm swing-bob: `bobModelPart(arm, ageInTicks, ±1)` unless that arm's pose is SPYGLASS: `zRot += amp*(cos(age*0.09)*0.05 + 0.05)`, `xRot += amp*0.05*sin(age*0.067)` (right amp +1, left amp −1) [jar-constants: `AnimationUtils.bobModelPart`] | — |

Amplitudes at `S=1, speedValue=1`: legs ±1.4 rad (±80.2°), arms ±1.0 rad (±57.3°) [jar-constants arithmetic].

### 2.2 Head look clamps (entity level) [jar-constants]

`LivingEntity.tickHeadTurn(headYawDeg)` runs per tick:

```
bodyYaw += wrapDegrees(headYaw - bodyYaw) * 0.3
rel = wrapDegrees(headYaw - bodyYaw)
if (|rel| > maxHead) bodyYaw += rel - sign(rel) * maxHead    // drags body after head
```

`maxHead`: **50°** (`LivingEntity.getMaxHeadRotationRelativeToBody`), **15° for Player while blocking** (`Player` override: `isBlocking() ? 15.0 : super`) [jar-constants]. Render `yRot = wrapDegrees(interpolatedHeadYaw − bodyRot)` (via `solveBodyRot`), `xRot` = interpolated entity pitch (itself clamped ±90° by the entity setters [public]). Net effect for the clone: head yaw relative to body saturates at ±50° (±15° blocking), pitch follows look pitch 1:1.

### 2.3 Crouch / passenger / swim poses [jar-constants]

Crouch (`isCrouching`): `body.xRot = 0.5` (set); both arms `xRot += 0.4`; both legs `z += 4.0` (model px, backward); `head.y += 4.2`; `body.y += 3.2`; both arms `y += 3.2`.

Passenger (`isPassenger`, overrides walk legs entirely): both arms `xRot += -0.6283185` (−36°); `rightLeg.xRot = -1.4137167` (−81°), `rightLeg.yRot = +0.3141593` (18°), `rightLeg.zRot = +0.0785398` (4.5°); `leftLeg` same xRot, yRot/zRot negated.

Swim (`swimAmount ∈ (0,1]`, smoothed; phase `t = walkAnimationPos mod 26.0`): both arms rot-lerped toward a stroke cycle —

| Phase t | Arm target (xRot / yRot / zRot-left / zRot-right) |
|---|---|
| `t < 14` | `0 / π / π + 1.8707964 * quad(t) / quad(14) / π - 1.8707964 * quad(t) / quad(14)`, `quad(x) = x² − 65x` (`quadraticArmUpdate`) |
| `14 ≤ t < 22`, `u=(t−14)/8` | `(π/2)·u / π / 5.0123892 − 1.8707964·u / 1.2707963 + 1.8707964·u` |
| `22 ≤ t < 26`, `u=(t−22)/4` | `π/2 − (π/2)·u / π / π / π` |

Legs while swimming: `xRot = lerp(swimAmount, xRot, 0.3 * cos(P*0.33333334*π [+ π for leftLeg]))` [jar-constants]. Attack arm and SPEAR pose arms are exempted from the swim arm blend (their swim factor is forced 0) [jar-constants].

### 2.4 Arm poses (held-item/use poses, third person) [jar-constants]

`poseRightArm`/`poseLeftArm` switch on the arm's `ArmPose` (ordinals: EMPTY 0, ITEM 1, BLOCK 2, BOW_AND_ARROW 3, THROW_TRIDENT 4, CROSSBOW_CHARGE 5, CROSSBOW_HOLD 6, SPYGLASS 7, TOOT_HORN 8, BRUSH 9, SPEAR 10). Enum flags `(twoHanded, affectsOffhandPose)`: EMPTY (0,0), ITEM (0,0), BLOCK (0,0), BOW_AND_ARROW (1,1), THROW_TRIDENT (0,1), CROSSBOW_CHARGE (1,1), CROSSBOW_HOLD (1,1), SPYGLASS (0,0), TOOT_HORN (0,0), BRUSH (0,0), SPEAR (0,1) [jar-constants: `ArmPose.<clinit>`].

Right-arm cases (left arm is the mirror implementation; differences noted):

| Pose | Effect on that arm |
|---|---|
| EMPTY | `yRot = 0` |
| ITEM (holding/eating/drinking item) | `xRot = xRot*0.5 − 0.3141593` (−18°), `yRot = 0` |
| BLOCK (shield) | `poseBlockingArm(arm, isRight)`: `xRot = xRot*0.5 − 0.9424779 + clamp(head.xRot, −1.3962634, 0.4363323)`; `yRot += (isRight ? −30° : +30°)·π/180 + clamp(head.yRot, −0.5235988, +0.5235988)` |
| BOW_AND_ARROW | Both arms: `xRot += −π/2 + head.xRot`; right `yRot += −0.1 + head.yRot`, left `yRot += +0.1 + head.yRot + 0.4` (left call: right-arm term becomes `0.1 + head.yRot + 0.4` mirrored — see §10 note) |
| THROW_TRIDENT | `xRot = xRot*0.5 − π`, `yRot = 0` |
| CROSSBOW_CHARGE / _HOLD | Delegated to `AnimationUtils.animateCrossbowCharge/Hold` (not extracted in detail — §10) |
| SPYGLASS | `xRot = clamp(head.xRot − 1.9198622 − (crouching ? 0.2617994 : 0), −2.4, 3.3)`; `yRot = head.yRot ∓ 0.2617994` (right −, left +) |
| TOOT_HORN | `xRot = clamp(head.xRot, −1.2, 1.2) − 1.4835298`; `yRot = head.yRot ∓ 0.5235988` |
| BRUSH | `xRot = xRot*0.5 − 0.6283185` (−36°), `yRot = 0` |
| SPEAR (use) | `SpearAnimations.thirdPersonHandUse`: `yRot += −0.1·sign + head.yRot`… (detail §10; arm raised ≈ `xRot += −π/2 + head.xRot` family) |

Dispatch rule in `setupAnim`: while using an item, the *using* arm gets its pose, and the other arm gets its pose only if the using pose's `affectsOffhandPose` is false; while not using, a two-handed pose on the main arm suppresses the opposite arm's pose unless `affectsOffhandPose` [jar-constants].

## 3. Quadrupeds — pig, cow, sheep (base) [jar-constants]

`PigModel` and `CowModel` have **no `setupAnim` override** — all three use `QuadrupedModel.setupAnim(LivingEntityRenderState)` [jar-constants: method lists]. Sheep adds the graze override of §4 on top.

| Part | Formula |
|---|---|
| `head.xRot` | `renderXRotDeg * π/180` (no extra clamp in the model; entity pitch ≤90° [public]) |
| `head.yRot` | `renderYRotDeg * π/180` (relative yaw, clamped ±50° at entity level per §2.2 — `getMaxHeadRotationRelativeToBody` is not overridden by pig/cow/sheep [jar-constants: only `Player` overrides it]) |
| `right_hind_leg.xRot` | `cos(P*0.6662) * 1.4 * S` |
| `left_hind_leg.xRot` | `cos(P*0.6662 + π) * 1.4 * S` |
| `right_front_leg.xRot` | `cos(P*0.6662 + π) * 1.4 * S` |
| `left_front_leg.xRot` | `cos(P*0.6662) * 1.4 * S` |

Gait = trot: diagonal pairs **right-hind + left-front** in phase, **left-hind + right-front** antiphase, amplitude ±1.4·S rad [jar-constants]. No body bob/pitch, no tail/ear animation in these classes [jar-constants: absence in `QuadrupedModel/PigModel/CowModel`].

Per-species notes: pig — none (temperate/cold/warm share the setup) [jar-constants]; cow — none (mooshroom uses cow model [public]); sheep — §4 plus model-level `ageScale` factor on the graze head drop.

## 4. Sheep graze [jar-constants]

Trigger/duration (`EatBlockGoal`, shared logic; sheep mirrors the tick client-side):

- `canUse`: random gate `nextInt(isBaby ? 50 : 1000) == 0`, then an edible block at feet (`BlockTags.EDIBLE_FOR_SHEEP`) or grass block directly below [jar-constants].
- `start`: `eatAnimationTick = 40`, broadcast entity event 10, stop navigation. `Sheep.handleEntityEvent(10)` sets client `eatAnimationTick = 40`; `Sheep.aiStep` decrements it by 1/tick (clamped ≥0) on the client [jar-constants]. **Total animation: 40 ticks = 2.0 s.**
- `tick` (server): decrements the goal's tick; at `== 4` it eats (destroys the edible block / converts grass→dirt, sheep regrows wool via `ate()`) [jar-constants].

Render scales (`Sheep.getHeadEatPositionScale(pt)`, `getHeadEatAngleScale(pt)`, `t = eatAnimationTick`):

```
positionScale(t):
  t <= 0            -> 0
  4 <= t <= 36      -> 1
  t < 4             -> (t - pt) / 4
  t > 36            -> (40 - t + pt) / 4        // 4-tick ramp (scale 1→0 as t counts 36→40)
angleScale(t):                                     // radians, directly assigned to head.xRot
  4 < t <= 36       -> 0.6283185 + 0.21991148 * sin( ((t - 4) - pt) / 32 * 28.7 )
  0 < t (outside)   -> 0.6283185
  t <= 0            -> getXRot(pt) * π/180        // idle: plain head pitch, so the override is seamless
```

`SheepModel.setupAnim` (identical code in `SheepFurModel` for the wool layer [jar-constants]):

```
head.y    += positionScale * 9.0 * ageScale       // model px, +y is down → head lowered up to 9px
head.xRot  = angleScale                           // overwrites the pitch from §3
```

Plateau pose: head pitched ≈0.6283 rad (36°) ± 0.2199 rad (12.6°) wobble, sin argument sweeping 28.7→0 rad as t counts 36→4 over the 32-tick plateau [jar-constants arithmetic]. Note the angle wobble exists only inside `4 < t ≤ 36`; the 4-tick ramps hold the constant 0.6283 pitch while positionScale ramps [jar-constants].

## 5. Chicken [jar-constants]

`ChickenModel.setupAnim(ChickenRenderState)` — there is **no head-peck/bob code in 1.21.11** (no head translation; head is §3-style pitch/yaw only) [jar-constants: full method read]. The wing flap is driven by entity state, blended per-render:

Entity per-tick (`Chicken.aiStep`):

```
oFlap = flap;  oFlapSpeed = flapSpeed
flapSpeed += (onGround ? -1.0 : 4.0) * 0.3 ;  flapSpeed = clamp(flapSpeed, 0, 1)
if (!onGround && flapping < 1) flapping = 1
flapping *= 0.9                                          // every tick
if (!onGround && velocity.y < 0) velocity = velocity.multiply(1, 0.6, 1)   // fall damping
flap += flapping * 2.0                                   // flap phase advance per tick
```

`onFlap()` (jump pulse): `nextFlap = tickCountFloat + flapSpeed/2`; `isFlapping() = tickCountFloat > nextFlap` [jar-constants]. Render blend: `flap = lerp(pt, oFlap, flap)`, `flapSpeed = lerp(pt, oFlapSpeed, flapSpeed)` [jar-constants: `ChickenRenderer.extractRenderState`].

Model:

| Part | Formula |
|---|---|
| `head.xRot` / `head.yRot` | `renderXRotDeg * π/180` / `renderYRotDeg * π/180` (same fields `av`/`au` as §2) |
| `right_leg.xRot` | `cos(P*0.6662) * 1.4 * S` |
| `left_leg.xRot` | `cos(P*0.6662 + π) * 1.4 * S` |
| `right_wing.zRot` | `(sin(flap) + 1) * flapSpeed` |
| `left_wing.zRot` | `-(sin(flap) + 1) * flapSpeed` |

Wing zRot range: 0 (gliding/ground, `flapSpeed`→0, decays 0.3/tick on ground) to 2·flapSpeed rad when airborne-climbing (`flapSpeed`→1 at +1.2/tick) [jar-constants arithmetic]. Legs swing like quadruped front legs (alternating), amplitude 1.4·S [jar-constants].

## 6. Player attack swing (arm) [jar-constants]

### 6.1 Timing (entity level)

```
swing(hand):  if (swinging && 0 <= swingTime < duration/2) return   // no restart in first half
              swingTime = -1; swinging = true; swingingArm = hand
updateSwingTime() per tick:
              duration = getCurrentSwingDuration()
              if (swinging) { swingTime++; if (swingTime >= duration) { swingTime = 0; swinging = false } }
              else swingTime = 0
              attackAnim = swingTime / (float)duration
render attackTime = getAttackAnim(pt):
              diff = attackAnim - oAttackAnim; if (diff < 0) diff += 1
              return oAttackAnim + diff * pt
```

`getCurrentSwingDuration()`: main-hand stack's `SwingAnimation.duration`; default component is `(WHACK, 6)` — **6 ticks** [jar-constants: `SwingAnimation.DEFAULT`]; Haste: `duration − (1+amplifier)`; Mining Fatigue: `duration + (1+amplifier)*2` [jar-constants]. Per-item components can override type+duration (e.g. spear STAB — duration value lives in item data, not extracted, §10) [jar-constants: component exists; public: spear uses STAB].

### 6.2 Third-person model keyframes (`HumanoidModel.setupAttackAnimation`, runs when `attackTime > 0`) [jar-constants]

Common (all swing types):

```
t = attackTime
body.yRot = sin(sqrt(t) * 2π) * 0.2 ;  if (attackArm == LEFT) body.yRot = -body.yRot
rightArm.z =  sin(body.yRot) * 5 * ageScale ;  rightArm.x = -cos(body.yRot) * 5 * ageScale   // model px pivot offsets
leftArm.z  = -sin(body.yRot) * 5 * ageScale ;  leftArm.x  =  cos(body.yRot) * 5 * ageScale
rightArm.yRot += body.yRot ; leftArm.yRot += body.yRot ; leftArm.xRot += body.yRot
```

WHACK (default):

```
e4 = Ease.outQuart(t)                                   // 1 - (1-t)^4
s  = sin(e4 * π)
u  = sin(t * π) * (0.7 - head.xRot) * 0.75
attackArmPart.xRot -= s*1.2 + u
attackArmPart.yRot += body.yRot * 2
attackArmPart.zRot += sin(t*π) * (-0.4)
```

STAB (spear): arm's body-yaw addends are first undone, then
`attackArm.xRot += (90*inOutSine(progress(t,0,0.05)) − 120*inQuad(progress(t,0.05,0.2)) + 30*inOutExpo(progress(t,0.4,1))) * π/180` (degrees), where `progress(x,a,b) = clamp(inverseLerp(x,a,b),0,1)` [jar-constants: `SpearAnimations.thirdPersonAttackHand`, narrow 0–0.05 thrust-in window]. NONE/default: no arm change beyond the common block [jar-constants].

### 6.3 First-person arm swing (`ItemInHandRenderer.swingArm` + `applyItemArmAttackTransform`) [jar-constants]

```
sign = (arm == RIGHT) ? +1 : -1
translate( sign * (-0.4 * sin(sqrt(t)*π)),  0.2 * sin(sqrt(t)*2π),  -0.2 * sin(t*π) )
rotateY( sign * (45 - 20 * sin(t²*π)) degrees )
rotateZ( sign * (-20 * sin(sqrt(t)*π)) degrees )
rotateX( -80 * sin(sqrt(t)*π) degrees )
rotateY( sign * -45 degrees )
```

Applied to the arm anchor of §8 (after `applyItemArmTransform`), only for WHACK-type swings; STAB uses `SpearAnimations.firstPersonAttack` instead (not extracted in detail, §10) [jar-constants: `renderArmWithItem` switch on swing type].

## 7. Eating / drinking [jar-constants]

Third person: the ITEM pose of §2.4 only (`xRot*0.5 − 0.3141593`) — no separate eat cycle in the model [jar-constants]. First person: `applyItemArmTransform` (arm anchor, §8) runs first, then `applyEatTransform(poseStack, pt, arm, stack, player)` on top (EAT and DRINK use-animation cases both call it):

```
ticks = player.getTicksUsingItemInterpolated(pt)        // count-up while using, in ticks
f1    = ticks / stack.getUseDuration(player)            // 0→1 over the use; food typically 32 ticks [public]
if (f1 < 0.8) translate(0, |cos(ticks/4 * π)| * 0.1, 0)  // chew bob
f     = 1 - (1 - f1)^27                                  // steep ease: most motion in the first half
sign  = (arm == RIGHT) ? +1 : -1
translate(f*0.6*sign, f*(-0.5), 0)
rotateY(sign * f * 90°) ; rotateX(f * 10°) ; rotateZ(sign * f * 30°)
```

Note the exponent is a literal `27.0` (`Math.pow(1-f1, 27.0)`) [jar-constants] — `f` reaches ≈0.99 already at `f1≈0.16`.

## 8. First-person held item + arm transforms [jar-constants unless noted]

Pipeline in `ItemInHandRenderer.renderArmWithItem` (per hand): `pushPose` → use-animation recipe (swing §6.3 / eat §7 / block / bow / brush / spear / crossbow / shield cases) which starts from the arm anchor `applyItemArmTransform` → `renderItem(stack, FIRST_PERSON_RIGHT_HAND or LEFT_HAND)` applying the item model's display transform → `popPose`. Handedness: `sign = +1` for the player's right arm, `−1` for left [jar-constants].

### 8.1 Arm anchor (`applyItemArmTransform`) [jar-constants]

```
translate( sign*0.56,  -0.52 - 0.6*equipOffset,  -0.72 )     // blocks (PoseStack units)
```

`equipOffset = swapAnimationScale(stack) * (1 - lerp(pt, oHandHeight, handHeight))` — 0 settled, →1 right after a hand-item swap (lowers the item by 0.6 blocks) [jar-constants: `renderHandsWithItems`]. The per-tick hand-height approach rate was not extracted (§10). When the hand is empty, the arm mesh instead uses `renderPlayerArm`:

```
sq = sqrt(attackAnim)
translate( sign*(0.64 - 0.3*sin(sq*π)),  0.4*sin(sq*2π) - 0.6 - 0.6*equipOffset,  -0.72 - 0.4*sin(attackAnim*π) )
rotateY(sign*45°); rotateY(sign*70°*sin(sq*π)); rotateZ(sign*(-20°)*sin(attackAnim²*π))
translate(-sign*1.0, 3.6, 3.5); rotateZ(sign*120°); rotateX(200°); rotateY(sign*-135°); translate(sign*5.6, 0, 0)
→ draw right/left hand mesh from skin [jar-constants]
```

(The last translates are in the arm-mesh's local 1/16-scaled space as posed by `AvatarRenderer.renderRightHand/renderLeftHand`; for the clone, the first block — anchor + Y/Z swing rotations — is the implementable part, the hand-mesh sub-transforms are documented as extracted-but-spread, §10.)

### 8.2 Item-model display transforms (applied by `renderItem`) [jar-constants: jar asset JSONs; pack-texture: same values in the 26.4 pack]

Units: translation in **model pixels** (16 px = 1 block, so ÷16 in code), rotation in **degrees** (XYZ Euler [public]), scale unitless. Missing left-hand entries fall back to the right-hand value (`ItemTransforms$Deserializer`) [jar-constants].

Flat items (parent `item/generated`, e.g. apple, food, most non-tool items):

| Context | Rotation (deg) | Translation (px) | Scale |
|---|---|---|---|
| firstperson_righthand | `[0, -90, 25]` | `[1.13, 3.2, 1.13]` | `0.68` |
| firstperson_lefthand | *not defined in `generated.json` → falls back to right-hand entry* [jar-constants] | | |

Handheld items (parent `item/handheld`, tools/weapons):

| Context | Rotation | Translation | Scale |
|---|---|---|---|
| firstperson_righthand | `[0, -90, 25]` | `[1.13, 3.2, 1.13]` | `0.68` |
| firstperson_lefthand | `[0, 90, -25]` | `[1.13, 3.2, 1.13]` | `0.68` |
| thirdperson_righthand | `[0, -90, 55]` | `[0, 4.0, 0.5]` | `0.85` |
| thirdperson_lefthand | `[0, 90, -55]` | `[0, 4.0, 0.5]` | `0.85` |

Block items (parent `block/block` via `block/cube_all` etc.):

| Context | Rotation | Translation | Scale |
|---|---|---|---|
| firstperson_righthand | `[0, 45, 0]` | `[0, 0, 0]` | `0.40` |
| firstperson_lefthand | `[0, 225, 0]` | `[0, 0, 0]` | `0.40` |
| thirdperson_righthand | `[75, 45, 0]` | `[0, 2.5, 0]` | `0.375` |
| gui | `[30, 225, 0]` | `[0, 0, 0]` | `0.625` |
| ground | `[0, 0, 0]` | `[0, 3, 0]` | `0.25` |

(Clone shortcut: a flat sprite quad 16×16 px with the generated FP transform, and a 1-block cube with the block FP transform, reproduce vanilla placement; the block model's own 0–16 px local space is centred by the renderer — exact centring offset is renderer-internal, §10.)

### 8.3 Special first-person use recipes (in `renderArmWithItem`, after the §8.1 anchor where noted) [jar-constants]

These are the constant blocks behind the use-animation switch; included because they are cheap and complete, but the clone may defer all but eat/block/bow:

| Case | Transform recipe |
|---|---|
| Block (non-shield item, BLOCK use anim) | `translate(sign*-0.14142136, 0.08, 0.14142136)`; `rotX -102.25°`; `rotY sign*13.365°`; `rotZ sign*78.05°` |
| Bow (pull) | `translate(sign*-0.27856821, 0.18344387, 0.15731531)`; `rotX -13.935°`; `rotY sign*35.3°`; `rotZ sign*-9.785°`; pull `p = clamp((f²+2f)/3)` with `f = ticksUsing/20`; then `translate(0, (sin((ticks-0.1)*1.3)*0.004*(p-0.1) if p>0.1), 0)`, `translate(0,0,0.04*p)`, `scale(1,1,1+0.2*p)`, `rotY(-sign*45°)` (Axis.YN) |
| Crossbow charging | `translate(sign*-0.4785682, -0.094387, 0.05731531)`; `rotX -11.935°`; `rotY sign*65.3°`; `rotZ sign*-9.785°`; charge `c` (ticks/chargeDuration, clamp 1) with same 0.1-threshold sin jitter `0.004`, `translate(0,0,0.04*c)`, `scale(1, 1, 1+0.2*c)`, `rotY(-sign*45°)`; charged+idle main hand: extra `translate(sign*-0.641864, 0, 0)`, `rotY(sign*10°)` |
| Brush | `applyBrushTransform`: 10-tick cycle, angle `−15 + 75*cos((1−frac)*2π)`°… applied as `rotX(−80°)`, `rotY(∓90°)`, `rotX(angle)` with hand-side translates `(∓0.25/0.1, 0.22, 0.35)` then `(−0.3·side…, 0.22, 0.35)` — full constants in the bytecode method [jar-constants]; deferring is fine |
| Shield blocking (display only) | `shield_blocking.json` FP right: rot `[0,180,-5]`, trans `[-15,5,-11]`, scale `1.25`; FP left: trans `[5,5,-11]`, same rot/scale [jar-constants: jar asset JSON; pack-texture: corroborated] |

Map-in-hand has two dedicated whole-hand renderers (`renderOneHandedMap/renderTwoHandedMap`) not extracted — maps are out of v0.11 scope [jar-constants: methods exist].

## 9. Hurt / death presentation (optional) [jar-constants]

- `animateHurt()`: `hurtDuration = hurtTime = 10` ticks. Render red overlay while `hurtTime > 0 || deathTime > 0` [jar-constants: `LivingEntityRenderer.extractRenderState`]. While shaking (hurt), renderer adds yaw jitter: `bodyYaw += cos(floor(ageInTicks)*3.25) * π * 0.4` cast to byte-truncated degrees [jar-constants: `LivingEntityRenderer.setupRotations` branch — formula constants literal, cast chain as in bytecode].
- Death: `tickDeath` increments `deathTime` per tick; at ≥20 the server broadcasts event 60 and removes the entity (`entity.removalReason=KILLED`) [jar-constants]. Render rotation (`setupRotations`, when `deathTime>0`): `prog = clamp01(sqrt( ((deathTime−1+pt) / 20) * 1.6 ))`, rotate about Z by `prog * getFlipDegrees()`, `getFlipDegrees() = 90°` default [jar-constants]. Render `deathTime` value = `deathTime + pt` (0 if not dying) [jar-constants]. So the corpse tips 90° over ~12–13 ticks (sqrt(1.6·t/20) reaches 1 at t=12.5) and the body is removed at 20 ticks [jar-constants arithmetic].

## 10. Confidence, gaps, concerns

Per-species/per-action confidence:

| Subject | Confidence | Basis |
|---|---|---|
| Player wide+slim walk/head/crouch/passenger/swim | **Extracted** | Full `HumanoidModel.setupAnim` + `pose*Arm` + `bobModelPart`; wide/slim share the code path [jar-constants] |
| Player attack swing (timing + WHACK/STAB third-person + first-person WHACK) | **Extracted** | `LivingEntity` swing trio + `setupAttackAnimation` + `ItemInHandRenderer.swingArm/applyItemArmAttackTransform` [jar-constants] |
| Pig / cow | **Extracted** (by inheritance) | No setupAnim override in `PigModel`/`CowModel`; quadruped table is the whole story [jar-constants] |
| Sheep graze | **Extracted** | `EatBlockGoal` (40-tick trigger/eat at tick 4) + both `getHeadEat*Scale` formulas + `SheepModel/SheepFurModel.setupAnim` [jar-constants] |
| Chicken | **Extracted** | Entity flap integrator + render blend + model wing/leg formulas; no peck exists in 1.21.11 [jar-constants] |
| Eating (first-person) | **Extracted** | `applyEatTransform` constants incl. `pow(...,27)` [jar-constants]; third-person is the ITEM pose only [jar-constants] |
| Held-item FP transforms | **Extracted** for anchor/swing/eat/block/bow/crossbow + display JSONs (generated/handheld/block); **spread** for empty-hand mesh sub-transforms and map/spear-use paths | §8 [jar-constants] + [pack-texture] corroboration |

Gaps / what would confirm further:

1. **Spear first-person use/attack** (`SpearAnimations.firstPersonUse/firstPersonAttack`, switch cases 8/9 in `renderArmWithItem`): method headers and neighbouring constants were read, but the full keyframe bodies were not transcribed. Confirm by disassembling `hcz` methods `firstPersonUse (FFLfzm;FLchb;Ldlt;)` and `firstPersonAttack (FLfzm;ILchb;)` completely, or defer spears (out of clone scope for v0.11) [jar-constants: methods located].
2. **Hand height (equip) smoothing rate**: `equipOffset` formula is extracted, but the per-tick approach rate in `ItemInHandRenderer.tick` (mainHandHeight/offHandHeight update) was only partially read. Affects only the 0.6-block swap dip duration; confirm from that method's tail [jar-constants: located, not transcribed].
3. **Crossbow charge/hold arm poses** (`AnimationUtils.animateCrossbowCharge/Hold`, third person) and **spear third-person use** (`SpearAnimations.thirdPersonHandUse` tail): located, constants partially read (sign/head terms). Not needed unless those items are implemented [jar-constants].
4. **BOW_AND_ARROW left-arm mirror term**: the right/left pose functions are near-mirrors; the bow case's left-arm `yRot` in `poseLeftArm` differs by the `+0.4` placement — implement from the table in §2.4 and eyeball against a vanilla screenshot if bows matter [jar-constants].
5. **Item display centring**: JSON translations/rotations/scales are exact, but the renderer's model-space centre offset for `builtin/generated` sprites and block cubes (where the 16px model origin sits relative to the PoseStack origin after `ItemTransform` application) is spread across the item-model baking/render code and was not fully derived. The clone should place flat quads/cubes by the §8.2 tables and tune the constant centre offset visually [public: visually verifiable in one smoke shot].
6. **`getTicksUsingItem(pt)` interpolation** (render-state `ticksUsingItem`, used by crossbow/bow charge curves): the count-up source is extracted; the exact partial-tick interpolation inside `LivingEntity.getTicksUsingItem` was not transcribed. Charge curves in §8.3 use the tick count directly, which is sufficient at clone tick fidelity [jar-constants: located].
7. **Swim `swimAmount` smoothing rate** and **hurtTime decay** (per-tick increments in `LivingEntity.baseTick/aiStep`) were not transcribed; both are simple approach-to-target integrators in vanilla [public]. The pose *targets* (§2.3, §9) are exact.
8. **No JDK/decompiler** on this machine (same as v0.10): two mnemonic ambiguities were resolved by stack-type reasoning (float→double conversion feeding `Mth.sin/cos(D)`; the chicken fall-damping branch). All numeric constants are literal operands, but a CFR/Fernflower pass over the listed methods would be the cheapest independent confirmation [jar-constants basis].

Implementation mapping for the clone's `AnimState` (suggested, from §1–§6):

```
walk_pos       := walkAnimationPos          // already includes positionScale (baby ×3)
walk_speed     := walkAnimationSpeed        // 0..1 after min(…,1)
limb_phase     := walk_pos * 0.6662         // apply inside pose formulas (§2.1/§3/§5)
attack_time    := render attackTime         // §6.1 interpolation; duration default 6 ticks
head_yaw       := clampRelative ±50°        // ±15° player-blocking; pitch = look pitch
```

All angles above are radians for model parts; degrees only where a table says °.

## Fix round 1 (verification pass)

- §4 L171: upper ramp corrected `(40 − t − pt)/4` → **`(40 − t + pt)/4`** (verified from `Sheep.getHeadEatPositionScale` bytecode: subtract eatTicks, subtract pt, negate, divide by 4; renderer passes partialTick). Comment now states the true direction (scale 1→0 as t counts 36→40).
- §4 L185: plateau sweep direction corrected to 28.7→0 rad as t counts 36→4.
- Conventions: added `tickCountFloat` definition, absolute-vs-delta rule for per-frame assignments, and the jar-camelCase ↔ geometry-snake_case part-name map (overlay parts follow parents).
- §1 L30: `includeY` clarified per species (FlyingAnimal: chicken true, pig/cow/sheep/walking player false).
- §2.1 `body` row: removed the dangling passenger mention (passenger lists no body rotation).
- §7: ordering aligned with §8 pipeline (arm anchor first, then eat transform).
- §10 confidence for sheep remains "Extracted" with the corrected ramp.
