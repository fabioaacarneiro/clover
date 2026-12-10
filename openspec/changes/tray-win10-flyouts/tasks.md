# Tasks

## 1. Base: um painel aberto por vez

- [x] 1.1 Criar `enum Popup` e `Clover::popup`, mover o `volume_flyout` para dentro dele e fazer o calendário e o menu Iniciar chamarem `close_popups()` — verificar: o cenário do controle de volume (`19-indicators`) continua passando sem mudar posições
- [x] 1.2 Clique direito nos `Slot` de sistema no `input.rs` e o `SystemMenu` com `clover_draw::menu`: linhas puras `network_menu`, `volume_menu(muted)`, `bluetooth_menu(powered)` e `battery_menu`, e a ação escolhida como `SystemMenuAction` — verificar: testes das linhas (o rótulo muda com `muted` e `powered`)

## 2. clover-system

- [x] 2.1 `battery`: ler `energy_now`/`power_now` (ou `charge_now`/`current_now`) e o estado; funções puras `minutes_left` e `battery_status_text` — verificar: testes com uma pasta falsa em `/tmp` (30 Wh e 12 W dão "2 h 30 min remaining"; `Full` dá "Fully charged")
- [x] 2.2 `network`: `airplane_mode`, `set_airplane_mode` e `disconnect_wifi`, a senha pela entrada padrão (`nmcli --ask`; o `device wifi connect` não aceita `passwd-file`) e o `Status.airplane` — verificar: testes do parser de `nmcli radio all` e o modo falso escrevendo as ações no `system.log`

## 3. Painéis de rede e bateria e menus

- [x] 3.1 `clover-draw/src/panel/network.rs` (lista, item aberto, campo da senha, mensagens, botões Wi-Fi e Airplane mode) e o ícone do avião em `indicators.rs` — verificar: testes de layout (posição de cada linha e dos botões) e de pixel (botão ligado na cor de destaque)
- [x] 3.2 `network_flyout.rs`: abrir, leitura em thread, expandir, conectar, desconectar, senha pelo teclado (pontos, Enter e Esc), erro "Can't connect to this network", botões rápidos e o link — verificar: cenário do grupo 6 no modo falso
- [x] 3.3 `clover-draw/src/panel/battery.rs` e `battery_flyout.rs` (porcentagem grande, estado e link) — verificar: teste de pixel do desenho e cenário do grupo 6
- [x] 3.4 Ligar os menus: rede, volume (Mute/Unmute), Bluetooth (o clique esquerdo também abre; ligar e desligar; abrir as Configurações) e bateria — verificar: cenário do grupo 6 desliga o Bluetooth pelo menu e confere no `system.log`

## 4. Seta dos ícones escondidos

- [x] 4.1 `clover-config`: `panel.tray_overflow`, `panel.tray_pinned`, `notifications.timeout`, `notifications.focus_assist`, `notifications` no padrão de `panel.right` e o `config_reference.lua` — verificar: testes de leitura do `clover-config`
- [x] 4.2 Função pura `pinned_and_hidden`, o `Slot::TrayOverflow` no painel (a seta só com ícone escondido) e o id de cada ícone novo escrito no log — verificar: testes da separação (fixado, escondido, `overflow = false`)
- [x] 4.3 `tray_overflow.rs` e o desenho da caixinha (5 colunas), com os cliques repassados ao `tray_clicked` — verificar: cenário com o app de bandeja de teste (`CLOVER_TRAY=1`): a seta aparece, a caixinha mostra o ícone e o clique esquerdo chega ao app

## 5. Notificações e Central de Ações

- [x] 5.1 Crate `clover-notify` com o servidor (`Notify`, `CloseNotification`, `GetCapabilities`, `GetServerInformation`, os sinais e o nome sem tomar de outro dono) e as funções puras `strip_markup`, `urgency_of` e `timeout_for` — verificar: testes das funções puras e um teste com `dbus-daemon` próprio (`Notify` devolve número novo; `replaces_id` mantém o número)
- [x] 5.2 Nova decisão no `agents/DECISIONS.md` (servidor de notificações próprio pela zbus 5, exceção à D17 como a D21) e o servidor iniciado pelo clover junto com a bandeja — verificar: o log mostra "another server is running" quando o nome já tem dono (teste no cenário)
- [x] 5.3 `clover-draw/src/panel/toast.rs` e `toasts.rs`: avisos empilhados (até 3), tempo, hover pausando, clique (`default`), botões de ação, ×, Focus assist e urgência crítica — verificar: testes de layout e cenário do grupo 6 (`gdbus call ... Notify` faz o aviso aparecer e, depois do tempo, ele some)
- [x] 5.4 O ícone `notifications` do painel (vazado ou cheio) e a Central de Ações: grupos por app, ×, "Clear all notifications", "No new notifications", rolagem e "Manage notifications" — verificar: teste puro do layout dos grupos e cenário do grupo 6
- [x] 5.5 Botões rápidos (Network, Bluetooth, Airplane mode, Focus assist gravado no `settings.lua`, Tiling, All settings) e os ícones novos desenhados por código — verificar: cenário do grupo 6 liga o Focus assist e confere `expect-file` no `settings.lua`; o clique em Tiling muda o modo

## 6. Testes de tela e fechamento

- [x] 6.1 Cenário `tests/ui/40-tray-flyouts.scn` (modo falso): painel de rede (lista, conectar numa rede protegida com senha, Wi-Fi off), modo avião, painel da bateria, menu do Bluetooth e menu do volume — verificar: o cenário passa e as capturas foram conferidas
- [x] 6.2 Cenário `tests/ui/41-notifications.scn` (`CLOVER_TRAY=1`, `dbus-daemon` próprio): notificação por `gdbus call`, aviso, ação padrão, Central de Ações com dois apps, ×, "Clear all", Focus assist e a seta com o app de bandeja de teste — verificar: o cenário passa e as capturas foram conferidas
- [x] 6.3 Fechamento: reler `agents/*.md`; marcar a 16.2 no `agents/PLAN.md`; `tools/check.sh` passando; subir a versão (PATCH, D6); entrada no `CHANGELOG.md` (com o aviso sobre `panel.right` e a seta); linha no `agents/COMPLETED.md`; lições no `agents/NOTES.md`; `DEVELOPMENT.md` se mudar o jeito de rodar; commit `... (v0.13.x)` — verificar: `tools/check.sh` com saída 0 e `git log -1`

## Workflow follow-up

- Depois do commit: `openspec archive tray-win10-flyouts` para levar as specs `panel-tray` e `notification-server` para `openspec/specs/`.
