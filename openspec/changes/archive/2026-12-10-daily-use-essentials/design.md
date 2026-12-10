# Design

## Context

O motivo da mudança está em `proposal.md` (Why); o comportamento esperado, nos specs
desta mudança. Este documento fala só do estado atual do código e das escolhas de
implementação.

O que o código tem hoje (lido para este plano):

- **Protocolos.** `crates/clover/src/state.rs` cria só os estados destes protocolos:
  - compositor, `xdg_shell` e `xdg_decoration`;
  - `layer_shell`, `dmabuf` e `shm`;
  - `output_manager` (xdg-output), `seat`, `data_device` e `viewporter`.

  Não existem os estados de idle, primary selection, activation e fractional scale.
- **Laço de eventos.** O laço é `EventLoop<CalloopData>`, com
  `CalloopData { state: Clover, backend }`. Por isso o `IdleNotifierState` do Smithay não
  serve aqui: ele pede um `LoopHandle<'static, D>` em que `D` é o próprio estado do Wayland
  (`Clover`).
- **Teclas.** As teclas passam por `filter_key` em `input.rs`, com esta ordem:
  1. troca de console;
  2. tecla Super;
  3. tela bloqueada (todas as teclas vão para a senha);
  4. tela de login (tudo é repassado);
  5. painéis e menus abertos;
  6. atalhos (`self.bindings.find`).

  As combinações são lidas com `xkb::keysym_from_name`, então `XF86AudioRaiseVolume` já é
  um nome válido. O que falta são as **ações**: o enum `Action` em `clover-config/keys.rs`.
  O libinput não repete teclas: quem repete é o app. Uma tecla tomada pelo compositor chega
  uma vez só.
- **Volume.** O volume já tem `clover_system::audio::{volume, set_volume_in_background,
  toggle_mute}`, e o painel de volume já desenha o ícone do alto-falante.
- **Estado do sistema.** Bateria e volume são lidos a cada 5 s num processo de fundo, em
  `system_status.rs`.
- **Suspender.** O Sleep do menu Iniciar roda `self.spawn("systemctl suspend")` direto, em
  `start_menu.rs:266`. Esse caminho não passa pelo modo `fake` do `clover-system`.
- **Escala.** O compositor já usa `Scale::Fractional` nos monitores e desenha as peças dele
  com `fractional_scale()`. O `clover-ui` recebe a escala pelo
  `scale_factor_changed` do SCTK, que é **inteira**, e faz `set_buffer_scale(scale)` em
  `window.rs:453`. O `Ui` já trabalha com escala `f64`.
- **Bibliotecas.** O SCTK 0.21 tem `primary_selection` e `activation`, mas não tem ajuda
  para fractional scale. O Smithay 0.7 tem `idle_inhibit`, `idle_notify`,
  `selection::primary_selection`, `xdg_activation` e `fractional_scale`.

## Goals / Non-Goals

**Goals:**
- Cada protocolo fica num arquivo de `handlers/`, isolando as macros `delegate_*` (D11).
- A lógica de cada parte fica em funções puras testadas, separadas do Smithay:
  - prazos de inatividade;
  - passos do volume e do brilho;
  - escolha do backlight;
  - validade do código de ativação;
  - tamanho físico na escala fracionária;
  - arranjo do OSD.
- Tudo testável sem tela: modo `fake` no `clover-system` e novos comandos de depuração.

**Non-Goals:**
- Escurecer a tela antes de apagar (o Windows 10 escurece aos poucos): seria animação (D7).
- Hibernar e hibernação híbrida; ação da tampa do notebook e do botão de energia (fica com o
  logind).
- O painel de mídia do Windows 10 junto do OSD (capa, título da música): só volume e brilho.
- Luz noturna e gama.
- `wl_surface.preferred_buffer_scale` (wl_compositor v6).
- Escala fracionária para o Xwayland: o `xwayland-satellite` cuida disso.
- `session-lock`: o bloqueio continua desenhado pelo compositor.

## Decisions

### D-a. `ext-idle-notify` implementado pelo próprio Clover

- **Escolha.** O Clover responde o protocolo, num arquivo próprio
  (`handlers/idle_notify.rs`), com os `Dispatch` escritos à mão para
  `ExtIdleNotifierV1` e `ExtIdleNotificationV1`.
- **Por que não o `IdleNotifierState` do Smithay.** Ele não cabe no `CalloopData` (ver
  Context).
- **Como funciona.**
  - Cada aviso guarda o prazo, se já mandou `idled` e se respeita os inibidores.
  - O relógio de inatividade (D-b) chama `idle_tick(agora)`, e qualquer entrada chama
    `idle_activity()`.
  - Na atividade, os avisos que estavam "idled" recebem `resumed`.
  - No tique, os que passaram do prazo recebem `idled`.
- **Alternativa descartada.** Mudar o laço para `EventLoop<Clover>` mexeria em todos os
  backends e em todas as fontes do calloop, para economizar umas 100 linhas.

### D-b. Um relógio de inatividade só (`idle.rs`)

- **Estado.** `last_activity: Instant`, `screen_off: bool` e um `idle_offset: Duration`,
  usado só pelo comando de depuração `idle-for`.
- **Tique.** Um `Timer` do calloop roda a cada 1 s.
- **Função pura.**
  `idle_decision(idle_secs, prazos, on_battery, inhibited, greeter) -> IdleStep`, com
  `IdleStep` = `Nothing`, `ScreenOff` ou `Suspend`. Os testes de unidade cobrem os casos
  dos specs: prazo 0, sleep menor que screen e greeter.
- **Inibidores.** São lidos do `IdleInhibitManagerState`. "Inibido" = algum inibidor com
  superfície visível. É visível se a janela está no `space` da área de trabalho atual e não
  minimizada, ou se a camada está mapeada. Isso é calculado a cada tique (1 s basta).
- **Precisão.** Um segundo de folga é aceitável para prazos em minutos. Os avisos do
  `ext-idle-notify` usam o mesmo tique, mais um `Timer` marcado para o próximo prazo deles
  em ms, para não atrasar até 1 s.
- **Por que um tique.** É mais simples de ler que um timer por prazo, que teria de ser
  remarcado a cada tecla. Um tique por segundo não custa nada.

### D-c. Apagar e acender os monitores

- **DRM.** `DrmCompositor::clear()` em cada saída (como o niri) e nenhum quadro desenhado
  enquanto apagado. Ao acordar, `reset_state()` e um quadro completo.
- **winit e headless.** Uma flag `screen_off` faz o desenho usar só preto. Assim o `shot`
  dos testes mostra a tela apagada.
- **Acordar.** Em `input.rs`, qualquer evento de entrada com `screen_off` verdadeiro acende
  os monitores e é engolido:
  - tecla: entra em `suppressed_keys`, para a soltura também ser engolida;
  - botão: usa o `swallowed_button` que já existe.
- **Movimento.** O movimento do mouse acorda, mas não move o ponteiro (o spec diz que ele
  "continua onde estava"). Assim não há hover estranho ao acordar.

### D-d. Suspender pelo `clover-system`

- **Novo `clover_system::power`.**
  - `suspend()` roda `systemctl suspend`; no `fake`, escreve `suspend` no `system.log`.
  - `on_battery()` vem do estado da bateria que já é lido.
- **Sleep do menu Iniciar.** Passa a usar a mesma função, o que também corrige o risco de um
  teste suspender a máquina.
- **Bloqueio.** O compositor chama `lock()` antes, como hoje.

### D-e. Ações novas e atalhos padrão

- **Enum `Action`.** Ganha:
  - `Volume(VolumeArg)`, com `Up`, `Down` e `Mute`;
  - `MicMute`;
  - `Media(MediaArg)`, com `PlayPause`, `Pause`, `Next`, `Prev` e `Stop`;
  - `Brightness(StepArg)`, com `Up` e `Down`.

  A leitura do texto (`"volume up"`) fica em `Action::parse`, com testes.
- **Função `Action::works_when_locked()`.** É verdadeira para essas ações.
- **Mudança em `filter_key`.** Antes do ramo "tela bloqueada" e do ramo "tela de login",
  procura o atalho. Se a ação `works_when_locked`, ele a toma; se não, segue como hoje. Os
  atalhos de tela bloqueada e de login são os do conjunto `float`, que é o carregado no
  greeter.
- **Atalhos padrão.** As linhas `XF86...` entram no conjunto `global` dos atalhos (que
  já vale nos dois modos), no `config_reference.lua` e nos padrões de `keymap.rs`.

### D-f. Repetir ao segurar

- **Campo no estado.** `key_repeat: Option<KeyRepeat { code, action, token }>`.
- **Repetição.** Quando o atalho tomado é repetível (`Action::repeats()`: volume
  up/down e brilho up/down), o Clover marca um `Timer` com o `repeat_delay`. A cada
  disparo ele roda a ação e remarca com `1000 / repeat_rate` ms.
- **Parada.** A soltura da mesma tecla, `release_all_keys()` (perda de foco, pausa da
  sessão) e o bloqueio da tela cancelam o timer.
- **Alternativa descartada.** Repetição pelo xkb no Smithay não existe para o compositor.

### D-g. Brilho

- **Leitura.** `clover_system::brightness` lê `/sys/class/backlight/*`.
  - A escolha do aparelho é uma função pura sobre a lista `(nome, tipo)`: o tipo
    `firmware` primeiro, depois `platform`, depois `raw`.
  - O valor vem de `brightness` e `max_brightness`, com a porcentagem arredondada.
- **Gravação.** `brightnessctl -d <nome> set N%`, em segundo plano, com a mesma ideia do
  `VolumeWriter`: uma thread grava sempre o valor mais novo.
  - A repetição foi escolhida em vez de uma abstração genérica de gravador (D11 item 9).
  - Gravar no `/sys` direto foi descartado: precisa de root ou de regra do udev.
  - O `SetBrightness` do logind pelo D-Bus seria outra exceção à D17; o `brightnessctl` é
    pequeno e comum.
- **No `fake`.** O `FakeState` ganha `brightness: Option<u8>` (`Some(50)`) e grava no
  `system.log`.

### D-h. Mídia e microfone

- **Mídia.** `clover_system::media::command(MediaArg)` roda `playerctl play-pause`,
  `next`, etc. O `playerctl` sem player ativo só falha, e a falha é ignorada.
- **Microfone.** `audio::toggle_mic_mute()` roda
  `wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle`.
- **Escolha.** Pelo `playerctl`, e não pelo MPRIS direto: segue a D17, ferramenta de linha
  de comando em vez de D-Bus.

### D-i. OSD desenhado pelo compositor (`osd.rs`)

- **Estado.** `Osd { kind: Volume | Brightness, value: u8, muted: bool, until: Instant }`
  em `Clover`.
- **Desenho.** Pelos mesmos pedidos do `clover-draw` usados no painel de volume.
- **Arranjo.** O arranjo é uma função pura `osd_layout(work_area) -> rects`, com teste:
  - retângulo de 64×140 px lógicos, a 24 px da borda de cima e da esquerda da área de
    trabalho;
  - número no alto;
  - barra de 4 px de largura com 80 px de altura;
  - ícone de 20 px embaixo.

  As medidas foram tiradas a olho do Windows 10, sem copiar imagem (D8).
- **Ícones.** O alto-falante reaproveita o desenho do painel; o sol é desenhado por traços
  (um círculo e oito raios).
- **Camada e tempo.** O OSD é desenhado por cima de tudo, também da tela de bloqueio
  (as teclas funcionam nela). Não entra no teste de clique. O tique do D-b, ou um `Timer` marcado para
  `until`, apaga o aviso e pede um novo desenho.
- **Valor mostrado.** O valor é calculado na hora a partir do último estado conhecido, sem
  esperar o `wpctl`. A mudança de volume é otimista: atualiza o `SystemStatus` em memória
  na hora, e isso também cumpre "Volume do painel em sincronia". A leitura de 5 s corrige
  depois, se for preciso.

### D-j. Seleção do botão do meio

- **Compositor.**
  - `PrimarySelectionState` e `PrimarySelectionHandler` em `handlers/`.
  - `set_primary_focus` em `focus_changed`, ao lado do `set_data_device_focus`.
  - Só é criado se `general.primary_selection` é verdadeiro na partida.
- **`clover-ui`.**
  - Usa o `primary_selection` do SCTK, ao lado do `clipboard.rs`, num arquivo irmão
    `primary.rs`.
  - Campos de texto e terminal chamam `ui.set_primary(text)` quando a seleção muda.
  - Um clique do meio gera, quando os dados chegam pelo pipe, o evento
    `Input.primary_paste: Option<(Pos, String)>`, que o campo ou o terminal consome.
  - O terminal usa o mesmo caminho de colagem do Ctrl+Shift+V (bracketed paste).

### D-k. Ativação (`handlers/xdg_activation.rs`)

- **Validade.** Uma função pura decide:
  `token_valid(age, used, created_by_clover, serial_after_focus) -> bool`.
  - `serial_after_focus`: o serial informado é mais novo que o `last_enter` do teclado
    naquele cliente, como no anvil e no niri.
  - O código ganha a marca de "usado" no primeiro uso (um conjunto no estado), em vez
    de ser removido: o Smithay ignora em silêncio um código que não conhece, e o
    segundo pedido precisa pintar o botão de laranja.
  - Códigos com mais de 60 s saem num `retain_tokens` a cada pedido e a cada programa
    aberto (sem tique); entre 10 s e 60 s o código existe, mas está vencido.
- **Ativar.** Pedido válido → `activate_window(window)`, o mesmo caminho do clique no botão
  do painel (restaura, troca a área de trabalho, levanta e dá o foco). Pedido inválido →
  `WindowData.attention = true` e um novo desenho.
- **Atenção.** `focus_changed` limpa `attention` da janela que ganhou o foco. O painel pinta
  o botão com `theme.colors.attention`, uma cor nova em `Colors` com padrão `#CA5010`.
- **Código para os programas.** `spawn_child` chama `create_external_token(None)` e põe
  `XDG_ACTIVATION_TOKEN` no ambiente. Esse código conta como "criado pelo Clover".
- **Escolha.** Pela regra do serial, e não "tudo vale": impede uma janela em segundo plano
  de roubar o foco enquanto o usuário digita (um risco de segurança: senha digitada no app
  errado).

### D-l. Escala fracionária

- **Compositor.**
  - `FractionalScaleManagerState` mais o handler.
  - A cada desenho de uma saída, para as janelas e camadas que tocam a saída, uma função
    pura `main_output(rect, outputs)` escolhe a saída de maior área em comum.
  - `with_fractional_scale(states, |fs| fs.set_preferred_scale(scale))`. O Smithay só envia
    se o valor mudou.
  - É o mesmo lugar em que o código já chama `send_frames`.
- **`clover-ui`.**
  - Liga `wp_fractional_scale_manager_v1` e `wp_viewporter` pelo registro (`Dispatch` à
    mão, num arquivo novo `fractional.rs`).
  - Com o protocolo:
    - `scale = preferred / 120`;
    - buffer de `round(w * scale) × round(h * scale)`;
    - `set_buffer_scale(1)`;
    - `viewport.set_destination(w, h)`.
  - Sem o protocolo, o caminho inteiro de hoje continua.
  - O `Ui` já aceita `f64`.
  - A conta do tamanho físico é uma função pura com teste (125% → 800×600 vira 1000×750).
- **Linhas de 1 px.** `Ui::px` já arredonda. Falta conferir os retângulos de borda no
  `clover-draw` e nas peças do compositor em 125%: um cenário com
  `CLOVER_HEADLESS_SCALE=1.25` e `expect` de pixel numa borda. O conserto, se preciso, é
  arredondar origem e tamanho separadamente para pixels físicos.

### D-m. Testes sem tela

- **Comandos de depuração novos.**
  - `idle-for SEGUNDOS`: soma `idle_offset` e roda um tique na hora.
  - `activate TITULO valid|invalid`: simula um pedido de ativação para a janela com aquele
    título, sem precisar de um cliente que fale o protocolo.
- **Teclas XF86.** O comando `key` já aceita nomes do xkb, então
  `key XF86AudioRaiseVolume` funciona.
- **`clover-testclient`.** Ganha `--report-scale`: escreve no stdout a escala preferida
  recebida, e o cenário confere com `expect-file`. Assim o fractional scale é testado de
  ponta a ponta.
- **Cenários novos.**
  - `47-media-keys`: OSD de volume e de brilho, `system.log`, OSD some depois de 2 s.
  - `48-idle`: tela preta depois de `idle-for 600` e acende com `move`; `suspend` no log;
    com inibidor (`clover-testclient --inhibit-idle`), não apaga.
  - `49-activation`: botão laranja e ativação válida.
  - `50-power-page`: a página Power & sleep.
  - `51-fractional`: escala 1.25.

## Risks / Trade-offs

- **[Risco]** `DrmCompositor::clear()` deixa algum monitor sem voltar ao acordar.
  → Mitigação: `reset_state()` mais um quadro completo forçado; se falhar, o log avisa e a
  próxima mudança de modo reconfigura. Testado à mão pelo usuário na sessão de verdade,
  porque o headless não cobre DRM.
- **[Risco]** O `brightnessctl` instalado sem permissão (sem a regra do udev ou sem estar
  no grupo `video`) falha calado.
  → Mitigação: na primeira falha, uma linha no log ("brightness: brightnessctl failed; is
  the user in the video group?") e um aviso no `DEVELOPMENT.md` e no `install.sh`.
- **[Risco]** Apps que pedem ativação sem serial (vários apps GTK antigos) passam a só
  ficar laranja.
  → É o comportamento do Windows 10 e o que o spec pede. O usuário clica no botão.
- **[Trade-off]** Tique de 1 s em vez de timers exatos para os prazos em minutos: um segundo
  de erro, em troca de código mais simples.
- **[Risco]** O OSD com valor otimista mostra um número diferente do real se o `wpctl`
  falhar.
  → A leitura de 5 s corrige o painel; o OSD já terá sumido.
- **[Trade-off]** O `clover-ui` com fractional scale muda o tamanho do buffer de todas as
  janelas do Clover.
  → O caminho antigo (escala inteira) fica intacto quando o protocolo falta, e os testes de
  pixel usam escala 1, que não muda.

## Migration Plan

- Nada a migrar no `config.lua`: as chaves novas (`power`, `general.primary_selection` e
  `theme.colors.attention`) têm padrão.
- Os atalhos XF86 entram pelos padrões. Quem já tinha ligado essas teclas a `exec ...` no
  `config.lua` continua com o seu atalho, porque o arquivo do usuário vence (D15).
- `tools/install.sh` passa a instalar `brightnessctl` e `playerctl` pelo gerenciador da
  distro (opcional, como o resto).
- Para desfazer: reverter o commit. Não há dados gravados em formato novo, só chaves a mais
  no `settings.lua`, que versões antigas ignoram.
