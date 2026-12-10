# window-activation Specification

## Purpose

Define quando um app pode trazer uma janela para a frente pelo protocolo `xdg-activation` e o que o Clover faz com os pedidos sem permissão: em vez de roubar o foco, o botão da janela no painel chama a atenção, como no Windows 10.

## Requirements

### Requirement: Protocolo de ativação
O Clover SHALL oferecer o protocolo `xdg_activation_v1`. Um app pode pedir um código (token) e depois pedir a ativação de uma superfície com esse código. O código vale uma vez e expira 10 s depois de criado.

#### Scenario: Código usado duas vezes
- **WHEN** um app ativa uma janela com um código e tenta ativar outra com o mesmo código
- **THEN** o segundo pedido é tratado como sem permissão

### Requirement: Pedido válido traz a janela
Um pedido de ativação SHALL ser válido quando o código ainda não expirou e cumpre uma destas condições:
- foi criado pelo Clover para um programa que ele abriu;
- foi criado por um app que tinha o foco do teclado, informando o número (serial) de um clique ou tecla recente desse app.

Com pedido válido, o Clover restaura a janela se estiver minimizada, troca para a área de trabalho dela, põe a janela na frente e dá o foco.

#### Scenario: Link aberto no navegador que já está aberto
- **WHEN** o usuário clica num link no terminal e o navegador, minimizado em outra área de trabalho, pede a ativação com o código que o terminal criou
- **THEN** o Clover troca para a área de trabalho do navegador, restaura a janela e dá o foco a ela

#### Scenario: Modo tiling
- **WHEN** o modo é tiling e chega um pedido válido para uma janela de outra área de trabalho
- **THEN** o Clover troca para aquela área de trabalho e dá o foco à janela no lugar dela na árvore

### Requirement: Pedido sem permissão chama a atenção
Um pedido de ativação sem permissão SHALL deixar o foco e as janelas como estão e marcar a janela como "pedindo atenção". Isso vale para código vencido, código já usado, código de quem não tinha o foco ou pedido sem serial. Na seleção do Alt+Tab, a janela marcada aparece como as outras.

#### Scenario: App em segundo plano pede o foco
- **WHEN** um app sem foco pede a ativação da própria janela com um código criado sem serial
- **THEN** o foco continua na janela atual e a janela do app fica marcada como pedindo atenção

### Requirement: Botão do painel pedindo atenção
O botão no painel de uma janela que pede atenção SHALL ter o fundo inteiro na cor `theme.colors.attention`, um laranja (padrão `#CA5010`). Fica fixo, sem piscar (D7). A marca sai quando a janela recebe o foco por qualquer caminho: clique no botão, Alt+Tab, clique na janela ou um pedido válido.

#### Scenario: Marca sai com o foco
- **WHEN** o botão de uma janela está laranja e o usuário clica nele
- **THEN** a janela vem para a frente com o foco e o botão volta à cor normal

### Requirement: Código nos programas abertos pelo Clover
Todo programa aberto pelo Clover SHALL receber um código novo na variável de ambiente `XDG_ACTIVATION_TOKEN`. Isso vale para o menu Iniciar, o painel, os atalhos `exec`, as notificações, a área de trabalho e o `autostart`. Um programa de instância única que só repassa o pedido ao processo já aberto pode usar o código para trazer a janela existente.

#### Scenario: Abrir de novo um app de instância única
- **WHEN** um app de instância única já está aberto atrás de outras janelas, o usuário o abre de novo pelo menu Iniciar e o novo processo só pede ao antigo que ative a janela, repassando o código
- **THEN** a janela que já existia vem para a frente com o foco
