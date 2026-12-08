//! **El puente JNI de «Tomar del PDF»** (feature `jni`, dic-2026): `com.forge.pixpin.pdf.nativo.PdfTomarNativo`. Usa el
//! asa de `PdfNativo.abrir`. Ver `dibujo::tomar` y `docs/tomar.md`.
//!
//! ```kotlin
//! // Tocar (x, y en puntos de la vista: desde arriba a la izquierda de lo que se ve) con `tol` puntos de holgura y el
//! // nivel de agrupado (0 el elemento, 1 el grupo, 2 más, 3 el bloque). JSON de la selección (ver `seleccion_json`) o null.
//! @JvmStatic external fun tocar(h: Long, pagina: Int, x: Double, y: Double, tol: Double, nivel: Int): String?
//! // Un lazo o un rectángulo: x0, y0, x1, y1… (al menos 3 puntos). JSON de la selección o null.
//! @JvmStatic external fun region(h: Long, pagina: Int, puntos: DoubleArray): String?
//! // Lo que hay en una caja, con todo su detalle (ver `elementos_json`).
//! @JvmStatic external fun elementos(h: Long, pagina: Int, x0: Double, y0: Double, x1: Double, y1: Double, max: Int): String?
//! // Exportar: formato 0 SVG (UTF-8), 1 PDF, 2 PNG a `escala` px/pt. `recorte`: el lazo de la selección o null.
//! // `color`: ARGB (alfa 0: sin recolorear). Null si falla.
//! @JvmStatic external fun exportar(h: Long, pagina: Int, ordenes: IntArray, recorte: DoubleArray?, formato: Int,
//!     escala: Double, color: Int, sinBlanco: Boolean, grosorMin: Double, texto: Boolean): ByteArray?
//! // La imagen original (JPEG tal cual o PNG).
//! @JvmStatic external fun original(h: Long, pagina: Int, orden: Int): ByteArray?
//! // El texto de lo elegido en orden de lectura.
//! @JvmStatic external fun texto(h: Long, pagina: Int, ordenes: IntArray, recorte: DoubleArray?): String?
//! ```
//! Nada entra en pánico hacia la JVM.

use crate::dibujo::tomar::{self, Opciones};
use crate::documento::Documento;
use jni::objects::{JClass, JDoubleArray, JIntArray};
use jni::sys::{jboolean, jbyteArray, jdouble, jint, jlong, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

fn asa(h: jlong) -> Option<Arc<Documento>> {
    if h == 0 {
        return None;
    }
    // SAFETY: `h` sale de `PdfNativo.abrir` (Box::into_raw de un Arc<Documento>) y Kotlin no lo usa tras cerrarlo.
    let b = unsafe { &*(h as *const Arc<Documento>) };
    Some(b.clone())
}

fn seguro<T>(def: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(def)
}

fn a_java(env: &mut JNIEnv, s: Option<String>) -> jstring {
    match s {
        Some(s) => env.new_string(s).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

fn bytes_a_java(env: &mut JNIEnv, b: Option<Vec<u8>>) -> jbyteArray {
    match b {
        Some(b) => env.byte_array_from_slice(&b).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

fn dobles(env: &mut JNIEnv, a: &JDoubleArray) -> Option<Vec<f64>> {
    if a.is_null() {
        return None;
    }
    let n = env.get_array_length(a).ok()? as usize;
    if n > 2_000_000 {
        return None;
    }
    let mut v = vec![0.0; n];
    env.get_double_array_region(a, 0, &mut v).ok()?;
    Some(v)
}

fn enteros(env: &mut JNIEnv, a: &JIntArray) -> Option<Vec<u32>> {
    if a.is_null() {
        return None;
    }
    let n = env.get_array_length(a).ok()? as usize;
    if n > 10_000_000 {
        return None;
    }
    let mut v = vec![0; n];
    env.get_int_array_region(a, 0, &mut v).ok()?;
    Some(v.into_iter().filter(|&x| x >= 0).map(|x| x as u32).collect())
}

fn poligono(v: &[f64]) -> Option<Vec<[f64; 2]>> {
    let p: Vec<[f64; 2]> = v.chunks_exact(2).filter(|c| c[0].is_finite() && c[1].is_finite()).map(|c| [c[0], c[1]]).collect();
    (p.len() >= 3).then_some(p)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_tocar(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    x: jdouble,
    y: jdouble,
    tol: jdouble,
    nivel: jint,
) -> jstring {
    let r = seguro(None, || {
        if pagina < 0 || !(x.is_finite() && y.is_finite() && tol.is_finite()) {
            return None;
        }
        let d = asa(h)?;
        let p = tomar::elementos(&d, pagina as usize).ok()?;
        let s = tomar::agrupar(&p, pagina as usize, x, y, tol, nivel.clamp(0, 3))?;
        Some(tomar::seleccion_json(&p, &s))
    });
    a_java(&mut env, r)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_region(mut env: JNIEnv, _c: JClass, h: jlong, pagina: jint, puntos: JDoubleArray) -> jstring {
    let pts = dobles(&mut env, &puntos);
    let r = seguro(None, || {
        let pol = poligono(&pts?)?;
        if pagina < 0 {
            return None;
        }
        let d = asa(h)?;
        let p = tomar::elementos(&d, pagina as usize).ok()?;
        let s = tomar::en_region(&p, pagina as usize, &pol);
        Some(tomar::seleccion_json(&p, &s))
    });
    a_java(&mut env, r)
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_elementos(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    x0: jdouble,
    y0: jdouble,
    x1: jdouble,
    y1: jdouble,
    max: jint,
) -> jstring {
    let r = seguro(None, || {
        if pagina < 0 {
            return None;
        }
        let d = asa(h)?;
        let p = tomar::elementos(&d, pagina as usize).ok()?;
        Some(tomar::elementos_json(&p, [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)], max.clamp(1, 100_000) as usize))
    });
    a_java(&mut env, r)
}

fn opciones(color: jint, sin_blanco: jboolean, grosor_min: jdouble, texto: jboolean) -> Opciones {
    let c = color as u32;
    Opciones {
        color: (c >> 24 != 0).then(|| [((c >> 16) & 0xFF) as f32 / 255.0, ((c >> 8) & 0xFF) as f32 / 255.0, (c & 0xFF) as f32 / 255.0]),
        sin_blanco: sin_blanco != 0,
        grosor_min: if grosor_min.is_finite() { grosor_min.clamp(0.0, 50.0) } else { 0.0 },
        texto: texto != 0,
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_exportar(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    ordenes: JIntArray,
    recorte: JDoubleArray,
    formato: jint,
    escala: jdouble,
    color: jint,
    sin_blanco: jboolean,
    grosor_min: jdouble,
    texto: jboolean,
) -> jbyteArray {
    let os = enteros(&mut env, &ordenes);
    let rec = dobles(&mut env, &recorte).and_then(|v| poligono(&v));
    let r = seguro(None, || {
        let os = os?;
        if pagina < 0 {
            return None;
        }
        let d = asa(h)?;
        let op = opciones(color, sin_blanco, grosor_min, texto);
        let rec = rec.as_deref();
        match formato {
            0 => tomar::svg(&d, pagina as usize, &os, rec, &op).ok().map(String::into_bytes),
            1 => tomar::pdf(&d, pagina as usize, &os, rec, &op).ok(),
            2 => tomar::png(&d, pagina as usize, &os, rec, if escala.is_finite() { escala } else { 4.0 }, &op).ok().map(|x| x.2),
            _ => None,
        }
    });
    bytes_a_java(&mut env, r)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_original(mut env: JNIEnv, _c: JClass, h: jlong, pagina: jint, orden: jint) -> jbyteArray {
    let r = seguro(None, || {
        if pagina < 0 || orden < 0 {
            return None;
        }
        let d = asa(h)?;
        tomar::original(&d, pagina as usize, orden as u32).ok().map(|x| x.0)
    });
    bytes_a_java(&mut env, r)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfTomarNativo_texto(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    ordenes: JIntArray,
    recorte: JDoubleArray,
) -> jstring {
    let os = enteros(&mut env, &ordenes);
    let rec = dobles(&mut env, &recorte).and_then(|v| poligono(&v));
    let r = seguro(None, || {
        if pagina < 0 {
            return None;
        }
        let d = asa(h)?;
        tomar::texto(&d, pagina as usize, &os?, rec.as_deref()).ok()
    });
    a_java(&mut env, r)
}
