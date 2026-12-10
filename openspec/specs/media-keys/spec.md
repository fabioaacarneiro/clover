# media-keys Specification

## Purpose

Define o que fazem as teclas de volume, microfone, mídia e brilho do teclado e como o Clover mostra a mudança de volume e de brilho num aviso na tela (OSD) plano, no estilo do Windows 10 sem efeitos.

## Requirements

### Requirement: Ações de volume, mídia e brilho
Os atalhos do `config.lua` SHALL aceitar estas ações, nos dois modos (float e tiling):
- volume: `volume up` (+2%), `volume down` (−2%) e `volume mute` (liga e desliga o mudo);
- microfone: `mic mute`, que liga e desliga o mudo da entrada de som padrão;
- mídia: `media play_pause`, `media pause`, `media next`, `media prev` e `media stop`, enviadas ao player ativo;
- brilho: `brightness up` (+10%) e `brightness down` (−10%).

O volume fica entre 0% e 100%; o brilho, entre 1% e 100%.

#### Scenario: Aumentar o volume
- **WHEN** o volume está em 50% e a ação `volume up` roda
- **THEN** o volume vai para 52%

#### Scenario: Brilho nunca apaga a tela
- **WHEN** o brilho está em 5% e a ação `brightness down` roda
- **THEN** o brilho vai para 1%, não para 0%

#### Scenario: Subir o volume tira o mudo
- **WHEN** o som está mudo e a ação `volume up` roda
- **THEN** o mudo é desligado e o volume sobe 2%

### Requirement: Atalhos padrão das teclas
Os atalhos padrão SHALL ligar cada tecla XF86 de volume, microfone, mídia e brilho à ação correspondente, nos dois modos (float e tiling) e sem modificador. O usuário pode trocar ou tirar esses atalhos no `config.lua` e na página Keyboard shortcuts, como os outros.

#### Scenario: Tabela dos padrões
- **WHEN** o `config.lua` não muda nenhum desses atalhos
- **THEN** as teclas ficam ligadas assim: `XF86AudioRaiseVolume` → `volume up`, `XF86AudioLowerVolume` → `volume down`, `XF86AudioMute` → `volume mute`, `XF86AudioMicMute` → `mic mute`, `XF86AudioPlay` → `media play_pause`, `XF86AudioPause` → `media pause`, `XF86AudioNext` → `media next`, `XF86AudioPrev` → `media prev`, `XF86AudioStop` → `media stop`, `XF86MonBrightnessUp` → `brightness up` e `XF86MonBrightnessDown` → `brightness down`

#### Scenario: Tecla de volume
- **WHEN** o usuário aperta `XF86AudioRaiseVolume` com uma janela em foco
- **THEN** o volume sobe e a janela não recebe a tecla

#### Scenario: Atalho trocado pelo usuário
- **WHEN** o `config.lua` liga `XF86AudioRaiseVolume` a `exec mytool`
- **THEN** a tecla roda `mytool` e o volume não muda

### Requirement: Segurar a tecla repete
Segurar uma tecla ligada a `volume up`, `volume down`, `brightness up` ou `brightness down` SHALL repetir a ação. A primeira repetição vem depois de `input.keyboard.repeat_delay`; as seguintes, na velocidade de `input.keyboard.repeat_rate`. Soltar a tecla para a repetição. As outras ações (mudo, mídia) não repetem.

#### Scenario: Segurar o volume
- **WHEN** o usuário segura `XF86AudioLowerVolume` por 2 s com `repeat_delay` 600 e `repeat_rate` 25
- **THEN** o volume desce várias vezes, uma a cada 40 ms depois dos primeiros 600 ms, e para ao soltar

### Requirement: Teclas com a tela bloqueada
As ações de volume, microfone, mídia e brilho SHALL funcionar com a tela bloqueada e na tela de login. Os outros atalhos continuam desligados nesses casos, e a tecla não chega ao campo da senha.

#### Scenario: Volume na tela bloqueada
- **WHEN** a tela está bloqueada e o usuário aperta `XF86AudioMute`
- **THEN** o som fica mudo e o campo da senha não muda

### Requirement: Sem o serviço do sistema
Quando o sistema não tem como fazer a ação, a tecla SHALL ser consumida sem efeito, sem aviso de erro na tela e sem OSD:
- sem luz de fundo controlável ou sem o `brightnessctl`, nada de brilho;
- sem o `playerctl` ou sem player tocando, nada de mídia;
- sem o `wpctl`, nada de volume.

O Clover escreve uma linha no log uma vez por sessão.

#### Scenario: Desktop sem luz de fundo
- **WHEN** o computador não tem nada em `/sys/class/backlight` e o usuário aperta `XF86MonBrightnessUp`
- **THEN** nada acontece na tela e o app em foco não recebe a tecla

### Requirement: Aviso na tela (OSD)
Depois de uma ação de volume ou de brilho que mudou algo, o Clover SHALL mostrar o aviso no monitor do ponteiro, no canto de cima à esquerda da área de trabalho:
- um retângulo da cor dos menus, sem borda, sombra ou transparência;
- em cima, o valor em números;
- no meio, a barra vertical com a parte cheia na cor de destaque;
- embaixo, o ícone: alto-falante (com as ondas ou mudo) para o volume, sol para o brilho.

#### Scenario: OSD do volume
- **WHEN** o usuário aperta `XF86AudioRaiseVolume` e o volume vai para 52%
- **THEN** aparece o aviso com "52", a barra cheia até 52% e o ícone do alto-falante

#### Scenario: OSD do mudo
- **WHEN** o usuário aperta `XF86AudioMute` e o som fica mudo
- **THEN** o aviso mostra o ícone do alto-falante mudo, e o número e a barra mostram o volume guardado

#### Scenario: OSD do brilho
- **WHEN** o usuário aperta `XF86MonBrightnessUp` e o brilho vai para 60%
- **THEN** o aviso mostra "60", a barra cheia até 60% e o ícone do sol

### Requirement: Tempo e troca do OSD
O aviso SHALL sumir de uma vez, sem animação, 2 s depois da última mudança. Uma nova mudança durante esse tempo atualiza o aviso e recomeça os 2 s. Só existe um aviso por vez: uma mudança de brilho com o aviso do volume aberto troca o conteúdo. O aviso fica por cima das janelas e do painel e não recebe cliques; o clique passa para o que está embaixo.

#### Scenario: Some depois de 2 s
- **WHEN** o usuário aperta uma tecla de volume e não mexe em mais nada
- **THEN** o aviso aparece e some 2 s depois

#### Scenario: Volume depois do brilho
- **WHEN** o aviso do brilho está à vista e o usuário aperta uma tecla de volume
- **THEN** o mesmo aviso passa a mostrar o volume, e os 2 s recomeçam

### Requirement: Volume do painel em sincronia
Uma mudança feita pelas teclas SHALL aparecer no ícone de volume do painel e no painel de volume, se ele estiver aberto, na próxima vez que a tela for desenhada, sem esperar a leitura de 5 s do estado do sistema.

#### Scenario: Painel de volume aberto
- **WHEN** o painel de volume está aberto em 40% e o usuário aperta `XF86AudioRaiseVolume`
- **THEN** o controle do painel passa para 42%
