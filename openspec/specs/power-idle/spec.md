# power-idle Specification

## Purpose

Define como o Clover age quando o usuário fica parado: apaga os monitores e suspende o computador depois dos tempos configurados, acorda a tela com qualquer toque e deixa os apps impedirem o apagar ou saberem que o usuário está parado.

## Requirements

### Requirement: Tempo de inatividade
O Clover SHALL contar o tempo desde o último uso do teclado, do mouse, do touchpad ou da tela de toque. Qualquer um desses usos zera o contador. Movimentos e cliques simulados pelos comandos de depuração também contam como uso.

#### Scenario: Usar o mouse zera o tempo
- **WHEN** o usuário está parado há 4 minutos e mexe o mouse
- **THEN** o tempo de inatividade volta a zero e os prazos de apagar e suspender recomeçam

### Requirement: Apagar os monitores
Quando o tempo de inatividade chegar ao prazo "Screen" do momento, o Clover SHALL apagar todos os monitores. O prazo da tomada vale na tomada ou sem bateria; o da bateria vale quando a bateria está descarregando. O valor 0 significa "Never". Na sessão de verdade os monitores são desligados; no `--winit` e no headless a imagem fica preta.

#### Scenario: Prazo da tomada
- **WHEN** o computador está na tomada, `power.plugged_in.screen_off` é 10 e o usuário fica parado 10 minutos
- **THEN** todos os monitores apagam

#### Scenario: Prazo da bateria
- **WHEN** a bateria está descarregando, `power.on_battery.screen_off` é 5 e o usuário fica parado 5 minutos
- **THEN** todos os monitores apagam

#### Scenario: Nunca apagar
- **WHEN** o prazo "Screen" do momento é 0
- **THEN** os monitores nunca apagam por inatividade

### Requirement: Acordar a tela
Com os monitores apagados, qualquer uso do teclado, do mouse ou do touchpad SHALL acender os monitores de novo. A tecla ou o clique que acordou a tela não chega aos apps nem aciona atalhos. Mexer o mouse só acorda; o ponteiro continua onde estava.

#### Scenario: Tecla que acorda
- **WHEN** os monitores estão apagados e o usuário aperta a tecla "a"
- **THEN** os monitores acendem e nenhum app recebe o "a"

#### Scenario: Clique que acorda
- **WHEN** os monitores estão apagados e o usuário clica no botão fechar de uma janela
- **THEN** os monitores acendem e a janela continua aberta

### Requirement: Suspender por inatividade
Quando o tempo de inatividade chegar ao prazo "Sleep" do momento (tomada ou bateria, como no apagar), o Clover SHALL primeiro bloquear a tela e depois suspender o computador pelo `systemctl suspend`, como o Sleep do menu Iniciar. O valor 0 significa "Never". Ao acordar, o tempo de inatividade recomeça e a tela pede a senha.

#### Scenario: Suspender depois de 30 minutos
- **WHEN** o computador está na tomada, `power.plugged_in.sleep` é 30 e o usuário fica parado 30 minutos
- **THEN** a tela é bloqueada e o computador suspende

#### Scenario: Prazo de suspender menor que o de apagar
- **WHEN** `sleep` é 5 e `screen_off` é 10
- **THEN** o computador bloqueia e suspende aos 5 minutos, sem esperar o prazo de apagar

#### Scenario: Na tela de login
- **WHEN** o Clover roda como tela de login (`--greeter`) e o usuário fica parado
- **THEN** os monitores apagam pelo prazo da tomada, mas o computador não suspende e nada é bloqueado

### Requirement: Apps que pedem a tela acesa
O Clover SHALL oferecer o protocolo `zwp_idle_inhibit_manager_v1`. Enquanto uma superfície com um inibidor ativo estiver visível num monitor, os monitores não apagam e o computador não suspende. A contagem volta quando o inibidor é destruído ou a superfície deixa de estar visível (janela minimizada, em outra área de trabalho ou fechada).

#### Scenario: Vídeo em tela cheia
- **WHEN** um player com um inibidor ativo mostra um vídeo e o usuário fica parado além dos prazos
- **THEN** os monitores continuam acesos e o computador não suspende

#### Scenario: Player minimizado
- **WHEN** a janela do player com o inibidor é minimizada
- **THEN** o tempo de inatividade volta a valer e os prazos contam a partir dali

### Requirement: Aviso de inatividade para os apps
O Clover SHALL oferecer o protocolo `ext_idle_notifier_v1`. Um app que pediu um aviso com N milissegundos recebe `idled` quando o usuário fica N ms parado e `resumed` no próximo uso. Pedidos com `get_idle_notification` respeitam os inibidores; pedidos com `get_input_idle_notification` (versão 2) os ignoram.

#### Scenario: swayidle
- **WHEN** o `swayidle` pede um aviso de 60 s e o usuário fica parado 60 s
- **THEN** o `swayidle` recebe `idled` e, quando o usuário mexe o mouse, recebe `resumed`

### Requirement: Configuração da inatividade
O `config.lua` SHALL aceitar a seção `power`, com tempos em minutos inteiros:
- `plugged_in.screen_off` (padrão 10) e `plugged_in.sleep` (padrão 30);
- `on_battery.screen_off` (padrão 5) e `on_battery.sleep` (padrão 15).

O valor 0 é "Never"; números negativos valem 0. A mudança vale sem reiniciar o Clover, como o resto do `config.lua`.

#### Scenario: Mudança aplicada na hora
- **WHEN** o usuário troca `power.plugged_in.screen_off` de 10 para 1 com o Clover rodando
- **THEN** em até 1 s o novo prazo vale e, depois de 1 minuto parado, os monitores apagam
