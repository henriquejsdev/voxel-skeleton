# Task 1 — Save de mundo (`save.rs` + dirty/bytes API em `world.rs`)

## Resumo

Implementado exatamente o contrato do brief:

- `World`: campo privado `dirty: HashSet<(i32, i32)>`; `set_block` bem-sucedido marca o chunk da posição; chunks gerados nascem limpos; novos métodos `loaded_chunk_positions` (ordenado), `dirty_chunks` (ordenado), `chunk_bytes` (cópia), `put_chunk_bytes` (só insere **limpo** se `len == CHUNK_VOLUME`, senão `false` sem tocar no mundo) e `mark_clean`. `CHUNK_VOLUME` não existia — definida `pub const CHUNK_VOLUME = CHUNK_X * CHUNK_Y * CHUNK_Z` (= 16384) e reutilizada em `Chunk::new`.
- `save.rs` (novo): `SAVE_FORMAT_VERSION = 1`; `SavedStack`/`SavedPlayer`/`WorldMeta` com serde derive e campos verbatim do brief; `worlds_root()` (env `VOXEL_WORLDS_DIR` → `<cwd>/saves` → fallback dir do exe + `saves`); `valid_world_name` (slug 1–32 `[A-Za-z0-9][A-Za-z0-9_-]*`); `world_dir`/`ensure_world_dir` (cria `<nome>/chunks`, inválido ⇒ `None`/`Err(InvalidInput)`); `save_dirty_chunks` (escreve `chunks/<cx>_<cz>.bin`, marca limpo, retorna a quantidade); `save_meta`/`load_meta` (falha/corrompido ⇒ `None`); `load_chunk_into` (ausente/tamanho errado ⇒ `false`); `chunk_file_names` (parseia `<cx>_<cz>.bin`, ignora o resto); `WorldSummary` + `list_worlds` (só subpastas com meta legível; `modified` desc, desempate nome asc).

## TDD evidence

Build env em todos os comandos: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"; $env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-target"`, workdir `voxel-skeleton`.

1. **RED** — escritos antes da implementação: 8 testes em `save.rs` (stub só com testes) + 3 testes de dirty/bytes em `world.rs` + linha `pub mod save;`. Comando: `cargo test --lib save` ⇒ **FAIL de compilação** (66 erros: métodos `dirty_chunks`/`chunk_bytes`/`put_chunk_bytes`/`mark_clean`/`loaded_chunk_positions` inexistentes, itens de `save` inexistentes). Exit 1, como esperado.
2. **GREEN (alvo)** — após implementar `world.rs` + `save.rs` + linha do serde no `Cargo.toml`: `cargo test --lib save` ⇒ **10 passed** (8 de `save` + 2 de `inventory` cujo nome contém "save"), 0 failed. Essa rodada esperou ~3m09 no lock do target (agentes paralelos) antes de concluir.
3. **GREEN (completo)** — `cargo test --lib` ⇒ **115 passed; 0 failed** (rodado duas vezes; a segunda, limpa, exit 0). Inclui os 3 testes novos de `world.rs` e nenhuma regressão nos 71 lib tests originais + testes dos agentes paralelos (`survival`/`inventory`/`block` já presentes na árvore).

Cobertura dos testes do Step 1 do brief: chunk gerado limpo + `set_block` sujo; `save_dirty_chunks` grava e limpa (e 2ª chamada retorna 0); mundo novo mesmo seed + `load_chunk_into` preserva bloco editado (Bedrock→Glass em `(0,0,0)`); `.bin` de 100 bytes ⇒ `false` e mundo intacto (+ chunk ausente); meta roundtrip completo (seed/spawn/time/player/pilhas, `PartialEq`); `list_worlds` com 2 mundos válidos + 1 sem meta ignorado, ordenando por modified desc; slug `../x` recusado em `world_dir`/`ensure_world_dir`. Extras: cópia de `chunk_bytes` não vaza para o mundo, `put_chunk_bytes` errado não toca nem no dirty, `chunk_file_names` ignora lixo, meta corrompida ⇒ `None`, override de env em `worlds_root`.

## Arquivos alterados (somente os permitidos)

- `src/save.rs` — **novo**: implementação completa + `#[cfg(test)]` com 8 testes (temp dirs únicos pid+contador, cleanup via `Drop`).
- `src/world.rs` — `dirty: HashSet<(i32, i32)>` privado; marcação em `set_block`; poda do `dirty` em `ensure_area` para chunks descarregados; os 5 métodos novos; `CHUNK_VOLUME`; +3 testes.
- `src/lib.rs` — **uma linha** `pub mod save;` (arquivo relido imediatamente antes da edição; linhas dos agentes paralelos `inventory`/`survival` preservadas).
- `Cargo.toml` — **uma linha**: `serde = { version = "1", features = ["derive"] }`.

Não tocados: `player.rs`, `render.rs`, `main.rs`, `block.rs`, `survival.rs`, `inventory.rs` (nem nenhum outro).

## Self-review vs. interface list

- `world.rs`: campo `dirty` privado ✓; `set_block` marca só em sucesso (falha por chunk ausente / y fora não suja — testado) ✓; gerados limpos ✓; `loaded_chunk_positions` ✓; `dirty_chunks` ordenado ✓; `chunk_bytes` cópia (`clone`) ✓; `put_chunk_bytes` limpo/`false` intocado ✓; `mark_clean` ✓.
- `save.rs`: versão, structs/campos e assinaturas verbatim do brief ✓ (derives extras `Debug/Clone/PartialEq` apenas aditivos); `worlds_root` na ordem env→cwd→exe ✓; slug estrito ✓; `ensure_world_dir` cria `chunks/` ✓; `save_dirty_chunks` marca limpo após escrever e retorna a contagem ✓; `load_chunk_into` reutiliza `put_chunk_bytes` (tamanho errado intocado) ✓; `chunk_file_names` só `<cx>_<cz>.bin` ✓; `list_worlds` ordena modified desc / nome asc ✓.

## Concerns / premissas (brief omisso)

1. **Nome do arquivo de meta**: o brief não nomeia o arquivo; escolhido `<world>/meta.json` (JSON pretty via `serde_json`). O integrador (main) deve usar `save_meta`/`load_meta`, não o nome literal.
2. **`list_worlds`**: `name` = nome da subpasta; `seed = Some(meta.seed)`; `modified` = mtime do `meta.json` (fallback: mtime do diretório) — atualiza a cada save de meta, melhor p/ "jogado recentemente".
3. **`load_meta` não valida `version`**: qualquer JSON parseável é aceito; o brief só exige `None` p/ falha/corrompido. Se o integrador quiser rejeitar versão ≠ 1, é um gate de 1 linha.
4. **`ensure_area` poda `dirty`** de chunks evictados (o dado some no unload; manter o sinal sujo perderia o edit silenciosamente e quebraria `save_dirty_chunks`). Decisão deliberada.
5. `VOXEL_WORLDS_DIR` vazio é tratado como não definido. O teste de env muta a variável do processo por instantes — nenhum outro teste lê essa var, mas é um risco teórico de corrida com testes futuros no mesmo processo.
6. `rustfmt` não está instalado para esta toolchain (`rustfmt.exe is not installed`), então não houve checagem de formatação automática; estilo seguido manualmente no padrão do crate.
