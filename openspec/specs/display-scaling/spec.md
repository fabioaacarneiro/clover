# display-scaling Specification

## Purpose

Define como o Clover informa a escala fracionária de cada monitor (125%, 150%, 175%) aos apps, para que eles desenhem no tamanho exato dos pixels da tela, sem imagem borrada, e como os apps do próprio Clover usam isso.

## Requirements

### Requirement: Escala preferida para os apps
O Clover SHALL oferecer o protocolo `wp_fractional_scale_manager_v1`. Para cada superfície com um objeto de escala, ele envia a escala preferida, que é a escala do monitor que mostra a maior parte da superfície. Quando a superfície muda de monitor ou a escala muda nas Configurações, ele envia o valor novo. Valores fora de 1/120 são arredondados.

#### Scenario: Monitor em 125%
- **WHEN** um app que usa o protocolo abre uma janela num monitor em 125%
- **THEN** o app recebe a escala preferida 150/120 (1,25)

#### Scenario: Janela arrastada para outro monitor
- **WHEN** a janela sai de um monitor em 100% e passa toda para um monitor em 150%
- **THEN** o app recebe a escala preferida 180/120 (1,5)

### Requirement: Apps sem o protocolo
Os apps que não usam o protocolo SHALL continuar como hoje: recebem a escala inteira arredondada para cima e o Clover reduz a imagem.

#### Scenario: App antigo em 125%
- **WHEN** um app sem o protocolo abre num monitor em 125%
- **THEN** ele recebe a escala inteira 2 e aparece no tamanho certo, só um pouco menos nítido

### Requirement: Apps do Clover nítidos em escala fracionária
Os apps feitos com o `clover-ui` SHALL desenhar no tamanho físico exato quando o protocolo está disponível. São as Configurações, os Arquivos, o terminal, a central de apps, a área de trabalho e as janelas do polkit. O tamanho físico é o tamanho lógico vezes a escala preferida, arredondado. Texto e linhas de 1 px caem em pixels inteiros. Sem o protocolo, eles usam a escala inteira como hoje.

#### Scenario: Configurações em 125%
- **WHEN** as Configurações abrem com 800×600 lógicos num monitor em 125%
- **THEN** a imagem da janela tem 1000×750 pixels e aparece sem redução nem ampliação

#### Scenario: Troca de escala com o app aberto
- **WHEN** o usuário muda a escala do monitor de 125% para 150% com os Arquivos abertos
- **THEN** a janela dos Arquivos é redesenhada para a nova escala, mantendo o mesmo tamanho lógico

### Requirement: Peças do Clover na escala do monitor
O painel, o menu Iniciar, as molduras, os menus, os avisos e o OSD SHALL ser desenhados pelo compositor direto na escala fracionária do monitor. As linhas de 1 px dessas peças ocupam pixels inteiros, sem meia linha borrada.

#### Scenario: Borda da janela em 125%
- **WHEN** o monitor está em 125%
- **THEN** a borda de 1 px da janela em float ocupa uma linha inteira de pixels da tela, sem duas linhas meio acesas
