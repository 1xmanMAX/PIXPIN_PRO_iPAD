//! **El puente JNI de la app de Android** (feature `jni`): `com.forge.pixpin.planos.civil.EcwNativo`.
//!
//! ```kotlin
//! external fun abrir(ruta: String): Long                 // lanza IOException o EcwNoSoportado
//! external fun info(h: Long): String                     // JSON
//! external fun leer(h: Long, r: Int, x0: Int, y0: Int, w: Int, h: Int, fondo: Int, salida: IntArray)
//! external fun fondo(h: Long): Int                       // 0xRRGGBB, o -1
//! external fun cerrar(h: Long)
//! ```
//!
//! El asa es un puntero a un `Mutex<Ecw>`; quien llama no usa un asa después de cerrarla (la clase de Kotlin lo
//! guarda). `leer` llena `salida` (`w·h` enteros ARGB, como `Bitmap.setPixels`) fila a fila, tesela a tesela, sin
//! reservar la ventana entera en Rust. Todo va dentro de `catch_unwind`: un fallo interno es una excepción, no una
//! caída de la app.

use crate::{Ecw, Error, Opciones};
use jni::objects::{JClass, JIntArray, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

type Abierto = Mutex<Ecw<std::io::BufReader<std::fs::File>>>;

const NO_SOPORTADO: &str = "com/forge/pixpin/planos/civil/EcwNoSoportado";
const IO: &str = "java/io/IOException";

fn lanzar(env: &mut JNIEnv, e: &Error) {
    let clase = if e.es_no_soportado() {
        NO_SOPORTADO
    } else {
        IO
    };
    let _ = env.throw_new(clase, e.to_string());
}

fn caido(env: &mut JNIEnv) {
    let _ = env.throw_new(IO, "el lector de ECW falló");
}

fn asa<'a>(h: jlong) -> Option<&'a Abierto> {
    if h == 0 {
        None
    } else {
        // SAFETY: `h` sale de `abrir` (Box::into_raw) y la clase de Kotlin no lo usa tras `cerrar`.
        Some(unsafe { &*(h as *const Abierto) })
    }
}

fn json_texto(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v:?}")
    } else {
        "null".into()
    }
}

/// La información de un ECW abierto en JSON (claves en español).
pub fn info_json<R: std::io::Read + std::io::Seek>(e: &Ecw<R>) -> String {
    let i = e.info();
    let g = &i.georreferencia;
    let res: Vec<String> = i
        .resoluciones()
        .iter()
        .map(|(w, h)| format!("[{w},{h}]"))
        .collect();
    let color = match i.color {
        crate::FormatoColor::Ninguno => "ninguno",
        crate::FormatoColor::Gris => "gris",
        crate::FormatoColor::Yuv => "yuv",
        crate::FormatoColor::Multibanda => "multibanda",
    };
    format!(
        "{{\"version\":{},\"color\":\"{}\",\"ancho\":{},\"alto\":{},\"bandas\":{},\"niveles\":{},\"bloque\":[{},{}],\
         \"resoluciones\":[{}],\"georreferencia\":{{\"util\":{},\"celdaX\":{},\"celdaY\":{},\"origenX\":{},\"origenY\":{},\
         \"datum\":{},\"proyeccion\":{},\"unidades\":\"{}\",\"epsg\":{}}}}}",
        i.version,
        color,
        i.ancho,
        i.alto,
        i.bandas,
        i.niveles.len(),
        i.bloque_ancho,
        i.bloque_alto,
        res.join(","),
        g.es_util(),
        num(g.celda_x),
        num(g.celda_y),
        num(g.origen_x),
        num(g.origen_y),
        json_texto(&g.datum),
        json_texto(&g.proyeccion),
        g.unidades.nombre(),
        g.epsg().map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
    )
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_planos_civil_EcwNativo_abrir<'a>(
    mut env: JNIEnv<'a>,
    _c: JClass<'a>,
    ruta: JString<'a>,
) -> jlong {
    let ruta: String = match env.get_string(&ruta) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    match catch_unwind(|| Ecw::abrir(&ruta)) {
        Ok(Ok(e)) => Box::into_raw(Box::new(Mutex::new(e))) as jlong,
        Ok(Err(e)) => {
            lanzar(&mut env, &e);
            0
        }
        Err(_) => {
            caido(&mut env);
            0
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_planos_civil_EcwNativo_info<'a>(
    mut env: JNIEnv<'a>,
    _c: JClass<'a>,
    h: jlong,
) -> jstring {
    let Some(a) = asa(h) else {
        return std::ptr::null_mut();
    };
    let t = catch_unwind(AssertUnwindSafe(|| {
        a.lock().map(|e| info_json(&e)).unwrap_or_default()
    }));
    match t {
        Ok(t) => env
            .new_string(t)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(_) => {
            caido(&mut env);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_planos_civil_EcwNativo_leer<'a>(
    mut env: JNIEnv<'a>,
    _c: JClass<'a>,
    h: jlong,
    r: jint,
    x0: jint,
    y0: jint,
    w: jint,
    alto: jint,
    fondo: jint,
    salida: JIntArray<'a>,
) {
    let Some(a) = asa(h) else { return };
    if r < 0 || x0 < 0 || y0 < 0 || w <= 0 || alto <= 0 {
        let _ = env.throw_new("java/lang/IllegalArgumentException", "ventana no válida");
        return;
    }
    let largo = env.get_array_length(&salida).unwrap_or(0) as i64;
    if largo < w as i64 * alto as i64 {
        let _ = env.throw_new("java/lang/IllegalArgumentException", "la salida es pequeña");
        return;
    }
    let op = Opciones {
        fondo_transparente: (fondo >= 0).then_some([
            (fondo >> 16) as u8,
            (fondo >> 8) as u8,
            fondo as u8,
        ]),
    };
    let envp = &mut env;
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<(), Error> {
        let Ok(mut e) = a.lock() else {
            return Err(Error::Peticion("lector envenenado".into()));
        };
        let mut fila: Vec<jint> = Vec::new();
        e.leer_por_teselas(
            r as usize,
            x0 as u32,
            y0 as u32,
            w as u32,
            alto as u32,
            &op,
            |tx, ty, tw, th, px| {
                for y in 0..th as usize {
                    fila.clear();
                    fila.extend(
                        px[y * tw as usize * 4..(y + 1) * tw as usize * 4]
                            .chunks_exact(4)
                            .map(|p| {
                                ((p[3] as u32) << 24
                                    | (p[0] as u32) << 16
                                    | (p[1] as u32) << 8
                                    | p[2] as u32) as jint
                            }),
                    );
                    let desde = (ty as usize + y) * w as usize + tx as usize;
                    envp.set_int_array_region(&salida, desde as i32, &fila)
                        .map_err(|_| Error::Peticion("no se pudo escribir la salida".into()))?;
                }
                Ok(())
            },
        )
    }));
    match res {
        Ok(Ok(())) => {}
        Ok(Err(e)) => lanzar(&mut env, &e),
        Err(_) => caido(&mut env),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_planos_civil_EcwNativo_fondo<'a>(
    mut env: JNIEnv<'a>,
    _c: JClass<'a>,
    h: jlong,
) -> jint {
    let Some(a) = asa(h) else { return -1 };
    let r = catch_unwind(AssertUnwindSafe(|| {
        a.lock()
            .ok()
            .and_then(|mut e| e.fondo_probable().ok().flatten())
    }));
    match r {
        Ok(Some(c)) => (c[0] as jint) << 16 | (c[1] as jint) << 8 | c[2] as jint,
        Ok(None) => -1,
        Err(_) => {
            caido(&mut env);
            -1
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_planos_civil_EcwNativo_cerrar<'a>(
    _env: JNIEnv<'a>,
    _c: JClass<'a>,
    h: jlong,
) {
    if h != 0 {
        // SAFETY: el asa sale de `abrir` y la clase de Kotlin la cierra una sola vez.
        let _ = catch_unwind(|| drop(unsafe { Box::from_raw(h as *mut Abierto) }));
    }
}
