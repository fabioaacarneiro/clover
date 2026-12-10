# Spec Delta

## MODIFIED Requirements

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
