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
