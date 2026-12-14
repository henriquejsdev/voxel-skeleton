# Voxel Launcher

Launcher desktop (Rust + egui/eframe, PT-BR, tema escuro com acento verde)
para as versões-snapshot do Voxel Skeleton. Ele descobre as versões em
`versions/`, mostra os detalhes do manifesto de cada uma, gerencia perfis
isolados por versão e lança o executável do jogo com o **diretório de
trabalho (cwd) = pasta do perfil** — é isso que faz resource packs e
mundos salvos (`saves/` sob o cwd) do perfil serem os usados naquela
execução. As configurações **do próprio launcher** (idioma, memória,
comportamento ao jogar) ficam separadas das do jogo: ver a seção
"Configurações do launcher" abaixo. O launcher não escolhe mundo —
mundos são listados pelo título do próprio jogo.

Não há código do jogo embutido: o launcher só lê manifestos, perfis e
lança o `voxel-skeleton.exe` de cada snapshot.

## Como rodar

### Artefato empacotado (recomendado nesta máquina)

```
voxel-skeleton/
  launcher.exe          <- executável empacotado, ao lado de versions/
  versions/
    v0.1.0-skeleton/
      manifest.json
      voxel-skeleton.exe
    v0.2.0-survival/
      manifest.json
      voxel-skeleton.exe
```

Rode `voxel-skeleton\launcher.exe` (duplo clique ou pela raiz do projeto).
A descoberta de versões procura primeiro a pasta `versions/` **ao lado do
executável do launcher** (exe-dir), portanto o `launcher.exe` na raiz
descobre `voxel-skeleton\versions\` mesmo que ele seja aberto a partir de
outro cwd.

SHA-256 do artefato empacotado nesta verificação (2026-12-12, Task 10 da
v0.2), para conferir com `Get-FileHash .\launcher.exe -Algorithm SHA256`:

- `launcher.exe`: **13.649.096 bytes** —
  `B7E8CC3AA774981429D4A48890F8FFA7333DCA3812A1026CD9A0BEF57D05FE63`

(Um rebuild a partir do código pode produzir um hash diferente; o valor
acima é o da cópia verificada na raiz.)

### A partir do código-fonte

Mesmo toolchain do jogo (rustup `windows-gnu` + MinGW portátil, sem
MSVC), mas com o diretório de artefatos próprio do launcher
(`voxel-launcher-target`, caminho só-ASCII por causa do caminho acentuado
do repositório):

```powershell
cd "C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\mingw64\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "C:\Users\atale\voxel-launcher-target"

cargo run                 # debug, a partir do código
cargo build --release     # release: C:\Users\atale\voxel-launcher-target\release\voxel-launcher.exe
```

Para atualizar o artefato empacotado, copie o exe release para a raiz:

```powershell
Copy-Item "C:\Users\atale\voxel-launcher-target\release\voxel-launcher.exe" `
  "C:\Users\atale\OneDrive\Documentos\Projeto Padrão\voxel-skeleton\launcher.exe" -Force
```

Com `cargo run` a raiz é descoberta pelos candidatos de fallback
(ver abaixo) — o exe de debug fica em `voxel-launcher-target\debug\`, e
é o pai do cwd (`...\voxel-skeleton\`) que contém `versions/`.

## Telas

- **Versões** (inicial): lista lateral das versões descobertas; detalhes
  do manifesto da selecionada (nome, versão, versão anterior, data do
  snapshot, seed padrão, caminho/tamanho do binário, SHA-256 do
  manifesto, testes, mecânicas, limitações, escopo e roteiro quando
  presentes). Botões **Jogar**, *Verificar integridade* (compara o
  SHA-256 real do exe com o do manifesto), *Abrir pasta* (Explorer na
  pasta da versão) e *Atualizar* (redescobre, preservando a seleção por
  nome da pasta). Na mesma página fica o **seletor compacto de perfil**
  da versão selecionada: trocar de perfil, *Abrir pasta do perfil*,
  criar perfil por slug (input + botão) e excluir o selecionado
  (confirmação em 2 cliques). Não há mais páginas separadas de
  Perfis/Mundos/Opções de jogo: mundos e opções do jogo moram no
  próprio jogo (tela de título/pausa).
- **Configurações do launcher** (próprias do launcher, não do jogo):
  idioma (Português/Inglês — os rótulos fixos da UI traduzem na hora;
  conteúdo de manifesto e mensagens dinâmicas de status seguem como
  estão), RAM em MB (512–8192, passo de 512, padrão 2048; apenas
  repassada ao jogo via `VOXEL_MEMORY_MB` — o jogo nativo **ainda não
  aplica** limite de RAM, e a própria página avisa isso) e comportamento
  ao iniciar o jogo (**Manter aberto** / **Minimizar** / **Fechar**
  launcher após lançar; padrão Manter aberto). **Salvar** grava em
  `launcher-settings.json` na raiz descoberta, ao lado de `versions/`;
  sem raiz descoberta a página explica e não mostra os controles.
  O botão **Jogar** lê o `settings.json` do perfil direto do disco
  (seed/renderização/FOV legados do perfil, ver seção de variáveis
  abaixo) e repassa a RAM das configurações do launcher.

## Layout em disco

```
voxel-skeleton/
  launcher.exe
  launcher-settings.json               configurações do launcher (ver abaixo)
  versions/
    <versão>/                          ex.: v0.1.0-skeleton/
      manifest.json                    lido pelo launcher (tolerante, ver abaixo)
      voxel-skeleton.exe               nome vem de binary.file no manifesto
      profiles/
        <perfil>/                      ex.: default/, meu-perfil-1/
          resourcepacks/
            <meu-pack>/                subpasta = um pack (ou um .zip)
              pack.mcmeta              opcional; descrição vai pro log do jogo
              assets/minecraft/textures/block/grass_block_top.png
          saves/
            <mundo>/                   mundo salvo pelo jogo (meta.json + chunks/)
          settings.json                schema_version 1 do perfil (ver abaixo)
```

Atenção ao layout dos packs: cada **subpasta** de `resourcepacks/` (ou
cada `.zip`) é um pack, e dentro dela vai `assets/<namespace>/textures/…`.
Colocar `assets/` diretamente sob `resourcepacks/` **não** carrega textura
nenhuma (o loader do jogo trataria `assets` como um pack sem
`assets/assets/…`). Packs do perfil funcionam porque o jogo é lançado
com cwd = pasta do perfil, e entradas do cwd sobrescrevem as do exe.

Nomes de perfil válidos: até 32 caracteres, começando com letra ou número,
só letras/números, `_` ou `-`. Selecionar uma versão garante o perfil
`default` (cria `resourcepacks/`, `saves/` e `settings.json` se faltarem,
sem sobrescrever um `settings.json` existente).

## Descoberta de versões e manifestos (tolerante)

Raiz do projeto procurada, nesta ordem (a primeira que tiver `versions/`):

1. pasta do exe do launcher; 2. pai dela; 3. cwd; 4. pai do cwd.

Cada subpasta de `versions/` com um `manifest.json` legível vira uma
versão; subpastas sem manifesto (ou com JSON quebrado) e arquivos soltos
são simplesmente ignorados. O parse do manifesto é tolerante: campos
novos/desconhecidos são ignorados, opcionais ausentes viram valores
vazios/`None`, e `binary.file` ausente ou vazio assume
`voxel-skeleton.exe`. A lista é ordenada por `snapshot_date` (mais
recente primeiro) e, no empate, por `version`.

O `settings.json` do perfil também é tolerante: ausente, corrompido ou
com `schema_version` diferente de 1 ⇒ volta ao padrão (`seed`,
`render_distance` e `fov` todos `null`); valores fora da faixa são
clampados ao carregar/salvar (renderização 2–16, FOV 50–100). Ele **não
é mais editado pela UI** (não há página de Opções): o **Jogar** apenas
o relê do disco a cada lançamento.

`launcher-settings.json` (raiz descoberta, ao lado de `versions/`) é
igualmente tolerante: ausente ou corrompido ⇒ padrão
(`{"lang": "pt", "memory_mb": 2048, "on_launch": "keep"}`); `memory_mb`
é clampado a 512–8192 na leitura e na escrita. Campos: `lang`
(`pt`/`en`), `memory_mb`, `on_launch` (`keep`/`minimize`/`close`).

## Lançamento → variáveis de ambiente (scrub + aviso)

Ao jogar, o launcher lança o exe do jogo com cwd = pasta do perfil,
**removendo antes** do ambiente herdado exatamente estas chaves
(para o jogo nunca herdar valores de outro processo/sessão):
`VOXEL_PROFILE_DIR`, `VOXEL_WORLD`, `VOXEL_SEED`,
`VOXEL_RENDER_DISTANCE`, `VOXEL_FOV`, `VOXEL_MEMORY_MB`,
`VOXEL_WORLDS_DIR`. Depois aplica
as do lançamento:

| Variável | Quando |
|---|---|
| `VOXEL_PROFILE_DIR` | sempre (caminho da pasta do perfil) |
| `VOXEL_SEED` | só se a seed do `settings.json` do perfil estiver definida |
| `VOXEL_RENDER_DISTANCE` | só se definida no perfil (clampada a 2–16) |
| `VOXEL_FOV` | só se definida no perfil (clampada a 50–100) |
| `VOXEL_MEMORY_MB` | sempre, a partir das Configurações do launcher (clampada a 512–8192) |

`VOXEL_TEXTURE_DIR` fica **fora** da lista de remoção de propósito:
passa herdada intacta para o jogo (o launcher não a possui nem a
sobrescreve) — é a env. de textura que o jogo lê (override de
`atlas.png`).

> **Aviso:** nem a v0.1.0-skeleton nem a v0.2.0-survival **consomem**
> `VOXEL_SEED`, `VOXEL_RENDER_DISTANCE`, `VOXEL_FOV`, `VOXEL_MEMORY_MB`
> ou `VOXEL_PROFILE_DIR`: na v0.2 a seed vem do `meta.json` do mundo
> (ou do campo "seed" ao criar um mundo novo no título), FOV e
> distância de renderização vêm do `options.json` do jogo, e o limite
> de RAM **não é aplicado** (valor apenas repassado). O que o perfil
> realmente isola na prática é o cwd (resource packs de `resourcepacks/`
> no cwd e mundos em `saves/`). Como o launcher remove `VOXEL_WORLD`,
> o jogo lançado pelo launcher **sempre abre na tela de título** (nunca
> direto num mundo) — é lá que se escolhe/cria o mundo.

## Testes

Na pasta `launcher`, com o snippet de `PATH`/`CARGO_TARGET_DIR` acima:

```powershell
cargo test   # núcleo: 45 testes (manifest, profile, launch) + 0 no binário
```

## Escopo / não-objetivos

- Sem download/instalação de versões: o launcher só descobre e lança o
  que já está em `versions/`.
- Sem editor de packs/mundos/opções de jogo: perfis só criam a estrutura
  de pastas e o `settings.json`; packs são arquivos locais do usuário
  (ver README do jogo), lidos em runtime pelo jogo, e mundos/opções são
  gerenciados pelo próprio jogo.
- Sem enforcement de RAM: `VOXEL_MEMORY_MB` é apenas repassado; nenhum
  limite é aplicado ao processo do jogo.
- Clean-room igual ao do jogo: nenhum asset/código da Mojang aqui; nomes
  de textura do Minecraft são só chaves de mapeamento dos packs locais.
