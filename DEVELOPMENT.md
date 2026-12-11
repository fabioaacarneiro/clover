# Guia de desenvolvimento do clover

Como compilar, rodar, testar e mexer no clover. Escrito para quem está começando em
Rust: onde dá, compara com Go. O código segue a regra 18 (legível para iniciantes):
veja as diretrizes em `agents/DECISIONS.md`, decisão D11.

As regras do projeto estão em [`agents/CONTEXT.md`](agents/CONTEXT.md) (a regra maior),
as decisões em [`agents/DECISIONS.md`](agents/DECISIONS.md) e o andamento em
[`agents/PLAN.md`](agents/PLAN.md) e [`agents/COMPLETED.md`](agents/COMPLETED.md).

---

## 1. O que é cada pasta

```
clover/
├── agents/                 regras, plano, completude, decisões e anotações (ler sempre)
├── crates/
│   ├── clover/               o compositor (o "window manager")
│   ├── clover-appcenter/     central de apps (gerenciador de pacotes da distro)
│   ├── clover-apps/          apps instalados (.desktop) e ícones dos temas
│   ├── clover-config/        leitura do config.lua, settings.lua e terminal.lua
│   ├── clover-desktop/       área de trabalho com ícones (um por monitor, na camada de fundo, D27)
│   ├── clover-draw/          desenho: retângulos, texto, ícones, barra de título
│   ├── clover-files/         gerenciador de arquivos (arranjo do Explorer++, D25; a parte sem tela também é biblioteca)
│   ├── clover-greeter/       tela de login (fala com o greetd)
│   ├── clover-settings/      Configurações (catalog.rs: categorias, páginas e busca, sem tela)
│   ├── clover-system/        rede, Bluetooth, som, bateria, contas, PAM (pelas ferramentas do sistema)
│   ├── clover-terminal/      terminal (núcleo escrito do zero + a janela)
│   ├── clover-polkit/        agente do polkit: a janela da senha de administrador (D22)
│   ├── clover-testclient/    app mínimo usado nos testes (uma janela de cor sólida; `--layer` = superfície do layer-shell)
│   ├── clover-tray/          bandeja (StatusNotifierItem pelo D-Bus); exemplos: tray_testitem, tray_dump
│   ├── clover-notify/        servidor de notificações (org.freedesktop.Notifications pelo D-Bus, D26)
│   └── clover-ui/            toolkit dos apps (modo imediato, como o egui)
├── openspec/               planos das mudanças (OpenSpec: proposta, spec, design, tarefas)
├── tests/ui/               cenários dos testes de interface (*.scn)
├── tools/
│   ├── check.sh            verificação completa (rodar antes de cada commit)
│   ├── install.sh          instalação (todas as dependências; --greetd, --no-deps, --no-x11, --no-nerd-font, --no-icons, --destdir, --uninstall)
│   ├── test-install.sh     confere a instalação numa pasta temporária
│   └── ui-test.py          executor dos testes de interface, sem tela
├── CHANGELOG.md            o que mudou em cada versão
└── DEVELOPMENT.md          este arquivo
```

Um **crate** é como um módulo do Go (`go.mod`): uma biblioteca ou um programa. O
`Cargo.toml` da raiz junta todos num **workspace** (como um `go.work`).

### Dentro do compositor (`crates/clover/src/`)

| Arquivo | O que faz |
|---------|-----------|
| `main.rs` | Lê os argumentos, cria o estado, escolhe o backend e roda o laço de eventos. Tem no topo a lista "onde está o quê". |
| `state.rs` | A struct `Clover`: todo o estado (janelas, teclado, configuração...) e o foco. |
| `backend/` | Onde desenhar: `winit.rs` (janela no seu desktop), `headless.rs` (GPU, sem tela, para testes) e `drm.rs` (direto nos monitores, a sessão de verdade). |
| `handlers/` | Respostas aos protocolos Wayland (o que fazer quando um app pede algo). `layer_shell.rs`: barras, avisos e lançadores de terceiros (waybar, mako, wofi). `xdg_activation.rs`: um app trazer uma janela para a frente (com permissão) ou pedir atenção (botão laranja no painel). `fractional_scale.rs`: a escala do monitor (125%...) para cada app. |
| `input.rs` | Teclado e mouse: cliques, foco, barra de título, bordas. |
| `bindings.rs` | Atalhos prontos para comparar com as teclas apertadas. |
| `actions.rs` | O que cada atalho faz (`kill`, `maximize toggle`...). |
| `window_data.rs` | O que o clover guarda em cada janela (e perguntas como "está maximizada?"). |
| `decorations.rs` | Moldura: barra de título, borda e "o que há sob o mouse". |
| `float_ops.rs` | Modo float: posicionar, maximizar, minimizar, fechar. |
| `grabs.rs` | Arrastar (mover) e redimensionar com o mouse. |
| `snap.rs` | Aero Snap: encaixar nas metades/quartos da tela (arrastando ou `Super+←/→`). |
| `tiling.rs` | A árvore de containers do i3 — só lógica, sem Smithay, com muitos testes. |
| `tiling_ops.rs` | Liga a árvore às janelas: arranjar, trocar float ⇄ tiling, ações do i3, barras do tiling. |
| `workspaces.rs` | Workspaces 1 a 10 (nos dois modos). |
| `render.rs` | Monta a lista do que desenhar em cada quadro. |
| `list_render.rs` | As peças do clover (barras, painel, menus) pela placa de vídeo: a lista de desenho do `clover-draw` vira retângulos e texturas guardadas (D23). |
| `panel.rs` | O painel (barra de tarefas): itens, cliques, relógio, ícones dos apps. |
| `calendar.rs` + `calendar_grid.rs` | O calendário do relógio (desenho/cliques; a grade do mês é lógica pura). |
| `start_menu.rs` | O menu Iniciar: abrir/fechar, busca, teclas, cliques, desenho. |
| `start_menu_layout.rs` | Medidas e regras do menu (linhas A–Z, o que há sob o mouse), sem Smithay. |
| `wallpaper.rs` | Papel de parede: o mesmo em todos, um por monitor ou panorâmico. |
| `system_status.rs` | Lê rede/Bluetooth/volume/bateria em segundo plano para o painel. |
| `volume_flyout.rs` | O controle de volume que abre acima do painel. |
| `hardware_keys.rs` | As teclas de som, mídia e brilho do teclado e a repetição ao segurá-las. |
| `osd.rs` | O aviso na tela (OSD) do volume e do brilho, no canto de cima à esquerda. |
| `idle.rs` | Inatividade: apagar os monitores e suspender depois dos tempos de `power.*`. Os protocolos dos apps (idle-inhibit, ext-idle-notify) ficam em `handlers/idle.rs`. |
| `outputs.rs` | Regras dos monitores sem hardware (resolução, posição, mouse dentro das telas). |
| `cursor.rs` | A seta do mouse na sessão de verdade. |
| `xwayland.rs` | Apps X11: inicia o `xwayland-satellite` e passa o `DISPLAY` aos apps. |
| `desktop_icons.rs` | A área de trabalho: um `clover-desktop` por monitor (inicia, para e reinicia o que cair). |
| `lock.rs` | O bloqueio de tela (senha pelo PAM, em segundo plano). |
| `config_watch.rs` | Relê o `config.lua` sozinho quando o arquivo muda. |
| `debug.rs` | Comandos de teste (captura de tela, mover o mouse, clicar). |
| `capture.rs` | Captura de tela (D28): atende os pedidos do `wlr-screencopy` (`grim`, o portal das reuniões) e os prints das teclas, desenhando cada monitor fora da tela. A conta sem Smithay fica em `screencopy_logic.rs`; o protocolo, em `handlers/screencopy.rs`. |
| `screenshot.rs` | Prints: juntar os monitores numa imagem, salvar em `~/Pictures/Screenshots`, copiar o PNG para a área de transferência. |
| `frozen.rs` | A tela congelada (normal e escurecida) usada pelo piscar do Win+Print e pelo recorte. |
| `snip.rs` | O recorte (Win+Shift+S): barra de modos, retângulo/janela/tela inteira, aviso que abre a imagem. |

### Conceitos do Smithay que aparecem no código

- **Display / cliente**: o clover é o servidor Wayland; cada app é um cliente que fala com
  ele por um socket (`$XDG_RUNTIME_DIR/wayland-N`).
- **Surface (`WlSurface`)**: a "folha" onde o app desenha. Uma janela é uma surface com o
  papel de *toplevel* (protocolo xdg-shell). Menus são *popups*.
- **Commit**: o app avisa "terminei este quadro". É aí que o clover descobre o tamanho novo.
- **Configure**: o clover avisa o app "seu tamanho/estado agora é este" (maximizada, ativa...).
  O app responde com um commit no tamanho pedido.
- **Space**: a lista de janelas e onde cada uma está. A posição guardada é a do
  **conteúdo**; a barra de título fica logo acima (ver `frame.rs`).
- **Seat**: o conjunto teclado + mouse. Quem tem o **foco** recebe as teclas.
- **Grab**: enquanto você arrasta uma janela, o mouse "pertence" ao arrasto, não aos apps.
- **Backend**: onde desenhar (janela, GPU sem tela, ou o monitor de verdade — em breve).
- **Laço de eventos (calloop)**: parecido com um `select` do Go num loop: espera eventos
  (app mandou mensagem, tecla, timer) e chama a função de cada um.

### Rust ⇄ Go, o mínimo para ler o código

| Rust | Go |
|------|-----|
| `struct` + `impl Clover { fn ... }` | `struct` + métodos `func (o *Clover) ...` |
| `trait` | `interface` (mas implementada explicitamente com `impl Trait for Tipo`) |
| `Option<T>` (`Some(x)` / `None`) | ponteiro que pode ser `nil` |
| `Result<T, E>` e o `?` | `(valor, err)` e `if err != nil { return err }` |
| `&x` / `&mut x` | passar ponteiro; `&mut` = "posso alterar", só um de cada vez |
| `match` | `switch`, mas o compilador obriga a tratar todos os casos |
| `let Some(x) = y else { return };` | `if y == nil { return }; x := *y` |
| `Vec<T>` | slice `[]T` |
| `.clone()` | cópia explícita (em Rust nada é copiado escondido) |

---

## 2. Compilar e rodar

```sh
cargo build                     # compila tudo (target/debug/)
cargo run -p clover -- --help     # opções do clover
```

Ver o clover funcionando, **numa janela dentro do seu desktop**:

```sh
cargo run -p clover -- --winit -c clover-testclient
cargo run -p clover -- --winit -c konsole       # qualquer app Wayland
```

`-c COMANDO` abre um programa assim que o clover sobe (pode repetir). Dentro do clover:
`Alt+F4` fecha, `Super+Up` maximiza, `Mod+Shift+t` troca float ⇄ tiling (o arranjo do
tiling ainda está sendo feito), `Mod+Shift+c` relê a configuração.

> Dica: no modo janela, o seu desktop pode "pegar" a tecla Super antes do clover. Para
> testar atalhos, use outra tecla principal no config de teste: `general = { mod = "Mod1" }`.

### Sessão de verdade (direto nos monitores)

Ainda em teste: **use primeiro numa TTY livre**, não no lugar da sua sessão de todo dia.

1. Compile em modo rápido: `cargo build --release`.
2. Troque para um console de texto (`Ctrl+Alt+F3`) e entre com seu usuário.
3. Rode: `~/Proyectos/Fabio/clover/target/release/clover -c konsole 2> /tmp/clover.log`
   (sem estar dentro de outro desktop, o clover escolhe sozinho a sessão de verdade;
   `--drm` força).
4. Para sair: `Mod+Shift+e` (Super+Shift+E). Para voltar ao seu desktop sem sair:
   `Ctrl+Alt+F1`/`F2` (o número do console dele); voltar ao clover: `Ctrl+Alt+F3`.
5. Se algo der errado, o log fica em `/tmp/clover.log` — me mande o final dele.

Precisa do seu usuário nos grupos `video`/`input` ou do `seatd`/`logind` (o normal
num Debian com desktop). Monitores: `outputs` no `config.lua` (resolução, escala,
posição, ligar/desligar). Para aparecer na tela de login: `tools/install.sh`.

**Pela tela de login** (instalado), a sessão é o `clover-session`: o log do clover e dos
apps que ele abre fica em `~/.local/state/clover/session.log` (o da sessão anterior em
`session.log.old`). É o primeiro lugar a olhar quando algo não abre.

**Bandeja:** cada cenário roda num `dbus-daemon` só dele (o executor sobe e derruba),
então os testes nunca encostam no D-Bus da sua sessão. Para ver o que a bandeja enxerga:
`dbus-run-session -- target/debug/examples/tray_dump` (com
`target/debug/examples/tray_testitem AA0000` no mesmo barramento). No `--winit` a
bandeja não liga (o nome dela é do desktop por baixo).

Diferenças da sessão de verdade que os testes sem tela **não** pegam:
- quem desenha a seta do mouse é o clover, num quadro novo: o que mexe na seta tem
  que pedir desenho (`dirty`); nos cenários, a captura desenha sempre;
- apps iniciados pelo D-Bus/systemd (gnome-terminal, Nautilus) não são filhos do
  clover: o ambiente vai para eles pelo `dbus-update-activation-environment`
  (`session_env.rs`, só na sessão de verdade).

---

### Captura e compartilhamento de tela

Teclas (todas trocáveis em `keys`): `Print` copia a tela toda, `Mod+Print` salva em
`~/Pictures/Screenshots` (a tela pisca escura), `Alt+Print` copia a janela em foco e
`Mod+Shift+s` abre o recorte. Outros programas capturam pelo `wlr-screencopy`:

```sh
grim /tmp/tela.png                 # a tela toda (precisa do pacote grim)
grim -g "100,100 400x300" /tmp/a.png
```

**Reuniões (Meet, Discord, OBS):** o navegador pede pelo portal; o `tools/install.sh`
instala o `xdg-desktop-portal-wlr` e põe `clover-portals.conf` em
`/etc/xdg/xdg-desktop-portal/` (ScreenCast e Screenshot pelo wlr, o resto pelo gtk) e a
configuração do wlr em `/etc/xdg/xdg-desktop-portal-wlr/clover`. Para testar na sessão
de verdade: abra o Meet no navegador, "Apresentar" → "A tela inteira". Com
`chooser_type=none` o portal compartilha o primeiro monitor sem perguntar; com dois
monitores, troque para `chooser_type=simple` e `chooser_cmd=` com um seletor (ex.:
`slurp -f %o -or`) no arquivo do wlr. Se não aparecer nada:
`systemctl --user restart xdg-desktop-portal` e olhe o `session.log`.
Desligar tudo: `general = { screen_capture = false }`; a tela bloqueada nunca é copiada.

### Modo tiling (i3)

`Mod+Shift+t` alterna float ⇄ tiling a qualquer momento (as janelas do float voltam
para o mesmo lugar). Para começar já no tiling: `general = { mode = "tiling" }`.
Atalhos padrão do i3 (`Mod` = Super): `Mod+Enter` terminal, `Mod+Shift+q` fecha,
`Mod+j/k/l/;` ou setas movem o foco, com `Shift` movem a janela, `Mod+h`/`Mod+v`
split, `Mod+s`/`Mod+w`/`Mod+e` pilha/abas/alternar split, `Mod+a` foco no container
pai, `Mod+1..0` workspaces, `Mod+Shift+1..0` manda a janela, `Mod+r` modo de
redimensionar (setas ou j/k/l/;; `Esc` sai). `Mod+Shift+space` faz a janela flutuar (com a barra do
Windows) e `Mod+space` alterna o foco entre flutuantes e lado a lado; diálogos já
nascem flutuando. `Mod+f` (e o F11 dos apps) põe em tela cheia, nos dois modos.

### Tela de login (greetd)

A tela de login é do clover (`clover --greeter` + `clover-greeter`), mas quem confere a
senha e abre a sessão é o **greetd** (decisão D18; `sudo apt install greetd`). Exemplo
de configuração em `data/greetd/config.toml`; a sessão do clover é o script
`data/clover-session` (instalação completa na etapa 13). Testar a tela sem tela:
`tools/ui-test.py greeter` (modo `CLOVER_GREETER_FAKE=1`: contas inventadas, senha `test`).

### Apps X11

Programas antigos (só X11) rodam pelo `xwayland-satellite` (decisão D12), um programa
à parte que o clover inicia sozinho se ele estiver no `PATH`. O Debian não tem pacote;
para compilar e instalar no seu usuário (precisa de `clang` e `libxcb-cursor-dev`):

```sh
cargo install --locked --git https://github.com/Supreeeme/xwayland-satellite
```

Desligar: `general = { xwayland = false }`. O log do clover mostra
`X11 apps on DISPLAY=:N` quando funcionou.

### Terminal (`clover-terminal`)

Terminal próprio (regra 16, decisão D19), com o núcleo escrito do zero em
`crates/clover-terminal/src/`: `parser.rs` (bytes → ações), `terminal.rs` e `csi.rs`
(o que cada sequência faz), `grid.rs` (linhas e histórico), `keys.rs` (teclas e mouse →
bytes), `pty.rs` (o shell), `selection.rs` (seleção), `boxdraw.rs` (molduras e blocos
desenhados por código). A janela é `main.rs` + `view.rs` (desenho célula por
célula, com cache dos caracteres). Configuração em `~/.config/clover/terminal.lua`
(`clover-terminal --write-default-config` cria o arquivo comentado).

```sh
cargo run -p clover -- --winit -c clover-terminal        # ver dentro do clover
cargo test -p clover-terminal                           # núcleo (sem janela)
tools/ui-test.py terminal                             # cenário sem tela
```

Para entender uma sequência que um programa manda, procure o nome dela (CUP, ED,
DECSET...) nos comentários de `csi.rs`.

Copiar e colar (todos os apps): `ui.copy(texto)` e `ui.request_paste()`; o texto
colado chega em `ui.input().pasted` num quadro seguinte (`crates/clover-ui/src/clipboard.rs`).
Escala fracionária: a janela pede a escala do monitor e desenha no tamanho exato dos
pixels (`crates/clover-ui/src/fractional.rs`); sem o protocolo, a escala inteira.
Seleção do botão do meio: `ui.set_primary(texto)` quando o usuário termina de selecionar
e `ui.request_primary_paste()` no clique do meio; o texto chega em
`ui.input().primary_pasted` (`crates/clover-ui/src/primary.rs`; nada acontece com
`general.primary_selection = false`).
Campos de texto (`ui.text_input`, `ui.password_input`): cursor e seleção como no
Windows (clique, arrastar, Shift+setas, Home/End, Ctrl+A/C/X/V); a conta fica em
`crates/clover-ui/src/field_edit.rs`, sem tela e com testes. Campo de senha:
`ui.password_input(...)` (não copia nem publica a seleção).

### Fazer um app com o `clover-ui`

```rust
use clover_ui::{App, Ui};

#[derive(Default)]
struct Mouse { natural: bool, speed: f64 }

impl App for Mouse {
    fn title(&self) -> String { "Mouse".into() }
    fn app_id(&self) -> String { "clover-mouse".into() }
    fn ui(&mut self, ui: &mut Ui) {
        ui.padding(24.0);
        ui.heading("Mouse");
        ui.toggle("Natural scrolling", &mut self.natural);
        ui.slider("Speed", &mut self.speed, -1.0, 1.0);
        if ui.accent_button("Apply").clicked { /* salvar */ }
    }
}

fn main() { clover_ui::run(Mouse::default()).unwrap(); }
```

Todos os widgets: `cargo run -p clover-ui --example gallery` (dentro do clover).

Um app também pode abrir numa camada da tela (layer-shell) em vez de numa janela:
`clover_ui::run_layer(app, LayerOptions { output, namespace })` (camada de fundo, o
monitor inteiro). E `App::clear_color` devolvendo `None` deixa o fundo transparente.
É assim que funciona a área de trabalho.

### Área de trabalho (`clover-desktop`)

Os ícones da pasta Desktop por cima do papel de parede (decisão D27). O clover inicia
um `clover-desktop --output <monitor>` por monitor (`--primary` no primeiro, o único
que mostra os ícones) e reinicia o que cair (no máximo um a cada 5 s). O app usa a
parte sem tela do gerenciador de arquivos como biblioteca (`clover_files::listing`,
`ops`, `trash`, `undo`, `selection`, `icons`, `thumbs`). Onde fica cada coisa: a
lista no topo de `crates/clover-desktop/src/main.rs`. Os lugares dos ícones ficam em
`desktop-icons.txt`, ao lado do `config.lua`.

```sh
cargo test -p clover-desktop       # grade, posições, seleção, menus, renomear
tools/ui-test.py desktop           # cenário sem tela (dois monitores)
```

Para desligar: `desktop = { icons = false }` no `config.lua`.

## 3. Configuração

```sh
cargo run -p clover -- --write-default-config   # cria ~/.config/clover/config.lua (+ config-reference.lua)
cargo run -p clover -- --check-config           # confere o arquivo e os atalhos
```

Para testar outra configuração sem mexer na sua: `CLOVER_CONFIG=/tmp/teste.lua`.

Há duas camadas por cima dos padrões (decisão D15): o `settings.lua`, que o app
de Configurações grava, e o seu `config.lua`, que **sempre vence**. O `config.lua`
inicial vem quase vazio, com exemplos; todas as opções estão no `config-reference.lua`
ao lado dele.

Salvou o arquivo, o clover aplica sozinho em até 1 segundo (erro no arquivo: ele
avisa no log e segue com os padrões). O arquivo é Lua e **retorna uma tabela**; o que você não escrever usa o padrão. Exemplo:

```lua
return {
  general = { mode = "tiling", terminal = "clover-terminal" },
  theme = { colors = { titlebar_active = "#101010" } },
  keys = {
    tiling = { ["Mod+Return"] = "exec clover-terminal", ["Mod+h"] = false }, -- false desliga
  },
}
```

As teclas de som, mídia e brilho (`XF86AudioRaiseVolume`, `XF86MonBrightnessUp`...)
já vêm ligadas no conjunto `global` dos atalhos e funcionam até com a tela bloqueada.
O brilho usa o `brightnessctl` (o usuário precisa poder mudar o brilho: grupo `video`
ou a regra do udev do próprio pacote) e as teclas de mídia, o `playerctl`. Sem eles,
as teclas não fazem nada (o `tools/install.sh` instala os dois).

Inatividade (`power`): os monitores apagam depois de `screen_off` minutos sem teclado
nem mouse e o computador bloqueia e suspende depois de `sleep` minutos (`plugged_in`
na tomada, `on_battery` na bateria; 0 = nunca). Um app que pede a tela acesa
(idle-inhibit: players de vídeo) segura os dois enquanto estiver visível.

O modelo completo, com todas as opções comentadas, está em
[`crates/clover-config/src/config_reference.lua`](crates/clover-config/src/config_reference.lua).

---

## 4. Testar

### Tudo de uma vez (antes de cada commit)

```sh
tools/check.sh
```

Roda, nesta ordem: formatação (`cargo fmt`), lints (`cargo clippy`, avisos viram
erros), testes unitários (`cargo test`), a instalação numa pasta temporária
(`tools/test-install.sh`) e os testes de interface (`tools/ui-test.py`).
Termina com `==> OK`. Para pular os de interface: `CLOVER_SKIP_UI=1 tools/check.sh`.

### Testes unitários

Ficam no fim de cada arquivo, num bloco `#[cfg(test)] mod tests` (como os `_test.go`, só
que no mesmo arquivo). Rodar só um crate ou um teste:

```sh
cargo test -p clover-config
cargo test -p clover hits          # testes com "hits" no nome
```

### Testes de interface (sem tela — regra 17)

```sh
tools/ui-test.py            # todos os cenários
tools/ui-test.py hidpi      # só os que têm "hidpi" no nome
CLOVER_UI_KEEP=1 tools/ui-test.py   # guarda as capturas em target/ui-test/<cenário>/
```

O que acontece: o clover sobe com `--headless` (desenha na GPU pelo
`/dev/dri/renderD128`, **sem abrir janela nenhuma**), com uma pasta temporária própria
(`XDG_RUNTIME_DIR`) e um `config.lua` próprio. O cenário abre apps, mexe o mouse,
tira capturas e confere a cor de pixels. Nada aparece na sua tela e nada toca na sua
configuração. Os apps de teste rodam com um `HOME` temporário (nunca veem nem mexem nos seus
arquivos). Os apps instalados no seu computador também não entram: o menu Iniciar
dos testes só tem os apps de teste (linhas `app`). Se um cenário falha, as capturas e o `clover.log` ficam em
`target/ui-test/<cenário>/` para você ver.

Precisa do Pillow para conferir pixels (`sudo apt install python3-pil`); sem ele, as
linhas `expect` são puladas com um aviso.

### Escrever um cenário novo

Crie `tests/ui/NN-nome.scn`. Uma linha por comando:

```
# comentário
env CLOVER_HEADLESS_SIZE=1280x800     # (opcional, no começo) tamanho da tela
env CLOVER_HEADLESS_SCALE=1.25        # (opcional) escala
env CLOVER_HEADLESS_OUTPUTS=2         # (opcional) monitores lado a lado (a captura junta todos)
env CLOVER_HEADLESS_CURSOR=1          # (opcional) desenha a seta do mouse
config return { general = { mode = "tiling" } }   # (opcional) config de teste
app atom|Atom|clover-testclient --title Atom          # (opcional) app de teste no menu
args --greeter                                      # (opcional) opções a mais para o clover
mkdir Documents                                     # (opcional) pasta no HOME de teste
touch notes.txt                                     # (opcional) arquivo no HOME de teste
write terminal.lua return { font_size = 15 }        # (opcional) arquivo com conteúdo na pasta do teste
png wall.png 400 200 AA0000 0000AA                  # (opcional) imagem de teste; no config: "$RUNTIME/wall.png"

exec clover-testclient --title "A" --color 336699 --size 400x300
sleep 1.0
move 820 250            # mouse em (x, y), em pontos lógicos
down                    # aperta o botão esquerdo
up                      # solta
click                   # aperta e solta (os dois juntos, como o toque do touchpad)
scroll 15               # rodinha: um clique para baixo (-15 sobe)
key-down Super_L        # aperta uma tecla e não solta (uma tecla "presa")
release-keys            # solta todas (o que a janela do --winit faz ao perder o foco)
press XF86AudioMute     # aperta e solta pelo caminho de uma tecla de verdade (atalhos, bloqueio)
hold XF86AudioLowerVolume   # segura (as teclas de volume e brilho repetem) ...
unhold XF86AudioLowerVolume # ... e solta
idle-for 300            # finge 300 s sem teclado nem mouse (apagar a tela, suspender)
activate Notes valid    # pedido de ativação da janela "Notes" (valid = traz; invalid = botão laranja)
action maximize toggle  # roda uma ação de atalho (mesmo texto do config.lua)
rewrite-config return { ... }   # troca o config.lua no meio (testa a recarga)
type ble                # digita no menu Iniciar aberto
hold-mod / release-mod  # finge segurar/soltar o Alt (Alt+Tab com a lista)
expect-exit             # o clover tem que terminar (ex.: login aceito na tela de login)
send-key Return         # aperta uma tecla de verdade no app em foco (nome do xkb)
send-key ctrl+shift+c   # com modificadores (ctrl, shift, alt)
send-text .todo         # digita no app em foco
expect-file settings.lua "nm-applet"   # um arquivo do teste contém o texto
key Return              # tecla pelo nome do xkb (no menu Iniciar)
shot nome.png           # captura a tela
expect-png home/g.png 5 5 CC0000   # pixel de um PNG da pasta do teste (ex.: um print do grim)
expect-size home/g.png 402 332     # tamanho de um PNG da pasta do teste
expect nome.png 836 238 E81123   # pixel (x, y) em pixels físicos tem esta cor
```

Captura pelo protocolo num cenário: `exec clover-testclient --screencopy 400,300,50,50 --out cap.txt`
(ou `full`, mais `,nocursor`, `,wrongsize`, `,damage`); o arquivo recebe
`ready WxH RRGGBB RRGGBB` (cor do primeiro e do último pixel) ou `failed`.

A área de trabalho com ícones fica desligada nos cenários (`CLOVER_DESKTOP=0`, posto
pelo `ui-test.py`); o `42-desktop` liga com `env CLOVER_DESKTOP=1`.

O sistema nos cenários é falso (`CLOVER_SYSTEM_BACKEND=fake`): nada do computador é
lido nem mudado, e as ações viram linhas em `home/system.log`. Ele tem bateria e luz de
fundo; para testar sem elas, ponha `CLOVER_FAKE_BATTERY=0` ou `CLOVER_FAKE_BRIGHTNESS=0`
na frente do comando (`exec CLOVER_FAKE_BATTERY=0 clover-settings power`).

Os cenários antigos desligam o painel (`config return { panel = { enabled = false } }`)
para as coordenadas não dependerem dele; o `08-panel` testa o painel.

Para testar algo que só acontece no `--winit` sem abrir janela na tela, rode um
clover `--winit` **dentro** do clover sem tela, num cenário:
`exec clover --winit -c clover-files` (a janela dele aparece na captura, a 1 px da
esquerda e 31 px do topo). Um controle que se arrasta precisa de cenário com `down`,
`move` e `up`, não só `click`.

Dica: rode com `CLOVER_UI_KEEP=1`, abra a captura e use um editor de imagem para achar
as coordenadas e as cores.

### Ver o clover com os comandos de teste (opcional)

O modo de depuração também funciona na janela: `CLOVER_DEBUG_CTL=1 cargo run -p clover -- --winit`
e, em outro terminal:

```sh
echo "shot /tmp/clover.png" > $XDG_RUNTIME_DIR/clover-ctl-wayland-1
```

(o nome do socket aparece no log ao iniciar: `WAYLAND_DISPLAY=wayland-1`).

---

## 5. Como fazer mudanças comuns

**Novo atalho padrão**: acrescente a linha na lista certa em
`crates/clover-config/src/lib.rs` (`DEFAULT_FLOAT_KEYS`, `DEFAULT_TILING_KEYS`...) **e** no
`config_reference.lua`. O teste `default_file_matches_defaults` falha se os dois ficarem
diferentes — é de propósito.

**Nova ação** (o texto à direita do atalho): 1) acrescente a variante no `enum Action`
em `crates/clover-config/src/keys.rs`; 2) ensine o `Action::parse` a ler o texto (e um
caso no teste `action_parse`); 3) trate a ação no `match` de `crates/clover/src/actions.rs`.
O compilador avisa se faltar algum lugar.

**Nova opção no config.lua**: acrescente o campo na struct certa em
`crates/clover-config/src/lib.rs`, com o valor padrão no `impl Default`, e a linha
comentada no `config_reference.lua`.

**Nova cor do tema**: campo em `Colors` (`clover-config`), padrão, linha no
`config_reference.lua`, e use em `clover-draw`.

---

## 6. Versões, commits e documentos (regras 10–13)

- Versão `0.MINOR.PATCH` no `Cargo.toml` da raiz: **PATCH** sobe a cada mudança;
  **MINOR** = quantas etapas do plano já fecharam (decisão D6).
- Cada mudança: `tools/check.sh` passando → versão nova → `CHANGELOG.md` → marcar no
  `agents/PLAN.md` → auditoria em `agents/COMPLETED.md` → commit com a versão no título.
- Lições e armadilhas vão para `agents/NOTES.md`.

---

## 7. Problemas comuns

| Sintoma | Causa / solução |
|---------|-----------------|
| `cannot open /dev/dri/renderD128` nos testes | Seu usuário precisa estar no grupo `render` (`sudo usermod -aG render $USER`, depois sair e entrar). Outra placa: `CLOVER_HEADLESS_DEVICE=/dev/dri/renderD129`. |
| Atalho com Super não funciona no `--winit` | O desktop por baixo pegou a tecla. Use `mod = "Mod1"` (Alt) para testar. |
| App abre fora do clover | O app achou outro desktop: confira se ele é Wayland. Apps X11 ainda não funcionam (Xwayland é a etapa 2.6). |
| `--check-config` acusa erro | A mensagem diz o arquivo, a linha (erros de Lua) ou a opção inválida. |
