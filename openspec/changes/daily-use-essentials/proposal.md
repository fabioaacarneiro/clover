# Proposal

## Why

O Clover já tem a aparência e os apps de um desktop, mas faltam coisas que um notebook usa
o dia todo:
- a tela nunca apaga e o computador nunca suspende sozinho, e um vídeo aberto não tem como
  pedir para a tela ficar acesa;
- as teclas de volume e de brilho do teclado não fazem nada;
- colar com o botão do meio não funciona;
- um app que pede para trazer uma janela para a frente é ignorado (por exemplo, abrir um link
  no Firefox que já está aberto);
- na escala 125% os apps ficam borrados.

É o item 1 do roteiro ("uso diário"): sem ele, o Clover não serve de sessão principal.

## What Changes

- **Tela e suspensão por inatividade.** Depois de um tempo sem usar o teclado e o mouse, o
  Clover apaga os monitores; depois de outro tempo, suspende o computador, bloqueando a tela
  antes, como o Sleep do menu Iniciar já faz. Os tempos são configuráveis, com valores
  diferentes na tomada e na bateria, como no Windows 10. Mexer no mouse ou no teclado acende
  a tela de novo.
- **Protocolos de inatividade.** Com `idle-inhibit` (`zwp_idle_inhibit_manager_v1`), um app
  pode impedir que a tela apague: um player de vídeo, uma chamada. Com `ext-idle-notify`
  (`ext_idle_notifier_v1`), programas como o `swayidle` ficam sabendo quando o usuário está
  parado.
- **Teclas de mídia e de brilho.** Estas teclas passam a funcionar, como atalhos
  configuráveis que já vêm prontos nos dois modos (float e tiling):
  - `XF86AudioRaiseVolume`, `XF86AudioLowerVolume` e `XF86AudioMute`;
  - `XF86AudioMicMute`;
  - `XF86AudioPlay`, `XF86AudioPause`, `XF86AudioNext` e `XF86AudioPrev`;
  - `XF86MonBrightnessUp` e `XF86MonBrightnessDown`.

  Segurar uma tecla de volume ou de brilho repete a mudança. As teclas também funcionam com a
  tela bloqueada.
- **Aviso na tela (OSD) no estilo do Windows 10.** Ao mudar o volume ou o brilho, aparece um
  quadro escuro no canto de cima à esquerda, com a barra vertical, o ícone e o número. Ele é
  plano, sem efeitos (D7), e some depois de 2 s sem mudanças.
- **Seleção do botão do meio** (`primary-selection`). Selecionar um texto e clicar com o
  botão do meio em outro app cola o texto, como no Linux tradicional.
- **Ativar janela** (`xdg-activation`).
  - Um pedido válido (de quem tinha o foco, ou de um app que o Clover acabou de abrir) traz a
    janela para a frente, até de outra área de trabalho.
  - Um pedido sem permissão não rouba o foco: o botão da janela no painel fica laranja,
    chamando a atenção, como no Windows 10.
  - O Clover passa `XDG_ACTIVATION_TOKEN` aos programas que abre.
- **Escala fracionária real** (`wp-fractional-scale`). Os apps que entendem o protocolo,
  inclusive os do próprio Clover (`clover-ui`), passam a desenhar no tamanho certo para
  125%, 150% e 175%, sem borrar. Hoje recebem a escala arredondada para cima e o compositor
  reduz a imagem.
- **Configurações.**
  - Nova página **System > Power & sleep**, com os tempos de "Screen" e "Sleep" na tomada e,
    se houver bateria, na bateria.
  - Controle **"Change brightness"** na página Display, quando há luz de fundo controlável.
  - O menu do clique direito na bateria e o link "Battery settings" passam a abrir a página
    nova.

## Capabilities

### New Capabilities
- `power-idle`:
  - apagar os monitores e suspender por inatividade, com os tempos da tomada e da bateria;
  - acordar a tela;
  - os protocolos `idle-inhibit` e `ext-idle-notify`;
  - as chaves `power.*` do `config.lua`.
- `media-keys`:
  - as teclas de volume, microfone, mídia e brilho como atalhos configuráveis, com a
    repetição ao segurar;
  - o aviso na tela (OSD) de volume e de brilho no estilo do Windows 10.
- `clipboard`: a seleção do botão do meio (`primary-selection`) entre os apps, ao lado da
  área de transferência comum que já existe.
- `window-activation`:
  - o protocolo `xdg-activation`: quando um pedido é válido e o que acontece com cada pedido;
  - o botão do painel laranja de atenção;
  - o `XDG_ACTIVATION_TOKEN` nos programas abertos pelo Clover.
- `display-scaling`: a escala fracionária real (`wp-fractional-scale`) para os apps de
  terceiros e para os apps do `clover-ui`.

### Modified Capabilities
- `settings-app`:
  - a categoria System ganha a página "Power & sleep";
  - `clover-settings power` abre essa página;
  - a página Display ganha o controle de brilho.
- `panel-tray`: o menu do clique direito na bateria ("Open Power settings") e o link
  "Battery settings" do painel da bateria abrem System > Power & sleep, e não mais a página
  Display.

## Impact

- **Compositor (`crates/clover`):**
  - Novos estados de protocolo em `state.rs`, com os handlers em `handlers/`:
    - `IdleInhibitManagerState`;
    - `IdleNotifierState`;
    - `PrimarySelectionState`;
    - `XdgActivationState`;
    - `FractionalScaleManagerState`.
  - Um módulo novo de inatividade, `idle.rs`, com o relógio e a lógica pura dos tempos.
  - O apagar dos monitores:
    - DRM: o conector é desligado;
    - winit e headless: a tela fica preta.
  - Novas ações nos atalhos e um módulo novo do aviso, `osd.rs`.
  - Repetição de teclas no compositor (timer do calloop).
  - Estado de atenção nas janelas e no botão do painel.
  - O `XDG_ACTIVATION_TOKEN` passado por `spawn`.
- **`clover-config`:**
  - a seção `power`;
  - ações novas: `volume up|down|mute`, `mic mute`, `media play|pause|next|prev` e
    `brightness up|down`;
  - os atalhos padrão das teclas XF86 em `config_reference.lua`;
  - a cor `theme.colors.attention`.
- **`clover-system`:**
  - brilho: leitura em `/sys/class/backlight` e gravação pelo `brightnessctl`;
  - microfone mudo pelo `wpctl`, na fonte padrão;
  - mídia pelo `playerctl`;
  - suspender pelo `systemctl suspend`;
  - no modo `fake`, tudo vira linhas no `system.log`.
- **`clover-ui`:** pede `wp_fractional_scale_v1` e `wp_viewport`. Desenha no tamanho real
  (largura × escala) com o buffer na escala 1 e informa o tamanho lógico pelo viewport. Sem o
  protocolo, continua como hoje.
- **`clover-settings`:** a página `power`, o brilho na Display e a busca "Find a setting".
- **Dependências do sistema (opcionais):**
  - `brightnessctl`: sem ele, não há brilho;
  - `playerctl`: sem ele, as teclas de mídia não fazem nada.

  Os dois entram no `tools/install.sh` e no `DEVELOPMENT.md`. Nenhum crate novo: tudo existe
  no Smithay 0.7 e no smithay-client-toolkit.
- **Testes:**
  - novos comandos de depuração: `idle-for SEGUNDOS` (finge tempo parado) e `activate`;
  - cenários novos em `tests/ui` para o aviso na tela, a tela apagada e a página Power &
    sleep;
  - testes de unidade das contas puras (tempos, passos do volume e do brilho, leitura do
    backlight, validade do token).
