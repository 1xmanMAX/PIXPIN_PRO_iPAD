//! **Las figuras del servidor** (Windows 1b2dc7ae, Android 0.207.0): el
//! servidor de PinDesk reparte las figuras de serie por paquetes, uno por
//! categoria (`GET /v1/figuras`, el indice, y `GET /v1/figuras/<id>`, el
//! gzip con su huella; sin cuenta). Descargar uno lo deja en
//! `<datos>/figuras-del-servidor/<id>.json.gz` (huella comprobada) y sus
//! figuras entran en la biblioteca por su id; quitarlo saca las que solo
//! traia el paquete. Sin red se ve el ultimo indice guardado. Lo puro es
//! `pindesk_motor2d::figuras_del_servidor`.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use pindesk_motor2d::biblioteca::FiguraGuardada;
use pindesk_motor2d::figuras_del_servidor::{self as serv, Indice, Paquete};
use sha2::{Digest, Sha256};

use crate::{ErrorNucleo, Nucleo};

/// Lo mas que se abre de un paquete (descomprimido).
const MAX_ABIERTO: u64 = 64 << 20;

/// El servidor de PinDesk (`SERVIDOR_PINDESK` al compilar, o el de siempre).
fn servidor() -> &'static str {
    option_env!("SERVIDOR_PINDESK")
        .map(str::trim)
        .filter(|s| s.starts_with("https://"))
        .unwrap_or("https://api.mairumax.me")
        .trim_end_matches('/')
}

fn bajar(ruta: &str, limite: usize) -> Result<Vec<u8>, String> {
    let url = format!("{}{ruta}", servidor());
    pindesk_ia::nube::http::pedir("GET", &url, &[], &[], limite)
        .map(|r| r.cuerpo)
        .map_err(|e| format!("sin conexion con el servidor de figuras ({e:?})"))
}

fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("figuras-del-servidor")
}

fn archivo(raiz: &Path, id: &str) -> Option<PathBuf> {
    serv::id_valido(id).then(|| carpeta(raiz).join(format!("{id}.json.gz")))
}

fn huella(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn abrir(gz: &[u8], sha256: &str) -> Result<Vec<FiguraGuardada>, String> {
    if !sha256.is_empty() && huella(gz) != sha256 {
        return Err("el paquete llegó dañado; vuelve a intentarlo".into());
    }
    let mut texto = String::new();
    flate2::read::GzDecoder::new(gz)
        .take(MAX_ABIERTO)
        .read_to_string(&mut texto)
        .map_err(|e| format!("el paquete no se pudo abrir: {e}"))?;
    let figuras = serv::leer_paquete(&texto);
    if figuras.is_empty() {
        return Err("el paquete no trae ninguna figura".into());
    }
    Ok(figuras)
}

fn escribir(destino: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = destino.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, destino)
}

fn indice(raiz: &Path) -> Result<Indice, String> {
    let guardado = carpeta(raiz).join("indice.json");
    let texto = match bajar(serv::RUTA, 4 << 20).and_then(|b| String::from_utf8(b).map_err(|e| e.to_string())) {
        Ok(t) => {
            let _ = std::fs::create_dir_all(carpeta(raiz));
            let _ = escribir(&guardado, t.as_bytes());
            t
        }
        Err(e) => std::fs::read_to_string(&guardado).map_err(|_| e)?,
    };
    let mut i = serv::leer_indice(&texto).ok_or("el servidor no dio la lista de figuras")?;
    serv::ordenar(&mut i.paquetes);
    Ok(i)
}

fn descargados(raiz: &Path) -> HashSet<String> {
    std::fs::read_dir(carpeta(raiz))
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_suffix(".json.gz").filter(|id| serv::id_valido(id)).map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn descargar(raiz: &Path, p: &Paquete) -> Result<Vec<FiguraGuardada>, String> {
    let destino = archivo(raiz, &p.id).ok_or("ese paquete no vale")?;
    if let Ok(ya) = std::fs::read(&destino)
        && !p.sha256.is_empty()
        && huella(&ya) == p.sha256
        && let Ok(f) = abrir(&ya, &p.sha256)
    {
        return Ok(f);
    }
    let ruta = serv::ruta_de(&p.id).ok_or("ese paquete no vale")?;
    let gz = bajar(&ruta, 64 << 20)?;
    let figuras = abrir(&gz, &p.sha256)?;
    std::fs::create_dir_all(carpeta(raiz)).map_err(|e| e.to_string())?;
    escribir(&destino, &gz).map_err(|e| e.to_string())?;
    Ok(figuras)
}

/// Un paquete de figuras del servidor, para la ventana de las figuras.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PaqueteDeFiguras {
    pub id: String,
    pub nombre: String,
    pub figuras: u32,
    pub bytes: u64,
    pub descargado: bool,
}

#[uniffi::export]
impl Nucleo {
    /// **«Más figuras»**: los paquetes del servidor (sin red, los de la
    /// ultima vez), con cuales estan descargados. Bloquea.
    pub fn paquetes_de_figuras(&self) -> Result<Vec<PaqueteDeFiguras>, ErrorNucleo> {
        let raiz = self.ruta();
        let i = indice(raiz).map_err(|detalle| ErrorNucleo::Argumento { detalle })?;
        let ya = descargados(raiz);
        Ok(i.paquetes
            .into_iter()
            .map(|p| PaqueteDeFiguras {
                descargado: ya.contains(&p.id),
                id: p.id,
                nombre: p.nombre,
                figuras: p.n as u32,
                bytes: p.bytes,
            })
            .collect())
    }

    /// **Descargar** el paquete `id`: sus figuras entran en la biblioteca
    /// (las de serie que ya estan se sustituyen por las mismas). Devuelve
    /// cuantas entraron. Bloquea.
    pub fn descargar_paquete_de_figuras(&self, id: String) -> Result<u32, ErrorNucleo> {
        let raiz = self.ruta();
        let i = indice(raiz).map_err(|detalle| ErrorNucleo::Argumento { detalle })?;
        let p = i.paquetes.iter().find(|p| p.id == id).ok_or_else(|| ErrorNucleo::NoExiste { que: id.clone() })?;
        let figuras = descargar(raiz, p).map_err(|detalle| ErrorNucleo::Argumento { detalle })?;
        let mut lista = self.biblioteca_cargar()?;
        let n = serv::fusionar(&mut lista, &figuras);
        self.guardar_biblioteca(&lista)?;
        Ok(n as u32)
    }

    /// **Quitar** el paquete `id`: borra el fichero y saca de la biblioteca
    /// las figuras que solo traia el (las propias y las de fabrica se
    /// quedan). Devuelve cuantas salieron.
    pub fn quitar_paquete_de_figuras(&self, id: String) -> Result<u32, ErrorNucleo> {
        let raiz = self.ruta();
        let Some(f) = archivo(raiz, &id) else { return Ok(0) };
        let figuras = std::fs::read(&f).ok().and_then(|gz| abrir(&gz, "").ok()).unwrap_or_default();
        let _ = std::fs::remove_file(&f);
        let mut lista = self.biblioteca_cargar()?;
        let n = serv::quitar(&mut lista, &figuras);
        self.guardar_biblioteca(&lista)?;
        Ok(n as u32)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_paquete_con_otra_huella_no_se_abre() {
        let mut gz = Vec::new();
        {
            use std::io::Write;
            let mut e = flate2::write::GzEncoder::new(&mut gz, flate2::Compression::fast());
            e.write_all(b"[]").unwrap();
        }
        // Caso negativo: huella que no es la suya, y un paquete vacio.
        assert!(abrir(&gz, "0000").unwrap_err().contains("dañado"));
        assert!(abrir(&gz, &huella(&gz)).unwrap_err().contains("ninguna figura"));
        assert!(servidor().starts_with("https://"));
    }
}
