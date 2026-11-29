//! **El puente JNI de la app de Android** (feature `jni`): `com.forge.pixpin.audio.EcoNativo`.
//!
//! ```kotlin
//! external fun crear(retardoMs: Int, colaMs: Int, supresion: Int, ruido: Boolean, agc: Boolean): Long   // 0: no
//! external fun procesar(h: Long, mic: ShortArray, referencia: ShortArray?, n: Int, salida: ShortArray)
//! external fun estadisticas(h: Long, salida: FloatArray)   // ver ESTADISTICAS
//! external fun supresion(h: Long, nivel: Int)               // 0 ninguna, 1 suave, 2 fuerte
//! external fun fijarRetardo(h: Long, ms: Int)
//! external fun reiniciar(h: Long)
//! external fun liberar(h: Long)
//! ```
//!
//! El asa es un puntero a un `Mutex<Cancelador>`; quien llama no la usa después de `liberar` (la clase de Kotlin lo
//! guarda). Todo va dentro de `catch_unwind`: un fallo interno deja pasar el micrófono tal cual, nunca tumba la app.

use crate::{Cancelador, Config, Supresion};
use jni::objects::{JClass, JFloatArray, JShortArray};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

type Asa = Mutex<Cancelador>;

/// Lo que llena `estadisticas`, en este orden.
pub const ESTADISTICAS: [&str; 16] = [
    "erle_db",
    "erle_total_db",
    "retardo_ms",
    "retardo_medido",
    "fuga",
    "eco_activo",
    "doble_habla",
    "voz_cercana",
    "eco_residual_dbfs",
    "ruido_dbfs",
    "salida_dbfs",
    "microfono_dbfs",
    "bloques",
    "copias",
    "reinicios",
    "latencia_muestras",
];

fn asa<'a>(h: jlong) -> Option<&'a Asa> {
    if h == 0 {
        None
    } else {
        // SAFETY: `h` sale de `crear` (Box::into_raw) y la clase de Kotlin no lo usa tras `liberar`.
        Some(unsafe { &*(h as *const Asa) })
    }
}

fn supresion(n: jint) -> Supresion {
    match n {
        0 => Supresion::Ninguna,
        2 => Supresion::Fuerte,
        _ => Supresion::Suave,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_crear(
    _env: JNIEnv,
    _c: JClass,
    retardo_ms: jint,
    cola_ms: jint,
    nivel: jint,
    ruido: jboolean,
    agc: jboolean,
) -> jlong {
    catch_unwind(|| {
        let cfg = Config {
            retardo_inicial_ms: retardo_ms.max(0) as u32,
            cola_ms: if cola_ms > 0 { cola_ms as u32 } else { 128 },
            supresion: supresion(nivel),
            ruido: ruido != 0,
            agc: agc != 0,
            ..Config::default()
        };
        match Cancelador::nuevo(cfg) {
            Ok(c) => Box::into_raw(Box::new(Mutex::new(c))) as jlong,
            Err(_) => 0,
        }
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_procesar<'l>(
    env: JNIEnv<'l>,
    _c: JClass<'l>,
    h: jlong,
    mic: JShortArray<'l>,
    referencia: JShortArray<'l>,
    n: jint,
    salida: JShortArray<'l>,
) {
    let Some(a) = asa(h) else { return };
    let n = n.max(0) as usize;
    if n == 0 {
        return;
    }
    let mut m = vec![0i16; n];
    if env.get_short_array_region(&mic, 0, &mut m).is_err() {
        return;
    }
    let r = if referencia.is_null() {
        None
    } else {
        let mut r = vec![0i16; n];
        if env.get_short_array_region(&referencia, 0, &mut r).is_err() {
            return;
        }
        Some(r)
    };
    let mut s = vec![0i16; n];
    let hecho = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(mut c) = a.lock() {
            c.procesar(&m, r.as_deref(), &mut s);
            true
        } else {
            false
        }
    }))
    .unwrap_or(false);
    // Si algo falló dentro, el micrófono pasa tal cual.
    let _ = env.set_short_array_region(&salida, 0, if hecho { &s } else { &m });
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_estadisticas<'l>(
    env: JNIEnv<'l>,
    _c: JClass<'l>,
    h: jlong,
    salida: JFloatArray<'l>,
) {
    let Some(a) = asa(h) else { return };
    let Some((e, lat)) = catch_unwind(AssertUnwindSafe(|| a.lock().ok().map(|c| (c.estadisticas(), c.latencia_muestras())))).ok().flatten() else {
        return;
    };
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    let v: [f32; 16] = [
        e.erle_db,
        e.erle_total_db,
        e.retardo_ms,
        b(e.retardo_medido),
        e.fuga,
        b(e.eco_activo),
        b(e.doble_habla),
        e.voz_cercana,
        e.eco_residual_dbfs,
        e.ruido_dbfs,
        e.salida_dbfs,
        e.microfono_dbfs,
        e.bloques as f32,
        e.copias as f32,
        e.reinicios as f32,
        lat as f32,
    ];
    let largo = env.get_array_length(&salida).unwrap_or(0).max(0) as usize;
    let _ = env.set_float_array_region(&salida, 0, &v[..largo.min(v.len())]);
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_supresion(_env: JNIEnv, _c: JClass, h: jlong, nivel: jint) {
    if let Some(a) = asa(h) {
        let _ = catch_unwind(AssertUnwindSafe(|| a.lock().map(|mut c| c.poner_supresion(supresion(nivel)))));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_fijarRetardo(_env: JNIEnv, _c: JClass, h: jlong, ms: jint) {
    if let Some(a) = asa(h) {
        let _ = catch_unwind(AssertUnwindSafe(|| a.lock().map(|mut c| c.fijar_retardo(ms.max(0) as usize * crate::HERCIOS as usize / 1000))));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_reiniciar(_env: JNIEnv, _c: JClass, h: jlong) {
    if let Some(a) = asa(h) {
        let _ = catch_unwind(AssertUnwindSafe(|| a.lock().map(|mut c| c.reiniciar())));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_audio_EcoNativo_liberar(_env: JNIEnv, _c: JClass, h: jlong) {
    if h != 0 {
        // SAFETY: `h` sale de `crear` y no se vuelve a usar.
        let _ = catch_unwind(|| drop(unsafe { Box::from_raw(h as *mut Asa) }));
    }
}
