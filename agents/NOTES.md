# Anotações do agente

Lições aprendidas e armadilhas. Ler antes de mexer numa área (regra 13).

## Geral
- O `CONTEXT.md` é a regra maior; `DECISIONS.md` registra os esclarecimentos (ex.: D3,
  "icewm" na regra 9 é i3wm).
- Testes nunca tocam a configuração real (`~/.config/olwm`): use `OLWM_CONFIG=/caminho`.

## Smithay 0.7
- `Fourcc::Abgr8888` = bytes R, G, B, A na memória (little-endian) — é o formato do
  `tiny_skia::Pixmap` (RGBA pré-multiplicado). Use esse ao criar `MemoryRenderBuffer`.
- O backend winit usa `Transform::Flipped180` na saída.

## olwm-draw
- `cosmic-text` 0.19 já corta com "…" (`Ellipsize::End(EllipsizeHeightLimit::Lines(1))`);
  o `draw` dele não respeita a largura por si: o `Text::draw` também corta os pixels.
- `tiny-skia` pré-multiplica; para comparar cores nos testes use `olwm_draw::pixel`
  (desfaz a pré-multiplicação).
