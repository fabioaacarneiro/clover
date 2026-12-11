# Tasks

Cada grupo fecha com um commit próprio. Antes de cada commit:
- `nice -n 19 tools/check.sh` passando;
- o PATCH sobe (D6);
- uma entrada no `CHANGELOG.md`;
- a subetapa marcada no `agents/PLAN.md` e no `agents/COMPLETED.md`.

O último grupo fecha a etapa 18, e aí a MINOR sobe para 0.16.0.

## 1. Plano e lógica pura

- [x] 1.1 Reler `agents/*.md` e criar no `agents/PLAN.md` a "Etapa 18 — Captura e
  compartilhamento de tela" com as subetapas:
  - 18.1 protocolo `wlr-screencopy`;
  - 18.2 teclas de print e área de transferência;
  - 18.3 recorte de tela;
  - 18.4 portal e instalação.

  Registrar a D28 no `agents/DECISIONS.md`: `wlr-screencopy` com `shm` antes do `ext`,
  a captura desenhada fora da tela e o recorte pelo compositor.
  Verificar: ler os trechos novos.
- [x] 1.2 Criar `crates/clover/src/screencopy_logic.rs` com estas funções puras e os testes:
  - retângulo lógico → pixels físicos, com a escala e o corte nas bordas;
  - `buffer_ok`;
  - `refuse_reason` (buffer errado, monitor ausente, captura desligada, tela bloqueada);
  - recortar uma imagem RGBA;
  - cortar o dano ao retângulo.

  Verificar: `cargo test -p clover screencopy_logic`.
- [x] 1.3 Criar `crates/clover/src/screenshot.rs` com as funções puras e os testes:
  - `next_screenshot_name` (menor N livre, ignora outros nomes);
  - `compose_outputs` (monitores lado a lado e em escalas diferentes numa imagem só);
  - `darken`.

  Verificar: `cargo test -p clover screenshot`.

## 2. Protocolo `wlr-screencopy` (18.1)

- [x] 2.1 Função `capture_output(renderer, state, output, with_cursor)` no `render.rs`:
  desenha os elementos do monitor numa textura fora da tela e devolve o RGBA
  (`CaptureCanvas`, `draw_capture` e `read_capture`). O `shot` do `debug.rs` continua
  como está: no headless ele já lê uma textura fora da tela, e trocá-lo mudaria as
  capturas de 52 cenários sem testar nada novo.
  Verificar: os cenários antigos passam (`tools/ui-test.py`).
- [x] 2.2 `handlers/screencopy.rs`:
  - o global `zwlr_screencopy_manager_v1` v3 no `state.rs`;
  - `capture_output` e `capture_output_region` criam o frame e mandam `buffer`
    (`Xbgr8888`) e `buffer_done`;
  - `copy` e `copy_with_damage` entram em `screencopy.pending`;
  - `destroy` tira o pedido da lista;
  - dois pedidos no mesmo frame encerram o app com o erro `already_used`.
- [x] 2.3 Atender os pedidos no fim do `render_output` de cada monitor:
  - escrever no buffer `wl_shm` (`with_buffer_contents_mut`);
  - mandar `flags`, `damage` (só no `copy_with_damage`) e `ready` com o horário;
  - `failed` pelo `refuse_reason`;
  - `copy` sem dano pede um quadro novo;
  - monitor que saiu dá `failed` aos pedidos dele.
- [x] 2.4 Chave `general.screen_capture` (padrão `true`) no `clover-config`, no
  `config-reference.lua` e no teste de leitura da configuração.
- [x] 2.5 `clover-testclient --screencopy X,Y,L,A[,nocursor][,wrongsize]` grava
  `screencopy.png` ou escreve `failed` em `screencopy.txt`. No `ui-test.py`, os comandos
  `expect-png ARQUIVO X Y RRGGBB` e `expect-size ARQUIVO L A`, com a documentação no
  cabeçalho.
- [x] 2.6 Cenário `tests/ui/53-screencopy.scn` com `require grim`:
  - `grim` com a cor do papel de parede e de uma janela;
  - um pedaço da tela no tamanho certo;
  - escala 1.25 com o tamanho físico;
  - buffer errado dá `failed` e o clover continua vivo;
  - `general.screen_capture = false` dá `failed`;
  - tela bloqueada dá `failed`.

  Verificar: `tools/ui-test.py screencopy` e o commit (v0.15.2).

## 3. Teclas de print e área de transferência (18.2)

- [x] 3.1 Ações `screenshot screen|save|window|snip` no enum `Action` e no parser, com os
  atalhos padrão (`Print`, `Super+Print`, `Alt+Print`, `Super+Shift+S`) no `keymap.rs`
  e no `config_reference.lua`, e os testes de leitura.
- [x] 3.2 Compositor dono da área de transferência:
  - `SelectionUserData = Option<Arc<Vec<u8>>>`;
  - `set_data_device_selection` com `image/png`;
  - `send_selection` escreve numa thread.
- [x] 3.3 As ações `screen`, `window` e `save` no `actions.rs`, pelo `capture_output` e
  pelo `compose_outputs`:
  - `save` grava em `~/Pictures/Screenshots/Screenshot (N).png` e escurece a tela por um
    quadro (sem animação);
  - `window` recorta a janela ativa com a moldura da captura do monitor (ver design,
    D-5).
- [x] 3.4 Cenário `tests/ui/54-print-keys.scn` com `require wl-paste`:
  - `press Print`, e `wl-paste --list-types` mostra `image/png`;
  - o PNG colado tem o tamanho da tela;
  - `Super+Print` duas vezes cria `Screenshot (1).png` e `Screenshot (2).png`;
  - `Alt+Print` tem o tamanho da janela;
  - copiar um texto depois troca a área de transferência.

  Verificar: `tools/ui-test.py print` e o commit (v0.15.3).

## 4. Recorte de tela (18.3)

- [x] 4.1 `crates/clover/src/snip.rs` com o estado e as contas puras e os testes:
  - modos;
  - arraste normalizado em qualquer direção;
  - clique sem arraste não recorta;
  - janela sob o ponto;
  - monitor sob o ponto;
  - retângulo final em pixels físicos.
- [x] 4.2 Abrir o recorte:
  - capturar cada monitor, gerar as texturas normal e escurecida;
  - desenhar a imagem escurecida, a área escolhida com as cores normais (ou a janela sob
    o mouse) e o cursor em cruz. Sem borda na seleção: as cores normais contra o resto
    escurecido já mostram a área, como no Windows 10;
  - a barra plana no alto do monitor principal com os ícones de traço de Rectangular,
    Window e Fullscreen snip e o botão de fechar (`clover-draw`, D8).
- [x] 4.3 Entrada: no `filter_key` e nos cliques, o recorte aberto recebe tudo logo depois
  da tela bloqueada. Esc e o botão de fechar cancelam, e soltar o botão ou clicar termina.
  Terminar copia o recorte para a área de transferência (3.2).
- [x] 4.4 `add_local_notification` (ids numa faixa própria, ver D-7) e o aviso "Snip copied to clipboard" com a
  miniatura. O clique salva com o `next_screenshot_name` e roda `xdg-open` (no fake do
  `clover-system`, a ação vai para o log).
- [x] 4.5 Cenário `tests/ui/55-snip.scn`:
  - `combo Mod4+Shift+s` e uma captura da tela escurecida com a barra (pixels);
  - arrastar um retângulo, com `wl-paste` no tamanho certo e a cor da área;
  - Esc não muda a área de transferência;
  - Window snip pega a janela;
  - o clique no aviso cria o arquivo em `home/Pictures/Screenshots`.

  Conferir as capturas. Verificar: `tools/ui-test.py snip` e o commit (v0.15.4).

## 5. Portal, instalação e fechamento (18.4)

- [ ] 5.1 `data/xdg-desktop-portal/clover-portals.conf` e
  `data/xdg-desktop-portal-wlr/clover` (D-8). O `tools/install.sh` grava os dois em
  `/etc/xdg/...` (e os tira no `--uninstall`) e instala `xdg-desktop-portal`,
  `xdg-desktop-portal-wlr` e `xdg-desktop-portal-gtk` no apt, dnf e pacman.
  Verificar: `tools/test-install.sh` (instalação num `DESTDIR`) lista os arquivos novos.
- [ ] 5.2 `DEVELOPMENT.md`: como testar o compartilhamento de tela na sessão de verdade,
  o comportamento com vários monitores (`chooser_type`) e os comandos novos do
  `ui-test.py`.
- [ ] 5.3 Fechar a etapa 18:
  - `nice -n 19 tools/check.sh` com saída 0;
  - versão 0.16.0;
  - `CHANGELOG.md`;
  - `agents/PLAN.md` (etapa ✅), `agents/COMPLETED.md` e `agents/NOTES.md` (lições);
  - commit "Captura e compartilhamento de tela (v0.16.0)".

  Pedir ao usuário que teste na sessão de verdade: o Meet no navegador e o `grim`.

## Workflow follow-up

- Depois do commit: `openspec archive screen-capture`, para levar as specs novas
  (`screen-capture` e `screenshot-tool`) para `openspec/specs/`.
