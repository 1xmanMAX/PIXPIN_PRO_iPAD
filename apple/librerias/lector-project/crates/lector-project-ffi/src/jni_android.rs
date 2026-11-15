//! Puente JNI (feature `jni`) para la app de Android:
//!
//! ```kotlin
//! package com.forge.pixpin.motor
//! object LectorProjectNativo {
//!     /** El proyecto entero en JSON (el modelo de lector-project, claves en espanol). */
//!     @JvmStatic @Throws(java.io.IOException::class)
//!     external fun leerJson(bytes: ByteArray, nombre: String?): String
//!     /** El resumen que pinta el visor de cronogramas (ver `lector_project::cronograma`). */
//!     @JvmStatic @Throws(java.io.IOException::class)
//!     external fun leerCronogramaJson(bytes: ByteArray, nombre: String?): String
//! }
//! ```
//!
//! Si no se puede leer se lanza `java.io.IOException` con el mensaje del error, en espanol. Un
//! panico dentro del lector llega igual, como IOException, y no tumba la app.

use std::panic::{catch_unwind, AssertUnwindSafe};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;

fn lanzar(env: &mut JNIEnv, mensaje: &str) {
    // Si ya hay una excepcion pendiente (p. ej. OutOfMemoryError de la JVM), se deja esa.
    if !env.exception_check().unwrap_or(false) {
        let _ = env.throw_new("java/io/IOException", mensaje);
    }
}

fn leer<'l>(
    mut env: JNIEnv<'l>,
    bytes: JByteArray<'l>,
    nombre: JString<'l>,
    cronograma: bool,
) -> jstring {
    let r = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        if bytes.is_null() {
            return Err("bytes es null".into());
        }
        let datos = env
            .convert_byte_array(&bytes)
            .map_err(|e| format!("No se pueden leer los bytes: {e}"))?;
        let nombre: Option<String> = if nombre.is_null() {
            None
        } else {
            env.get_string(&nombre).ok().map(Into::into)
        };
        let p = nucleo::leer(&datos, nombre.as_deref()).map_err(|e| e.to_string())?;
        Ok(if cronograma {
            nucleo::cronograma::a_json(&p)
        } else {
            nucleo::json::a_json(&p)
        })
    }));
    let mensaje = match r {
        Ok(Ok(json)) => match env.new_string(json) {
            Ok(s) => return s.into_raw(),
            Err(e) => format!("No se puede crear el String: {e}"),
        },
        Ok(Err(m)) => m,
        Err(_) => crate::MENSAJE_INTERNO.into(),
    };
    lanzar(&mut env, &mensaje);
    std::ptr::null_mut()
}

/// `LectorProjectNativo.leerJson(bytes, nombre)`.
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorProjectNativo_leerJson<'l>(
    env: JNIEnv<'l>,
    _cls: JClass<'l>,
    bytes: JByteArray<'l>,
    nombre: JString<'l>,
) -> jstring {
    leer(env, bytes, nombre, false)
}

/// `LectorProjectNativo.leerCronogramaJson(bytes, nombre)`.
#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorProjectNativo_leerCronogramaJson<'l>(
    env: JNIEnv<'l>,
    _cls: JClass<'l>,
    bytes: JByteArray<'l>,
    nombre: JString<'l>,
) -> jstring {
    leer(env, bytes, nombre, true)
}
