//! Núcleo do terminal do clover (regra 16), escrito do zero:
//!
//! - [`parser`]: bytes do programa → texto, controles e sequências de escape;
//! - [`terminal`] e `csi.rs`: o estado (telas, cursor, modos) e o que cada
//!   sequência faz;
//! - [`grid`] e [`cell`]: a grade de células e o histórico;
//! - [`sgr`]: cores e atributos (`ESC[1;31m`);
//! - [`keys`]: teclas, texto colado e mouse → bytes para o programa;
//! - [`selection`]: a seleção de texto com o mouse;
//! - [`pty`]: o pseudoterminal e o processo do shell;
//! - [`width`] e [`palette`]: largura dos caracteres e as 256 cores;
//! - [`boxdraw`]: molduras, blocos e setas do powerline desenhados por código.
//!
//! A janela (`src/main.rs` e `src/view.rs`) junta as partes e desenha as células
//! com o toolkit do clover. A configuração vem do `terminal.lua`
//! (`clover_config::terminal`).

pub mod boxdraw;
pub mod cell;
mod csi;
pub mod grid;
pub mod keys;
pub mod ligature;
pub mod palette;
pub mod parser;
pub mod pty;
pub mod selection;
pub mod sgr;
pub mod terminal;
pub mod width;

pub use terminal::Terminal;
