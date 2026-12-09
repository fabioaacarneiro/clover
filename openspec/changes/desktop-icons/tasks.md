# Tasks

## 1. Preparação

- [ ] 1.1 Separar o `clover-files` em `lib.rs` (módulos sem tela que a área de trabalho usa) e `main.rs` (o app), tirando a parte pura dos módulos com `impl Explorer` quando preciso, sem mudar o comportamento — verificar: `cargo test -p clover-files` e os cenários `32` a `38` passam
- [ ] 1.2 `clover-files --properties <caminho>` (só a caixa de propriedades) — verificar: teste do argumento e um passo de cenário abrindo as propriedades de um arquivo do `HOME` de teste
- [ ] 1.3 `clover-config`: a seção `desktop` (`icons`, `show_icons`, `icon_size`, `auto_arrange`, `align_to_grid`, `sort_by`, `show_trash`) e o `config_reference.lua` — verificar: testes de leitura (padrões e `config.lua` vencendo o `settings.lua`)

## 2. clover-ui na camada de fundo

- [ ] 2.1 `run_layer(app, LayerOptions)` com o `enum Surface { Window, Layer }` (camada `Background`, quatro bordas, zona −1, teclado `OnDemand`, monitor pelo nome) — verificar: o `clover-testclient` ou um cenário abre uma superfície na camada de fundo e o `clover` a lista no log
- [ ] 2.2 `App::clear_color() -> Option<Color>` no desenho em GL e em software (`None` = transparente) — verificar: teste de pixel em software, com o alfa 0 onde nada foi desenhado

## 3. Lógica pura do clover-desktop

- [ ] 3.1 Crate `clover-desktop` e `grid.rs` (`cell_size`, `cells`, `cell_at`, `cell_rect`, `nearest_free`, `auto_layout` com pastas primeiro e o Trash sempre o primeiro) — verificar: testes (grade 1920×1040 em médio; `nearest_free` pula células ocupadas; ordem por nome, tamanho, tipo e data)
- [ ] 3.2 `positions.rs` (ler e gravar `desktop-icons.txt`, com gravação atômica; célula fora da grade vai para `nearest_free`) — verificar: testes de ida e volta e de linha estragada ignorada
- [ ] 3.3 `selection.rs` (clique, Ctrl, Shift na ordem da grade, Ctrl+A, `rect_hits`, retângulo com Ctrl) — verificar: testes de cada regra da spec
- [ ] 3.4 `items.rs` (pasta Desktop por `XDG_DESKTOP_DIR` com reserva `~/Desktop` criada se faltar; escondidos de fora; Trash; `.desktop` com nome e ícone do app) e `menus.rs` (linhas dos menus com as marcas, os apagados e o menu do Trash) — verificar: testes com uma pasta temporária e das linhas dos menus

## 4. App clover-desktop

- [ ] 4.1 `app.rs`: desenho dos ícones (tema, miniaturas, nome em até 2 linhas, seleção sólida, foco pontilhado, recortado mais escuro) e releitura a cada 1 s — verificar: cenário do grupo 6 com captura
- [ ] 4.2 Seleção pelo mouse e teclado, retângulo de seleção (só contorno) e abrir (duplo clique ou Enter; pastas e Trash no `$file_manager`, arquivos no app padrão, `.desktop` roda o app) — verificar: cenário do grupo 6 (retângulo pega dois ícones; duplo clique na pasta abre o `clover-files` nela)
- [ ] 4.3 Arrastar: célula mais perto (ou ponto exato sem grade), posição guardada, soltar sobre pasta ou Trash, `auto_arrange`, e arrastar para e do `clover-files` pelo `dnd.rs` — verificar: cenário do grupo 6 confere a nova posição depois de reiniciar o app (`action kill` e reabrir) e o arquivo movido para dentro da pasta
- [ ] 4.4 Renomear no lugar (F2, nome sem a extensão selecionado, aviso de nome repetido), Delete, Shift+Delete com confirmação, Ctrl+Z, Ctrl+C/X/V e F5 — verificar: cenário do grupo 6 com `expect-file` e `exec test -e`
- [ ] 4.5 Menus do botão direito (vazio, ícone e Trash) com as ações, New > Folder abrindo o renomear, View e Sort by gravando no `settings.lua` e apagados quando fixados no `config.lua` — verificar: cenário do grupo 6 (`expect-file settings.lua icon_size = "large"`)

## 5. Compositor

- [ ] 5.1 Nova decisão D26 no `agents/DECISIONS.md` e o clover iniciando um `clover-desktop --output <nome>` por monitor (`--primary` no primeiro), parando ao tirar o monitor e reiniciando o que cair (no máximo um a cada 5 s), só com `desktop.icons = true` — verificar: testes da regra de reinício (pura) e cenário com dois monitores sem tela contando dois processos
- [ ] 5.2 `tools/install.sh` instalando o `clover-desktop` e o `DEVELOPMENT.md` explicando o app — verificar: `bash -n tools/install.sh` e leitura do trecho

## 6. Testes de tela e fechamento

- [ ] 6.1 Cenário `tests/ui/42-desktop.scn` (`HOME` de teste com `Desktop/Projects`, `Desktop/notes.txt` e uma imagem): ícones e grade, seleção e retângulo, abrir pasta, arrastar e reiniciar, soltar sobre pasta, renomear, lixeira e Ctrl+Z, colar, menus e View > Large icons — verificar: o cenário passa e as capturas foram conferidas
- [ ] 6.2 Fechamento: reler `agents/*.md`; marcar a 16.3 e a etapa 16 no `agents/PLAN.md` (a MINOR sobe, D6); `tools/check.sh` passando; versão `0.14.0`; entrada no `CHANGELOG.md` (com como desligar a área de trabalho); linhas no `agents/COMPLETED.md` (16.3 e "Etapa 16 concluída"); lições no `agents/NOTES.md`; commit `... (v0.14.0)` — verificar: `tools/check.sh` com saída 0 e `git log -1`

## Workflow follow-up

- Depois do commit: `openspec archive desktop-icons` para levar a spec `desktop` para `openspec/specs/`.
