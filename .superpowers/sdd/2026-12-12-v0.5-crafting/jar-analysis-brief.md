### Pesquisa: localizar jar local do Minecraft Java e analisar dados p/ o MineRust

**Modo:** somente leitura, exceto o relatório. **Não** baixar jar da internet, **não** copiar jar/assets/JSONs para o repo, **não** descompilar código-fonte em massa nem portar classes.

**Passo 1 — localizar (somente leitura):**
Procurar jars do jogo Java nestes lugares (listar achados com caminho, tamanho, versão inferida da pasta/JSON vizinha):
- `%APPDATA%\.minecraft\versions\*\*.jar`
- `%LOCALAPPDATA%\Programs\Minecraft Launcher` e `C:\Program Files (x86)\Minecraft Launcher` (só listar existência, sem vasculhar tudo)
- `Downloads\*.jar` e a pasta do projeto `**/*.jar` (glob)
Se nada for achado: o relatório registra os caminhos tentados e as instruções p/ obter legitimamente (instalar/abrir o launcher oficial e rodar uma versão uma vez — o jar cai em `.minecraft\versions\<versão>\`).

**Passo 2 — analisar dados do jar achado (ZipFile, sem executar nada):**
- `META-INF/MANIFEST.MF` (versão/main class, se houver).
- Inventário por categoria (contagens): `data/minecraft/recipe/`, `worldgen/configured_feature/`, `worldgen/placed_feature/`, `worldgen/biome/`, `loot_table/blocks/`, `damage_type/`, `assets/minecraft/textures/` por subpasta.
- Extrair **constantes factuais resumidas** (números/tabelas curtos, com suas palavras) de amostras representativas:
  - receitas além do subset já implementado (padrões shaped/shapeless por nome de arquivo);
  - minérios: arquivos `ore_*` de configured/placed features (tamanho da veio, contagem por chunk, faixa de Y, pedra hospedeira);
  - biomas: parâmetros de clima (`temperature`, `downfall`, `has_precipitation`) e cores (`water_color`, `grass_color_modifier` etc.) dos biomas principais (plains, desert, forest, snowy_plains, taiga);
  - `damage_type` ids relevantes (fall, starvation…).
- Nota de arquitetura p/ compatibilidade futura: o jar oficial é ofuscado (classes `a`, `b`…) — o relatório deve dizer por que a compatibilidade Java↔Rust vai se apoiar em dados/JSONs + documentação pública de protocolo, não em portar classes desofuscadas.

**Entrega:** relatório em `.superpowers/sdd/2026-12-12-v0.5-crafting/jar-analysis-report.md` com:
(1) jar(s) encontrado(s) ou caminhos tentados; (2) inventário por categoria; (3) tabelas resumidas (minérios/biomas/receitas extras); (4) mapa "dado do jar → módulo nosso que o consumiria" p/ v0.6 (geração) e p/ a fatia de protocolo (última); (5) limites do que foi/não foi verificado.
Caminhos absolutos do jar só no relatório local (workspace), nada copiado p/ o projeto.

Build/ambiente: PowerShell; listar zip via `System.IO.Compression.ZipFile` (sem extrair arquivos para o repo).
