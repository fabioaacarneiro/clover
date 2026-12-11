# screen-capture Specification

## Purpose

Define como os apps capturam a imagem da tela no Clover, com ferramentas como `grim` e OBS, e como funciona o compartilhamento de tela pelo `xdg-desktop-portal` (Meet, Discord, Teams no navegador).

## Requirements

### Requirement: Captura pelo protocolo wlr-screencopy
O Clover SHALL oferecer o protocolo `zwlr_screencopy_manager_v1` na versão 3. Um app pode pedir a cópia de um monitor inteiro ou de um retângulo dele, com ou sem o cursor. O Clover SHALL anunciar os buffers `wl_shm` aceitos (formato, largura, altura e passo) e terminar com `buffer_done`. Depois que o app manda o buffer, o Clover SHALL copiar o próximo quadro desenhado daquele monitor e responder com `flags` e `ready`. A cópia tem o tamanho em pixels físicos do monitor, já com a escala aplicada.

#### Scenario: Print com o grim
- **WHEN** o usuário roda `grim tela.png` numa sessão do Clover
- **THEN** o arquivo `tela.png` tem a imagem do monitor no tamanho em pixels da tela

#### Scenario: Pedaço da tela
- **WHEN** um app pede a cópia do retângulo 100,100 de 200×150 de um monitor com escala 1
- **THEN** o app recebe uma imagem de 200×150 com os pixels daquele retângulo

#### Scenario: Sem o cursor
- **WHEN** um app pede a cópia com `overlay_cursor` igual a 0
- **THEN** a imagem não mostra o cursor do mouse

#### Scenario: Monitor com escala 1.25
- **WHEN** um app pede a cópia de um monitor de 1920×1080 com escala 1.25
- **THEN** a imagem tem 1920×1080 pixels

### Requirement: Pedido inválido
O Clover SHALL responder `failed` ao pedido quando o buffer do app não tem o formato ou o tamanho anunciados, quando o monitor saiu, ou quando a captura está desligada. Ele SHALL encerrar o app com o erro do protocolo quando o mesmo quadro recebe dois pedidos de cópia.

#### Scenario: Buffer do tamanho errado
- **WHEN** um app manda um buffer menor que o anunciado
- **THEN** o app recebe `failed`, e o Clover continua funcionando

#### Scenario: Monitor desconectado
- **WHEN** o monitor sai enquanto o pedido espera o próximo quadro
- **THEN** o app recebe `failed`

### Requirement: Cópia com dano para vídeo
O pedido `copy_with_damage` SHALL esperar até o monitor ter um quadro diferente do último copiado para aquele app. Antes de `ready`, o Clover SHALL mandar os eventos `damage` com as áreas que mudaram, ou a tela inteira quando não souber. Uma tela parada não gera cópias, e o app não gasta processador enquanto nada muda.

#### Scenario: Tela parada
- **WHEN** um app pede `copy_with_damage` e nada muda na tela por 10 s
- **THEN** o pedido continua esperando e nenhuma cópia é feita

#### Scenario: Janela que mudou
- **WHEN** um app pede `copy_with_damage` e uma janela redesenha
- **THEN** o app recebe a cópia com um evento `damage` que cobre a janela

### Requirement: Ligar e desligar a captura pelos apps
A chave `general.screen_capture` do `config.lua` (padrão `true`) SHALL decidir se os apps podem capturar a tela. Quando ela está `false`, todo pedido de cópia dos apps SHALL receber `failed`. As teclas de print do próprio Clover continuam funcionando.

#### Scenario: Captura desligada
- **WHEN** `general.screen_capture = false` e o usuário roda `grim tela.png`
- **THEN** o `grim` falha, e o PrtSc do Clover ainda copia a tela

### Requirement: Tela apagada e tela bloqueada
Enquanto a tela está bloqueada, o Clover SHALL responder `failed` aos pedidos dos apps. Enquanto a tela está apagada por inatividade, a cópia mostra um quadro preto.

#### Scenario: Tela bloqueada
- **WHEN** a tela está bloqueada e um app pede uma cópia
- **THEN** o app recebe `failed` e nada da tela de bloqueio é copiado

### Requirement: Compartilhar a tela pelo portal
A sessão do Clover SHALL configurar o `xdg-desktop-portal` para usar o backend `wlr` em `org.freedesktop.impl.portal.ScreenCast` e `org.freedesktop.impl.portal.Screenshot`, e o `gtk` nas outras interfaces. A instalação SHALL deixar o `xdg-desktop-portal-wlr` configurado para escolher o monitor sem precisar de outro programa quando há só um monitor.

#### Scenario: Meet no navegador
- **WHEN** o usuário compartilha a tela numa chamada do Meet no Firefox ou no Chromium
- **THEN** o navegador recebe o vídeo do monitor, que se atualiza quando a tela muda

#### Scenario: Sem o portal instalado
- **WHEN** o `xdg-desktop-portal-wlr` não está instalado
- **THEN** o Clover funciona normalmente, e só o compartilhamento de tela fica indisponível
