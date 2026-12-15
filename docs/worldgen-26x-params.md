# Worldgen 26.x — parâmetros extraídos do jar (beta.1)

Fonte: `versions/v0.21.0-fences/resourcepacks/minecraft-assets-26.4.zip`
(`data/minecraft/worldgen/**`), lida em 2026-12-15. O dump é de **assets**
(texturas + data de worldgen), sem as classes do jogo — por isso os
algoritmos de seed/sampler abaixo são os do plano P0/P1 já pesquisado
(`.superpowers/sdd/2026-12-13-v1.0-worldgen-plan/`) e ficam marcados
`TODO-extract` onde a confirmação por bytecode ainda falta.

## Dimensões físicas (noise_settings/overworld.json)

- `min_y = -64`, `height = 384` → Y Java −64..319 (nosso índice casa:
  índice 0 = Java −64); `sea_level = 63` (nosso `SEA_LEVEL=127` indexado ✓).
- `default_fluid = minecraft:water`.
- Router slots 26.x: `temperature`, `continents`, `erosion`, `depth`,
  `ridges`, `vegetation`, `chunk_surface_level`, `final_density`.
  (Sem slots `humidity`/`weirdness`: humidity vem do ruído `vegetation`;
  weirdness é derivado de `ridges` por `ridges_folded`.)

## Noises (worldgen/noise/*.json) — formato 26.x

Formato: `{base_octave, octave_count, amplitude_modifiers[], base_amplitude}`.
Amplitudes legacy equivalentes ≈ `modifiers` (o fator `base_amplitude`
escala a saída no sampler).

| noise | base_octave | modifiers | base_amplitude |
|---|---|---|---|
| temperature | −10 | [1.5, 0, 1, 0, 0, 0] | 1.2453007926713473 |
| vegetation (humidity) | −8 | [1, 1, 0, 0, 0, 0] | 0.9494731054427978 |
| continentalness | −9 | [1, 1, 2, 2, 2, 1, 1, 1, 1] | 0.8880832896205223 |
| erosion | −9 | [1, 1, 0, 1, 1] | 1.063180125160734 |
| ridge | −7 | [1, 2, 1, 0, 0, 0] | 0.9147152149950137 |
| offset | −3 | [1, 1, 1, 0] | 0.9381732587751005 |

(temperature_large/continentalness_large/erosion_large/vegetation_large
seguem o mesmo formato para mundos de biomas grandes.)

## Density nodes relevantes (worldgen/density_function/overworld/)

- `temperature`, `continents`, `erosion`, `ridges`, `vegetation`:
  `{"type":"noise", "xz_scale":0.25, "y_scale":0.0}` com
  `shift_x`/`shift_z` = `shift_a`/`shift_b` sobre o ruído `offset`
  (semântica exata do shift = `TODO-extract DensityFunctions$Shift*`).
- `depth`: `gradient(y: −64→1.5 … 320→−1.5) + offset` (offset via
  `lerp(blend_alpha, blend_offset, -0.50375 + spline(continents)…)`;
  beta.1 usa o campo offset puro — aproximação documentada).
- `ridges_folded`: `-3 * (| |ridges| − 0.6666667 | − 0.33333334)` → weirdness.
- `base_3d_noise`: `old_blended_noise {xz_scale 0.25, y_scale 0.125,
  xz_factor 80, y_factor 160, smear 8}` (BlendedNoise do plano P1).
- `preliminary_surface_level`: `find_top_surface(cell_height=8, density=…)`
  com lerps/gradientes de borda em −64..−40 e 240..256.
- `final_density`: soma de min/squeeze/upscale/blend_density/lerp com
  `sloped_cheese` (depth + caves) e `factor`/`jaggedness` (splines sobre
  continents) — avaliador completo é a beta.2.

## O que a beta.1 implementa (src/rng.rs, src/climate.rs, noise.rs)

- `Xoroshiro128PlusPlus` (algoritmo público ++: saída
  `rotl(s0+s1,23)+s0`, transição 24/16/37) + `Seed128bit::from_legacy_seed`
  (dois `nextLong` do `java.util.Random` da seed — forma confirmada no
  plano; constantes de opcode = `TODO-extract`).
- `PerlinNoise` legado com skip de oitava por construção-e-descarte
  (stream-idêntico à construção real; o `consumeCount(262)` do jar é o
  atalho equivalente em `next()` calls).
- `ClimateSampler`: os 6 campos acima criados em sequência de um único
  fluxo Xoroshiro128++ (ordem do registro), amostrados em
  `(x·0.25, 0, z·0.25)` × base_amplitude; `temperature_at`/`downfall_at`
  do `World` agora vêm daqui (biome_at mantém os limiares atuais sobre
  os campos novos até o selector multi-noise completo da beta.2).

## TODO-extract pendente (classes, não estão no dump de assets)

- `RandomSupport$Seed128bit.convertSeed` + `Xoroshiro128PlusPlus.<init>`:
  confirmar conversão legacy→128 e rotações/shifts opcode a opcode.
- `XoroshiroRandomSource.nextInt(bound)`: confirmar máscara/rejection.
- `NormalNoise` 26.x: como `amplitude_modifiers × base_amplitude`
  viram as duas PerlinNoise mescladas (o sampler atual usa legacy
  direto × base_amplitude — aproximação).
- `DensityFunctions` shift_a/shift_b + `blend_alpha/blend_offset`:
  semântica exata dos shifts e do blend do offset/depth.
- `dimension/overworld.json` (biome_source multi_noise com os ranges
  temperatura/umidade/continente/erosão/profundidade/weirdness por
  bioma): **ausente deste dump** — sem ele, o desenho de biomas exato
  por seed depende dos ranges do relatório v0.6 já em uso até a coleta
  do arquivo do jar completo.
- `BlendedNoise.compute`: a fatia completa (min/max/main com os
  firstOctaves −15/−15/−7 e constantes 684.412 etc. do plano P1).
