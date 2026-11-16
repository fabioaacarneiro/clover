# Completude do olwm

Arquivo de completude (regras 10 e 11 do `CONTEXT.md`). Cada etapa e subetapa concluída
entra aqui **só depois de auditada**. A auditoria diz o que foi verificado e como.

Colunas: subetapa · versão · data · verificação (auditoria).

## Etapa 0 — Fundação ✅

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 0.1 Git, `.gitignore`, `CLAUDE.md` | v0.0.1 | 2026-11-16 | `git status` limpo após o commit; `CLAUDE.md` importa `agents/CONTEXT.md` e `agents/DECISIONS.md`. |
| 0.2 Documentos de controle | v0.0.1 | 2026-11-16 | `PLAN.md` cobre as 15 regras do `CONTEXT.md` (1–2 → etapas 2/3, 3 → 4, 4/7 → 3/5, 5 → 7, 6 → 6/8/9/10/11, 8 → 12, 9 → 4.8, 10–13 → este fluxo, 14 → 1, 15 → D4). |
| 0.3 Workspace Cargo + `CHANGELOG.md` | v0.0.1 | 2026-11-16 | `cargo build --workspace` sem erros nem avisos. |
| 0.4 `tools/check.sh` | v0.0.1 | 2026-11-16 | Roda fmt, clippy (`-D warnings`) e testes; saída `==> OK`. |

## Etapa 1 — Configuração em Lua (em andamento: falta 1.5)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 1.1 Estrutura `Config` com padrões | v0.1.1 | 2026-11-16 | Teste `defaults_have_no_bad_bindings`: todos os atalhos padrão (4 conjuntos) passam pelo parser. Cores padrão conferidas com o Windows 10 escuro (fechar `#E81123`). |
| 1.2 Carregar `config.lua` | v0.1.1 | 2026-11-16 | Testes `partial_table_keeps_defaults`, `lua_code_works` (laços e variáveis Lua), `errors_fall_back_to_defaults` (sintaxe, tipo errado, enum inválido, cor inválida), `wallpaper_and_outputs`. |
| 1.3 Arquivo padrão comentado | v0.1.1 | 2026-11-16 | Teste `default_file_matches_defaults`: o `default_config.lua` carregado é igual a `Config::default()`. Manual: `OLWM_CONFIG=/tmp/x olwm --write-default-config` escreve uma vez e não sobrescreve na segunda; `--check-config` → OK. |
| 1.4 Parser de atalhos e conjuntos | v0.1.1 | 2026-11-16 | Testes `combo_parse`, `combo_display`, `action_parse`, `bad_bindings_reported`; `--check-config` num arquivo com ação inválida sai com código 1 e mostra a mensagem. |

## Etapa 5 — Toolkit próprio (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 5.1 Desenho: formas, texto, ícones, barra de título | v0.1.2 | 2026-11-16 | Testes de pixel: `rects_are_crisp`, `shapes` (minimizar = 10 px, maximizar = contorno 10×10 com 36 px), `colors` (preto normal, `#E81123` no hover do fechar, `#1A1A1A` no hover do maximizar, `#2B2B2B` inativa), `hidpi` (escala 2), `draws_and_measures` (texto cortado não passa do limite). Conferência visual do PNG do exemplo `titlebars`. |
