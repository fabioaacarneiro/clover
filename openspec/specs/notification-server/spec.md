# notification-server Specification

## Purpose

Define o servidor de notificações do Clover: o serviço `org.freedesktop.Notifications` (especificação Desktop Notifications 1.2) que recebe as notificações dos apps e as entrega aos avisos e à Central de Ações.

## Requirements

### Requirement: Serviço no D-Bus da sessão
O clover SHALL registrar o nome `org.freedesktop.Notifications` no D-Bus da sessão e servir o objeto `/org/freedesktop/Notifications` com:
- `Notify`, `CloseNotification`, `GetCapabilities` e `GetServerInformation`;
- os sinais `NotificationClosed` e `ActionInvoked`.

`GetServerInformation` responde com o nome "clover", o fabricante "Clover", a versão do clover e a versão da especificação "1.2". `GetCapabilities` responde `body`, `actions` e `persistence`.

#### Scenario: Pedir informações
- **WHEN** um programa chama `GetServerInformation`
- **THEN** recebe ("clover", "Clover", a versão do clover, "1.2")

#### Scenario: Mandar uma notificação
- **WHEN** um programa chama `Notify` com `replaces_id` 0
- **THEN** recebe um número novo, maior que zero e diferente dos anteriores, e a notificação chega ao compositor

#### Scenario: Substituir uma notificação
- **WHEN** um programa chama `Notify` com `replaces_id` de uma notificação que ainda existe
- **THEN** o número devolvido é o mesmo e a notificação é trocada no lugar, sem criar outra

#### Scenario: Fechar pelo app
- **WHEN** um programa chama `CloseNotification` com o número de uma notificação aberta
- **THEN** ela sai da tela e da Central de Ações, e o servidor emite `NotificationClosed` com o motivo 3

#### Scenario: Aviso que expira
- **WHEN** o aviso some porque o tempo acabou
- **THEN** a notificação continua na Central de Ações e o servidor não emite `NotificationClosed` (ela persiste)

### Requirement: Conteúdo aceito
O servidor SHALL aceitar o título, o texto (o marcado HTML simples é removido e o texto fica limpo), `app_name`, `app_icon` (nome de ícone do tema ou caminho), a dica `image-path`, a dica `urgency` (0, 1 ou 2) e a lista de ações. A ação "default" não vira botão: é o clique no corpo do aviso. O texto do corpo SHALL ser cortado em até 4 linhas no aviso.

#### Scenario: Texto com marcação
- **WHEN** o texto vem como `<b>Done</b> in 3s`
- **THEN** o aviso mostra "Done in 3s"

### Requirement: Quando o servidor liga
O servidor SHALL ligar só na sessão de verdade (DRM) e nos testes com D-Bus próprio (`CLOVER_TRAY=1`, o mesmo interruptor da bandeja). No `--winit`, ele não liga, porque o nome é do desktop por baixo. Se outro programa já tiver o nome (por exemplo, `dunst` ou `mako`), o clover SHALL registrar um aviso no log e seguir sem servidor: não toma o nome de ninguém. Nesse caso a Central de Ações mostra só os botões rápidos.

#### Scenario: Outro servidor rodando
- **WHEN** o nome `org.freedesktop.Notifications` já tem dono quando o clover inicia
- **THEN** o clover não substitui o dono, escreve "notifications: another server is running" no log, e a Central de Ações abre com "No new notifications" e os botões rápidos

### Requirement: Limites
O servidor SHALL guardar no máximo 100 notificações. Ao passar disso, a mais antiga sai, sem sinal. As notificações vivem só na memória: somem quando o clover termina.

#### Scenario: Mais de 100 notificações
- **WHEN** chega a 101ª notificação
- **THEN** a mais antiga sai da Central de Ações e a nova entra no topo
