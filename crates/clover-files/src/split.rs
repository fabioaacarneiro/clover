//! Dividir um arquivo em partes (Actions → Split File) e juntar partes num arquivo só
//! (Actions → Merge Files), como no Explorer++. As partes se chamam `nome.001`,
//! `nome.002`... para juntar na ordem do nome.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// As unidades do tamanho das partes (a lista da caixa).
pub const UNITS: [(&str, u64); 3] = [("KB", 1024), ("MB", 1024 * 1024), ("GB", 1024 * 1024 * 1024)];

/// `"1.5"` em MB → bytes. `None` se não for um número maior que zero.
pub fn part_size(number: &str, unit: usize) -> Option<u64> {
    let value: f64 = number.trim().replace(',', ".").parse().ok()?;
    let multiplier = UNITS.get(unit)?.1 as f64;
    let bytes = (value * multiplier).round();
    (bytes >= 1.0).then_some(bytes as u64)
}

/// Quantas partes saem de um arquivo de `total` bytes.
pub fn part_count(total: u64, part: u64) -> u64 {
    if part == 0 {
        return 0;
    }
    total.div_ceil(part).max(1)
}

/// O nome da parte `number` (de 1): `video.mp4.001`.
pub fn part_name(file_name: &str, number: u64) -> String {
    format!("{file_name}.{number:03}")
}

/// O nome do arquivo juntado, pela primeira parte: `video.mp4.001` → `video.mp4`;
/// sem número no fim, `nome (merged)`.
pub fn merged_name(first_part: &str) -> String {
    if let Some((stem, number)) = first_part.rsplit_once('.') {
        let all_digits = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
        if all_digits && !stem.is_empty() {
            return stem.to_string();
        }
    }
    format!("{first_part} (merged)")
}

/// Divide `source` em partes de `part` bytes dentro de `dest_dir`. Não apaga nada se
/// uma parte já existir (devolve erro antes de escrever). Devolve as partes criadas.
pub fn split_file(source: &Path, part: u64, dest_dir: &Path) -> io::Result<Vec<PathBuf>> {
    if part == 0 {
        return Err(io::Error::other("the part size must be more than zero"));
    }
    let total = std::fs::metadata(source)?.len();
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let count = part_count(total, part);
    let mut parts = Vec::new();
    for number in 1..=count {
        let path = dest_dir.join(part_name(&name, number));
        if path.exists() {
            return Err(io::Error::other(format!(
                "{} already exists",
                part_name(&name, number)
            )));
        }
        parts.push(path);
    }
    let mut reader = BufReader::new(File::open(source)?);
    for path in &parts {
        // `take` lê no máximo o tamanho da parte; `create_new` nunca sobrescreve.
        let mut writer = BufWriter::new(File::create_new(path)?);
        io::copy(&mut (&mut reader).take(part), &mut writer)?;
        writer.flush()?;
    }
    Ok(parts)
}

/// Junta `parts` (na ordem dada) num arquivo novo `dest` (não sobrescreve). Devolve
/// o tamanho final.
pub fn merge_files(parts: &[PathBuf], dest: &Path) -> io::Result<u64> {
    let mut writer = BufWriter::new(File::create_new(dest)?);
    let mut total = 0;
    for part in parts {
        let mut reader = BufReader::new(File::open(part)?);
        total += io::copy(&mut reader, &mut writer)?;
    }
    writer.flush()?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contas_e_nomes() {
        assert_eq!(part_size("1", 0), Some(1024));
        assert_eq!(part_size("1,5", 1), Some(1024 * 1024 * 3 / 2));
        assert_eq!(part_size("0", 1), None);
        assert_eq!(part_size("abc", 1), None);
        assert_eq!(part_count(10, 4), 3);
        assert_eq!(part_count(8, 4), 2);
        assert_eq!(part_count(0, 4), 1);
        assert_eq!(part_name("a.zip", 7), "a.zip.007");
        assert_eq!(merged_name("a.zip.001"), "a.zip");
        assert_eq!(merged_name("a.zip"), "a.zip (merged)");
        assert_eq!(merged_name(".001"), ".001 (merged)");
    }

    #[test]
    fn divide_e_junta() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let data: Vec<u8> = (0..2500u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(d.join("big.bin"), &data).unwrap();
        let parts = split_file(&d.join("big.bin"), 1024, d).unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(std::fs::metadata(&parts[0]).unwrap().len(), 1024);
        assert_eq!(std::fs::metadata(&parts[2]).unwrap().len(), 452);
        assert!(d.join("big.bin.003").exists());
        // Dividir de novo: as partes já existem, nada é sobrescrito.
        assert!(split_file(&d.join("big.bin"), 1024, d).is_err());
        let total = merge_files(&parts, &d.join("joined.bin")).unwrap();
        assert_eq!(total, 2500);
        assert_eq!(std::fs::read(d.join("joined.bin")).unwrap(), data);
        // Juntar em cima de um arquivo que existe: erro.
        assert!(merge_files(&parts, &d.join("joined.bin")).is_err());
    }
}
