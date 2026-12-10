# clipboard Specification

## Purpose

Define a seleção do botão do meio entre os apps no Clover: o texto selecionado fica disponível para colar com o botão do meio, separado da área de transferência comum (Ctrl+C / Ctrl+V).

## Requirements

### Requirement: Seleção do botão do meio entre os apps
O Clover SHALL oferecer o protocolo `zwp_primary_selection_device_manager_v1`. O app com o foco do teclado pode publicar a seleção; o app que recebe o foco é avisado da seleção atual e pode lê-la.

#### Scenario: Colar no editor
- **WHEN** o usuário seleciona um texto no Firefox, passa o foco para um editor Wayland e clica com o botão do meio
- **THEN** o editor cola o texto selecionado no Firefox

#### Scenario: Separada da área de transferência
- **WHEN** o usuário copia "A" com Ctrl+C e depois seleciona "B" com o mouse
- **THEN** Ctrl+V cola "A" e o botão do meio cola "B"

### Requirement: Seleção quando o app fecha
Quando o app que publicou a seleção fecha, a seleção SHALL ficar vazia. O Clover não guarda uma cópia do texto: colar com o botão do meio depois disso não cola nada.

#### Scenario: Fechar o app dono
- **WHEN** o usuário seleciona um texto num app e fecha esse app
- **THEN** o clique do meio em outro app não cola nada

### Requirement: Apps do Clover
O terminal do Clover e os campos de texto do `clover-ui` SHALL publicar como seleção do botão do meio o texto selecionado com o mouse ou com Shift+setas. Eles também SHALL colar a seleção atual no lugar do clique com o botão do meio. No terminal, a colagem respeita o "bracketed paste", como o Ctrl+Shift+V.

#### Scenario: Do terminal para o terminal
- **WHEN** o usuário seleciona um texto no `clover-terminal` e clica com o botão do meio em outro `clover-terminal`
- **THEN** o texto é colado no segundo terminal

#### Scenario: Campo de texto das Configurações
- **WHEN** o usuário seleciona "Mod+Return" num campo da página Keyboard shortcuts e clica com o botão do meio no campo "Find a setting"
- **THEN** o campo de busca recebe "Mod+Return" na posição do clique

### Requirement: Desligar a seleção do botão do meio
O `config.lua` SHALL aceitar `general.primary_selection` (padrão `true`). Com `false`:
- os apps do Clover param de publicar e de colar pelo botão do meio em até 1 s (eles relêem a configuração);
- o protocolo deixa de ser oferecido aos outros apps a partir do próximo início do Clover.

#### Scenario: Desligada
- **WHEN** `general.primary_selection` é `false` e o usuário clica com o botão do meio num campo de texto do Clover
- **THEN** nada é colado
