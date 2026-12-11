# screenshot-tool Specification

## Purpose

Define as teclas de print do Windows 10 no Clover (PrtSc, Win+PrtSc, Alt+PrtSc e Win+Shift+S) e o recorte de tela: o que cada uma captura, para onde vai a imagem (área de transferência ou arquivo) e como o usuário escolhe a área.

## Requirements

### Requirement: Teclas de print
O Clover SHALL ter estas ações de teclado, com estes atalhos padrão no `config.lua`, que o usuário pode trocar:
- `Print` → `screenshot screen`: todos os monitores vão para a área de transferência;
- `Super+Print` → `screenshot save`: todos os monitores são salvos num arquivo;
- `Alt+Print` → `screenshot window`: a janela ativa vai para a área de transferência;
- `Super+Shift+S` → `screenshot snip`: abre o recorte de tela.

#### Scenario: PrtSc
- **WHEN** o usuário aperta Print e depois Ctrl+V num editor de imagens
- **THEN** o editor cola a imagem da tela inteira, sem o cursor

#### Scenario: Alt+PrtSc
- **WHEN** o usuário aperta Alt+Print com uma janela ativa
- **THEN** a área de transferência recebe só a imagem dessa janela, com a moldura

#### Scenario: Atalho trocado
- **WHEN** o `config.lua` liga `Ctrl+Print` à ação `screenshot snip`
- **THEN** Ctrl+Print abre o recorte de tela

### Requirement: Imagem de todos os monitores
As imagens das teclas de print não SHALL mostrar o cursor. Com mais de um monitor, "todos os monitores" SHALL ser uma imagem só, com os monitores nas posições do arranjo.

#### Scenario: Dois monitores
- **WHEN** há dois monitores de 1920×1080 lado a lado e o usuário aperta Print
- **THEN** a área de transferência recebe uma imagem de 3840×1080

### Requirement: Salvar em Screenshots
A ação `screenshot save` SHALL gravar um PNG em `~/Pictures/Screenshots`, criando a pasta se precisar. O nome SHALL ser `Screenshot (N).png`, com N o menor número a partir de 1 que ainda não existe na pasta. Como no Windows 10, a tela SHALL escurecer por um instante para mostrar que a captura aconteceu; o escurecer é um quadro só, sem animação.

#### Scenario: Primeiro print
- **WHEN** a pasta `~/Pictures/Screenshots` não existe e o usuário aperta Super+Print
- **THEN** a pasta é criada com o arquivo `Screenshot (1).png`

#### Scenario: Prints seguintes
- **WHEN** a pasta já tem `Screenshot (1).png` e `Screenshot (2).png`
- **THEN** o próximo Super+Print grava `Screenshot (3).png`

### Requirement: Imagem na área de transferência
Quando o Clover copia uma imagem, ele SHALL tomar a área de transferência e oferecer o tipo `image/png`. A imagem SHALL continuar lá até outro app ou o Clover copiar outra coisa.

#### Scenario: Colar num app
- **WHEN** o usuário aperta Print e roda `wl-paste --list-types`
- **THEN** a lista mostra `image/png`, e `wl-paste` entrega um PNG válido do tamanho da tela

#### Scenario: Copiar outra coisa
- **WHEN** depois do print o usuário copia um texto no terminal
- **THEN** a área de transferência passa a ter o texto

### Requirement: Abrir o recorte de tela
A ação `screenshot snip` SHALL congelar a imagem de todos os monitores e mostrá-la escurecida, com o cursor em cruz. O escurecer SHALL ser uma versão mais escura da própria imagem, sem transparência. No alto do monitor principal SHALL aparecer uma barra plana com os modos Rectangular snip (o padrão), Window snip e Fullscreen snip, e um botão para fechar.

#### Scenario: Tela congelada
- **WHEN** um vídeo está tocando e o usuário aperta Super+Shift+S
- **THEN** a tela mostra o quadro daquele instante escurecido, com a barra de modos no alto

### Requirement: Modos do recorte
O recorte SHALL funcionar assim em cada modo:
- **Rectangular snip**: arrastar com o botão esquerdo escolhe um retângulo, que aparece com as cores normais, e soltar o botão termina o recorte;
- **Window snip**: a janela sob o mouse aparece com as cores normais, e um clique a escolhe;
- **Fullscreen snip**: um clique num monitor escolhe esse monitor.

#### Scenario: Recortar um retângulo
- **WHEN** o usuário aperta Super+Shift+S e arrasta de 100,100 até 300,250
- **THEN** a área de transferência recebe uma imagem de 200×150 com aquele pedaço da tela, como estava quando o recorte abriu

#### Scenario: Recortar uma janela
- **WHEN** o usuário escolhe Window snip e clica numa janela
- **THEN** a área de transferência recebe a imagem dessa janela

#### Scenario: Clique sem arrastar
- **WHEN** no modo Rectangular snip o usuário só clica, sem arrastar
- **THEN** nada é copiado e o recorte continua aberto

### Requirement: Cancelar o recorte
Esc ou o botão de fechar SHALL cancelar o recorte sem mexer na área de transferência. Enquanto o recorte está aberto, as teclas e os cliques SHALL ir só para ele, sem chegar aos apps.

#### Scenario: Cancelar
- **WHEN** o usuário aperta Super+Shift+S e depois Esc
- **THEN** a tela volta ao normal e a área de transferência continua como estava

#### Scenario: Teclas não vazam
- **WHEN** o recorte está aberto e o usuário digita letras
- **THEN** a janela que tinha o foco não recebe nenhuma tecla

### Requirement: Aviso depois do recorte
Depois de um recorte, o Clover SHALL mostrar a notificação "Snip copied to clipboard", com a miniatura da imagem, e guardá-la na Central de Ações. Um clique na notificação SHALL salvar a imagem em `~/Pictures/Screenshots`, com o mesmo esquema de nomes do `screenshot save`, e abri-la no programa padrão de imagens.

#### Scenario: Abrir o recorte
- **WHEN** o usuário faz um recorte e clica no aviso
- **THEN** o arquivo `Screenshot (N).png` aparece em `~/Pictures/Screenshots` e abre no visualizador de imagens padrão
