# Proposal

## Why

Os ícones do lado direito do painel ainda não se comportam como no Windows 10:
- **Rede** e **Bluetooth** só abrem o app Configurações.
- **Bateria** não faz nada.
- Todos os ícones dos apps (StatusNotifierItem) ficam sempre à vista.
- Não existe **Central de Ações**, nem um servidor de notificações. Hoje as notificações dos apps se perdem ou dependem de outro programa.

O usuário pediu que esses botões "se comportem igual" ao Windows 10, com tudo: rede, bateria, Bluetooth, a seta "^" e a Central de Ações (regras 4 e 6 do `CONTEXT.md`).

## What Changes

- **Rede**: o clique esquerdo abre o painel de rede do Windows 10 por cima do painel:
  - a lista de redes Wi-Fi, com sinal e cadeado;
  - clicar numa rede a expande, com "Connect automatically" e o botão **Connect**, ou **Disconnect** na rede em uso; uma rede protegida e desconhecida pede a senha ali mesmo;
  - o link "Network & Internet settings";
  - os botões rápidos **Wi-Fi** e **Airplane mode**.
- **Rede (clique direito)**: o menu com "Open Network & Internet settings".
- **Bateria**: o clique abre o painel da bateria, com a porcentagem grande, o estado ("2 h 15 min remaining", "Charging", "Fully charged") e o link para as Configurações.
- **Bluetooth**: o clique (esquerdo ou direito) abre o menu do Windows 10: "Add a Bluetooth Device", "Show Bluetooth Devices", "Turn Bluetooth on/off" e "Open Settings".
- **Volume (clique direito)**: o menu com "Open Sound settings" e "Mute/Unmute". O clique esquerdo continua abrindo o controle de volume que já existe.
- **Seta "^" (ícones escondidos)**:
  - os ícones dos apps vão para uma caixinha que abre na seta;
  - só ficam à vista no painel os que o usuário fixar (`panel.tray_pinned`);
  - `panel.tray_overflow = false` volta ao jeito atual (todos à vista);
  - na caixinha, os ícones respondem aos mesmos cliques de hoje (ativar, menu).
- **Servidor de notificações próprio** (`org.freedesktop.Notifications` no D-Bus da sessão):
  - os apps mandam notificações (`notify-send`, navegadores, e-mail...);
  - cada uma aparece como um **aviso** ("toast") no canto de baixo à direita, acima do painel, por alguns segundos, e depois fica guardada na Central de Ações;
  - os botões de ação dos apps funcionam, e clicar no aviso faz a ação padrão.
- **Central de Ações**: o ícone novo `notifications`, à direita do relógio, abre um painel com a altura da tela no lado direito. Ele tem:
  - as notificações agrupadas por app, cada uma com o botão de fechar, e "Clear all notifications";
  - embaixo, os **botões rápidos**: Network (liga/desliga o Wi-Fi), Bluetooth, Airplane mode, Focus assist (não mostrar avisos), Tiling (troca o modo do clover) e All settings;
  - o ícone fica cheio quando há notificação nova não vista.
- Os painéis, menus e avisos são **desenhados pelo compositor** (D13), sem efeitos (D7): sem acrílico, sombra nem animação de entrada.
- **BREAKING (pequeno)**: o padrão de `panel.right` ganha `notifications`. Quem fixou a lista no `config.lua` não vê a Central de Ações até acrescentar o item.

## Capabilities

### New Capabilities
- `panel-tray`: o comportamento dos ícones do lado direito do painel. Cobre os painéis de rede e de bateria, os menus de Bluetooth, rede e volume, a seta dos ícones escondidos, a Central de Ações com os botões rápidos e os avisos de notificação.
- `notification-server`: o servidor `org.freedesktop.Notifications` do clover. Define quais métodos e sinais existem, quanto tempo um aviso fica, o que fazer quando outro servidor já ocupa o nome, e quando ele liga.

### Modified Capabilities
(nenhuma: as specs existentes, só `settings-app` depois da mudança anterior, não mudam)

## Impact

- `crates/clover` muda nestes arquivos:
  - `panel.rs` (`panel_clicked` e o clique direito em Network, Bluetooth, Volume e Battery; os itens novos `notifications` e a seta);
  - `tray.rs` (ícones fixados e escondidos);
  - `input.rs` (cliques e teclado nos painéis novos);
  - `state.rs` (o estado de cada painel);
  - `system_status.rs` (lê mais da bateria).

  Módulos novos: `network_flyout.rs`, `battery_flyout.rs`, `tray_overflow.rs`, `action_center.rs` e `toasts.rs`, no molde do `volume_flyout.rs`.
- `crates/clover-draw`: o desenho de cada painel novo (ao lado de `panel/volume`), os ícones dos botões rápidos e o ícone da Central de Ações.
- `crates/clover-system`:
  - `battery` lê também energia e potência, para o tempo restante (conta pura e testada);
  - `network` ganha `airplane_mode` e `set_airplane_mode` (`nmcli radio all`), além de desconectar;
  - `bluetooth` não muda.
- Crate novo `clover-notify` (zbus 5 síncrono, como o `clover-tray`, D21): o servidor de notificações em threads, que fala com o compositor por canal.
- `crates/clover-config`: `panel.tray_overflow`, `panel.tray_pinned`, `notifications.timeout`, `notifications.focus_assist`, e `notifications` no padrão de `panel.right`. Também o `config_reference.lua`.
- `agents/DECISIONS.md`: uma decisão nova para o servidor de notificações (o próximo número livre), outra exceção à D17 como a D21.
- Testes: cenários novos com `dbus-daemon` próprio, notificações mandadas por `gdbus call`, e rede e bateria no modo falso (`CLOVER_SYSTEM_BACKEND=fake`).
