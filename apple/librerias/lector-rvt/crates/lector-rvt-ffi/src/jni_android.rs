//! El puente JNI para Android (feature `jni`).
//!
//! ```kotlin
//! package com.forge.pixpin.motor
//! object LectorRvtNativo {
//!     init { System.loadLibrary("lector_rvt") }
//!     // que: 0 resumen, 1 particiones, 2 elementos, 3 niveles, 4 esquema, 5 subproyectos, 6 modelo
//!     @JvmStatic external fun leerJsonRuta(ruta: String, que: Int): String
//!     @JvmStatic external fun leerJson(bytes: ByteArray, que: Int): String
//!     @JvmStatic external fun miniaturaRuta(ruta: String): ByteArray?
//!     // detalle: 0 bajo, 1 medio, 2 alto. El bufer LRVM (ver lector_rvt.h).
//!     @JvmStatic external fun mallaRuta(ruta: String, detalle: Int): ByteArray
//!     @JvmStatic external fun escenaRuta(ruta: String, detalle: Int): ByteArray
//!     // Escribe el IFC4 en `salida`.
//!     @JvmStatic external fun ifcRuta(ruta: String, salida: String, detalle: Int)
//! }
//! ```
//!
//! Los errores salen como `java.io.IOException` con el mensaje en espanol.
//! Ningun panico cruza la frontera.

use crate::{LrvtDoc, bufer_de, json_de};
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jint, jstring};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn lanzar(env: &mut JNIEnv, msg: &str) {
    let _ = env.throw_new("java/io/IOException", msg);
}

fn doc(r: Result<nucleo::Revit, nucleo::Error>) -> Result<LrvtDoc, String> {
    r.map(LrvtDoc::nuevo).map_err(|e| e.to_string())
}

fn json(env: &mut JNIEnv, d: Result<LrvtDoc, String>, que: jint) -> jstring {
    let r = catch_unwind(AssertUnwindSafe(|| {
        d.and_then(|d| json_de(&d, que).map_err(|(_, m)| m))
    }));
    match r {
        Ok(Ok(s)) => env
            .new_string(s)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Ok(Err(m)) => {
            lanzar(env, &m);
            std::ptr::null_mut()
        }
        Err(_) => {
            lanzar(env, "error interno del lector");
            std::ptr::null_mut()
        }
    }
}

/// `LectorRvtNativo.leerJsonRuta(ruta, que)`: abre desde el disco sin cargarlo entero.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_leerJsonRuta(
    mut env: JNIEnv,
    _clase: JClass,
    ruta: JString,
    que: jint,
) -> jstring {
    let ruta: String = match env.get_string(&ruta) {
        Ok(s) => s.into(),
        Err(_) => {
            lanzar(&mut env, "ruta invalida");
            return std::ptr::null_mut();
        }
    };
    let d = catch_unwind(|| doc(nucleo::Revit::abrir_archivo(std::path::Path::new(&ruta))))
        .unwrap_or_else(|_| Err("error interno del lector".into()));
    json(&mut env, d, que)
}

/// `LectorRvtNativo.leerJson(bytes, que)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_leerJson(
    mut env: JNIEnv,
    _clase: JClass,
    bytes: JByteArray,
    que: jint,
) -> jstring {
    let datos = match env.convert_byte_array(&bytes) {
        Ok(v) => v,
        Err(_) => {
            lanzar(&mut env, "bytes invalidos");
            return std::ptr::null_mut();
        }
    };
    let d = catch_unwind(|| doc(nucleo::Revit::abrir_bytes(datos)))
        .unwrap_or_else(|_| Err("error interno del lector".into()));
    json(&mut env, d, que)
}

/// `LectorRvtNativo.miniaturaRuta(ruta)`: el PNG, o `null` si no trae.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_miniaturaRuta(
    mut env: JNIEnv,
    _clase: JClass,
    ruta: JString,
) -> jbyteArray {
    let ruta: String = match env.get_string(&ruta) {
        Ok(s) => s.into(),
        Err(_) => {
            lanzar(&mut env, "ruta invalida");
            return std::ptr::null_mut();
        }
    };
    let r = catch_unwind(|| {
        nucleo::Revit::abrir_archivo(std::path::Path::new(&ruta))
            .and_then(|r| r.miniatura())
            .map_err(|e| e.to_string())
    })
    .unwrap_or_else(|_| Err("error interno del lector".into()));
    match r {
        Ok(Some(m)) => env
            .byte_array_from_slice(&m.png)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Ok(None) => std::ptr::null_mut(),
        Err(m) => {
            lanzar(&mut env, &m);
            std::ptr::null_mut()
        }
    }
}

fn texto_de(env: &mut JNIEnv, s: &JString) -> Option<String> {
    match env.get_string(s) {
        Ok(x) => Some(x.into()),
        Err(_) => {
            lanzar(env, "ruta invalida");
            None
        }
    }
}

/// `LectorRvtNativo.mallaRuta(ruta, detalle)`: el bufer de mallas `LRVM`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_mallaRuta(
    mut env: JNIEnv,
    _clase: JClass,
    ruta: JString,
    detalle: jint,
) -> jbyteArray {
    let Some(ruta) = texto_de(&mut env, &ruta) else {
        return std::ptr::null_mut();
    };
    let r = catch_unwind(|| {
        doc(nucleo::Revit::abrir_archivo(std::path::Path::new(&ruta)))
            .and_then(|d| bufer_de(&d, detalle).map_err(|e| e.to_string()))
    })
    .unwrap_or_else(|_| Err("error interno del lector".into()));
    match r {
        Ok(b) => env
            .byte_array_from_slice(&b)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(m) => {
            lanzar(&mut env, &m);
            std::ptr::null_mut()
        }
    }
}

/// `LectorRvtNativo.escenaRuta(ruta, detalle)`: la escena en el bufer `LRVE`
/// (lo que se dibuja, en metros y con sus colores).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_escenaRuta(
    mut env: JNIEnv,
    _clase: JClass,
    ruta: JString,
    detalle: jint,
) -> jbyteArray {
    let Some(ruta) = texto_de(&mut env, &ruta) else {
        return std::ptr::null_mut();
    };
    let r = catch_unwind(|| {
        doc(nucleo::Revit::abrir_archivo(std::path::Path::new(&ruta)))
            .and_then(|d| crate::escena_de(&d, detalle).map_err(|e| e.to_string()))
    })
    .unwrap_or_else(|_| Err("error interno del lector".into()));
    match r {
        Ok(b) => env
            .byte_array_from_slice(&b)
            .map(|a| a.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(m) => {
            lanzar(&mut env, &m);
            std::ptr::null_mut()
        }
    }
}

/// `LectorRvtNativo.ifcRuta(ruta, salida, detalle)`: escribe el IFC4.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_forge_pixpin_motor_LectorRvtNativo_ifcRuta(
    mut env: JNIEnv,
    _clase: JClass,
    ruta: JString,
    salida: JString,
    detalle: jint,
) {
    let (Some(ruta), Some(salida)) = (texto_de(&mut env, &ruta), texto_de(&mut env, &salida))
    else {
        return;
    };
    let r = catch_unwind(|| {
        let d = match detalle {
            0 => nucleo::geometria::Detalle::Bajo,
            2 => nucleo::geometria::Detalle::Alto,
            _ => nucleo::geometria::Detalle::Medio,
        };
        nucleo::Revit::abrir_archivo(std::path::Path::new(&ruta))
            .and_then(|r| r.a_ifc(d))
            .map_err(|e| e.to_string())
            .and_then(|(t, _)| std::fs::write(&salida, t).map_err(|e| e.to_string()))
    })
    .unwrap_or_else(|_| Err("error interno del lector".into()));
    if let Err(m) = r {
        lanzar(&mut env, &m);
    }
}
