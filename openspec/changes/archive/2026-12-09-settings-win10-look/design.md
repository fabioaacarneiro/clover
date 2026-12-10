# Design

## Context

- `clover-settings/src/main.rs` guarda tudo junto: o `enum Page` com 12 páginas, os nomes da linha de comando, o menu (`ui.sidebar` + `ui.nav_item`) e a escolha da página no `ui()`. Cada página está em `pages/<nome>.rs` como um método `page_*` do `Settings`.
- `pages/personalization.rs` desenha as próprias abas (`personalization_tab`); `pages/network.rs` mistura o estado da conexão e a lista de redes.
- O `clover-ui` é de modo imediato (D14). Os widgets que interessam aqui: `sidebar`, `nav_item`, `heading`, `subheading`, `text_input`, `interact`, `draw_text_in`, `fill`, `stroke`, `scroll_area` e `tool_icon`. Este último desenha um `ToolIcon` do `clover-draw/src/tool_icons.rs` (traços numa grade de 16×16, no tamanho em pixels da tela).
- Já se sabe (NOTES): o `ui.dropdown` empurra o que vem embaixo, e uma camada por cima (`overlay`) fica embaixo do que for desenhado depois.

## Goals / Non-Goals

**Goals:**
- Um catálogo único (categorias, páginas, nomes, palavras-chave, descrições, links "Related settings", nomes da linha de comando) em código puro e testado.
- O visual do Windows 10 sem efeitos: fundo preto, painel `menu` do tema, destaque `accent`, contorno de 1 ponto no hover.

**Non-Goals:**
- Mudar o que cada página faz (opções, gravação no `settings.lua`): só muda o lugar e o arranjo.
- Categorias do Windows 10 sem função no Clover (Gaming, Phone, Privacy, Update & Security, Time & Language, Ease of Access, Search).
- A coluna "Related settings" à direita das janelas largas: no Clover, ela fica no fim da página, sempre.
- Animações de transição e a "acrylic" (D7).

## Decisions

1. **`catalog.rs` puro**, com `enum Category`, um `enum Page` (o novo: `Home`, `Display`, `Sound`, `Multitasking`, `About`, `Bluetooth`, `Mouse`, `Keyboard`, `Shortcuts`, `Status`, `Wifi`, `Background`, `Colors`, `Taskbar`, `Fonts`, `Startup`, `Users`) e funções:
   - `category_of(page)` e `pages_of(category)`;
   - `label(page)`, `keywords(page)`, `description(category)`, `related(page)`;
   - `from_arg(text)`, que aceita os nomes antigos e os novos;
   - `search(query) -> Vec<Page>`: nome primeiro, depois palavras-chave, até 8 resultados.

   Tudo testado sem tela. *Alternativa*: deixar no `main.rs`. Seria descartada: o `main.rs` já mistura estado e desenho, e a regra 18 pede a lógica separada.
2. **Histórico** como `Vec<Page>` no `Settings`: `open_page` empilha a página atual, e o voltar desempilha. A conta (`history_after_open`, `history_after_back`) fica pura e testada.
3. **Ícones** num módulo novo `clover-draw/src/settings_icons.rs` (`enum SettingsIcon`), no mesmo estilo de traços em grade de 16×16 do `tool_icons.rs`, e um `ui.settings_icon(...)` no `clover-ui` igual ao `ui.tool_icon`. São cerca de 20 ícones: 6 categorias, 16 subpáginas, mais Home, voltar e lupa; algumas subpáginas reaproveitam o ícone da categoria. *Alternativa*: ícones do tema (D20). Descartada: o tema não tem desenhos monocromáticos no estilo do Configurações e mudaria de máquina para máquina.
4. **Página inicial**:
   - A grade sai de uma conta pura, `tile_columns(largura)`, com ladrilhos de 280×88 pontos e espaço de 12. A janela de 980 de largura cabe 3 colunas.
   - Cada ladrilho é desenhado no próprio app com `interact` + `fill`/`stroke` + `draw_text_in`, sem widget novo no `clover-ui`. Só ganha widget se dois apps precisarem.
5. **Lista da busca**:
   - É desenhada logo abaixo do campo e empurra o resto. Na página inicial, empurra a grade. No painel, empurra a lista de subpáginas, o que é aceitável: o painel tem altura sobrando e a lista some ao escolher ou apagar o texto.
   - Esc apaga a busca.
   - *Alternativa*: desenhar a lista por cima da página. Descartada pelo problema da camada por cima (NOTES).
6. **Personalization e Network**:
   - Personalization: o `personalization_tab` some, e cada aba vira um método de página (`page_background`, `page_colors`, `page_taskbar`, `page_fonts`) que reaproveita o código atual de cada aba.
   - Network: `page_network` se divide em `page_status` e `page_wifi`. A leitura da rede (`refresh_network`) roda ao abrir qualquer uma das duas.
7. **Medidas no estilo do Windows 10**:
   - Painel de 300 pontos.
   - Linhas do painel de 40 pontos, com ícone de 16 a 16 pontos da borda e texto a 48.
   - Título da página com o `heading` atual.
   - Seções com `subheading`.
   - Links "Related settings" na cor de destaque, com sublinhado no hover.
   - Na página inicial, o título fica centralizado e o campo de busca tem 360 pontos de largura.

## Risks / Trade-offs

- [Os cenários `16-settings`, `19-indicators` e `25-shortcuts` clicam por posição no menu atual] → Refazer as posições a partir das capturas na mesma mudança e escrever um cenário novo para a página inicial, a busca e o voltar.
- [Muitos ícones desenhados à mão] → Um teste que desenha todos em escala 1 e 2 e confere que cada um pinta algum pixel, como o teste dos `tool_icons`.
- [Quem abre `clover-settings` sem argumento esperando Display] → No código, só o menu Iniciar abre sem argumento, e lá a página inicial é o certo, como no Windows 10.

## Migration Plan

Sem migração de dados: o `settings.lua` e as chaves não mudam. Os nomes antigos da linha de comando continuam valendo. Para voltar atrás, basta reverter o commit.
