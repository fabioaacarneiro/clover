# Design

## Context

- O compositor já aceita superfícies `wlr-layer-shell` (`handlers/layer_shell.rs`). A ordem, da frente para o fundo, é: menus do clover, `Overlay`, painel, `Top`, janelas, `Bottom`, `Background`, papel de parede do clover. Uma superfície na camada `background` fica, então, em cima do papel de parede e embaixo de tudo o mais, e recebe o clique onde não há janela.
- O `clover-ui` só abre janelas `xdg_toplevel`. `window.rs::run(app)` cria a superfície com `XdgShell` (sctk 0.21), e o trait `App` tem `title`, `app_id`, `size`, `ui`, `tick` e `set_waker`. O desenhista em GL já limpa a tela com alfa 0 (`clear_color(0,0,0,0)`); o fundo preto vem do `ui` de cada app.
- O `clover-files` é só um binário: os módulos sem tela (`listing`, `ops`, `trash`, `undo`, `thumbs`, `kinds`, `item_icons`, `icons`, `programs`, `wildcard`, `places`) não podem ser usados por outro crate. A área de transferência de arquivos (`clover-ui/src/file_list.rs`) e o arrastar e soltar entre apps (`clover-ui/src/dnd.rs`) já estão no toolkit.
- O clover inicia programas com `spawn_child(cmd) -> Option<u32>` e sabe quando terminam (já faz isso para o `xwayland-satellite` e o agente do polkit).
- Os testes de tela (`tools/ui-test.py`) têm `HOME` temporário, `mkdir` e `touch` no começo, e `png home/...` para imagens.

## Goals / Non-Goals

**Goals:**
- A área de trabalho como um app comum do `clover-ui`, testável como os outros, sem código novo de desenho no compositor (D13 vale para painel e menus, não para isso; ver D26).
- Reaproveitar sem copiar: o `clover-desktop` usa os módulos do `clover-files` como biblioteca.
- A grade, a seleção, o retângulo, a célula mais perto e o arquivo de posições em funções puras com teste.

**Non-Goals:**
- Arrastar ícones entre monitores; ícones nos monitores secundários.
- Ícones "This PC", "Network" e "Control Panel" do Windows. Só o Trash, que tem uma função real.
- O papel de parede desenhado pelo app: continua no compositor, que já faz os modos e os vários monitores.
- New > Shortcut e o "Send to" do Windows.
- Rolagem: ícones que não cabem no monitor ficam fora da tela (como no Windows 10), e o "Auto arrange" com Sort by os põe de volta na ordem.

## Decisions

1. **D26 — app separado na camada `background`**, um processo por monitor.
   - O clover roda `clover-desktop --output <nome>` (e `--primary` no primeiro monitor da lista de saídas) para cada monitor, guarda o número do processo por monitor, mata o processo quando o monitor sai e reinicia o que cair (no máximo uma vez a cada 5 s, para um app quebrado não virar laço).
   - *Alternativa*: um processo com uma superfície por monitor. Descartada: o `clover-ui` teria que lidar com várias superfícies num app só, e cada processo por monitor é mais simples de ler (regra 18).
   - *Alternativa*: desenhar no compositor. Descartada pelo usuário: arquivos, área de transferência e arrastar já estão prontos nos apps.
2. **`clover-ui::run_layer(app, LayerOptions)`**, ao lado de `run`.
   - Usa o `LayerShell` do sctk: camada `Background`, presa às quatro bordas, zona exclusiva −1 (não empurra nada) e teclado `OnDemand`, para pegar o foco só quando clicada e não roubar o teclado das janelas. O monitor é escolhido pelo nome (`wl_output.name`, versão 4).
   - O resto do `Runner` (desenho, entrada, área de transferência, arrastar e soltar) é o mesmo. A diferença é só na criação da superfície e na resposta ao `configure`, e fica num `enum Surface { Window(Window), Layer(LayerSurface) }` com dois `match` curtos.
   - *Alternativa*: copiar o `window.rs` inteiro. Descartada pela duplicação grande.
3. **Fundo transparente**:
   - O `clover-desktop` não pinta o fundo. Onde não há ícone, o pixel tem alfa 0, e o compositor mostra o papel de parede por baixo.
   - Isso é composição comum, não efeito visual: nenhum pixel desenhado fica semitransparente (D7). O retângulo de seleção é só contorno, a seleção é cor sólida, e o texto vai em branco sem sombra, como no Windows 10 com "Use drop shadows for icon labels" desligado.
   - O desenho em software (`DrawList::paint`, a reserva e os testes de pixel) também precisa começar transparente: o `clover-ui` ganha `App::clear_color() -> Option<Color>`, que por padrão devolve o preto de hoje e no `clover-desktop` devolve `None`.
4. **`clover-files` como biblioteca**: `src/lib.rs` declara os módulos sem tela como `pub mod`, e o `main.rs` passa a usar `clover_files::...`.
   - Os módulos que tocam em `Explorer` ou `Ui` continuam só no binário.
   - Onde um módulo sem tela tem um `impl Explorer`, a parte pura é separada antes da mudança, por exemplo `item_icons` e `color_rules`. Só entra no `lib.rs` o que o `clover-desktop` usa, mais o que esses módulos chamam.
   - Ganha `clover-files --properties <caminho>`: abre só a caixa de propriedades, numa janela pequena.
5. **Módulos do `clover-desktop`**:
   - `main.rs`: argumentos, `run_layer`.
   - `app.rs`: estado, `ui` e `tick`.
   - `grid.rs` (puro): `cell_size(icon_size)`, `cells(area, cell) -> (colunas, linhas)`, `cell_at(point)`, `cell_rect(cell)`, `nearest_free(point, occupied)` e `auto_layout(items, sort_by)` (de cima para baixo e da esquerda para a direita).
   - `positions.rs` (puro mais arquivo): lê e grava `desktop-icons.txt`, uma linha `nome<TAB>coluna<TAB>linha` (ou `x<TAB>y` em pontos sem grade). O arquivo é gravado num temporário e renomeado.
   - `selection.rs` (puro): clique, Ctrl, Shift e o retângulo (`rect_hits`). Reaproveita a ideia do `clover-files::selection`, mas na ordem da grade.
   - `items.rs`: a lista da pasta mais o Trash e os `.desktop` (nome e ícone pelo `clover-apps`).
   - `menus.rs`: as linhas dos menus (puras) e as ações.
   - `rename.rs`: o campo no lugar do nome.
6. **Releitura da pasta**:
   - A cada 1 s no `tick`, compara a data de modificação da pasta e relê só se mudou. É o mesmo custo baixo do `clover-files` e não precisa de inotify.
   - Ícones novos vão para `nearest_free` a partir do começo da grade.
7. **Menus dentro do app**: os menus do `clover-ui` (`menus.rs`, a camada por cima usada pelo `clover-files`), abertos no ponto do clique. Os submenus View, Sort by e New abrem ao passar o mouse, como os do `clover-files`.
8. **Abrir com o app padrão**: a mesma função do `clover-files` (`programs` e `kinds`, pela biblioteca). Pastas e o Trash rodam `$file_manager` (`general.file_manager`) com o caminho, ou com `trash://`, que o `clover-files` já entende.
9. **Gravar as opções**: `clover_config::settings::save_one("desktop.icon_size", ...)` e `is_fixed` para apagar o que o usuário fixou (D15), igual ao `clover-files::options`.
10. **Primeiro plano**: quem clica na área de trabalho tira o foco das janelas. O compositor já trata o foco das superfícies `OnDemand` ao clicar. Super+D (mostrar a área de trabalho) funciona sem mudança, porque as janelas minimizam e a camada de fundo aparece.

## Risks / Trade-offs

- [Um processo a mais por monitor (memória)] → o app é pequeno: só desenha quando algo muda e relê a pasta a cada segundo. Quem não quer, usa `desktop.icons = false`.
- [Separar o `clover-files` em biblioteca pode quebrar o app] → a primeira tarefa faz só a separação, com os 38 cenários de tela e os testes passando, antes de qualquer código da área de trabalho.
- [Clique na área de trabalho no `--winit` e em testes] → os cenários usam o backend `--headless`, com monitor virtual, que também tem `wl_output` com nome.
- [Arrastar da área de trabalho para uma janela que está por cima] → o arrastar e soltar entre clientes já passa pelo compositor (`dnd.rs`), e a camada de fundo é um cliente como outro qualquer.
- [Ícone fora da tela depois de trocar a resolução] → ao ler as posições, uma célula fora da grade atual vai para `nearest_free`.

## Migration Plan

- `desktop.icons = true` por padrão: quem atualiza passa a ver os ícones da pasta Desktop. O CHANGELOG diz como desligar.
- `tools/install.sh` instala o binário novo. A sessão não muda, porque o clover inicia o app.

## Open Questions

(nenhuma: as escolhas que mudam o comportamento já foram feitas com o usuário; o resto ficou registrado acima)
