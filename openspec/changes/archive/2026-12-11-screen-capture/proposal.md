# Proposal

## Why

Hoje não dá para tirar print nem compartilhar a tela no Clover. O compositor não
oferece nenhum protocolo de captura, então o `grim`, o OBS e o compartilhamento de
tela do navegador (Meet, Discord, Teams pelo `xdg-desktop-portal`) não funcionam.
Também não existem as teclas de print do Windows 10 (PrtSc, Win+PrtSc, Alt+PrtSc,
Win+Shift+S). É o item 2 do roteiro: sem isso, reuniões online não funcionam.

## What Changes

- **Protocolo `wlr-screencopy` (v3) no compositor**, escrito à mão (o Smithay 0.7 não
  traz módulo de captura). Ele copia um monitor inteiro ou um pedaço dele, com ou sem o
  cursor, para um buffer `wl_shm` do app. Também há a cópia "com dano", em que o app
  espera o próximo quadro que mudou: é assim que o compartilhamento de tela recebe vídeo.
  É o protocolo que o `grim` 1.4 e o `xdg-desktop-portal-wlr` 0.7 do Debian 13 usam.
- **Compartilhar a tela pelo portal**: a sessão passa a configurar o
  `xdg-desktop-portal` para usar o backend `wlr` em ScreenCast e Screenshot e o `gtk`
  no resto (`clover-portals.conf`). O `xdg-desktop-portal-wlr` ganha uma configuração
  própria para o Clover. O `tools/install.sh` instala as duas e as dependências
  (`xdg-desktop-portal-wlr`, `pipewire`, `wireplumber`).
- **Teclas de print do Windows 10**, configuráveis no `config.lua`:
  - `Print`: a tela toda vai para a área de transferência;
  - `Super+Print`: a tela toda é salva em `~/Pictures/Screenshots/Screenshot (N).png`;
  - `Alt+Print`: a janela ativa vai para a área de transferência;
  - `Super+Shift+S`: abre o recorte de tela.
- **Recorte de tela** (Win+Shift+S) desenhado pelo compositor (D13):
  - a tela congela e escurece;
  - uma barra no alto oferece os modos Rectangular snip, Window snip e Fullscreen snip;
  - o recorte escolhido vai para a área de transferência como `image/png`;
  - um aviso "Snip copied to clipboard" aparece na Central de Ações, e clicar nele
    salva o recorte e abre a imagem;
  - Esc cancela.
- **Área de transferência servida pelo compositor**: o próprio Clover passa a ser dono
  da seleção quando copia uma imagem, e os apps colam o PNG normalmente.

## Capabilities

### New Capabilities
- `screen-capture`: como os apps capturam a tela pelo protocolo (`wlr-screencopy`) e
  como o compartilhamento de tela funciona pelo `xdg-desktop-portal` na sessão do Clover.
- `screenshot-tool`: as teclas de print do Windows 10 e o recorte de tela (Win+Shift+S):
  o que é capturado, para onde vai (área de transferência ou arquivo) e o aviso na tela.

### Modified Capabilities
(nenhuma)

## Impact

- **Compositor (`crates/clover`)**:
  - novo `handlers/screencopy.rs` (o protocolo);
  - `render.rs`: atender os pedidos de cópia depois de desenhar cada monitor, aproveitando
    o `read_frame`;
  - novos `snip.rs` (lógica pura do recorte) e `screenshot.rs` (salvar, nomes de arquivo,
    área de transferência);
  - `bindings.rs`/`actions.rs`: as ações novas;
  - `session_env.rs`: variáveis do portal.
- **Configuração (`clover-config`)**: ações `screenshot screen|window|save|snip` e os
  atalhos padrão no `keymap.rs` e no `config-reference.lua`; a chave
  `general.screen_capture` liga e desliga o protocolo para os apps.
- **Dependências**: nenhuma nova. O protocolo vem do
  `smithay::reexports::wayland_protocols_wlr`, que o Smithay já traz com a função de
  servidor.
- **Instalação**: `tools/install.sh` grava `clover-portals.conf` e a configuração do
  `xdg-desktop-portal-wlr`, e instala os pacotes do portal e do PipeWire.
- **Testes**: cenário novo no `tests/ui` com o `grim` (ou o `clover-testclient`)
  capturando pelo protocolo no headless, e as teclas de print conferidas pelos pixels e
  pelos arquivos gerados.
