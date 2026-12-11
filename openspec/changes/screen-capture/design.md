# Design

## Context

O motivo da mudança está em `proposal.md` (Why); o comportamento esperado, nos specs
desta mudança. Este documento fala só do estado atual do código e das escolhas de
implementação.

O que o código tem hoje (lido para este plano):

- **Captura interna de teste.** O comando `shot CAMINHO` do `debug.rs` preenche
  `state.screenshot_request`. No `render.rs`, o `render_output` desenha o quadro do monitor
  com `age = 0` e chama `save_screenshot`, que usa `read_frame` (`copy_framebuffer` +
  `map_texture`, com as linhas invertidas quando `flipped`) e `save_png`. Isso lê o
  framebuffer de verdade: o cursor aparece ou não conforme o backend (`with_cursor` é falso
  no `--winit` e só liga no headless com `CLOVER_HEADLESS_CURSOR`).
- **Protocolos escritos à mão.** O `handlers/idle.rs` (ext-idle-notify) mostra o jeito:
  `GlobalDispatch` e `Dispatch` implementados direto para `Clover`, com o global criado no
  `state.rs`. O `wlr-screencopy` vem do `smithay::reexports::wayland_protocols_wlr`
  (`screencopy::v1::server`), que o Smithay já compila com a parte de servidor.
- **Área de transferência.** O `SelectionHandler` do `Clover` tem `SelectionUserData = ()`
  e não implementa `send_selection`: hoje o compositor nunca é dono da seleção. O Smithay
  0.7 tem `set_data_device_selection(dh, seat, mime_types, user_data)` e chama
  `SelectionHandler::send_selection` quando um app quer colar.
- **Desenho.** Os três backends (`drm.rs`, `winit.rs`, `headless.rs`) chamam
  `render::render_output`, que devolve o dano do quadro. As peças do compositor (painel,
  menus, OSD, avisos) viram `CloverElement` em `elements_for_output`.
- **Avisos.** O `NotificationsState` (`notifications.rs`) guarda os avisos que chegam pelo
  D-Bus (`clover-notify`) e desenha os toasts e a Central de Ações. Ele não tem como receber
  um aviso do próprio compositor.
- **Teclas.** As ações estão no enum `Action` (`clover-config/src/keys.rs`), com os
  padrões em `keymap.rs` e no `config_reference.lua`. O `filter_key` (`input.rs`) já trata
  painéis abertos antes dos atalhos; o recorte entra nessa mesma fila.
- **Instalação.** O `tools/install.sh` já instala `pipewire` e `wireplumber` nas três
  famílias de distro e grava arquivos em `/etc` (PAM, greetd).
- **Pacotes no Debian 13** (conferido na máquina do usuário): `grim` 1.4.0 e
  `xdg-desktop-portal-wlr` 0.7.1. As duas versões só conhecem o `wlr-screencopy`; o
  `ext-image-copy-capture` só chegou no `grim` 1.5 e no `xdpw` 0.8.

## Goals / Non-Goals

**Goals:**
- O `grim`, o OBS (wlrobs ou portal) e o compartilhamento de tela do navegador funcionam
  na sessão do Clover.
- Um só caminho para capturar a imagem de um monitor, usado pelo protocolo, pelas teclas
  de print e pelo recorte.
- Lógica pura e testada à parte: nomes de arquivo, retângulos do recorte, recorte da imagem,
  imagem escurecida, validação do buffer do app, área com dano.

**Non-Goals:**
- `ext-image-copy-capture` e `ext-image-capture-source` (capturar uma janela pelo
  protocolo). Ficam para quando o Debian tiver `grim` 1.5 e `xdpw` 0.8.
- Buffers `linux-dmabuf` na captura (cópia sem passar pelo processador). Fica para a parte
  de desempenho do roteiro (item 3).
- Recorte à mão livre (Free-form snip) e o editor do Snip & Sketch.
- Um seletor de monitor próprio para o portal com vários monitores. O `xdpw` escolhe
  sozinho (ver Riscos).
- Gravar vídeo da tela pelo próprio Clover.

## Decisions

### D-1: `wlr-screencopy` v3, só com `wl_shm`
**Escolha:** implementar o `zwlr_screencopy_manager_v1` versão 3 e anunciar só um formato
`wl_shm` (`Xbgr8888`, que é o `Abgr8888` que o `copy_framebuffer` já lê, com o alfa
ignorado). Nenhum evento `linux_dmabuf`.
**Por quê:** é o que o `grim` e o `xdpw` do Debian 13 falam. O `xdpw` 0.7 aceita `shm`
quando não há `linux_dmabuf`.
**Alternativas:** `ext-image-copy-capture` (mais novo, mas nenhum programa instalado o usa
ainda); as duas versões juntas (o dobro de código agora, sem uso).

### D-2: Captura num desenho próprio, fora da tela
**Escolha:** uma função `capture_output(renderer, state, output, with_cursor)` desenha os
elementos do monitor numa textura fora da tela (`GlesRenderer` + `Offscreen<GlesTexture>`)
e lê os pixels com `copy_framebuffer` (o mesmo caminho do `read_frame`). O framebuffer de
verdade não é usado.
**Por quê:** o cursor fica sob controle de quem pede (`overlay_cursor`), o resultado é igual
nos três backends (sem `flipped`, sem plano de cursor da placa) e as teclas de print podem
capturar sem esperar o próximo quadro da tela.
**Custo:** um desenho a mais por captura. No compartilhamento de tela isso só acontece
quando há dano (D-3).
**Alternativa:** ler o framebuffer logo depois do `render_output`. Seria mais barato, mas o
cursor dependeria do backend e o tela-apagada do DRM não teria quadro.

### D-3: Pedidos esperam o próximo quadro do monitor
**Escolha:** cada `copy`/`copy_with_damage` entra numa lista `screencopy.pending` com o
monitor, o retângulo, o cursor e o buffer. No fim do `render_output` de um monitor, o
`render.rs` atende os pedidos daquele monitor:
- `copy` é atendido no próximo quadro;
- `copy_with_damage` só quando o quadro teve dano. O dano que o `OutputDamageTracker`
  devolve vira os eventos `damage`, cortados ao retângulo pedido.

Para um pedido esperando não ficar parado numa tela sem mudança, `copy` (sem dano) marca o
monitor para redesenhar.
**Por quê:** é o comportamento que o protocolo descreve, e reaproveita o dano que o Smithay
já calcula. Uma tela parada não gasta nada (spec "Tela parada").

### D-4: Lógica pura em `screencopy_logic.rs`, protocolo em `handlers/screencopy.rs`
**Escolha:**
- `screencopy_logic.rs` (sem Smithay, com testes): converter o retângulo pedido (lógico)
  para pixels físicos com a escala do monitor e cortar nas bordas; conferir o buffer
  (`buffer_ok(formato, largura, altura, passo, anunciado)`); recortar uma imagem RGBA;
  cortar o dano ao retângulo.
- `handlers/screencopy.rs`: só os `Dispatch`, como o `idle.rs`.

Os casos de "falha" do spec (buffer errado, monitor que saiu, captura desligada, tela
bloqueada) são decididos numa função pura `refuse_reason(...) -> Option<&str>`, com testes.

### D-5: Teclas de print e recorte desenhados pelo compositor (D13)
**Escolha:**
- As ações `screenshot screen|save|window|snip` entram no enum `Action`.
- `screen` e `save` juntam os monitores numa imagem só (`compose_outputs`, pura), nas
  posições do arranjo e na escala de cada um. Com escalas diferentes, cada monitor fica no
  seu tamanho físico, e a imagem usa a posição lógica vezes a maior escala.
- `window` recorta a janela ativa (com a moldura) da captura do monitor dela. A
  janela ativa normalmente está na frente, e é mais simples que desenhar a janela
  sozinha. Algo por cima dela, como um menu aberto, sai junto.
- O recorte (`snip.rs`) é um estado com o modo, o ponto do arraste e o retângulo, e só as
  contas (normalizar o arraste, escolher a janela sob o ponto, retângulo final em pixels)
  ficam em funções puras testadas. Ao abrir, ele captura cada monitor uma vez e guarda duas
  texturas: a imagem normal e a escurecida (`darken`, pura: cada canal × 0,5). Escurecer
  pela própria imagem cumpre a D7 (sem transparência).
- A barra do recorte é desenhada como os outros menus do compositor (`clover-draw`), com
  ícones de traço desenhados por código (D8).
- No `filter_key` e nos cliques, o recorte aberto vem logo depois da tela bloqueada: tudo
  vai para ele.

**Alternativa:** um app separado em `layer-shell` com a camada `overlay`. Ele precisaria do
próprio protocolo de captura para congelar a tela, e mais um processo.

### D-6: O compositor dono da área de transferência
**Escolha:** `SelectionUserData` vira `Option<Arc<Vec<u8>>>` (os bytes do PNG). Ao copiar,
o compositor chama `set_data_device_selection(dh, seat, vec!["image/png"], Some(png))`.
O `send_selection` escreve os bytes no descritor num `std::thread::spawn`, para um app lento
em ler não travar o laço.
**Codificar o PNG:** é síncrono (`Pixmap::encode_png` do `clover-draw`). Leva dezenas de ms
numa tela 1080p no binário de release, uma vez por tecla, e é mais simples que mandar a
imagem para uma thread e esperar a volta.

### D-7: Aviso do recorte vindo do compositor
**Escolha:** `Clover::add_local_notification(summary, body, snip_path)` cria um aviso
sem passar pelo D-Bus. Ele aparece mesmo sem o servidor de notificações ligado. O id vem
de uma faixa separada, a partir de `0x8000_0000` (mudado na implementação: o servidor do
D-Bus roda em outra thread e conta os ids dele, então dividir a mesma sequência pediria
uma trava; com faixas separadas os ids nunca se repetem e o clover sabe que o aviso é
dele sem consultar nada). A miniatura é o próprio recorte, gravado em
`$XDG_RUNTIME_DIR/clover-snip-<ms>.png` (um por aviso; apagado quando o aviso sai). O
clique chama `save_and_open_snip`: grava em `~/Pictures/Screenshots` e roda `xdg-open`
no arquivo.
**Nome do arquivo:** `next_screenshot_name(nomes_existentes) -> String` (pura), menor N livre.

### D-8: Portal configurado pela instalação, não pelo compositor
**Escolha:** dois arquivos em `data/`, instalados pelo `install.sh`:
- `/etc/xdg/xdg-desktop-portal/clover-portals.conf`:
  `default=gtk`, `org.freedesktop.impl.portal.ScreenCast=wlr` e
  `org.freedesktop.impl.portal.Screenshot=wlr`;
- `/etc/xdg/xdg-desktop-portal-wlr/clover` com `chooser_type=none` (com um monitor, o
  `xdpw` usa esse; com vários, o primeiro).

O `install.sh` acrescenta `xdg-desktop-portal`, `xdg-desktop-portal-wlr` e
`xdg-desktop-portal-gtk` nas três famílias de distro. O `XDG_CURRENT_DESKTOP=clover` e o
`dbus-update-activation-environment` já existem no `session_env.rs`.
**Por quê:** o portal é procurado pelo nome do desktop. Com o arquivo instalado, nada de
código novo roda na sessão.

### D-9: Testes sem tela
- **`require grim`**: o cenário roda `exec grim $RUNTIME/home/g.png` e confere os pixels
  do arquivo.
- **Comandos novos no `ui-test.py`**:
  - `expect-png ARQUIVO X Y RRGGBB`: confere um pixel de um PNG da pasta do teste;
  - `expect-size ARQUIVO L A`: confere o tamanho de um PNG.
- **`clover-testclient --screencopy X,Y,L,A[,nocursor][,wrongsize]`** cobre o pedaço da
  tela, o buffer errado e a captura desligada sem depender do `grim`. Ele grava o
  resultado num PNG ou escreve `failed`.
- **Área de transferência**: o cenário roda `exec sh -c "wl-paste --list-types > ..."` e
  `wl-paste > home/clip.png` (`require wl-paste`).
- **Recorte**: `combo Mod4+Shift+s`, arrastar com `down`/`move`/`up` e depois conferir o
  PNG colado.

## Risks / Trade-offs

- [Qualquer app pode capturar a tela sem pedir (como no sway).] → A chave
  `general.screen_capture = false` desliga; a tela bloqueada nunca é copiada. Um pedido de
  permissão por app fica para depois.
- [Compartilhar a tela copia cada quadro com dano pela memória (sem dmabuf), o que pesa no
  processador em 4K.] → Só há cópia quando há dano. O dmabuf entra no item de desempenho.
- [Com vários monitores, o `xdpw` com `chooser_type=none` compartilha sempre o primeiro.]
  → Documentado no `DEVELOPMENT.md`. O usuário pode pôr `chooser_type=simple` com o
  `slurp` no `~/.config/xdg-desktop-portal-wlr/clover`. Um seletor próprio fica para depois.
- [Codificar o PNG no laço principal causa um pequeno travamento no binário de debug.] →
  Aceitável numa tecla. Se incomodar, passa para uma thread.
- [`grim` e `wl-paste` ausentes na máquina de teste.] → O `require` pula o cenário, e o
  `clover-testclient` cobre o protocolo sem eles.

## Migration Plan

Nada a migrar. Quem já tem o Clover instalado roda o `tools/install.sh` de novo para
ganhar os arquivos do portal. Sem eles, só o compartilhamento de tela fica de fora.

## Open Questions

(nenhuma)
