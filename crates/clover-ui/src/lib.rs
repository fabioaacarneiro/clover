//! Toolkit dos apps do clover (Configurações, arquivos, central de apps, terminal):
//! janelas Wayland e widgets no visual do Windows 10 escuro, no modo **imediato**
//! (decisão D14). Um app é um `impl App` com um método `ui` que descreve a tela:
//!
//! ```ignore
//! fn ui(&mut self, ui: &mut Ui) {
//!     ui.heading("Mouse");
//!     ui.toggle("Natural scrolling", &mut self.natural);
//!     if ui.button("Apply").clicked { self.save(); }
//! }
//! ```
//!
//! Partes:
//! - `input.rs`: o que aconteceu no teclado e no mouse;
//! - `ui.rs`: o núcleo (layout, interação, desenho);
//! - `widgets.rs`: botões, interruptores, campos, listas...;
//! - `window.rs`: a janela Wayland (smithay-client-toolkit) que roda o app;
//! - `clipboard.rs`: copiar e colar entre apps;
//! - `dnd.rs`: arrastar e soltar arquivos entre apps;
//! - `file_list.rs`: arquivos na área de transferência (o formato dos gerenciadores);
//! - `wrap.rs`: quebrar texto em linhas (parágrafos);
//! - `choosers.rs`: abas, menu suspenso e linha de árvore;
//! - `menus.rs`: barra de menus, menu de contexto e submenus (numa camada por cima);
//! - `hscroll.rs`: área com rolagem para os lados;
//! - `panels.rs`: painéis presos às bordas com divisor arrastável e a caixa de diálogo;
//! - `file_chooser.rs`: escolher um arquivo (como um diálogo, dentro da janela);
//! - `gpu.rs`: o desenho pela placa de vídeo (OpenGL ES; decisão D23).

mod choosers;
mod clipboard;
mod dnd;
pub mod field_edit;
pub mod file_chooser;
pub mod file_list;
mod fractional;
mod gpu;
mod hscroll;
pub mod input;
pub mod menus;
mod panels;
mod primary;
pub mod ui;
pub mod widgets;
pub mod window;
mod wrap;

pub use clipboard::{CopyRequest, PasteRequest};
pub use clover_config::{Color, Theme};
pub use file_chooser::{Choice, FileChooser};
pub use file_list::FileList;
pub use input::{ButtonEvent, Input, Key, KeyPress, MouseButton, TextEdit};
pub use menus::{MenuItem, MenuState};
pub use ui::{Memory, Rect, Response, Ui};
pub use window::{App, LayerOptions, Waker, run, run_layer};
