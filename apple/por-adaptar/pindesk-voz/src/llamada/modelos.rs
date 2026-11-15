//! **Los dos modelos pequenos de los turnos** (`pin/ModelosDeTurno.kt`,
//! Android `d7011b37`): Silero VAD (¿es voz?) y Smart Turn v3.2 (¿ha
//! acabado?). No van en el instalador ni en el repositorio: **se bajan** la
//! primera vez que se contesta una llamada con IA, o desde Ajustes › Voz,
//! como el modelo de Whisper. Cada uno se comprueba con su SHA-256 antes de
//! usarlo: lo que no cuadra se tira.
//!
//! De donde salen (fuentes oficiales, en una version fija):
//! - `silero_vad.onnx` v5.1.2: `snakers4/silero-vad`, licencia **MIT**.
//! - `smart-turn-v3.2-cpu.onnx` (int8): `pipecat-ai/smart-turn-v3`,
//!   licencia **BSD-2-Clause**, en la revision `f766f81d`.
//!
//! Las dos licencias son de las que `deny.toml` ya acepta, y no son crates:
//! van en `THIRD-PARTY-NOTICES.md`. Sin ellos todo sigue como antes: el fin
//! de frase por lo que suena y lo aprendido.

use std::path::{Path, PathBuf};

/// Un modelo que se baja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modelo {
    pub nombre: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub licencia: &'static str,
}

pub const SILERO: Modelo = Modelo {
    nombre: "silero_vad.onnx",
    url: "https://raw.githubusercontent.com/snakers4/silero-vad/v5.1.2/src/silero_vad/data/silero_vad.onnx",
    bytes: 2_327_524,
    sha256: "2623a2953f6ff3d2c1e61740c6cdb7168133479b267dfef114a4a3cc5bdd788f",
    licencia: "MIT (Silero Team)",
};

pub const SMART_TURN: Modelo = Modelo {
    nombre: "smart-turn-v3.2-cpu.onnx",
    url: "https://huggingface.co/pipecat-ai/smart-turn-v3/resolve/f766f81d3cfdf7737ac64aad813d91bbfd56bf93/smart-turn-v3.2-cpu.onnx",
    bytes: 8_679_182,
    sha256: "2bb026316b14a660486a75b1733cd3fbab8c2fd0314dc9af7be49f8cca967e4f",
    licencia: "BSD-2-Clause (Daily, Pipecat)",
};

pub const TODOS: [Modelo; 2] = [SILERO, SMART_TURN];

/// Los dos, en MB (para decirlo).
pub fn megas() -> u64 {
    (TODOS.iter().map(|m| m.bytes).sum::<u64>() + 500_000) / 1_000_000
}

/// `<datos>\turnos`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("turnos")
}

/// El archivo de `m` si esta bajado y entero (por su tamano: el SHA-256 se
/// miro al bajarlo).
pub fn archivo(raiz: &Path, m: &Modelo) -> Option<PathBuf> {
    let p = carpeta(raiz).join(m.nombre);
    std::fs::metadata(&p)
        .ok()
        .filter(|x| x.len() == m.bytes)
        .map(|_| p)
}

pub fn listos(raiz: &Path) -> bool {
    TODOS.iter().all(|m| archivo(raiz, m).is_some())
}

/// Si queda algo bajado (para ofrecer borrarlo).
pub fn algo_bajado(raiz: &Path) -> bool {
    TODOS.iter().any(|m| carpeta(raiz).join(m.nombre).is_file())
}

/// Borra los dos.
pub fn borrar(raiz: &Path) {
    for m in TODOS {
        let _ = std::fs::remove_file(carpeta(raiz).join(m.nombre));
    }
}

/// La huella de unos bytes, en hexadecimal.
pub fn sha256(datos: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(datos)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// **Baja lo que falte** (bloquea: en un hilo de fondo). `avance` de 0 a 1
/// para los dos juntos. Lo que no cuadra con su huella se borra.
#[cfg(windows)]
pub fn asegurar(
    raiz: &Path,
    avance: &mut dyn FnMut(f32),
    cancelado: &std::sync::atomic::AtomicBool,
) -> Result<(), crate::ErrorVoz> {
    use std::sync::Mutex;
    // Una sola descarga a la vez (la llamada y Ajustes pueden pedirla).
    static CERROJO: Mutex<()> = Mutex::new(());
    let _g = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    if listos(raiz) {
        avance(1.0);
        return Ok(());
    }
    std::fs::create_dir_all(carpeta(raiz)).map_err(|e| crate::ErrorVoz::Descarga {
        que: "turnos".into(),
        detalle: e.to_string(),
    })?;
    let total = TODOS.iter().map(|m| m.bytes).sum::<u64>() as f32;
    let mut hechos = 0u64;
    for m in TODOS {
        if archivo(raiz, &m).is_none() {
            let destino = carpeta(raiz).join(m.nombre);
            let base = hechos;
            crate::whisper::bajar::bajar(
                m.url,
                &destino,
                &mut |leido, _| avance((base + leido) as f32 / total),
                cancelado,
            )?;
            let bien = std::fs::read(&destino)
                .map(|b| b.len() as u64 == m.bytes && sha256(&b) == m.sha256)
                .unwrap_or(false);
            if !bien {
                let _ = std::fs::remove_file(&destino);
                return Err(crate::ErrorVoz::Descarga {
                    que: m.nombre.into(),
                    detalle: "la huella no cuadra".into(),
                });
            }
        }
        hechos += m.bytes;
    }
    avance(1.0);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_modelos_de_fuentes_oficiales_y_licencias_libres() {
        for m in TODOS {
            assert!(m.url.starts_with("https://"));
            assert_eq!(m.sha256.len(), 64);
            assert!(m.licencia.starts_with("MIT") || m.licencia.starts_with("BSD-2"));
        }
        assert_eq!(megas(), 11);
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn listo_solo_si_estan_enteros() {
        let d = std::env::temp_dir().join(format!("pindesk-turnos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(!listos(&d));
        assert!(!algo_bajado(&d));
        std::fs::create_dir_all(carpeta(&d)).unwrap();
        std::fs::write(carpeta(&d).join(SILERO.nombre), b"a medias").unwrap();
        assert!(algo_bajado(&d));
        assert!(archivo(&d, &SILERO).is_none());
        borrar(&d);
        assert!(!algo_bajado(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
