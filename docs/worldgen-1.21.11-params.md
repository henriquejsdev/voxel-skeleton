# Worldgen 1.21.11 — parâmetros extraídos do jar (base oficial do projeto)

Fonte: extração do jar **1.21.11** em `C:\Users\atale\AppData\Local\Temp\mc-jar`
(`assets/` + `data/`), confirmada por inspeção em 2026-12-15:
`worldgen/noise/temperature.json` = `{"amplitudes":[1.5,0,1,0,0,0],
"firstOctave":-10}` (formato pré-26.x). O dump `minecraft-assets-26.4.zip`
(26.4, formato novo `amplitude_modifiers/base_amplitude`) **não** é a base
— foi usado na beta.1 por engano de versão e substituído aqui. Todos os
relatórios de pesquisa anteriores (modelos de entidade, ImprovedNoise,
biomas) já eram da 1.21.11, então o projeto inteiro passa a apontar pra
ela de forma consistente.

## Dimensões físicas (noise_settings/overworld.json, mc-jar)

- `min_y = -64`, `height = 384`, `size_horizontal = 1`, `size_vertical = 2`
  → Y Java −64..319, célula de noise 4×8.
- `sea_level = 63` (nosso `SEA_LEVEL=127` indexado ✓ índice 0 = Java −64).
- `default_fluid = minecraft:water`.
- Router slots: barrier, continents, depth, erosion, final_density,
  fluid_level_floodedness, fluid_level_spread, lava,
  preliminary_surface_level, ridges, temperature, vegetation,
  vein_gap, vein_ridged, vein_toggle. (Sem humidity/weirdness:
  humidity = ruído `vegetation`; weirdness = `ridges_folded`.)

## Noises (worldgen/noise/*.json, formato 1.21.11)

Formato: `{firstOctave, amplitudes[]}` alimentando `NormalNoise`
(duas `PerlinNoise` legacy da mesma stream, média — fator de
normalização `1.0181268882175227` visto em bytecode, posicionamento
exato `TODO-extract`).

| noise | firstOctave | amplitudes |
|---|---|---|
| temperature | −10 | [1.5, 0, 1, 0, 0, 0] |
| vegetation (humidity) | −8 | [1, 1, 0, 0, 0, 0] |
| continentalness | −9 | [1, 1, 2, 2, 2, 1, 1, 1, 1] |
| erosion | −9 | [1, 1, 0, 1, 1] |
| ridge | −7 | [1, 2, 1, 0, 0, 0] |
| offset | −3 | [1, 1, 1, 0] |

## Density nodes (worldgen/density_function/, mc-jar)

- `temperature`/`continents`/`erosion`/`ridges`: `shifted_noise`
  `{noise, shift_x, shift_y:0, shift_z, xz_scale:0.25, y_scale:0}`
  (continents/erosion/ridges sob `flat_cache`).
- `shift_x`: `flat_cache(cache_2d(shift_a(offset)))`;
  `shift_z`: idem com `shift_b`. Semântica exata de shift_a/shift_b
  (eixos trocados?) = `TODO-extract DensityFunctions$Shift*`.
- `depth`: `add(y_clamped_gradient(-64→1.5 … 320→-1.5), offset)` onde
  `offset` = `flat_cache(cache_2d(add(mul(blend_offset, 1-blend_alpha),
  spline(continents)…)))` — blend completo é TODO da beta.3.
- `ridges_folded`: `-3 * (| |ridges| − 0.6666666666666666 | − 0.3333333333333333)`.
- `base_3d_noise`: `old_blended_noise {xz_scale 0.25, y_scale 0.125,
  xz_factor 80, y_factor 160, smear 8}`.
- `final_density`: árvore add/min/squeeze/upscale/blend_density/lerp
  com `sloped_cheese` + cavernas (entrances/noodle/pillars/spaghetti)
  + `factor`/`jaggedness` (splines sobre continents) — o avaliador
  completo é a beta.3, sobre as primitivas da beta.1/beta.2.

## O que a beta.2 implementa (`src/rng.rs`, `src/climate.rs`, `noise.rs`)

- `NormalNoise` (média de duas `PerlinNoise` legacy da mesma stream).
- `ClimateSampler` reconstruído sobre os parâmetros 1.21.11 acima,
  com amostragem `shifted_noise` (shift_a/shift_b do offset,
  aproximação documentada) e `ridges_folded` exato.
- `World::temperature_at/downfall_at` seguem sobre os limiares legados
  (`biome_for`) até o selector multi-noise com fitness da beta.3;
  o remapeamento linear da temperatura documenta essa ponte.

## TODO-extract pendente (classes não estão no mc-jar — só assets+data)

Resolvido na beta.3 por descompilação (CFR) do jar cliente 1.21.11
real, baixado da distribuição oficial: `Seed128bit` (`evf`: xor
`0x6A09E667F3BCC909` + splitmix nos dois halves), `Xoroshiro128PlusPlus`
(`evq`, rotações 49/21/28), `NormalNoise` (`fke`: campos posicionais
`octave_<n>`, segundo campo amostrado em `x*1.0181268882175227`,
escala `(1/6)/(0.1*(1+1/(span+1)))`) e `BlendedNoise.compute` (`fkb`
completo: 684.412, divisores 512/128, octaves invertidos).

- `DensityFunctions$ShiftA/ShiftB`: eixos e escala do shift.
- `blend_alpha/blend_offset` + spline do `offset`.
- Interpolação de célula 4×8 do `NoiseChunk` (hoje: amostragem direta).
- `dimension/overworld.json` (biome_source multi-noise com ranges por
  bioma): **ausente do mc-jar também** (só há `dimension_type/`) —
  ranges atuais vêm do relatório v0.6 até coletarmos o arquivo.

## Preset multi-noise do overworld (extraído na beta.3, CFR do jar cliente)

O preset `minecraft:overworld` **não é um arquivo de dados**: o
`data/minecraft/worldgen/multi_noise_biome_source_parameter_list/overworld.json`
contém só `{"preset": "minecraft:overworld"}`. Os ranges são
construídos em código na classe `dye` (OverworldBiomeBuilder):

- Eixos `dxx.b` (ranges `[min,max]` em float, união por `a(b1,b2)`,
  ponto por `a(v)`): temperatura `p[5]` =
  [-1,-0.45],[-0.45,-0.15],[-0.15,0.2],[0.2,0.55],[0.55,1];
  umidade `q[5]` = [-1,-0.35],[-0.35,-0.1],[-0.1,0.1],[0.1,0.3],[0.3,1];
  erosão `r[7]` = [-1,-0.78],[-0.78,-0.375],[-0.375,-0.2225],
  [-0.2225,0.05],[0.05,0.45],[0.45,0.55],[0.55,1].
- Continente `u..B` (cortes -1.2/-1.05/-0.455/-0.19/-0.11/0.03/0.3/1):
  `u`=[-1.2,-1.05] mushroom, `v`=[-1.05,-0.455] deep ocean,
  `w`=[-0.455,-0.19] ocean, `x`=[-0.19,-0.11] coast,
  `z`=[-0.11,0.03] near inland, `A`=[0.03,0.3] mid inland,
  `B`=[0.3,1] far inland; `y`=[-0.11,0.55].
- `a()` (superfície, depth ponto 0 e 1.0): mushroom_fields + oceanos.
- `c()` (oceano/rivers, depth ponto 0/1.0): 13 faixas de
  continentalness de -1 a 1; helpers `a/b/c/d/e/f/g/h(i,j,contRange)`
  consultam as tabelas C/D/E/F/G/H[5][5] (temperatura×umidade) com
  fallbacks (ex.: `a(i,j)` = beach/snowy_beach/desert por temperatura).
- `b()`/`d()`: faixas intermediárias (near/mid inland), mesma grade.
- `e(consumer)`: rios — coast (`x`, r[0..1]) vira river/frozen_river
  (congelado se `contRange.b() >= 0`, i.e. estranheza positiva).
- `e()` (final, cavernas): dripstone_caves com continente [0.8,1] e
  depth [0.2,0.9] (helper `b`), lush_caves com umidade [0.7,1] e
  depth [0.2,0.9], deep_dark com erosão r[0..1] e depth ponto 1.1
  (helper `c`).
- Offset 0.0f em todas as entradas do overworld.
- Seleção (`dxx`): fitness por soma de quadrados da distância aos
  ranges nos 6 eixos (+ offset), menor vence; `a` helper estático de
  `dye`: `entrances < -0.225 && depth... > 0.9` existe no builder
  (uso no NoiseChunk = TODO da beta.4).
