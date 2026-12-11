# Anotações do agente

Lições aprendidas e armadilhas. Ler antes de mexer numa área (regra 13).

## Geral
- O `CONTEXT.md` é a regra maior; `DECISIONS.md` registra os esclarecimentos (ex.: D3,
  "icewm" na regra 9 é i3wm).
- Testes nunca tocam a configuração real (`~/.config/clover`): use `CLOVER_CONFIG=/caminho`.

## Smithay 0.7
- `Fourcc::Abgr8888` = bytes R, G, B, A na memória (little-endian) — é o formato do
  `tiny_skia::Pixmap` (RGBA pré-multiplicado). Use esse ao criar `MemoryRenderBuffer`.
- O backend winit usa `Transform::Flipped180` na saída.

## clover-draw
- `cosmic-text` 0.19 já corta com "…" (`Ellipsize::End(EllipsizeHeightLimit::Lines(1))`);
  o `draw` dele não respeita a largura por si: o `Text::draw` também corta os pixels.
- `tiny-skia` pré-multiplica; para comparar cores nos testes use `clover_draw::pixel`
  (desfaz a pré-multiplicação).
- `MemoryRenderBufferRenderElement::from_buffer` com `size` e **sem `src`** usa o tamanho
  lógico como recorte do buffer: com um buffer desenhado em pixels físicos (escala > 1)
  só o canto superior esquerdo aparece. Passe sempre `src` = buffer inteiro em pixels.
- Para conferir o visual sem capturar a tela do usuário: `CLOVER_DEBUG_CTL=1` e
  `echo "shot /caminho.png" > $XDG_RUNTIME_DIR/clover-ctl-<socket>` (ver `debug.rs`).

## Testes e processos
- Regra 17: testes só no `--headless`. Cenários em `tests/ui/*.scn`; capturas mantidas
  com `CLOVER_UI_KEEP=1` em `target/ui-test/<cenário>/`.
- Não testar com apps de terceiros como o Konsole: ele pode reaproveitar uma instância
  já aberta (D-Bus) e abrir a janela na tela do usuário. Use `clover-testclient`.
- `pkill -f "[t]arget/debug/clover"` mata o próprio bash se a mesma linha de comando
  contiver `target/debug/clover` mais adiante. Use `pkill -x clover`.
- No `--winit`, o desktop por baixo não manda "redesenhar" com a janela escondida; por
  isso a captura (`shot`) desenha na hora em vez de esperar o evento.
- Mover janela maximizada: só restaura depois de arrastar de verdade (4 px); senão o
  duplo clique na barra quebra.
- Num cenário, uma janela nova que abre por baixo da seta parada **não** recebe os
  cliques: o foco do mouse só muda quando a seta se mexe. Ponha um `move` antes do
  clique (achado no `52-primary-selection`: o clique do meio ia para a janela de trás).
- O `tools/check.sh` ocupa todos os núcleos (compila e roda ~50 cenários): rode com
  `nice -n 19` para o computador do usuário continuar leve. Com a máquina carregada,
  cenários com `sleep` curto podem falhar (a janela ainda não abriu): confira rodando
  o cenário sozinho antes de mexer nele.
- `expect-file-not` exige que o arquivo exista: para "nada aconteceu", escreva algo
  antes (`write home/system.log start`) ou use um comando que sempre cria o arquivo
  (`echo x ... >saida.txt`).

## Teclado e mouse (lições da revisão v0.1.4)
- `KeyboardHandle::input` com `FilterResult::Intercept` **não** entrega a tecla nem a
  mudança de modificadores ao app. Se o "apertar" foi entregue, o "soltar" também tem
  que ser (senão o app acha que a tecla continua apertada). Por isso o "tocar e soltar"
  do Super entrega a soltura e roda a ação depois (`logo_tap_action`).
- Para o app embaixo não receber um clique que vira arrasto, o grab começa **antes** do
  `pointer.button(...)`.
- Para decidir "maximizar ou restaurar", olhar o estado **pendente** (pedido mais
  recente), não o atual (o que o app já confirmou).
- Teste de mouse na janela: popups primeiro (`WindowSurfaceType::POPUP`), depois a moldura.

## Protocolos (Smithay e SCTK)
- `xdg-activation` no Smithay: um pedido com código que o estado não conhece é
  ignorado em silêncio (o `request_activation` nem é chamado). Para tratar "código já
  usado" como "sem permissão", marque o código como usado em vez de removê-lo.
- `IdleNotifierState` do Smithay pede um laço de eventos cujo dado é o próprio estado do
  Wayland; o do clover é o `CalloopData`, então o `ext-idle-notify` foi escrito à mão.
- `clover-ui` usa o `delegate_dispatch2!` do SCTK, que implementa `Dispatch` para
  **todos** os tipos de dados que tenham `Dispatch2`: um `impl Dispatch<X, ()>` à mão
  conflita. Use um tipo de dados próprio com `Dispatch2` (ver `fractional.rs`).

- Teclas repetidas pelo compositor (as de volume e brilho): o clover repete com um
  `Timer` do calloop, porque o Smithay só repete teclas para os apps; parar a
  repetição ao soltar, ao bloquear a tela e ao soltar todas as teclas.
- Campos de texto: o Shift pode vir só dentro do `KeyPress` (teclas mandadas com
  modificador num aperto só, como o `send-key shift+Home` dos cenários): olhe
  `input.shift` **e** `key_presses[..].shift`.
- Escala fracionária: duas peças que se encostam em pontos (borda e app) só se
  encostam em pixels se cada **lado** for arredondado (`decorations::physical_rect`);
  arredondar a posição e o tamanho separados deixa frestas de 1 px em 125%.

## Tiling
- O xdg-shell não deixa mandar *configure* antes do primeiro commit do app: o tamanho
  do arranjo fica no estado pendente e vai junto com o configure inicial
  (`send_if_ready` em `tiling_ops.rs`).
- O título chega depois do arranjo (o app manda o título após criar a janela): o
  `title_changed` refaz o arranjo para as barras/abas mostrarem o texto.
- Janelas atrás de outra aba saem do `Space` (não recebem quadros nem cliques).

## Sessão de verdade (DRM)
- Não rodar `clover --drm` dentro da sessão gráfica do usuário para testar (regra 17):
  mesmo falhando, mexe com a sessão/console. O caminho de desenho é o mesmo do
  headless (`elements_for_output`), que os cenários cobrem.
- `Ctrl+Alt+F1..F12` chega como keysym `XF86_Switch_VT_n` no `modified_sym()` (não no
  `raw_syms()`).
- `DrmDevice::get_driver_capability` vem do trait `drm::Device`: importar
  `smithay::reexports::drm::Device as _`.
- Comandos de teste (`clover-ctl-*`): o executor escreve num arquivo temporário e
  renomeia. Escrever direto fazia o clover às vezes ler o arquivo vazio, apagá-lo e
  perder o comando (teste intermitente).
- **Commit só com tudo verde**: `tools/check.sh && git commit ...` (encadeado com
  `&&`). Em v0.3.8 um teste falhou e o commit entrou porque a linha não parou na falha.

## Terminal
- Entrar na tela alternativa (`?1049h`) **não** move o cursor: o programa manda
  `ESC[H` depois. Teste que escreve logo após entrar sai na coluna antiga.
- Escrever na última coluna não pula de linha na hora (`pending_wrap`): só quando o
  próximo caractere chegar. Um CR antes disso volta ao começo da mesma linha.
- O PTY acorda a janela pelo `Waker` (ping do calloop); sem ele a saída só apareceria
  no próximo ciclo (até 100 ms), e digitar ficaria lento.
- Nos cenários, checar fundo de célula num pixel fora da letra (o canto de cima da
  célula), senão o antisserrilhado da letra muda a cor.
- Área de transferência: o Smithay só oferece a seleção a um app quando o foco
  **muda**. O app tem que criar o `wl_data_device` antes de a janela aparecer (o
  `clover-ui` cria logo após ligar ao registro), senão a primeira janela nunca recebe
  o que foi copiado.
- O executor dos cenários corta espaços no fim da linha: `send-text echo ` vira
  `echo`. Para espaço, `send-key space`.
- Campos de senha usam `password_input` (nunca `text_input`).
- Sessão de verdade (DRM): a seta do mouse é desenhada pelo clover. Mexer na seta sem
  `dirty = true` deixa ela parada até outra coisa pedir quadro (parecia um touchpad
  "absurdamente lento"). Os cenários não pegam: `shot` desenha sempre, e no `--winit`
  a seta é do desktop por baixo.
- Vblank: nunca chamar `reset_state` num quadro normal em voo (força quadro inteiro e
  troca de modo). Só depois de 1 s sem vblank, e antes `frame_submitted` para soltar o
  quadro preso (lição do mide).
- Apps com `DBusActivatable` (gnome-terminal, Nautilus) sobem pelo systemd do usuário,
  com o ambiente dele: sem `dbus-update-activation-environment --systemd
  WAYLAND_DISPLAY=...` eles fecham com "Não foi possível abrir a tela". Nunca fazer isso
  no `--winit`/headless (trocaria a tela dos apps do desktop de verdade).
- Na sessão o stderr vai para `~/.local/state/clover/session.log` (`clover-session`); o log
  sai sem códigos de cor quando não é terminal.
- `clover-ui`: várias teclas podem chegar no mesmo quadro (o app espera o quadro do
  compositor). Tudo o que depende da ordem (apagar/digitar) vai em `Input::typing`;
  nunca tratar `keys` como "aconteceu uma vez".
- Atalhos não dá para capturar apertando as teclas nas Configurações: Super+tecla é
  pego pelo clover antes de chegar ao app. Por isso a combinação é escrita.
- Instalação: nunca pedir os pacotes `cargo`/`rustc` da distro quando já há um `cargo`
  (rustup). No Debian eles conflitam com o pacote `rustup` e o `apt -y` o removeria.
- Temas de ícones: vários SVGs (o Win11 inteiro em alguns tamanhos) têm um PNG embutido;
  o `resvg` precisa da feature `raster-images`, senão o ícone sai vazio.
- No Win11 as pastas de 16 px de `mimes`/`devices` são símbolos escuros para fundo
  claro. Em fundo escuro, pedir o vetor (`find_icon(nome, 48, ...)` cai no
  `scalable`) e reduzir.
- Listas coladas (linhas do Explorador): `ui.allocate_tight`; o `allocate` comum deixa
  8 pontos entre os itens.
- O `--help` do `install.sh` imprime até a linha `set ...` (não um número fixo de linhas).
- Bandeja: o libappindicator (nm-applet, Ayatana) registra só um **caminho**; o nome
  do item é o remetente da mensagem. Os apps só se registram se
  `IsStatusNotifierHostRegistered` for `true`.
- Testes com D-Bus: subir um `dbus-daemon --fork --print-address --print-pid` por
  cenário e matar pelo PID. Embrulhar o clover em `dbus-run-session` deixaria o clover
  órfão ao encerrar, e `kill %1` não funciona num `sh` sem controle de jobs.
- `zvariant`: valores de `a{sv}` podem vir com variant dentro de variant; tirar todas
  as camadas antes de converter.
- Gerenciador de arquivos: This PC e Quick access são caminhos especiais (`::this-pc`),
  não um tipo novo de lugar — o histórico, as abas e o título funcionam sem mudança.
  Toda ação que mexe em disco (colar, nova pasta, renomear, apagar) confere
  `in_virtual()` antes.
- O que depende da máquina (discos) entra nos cenários pela via falsa
  (`CLOVER_SYSTEM_BACKEND=fake`): senão as posições do painel mudam de um computador
  para outro.
- O usuário reclamou do visual antigo porque a versão instalada (0.6.2) era anterior
  à mudança: ao entregar mudança visual, lembrar de pedir para rodar o
  `tools/install.sh` de novo (e conferir `clover --version`).
- layer-shell: a zona exclusiva entra em `work_area_at` (intersecção com o
  `non_exclusive_zone` do `LayerMap`, que é relativo ao monitor: somar a posição dele).
  Para testar a zona, use uma barra **Bottom** (atrás das janelas): se a janela
  maximizada ficasse por cima, a barra sumiria da captura.
- Cenários das Configurações: o que vem do `config.lua` não muda pelas Configurações
  (D15). Para testar uma escolha que grava, pôr o valor inicial no `settings.lua`
  (`write settings.lua return {...}`), não no `config`.
- Menu suspenso no modo imediato: a lista abre empurrando a página (sem desenhar por
  cima do que vem depois); só um aberto por vez (`Memory::open_dropdown`).
- polkit: o `polkit-agent-helper-1` (126) recebe o usuário na linha de comando e o
  bilhete (cookie) na **primeira linha da entrada**; responde `PAM_PROMPT_ECHO_OFF`,
  `SUCCESS`/`FAILURE`. O método `BeginAuthentication` só pode responder quando a senha
  terminar: no zbus, método `async` com `blocking::unblock` esperando a janela.
- `gdbus call` monta tipos aninhados (`a(sa{sv})`) que o `dbus-send` não monta: bom
  para simular um serviço do sistema num cenário.
- Vários monitores nos testes: `env CLOVER_HEADLESS_OUTPUTS=2` (e `CLOVER_HEADLESS_SIZE`
  menor, para a captura não ficar enorme); a captura vem com os monitores lado a lado.
- Antes do commit, conferir o **código de saída** do `tools/check.sh` (`tools/check.sh;
  echo $?`). Encadear `tools/check.sh | grep ... && git commit` faz o commit mesmo com
  falha (o `grep` acha a linha do erro e dá sucesso).
- Sem `linux-dmabuf`, apps EGL/Vulkan no clover caem no **llvmpipe** (desenho no
  processador) sem dar erro. Conferir com `eglinfo -p wayland` dentro do clover (o
  cenário `30-gpu-apps` faz isso).
- Desenho pela placa (`clover-ui/src/gpu.rs`): o atlas é `GL_ALPHA` (vale no GLES 2 e
  no 3); coordenadas de textura em `highp` (com `mediump`, um atlas de 2048 perde
  precisão e as letras borram). Antes de esvaziar o atlas cheio, mandar o lote
  (`flush`): senão as letras já juntadas apontariam para lugares sobrescritos.
- Para saber se um app usou a placa: a linha `clover-ui: drawing on the GPU` no log
  (nos cenários, `target/ui-test/<cenário>/clover.log` com `CLOVER_UI_KEEP=1`).
- Peças do compositor pela placa (`list_render.rs`): os elementos prontos do Smithay
  (`MemoryRenderBufferRenderElement`) medem em pontos lógicos e arredondam o tamanho;
  para texto num pixel exato em escala fracionária, o elemento próprio
  `PieceTexture`. Retângulos: `SolidColorRenderElement::new` com o mesmo `Id` quadro
  a quadro e o `CommitCounter` subindo quando a cor muda (senão o compositor
  redesenharia a tela toda a cada quadro).
- O `GlesFrame` tem um `render_texture_from_to` próprio (com programa e uniformes)
  que esconde o do trait `Frame`: chamar `Frame::render_texture_from_to(frame, ...)`.
- Símbolos feitos de várias formas que se sobrepõem (o trevo do botão Iniciar):
  preencher cada forma sozinha. Num caminho só, círculos e triângulos desenhados em
  sentidos diferentes se descontam e a sobreposição vira buraco, mesmo com
  `FillRule::Winding`.
- Camadas por cima no modo imediato (`ui.overlay`): o que está embaixo é desenhado
  **antes** da camada, então o bloqueio do mouse usa os retângulos das camadas do
  quadro **anterior** (`Memory::overlays`). Por isso, o menu tem que ser desenhado
  por último (`menu.show(ui)` no fim do `ui()`), com o `ui` da janela inteira.
- A barra de menus precisa ver o mouse mesmo com o menu (modal) aberto, para trocar
  de menu passando por cima dos títulos: `pointer_unblocked`, só dentro do `clover-ui`.
- Painéis do `clover-ui` (`sidebar`, `resizable_sidebar`) começam no **cursor** do
  layout, não no topo da área: senão cobrem as barras desenhadas antes (menus,
  botões, endereço).
- Nos testes, a lixeira (`XDG_DATA_HOME/Trash`) **não** fica dentro do HOME de
  teste: a árvore de pastas escolhe a raiz mais funda que contém o lugar (Home,
  Trash ou um disco), senão abrir a lixeira abriria `/` inteiro na árvore.
- O HOME de teste tem a pasta oculta `.cache` (o Mesa cria): com "mostrar ocultos",
  ela aparece antes das outras pastas.
- Campo de texto posto num lugar exato: `ui.set_cursor` + o campo + `set_cursor` de
  volta, sem `region` (o `region` muda o sal dos nomes e o `focus_text` de fora não
  acha o campo).
- Dois retângulos que se sobrepõem no modo imediato (título da coluna e a borda de
  arrastar): chamar `interact` primeiro no de baixo e depois no de cima. O último que
  pega o "apertar" fica com o clique (`Memory::active` guarda um só).
- Cache de miniaturas por (foto, tamanho): um cache de um tamanho só se apagava toda
  vez que dois lugares pediam tamanhos diferentes no mesmo quadro.
- A coluna Owner lê o `/etc/passwd` de verdade (só leitura); nos cenários aparece o
  nome do usuário da máquina: não conferir esse texto por pixel.
- A pasta `target` cresce muito (chegou a 256 GB e encheu o disco do usuário): depois
  de renomear crates, os artefatos com o nome antigo ficam lá para sempre. Ao trocar
  nomes de crates, apagar os `target/*/{deps,incremental,.fingerprint,build}/<nome
  antigo>*`. Se o check falhar com "No space left on device", olhar o `df -h` antes
  de procurar erro no código.
- Fechar várias abas de uma vez: calcular a lista que fica numa função pura
  (`tabs_after_closing_others`) antes de mexer no vetor; acessar `self.tab()` no meio
  da remoção usava um índice que não existia mais e derrubava o programa.
- Estado que o app guarda sozinho (abas) vai em `$XDG_STATE_HOME/clover`, nunca no
  `config.lua` (D15: o arquivo do usuário não é reescrito por programa).
- Arrastar para fora no Wayland: o `start_drag` precisa do serial do botão
  **ainda segurado**. O Smithay dá um "grab" implícito ao apertar: com o botão
  segurado, o mouse continua mandando movimentos para a janela mesmo fora dela (com
  coordenadas fora da janela) — é aí que o app começa o arrasto do Wayland.
- Arquivos soltos por outro app: o "por cima da janela" acaba (evento de soltar)
  antes de a lista chegar (lida numa thread). Guardar a pasta-alvo enquanto o
  arrasto está por cima (`outside_target`), não só a do último quadro.
- Para testar arrastar entre apps sem um segundo programa: duas janelas do próprio
  gerenciador no modo tiling (`config general.mode = "tiling"`), lado a lado.
- `exec` dos cenários roda com a pasta do compositor, não o HOME de teste: caminho
  relativo na linha de comando não acha a pasta; usar `~/...`.
- Barra de status desenhada antes da lista mostra o estado do quadro anterior: quando
  o que ela mostra muda no meio do quadro, pedir mais um desenho
  (`ui.request_repaint`).
- Mudou um menu? Os cenários que clicam por posição nos itens dele mudam junto (o 24
  abria Empty Trash pela altura no menu File).
- Modo imediato e teclado: o que uma tecla muda depois de desenhado (Enter fechando
  caixa) só aparecia no próximo evento. A janela agora redesenha depois de todo
  quadro com tecla. Cenário que confere só arquivo (não a tela) não pega esse erro:
  conferir também a captura.
- Slider das Configurações em campo inteiro do config: usar `int_slider`. Um número
  com casas num campo `i32` derruba a leitura do `settings.lua` inteiro (o aviso
  "deserialize error" no começo do `session.log`).
- Login do glove + greetd 0.10.3: o greetd junta as partes do `cmd` com espaço, sem
  aspas, depois de `exec`. O glove manda `["/bin/sh", "-c", "exec clover-session"]`,
  que vira `exec /bin/sh -c exec clover-session`: o `sh` de dentro roda só `exec` e
  sai, e a tela volta ao login sem log. O erro é do glove (nada a fazer no clover);
  `clover-session` direto funciona.
- `ui.focus_text` chamado em todo quadro **prende** o foco no campo: numa caixa com
  dois campos, o segundo nunca recebe o clique. Pedir o foco só na primeira vez
  (um `focused: bool` na caixa).
- Barras novas que empurram a janela para baixo mudam as posições de todos os
  cenários do gerenciador: por isso as barras de favoritos, discos e programas vêm
  desligadas e o cenário `37` liga pelo `config.lua`.
- Dados do usuário escritos por programa (favoritos, botões de programas) vão em
  `$XDG_DATA_HOME/clover` (fica no backup); estado que pode se perder (abas), em
  `$XDG_STATE_HOME/clover`. Nos cenários os dois ficam na pasta do teste
  (`share/` e `state/`).
- O menu suspenso (`ui.dropdown`) abre a lista **empurrando** o que vem embaixo; numa
  caixa de diálogo de tamanho fixo, os botões saem da caixa. Nas caixas, usar botões
  de opção (`choices.rs` no `clover-files`, lado a lado, quebrando a linha). A camada
  por cima (`ui.overlay`) não resolve: ela é desenhada na hora, e o que a caixa
  desenha depois fica por cima da lista.
- `tick()` do app roda a cada 100 ms: devolver `true` "enquanto algo está aberto"
  redesenha a janela sem parar. Devolver `true` só quando chegou algo novo (a busca
  terminou).
- Permissões de arquivo criado no teste dependem do umask da máquina (aqui 002: o
  arquivo nasce 664). Num cenário, conferir só o bit mexido (`stat -c %A` com
  `-rwx`), não o número inteiro.
- `expect-file` dos cenários separa o nome do texto no primeiro espaço: arquivo com
  espaço no nome ("Home listing.txt") precisa ser copiado para outro nome por `exec`
  antes de conferir.
- Gravar uma opção no `settings.lua` por um app: `clover_config::settings::save_one`
  (lê o arquivo inteiro, troca a chave, grava; o que o `config.lua` define fica de
  fora). As regras de cor são uma lista de **textos** (`"*.rs [link] = #RRGGBB"`)
  porque o `settings.lua` só guarda números, textos, booleanos e listas de textos.
- Planos no **OpenSpec** (`openspec/`, CLI `openspec`): cada mudança grande tem
  proposta, spec (requisitos com cenários WHEN/THEN), design e tarefas em
  `openspec/changes/<nome>/`; `openspec validate <nome> --strict` confere o formato
  (requisito com mais de 500 caracteres vira aviso: dividir). Depois do commit,
  `openspec archive <nome>` leva a spec para `openspec/specs/`.
- `ui.padding` **recomeça o cursor no topo da área**: no meio de uma coluna, recuar
  com `ui.set_cursor(x + 16, y)` e voltar depois.
- Depois de Esc num campo (`clear_focus`), o texto digitado não vai mais para ele:
  nos cenários, clicar no campo de novo antes de `send-text`.
- Mexer na largura do menu lateral das Configurações muda o x de tudo nas páginas
  (cenários `16`, `25`): o painel passou de 260 para 300 pontos, +40 em x.
- `nmcli device wifi connect` **não aceita** `passwd-file` (só o `connection up`):
  para a senha não aparecer no `ps`, use `nmcli --ask device wifi connect <rede>` e
  mande a senha pela entrada padrão (`clover_system::run_with_input`).
- `zbus` 5: pedir um nome que já tem dono com `DoNotQueue` pode voltar como
  **erro** `zbus::Error::NameTaken`, não como `RequestNameReply::Exists`: tratar os
  dois.
- Testes com `dbus-daemon` próprio: matar o processo num `Drop` (senão um teste que
  falha deixa o daemon vivo segurando a saída do `cargo test`, que nunca termina) e
  mandar o stderr dele para `/dev/null`. E **nunca** `pkill -f` com um padrão que
  aparece na própria linha de comando: mata o bash que roda o comando.
- Ícones de traço fino ficam nítidos com as coordenadas no meio do pixel (`x.5`);
  em número inteiro o traço de 1 px borra em duas linhas.
- O painel ganhou o item `notifications` (40 pontos à direita do relógio): tudo à
  direita do painel andou 40 para a esquerda nos cenários (`12`, `19`, `26`, `40`).
- Os cenários sobem um `dbus-daemon` próprio: o servidor de notificações e a bandeja
  ligam em todos eles (`CLOVER_TRAY=1`). Para mandar notificações: `exec gdbus call
  --session --dest org.freedesktop.Notifications ... Notify ...`; para ver os sinais:
  `exec gdbus monitor --session --dest org.freedesktop.Notifications > "$HOME/signals"`.
- Comandos `type`/`key` dos cenários vão para o painel aberto (a senha do painel de
  rede) antes do menu Iniciar.
- Um app do `clover-ui` numa camada da tela: `clover_ui::run_layer`. Os nomes dos
  monitores (`wl_output.name`) só chegam depois de idas e voltas ao servidor, e o
  estado do app ainda não existe nessa hora: uma **fila de eventos à parte** (com o
  seu próprio tipo de estado) resolve, e ela precisa ficar viva enquanto o app roda.
- Arrastar a partir de uma superfície que cobre o monitor inteiro (a área de
  trabalho): começar o arrastar e soltar do Wayland logo no começo; soltar na
  própria superfície volta como "arquivos soltos" (`Input::dropped_files`), e o app
  reconhece que é o seu arrasto pela lista de caminhos.
- Atalho com modificador (Shift+Delete): ler o modificador da **própria tecla**
  (`KeyPress.shift`), não `Input::shift` — num cenário, o Shift é solto no mesmo
  instante e, no fim do quadro, `Input::shift` já é `false`.
- Guardar um arquivo "só se mudou": comparar com o que foi **gravado** da última vez,
  não com o mapa que acabou de ser mexido na memória (o lugar do ícone arrastado não
  era gravado por isso).
- Cenários com espaço no nome do arquivo: `exec test -e "$HOME/..." && touch
  "$XDG_RUNTIME_DIR/ok"` e depois `expect-file ok`.
- No `clover-ui`, a área de transferência (`Clipboard`) tem que ser criada **antes**
  da superfície (janela ou camada): numa refatoração ela foi para depois e o colar
  no terminal parou (cenário `23-terminal-clipboard`).
- **Smithay prende o mouse a cada clique**: o `DefaultGrab` põe um `ClickGrab` em todo
  apertar, mesmo sem app embaixo; enquanto o botão está apertado, `is_grabbed()` é
  verdade. O que o próprio clover desenha e se arrasta (controle de volume, botões
  da barra de título) tem que receber o movimento fora do `if !is_grabbed()`.
- Algo do clover aberto (menu Iniciar, painéis): o clique é dele — não chamar
  `pointer.button` para o app embaixo (nem o soltar desse clique), senão o clique
  "atravessa".
- **Tecla presa no `--winit`**: o "soltou" de uma tecla apertada quando a janela perde
  o foco vai para o desktop por baixo. Tratar `WinitEvent::Focus(false)` soltando
  tudo (`release_all_keys`); o mesmo ao trocar de console (`PauseSession`).
- Testar o `--winit` sem abrir janela: um `clover --winit` dentro do clover sem tela
  (num cenário). E perguntar a escala do monitor de quem testa (o Glove dele usa
  1.25).
- `clover-ui`: um widget que segue o mouse com o botão apertado tem que aceitar
  também o clique inteiro num quadro só (`Response::down_or_clicked`): o `click` dos
  cenários e o toque do touchpad mandam apertar e soltar juntos.
- Quem grava um arquivo compartilhado (`settings.lua`) relê antes de gravar; guardar
  uma cópia da abertura apaga o que outro programa escreveu.
- `rename` entre discos falha com `CrossesDevices` (EXDEV): copiar e apagar
  (`ops::rename_or_copy`).
- Cenário que só clica não prova um controle de arrastar: usar `down`, `move`, `up`.
- Captura de tela (`wlr-screencopy`): o `wl_shm` tem que anunciar o formato que o
  `buffer` oferece (`Xbgr8888`); senão o app leva erro de protocolo ao criar o pool.
- `copy_with_damage`: o primeiro pedido de cada app sai na hora, mesmo com a tela
  parada; esperar dano faria o compartilhamento começar travado.
- `ui-test.py`: com a máquina ocupada na partida, o clover pode demorar mais de 2 s para
  ler um comando; o envio espera até 10 s antes de escrever o próximo.
- Atalhos novos no conjunto padrão aumentam a lista das Configurações e mudam as
  coordenadas do `25-shortcuts`: conferir pela captura.
