# panel-tray Specification

## Purpose

Define como os ícones do lado direito do painel do Clover se comportam (rede, bateria, Bluetooth, volume, ícones dos apps e Central de Ações), no modelo da barra de tarefas do Windows 10 sem efeitos visuais.

## Requirements

### Requirement: Painel de rede
O clique esquerdo no ícone de rede SHALL abrir, acima do ícone e encostado no canto direito da área de trabalho, o painel de rede: a lista de redes Wi-Fi (a rede em uso primeiro, depois por força de sinal), o link "Network & Internet settings" e os botões rápidos **Wi-Fi** e **Airplane mode**, o ligado com o fundo na cor de destaque. A lista é lida num processo de fundo ao abrir.

#### Scenario: Lendo as redes
- **WHEN** o painel acabou de abrir e a leitura das redes ainda não terminou
- **THEN** o lugar da lista mostra "Searching for networks..."

#### Scenario: Abrir o painel de rede
- **WHEN** o usuário clica no ícone de rede com o Wi-Fi ligado
- **THEN** abre o painel com as redes, cada uma com o ícone de sinal, o nome e "Secured" nas protegidas, e a rede em uso marcada "Connected"

#### Scenario: Conectar numa rede aberta
- **WHEN** o usuário clica numa rede não protegida e depois em "Connect"
- **THEN** o clover conecta pelo `nmcli` em segundo plano e, ao terminar, a rede aparece como "Connected"

#### Scenario: Rede protegida e desconhecida
- **WHEN** o usuário clica em "Connect" numa rede protegida que o sistema não conhece
- **THEN** aparece no próprio painel o campo "Enter the network security key", com "Next" e "Cancel"; o texto digitado aparece como pontos; Enter ou "Next" conecta com a senha

#### Scenario: Senha errada
- **WHEN** a conexão com a senha falha
- **THEN** o painel volta ao campo da senha com o aviso "Can't connect to this network"

#### Scenario: Desconectar
- **WHEN** o usuário clica na rede em uso e depois em "Disconnect"
- **THEN** o clover desconecta a rede e ela deixa de aparecer como "Connected"

#### Scenario: Desligar o Wi-Fi pelo botão rápido
- **WHEN** o usuário clica no botão "Wi-Fi" ligado
- **THEN** o Wi-Fi é desligado, o botão perde a cor de destaque e a lista de redes some, ficando a frase "Wi-Fi is turned off"

#### Scenario: Modo avião
- **WHEN** o usuário liga o "Airplane mode"
- **THEN** o Wi-Fi e o Bluetooth são desligados (`nmcli radio all off` e Bluetooth desligado), o botão fica com a cor de destaque e o ícone de rede do painel vira o do avião

#### Scenario: Link para as Configurações
- **WHEN** o usuário clica em "Network & Internet settings"
- **THEN** o painel fecha e abre `clover-settings network`

#### Scenario: Sem NetworkManager
- **WHEN** o `nmcli` não existe
- **THEN** o painel mostra "Network information is not available" e o link para as Configurações, sem os botões rápidos

### Requirement: Menus do clique direito
O clique direito nos ícones de sistema SHALL abrir um menu desenhado pelo compositor, no mesmo estilo dos menus da bandeja:
- **Rede**: "Open Network & Internet settings".
- **Volume**: "Open Sound settings" e "Mute" ou "Unmute".
- **Bateria**: "Open Power settings", que abre a página System > Power & sleep.

#### Scenario: Menu do volume
- **WHEN** o usuário clica com o botão direito no ícone de volume e escolhe "Mute"
- **THEN** o som fica mudo e o ícone do painel mostra o alto-falante mudo

#### Scenario: Menu da bateria
- **WHEN** o usuário clica com o botão direito no ícone da bateria e escolhe "Open Power settings"
- **THEN** abre `clover-settings power`, na página Power & sleep

### Requirement: Menu do Bluetooth
O clique esquerdo ou direito no ícone de Bluetooth SHALL abrir o menu do Windows 10 com:
- "Add a Bluetooth Device"
- "Show Bluetooth Devices"
- um separador
- "Turn Bluetooth off" (ou "Turn Bluetooth on", com o Bluetooth desligado)
- "Open Settings"

"Add a Bluetooth Device", "Show Bluetooth Devices" e "Open Settings" abrem `clover-settings bluetooth`.

#### Scenario: Desligar o Bluetooth pelo menu
- **WHEN** o usuário abre o menu do Bluetooth e escolhe "Turn Bluetooth off"
- **THEN** o Bluetooth é desligado e o ícone do painel mostra o estado desligado

### Requirement: Painel da bateria
O clique no ícone da bateria SHALL abrir, acima dele, o painel da bateria com:
- o ícone da bateria e a porcentagem em letras grandes;
- uma linha de estado: o tempo restante ("2 h 15 min remaining") quando descarrega e o kernel informa energia e potência, "Charging" ou "Fully charged" na tomada, e só a porcentagem quando não dá para calcular o tempo;
- o link "Battery settings", que abre a página System > Power & sleep das Configurações.

#### Scenario: Tempo restante
- **WHEN** a bateria descarrega com 30 Wh restantes e consumo de 12 W
- **THEN** o painel mostra "2 h 30 min remaining"

#### Scenario: Na tomada
- **WHEN** a bateria está carregando
- **THEN** a linha de estado mostra "Charging"

#### Scenario: Link das configurações da bateria
- **WHEN** o usuário clica em "Battery settings"
- **THEN** o painel fecha e abre `clover-settings power`

### Requirement: Ícones escondidos atrás da seta
Com `panel.tray_overflow = true` (o padrão), os ícones dos apps (StatusNotifierItem) cujo id não está em `panel.tray_pinned` SHALL ficar numa caixinha aberta pelo botão "^", à esquerda dos ícones de sistema. A caixinha fica acima da seta e mostra os ícones em fileiras de até 5. Sem ícone escondido, a seta não aparece. Com `panel.tray_overflow = false`, todos os ícones ficam no painel, como antes.

#### Scenario: Ícone escondido
- **WHEN** um app registra um ícone na bandeja e o id dele não está em `panel.tray_pinned`
- **THEN** o ícone não aparece no painel; a seta "^" aparece e, ao clicar nela, a caixinha mostra o ícone

#### Scenario: Ativar pela caixinha
- **WHEN** o usuário clica com o botão esquerdo num ícone da caixinha
- **THEN** o app recebe `Activate` e a caixinha fecha

#### Scenario: Ícone fixado
- **WHEN** o id do app está em `panel.tray_pinned`
- **THEN** o ícone aparece no painel ao lado da seta, e não dentro da caixinha

### Requirement: Cliques na caixinha da seta
Na caixinha, os ícones SHALL responder como no painel: o clique esquerdo ativa, o direito abre o menu do app e o do meio faz a ação secundária. Os ícones fixados continuam no painel, na ordem em que os apps aparecem.

#### Scenario: Menu de um app escondido
- **WHEN** o usuário clica com o botão direito num ícone da caixinha
- **THEN** o menu do app abre acima da caixinha

### Requirement: Avisos de notificação
Cada notificação recebida pelo servidor SHALL aparecer como um aviso de 364 pontos de largura no canto de baixo à direita, acima do painel (ou embaixo dele, com o painel no alto). O aviso mostra o ícone e o nome do app, o título em negrito, o texto, até 3 botões de ação e o botão de fechar (×). Sem animação de entrada ou saída.

#### Scenario: Notificação nova
- **WHEN** um app manda uma notificação com título "Build finished" e texto "All tests passed"
- **THEN** aparece o aviso com o título em negrito e o texto embaixo, e o ícone da Central de Ações fica cheio

#### Scenario: Clicar no aviso
- **WHEN** o usuário clica no corpo do aviso de uma notificação que tem a ação "default"
- **THEN** o servidor emite `ActionInvoked` com "default", o aviso some e a notificação sai da Central de Ações

#### Scenario: Botão de ação
- **WHEN** o usuário clica no botão "Reply" de um aviso
- **THEN** o servidor emite `ActionInvoked` com a chave dessa ação

#### Scenario: Focus assist ligado
- **WHEN** chega uma notificação com o Focus assist ligado
- **THEN** nenhum aviso aparece, mas a notificação vai para a Central de Ações e o ícone fica cheio

#### Scenario: Notificação crítica
- **WHEN** chega uma notificação com urgência crítica (2)
- **THEN** o aviso aparece mesmo com o Focus assist ligado e só some quando o usuário o fecha

### Requirement: Tempo e pilha dos avisos
Ficam no máximo 3 avisos ao mesmo tempo, empilhados, o mais novo embaixo. O aviso SHALL sumir depois do tempo pedido pelo app ou, se o app não pedir, depois de `notifications.timeout` segundos (padrão 5); a notificação continua na Central de Ações. Com o mouse em cima, o aviso não some.

#### Scenario: Quarto aviso
- **WHEN** há 3 avisos na tela e chega outra notificação
- **THEN** o aviso mais antigo sai da tela (fica na Central de Ações) e o novo aparece embaixo

#### Scenario: Mouse em cima
- **WHEN** o mouse está sobre um aviso quando o tempo dele acaba
- **THEN** o aviso continua na tela até o mouse sair e o tempo correr de novo

### Requirement: Central de Ações
O item `notifications` do painel SHALL abrir e fechar a Central de Ações: um painel de 396 pontos de largura com a altura da área de trabalho, encostado no lado direito. Ela tem o link "Manage notifications", as notificações agrupadas por app (a mais nova em cima; título, texto, hora e um × cada), "No new notifications" quando não há nenhuma, o link "Clear all notifications" e a grade de botões rápidos.

#### Scenario: Abrir a Central de Ações
- **WHEN** há duas notificações de apps diferentes e o usuário clica no ícone da Central
- **THEN** a Central abre com dois grupos, cada um com o nome do app e a sua notificação, e o ícone do painel volta a ficar vazado

#### Scenario: Descartar uma notificação
- **WHEN** o usuário clica no × de uma notificação na Central
- **THEN** ela some da lista e o servidor emite `NotificationClosed` com o motivo 2 (fechada pelo usuário)

#### Scenario: Limpar tudo
- **WHEN** o usuário clica em "Clear all notifications"
- **THEN** a lista fica vazia, com "No new notifications"

#### Scenario: Botão rápido Tiling
- **WHEN** o usuário clica no botão rápido "Tiling" no modo float
- **THEN** o clover passa para o modo tiling e o botão fica com o fundo na cor de destaque

#### Scenario: Botão rápido Focus assist
- **WHEN** o usuário liga o "Focus assist"
- **THEN** a escolha é gravada em `notifications.focus_assist` no `settings.lua` e os avisos param de aparecer

#### Scenario: All settings
- **WHEN** o usuário clica em "All settings"
- **THEN** a Central fecha e abre `clover-settings` na página inicial

### Requirement: Botões rápidos da Central
A grade de botões rápidos SHALL ter 4 colunas, nesta ordem: Network, Bluetooth, Airplane mode, Focus assist, Tiling e All settings. O botão ligado tem o fundo na cor de destaque.

#### Scenario: Botão rápido Network
- **WHEN** o usuário clica no botão rápido "Network" com o Wi-Fi ligado
- **THEN** o Wi-Fi é desligado e o botão perde a cor de destaque

### Requirement: Notificações vistas
Ao abrir a Central, todas as notificações SHALL passar a vistas, os avisos na tela somem e o ícone volta a ficar vazado.

#### Scenario: Avisos somem ao abrir
- **WHEN** há um aviso na tela e o usuário abre a Central de Ações
- **THEN** o aviso some e a notificação dele aparece na lista da Central

### Requirement: Fechar os painéis
Cada painel, caixinha ou menu aberto pelo painel SHALL fechar com um novo clique no ícone que o abriu, com um clique fora dele ou com Esc.

#### Scenario: Clique fora
- **WHEN** o painel de rede está aberto e o usuário clica numa janela
- **THEN** o painel fecha e o clique não chega à janela

### Requirement: Um painel aberto por vez
Os painéis de rede, bateria e volume, a caixinha dos ícones escondidos, os menus dos ícones, o calendário, a Central de Ações e o menu Iniciar SHALL ser exclusivos: abrir um fecha o que estiver aberto.

#### Scenario: Trocar de painel
- **WHEN** o painel de rede está aberto e o usuário clica no relógio
- **THEN** o painel de rede fecha e abre o calendário

### Requirement: Configuração
O `config.lua` SHALL aceitar:
- `panel.tray_overflow` (booleano, padrão `true`);
- `panel.tray_pinned` (lista de ids da bandeja, padrão vazia);
- `notifications.timeout` (segundos, padrão 5);
- `notifications.focus_assist` (booleano, padrão `false`);
- o item `notifications` em `panel.left`, `panel.center` ou `panel.right`.

O padrão de `panel.right` SHALL passar a ser: `tray`, `network`, `bluetooth`, `volume`, `battery`, `clock`, `notifications`, `show_desktop`.

#### Scenario: Desligar a seta
- **WHEN** o `config.lua` tem `panel = { tray_overflow = false }`
- **THEN** todos os ícones dos apps aparecem no painel e a seta não aparece
