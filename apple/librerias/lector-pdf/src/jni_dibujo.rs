//! **El puente JNI del dibujo** (feature `jni`): `com.forge.pixpin.pdf.nativo.PdfDibujoNativo`. Usa el asa de
//! `PdfNativo.abrir` (un `Box<Arc<Documento>>`); va aparte de `jni.rs` para que los dos crezcan sin pisarse.
//!
//! ```kotlin
//! // Pinta la página en `destino` (ByteBuffer directo, RGBA premultiplicado = ARGB_8888): píxel = vista × escala − desp.
//! // Devuelve los avisos (≥ 0) o -1 fallo, -2 cancelado, -3 falta la contraseña.
//! @JvmStatic external fun dibujar(h: Long, pagina: Int, destino: ByteBuffer, ancho: Int, alto: Int,
//!     escalaX: Double, escalaY: Double, despX: Double, despY: Double, fondo: Int, tarea: Long, bgra: Boolean): Int
//! @JvmStatic external fun preparar(h: Long, pagina: Int): Int      // órdenes de la lista (o negativo)
//! @JvmStatic external fun avisos(h: Long, pagina: Int): Int
//! @JvmStatic external fun nuevaTarea(): Long
//! @JvmStatic external fun cancelarTarea(t: Long)
//! @JvmStatic external fun soltarTarea(t: Long)
//! @JvmStatic external fun tope(h: Long, bytes: Long)
//! @JvmStatic external fun memoria(h: Long): Long
//! @JvmStatic external fun vaciar(h: Long)
//! ```
//! `fondo`: ARGB; con alfa 0 no se llena (se pinta encima de lo que haya). Nada entra en pánico hacia la JVM.

use crate::documento::Documento;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jdouble, jint, jlong};
use jni::JNIEnv;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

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

fn tareas() -> &'static Mutex<HashMap<i64, Arc<AtomicBool>>> {
    static T: OnceLock<Mutex<HashMap<i64, Arc<AtomicBool>>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

static SIGUIENTE: AtomicI64 = AtomicI64::new(1);

fn codigo(e: &crate::Error) -> jint {
    match e {
        crate::Error::Cancelado => -2,
        crate::Error::Clave => -3,
        _ => -1,
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_dibujar(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    destino: JByteBuffer,
    ancho: jint,
    alto: jint,
    ex: jdouble,
    ey: jdouble,
    dx: jdouble,
    dy: jdouble,
    fondo: jint,
    tarea: jlong,
    bgra: jni::sys::jboolean,
) -> jint {
    let (ptr, cap) = match (env.get_direct_buffer_address(&destino), env.get_direct_buffer_capacity(&destino)) {
        (Ok(p), Ok(c)) => (p, c),
        _ => return -1,
    };
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        if pagina < 0 || ancho <= 0 || alto <= 0 || ptr.is_null() {
            return -1;
        }
        let n = ancho as usize * alto as usize * 4;
        if cap < n || !(ex.is_finite() && ey.is_finite() && dx.is_finite() && dy.is_finite()) {
            return -1;
        }
        // SAFETY: el búfer directo es de Kotlin, mide `cap` ≥ n y nadie más lo toca mientras se pinta (lo dice el contrato).
        let buf = unsafe { std::slice::from_raw_parts_mut(ptr, n) };
        let f = fondo as u32;
        let fondo = if f >> 24 == 0 { None } else { Some([(f >> 16) as u8, (f >> 8) as u8, f as u8, (f >> 24) as u8]) };
        let cancelar = (tarea != 0).then(|| tareas().lock().unwrap().get(&tarea).cloned()).flatten();
        match crate::dibujo::dibujar(&d, pagina as usize, [ex, 0.0, 0.0, ey, -dx, -dy], ancho as u32, alto as u32, buf, fondo, cancelar.as_deref()) {
            Ok(i) if i.cancelado => -2,
            Ok(i) => {
                // Un mapa de bits en BGRA (el ARGB_8888 de los gráficos de escritorio, p. ej. en las pruebas): R y B cambiados.
                if bgra != 0 {
                    for px in buf.chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                }
                (i.avisos & 0x7fff_ffff) as jint
            }
            Err(e) => codigo(&e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_preparar(_env: JNIEnv, _c: JClass, h: jlong, pagina: jint) -> jint {
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        if pagina < 0 {
            return -1;
        }
        match d.lista_de_dibujo(pagina as usize) {
            Ok(l) => l.ordenes.len().min(i32::MAX as usize) as jint,
            Err(e) => codigo(&e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_avisos(_env: JNIEnv, _c: JClass, h: jlong, pagina: jint) -> jint {
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        if pagina < 0 {
            return -1;
        }
        match d.lista_de_dibujo(pagina as usize) {
            Ok(l) => (l.avisos & 0x7fff_ffff) as jint,
            Err(e) => codigo(&e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_nuevaTarea(_env: JNIEnv, _c: JClass) -> jlong {
    seguro(0, || {
        let t = SIGUIENTE.fetch_add(1, Ordering::Relaxed);
        let mut m = tareas().lock().unwrap();
        // Por si alguien olvida soltarlas: no más de 4096 vivas.
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(t, Arc::new(AtomicBool::new(false)));
        t
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_cancelarTarea(_env: JNIEnv, _c: JClass, t: jlong) {
    seguro((), || {
        if let Some(a) = tareas().lock().unwrap().get(&t) {
            a.store(true, Ordering::Relaxed);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_soltarTarea(_env: JNIEnv, _c: JClass, t: jlong) {
    seguro((), || {
        tareas().lock().unwrap().remove(&t);
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_tope(_env: JNIEnv, _c: JClass, h: jlong, bytes: jlong) {
    seguro((), || {
        if let Some(d) = asa(h) {
            d.dibujo.poner_tope(bytes.max(0) as usize);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_memoria(_env: JNIEnv, _c: JClass, h: jlong) -> jlong {
    seguro(-1, || asa(h).map(|d| d.dibujo.memoria() as jlong).unwrap_or(-1))
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_vaciar(_env: JNIEnv, _c: JClass, h: jlong) {
    seguro((), || {
        if let Some(d) = asa(h) {
            d.dibujo.vaciar();
        }
    })
}
