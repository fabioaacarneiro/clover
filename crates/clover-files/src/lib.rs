//! A parte sem tela do gerenciador de arquivos, como biblioteca: a área de trabalho
//! (`clover-desktop`, decisão D27) usa os mesmos módulos, sem copiar código.
//!
//! - `listing.rs`: ler pastas; `ops.rs`: copiar e mover numa thread;
//! - `trash.rs`: a lixeira; `undo.rs`: desfazer;
//! - `thumbs.rs`: miniaturas das fotos; `kinds.rs` e `icons.rs`: ícones do tema;
//! - `drives.rs`: os discos; `places.rs`: This PC, títulos e endereço;
//! - `selection.rs`: os itens escolhidos (clique, Ctrl, Shift, Ctrl+A).
//!
//! O app (`main.rs`) usa estes módulos pelo nome do crate (`clover_files::...`).

pub mod drives;
pub mod icons;
pub mod kinds;
pub mod listing;
pub mod ops;
pub mod places;
pub mod selection;
pub mod thumbs;
pub mod trash;
pub mod undo;
