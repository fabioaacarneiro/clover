# Proposal

## Why

O app Configurações (`clover-settings`) hoje é um menu de texto à esquerda com 12 páginas soltas e a página à direita: não tem a página inicial com a grade de categorias, a busca "Find a setting", os ícones nem a navegação por categoria do Configurações do Windows 10, que é o modelo do projeto (regras 2, 4 e 6 do `CONTEXT.md`). O usuário pediu o visual do Windows 10 inteiro.

## What Changes

- Página inicial **"Windows Settings"** (ao abrir sem página): título, campo "Find a setting" no centro e a grade de categorias, cada uma com ícone, nome e uma descrição curta do que tem dentro.
- As 12 páginas atuais passam a ficar **dentro de categorias**, como no Windows 10: System, Devices, Network & Internet, Personalization, Apps e Accounts. Só aparecem as categorias que têm páginas de verdade.
- Dentro de uma categoria, o painel da esquerda fica como no Windows 10: botão **Home** (casa), campo "Find a setting", o nome da categoria e as subpáginas **com ícone** e a marca azul na escolhida.
- A busca "Find a setting" acha páginas pelo nome e por palavras-chave (ex.: "wifi", "wallpaper", "tiling") e abre a escolhida.
- As abas da página Personalization (Background, Colors, Taskbar, Fonts) viram subpáginas no painel da esquerda, como no Windows 10.
- A página Network & Internet se divide em **Status** e **Wi-Fi**.
- As páginas ganham o arranjo do Windows 10: título grande, seções com subtítulo e, quando fizer sentido, um bloco **"Related settings"** com links para outras páginas.
- Botão **voltar** (←) no alto do painel da esquerda: volta à página anterior.
- Os ícones das categorias e das subpáginas são **desenhados por código** (traços, como os da barra do gerenciador de arquivos), sem nada da Microsoft (D8).
- **BREAKING (pequeno)**: `clover-settings` sem argumento abre a página inicial (antes abria Display). Os nomes de página da linha de comando continuam valendo (`clover-settings network`, `bluetooth`...), e ganham os novos (`home`, `wifi`, `background`, `colors`, `taskbar`, `fonts`).

## Capabilities

### New Capabilities
- `settings-app`: a aparência e a navegação do app Configurações. Cobre a página inicial com categorias, a busca, o painel de categoria, o arranjo das páginas e a abertura de uma página pela linha de comando. O conteúdo de cada página (as opções em si) não muda nesta mudança.

### Modified Capabilities
(nenhuma: o projeto ainda não tem specs)

## Impact

- `crates/clover-settings`: `main.rs` (páginas, categorias e navegação, que hoje ficam juntas no `ui()`), `pages/personalization.rs` (abas viram subpáginas), `pages/network.rs` (Status e Wi-Fi). Novos módulos para a página inicial, a busca e a navegação.
- `crates/clover-draw`: ícones novos desenhados por código (módulo novo ao lado de `tool_icons.rs`).
- `crates/clover-ui`: talvez um widget de "card" ou ladrilho clicável, se o desenho da grade não couber em `interact` + `draw_*` no próprio app.
- Quem abre as Configurações por página continua funcionando: o painel (`clover-settings network`, `clover-settings bluetooth`) e o menu Iniciar.
- Cenários de teste: `16-settings` e `19-indicators` clicam por posição no menu atual e vão precisar de posições novas; um cenário novo para a página inicial e a busca.
