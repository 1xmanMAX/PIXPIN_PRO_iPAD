//! **Un video grande, de un aparato a otro** (el usuario, 23-dic: «prueba a
//! sincronizar un video grande»): dos carpetas de datos, un grupo y la
//! `Escucha` de TCP de verdad en esta maquina. Va por el camino de siempre
//! (canal cifrado, trozos, huella y disco en los dos lados) y dice a cuanto
//! fue. No se pasa con las demas: escribe varios gigas.
//!
//!     PINDESK_VIDEO_MB=1024 cargo test --release -p pixpin-nucleo \
//!         --test sincro_video_grande -- --ignored --nocapture

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pixpin_nucleo::{Atendido, Nucleo};

struct Temporal(PathBuf);

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Como un video: no se comprime (xorshift, rapido y repetible).
fn escribir_video(ruta: &Path, mb: u64) {
    let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(ruta).unwrap());
    f.write_all(b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2avc1mp41").unwrap();
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut trozo = vec![0u8; 1 << 20];
    for _ in 0..mb {
        for b in trozo.chunks_exact_mut(8) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            b.copy_from_slice(&x.to_le_bytes());
        }
        f.write_all(&trozo).unwrap();
    }
    f.flush().unwrap();
}

fn iguales(a: &Path, b: &Path) -> bool {
    let (mut a, mut b) = (std::fs::File::open(a).unwrap(), std::fs::File::open(b).unwrap());
    if a.metadata().unwrap().len() != b.metadata().unwrap().len() {
        return false;
    }
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = a.read(&mut x).unwrap();
        if n == 0 {
            return true;
        }
        b.read_exact(&mut y[..n]).unwrap();
        if x[..n] != y[..n] {
            return false;
        }
    }
}

fn atender(e: &Arc<pixpin_nucleo::Escucha>) -> std::sync::mpsc::Receiver<Atendido> {
    let (tx, rx) = std::sync::mpsc::channel();
    for _ in 0..pixpin_nucleo::sincro::hilos_de_escucha() {
        let (e, tx) = (Arc::clone(e), tx.clone());
        std::thread::spawn(move || {
            loop {
                match e.atender() {
                    Ok(Atendido::Cerrada) => return,
                    Ok(a) => drop(tx.send(a)),
                    Err(_) => {}
                }
            }
        });
    }
    rx
}

#[test]
#[ignore = "escribe varios gigas: se pide a mano"]
fn un_video_grande_llega_entero() {
    let mb: u64 = std::env::var("PINDESK_VIDEO_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(1024);
    let t = Temporal(std::env::temp_dir().join(format!("pindesk-video-{}", std::process::id())));
    std::fs::create_dir_all(&t.0).unwrap();
    let abrir = |n: &str| Nucleo::abrir(t.0.join(n).display().to_string(), n.into()).unwrap();
    let (pc, movil) = (abrir("PC"), abrir("iPhone"));

    let codigo = pc.crear_grupo().unwrap();
    let escucha = Arc::clone(&pc).escuchar(0).unwrap();
    let rx = atender(&escucha);
    let puerto = escucha.puerto();
    movil.unirse_a_grupo("127.0.0.1".into(), puerto, codigo).unwrap();
    rx.recv_timeout(Duration::from_secs(20)).unwrap();

    let origen = t.0.join("viaje.mp4");
    escribir_video(&origen, mb);
    let chat = pc.crear_chat("Viaje".into()).unwrap();
    pc.adjuntar(chat.id.clone(), origen.display().to_string(), None).unwrap();

    // Las vueltas que hagan falta: un fichero asi puede ir en varias.
    let en_el_movil = || -> Option<PathBuf> {
        let c = movil.chats().unwrap().into_iter().find(|c| c.nombre == "Viaje")?;
        let m = movil.ultimos_mensajes(c.id.clone(), 10).unwrap().mensajes.into_iter().find(|m| m.ruta.is_some())?;
        let r = PathBuf::from(movil.ruta_absoluta(c.id, m.ruta?).ok()?);
        r.metadata().is_ok_and(|x| x.len() > mb << 20).then_some(r)
    };
    let empezo = Instant::now();
    let mut vueltas = 0;
    let llegado = loop {
        movil.sincronizar_con("127.0.0.1".into(), puerto).unwrap();
        vueltas += 1;
        if let Some(r) = en_el_movil() {
            break r;
        }
        assert!(empezo.elapsed() < Duration::from_secs(1200), "no llego en veinte minutos ({vueltas} vueltas)");
        std::thread::sleep(Duration::from_millis(200));
    };
    let s = empezo.elapsed().as_secs_f64();
    println!("VIDEO {mb} MB en {s:.1} s, {:.0} MB/s, {vueltas} vuelta(s), {}", mb as f64 / s, std::env::consts::ARCH);
    assert!(iguales(&origen, &llegado), "el video llego cambiado");

    // Y otra vuelta no lo vuelve a mandar.
    let otra = Instant::now();
    movil.sincronizar_con("127.0.0.1".into(), puerto).unwrap();
    println!("VIDEO otra vuelta sin cambios: {:.1} s", otra.elapsed().as_secs_f64());
}
