# settings-app Specification

## Purpose

Define a aparência e a navegação do app Configurações do Clover, no modelo do Configurações do Windows 10: página inicial com categorias, busca, painel de categoria e arranjo das páginas.

## Requirements

### Requirement: Página inicial com as categorias
Ao abrir sem página, o app SHALL mostrar a página inicial: o título "Windows Settings" e o campo "Find a setting" centralizados no alto e, embaixo, a grade das categorias. Cada ladrilho tem ícone, nome e uma descrição curta das páginas dentro. Só aparecem as categorias com páginas: System, Devices, Network & Internet, Personalization, Apps e Accounts.

#### Scenario: Abrir sem argumento
- **WHEN** o usuário roda `clover-settings` sem argumento
- **THEN** a janela mostra a página inicial com os seis ladrilhos, nessa ordem, da esquerda para a direita e de cima para baixo

#### Scenario: Clicar num ladrilho
- **WHEN** o usuário clica no ladrilho "Personalization"
- **THEN** abre a primeira subpágina da categoria (Background), com o painel da categoria à esquerda

#### Scenario: Mouse sobre um ladrilho
- **WHEN** o mouse passa sobre um ladrilho
- **THEN** o ladrilho ganha um contorno claro de 1 ponto, sem degradê, sombra ou animação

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

### Requirement: Painel da categoria
Dentro de uma categoria, o painel da esquerda SHALL mostrar, de cima para baixo: o botão voltar (←), o item "Home" com ícone de casa, o campo "Find a setting", o nome da categoria e as subpáginas com ícone. A subpágina aberta tem a marca vertical na cor de destaque à esquerda.

#### Scenario: Voltar à página inicial
- **WHEN** o usuário clica em "Home" no painel
- **THEN** a página inicial aparece de novo

#### Scenario: Marca da subpágina aberta
- **WHEN** a subpágina Sound está aberta
- **THEN** só a linha "Sound" tem a marca vertical na cor de destaque

### Requirement: Botão voltar
O botão voltar (←) SHALL levar à página vista antes da atual, até chegar à primeira página aberta nesta janela. Sem página anterior, ele aparece apagado e não faz nada.

#### Scenario: Voltar duas vezes
- **WHEN** o usuário vai de Home para Display, depois para Sound, e clica duas vezes no voltar
- **THEN** a janela mostra Display e depois Home

#### Scenario: Sem histórico
- **WHEN** a janela acabou de abrir
- **THEN** o botão voltar está apagado e clicar nele não muda a página

### Requirement: Busca "Find a setting"
A busca SHALL achar páginas pelo nome e por palavras-chave, sem diferenciar maiúsculas. Enquanto há texto, uma lista com até 8 resultados aparece logo abaixo do campo. Clicar num resultado, ou Enter com um resultado à vista, abre a página.

#### Scenario: Busca por palavra-chave
- **WHEN** o usuário digita "wallpaper" no campo
- **THEN** a lista mostra "Background"
- **AND** Enter abre a subpágina Background da categoria Personalization

#### Scenario: Busca sem resultado
- **WHEN** o usuário digita um texto que não casa com nenhuma página
- **THEN** a lista mostra "No results" e Enter não muda a página

#### Scenario: A mesma busca no painel
- **WHEN** o usuário usa o campo "Find a setting" do painel de uma categoria
- **THEN** a busca funciona igual à da página inicial

### Requirement: Arranjo das páginas
Cada página SHALL ter o título grande no alto e as opções agrupadas em seções com subtítulo. As páginas ligadas a outras terminam numa seção "Related settings" com links que abrem a página ligada.

#### Scenario: Link em Related settings
- **WHEN** o usuário está em Display e clica no link "Background" de "Related settings"
- **THEN** abre a subpágina Background da categoria Personalization

### Requirement: Ícones próprios
Todos os ícones do app (categorias, subpáginas, Home, voltar, busca) SHALL ser desenhados pelo próprio Clover, em traços na cor do texto ou de destaque. Nenhum ícone, fonte ou imagem da Microsoft é usado.

#### Scenario: Ícones nítidos em escala 2
- **WHEN** o app é desenhado com escala 2
- **THEN** os ícones são desenhados no tamanho em pixels da tela (traços nítidos), sem ampliar uma imagem pequena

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
