//! Gerenciador de arquivos do Clover, no arranjo do Explorer++ (decisão D25), com o
//! visual escuro e chapado do Windows 10: barra de menus, barra de botões, barra de
//! endereço, árvore de pastas à esquerda, abas em cima da lista de arquivos, painel
//! de detalhes e barra de status embaixo.
//!
//! Uso: `clover-files [pasta]` (sem pasta: o lugar da opção `files.start`) ou
//! `clover-files --properties <caminho>` (só a caixa de propriedades).
//!
//! Partes:
//! - `app.rs`: o estado (`Explorer`), navegar, abas e os comandos;
//!   `actions.rs`: abrir, renomear, nova pasta, lixeira, copiar/colar;
//!   `commands.rs`: as ações pedidas pela tela e os atalhos do teclado;
//!   `menu_items.rs`: os itens dos menus; `favorites.rs`: favoritos e programas;
//! - a tela, de cima para baixo: `toolbar.rs` (botões e endereço),
//!   `folders_pane.rs` (árvore), `tab_bar.rs` (abas), `file_view.rs` (a lista:
//!   `details_view.rs` no modo Details, `grid_view.rs` nos outros),
//!   `columns_dialog.rs` (escolher colunas), `folder_picker.rs` (Copy/Move To
//!   Folder), `properties.rs` (propriedades e permissões), `pattern_dialog.rs`
//!   (seleção por curinga e filtro),
//!   `bars.rs` (barras de favoritos, discos e programas), `bookmark_dialogs.rs`
//!   (favoritar e organizar), `program_dialog.rs` (botão de programa),
//!   as ferramentas: `search_dialog.rs` (busca), `file_tools.rs` (dividir, juntar,
//!   destruir), `folder_listing.rs` (salvar a listagem), `permissions_dialog.rs`
//!   (permissões e datas), `options.rs` (opções no `settings.lua`),
//!   `colors_dialog.rs` (cores por regra),
//!   `display_window.rs` (detalhes), `status_bar.rs`; `style.rs`: cores e medidas;
//!   `item_icons.rs`: o ícone de cada item; `check_box.rs`: o quadradinho de marcar;
//!   `choices.rs`: botões de opção lado a lado;
//! - sem tela (testados; os da biblioteca estão em `lib.rs`): `tab.rs` (uma aba), `tab_state.rs` (abas lembradas), `tree.rs` (a árvore de pastas),
//!   `view_mode.rs` (modos de visão e setas), `columns.rs` (colunas e textos),
//!   `arrange.rs` (ordenar e agrupar), `users.rs` (nomes dos donos), `undo.rs`
//!   (desfazer), `wildcard.rs` (nomes por curinga), `bookmarks.rs` (favoritos),
//!   `programs.rs` (botões de programas e o comando), `search.rs` (a busca),
//!   `attributes.rs` (pasta, oculto, link...), `color_rules.rs` (cores por regra),
//!   `split.rs` (dividir e juntar), `shred.rs` (destruir), `task.rs` (trabalho
//!   numa thread),
//!   `places.rs` (This PC, títulos, endereço), `listing.rs` (ler pastas),
//!   `selection.rs`, `ops.rs` (copiar e mover numa thread), `trash.rs` (a lixeira),
//!   `drives.rs` (os discos), `kinds.rs` e `icons.rs` (ícones do tema), `thumbs.rs`
//!   (miniaturas das fotos).

mod actions;
mod app;
mod arrange;
mod attributes;
mod bars;
mod bookmark_dialogs;
mod bookmarks;
mod check_box;
mod choices;
mod color_rules;
mod colors_dialog;
mod columns;
mod columns_dialog;
mod commands;
mod details_view;
mod display_window;
mod favorites;
mod file_tools;
mod file_view;
mod folder_listing;
mod folder_picker;
mod folders_pane;
mod grid_view;
mod item_icons;
mod menu_items;
mod options;
mod pattern_dialog;
mod permissions_dialog;
mod program_dialog;
mod programs;
mod properties;
mod search;
mod search_dialog;
mod shred;
mod split;
mod status_bar;
mod style;
mod tab;
mod tab_bar;
mod tab_state;
mod task;
mod toolbar;
mod tree;
mod users;
mod view_mode;
mod wildcard;

// Os módulos sem tela vêm da biblioteca (`lib.rs`); com este `use`, o resto do app
// continua a chamá-los por `crate::listing`, `crate::ops`...
use clover_files::{drives, icons, kinds, listing, ops, places, selection, thumbs, trash, undo};

use app::{Explorer, home_dir};

/// O que a linha de comando pede.
#[derive(Debug, PartialEq)]
enum Start {
    /// Abrir numa pasta (ou, sem nada, no lugar da opção `files.start`).
    Folder(Option<String>),
    /// `--properties <caminho>`: só a caixa de propriedades do item.
    Properties(String),
}

fn parse_args(args: &[String]) -> Start {
    match args {
        [flag, path, ..] if flag == "--properties" => Start::Properties(path.clone()),
        [folder, ..] => Start::Folder(Some(folder.clone())),
        [] => Start::Folder(None),
    }
}

/// Um caminho dado na linha de comando (relativo à pasta atual, `~` aceito).
fn full_path(arg: &str) -> std::path::PathBuf {
    let path = places::expand_home(arg, &home_dir());
    std::fs::canonicalize(&path).unwrap_or(path)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let explorer = match parse_args(&args) {
        Start::Folder(folder) => Explorer::new(folder.as_deref().map(full_path)),
        Start::Properties(arg) => {
            let path = full_path(&arg);
            let mut explorer = Explorer::new(path.parent().map(|p| p.to_path_buf()));
            explorer.properties_only = Some(path);
            explorer
        }
    };
    if let Err(e) = clover_ui::run(explorer) {
        eprintln!("clover-files: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn command_line() {
        assert_eq!(parse_args(&[]), Start::Folder(None));
        assert_eq!(parse_args(&args(&["/tmp"])), Start::Folder(Some("/tmp".into())));
        assert_eq!(
            parse_args(&args(&["--properties", "~/a.txt"])),
            Start::Properties("~/a.txt".into())
        );
    }
}
