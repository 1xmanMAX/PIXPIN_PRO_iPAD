//! Puente JNI (feature `jni`) para la app de Android:
//!
//! ```kotlin
//! package com.forge.pixpin.motor
//! object LectorCadNativo {
//!     init { System.loadLibrary("lector_cad") }
//!     /** El plano en JSON (el modelo de lector-cad, claves en espanol). */
//!     @JvmStatic @Throws(java.io.IOException::class)
//!     external fun leerJson(bytes: ByteArray): String
//!     /** El plano troceado y empaquetado (formato «LCM1», ver lector_cad.h). */
//!     @JvmStatic @Throws(java.io.IOException::class)
//!     external fun teselar(bytes: ByteArray, tolerancia: Double, presentacion: String?): ByteArray
//!     /** El modelo 3D empaquetado (formato «LC3D», ver lector_cad.h); nivel 0-3. */
//!     @JvmStatic @Throws(java.io.IOException::class)
//!     external fun modelo3d(bytes: ByteArray, nivel: Int): ByteArray
//! }
//! ```
//!
//! Si no se puede leer se lanza `java.io.IOException` con el mensaje del error.

use std::panic::{catch_unwind, AssertUnwindSafe};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jdouble, jint, jstring};
use jni::JNIEnv;

fn bytes_de(env: &mut JNIEnv, b: &JByteArray) -> Result<Vec<u8>, String> {
    if b.is_null() {
        return Err("bytes es null".into());
    }
    env.convert_byte_array(b)
        .map_err(|e| format!("No se pueden leer los bytes: {e}"))
}

fn lanzar(env: &mut JNIEnv, mensaje: &str) {
    // Si ya hay una excepcion pendiente (p. ej. OutOfMemoryError de la JVM), se deja esa.
    if !env.exception_check().unwrap_or(false) {
        let _ = env.throw_new("java/io/IOException", mensaje);
    }
}

/// `LectorCadNativo.leerJson(bytes)`.
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorCadNativo_leerJson<'l>(
    mut env: JNIEnv<'l>,
    _cls: JClass<'l>,
    bytes: JByteArray<'l>,
) -> jstring {
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let datos = bytes_de(&mut env, &bytes)?;
        // El JSON lleva la caja de cada entidad (como siempre).
        let d = nucleo::leer(&datos, &crate::opciones_con_cajas()).map_err(|e| e.to_string())?;
        serde_json::to_string(&d).map_err(|e| e.to_string())
    }));
    let mensaje = match r {
        Ok(Ok(json)) => match env.new_string(json) {
            Ok(s) => return s.into_raw(),
            Err(e) => format!("No se puede crear el String: {e}"),
        },
        Ok(Err(m)) => m,
        Err(_) => "Error interno del lector".into(),
    };
    lanzar(&mut env, &mensaje);
    std::ptr::null_mut()
}

/// `LectorCadNativo.teselar(bytes, tolerancia, presentacion)`.
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorCadNativo_teselar<'l>(
    mut env: JNIEnv<'l>,
    _cls: JClass<'l>,
    bytes: JByteArray<'l>,
    tolerancia: jdouble,
    presentacion: JString<'l>,
) -> jbyteArray {
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, String> {
        let datos = bytes_de(&mut env, &bytes)?;
        let pres: Option<String> = if presentacion.is_null() {
            None
        } else {
            env.get_string(&presentacion).ok().map(Into::into)
        };
        let d = nucleo::leer(&datos, &nucleo::Opciones::default()).map_err(|e| e.to_string())?;
        let o = nucleo::teselar::OpcionesTeselado {
            tolerancia: if tolerancia.is_finite() && tolerancia > 0.0 {
                tolerancia
            } else {
                0.0
            },
            presentacion: pres,
            ..Default::default()
        };
        Ok(crate::empaquetar(&nucleo::teselar::teselar(&d, &o)))
    }));
    let mensaje = match r {
        Ok(Ok(v)) => match env.byte_array_from_slice(&v) {
            Ok(a) => return a.into_raw(),
            Err(e) => format!("No se puede crear el ByteArray: {e}"),
        },
        Ok(Err(m)) => m,
        Err(_) => "Error interno del lector".into(),
    };
    lanzar(&mut env, &mensaje);
    std::ptr::null_mut()
}

/// `LectorCadNativo.modelo3d(bytes, nivel)`.
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorCadNativo_modelo3d<'l>(
    mut env: JNIEnv<'l>,
    _cls: JClass<'l>,
    bytes: JByteArray<'l>,
    nivel: jint,
) -> jbyteArray {
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, String> {
        let datos = bytes_de(&mut env, &bytes)?;
        crate::paquete_de_bytes(&datos, nivel)
    }));
    let mensaje = match r {
        Ok(Ok(v)) => match env.byte_array_from_slice(&v) {
            Ok(a) => return a.into_raw(),
            Err(e) => format!("No se puede crear el ByteArray: {e}"),
        },
        Ok(Err(m)) => m,
        Err(_) => "Error interno del lector".into(),
    };
    lanzar(&mut env, &mensaje);
    std::ptr::null_mut()
}
