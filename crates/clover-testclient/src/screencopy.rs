//! Captura de tela pelo `wlr-screencopy`, para os testes do clover (sem janela):
//! `clover-testclient --screencopy X,Y,L,A[,nocursor][,wrongsize][,damage] --out ARQUIVO`
//! (ou `--screencopy full`, o monitor inteiro). `damage` usa o `copy_with_damage`
//! (o do compartilhamento de tela) e escreve `ready` só se receber algum `damage`.
//!
//! Escreve no ARQUIVO uma linha: `ready LxA RRGGBB RRGGBB` (tamanho, cor do primeiro
//! pixel e do pixel do meio) ou `failed`. Com `wrongsize`, o buffer mandado tem uma
//! linha a menos que o anunciado (o clover tem que recusar).
//!
//! O buffer é um arquivo em `XDG_RUNTIME_DIR`: o clover escreve nele pela memória
//! compartilhada, e o teste lê o arquivo depois (sem `mmap`).

use std::os::fd::AsFd;
use std::path::PathBuf;

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer, wl_output::WlOutput, wl_registry::WlRegistry, wl_shm, wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

/// O pedido lido da linha de comando.
struct Request {
    /// `None`: o monitor inteiro.
    region: Option<(i32, i32, i32, i32)>,
    with_cursor: bool,
    wrong_size: bool,
    with_damage: bool,
}

fn parse(spec: &str) -> Request {
    let parts: Vec<&str> = spec.split(',').collect();
    let numbers: Vec<i32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    let region = if numbers.len() == 4 {
        Some((numbers[0], numbers[1], numbers[2], numbers[3]))
    } else {
        None
    };
    Request {
        region,
        with_cursor: !parts.contains(&"nocursor"),
        wrong_size: parts.contains(&"wrongsize"),
        with_damage: parts.contains(&"damage"),
    }
}

/// O estado da captura enquanto os eventos chegam.
struct Capture {
    shm: wl_shm::WlShm,
    wrong_size: bool,
    with_damage: bool,
    /// Chegou algum evento `damage`.
    got_damage: bool,
    /// O buffer anunciado pelo clover (largura, altura, passo).
    announced: Option<(i32, i32, i32)>,
    /// O arquivo do buffer mandado.
    file: Option<(PathBuf, WlBuffer)>,
    result: Option<String>,
}

pub fn run(spec: &str, out: PathBuf) {
    let request = parse(spec);
    let conn = Connection::connect_to_env().expect("sem compositor Wayland");
    let (globals, mut queue) = registry_queue_init::<Capture>(&conn).expect("registro Wayland");
    let qh = queue.handle();
    let manager: ZwlrScreencopyManagerV1 = globals.bind(&qh, 1..=3, ()).expect("zwlr_screencopy_manager_v1");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
    let output: WlOutput = globals.bind(&qh, 1..=4, ()).expect("wl_output");
    let cursor = request.with_cursor as i32;
    let _frame = match request.region {
        Some((x, y, w, h)) => manager.capture_output_region(cursor, &output, x, y, w, h, &qh, ()),
        None => manager.capture_output(cursor, &output, &qh, ()),
    };
    let mut capture = Capture {
        shm,
        wrong_size: request.wrong_size,
        with_damage: request.with_damage,
        got_damage: false,
        announced: None,
        file: None,
        result: None,
    };
    while capture.result.is_none() {
        queue.blocking_dispatch(&mut capture).expect("dispatch");
    }
    if let Some((path, _)) = &capture.file {
        let _ = std::fs::remove_file(path);
    }
    std::fs::write(out, capture.result.unwrap_or_default() + "\n").expect("arquivo de saída");
}

impl Capture {
    /// Cria o buffer (um arquivo do tamanho anunciado) e pede a cópia.
    fn send_buffer(&mut self, frame: &ZwlrScreencopyFrameV1, qh: &QueueHandle<Capture>) {
        let Some((w, mut h, stride)) = self.announced else {
            return;
        };
        if self.wrong_size {
            h -= 1;
        }
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        let path = PathBuf::from(dir).join(format!("clover-screencopy-{}", std::process::id()));
        let file = std::fs::File::create_new(&path)
            .or_else(|_| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .truncate(true)
                    .open(&path)
            })
            .expect("arquivo do buffer");
        file.set_len((stride * h) as u64).expect("tamanho do buffer");
        let pool: WlShmPool = self.shm.create_pool(file.as_fd(), stride * h, qh, ());
        let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Xbgr8888, qh, ());
        if self.with_damage {
            frame.copy_with_damage(&buffer);
        } else {
            frame.copy(&buffer);
        }
        self.file = Some((path, buffer));
    }

    /// Lê o arquivo do buffer e monta a linha de resultado.
    fn describe(&self) -> String {
        let (Some((w, h, stride)), Some((path, _))) = (self.announced, &self.file) else {
            return "failed".into();
        };
        if self.with_damage && !self.got_damage {
            return "ready without damage".into();
        }
        let bytes = std::fs::read(path).unwrap_or_default();
        let pixel = |x: i32, y: i32| {
            let i = (y * stride + x * 4) as usize;
            match bytes.get(i..i + 3) {
                Some(p) => format!("{:02X}{:02X}{:02X}", p[0], p[1], p[2]),
                None => "??????".into(),
            }
        };
        format!("ready {w}x{h} {} {}", pixel(0, 0), pixel(w / 2, h / 2))
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for Capture {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                width,
                height,
                stride,
                ..
            } => {
                state.announced = Some((width as i32, height as i32, stride as i32));
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => state.send_buffer(frame, qh),
            zwlr_screencopy_frame_v1::Event::Damage { .. } => state.got_damage = true,
            zwlr_screencopy_frame_v1::Event::Ready { .. } => state.result = Some(state.describe()),
            zwlr_screencopy_frame_v1::Event::Failed => state.result = Some("failed".into()),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Capture {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// Os objetos abaixo não mandam eventos que o teste use.
wayland_client::delegate_noop!(Capture: ignore ZwlrScreencopyManagerV1);
wayland_client::delegate_noop!(Capture: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(Capture: ignore WlShmPool);
wayland_client::delegate_noop!(Capture: ignore WlBuffer);
wayland_client::delegate_noop!(Capture: ignore WlOutput);
