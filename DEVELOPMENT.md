# Guia de desenvolvimento do olwm

Como compilar, rodar, testar e mexer no olwm. Escrito para quem está começando em
Rust: onde dá, compara com Go. O código segue a regra 18 (legível para iniciantes):
veja as diretrizes em `agents/DECISIONS.md`, decisão D11.

As regras do projeto estão em [`agents/CONTEXT.md`](agents/CONTEXT.md) (a regra maior),
as decisões em [`agents/DECISIONS.md`](agents/DECISIONS.md) e o andamento em
[`agents/PLAN.md`](agents/PLAN.md) e [`agents/COMPLETED.md`](agents/COMPLETED.md).

---

## 1. O que é cada pasta

```
olwm/
├── agents/                 regras, plano, completude, decisões e anotações (ler sempre)
├── crates/
│   ├── olwm/               o compositor (o "window manager")
│   ├── olwm-appcenter/     central de apps (gerenciador de pacotes da distro)
│   ├── olwm-apps/          apps instalados (.desktop) e ícones dos temas
│   ├── olwm-config/        leitura do config.lua, settings.lua e terminal.lua
│   ├── olwm-draw/          desenho: retângulos, texto, ícones, barra de título
│   ├── olwm-files/         gerenciador de arquivos
│   ├── olwm-greeter/       tela de login (fala com o greetd)
│   ├── olwm-settings/      Configurações
│   ├── olwm-system/        rede, Bluetooth, som, bateria, contas, PAM (pelas ferramentas do sistema)
│   ├── olwm-terminal/      terminal (núcleo escrito do zero + a janela)
│   ├── olwm-polkit/        agente do polkit: a janela da senha de administrador (D22)
│   ├── olwm-testclient/    app mínimo usado nos testes (uma janela de cor sólida; `--layer` = superfície do layer-shell)
│   ├── olwm-tray/          bandeja (StatusNotifierItem pelo D-Bus); exemplos: tray_testitem, tray_dump
│   └── olwm-ui/            toolkit dos apps (modo imediato, como o egui)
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

### Dentro do compositor (`crates/olwm/src/`)

| Arquivo | O que faz |
|---------|-----------|
| `main.rs` | Lê os argumentos, cria o estado, escolhe o backend e roda o laço de eventos. Tem no topo a lista "onde está o quê". |
| `state.rs` | A struct `Olwm`: todo o estado (janelas, teclado, configuração...) e o foco. |
| `backend/` | Onde desenhar: `winit.rs` (janela no seu desktop), `headless.rs` (GPU, sem tela, para testes) e `drm.rs` (direto nos monitores, a sessão de verdade). |
| `handlers/` | Respostas aos protocolos Wayland (o que fazer quando um app pede algo). `layer_shell.rs`: barras, avisos e lançadores de terceiros (waybar, mako, wofi). |
| `input.rs` | Teclado e mouse: cliques, foco, barra de título, bordas. |
| `bindings.rs` | Atalhos prontos para comparar com as teclas apertadas. |
| `actions.rs` | O que cada atalho faz (`kill`, `maximize toggle`...). |
| `window_data.rs` | O que o olwm guarda em cada janela (e perguntas como "está maximizada?"). |
| `decorations.rs` | Moldura: barra de título, borda e "o que há sob o mouse". |
| `float_ops.rs` | Modo float: posicionar, maximizar, minimizar, fechar. |
| `grabs.rs` | Arrastar (mover) e redimensionar com o mouse. |
| `snap.rs` | Aero Snap: encaixar nas metades/quartos da tela (arrastando ou `Super+←/→`). |
| `tiling.rs` | A árvore de containers do i3 — só lógica, sem Smithay, com muitos testes. |
| `tiling_ops.rs` | Liga a árvore às janelas: arranjar, trocar float ⇄ tiling, ações do i3, barras do tiling. |
| `workspaces.rs` | Workspaces 1 a 10 (nos dois modos). |
| `render.rs` | Monta a lista do que desenhar em cada quadro. |
| `list_render.rs` | As peças do olwm (barras, painel, menus) pela placa de vídeo: a lista de desenho do `olwm-draw` vira retângulos e texturas guardadas (D23). |
| `panel.rs` | O painel (barra de tarefas): itens, cliques, relógio, ícones dos apps. |
| `calendar.rs` + `calendar_grid.rs` | O calendário do relógio (desenho/cliques; a grade do mês é lógica pura). |
| `start_menu.rs` | O menu Iniciar: abrir/fechar, busca, teclas, cliques, desenho. |
| `start_menu_layout.rs` | Medidas e regras do menu (linhas A–Z, o que há sob o mouse), sem Smithay. |
| `wallpaper.rs` | Papel de parede: o mesmo em todos, um por monitor ou panorâmico. |
| `system_status.rs` | Lê rede/Bluetooth/volume/bateria em segundo plano para o painel. |
| `volume_flyout.rs` | O controle de volume que abre acima do painel. |
| `outputs.rs` | Regras dos monitores sem hardware (resolução, posição, mouse dentro das telas). |
| `cursor.rs` | A seta do mouse na sessão de verdade. |
| `xwayland.rs` | Apps X11: inicia o `xwayland-satellite` e passa o `DISPLAY` aos apps. |
| `lock.rs` | O bloqueio de tela (senha pelo PAM, em segundo plano). |
| `config_watch.rs` | Relê o `config.lua` sozinho quando o arquivo muda. |
| `debug.rs` | Comandos de teste (captura de tela, mover o mouse, clicar). |

### Conceitos do Smithay que aparecem no código

- **Display / cliente**: o olwm é o servidor Wayland; cada app é um cliente que fala com
  ele por um socket (`$XDG_RUNTIME_DIR/wayland-N`).
- **Surface (`WlSurface`)**: a "folha" onde o app desenha. Uma janela é uma surface com o
  papel de *toplevel* (protocolo xdg-shell). Menus são *popups*.
- **Commit**: o app avisa "terminei este quadro". É aí que o olwm descobre o tamanho novo.
- **Configure**: o olwm avisa o app "seu tamanho/estado agora é este" (maximizada, ativa...).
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
| `struct` + `impl Olwm { fn ... }` | `struct` + métodos `func (o *Olwm) ...` |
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
cargo run -p olwm -- --help     # opções do olwm
```

Ver o olwm funcionando, **numa janela dentro do seu desktop**:

```sh
cargo run -p olwm -- --winit -c olwm-testclient
cargo run -p olwm -- --winit -c konsole       # qualquer app Wayland
```

`-c COMANDO` abre um programa assim que o olwm sobe (pode repetir). Dentro do olwm:
`Alt+F4` fecha, `Super+Up` maximiza, `Mod+Shift+t` troca float ⇄ tiling (o arranjo do
tiling ainda está sendo feito), `Mod+Shift+c` relê a configuração.

> Dica: no modo janela, o seu desktop pode "pegar" a tecla Super antes do olwm. Para
> testar atalhos, use outra tecla principal no config de teste: `general = { mod = "Mod1" }`.

### Sessão de verdade (direto nos monitores)

Ainda em teste: **use primeiro numa TTY livre**, não no lugar da sua sessão de todo dia.

1. Compile em modo rápido: `cargo build --release`.
2. Troque para um console de texto (`Ctrl+Alt+F3`) e entre com seu usuário.
3. Rode: `~/Proyectos/Fabio/olwm/target/release/olwm -c konsole 2> /tmp/olwm.log`
   (sem estar dentro de outro desktop, o olwm escolhe sozinho a sessão de verdade;
   `--drm` força).
4. Para sair: `Mod+Shift+e` (Super+Shift+E). Para voltar ao seu desktop sem sair:
   `Ctrl+Alt+F1`/`F2` (o número do console dele); voltar ao olwm: `Ctrl+Alt+F3`.
5. Se algo der errado, o log fica em `/tmp/olwm.log` — me mande o final dele.

Precisa do seu usuário nos grupos `video`/`input` ou do `seatd`/`logind` (o normal
num Debian com desktop). Monitores: `outputs` no `config.lua` (resolução, escala,
posição, ligar/desligar). Para aparecer na tela de login: `tools/install.sh`.

**Pela tela de login** (instalado), a sessão é o `olwm-session`: o log do olwm e dos
apps que ele abre fica em `~/.local/state/olwm/session.log` (o da sessão anterior em
`session.log.old`). É o primeiro lugar a olhar quando algo não abre.

**Bandeja:** cada cenário roda num `dbus-daemon` só dele (o executor sobe e derruba),
então os testes nunca encostam no D-Bus da sua sessão. Para ver o que a bandeja enxerga:
`dbus-run-session -- target/debug/examples/tray_dump` (com
`target/debug/examples/tray_testitem AA0000` no mesmo barramento). No `--winit` a
bandeja não liga (o nome dela é do desktop por baixo).

Diferenças da sessão de verdade que os testes sem tela **não** pegam:
- quem desenha a seta do mouse é o olwm, num quadro novo: o que mexe na seta tem
  que pedir desenho (`dirty`); nos cenários, a captura desenha sempre;
- apps iniciados pelo D-Bus/systemd (gnome-terminal, Nautilus) não são filhos do
  olwm: o ambiente vai para eles pelo `dbus-update-activation-environment`
  (`session_env.rs`, só na sessão de verdade).

---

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

A tela de login é do olwm (`olwm --greeter` + `olwm-greeter`), mas quem confere a
senha e abre a sessão é o **greetd** (decisão D18; `sudo apt install greetd`). Exemplo
de configuração em `data/greetd/config.toml`; a sessão do olwm é o script
`data/olwm-session` (instalação completa na etapa 13). Testar a tela sem tela:
`tools/ui-test.py greeter` (modo `OLWM_GREETER_FAKE=1`: contas inventadas, senha `test`).

### Apps X11

Programas antigos (só X11) rodam pelo `xwayland-satellite` (decisão D12), um programa
à parte que o olwm inicia sozinho se ele estiver no `PATH`. O Debian não tem pacote;
para compilar e instalar no seu usuário (precisa de `clang` e `libxcb-cursor-dev`):

```sh
cargo install --locked --git https://github.com/Supreeeme/xwayland-satellite
```

Desligar: `general = { xwayland = false }`. O log do olwm mostra
`X11 apps on DISPLAY=:N` quando funcionou.

### Terminal (`olwm-terminal`)

Terminal próprio (regra 16, decisão D19), com o núcleo escrito do zero em
`crates/olwm-terminal/src/`: `parser.rs` (bytes → ações), `terminal.rs` e `csi.rs`
(o que cada sequência faz), `grid.rs` (linhas e histórico), `keys.rs` (teclas e mouse →
bytes), `pty.rs` (o shell), `selection.rs` (seleção), `boxdraw.rs` (molduras e blocos
desenhados por código). A janela é `main.rs` + `view.rs` (desenho célula por
célula, com cache dos caracteres). Configuração em `~/.config/olwm/terminal.lua`
(`olwm-terminal --write-default-config` cria o arquivo comentado).

```sh
cargo run -p olwm -- --winit -c olwm-terminal        # ver dentro do olwm
cargo test -p olwm-terminal                           # núcleo (sem janela)
tools/ui-test.py terminal                             # cenário sem tela
```

Para entender uma sequência que um programa manda, procure o nome dela (CUP, ED,
DECSET...) nos comentários de `csi.rs`.

Copiar e colar (todos os apps): `ui.copy(texto)` e `ui.request_paste()`; o texto
colado chega em `ui.input().pasted` num quadro seguinte (`crates/olwm-ui/src/clipboard.rs`).
Campo de senha: `ui.password_input(...)`.

### Fazer um app com o `olwm-ui`

```rust
use olwm_ui::{App, Ui};

#[derive(Default)]
struct Mouse { natural: bool, speed: f64 }

impl App for Mouse {
    fn title(&self) -> String { "Mouse".into() }
    fn app_id(&self) -> String { "olwm-mouse".into() }
    fn ui(&mut self, ui: &mut Ui) {
        ui.padding(24.0);
        ui.heading("Mouse");
        ui.toggle("Natural scrolling", &mut self.natural);
        ui.slider("Speed", &mut self.speed, -1.0, 1.0);
        if ui.accent_button("Apply").clicked { /* salvar */ }
    }
}

fn main() { olwm_ui::run(Mouse::default()).unwrap(); }
```

Todos os widgets: `cargo run -p olwm-ui --example gallery` (dentro do olwm).

## 3. Configuração

```sh
cargo run -p olwm -- --write-default-config   # cria ~/.config/olwm/config.lua (+ config-reference.lua)
cargo run -p olwm -- --check-config           # confere o arquivo e os atalhos
```

Para testar outra configuração sem mexer na sua: `OLWM_CONFIG=/tmp/teste.lua`.

Há duas camadas por cima dos padrões (decisão D15): o `settings.lua`, que o app
de Configurações grava, e o seu `config.lua`, que **sempre vence**. O `config.lua`
inicial vem quase vazio, com exemplos; todas as opções estão no `config-reference.lua`
ao lado dele.

Salvou o arquivo, o olwm aplica sozinho em até 1 segundo (erro no arquivo: ele
avisa no log e segue com os padrões). O arquivo é Lua e **retorna uma tabela**; o que você não escrever usa o padrão. Exemplo:

```lua
return {
  general = { mode = "tiling", terminal = "olwm-terminal" },
  theme = { colors = { titlebar_active = "#101010" } },
  keys = {
    tiling = { ["Mod+Return"] = "exec olwm-terminal", ["Mod+h"] = false }, -- false desliga
  },
}
```

O modelo completo, com todas as opções comentadas, está em
[`crates/olwm-config/src/config_reference.lua`](crates/olwm-config/src/config_reference.lua).

---

## 4. Testar

### Tudo de uma vez (antes de cada commit)

```sh
tools/check.sh
```

Roda, nesta ordem: formatação (`cargo fmt`), lints (`cargo clippy`, avisos viram
erros), testes unitários (`cargo test`), a instalação numa pasta temporária
(`tools/test-install.sh`) e os testes de interface (`tools/ui-test.py`).
Termina com `==> OK`. Para pular os de interface: `OLWM_SKIP_UI=1 tools/check.sh`.

### Testes unitários

Ficam no fim de cada arquivo, num bloco `#[cfg(test)] mod tests` (como os `_test.go`, só
que no mesmo arquivo). Rodar só um crate ou um teste:

```sh
cargo test -p olwm-config
cargo test -p olwm hits          # testes com "hits" no nome
```

### Testes de interface (sem tela — regra 17)

```sh
tools/ui-test.py            # todos os cenários
tools/ui-test.py hidpi      # só os que têm "hidpi" no nome
OLWM_UI_KEEP=1 tools/ui-test.py   # guarda as capturas em target/ui-test/<cenário>/
```

O que acontece: o olwm sobe com `--headless` (desenha na GPU pelo
`/dev/dri/renderD128`, **sem abrir janela nenhuma**), com uma pasta temporária própria
(`XDG_RUNTIME_DIR`) e um `config.lua` próprio. O cenário abre apps, mexe o mouse,
tira capturas e confere a cor de pixels. Nada aparece na sua tela e nada toca na sua
configuração. Os apps de teste rodam com um `HOME` temporário (nunca veem nem mexem nos seus
arquivos). Os apps instalados no seu computador também não entram: o menu Iniciar
dos testes só tem os apps de teste (linhas `app`). Se um cenário falha, as capturas e o `olwm.log` ficam em
`target/ui-test/<cenário>/` para você ver.

Precisa do Pillow para conferir pixels (`sudo apt install python3-pil`); sem ele, as
linhas `expect` são puladas com um aviso.

### Escrever um cenário novo

Crie `tests/ui/NN-nome.scn`. Uma linha por comando:

```
# comentário
env OLWM_HEADLESS_SIZE=1280x800     # (opcional, no começo) tamanho da tela
env OLWM_HEADLESS_SCALE=1.25        # (opcional) escala
env OLWM_HEADLESS_OUTPUTS=2         # (opcional) monitores lado a lado (a captura junta todos)
env OLWM_HEADLESS_CURSOR=1          # (opcional) desenha a seta do mouse
config return { general = { mode = "tiling" } }   # (opcional) config de teste
app atom|Atom|olwm-testclient --title Atom          # (opcional) app de teste no menu
args --greeter                                      # (opcional) opções a mais para o olwm
mkdir Documents                                     # (opcional) pasta no HOME de teste
touch notes.txt                                     # (opcional) arquivo no HOME de teste
write terminal.lua return { font_size = 15 }        # (opcional) arquivo com conteúdo na pasta do teste
png wall.png 400 200 AA0000 0000AA                  # (opcional) imagem de teste; no config: "$RUNTIME/wall.png"

exec olwm-testclient --title "A" --color 336699 --size 400x300
sleep 1.0
move 820 250            # mouse em (x, y), em pontos lógicos
down                    # aperta o botão esquerdo
up                      # solta
click                   # aperta e solta
action maximize toggle  # roda uma ação de atalho (mesmo texto do config.lua)
rewrite-config return { ... }   # troca o config.lua no meio (testa a recarga)
type ble                # digita no menu Iniciar aberto
hold-mod / release-mod  # finge segurar/soltar o Alt (Alt+Tab com a lista)
expect-exit             # o olwm tem que terminar (ex.: login aceito na tela de login)
send-key Return         # aperta uma tecla de verdade no app em foco (nome do xkb)
send-key ctrl+shift+c   # com modificadores (ctrl, shift, alt)
send-text .todo         # digita no app em foco
expect-file settings.lua "nm-applet"   # um arquivo do teste contém o texto
key Return              # tecla pelo nome do xkb (no menu Iniciar)
shot nome.png           # captura a tela
expect nome.png 836 238 E81123   # pixel (x, y) em pixels físicos tem esta cor
```

Os cenários antigos desligam o painel (`config return { panel = { enabled = false } }`)
para as coordenadas não dependerem dele; o `08-panel` testa o painel.

Dica: rode com `OLWM_UI_KEEP=1`, abra a captura e use um editor de imagem para achar
as coordenadas e as cores.

### Ver o olwm com os comandos de teste (opcional)

O modo de depuração também funciona na janela: `OLWM_DEBUG_CTL=1 cargo run -p olwm -- --winit`
e, em outro terminal:

```sh
echo "shot /tmp/olwm.png" > $XDG_RUNTIME_DIR/olwm-ctl-wayland-1
```

(o nome do socket aparece no log ao iniciar: `WAYLAND_DISPLAY=wayland-1`).

---

## 5. Como fazer mudanças comuns

**Novo atalho padrão**: acrescente a linha na lista certa em
`crates/olwm-config/src/lib.rs` (`DEFAULT_FLOAT_KEYS`, `DEFAULT_TILING_KEYS`...) **e** no
`config_reference.lua`. O teste `default_file_matches_defaults` falha se os dois ficarem
diferentes — é de propósito.

**Nova ação** (o texto à direita do atalho): 1) acrescente a variante no `enum Action`
em `crates/olwm-config/src/keys.rs`; 2) ensine o `Action::parse` a ler o texto (e um
caso no teste `action_parse`); 3) trate a ação no `match` de `crates/olwm/src/actions.rs`.
O compilador avisa se faltar algum lugar.

**Nova opção no config.lua**: acrescente o campo na struct certa em
`crates/olwm-config/src/lib.rs`, com o valor padrão no `impl Default`, e a linha
comentada no `config_reference.lua`.

**Nova cor do tema**: campo em `Colors` (`olwm-config`), padrão, linha no
`config_reference.lua`, e use em `olwm-draw`.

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
| `cannot open /dev/dri/renderD128` nos testes | Seu usuário precisa estar no grupo `render` (`sudo usermod -aG render $USER`, depois sair e entrar). Outra placa: `OLWM_HEADLESS_DEVICE=/dev/dri/renderD129`. |
| Atalho com Super não funciona no `--winit` | O desktop por baixo pegou a tecla. Use `mod = "Mod1"` (Alt) para testar. |
| App abre fora do olwm | O app achou outro desktop: confira se ele é Wayland. Apps X11 ainda não funcionam (Xwayland é a etapa 2.6). |
| `--check-config` acusa erro | A mensagem diz o arquivo, a linha (erros de Lua) ou a opção inválida. |
