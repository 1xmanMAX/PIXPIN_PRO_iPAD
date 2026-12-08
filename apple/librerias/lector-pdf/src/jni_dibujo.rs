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
//!
//! // **Teselas** (dic-2026, ver `dibujo::teselas`): la tesela (tx, ty) de `lado` px a `escala` px por punto, con la
//! // geometría exacta de la rejilla (píxel = punto × escala − (tx, ty) × lado). Avisos (≥ 0) o los mismos negativos.
//! @JvmStatic external fun tesela(h: Long, pagina: Int, escala: Double, lado: Int, tx: Int, ty: Int, destino: ByteBuffer,
//!     fondo: Int, tarea: Long, bgra: Boolean): Int
//! // Varias a la vez, seguidas en `destino` (lado×lado×4 cada una), en paralelo en `hilos` hilos (0: los de rayon).
//! // Los avisos de todas juntos (≥ 0) o negativo.
//! @JvmStatic external fun teselas(h: Long, pagina: Int, escala: Double, lado: Int, xs: IntArray, ys: IntArray,
//!     destino: ByteBuffer, fondo: Int, tarea: Long, bgra: Boolean, hilos: Int): Int
//! ```
//! `fondo`: ARGB; con alfa 0 no se llena (se pinta encima de lo que haya). Nada entra en pánico hacia la JVM.

use crate::documento::Documento;
use jni::objects::{JByteBuffer, JClass, JIntArray};
use jni::sys::{jdouble, jint, jlong};
use jni::JNIEnv;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) fn asa(h: jlong) -> Option<Arc<Documento>> {
    if h == 0 {
        return None;
    }
    // SAFETY: `h` sale de `PdfNativo.abrir` (Box::into_raw de un Arc<Documento>) y Kotlin no lo usa tras cerrarlo.
    let b = unsafe { &*(h as *const Arc<Documento>) };
    Some(b.clone())
}

pub(crate) fn seguro<T>(def: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(def)
}

fn tareas() -> &'static Mutex<HashMap<i64, Arc<AtomicBool>>> {
    static T: OnceLock<Mutex<HashMap<i64, Arc<AtomicBool>>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

static SIGUIENTE: AtomicI64 = AtomicI64::new(1);

pub(crate) fn codigo(e: &crate::Error) -> jint {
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
    if pagina < 0 || ancho <= 0 || alto <= 0 || !(ex.is_finite() && ey.is_finite() && dx.is_finite() && dy.is_finite()) {
        return -1;
    }
    let n = ancho as usize * alto as usize * 4;
    let Some(buf) = bufer(&env, &destino, n) else { return -1 };
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        match crate::dibujo::dibujar(&d, pagina as usize, [ex, 0.0, 0.0, ey, -dx, -dy], ancho as u32, alto as u32, buf, fondo_de(fondo), cancelar(tarea).as_deref()) {
            Ok(i) if i.cancelado => -2,
            Ok(i) => {
                // Un mapa de bits en BGRA (el ARGB_8888 de los gráficos de escritorio, p. ej. en las pruebas): R y B cambiados.
                if bgra != 0 {
                    a_bgra(buf);
                }
                (i.avisos & 0x7fff_ffff) as jint
            }
            Err(e) => codigo(&e),
        }
    })
}

pub(crate) fn fondo_de(fondo: jint) -> Option<[u8; 4]> {
    let f = fondo as u32;
    if f >> 24 == 0 {
        None
    } else {
        Some([(f >> 16) as u8, (f >> 8) as u8, f as u8, (f >> 24) as u8])
    }
}

pub(crate) fn cancelar(tarea: jlong) -> Option<Arc<AtomicBool>> {
    (tarea != 0).then(|| tareas().lock().unwrap().get(&tarea).cloned()).flatten()
}

pub(crate) fn a_bgra(buf: &mut [u8]) {
    crate::dibujo::rapido::a_bgra(buf);
}

/// El búfer directo de Kotlin como `&mut [u8]` de `n` bytes (si mide al menos eso).
pub(crate) fn bufer<'a>(env: &JNIEnv, destino: &JByteBuffer, n: usize) -> Option<&'a mut [u8]> {
    let (ptr, cap) = (env.get_direct_buffer_address(destino).ok()?, env.get_direct_buffer_capacity(destino).ok()?);
    if ptr.is_null() || cap < n {
        return None;
    }
    // SAFETY: el búfer directo es de Kotlin, mide `cap` ≥ n y nadie más lo toca mientras se pinta (lo dice el contrato).
    Some(unsafe { std::slice::from_raw_parts_mut(ptr, n) })
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_tesela(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    escala: jdouble,
    lado: jint,
    tx: jint,
    ty: jint,
    destino: JByteBuffer,
    fondo: jint,
    tarea: jlong,
    bgra: jni::sys::jboolean,
) -> jint {
    if !(1..=4096).contains(&lado) || pagina < 0 || !(escala.is_finite() && escala > 0.0) {
        return -1;
    }
    let n = lado as usize * lado as usize * 4;
    let Some(buf) = bufer(&env, &destino, n) else { return -1 };
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        let t = crate::dibujo::teselas::Tesela { x: tx as i64, y: ty as i64 };
        match crate::dibujo::teselas::pintar_tesela(&d, pagina as usize, escala, lado as u32, t, buf, fondo_de(fondo), cancelar(tarea).as_deref()) {
            Ok(i) if i.cancelado => -2,
            Ok(i) => {
                if bgra != 0 {
                    a_bgra(buf);
                }
                // Dic-2026: si es solo papel blanco se dice aquí (BIT_VACIA), mirado de 64 en 64 bytes, y la app no la
                // recorre otra vez en Kotlin (BIT_MIRADA: esta .so ya lo mira; una anterior no pone ninguno de los dos).
                let vacia = if crate::dibujo::rapido::es_blanco(buf) { BIT_VACIA } else { 0 };
                ((i.avisos & 0x000f_ffff) as jint) | BIT_MIRADA | vacia
            }
            Err(e) => codigo(&e),
        }
    })
}

/// En lo que devuelve `tesela`: la tesela es solo papel blanco opaco (el mismo bit que `PdfGpuNativo.BIT_VACIA`).
pub(crate) const BIT_VACIA: jint = 1 << 21;
/// En lo que devuelve `tesela`: la librería ya miró si estaba en blanco.
pub(crate) const BIT_MIRADA: jint = 1 << 22;

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfDibujoNativo_teselas(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    escala: jdouble,
    lado: jint,
    xs: JIntArray,
    ys: JIntArray,
    destino: JByteBuffer,
    fondo: jint,
    tarea: jlong,
    bgra: jni::sys::jboolean,
    hilos: jint,
) -> jint {
    if !(1..=4096).contains(&lado) || pagina < 0 || !(escala.is_finite() && escala > 0.0) {
        return -1;
    }
    let (Ok(nx), Ok(ny)) = (env.get_array_length(&xs), env.get_array_length(&ys)) else { return -1 };
    if nx != ny || nx <= 0 || nx > 4096 {
        return -1;
    }
    let mut vx = vec![0i32; nx as usize];
    let mut vy = vec![0i32; ny as usize];
    if env.get_int_array_region(&xs, 0, &mut vx).is_err() || env.get_int_array_region(&ys, 0, &mut vy).is_err() {
        return -1;
    }
    let n = lado as usize * lado as usize * 4;
    let Some(buf) = bufer(&env, &destino, n * vx.len()) else { return -1 };
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        let ts: Vec<crate::dibujo::teselas::Tesela> = vx.iter().zip(&vy).map(|(&x, &y)| crate::dibujo::teselas::Tesela { x: x as i64, y: y as i64 }).collect();
        let c = cancelar(tarea);
        match crate::dibujo::teselas::pintar_lote_con_hilos(&d, pagina as usize, escala, lado as u32, &ts, buf, fondo_de(fondo), c.as_deref(), hilos.max(0) as usize) {
            Ok(v) if v.iter().any(|i| i.cancelado) => -2,
            Ok(v) => {
                if bgra != 0 {
                    a_bgra(buf);
                }
                (v.iter().fold(0, |a, i| a | i.avisos) & 0x7fff_ffff) as jint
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
