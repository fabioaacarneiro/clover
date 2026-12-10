//! Os discos da tela This PC: o disco do sistema, os pendrives e as pastas de rede
//! montadas, cada um com o espaço livre (a barra azul do Explorador).
//!
//! - A lista vem do `/proc/self/mounts` (uma linha por montagem:
//!   `origem destino tipo opções 0 0`);
//! - o espaço, do `statvfs` (o mesmo que o `df` usa);
//! - o nome, do rótulo do disco (`/dev/disk/by-label`).
//!
//! Ler o espaço de uma pasta de rede pode demorar (o servidor pode não responder):
//! por isso a leitura roda numa thread, e a janela é avisada quando termina.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use clover_ui::Waker;

use crate::places::ROOT_NAME;

/// Uma linha do `/proc/self/mounts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// De onde vem (`/dev/nvme0n1p2`, `//servidor/pasta`...).
    pub source: String,
    /// Onde aparece (`/`, `/media/ana/PENDRIVE`...).
    pub target: PathBuf,
    /// O sistema de arquivos (`ext4`, `vfat`, `nfs`...).
    pub fstype: String,
}

/// Os grupos da tela This PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    /// Disco do computador ("Devices and drives").
    Local,
    /// Pendrive, cartão, HD externo (também em "Devices and drives").
    Removable,
    /// Pasta de outro computador ("Network locations").
    Network,
}

/// Um disco pronto para mostrar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub name: String,
    pub path: PathBuf,
    pub kind: DriveKind,
    /// Tamanho e espaço livre, em bytes.
    pub total: u64,
    pub free: u64,
}

/// Os tipos de sistema de arquivos que são pastas de rede.
const NETWORK_TYPES: [&str; 10] = [
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "smbfs",
    "fuse.sshfs",
    "fuse.rclone",
    "davfs",
    "fuse.davfs2",
    "9p",
];

/// Lê o texto do `/proc/self/mounts`.
pub fn parse_mounts(text: &str) -> Vec<Mount> {
    let mut mounts = Vec::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let (Some(source), Some(target), Some(fstype)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        mounts.push(Mount {
            source: unescape_octal(source),
            target: PathBuf::from(unescape_octal(target)),
            fstype: fstype.to_string(),
        });
    }
    mounts
}

/// O `/proc/self/mounts` escreve espaço e outros como `\040` (três dígitos em octal).
fn unescape_octal(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let digits = bytes.get(i + 1..i + 4);
        let is_octal =
            bytes[i] == b'\\' && digits.is_some_and(|d| d.iter().all(|c| (b'0'..=b'7').contains(c)));
        if is_octal && let Some(d) = digits {
            let value = (d[0] - b'0') as u32 * 64 + (d[1] - b'0') as u32 * 8 + (d[2] - b'0') as u32;
            out.push(value as u8);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Os nomes em `/dev/disk/by-label` escrevem espaço e outros como `\x20` (hexadecimal).
fn unescape_hex(text: &str) -> String {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hex = text
            .get(i + 2..i + 4)
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if bytes[i] == b'\\'
            && bytes.get(i + 1) == Some(&b'x')
            && let Some(value) = hex
        {
            out.push(value);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Em que grupo uma montagem aparece (`None`: não aparece, como `/boot`, `/proc` e os
/// pacotes snap).
pub fn kind_of(mount: &Mount) -> Option<DriveKind> {
    if NETWORK_TYPES.contains(&mount.fstype.as_str()) {
        return Some(DriveKind::Network);
    }
    let is_disk = mount.source.starts_with("/dev/") && !mount.source.starts_with("/dev/loop");
    if !is_disk {
        return None;
    }
    let target = &mount.target;
    if target.starts_with("/media") || target.starts_with("/run/media") {
        return Some(DriveKind::Removable);
    }
    if target == Path::new("/") || target.starts_with("/home") || target.starts_with("/mnt") {
        return Some(DriveKind::Local);
    }
    None
}

/// As montagens que viram discos, na ordem da tela: o sistema primeiro, depois os
/// outros discos, os removíveis e a rede. O mesmo disco montado duas vezes (as partes
/// de um btrfs, por exemplo) aparece uma vez só.
pub fn pick_drives(mounts: &[Mount]) -> Vec<(Mount, DriveKind)> {
    let mut picked: Vec<(Mount, DriveKind)> = Vec::new();
    for mount in mounts {
        let Some(kind) = kind_of(mount) else { continue };
        let repeated = kind != DriveKind::Network && picked.iter().any(|(m, _)| m.source == mount.source);
        if !repeated {
            picked.push((mount.clone(), kind));
        }
    }
    let order = |(mount, kind): &(Mount, DriveKind)| {
        let group = match kind {
            DriveKind::Local if mount.target == Path::new("/") => 0,
            DriveKind::Local => 1,
            DriveKind::Removable => 2,
            DriveKind::Network => 3,
        };
        (group, mount.target.clone())
    };
    picked.sort_by_key(order);
    picked
}

/// O nome mostrado: o rótulo do disco (ou o nome da pasta onde ele aparece) e, nos
/// discos fixos e de rede, onde ele fica: `Data (/mnt/data)`. O sistema é sempre
/// `Local Disk (/)`.
pub fn drive_name(mount: &Mount, kind: DriveKind, label: Option<&str>) -> String {
    if mount.target == Path::new("/") {
        return ROOT_NAME.to_string();
    }
    let folder = mount.target.file_name().map(|n| n.to_string_lossy().to_string());
    let name = label.map(str::to_string).or(folder).unwrap_or_default();
    match kind {
        DriveKind::Removable => name,
        _ => format!("{name} ({})", mount.target.display()),
    }
}

/// Tamanho com três algarismos, como o Explorador: `214 GB`, `13.9 TB`, `1.47 TB`.
pub fn short_size(bytes: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} bytes");
    }
    if value < 10.0 {
        format!("{value:.2} {}", units[unit])
    } else if value < 100.0 {
        format!("{value:.1} {}", units[unit])
    } else {
        format!("{value:.0} {}", units[unit])
    }
}

/// O texto embaixo da barra: `214 GB free of 475 GB`.
pub fn free_text(free: u64, total: u64) -> String {
    format!("{} free of {}", short_size(free), short_size(total))
}

/// Quanto do disco está usado (0 a 1): o tamanho da parte azul da barra.
pub fn used_fraction(free: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.0;
    }
    (1.0 - free as f64 / total as f64).clamp(0.0, 1.0) as f32
}

/// O Explorador pinta a barra de vermelho quando falta espaço (mais de 90% usado).
pub fn almost_full(free: u64, total: u64) -> bool {
    used_fraction(free, total) > 0.9
}

// ---------------------------------------------------------------------
// Ler do sistema
// ---------------------------------------------------------------------

/// Os discos de agora (lê o sistema; pode demorar com pastas de rede). Nos testes
/// (`CLOVER_SYSTEM_BACKEND=fake`, decisão D17) é sempre o mesmo disco inventado: a tela
/// não depende dos discos da máquina.
pub fn read_drives() -> Vec<Drive> {
    if std::env::var("CLOVER_SYSTEM_BACKEND").is_ok_and(|v| v == "fake") {
        const GB: u64 = 1024 * 1024 * 1024;
        return vec![Drive {
            name: ROOT_NAME.to_string(),
            path: PathBuf::from("/"),
            kind: DriveKind::Local,
            total: 250 * GB,
            free: 100 * GB,
        }];
    }
    let text = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let labels = disk_labels();
    let mut drives = Vec::new();
    for (mount, kind) in pick_drives(&parse_mounts(&text)) {
        let Ok(stat) = rustix::fs::statvfs(&mount.target) else {
            continue;
        };
        let block = stat.f_frsize.max(1);
        let device = std::fs::canonicalize(&mount.source).unwrap_or_else(|_| PathBuf::from(&mount.source));
        let label = labels
            .iter()
            .find(|(dev, _)| *dev == device)
            .map(|(_, l)| l.as_str());
        drives.push(Drive {
            name: drive_name(&mount, kind, label),
            path: mount.target.clone(),
            kind,
            total: stat.f_blocks * block,
            free: stat.f_bavail * block,
        });
    }
    drives
}

/// Os rótulos dos discos: (o dispositivo, o rótulo).
fn disk_labels() -> Vec<(PathBuf, String)> {
    let Ok(dir) = std::fs::read_dir("/dev/disk/by-label") else {
        return Vec::new();
    };
    let mut labels = Vec::new();
    for item in dir.flatten() {
        if let Ok(device) = std::fs::canonicalize(item.path()) {
            labels.push((device, unescape_hex(&item.file_name().to_string_lossy())));
        }
    }
    labels
}

/// A leitura dos discos numa thread.
pub struct DriveScan {
    /// A última lista lida.
    pub list: Vec<Drive>,
    results: mpsc::Receiver<Vec<Drive>>,
    sender: mpsc::Sender<Vec<Drive>>,
    waker: Option<Waker>,
    /// Uma leitura em andamento (não começa outra).
    busy: bool,
}

impl Default for DriveScan {
    fn default() -> Self {
        Self::new()
    }
}

impl DriveScan {
    pub fn new() -> DriveScan {
        let (sender, results) = mpsc::channel();
        DriveScan {
            list: Vec::new(),
            results,
            sender,
            waker: None,
            busy: false,
        }
    }

    /// A janela abriu: já dá para avisá-la. Começa a primeira leitura.
    pub fn start(&mut self, waker: Waker) {
        self.waker = Some(waker);
        self.refresh();
    }

    /// Lê de novo (se não houver uma leitura em andamento).
    pub fn refresh(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let _ = sender.send(read_drives());
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }

    /// Recolhe a leitura terminada. `true` se chegou uma lista nova.
    pub fn collect(&mut self) -> bool {
        let mut changed = false;
        while let Ok(list) = self.results.try_recv() {
            self.busy = false;
            changed |= list != self.list;
            self.list = list;
        }
        changed
    }

    /// O disco montado em `path`, se houver.
    pub fn at(&self, path: &Path) -> Option<&Drive> {
        self.list.iter().find(|d| d.path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "\
sysfs /sys sysfs rw 0 0
/dev/nvme0n1p2 / btrfs rw,subvol=/@ 0 0
/dev/nvme0n1p1 /boot/efi vfat rw 0 0
/dev/nvme0n1p2 /home btrfs rw,subvol=/@home 0 0
/dev/loop3 /snap/core/1 squashfs ro 0 0
/dev/sdb1 /media/ana/MY\\040USB vfat rw 0 0
//nas/Produits /mnt/produits cifs rw 0 0
/dev/sda1 /mnt/data ext4 rw 0 0
tmpfs /run tmpfs rw 0 0
";

    #[test]
    fn le_as_montagens() {
        let mounts = parse_mounts(MOUNTS);
        assert_eq!(mounts.len(), 9);
        assert_eq!(mounts[5].target, PathBuf::from("/media/ana/MY USB"));
        assert_eq!(mounts[1].fstype, "btrfs");
    }

    #[test]
    fn escolhe_e_ordena_os_discos() {
        let picked = pick_drives(&parse_mounts(MOUNTS));
        let targets: Vec<String> = picked
            .iter()
            .map(|(m, _)| m.target.display().to_string())
            .collect();
        // Sem /boot/efi, snap, sysfs, tmpfs; o /home é o mesmo disco do /.
        assert_eq!(targets, ["/", "/mnt/data", "/media/ana/MY USB", "/mnt/produits"]);
        let kinds: Vec<DriveKind> = picked.iter().map(|(_, k)| *k).collect();
        use DriveKind::*;
        assert_eq!(kinds, [Local, Local, Removable, Network]);
    }

    #[test]
    fn nomes() {
        let mount = |source: &str, target: &str| Mount {
            source: source.into(),
            target: target.into(),
            fstype: "ext4".into(),
        };
        let root = mount("/dev/a", "/");
        assert_eq!(drive_name(&root, DriveKind::Local, Some("OS")), ROOT_NAME);
        let data = mount("/dev/b", "/mnt/data");
        assert_eq!(
            drive_name(&data, DriveKind::Local, Some("Backup")),
            "Backup (/mnt/data)"
        );
        assert_eq!(drive_name(&data, DriveKind::Local, None), "data (/mnt/data)");
        let usb = mount("/dev/c", "/media/ana/USB");
        assert_eq!(drive_name(&usb, DriveKind::Removable, Some("Fotos")), "Fotos");
        assert_eq!(unescape_hex("My\\x20Disk"), "My Disk");
    }

    #[test]
    fn tamanhos() {
        const GB: u64 = 1024 * 1024 * 1024;
        assert_eq!(short_size(214 * GB), "214 GB");
        assert_eq!(short_size(475 * GB), "475 GB");
        assert_eq!(short_size(1505 * GB), "1.47 TB");
        assert_eq!(short_size(14_233 * GB), "13.9 TB");
        assert_eq!(short_size(500), "500 bytes");
        assert_eq!(free_text(214 * GB, 475 * GB), "214 GB free of 475 GB");
        assert_eq!(used_fraction(25, 100), 0.75);
        assert_eq!(used_fraction(0, 0), 0.0);
        assert!(almost_full(5, 100));
        assert!(!almost_full(50, 100));
    }
}
