# Proposal

## Why

Hoje a área de trabalho do Clover é só o papel de parede, pintado pelo compositor. Não há ícones de arquivos e pastas, nem seleção, nem o menu do botão direito. No Windows 10, a área de trabalho é uma pasta viva (`Desktop`), onde se seleciona, abre, organiza, renomeia, apaga, copia e cola. O usuário pediu "que o desktop fosse ativo com selecionar, ícones e pastas", e escolheu um app separado (`clover-desktop`) em vez de pôr isso dentro do compositor.

## What Changes

- App novo **`clover-desktop`**, feito com o `clover-ui`. O clover inicia um por monitor, numa superfície da camada de fundo (`wlr-layer-shell`, camada `background`), em cima do papel de parede e embaixo das janelas.
- Os ícones mostram o conteúdo de `~/Desktop` (a pasta `XDG_DESKTOP_DIR` do `user-dirs.dirs`, com `~/Desktop` como reserva, criada se faltar), mais o ícone **Trash**, ligado pela opção `desktop.show_trash`. Ficam todos no monitor principal; nos outros monitores, a área de trabalho só tem o menu do botão direito e a seleção.
- Os ícones ficam numa grade, de cima para baixo e da esquerda para a direita, como no Windows 10. Cada ícone vem do tema (D20), com o nome embaixo. Imagens ganham miniatura, e os arquivos `.desktop` mostram o ícone e o nome do app.
- **Seleção**:
  - clique seleciona;
  - Ctrl+clique soma;
  - Shift+clique pega o intervalo;
  - Ctrl+A seleciona tudo;
  - arrastar no vazio desenha o **retângulo de seleção** (só o contorno, D7);
  - clique no vazio limpa a seleção.
- **Abrir**: duplo clique ou Enter. Uma pasta abre no `clover-files`, um arquivo no app padrão (como o `clover-files` faz), um `.desktop` roda o app, e o Trash abre a lixeira no `clover-files`.
- **Arrastar para organizar**:
  - soltar o ícone numa célula livre o deixa ali; com "Align icons to grid", ele vai para a célula mais perto;
  - a posição fica guardada;
  - soltar sobre uma pasta (ou o Trash) move o arquivo para dentro;
  - arrastar para uma janela do `clover-files`, ou de lá para a área de trabalho, copia ou move pelo arrastar e soltar que o toolkit já tem.
- **Teclado**: F2 renomeia (no lugar, embaixo do ícone), Delete manda para a lixeira, Shift+Delete apaga de vez (com confirmação), Ctrl+C/Ctrl+X/Ctrl+V copiam, recortam e colam (o mesmo formato da área de transferência do `clover-files`), Ctrl+Z desfaz e as setas mudam a seleção. F5 atualiza.
- **Menu do botão direito no vazio**, como no Windows 10:
  - View: Large icons, Medium icons, Small icons, Auto arrange icons, Align icons to grid, Show desktop icons;
  - Sort by: Name, Size, Item type, Date modified;
  - Refresh;
  - Paste;
  - Undo;
  - New: Folder, Text Document;
  - Display settings, Personalize.
- **Menu do botão direito num ícone**: Open, Open with..., Cut, Copy, Delete, Rename, Properties.
- A pasta é relida quando muda (o mesmo jeito do `clover-files`). Arquivos criados por outro programa aparecem na próxima célula livre.
- As escolhas do menu View e Sort by são gravadas no `settings.lua` (D15) e podem ser fixadas no `config.lua` (`desktop.*`).
- Para reaproveitar, sem copiar, o que não tem tela no `clover-files` (ler pastas, copiar/mover, lixeira, desfazer, miniaturas, tipos, ícones e abrir com o app padrão), ele vira **biblioteca + programa**: os módulos sem tela vão para um `lib.rs`, e o app continua no `main.rs`.
- Decisão nova **D27** no `agents/DECISIONS.md`: área de trabalho como app separado na camada de fundo.

## Capabilities

### New Capabilities
- `desktop`: a área de trabalho ativa do Clover. Cobre o app `clover-desktop`, onde ele aparece, os ícones e a grade, a seleção, abrir, arrastar, renomear, apagar, a área de transferência, os menus do botão direito e a configuração `desktop.*`.

### Modified Capabilities
(nenhuma)

## Impact

- Crate novo `crates/clover-desktop` (binário `clover-desktop`).
- `crates/clover-ui`: um jeito de abrir o app numa superfície `wlr-layer-shell` (`run_layer`), em vez de janela `xdg_toplevel`, presa às quatro bordas de um monitor escolhido. Também o fundo transparente onde o app não desenha, para o papel de parede do compositor aparecer.
- `crates/clover-files`: dividir em `lib.rs` (módulos sem tela) e `main.rs` (o app), sem mudar o que o app faz. Ganha também `clover-files --properties <caminho>`, para o "Properties" da área de trabalho.
- `crates/clover`: iniciar e parar um `clover-desktop --output <nome>` por monitor (o principal com `--primary`). O papel de parede continua com o compositor.
- `crates/clover-config`: a seção `desktop` (`icons`, `show_icons`, `icon_size`, `auto_arrange`, `align_to_grid`, `sort_by`, `show_trash`) e o `config_reference.lua`.
- Arquivo de estado `desktop-icons.txt`, ao lado do `config.lua` (respeita `CLOVER_CONFIG`), com a posição de cada ícone.
- `tools/install.sh` e a sessão: instalar o binário novo.
- Testes: cenários com `HOME` temporário e uma pasta `Desktop` com arquivos.
