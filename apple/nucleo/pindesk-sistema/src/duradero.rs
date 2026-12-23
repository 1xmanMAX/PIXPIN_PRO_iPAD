//! **Guardar los datos del usuario sin perderlos en un apagon** (paso 0 del
//! almacen de PinDesk Android, `docs/bases-de-datos/evaluacion-almacen.md`
//! §3.3, 13-dic-2026; ver `docs/almacen-sqlite-windows.md`).
//!
//! Escribir a un temporal y renombrarlo encima es atomico frente a un cierre
//! de la aplicacion, pero **no frente a un apagon**: el sistema puede tener
//! ya en el disco el cambio de nombre y todavia no los datos del temporal, y
//! entonces lo que queda es un fichero a medias o de ceros (en el modelo
//! pesimista de la evaluacion de Android, el 44 % de los mensajes). Lo que
//! hace falta, y es lo que hace todo esto, en este orden:
//!
//! 1. Los datos al temporal y **bajados al disco** (`File::sync_all`, en
//!    Windows `FlushFileBuffers`).
//! 2. El cambio de nombre **atomico y escrito de verdad**: en Windows
//!    `MoveFileExW` con `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`
//!    (no vuelve hasta que el cambio esta en el disco); si Windows no lo deja
//!    (el destino abierto por otro), el `rename` de Rust, que prueba la
//!    semantica POSIX de NTFS y sustituye aunque el otro lo tenga abierto
//!    con permiso de borrar. En Unix (Mac, iPhone, el Linux de la CI),
//!    `rename` y despues la carpeta bajada (`fsync` del directorio).
//!
//! Y para los ficheros que crecen por lineas (`guardados.jsonl` y demas
//! JSONL): [`anadir`] escribe la linea y la baja con `sync_data`, **pero
//! agrupando**: si el mismo fichero se bajo hace menos de [`VENTANA`], no se
//! espera al disco otra vez; un hilo lo baja al acabar la ventana con todo lo
//! que llego mientras. Es lo que hace el escritor agrupado de Android: un
//! mensaje suelto va al disco enseguida y una rafaga (el asistente, lo que
//! llega al sincronizar, importar un chat) cuesta un `fsync` cada
//! [`VENTANA`] y no uno por linea.
//!
//! Una sola implementacion para todos los crates (`pindesk-sincro`,
//! `pindesk-proyecto`, `pindesk-store`, la aplicacion): antes cada uno tenia
//! su temporal y su `rename`, sin bajar nada.

use std::collections::{BTreeSet, HashMap};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Lo mas que una linea anadida con [`anadir`] puede quedarse sin bajar al
/// disco cuando llegan muchas seguidas al mismo fichero.
pub const VENTANA: Duration = Duration::from_millis(300);

/// El temporal de `destino`: su mismo nombre con `.tmp` detras, en la misma
/// carpeta (un cambio de nombre entre discos no seria atomico). Los
/// barrenderos de temporales viejos ya conocen este sufijo.
pub fn temporal_de(destino: &Path) -> PathBuf {
    let mut s = destino.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// **Escribe `bytes` en `destino` entero o nada, y bajado al disco.** Crea
/// la carpeta si falta. Un corte (de la aplicacion o de la luz) deja el
/// fichero de antes o el nuevo, nunca uno a medias.
pub fn escribir(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    escribir_con(destino, |w| w.write_all(bytes))
}

/// Como [`escribir`], pero el contenido lo va escribiendo `rellenar` por un
/// bufer (para no juntar en memoria un fichero de muchos megas).
pub fn escribir_con(
    destino: &Path,
    rellenar: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(p) = destino.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(p)?;
    }
    let tmp = temporal_de(destino);
    let hecho = (|| {
        let mut w = io::BufWriter::with_capacity(1 << 16, std::fs::File::create(&tmp)?);
        rellenar(&mut w)?;
        let f = w.into_inner().map_err(io::IntoInnerError::into_error)?;
        f.sync_all()?;
        drop(f);
        renombrar(&tmp, destino)
    })();
    if hecho.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    hecho
}

/// Los hilos de [`escribir_varios`]: casi todo el rato es esperar al disco.
const HILOS: usize = 8;

/// **Muchos ficheros pequenos de una vez** (los objetos de lo acordado al
/// sincronizar, 23-dic-2026), cada uno con lo mismo que [`escribir`]: entero
/// o nada, bajado al disco y con su nombre escrito de verdad (en Windows
/// `FlushFileBuffers` y `MOVEFILE_WRITE_THROUGH`, uno por uno). **Al volver
/// estan todos en el disco**: lo que se escriba despues no puede quedar sin
/// ellos en un apagon.
///
/// Lo que se gana es no esperarlos en fila: van en varios hilos a la vez, y
/// en Unix la carpeta se baja una vez y no por fichero. Las rutas tienen que
/// ser distintas. Devuelve, en su orden, cuales quedaron.
pub fn escribir_varios(ficheros: &[(PathBuf, Vec<u8>)]) -> Vec<bool> {
    let carpetas: BTreeSet<&Path> = ficheros
        .iter()
        .filter_map(|(f, _)| f.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    for c in &carpetas {
        let _ = std::fs::create_dir_all(c);
    }
    let uno = |(destino, bytes): &(PathBuf, Vec<u8>)| -> bool {
        let tmp = temporal_de(destino);
        let hecho = (|| {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
            drop(f);
            renombrar_del_sistema(&tmp, destino)
        })();
        if hecho.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        hecho.is_ok()
    };
    let hechos: Vec<AtomicBool> = ficheros.iter().map(|_| AtomicBool::new(false)).collect();
    let siguiente = std::sync::atomic::AtomicUsize::new(0);
    let trabajar = || {
        loop {
            let i = siguiente.fetch_add(1, Ordering::Relaxed);
            let Some(f) = ficheros.get(i) else { return };
            hechos[i].store(uno(f), Ordering::Relaxed);
        }
    };
    std::thread::scope(|s| {
        for _ in 1..HILOS.min(ficheros.len()) {
            // Sin hilo, los demas (o este) hacen lo suyo.
            let _ = std::thread::Builder::new().spawn_scoped(s, trabajar);
        }
        trabajar();
    });
    // El nombre nuevo vive en la carpeta (en Windows ya esta escrito).
    for f in carpetas
        .iter()
        .filter_map(|c| ficheros.iter().find(|(f, _)| f.parent() == Some(c)))
    {
        bajar_carpeta_de(&f.0);
    }
    hechos.into_iter().map(AtomicBool::into_inner).collect()
}

/// **Baja al disco un fichero ya escrito** (el temporal que alguien escribio
/// con `std::fs::write`, antes de renombrarlo con [`renombrar`]).
pub fn bajar(ruta: &Path) -> io::Result<()> {
    // Con permiso de escribir: `FlushFileBuffers` lo pide. Sin truncar.
    std::fs::OpenOptions::new()
        .write(true)
        .open(ruta)?
        .sync_all()
}

/// **Pone `origen` en el sitio de `destino`** de un golpe y con el cambio
/// escrito en el disco (ver el modulo). `origen` ya tiene que estar bajado
/// ([`bajar`]) si se quiere que sobreviva a un apagon.
pub fn renombrar(origen: &Path, destino: &Path) -> io::Result<()> {
    renombrar_del_sistema(origen, destino)?;
    bajar_carpeta_de(destino);
    Ok(())
}

#[cfg(windows)]
fn renombrar_del_sistema(origen: &Path, destino: &Path) -> io::Result<()> {
    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::HSTRING;
    let (de, a) = (
        HSTRING::from(origen.as_os_str()),
        HSTRING::from(destino.as_os_str()),
    );
    // SAFETY: dos cadenas validas terminadas en cero que viven durante la
    // llamada, que no retiene ningun puntero.
    let hecho = unsafe { MoveFileExW(&de, &a, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) };
    if hecho.is_ok() {
        return Ok(());
    }
    // El destino abierto por otro (un lector con permiso de borrar): el
    // `rename` de Rust prueba antes la semantica POSIX de NTFS, que si lo
    // sustituye. Sin escritura directa, pero los datos ya estaban bajados.
    std::fs::rename(origen, destino)
}

#[cfg(not(windows))]
fn renombrar_del_sistema(origen: &Path, destino: &Path) -> io::Result<()> {
    std::fs::rename(origen, destino)
}

/// La carpeta de `fichero`, bajada al disco (en Unix el nombre nuevo vive en
/// la carpeta; en Windows lo cubre `MOVEFILE_WRITE_THROUGH` y una carpeta no
/// se abre con `File::open`). Un fallo no se cuenta: los datos ya estan.
fn bajar_carpeta_de(fichero: &Path) {
    #[cfg(unix)]
    if let Some(p) = fichero.parent().filter(|p| !p.as_os_str().is_empty())
        && let Ok(d) = std::fs::File::open(p)
    {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = fichero;
}

// ------------------------------------------------------------------ anadir

/// **Anade `bytes` al final de `ruta`** (lo crea si no esta) y lo baja al
/// disco **agrupando** (ver el modulo y [`VENTANA`]). Quien llama pone el
/// salto de linea al final de cada linea: un corte deja rota solo la ultima.
///
/// **Si un corte dejo la ultima linea sin su salto**, se le antepone uno a lo
/// nuevo, en la misma escritura (Android `EscrituraSegura.anadir`, af7dbcae):
/// asi la linea rota queda sola y la siguiente no se pega a ella.
pub fn anadir(ruta: &Path, bytes: &[u8]) -> io::Result<()> {
    let nuevo = !ruta.exists();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(ruta)?;
    if !nuevo && termina_sin_salto(&mut f)? {
        let mut junto = Vec::with_capacity(bytes.len() + 1);
        junto.push(b'\n');
        junto.extend_from_slice(bytes);
        f.write_all(&junto)?;
    } else {
        f.write_all(bytes)?;
    }
    if nuevo {
        bajar_carpeta_de(ruta);
    }
    let decision = agrupador()
        .get_or_insert_with(|| Agrupador::nuevo(VENTANA))
        .al_escribir(ruta, Instant::now());
    match decision {
        Decision::BajarYa => f.sync_data().or_else(|_| bajar_datos(ruta)),
        Decision::Esperar => {
            drop(f);
            lanzar_el_hilo();
            Ok(())
        }
    }
}

/// Si el fichero tiene algo y su ultimo byte no es un salto de linea.
fn termina_sin_salto(f: &mut std::fs::File) -> io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    if f.metadata()?.len() == 0 {
        return Ok(false);
    }
    f.seek(SeekFrom::End(-1))?;
    let mut ultimo = [0u8; 1];
    f.read_exact(&mut ultimo)?;
    Ok(ultimo[0] != b'\n')
}

/// **Baja ya todo lo anadido que esperaba su ventana** (al cerrar la
/// aplicacion, antes de una copia de seguridad o de sincronizar).
pub fn bajar_lo_pendiente() {
    let pendientes = agrupador()
        .as_mut()
        .map(|a| a.tomar_pendientes(Instant::now()))
        .unwrap_or_default();
    for p in pendientes {
        let _ = bajar_datos(&p);
    }
}

fn bajar_datos(ruta: &Path) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .open(ruta)?
        .sync_data()
}

static AGRUPADOR: Mutex<Option<Agrupador>> = Mutex::new(None);
static HILO_EN_MARCHA: AtomicBool = AtomicBool::new(false);

fn agrupador() -> std::sync::MutexGuard<'static, Option<Agrupador>> {
    AGRUPADOR.lock().unwrap_or_else(|e| e.into_inner())
}

/// El hilo que baja lo que espero su ventana; se acaba cuando no queda nada.
fn lanzar_el_hilo() {
    if HILO_EN_MARCHA.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("bajar-al-disco".into())
        .spawn(|| {
            loop {
                std::thread::sleep(VENTANA);
                let pendientes = agrupador()
                    .as_mut()
                    .map(|a| a.tomar_pendientes(Instant::now()))
                    .unwrap_or_default();
                if pendientes.is_empty() {
                    HILO_EN_MARCHA.store(false, Ordering::SeqCst);
                    // Lo que llego justo mientras se dejaba de mirar.
                    let quedan = agrupador().as_ref().is_some_and(Agrupador::hay_pendientes);
                    if !quedan || HILO_EN_MARCHA.swap(true, Ordering::SeqCst) {
                        return;
                    }
                    continue;
                }
                for p in pendientes {
                    let _ = bajar_datos(&p);
                }
            }
        });
    if lanzado.is_err() {
        HILO_EN_MARCHA.store(false, Ordering::SeqCst);
        // Sin hilo, se baja aqui mismo: mas lento, pero no se queda nada.
        bajar_lo_pendiente();
    }
}

/// Que hacer tras anadir a un fichero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Bajarlo al disco ahora: hace mas de una ventana que no se bajaba.
    BajarYa,
    /// Ya se bajo hace poco: lo bajara el hilo al acabar la ventana.
    Esperar,
}

/// **Las cuentas de agrupar** (sin disco ni reloj de verdad, para probarlas).
#[derive(Debug)]
pub struct Agrupador {
    ventana: Duration,
    ultima: HashMap<PathBuf, Instant>,
    pendientes: BTreeSet<PathBuf>,
}

impl Agrupador {
    pub fn nuevo(ventana: Duration) -> Agrupador {
        Agrupador {
            ventana,
            ultima: HashMap::new(),
            pendientes: BTreeSet::new(),
        }
    }

    /// Se acaba de anadir a `ruta`: ¿se baja ya o espera?
    pub fn al_escribir(&mut self, ruta: &Path, ahora: Instant) -> Decision {
        let reciente = self
            .ultima
            .get(ruta)
            .is_some_and(|t| ahora.saturating_duration_since(*t) < self.ventana);
        if reciente {
            self.pendientes.insert(ruta.to_path_buf());
            return Decision::Esperar;
        }
        self.pendientes.remove(ruta);
        self.ultima.insert(ruta.to_path_buf(), ahora);
        // Que no crezca sin fin con ficheros que ya no se tocan.
        if self.ultima.len() > 256 {
            let ventana = self.ventana;
            self.ultima
                .retain(|_, t| ahora.saturating_duration_since(*t) < ventana);
        }
        Decision::BajarYa
    }

    /// Lo que esperaba, para bajarlo ahora (y cuenta como bajado).
    pub fn tomar_pendientes(&mut self, ahora: Instant) -> Vec<PathBuf> {
        let v: Vec<PathBuf> = std::mem::take(&mut self.pendientes).into_iter().collect();
        for p in &v {
            self.ultima.insert(p.clone(), ahora);
        }
        v
    }

    pub fn hay_pendientes(&self) -> bool {
        !self.pendientes.is_empty()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pindesk-duradero-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn escribir_deja_el_fichero_entero_sin_temporal_y_crea_la_carpeta() {
        let d = carpeta("escribir");
        let f = d.join("sub").join("indice.json");
        escribir(&f, b"{\"a\":1}").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"{\"a\":1}");
        escribir(&f, b"{}").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"{}");
        assert!(!temporal_de(&f).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn escribir_varios_deja_todos_enteros_y_dice_cual_no() {
        let d = carpeta("varios");
        let mut l: Vec<(PathBuf, Vec<u8>)> = (0..100usize)
            .map(|i| (d.join(format!("{i}.gz")), vec![i as u8; i * 50]))
            .collect();
        // Uno que no se puede escribir: su sitio es una carpeta con algo.
        std::fs::create_dir_all(d.join("mala/algo")).unwrap();
        l.push((d.join("mala"), b"x".to_vec()));
        let r = escribir_varios(&l);
        assert_eq!(r.len(), 101);
        assert!(r[..100].iter().all(|x| *x) && !r[100]);
        for (f, b) in &l[..100] {
            assert_eq!(&std::fs::read(f).unwrap(), b);
        }
        let sobran = std::fs::read_dir(&d).unwrap().count();
        assert_eq!(sobran, 101, "ni un temporal");
        assert!(escribir_varios(&[]).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_fallo_a_medias_deja_el_de_antes_y_ningun_temporal() {
        let d = carpeta("fallo");
        let f = d.join("guardados.jsonl");
        escribir(&f, b"antes\n").unwrap();
        let r = escribir_con(&f, |w| {
            w.write_all(b"a medias")?;
            Err(io::Error::other("se corto"))
        });
        assert!(r.is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"antes\n");
        assert!(!temporal_de(&f).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn renombrar_sustituye_al_que_estaba() {
        let d = carpeta("renombrar");
        std::fs::create_dir_all(&d).unwrap();
        let (tmp, f) = (d.join("x.tmp"), d.join("x"));
        std::fs::write(&f, b"viejo").unwrap();
        std::fs::write(&tmp, b"nuevo").unwrap();
        bajar(&tmp).unwrap();
        renombrar(&tmp, &f).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"nuevo");
        assert!(!tmp.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn anadir_tras_una_linea_cortada_la_deja_sola() {
        let d = carpeta("cortada");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("chat.jsonl");
        std::fs::write(&f, b"{\"a\":1}\n{\"b\":").unwrap();
        anadir(&f, b"{\"c\":3}\n").unwrap();
        anadir(&f, b"{\"d\":4}\n").unwrap();
        bajar_lo_pendiente();
        let texto = std::fs::read_to_string(&f).unwrap();
        assert_eq!(texto, "{\"a\":1}\n{\"b\":\n{\"c\":3}\n{\"d\":4}\n");
        // Vacio o nuevo: sin salto delante.
        let g = d.join("vacio.jsonl");
        std::fs::write(&g, b"").unwrap();
        anadir(&g, b"x\n").unwrap();
        let h = d.join("nuevo.jsonl");
        anadir(&h, b"y\n").unwrap();
        bajar_lo_pendiente();
        assert_eq!(std::fs::read(&g).unwrap(), b"x\n");
        assert_eq!(std::fs::read(&h).unwrap(), b"y\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn anadir_junta_las_lineas_en_orden() {
        let d = carpeta("anadir");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("momentos.jsonl");
        for i in 0..20 {
            anadir(&f, format!("{i}\n").as_bytes()).unwrap();
        }
        bajar_lo_pendiente();
        let texto = std::fs::read_to_string(&f).unwrap();
        let lineas: Vec<&str> = texto.lines().collect();
        assert_eq!(lineas.len(), 20);
        assert_eq!(lineas[0], "0");
        assert_eq!(lineas[19], "19");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_primera_linea_se_baja_ya_y_la_rafaga_espera_a_la_ventana() {
        let mut a = Agrupador::nuevo(Duration::from_millis(300));
        let t0 = Instant::now();
        let f = Path::new("a.jsonl");
        assert_eq!(a.al_escribir(f, t0), Decision::BajarYa);
        assert_eq!(
            a.al_escribir(f, t0 + Duration::from_millis(10)),
            Decision::Esperar
        );
        assert_eq!(
            a.al_escribir(f, t0 + Duration::from_millis(20)),
            Decision::Esperar
        );
        assert!(a.hay_pendientes());
        // Otro fichero no espera por el primero.
        assert_eq!(
            a.al_escribir(Path::new("b.jsonl"), t0 + Duration::from_millis(30)),
            Decision::BajarYa
        );
        // El hilo baja lo pendiente una vez, no una por linea.
        assert_eq!(
            a.tomar_pendientes(t0 + Duration::from_millis(300)),
            vec![f.to_path_buf()]
        );
        assert!(!a.hay_pendientes());
        // Bajado por el hilo cuenta como bajado: la siguiente, aun dentro
        // de su ventana, espera.
        assert_eq!(
            a.al_escribir(f, t0 + Duration::from_millis(400)),
            Decision::Esperar
        );
        // Pasada la ventana sin escribir, otra vez enseguida.
        a.tomar_pendientes(t0 + Duration::from_millis(400));
        assert_eq!(
            a.al_escribir(f, t0 + Duration::from_millis(800)),
            Decision::BajarYa
        );
    }

    #[test]
    fn caso_negativo_sin_escribir_no_hay_nada_que_bajar() {
        let mut a = Agrupador::nuevo(VENTANA);
        assert!(a.tomar_pendientes(Instant::now()).is_empty());
        assert!(!a.hay_pendientes());
    }
}
