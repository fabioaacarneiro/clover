# PROPOSTA DO PROJETO E REGRAS FORTES PARA CONSTRUÇÃO DO WINDOW MANAGER

1. é um window manager que precisa ter dois modos, janelas float e tiling
2. o modo float deve originalmente ter o layout do windows 10
3. o modo tiling deve ter o comportamento do i3wm
4. o visual deve ser o mais pareciso com o windows 10 possível, janelas com cantos vivos, janelas pretas, botões de janela com mesmos ícones que o do windwos 10 para minimizar, maximizar e fevhar, o fechar com efeito hover e ele fica com fundo vermelho
5. menu inicial com windows 10
6. apps uteis para podermos gerenciar o sistema como:
    - gerenciador de arquivos
    - central de apps que usa o gerenciador de pacotes da distro
    - configurações onde configuramos wifi, bt, rede, aspectos visuais, teclado, mouse, monitores, resolução, papeis de parede, usuários, touchpad, applicaticos de sessão, processos que inicia com o sistema, etc
    - selecionar papel de parede deve ter as opção de esticar, ajustar, centralizar e poder escolhar um papel de parede para cada monitor, o mesmo para todos ou um só para os dois como panoramico
    - deve ter um panel como no windows 10 com botão iniciar, os programas devem ter so o ícone, minimizar clicando direto no icone no painel, ter áreaas configuraveis a esquerda, centro e direita com icon tray, icones de configurações como bt, wifi, rede, relogio que tem um calendário grande e funcional
7. o visual deve ser flat, sem degrade, vidro, transparencia, nada, tem que ser exatamente como no windows 10 quando removermos os efeitos visuais
8. tela de login proprio com gerenciamento de sessão
9. no modo tiling os mesmo atalhos do icewm e devem ser configuraveis em configurações de atalho do teclado
10. para cada etapa concluida, precisa adicionar no artquivo de completudo, se o arquivo Não exister, crie e audite ele
11. sub etapas vão ser necessárias, audite isso tbm
12. o projeto deve ser versinado desde cedo, cada mudança deve ser versionada e auditada mudanças e o que mais for necessário
13. esse arquivo e os demais na pasta agents, devem ser lidos e religos a cada etapa como regra maior
14. todos os aspectos do wm deve ser personalizavel atraves de um arquivo de configuração em ~/.config/clover/config.lua (vamos usar lua)
15. tudo deve ser inivialmente em ingles no clover, somente vamos portar outras linguagens no futuro
16. precisa ter um emulador de terminal muito leve e com todos recussos necessários para podermos programar com nvim, nerdfont, e precisa ser configuravel em lua com o arquivo: ~/.config/clover/terminal.lua
17. os testes devem ser em uma janela oculta para não atrapalhar o uso do computador
18. (regra forte) a escrita do código tem que se clara e legível para iniciantes em rust de modo que o ambiente não seja complexo de ser expandível, atualizável e mantido com facilidade e sem complexidade exagerada