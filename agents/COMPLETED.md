# Completude do clover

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

## Etapa 1 — Configuração em Lua ✅ (fechada em v0.2.0)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 1.1 Estrutura `Config` com padrões | v0.1.1 | 2026-11-16 | Teste `defaults_have_no_bad_bindings`: todos os atalhos padrão (4 conjuntos) passam pelo parser. Cores padrão conferidas com o Windows 10 escuro (fechar `#E81123`). |
| 1.2 Carregar `config.lua` | v0.1.1 | 2026-11-16 | Testes `partial_table_keeps_defaults`, `lua_code_works` (laços e variáveis Lua), `errors_fall_back_to_defaults` (sintaxe, tipo errado, enum inválido, cor inválida), `wallpaper_and_outputs`. |
| 1.3 Arquivo padrão comentado | v0.1.1 | 2026-11-16 | Teste `default_file_matches_defaults`: o `default_config.lua` carregado é igual a `Config::default()`. Manual: `CLOVER_CONFIG=/tmp/x clover --write-default-config` escreve uma vez e não sobrescreve na segunda; `--check-config` → OK. |
| 1.4 Parser de atalhos e conjuntos | v0.1.1 | 2026-11-16 | Testes `combo_parse`, `combo_display`, `action_parse`, `bad_bindings_reported`; `--check-config` num arquivo com ação inválida sai com código 1 e mostra a mensagem. |
| 1.5 Recarregar ao salvar | v0.2.0 | 2026-11-16 | Cenário `06-config-reload`: o config reescrito no meio do teste muda a cor da barra em até 2 s; um config quebrado em seguida volta aos padrões sem derrubar o clover. |

## Etapa 5 — Toolkit próprio (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 5.1 Desenho: formas, texto, ícones, barra de título | v0.1.2 | 2026-11-16 | Testes de pixel: `rects_are_crisp`, `shapes` (minimizar = 10 px, maximizar = contorno 10×10 com 36 px), `colors` (preto normal, `#E81123` no hover do fechar, `#1A1A1A` no hover do maximizar, `#2B2B2B` inativa), `hidpi` (escala 2), `draws_and_measures` (texto cortado não passa do limite). Conferência visual do PNG do exemplo `titlebars`. |

## Etapa 2 — Compositor base (em andamento: faltam 2.5, 2.6, 2.7)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 2.1 Laço de eventos, display, socket | v0.1.3 | 2026-11-16 | `tools/ui-test.py`: o clover abre o socket `wayland-N` no `XDG_RUNTIME_DIR` isolado e o `clover-testclient` conecta e aparece. |
| 2.2 Backend winit | v0.1.3 | 2026-11-16 | Manual (antes da regra 17): clover numa janela do mide, Konsole aberto dentro, capturas em escala 1 e 1,25. |
| 2.3 Protocolos | v0.1.3 | 2026-11-16 | Konsole (Qt) e `clover-testclient` (sctk) negociam a barra do servidor (log `xdg-decoration: server side`), abrem, redimensionam e fecham. |
| 2.4 Teclado, mouse, foco, atalhos | v0.1.3 | 2026-11-16 | Testes `find_bindings` (i3 no tiling, Windows 10 no float, globais, modo resize, "tocar e soltar" Super), `unknown_key_reported`. Mouse: cenário `01-float-window`. |
| 2.8 Testes sem tela | v0.1.3 | 2026-11-16 | Backend `--headless` desenha na GPU pelo `/dev/dri/renderD128` sem janela; os 2 cenários passam pelo `tools/check.sh`; nenhum processo/janela no desktop do usuário. |

## Etapa 3 — Modo float estilo Windows 10 ✅ (fechada em v0.3.0)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 3.1 Barra de título do servidor | v0.1.3 | 2026-11-16 | Cenário `01-float-window`: barra `#000000`, borda `#474747`, fechar `#E81123` e maximizar `#1A1A1A` no hover; `02-hidpi`: botões inteiros em escala 1,25 (bug corrigido). Teste `hits`/`outer` do acerto do mouse. |
| 3.2 Mover e redimensionar | v0.1.3 | 2026-11-16 | Cenário: arrastar a barra leva o conteúdo a (240,165); puxar o canto inferior direito aumenta a janela. Testes `resize_math` (limites do app, mínimo de 180×40). |
| 3.3 Maximizar/restaurar | v0.1.3 | 2026-11-16 | Cenário: clique no maximizar ocupa a tela (barra no topo, ícone de restaurar); duplo clique na barra restaura no lugar anterior. Teste `restore_on_drag`. |

## Revisão da regra 18 (v0.1.4, 2026-11-16)

Auditoria: revisão independente (agente sem o contexto de quem escreveu) de todo o
código contra a regra 18 e caçando bugs; 7 pontos de legibilidade e 8 bugs, todos
tratados. Verificação: `tools/check.sh` (fmt, clippy `-D warnings`, testes unitários,
3 cenários de interface). Testes novos: `top_strip_is_one_limit`, `outer_and_borders`,
`different_spellings_replace_the_default`, `duplicates_reported`,
`main_mod_applies_to_defaults`, `modifier_check`, cenário `03-minimize-switch` (Alt+Tab
com a única janela minimizada; dois Super+Up seguidos). Os bugs de teclado (Super
"preso") e de popups não têm teste automático ainda: o app de teste não tem teclado nem
menus — fica para quando o `clover-testclient` ganhar esses recursos.

## Etapa 4 — Modo tiling estilo i3 (em andamento: faltam 4.5, 4.6 tela cheia, 4.8)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 4.1 Árvore de containers | v0.1.5 | 2026-11-16 | 12 testes em `tiling.rs` (inserir depois do foco, remover desfazendo containers de um filho, split, foco pai/filho, pesos que somam o espaço sem sobrar ponto). |
| 4.2 Layouts splith/splitv/tabbed/stacking | v0.1.5 | 2026-11-16 | Teste `tabbed_and_stacked`; cenário `04-tiling`: abas mostram só a janela focada, rótulos das abas na captura. |
| 4.3 Foco e movimento por direção, foco pai | v0.1.5 | 2026-11-16 | Testes `focus_by_direction`, `move_swaps_and_leaves_container`, `move_at_root_changes_orientation`; cenário: `focus left` dentro das abas troca de aba e depois sai para a coluna vizinha. |
| 4.4 Workspaces 1–10 | v0.1.5 | 2026-11-16 | Cenário `04-tiling`: workspace 2 vazio mostra o fundo, voltar ao 1 traz as janelas. (Por monitor: quando houver vários monitores, etapa 2.5.) |
| 4.7 Float ⇄ tiling sem perder janelas | v0.1.5 | 2026-11-16 | Cenário `05-mode-switch` (janela arrastada no float volta ao mesmo lugar e tamanho depois do tiling); `04-tiling` (as abertas no tiling vão para o float em cascata, 60% da tela); teste `cascade`. |

## Etapa 2 — continuação (v0.2.0)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 2.5 Backend DRM (parcial) | v0.2.0 | 2026-11-16 | Compila e passa no clippy. Lógica pura testada: `outputs.rs` (`parse`, `choose`, `placement`, `clamp`), `consoles` (Ctrl+Alt+F1..F12). O caminho de desenho por monitor (`elements_for_output`, com reposicionamento e a seta) roda em todos os cenários headless; `07-cursor` confere a seta. **Não testado em hardware** (regra 17: não dá para tomar a tela aqui) — fica `[~]` até o usuário testar numa TTY. |
| 2.6 Xwayland (parcial) | v0.2.1 | 2026-11-16 | Teste `display_numbers` (primeiro display livre). Sem o `xwayland-satellite` instalado não há teste com app X11 (baixar/compilar o satellite foi negado nesta sessão; decisão do usuário). Fica `[~]`. |

## Etapa 6 — Painel (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 6.1 Iniciar + botões dos apps (parcial) | v0.2.2 | 2026-11-16 | Cenário `08-panel`: botão ativo `#333333` com sublinhado azul inteiro; minimizar e restaurar pelo clique; maximizar para em y=759 (acima do painel). Testes `panel_pixels` (clover-draw), `entries_and_lookup`/`icons` (clover-apps), `svg_and_png`. Menu Iniciar ainda não abre (etapa 7). |
| 6.2 Áreas configuráveis | v0.2.2 | 2026-11-16 | Testes `default_layout` (esquerda/direita, itens ainda não feitos não ocupam espaço) e `centered_tasks`. |
| 6.5 Relógio (parcial) | v0.2.2 | 2026-11-16 | Captura do cenário mostra hora e data em duas linhas; timer na virada do minuto. Calendário grande pendente. |

## Etapa 7 — Menu Iniciar (em andamento: falta 7.2 completo)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 7.1 Lista A–Z e busca | v0.2.3 | 2026-11-16 | Testes `rows_with_letters`, `search_filters`, `hits`, `scrolling`, `launch`. Cenário `09-start-menu`: clicar no Atom abre o app; digitar "ble" escolhe o Blender e Enter o abre; Esc e clique fora fecham. |
| 7.3 Blocos fixados | v0.2.3 | 2026-11-16 | Cenário: o bloco do Blender (fixado no config) aparece em azul em (376,128). Teste `menu_pixels` (clover-draw). |

## Etapa 3 — continuação

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 3.4 Minimizar (volta pelo painel) | v0.2.2 | 2026-11-16 | Cenário `08-panel`: clicar no botão da janela ativa minimiza e de novo restaura. |
| 3.5 Aero Snap | v0.2.4 | 2026-11-16 | Testes `zones`, `rects` (`snap.rs`). Cenário `10-snap`: contorno de 2 px na metade esquerda durante o arrasto; encaixe em (1,31) 638×768; arrastar volta a 400×300; `Super+→`/`Super+←`; canto de cima à direita = um quarto. |

## Etapa 4 — continuação

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 4.5 Flutuantes no tiling | v0.2.5 | 2026-11-16 | Cenário `11-tiling-floating-fullscreen`: a B flutua com a barra do Windows no meio (60% da área) e a A ocupa tudo; `focus mode_toggle` dá o foco à A sem cobrir a B (barra da B fica cinza); de volta à árvore, duas colunas. |
| 4.6 Tela cheia | v0.2.5 | 2026-11-16 | Mesmo cenário: em tela cheia a janela cobre (640,780), onde fica o painel; ao sair, volta à coluna e o painel reaparece. |

## Etapa 6 / 3 — continuação

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 6.5 Calendário do relógio | v0.2.6 | 2026-11-16 | Testes `november_2026`, `labels_and_months` (grade com semana começando no domingo ou na segunda), `calendar_pixels`. Cenário `12-calendar`: abre em (920,276), hover na seta, clique fora fecha. Conferência visual da captura. |
| 3.7 Ativa x inativa, borda 1 px | v0.2.6 | 2026-11-16 | Já coberta: cenário `01-float-window` (borda `#474747` na ativa) e teste `colors` (barra `#2B2B2B` na inativa); `11-…` (barra cinza ao perder o foco). |
| 3.6 `Alt+Tab` com lista | v0.3.0 | 2026-11-16 | Testes `sizes_and_selection` (clover-draw), `stepping`. Cenário `13-alt-tab`: segurando o Alt, o contorno branco anda de B para A; ao soltar, a A vem para a frente e a lista some. O `Esc` (cancelar) não tem teste automático: não há comando de teste para teclas fora do menu Iniciar. |

**Etapa 3 fechada em v0.3.0**: 3.1–3.7 auditadas (tabelas acima).

## Etapa 8 — Papel de parede (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 8.1 Modos de encaixe | v0.3.1 | 2026-11-16 | Testes `placement` (imagem 400×200 em 1280×800 nos 4 modos), `load_and_draw`, `home`. Cenário `14-wallpaper`: preencher corta as laterais; ajustar deixa faixas em cima/embaixo; centralizar em (440,300); esticar cobre tudo; janela fica na frente. |
| 8.2 Por monitor / panorâmico (parcial) | v0.3.1 | 2026-11-16 | Código feito (`wallpaper_plan`); sem teste automático: o backend headless tem um monitor só. Fica `[~]`. |

## Etapa 5 — continuação

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 5.2 Cliente Wayland | v0.3.2 | 2026-11-16 | Cenário `15-ui-gallery`: a galeria abre dentro do clover headless com a barra do servidor; cliques pelo Wayland ligam o interruptor e trocam de página. |
| 5.3 Widgets (parcial) | v0.3.2 | 2026-11-16 | Testes `button_click_needs_press_and_release_on_it`, `toggle_flips`, `text_input_types_when_focused`, `scroll_area_clips_and_scrolls`; conferência visual da galeria. Faltam árvore, abas e menu suspenso. |
| 5.4 Tema do config | v0.3.2 | 2026-11-16 | `default_file_matches_defaults` com as cores novas; a galeria usa `theme.colors.window` (preto) e `menu` (#1F1F1F) — conferido no cenário. |

## Etapa 9 — Configurações (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| Camadas settings.lua/config.lua (D15) | v0.3.3 | 2026-11-16 | Testes `settings_layer` (config vence, settings aplica o resto, settings quebrado avisa), `roundtrip` (gravar e ler o settings.lua, chaves com hífen), `default_file_matches_defaults` (referência e modelo). |
| 9.2 Visual (parcial) | v0.3.3 | 2026-11-16 | Cenário `16-settings`: clicar em "Center" grava o settings.lua e o clover centraliza o papel de parede; escolher a cor vermelha muda a barra do menu do próprio app. |
| 9.6 Programas da sessão | v0.3.3 | 2026-11-16 | Página "Startup apps" grava a lista `autostart` (mesmo caminho de gravação testado em `roundtrip`); conferência manual do código. Desde v0.3.5: `16-settings` digita um comando, clica em Add, confere o `settings.lua` (`expect-file`) e remove. |

## Etapa 10 — Gerenciador de arquivos (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 10.1–10.3 | v0.3.4 | 2026-11-16 | Testes `sorting_and_hidden`, `sizes_and_kinds`, `names_and_user_dirs`, `trash_twice`, `encoding`, `colors` (ícones). Cenário `17-files` (HOME de teste): seleciona e apaga `notes.txt` (vai para a lixeira de teste), duplo clique entra em Pictures, "New folder" cria e abre o campo de renomear com foco, voltar mostra a pasta pessoal. Teclas cobertas desde v0.3.5 (`send-key`): F2 + digitar + Enter renomeia, Enter abre pasta, Delete apaga, Backspace sobe. |

## Etapa 11 — Central de apps (em andamento)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 11.1–11.2 | v0.3.6 | 2026-11-16 | Testes `apt`, `dnf`, `pacman`, `zypper` (leitura das saídas de exemplo), `commands`, `terminals`. Cenário `18-appcenter` (modo fake): digita "gimp", Enter busca, aparecem 2 resultados (um instalado → "Remove"); Install e Remove viram linhas no log (`expect-file`). O caminho real (apt + terminal) não roda nos testes de propósito. |

## Etapa 6 — continuação

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 6.4 Indicadores | v0.3.7 | 2026-11-16 | Testes `terse`, `wifi_list`, `connection_kind`, `parsing` (Bluetooth e volume), `reading` (bateria), `levels_change_the_drawing`, `track_math`, `default_layout`. Cenário `19-indicators` (sistema falso): os 4 ícones aparecem; o controle de volume abre, mostra 50%; clicar a 75% grava `wpctl set-volume ... 0.75`, o alto-falante grava `set-mute toggle`; clique fora fecha. Conferência visual dos ícones e do controle. |
| 9.1 Rede, Wi-Fi, Bluetooth, som | v0.3.8 | 2026-11-16 | Cenário `16-settings` (sistema falso): desconectar fones → `bluetoothctl disconnect ...`; desligar → `bluetoothctl power off`; mudo → `wpctl set-mute ... toggle`; Connect na rede Office + senha + "Connect now" → `nmcli device wifi connect Office password s3cret`. Testes `users_and_names`, `delivers`, `roundtrip` (outputs_info). |
| 9.4 Monitores | v0.3.8 | 2026-11-16 | Cenário: a página mostra HEADLESS-1 (lido do arquivo que o compositor escreve) e escolher 125% grava `["HEADLESS-1"]` / `scale = 1.25` no settings.lua. Aplicar nos monitores é o backend DRM (sem teste em hardware). |
| 9.5 Contas | v0.3.8 | 2026-11-16 | Cenário: digitar "maria" e "Add account" → `sudo adduser maria` (no log do sistema falso). |

## Etapa 12 — Tela de login (em andamento: falta bloquear a tela e o teste com o greetd real)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 12.1–12.3 | v0.3.9 | 2026-11-16 | Testes `login_flow` e `wrong_password` (protocolo contra um greetd simulado num socket de verdade: senha certa → `start_session`; errada → `cancel_session`, sem iniciar), `session_list`. Cenário `20-greeter` (modo fake): tela sem painel, círculo da conta; senha errada mantém a tela; trocar para "joao" + senha `test` fecha a tela e o clover termina; log `joao: sh -c clover-session`. Conferência visual. O greetd real não está instalado aqui. |

## Etapa 13 — Instalação (em andamento: faltam pacotes e ISO)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 13.1–13.3 | v0.3.10 | 2026-11-16 | `tools/test-install.sh` (no `check.sh`): instala com `--destdir` numa pasta temporária, confere os 9 arquivos, o executável, o `/etc/greetd/config.toml` com `clover --greeter`; desinstala e confere que saiu. `--deps` e a instalação de verdade (com sudo) não rodam aqui de propósito. |
| 12.4 Bloqueio de tela | v0.3.11 | 2026-11-16 | Teste `unknown_user_is_refused` (PAM de verdade recusa conta inexistente), `lock_pixels`, `hits` (Lock no menu de energia). Cenário `21-lock` (sistema falso, senha `test`): a janela some ao bloquear, o clique onde ela estava não faz nada, senha errada mantém bloqueado com aviso, a certa desbloqueia e a janela volta. Conferência visual. |

## Etapa 14 — Terminal (em andamento: faltam área de transferência, seleção e Nerd Font/desenho de quadros)

| Subetapa | Versão | Data | Auditoria |
|----------|--------|------|-----------|
| 14.1 Decisão | v0.3.12 | 2026-11-16 | Usuário: "pode se inspirar" no terminal dele, "reescrito do zero". O do glove usa `alacritty_terminal`; a inspiração veio do terminal do mide (do zero). Registrado em D19. |
| 14.2 Emulação (parcial) e 14.4 terminal.lua | v0.3.12 | 2026-11-16 | 38 testes do núcleo (`parser`: UTF-8 partido, CSI com subparâmetros, OSC com BEL/ST, strings ignoradas; `grid`: rolagem, histórico, inserir/apagar, mudar tamanho; `terminal`/`csi`: quebra na última coluna, largos, tabulação, VT100, título/OSC 52/perguntas de cor, tela alternativa, região de rolagem do vim, modos do nvim, respostas DSR/DA/DECRQM; `sgr`; `keys`: teclas do xterm, colar, mouse SGR e antigo; `pty`: `stty size` e `tty` num PTY de verdade). 3 testes de atalhos, 4 do `terminal.lua` (o modelo é igual aos padrões). Cenário `22-terminal`: vermelho da paleta e `#123456` exato, cursor em bloco, `echo typed > typed.txt` digitado chega ao shell, tela alternativa com cursor em barra, volta da tela normal intacta, `exit` fecha a janela. Conferência visual. nvim de verdade não roda nos testes (fica para o usuário). |
| 14.2 (OSC 52) e 14.5 Seleção, copiar/colar | v0.3.13 | 2026-11-16 | Testes `texto_de_varias_linhas_e_ao_contrario`, `linha_quebrada_volta_inteira`, `linhas_do_historico`, `palavra_do_duplo_clique`. Cenário `23-terminal-clipboard`: duplo clique pinta a palavra com a cor da seleção (e só ela), Ctrl+Shift+C numa janela, Ctrl+Shift+V em outra janela grava `copy-me-please` num arquivo (passou pelo `wl_data_device` do clover); `printf` com OSC 52 e colar grava `clover-osc`. Achado e corrigido: o app criava o aparelho de colar depois de ganhar o foco e nunca recebia a oferta. Cenários `16-settings` e `20-greeter` seguem passando com o campo de senha. |
| 14.3 (parcial) Molduras, blocos, powerline, Nerd Font | v0.3.14 | 2026-11-16 | 6 testes `boxdraw` (linhas de borda a borda, cantos e cruzamentos, dupla com o meio vazio, blocos e oitavos, setas cheias, letras e ícones ficam com a fonte). Cenário `22-terminal`: `┌──┐` e `│` em três linhas sem fio entre as células (pixels nas emendas), seta `` cheia na base e vazia na ponta. Conferência visual ampliada. `tools/test-install.sh` segue OK; o download da fonte não roda nos testes (só na instalação de verdade). Ligaduras: não feitas. |
| 10.4 Copiar/recortar/colar, arrastar, ícones grandes, miniaturas | v0.4.0 | 2026-11-17 | Testes: `file_list` (3: endereços `file://` com espaço e acento, formato do GNOME com recortar, `uri-list` com comentário), `ops` (4: nomes "- Copy", cópia de pasta com atalho, mover sem entrar em si mesma, trabalho em thread), `selection` (2: clique/Ctrl/Shift, todos e recarregar), `thumbs` (1), `image::thumbnail` (1). Cenário `24-files-clipboard`: Ctrl+C/Ctrl+V para outra pasta, Cut/Paste pelos botões (sai da origem), ícones grandes com a miniatura da foto (vermelho/azul conferidos), arrastar sobre a pasta (destaque e aviso "Move to Documents") e soltar. `17-files` segue OK. Colar com o Nautilus/Dolphin: só pelo formato (testado em unidade), não com os apps de verdade. Arrastar para outros apps: não feito. |
| 10.5 Restaurar e esvaziar a lixeira | v0.4.0 | 2026-11-17 | Testes `trash` (restaurar recria a pasta de origem, não passa por cima de um arquivo existente, esvaziar, apagar de vez). Cenário `24-files-clipboard`: Delete → lixeira com "Original location", Restore devolve à pasta pessoal, Empty trash pergunta e esvazia. |
| **Etapa 10 concluída** | v0.4.0 | 2026-11-17 | Todas as subetapas 10.1–10.5 feitas e auditadas. |
| 4.8 Editar atalhos nas Configurações | v0.5.0 | 2026-11-17 | Testes: `check_binding` (normaliza `Super+Shift+Return`, recusa modificador e ação inválidos), caminho `keys.tiling.Mod4+Return`, `apply_typing` (apagar e digitar na ordem). Cenário `25-shortcuts`: criar `Mod+y` = abrir janela (o `settings.lua` recebe a linha; `combo Mod4+y` abre a janela verde), trocar `Mod4+Shift+t` por `Mod+u` (a antiga vira `false`; `Mod4+u` liga o tiling), "Reset all to defaults" (`Mod4+Shift+t` volta, `Mod4+y` some). Rodado 4× seguidas sem falha depois da correção dos BackSpace. A combinação é escrita, não capturada (Super+tecla chega ao clover antes do app). |
| 9.3 Teclado, mouse, touchpad, atalhos | v0.5.0 | 2026-11-17 | Fecha com a edição dos atalhos (4.8). |
| **Etapa 4 concluída** | v0.5.0 | 2026-11-17 | Subetapas 4.1–4.8 feitas e auditadas. |
| 7.2 Coluna da esquerda do menu Iniciar | v0.6.0 | 2026-11-17 | Teste `hits` do layout: caixinha de energia e a nova de usuário (desce a partir do botão; "Change account settings", "Lock", "Sign out"). Cenário `09-start-menu`: o botão de usuário abre a caixinha (conferida na captura) e "Change account settings" abre as Configurações em Accounts (barra azul em Accounts). |
| **Etapa 7 concluída** | v0.6.0 | 2026-11-17 | Subetapas 7.1–7.3 feitas e auditadas. |
| 11.3 (parcial) Ícones, descrições e categorias (AppStream) | v0.6.1 | 2026-11-17 | Testes: leitura da saída do `appstreamcli` (só apps de abrir, resumo em várias linhas, descrição com parágrafos, categorias, saída vazia), `dpkg-query` só com `ii`, junção apps + pacotes sem repetir, `wrap_lines`. Cenário `18-appcenter` (catálogo falso): ícone do catálogo e inicial para pacote sem ícone, Install/Remove pelos botões à direita, detalhes com ícone grande, categoria "Graphics & photography" e Install nela. Conferido também com o catálogo real desta máquina (só leitura, nada instalado): ícones do cache do Debian, GIMP como instalado, descrição em parágrafos. Falta: instalar sem terminal (agente do polkit). |
| 6.3 Bandeja (StatusNotifierItem) | v0.7.0 | 2026-11-18 | Testes `clover-tray`: endereços de registro (nome, nome+caminho, só caminho do libappindicator), ícone ARGB → RGBA e escolha do tamanho, árvore do dbusmenu (rótulos sem `_`, separador, escondido, marcado, desativado), propriedades do item (título pelo Id, Passive, pixmap). `clover-draw`: medidas do menu, imagem em pixels reduzida. Painel: ícones antes dos indicadores. Ponta a ponta num D-Bus isolado (`tray_dump` + `tray_testitem`): registro, ícone, menu, clique no menu e Activate chegam ao app, NewIcon relê. Cenário `26-tray`: ícone no painel, Activate com a posição, ícone trocado depois do NewIcon, botão do meio, menu acima do painel com o mouse em cima, clique em "Quit" chegando ao app, clique fora fechando. Com apps de verdade (Discord, nm-applet): ainda não testado. |
| **Etapa 6 concluída** | v0.7.0 | 2026-11-18 | Subetapas 6.1–6.5 feitas e auditadas. |
| 10.6 Explorador como na imagem do usuário | v0.7.1 | 2026-11-19 | Testes: `places` (5: `~` vai e volta, subir até This PC, endereço digitado, partes do caminho, títulos), `drives` (4: `/proc/self/mounts` com `\040`, escolha e ordem dos discos sem `/boot`/snap/repetidos do btrfs, nomes com rótulo, tamanhos de três algarismos e barra vermelha), `tabs` (aba aberta depois de fechar), barra de rolagem do `clover-ui` (pegador e arrastar). Cenário `17-files`: faixa recolhida (preto), abre pela aba Home e fecha depois do Delete, This PC com o bloco da pasta e a barra azul do disco inventado (100 de 250 GB), "Pin to Quick access" tira Pictures do painel e grava `quick_access` no `settings.lua`, aba nova com a sua pasta e a primeira continuando em This PC. `24-files-clipboard` refeito (Cut/Paste pela faixa aberta, lixeira pela aba Home). Conferido nas capturas com o tema Win11 de verdade (pasta temporária) contra a imagem: discos reais desta máquina lidos (só leitura). Não feitos: barra de ferramentas na barra de título (a moldura é do compositor) e o "⌄" de lugares recentes. |
| 2.7 layer-shell | v0.7.2 | 2026-11-19 | Cenário `27-layer-shell` com o `clover-testclient --layer`: Background na tela inteira cobre o papel de parede do clover; barra Bottom de 40 com zona exclusiva continua visível com uma janela maximizada por cima (a janela para acima dela) e também depois de trocar para tiling; Overlay no canto de cima à direita na frente da janela (e da barra de título dela). Foco do teclado (Exclusive ao aparecer, OnDemand no clique, volta para a janela ao fechar): implementado, sem teste automático (o app de teste não lê teclado); mako/wofi/waybar de verdade: não testados (não instalados aqui). Popups de superfícies de camada (menus da waybar) são desenhados com a superfície; sem ajuste para não sair da tela. |
| 5.3 Widgets: abas, menu suspenso, árvore, seletor de arquivo | v0.7.3 | 2026-11-19 | Testes `clover-ui`: menu suspenso abre e escolhe a terceira opção (fecha depois), abas trocam, árvore abre pela setinha sem contar como clique na linha, extensões aceitas, pastas primeiro e ocultas fora no seletor. Cenário `15-ui-gallery`: página Choosers, aba "Advanced" sublinhada (e a antiga não), árvore aberta com "Letters" escolhida. |
| 9.2 Fontes e seletor do papel de parede | v0.7.3 | 2026-11-19 | Teste `fonts::familias` (primeiro nome da linha, sem repetir, genéricas no topo). Cenário `16-settings`: "Browse" abre em `~/Pictures` (pasta e foto listadas), duplo clique na foto troca o papel de parede (verde na captura, caminho no `settings.lua`), cor de destaque pela aba Colors, fonte "serif" escolhida no menu suspenso grava no `settings.lua`. A lista de fontes da captura é a desta máquina (o cenário só escolhe uma genérica). |
| **Etapa 5 concluída** | v0.9.0 | 2026-11-19 | Subetapas 5.1–5.4 feitas e auditadas. |
| **Etapa 9 concluída** | v0.9.0 | 2026-11-19 | Subetapas 9.1–9.6 feitas e auditadas. |
| 11.3 Instalar sem terminal (agente do polkit, D22) | v0.10.0 | 2026-11-19 | Testes `clover-polkit`: linhas do `polkit-agent-helper-1`, conversa com um helper falso (senha certa e errada com a mensagem do PAM), usuários do grupo `sudo` (membros e grupo principal, quem está usando primeiro), pedido vai e volta pela entrada. `clover-appcenter`: comandos de root sem perguntas (apt/pacman), códigos do `pkexec` (126 cancelado, 127 sem agente), saída linha a linha e erro pela última linha. Cenário `28-polkit`: agente no D-Bus do cenário, pedido por `gdbus call` com `command_line`, janela com Yes azul, senha errada mostra o erro e continua, senha certa fecha a janela e o `gdbus` recebe `()`, o helper recebeu o bilhete e o usuário (`cookie-1 root`), Esc no segundo pedido devolve erro. `18-appcenter` segue OK (modo falso pelo mesmo caminho do trabalho em thread). Com o polkit de verdade (registro na sessão, `pkexec`): não testado aqui (precisa da sessão do usuário). |
| **Etapa 11 concluída** | v0.10.0 | 2026-11-19 | Subetapas 11.1–11.3 feitas e auditadas. |
| 8.2 Vários monitores (teste) | v0.11.0 | 2026-11-19 | Backend sem tela com `CLOVER_HEADLESS_OUTPUTS=2` (teste `junta_lado_a_lado` da captura). Cenário `29-multi-monitor` (640×400 cada): `per_output` vermelho no 1 e azul no 2; `span` com a metade verde no 1 inteiro e a rosa no 2 inteiro; `same` com as duas metades em cada um; troca de modo pela recarga do `config.lua`. Todos os outros cenários seguem com um monitor (o padrão). |
| **Etapa 8 concluída** | v0.11.0 | 2026-11-19 | Subetapas 8.1–8.2 feitas e auditadas. |
| 14.3 Ligaduras | v0.12.0 | 2026-11-19 | Testes `ligature`: trechos de símbolos (`->`, `!=`, `===`), nada em `x = 1`, corte em 8, estilo diferente separa. `terminal.lua`: o modelo continua igual aos padrões (`ligatures = false`). Conferido na captura com a JetBrainsMono Nerd Font Mono desta máquina (`->` → seta, `!=` → ≠, `===`, `<=` → ≤, `=>` → ⇒), sem cenário automático: depende de a fonte estar instalada. |
| **Etapa 14 concluída** | v0.12.0 | 2026-11-19 | Subetapas 14.1–14.5 feitas e auditadas. |
| Novo nome: Clover (D24) | v0.12.6 | 2026-11-28 | Nome antigo trocado em todos os arquivos, pastas e conteúdos (`git grep -i` sem resultado, exceto o registro na D24 e no CHANGELOG); cargas OSC 52 em base64 dos testes refeitas com o nome novo. Trevo do botão Iniciar conferido em capturas nas escalas 1, 2 e 4; cenário `09-start-menu` confere o fundo do botão fora do trevo. `tools/check.sh` com saída 0 (31/31 cenários). |
| 15.1 Toolkit: menus, caixas de diálogo, divisores | v0.12.7 | 2026-11-28 | Testes `menus` (6: barra abre e escolhe; clique fora fecha sem apertar o botão de baixo e o botão volta a funcionar depois; item apagado não escolhe; submenu abre com o mouse e escolhe; teclado com setas pulando separador e apagado, direita no submenu, Enter, Esc; menu empurrado para dentro da janela; `next_selectable` dá a volta) e `panels` (3: arrastar a borda da coluna com limites e sem arrastar de longe; painel de baixo arrastável sobre a barra de status; caixa de diálogo tapa o botão de trás, X vermelho no hover, X e Esc pedem para fechar). Cenário `15-ui-gallery` (página Menus, pela placa): menu da barra aberto, linha acesa e submenu à direita, opção ligada pelo menu (quadrado azul) e menu fechado, menu de contexto no botão direito, caixa de diálogo com borda e fundo #2B2B2B, X vermelho, fechada pelo X. Conferido nas capturas. `tools/check.sh` com saída 0. |
| 15.2 Esqueleto do gerenciador no arranjo do Explorer++ | v0.12.8 | 2026-11-28 | Testes `clover-files` (29): `tree` (o que abrir para mostrar o lugar, inclusive disco mais comprido e a lixeira como raiz; linhas com pastas de verdade: ordem, ocultas, pasta vazia perde a setinha, discos em This PC), `commands` (atalhos, letra maiúscula com Shift, letras sem Ctrl não são atalho), `tab` (fechar abas, escolhidos na ordem da lista), `places` (subir, endereço digitado, títulos); `clover-ui` `panels` (coluna começa embaixo do já desenhado); `tool_icons` (todos desenham, traço nítido em escala 1 e 2). Cenário `17-files` (pela placa): menus, botões, lista com ícone do tema e desenhado, árvore e aba aberta; apagar pelo botão vai para a lixeira (`.trashinfo`); duplo clique entra e a árvore destaca a pasta; Actions → New Folder já renomeando; voltar; F2 para nome oculto e Ctrl+H; Ctrl+L com caminho digitado; menu de contexto → Open in New Tab; trocar de aba e fechar com o botão do meio. Cenário `24-files-clipboard`: Ctrl+C/Ctrl+V entre pastas, miniatura da foto no painel de detalhes (vermelho/azul), recortar/colar pela barra, Delete e Restore pelo menu de contexto na lixeira, File → Empty Trash com a caixa de pergunta. Capturas conferidas. Fica para as próximas subetapas: modos de visão, colunas e ordem (15.3), recursos das abas (15.4), copiar para/mover para, apagar de vez, links, desfazer, arrastar, propriedades (15.5), seleção por curinga e filtro (15.6), favoritos e barras (15.7), ferramentas (15.8). `tools/check.sh` com saída 0 (31/31). |
| 15.3 Modos de visão, colunas, ordem e grupos | v0.12.9 | 2026-11-28 | Testes (`clover-files` 38, `clover-ui` 29): `view_mode` (próximo modo, células por linha, setas na grade e na lista em colunas, sem sair da lista), `columns` (permissões como no `ls`, textos das células com dono conhecido e desconhecido, pasta sem tamanho, colunas iniciais e nomes), `arrange` (pastas primeiro em todas as ordens, nome/tamanho/data/tipo nos dois sentidos, grupos de tamanho, nome e data com as fronteiras de hoje/ontem/semana/mês/ano), `users` (`/etc/passwd`), `hscroll` (rodinha rola para os lados sem passar do fim). Cenário `32-files-views` (pela placa, tema falso com cores por tipo): dois cliques em Size põem o maior em cima; botão direito no título → Owner aparece (borda em 1109); botão Views → Thumbnails com a miniatura vermelha/azul; seta para a direita na grade escolhe a célula seguinte; View → View Mode → Details e Group By → Type (títulos dos grupos, pasta e PDF nos lugares); Select Columns: Move Up três vezes leva Owner para antes de Date modified, Reset e OK voltam às colunas do começo; View Mode → List em colunas. Capturas dos seis modos conferidas. Não feito: rolagem para os lados na lista em detalhes (colunas que passam da largura ficam cortadas), lembrar colunas/ordem entre sessões (vai para as opções, 15.8). `tools/check.sh` com saída 0 (32/32). |
| 15.4 Abas | v0.12.10 | 2026-11-28 | Testes (`clover-files` 44): `tab` (aba aberta depois de mover para a direita/esquerda, fechar as outras e as da direita respeitando as travadas), `tab_state` (vai e volta com todos os campos, linhas estragadas puladas, nome com TAB não estraga, grava e lê o arquivo). Cenário `33-files-tabs`: "+" e Rename Tab "Work" (gravado no arquivo de abas), Lock Tab com cadeado e o botão do meio sem fechar, Duplicate Tab entra logo depois, arrastar a travada para o começo, Close Other Tabs mantém a travada (o bug que fechava o programa foi achado aqui), Lock Tab and Address abre Documents numa aba nova, fechar a janela (`action kill`) e abrir de novo traz as três abas com a aberta certa (captura conferida). Sem dica com o caminho ao passar o mouse na aba (o toolkit ainda não tem dicas). `tools/check.sh` com saída 0 (33/33), depois de liberar 191 GB de artefatos antigos da `target` (disco cheio). |
| 15.5 Operações com arquivos | v0.12.11 | 2026-11-29 | Testes (`clover-files` 49; o número 52 escrito antes estava errado, corrigido na v0.12.12): `ops` (atalho e link físico com "- Shortcut", pasta sem link físico, trabalho em thread devolvendo origem/destino), `undo` (renomear, pasta nova só vazia, atalho, lixeira, cópia para a lixeira, mover de volta), `properties` (soma sem seguir links, milhares), `commands` (Shift+Delete, Alt+Enter, Ctrl+Z). Cenário `34-files-operations`: arrastar notes.txt para Documents (contorno azul e "Move to Documents" na barra, conferido na captura) e Ctrl+Z traz de volta; Copy To Folder pela árvore da caixa; Paste Shortcut em Pictures (o atalho lê o original); Properties liga Execute e o ícone vira o de programa; Shift+Delete pergunta e apaga de vez. Cenário `35-files-dnd`: duas janelas no tiling, notes.txt arrastado da esquerda para fora dela vira o arrasto do Wayland e cai na de Pictures (cópia criada, original fica; captura conferida). Com outros apps de verdade (Nautilus, Firefox): não testado aqui. Sem desfazer para apagar de vez (por definição). `tools/check.sh` com saída 0 (35/35). |
| 15.6 Seleção e filtro | v0.12.12 | 2026-11-29 | Testes (`clover-files` 52): `wildcard` (`*`, `?`, maiúsculas, vários padrões), `selection` (inverter, muitos de uma vez), `commands` (Ctrl+I, Ctrl+Shift+A). Cenário `36-files-selection`: Ctrl+Shift+A "*.pdf" + Enter escolhe os PDFs, Ctrl+I inverte, Select All Of Same Type pega os .txt, Filter "*.pdf" deixa só pasta e PDFs, Clear Filter volta tudo. Achado aqui: Enter não redesenhava (corrigido no `clover-ui`). Filtro não é lembrado entre sessões. `tools/check.sh` com saída 0 (36/36). |
| 15.7 Favoritos, barra de discos e de programas | v0.12.14 | 2026-12-09 | Testes (`clover-files` 62): `bookmarks` (vai e volta, linhas estragadas e TAB no nome, "todas as abas" sem repetir pasta, vizinho para mover sem sair da lista, número no fim do comando, grava e lê o arquivo), `programs` (palavras com aspas simples e duplas, itens escolhidos no fim do comando, nome do ícone pelo executável, vai e volta e grava), `commands` (Ctrl+D, Ctrl+Shift+B). Cenário `37-files-bookmarks` (as três barras pelo config): Ctrl+D + Enter em Home e em Documents (os dois na barra e no arquivo), clique no favorito volta para Home, Manage Bookmarks com Move Down e o nome trocado para "HomeZ" (gravado), o primeiro da barra passa a ser Documents, Delete pelo menu da barra (sai do arquivo), Bookmark All Tabs acrescenta só Pictures, favorito pelo menu Bookmarks, Local Disk (/) pela barra de discos (linha escolhida na árvore), New Application Button "Copy" = `cp -t Documents` com a.txt escolhido copia para Documents. Capturas conferidas. Não feito: pastas dentro dos favoritos (a lista é plana), arrastar para a barra, recarregar os favoritos mudados por outra janela aberta ao mesmo tempo (cada janela lê ao abrir), lembrar as barras ligadas pelo menu (vai para as opções, 15.8). `tools/check.sh` com saída 0 (37/37). |
| 15.8 Ferramentas | v0.13.0 | 2026-12-09 | Testes (`clover-files` 79): `attributes` (cada atributo, ida e volta dos nomes, fatos de um caminho: oculto só leitura, link para pasta), `color_rules` (regra vai e volta com e sem atributo, cor e atributo errados ficam de fora, a primeira que casa vence), `search` (nome com e sem subpastas, ocultos, maiúsculas, links, pastas, link para cima sem volta infinita, Stop devolve o que achou), `split` (contas, nomes, dividir e juntar 2500 bytes, nada sobrescrito), `shred` (zeros por cima, pasta destruída sem tocar no alvo do link nem sobrar nome de zeros), `folder_listing` (colunas, totais, sem espaço no fim), `permissions_dialog` (só os bits mexidos mudam, setuid fica, datas vão e voltam, aplica em dois arquivos com modos diferentes, data errada dá erro), `options` (só o que mudou é gravado; todas as opções gravadas no `settings.lua` voltam pelo config), `choices` (botões de opção quebram a linha), `commands` (Ctrl+F); `clover-config` (`save_one` não passa por cima do `config.lua`, `is_fixed`). Cenário `38-files-tools`: Ctrl+F `*.txt` acha o da subpasta e o duplo clique abre Documents com ele escolhido; Split File em 0.01 KB cria 3 partes (a primeira com `abcdefghij`); Destroy Files (3 passadas) apaga o original; partes por curinga + Merge Files refazem `data.bin` com o conteúdo certo; Set Permissions and Dates liga o rodar do dono (`-rwx` pelo `stat`) e a data 2020-01-02 03:04 (na lista e na listagem); Save Folder Listing grava a tabela; Options sem barra de status e com a de discos, View → Application Toolbar e Customize Colors `*.txt = #4FC3F7` gravados no `settings.lua` e valendo na hora; fechar e abrir a janela traz barras e cores de volta. Capturas conferidas. Open Terminal Here e copiar caminhos já existiam desde a 15.2. Não feito: lembrar colunas e ordem entre sessões, mudar a data de criação (o Linux não deixa), busca por conteúdo, tamanho ou data, destruir na lixeira. Aviso no `shred.rs`: em SSD/btrfs o conteúdo antigo pode ficar no disco. `tools/check.sh` com saída 0 (38/38). |
| **Etapa 15 concluída** | v0.13.0 | 2026-12-09 | Subetapas 15.1–15.8 feitas e auditadas. |
| 16.1 Configurações como o Windows 10 | v0.13.1 | 2026-12-09 | Plano no OpenSpec (`openspec/changes/settings-win10-look`, validado com `--strict`). Testes: `catalog` (cada página em uma categoria, ordem da spec, nomes antigos e novos da linha de comando, nome desconhecido → Home, busca por nome antes de palavra-chave e sem maiúsculas, histórico do voltar, links só para páginas de verdade), `home` (3 colunas em 980, 4 em 1300, ladrilhos centralizados), `clover-draw::settings_icons` (24 ícones desenham em escala 1 e 2; traço reto nítido), `clover-ui` (`settings_icon` no lugar certo). Cenário novo `39-settings-home`: página inicial com os 6 ícones, ladrilho Personalization abre Background com a marca, Home volta, busca "wallpaper" empurra a grade e Enter abre Background, voltar, "No results" e Esc, "resolution" abre Display, link "Background" de Related settings, `clover-settings xyz` abre a página inicial, voltar apagado sem histórico. Cenários `16-settings`, `25-shortcuts` e `09-start-menu` (a marca da página de contas) refeitos com as posições novas (tudo o que gravavam continua gravando); `19-indicators` passa sem mudança. Capturas conferidas. `tools/check.sh` com saída 0 (39/39). |
| 16.2 Bandeja e Central de Ações | v0.13.2 | 2026-12-10 | Plano no OpenSpec (`openspec/changes/tray-win10-flyouts`). Testes: `clover-system` (bateria: 30 Wh / 12 W = "2 h 30 min remaining", `nmcli radio all`, redes conhecidas), `clover-draw` (layout e pixel do painel de rede, da bateria, da caixinha da seta, do cartão de notificação e da Central; ícones novos), `clover-notify` (marcação, urgência, tempo, ações em pares; `dbus-daemon` próprio: números novos, `replaces_id`, segundo servidor recusado), `clover` (ordem das redes, fixados × escondidos, menus do sistema, botões de ação), `clover-config` (opções novas). Cenários `40-tray-flyouts` (rede, senha errada e certa, Wi-Fi, avião, Bluetooth, volume, bateria), `41-notifications` (aviso, ação, `default`, tempo, Central, ×, Clear all, Focus assist, Tiling, crítica) e `26-tray` (seta e caixinha); capturas conferidas. `tools/check.sh` passando. |
| 16.3 Área de trabalho ativa | v0.14.0 | 2026-12-10 | Plano no OpenSpec (`openspec/changes/desktop-icons`). Testes: `clover-desktop` (37: grade 1920×1040 em médio = 25×10, célula sob o ponto, primeira livre e mais perto pulando ocupadas, ordem com o Trash e as pastas primeiro por nome/tamanho/tipo/data, lugares guardados e o que saiu da grade volta; `desktop-icons.txt` vai e volta, linha estragada ignorada, nome com TAB fora; ordem da grade no Shift, retângulo em qualquer direção, o que ele toca, com Ctrl soma; pasta com arquivos, atalho de app com o nome do app, pasta Desktop criada, lixeira cheia; linhas dos menus com o ponto, as marcas, os apagados do `config.lua`, Undo/Paste apagados, ordem do Windows, menu do Trash; renomear sem a extensão, primeira tecla troca o nome, nome repetido; nome em 2 linhas; área livre sem o painel; argumentos; `Open with` com o arquivo no `%U`), `clover` (`desktop_icons`: dois monitores = dois apps com o primeiro principal, monitor que sai perde o app, desligado para todos, reinício no máximo a cada 5 s, processo que termina sai da lista), `clover-ui` (pixel: sem `clear_color` o alfa fica 0 onde nada foi desenhado; o padrão pinta o fundo), `clover-files` (`--properties`), `clover-config` (seção `desktop`). Cenário `42-desktop` (dois monitores sem tela): dois `clover-desktop` (`--primary` só no primeiro) e os ícones só no principal, clique, retângulo com o contorno e dois escolhidos, clique no vazio, duplo clique abre o `clover-files` na pasta, arrastar para a quarta coluna e o lugar mantido depois de matar o app (reiniciado pelo clover), soltar sobre a pasta move o arquivo, Ctrl+Z, F2 com o nome sem a extensão escolhido, aviso de nome repetido, Delete e Ctrl+Z, Ctrl+C/Ctrl+V ("todo - Copy.txt"), menu do vazio com o View aberto, View > Large icons (gravado no `settings.lua`), New > Folder com o renomear, Properties abre a caixa do `clover-files`, Shift+Delete com a pergunta, Empty Trash com a pergunta. Capturas conferidas. Não testado automaticamente: arrastar para uma janela do `clover-files` e receber de outro app (o mesmo caminho do arrastar e soltar do Wayland, já testado no `35-files-dnd`), Open with... (lista os apps; só o comando tem teste). Nota: soltar no `clover-files` copia (como entre janelas dele), não move. `tools/check.sh` passando. |
| **Etapa 16 concluída** | v0.14.0 | 2026-12-10 | Subetapas 16.1–16.3 feitas e auditadas. |
