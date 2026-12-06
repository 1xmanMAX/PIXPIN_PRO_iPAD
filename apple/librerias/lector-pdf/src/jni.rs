//! **El puente JNI de la app** (feature `jni`): `com.forge.pixpin.pdf.nativo.PdfNativo`.
//!
//! ```kotlin
//! @JvmStatic external fun abrir(ruta: String, clave: String?): Long     // 0 si no se pudo (ver ultimoError)
//! @JvmStatic external fun cerrar(h: Long)
//! @JvmStatic external fun info(h: Long): String?                        // JSON
//! @JvmStatic external fun geometria(h: Long): FloatArray?               // 10 por página
//! @JvmStatic external fun renglones(h: Long, pagina: Int): String?      // JSON
//! @JvmStatic external fun texto(h: Long, pagina: Int): String?
//! @JvmStatic external fun indice(h: Long): String?                      // JSON
//! @JvmStatic external fun etiquetas(h: Long): String?                   // JSON o "null"
//! @JvmStatic external fun enlaces(h: Long, pagina: Int): String?        // JSON
//! @JvmStatic external fun anotaciones(h: Long, pagina: Int): String?    // JSON
//! @JvmStatic external fun indexar(h: Long, dir: String?, hilos: Int): Int
//! @JvmStatic external fun buscar(h: Long, q: String, dir: String?, hilos: Int, max: Int): String?
//! @JvmStatic external fun palabras(h: Long): Int
//! @JvmStatic external fun progreso(h: Long): Int
//! @JvmStatic external fun cancelar(h: Long)
//! @JvmStatic external fun ultimoError(): String?
//! @JvmStatic external fun carpetaOcr(dir: String?)                     // dónde se guardan las capas de OCR
//! @JvmStatic external fun sinTexto(h: Long): IntArray?                  // páginas sin capa de texto ni OCR
//! @JvmStatic external fun ponerOcr(h: Long, pagina: Int, palabras: String, cajas: FloatArray, porRenglon: IntArray): Int
//! ```
//!
//! El asa es un `Box<Arc<Documento>>` en bruto. La clase de Kotlin no usa un asa después de cerrarla (lo guarda con
//! un candado de lectura y escritura). **Nada entra en pánico hacia la JVM**: cada función va dentro de
//! `catch_unwind` y un fallo es un `null` (o un número negativo), con el porqué en `ultimoError`.

use crate::documento::Documento;
use crate::json;
use jni::objects::{JClass, JString};
use jni::objects::{JFloatArray, JIntArray};
use jni::sys::{jfloatArray, jint, jintArray, jlong, jstring};
use jni::JNIEnv;
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;

thread_local! {
    static ULTIMO: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn apuntar(e: impl ToString) {
    ULTIMO.with(|u| *u.borrow_mut() = Some(e.to_string()));
}

fn asa(h: jlong) -> Option<Arc<Documento>> {
    if h == 0 {
        return None;
    }
    // SAFETY: `h` sale de `abrir` (Box::into_raw) y Kotlin no lo usa tras `cerrar` (candado de escritura).
    let b = unsafe { &*(h as *const Arc<Documento>) };
    Some(b.clone())
}

fn texto_java(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(|x| x.into())
}

fn a_java(env: &mut JNIEnv, s: Option<String>) -> jstring {
    match s {
        Some(s) => env.new_string(s).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

fn seguro<T>(def: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            apuntar("fallo interno del lector de PDF");
            def
        }
    }
}

macro_rules! cadena_de {
    ($nombre:ident, |$d:ident $(, $p:ident : $t:ty)*| $cuerpo:expr) => {
        #[no_mangle]
        pub extern "system" fn $nombre(mut env: JNIEnv, _c: JClass, h: jlong $(, $p: $t)*) -> jstring {
            let r = seguro(None, || {
                let $d = asa(h)?;
                $cuerpo
            });
            a_java(&mut env, r)
        }
    };
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_abrir(mut env: JNIEnv, _c: JClass, ruta: JString, clave: JString) -> jlong {
    let ruta = texto_java(&mut env, &ruta);
    let clave = texto_java(&mut env, &clave);
    seguro(0, || {
        let Some(ruta) = ruta else { return 0 };
        match Documento::abrir(&ruta, clave.as_deref().map(str::as_bytes)) {
            Ok(d) => Box::into_raw(Box::new(Arc::new(d))) as jlong,
            Err(e) => {
                apuntar(e);
                0
            }
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_cerrar(_env: JNIEnv, _c: JClass, h: jlong) {
    seguro((), || {
        if h != 0 {
            // SAFETY: ver `asa`; tras esto Kotlin olvida el asa.
            drop(unsafe { Box::from_raw(h as *mut Arc<Documento>) });
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_ultimoError(mut env: JNIEnv, _c: JClass) -> jstring {
    let e = ULTIMO.with(|u| u.borrow_mut().take());
    a_java(&mut env, e)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_version(mut env: JNIEnv, _c: JClass) -> jstring {
    a_java(&mut env, Some(env!("CARGO_PKG_VERSION").to_string()))
}

cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_info, |d| Some(json::info(&d)));
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_indice, |d| Some(json::indice(&d.indice_documento())));
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_etiquetas, |d| Some(json::etiquetas(&d.etiquetas())));
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_enlaces, |d, pagina: jint| {
    (pagina >= 0 && (pagina as usize) < d.num_paginas()).then(|| json::enlaces(&d.enlaces(pagina as usize)))
});
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_anotaciones, |d, pagina: jint| {
    (pagina >= 0 && (pagina as usize) < d.num_paginas()).then(|| json::anotaciones(&d.anotaciones(pagina as usize)))
});
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_renglones, |d, pagina: jint| {
    if pagina < 0 {
        return None;
    }
    match d.texto_de_pagina(pagina as usize) {
        Ok(t) => Some(json::renglones(&t)),
        Err(e) => {
            apuntar(e);
            None
        }
    }
});
cadena_de!(Java_com_forge_pixpin_pdf_nativo_PdfNativo_texto, |d, pagina: jint| {
    if pagina < 0 {
        return None;
    }
    match d.texto_de_pagina(pagina as usize) {
        Ok(t) => Some(t.texto_corrido()),
        Err(e) => {
            apuntar(e);
            None
        }
    }
});

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_geometria(env: JNIEnv, _c: JClass, h: jlong) -> jfloatArray {
    let v = seguro(None, || asa(h).map(|d| json::geometria(&d)));
    let Some(v) = v else { return std::ptr::null_mut() };
    match env.new_float_array(v.len() as i32) {
        Ok(a) => {
            if env.set_float_array_region(&a, 0, &v).is_err() {
                return std::ptr::null_mut();
            }
            a.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

fn indexar(d: &Documento, dir: Option<String>, hilos: jint) -> jint {
    d.seguir();
    match d.indexar(dir.as_deref().map(PathBuf::from).as_deref(), hilos.max(1) as usize) {
        Ok(ix) => ix.num_paginas() as jint,
        Err(crate::Error::Cancelado) => -2,
        Err(crate::Error::Clave) => -3,
        Err(e) => {
            apuntar(e);
            -1
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_indexar(mut env: JNIEnv, _c: JClass, h: jlong, dir: JString, hilos: jint) -> jint {
    let dir = texto_java(&mut env, &dir);
    seguro(-1, || match asa(h) {
        Some(d) => indexar(&d, dir, hilos),
        None => -1,
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_buscar(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    q: JString,
    dir: JString,
    hilos: jint,
    max: jint,
) -> jstring {
    let q = texto_java(&mut env, &q);
    let dir = texto_java(&mut env, &dir);
    let r = seguro(None, || {
        let d = asa(h)?;
        let q = q?;
        if indexar(&d, dir, hilos) < 0 {
            return None;
        }
        let ix = d.indice.read().unwrap().clone()?;
        Some(json::aciertos(&ix.buscar(&q, max.max(1) as usize)))
    });
    a_java(&mut env, r)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_palabras(_env: JNIEnv, _c: JClass, h: jlong) -> jint {
    seguro(-1, || {
        asa(h)
            .and_then(|d| d.indice.read().unwrap().as_ref().map(|ix| ix.palabras().min(i32::MAX as usize) as jint))
            .unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_progreso(_env: JNIEnv, _c: JClass, h: jlong) -> jint {
    seguro(0, || asa(h).map(|d| d.progreso() as jint).unwrap_or(0))
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_cancelar(_env: JNIEnv, _c: JClass, h: jlong) {
    seguro((), || {
        if let Some(d) = asa(h) {
            d.cancelar();
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_carpetaOcr(mut env: JNIEnv, _c: JClass, dir: JString) {
    let d = texto_java(&mut env, &dir);
    seguro((), || crate::ocr::poner_carpeta(d.as_deref().map(std::path::Path::new)))
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_sinTexto(env: JNIEnv, _c: JClass, h: jlong) -> jintArray {
    let v = seguro(None, || asa(h).map(|d| d.paginas_sin_texto()));
    let Some(v) = v else { return std::ptr::null_mut() };
    let a: Vec<jint> = v.into_iter().map(|x| x as jint).collect();
    match env.new_int_array(a.len() as i32) {
        Ok(arr) => {
            let _ = env.set_int_array_region(&arr, 0, &a);
            arr.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// Lo que leyó el OCR de una página: las palabras separadas por U+0001, sus cajas (4 por palabra, en fracciones de lo
/// que se ve) y cuántas palabras tiene cada renglón. Devuelve 0 o −1 (ver `ultimoError`).
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfNativo_ponerOcr(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    palabras: JString,
    cajas: JFloatArray,
    por_renglon: JIntArray,
) -> jint {
    let Some(textos) = texto_java(&mut env, &palabras) else { return -1 };
    let nc = env.get_array_length(&cajas).unwrap_or(0).max(0) as usize;
    let mut c = vec![0f32; nc];
    if env.get_float_array_region(&cajas, 0, &mut c).is_err() {
        return -1;
    }
    let nr = env.get_array_length(&por_renglon).unwrap_or(0).max(0) as usize;
    let mut pr = vec![0i32; nr];
    if env.get_int_array_region(&por_renglon, 0, &mut pr).is_err() {
        return -1;
    }
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        let ws: Vec<&str> = if textos.is_empty() { Vec::new() } else { textos.split('\u{1}').collect() };
        let mut k = 0usize;
        let mut renglones = Vec::with_capacity(pr.len());
        for &n in &pr {
            let mut r = crate::ocr::RenglonOcr { palabras: Vec::new() };
            for _ in 0..n.max(0) {
                if k >= ws.len() || 4 * k + 3 >= c.len() {
                    break;
                }
                r.palabras.push((ws[k].to_string(), [c[4 * k], c[4 * k + 1], c[4 * k + 2], c[4 * k + 3]]));
                k += 1;
            }
            renglones.push(r);
        }
        match d.poner_ocr(pagina.max(0) as usize, &renglones) {
            Ok(()) => 0,
            Err(e) => {
                apuntar(e);
                -1
            }
        }
    })
}
