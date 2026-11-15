//! Puente JNI (feature `jni`) para la app de Android:
//!
//! ```kotlin
//! package com.forge.pixpin.motor
//! object LectorIfcNativo {
//!     init { System.loadLibrary("lector_ifc") }
//!     /** Abre un IFC o .ifczip; devuelve el puntero del modelo (lanza IOException). */
//!     @JvmStatic @Throws(java.io.IOException::class) external fun abrir(bytes: ByteArray): Long
//!     @JvmStatic external fun cerrar(modelo: Long)
//!     @JvmStatic external fun infoJson(modelo: Long): String
//!     @JvmStatic external fun espacialJson(modelo: Long): String
//!     @JvmStatic external fun elementoJson(modelo: Long, id: Int): String
//!     /** Empieza a triangular (en otro hilo); devuelve el puntero de la geometria. */
//!     @JvmStatic external fun geometriaInicio(modelo: Long, restarHuecos: Boolean, segmentos: Int): Long
//!     /** El siguiente elemento empaquetado (ver lector_ifc.h), o null al terminar. */
//!     @JvmStatic external fun geometriaSiguiente(geometria: Long): ByteArray?
//!     @JvmStatic external fun geometriaResumenJson(geometria: Long): String
//!     @JvmStatic external fun geometriaFin(geometria: Long)
//! }
//! ```
//!
//! Los punteros son los de la API en C (`LifcModel*`, `LifcGeometry*`): 0 es
//! «ninguno» y cada uno se libera una sola vez.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jni::JNIEnv;
use jni::objects::{JByteArray, JClass};
use jni::sys::{jboolean, jbyteArray, jint, jlong, jstring};

use crate::{LifcGeometry, LifcModel};

fn lanzar(env: &mut JNIEnv, m: &str) {
    if !env.exception_check().unwrap_or(false) {
        let _ = env.throw_new("java/io/IOException", m);
    }
}

fn cadena(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn modelo<'a>(h: jlong) -> Option<&'a LifcModel> {
    // SAFETY: `h` es 0 o un puntero de `abrir` aun no cerrado (contrato de la clase).
    unsafe { (h as *const LifcModel).as_ref() }
}

fn geometria<'a>(h: jlong) -> Option<&'a mut LifcGeometry> {
    // SAFETY: `h` es 0 o un puntero de `geometriaInicio` aun no cerrado.
    unsafe { (h as *mut LifcGeometry).as_mut() }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_abrir<'l>(
    mut env: JNIEnv<'l>,
    _c: JClass<'l>,
    bytes: JByteArray<'l>,
) -> jlong {
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<LifcModel, String> {
        if bytes.is_null() {
            return Err("bytes es null".into());
        }
        let datos = env.convert_byte_array(&bytes).map_err(|e| e.to_string())?;
        crate::abrir_vec(datos).map_err(|(_, m)| m)
    }));
    match r {
        Ok(Ok(m)) => Box::into_raw(Box::new(m)) as jlong,
        Ok(Err(m)) => {
            lanzar(&mut env, &m);
            0
        }
        Err(_) => {
            lanzar(&mut env, "Error interno del lector");
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_cerrar(
    _e: JNIEnv,
    _c: JClass,
    h: jlong,
) {
    if h != 0 {
        // SAFETY: vino de `abrir` (contrato).
        let _ = catch_unwind(|| drop(unsafe { Box::from_raw(h as *mut LifcModel) }));
    }
}

fn json(env: &mut JNIEnv, h: jlong, f: impl FnOnce(&LifcModel) -> serde_json::Value) -> jstring {
    let Some(m) = modelo(h) else {
        return cadena(env, "null".into());
    };
    let s = catch_unwind(AssertUnwindSafe(|| f(m).to_string())).unwrap_or_else(|_| "null".into());
    cadena(env, s)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_infoJson(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
) -> jstring {
    json(&mut env, h, |m| crate::info(&m.modelo))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_espacialJson(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
) -> jstring {
    json(&mut env, h, |m| crate::espacial(&m.modelo))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_elementoJson(
    mut env: JNIEnv,
    _c: JClass,
    h: jlong,
    id: jint,
) -> jstring {
    json(&mut env, h, |m| crate::elemento(&m.modelo, id as u32))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_geometriaInicio(
    _e: JNIEnv,
    _c: JClass,
    h: jlong,
    restar: jboolean,
    segmentos: jint,
) -> jlong {
    let Some(m) = modelo(h) else { return 0 };
    let mut op = crate::opciones(None);
    op.restar_huecos = restar != 0;
    if segmentos > 0 {
        op.segmentos_circulo = (segmentos as u32).clamp(3, 256);
    }
    catch_unwind(AssertUnwindSafe(|| {
        Box::into_raw(Box::new(crate::empezar(&m.modelo, op))) as jlong
    }))
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_geometriaSiguiente(
    env: JNIEnv,
    _c: JClass,
    g: jlong,
) -> jbyteArray {
    let Some(g) = geometria(g) else {
        return std::ptr::null_mut();
    };
    let paquete = catch_unwind(AssertUnwindSafe(|| {
        let e = g.siguiente()?;
        Some(g.empaquetar(&e).to_vec())
    }))
    .ok()
    .flatten();
    match paquete {
        Some(p) => env
            .byte_array_from_slice(&p)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_geometriaResumenJson(
    mut env: JNIEnv,
    _c: JClass,
    g: jlong,
) -> jstring {
    let s = geometria(g)
        .and_then(|g| serde_json::to_string(&g.resumen).ok())
        .unwrap_or_else(|| "null".into());
    cadena(&mut env, s)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorIfcNativo_geometriaFin(
    _e: JNIEnv,
    _c: JClass,
    g: jlong,
) {
    if g != 0 {
        // SAFETY: vino de `geometriaInicio` (contrato).
        let _ = catch_unwind(|| drop(unsafe { Box::from_raw(g as *mut LifcGeometry) }));
    }
}
