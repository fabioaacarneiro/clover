# Tasks

Cada grupo fecha com um commit próprio. Antes do commit: `tools/check.sh` passando, o PATCH
sobe (D6), uma entrada no `CHANGELOG.md` e a subetapa marcada no `agents/PLAN.md` e no
`agents/COMPLETED.md`. O último grupo fecha a etapa 17, e aí a MINOR sobe para 0.15.0.

## 1. Plano e serviços do sistema (`clover-system`)

- [x] 1.1 Reler `agents/*.md` e criar no `agents/PLAN.md` a "Etapa 17 — Uso diário" com as
  subetapas:
  - 17.1 teclas e OSD;
  - 17.2 inatividade;
  - 17.3 seleção do meio;
  - 17.4 ativação;
  - 17.5 escala fracionária;
  - 17.6 Configurações.

  Verificar: ler o trecho novo do `PLAN.md`.
- [x] 1.2 Criar `clover_system::brightness`:
  - escolha pura do aparelho (`firmware` > `platform` > `raw`);
  - leitura de `brightness` e `max_brightness` em porcentagem;
  - gravação pelo `brightnessctl` numa thread que grava sempre o valor mais novo;
  - no `fake`, `FakeState.brightness = Some(50)` e uma linha no `system.log`.

  Verificar: testes de unidade da escolha e da porcentagem, com uma pasta falsa de
  `/sys/class/backlight` no tmp.
- [x] 1.3 Criar:
  - `clover_system::media::command`, que roda o `playerctl` (`play-pause`, `pause`, `next`,
    `previous`, `stop`);
  - `audio::toggle_mic_mute`, que roda `wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle`;
  - `power::suspend`, que roda `systemctl suspend`.

  No `fake`, cada uma vira uma linha no `system.log`. Programa que falta gera uma linha de
  log uma vez só. Verificar: testes de unidade no modo `fake` conferindo as linhas do log.

## 2. Configuração (`clover-config`)

- [x] 2.1 Adicionar ao `config.lua`:
  - a seção `power` (`plugged_in`/`on_battery`, com `screen_off`/`sleep` em minutos;
    padrões 10/30 e 5/15; negativo vale 0);
  - `general.primary_selection = true`;
  - `theme.colors.attention = "#CA5010"`.

  Atualizar o `config_reference.lua` e o `user_template.lua`, este com um exemplo
  comentado. Verificar: testes de leitura dos padrões, de valores do usuário e de número
  negativo.
- [x] 2.2 Adicionar ações e funções ao `Action`:
  - ações `volume up|down|mute`, `mic mute`, `media play_pause|pause|next|prev|stop` e
    `brightness up|down`;
  - `Action::works_when_locked()` e `Action::repeats()`.

  Verificar: testes de `Action::parse` (texto válido e inválido) e das duas funções.
- [x] 2.3 Pôr os onze atalhos `XF86...` no conjunto `global` (vale nos dois modos) do
  `config_reference.lua` e dos padrões em `keymap.rs`. Verificar: um teste que
  carrega os padrões e acha `XF86AudioRaiseVolume` → `volume up` nos dois modos, e que o
  `config.lua` do usuário troca o atalho.

## 3. Teclas de mídia e OSD (subetapa 17.1)

- [x] 3.1 Executar as ações novas em `actions.rs`:
  - volume: passo de 2%, entre 0 e 1; subir tira o mudo; usa `set_volume_in_background`;
  - brilho: passo de 10%, entre 1 e 100;
  - mídia e microfone.

  Cada uma atualiza na hora o `SystemStatus` em memória. Verificar: testes puros dos passos
  (`volume_key_step`, `brightness_step`) nos limites.
- [x] 3.2 Em `filter_key`, tomar os atalhos com `works_when_locked()` antes dos ramos de tela
  bloqueada e de tela de login. Verificar: cenário com `action lock`, depois
  `key XF86AudioMute`; o `system.log` mostra o mudo e o campo da senha continua vazio
  (`shot`).
- [x] 3.3 Repetir ao segurar, com `key_repeat` e um `Timer` (`repeat_delay` e depois
  `1000/repeat_rate`). A repetição é cancelada:
  - na soltura;
  - em `release_all_keys`;
  - no bloqueio da tela.

  Verificar: cenário com `key-down XF86AudioLowerVolume`, uma espera e `release-keys`, com
  mais de uma linha de volume no `system.log`.
- [x] 3.4 Criar `osd.rs`:
  - estado `Osd`;
  - função pura `osd_layout` (64×140 a 24 px do canto da área de trabalho);
  - desenho do número, da barra, do alto-falante (normal ou mudo) e do sol;
  - por cima de tudo, menos do bloqueio; não recebe clique;
  - some 2 s depois da última mudança; uma troca de tipo reaproveita o aviso.

  Verificar: teste de `osd_layout`.
- [x] 3.5 Criar o cenário `tests/ui/47-media-keys.scn`:
  - `key XF86AudioRaiseVolume` → `shot` com o OSD em "52" e `expect` do pixel da barra na
    cor de destaque;
  - `key XF86MonBrightnessUp` → OSD do sol em "60";
  - depois de 2 s, o OSD sumiu;
  - painel de volume aberto acompanha a tecla;
  - `system.log` com as linhas de volume, brilho, microfone e mídia.

  Verificar: o cenário passa e as capturas foram conferidas.
- [x] 3.6 Fechar a 17.1:
  - `DEVELOPMENT.md`: as teclas e os programas opcionais `brightnessctl`/`playerctl`;
  - `tools/install.sh` instalando os dois;
  - `tools/check.sh` passando;
  - versão 0.14.2, `CHANGELOG.md`, 17.1 no `PLAN.md`/`COMPLETED.md`;
  - commit `Teclas de mídia e de brilho com aviso na tela (v0.14.2)`.

  Verificar: `tools/check.sh` com saída 0 e `git log -1`.

## 4. Inatividade: apagar, suspender e protocolos (subetapa 17.2)

- [x] 4.1 Criar `idle.rs`:
  - `last_activity`, `screen_off` e `idle_offset`;
  - função pura `idle_decision(idle_secs, prazos, on_battery, inhibited, greeter)`;
  - tique de 1 s do calloop;
  - `idle_activity()` chamado em toda entrada de `input.rs` e nos comandos de depuração de
    entrada.

  Verificar: testes de `idle_decision` (prazo 0, sleep < screen, bateria × tomada, greeter
  não suspende).
- [x] 4.2 Apagar e acender:
  - DRM: `DrmCompositor::clear()` em cada saída e, ao acordar, `reset_state()` e um quadro
    completo;
  - winit e headless: quadro preto com `screen_off`;
  - acordar engolindo a tecla (`suppressed_keys`) ou o botão (`swallowed_button`), e o
    movimento acorda sem mover o ponteiro.

  Verificar: cenário 48 (tarefa 4.6).
- [x] 4.3 Suspender por inatividade com `lock()` e depois `clover_system::power::suspend()`,
  e trocar o Sleep do menu Iniciar (`start_menu.rs`) para a mesma função. Verificar: o
  cenário 48 mostra `suspend` no `system.log` e a tela bloqueada; o cenário atual do menu
  Iniciar continua passando.
- [x] 4.4 Adicionar o protocolo `idle-inhibit` (`IdleInhibitManagerState` e handler em
  `handlers/idle_inhibit.rs`):
  - "inibido" = algum inibidor com superfície visível, olhado a cada tique;
  - o `clover-testclient` ganha `--inhibit-idle`.

  Verificar: cenário 48 com o testclient inibindo; minimizar e o prazo vale de novo.
- [x] 4.5 Escrever à mão o `ext-idle-notify` em `handlers/idle_notify.rs` (D-a do design):
  - lista de avisos com prazo em ms, `idled`/`resumed`;
  - pedidos v1 respeitam inibidor, v2 (`input_idle`) não;
  - `Timer` para o próximo prazo.

  Verificar: um teste com um cliente Wayland mínimo no próprio teste, ou cenário com
  `swayidle -w timeout 1 'touch $HOME/idled'` quando o `swayidle` existir (o cenário pula
  com aviso se não houver), e testes puros do cálculo do próximo prazo.
- [x] 4.6 Criar:
  - o comando de depuração `idle-for SEGUNDOS`, documentado na docstring do
    `tools/ui-test.py` e no `DEVELOPMENT.md`;
  - o cenário `tests/ui/48-idle.scn`: `idle-for 600` → `shot` preto; `move` → tela volta
    sem mexer o ponteiro; tecla que acorda não chega ao testclient; `idle-for 1800` →
    `suspend` no log e tela bloqueada; com `--inhibit-idle`, nada apaga.

  Verificar: o cenário passa e as capturas foram conferidas.
- [x] 4.7 Fechar a 17.2: `tools/check.sh` passando, versão 0.14.3, `CHANGELOG.md`,
  `PLAN.md`/`COMPLETED.md` e commit `Apagar a tela e suspender por inatividade (v0.14.3)`.
  Pedir ao usuário que teste o apagar e o acordar na sessão de verdade (DRM), que o
  headless não cobre. Verificar: `tools/check.sh` com saída 0 e `git log -1`.

## 5. Seleção do botão do meio (subetapa 17.3)

- [x] 5.1 Compositor:
  - `PrimarySelectionState` e handler em `handlers/`;
  - `set_primary_focus` ao lado de `set_data_device_focus`;
  - só criado com `general.primary_selection` verdadeiro na partida.

  Verificar: `wl-paste --primary` (se existir) num cenário, ou a tarefa 5.4.
- [ ] 5.2 `clover-ui`:
  - `primary.rs` com o `primary_selection` do SCTK;
  - `ui.set_primary(text)`;
  - evento `Input.primary_paste` no clique do meio;
  - os campos de texto publicam a seleção e colam no lugar do clique;
  - tudo desligado com `general.primary_selection = false` (relido a cada 1 s).

  Verificar: testes de unidade do campo de texto (seleção publica; colagem insere na
  posição).
- [x] 5.3 `clover-terminal` publica a seleção do mouse e cola com o clique do meio pelo
  caminho do bracketed paste. Verificar: teste de unidade da colagem com e sem bracketed
  paste.
- [ ] 5.4 Criar o cenário `tests/ui/52-primary-selection.scn`: duas janelas
  `clover-settings`; texto na busca da primeira e Shift+Home; clique do meio na busca da
  segunda → `shot` com o texto colado; Ctrl+V continua colando a área de transferência.
  Verificar: o cenário passa.
- [ ] 5.5 Fechar a 17.3: `tools/check.sh` passando, versão 0.14.4, `CHANGELOG.md`,
  `PLAN.md`/`COMPLETED.md` e commit `Seleção do botão do meio (v0.14.4)`. Verificar:
  `tools/check.sh` com saída 0 e `git log -1`.

## 6. Ativação de janelas (subetapa 17.4)

- [x] 6.1 Criar `handlers/xdg_activation.rs`:
  - `XdgActivationState`;
  - função pura `token_valid(age, used, created_by_clover, serial_after_focus)`;
  - remoção no uso e `retain_tokens` dos vencidos (10 s) no tique.

  Verificar: testes de `token_valid` (vencido, usado, sem serial, do Clover).
- [x] 6.2 Pedido válido → `activate_window`, o caminho do botão do painel (restaura, troca a
  área de trabalho, levanta, dá o foco), em float e em tiling. Pedido inválido →
  `WindowData.attention`. `focus_changed` limpa a marca. Verificar: cenário 49.
- [x] 6.3 O painel pinta o botão com `theme.colors.attention` quando a janela pede atenção.
  `spawn_child` passa `XDG_ACTIVATION_TOKEN` com `create_external_token`. Verificar: teste
  de `spawn_child` lendo a variável num `exec` de depuração (`sh -c 'echo
  $XDG_ACTIVATION_TOKEN > $HOME/token'`) e `expect-file`.
- [x] 6.4 Criar o comando de depuração `activate TITULO valid|invalid`, com a docstring e o
  `DEVELOPMENT.md`, e o cenário `tests/ui/49-activation.scn`:
  - pedido inválido → botão laranja (`expect` de pixel) e o foco não muda;
  - clique no botão → cor normal;
  - pedido válido para uma janela minimizada em outra área de trabalho → ela vem com o
    foco;
  - o mesmo em tiling.

  Verificar: o cenário passa.
- [x] 6.5 Fechar a 17.4: `tools/check.sh` passando, versão 0.14.5, `CHANGELOG.md`,
  `PLAN.md`/`COMPLETED.md` e commit `Ativar janela pelo xdg-activation (v0.14.5)`.
  Verificar: `tools/check.sh` com saída 0 e `git log -1`.

## 7. Escala fracionária (subetapa 17.5)

- [x] 7.1 Compositor:
  - `FractionalScaleManagerState` e handler;
  - função pura `main_output(rect, outputs)`, que escolhe a saída de maior área em comum;
  - `set_preferred_scale` para janelas e camadas no mesmo lugar do `send_frames`.

  Verificar: testes de `main_output`.
- [x] 7.2 O `clover-testclient` ganha `--report-scale`, que escreve a escala preferida
  recebida num arquivo. Criar o cenário `tests/ui/51-fractional.scn` com
  `CLOVER_HEADLESS_SCALE=1.25`, conferindo `150` com `expect-file`. Verificar: o cenário
  passa.
- [x] 7.3 `clover-ui`: `fractional.rs` liga `wp_fractional_scale_manager_v1` e
  `wp_viewporter`. Com o protocolo:
  - buffer em `round(w*scale) × round(h*scale)`;
  - `set_buffer_scale(1)`;
  - `set_destination(w, h)`.

  Sem o protocolo, continua o caminho atual. Verificar: teste puro do tamanho físico
  (800×600 a 1,25 → 1000×750) e o cenário 51 com `clover-settings` aberto: `shot` nítido e
  `expect` de pixel numa linha de 1 px.
- [x] 7.4 Conferir as bordas de 1 px das peças do compositor (moldura, painel, menu) em
  125% e arredondar origem e tamanho para pixels físicos onde for preciso. Verificar:
  `expect` de pixel no cenário 51 (borda inteira, sem meia linha).
- [x] 7.5 Fechar a 17.5: `tools/check.sh` passando, versão 0.14.6, `CHANGELOG.md`,
  `PLAN.md`/`COMPLETED.md` e commit `Escala fracionária real nos apps (v0.14.6)`.
  Verificar: `tools/check.sh` com saída 0 e `git log -1`.

## 8. Configurações e painel (subetapa 17.6)

- [ ] 8.1 Criar a página `Page::Power` ("Power & sleep") na categoria System, entre Sound e
  Multitasking:
  - `clover-settings power`;
  - seções Screen e Sleep, com listas de 1 min a 5 h e "Never";
  - os itens "On battery power" só com bateria;
  - grava `power.*` no `settings.lua`;
  - "Set in config.lua" no que estiver fixado;
  - valor fora da lista aparece como "N minutes";
  - palavras de busca: power, sleep, screen, suspend, battery.

  Verificar: testes de unidade da lista de opções e do texto de valor fora da lista.
- [ ] 8.2 Adicionar à página Display a seção "Brightness and color" com "Change brightness"
  (1–100%), só quando há backlight; ela acompanha as teclas (relê a cada 1 s). Verificar:
  cenário 50 com o backend `fake`, arrastando o controle e conferindo o `system.log`.
- [ ] 8.3 Ligar ao `clover-settings power`:
  - o "Open Power settings" do menu da bateria;
  - o link "Battery settings" do painel da bateria.

  Verificar: cenário com o clique no link e `expect-file` do comando no log de `exec`.
- [ ] 8.4 Criar o cenário `tests/ui/50-power-page.scn`:
  - página com e sem bateria (`fake`);
  - escolher "5 minutes" → `expect-file settings.lua screen_off = 5`;
  - item fixado pelo `config.lua`.

  Atualizar o `45-settings-pages.scn` com a página nova na lista do System. Verificar: os
  dois cenários passam e as capturas foram conferidas.

## 9. Fechamento da etapa 17

- [ ] 9.1 Reler `agents/*.md` e conferir os specs desta mudança contra o que foi feito
  (`openspec validate daily-use-essentials --strict`).
- [ ] 9.2 Fechar a etapa:
  - `tools/check.sh` passando com todos os cenários;
  - versão `0.15.0` (etapa 17 concluída, D6);
  - entrada no `CHANGELOG.md`;
  - 17.6 e "Etapa 17 concluída" no `agents/PLAN.md` e no `agents/COMPLETED.md`;
  - lições no `agents/NOTES.md` (o `IdleNotifierState` não cabe no `CalloopData`, a
    repetição de teclas no compositor e o resto que aparecer);
  - `DEVELOPMENT.md` atualizado;
  - commit `Uso diário: inatividade, teclas de mídia, seleção do meio, ativação e escala
    fracionária (v0.15.0)`.

  Verificar: `tools/check.sh` com saída 0 e `git log -1`.

## Workflow follow-up

- Depois do commit: `openspec archive daily-use-essentials`, para levar as specs novas
  (`power-idle`, `media-keys`, `clipboard`, `window-activation` e `display-scaling`) e as
  mudanças de `settings-app` e `panel-tray` para `openspec/specs/`.
