# Tasks

## 1. Catálogo de páginas e categorias (sem tela)

- [x] 1.1 Criar `clover-settings/src/catalog.rs` com `Category`, o `Page` novo (Home, Display, Sound, Multitasking, About, Bluetooth, Mouse, Keyboard, Shortcuts, Status, Wifi, Background, Colors, Taskbar, Fonts, Startup, Users), `category_of`, `pages_of`, `label`, `description` e `related` na ordem da spec — verificar: teste que cada página (menos Home) está em exatamente uma categoria e que a ordem das categorias e subpáginas bate com a spec
- [x] 1.2 `from_arg` com os nomes antigos e os novos (nome desconhecido → Home) — verificar: teste com `network`→Status, `personalization`→Background, `windows`→Multitasking, `wifi`→Wifi, `xyz`→Home
- [x] 1.3 `keywords` e `search(query)` (sem diferenciar maiúsculas, nome antes de palavra-chave, até 8) — verificar: testes com "wallpaper"→Background, "WIFI"→Wifi, "tiling"→Multitasking, texto sem resultado → vazio
- [x] 1.4 Histórico puro (`history_after_open`, `history_after_back`) — verificar: teste Home→Display→Sound, voltar duas vezes dá Display e Home; voltar sem histórico não muda nada

## 2. Ícones desenhados por código

- [x] 2.1 `clover-draw/src/settings_icons.rs` com `SettingsIcon` (6 categorias, as subpáginas, Home, voltar e lupa) em traços na grade de 16×16, no estilo de `tool_icons.rs` — verificar: teste que desenha cada ícone em escala 1 e 2 e confere que pinta pixels e que o traço sai nítido (pixel cheio na cor)
- [x] 2.2 `ui.settings_icon(icon, x, y, size, color)` no `clover-ui`, como o `ui.tool_icon` — verificar: compila e é usado pelo grupo 3; teste de pixel no `clover-ui` desenhando um ícone na lista

## 3. Navegação e página inicial

- [x] 3.1 Trocar o `Page` do `main.rs` pelo do catálogo; `open_page` usa o histórico; a leitura de cada página (rede, Bluetooth, som, monitores, usuários) continua acontecendo ao abrir — verificar: `cargo test -p clover-settings` e o app abre em cada nome da linha de comando sem travar (cenário do grupo 5)
- [x] 3.2 Página inicial: título "Windows Settings", busca de 360 pontos no centro, grade de ladrilhos (`tile_columns` puro e testado: 980 de largura → 3 colunas) com ícone, nome, descrição e contorno no hover — verificar: teste de `tile_columns` e captura no cenário do grupo 5
- [x] 3.3 Painel da categoria: voltar (apagado sem histórico), Home, busca, nome da categoria e subpáginas com ícone e a marca de destaque — verificar: captura no cenário do grupo 5 (marca só na subpágina aberta)
- [x] 3.4 Lista de resultados da busca embaixo do campo (clique ou Enter abre; "No results"; Esc apaga) na página inicial e no painel — verificar: cenário do grupo 5 digita "wallpaper" + Enter e chega em Background

## 4. Páginas no arranjo do Windows 10

- [x] 4.1 Personalization: as abas viram as páginas Background, Colors, Taskbar e Fonts (sem `personalization_tab`), sem perder nenhuma opção — verificar: o cenário `16-settings` refeito continua gravando papel de parede, ajuste e cor no `settings.lua`
- [x] 4.2 Network: `page_status` (conexão atual) e `page_wifi` (interruptor, Refresh, redes com Connect) — verificar: o cenário `19-indicators` refeito continua conectando a uma rede no modo falso (`CLOVER_SYSTEM_BACKEND=fake`)
- [x] 4.3 Seções com subtítulo em todas as páginas e "Related settings" com links (`related` do catálogo) — verificar: no cenário do grupo 5, o link Background na página Display abre Background
- [x] 4.4 Renomear a página "Windows" para Multitasking (mesmas opções) e "Shortcuts" para "Keyboard shortcuts", dentro de Devices — verificar: o cenário `25-shortcuts` refeito continua mudando um atalho

## 5. Testes de tela e fechamento

- [x] 5.1 Refazer as posições dos cenários `16-settings`, `19-indicators` e `25-shortcuts` a partir das capturas novas — verificar: `tools/ui-test.py settings`, `19` e `25` passam
- [x] 5.2 Cenário novo `tests/ui/39-settings-home.scn`: abrir sem argumento (grade com 6 ladrilhos), clicar em Personalization, Home, buscar "wallpaper" + Enter, voltar, link de Related settings, `clover-settings xyz` abre a página inicial — verificar: o cenário passa e as capturas foram conferidas
- [x] 5.3 Fechamento: reler `agents/*.md`; criar no `agents/PLAN.md` a etapa 16 (visual do Windows 10 refinado), com 16.1 Configurações, 16.2 bandeja e Central de Ações e 16.3 área de trabalho, e marcar a 16.1; `tools/check.sh` passando; subir a versão (PATCH, D6); entrada no `CHANGELOG.md`; linha no `agents/COMPLETED.md`; lições no `agents/NOTES.md`; `DEVELOPMENT.md` se mudar o jeito de rodar; commit `... (v0.13.1)` — verificar: `tools/check.sh` com saída 0 e `git log -1`

## Workflow follow-up

- Depois do commit: `openspec archive settings-win10-look` para levar a spec `settings-app` para `openspec/specs/`.
