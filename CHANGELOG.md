# Changelog

Formato: uma seção por versão (`0.<etapas concluídas>.<mudança>`, decisão D6), mais nova em cima.

## v0.16.1 — 2026-12-11
Mudança `screen-capture` do OpenSpec arquivada em
`openspec/changes/archive/2026-12-11-screen-capture`; especificações principais novas
`screen-capture` e `screenshot-tool`.

## v0.16.0 — 2026-12-11
Compartilhar a tela pelo portal; fecha a etapa 18 (captura e compartilhamento de tela).
- A instalação põe o `xdg-desktop-portal-wlr` e a configuração do portal
  (`clover-portals.conf`): o navegador (Meet), o Discord e o OBS compartilham a tela.
- `DEVELOPMENT.md`: como testar o compartilhamento na sessão de verdade, vários
  monitores (`chooser_type`) e os comandos de captura dos testes.

## v0.15.4 — 2026-12-11
Recorte de tela do Windows 10 (subetapa 18.3).
- `Super+Shift+S` congela a tela escurecida (a própria imagem com as cores pela
  metade, sem transparência) com uma barra no alto: Rectangular, Window e Fullscreen
  snip e fechar. A seta vira uma cruz; a área escolhida aparece nas cores normais.
- Soltar o botão (ou clicar na janela/no monitor) copia o recorte para a área de
  transferência; Esc ou o botão de fechar cancelam.
- Aviso "Snip copied to clipboard" na Central de Ações, com a miniatura; o clique grava
  em `~/Pictures/Screenshots` e abre a imagem. Funciona sem o servidor de notificações.
- Testes: cenário novo `55-snip`.

## v0.15.3 — 2026-12-11
Teclas de print do Windows 10 e o compositor dono da área de transferência (subetapa
18.2).
- `Print` copia todos os monitores (sem a seta) para a área de transferência;
  `Super+Print` grava em `~/Pictures/Screenshots/Screenshot (N).png` e escurece a tela
  por um instante (a própria imagem escurecida, sem transparência); `Alt+Print` copia
  a janela ativa com a moldura. Ações novas `screenshot screen|save|window|snip`, com
  os atalhos no `config.lua` (o recorte chega na 18.3).
- O clover passa a ser dono da área de transferência quando copia uma imagem
  (`image/png`); os apps colam normalmente, e copiar outra coisa troca o conteúdo.
- `ui-test.py`: o envio de comandos espera até 10 s o clover ler o anterior (antes, com
  a máquina ocupada na partida, um comando podia se perder).
- Testes: cenário novo `54-print-keys`; `25-shortcuts` com as linhas novas da lista.

## v0.15.2 — 2026-12-11
Captura de tela pelo protocolo `wlr-screencopy` (subetapa 18.1, decisão D28).
- O `grim`, o OBS e o `xdg-desktop-portal-wlr` capturam a tela: o monitor inteiro ou um
  pedaço, com ou sem a seta, no tamanho em pixels físicos (125% inclusive).
- `copy_with_damage` (o do compartilhamento de tela) espera a tela mudar e manda as
  áreas que mudaram; o primeiro pedido de cada app sai na hora, mesmo com a tela parada.
- Pedidos com buffer errado, de monitor que saiu ou com a tela bloqueada recebem
  `failed`. Chave nova `general.screen_capture` (padrão `true`) para impedir os apps
  de capturar.
- A captura é desenhada numa textura fora da tela, igual nos três backends.
- Testes: `clover-testclient --screencopy`, comandos `expect-png` e `expect-size` no
  `ui-test.py`, cenário novo `53-screencopy` e o tamanho em 125% no `51-fractional`.

## v0.15.1 — 2026-12-10
Mudança OpenSpec `daily-use-essentials` arquivada em
`openspec/changes/archive/2026-12-10-daily-use-essentials`. Especificações principais
novas: `clipboard`, `display-scaling`, `media-keys`, `power-idle` e
`window-activation`; `panel-tray` e `settings-app` atualizadas. Sem mudança de código.

## v0.15.0 — 2026-12-10
Etapa 17 concluída: uso diário (inatividade, teclas de mídia, seleção do meio, ativação
de janelas e escala fracionária, v0.14.2 a v0.14.7). Mais nesta versão:
- **Campos de texto com cursor e seleção** em todos os apps do clover, como no
  Windows: o clique põe o cursor no lugar, arrastar ou Shift+setas selecionam,
  Home/End, Delete, Ctrl+A, Ctrl+C e Ctrl+X copiam o trecho selecionado, Ctrl+V cola no
  cursor; texto comprido anda para mostrar o cursor. Antes o texto entrava sempre no
  fim e Ctrl+C copiava o campo inteiro.
- **Seleção do botão do meio nos campos** (fecha a 17.3): o trecho selecionado vira a
  seleção do botão do meio, e o clique do meio cola no lugar do clique. Campos de
  senha nunca publicam.

## v0.14.7 — 2026-12-10
Configurações: Power & sleep e brilho (subetapa 17.6).
- Página nova **System > Power & sleep** (`clover-settings power`): depois de quanto
  tempo a tela apaga e o computador suspende, na tomada e (só com bateria) na bateria.
  Listas de 1 minuto a 5 horas e "Never", como no Windows 10; um valor do `config.lua`
  fora da lista aparece como "7 minutes", com "Set in config.lua". A busca acha por
  power, sleep, screen, suspend e battery.
- **Display > Brightness and color**: "Change brightness" de 1 a 100%, só com luz de
  fundo controlável; acompanha as teclas de brilho (relido a cada 1 s).
- O "Battery settings" do painel da bateria e o "Open Power settings" do clique direito
  abrem a página nova (antes abriam a Display).
- Teste: `CLOVER_FAKE_BRIGHTNESS=0` simula um computador sem luz de fundo.

## v0.14.6 — 2026-12-10
Escala fracionária real (subetapa 17.5).
- O clover oferece o protocolo **fractional scale**: cada app recebe a escala do
  monitor que mostra a maior parte da janela (125% = 150/120) e pode desenhar no tamanho
  exato dos pixels. Apps sem o protocolo continuam como antes (escala inteira reduzida).
- **Apps do clover nítidos em 125%/150%/175%**: o `clover-ui` desenha a imagem no
  tamanho físico (800×600 a 125% = 1000×750) e diz o tamanho lógico pelo `viewporter`.
- **Bordas sem fresta**: as bordas das molduras, do tiling e do contorno do Aero Snap
  arredondam cada lado para um pixel inteiro; em 125% a borda esquerda da janela
  deixava 1 px do papel de parede entre ela e o app.
- O `clover-testclient` ganhou `--report-scale ARQUIVO`.

## v0.14.5 — 2026-12-10
Ativar janela pelo `xdg-activation` (subetapa 17.4).
- Um app pode trazer uma janela para a frente (ex.: o navegador já aberto quando o
  terminal abre um link). Com permissão, o clover troca para a área de trabalho da
  janela, restaura se estiver minimizada, põe na frente e dá o foco (float e tiling).
- **Permissão**: o código vale 10 s e uma vez só, e tem que ter sido criado pelo clover
  para um programa que ele abriu ou por um app com o foco, junto de um clique ou tecla
  recente. Assim uma janela em segundo plano não rouba o foco enquanto se digita.
- **Sem permissão**: nada muda de lugar e o botão da janela no painel fica laranja
  (`theme.colors.attention`, `#CA5010`), fixo, até a janela ganhar o foco.
- Todo programa aberto pelo clover recebe um código em `XDG_ACTIVATION_TOKEN`.
- Comando de teste `activate TITULO valid|invalid`.

## v0.14.4 — 2026-12-10
Seleção do botão do meio (subetapa 17.3, parte do protocolo e do terminal).
- O clover oferece o protocolo **primary selection**: o texto selecionado num app cola
  com o **clique do meio** em outro, separado da área de transferência (Ctrl+C/Ctrl+V).
  Quando o app dono fecha, a seleção fica vazia.
- **`clover-terminal`**: o que se seleciona com o mouse (arrastar ou duplo clique) vira a
  seleção; o clique do meio cola, com os marcadores do bracketed paste quando o programa
  pede (nvim).
- **`clover-ui`**: `ui.set_primary(texto)`, `ui.request_primary_paste()` e
  `Input::primary_pasted` para os apps.
- `general.primary_selection = false` desliga: os apps do clover param em até 1 s e o
  protocolo some no próximo início do clover.
- Ainda não: os campos de texto do `clover-ui` (não têm cursor nem seleção).

## v0.14.3 — 2026-12-10
Apagar a tela e suspender por inatividade (subetapa 17.2).
- **Monitores apagam** depois de `power.*.screen_off` minutos sem teclado nem mouse
  (padrões: 10 na tomada, 5 na bateria) e o computador **bloqueia e suspende** depois de
  `power.*.sleep` minutos (30 e 15). 0 = nunca. Na sessão de verdade o monitor é
  desligado; no `--winit`, a imagem fica preta.
- **Acordar**: qualquer tecla, clique, rodinha ou movimento acende os monitores; a
  tecla ou o clique que acordou não chega aos apps nem aciona atalhos, e a seta fica
  onde estava.
- **Apps que pedem a tela acesa** (protocolo idle-inhibit: players de vídeo, chamadas)
  seguram o apagar e o suspender enquanto estiverem visíveis.
- **Aviso de inatividade para os apps** (ext-idle-notify, versões 1 e 2): o `swayidle`
  e parecidos funcionam.
- O **Sleep do menu Iniciar** passa pelo `clover-system` (nos testes, só anota; antes
  rodava o `systemctl suspend` de verdade).
- Na tela de login os monitores apagam, mas nada suspende.
- Comando de teste `idle-for SEGUNDOS`; o `clover-testclient` ganhou `--inhibit-idle`
  e `--idle-notify MS`.

## v0.14.2 — 2026-12-10
Teclas de som, mídia e brilho com o aviso na tela do Windows 10 (subetapa 17.1, plano
`openspec/changes/daily-use-essentials`).
- **Teclas do teclado**: `XF86AudioRaiseVolume`/`LowerVolume`/`Mute` (±2%, mudo),
  `XF86AudioMicMute`, `XF86AudioPlay`/`Pause`/`Next`/`Prev`/`Stop` (pelo `playerctl`) e
  `XF86MonBrightnessUp`/`Down` (±10%, nunca abaixo de 1%, pelo `brightnessctl`). Vêm
  ligadas no conjunto `global` dos atalhos (valem nos dois modos) e podem ser trocadas
  como qualquer atalho (ações novas: `volume up|down|mute`, `mic mute`,
  `media play_pause|pause|next|prev|stop`, `brightness up|down`).
- Funcionam também com a **tela bloqueada** e na tela de login.
- **Segurar** uma tecla de volume ou brilho repete a mudança (no ritmo de
  `input.keyboard.repeat_delay`/`repeat_rate`).
- **Aviso na tela (OSD)**: um quadro escuro no canto de cima à esquerda com o número, a
  barra na cor de destaque e o alto-falante (ou o sol); some 2 s depois da última tecla,
  sem animação. O painel de volume aberto acompanha as teclas.
- Configuração nova (ainda sem uso nesta versão; ver as próximas): `power`,
  `general.primary_selection` e `theme.colors.attention`.
- `tools/install.sh` instala o `brightnessctl` e o `playerctl`. Comandos de teste
  `press`, `hold` e `unhold` (teclas pelo caminho de verdade).

## v0.14.1 — 2026-12-10
Correções do primeiro teste da área de trabalho e uma revisão de cobertura de tudo.
- **Cliques que paravam de chegar aos apps** (no `--winit` dentro de outro desktop):
  quando a janela do clover perdia o foco com o Super ou o Alt apertado, o clover
  achava que a tecla continuava apertada, e todo clique numa janela virava "mover
  janela" — os menus do gerenciador de arquivos não abriam, as Configurações não
  respondiam e o X não fechava. Agora, ao perder o foco (e ao trocar de console na
  sessão de verdade), todas as teclas são soltas.
- **Volume**: arrastar o controle do painel funciona (só o clique funcionava); a
  rodinha muda conforme a distância (o touchpad não dispara mais o volume); as
  mudanças rápidas são gravadas em ordem, sempre a última (no painel e nas
  Configurações).
- **Clique fora do menu Iniciar ou de um painel aberto** só fecha: não clica mais na
  janela de baixo nem abre o menu da área de trabalho.
- **Botões da barra de título**: apertar, arrastar para fora e soltar não fecha nem
  maximiza (como no Windows).
- **Foco que segue o mouse** não troca de janela com o mouse em cima do menu Iniciar,
  de um painel ou de um aviso, nem tira o teclado de um lançador (wofi, fuzzel).
- **Áreas de trabalho no tiling**: janelas flutuantes e em tela cheia voltam ao trocar
  de área (sumiam). O Alt+Tab só mostra as minimizadas da área atual.
- Tocar o Super com a tela bloqueada não abre mais o menu Iniciar escondido.
- **Deslizantes, barras de rolagem e bordas de redimensionar** respondem a um clique
  rápido ou ao toque do touchpad (só respondiam ao botão segurado).
- **Rodinha** numa lista dentro de outra área com rolagem rola só a de dentro.
- **Configurações**: não apagam mais o que outros programas gravaram no
  `settings.lua` (gravavam por cima a cópia lida na abertura) e acompanham mudanças
  nos dois arquivos; **"One picture per display"** agora deixa escolher a imagem de
  cada monitor; ligar o Wi-Fi já traz a lista de redes.
- **Gerenciador de arquivos**: a lista rola para acompanhar o escolhido pelas setas,
  Home/End, a busca ("mostrar na pasta") e a pasta nova; mandar para a lixeira
  arquivos de outro disco (pendrive, outra partição) funciona (antes: "Invalid
  cross-device link"), e um erro não deixa mais um item fantasma na lixeira; apagar
  de vez e esvaziar a lixeira não travam a janela; a borda da coluna pega o clique
  inteira (metade dela ordenava pela coluna seguinte).
- **Tela de login**: o campo da senha já começa com o foco (e a cada troca de conta).
- Testes: comandos novos nos cenários (`scroll`, `key-down`, `release-keys`);
  cenários `43-stuck-keys`, `44-input-edges`, `45-settings-pages` (Mouse, Keyboard,
  Multitasking, Sound e uma imagem por monitor) e `46-files-keyboard`; o arrasto do
  volume no `19-indicators`; o `20-greeter` digita a senha sem clicar no campo.

## v0.14.0 — 2026-12-10
- **Área de trabalho ativa** (16.3, decisão D27): os ícones da pasta Desktop por cima
  do papel de parede, como no Windows 10 sem efeitos visuais. App novo
  `clover-desktop`, que o clover inicia sozinho, um por monitor (os ícones ficam no
  principal), na camada de fundo da tela:
  - o **Trash** primeiro e os arquivos e pastas da pasta Desktop (`XDG_DESKTOP_DIR`,
    ou `~/Desktop`, criada se faltar), sem os escondidos; fotos com miniatura;
    atalhos de app (`.desktop`) com o nome e o ícone do app; nome em até 2 linhas;
  - **seleção**: clique, Ctrl, Shift, Ctrl+A, retângulo a partir do vazio (só o
    contorno; com Ctrl soma); clique no vazio limpa;
  - **abrir** com duplo clique ou Enter: pastas e o Trash no gerenciador de arquivos,
    arquivos no app padrão, atalhos rodam o app;
  - **arrastar** para organizar (célula livre mais perto, ou o ponto exato sem "Align
    icons to grid"); os lugares ficam em `desktop-icons.txt` ao lado do `config.lua`;
    soltar em cima de uma pasta move para ela, em cima do Trash manda para a lixeira;
    arrastar para outras janelas e receber de outros apps pelo arrastar e soltar do
    Wayland;
  - **renomear** no lugar (F2: o nome sem a extensão escolhido; aviso de nome
    repetido), **Delete** (lixeira), **Shift+Delete** (apaga de vez, com pergunta),
    **Ctrl+Z**, **Ctrl+C/X/V** (o mesmo formato do gerenciador de arquivos), **F5**;
  - **menus do botão direito**: no vazio (View, Sort by, Refresh, Paste, Undo, New >
    Folder/Text Document, Display settings, Personalize), num ícone (Open, Open
    with..., Cut, Copy, Delete, Rename, Properties) e no Trash (Open, Empty Trash).
    View e Sort by gravam no `settings.lua`; o que está fixado no `config.lua` fica
    apagado.
- **Para desligar**: `desktop = { icons = false }` no `config.lua` (a área de trabalho
  volta a ser só o papel de parede). Opções novas da seção `desktop`: `icons`,
  `show_icons`, `icon_size` (`large`, `medium`, `small`), `auto_arrange`,
  `align_to_grid`, `sort_by` (`name`, `size`, `type`, `modified`), `show_trash`.
- `clover-files`: a parte sem tela virou biblioteca (`clover_files::...`) e ganhou
  `clover-files --properties <caminho>` (só a caixa de propriedades).
- `clover-ui`: `run_layer` (um app numa camada da tela, pelo layer-shell),
  `App::clear_color` (`None` = fundo transparente) e o ponto de "escolhida" nos menus
  (`MenuItem::dot`).
- Testes de tela: a área de trabalho fica desligada nos cenários (`CLOVER_DESKTOP=0`),
  menos no novo `42-desktop` (dois monitores).
- OpenSpec: a mudança `tray-win10-flyouts` foi arquivada (specs `panel-tray` e
  `notification-server` em `openspec/specs/`).

## v0.13.2 — 2026-12-10
- **Bandeja do painel como no Windows 10** (16.2):
  - **painel de rede** (clique no ícone de rede): as redes Wi-Fi (a em uso primeiro,
    "Secured"/"Connected"), conectar e desconectar, a **senha digitada no próprio
    painel** (pontos; Enter, Esc), o aviso "Can't connect to this network", os botões
    rápidos **Wi-Fi** e **Airplane mode** e o link "Network & Internet settings";
  - **modo avião**: desliga os rádios (`nmcli radio all off`) e o Bluetooth; o ícone
    de rede do painel vira o avião;
  - **painel da bateria**: porcentagem grande, o tempo restante ("2 h 30 min
    remaining"), "Charging" ou "Fully charged" e o link "Battery settings";
  - **menus do clique direito** na rede, no volume (Mute/Unmute) e na bateria; o
    **menu do Bluetooth** (clique esquerdo ou direito) liga e desliga o Bluetooth;
  - **seta "^" dos ícones escondidos**: os ícones dos apps ficam numa caixinha
    (fileiras de 5), menos os fixados em `panel.tray_pinned`; o log mostra o id de
    cada ícone novo ("tray: new icon <id>");
  - **notificações**: servidor próprio (`clover-notify`, decisão D26), avisos no canto
    (até 3, somem depois de `notifications.timeout` segundos, param com o mouse em
    cima, botões de ação, ×) e a **Central de Ações** (ícone à direita do relógio):
    notificações agrupadas por app, "Clear all notifications" e os botões rápidos
    Network, Bluetooth, Airplane mode, **Focus assist** (gravado no `settings.lua`),
    Tiling e All settings;
  - um painel aberto por vez: abrir um fecha o outro (calendário e menu Iniciar
    inclusive).
- **Atenção**:
  - o padrão de `panel.right` ganhou `notifications` (depois de `clock`). Quem fixou
    `panel.right` no `config.lua` precisa acrescentar o item para ver a Central;
  - os ícones dos apps agora ficam atrás da seta por padrão; `panel = {
    tray_overflow = false }` volta ao jeito antigo;
  - o clique esquerdo no ícone de rede abre o painel de rede (as Configurações ficam
    no menu do botão direito).
- Opções novas: `panel.tray_overflow`, `panel.tray_pinned`, `notifications.timeout`,
  `notifications.focus_assist`.
- A senha do Wi-Fi vai ao `nmcli` pela entrada padrão (`nmcli --ask`), nunca na linha
  de comando (onde apareceria no `ps`).
- `clover-draw`: texto em negrito pela família (`text::bold`, `"sans-serif:bold"`).
- Cenários novos `40-tray-flyouts` e `41-notifications`; `12`, `19` e `26` com as
  posições novas do painel (o ícone da Central ocupa 40 pontos à direita do relógio).

## v0.13.1 — 2026-12-09
- **Configurações com o visual do Windows 10** (16.1):
  - página inicial **"Windows Settings"** (ao abrir sem página): busca "Find a
    setting" e a grade das categorias System, Devices, Network & Internet,
    Personalization, Apps e Accounts, com ícone e descrição;
  - dentro de uma categoria, o painel da esquerda tem voltar (←), Home, a busca, o
    nome da categoria e as subpáginas com ícone; a busca acha páginas pelo nome e
    por palavras-chave ("wallpaper", "wifi", "tiling"...), Enter abre, Esc apaga;
  - Personalization em quatro subpáginas (Background, Colors, Taskbar, Fonts, sem
    abas); Network & Internet em Status e Wi-Fi; "Windows" agora é **Multitasking**
    e "Shortcuts" é **Keyboard shortcuts**;
  - seções com subtítulo e o bloco **"Related settings"** com links no fim das
    páginas;
  - ícones desenhados por código (`clover-draw::settings_icons`, D8).
- **Muda**: `clover-settings` sem argumento abre a página inicial (antes, Display).
  Os nomes antigos da linha de comando continuam; novos: `home`, `wifi`,
  `background`, `colors`, `taskbar`, `fonts`, `multitasking`.
- `clover-ui`: `ui.settings_icon`.
- **OpenSpec** no projeto (`openspec/`): o plano desta mudança e os das próximas
  (`tray-win10-flyouts`, `desktop-icons`).
- Cenário novo `39-settings-home`; `16-settings`, `25-shortcuts` e `09-start-menu` com as posições
  novas.

## v0.13.0 — 2026-12-09
- **Etapa 15 concluída** (gerenciador de arquivos no estilo do Explorer++).
- **Gerenciador de arquivos: ferramentas** (15.8):
  - menu **Tools**: Search... (Ctrl+F: nome por curinga, atributo — pasta, arquivo,
    oculto, programa, só leitura, link —, subpastas, maiúsculas; resultados na
    caixa, numa thread, com Stop; o duplo clique abre a pasta com o item escolhido),
    Customize Colors... e Options...;
  - menu **Actions**: Split File... (partes `nome.001`, `nome.002`... do tamanho
    escolhido), Merge Files... (na ordem do nome, dá para mudar) e Destroy Files...
    (escreve por cima 1, 3 ou 7 vezes, troca o nome e apaga; links: só o link);
    rodam numa thread, com a mensagem na barra de status;
  - menu **File**: Save Folder Listing... (tabela de texto com nome, tipo, tamanho,
    data e totais) e Set Permissions and Dates... (vários itens de uma vez; só o que
    foi mexido muda);
  - **cores por regra**: `files.color_rules = { "*.rs;*.toml = #DEA584",
    "[executable] = #6BCB77" }` (a primeira que casa vence), editáveis em Tools →
    Customize Colors;
  - **opções gravadas no `settings.lua`** (D15): onde a janela abre, abas da última
    vez, ocultos e as partes da janela; as partes ligadas/desligadas pelo menu View e
    o Ctrl+H também são lembrados (opções novas `files.toolbar`, `address_bar`,
    `folders`, `display_window`, `status_bar`, `color_rules`). O que o `config.lua`
    define não é mudado.
  - Open Terminal Here e Copy Folder Path / Copy File Paths já existiam (15.2).
- `clover-config`: `settings::is_fixed` e `settings::save_one` (grava uma opção sem
  passar por cima do `config.lua`), usados também pelas Configurações.
- Cenário novo `38-files-tools`.

## v0.12.14 — 2026-12-09
- **Gerenciador de arquivos: favoritos e barras** (15.7):
  - menu **Bookmarks**: Bookmark This Tab... (Ctrl+D, com nome e pasta), Bookmark
    All Tabs (só as pastas que ainda não são favoritos), Manage Bookmarks...
    (Ctrl+Shift+B: reordenar, renomear, trocar a pasta, apagar) e a lista dos
    favoritos;
  - **barra de favoritos**: clique vai para a pasta, botão do meio abre numa aba
    nova, botão direito abre/edita/apaga;
  - **barra de discos**: um botão por disco (os mesmos de This PC);
  - **barra de programas**: botões com nome e comando; clicar roda o comando na
    pasta mostrada, com os itens escolhidos no fim (aspas valem para espaços);
    criar, editar, mover e apagar pelo botão direito;
  - as três barras ligam em View → Toolbars ou pelo `config.lua`
    (`files.bookmarks_bar`, `files.drives_bar`, `files.application_bar`; padrão
    desligadas, como no Explorer++);
  - favoritos e programas ficam em `~/.local/share/clover/files-bookmarks` e
    `files-programs`;
  - botões "Add Bookmark" e "Manage Bookmarks" na barra principal.
- Cenário novo `37-files-bookmarks`.

## v0.12.13 — 2026-11-30
- Corrigido: os sliders das Configurações para campos inteiros (espaços entre janelas
  no tiling, atraso e velocidade da repetição do teclado) gravavam números com casas
  (`gaps_inner = 0.21`); o clover não conseguia ler o `settings.lua` e ignorava a
  configuração inteira. Agora gravam o número arredondado.

## v0.12.12 — 2026-11-29
- **Gerenciador de arquivos: seleção e filtro** (15.6): Invert Selection (Ctrl+I),
  Select All Of Same Type, Wildcard Select (Ctrl+Shift+A) e Wildcard Deselect
  (`*`, `?`, vários padrões com `;`), View → Filter... e Clear Filter (só os
  arquivos que casam aparecem; as pastas ficam; a barra de status avisa).
- `clover-ui`: quadro com tecla apertada ganha mais um desenho (antes, Enter fechando
  uma caixa de diálogo só aparecia na tela no próximo clique).
- Cenário novo `36-files-selection`.

## v0.12.11 — 2026-11-29
- **Gerenciador de arquivos: operações** (15.5):
  - **arrastar e soltar**: itens arrastados para uma pasta da lista ou da árvore são
    movidos (com Ctrl, copiados; na lixeira, apagados), com o contorno azul na pasta
    e "Move to ..." na barra de status; arrastar para fora da janela leva os arquivos
    para outro app pelo Wayland, e arquivos soltos por outros apps são copiados para
    a pasta onde caíram;
  - **Copy To Folder / Move To Folder** com uma árvore para escolher o destino;
  - **Delete Permanently** (Shift+Delete), com a pergunta;
  - **Paste Shortcut** (link simbólico, "nome - Shortcut") e **Paste Hard Link**;
  - **Undo** (Ctrl+Z): renomear, lixeira, nova pasta, copiar (as cópias vão para a
    lixeira), mover e atalhos; o menu diz o que vai desfazer;
  - **Properties** (Alt+Enter): nome, tipo, lugar, tamanho (pastas somadas numa
    thread, com quantos arquivos e pastas), datas, dono, grupo e as permissões, que
    dá para mudar (OK/Apply).
  - Barra de botões com Delete Permanently, Properties, Copy To e Move To.
- `clover-ui`: arrastar e soltar entre apps (`dnd.rs`: `ui.start_drag_files`,
  `Input::drag_over`, `Input::dropped_files`).
- Cenários novos `34-files-operations` e `35-files-dnd` (de uma janela para outra).

## v0.12.10 — 2026-11-28
- **Gerenciador de arquivos: abas como no Explorer++** (15.4):
  - menu da aba (botão direito): New Tab, Duplicate Tab, Open Parent in New Tab,
    Refresh, Rename Tab..., Lock Tab, Lock Tab and Address, Close Tab, Close Other
    Tabs, Close Tabs to the Right;
  - aba travada mostra um cadeado e não fecha (nem pelo botão do meio nem por "Close
    Other Tabs"); com o endereço travado, abrir outra pasta abre uma aba nova;
  - arrastar uma aba leva para outro lugar na barra;
  - as abas são lembradas ao abrir de novo (lugar, modo de visão, ordem, grupos,
    nome e travas), em `~/.local/state/clover/files-tabs`; opção nova
    `files.restore_tabs` (padrão `true`; com uma pasta na linha de comando, abre só
    ela).
- Corrigido antes de entrar: "Close Other Tabs" fechava o programa (a aba aberta
  apontava para um lugar que não existia mais).
- `tools/ui-test.py`: `XDG_STATE_HOME` na pasta do teste.
- Cenário novo `33-files-tabs`.

## v0.12.9 — 2026-11-28
- **Gerenciador de arquivos: modos de visão, colunas, ordem e grupos** (15.3):
  - os seis modos do Explorer++: Thumbnails (miniatura das fotos), Tiles (nome, tipo
    e tamanho ao lado do ícone), Icons, Small Icons, List (em colunas, rolando para
    os lados) e Details; pelo menu View → View Mode, pelo menu do fundo da lista e
    pelo botão "Views" da barra (anda em volta); cada aba tem o seu;
  - colunas novas: Date created, Permissions (`drwxr-xr-x`) e Owner; mostrar/esconder
    pelo botão direito no título ou pela caixa View → Select Columns... (com Move
    Up/Move Down e Reset); arrastar a borda do título muda a largura;
  - ordenar pelo clique no título (de novo, inverte; setinha na coluna) ou por View →
    Sort By; pastas sempre antes dos arquivos;
  - agrupar por nome, tipo, tamanho (Tiny, Small, Medium...) ou data (Today,
    Yesterday, Earlier this week...), em View → Group By;
  - setas andam pela grade (cima/baixo pulam uma linha; na List, esquerda/direita
    pulam uma coluna).
- `clover-ui`: `scroll_area_horizontal` (área que rola para os lados).
- Miniaturas guardadas por foto e tamanho (o painel de detalhes e o modo Thumbnails
  não apagam as do outro).
- Cenário novo `32-files-views`.

## v0.12.8 — 2026-11-28
- **Gerenciador de arquivos novo, no arranjo do Explorer++** (decisão D25), refeito do
  zero no lugar do Explorador do Windows 10:
  - barra de menus File, Edit, Selection, View, Go, Actions e Help (com atalhos à
    direita e as marcas de "ligado");
  - barra principal de botões com ícones desenhados por código (voltar, avançar,
    subir, árvore, recortar, copiar, colar, apagar, nova pasta, terminal, atualizar,
    aba nova);
  - barra de endereço com o caminho inteiro (Ctrl+L, Alt+D ou F4 para digitar outro);
  - árvore de pastas à esquerda (Home, This PC com os discos, Trash), com a borda
    arrastável, que abre o caminho até o lugar mostrado;
  - abas em cima da lista ("+", "×", botão do meio, Ctrl+T/W, Ctrl+Tab, Ctrl+1..9);
  - lista em detalhes (Name, Type, Size, Date modified; na lixeira, Original
    location), setas, Home e End;
  - painel de detalhes (display window) com o ícone grande ou a miniatura da foto,
    o espaço livre do disco, e a barra de status com o espaço livre;
  - menus de contexto na lista e na árvore, caixa de pergunta antes de apagar de vez.
- Atalhos: Alt+setas, Backspace, F5, F2, Delete, Ctrl+C/X/V, Ctrl+A, Ctrl+Shift+N,
  Ctrl+H (mostrar ocultos), Ctrl+N (nova janela).
- Saiu a opção `files.quick_access` (o Explorer++ usa favoritos, que chegam na 15.7);
  `files.start = "quick_access"` antigo abre a pasta pessoal.
- `clover-ui`: os painéis arrastáveis começam embaixo do que já foi desenhado;
  `ui.tool_icon`, `ui.is_focused`, `ui.clear_focus`. `clover-draw`: os ícones de barra
  de ferramentas (`tool_icons`).
- `tools/ui-test.py`: `expect-file ARQUIVO` sem texto só confere que o arquivo existe.

## v0.12.7 — 2026-11-28
- Começa a etapa 15: o gerenciador de arquivos novo, no estilo do Explorer++ (decisão
  D25).
- `clover-ui` ganha o que o Explorer++ precisa, desenhado dentro da janela:
  - **camadas por cima** (`ui.overlay`): o mouse em cima de um menu ou de uma caixa
    de diálogo não chega ao que está embaixo; com uma camada modal aberta, um clique
    fora só fecha o menu;
  - **menus** (`MenuState`, `MenuItem`): barra de menus (o mouse troca de menu com um
    aberto), menu de contexto no botão direito (`ui.right_clicked`), submenus, marca
    de "ligado", atalho à direita, itens apagados; setas, `Enter` e `Esc`;
  - **caixa de diálogo** (`ui.dialog`) com a barra de título preta e o fechar vermelho;
  - **painéis presos às bordas** (`bottom_panel`) e com divisor arrastável
    (`resizable_sidebar`, `resizable_bottom_panel`).
- Galeria de widgets com a página "Menus" (cenário `15-ui-gallery`).

## v0.12.6 — 2026-11-28
- **Novo nome: Clover** (trevo de quatro folhas; antes `olwm`, decisão D24). Crates,
  programas (`clover`, `clover-files`, `clover-terminal`...), pasta de configuração
  (`~/.config/clover`), variáveis (`CLOVER_*`), sessão (`clover.desktop`,
  `clover-session`) e PAM (`/etc/pam.d/clover`).
- Botão Iniciar com um trevo de quatro folhas desenhado por código, no lugar do anel.
- Código publicado em `github.com/fabioaacarneiro/clover`.

## v0.12.5 — 2026-11-28
- **As peças do compositor também pela placa de vídeo** (decisão D23): barras de
  título (float e tiling), painel, controle de volume, menu Iniciar, calendário, menu
  da bandeja, Alt+Tab e tela de bloqueio são descritos em listas de desenho
  (`clover-draw`) e viram elementos da placa (`clover/src/list_render.rs`): retângulos
  de cor sólida direto na placa; cada texto e cada símbolo vira uma textura uma vez
  só e é reaproveitado (antes, a peça inteira era redesenhada no processador a cada
  mudança de cursor em cima dela). Identificadores estáveis: a tela só redesenha o
  que mudou. Elemento próprio `PieceTexture` para a textura cair no pixel exato
  (texto nítido em escala 1,25).
- Ficam no processador, de propósito: o papel de parede (desenhado uma vez por
  troca) e a seta do mouse (plano próprio da placa).

## v0.12.4 — 2026-11-28
- **Os apps do clover desenham pela placa de vídeo** (decisão D23): `clover-ui/src/gpu.rs`,
  OpenGL ES 2 pelo EGL (`khronos-egl` carregando a libEGL na hora, `wayland-egl`,
  `glow`). Retângulos direto na placa; texto e letras do terminal rasterizados uma vez
  num atlas e só copiados depois; ícones como texturas guardadas pelo conteúdo;
  áreas que rolam com a tesoura da placa. Vale para Configurações, arquivos, central
  de apps, terminal, janela de senha e tela de login.
- Plano B automático: sem placa (ou com `CLOVER_UI_SOFTWARE=1`), a mesma lista é
  desenhada no processador. O log do app diz qual ("drawing on the GPU").
- Cenário novo `31-ui-software` (a galeria pelo plano B). Todos os outros cenários
  agora conferem os pixels desenhados pela placa.

## v0.12.3 — 2026-11-28
- Começo do desenho pela placa de vídeo (decisão D23): `clover-draw::draw_list` — a
  tela vira uma lista de pedidos (retângulos, texto, imagens, máscaras, recortes) e
  `DrawList::paint` desenha a mesma lista no processador (plano B e testes). O
  `clover-ui` e o terminal passam a gravar na lista; por enquanto a janela ainda pinta
  no processador.
- `Text::measure` guarda as medidas (os widgets medem os mesmos rótulos a cada
  quadro); `Text::mask` (uma linha como máscara, para o atlas da placa).
- Corrigido: dentro de uma área que rola (listas do gerenciador de arquivos,
  Configurações), o mouse descontava a rolagem duas vezes — depois de rolar, o
  clique caía na linha errada.

## v0.12.2 — 2026-11-28
- **linux-dmabuf**: apps que desenham na placa de vídeo (Firefox, Chromium, Electron,
  jogos, players de vídeo) entregam o quadro direto da placa ao compositor. Antes, sem
  o protocolo, o Mesa desses apps caía no llvmpipe (OpenGL emulado no processador).
  O clover anuncia os formatos e a placa (render node, versão 4 do protocolo) nos três
  backends.
- `tools/ui-test.py`: `require PROGRAMA` (pula o cenário sem ele) e `expect-file-not`.
- Cenário novo `30-gpu-apps` (`eglinfo` usando a placa, não o llvmpipe; engrenagens
  do `es2gears_wayland` na tela).

## v0.12.1 — 2026-11-19
- Notas para agentes: conferir o código de saída do `tools/check.sh` antes do commit.

## v0.12.0 — 2026-11-19
- **Etapa 14 concluída** (terminal; MINOR = 12 etapas fechadas).
- Terminal: **ligaduras** opcionais (`ligatures = true` no `terminal.lua`): trechos de
  símbolos seguidos (`->`, `!=`, `===`, `<=`, `=>`...) com o mesmo estilo são
  desenhados de uma vez pela fonte, que junta os que ela conhece (JetBrains Mono,
  Fira Code...). Desligadas por padrão.
- `clover-draw`: `Text::text_mask` (um texto inteiro numa máscara).

## v0.11.0 — 2026-11-19
- **Etapa 8 concluída** (papel de parede; MINOR = 11 etapas fechadas).
- Backend sem tela com vários monitores: `CLOVER_HEADLESS_OUTPUTS=2` cria monitores lado
  a lado (`HEADLESS-1`, `HEADLESS-2`...); a captura junta todos numa imagem.
- Cenário novo `29-multi-monitor`: papel de parede `per_output` (um em cada),
  `span` (um só cobrindo os dois) e `same` (o mesmo em cada).

## v0.10.0 — 2026-11-19
- **Etapa 11 concluída** (central de apps; MINOR = 10 etapas fechadas).
- **Agente do polkit** (decisão D22), crate novo `clover-polkit`:
  `clover-polkit-agent` (registrado no polkit pelo D-Bus do sistema; o clover o inicia na
  sessão) e a janela `clover-polkit-dialog` ("Do you want to allow this action?": a
  mensagem, o comando que vai rodar como root, a ação, o usuário — menu suspenso
  quando o grupo de administradores tem mais de um —, a senha, Yes/No; senha errada
  avisa e deixa tentar de novo). A senha vai direto para o `polkit-agent-helper-1`.
- Central de apps: instalar, remover e "Update everything" **sem terminal** pelo
  `pkexec` (apt-get/dnf/pacman/zypper sem perguntas), com o andamento na tela e o
  botão "Install" virando "Remove" no fim; falhou, "Run in terminal instead".
- `tools/install.sh` instala os dois programas novos.
- Cenário novo `28-polkit` (pedido por `gdbus call`, senha errada e certa, Esc
  cancela).

## v0.9.0 — 2026-11-19
- **Etapas 5 (toolkit) e 9 (Configurações) concluídas** (MINOR = 9 etapas fechadas:
  0, 1, 3, 4, 5, 6, 7, 9, 10).

## v0.7.3 — 2026-11-19
- `clover-ui`: widgets novos — **abas** (`tabs`, sublinhado na cor de destaque), **menu
  suspenso** (`dropdown`, a lista abre embaixo com rolagem), **linha de árvore**
  (`tree_node`, setinha que abre/fecha) e **seletor de arquivo** (`FileChooser`, como
  um diálogo dentro da janela: Up, pastas, duplo clique, Open/Cancel). Galeria com a
  página "Choosers".
- Configurações → Personalization em abas (Background, Colors, Taskbar, Fonts):
  - "Browse" escolhe o papel de parede num seletor (começa em `~/Pictures`);
  - aba **Fonts**: a fonte da interface num menu suspenso (as instaladas, pelo
    `fc-list`, depois das genéricas sans-serif/serif/monospace) e o tamanho.
- `tools/ui-test.py`: `$RUNTIME` também nas linhas `write`.

## v0.7.2 — 2026-11-19
- **layer-shell** (wlr-layer-shell): programas de terceiros presos às bordas da tela
  funcionam no clover — avisos (mako, dunst), lançadores (wofi, fuzzel), barras (waybar),
  papéis de parede (swaybg). Ordem de desenho: menus do clover → Overlay → painel → Top
  → janelas → Bottom → Background → papel de parede do clover. A borda reservada por uma
  barra ("zona exclusiva") vale para maximizar, Aero Snap e tiling. O mouse chega à
  superfície da frente; quem pede o teclado só para si (lançadores) recebe o foco ao
  aparecer, e as outras ao serem clicadas; ao fechar, o foco volta para a janela.
- `clover-testclient --layer CAMADA [--anchor ...] [--exclusive N] [--keyboard ...]`.
- Cenário novo `27-layer-shell`.

## v0.7.1 — 2026-11-19
- Gerenciador de arquivos refeito pela imagem do Explorador do Windows 10 escuro que o
  usuário mandou:
  - faixa de opções **recolhida** (só as abas; clicar numa aba abre a faixa, que fecha
    depois de usar um botão; a setinha da direita deixa sempre aberta); aba
    **Computer** em This PC (Open Settings, Apps & features);
  - barra de endereço com `›` antes de cada parte, botão de recarregar e busca com
    lupa; Ctrl+L para digitar o caminho (aceita `~`, "This PC", "Quick access");
  - **abas de pastas** (cada uma com o seu histórico): "+", Ctrl+T, Ctrl+W, "×" e botão
    do meio para fechar; soltar itens arrastados numa aba move para a pasta dela;
  - tela **This PC** (o lugar onde a janela abre, opção `files.start`): grupos
    "Folders", "Devices and drives" e "Network locations" (fecham pelo título), os
    discos com a barra azul de espaço usado (vermelha acima de 90%) e
    "X free of Y";
  - **Quick access** com as pastas fixadas (alfinete no painel; "Pin to Quick access"
    fixa/tira; grava `files.quick_access` no `settings.lua`) e a tela "Frequent
    folders";
  - painel com Quick access, This PC (pasta pessoal, pastas do usuário, discos) e
    Trash; cores do Explorador escuro (lista `#202020`, painel `#191919`, abas em
    preto); barra de estado `12 items │ 1 item selected │`.
- Opções novas no `config.lua`: `files.start`, `files.quick_access`, `files.show_hidden`.
- `clover-ui`: barra de rolagem (cinza, arrastável) nas áreas que rolam; campo de texto
  sem moldura (`text_input_frameless`).
- Testes: discos inventados com `CLOVER_SYSTEM_BACKEND=fake`; cenários `17-files` (faixa
  recolhida, This PC com a barra, tirar do Quick access, abas) e `24-files-clipboard`
  refeitos para o layout novo.

## v0.7.0 — 2026-11-18
- **Etapa 6 concluída** (painel; MINOR = 7 etapas fechadas).
- Bandeja (StatusNotifierItem, decisão D21): crate novo `clover-tray` (zbus 5, API
  síncrona, em threads). O clover é o vigia (`org.kde.StatusNotifierWatcher`) e o
  anfitrião: os ícones dos apps aparecem no painel antes dos indicadores (do tema pelo
  nome, da pasta do app ou a imagem em pixels; os "Passive" ficam escondidos).
  Clique esquerdo ativa o app, o do meio faz a ação secundária e o direito abre o menu
  do app (dbusmenu), desenhado pelo compositor no estilo do Windows 10 escuro, com
  submenus ("‹ Back"), marcas e linhas desativadas; Esc ou clique fora fecha.
- `clover-draw`: `menu.rs` (menu de contexto), `image::from_rgba`, ícone da bandeja no
  painel.
- Testes: cada cenário roda num `dbus-daemon` próprio (nunca no D-Bus da sessão);
  comandos `right-click` e `middle-click`; exemplos `tray_testitem` e `tray_dump`;
  cenário novo `26-tray`.

## v0.6.3 — 2026-11-17
- Gerenciador de arquivos com a cara do Explorador do Windows 10 escuro: faixa de
  opções com as abas File (nova janela, abrir no terminal), Home (Clipboard, Organize,
  New, Open; na lixeira, Manage: Restore, Delete permanently, Empty trash) e View
  (Large icons/Details, Hidden items); barra com voltar/avançar/subir, o caminho em
  partes clicáveis (clicar no espaço livre deixa digitar) e a busca na pasta; painel de
  navegação com ícones (Quick access e as pastas do usuário, Trash, File system);
  lista compacta com divisórias no cabeçalho, tamanho à direita e cores de seleção do
  Explorador; barra de estado com os itens escolhidos e os botões dos dois modos;
  clicar no vazio tira a escolha.
- Ícones do tema **Win11** (decisão D20): `tools/install.sh` instala (versão fixa;
  `--no-icons` pula; `--uninstall` remove) e `theme.icon_theme` passa a ser
  `Win11-dark`. Pastas especiais (pessoal, Documents, Downloads, lixeira cheia/vazia),
  tipos de arquivo pela extensão (`kinds.rs`), ícones das ações na faixa. O painel e o
  menu Iniciar também passam a usar o tema.
- `clover_apps::find_icon` procura em todos os contextos do tema e segue `Inherits=`.
- `clover-draw`: `resvg` com `raster-images` (SVGs com imagem embutida).
- `clover-ui`: `ui.allocate_tight` (linhas coladas).
- `tools/install.sh --help` não imprime mais a linha `set -euo pipefail`.
- Cenários `17-files` e `24-files-clipboard` refeitos para o layout novo (com um tema
  de ícones falso conferindo que as pastas usam o tema).

## v0.6.2 — 2026-11-17
- `tools/install.sh`: não instala os pacotes `cargo`/`rustc` da distro quando já existe
  um `cargo` (no Debian eles conflitam com o pacote `rustup`, e o apt o removeria);
  para com aviso se o Rust for mais velho que 1.88.
- `rust-version` corrigido para 1.88 (o código usa `if let ... &&`, de 1.88).

## v0.6.1 — 2026-11-17
- Central de apps: catálogo da distro pelo `appstreamcli` (decisão D17): resultados com
  ícone (do cache do AppStream), nome e resumo, e o botão Install/Remove à direita;
  pacotes fora do catálogo continuam na lista (com a inicial no lugar do ícone);
  clicar num app abre os detalhes (ícone grande, descrição, categorias, pacote);
  página **Categories** (áudio e vídeo, desenvolvimento, jogos, gráficos...).
  "Instalado" vem do gerenciador (`dpkg-query` só com `ii`, `rpm -qa`, `pacman -Qq`).
- `clover-ui`: `ui.paragraph` (texto quebrado em linhas na largura).
- `tools/install.sh` instala o pacote `appstream`.

## v0.6.0 — 2026-11-17
- **Etapa 7 concluída** (menu Iniciar; MINOR = 6 etapas fechadas).
- Menu Iniciar: o botão de usuário abre uma caixinha como a do Windows 10 ("Change
  account settings" abre as Configurações em Accounts, "Lock", "Sign out"). A caixinha
  de energia e a de usuário são o mesmo código (`Popup` no `start_menu_layout.rs`).

## v0.5.0 — 2026-11-17
- **Etapa 4 concluída** (tiling i3; MINOR = 5 etapas fechadas).
- Configurações → Shortcuts: mudar a combinação ou a ação de um atalho, criar
  ("Add shortcut"), tirar ("Remove") e "Reset all to defaults", nos quatro conjuntos
  (os dois modos, float, tiling e o modo de redimensionar). Grava em `settings.lua`
  (`keys.tiling["Mod4+u"] = "..."`, `false` tira um padrão); o que o `config.lua`
  define aparece como "Set in config.lua". A combinação é conferida pelo mesmo leitor
  do clover (`clover_config::check_binding`).
- `clover-ui`: os campos de texto aplicam as teclas na ordem (`Input::typing`): vários
  BackSpace e letras no mesmo quadro davam errado (só um caractere era apagado).
- Cenários: comando `combo Mod4+y` (um atalho do clover, como apertar as teclas);
  cenário novo `25-shortcuts`.

## v0.4.0 — 2026-11-17
- **Etapa 10 concluída** (gerenciador de arquivos; MINOR = 4 etapas fechadas).
- `clover-files`: escolher vários itens (Ctrl+clique, Shift+clique, Ctrl+A); Cut, Copy e
  Paste (botões e Ctrl+X/C/V) copiando ou movendo numa thread, com "nome - Copy" ao
  colar na mesma pasta; arrastar itens para uma pasta da lista ou do acesso rápido
  (move; com Ctrl, copia; na lixeira, apaga); modo "Large icons" com miniaturas das
  fotos JPEG/PNG (numa thread); na lixeira, "Original location", Restore, Delete
  permanently e Empty trash (com pergunta). Título "Trash" na lixeira.
- `clover-ui`: a área de transferência leva listas de arquivos
  (`x-special/gnome-copied-files`, `text/uri-list`, recortar do KDE), para copiar e
  colar com outros gerenciadores de arquivos (`ui.copy_files`,
  `ui.request_paste_files`, `Input::pasted_files`); `ui.draw_image`; `ctrl_pressed`
  público.
- `clover-draw`: `image::thumbnail`.
- `tools/ui-test.py`: `png home/...` cria a imagem no HOME de teste.
- Cenário novo `24-files-clipboard`.

## v0.3.15 — 2026-11-17
Correções do primeiro teste na sessão de verdade (pela tela de login):
- Seta do mouse aos saltos (touchpad "absurdamente lento"): mexer o ponteiro não
  pedia um quadro novo, e a seta só andava quando outra coisa redesenhava a tela.
- Apps iniciados pelo D-Bus/systemd (gnome-terminal, Nautilus) não abriam: o clover
  agora publica `WAYLAND_DISPLAY`, `XDG_CURRENT_DESKTOP` etc. com
  `dbus-update-activation-environment --systemd` (`session_env.rs`, só na sessão DRM).
- `clover-session`: log em `~/.local/state/clover/session.log` (o anterior em `.old`);
  variáveis para Firefox, Electron (VS Code), Qt, SDL e Java usarem Wayland (sem o
  xwayland-satellite não há X11); D-Bus próprio com o script inteiro dentro dele.
- Vblank: a rede de segurança recomeçava a tela a cada segundo mesmo com o quadro
  normal em voo (quadro inteiro e troca de modo à toa). Agora só depois de 1 s sem
  vblank, soltando antes o quadro preso (`frame_submitted`).
- Log sem códigos de cor quando não vai para um terminal.

## v0.3.14 — 2026-11-16
- Terminal (subetapa 14.3): molduras (finas, grossas, duplas; as arredondadas saem
  retas), blocos, oitavos, sombreados e as setas do powerline desenhados por código no
  tamanho exato da célula (`boxdraw.rs`): as linhas do nvim, do `tree` e das barras de
  status se encostam sem fio entre as células. Ícones da Nerd Font vêm de qualquer fonte
  instalada que os tenha.
- `tools/install.sh` instala a JetBrainsMono Nerd Font (pacote no Arch; nas outras,
  baixada do lançamento oficial do Nerd Fonts) e `fontconfig`, `curl`, `xz`;
  `--no-nerd-font` pula; `--uninstall` remove.
- Cenário `22-terminal` confere as molduras emendadas e a seta do powerline.

## v0.3.13 — 2026-11-16
- Terminal (subetapa 14.5): seleção com o mouse (arrastar; duplo clique pega a palavra,
  caminhos inteiros; Shift seleciona mesmo com o mouse pedido pelo programa), copiar
  (`ctrl+shift+c`) e colar (`ctrl+shift+v`, entre marcadores quando o programa pede);
  o OSC 52 (`"+y` do nvim) vai para a área de transferência.
- `clover-ui`: área de transferência do Wayland para todos os apps (`ui.copy`,
  `ui.request_paste`, `Input::pasted`), lida e escrita em threads (sem `unsafe`); os
  campos de texto ganham Ctrl+V e Ctrl+C.
- **Segurança**: campo de senha `password_input` (mostra `•`, não copia). A tela de
  login e a senha do Wi-Fi nas Configurações mostravam a senha digitada em texto puro.
- Testes: capturas gravadas num arquivo temporário e renomeadas (o executor às vezes
  lia uma captura pela metade); `send-key ctrl+shift+c` (modificadores nos cenários). Cenário novo
  `23-terminal-clipboard` (copiar numa janela, colar em outra; OSC 52).

## v0.3.12 — 2026-11-16
- Etapa 14 (terminal, regra 16, decisão D19): `clover-terminal`, com o núcleo escrito do
  zero (inspirado no terminal do mide): parser VT500 (UTF-8, CSI, OSC), telas normal e
  alternativa, histórico, região de rolagem, cores de 16/256/24 bits, negrito, itálico,
  sublinhado (inclusive o curvo do nvim), caracteres largos, desenho de linhas do VT100,
  formatos do cursor, mouse (1000/1002/1003, SGR 1006), bracketed paste, foco (1004),
  títulos (OSC 0/2), OSC 52 lido, respostas (DA, DSR, DECRQM, cores OSC 10/11/12/4).
- Janela com desenho célula por célula e cache de caracteres; rodinha rola o histórico
  (ou manda ao programa / setas na tela alternativa); atalhos: fonte maior/menor,
  rolar página, nova janela na mesma pasta. Fecha quando o shell termina.
- `~/.config/clover/terminal.lua` (`clover_config::terminal`): fonte, tamanho, altura da
  linha, margem, tamanho inicial, histórico, shell, cursor, cores e atalhos;
  `clover-terminal --write-default-config` e `clover --write-default-config` criam o arquivo.
- `clover-terminal` é o primeiro terminal do `terminal = "auto"`, vem fixado no menu
  Iniciar (com Explorer e Settings) e é instalado pelo `tools/install.sh`.
- `clover-ui`: `Waker` (acordar a janela de outra thread), teclas completas
  (`KeyPress`), todos os botões do mouse, foco da janela e título que muda.
- `clover-draw`: máscara de um caractere (`glyph_mask`) e largura de célula.
- `tools/ui-test.py`: linha `write CAMINHO TEXTO`. Cenário novo `22-terminal`.
- `04-tiling` espera mais pelas janelas (falhava com a máquina ocupada).

## v0.3.11 — 2026-11-16
- Etapa 12.4 (bloqueio de tela): o compositor esconde as janelas e mostra o papel de
  parede, o relógio grande e o campo da senha (Windows 10); nenhum app recebe teclado
  nem mouse; a senha é conferida pelo PAM (`libpam.so.0` carregada na hora, sem o
  pacote de desenvolvimento) em segundo plano. Bloqueia com `lock` (`Super+L` no
  float), menu Iniciar → energia → Lock, e antes do Sleep.
- `clover-system::pam` (único lugar com chamadas a C, comentadas).
- `tools/install.sh` instala por padrão todas as dependências (compilar, login,
  rede, Bluetooth, som, fontes, Xwayland) e o xwayland-satellite; `--no-deps`,
  `--no-x11`; instala o `/etc/pam.d/clover`.
- Cenário novo `21-lock`.

## v0.3.10 — 2026-11-16
- Etapa 13 (instalação): `tools/install.sh` compila e instala os programas, o
  `clover-session`, a sessão (`wayland-sessions/clover.desktop`), os `.desktop` dos apps
  (Settings, File Explorer, App Center — aparecem no menu Iniciar) e o exemplo do
  greetd; `--deps` (apt/dnf/pacman), `--greetd` (com backup do arquivo anterior),
  `--x11` (xwayland-satellite), `--uninstall`, `--destdir`/`--prefix`.
- `tools/test-install.sh` instala e desinstala numa pasta temporária; entra no
  `tools/check.sh`. README com as instruções.

## v0.3.9 — 2026-11-16
- Etapa 12 (tela de login, decisão D18): `clover --greeter` (modo quiosque: sem painel,
  menu nem atalhos, a tela de login em tela cheia, o clover termina junto) e o app
  `clover-greeter` no estilo do Windows 10: círculo com a inicial, nome, senha (Enter ou
  seta), outras contas, escolha da sessão instalada, Restart/Shut down; conversa com o
  greetd pelo protocolo JSON dele (o login roda em segundo plano).
- Sessão: `data/clover-session` (ambiente + `dbus-run-session`), `clover.desktop` usa o
  script, exemplo `data/greetd/config.toml`.
- `clover-system::users` (contas, antes nas Configurações); `clover-apps::sessions`;
  `clover-ui`: `region`/`area_rect`.
- Testes: `args`/`expect-exit` no executor; cenário `20-greeter` (senha errada, troca
  de conta, login aceito); protocolo testado contra um greetd simulado.

## v0.3.8 — 2026-11-16
- Etapa 9 (Configurações): páginas novas **Display** (resolução, escala e
  ligar/desligar por monitor; o compositor escreve os monitores e modos em
  `$XDG_RUNTIME_DIR/clover-outputs-<socket>`), **Sound** (volume, mudo), **Network &
  Internet** (estado, ligar/desligar Wi-Fi, lista de redes, conectar com senha),
  **Bluetooth** (ligar/desligar, conectar/desconectar pareados) e **Accounts** (trocar
  a senha, adicionar/remover contas pelo terminal). `clover-settings <página>` abre
  direto numa página (os ícones do painel usam isso).
- Configurações reorganizadas (regra 18): uma página por arquivo em `pages/`, `Page`
  como enum, trabalho de fundo em `background.rs`.
- `clover-config`: módulo `outputs_info` (formato do arquivo dos monitores).
- Cenários `16-settings` (todas as páginas novas, com os comandos conferidos no log
  do sistema falso) e `19-indicators` (o ícone de rede abre as Configurações).

## v0.3.7 — 2026-11-16
- Etapa 6.4 (indicadores do painel, decisão D17): rede (Wi-Fi com a força do sinal,
  cabo, sem rede), Bluetooth (ligado/desligado), volume (ondas pelo nível, mudo) e
  bateria (nível, vermelho abaixo de 15%, raio na tomada), com ícones desenhados por
  código; os que o computador não tem somem. Clique na rede/Bluetooth abre as
  Configurações nessa página; clique no volume abre o controle (trilho arrastável,
  botão de mudo, número); a rodinha sobre o ícone muda o volume.
- Crate novo `clover-system` (`nmcli`, `bluetoothctl`, `wpctl`, `/sys`), lido em segundo
  plano a cada 5 s.
- Testes de interface sempre com o sistema "falso" (`CLOVER_SYSTEM_BACKEND=fake`).
  Cenário novo `19-indicators`.

## v0.3.6 — 2026-11-16
- Etapa 11 (central de apps `clover-appcenter`, decisão D16): detecta apt, dnf, pacman
  ou zypper; busca em segundo plano (Enter ou botão) mostrando o que já está
  instalado; Install/Remove e "Update everything" abrem o terminal com o comando
  `sudo` à vista. Modo de teste `CLOVER_PKG_BACKEND=fake`.
- `clover-config`: `resolve_terminal` (antes só no compositor) e `terminal_command` (o
  jeito de cada terminal receber um comando).
- `clover-ui`: `App::tick` (o app pede redesenho quando um trabalho de fundo termina);
  textos dentro de `row` ficam centralizados na altura dos botões.
- Cenário novo `18-appcenter`.

## v0.3.5 — 2026-11-16
- Testes: comandos `send-key`/`send-text` apertam teclas de verdade no app em foco
  (pelo teclado do clover; o código da tecla vem de um keymap próprio, sem `unsafe`) e
  `expect-file` confere o conteúdo de um arquivo do teste. Com eles, os cenários
  passam a cobrir: renomear com F2/Backspace/Enter, Enter abre pasta, Delete apaga,
  Backspace sobe (`17-files`) e digitar/adicionar/remover um programa da inicialização
  conferindo o `settings.lua` (`16-settings`).

## v0.3.4 — 2026-11-16
- Etapa 10 (gerenciador de arquivos `clover-files`, Explorador do Windows 10 escuro):
  acesso rápido (pasta pessoal, pastas do usuário pelo `user-dirs.dirs`, lixeira,
  sistema de arquivos), voltar/avançar/subir e barra de endereço, lista em detalhes
  (nome com ícone, data, tipo, tamanho em KB), pastas primeiro, itens ocultos; abrir
  com duplo clique ou Enter (arquivos pelo `xdg-open`), nova pasta (já renomeando),
  renomear (F2), apagar para a lixeira do freedesktop (Delete), Backspace sobe.
- `clover-ui`: duplo clique, F2, `key_pressed`, `typing`, `focus_text`, campos de texto
  com identificador estável e largura escolhida, `cursor`/`set_cursor`, ícone de
  pasta/arquivo. `clover-draw`: ícones de pasta e arquivo desenhados por código.
- Testes de interface com `HOME` temporário (linhas `mkdir`/`touch`); cenário novo
  `17-files`.

## v0.3.3 — 2026-11-16
- Etapa 9 (Configurações, decisão D15): app `clover-settings` no estilo do Windows 10
  (menu à esquerda, página rolável à direita), gravando na hora em
  `~/.config/clover/settings.lua`: Personalization (papel de parede: caminho, encaixe,
  vários monitores; cor de destaque; painel), Windows (modo ao iniciar, Aero Snap, foco
  seguindo o mouse, barras e espaçamentos do tiling), Mouse & touchpad, Keyboard
  (layout, repetição), Shortcuts (lista), Startup apps (adicionar/remover), About. O que
  o `config.lua` define aparece como "Set in config.lua" e não muda.
- `clover-config`: camadas padrões → `settings.lua` → `config.lua` (mescla em Lua);
  módulo `settings` (ler/gravar por caminhos). `--write-default-config` cria um
  `config.lua` quase vazio com exemplos e o `config-reference.lua` com todas as opções.
- O clover e os apps do `clover-ui` relêem a configuração quando qualquer um dos dois
  arquivos muda (os apps acompanham as cores na hora).
- Testes de interface mais robustos (espera até 10 s pela captura; captura que falta
  vira falha do cenário). Cenário novo `16-settings`.

## v0.3.2 — 2026-11-16
- Etapa 5 (toolkit dos apps, decisão D14): crate `clover-ui` no modo imediato. Janela
  Wayland (barra do clover, teclado com repetição, mouse, rolagem, escala) e widgets no
  visual do Windows 10 escuro: título, texto, botão e botão de destaque, interruptor
  (pílula), caixa de seleção, rádio, deslizante, campo de texto, item de lista, item do
  menu lateral (barra azul), separador, área com rolagem, imagem; layout com `row` e
  `sidebar`. Exemplo `gallery`.
- `clover-draw`: círculos e pílulas. Cores novas no tema para os apps: `window`,
  `window_text`, `text_dim`, `control`, `control_hover`, `control_pressed`,
  `control_border`.
- Testes: 4 de widgets sem Wayland (clique, interruptor, campo de texto, rolagem) e o
  cenário `15-ui-gallery` (a galeria clicada de verdade dentro do clover).

## v0.3.1 — 2026-11-16
- Etapa 8 (papel de parede, desenhado pelo compositor atrás de tudo): JPEG e PNG,
  modos `fill` (preencher), `fit` (ajustar, com faixas da cor de fundo), `stretch`
  (esticar) e `center` (centralizar); `wallpaper.mode` = `same` (o mesmo em todos os
  monitores), `per_output` (um por monitor, `wallpaper.outputs`) ou `span` (uma imagem
  panorâmica cobrindo todos). `~` no caminho vira a pasta do usuário. Muda ao salvar
  o config.
- `clover-draw`: `load_picture` (crate `image`, só JPEG/PNG) e `place`/`render_wallpaper`.
- Cenário novo `14-wallpaper` (linha `png` cria imagens de teste).

## v0.3.0 — 2026-11-16
- **Etapa 3 concluída** (modo float estilo Windows 10; MINOR = 3 etapas fechadas).
- 3.6: `Alt+Tab` com a lista na tela (sem miniaturas animadas): ícone e título de
  cada janela numa caixa no meio, a escolhida com contorno branco; `Tab`/`Shift+Tab`
  andam enquanto o `Alt` está apertado; soltar troca; `Esc` cancela. Sem modificador
  apertado, a troca é na hora.
- Cenário novo `13-alt-tab` (comandos de teste `hold-mod`/`release-mod`).

## v0.2.6 — 2026-11-16
- Etapa 6.5: calendário do relógio do Windows 10 — clique no relógio abre acima dele:
  hora com segundos, data por extenso, mês com setas (anterior/seguinte), grade de 6
  semanas com o dia de hoje em azul e os dias de outros meses apagados. Clique fora
  ou no relógio fecha. Opção nova `panel.calendar_week_start` (`sunday`/`monday`).
- 3.7 conferida e marcada (cores de janela ativa/inativa e borda de 1 px).
- Cenário novo `12-calendar`.

## v0.2.5 — 2026-11-16
- Etapa 4.5: janelas flutuantes dentro do tiling (`floating toggle`, `Mod+Shift+space`):
  saem da árvore e ganham a barra/borda/botões do Windows 10 (mover, redimensionar,
  maximizar...); de novo, voltam para a árvore. `focus mode_toggle` (`Mod+space`)
  alterna o foco entre flutuantes e lado a lado. Diálogos (janelas com "pai") flutuam
  sozinhos, como no i3. Dar o foco a uma lado a lado não a põe por cima das flutuantes.
- Etapa 4.6: tela cheia (`fullscreen toggle`, `Mod+f`, e o pedido dos apps, como o F11
  do navegador), nos dois modos: cobre o monitor inteiro, sem moldura, e esconde o
  painel daquele monitor enquanto a janela tem o foco.
- Cenário novo `11-tiling-floating-fullscreen`.

## v0.2.4 — 2026-11-16
- Etapa 3.5 (Aero Snap sem efeitos): arrastar a janela até a borda esquerda/direita
  encaixa na metade, até um canto num quarto, até o topo maximiza; durante o arrasto,
  um contorno azul de 2 px mostra onde vai ficar (sem transparência). Arrastar de novo
  volta ao tamanho de antes. `Super+←`/`Super+→` encaixam; o lado oposto ou
  `Super+↓` desfaz. Maximizar uma janela encaixada lembra o tamanho original.
  Desliga com `float.snap = false`.
- Cenário novo `10-snap`.

## v0.2.3 — 2026-11-16
- Etapa 7 (menu Iniciar do Windows 10, desenhado pelo compositor): abre com a tecla
  Windows sozinha ou o botão Iniciar; coluna da esquerda (usuário, Documentos,
  Imagens, Configurações, energia com Sleep/Shut down/Restart/Sign out), lista de apps
  A–Z com as letras dos grupos e ícones, rolagem pela rodinha, busca ao digitar (setas
  escolhem, Enter abre, Esc fecha), blocos dos apps fixados (`start_menu.pinned`).
  Clique fora fecha. Ícones da coluna desenhados por código.
- `clover-apps`: `launch_command` (tira `%f`, `%U`... do `Exec`) e `menu_entries`.
- Opções novas: `start_menu.pinned`, `start_menu.height`.
- Testes de interface isolados dos apps do computador (`XDG_DATA_DIRS` próprio; linha
  `app` cria apps de teste); comandos `type`/`key`; cenário `09-start-menu`.

## v0.2.2 — 2026-11-16
- Etapa 6 (painel, decisão D13): barra de tarefas do Windows 10 desenhada pelo
  compositor, em todos os monitores (embaixo ou em cima): botão Iniciar (anel), um
  botão por janela do workspace com só o ícone (do tema de ícones, pelo `.desktop` do
  app; sem ícone, a primeira letra), sublinhado azul nos abertos e fundo claro no
  ativo; clique minimiza/restaura/dá o foco; relógio em duas linhas (formatos do
  config, atualiza a cada minuto); faixa de "mostrar a área de trabalho" (também
  `Super+D`). Áreas esquerda/centro/direita pelo config. Maximizar e o tiling usam a
  área sem o painel.
- Novo crate `clover-apps` (arquivos `.desktop` e busca de ícones nos temas); o
  `clover-draw` carrega ícones PNG e SVG (`resvg`) e desenha o painel.
- Opção nova `theme.icon_theme`.
- Testes de interface: comandos gravados de forma atômica (um teste falhava às vezes);
  cenários antigos desligam o painel; cenário novo `08-panel`.

## v0.2.1 — 2026-11-16
- Etapa 2.6 (apps X11, decisão D12): o clover inicia o `xwayland-satellite` (se
  instalado e `general.xwayland = true`) num display livre (`:1`, `:2`...) e passa o
  `DISPLAY` aos apps que abre. Sem o satellite, segue sem X11 e avisa no log.
- Opção nova `general.xwayland` (true).

## v0.2.0 — 2026-11-16
- **Etapa 1 concluída** (MINOR = 2 etapas fechadas): o `config.lua` é aplicado
  sozinho ao salvar (checagem da data do arquivo a cada 1 s, sem `unsafe`); arquivo
  com erro mantém os padrões. Também refaz o arranjo e o teclado.
- Etapa 2.5 (sessão de verdade): backend DRM/KMS + libseat + libinput + udev
  (`backend/drm.rs`): monitores ligados/desligados no cabo, resolução/escala/posição/
  ligar-desligar pelo `outputs` do config, vblank, troca de console
  (`Ctrl+Alt+F1..F12`) e volta, mouse e touchpad configurados pelo `input` do config.
  Escolha automática: dentro de outro desktop → janela; num console → sessão de
  verdade (`--drm`/`--winit`/`--headless` forçam). **Ainda não testado num monitor
  de verdade** (ver `DEVELOPMENT.md`, "Sessão de verdade").
- Seta do mouse própria (desenhada por código, D8) e a seta pedida pelos apps.
- Movimento relativo do mouse, limitado às telas.
- `Mod+Shift+e` (sair) passa a valer nos dois modos (antes só no tiling).
- Apps abertos pelo clover recebem `XDG_CURRENT_DESKTOP=clover` e `XDG_SESSION_TYPE=wayland`.
- `data/clover.desktop` (sessão para a tela de login).
- O headless usa o mesmo caminho de desenho por monitor do DRM.
- Novos cenários: `06-config-reload`, `07-cursor`.

## v0.1.5 — 2026-11-16
- Etapa 4 (modo tiling do i3): árvore de containers (`tiling.rs`, só lógica, 12
  testes) com `splith`, `splitv`, `tabbed` e `stacking`; janela nova entra ao lado da
  que tem o foco; `split h/v/toggle`; `layout ...`; foco e movimento por direção
  (`focus`/`move left/right/up/down`; nas abas, esquerda/direita trocam de aba);
  `focus parent/child`; `resize grow/shrink width/height` e o `mode resize`;
  espaçamentos `gaps_inner`/`gaps_outer`; barras de título e abas do tiling (nas cores
  do Windows 10, sem botões) e borda de 2 px (azul na janela em foco); o foco segue o
  mouse (configurável).
- Workspaces 1 a 10 (`workspace N`, `next`/`prev`, `move container to workspace N`),
  nos dois modos; workspaces vazios somem.
- Trocar float ⇄ tiling a qualquer momento (`Mod+Shift+t`): no tiling todas as
  janelas entram na árvore; ao voltar, cada uma volta ao lugar e tamanho de antes; as
  abertas no tiling ganham 60% da tela, em cascata.
- Opção nova `tiling.title_height` (24).
- Novos cenários: `04-tiling` e `05-mode-switch`.

## v0.1.4 — 2026-11-16
- Regra 18 (código legível para iniciantes em Rust): diretrizes na decisão D11 e uma
  revisão do código inteiro. Módulos reorganizados: `window_data.rs` (dados de cada
  janela), `decorations.rs` (moldura; antes `frame.rs`), `float_ops.rs` (antes
  `windows.rs`), `bindings.rs` (atalhos), `backend/` (`winit`, `headless`). O arrasto
  virou uma struct só (`WindowGrab`), sem macro; funções longas foram divididas; a
  geometria da moldura ganhou medidas e constantes com nome.
- `clover-config`: tabelas e mescla dos atalhos em `keymap.rs`; combinações
  normalizadas (`Super+Return`, `Mod4+Return` e `Mod+Return` são a mesma e o arquivo
  do usuário substitui o padrão); combinação repetida gera aviso; `mode` só aceita
  `default` e `resize` (enum `KeyMode`).
- Corrigido: tocar a tecla Windows sozinha deixava o Super "apertado" no app.
- Corrigido: `Mod`+arrastar entregava o clique ao app embaixo.
- Corrigido: arrasto continuava depois de minimizar/maximizar a janela no meio dele.
- Corrigido: janela que abre maximizada restaurava com a barra fora da tela.
- Corrigido: dois `Super+Up` seguidos perdiam a posição de antes de maximizar.
- Corrigido: menus (popups) por cima da barra/borda perdiam o clique para a moldura.
- Corrigido: a 4ª linha dos botões da barra iniciava um arrasto em vez do clique.
- Corrigido: `Alt+Tab` não trazia de volta a única janela minimizada e sempre pulava
  para a segunda da lista; agora anda a partir da janela em foco e dá a volta.
- `reload` reaplica o layout e a repetição do teclado; removido um `set_var` inseguro.
- Documentação para o usuário: `DEVELOPMENT.md` (rodar, testar, mudar) e `README.md`.
- Novo cenário `03-minimize-switch`.

## v0.1.3 — 2026-11-16
- Etapa 2 (compositor base, Smithay 0.7): display Wayland e socket; protocolos
  compositor, shm, xdg-shell (janelas e popups), xdg-decoration (sempre a barra do
  servidor), seat, output, data-device e viewporter; teclado com o layout do
  `config.lua`, atalhos (os do conjunto do modo atual + globais; "tocar e soltar" a
  tecla Windows), foco por clique, rolagem.
- Etapa 3 (modo float Windows 10): barra de título do servidor com borda de 1 px,
  janelas novas centralizadas, mover pela barra, redimensionar pelas bordas/cantos
  (faixa invisível de 6 px), `Mod`+arrastar (esquerdo move, direito redimensiona),
  maximizar/restaurar (botão, duplo clique, `Super+Up`; arrastar a maximizada restaura
  com o mouse no mesmo ponto da barra), minimizar (botão, `Super+Down`), fechar
  (botão, `Alt+F4`), `Alt+Tab` simples, cores ativa/inativa.
- Backends: `--winit` (janela, para ver) e `--headless` (GPU fora da tela, para testes —
  regra 17). Modo de depuração `CLOVER_DEBUG_CTL` (captura de tela, mouse, ações).
- Testes de interface sem tela: `tools/ui-test.py`, cenários `tests/ui/01-float-window`
  e `02-hidpi`, app de teste `clover-testclient`; integrados ao `tools/check.sh`.
- Corrigido: barra de título cortada (sem os botões) em escala fracionada.
- CONTEXT.md ganhou as regras 16 (terminal próprio) e 17 (testes sem tela): etapa 14 e
  decisões D9/D10.

## v0.1.2 — 2026-11-16
- Etapa 5.1 (toolkit próprio, desenho): crate `clover-draw` com `tiny-skia` + `cosmic-text`.
  Retângulos de borda viva, texto com "…" quando não cabe, ícones dos botões da barra
  de título (minimizar, maximizar, restaurar, fechar) desenhados por código em traços de
  1 px, e a barra de título completa do modo float (preta, botões de 46 px, fechar
  vermelho `#E81123` no hover), com teste de acerto do mouse nos botões e HiDPI.
- Exemplo `cargo run -p clover-draw --example titlebars -- saida.png`.
- Versionamento corrigido (D6): `0.<etapas concluídas>.<mudança>`.

## v0.1.1 — 2026-11-16
- Etapa 1 (configuração em Lua): crate `clover-config` com Lua 5.4 embutido (`mlua`,
  `vendored`). O `config.lua` retorna uma tabela mesclada sobre os padrões; erros não
  derrubam o clover (padrões + mensagem). Seções: `general`, `theme` (cores do Windows 10
  escuro sem efeitos), `float`, `tiling`, `input`, `outputs`, `wallpaper` (`same`,
  `per_output`, `span`; `fill`, `fit`, `stretch`, `center`), `panel` (áreas esquerda,
  centro, direita), `autostart`, `keys` (`global`, `float` = Windows 10, `tiling` = i3,
  `resize`; `false` desliga um padrão).
- Atalhos no estilo do i3: parser de combinações (`Mod+Shift+q`) e de ações
  (`exec`, `focus`, `move`, `split`, `layout`, `workspace`, `resize`, `layout_mode`,
  `snap`, `switch_window`...).
- `clover --write-default-config` e `clover --check-config`.

## v0.0.1 — 2026-11-16
- Fundação do projeto (etapa 0): repositório git, workspace Cargo com os crates `clover`,
  `clover-config` e `clover-draw`, documentos de controle em `agents/` (`PLAN.md`,
  `COMPLETED.md`, `DECISIONS.md`, `NOTES.md`), `CLAUDE.md` e `tools/check.sh`.
