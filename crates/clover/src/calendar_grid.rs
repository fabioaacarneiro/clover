//! A grade de um mês (6 semanas × 7 dias), como no calendário do relógio do Windows.
//! Só contas de data (com o `chrono`), sem desenho, para testar fácil.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// Um dia na grade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub date: NaiveDate,
    /// O dia é do mês mostrado (os de antes/depois aparecem mais apagados).
    pub in_month: bool,
}

/// As 42 casas do mês `month` de `year`, começando a semana em `week_start`.
pub fn month_grid(year: i32, month: u32, week_start: Weekday) -> Vec<Cell> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    // Quantos dias voltar até o começo da semana do dia 1.
    let back = (first.weekday().num_days_from_monday() + 7 - week_start.num_days_from_monday()) % 7;
    let start = first - Duration::days(back as i64);
    (0..42)
        .map(|i| {
            let date = start + Duration::days(i);
            Cell {
                date,
                in_month: date.month() == month,
            }
        })
        .collect()
}

/// As siglas dos dias da semana, a partir de `week_start` (em inglês, regra 15).
pub fn weekday_labels(week_start: Weekday) -> Vec<&'static str> {
    let mut day = week_start;
    let mut out = Vec::new();
    for _ in 0..7 {
        out.push(match day {
            Weekday::Mon => "Mo",
            Weekday::Tue => "Tu",
            Weekday::Wed => "We",
            Weekday::Thu => "Th",
            Weekday::Fri => "Fr",
            Weekday::Sat => "Sa",
            Weekday::Sun => "Su",
        });
        day = day.succ();
    }
    out
}

/// O mês anterior ou o seguinte.
pub fn shift_month(year: i32, month: u32, forward: bool) -> (i32, u32) {
    match (month, forward) {
        (12, true) => (year + 1, 1),
        (1, false) => (year - 1, 12),
        (m, true) => (year, m + 1),
        (m, false) => (year, m - 1),
    }
}

/// `"sunday"` ou `"monday"` (do `config.lua`) → dia da semana.
pub fn parse_week_start(name: &str) -> Weekday {
    match name.to_lowercase().as_str() {
        "monday" => Weekday::Mon,
        "saturday" => Weekday::Sat,
        _ => Weekday::Sun,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn november_2026() {
        // 1º de novembro de 2026 é um domingo.
        let grid = month_grid(2026, 11, Weekday::Sun);
        assert_eq!(grid.len(), 42);
        assert_eq!(grid[0].date, NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
        assert!(grid[0].in_month);
        assert_eq!(grid[29].date.day(), 30);
        assert!(!grid[30].in_month);
        // Começando na segunda, o domingo dia 1 fica na última coluna.
        let grid = month_grid(2026, 11, Weekday::Mon);
        assert_eq!(grid[6].date.day(), 1);
        assert!(!grid[0].in_month);
        assert_eq!(grid[0].date, NaiveDate::from_ymd_opt(2026, 10, 26).unwrap());
    }

    #[test]
    fn labels_and_months() {
        assert_eq!(weekday_labels(Weekday::Sun)[0], "Su");
        assert_eq!(
            weekday_labels(Weekday::Mon),
            vec!["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        );
        assert_eq!(shift_month(2026, 12, true), (2027, 1));
        assert_eq!(shift_month(2026, 1, false), (2025, 12));
        assert_eq!(shift_month(2026, 5, true), (2026, 6));
        assert_eq!(parse_week_start("Monday"), Weekday::Mon);
        assert_eq!(parse_week_start(""), Weekday::Sun);
    }
}
