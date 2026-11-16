# Changelog

Formato: uma seção por versão (`0.<etapas concluídas>.<mudança>`, decisão D6), mais nova em cima.

## v0.1.2 — 2026-11-16
- Etapa 5.1 (toolkit próprio, desenho): crate `olwm-draw` com `tiny-skia` + `cosmic-text`.
  Retângulos de borda viva, texto com "…" quando não cabe, ícones dos botões da barra
  de título (minimizar, maximizar, restaurar, fechar) desenhados por código em traços de
  1 px, e a barra de título completa do modo float (preta, botões de 46 px, fechar
  vermelho `#E81123` no hover), com teste de acerto do mouse nos botões e HiDPI.
- Exemplo `cargo run -p olwm-draw --example titlebars -- saida.png`.
- Versionamento corrigido (D6): `0.<etapas concluídas>.<mudança>`.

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
