# desktop Specification

## Purpose

Define a área de trabalho ativa do Clover (`clover-desktop`): os ícones da pasta Desktop sobre o papel de parede, com seleção, abrir, arrastar, renomear, apagar, área de transferência e os menus do botão direito, no modelo do Windows 10 sem efeitos visuais.

## Requirements

### Requirement: Uma área de trabalho por monitor
Com `desktop.icons = true` (o padrão), o clover SHALL iniciar um `clover-desktop` para cada monitor, numa superfície da camada `background` do `wlr-layer-shell` que cobre o monitor todo. O papel de parede do compositor aparece onde o app não desenha. Ao remover um monitor, o `clover-desktop` dele termina; ao ligar um monitor, um novo começa. Se o processo cair, o clover o reinicia, no máximo uma vez a cada 5 segundos.

#### Scenario: Iniciar com dois monitores
- **WHEN** o clover inicia com dois monitores e `desktop.icons = true`
- **THEN** rodam dois `clover-desktop`, um com `--output` de cada monitor, e o do primeiro monitor com `--primary`

#### Scenario: Desligado na configuração
- **WHEN** o `config.lua` tem `desktop = { icons = false }`
- **THEN** nenhum `clover-desktop` é iniciado e a área de trabalho é só o papel de parede, como antes

### Requirement: Ícones da pasta Desktop
O `clover-desktop` do monitor principal SHALL mostrar um ícone para cada arquivo e pasta da pasta Desktop do usuário (`XDG_DESKTOP_DIR`, com `~/Desktop` como reserva; criada se não existir) e, com `desktop.show_trash = true` (o padrão), o ícone **Trash** primeiro. Os arquivos escondidos (nome começando com ".") não aparecem. Cada ícone mostra a imagem do tema de ícones (D20) ou a miniatura de uma imagem, e o nome embaixo, em até 2 linhas, com "..." no fim do que não couber.

#### Scenario: Pasta com arquivos
- **WHEN** a pasta Desktop tem a pasta "Projects" e o arquivo "notes.txt"
- **THEN** a área de trabalho mostra Trash, Projects e notes.txt, de cima para baixo na primeira coluna

#### Scenario: Atalho de app
- **WHEN** a pasta Desktop tem um arquivo `.desktop` de um app
- **THEN** o ícone mostra o ícone e o nome (`Name`) do app, e não o nome do arquivo

#### Scenario: Arquivo criado por outro programa
- **WHEN** outro programa cria um arquivo na pasta Desktop
- **THEN** o ícone aparece, em até 2 segundos, na primeira célula livre

### Requirement: Grade e tamanho dos ícones
Os ícones SHALL ficar numa grade que enche de cima para baixo e da esquerda para a direita, a partir do canto de cima à esquerda da área livre do monitor (fora do painel). O tamanho vem de `desktop.icon_size`: `large` (ícone de 96, célula de 120×140), `medium` (48, célula de 76×100, o padrão) ou `small` (32, célula de 76×70).

#### Scenario: Trocar o tamanho
- **WHEN** o usuário escolhe View > Large icons no menu do botão direito
- **THEN** os ícones passam a ter 96 pontos, e `desktop.icon_size = "large"` é gravado no `settings.lua`

### Requirement: Seleção
O app SHALL selecionar os ícones assim:
- clique num ícone seleciona só ele;
- Ctrl+clique soma ou tira um ícone;
- Shift+clique seleciona o intervalo na ordem da grade;
- Ctrl+A seleciona tudo;
- um clique no vazio limpa a seleção.

O ícone selecionado ganha o fundo sólido da cor de seleção do tema atrás do ícone e do nome; o que tem o foco do teclado ganha também um contorno pontilhado.

#### Scenario: Retângulo de seleção
- **WHEN** o usuário arrasta do vazio até cobrir dois ícones
- **THEN** aparece o contorno do retângulo enquanto arrasta, e os dois ícones ficam selecionados ao soltar

#### Scenario: Clique no vazio
- **WHEN** há ícones selecionados e o usuário clica no vazio
- **THEN** nenhum ícone fica selecionado

### Requirement: Retângulo de seleção
Arrastar a partir do vazio SHALL desenhar o retângulo de seleção: um contorno de 1 ponto na cor de destaque, sem preenchimento transparente (D7). Ao soltar, ficam selecionados os ícones que o retângulo toca, somados à seleção anterior se Ctrl estiver apertado.

#### Scenario: Retângulo com Ctrl
- **WHEN** um ícone está selecionado e o usuário arrasta o retângulo sobre outros dois com Ctrl apertado
- **THEN** os três ficam selecionados

### Requirement: Abrir
Um duplo clique ou Enter SHALL abrir o que está selecionado: uma pasta abre no `clover-files`; um arquivo, no app padrão do tipo dele (a mesma escolha do `clover-files`); um `.desktop` roda o app; o Trash abre a lixeira no `clover-files`.

#### Scenario: Abrir uma pasta
- **WHEN** o usuário dá duplo clique na pasta "Projects"
- **THEN** abre o `clover-files` na pasta `~/Desktop/Projects`

### Requirement: Arrastar para organizar
Arrastar um ou mais ícones selecionados SHALL movê-los na área de trabalho. Com `desktop.align_to_grid = true` (o padrão), cada ícone vai para a célula livre mais perto de onde foi solto; com `false`, fica no ponto exato. A posição é guardada no arquivo `desktop-icons.txt`, ao lado do `config.lua`, e vale na próxima vez. Com `desktop.auto_arrange = true`, não há posições livres: os ícones voltam à ordem de `desktop.sort_by`.

#### Scenario: Mudar um ícone de lugar
- **WHEN** o usuário arrasta "notes.txt" para a terceira coluna e solta
- **THEN** o ícone fica na célula mais perto do ponto solto e continua lá depois de reiniciar o `clover-desktop`

#### Scenario: Soltar sobre uma pasta
- **WHEN** o usuário arrasta "notes.txt" e solta sobre o ícone da pasta "Projects"
- **THEN** o arquivo é movido para `~/Desktop/Projects` e o ícone some da área de trabalho

#### Scenario: Soltar sobre o Trash
- **WHEN** o usuário solta um ícone sobre o Trash
- **THEN** o arquivo vai para a lixeira

#### Scenario: Arrastar para o gerenciador de arquivos
- **WHEN** o usuário arrasta um ícone da área de trabalho para uma pasta aberta no `clover-files`
- **THEN** o arquivo é movido para essa pasta, como no arrastar entre janelas do `clover-files`

### Requirement: Renomear, apagar e desfazer
F2 (ou "Rename" no menu) SHALL abrir um campo de texto no lugar do nome, com o nome selecionado sem a extensão. Enter confirma, Esc cancela. Um nome que já existe mostra o aviso "There is already a file with the same name in this location" e mantém o campo aberto. Delete manda a seleção para a lixeira, e Shift+Delete apaga de vez depois de uma caixa de confirmação. Ctrl+Z desfaz a última operação (renomear, mover, mandar para a lixeira, colar), com o mesmo desfazer do `clover-files`.

#### Scenario: Renomear
- **WHEN** o usuário seleciona "notes.txt", aperta F2, digita "todo" e Enter
- **THEN** o arquivo passa a se chamar "todo.txt"

#### Scenario: Desfazer a lixeira
- **WHEN** o usuário manda "todo.txt" para a lixeira e aperta Ctrl+Z
- **THEN** o arquivo volta para a pasta Desktop

### Requirement: Área de transferência
Ctrl+C e Ctrl+X SHALL pôr os arquivos selecionados na área de transferência no mesmo formato do `clover-files` (`x-special/gnome-copied-files` e `text/uri-list`), e Ctrl+V cola na pasta Desktop: copia, ou move se foi recortado. O ícone recortado fica apagado (cor mais escura) até colar.

#### Scenario: Copiar do gerenciador e colar na área de trabalho
- **WHEN** o usuário copia um arquivo no `clover-files` e aperta Ctrl+V na área de trabalho
- **THEN** uma cópia do arquivo aparece na pasta Desktop e o ícone dela aparece na próxima célula livre

### Requirement: Menu do botão direito no vazio
O clique direito no vazio SHALL abrir o menu da área de trabalho, desenhado dentro do app, com: **View** e **Sort by** (submenus), **Refresh**, um separador, **Paste** e **Undo** (apagados quando não há o que fazer), um separador, **New** (Folder, Text Document), um separador, **Display settings** (abre `clover-settings display`) e **Personalize** (abre `clover-settings background`).

#### Scenario: Nova pasta
- **WHEN** o usuário escolhe New > Folder
- **THEN** é criada a pasta "New folder" (ou "New folder (2)" se já houver) na pasta Desktop, e o ícone dela já aparece com o campo de renomear aberto

#### Scenario: Esconder os ícones
- **WHEN** o usuário desmarca View > Show desktop icons
- **THEN** os ícones somem (o menu do botão direito continua funcionando), e a escolha é gravada em `desktop.show_icons` no `settings.lua`

#### Scenario: Ordenar por nome
- **WHEN** o usuário escolhe Sort by > Name
- **THEN** os ícones são postos de novo na grade em ordem de nome (pastas primeiro, o Trash sempre o primeiro), e as posições guardadas são esquecidas

### Requirement: Submenus View e Sort by
O submenu **View** SHALL ter Large icons, Medium icons e Small icons (o atual marcado com um ponto), um separador, Auto arrange icons e Align icons to grid (com marca quando ligados), um separador e Show desktop icons. O submenu **Sort by** SHALL ter Name, Size, Item type e Date modified.

#### Scenario: Marcas do View
- **WHEN** o usuário abre View com os ícones médios e "Align icons to grid" ligado
- **THEN** "Medium icons" tem o ponto e "Align icons to grid" tem a marca

### Requirement: Menu do botão direito num ícone
O clique direito num ícone SHALL selecioná-lo (se não estava) e abrir o menu: **Open**, **Open with...**, um separador, **Cut**, **Copy**, um separador, **Delete**, **Rename**, um separador, **Properties**. "Open with..." abre a escolha de programa do `clover-files`, e "Properties" abre `clover-files --properties <caminho>`. No Trash, o menu é **Open** e **Empty Trash**.

#### Scenario: Propriedades
- **WHEN** o usuário escolhe Properties no menu de "notes.txt"
- **THEN** abre a janela de propriedades do `clover-files` para `~/Desktop/notes.txt`

#### Scenario: Esvaziar a lixeira
- **WHEN** o usuário escolhe Empty Trash no menu do Trash e confirma
- **THEN** a lixeira fica vazia e o ícone do Trash passa para o de lixeira vazia

### Requirement: Configuração
O `config.lua` SHALL aceitar a seção `desktop` com `icons` (booleano, padrão `true`: inicia ou não o app), `show_icons` (padrão `true`), `icon_size` (`large`, `medium` ou `small`, padrão `medium`), `auto_arrange` (padrão `false`), `align_to_grid` (padrão `true`), `sort_by` (`name`, `size`, `type` ou `modified`, padrão `name`) e `show_trash` (padrão `true`). O que o usuário fixou no `config.lua` vence o `settings.lua` (D15), e o menu View mostra essas opções apagadas.

#### Scenario: Opção fixada no config.lua
- **WHEN** o `config.lua` tem `desktop = { icon_size = "small" }`
- **THEN** os ícones aparecem pequenos e as opções de tamanho do menu View ficam apagadas
