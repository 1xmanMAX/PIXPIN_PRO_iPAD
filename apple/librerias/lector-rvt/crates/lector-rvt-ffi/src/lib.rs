//! La API en C de lector-rvt: una manija (`LrvtDoc*`) y JSON.
//!
//! Todo esta en `include/lector_rvt.h`. Reglas:
//!
//! - Ningun panico cruza la frontera (`catch_unwind` en cada funcion; un
//!   panico vuelve como `LRVT_ERR_INTERNO`).
//! - Las cadenas que devuelven las funciones `*_json` son del que llama y se
//!   liberan con `lrvt_string_free`; los bytes de `lrvt_inflate_stream`, con
//!   `lrvt_bytes_free`. La miniatura de `lrvt_preview_png` es del documento
//!   (vale hasta `lrvt_free`).
//! - Un documento abierto es de solo lectura y se puede usar desde varios
//!   hilos.
//! - `lrvt_open_path` no existe en Wasm; alli se usan `lrvt_alloc` y
//!   `lrvt_dealloc` para pasar los bytes.
//! - El modelo (`LRVT_JSON_MODELO`) se arma una vez por documento y queda
//!   guardado; la geometria y el IFC se arman en cada llamada.
//!
//! El nucleo no tiene `unsafe`; este crate si, solo para leer y escribir los
//! punteros que llegan de C.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(feature = "jni")]
mod jni_android;

use nucleo::geometria::Detalle;
use nucleo::{Error, Miniatura, Modelo, Revit};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

/// Codigos de error (`LRVT_ERR_*` en la cabecera).
pub const LRVT_OK: i32 = 0;
pub const LRVT_ERR_ARGUMENTO: i32 = 9;
pub const LRVT_ERR_INTERNO: i32 = 10;

/// Que JSON pedir (`lrvt_json`).
pub const LRVT_JSON_RESUMEN: i32 = 0;
pub const LRVT_JSON_PARTICIONES: i32 = 1;
pub const LRVT_JSON_ELEMENTOS: i32 = 2;
pub const LRVT_JSON_NIVELES: i32 = 3;
pub const LRVT_JSON_ESQUEMA: i32 = 4;
pub const LRVT_JSON_SUBPROYECTOS: i32 = 5;
pub const LRVT_JSON_MODELO: i32 = 6;

/// Niveles de detalle de la geometria (`lrvt_mesh_buffer`, `lrvt_ifc`).
pub const LRVT_DETALLE_BAJO: i32 = 0;
pub const LRVT_DETALLE_MEDIO: i32 = 1;
pub const LRVT_DETALLE_ALTO: i32 = 2;

/// El error que vuelve por puntero (`LrvtError` en C).
#[repr(C)]
pub struct LrvtError {
    pub code: i32,
    /// UTF-8 con NUL; vale hasta la siguiente llamada en el mismo hilo.
    pub message: *const c_char,
}

/// El documento abierto (opaco en C).
pub struct LrvtDoc {
    revit: Revit,
    miniatura: OnceLock<Option<Miniatura>>,
    modelo: OnceLock<Result<Modelo, Error>>,
}

impl LrvtDoc {
    pub fn nuevo(revit: Revit) -> Self {
        Self {
            revit,
            miniatura: OnceLock::new(),
            modelo: OnceLock::new(),
        }
    }
    /// El modelo, armado una vez.
    pub fn modelo(&self) -> Result<&Modelo, Error> {
        self.modelo
            .get_or_init(|| self.revit.modelo())
            .as_ref()
            .map_err(Clone::clone)
    }
}

fn detalle(d: i32) -> Detalle {
    match d {
        LRVT_DETALLE_BAJO => Detalle::Bajo,
        LRVT_DETALLE_ALTO => Detalle::Alto,
        _ => Detalle::Medio,
    }
}

thread_local! {
    static ULTIMO: RefCell<CString> = RefCell::new(CString::default());
}

fn poner_error(code: i32, msg: &str, err: *mut LrvtError) {
    let c = CString::new(msg.replace('\0', " ")).unwrap_or_default();
    ULTIMO.with(|u| {
        *u.borrow_mut() = c;
        if !err.is_null() {
            let p = u.borrow().as_ptr();
            // SAFETY: el que llama pasa NULL o un `LrvtError` valido y escribible.
            unsafe {
                (*err).code = code;
                (*err).message = p;
            }
        }
    });
}

fn limpiar(err: *mut LrvtError) {
    poner_error(LRVT_OK, "", err);
}

fn de_error(e: &Error, err: *mut LrvtError) {
    poner_error(e.codigo(), &e.to_string(), err);
}

/// Corre `f` sin dejar salir un panico.
fn seguro<T>(err: *mut LrvtError, si_falla: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            poner_error(LRVT_ERR_INTERNO, "error interno del lector", err);
            si_falla
        }
    }
}

fn abrir(r: Result<Revit, Error>, err: *mut LrvtError) -> *mut LrvtDoc {
    match r {
        Ok(revit) => {
            limpiar(err);
            Box::into_raw(Box::new(LrvtDoc::nuevo(revit)))
        }
        Err(e) => {
            de_error(&e, err);
            std::ptr::null_mut()
        }
    }
}

/// `"0.1.0"` (estatica).
#[unsafe(no_mangle)]
pub extern "C" fn lrvt_version() -> *const c_char {
    static V: OnceLock<CString> = OnceLock::new();
    V.get_or_init(|| CString::new(nucleo::VERSION).unwrap_or_default())
        .as_ptr()
}

/// Abre unos bytes (se copian). NULL si falla; `err` puede ser NULL.
///
/// # Safety
/// `data` apunta a `len` bytes legibles (o es NULL con `len` 0); `err` es NULL o valido.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_open_bytes(
    data: *const u8,
    len: usize,
    err: *mut LrvtError,
) -> *mut LrvtDoc {
    seguro(err, std::ptr::null_mut(), || {
        if data.is_null() && len > 0 {
            poner_error(LRVT_ERR_ARGUMENTO, "datos nulos", err);
            return std::ptr::null_mut();
        }
        let v = if len == 0 {
            Vec::new()
        } else {
            // SAFETY: lo garantiza el que llama (ver arriba).
            unsafe { std::slice::from_raw_parts(data, len) }.to_vec()
        };
        abrir(Revit::abrir_bytes(v), err)
    })
}

/// Abre un archivo del disco sin cargarlo entero (UTF-8). No existe en Wasm.
///
/// # Safety
/// `path` es una cadena C valida; `err` es NULL o valido.
#[cfg(not(target_family = "wasm"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_open_path(path: *const c_char, err: *mut LrvtError) -> *mut LrvtDoc {
    seguro(err, std::ptr::null_mut(), || {
        if path.is_null() {
            poner_error(LRVT_ERR_ARGUMENTO, "ruta nula", err);
            return std::ptr::null_mut();
        }
        // SAFETY: cadena C valida (la garantiza el que llama).
        let ruta = unsafe { CStr::from_ptr(path) }
            .to_string_lossy()
            .into_owned();
        abrir(Revit::abrir_archivo(std::path::Path::new(&ruta)), err)
    })
}

/// Libera el documento (NULL no hace nada).
///
/// # Safety
/// `doc` salio de `lrvt_open_*` y no se libero antes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_free(doc: *mut LrvtDoc) {
    if !doc.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: viene de Box::into_raw en `abrir`.
            drop(unsafe { Box::from_raw(doc) });
        }));
    }
}

/// El ultimo mensaje de error de este hilo ("" si no hubo).
#[unsafe(no_mangle)]
pub extern "C" fn lrvt_error_message() -> *const c_char {
    ULTIMO.with(|u| u.borrow().as_ptr())
}

fn doc<'a>(d: *const LrvtDoc) -> Option<&'a LrvtDoc> {
    // SAFETY: el que llama pasa NULL o un documento vivo de `lrvt_open_*`.
    unsafe { d.as_ref() }
}

/// El ano de la version de Revit (2024…), 0 si no se supo, -1 si `doc` es NULL.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_revit_version(d: *const LrvtDoc) -> i32 {
    doc(d).map_or(-1, |d| d.revit.info().version as i32)
}

/// 1 si es de trabajo compartido, 0 si no, -1 si no se sabe.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_is_workshared(d: *const LrvtDoc) -> i32 {
    doc(d)
        .and_then(|d| d.revit.info().compartido)
        .map_or(-1, i32::from)
}

/// 1 si es una familia (`PartAtom`), 0 si es un proyecto, -1 si `doc` es NULL.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_is_family(d: *const LrvtDoc) -> i32 {
    doc(d).map_or(-1, |d| {
        i32::from(d.revit.tipo() == nucleo::TipoDocumento::Familia)
    })
}

fn a_c(s: String) -> *mut c_char {
    CString::new(s.replace('\0', " "))
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

/// El JSON pedido (`LRVT_JSON_*`) o NULL si falla (ver `lrvt_error_message`).
/// `LRVT_JSON_RESUMEN` es barato (se leyo al abrir); los demas descomprimen.
pub fn json_de(d: &LrvtDoc, que: i32) -> Result<String, (i32, String)> {
    let r = &d.revit;
    let e = |e: Error| (e.codigo(), e.to_string());
    let s = match que {
        LRVT_JSON_RESUMEN => serde_json::to_string(&r.resumen()),
        LRVT_JSON_PARTICIONES => serde_json::to_string(&r.indexar_particiones().map_err(e)?),
        LRVT_JSON_ELEMENTOS => serde_json::to_string(&r.elementos().map_err(e)?),
        LRVT_JSON_NIVELES => serde_json::to_string(&r.niveles().map_err(e)?),
        LRVT_JSON_ESQUEMA => serde_json::to_string(&r.esquema().map_err(e)?),
        LRVT_JSON_SUBPROYECTOS => serde_json::to_string(&r.subproyectos().map_err(e)?),
        LRVT_JSON_MODELO => serde_json::to_string(d.modelo().map_err(e)?),
        _ => return Err((LRVT_ERR_ARGUMENTO, "JSON desconocido".into())),
    };
    s.map_err(|x| (LRVT_ERR_INTERNO, x.to_string()))
}

/// Ver [`json_de`]. Liberar con `lrvt_string_free`.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_json(d: *const LrvtDoc, que: i32) -> *mut c_char {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(d) = doc(d) else {
            poner_error(LRVT_ERR_ARGUMENTO, "documento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        match json_de(d, que) {
            Ok(s) => {
                limpiar(std::ptr::null_mut());
                a_c(s)
            }
            Err((c, m)) => {
                poner_error(c, &m, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// Atajo de `lrvt_json(doc, LRVT_JSON_RESUMEN)`.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_summary_json(d: *const LrvtDoc) -> *mut c_char {
    // SAFETY: mismas condiciones.
    unsafe { lrvt_json(d, LRVT_JSON_RESUMEN) }
}

/// Libera una cadena de `lrvt_*json` (NULL no hace nada).
///
/// # Safety
/// `s` salio de esta libreria y no se libero antes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: viene de CString::into_raw.
        drop(unsafe { CString::from_raw(s) });
    }
}

/// La miniatura PNG: 1 y los punteros llenos, 0 si el archivo no trae, -1
/// si falla. Los bytes son del documento (validos hasta `lrvt_free`).
/// Cualquiera de los punteros de salida puede ser NULL.
///
/// # Safety
/// `doc` es NULL o un documento vivo; los punteros de salida, NULL o escribibles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_preview_png(
    d: *const LrvtDoc,
    data: *mut *const u8,
    len: *mut usize,
    width: *mut u32,
    height: *mut u32,
) -> i32 {
    seguro(std::ptr::null_mut(), -1, || {
        let Some(d) = doc(d) else { return -1 };
        let m = d
            .miniatura
            .get_or_init(|| d.revit.miniatura().ok().flatten());
        let Some(m) = m else { return 0 };
        // SAFETY: punteros NULL o escribibles (los garantiza el que llama).
        unsafe {
            if !data.is_null() {
                *data = m.png.as_ptr();
            }
            if !len.is_null() {
                *len = m.png.len();
            }
            if !width.is_null() {
                *width = m.ancho;
            }
            if !height.is_null() {
                *height = m.alto;
            }
        }
        1
    })
}

/// Un flujo descomprimido entero (`Partitions/46`, `Global/Latest`…). NULL
/// si falla. Liberar con `lrvt_bytes_free(p, *len)`.
///
/// # Safety
/// `doc` es NULL o un documento vivo; `path` una cadena C; `len` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_inflate_stream(
    d: *const LrvtDoc,
    path: *const c_char,
    len: *mut usize,
) -> *mut u8 {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let (Some(d), false, false) = (doc(d), path.is_null(), len.is_null()) else {
            poner_error(LRVT_ERR_ARGUMENTO, "argumento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        // SAFETY: cadena C valida.
        let ruta = unsafe { CStr::from_ptr(path) }
            .to_string_lossy()
            .into_owned();
        match d.revit.inflar_flujo(&ruta) {
            Ok(x) => {
                limpiar(std::ptr::null_mut());
                let b = x.datos.into_boxed_slice();
                // SAFETY: `len` escribible.
                unsafe { *len = b.len() };
                Box::into_raw(b).cast::<u8>()
            }
            Err(e) => {
                de_error(&e, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// Los registros de un elemento (cabecera, cuerpo y grafico) leidos con el
/// esquema, en JSON: cada objeto con su clase y sus campos por nombre. NULL
/// si falla. Recorre todas las particiones (para inspeccionar, no para
/// recorrer el modelo: para eso, `LRVT_JSON_MODELO`).
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_element_json(d: *const LrvtDoc, id: u32) -> *mut c_char {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(d) = doc(d) else {
            poner_error(LRVT_ERR_ARGUMENTO, "documento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        let r = d
            .revit
            .registros_de(id)
            .map_err(|e| (e.codigo(), e.to_string()))
            .and_then(|v| serde_json::to_string(&v).map_err(|x| (LRVT_ERR_INTERNO, x.to_string())));
        match r {
            Ok(s) => {
                limpiar(std::ptr::null_mut());
                a_c(s)
            }
            Err((c, m)) => {
                poner_error(c, &m, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// El bufer binario de mallas (formato `LRVM`, ver la cabecera) con los
/// elementos de modelo del documento: la geometria de cada tipo una vez y
/// los ejemplares como referencias. NULL si falla. Liberar con
/// `lrvt_bytes_free(p, *len)`.
///
/// # Safety
/// `doc` es NULL o un documento vivo; `len` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_mesh_buffer(
    d: *const LrvtDoc,
    detail: i32,
    len: *mut usize,
) -> *mut u8 {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let (Some(d), false) = (doc(d), len.is_null()) else {
            poner_error(LRVT_ERR_ARGUMENTO, "argumento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        match bufer_de(d, detail) {
            Ok(b) => {
                limpiar(std::ptr::null_mut());
                let b = b.into_boxed_slice();
                // SAFETY: `len` escribible.
                unsafe { *len = b.len() };
                Box::into_raw(b).cast::<u8>()
            }
            Err(e) => {
                de_error(&e, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// El bufer `LRVM` de un documento (lo usan la API en C y el puente JNI).
pub fn bufer_de(d: &LrvtDoc, detail: i32) -> Result<Vec<u8>, Error> {
    let m = d.modelo()?;
    let g = d.revit.geometria(detalle(detail))?;
    let ids: std::collections::BTreeSet<u32> = m
        .elementos
        .iter()
        .filter(|e| !e.es_tipo && e.vista.is_none() && e.categoria.is_some_and(|c| c < 0))
        .map(|e| e.id)
        .collect();
    Ok(nucleo::geometria::buffer::serializar(&g, &|i| {
        ids.contains(&i)
    }))
}

/// La escena del documento en el bufer `LRVE` (lo usan la API en C y el
/// puente JNI): lo que se dibuja, ya en metros y con sus colores.
pub fn escena_de(d: &LrvtDoc, detail: i32) -> Result<Vec<u8>, Error> {
    let e = d.revit.escena(detalle(detail))?;
    Ok(nucleo::escena::serializar(&e))
}

/// La escena del documento, lista para dibujar, en el bufer binario `LRVE`
/// (formato en la cabecera): cada elemento de obra con su clase IFC, su
/// nombre, su nivel y su malla en metros partida por material, con su
/// color. NULL si falla. Liberar con `lrvt_bytes_free(p, len)`.
///
/// # Safety
/// `doc` es NULL o un documento vivo; `len` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_scene_buffer(
    d: *const LrvtDoc,
    detail: i32,
    len: *mut usize,
) -> *mut u8 {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let (Some(d), false) = (doc(d), len.is_null()) else {
            poner_error(LRVT_ERR_ARGUMENTO, "argumento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        match escena_de(d, detail) {
            Ok(b) => {
                limpiar(std::ptr::null_mut());
                let b = b.into_boxed_slice();
                // SAFETY: `len` escribible.
                unsafe { *len = b.len() };
                Box::into_raw(b).cast::<u8>()
            }
            Err(e) => {
                de_error(&e, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// El IFC4 del documento (texto STEP). NULL si falla. Liberar con
/// `lrvt_string_free`.
///
/// # Safety
/// `doc` es NULL o un documento vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_ifc(d: *const LrvtDoc, detail: i32) -> *mut c_char {
    seguro(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(d) = doc(d) else {
            poner_error(LRVT_ERR_ARGUMENTO, "documento nulo", std::ptr::null_mut());
            return std::ptr::null_mut();
        };
        match d.revit.a_ifc(detalle(detail)) {
            Ok((s, _)) => {
                limpiar(std::ptr::null_mut());
                a_c(s)
            }
            Err(e) => {
                de_error(&e, std::ptr::null_mut());
                std::ptr::null_mut()
            }
        }
    })
}

/// Libera bytes de `lrvt_inflate_stream` o de `lrvt_alloc`.
///
/// # Safety
/// `p` y `len` son exactamente los que dio la libreria.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_bytes_free(p: *mut u8, len: usize) {
    if !p.is_null() {
        // SAFETY: viene de Box<[u8]> con ese largo.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, len)) });
    }
}

/// Reserva `len` bytes (para pasarle datos desde JavaScript en Wasm).
#[unsafe(no_mangle)]
pub extern "C" fn lrvt_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast::<u8>()
}

/// Libera lo de `lrvt_alloc`.
///
/// # Safety
/// `p` y `len` son exactamente los de `lrvt_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrvt_dealloc(p: *mut u8, len: usize) {
    // SAFETY: mismas condiciones.
    unsafe { lrvt_bytes_free(p, len) }
}

/// `sizeof(LrvtError)` del lado de Rust, para validar enlaces.
#[unsafe(no_mangle)]
pub extern "C" fn lrvt_error_size() -> usize {
    std::mem::size_of::<LrvtError>()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_ida_y_vuelta() {
        let b = nucleo::sintetico::revit_sintetico();
        let mut err = LrvtError {
            code: -1,
            message: std::ptr::null(),
        };
        // SAFETY: punteros validos de esta prueba.
        unsafe {
            let d = lrvt_open_bytes(b.as_ptr(), b.len(), &mut err);
            assert!(!d.is_null());
            assert_eq!(err.code, 0);
            assert_eq!(lrvt_revit_version(d), 2024);
            assert_eq!(lrvt_is_workshared(d), 1);
            assert_eq!(lrvt_is_family(d), 1);
            for que in 0..=5 {
                let j = lrvt_json(d, que);
                assert!(!j.is_null(), "json {que}");
                let v: serde_json::Value =
                    serde_json::from_str(CStr::from_ptr(j).to_str().unwrap()).unwrap();
                assert!(!v.is_null());
                lrvt_string_free(j);
            }
            assert!(lrvt_json(d, 99).is_null());
            let (mut p, mut n, mut w, mut h) = (std::ptr::null(), 0usize, 0u32, 0u32);
            assert_eq!(lrvt_preview_png(d, &mut p, &mut n, &mut w, &mut h), 1);
            assert_eq!((w, h), (16, 9));
            assert_eq!(
                std::slice::from_raw_parts(p, 8),
                &nucleo::vista_previa::FIRMA_PNG
            );
            let ruta = CString::new("Partitions/67").unwrap();
            let mut n = 0usize;
            let x = lrvt_inflate_stream(d, ruta.as_ptr(), &mut n);
            assert_eq!(n, 270_015);
            lrvt_bytes_free(x, n);
            lrvt_free(d);

            let d = lrvt_open_bytes(b"no".as_ptr(), 2, &mut err);
            assert!(d.is_null());
            assert_eq!(err.code, 1);
            assert!(!CStr::from_ptr(err.message).to_bytes().is_empty());
            assert!(lrvt_open_bytes(std::ptr::null(), 5, std::ptr::null_mut()).is_null());
            assert_eq!(lrvt_revit_version(std::ptr::null()), -1);
            lrvt_free(std::ptr::null_mut());
        }
    }

    #[test]
    fn modelo_geometria_e_ifc() {
        let b = nucleo::sintetico::modelo_sintetico();
        // SAFETY: punteros validos de esta prueba.
        unsafe {
            let d = lrvt_open_bytes(b.as_ptr(), b.len(), std::ptr::null_mut());
            assert!(!d.is_null());
            let j = lrvt_json(d, LRVT_JSON_MODELO);
            assert!(!j.is_null());
            let v: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(j).to_str().unwrap()).unwrap();
            assert_eq!(v["elementos"].as_array().unwrap().len(), 2);
            assert_eq!(v["niveles"][0]["nombre"], "Nivel 1");
            lrvt_string_free(j);
            let j = lrvt_element_json(d, 200);
            let v: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(j).to_str().unwrap()).unwrap();
            assert_eq!(v.as_array().unwrap().len(), 3);
            assert_eq!(v[1]["objetos"][0]["clase"], "SWall");
            lrvt_string_free(j);
            let mut n = 0usize;
            let p = lrvt_mesh_buffer(d, LRVT_DETALLE_MEDIO, &mut n);
            assert!(!p.is_null() && n > 20);
            assert_eq!(std::slice::from_raw_parts(p, 4), b"LRVM");
            lrvt_bytes_free(p, n);
            let s = lrvt_ifc(d, LRVT_DETALLE_BAJO);
            assert!(CStr::from_ptr(s).to_str().unwrap().contains("IFCWALL("));
            lrvt_string_free(s);
            assert!(lrvt_ifc(std::ptr::null(), 0).is_null());
            lrvt_free(d);
        }
    }
}
