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
Cada página do app SHALL pertencer a exatamente uma categoria, na ordem: System (Display, Sound, Multitasking, About); Devices (Bluetooth & other devices, Mouse & touchpad, Keyboard, Keyboard shortcuts); Network & Internet (Status, Wi-Fi); Personalization (Background, Colors, Taskbar, Fonts); Apps (Startup); Accounts (Family & other users).

#### Scenario: Página Multitasking
- **WHEN** o usuário abre a categoria System e clica em "Multitasking"
- **THEN** aparecem as opções que antes ficavam na página "Windows" (comportamento das janelas e do tiling), sem perder nenhuma

#### Scenario: Personalization sem abas
- **WHEN** o usuário está na categoria Personalization
- **THEN** Background, Colors, Taskbar e Fonts aparecem como subpáginas no painel da esquerda, e não como abas dentro da página

#### Scenario: Network dividida
- **WHEN** o usuário abre Network & Internet
- **THEN** a subpágina Status mostra a conexão atual, e a subpágina Wi-Fi mostra o interruptor do Wi-Fi e a lista de redes com Connect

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
`clover-settings <página>` SHALL abrir a página com aquele nome. Os nomes antigos continuam: `display`, `sound`, `network` (Status), `bluetooth`, `personalization` (Background), `windows` (Multitasking), `mouse`, `keyboard`, `shortcuts`, `startup`, `users`, `about`. Valem também os novos: `home`, `wifi`, `background`, `colors`, `taskbar`, `fonts`, `multitasking`. Um nome desconhecido abre a página inicial.

#### Scenario: Nome antigo de página
- **WHEN** o painel roda `clover-settings network`
- **THEN** abre a subpágina Status da categoria Network & Internet

#### Scenario: Nome desconhecido
- **WHEN** o usuário roda `clover-settings xyz`
- **THEN** abre a página inicial
