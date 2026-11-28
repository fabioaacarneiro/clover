//! Cores e medidas do gerenciador de arquivos (Windows 10 escuro, chapado: sem
//! degradê nem sombra — decisão D7). Em pontos lógicos.

use clover_ui::Color;

/// Fundo das barras (menus, botões, endereço, abas, status, detalhes).
pub const BAR_BG: Color = Color::hex(0x202020);
/// Fundo da árvore de pastas e da lista de arquivos.
pub const PANE_BG: Color = Color::hex(0x191919);
/// Linhas que separam as partes.
pub const LINE: Color = Color::hex(0x2B2B2B);
pub const HEADER_LINE: Color = Color::hex(0x3F3F3F);
/// Mouse em cima, apertado e escolhido (linhas da lista, botões, abas).
pub const HOVER: Color = Color::hex(0x333333);
pub const PRESSED: Color = Color::hex(0x555555);
pub const SELECTED: Color = Color::hex(0x4D4D4D);
pub const SELECTED_HOVER: Color = Color::hex(0x5A5A5A);
pub const TEXT_COLOR: Color = Color::hex(0xFFFFFF);
pub const DIM_TEXT: Color = Color::hex(0xA0A0A0);
/// Ícone apagado (botão que não faz nada agora, como "voltar" sem histórico).
pub const DISABLED: Color = Color::hex(0x5A5A5A);

/// Tamanhos de texto.
pub const TEXT: f32 = 13.0;
pub const SMALL: f32 = 12.0;

/// Barra principal de botões: botões quadrados com ícone de 16.
pub const TOOLBAR_H: f32 = 30.0;
pub const TOOL_BUTTON: f32 = 28.0;
/// Barra de endereço.
pub const ADDRESS_H: f32 = 36.0;
/// Barra de abas.
pub const TAB_BAR_H: f32 = 28.0;
/// Barra de status.
pub const STATUS_H: f32 = 22.0;
/// Linhas da árvore e da lista em detalhes; cabeçalho das colunas.
pub const ROW_H: f32 = 22.0;
pub const HEADER_H: f32 = 24.0;
/// Ícone pequeno (árvore, lista, abas) e o grande do painel de detalhes.
pub const SMALL_ICON: f32 = 16.0;
pub const BIG_ICON: f32 = 48.0;
