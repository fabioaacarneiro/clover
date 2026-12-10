//! Área de trabalho do Clover (decisão D27): os ícones da pasta Desktop por cima do
//! papel de parede, como no Windows 10 sem efeitos visuais.
//!
//! O clover inicia um por monitor: `clover-desktop --output <nome> [--primary]`. O
//! app abre na camada de fundo da tela (`clover_ui::run_layer`), atrás de todas as
//! janelas, e não pinta o fundo: o papel de parede do compositor aparece onde não há
//! ícone. Só o do monitor principal mostra os ícones (como no Windows).
//!
//! Partes:
//! - `app.rs`: o estado (`Desktop`), a leitura da pasta e o quadro;
//!   `mouse.rs`: clique, seleção, retângulo e arrastar; `keys.rs`: o teclado;
//!   `actions.rs`: abrir, renomear, lixeira, colar, desfazer e os comandos dos menus;
//!   `draw.rs`: os ícones, o retângulo e o campo de renomear; `dialogs.rs`: as caixas
//!   (apagar de vez, esvaziar a lixeira, abrir com, avisos);
//! - sem tela (testados): `grid.rs` (a grade e a ordem), `positions.rs` (o arquivo
//!   `desktop-icons.txt`), `selection.rs` (a ordem do Shift e o retângulo),
//!   `items.rs` (o que há na pasta), `menus.rs` (as linhas dos menus), `rename.rs`
//!   (renomear), `label.rs` (o nome em 2 linhas).

mod actions;
mod app;
mod dialogs;
mod draw;
mod grid;
mod items;
mod keys;
mod label;
mod menus;
mod mouse;
mod positions;
mod rename;
mod selection;

/// O que veio na linha de comando.
#[derive(Debug, Default, PartialEq)]
struct Args {
    /// O monitor (`None` = o clover escolhe).
    output: Option<String>,
    /// É o monitor principal (o que mostra os ícones).
    primary: bool,
}

/// Lê `--output <nome>` e `--primary`. Sem `--output` (rodado à mão), vale como
/// principal.
fn parse_args(args: &[String]) -> Args {
    let mut out = Args::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--output" => {
                out.output = args.get(index + 1).cloned();
                index += 1;
            }
            "--primary" => out.primary = true,
            other => eprintln!("clover-desktop: unknown argument {other}"),
        }
        index += 1;
    }
    if out.output.is_none() {
        out.primary = true;
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = parse_args(&args);
    let desktop = app::Desktop::new(args.primary);
    let options = clover_ui::LayerOptions {
        output: args.output,
        namespace: "clover-desktop".into(),
    };
    if let Err(e) = clover_ui::run_layer(desktop, options) {
        eprintln!("clover-desktop: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        parse_args(&list)
    }

    #[test]
    fn linha_de_comando() {
        assert_eq!(
            args(&["--output", "HDMI-A-1", "--primary"]),
            Args {
                output: Some("HDMI-A-1".into()),
                primary: true
            }
        );
        assert!(!args(&["--output", "DP-2"]).primary);
        assert!(args(&[]).primary, "rodado à mão: principal");
    }
}
