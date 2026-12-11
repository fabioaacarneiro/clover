# Plano do clover — etapas e subetapas

Ordem de construção. A versão é `0.<etapas concluídas>.<mudança>` (decisão D6). Uma subetapa só
é marcada como feita no `COMPLETED.md` depois de auditada (testes do passo passando +
verificação descrita lá). Antes de começar qualquer etapa: **reler todos os arquivos de
`agents/`** (regra 13).

Legenda: `[ ]` a fazer · `[~]` em andamento · `[x]` feita e auditada (ver `COMPLETED.md`).

## Etapa 0 — Fundação
- [x] 0.1 Repositório git, `.gitignore`, `CLAUDE.md` apontando para `agents/`
- [x] 0.2 Documentos de controle: `PLAN.md`, `COMPLETED.md`, `DECISIONS.md`, `NOTES.md`
- [x] 0.3 Workspace Cargo (crates `clover`, `clover-config`, `clover-draw`), `CHANGELOG.md`
- [x] 0.4 Script de verificação `tools/check.sh` (fmt, clippy, test)

## Etapa 1 — Configuração em Lua (`clover-config`)
- [x] 1.1 Estrutura `Config` com padrões (geral, tema, janelas, tiling, atalhos, painel, papel de parede, autostart)
- [x] 1.2 Carregar `~/.config/clover/config.lua` (tabela retornada mesclada sobre os padrões; erros não derrubam o WM)
- [x] 1.3 Gerar o arquivo padrão comentado quando não existir (`clover --write-default-config`)
- [x] 1.4 Atalhos: parser `Mod4+Shift+q` → combinação; conjuntos `global`, `float`, `tiling` (padrões do i3)
- [x] 1.5 Recarregar ao salvar (checagem da data do arquivo a cada 1 s) e pelo atalho `Mod4+Shift+c`

## Etapa 2 — Compositor base (Smithay)
- [x] 2.1 Laço de eventos, display Wayland, socket, `WAYLAND_DISPLAY`
- [x] 2.2 Backend winit (clover numa janela, para desenvolvimento)
- [x] 2.3 Protocolos: compositor, shm, xdg-shell, xdg-decoration, seat, output, data-device, viewporter
- [x] 2.4 Teclado e mouse; foco por clique; atalhos globais
- [~] 2.5 Backend DRM/KMS + libinput + libseat (sessão de verdade), vários monitores — implementado e compilando; caminho de desenho testado no headless; **falta o teste do usuário numa TTY** (não dá para testar sem tomar a tela, regra 17)
- [~] 2.6 Xwayland (decisão D12: pelo `xwayland-satellite`; o clover já o inicia e passa o `DISPLAY` — falta instalar o satellite, etapa 13, e testar com um app X11)
- [x] 2.7 layer-shell (o painel, o papel de parede e os menus do clover são desenhados pelo compositor, D13; o protocolo serve aos programas de terceiros: mako, wofi, waybar, swaybg)
- [x] 2.8 Testes automáticos **sem tela** (regra 17): backend `--headless` (GPU pelo render node), comandos de depuração (`CLOVER_DEBUG_CTL`), `tools/ui-test.py` + cenários `tests/ui/*.scn`, app `clover-testclient`

## Etapa 3 — Modo float estilo Windows 10 ✅
- [x] 3.1 Decorações do servidor: barra de título preta, título, botões minimizar/maximizar/fechar (ícones de traço fino), fechar vermelho no hover
- [x] 3.2 Mover pela barra de título; redimensionar pelas bordas
- [x] 3.3 Maximizar/restaurar (botão e duplo clique na barra)
- [x] 3.4 Minimizar (botão, `Super+Down`; volta pelo `Alt+Tab` e pelo painel)
- [x] 3.5 Aero Snap sem efeitos: arrastar para as bordas/cantos, `Super+setas`
- [x] 3.6 `Alt+Tab` com a lista na tela (ícone e título, sem miniaturas animadas), `Alt+F4`, `Super+D`
- [x] 3.7 Janela ativa x inativa (cores), borda de 1 px

## Etapa 4 — Modo tiling estilo i3 ✅
- [x] 4.1 Árvore de containers (split horizontal/vertical, aninhado)
- [x] 4.2 Layouts `splith`, `splitv`, `stacking`, `tabbed`
- [x] 4.3 Foco e movimento por direção; `focus parent`
- [x] 4.4 Workspaces 1–10 por monitor; mover janela entre workspaces
- [x] 4.5 Janelas flutuantes dentro do tiling (`Mod+Shift+space`, `Mod+space`; diálogos flutuam sozinhos)
- [x] 4.6 Modo de redimensionar (`Mod+r`), fullscreen (`Mod+f`, também no float e pelos apps)
- [x] 4.7 Alternar float ⇄ tiling em tempo real sem perder janelas
- [x] 4.8 Tela "Shortcuts" nas Configurações: ver, mudar, criar, tirar e voltar aos padrões (grava no `settings.lua`; o `config.lua` vence)

## Etapa 5 — Toolkit próprio (`clover-draw` + `clover-ui`) ✅
- [x] 5.1 Desenho: retângulos, traços de 1 px, texto (`cosmic-text`), ícones dos botões
- [x] 5.2 Cliente Wayland (smithay-client-toolkit): janelas com a barra do clover, teclado (com repetição), mouse, rolagem, escala (layer-shell não é preciso: o painel é do compositor, D13)
- [x] 5.3 Widgets flat Win10 — título, texto, botão (normal e destaque), interruptor, caixa de seleção, rádio, deslizante, campo de texto, item de lista, item do menu lateral, separador, área com rolagem (com barra), imagem, abas, menu suspenso, árvore, seletor de arquivo
- [x] 5.4 Tema lido do `config.lua` (cores novas `window`, `control`... e a de destaque)

## Etapa 6 — Painel (barra de tarefas) ✅
- [x] 6.1 Botão Iniciar, ícones dos programas (só ícone), clique minimiza/restaura
- [x] 6.2 Áreas configuráveis esquerda/centro/direita
- [x] 6.3 Bandeja (StatusNotifierItem): ícones dos apps, ativar, ação secundária, menu do app (dbusmenu, com submenus)
- [x] 6.4 Indicadores: rede, Wi-Fi, Bluetooth, volume (com controle e rodinha), bateria
- [x] 6.5 Relógio (formato configurável) com calendário grande (setas de mês, hoje destacado)

## Etapa 7 — Menu Iniciar estilo Windows 10 ✅
- [x] 7.1 Lista de apps (A–Z, arquivos `.desktop`), busca ao digitar
- [x] 7.2 Coluna da esquerda: usuário (configurações da conta, bloquear, sair), documentos, imagens, configurações, energia
- [x] 7.3 Blocos fixados (flat, sem live tiles animados) — pelo `start_menu.pinned` do config

## Etapa 8 — Papel de parede ✅
- [x] 8.1 Modos esticar, ajustar, preencher, centralizar (JPEG e PNG)
- [x] 8.2 Um por monitor, o mesmo para todos, ou um só panorâmico cobrindo todos (testados com dois monitores sem tela)

## Etapa 9 — Configurações (app `clover-settings`; grava no `settings.lua`, D15) ✅
- [x] 9.1 Wi-Fi (ligar, listar, conectar com senha), rede (estado), Bluetooth (ligar, conectar aparelhos pareados); som (volume, mudo)
- [x] 9.2 Visual: papel de parede (caminho ou seletor de arquivos, encaixe, vários monitores), cor de destaque, painel (posição, mostrar), fonte e tamanho
- [x] 9.3 Teclado (layout, repetição), mouse, touchpad, atalhos (editar na página Shortcuts)
- [x] 9.4 Monitores: resolução, escala, ligar/desligar (aplicado pelo backend DRM — sem teste em hardware ainda)
- [x] 9.5 Contas: listar, trocar a senha, adicionar/remover (terminal com sudo à vista)
- [x] 9.6 Programas que iniciam com a sessão (adicionar/remover)

## Etapa 10 — Gerenciador de arquivos (`clover-files`) ✅
- [x] 10.1 Navegar: acesso rápido (pastas do usuário, lixeira, raiz), voltar/avançar/subir, endereço
- [x] 10.2 Lista em detalhes (nome, data, tipo, tamanho), pastas primeiro, itens ocultos
- [x] 10.3 Abrir (duplo clique/Enter; arquivos com `xdg-open`), nova pasta, renomear (F2), apagar para a lixeira (Delete)
- [x] 10.4 Copiar/recortar/colar, arrastar, ícones grandes, miniaturas de imagens (também seleção de vários itens; colar entre o clover-files e outros gerenciadores pela área de transferência)
- [x] 10.5 Restaurar e esvaziar a lixeira
- [x] 10.6 Visual da imagem do usuário (Explorador do Windows 10 escuro): faixa recolhida, abas de pastas, tela This PC com os discos e o espaço livre, Quick access com pastas fixadas
## Etapa 11 — Central de apps (`clover-appcenter`; apt / dnf / pacman / zypper) ✅
- [x] 11.1 Detectar o gerenciador da distro; buscar (sem travar a janela); mostrar o que já está instalado
- [x] 11.2 Instalar, remover e atualizar tudo pelo terminal com `sudo` à vista
- [x] 11.3 Ícones e descrições dos apps (AppStream), categorias; instalar sem terminal (agente do polkit, D22)
## Etapa 12 — Tela de login própria + gerenciamento de sessão (D18: greetd + `clover-greeter`)
- [x] 12.1 `clover --greeter`: modo quiosque (sem painel, menu e atalhos; a tela de login em tela cheia; o clover termina junto)
- [x] 12.2 `clover-greeter`: conta (inicial), nome, senha, outras contas, escolha da sessão, reiniciar/desligar; protocolo do greetd
- [x] 12.3 Sessão: `clover-session` (ambiente + D-Bus), `clover.desktop`, exemplo de config do greetd
- [x] 12.4 Bloquear a tela (`Super+L`, menu Iniciar → Lock, antes do Sleep), senha pelo PAM (dlopen)
- [ ] 12.5 Testar com o greetd de verdade (depois da instalação, etapa 13)
## Etapa 13 — Instalação e empacotamento
- [x] 13.1 `tools/install.sh`: compila, instala programas, sessão, apps (.desktop), exemplo do greetd; `--uninstall`
- [x] 13.2 Todas as dependências por padrão (apt, dnf, pacman; `--no-deps`); xwayland-satellite por padrão (`--no-x11`); greetd (`--greetd`, com backup); PAM do bloqueio
- [x] 13.3 `--destdir`/`--prefix` para empacotar; teste da instalação no `check.sh`
- [ ] 13.4 CI que gera pacotes prontos (.deb/.rpm/PKGBUILD) — combinado para o final

## Etapa 14 — Terminal próprio (`clover-terminal`, regra 16) ✅
- [x] 14.1 Decidir com o usuário: núcleo do terminal (parser VT/xterm) escrito do zero ou com crate pronto (do zero, D19)
- [x] 14.2 Emulação completa para o nvim: cores 24 bits, tela alternativa, mouse, bracketed paste, cursor em formas, títulos, OSC 52 (área de transferência)
- [x] 14.3 Nerd Font (glifos largos e ícones), ligaduras opcionais (`ligatures`), fallback de fontes
- [x] 14.4 Configuração em `~/.config/clover/terminal.lua` (fonte, cores, atalhos, rolagem, opacidade não: visual flat)
- [x] 14.5 Rolagem, seleção, copiar/colar, abas ou janelas, desempenho (leve) — janelas (Ctrl+Shift+N, na mesma pasta), sem abas

## Etapa 15 — Gerenciador de arquivos novo, no estilo do Explorer++ (D25) ✅
Refeito do zero no lugar do Explorador do Windows 10 da etapa 10 (o programa continua `clover-files`).
Só a parte que não é tela continua (ler pastas, copiar/mover, lixeira, discos, miniaturas, ícones).
- [x] 15.1 Toolkit: menus por cima da janela (barra de menus, menu de contexto, submenus, teclado), caixas de diálogo dentro da janela, divisor arrastável entre painéis
- [x] 15.2 Esqueleto: barra de menus (File, Edit, Selection, View, Actions, Go, Bookmarks, Tools, Help), barra principal de botões, barra de endereço, árvore de pastas à esquerda, abas em cima da lista, lista em detalhes, painel de detalhes (display window) e barra de status
- [x] 15.3 Modos de visão (Thumbnails, Tiles, Icons, Small icons, List, Details); colunas (escolher, largura, ordem); ordenar e agrupar
- [x] 15.4 Abas: nova, fechar, duplicar, abrir a pasta de cima em aba nova, renomear, travar, travar aba e endereço, fechar as outras, reordenar arrastando, botão do meio; abas lembradas entre sessões
- [x] 15.5 Arquivos (já feitos na 15.2: copiar/recortar/colar, lixeira, renomear, nova pasta): copiar para/mover para, apagar de vez, colar atalho (link simbólico) e link físico, desfazer, arrastar e soltar (também com outros apps), propriedades
- [x] 15.6 Seleção (já feitos na 15.2: tudo, nenhum, mostrar ocultos): inverter, mesmo tipo, por curinga, filtro
- [x] 15.7 Favoritos (barra, favoritar aba e todas as abas, organizar), barra de discos, barra de programas
- [x] 15.8 Ferramentas: buscar (nome e atributos), dividir e juntar arquivos, destruir arquivos, salvar a listagem da pasta, copiar caminhos, permissões e datas, abrir o terminal aqui, opções (gravadas no `settings.lua`), cores por regra

## Etapa 16 — Visual do Windows 10 refinado (planos no OpenSpec: `openspec/changes/`) ✅
- [x] 16.1 Configurações como o Windows 10: página inicial com a grade das categorias e a busca "Find a setting", painel da categoria (voltar, Home, subpáginas com ícone), "Related settings" (`settings-win10-look`)
- [x] 16.2 Bandeja do painel e Central de Ações: painéis de rede e bateria, menus do Bluetooth, rede e volume, seta dos ícones escondidos, servidor de notificações (`tray-win10-flyouts`)
- [x] 16.3 Área de trabalho ativa: `clover-desktop` na camada de fundo, ícones de `~/Desktop`, seleção, arrastar, menus (`desktop-icons`)

## Etapa 17 — Uso diário (plano no OpenSpec: `openspec/changes/daily-use-essentials`) ✅
- [x] 17.1 Teclas de mídia e de brilho (XF86Audio*, XF86MonBrightness*) com o aviso na tela (OSD) do Windows 10
- [x] 17.2 Inatividade: apagar os monitores e suspender após tempo configurável, `idle-inhibit` e `ext-idle-notify`
- [x] 17.3 Seleção do botão do meio (`primary-selection`) no compositor, nos campos do `clover-ui` e no terminal
- [x] 17.4 Ativar janela (`xdg-activation`): pedido válido traz a janela, sem permissão deixa o botão do painel laranja
- [x] 17.5 Escala fracionária real (`wp-fractional-scale`) para os apps e o `clover-ui`
- [x] 17.6 Configurações: página Power & sleep, brilho na página Display, links da bateria

## Etapa 18 — Captura e compartilhamento de tela (plano no OpenSpec: `openspec/changes/screen-capture`) ✅
- [x] 18.1 Protocolo `wlr-screencopy` (v3, `wl_shm`): `grim`, OBS e o portal capturam a tela; captura desenhada fora da tela
- [x] 18.2 Teclas de print do Windows 10 (Print, Super+Print, Alt+Print) e o compositor dono da área de transferência (`image/png`)
- [x] 18.3 Recorte de tela (Super+Shift+S): tela congelada e escurecida, modos retângulo, janela e tela inteira, aviso na Central de Ações
- [x] 18.4 Portal (`clover-portals.conf`, `xdg-desktop-portal-wlr`) e instalação; compartilhar a tela no navegador
