# P1 — Minecraft 1.21.11 `ImprovedNoise` / `PerlinNoise` extraction

Clean-room Rust reimplementation target: bit-identical `f64` results.

## 0. Provenance, names, pass discipline

- Jar: `%APPDATA%\.minecraft\versions\1.21.11\1.21.11.jar`
- Mappings: `%LOCALAPPDATA%\Temp\opencode\client-1.21.11.txt`
- Walker: `%LOCALAPPDATA%\Temp\opencode\disasm.py` (run from that temp dir)
- **Name discrepancy (task text vs 1.21.11 mappings):** there is no
  `net.minecraft.util.math.noise.ImprovedNoise` in 1.21.11. The classes are:

  | Mojang name | obf | role |
  |---|---|---|
  | `net.minecraft.world.level.levelgen.synth.ImprovedNoise` | `fkc` | single-octave Perlin |
  | `net.minecraft.world.level.levelgen.synth.PerlinNoise` | `fkf` | octave aggregate |
  | `net.minecraft.world.level.levelgen.synth.NormalNoise` | `fke` | two-Perlin wrapper |
  | `net.minecraft.world.level.levelgen.synth.SimplexNoise` | `fkh` | owns `GRADIENT`+`dot` reused by `fkc` |
  | `net.minecraft.util.Mth` | `bgj` | owns `floor`/`smoothstep`/`lerp` helpers reused by both |

  Mappings `ImprovedNoise`: fields `xo->a, yo->b, zo->c : double`,
  `p->e : byte[]`, `SHIFT_UP_EPSILON->d : float` (compile-time constant, inlined — §2.2).
  Methods (all obf `a`): `<init>(RandomSource)`, `noise(DDD)D`,
  `noise(DDDDD)D`, `noiseWithDerivative(DDD[D)D`, `gradDot(IDDD)D`, `p(I)I`,
  `sampleAndLerp(IIIDDDD)D`, `sampleWithDerivative(IIIDDD[D)D`, `parityConfigString`.
  `PerlinNoise` fields: `ROUND_OFF->a:int`, `noiseLevels->b:ImprovedNoise[]`,
  `firstOctave->c:int`, `amplitudes->d:DoubleList`,
  `lowestFreqValueFactor->e`, `lowestFreqInputFactor->f`, `maxValue->g` (all `double`).

- **Disassembly passes used (hard cap honoured): exactly one per class** —
  `fkc`, `fkf`, `fke`, `fkh`, `bgj` — captured once to
  `%LOCALAPPDATA%\Temp\opencode\{fkc,fkf,fke,fkh,bgj}_disasm_utf8.txt`.
  No re-runs. `fkh`/`bgj` were needed because `fkc` delegates gradient
  dot and fade/lerp/floor to them; without those, bit-identity is impossible.
  Anything still ambiguous after that single pass is in §6 TODOs, not looped on.
- Python port (§4) run **once** (1 of max 2 allowed):
  `%LOCALAPPDATA%\Temp\opencode\improved_noise_port.py`.

- **Walker opcode key used below** (walker prints raw hex for most ops):
  `0x63 dadd, 0x64 isub, 0x67 dsub, 0x6b dmul, 0x6f ddiv, 0x77 drem, 0x60 iadd,
  0x7e iand, 0x87 i2d, 0x8a l2d, 0x8e d2i, 0x91 i2b, 0x97 dcmpl, 0x98 dcmpg,
  0x33 baload, 0x54 bastore, 0x32 aaload, 0x15 iload, 0x18 dload, 0x36 istore,
  0x39 dstore, 0x84 iinc`. Branch targets = branch `@addr + signed operand`.

---

## 1. `ImprovedNoise.<init>(RandomSource)` — `fkc.<init>(Lbgr;)V`

Bytecode evidence (`fkc_disasm_utf8.txt` lines 4–77):

```
@0   aload_0; invokespecial Object.<init>
@4   aload_0, aload_1, invokeinterface RandomSource.nextDouble()D   [bgr.j()D]
@11  ldc 256.0; @14 dmul; @15 putfield xo        // xo = nextDouble()*256  (first call)
@18  ... nextDouble(); ldc 256.0; dmul; putfield yo   // yo = nextDouble()*256 (second)
@32  ... nextDouble(); ldc 256.0; dmul; putfield zo   // zo = nextDouble()*256 (third)
@46  aload_0; sipush 256; newarray byte; putfield p   // p = new byte[256]
@55  i = 0
@57  loop head: iload i; sipush 256; if_icmpge +17 -> exit (@78)
@64  p[i] = (byte) i        // baload-index store: iload i, i2b (0x91), bastore (0x54)
@72  iinc i,1; goto loop head
@78  i = 0
@80  loop head: iload i; sipush 256; if_icmpge +53 -> exit (@137)
@87  aload_1 (random); sipush 256; iload i; isub     // bound = 256 - i
@93  invokeinterface RandomSource.nextInt(I)I         [bgr.a(I)I]
@98  istore_3                                        // j = nextInt(256 - i)
@99  b = p[i]                                        // baload, istore_4
@107 p[i] = p[i + j]                                 // iload i, iload j, iadd, baload, bastore
@121 p[i + j] = b                                    // iadd, iload_4, bastore
@131 iinc i,1; goto loop head
@137 return
```

Exact transcription (order of RNG consumption is load-bearing):

```text
xo = random.nextDouble() * 256.0        // 1st nextDouble
yo = random.nextDouble() * 256.0        // 2nd
zo = random.nextDouble() * 256.0        // 3rd
p  = byte[256]                          // Java signed bytes; bit pattern = index
for i in 0..256:  p[i] = (byte)i
for i in 0..256:
    j = random.nextInt(256 - i)         // RandomSource.nextInt(bound), bound = 256-i
    b = p[i]
    p[i] = p[i + j]
    p[i + j] = b
```

Notes:

- Because `j = nextInt(256-i)` returns `0 <= j < 256-i`, `i+j <= 255`: always in bounds.
- `256 - i` is a power of two only for `i = 0,128,192,224,240,248,252,254,255`
  (bounds 256,128,…,1); a `java.util.Random`-compatible `nextInt` takes its
  power-of-two fast path there (§4). `@93` is `bgr.a(I)I` = `nextInt(int)` per
  mappings line 82917 (`int nextInt(int) -> a` in `RandomSource->bgr`).
- The swap goes through a signed-byte local; in unsigned terms it is a plain
  swap of the 0..255 permutation. No 512-entry doubled table is built.

---

## 2. `ImprovedNoise.noise` — full algorithm

### 2.1 Three-arg entry and the 5-arg wrapper

- `noise(x,y,z)` (`(DDD)D`, line 79): tail-forwards
  `noise(x, y, z, 0.0, 0.0)` to the 5-arg method. No offset is added here.
- `noise(x,y,z,a,b)` (`(DDDDD)D`, line 89), locals
  `1:x 3:y 5:z 7:a 9:b` (each `double` takes 2 slots):

```text
x1 = x + xo        // @0-6   dadd, dstore_11
y1 = y + yo        // @8-14  dstore_13
z1 = z + zo        // @16-23 dstore_15
X  = Mth.floor(x1) // @25-30 bgj.c(D)I, istore_17
Y  = Mth.floor(y1) // @32-37 istore_18
Z  = Mth.floor(z1) // @39-44 istore_19
xf = x1 - (double)X   // @46-52: dload, iload, i2d (0x87), dsub -> slot 20
yf = y1 - (double)Y   // @54-60 -> slot 22
zf = z1 - (double)Z   // @62-68 -> slot 24
```

`Mth.floor(double)` (`bgj.c(D)I`, bgj lines 58–72) is **not** `Math.floor`
cast: it is trunc-then-adjust —

```text
i = (int)v                       // d2i: trunc toward 0, NaN->0, saturates to int range
return v < (double)i ? i-1 : i   // dcmpg; NaN makes dcmpg return 1 -> returns 0
```

For ordinary coordinates this equals `floor`, but the Rust port must use this
exact form for out-of-range/NaN parity (§5).

### 2.2 The y-shift / “epsilon” trick (5-arg only)

Bytecode `@70–125` (slot 28 = `t`, slot 26 = `yShift`):

```text
if a == 0.0 (dcmpl, @70-74 ifeq -> @124):
    yShift = 0.0
else:
    // @77-101: t = yf unless (0 <= b < yf), i.e.
    if b < 0.0 (dcmpl/iflt @77-81) or dcmpg(b, yf) >= 0 (@84-89 ifge):
        t = yf                     // dstore_28 at @94 (b case) / @101 (yf case)
    else:
        t = b
    // @103-111: t/a + EPS, @112 Mth.floor, i2d, @116-118 dmul by a
    yShift = (double) Mth.floor(t / a + 1.0000000116860974e-07) * a
return sampleAndLerp(X, Y, Z, xf, yf - yShift, zf)   // @127-145, dsub at @140
```

- `EPS = 1.0000000116860974e-07` is the `ldc` double at `@108`. Its bits are
  `3e7ad7f2a0000000`, i.e. exactly `(double)(float)1.0E-7F` (verified in the
  §4 port run: `struct` float32-widened `1e-7` prints the identical repr/hex).
  This is the inlined `SHIFT_UP_EPSILON` (`float` field `d`).
- Java compare semantics matter for NaN `b`: `dcmpl`/`dcmpg` return `1` on NaN,
  so NaN `b` takes the `t = yf` branch. Transcribed in §4 as
  `t = yf unless (b >= 0 && b < yf)`.
- With the 3-arg entry `a = b = 0.0`, `yShift = 0.0` always: the trick is inert.

### 2.3 `p(int)` — hash lookup (`(I)I`, lines 235–244)

```text
p(idx) = p[idx & 255] & 255      // istore-free: index &255 (sipush 255, iand),
                                 // baload (sign-extending), then &255 again, ireturn
```

So the permutation is indexed modulo 256 and values are read back unsigned
0..255 despite `byte[]` storage. All hash chains below use this `p()`.

### 2.4 `sampleAndLerp(X,Y,Z,xf,yf,zf)` (`(IIIDDDD)D`, lines 246–418)

Hash chains (`@0–69`, int locals 12–17). Writing `P` for `p()`:

```text
A12 = P(X)              // @2-5
A13 = P(X + 1)          // @7-14  iconst_1, iadd
A14 = P(A12 + Y)        // @16-24
A15 = P(A12 + Y + 1)    // @26-36
A16 = P(A13 + Y)        // @38-46
A17 = P(A13 + Y + 1)    // @48-58
```

The 8 corners (`@60–242`), `gradDot(hash,dx,dy,dz)` (§2.5), offsets are
`xf`,`yf`,`zf` or minus 1.0 (`dconst_1, dsub`) per axis:

| local | corner (dx,dy,dz) | hash | offset passed |
|---|---|---|---|
| 18 (0x12) | 000 | `P(A14 + Z)` | `(xf,   yf,   zf)` |
| 20 (0x14) | 100 | `P(A16 + Z)` | `(xf-1, yf,   zf)` |
| 22 (0x16) | 010 | `P(A15 + Z)` | `(xf,   yf-1, zf)` |
| 24 (0x18) | 110 | `P(A17 + Z)` | `(xf-1, yf-1, zf)` |
| 26 (0x1a) | 001 | `P(A14 + Z + 1)` | `(xf,   yf,   zf-1)` |
| 28 (0x1c) | 101 | `P(A16 + Z + 1)` | `(xf-1, yf,   zf-1)` |
| 30 (0x1e) | 011 | `P(A15 + Z + 1)` | `(xf,   yf-1, zf-1)` |
| 32 (0x20) | 111 | `P(A17 + Z + 1)` | `(xf-1, yf-1, zf-1)` |

Fade (`@244–263`): locals 34/36/38 =
`u = Mth.smoothstep(xf)`, `v = Mth.smoothstep(yf)`, `w = Mth.smoothstep(zf)`
(`bgj.k(D)D`; the `(D)D` overload `k` is `smoothstep` per mappings line 82527 —
`cube(float)` shares the obf name but not this descriptor).
`Mth.smoothstep` (`bgj` lines 1438–1454), association-exact:

```text
smoothstep(t) = ((t*t)*t) * ( t*(t*6.0 - 15.0) + 10.0 )
             // @0-4 (t*t)*t ; @5-15 t*(t*6-15) ; @16-19 +10 ; @20 dmul
```

i.e. the quintic `6t^5-15t^4+10t^3`, evaluated in exactly that order (no FMA).

Blend (`@265–290`): one call `Mth.lerp3(u, v, w, c000,c100,c010,c110,c001,c101,c011,c111)`
(`bgj.a` with 11 `double`s = `lerp3`, mappings line 82525). Decomposed from
`bgj` (`lerp3` lines 1369–1386, `lerp2` lines 1356–1367, `lerp` lines 1346–1354):

```text
lerp(d, a, b)  = a + d*(b - a)
lerp2(q0,q1, v0,v1,v2,v3) = lerp(q0, lerp(q1,v0,v1), lerp(q1,v2,v3))
lerp3(u,v,w, c000..c111)  = lerp(w,
        lerp(u, lerp(v,c000,c100), lerp(v,c010,c110)),
        lerp(u, lerp(v,c001,c101), lerp(v,c011,c111)))
```

(Argument order in `lerp3` bytecode: first `lerp2` consumes
`(u,v,c000,c100,c010,c110)` leaving `w` on the stack, second consumes
`(u,v,c001,c101,c011,c111)`, final `lerp(w, first, second)`.)

### 2.5 Gradient selection — no switch, no 512-table

`gradDot(hash,x,y,z)` (`(IDDD)D`, lines 223–233):

```text
grad = SimplexNoise.GRADIENT[hash & 15]     // bipush 15, iand, aaload
return SimplexNoise.dot(grad, x, y, z)      // fkh.a([IDDD)D
```

There is **no `tableswitch`/switch** and no `p[256]` doubling: the second
`&255` in `p()` (§2.3) plus `&15` here do all masking.

`SimplexNoise.GRADIENT` (`fkh.<clinit>`, fkh lines 665–940) — 16×`int[3]`, in order:

```text
 0:{ 1, 1, 0}   1:{-1, 1, 0}   2:{ 1,-1, 0}   3:{-1,-1, 0}
 4:{ 1, 0, 1}   5:{-1, 0, 1}   6:{ 1, 0,-1}   7:{-1, 0,-1}
 8:{ 0, 1, 1}   9:{ 0,-1, 1}  10:{ 0, 1,-1}  11:{ 0,-1,-1}
12:{ 1, 1, 0}  13:{ 0,-1, 1}  14:{-1, 1, 0}  15:{ 0,-1,-1}
```

(indices 12–15 repeat 0, 9, 1, 11 — transcribed from the `iconst`/`iastore`
sequence, not from memory of Ken Perlin's table.)

`SimplexNoise.dot(grad,x,y,z)` (`fkh` lines 87–108), association-exact:

```text
((double)grad[0]*x + (double)grad[1]*y) + (double)grad[2]*z
   // dmul, dmul, dadd (@12), dmul, dadd (@20)
```

---

## 3. `PerlinNoise` (`fkf`) — octave aggregate

There is **no `OctavePerlinNoise` in 1.21.11** (mappings grep: no match);
`PerlinNoise` itself is the octave container. There is also no
`IntendedNoise2D` in 1.21.11 mappings (adjacent note §3.4).

### 3.1 Factories and `makeAmplitudes`

Constructor is private: `<init>(RandomSource, Pair<Integer,DoubleList>, boolean useLegacy)`
(line 149). Factories (all pass `useLegacy` as shown):

| factory descriptor | mapping name | `useLegacy` | pair given to `<init>` |
|---|---|---|---|
| `(Lbgr;Ljava/util/stream/IntStream;)` line 4 | `createLegacyForBlendedNoise` | `false` (@32 iconst_0) | `makeAmplitudes(IntRBTreeSet(IntStream))` |
| `(Lbgr;ILit/unimi/dsi/fastutil/doubles/DoubleList;)` line 21 | `createLegacyForLegacyNetherBiome` | `false` (@13) | `Pair.of(firstOctave, amplitudes)` as-is |
| `(Lbgr;Ljava/util/stream/IntStream;)` line 33 (`b`) | `create(IntStream)` | via `(List)` factory → `true` (@16) | `makeAmplitudes(...)` |
| `(Lbgr;Ljava/util/List;)` line 43 | `create(List)` | `true` | `makeAmplitudes(IntRBTreeSet(list))` |
| `(Lbgr;ID[D)Lfkf;` line 56 | `create(int,double,double[])` | `true` (@32) | list=array copy with `add(0, doubleParam)` inserted at index 0 (@11–15), `Pair(firstOctave, list)` |
| `(Lbgr;ILit/unimi/dsi/fastutil/doubles/DoubleList;)` line 77 (`b`) | `create(int,DoubleList)` | `true` (@13) | as-is |

`makeAmplitudes(IntSortedSet)` (line 89):

```text
if set.isEmpty(): throw IllegalArgumentException("Need some octaves!")
first = -set.firstInt()          // ineg at @25; local1
last  =  set.lastInt()           // local2
total = first + last + 1         // @34-39 = (-firstInt) + lastInt + 1
if total < 1: throw IllegalArgumentException("Total number of octaves needs to be >= 1")
list = new DoubleArrayList(total)          // zeros
for o in set (ascending iterator): list.set(o + first, 1.0)   // idx = o - firstInt
return Pair.of(firstInt, list)             // NOTE: pair stores original firstInt (negative)
```

(The `<init>` then stores `firstOctave = pair.first` unchanged.)

### 3.2 Constructor body

Common prologue (`@0–53`): `firstOctave = pair.getFirst()`,
`amplitudes = pair.getSecond()`, `k = amplitudes.size()` (local 4),
`negFirst = -firstOctave` (local 5, `ineg` @44), `noiseLevels = new ImprovedNoise[k]`.

**`useLegacy == true` branch (`@60–137`)** — positional factories:

```text
factory = random.forkPositional()                    // @60-66, local 6
for i in 0..k:                                       // @68-75, local 7
    if amplitudes[i] != 0.0:                         // dcmpl @89-91; ==0 skips (goto @131 i++)
        j = firstOctave + i                          // @94-101, local 8
        noiseLevels[i] = new ImprovedNoise(
            factory.fromHashOf(<invokedynamic string at @117>))   // TODO-1
goto @343   // factors; NO count validation, NO positive-octave check on this path
```

(`evd.a(String)` per mappings line 141159 is `PositionalRandomFactory.fromHashOf(String)`;
the `@117 invokedynamic` feeding it is a string-concat recipe the walker cannot
expand — see TODO-1. Slots remain `null` where amplitude is 0.)

**`useLegacy == false` branch (`@140–342`)** — single shared `RandomSource`, sequential:

```text
temp = new ImprovedNoise(random)                     // @140-148, local 6 — ALWAYS created,
                                                     // consumes RNG even if discarded below
j = negFirst                                         // local 5
if j >= 0 && j < k:                                  // @150 iflt->@191, @159 if_icmpge->@191
    if amplitudes[j] != 0.0:                         // @162-179
        noiseLevels[j] = temp                        // @182-190
i = j - 1                                            // @191-195, local 7
for (; i >= 0; i--):                                 // head @197 iflt exit->@264; iinc -1 @258
    if i < k && amplitudes[i] != 0.0:                // @202-206 if_icmpge->@254 skip;
                                                     //     @222-226 amp==0 -> @247 skip
        noiseLevels[i] = new ImprovedNoise(random)   // @229-243, DESCENDING i order
    else:
        skipOctave(random)                           // @247 / @254; see below
// validation @264-323 (legacy path only):
if count(noiseLevels != null) != count(amplitudes != 0.0):   // streams @264-310, lcmp @310
    throw IllegalStateException("Failed to create correct number of noise levels for given non-zero amplitudes")
if negFirst < k - 1:                                 // @324-330 if_icmpge->@343 else throw
    throw IllegalArgumentException("Positive octaves are temporarily disabled")
```

Consequences for the Rust port:

- Valid legacy configs need `negFirst >= k-1` (e.g. `firstOctave=-7, k=8`).
  `negFirst > k-1` is allowed: `temp` is discarded after consuming one full
  `ImprovedNoise` construction, indices `k..negFirst-1` each burn one
  `skipOctave`, then `k-1 .. 0` are filled descending.
- `skipOctave(random)` (line 332): `random.consumeCount(262)` —
  `sipush 262`, `bgr.b(I)V` = `consumeCount(int)` (mappings line 82926).
  Exact LCG-step equivalence depends on the concrete `RandomSource`
  implementation — TODO-2.

**Factors (both paths, `@343–394`)** — `Math.pow` with `double` exponents:

```text
lowestFreqInputFactor  = Math.pow(2.0, (double)(-negFirst)) = 2^firstOctave   // @343-354
lowestFreqValueFactor  = Math.pow(2.0, (double)(k-1)) / (Math.pow(2.0, (double)k) - 1.0)  // @357-381
maxValue               = edgeValue(2.0)                                        // @384-392
```

For integer exponents in range these are exact powers of two; Rust
`2f64.powi(n)` is likewise exact there (avoid `powf` surprises, §5).

### 3.3 `getValue`, `wrap`, `edgeValue`

`getValue(x,y,z)` (line 338) forwards `(x,y,z,0.0,0.0,false)`.
`getValue(x,y,z,a,b,useOrigin)` (line 349; locals `12:result, 14:inputFactor,
16:valueFactor, 18:i, 19:improved, 20:noiseValue`):

```text
result = 0.0
inputFactor  = lowestFreqInputFactor     // e
valueFactor  = lowestFreqValueFactor     // f
for i in 0 .. noiseLevels.length:        // @18-25
    improved = noiseLevels[i]
    if improved != null:                 // ifnonnull @39 -> @115 accumulation skip
        noiseValue = improved.noise(     // @42-90 (non-origin stack-verified order)
            wrap(x * inputFactor),
            wrap(y * inputFactor),
            wrap(z * inputFactor),
            a * inputFactor,
            b * inputFactor)
        result += amplitudes[i] * noiseValue * valueFactor
            // association: ((amp * g) * f), then result + that (@95-115); NO division by amplitude
    inputFactor *= 2.0                   // @117-123 — even for null levels
    valueFactor /= 2.0                   // @125-131 — even for null levels
return result
```

So per octave: frequency doubles (`inputFactor` starts at `2^firstOctave`),
amplitude contribution halves (`valueFactor` starts at
`2^(k-1)/(2^k-1)`), and the contribution is `amplitude * octaveNoise * valueFactor`.
There is no `/amplitude` anywhere in `PerlinNoise`.

`wrap(v)` (static, line 484; `ROUND_OFF = 33554432 = 2^25` inlined as `ldc`):

```text
return v - (double)lfloor(v / 33554432.0 + 0.5) * 33554432.0
// @0-9: (v/2^25)+0.5 ; @10 bgj.d(D)J = lfloor (long form of Mth.floor:
 //   i=(long)v; v<(double)i ? i-1 : i); @13 l2d; @14-18 dmul; @19? dsub sequence @17-19
```

wrapping coordinates into `[-2^24, 2^24)` before each octave's `ImprovedNoise`
call (the `a*inputFactor` / `b*inputFactor` arguments are **not** wrapped).

`edgeValue(arg)` (line 431; `maxValue()` returns the cached `edgeValue(2.0)`,
`maxBrokenValue(v) = edgeValue(v + 2.0)` line 423):

```text
result = 0.0; f = lowestFreqValueFactor
for i in 0 .. noiseLevels.length:
    if noiseLevels[i] != null:
        result = arg + amplitudes[i] * arg * f
            // @35-53: arg + ((amp*arg)*f) — ASSIGNMENT (overwrite), not +=
    f /= 2.0                              // @54-60, every iteration
return result
```

`getOctaveNoise(i)` (line 471): `return noiseLevels[noiseLevels.length - 1 - i]`.

`useOrigin` branch: bytecode `@42–61` clearly computes the first argument as
`wrap(x*inputFactor) % improved.yo` (`drem` 0x77 @61) when the boolean (slot 11)
is true, vs plain `wrap(x*inputFactor)` when false. However the captured
goto at `@62` (`branch +10` → `@72`) appears to skip `wrap(y*inputFactor)`
(@65–69), which would underflow the stack for the 5-arg invoke at `@90`.
This is filed as TODO-3 with the exact re-check; the non-origin formula above
is stack-verified. Do not “fix” origin mode by guessing in the Rust port.

### 3.4 Adjacent classes (one line each, per task cap)

- `NormalNoise` (`fke`, captured once): `getValue(x,y,z) = (first.getValue(x*1.0181268882175227, y*…, z*…) + second.getValue(x*…, y*…, z*…)) * valueFactor`, where its constructor builds two `PerlinNoise`s sequentially from the same `RandomSource` (`first`, then `second`) and `valueFactor = 0.16666666666666666 / expectedDeviation(maxNonZeroAmpIdx - minNonZeroAmpIdx)`, `expectedDeviation(n) = 0.1 * (1.0 + 1.0/(n+1))`.
- `IntendedNoise2D`: **absent** in 1.21.11 (mappings grep: no match) — nothing to extract.
- `OctavePerlinNoise`: **absent** in 1.21.11 (mappings grep: no match); `PerlinNoise` (§3) is that aggregate.

---

## 4. Python port and numeric vectors

Port: `%LOCALAPPDATA%\Temp\opencode\improved_noise_port.py` (run once).
It implements, independently of the jar:

- `java.util.Random` (48-bit LCG): `seed = (seed ^ 0x5DEECE66D) & (2^48-1)`;
  `next(bits)`: `seed = (seed*0x5DEECE66D + 0xB) & (2^48-1)`, return `seed >> (48-bits)`;
  `nextInt(bound)`: power-of-two → `(bound * next(31)) >> 31` (64-bit product);
  else rejection loop `bits=next(31); val=bits%bound` accepting iff signed-32
  `bits - val + (bound-1) >= 0`;
  `nextDouble() = ((next(26)<<27) + next(27)) / 2^53`.
  This is the task-specified model: constructor RNG = `java.util.Random(seed)`.
  (In-game `RandomSource.create(seed)` concrete-class equivalence: TODO-4.)
- `ImprovedNoise` exactly as §1–§2 (unsigned byte patterns internally;
  `EPS` taken as float32-widened `1e-7` — the run confirms it equals the
  jar's `ldc` repr `1.0000000116860974e-07`, hex `3e7ad7f2a0000000`;
  the plain double `1e-7` hex `3e7ad7f29abcaf48` differs, so this choice matters).

Permutation below is the **unsigned** 0..255 reading (`p[i] & 0xFF`, i.e. what
`p()` returns); signed Java `byte` values are `v-256` for `v>127` (shown too).

```text
EPS(float32 1e-7 widened) = 1.0000000116860974e-07 hex=3e7ad7f2a0000000
seed=0
  xo=187.1277535684242 yo=61.57732241190038 zo=163.1788608896277
  p[0:16] unsigned = [140, 157, 53, 179, 117, 253, 229, 104, 247, 35, 20, 221, 25, 51, 211, 18]
  p[0:16] signed(byte) = [-116, -99, 53, -77, 117, -3, -27, 104, -9, 35, 20, -35, 25, 51, -45, 18]
  noise(0.5, 1.5, 2.5)       = 0.15371988413822413   hex=3fc3ad17d98f2db0
  noise(10.25, -3.5, 7.75)   = 0.6022192177501106    hex=3fe345613ca84d3b
  noise(0.0, 0.0, 0.0)       = -0.02746842284834338  hex=bf9c20aea739af9e
seed=42
  xo=186.25630208841423 yo=174.90520877052043 zo=79.0321805651609
  p[0:16] unsigned = [70, 234, 61, 86, 42, 181, 32, 253, 252, 26, 22, 191, 175, 210, 90, 141]
  p[0:16] signed(byte) = [70, -22, 61, 86, 42, -75, 32, -3, -4, 26, 22, -65, -81, -46, 90, -115]
  noise(0.5, 1.5, 2.5)       = -0.11236588514933928  hex=bfbcc402b9e70a85
  noise(10.25, -3.5, 7.75)   = -0.0941210843085899   hex=bfb81851c2f82e08
  noise(0.0, 0.0, 0.0)       = 0.6426578616321262    hex=3fe490a7384745d7
```

Hex is big-endian IEEE-754 `f64` bit pattern (`struct.pack('>d')`), repr is
Python shortest-round-trip (≈17 significant digits). `noise(0,0,0) ≠ 0`
because `xo/yo/zo` offsets shift the lattice. These vectors are the
acceptance test for the Rust port in §5 (with a `java.util.Random`-compatible
RNG feeding the constructor, per the task model).

---

## 5. Rust transcription sketch (not compiled here; report-only)

Bit-identity rules baked in: no `mul_add`/FMA anywhere; keep every
association from §2–§3; `wrapping_add` for Java `iadd` on hash indices;
Java `d2i` saturation semantics for floors (Rust `as` cast matches:
truncation, NaN→0, saturates); `2f64.powi` for the exact powers of two.

```rust
pub trait NoiseRandom {
    fn next_double(&mut self) -> f64;
    fn next_int(&mut self, bound: i32) -> i32; // Java Random.nextInt(bound)
}

const GRADIENT: [[i32; 3]; 16] = [
    [1,1,0],[-1,1,0],[1,-1,0],[-1,-1,0],
    [1,0,1],[-1,0,1],[1,0,-1],[-1,0,-1],
    [0,1,1],[0,-1,1],[0,1,-1],[0,-1,-1],
    [1,1,0],[0,-1,1],[-1,1,0],[0,-1,-1],
];
const SHIFT_UP_EPSILON: f64 = 1e-7f32 as f64; // 1.0000000116860974e-07, bits 3e7ad7f2a0000000

fn mth_floor(v: f64) -> i32 {
    let i = v as i32; // Java-obf bgj.c(D)I: trunc/saturate, then adjust
    if v < i as f64 { i.wrapping_sub(1) } else { i }
}
fn smoothstep(t: f64) -> f64 { ((t * t) * t) * (t * (t * 6.0 - 15.0) + 10.0) }
fn lerp(d: f64, a: f64, b: f64) -> f64 { a + d * (b - a) }

pub struct ImprovedNoise { xo: f64, yo: f64, zo: f64, p: [u8; 256] }

impl ImprovedNoise {
    pub fn new<R: NoiseRandom>(rng: &mut R) -> Self {
        let xo = rng.next_double() * 256.0;
        let yo = rng.next_double() * 256.0;
        let zo = rng.next_double() * 256.0;
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() { *v = i as u8; }
        for i in 0..256i32 {
            let j = rng.next_int(256 - i);
            let b = p[i as usize];
            p[i as usize] = p[(i + j) as usize];
            p[(i + j) as usize] = b;
        }
        Self { xo, yo, zo, p }
    }

    fn p(&self, idx: i32) -> i32 { self.p[(idx & 255) as usize] as i32 }

    fn grad_dot(&self, hash: i32, x: f64, y: f64, z: f64) -> f64 {
        let g = GRADIENT[(hash & 15) as usize];
        (g[0] as f64 * x + g[1] as f64 * y) + g[2] as f64 * z
    }

    fn sample_and_lerp(&self, x: i32, y: i32, z: i32,
                       xf: f64, yf: f64, zf: f64) -> f64 {
        let px = self.p(x);
        let px1 = self.p(x.wrapping_add(1));
        let pxy = self.p(px.wrapping_add(y));
        let pxy1 = self.p(px.wrapping_add(y).wrapping_add(1));
        let px1y = self.p(px1.wrapping_add(y));
        let px1y1 = self.p(px1.wrapping_add(y).wrapping_add(1));
        let c000 = self.grad_dot(self.p(pxy.wrapping_add(z)), xf, yf, zf);
        let c100 = self.grad_dot(self.p(px1y.wrapping_add(z)), xf - 1.0, yf, zf);
        let c010 = self.grad_dot(self.p(pxy1.wrapping_add(z)), xf, yf - 1.0, zf);
        let c110 = self.grad_dot(self.p(px1y1.wrapping_add(z)), xf - 1.0, yf - 1.0, zf);
        let c001 = self.grad_dot(self.p(pxy.wrapping_add(z).wrapping_add(1)), xf, yf, zf - 1.0);
        let c101 = self.grad_dot(self.p(px1y.wrapping_add(z).wrapping_add(1)), xf - 1.0, yf, zf - 1.0);
        let c011 = self.grad_dot(self.p(pxy1.wrapping_add(z).wrapping_add(1)), xf, yf - 1.0, zf - 1.0);
        let c111 = self.grad_dot(self.p(px1y1.wrapping_add(z).wrapping_add(1)), xf - 1.0, yf - 1.0, zf - 1.0);
        let (u, v, w) = (smoothstep(xf), smoothstep(yf), smoothstep(zf));
        lerp(w,
             lerp(u, lerp(v, c000, c100), lerp(v, c010, c110)),
             lerp(u, lerp(v, c001, c101), lerp(v, c011, c111))) // Mth.lerp3(u,v,w,...)
    }

    pub fn noise_scaled(&self, x: f64, y: f64, z: f64, a: f64, b: f64) -> f64 {
        let (x1, y1, z1) = (x + self.xo, y + self.yo, z + self.zo);
        let (ix, iy, iz) = (mth_floor(x1), mth_floor(y1), mth_floor(z1));
        let (xf, yf, zf) = (x1 - ix as f64, y1 - iy as f64, z1 - iz as f64);
        let y_shift = if a == 0.0 {
            0.0
        } else {
            let t = if b < 0.0 || !(b < yf) { yf } else { b }; // NaN b -> yf (dcmpg)
            mth_floor(t / a + SHIFT_UP_EPSILON) as f64 * a
        };
        self.sample_and_lerp(ix, iy, iz, xf, yf - y_shift, zf)
    }

    pub fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        self.noise_scaled(x, y, z, 0.0, 0.0)
    }
}
```

`PerlinNoise` skeleton (creation RNG-consumption order per §3.2; positional
path pending TODO-1):

```rust
pub struct PerlinNoise {
    noise_levels: Vec<Option<ImprovedNoise>>,
    first_octave: i32,
    amplitudes: Vec<f64>,
    lowest_freq_value_factor: f64,
    lowest_freq_input_factor: f64,
    max_value: f64,
}

fn wrap(v: f64) -> f64 {
    // lfloor = long form of mth_floor
    let q = v / 33554432.0 + 0.5;
    let i = q as i64;
    let f = if q < i as f64 { i - 1 } else { i };
    v - f as f64 * 33554432.0
}

impl PerlinNoise {
    // Legacy (useLegacy=false) construction, exact RNG consumption order:
    pub fn new_legacy<R: NoiseRandom>(rng: &mut R, first_octave: i32,
                                      amplitudes: Vec<f64>) -> Self {
        let k = amplitudes.len() as i32;
        let neg_first = -first_octave;
        let mut levels: Vec<Option<ImprovedNoise>> = (0..k).map(|_| None).collect();
        let temp = ImprovedNoise::new(rng); // consumed even if discarded
        if neg_first >= 0 && neg_first < k && amplitudes[neg_first as usize] != 0.0 {
            levels[neg_first as usize] = Some(temp);
        }
        let mut i = neg_first - 1;
        while i >= 0 {
            if i < k && amplitudes[i as usize] != 0.0 {
                levels[i as usize] = Some(ImprovedNoise::new(rng));
            } else {
                consume_count(rng, 262); // skipOctave — exact steps: TODO-2
            }
            i -= 1;
        }
        // validation + positive-octave check as in §3.2, then factors:
        let lowest_freq_input_factor = 2f64.powi(first_octave);
        let lowest_freq_value_factor =
            2f64.powi(k - 1) / (2f64.powi(k) - 1.0);
        let mut s = Self { noise_levels: levels, first_octave, amplitudes,
                           lowest_freq_value_factor, lowest_freq_input_factor,
                           max_value: 0.0 };
        s.max_value = s.edge_value(2.0);
        s
    }

    pub fn get_value(&self, x: f64, y: f64, z: f64,
                     a: f64, b: f64, use_origin: bool) -> f64 {
        let mut result = 0.0;
        let mut input = self.lowest_freq_input_factor;
        let mut value = self.lowest_freq_value_factor;
        for (i, lvl) in self.noise_levels.iter().enumerate() {
            if let Some(n) = lvl {
                let g = n.noise_scaled(
                    wrap(x * input),
                    // TODO-3: use_origin arg1 = wrap(x*input) % n.yo (drem);
                    // arg2 in origin mode is UNRESOLVED — see report §3.3/§6.
                    wrap(y * input),
                    wrap(z * input),
                    a * input, b * input);
                result += self.amplitudes[i] * g * value; // ((amp*g)*value)
                let _ = use_origin;
            }
            input *= 2.0;
            value /= 2.0;
        }
        result
    }

    fn edge_value(&self, arg: f64) -> f64 {
        let mut result = 0.0;
        let mut f = self.lowest_freq_value_factor;
        for (i, lvl) in self.noise_levels.iter().enumerate() {
            if lvl.is_some() {
                result = arg + self.amplitudes[i] * arg * f; // ((amp*arg)*f), overwrite
            }
            f /= 2.0;
        }
        result
    }
}
```

 (`consume_count` is a placeholder for `RandomSource.consumeCount(262)` —
 its step-equivalence on a `java.util.Random`-compatible RNG is TODO-2, so a
 legacy `PerlinNoise` port is **not** bit-identical until TODO-1/TODO-2 close.
 `ImprovedNoise` alone, and the §4 vectors, do not depend on either.)

---

## 6. TODOs — exact re-checks (no loops, no re-disassembly beyond one pass each)

1. **TODO-1 (positional octave seeding).** `fkf.<init>` `@103–122`: the
   `invokedynamic` at `@117` string-concat recipe (feeding
   `PositionalRandomFactory.fromHashOf(String)`, `evd.a(String)`) is opaque to
   the walker (`(18, 0, 189)`). Re-check: `javap -v -p -c` on `fkf` from the
   1.21.11 jar, read the invokedynamic bootstrap recipe + captured constant;
   then one pass over the concrete `PositionalRandomFactory` impl
   (`LegacyRandomSource$LegacyPositionalRandomFactory` / Xoroshiro variant,
   mappings `eur$a` / `evr$a`): `fromHashOf(String)` + `at(int)` hashing.
   Needed before claiming bit-identity for any `useLegacy=true` factory.
2. **TODO-2 (`consumeCount(262)` step equivalence).** `skipOctave` is exactly
   `consumeCount(262)` (`fkf` line 332), but how many `java.util.Random` steps
   that advances depends on the concrete `RandomSource`. Re-check: one pass
   over `LegacyRandomSource` (find obf name via mappings grep
   `LegacyRandomSource ->`), its `consumeCount(int)` (`bgr.b(I)V` impl).
   Until then, legacy `PerlinNoise` construction with any skipped octave
   (zero amplitude or `negFirst > k-1`) is not seed-identical in Rust.
3. **TODO-3 (`getValue` use-origin arg2).** Captured goto at `fkf.getValue(DDDDDZ)`
   `@62` reads `branch +10` (→ `@72`, skipping `wrap(y*inputFactor)` at
   `@65–69`), which would underflow the stack for the 5-arg `ImprovedNoise.noise`
   invoke at `@90` — impossible in a shipped verifier-passing jar, so either the
   walker operand/target or my slot reading is off. Re-check: raw bytes /
   `javap -c fkf` for `getValue(DDDDDZ)` `@56–72` only. Arg1 in origin mode
   (`wrap(x*e) % improved.yo`, `drem` @61) is unambiguous; arg2 must be confirmed
   before implementing origin mode. Non-origin mode is stack-verified (§3.3).
4. **TODO-4 (seed → concrete RNG for in-game parity).** §4 vectors use
   `java.util.Random(seed)` per task spec. Re-check: one pass over the class
   returned by `RandomSource.create(long)` (mappings line 82911) and
   `forkPositional()` impls, to state whether in-game seeds map to
   `java.util.Random(seed)`, a scrambled seed, or Xoroshiro state. Affects
   seed-for-seed world equivalence, not the §5 `ImprovedNoise` math.
5. **TODO-5 (derivative variant, out of scope).** `noiseWithDerivative` /
   `sampleWithDerivative` (`fkc` `(DDD[D)D`, `(IIIDDD[D)D`) were not transcribed
   (not requested). The single captured pass is already on disk
   (`fkc_disasm_utf8.txt` lines 420–864) — read it; do not re-disassemble.
6. **Resolved, not TODO:** `SHIFT_UP_EPSILON` bits (`3e7ad7f2a0000000` =
   float32-widened `1e-7`, §2.2/§4); `Mth.smoothstep` polynomial and association
   (§2.4); `GRADIENT` table incl. entries 12–15 (§2.5); legacy factor/validation
   formulas (§3.2). `Mth.floor` saturation edge (|v| ≥ 2^31) is transcribed from
   `bgj.c(D)I` bytecode; coordinates that large are outside all test vectors.

## Appendix — capture files (this temp dir, one pass each)

```text
%LOCALAPPDATA%\Temp\opencode\fkc_disasm_utf8.txt   ImprovedNoise (fkc)
%LOCALAPPDATA%\Temp\opencode\fkf_disasm_utf8.txt   PerlinNoise (fkf)
%LOCALAPPDATA%\Temp\opencode\fke_disasm_utf8.txt   NormalNoise (fke)
%LOCALAPPDATA%\Temp\opencode\fkh_disasm_utf8.txt   SimplexNoise (fkh: GRADIENT, dot)
%LOCALAPPDATA%\Temp\opencode\bgj_disasm_utf8.txt   Mth (bgj: floor, lerp, lerp3, smoothstep)
%LOCALAPPDATA%\Temp\opencode\improved_noise_port.py + 1 run (§4 vectors)
```
