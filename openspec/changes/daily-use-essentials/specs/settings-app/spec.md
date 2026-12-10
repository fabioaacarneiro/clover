# Spec Delta

## MODIFIED Requirements

### Requirement: Categorias e subpáginas
Cada página do app SHALL pertencer a exatamente uma categoria, na ordem: System (Display, Sound, Power & sleep, Multitasking, About); Devices (Bluetooth & other devices, Mouse & touchpad, Keyboard, Keyboard shortcuts); Network & Internet (Status, Wi-Fi); Personalization (Background, Colors, Taskbar, Fonts); Apps (Startup); Accounts (Family & other users).

#### Scenario: Página Multitasking
- **WHEN** o usuário abre a categoria System e clica em "Multitasking"
- **THEN** aparecem as opções que antes ficavam na página "Windows" (comportamento das janelas e do tiling), sem perder nenhuma

#### Scenario: Personalization sem abas
- **WHEN** o usuário está na categoria Personalization
- **THEN** Background, Colors, Taskbar e Fonts aparecem como subpáginas no painel da esquerda, e não como abas dentro da página

#### Scenario: Network dividida
- **WHEN** o usuário abre Network & Internet
- **THEN** a subpágina Status mostra a conexão atual, e a subpágina Wi-Fi mostra o interruptor do Wi-Fi e a lista de redes com Connect

#### Scenario: Power & sleep na categoria System
- **WHEN** o usuário abre a categoria System
- **THEN** o painel da esquerda mostra Display, Sound, Power & sleep, Multitasking e About, nessa ordem

### Requirement: Abrir uma página pela linha de comando
`clover-settings <página>` SHALL abrir a página com aquele nome. Os nomes antigos continuam: `display`, `sound`, `network` (Status), `bluetooth`, `personalization` (Background), `windows` (Multitasking), `mouse`, `keyboard`, `shortcuts`, `startup`, `users`, `about`. Valem também os novos: `home`, `wifi`, `background`, `colors`, `taskbar`, `fonts`, `multitasking`, `power`. Um nome desconhecido abre a página inicial.

#### Scenario: Nome antigo de página
- **WHEN** o painel roda `clover-settings network`
- **THEN** abre a subpágina Status da categoria Network & Internet

#### Scenario: Nome desconhecido
- **WHEN** o usuário roda `clover-settings xyz`
- **THEN** abre a página inicial

#### Scenario: Página de energia
- **WHEN** o painel roda `clover-settings power`
- **THEN** abre a subpágina Power & sleep da categoria System

## ADDED Requirements

### Requirement: Página Power & sleep
A página Power & sleep SHALL ter duas seções.

**Screen** tem "When plugged in, turn off after" e, só se houver bateria, "On battery power, turn off after".

**Sleep** tem "When plugged in, PC goes to sleep after" e, só se houver bateria, "On battery power, PC goes to sleep after".

Cada item é uma lista de escolha com "1 minute", 2, 3, 5, 10, 15, 20, 25 e 30 minutos, 1, 2, 3, 4 e 5 horas, e "Never". Cada escolha grava a chave `power.*` correspondente no `settings.lua`.

#### Scenario: Escolher o tempo da tela
- **WHEN** o usuário escolhe "5 minutes" em "When plugged in, turn off after"
- **THEN** o `settings.lua` passa a ter `power.plugged_in.screen_off = 5` e o novo prazo vale em até 1 s

#### Scenario: Computador sem bateria
- **WHEN** o computador não tem bateria
- **THEN** a página mostra só os itens "When plugged in"

#### Scenario: Valor fixado no config.lua
- **WHEN** o `config.lua` define `power.plugged_in.sleep`
- **THEN** o item "When plugged in, PC goes to sleep after" mostra o valor e "Set in config.lua" e não pode ser mudado pela página

#### Scenario: Valor que não está na lista
- **WHEN** o `config.lua` define `power.plugged_in.screen_off = 7`
- **THEN** a lista mostra "7 minutes" como a opção escolhida

### Requirement: Busca da página de energia
A busca "Find a setting" SHALL achar a página Power & sleep pelas palavras "power", "sleep", "screen", "suspend" e "battery".

#### Scenario: Buscar sleep
- **WHEN** o usuário digita "sleep" no campo
- **THEN** a lista mostra "Power & sleep"

### Requirement: Brilho na página Display
A página Display SHALL ter, no alto, a seção "Brightness and color" com o controle deslizante "Change brightness" (de 1% a 100%), só quando o computador tem uma luz de fundo controlável. Mexer no controle muda o brilho na hora. O controle acompanha mudanças feitas pelas teclas de brilho.

#### Scenario: Mudar o brilho
- **WHEN** o usuário arrasta "Change brightness" até 70%
- **THEN** o brilho da tela vai para 70%

#### Scenario: Sem luz de fundo
- **WHEN** o computador não tem luz de fundo controlável (um desktop com monitor externo)
- **THEN** a seção "Brightness and color" não aparece
