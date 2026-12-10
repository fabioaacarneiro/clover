# Design

## Context

- O painel e tudo o que abre a partir dele são **desenhados pelo compositor** (D13).
- `panel.rs::panel_clicked(slot)` decide o que cada `Slot` faz. Hoje:
  - `Network` e `Bluetooth` rodam `clover-settings network` e `clover-settings bluetooth`;
  - `Battery` não faz nada;
  - `Volume` abre o `volume_flyout`;
  - `Tray(i)` repassa o clique ao app.

  Não há clique direito nos ícones de sistema.
- O `volume_flyout.rs` é o molde de um painel do compositor. Tem:
  - o estado em `Clover::volume_flyout: Option<VolumeFlyout>` (área, hover, a `DrawList` guardada);
  - `toggle_*`, `over_*`, `*_press`, `*_motion` e `*_elements`;
  - o desenho puro em `clover-draw/src/panel/volume`;
  - `input.rs`, que pergunta `over_*` para não passar o clique às janelas.
- O `tray.rs` já desenha menus de app com `clover_draw::menu` (`MenuRow`, `render_menu` e `row_at`), recebe os eventos do `clover-tray` por um canal do calloop e só liga com DRM ou `CLOVER_TRAY=1` (D21).
- O `system_status.rs` lê o `clover_system::Status` (rede, Bluetooth, volume e bateria) a cada 5 s, numa thread. O `clover-system` (D17) já tem:
  - `network::{wifi_networks, connect_wifi, set_wifi_enabled, wifi_enabled}`;
  - `bluetooth::{powered, set_powered}`;
  - `battery::read` (só a porcentagem e se está na tomada).

  Tudo isso tem um modo falso (`CLOVER_SYSTEM_BACKEND=fake`).
- O menu Iniciar já recebe teclado (`start_menu_key(sym, character)`): é o caminho para digitar a senha do Wi-Fi.
- O `rfkill` não vem instalado em toda máquina. O `nmcli radio` vem com o NetworkManager, que já é a base da rede (D17).

## Goals / Non-Goals

**Goals:**
- Cada painel é um módulo pequeno no molde do `volume_flyout.rs`, com o desenho puro e testado no `clover-draw`.
- O servidor de notificações fica isolado num crate (`clover-notify`), como a bandeja (D21): threads e canal, sem async.
- Uma regra só para "um painel aberto por vez", em vez de cada `toggle_*` fechar os outros à mão.

**Non-Goals:**
- O controle deslizante de brilho, o modo de energia da bateria e os botões rápidos que o clover não tem como cumprir (Tablet mode, Location, Night light, Project, Connect, VPN, Mobile hotspot, Screen snip).
- Arrastar ícones entre o painel e a caixinha da seta: para fixar, usa-se `panel.tray_pinned`. A página Taskbar das Configurações pode ganhar a lista depois.
- Notificações guardadas entre sessões, sons, respostas digitadas no aviso (`inline-reply`) e imagens grandes (`image-data`). Só o ícone, com `image-path` ou `app_icon`.
- Animações de entrada e saída (D7).
- Uma página "Notifications & actions" nas Configurações: "Manage notifications" abre a página inicial por enquanto.

## Decisions

1. **Um campo só para os painéis abertos**:
   - A ideia é `Clover::popup: Option<Popup>`, com `enum Popup { Volume(VolumeFlyout), Network(NetworkFlyout), Battery(BatteryFlyout), SystemMenu(SystemMenu), TrayOverflow(TrayOverflow), ActionCenter(ActionCenter) }`.
   - Abrir um troca o que estava lá, o que já cumpre "um painel por vez". O calendário e o menu Iniciar fecham também (`close_popups()` chamado pelos dois).
   - *Alternativa*: um `Option` por painel, com cada `toggle_*` fechando os outros. Descartada: com 7 painéis, cada um teria que lembrar de 6 outros.
   - O `volume_flyout` entra nesse enum na primeira tarefa, sem mudar de comportamento.
2. **Menus do clique direito e do Bluetooth**:
   - Reaproveitam `clover_draw::menu` (o mesmo desenho dos menus da bandeja).
   - Um `SystemMenu { kind, rows, area, hover }` guarda o menu aberto. As linhas saem de funções puras, `network_menu()`, `volume_menu(muted)`, `bluetooth_menu(powered)` e `battery_menu()`, e a escolha vira um `enum SystemMenuAction`.
   - O clique direito nos `Slot` de sistema passa a existir no `input.rs`, onde hoje só o `Tray(i)` trata o botão direito.
3. **Painel de rede**:
   - O desenho fica em `clover-draw/src/panel/network.rs`. O estado em `network_flyout.rs` tem:
     - `networks: Option<Vec<WifiNetwork>>` (`None` = procurando);
     - `expanded: Option<usize>`;
     - `password: Option<String>`;
     - `error: bool`;
     - `busy: bool`.
   - A leitura (`wifi_networks`) e a conexão rodam numa thread, e o resultado volta pelo mesmo tipo de canal do `system_status.rs`. A tela não trava.
   - Enquanto o campo da senha está aberto, o teclado vai para o painel. O `input.rs` já desvia as teclas para o menu Iniciar quando ele está aberto, e o mesmo desvio serve aqui.
   - "Connect automatically" fica marcado e não muda: o `nmcli` já guarda a rede. Deixá-lo clicável fica para depois.
   - Desconectar: `nmcli connection down id <ssid>` (função nova `network::disconnect_wifi`).
4. **Modo avião**:
   - `network::airplane_mode()` responde `true` quando `nmcli radio all` mostra Wi-Fi e WWAN desligados.
   - `set_airplane_mode(on)` roda `nmcli radio all off` ou `on` e desliga ou liga o Bluetooth (`bluetooth::set_powered`).
   - O `Status` ganha `airplane: bool`. O ícone de rede do painel ganha a variante do avião, desenhada por código em `indicators.rs`.
   - No modo falso, o estado fica numa variável do processo e as ações vão para o `system.log`, como as outras.
5. **Bateria**:
   - `battery::read` passa a ler também `energy_now` e `power_now`, ou `charge_now` e `current_now` quando o kernel dá carga em vez de energia, e o `status`.
   - A conta `minutes_left(energy, power) -> Option<u32>` é pura e testada (30 Wh / 12 W = 150 min).
   - A frase `battery_status_text(...)` também é pura: "2 h 30 min remaining", "Charging", "Fully charged".
   - O modo falso devolve 76% e 150 min.
6. **Seta dos ícones escondidos**:
   - O `panel.rs` monta os itens: hoje cada `TrayItem` vira um `Slot::Tray(i)`. A separação `pinned_and_hidden(items, pinned, overflow) -> (Vec<usize>, Vec<usize>)` é pura e testada.
   - O painel mostra os fixados e um `Slot::TrayOverflow`, só quando há escondidos.
   - A caixinha (`tray_overflow.rs`) desenha os ícones em grade de 5 colunas de 40×40. Um clique chama o mesmo `tray_clicked(i, botão)` de hoje: o menu do app abre acima da caixinha, e a caixinha fecha no clique esquerdo.
   - O id usado em `panel.tray_pinned` é o `Id` do StatusNotifierItem (ex.: `nm-applet`, `discord`). As Configurações e a documentação dizem onde vê-lo: o log do clover escreve o id de cada ícone novo.
7. **Servidor de notificações (`clover-notify`)**:
   - O crate novo segue o molde do `clover-tray`:
     - `Server::start(sender) -> Result<Server>` registra o nome com `RequestNameFlags::DoNotQueue`; se já tem dono, devolve erro e o clover só escreve o aviso no log;
     - os pedidos `Notify` e `CloseNotification` viram `NotifyEvent::{New(Notification), Closed(u32)}` pelo canal;
     - o compositor responde com `Server::send(NotifyCommand::{Invoked(id, key), Dismissed(id, reason)})`, e o servidor emite os sinais.
   - O número das notificações sai de um contador atômico no servidor, para o `Notify` responder na hora.
   - As funções puras, `strip_markup(text)`, `urgency_of(hints)` e `timeout_for(expire, default)`, ficam no crate, com testes.
   - Fica isolado num crate porque o compositor não deve depender da `zbus`, como na D21.
8. **Avisos e Central de Ações**:
   - `toasts.rs` guarda a lista `Vec<Notification>` (até 100) e os avisos na tela, cada um com o instante em que some.
   - Um `Timer` do calloop de 250 ms tira os vencidos, mas só fica ativo quando há aviso na tela, para não gastar CPU parado.
   - O hover pausa o tempo: o instante em que some é empurrado para frente.
   - O desenho de um aviso (`clover-draw/src/panel/toast.rs`) é puro e serve também para as notificações da Central, que usa o mesmo cartão sem a borda.
   - A Central (`action_center.rs` e `clover-draw/src/panel/action_center.rs`) tem a lista com rolagem pela rodinha, os grupos por `app_name` e a grade de botões rápidos de 4 colunas, cada botão de 88×58 com o ícone e o nome. A posição de cada botão e de cada notificação sai de uma função pura de layout com teste.
9. **Botões rápidos**: `enum QuickAction { Network, Bluetooth, Airplane, FocusAssist, Tiling, AllSettings }`.
   - Ligado ou desligado vem do `Status`, do `config.notifications.focus_assist` e do `self.mode`.
   - O Focus assist grava pelo `clover_config::settings::save_one`, o mesmo caminho das Configurações (D15), e respeita "Set in config.lua": se o usuário fixou a opção, o botão não muda nada e a Central mostra "Set in config.lua" embaixo do botão.
10. **Ícones**:
    - Avião, notificações (vazado e cheio), Focus assist (lua), Tiling (quatro quadrados), engrenagem e seta "^" são desenhados por código, em traços, no `clover-draw` (D8).
    - Os ícones de Wi-Fi, Bluetooth e bateria já existem em `indicators.rs` e são reaproveitados.

## Risks / Trade-offs

- [Outro servidor de notificações no sistema (dunst, mako, o do GNOME, se alguém rodar) toma o nome antes] → o clover não briga pelo nome e avisa no log. A documentação diz para tirar o outro do autostart.
- [Senha do Wi-Fi digitada no compositor] → o texto fica só na memória do painel, aparece como pontos e é apagado ao fechar. → Mitigação: a senha vai ao `nmcli` pela entrada padrão (`nmcli --ask device wifi connect <rede>`, que pergunta a senha e a lê de lá), e não por argumento, que apareceria no `ps`. (O plano era um arquivo 600 com `passwd-file`, mas só o `nmcli connection up` aceita essa opção; o `device wifi connect` não.)
- [Muitos painéis aumentam o `input.rs`] → cada painel tem `over_*` e `*_press` próprios, e o `input.rs` só despacha pelo `Popup` aberto, num único `match`.
- [Ícones dos apps somem do painel por padrão (seta)] → é o comportamento do Windows 10, e `tray_overflow = false` volta ao jeito atual. Fica anotado no CHANGELOG.

## Migration Plan

- O padrão novo de `panel.right` inclui `notifications`. Quem fixou `panel.right` no `config.lua` precisa acrescentar o item; o `config_reference.lua` e o CHANGELOG dizem isso.
- Sem migração de dados: as notificações vivem só na memória.

## Open Questions

(nenhuma: o usuário pediu tudo do Windows 10 que o clover consegue cumprir; o que não dá ficou em Non-Goals)
