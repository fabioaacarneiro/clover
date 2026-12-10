//! A seleção na área de trabalho. As regras de clique, Ctrl, Shift e Ctrl+A são as
//! do gerenciador de arquivos (`clover_files::selection`); aqui ficam só as partes da
//! grade: a ordem dos ícones para o Shift e o retângulo de seleção.

use clover_files::selection::Selection;
use clover_ui::Rect;

/// Os nomes na ordem da grade (de cima para baixo, coluna por coluna), que é a ordem
/// do Shift+clique. `places`: o nome e o retângulo de cada ícone.
pub fn grid_order(places: &[(String, Rect)]) -> Vec<String> {
    let mut sorted: Vec<&(String, Rect)> = places.iter().collect();
    sorted.sort_by(|a, b| {
        let column = a.1.x.total_cmp(&b.1.x);
        column.then(a.1.y.total_cmp(&b.1.y))
    });
    sorted.into_iter().map(|(name, _)| name.clone()).collect()
}

/// O retângulo entre o ponto onde o arrasto começou e onde o mouse está (qualquer
/// direção).
pub fn drag_rect(start: (f32, f32), now: (f32, f32)) -> Rect {
    let x = start.0.min(now.0);
    let y = start.1.min(now.1);
    Rect::new(x, y, (start.0 - now.0).abs(), (start.1 - now.1).abs())
}

/// Os dois retângulos se tocam.
fn touches(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Os nomes dos ícones que o retângulo de seleção toca.
pub fn rect_hits(selection_rect: Rect, places: &[(String, Rect)]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, rect) in places {
        if touches(selection_rect, *rect) {
            out.push(name.clone());
        }
    }
    out
}

/// Soltou o retângulo: escolhe o que ele tocou; com Ctrl, soma à seleção que havia.
pub fn apply_rect(selection: &mut Selection, hits: &[String], ctrl: bool) {
    if !ctrl {
        selection.clear();
    }
    selection.change_many(hits, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Vec<(String, Rect)> {
        vec![
            ("c".into(), Rect::new(76.0, 0.0, 76.0, 100.0)),
            ("b".into(), Rect::new(0.0, 100.0, 76.0, 100.0)),
            ("a".into(), Rect::new(0.0, 0.0, 76.0, 100.0)),
        ]
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ordem_da_grade_e_por_coluna() {
        assert_eq!(grid_order(&places()), names(&["a", "b", "c"]));
    }

    #[test]
    fn clique_ctrl_e_shift_na_ordem_da_grade() {
        let order = grid_order(&places());
        let mut selection = Selection::default();
        selection.click(&order, "a", false, false);
        assert!(selection.contains("a") && selection.len() == 1);
        selection.click(&order, "c", true, false);
        assert_eq!(selection.len(), 2);
        selection.click(&order, "c", true, false);
        assert!(!selection.contains("c"));
        // Shift: do último clique sem Shift (a) até c, na ordem da grade.
        selection.click(&order, "a", false, false);
        selection.click(&order, "c", false, true);
        assert_eq!(selection.names_in(&order), names(&["a", "b", "c"]));
        selection.clear();
        assert!(selection.is_empty());
        selection.select_all(&order);
        assert_eq!(selection.len(), 3);
    }

    #[test]
    fn retangulo_em_qualquer_direcao() {
        assert_eq!(
            drag_rect((50.0, 80.0), (10.0, 20.0)),
            Rect::new(10.0, 20.0, 40.0, 60.0)
        );
    }

    #[test]
    fn retangulo_pega_o_que_toca() {
        let hits = rect_hits(Rect::new(10.0, 50.0, 20.0, 100.0), &places());
        assert_eq!(hits, names(&["b", "a"]));
        assert!(rect_hits(Rect::new(300.0, 300.0, 5.0, 5.0), &places()).is_empty());
    }

    #[test]
    fn retangulo_com_ctrl_soma() {
        let order = grid_order(&places());
        let mut selection = Selection::default();
        selection.click(&order, "c", false, false);
        apply_rect(&mut selection, &names(&["a", "b"]), true);
        assert_eq!(selection.len(), 3);
        apply_rect(&mut selection, &names(&["a"]), false);
        assert_eq!(selection.names_in(&order), names(&["a"]));
    }
}
