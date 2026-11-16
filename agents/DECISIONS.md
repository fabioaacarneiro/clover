# Decisões de arquitetura do olwm

Registro das decisões tomadas com o usuário. Vale junto com o `CONTEXT.md` (o DNA do
projeto): se algo aqui contradizer o `CONTEXT.md`, o `CONTEXT.md` vence, a não ser que
a decisão diga explicitamente que esclarece uma regra de lá.

| # | Data | Decisão | Motivo |
|---|------|---------|--------|
| D1 | 2026-11-16 | **Wayland**, compositor próprio em **Rust** com **Smithay 0.7** (sessão DRM/KMS + libinput ou dentro de uma janela via winit). Apps X11 pelo Xwayland. | Escolha do usuário; mesma base dos projetos mide e glove. |
| D2 | 2026-11-16 | **Toolkit de interface próprio**, novo, dentro do olwm (`olwm-draw` para desenho e texto; widgets por cima). Desenho em software com `tiny-skia`, texto com `cosmic-text`. Nada de GTK/Qt nos apps do olwm. | Escolha do usuário: controle total do visual Windows 10 flat. |
| D3 | 2026-11-16 | **Atalhos do modo tiling = i3wm** (a regra 9 do `CONTEXT.md` diz "icewm", mas era erro de digitação: o usuário confirmou i3wm). Todos configuráveis. | Esclarece a regra 9 do `CONTEXT.md`. |
| D4 | 2026-11-16 | **Português do Brasil** nos comentários do código, nos commits e nos documentos internos (`agents/`, `CHANGELOG.md`). **Produto em inglês** (regra 15): textos da interface, nomes de binários, chaves de configuração, pastas criadas. | Escolha do usuário + regra 15. |
| D5 | 2026-11-16 | Configuração em **Lua 5.4** via `mlua` (Lua embutido, `vendored`: não depende do Lua do sistema). O arquivo `~/.config/olwm/config.lua` **retorna uma tabela**; o que faltar vem dos padrões. | Regra 14. |
| D6 | 2026-11-16 | **Versionamento** SemVer `0.MINOR.PATCH` até a 1.0: **MINOR = número de etapas do `PLAN.md` concluídas** (sobe quando uma etapa inteira fecha, e o PATCH volta a 0); **PATCH = cada mudança**. Assim a versão só cresce, mesmo com etapas feitas fora de ordem. Cada mudança = um commit com a versão no título (`... (v0.2.3)`), uma entrada no `CHANGELOG.md` e, quando fecha uma subetapa, a linha no `agents/COMPLETED.md`. (Corrigido em v0.1.2: antes era `0.ETAPA.MUDANÇA`, que andaria para trás.) | Regras 10, 11 e 12. |
| D7 | 2026-11-16 | Visual: **flat, sem degradê, sem vidro, sem transparência, sem sombras, sem animações**, cantos vivos, janelas pretas — o Windows 10 com "Ajustar para obter o melhor desempenho". Botões de janela 46×30 px; fechar com fundo vermelho `#E81123` no hover. | Regras 4 e 7. |
| D8 | 2026-11-16 | Nada copiado da Microsoft: sem fontes (Segoe), ícones ou imagens deles. Os ícones dos botões são desenhados por código (traços de 1 px), imitando a forma. A fonte padrão é a sans do sistema, configurável. | Licença/segurança jurídica. |
| D9 | 2026-11-16 | **Testes sem tela** (regra 17): os testes automáticos usam o backend `--headless` (desenho na GPU pelo render node, fora da tela) com `XDG_RUNTIME_DIR` e `config.lua` temporários, via `tools/ui-test.py`. O backend `--winit` (janela visível) é só para o usuário ver o olwm durante o desenvolvimento — agentes não o abrem para testar. | Regra 17 do `CONTEXT.md`. |
| D10 | 2026-11-16 | **Terminal** (regra 16): app próprio `olwm-terminal`, feito com o toolkit do olwm, configurado por `~/.config/olwm/terminal.lua`. Se o núcleo (parser de sequências) será do zero ou um crate pronto ainda será perguntado ao usuário (subetapa 14.1). | Regra 16 do `CONTEXT.md`. |
