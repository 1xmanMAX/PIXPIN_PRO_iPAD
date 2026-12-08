//! **Cambiar un PDF por otro sin escribir nunca encima del que se esta
//! leyendo** (Android `57584116`).
//!
//! El lector propio proyecta en memoria los PDF grandes (ver
//! `pixpinpdf::documento::LEER_ENTERO`). En Android, escribir encima del
//! mismo inodo daba SIGBUS a quien lo tuviera proyectado, y alli se borra y
//! luego se renombra. En Windows es peor y distinto: un fichero proyectado
//! **no se deja recortar ni sobrescribir** (`ERROR_USER_MAPPED_FILE`) **ni
//! borrar**, y por eso tampoco sustituir con un `rename` encima (que es
//! borrar el destino). Lo que si deja es **cambiarle el nombre**: quien lo
//! tiene proyectado sigue viendo el de antes, ya con otro nombre.
//!
//! Asi que [`sustituir`]:
//!
//! 1. suelta lo que el lector tenga abierto de ese destino ([`crate::soltar`];
//!    otro hilo puede seguir con su `Arc` un rato: por eso lo siguiente);
//! 2. prueba el `rename` de siempre, que sustituye de un golpe;
//! 3. si no se deja, **aparta** el destino (`<nombre>.apartado-<n>`), pone el
//!    nuevo en su sitio y borra el apartado; si el nuevo no entrara, el
//!    apartado vuelve a su nombre y no se pierde nada;
//! 4. un apartado que aun no se deja borrar (sigue proyectado) se apunta y se
//!    borra mas tarde: en cada [`sustituir`], al soltar un documento y cuando
//!    el lector suelta los que no se usan ([`barrer_apartados`]).
//!
//! **Nunca se escribe encima**: si no se puede ni apartar, se devuelve el
//! error y el destino se queda como estaba.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Cuantas veces se prueba si algo (un antivirus, el indexador) lo tiene
/// abierto sin dejar cambiarlo, y cuanto se espera entre una y otra.
const INTENTOS: u32 = 5;
const ESPERA: Duration = Duration::from_millis(150);

/// Lo que se marca en el nombre de un apartado.
pub const MARCA_DE_APARTADO: &str = ".apartado-";

/// Los apartados que aun no se dejaron borrar.
static APARTADOS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn apartados() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    APARTADOS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `ruta` con `sufijo` al final del nombre (`a.pdf` → `a.pdf<sufijo>`).
fn con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut s = ruta.as_os_str().to_owned();
    s.push(sufijo);
    PathBuf::from(s)
}

/// Un sufijo que no se repite en este proceso.
fn unico() -> String {
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{}-{ns:x}-{}",
        std::process::id(),
        CUENTA.fetch_add(1, Ordering::Relaxed)
    )
}

/// **Pone `temporal` en el sitio de `destino`** sin escribir encima de
/// `destino` (ver el modulo). `temporal` tiene que estar en la misma carpeta
/// (un `rename` no cruza discos). Si falla, `temporal` se queda donde estaba
/// (lo borra quien lo escribio) y `destino`, intacto.
pub fn sustituir(temporal: &Path, destino: &Path) -> io::Result<()> {
    crate::soltar(destino);
    sustituir_con(temporal, destino, &|a, b| std::fs::rename(a, b), ESPERA)
}

/// **Escribe `bytes` en `destino`** pasando por un temporal a su lado y
/// [`sustituir`]: quien lo lee en ese instante ve el de antes o el nuevo,
/// nunca uno a medias, y nada proyectado se pisa.
pub fn escribir_encima(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporal = con_sufijo(destino, &format!(".nuevo-{}", unico()));
    std::fs::write(&temporal, bytes)?;
    let hecho = sustituir(&temporal, destino);
    if hecho.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    hecho
}

/// [`sustituir`] con el `rename` que se le diga (las pruebas imitan el de
/// Windows con un fichero proyectado).
pub(crate) fn sustituir_con(
    temporal: &Path,
    destino: &Path,
    renombrar: &dyn Fn(&Path, &Path) -> io::Result<()>,
    espera: Duration,
) -> io::Result<()> {
    barrer_apartados();
    let mut ultimo = None;
    for intento in 0..INTENTOS {
        if intento > 0 {
            std::thread::sleep(espera);
        }
        match renombrar(temporal, destino) {
            Ok(()) => return Ok(()),
            Err(e) => ultimo = Some(e),
        }
        if !destino.exists() {
            // Nada que apartar: el fallo es del temporal o de la carpeta.
            continue;
        }
        let apartado = con_sufijo(destino, &format!("{MARCA_DE_APARTADO}{}", unico()));
        if let Err(e) = renombrar(destino, &apartado) {
            ultimo = Some(e);
            continue;
        }
        match renombrar(temporal, destino) {
            Ok(()) => {
                if std::fs::remove_file(&apartado).is_err() {
                    apartados().push(apartado);
                }
                return Ok(());
            }
            Err(e) => {
                // El de antes, a su nombre: no se pierde nada.
                let _ = renombrar(&apartado, destino);
                ultimo = Some(e);
            }
        }
    }
    Err(ultimo.unwrap_or_else(|| io::Error::other("no se pudo sustituir")))
}

/// **Borra los apartados** que ya se dejan (el lector los solto). Barato si
/// no hay ninguno.
pub fn barrer_apartados() {
    let mut v = apartados();
    if v.is_empty() {
        return;
    }
    v.retain(|a| a.exists() && std::fs::remove_file(a).is_err());
}

/// Cuantos apartados quedan por borrar.
pub fn apartados_pendientes() -> usize {
    apartados().len()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;

    fn carpeta(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-pdf-sustituir-{}-{nombre}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn nombres(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    /// El `rename` de Windows con `bloqueado` proyectado: no se deja
    /// sustituir (que es borrarlo), pero si cambiarle el nombre.
    fn como_windows<'a>(
        bloqueado: &'a RefCell<PathBuf>,
    ) -> impl Fn(&Path, &Path) -> io::Result<()> + 'a {
        move |a: &Path, b: &Path| {
            if b == bloqueado.borrow().as_path() && b.exists() {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(a, b)?;
            if a == bloqueado.borrow().as_path() {
                *bloqueado.borrow_mut() = b.to_path_buf();
            }
            Ok(())
        }
    }

    #[test]
    fn sin_nada_abierto_es_el_rename_de_siempre() {
        let d = carpeta("simple");
        let (t, f) = (d.join("a.pdf.nuevo"), d.join("a.pdf"));
        std::fs::write(&f, b"viejo").unwrap();
        std::fs::write(&t, b"nuevo").unwrap();
        sustituir(&t, &f).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"nuevo");
        assert_eq!(nombres(&d), ["a.pdf"]);
    }

    #[test]
    fn escribir_encima_no_deja_temporales() {
        let d = carpeta("encima");
        let f = d.join("b.pdf");
        escribir_encima(&f, b"uno").unwrap();
        escribir_encima(&f, b"dos").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"dos");
        assert_eq!(nombres(&d), ["b.pdf"]);
    }

    #[test]
    fn proyectado_se_aparta_y_el_nuevo_ocupa_su_sitio() {
        let d = carpeta("aparta");
        let (t, f) = (d.join("c.pdf.nuevo"), d.join("c.pdf"));
        std::fs::write(&f, b"viejo").unwrap();
        std::fs::write(&t, b"nuevo").unwrap();
        let bloqueado = RefCell::new(f.clone());
        sustituir_con(&t, &f, &como_windows(&bloqueado), Duration::ZERO).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"nuevo");
        // Lo proyectado sigue entero, con otro nombre (en Linux se deja
        // borrar: el apartado ya no esta).
        let quedan = nombres(&d);
        assert_eq!(quedan, ["c.pdf"], "{quedan:?}");
        assert!(!t.exists());
    }

    #[test]
    fn si_el_nuevo_no_entra_el_de_antes_vuelve_a_su_nombre() {
        let d = carpeta("vuelve");
        let (t, f) = (d.join("e.pdf.nuevo"), d.join("e.pdf"));
        std::fs::write(&f, b"viejo").unwrap();
        std::fs::write(&t, b"nuevo").unwrap();
        // Ni sustituir ni poner el temporal en ningun sitio.
        let nunca_el_temporal = |a: &Path, b: &Path| {
            if a == t.as_path() {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(a, b)
        };
        assert!(sustituir_con(&t, &f, &nunca_el_temporal, Duration::ZERO).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"viejo");
        assert_eq!(std::fs::read(&t).unwrap(), b"nuevo");
        assert_eq!(nombres(&d), ["e.pdf", "e.pdf.nuevo"]);
    }

    #[test]
    fn sin_poder_apartar_no_se_escribe_encima() {
        let d = carpeta("quieto");
        let (t, f) = (d.join("g.pdf.nuevo"), d.join("g.pdf"));
        std::fs::write(&f, b"viejo").unwrap();
        std::fs::write(&t, b"nuevo").unwrap();
        let nada = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(sustituir_con(&t, &f, &nada, Duration::ZERO).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"viejo");
    }

    #[test]
    fn los_apartados_que_no_se_dejaban_se_borran_despues() {
        let d = carpeta("barrer");
        let apartado = d.join(format!("h.pdf{MARCA_DE_APARTADO}1"));
        std::fs::write(&apartado, b"viejo").unwrap();
        apartados().push(apartado.clone());
        barrer_apartados();
        assert!(!apartado.exists());
        assert!(!apartados().contains(&apartado));
    }
}
