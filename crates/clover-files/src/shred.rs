//! Destruir arquivos (Actions → Destroy Files, como no Explorer++): escreve por cima
//! do conteúdo algumas vezes (bytes sorteados e, na última vez, zeros), troca o nome e
//! apaga, como o `shred -u`. Pastas: tudo o que tem dentro. Links: só o link sai (o
//! arquivo para onde ele aponta fica como está).
//!
//! Aviso honesto: em SSD e em sistemas de arquivos com cópia ao escrever (btrfs) ou
//! com diário de dados, cópias antigas do conteúdo podem ficar no disco mesmo assim.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Quantas vezes escrever por cima (as opções da caixa).
pub const PASSES: [(u32, &str); 3] = [
    (1, "1 pass (zeros)"),
    (3, "3 passes (random, random, zeros)"),
    (7, "7 passes (random, then zeros)"),
];

/// Bytes "sorteados" baratos (xorshift): não precisam ser seguros, só não ser o
/// conteúdo antigo.
struct Noise(u64);

impl Noise {
    fn fill(&mut self, buffer: &mut [u8]) {
        for byte in buffer.iter_mut() {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *byte = self.0 as u8;
        }
    }
}

/// Escreve por cima do arquivo `passes` vezes (a última com zeros), mandando cada
/// passada para o disco antes da próxima.
pub fn overwrite(path: &Path, passes: u32) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).open(path)?;
    let size = file.metadata()?.len();
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut noise = Noise(seed | 1);
    let mut buffer = vec![0u8; 64 * 1024];
    for pass in 1..=passes.max(1) {
        let zeros = pass == passes.max(1);
        file.seek(SeekFrom::Start(0))?;
        let mut left = size;
        while left > 0 {
            let chunk = left.min(buffer.len() as u64) as usize;
            if zeros {
                buffer[..chunk].fill(0);
            } else {
                noise.fill(&mut buffer[..chunk]);
            }
            file.write_all(&buffer[..chunk])?;
            left -= chunk as u64;
        }
        file.sync_all()?;
    }
    Ok(())
}

/// Destrói um item: arquivo (escreve por cima, renomeia, apaga), pasta (tudo dentro,
/// depois ela) ou link (só apaga o link).
pub fn destroy(path: &Path, passes: u32) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return std::fs::remove_file(path);
    }
    if meta.is_dir() {
        // A lista antes: renomear durante a leitura da pasta pode repetir itens.
        let items: Vec<PathBuf> = std::fs::read_dir(path)?.flatten().map(|i| i.path()).collect();
        for item in items {
            destroy(&item, passes)?;
        }
        return std::fs::remove_dir(hide_name(path)?);
    }
    if meta.is_file() {
        overwrite(path, passes)?;
        let hidden = hide_name(path)?;
        // Tamanho zero antes de apagar: o nome novo não conta quanto o arquivo tinha.
        File::create(&hidden)?;
        return std::fs::remove_file(hidden);
    }
    // Outros tipos (dispositivos, sockets): só apaga a entrada.
    std::fs::remove_file(path)
}

/// Troca o nome por zeros do mesmo tamanho (o nome antigo some da pasta). Devolve o
/// caminho novo.
fn hide_name(path: &Path) -> io::Result<PathBuf> {
    let Some(parent) = path.parent() else {
        return Ok(path.to_path_buf());
    };
    let length = path.file_name().map(|n| n.len()).unwrap_or(1).max(1);
    let mut name = "0".repeat(length);
    // Já existe um com esse nome: um a menos, até achar um livre.
    while parent.join(&name).exists() && name.len() > 1 {
        name.pop();
    }
    if parent.join(&name).exists() {
        return Ok(path.to_path_buf());
    }
    let hidden = parent.join(name);
    std::fs::rename(path, &hidden)?;
    Ok(hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escreve_zeros_por_cima() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.txt");
        std::fs::write(&path, vec![7u8; 100_000]).unwrap();
        overwrite(&path, 3).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert_eq!(data.len(), 100_000);
        assert!(data.iter().all(|b| *b == 0));
    }

    #[test]
    fn destroi_pasta_e_poupa_o_alvo_do_link() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("folder/inner")).unwrap();
        std::fs::write(d.join("folder/a.txt"), "aaa").unwrap();
        std::fs::write(d.join("folder/inner/b.txt"), "bbb").unwrap();
        std::fs::write(d.join("keep.txt"), "keep").unwrap();
        std::os::unix::fs::symlink(d.join("keep.txt"), d.join("folder/link")).unwrap();
        destroy(&d.join("folder"), 1).unwrap();
        assert!(!d.join("folder").exists());
        assert_eq!(std::fs::read_to_string(d.join("keep.txt")).unwrap(), "keep");
        // Nada de nomes de zeros sobrando.
        let left: Vec<_> = std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["keep.txt"]);
    }
}
