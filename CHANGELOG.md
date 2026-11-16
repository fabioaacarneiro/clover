# Changelog

Formato: uma seção por versão (`0.ETAPA.MUDANÇA`, decisão D6), mais nova em cima.

## v0.1.1 — 2026-11-16
- Etapa 1 (configuração em Lua): crate `olwm-config` com Lua 5.4 embutido (`mlua`,
  `vendored`). O `config.lua` retorna uma tabela mesclada sobre os padrões; erros não
  derrubam o olwm (padrões + mensagem). Seções: `general`, `theme` (cores do Windows 10
  escuro sem efeitos), `float`, `tiling`, `input`, `outputs`, `wallpaper` (`same`,
  `per_output`, `span`; `fill`, `fit`, `stretch`, `center`), `panel` (áreas esquerda,
  centro, direita), `autostart`, `keys` (`global`, `float` = Windows 10, `tiling` = i3,
  `resize`; `false` desliga um padrão).
- Atalhos no estilo do i3: parser de combinações (`Mod+Shift+q`) e de ações
  (`exec`, `focus`, `move`, `split`, `layout`, `workspace`, `resize`, `layout_mode`,
  `snap`, `switch_window`...).
- `olwm --write-default-config` e `olwm --check-config`.

## v0.0.1 — 2026-11-16
- Fundação do projeto (etapa 0): repositório git, workspace Cargo com os crates `olwm`,
  `olwm-config` e `olwm-draw`, documentos de controle em `agents/` (`PLAN.md`,
  `COMPLETED.md`, `DECISIONS.md`, `NOTES.md`), `CLAUDE.md` e `tools/check.sh`.
