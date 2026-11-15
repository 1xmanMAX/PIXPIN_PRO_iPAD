//! API en C de lector-project (ver `include/lector_project.h`), el puente JNI para Android
//! (feature `jni`) y las exportaciones para Wasm.
//!
//! El nucleo no tiene `unsafe`; aqui lo hay solo en la frontera con C. Ningun panico la cruza: se
//! atrapa y se devuelve `LP_ERR_INTERNO`.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

use nucleo::{ErrorLectura, Proyecto};

#[cfg(feature = "jni")]
mod jni_android;

pub const LP_OK: i32 = 0;
pub const LP_ERR_FORMATO_DESCONOCIDO: i32 = 1;
pub const LP_ERR_CORTADO: i32 = 2;
pub const LP_ERR_DANADO: i32 = 3;
pub const LP_ERR_VERSION: i32 = 4;
pub const LP_ERR_CONTRASENA: i32 = 5;
pub const LP_ERR_XML: i32 = 6;
pub const LP_ERR_SIN_TAREAS: i32 = 7;
pub const LP_ERR_ARGUMENTO: i32 = 8;
pub const LP_ERR_INTERNO: i32 = 9;

/// Mensaje de un panico atrapado en la frontera.
pub(crate) const MENSAJE_INTERNO: &str = "Error interno del lector";

/// Codigo y mensaje (UTF-8, en espanol, terminado en NUL) de un fallo.
#[repr(C)]
pub struct LpError {
    pub codigo: i32,
    pub mensaje: [c_char; 256],
}

/// Un proyecto leido. Opaco para C.
pub struct LpProyecto {
    proyecto: Proyecto,
    origen: CString,
    json: Option<CString>,
    cronograma: Option<CString>,
}

pub(crate) fn codigo_de(e: &ErrorLectura) -> i32 {
    match e {
        ErrorLectura::FormatoDesconocido => LP_ERR_FORMATO_DESCONOCIDO,
        ErrorLectura::Cortado(_) => LP_ERR_CORTADO,
        ErrorLectura::Danado(_) => LP_ERR_DANADO,
        ErrorLectura::VersionNoSoportada(_) => LP_ERR_VERSION,
        ErrorLectura::ConContrasena => LP_ERR_CONTRASENA,
        ErrorLectura::Xml(_) => LP_ERR_XML,
        ErrorLectura::SinTareas => LP_ERR_SIN_TAREAS,
    }
}

/// Un texto como cadena de C (los NUL interiores, que no caben, se quitan).
fn cadena(s: String) -> CString {
    CString::new(s).unwrap_or_else(|e| {
        let mut b = e.into_vec();
        b.retain(|c| *c != 0);
        CString::new(b).unwrap_or_default()
    })
}

/// # Safety
/// `error` es nulo o apunta a un `LpError` escribible.
unsafe fn poner_error(error: *mut LpError, codigo: i32, mensaje: &str) {
    if error.is_null() {
        return;
    }
    let e = &mut *error;
    e.codigo = codigo;
    // Se corta en un limite de caracter para que siga siendo UTF-8 valido.
    let mut n = mensaje.len().min(e.mensaje.len() - 1);
    while n > 0 && !mensaje.is_char_boundary(n) {
        n -= 1;
    }
    for (d, o) in e.mensaje.iter_mut().zip(mensaje.as_bytes()[..n].iter()) {
        *d = *o as c_char;
    }
    e.mensaje[n] = 0;
}

/// # Safety
/// `datos` apunta a `n` bytes legibles (o es nulo con `n` = 0); `nombre` es nulo o una cadena de C.
unsafe fn leer_interno(
    datos: *const u8,
    n: usize,
    nombre: *const c_char,
) -> Result<Proyecto, (i32, String)> {
    if datos.is_null() && n > 0 {
        return Err((LP_ERR_ARGUMENTO, "datos es NULL".into()));
    }
    let bytes: &[u8] = if n == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(datos, n)
    };
    let nombre = if nombre.is_null() {
        None
    } else {
        CStr::from_ptr(nombre).to_str().ok()
    };
    match catch_unwind(AssertUnwindSafe(|| nucleo::leer(bytes, nombre))) {
        Ok(Ok(p)) => Ok(p),
        Ok(Err(e)) => Err((codigo_de(&e), e.to_string())),
        Err(_) => Err((LP_ERR_INTERNO, MENSAJE_INTERNO.into())),
    }
}

/// Lee un proyecto de los bytes de un archivo. Devuelve NULL si falla (y llena `error`, si no es NULL).
///
/// # Safety
/// `datos` debe apuntar a `n` bytes; `nombre` (el del archivo, para reconocer el formato por la
/// extension si los bytes no bastan) es NULL o una cadena UTF-8 terminada en NUL.
#[no_mangle]
pub unsafe extern "C" fn lp_leer(
    datos: *const u8,
    n: usize,
    nombre: *const c_char,
    error: *mut LpError,
) -> *mut LpProyecto {
    match leer_interno(datos, n, nombre) {
        Ok(proyecto) => {
            poner_error(error, LP_OK, "");
            let origen = cadena(proyecto.propiedades.origen.texto().to_string());
            Box::into_raw(Box::new(LpProyecto {
                proyecto,
                origen,
                json: None,
                cronograma: None,
            }))
        }
        Err((codigo, mensaje)) => {
            poner_error(error, codigo, &mensaje);
            std::ptr::null_mut()
        }
    }
}

/// Libera un proyecto. NULL no hace nada.
///
/// # Safety
/// `p` debe venir de `lp_leer` y no haberse liberado ya.
#[no_mangle]
pub unsafe extern "C" fn lp_liberar(p: *mut LpProyecto) {
    if !p.is_null() {
        drop(Box::from_raw(p));
    }
}

/// El proyecto entero en JSON. La cadena es del proyecto: vale hasta `lp_liberar`.
///
/// # Safety
/// `p` es NULL o un proyecto vivo, y no se usa a la vez desde otro hilo.
#[no_mangle]
pub unsafe extern "C" fn lp_json(p: *mut LpProyecto) -> *const c_char {
    let Some(x) = p.as_mut() else {
        return std::ptr::null();
    };
    if x.json.is_none() {
        let proyecto = &x.proyecto;
        x.json = catch_unwind(AssertUnwindSafe(|| nucleo::json::a_json(proyecto)))
            .ok()
            .map(cadena);
    }
    x.json.as_ref().map_or(std::ptr::null(), |c| c.as_ptr())
}

/// El resumen para un visor de cronogramas, en JSON. La cadena es del proyecto.
///
/// # Safety
/// Como `lp_json`.
#[no_mangle]
pub unsafe extern "C" fn lp_cronograma_json(p: *mut LpProyecto) -> *const c_char {
    let Some(x) = p.as_mut() else {
        return std::ptr::null();
    };
    if x.cronograma.is_none() {
        let proyecto = &x.proyecto;
        x.cronograma = catch_unwind(AssertUnwindSafe(|| nucleo::cronograma::a_json(proyecto)))
            .ok()
            .map(cadena);
    }
    x.cronograma
        .as_ref()
        .map_or(std::ptr::null(), |c| c.as_ptr())
}

/// De que formato salio: «MSP 14», «MSPDI», «MPX», «P6 XER»... La cadena es del proyecto.
///
/// # Safety
/// `p` es NULL o un proyecto vivo.
#[no_mangle]
pub unsafe extern "C" fn lp_origen(p: *const LpProyecto) -> *const c_char {
    p.as_ref().map_or(std::ptr::null(), |x| x.origen.as_ptr())
}

/// # Safety
/// `p` es NULL o un proyecto vivo.
#[no_mangle]
pub unsafe extern "C" fn lp_numero_de_tareas(p: *const LpProyecto) -> usize {
    p.as_ref().map_or(0, |x| x.proyecto.tareas.len())
}

/// # Safety
/// `p` es NULL o un proyecto vivo.
#[no_mangle]
pub unsafe extern "C" fn lp_numero_de_recursos(p: *const LpProyecto) -> usize {
    p.as_ref().map_or(0, |x| x.proyecto.recursos.len())
}

/// # Safety
/// `p` es NULL o un proyecto vivo.
#[no_mangle]
pub unsafe extern "C" fn lp_numero_de_asignaciones(p: *const LpProyecto) -> usize {
    p.as_ref().map_or(0, |x| x.proyecto.asignaciones.len())
}

/// # Safety
/// `p` es NULL o un proyecto vivo.
#[no_mangle]
pub unsafe extern "C" fn lp_numero_de_calendarios(p: *const LpProyecto) -> usize {
    p.as_ref().map_or(0, |x| x.proyecto.calendarios.len())
}

/// Reconoce el formato sin leer el archivo: 0 desconocido, 1 .mpp/.mpt, 2 MSPDI, 3 MPX, 4 XER.
///
/// # Safety
/// Como `lp_leer`.
#[no_mangle]
pub unsafe extern "C" fn lp_detectar(datos: *const u8, n: usize, nombre: *const c_char) -> i32 {
    if datos.is_null() && n > 0 {
        return 0;
    }
    let bytes: &[u8] = if n == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(datos, n)
    };
    let nombre = if nombre.is_null() {
        None
    } else {
        CStr::from_ptr(nombre).to_str().ok()
    };
    match nucleo::detectar(bytes, nombre) {
        None => 0,
        Some(nucleo::Formato::Mpp) => 1,
        Some(nucleo::Formato::Mspdi) => 2,
        Some(nucleo::Formato::Mpx) => 3,
        Some(nucleo::Formato::Xer) => 4,
    }
}

/// Version de la biblioteca («0.1.0»). Cadena estatica.
#[no_mangle]
pub extern "C" fn lp_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// `sizeof(LpError)`, para que quien enlaza compruebe que su cabecera es la de esta biblioteca.
#[no_mangle]
pub extern "C" fn lp_tamano_de_error() -> usize {
    std::mem::size_of::<LpError>()
}

/// Lee y devuelve de una vez el JSON (`cronograma` distinto de 0: el resumen para el visor). La
/// cadena devuelta se libera con `lp_liberar_cadena`. NULL si falla.
///
/// # Safety
/// Como `lp_leer`.
#[no_mangle]
pub unsafe extern "C" fn lp_leer_json(
    datos: *const u8,
    n: usize,
    nombre: *const c_char,
    cronograma: i32,
    error: *mut LpError,
) -> *mut c_char {
    let r = leer_interno(datos, n, nombre).and_then(|p| {
        catch_unwind(AssertUnwindSafe(|| {
            if cronograma != 0 {
                nucleo::cronograma::a_json(&p)
            } else {
                nucleo::json::a_json(&p)
            }
        }))
        .map_err(|_| (LP_ERR_INTERNO, MENSAJE_INTERNO.to_string()))
    });
    match r {
        Ok(json) => {
            poner_error(error, LP_OK, "");
            cadena(json).into_raw()
        }
        Err((codigo, mensaje)) => {
            poner_error(error, codigo, &mensaje);
            std::ptr::null_mut()
        }
    }
}

/// Libera una cadena devuelta por `lp_leer_json`. NULL no hace nada.
///
/// # Safety
/// `s` debe venir de `lp_leer_json` y no haberse liberado ya.
#[no_mangle]
pub unsafe extern "C" fn lp_liberar_cadena(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// Wasm: reserva `n` bytes en la memoria del modulo para que el anfitrion copie ahi el archivo.
/// Se liberan con `lp_soltar(ptr, n)`.
#[cfg(target_family = "wasm")]
#[no_mangle]
pub extern "C" fn lp_reservar(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Wasm: libera lo reservado con `lp_reservar(n)`.
///
/// # Safety
/// `ptr` y `n` deben ser los de una llamada a `lp_reservar` aun no liberada.
#[cfg(target_family = "wasm")]
#[no_mangle]
pub unsafe extern "C" fn lp_soltar(ptr: *mut u8, n: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, n.max(1)));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MPX: &[u8] = b"MPX,Microsoft Project for Windows,4.0,ANSI\r\n61,1,90,98,50,51\r\n70,Obra,1,1,07/01/03,08/01/03\r\n";

    #[test]
    fn ida_y_vuelta() {
        unsafe {
            let mut e = LpError {
                codigo: -1,
                mensaje: [0; 256],
            };
            let p = lp_leer(MPX.as_ptr(), MPX.len(), std::ptr::null(), &mut e);
            assert!(!p.is_null());
            assert_eq!(e.codigo, LP_OK);
            assert_eq!(lp_numero_de_tareas(p), 1);
            assert_eq!(CStr::from_ptr(lp_origen(p)).to_str().unwrap(), "MPX");
            let j = CStr::from_ptr(lp_cronograma_json(p)).to_str().unwrap();
            assert!(j.contains("\"nombre\":\"Obra\""));
            assert!(CStr::from_ptr(lp_json(p))
                .to_str()
                .unwrap()
                .starts_with("{\"propiedades\""));
            lp_liberar(p);
            let s = lp_leer_json(
                MPX.as_ptr(),
                MPX.len(),
                std::ptr::null(),
                1,
                std::ptr::null_mut(),
            );
            assert!(CStr::from_ptr(s)
                .to_str()
                .unwrap()
                .contains("\"origen\":\"MPX\""));
            lp_liberar_cadena(s);
            assert_eq!(lp_detectar(MPX.as_ptr(), MPX.len(), std::ptr::null()), 3);
        }
    }

    #[test]
    fn errores() {
        unsafe {
            let mut e = LpError {
                codigo: -1,
                mensaje: [0; 256],
            };
            let basura = b"no soy un proyecto";
            assert!(lp_leer(basura.as_ptr(), basura.len(), std::ptr::null(), &mut e).is_null());
            assert_eq!(e.codigo, LP_ERR_FORMATO_DESCONOCIDO);
            assert!(CStr::from_ptr(e.mensaje.as_ptr())
                .to_str()
                .unwrap()
                .contains("formato desconocido"));
            assert!(lp_leer(std::ptr::null(), 5, std::ptr::null(), &mut e).is_null());
            assert_eq!(e.codigo, LP_ERR_ARGUMENTO);
            assert!(lp_leer(std::ptr::null(), 0, std::ptr::null(), std::ptr::null_mut()).is_null());
            assert!(lp_json(std::ptr::null_mut()).is_null());
            lp_liberar(std::ptr::null_mut());
            lp_liberar_cadena(std::ptr::null_mut());
            assert_eq!(lp_tamano_de_error(), 260);
        }
    }
}
