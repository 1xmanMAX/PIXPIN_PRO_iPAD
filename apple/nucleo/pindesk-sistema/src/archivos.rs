//! Lo que la sincronizacion le pregunta al sistema de un fichero o de un
//! disco (27-oct-2026, «sincronizar por diario»).
//!
//! - [`nodo_de`]: **quien es** un fichero, no solo como se llama. Dos
//!   escrituras con el mismo tamano en el mismo tic del reloj dejan la misma
//!   fecha; si el fichero se sustituyo por otro (escribir a un temporal y
//!   renombrar encima), el nodo cambia. En Unix es el inodo con su
//!   dispositivo, como `fileKey()` de Java en Android; en Windows, el numero
//!   de volumen y el **indice de archivo de NTFS** (`nFileIndex`), que es lo
//!   que la guia de Android pide en su lugar.
//! - [`espacio_libre`]: cuanto cabe todavia en el disco de una carpeta, para
//!   no empezar a recibir lo que no cabe.
//!
//! Los dos devuelven `None` si el sistema no lo sabe decir: quien pregunta
//! sigue sin el (un nodo vacio, o intentarlo sin saber el sitio).

use std::path::Path;

/// El identificador estable de `ruta` en su disco, como texto, o `None` si no
/// existe o no se puede abrir.
#[cfg(windows)]
pub fn nodo_de(ruta: &Path) -> Option<String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

    let f = std::fs::File::open(ruta).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: el handle es de `f`, que vive hasta el final de la funcion; la
    // estructura es nuestra y del tamano que espera la llamada, que no
    // retiene ningun puntero.
    let hecho = unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut info) };
    hecho.ok()?;
    let indice = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some(format!(
        "(vol={:x},idx={indice:x})",
        info.dwVolumeSerialNumber
    ))
}

/// En Unix (Mac, iPhone/iPad, Linux): el dispositivo y el inodo, como los
/// escribe Java en Android (`(dev=fd01,ino=3141)`).
#[cfg(unix)]
pub fn nodo_de(ruta: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(ruta).ok()?;
    Some(format!("(dev={:x},ino={})", m.dev(), m.ino()))
}

#[cfg(not(any(windows, unix)))]
pub fn nodo_de(_ruta: &Path) -> Option<String> {
    None
}

/// **Lo que el sistema dice de un fichero sin leerlo** (sincro rapida, dic-2026,
/// `ResumenesDeArchivos.Estado` de Android). `cambio` es la fecha de cambio
/// del propio fichero en nanosegundos, la que mueve cualquier escritura y
/// ningun programa pone a mano (`ctime` en Unix, `ChangeTime` en NTFS), o -1
/// si el disco no la lleva (FAT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estado {
    pub bytes: u64,
    /// La ultima escritura, en nanosegundos desde 1970.
    pub fecha: i64,
    /// Como [`nodo_de`].
    pub nodo: String,
    pub cambio: i64,
}

/// Lo de [`Estado`] de `ruta`, o `None` si no es un fichero o no se puede
/// preguntar. Una sola apertura, sin leer nada.
#[cfg(windows)]
pub fn estado_de(ruta: &Path) -> Option<Estado> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, FileBasicInfo, GetFileInformationByHandle,
        GetFileInformationByHandleEx,
    };

    // Solo los atributos: no molesta a quien lo tenga abierto.
    let f = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .open(ruta)
        .ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let h = HANDLE(f.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: el handle es de `f`, que vive hasta el final de la funcion; la
    // estructura es nuestra y del tamano que espera la llamada.
    unsafe { GetFileInformationByHandle(h, &mut info) }.ok()?;
    let mut fechas = FILE_BASIC_INFO::default();
    // SAFETY: lo mismo; se le dice el tamano exacto de la estructura.
    let hay = unsafe {
        GetFileInformationByHandleEx(
            h,
            FileBasicInfo,
            std::ptr::from_mut(&mut fechas).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    // De centenas de nanosegundos desde 1601 a nanosegundos desde 1970.
    let ns = |t: i64| (t - 116_444_736_000_000_000).saturating_mul(100);
    let escrito = (i64::from(info.ftLastWriteTime.dwHighDateTime) << 32)
        | i64::from(info.ftLastWriteTime.dwLowDateTime);
    let indice = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some(Estado {
        bytes: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        fecha: ns(escrito),
        nodo: format!("(vol={:x},idx={indice:x})", info.dwVolumeSerialNumber),
        cambio: if hay.is_ok() && fechas.ChangeTime > 0 {
            ns(fechas.ChangeTime)
        } else {
            -1
        },
    })
}

#[cfg(unix)]
pub fn estado_de(ruta: &Path) -> Option<Estado> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(ruta).ok().filter(|m| m.is_file())?;
    Some(Estado {
        bytes: m.len(),
        fecha: m.mtime() * 1_000_000_000 + m.mtime_nsec(),
        nodo: format!("(dev={:x},ino={})", m.dev(), m.ino()),
        cambio: m.ctime() * 1_000_000_000 + m.ctime_nsec(),
    })
}

#[cfg(not(any(windows, unix)))]
pub fn estado_de(ruta: &Path) -> Option<Estado> {
    let m = std::fs::metadata(ruta).ok().filter(|m| m.is_file())?;
    Some(Estado {
        bytes: m.len(),
        fecha: 0,
        nodo: String::new(),
        cambio: -1,
    })
}

/// **Nadie tiene `ruta` abierta para escribir.** En Windows, NTFS puede no
/// poner al dia las fechas de un fichero hasta que lo cierra quien lo
/// escribe: mientras haya alguien, que no se hayan movido no dice nada. En
/// Unix la fecha se mueve al escribir y siempre es que si.
#[cfg(windows)]
pub fn sin_nadie_escribiendo(ruta: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .open(ruta)
        .is_ok()
}

#[cfg(not(windows))]
pub fn sin_nadie_escribiendo(_ruta: &Path) -> bool {
    true
}

/// Los bytes que todavia caben en el disco de `carpeta` (para este usuario),
/// o `None` si no se sabe.
#[cfg(windows)]
pub fn espacio_libre(carpeta: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;

    let texto = HSTRING::from(carpeta.as_os_str());
    let mut libres = 0u64;
    // SAFETY: la cadena y el entero viven durante la llamada, que no los
    // retiene; los otros dos punteros van vacios, como permite la API.
    let hecho = unsafe { GetDiskFreeSpaceExW(&texto, Some(&mut libres), None, None) };
    hecho.ok()?;
    Some(libres)
}

#[cfg(unix)]
pub fn espacio_libre(carpeta: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(carpeta.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = statvfs_a_cero();
    // SAFETY: `c` es una cadena C valida que vive durante la llamada y `s` es
    // una estructura nuestra del tipo que espera `statvfs`, que no retiene
    // ningun puntero.
    let r = unsafe { libc::statvfs(c.as_ptr(), &mut s) };
    if r != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

/// Una `statvfs` a cero, que es un valor valido de esa estructura (solo
/// enteros).
#[cfg(unix)]
fn statvfs_a_cero() -> libc::statvfs {
    // SAFETY: `statvfs` es una estructura de C solo con enteros: todos sus
    // bits a cero son un valor valido.
    unsafe { std::mem::zeroed() }
}

#[cfg(not(any(windows, unix)))]
pub fn espacio_libre(_carpeta: &Path) -> Option<u64> {
    None
}

/// **Copia `origen` a `destino` tal cual** (Android 0.255,
/// `GuardarEnDescargas`, el usuario: «al guardar no se guarda tal cual»):
/// los mismos bytes, y comprueba que quedaron todos; si no, no deja la copia
/// a medias. Devuelve los bytes copiados. Si son el mismo fichero, nada.
pub fn copiar_tal_cual(origen: &Path, destino: &Path) -> std::io::Result<u64> {
    let largo = std::fs::metadata(origen)?.len();
    let mismo = match (
        std::fs::canonicalize(origen),
        std::fs::canonicalize(destino),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if mismo {
        return Ok(largo);
    }
    let copiados =
        std::fs::copy(origen, destino).and_then(|n| Ok((n, std::fs::metadata(destino)?.len())));
    match copiados {
        Ok((n, en_disco)) if n == largo && en_disco == largo => Ok(largo),
        Ok((_, en_disco)) => {
            let _ = std::fs::remove_file(destino);
            Err(std::io::Error::other(format!(
                "se copiaron {en_disco} de {largo} bytes"
            )))
        }
        Err(e) => {
            let _ = std::fs::remove_file(destino);
            Err(e)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nodo_sigue_al_fichero_y_cambia_si_se_sustituye() {
        let dir = std::env::temp_dir().join(format!("pixpin-nodo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        std::fs::write(&a, b"uno").unwrap();
        let antes = nodo_de(&a).expect("un fichero que existe tiene nodo");
        std::fs::write(&a, b"dos").unwrap();
        assert_eq!(
            nodo_de(&a).as_deref(),
            Some(antes.as_str()),
            "reescrito en su sitio"
        );
        // Escrito a un temporal y renombrado encima: es otro fichero.
        let tmp = dir.join("a.txt.tmp");
        std::fs::write(&tmp, b"tres").unwrap();
        let del_tmp = nodo_de(&tmp).unwrap();
        std::fs::rename(&tmp, &a).unwrap();
        assert_eq!(nodo_de(&a).as_deref(), Some(del_tmp.as_str()));
        assert_ne!(del_tmp, antes);
        assert!(nodo_de(&dir.join("no-esta")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_estado_dice_el_mismo_nodo_y_cambia_al_escribir() {
        let dir = std::env::temp_dir().join(format!("pixpin-estado-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.bin");
        std::fs::write(&a, b"uno").unwrap();
        let antes = estado_de(&a).unwrap();
        assert_eq!(antes.bytes, 3);
        assert_eq!(Some(antes.nodo.clone()), nodo_de(&a));
        assert_eq!(estado_de(&a), Some(antes.clone()), "mirar no lo cambia");
        assert!(sin_nadie_escribiendo(&a));
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&a, b"dos").unwrap();
        assert_ne!(estado_de(&a), Some(antes));
        assert!(estado_de(&dir).is_none(), "una carpeta no es un fichero");
        assert!(estado_de(&dir.join("no")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_espacio_libre_de_la_carpeta_temporal_se_sabe() {
        let libre = espacio_libre(&std::env::temp_dir());
        assert!(libre.is_some_and(|b| b > 0), "{libre:?}");
    }

    #[test]
    fn copiar_tal_cual_deja_los_mismos_bytes() {
        let dir = std::env::temp_dir().join(format!("pixpin-tal-cual-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("Planta.dwg");
        let bytes: Vec<u8> = (0..70_000u32).map(|i| (i * 7) as u8).collect();
        std::fs::write(&a, &bytes).unwrap();
        let b = dir.join("copia.dwg");
        assert_eq!(copiar_tal_cual(&a, &b).unwrap(), bytes.len() as u64);
        assert_eq!(std::fs::read(&b).unwrap(), bytes);
        // El mismo fichero: no se toca.
        assert_eq!(copiar_tal_cual(&a, &a).unwrap(), bytes.len() as u64);
        assert_eq!(std::fs::read(&a).unwrap(), bytes);
        // Caso negativo: sin origen, error y nada a medias.
        let c = dir.join("nada.dwg");
        assert!(copiar_tal_cual(&dir.join("no-esta"), &c).is_err());
        assert!(!c.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
