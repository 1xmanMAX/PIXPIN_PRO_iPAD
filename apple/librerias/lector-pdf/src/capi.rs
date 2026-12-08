//! **La interfaz C** (opción `c`, dic-2026): para usar el dibujo por teselas desde un programa que no es Rust (el de
//! Windows en C/C++/C#, o cualquiera que cargue `pixpinpdf.dll` / `libpixpinpdf.so` / `.dylib`). La cabecera es
//! `include/pixpinpdf.h`; lo mismo explicado, en `docs/teselas.md`.
//!
//! Reglas: los punteros que se reciben son de quien llama y solo se leen o escriben durante la llamada; un documento
//! (`PxPdf*`) es de un solo dueño, pero **se puede usar desde varios hilos a la vez** (pintar teselas en paralelo). Las
//! funciones no lanzan ni abortan: un pánico de Rust se recoge y sale como `-1`. Los códigos: ≥ 0 bien (los avisos,
//! `PXPDF_AVISO_*`), `-1` fallo (el porqué, en `pxpdf_ultimo_error`), `-2` cancelado, `-3` falta la contraseña.
//! Los píxeles salen en RGBA premultiplicado (o BGRA con `bgra` ≠ 0, el de los mapas de bits de Windows).

use crate::dibujo::teselas::{self, Tesela};
use crate::documento::Documento;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// El documento que ve C: opaco.
pub struct PxPdf {
    doc: Documento,
}

thread_local! {
    static ULTIMO: RefCell<String> = const { RefCell::new(String::new()) };
}

fn error(e: impl std::fmt::Display) {
    ULTIMO.with(|u| *u.borrow_mut() = e.to_string());
}

fn seguro<T>(def: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        error("pánico dentro de pixpinpdf");
        def
    })
}

fn codigo(e: &crate::Error) -> c_int {
    error(e);
    match e {
        crate::Error::Cancelado => -2,
        crate::Error::Clave => -3,
        _ => -1,
    }
}

fn fondo_de(argb: u32) -> Option<[u8; 4]> {
    (argb >> 24 != 0).then_some([(argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8])
}

fn doc<'a>(d: *const PxPdf) -> Option<&'a Documento> {
    // SAFETY: `d` sale de `pxpdf_abrir` y quien llama no lo usa tras `pxpdf_cerrar` (lo dice el contrato).
    (!d.is_null()).then(|| unsafe { &(*d).doc })
}

/// La versión de la librería (cadena estática terminada en 0).
#[no_mangle]
pub extern "C" fn pxpdf_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// Abre el PDF de `ruta` (UTF-8). `clave`: la contraseña (UTF-8) o NULL. NULL si no se pudo (ver `pxpdf_ultimo_error`).
///
/// # Safety
/// `ruta` (y `clave` si no es NULL) son cadenas C válidas.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_abrir(ruta: *const c_char, clave: *const c_char) -> *mut PxPdf {
    seguro(std::ptr::null_mut(), || {
        if ruta.is_null() {
            error("ruta nula");
            return std::ptr::null_mut();
        }
        let Ok(r) = CStr::from_ptr(ruta).to_str() else {
            error("la ruta no es UTF-8");
            return std::ptr::null_mut();
        };
        let c = (!clave.is_null()).then(|| CStr::from_ptr(clave).to_bytes());
        match Documento::abrir(r, c) {
            Ok(d) => Box::into_raw(Box::new(PxPdf { doc: d })),
            Err(e) => {
                error(e);
                std::ptr::null_mut()
            }
        }
    })
}

/// Cierra lo abierto con `pxpdf_abrir` (NULL no hace nada).
///
/// # Safety
/// `d` sale de `pxpdf_abrir` y nadie lo está usando.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_cerrar(d: *mut PxPdf) {
    if !d.is_null() {
        seguro((), || drop(Box::from_raw(d)));
    }
}

/// Copia en `buf` (de `cap` bytes, terminado en 0) el último error de este hilo; devuelve su largo en bytes.
///
/// # Safety
/// `buf` apunta a `cap` bytes escribibles (o es NULL con `cap` = 0).
#[no_mangle]
pub unsafe extern "C" fn pxpdf_ultimo_error(buf: *mut c_char, cap: usize) -> usize {
    ULTIMO.with(|u| {
        let s = u.borrow();
        let b = s.as_bytes();
        if !buf.is_null() && cap > 0 {
            let n = b.len().min(cap - 1);
            std::ptr::copy_nonoverlapping(b.as_ptr(), buf as *mut u8, n);
            *buf.add(n) = 0;
        }
        b.len()
    })
}

/// Cuántas páginas (o -1).
#[no_mangle]
pub extern "C" fn pxpdf_paginas(d: *const PxPdf) -> c_int {
    seguro(-1, || doc(d).map(|d| d.num_paginas().min(c_int::MAX as usize) as c_int).unwrap_or(-1))
}

/// Lo que mide la página `i` en puntos (lo que se ve, ya girada). 0 bien, -1 no existe.
///
/// # Safety
/// `ancho` y `alto` apuntan a `double` escribibles.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tamano(d: *const PxPdf, i: c_int, ancho: *mut f64, alto: *mut f64) -> c_int {
    seguro(-1, || {
        let Some(p) = doc(d).and_then(|d| d.pagina(i.max(0) as usize)).filter(|_| i >= 0) else { return -1 };
        let (w, h) = p.tamano();
        if !ancho.is_null() {
            *ancho = w;
        }
        if !alto.is_null() {
            *alto = h;
        }
        0
    })
}

fn bgra(buf: &mut [u8]) {
    crate::dibujo::rapido::a_bgra(buf);
}

/// Pinta la página `i` en `destino` (`ancho`×`alto`×4 bytes): el punto (x, y) de la vista va al píxel
/// (x·`ex` − `dx`, y·`ey` − `dy`). `fondo`: ARGB (alfa 0: no se llena).
///
/// # Safety
/// `destino` apunta a `ancho`×`alto`×4 bytes escribibles.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_dibujar(d: *const PxPdf, i: c_int, ex: f64, ey: f64, dx: f64, dy: f64, destino: *mut u8, ancho: c_int, alto: c_int, fondo: u32, en_bgra: c_int) -> c_int {
    seguro(-1, || {
        let Some(dd) = doc(d) else { return -1 };
        if i < 0 || ancho <= 0 || alto <= 0 || destino.is_null() || ![ex, ey, dx, dy].iter().all(|v| v.is_finite()) {
            error("argumentos no válidos");
            return -1;
        }
        let buf = std::slice::from_raw_parts_mut(destino, ancho as usize * alto as usize * 4);
        match crate::dibujo::dibujar(dd, i as usize, [ex, 0.0, 0.0, ey, -dx, -dy], ancho as u32, alto as u32, buf, fondo_de(fondo), None) {
            Ok(inf) if inf.cancelado => -2,
            Ok(inf) => {
                if en_bgra != 0 {
                    bgra(buf);
                }
                (inf.avisos & 0x7fff_ffff) as c_int
            }
            Err(e) => codigo(&e),
        }
    })
}

/// El nivel de la pirámide para `aumento` (ver `dibujo::teselas::nivel_para`): 2^(nivel/2) ≥ aumento/tolerancia.
#[no_mangle]
pub extern "C" fn pxpdf_nivel_para(aumento: f64, tolerancia: f64, maximo: c_int) -> c_int {
    teselas::nivel_para(aumento, tolerancia, maximo)
}

/// Cuánto amplía el nivel `n`: 2^(n/2).
#[no_mangle]
pub extern "C" fn pxpdf_factor(nivel: c_int) -> f64 {
    teselas::factor(nivel)
}

/// Las funciones de la CPU de este aparato (bits `PXPDF_CPU_*`: NEON, dotprod, fp16, i8mm, SVE, CRC, AES, LSE, SSE4.1,
/// AVX2), detectadas al ejecutar (dic-2026, docs/procesadores.md).
#[no_mangle]
pub extern "C" fn pxpdf_funciones_cpu() -> u32 {
    crate::procesador::funciones()
}

/// Pinta la tesela (`tx`, `ty`) de `lado` px de la página `i` a `escala` px por punto en `destino` (`lado`²×4 bytes).
///
/// # Safety
/// `destino` apunta a `lado`×`lado`×4 bytes escribibles.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tesela(d: *const PxPdf, i: c_int, escala: f64, lado: c_int, tx: i64, ty: i64, destino: *mut u8, fondo: u32, en_bgra: c_int) -> c_int {
    seguro(-1, || {
        let Some(dd) = doc(d) else { return -1 };
        if i < 0 || !(1..=4096).contains(&lado) || destino.is_null() {
            error("argumentos no válidos");
            return -1;
        }
        let buf = std::slice::from_raw_parts_mut(destino, lado as usize * lado as usize * 4);
        match teselas::pintar_tesela(dd, i as usize, escala, lado as u32, Tesela { x: tx, y: ty }, buf, fondo_de(fondo), None) {
            Ok(inf) if inf.cancelado => -2,
            Ok(inf) => {
                if en_bgra != 0 {
                    bgra(buf);
                }
                (inf.avisos & 0x7fff_ffff) as c_int
            }
            Err(e) => codigo(&e),
        }
    })
}

/// Pinta `n` teselas a la vez (en paralelo, en `hilos` hilos; 0: los que haya), seguidas en `destino`
/// (`n`×`lado`²×4 bytes). `xs`/`ys`: sus columnas y filas. Los avisos de todas juntos, o negativo.
///
/// # Safety
/// `xs` e `ys` apuntan a `n` enteros; `destino`, a `n`×`lado`×`lado`×4 bytes escribibles.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_teselas(
    d: *const PxPdf, i: c_int, escala: f64, lado: c_int, n: c_int, xs: *const i64, ys: *const i64, destino: *mut u8, fondo: u32, en_bgra: c_int, hilos: c_int,
) -> c_int {
    seguro(-1, || {
        let Some(dd) = doc(d) else { return -1 };
        if i < 0 || !(1..=4096).contains(&lado) || n <= 0 || xs.is_null() || ys.is_null() || destino.is_null() {
            error("argumentos no válidos");
            return -1;
        }
        let (xs, ys) = (std::slice::from_raw_parts(xs, n as usize), std::slice::from_raw_parts(ys, n as usize));
        let ts: Vec<Tesela> = xs.iter().zip(ys).map(|(&x, &y)| Tesela { x, y }).collect();
        let buf = std::slice::from_raw_parts_mut(destino, n as usize * lado as usize * lado as usize * 4);
        match teselas::pintar_lote_con_hilos(dd, i as usize, escala, lado as u32, &ts, buf, fondo_de(fondo), None, hilos.max(0) as usize) {
            Ok(v) if v.iter().any(|x| x.cancelado) => -2,
            Ok(v) => {
                if en_bgra != 0 {
                    bgra(buf);
                }
                (v.iter().fold(0, |a, x| a | x.avisos) & 0x7fff_ffff) as c_int
            }
            Err(e) => codigo(&e),
        }
    })
}

/// Tope de memoria de lo guardado del dibujo (listas, imágenes, glifos) de este documento.
#[no_mangle]
pub extern "C" fn pxpdf_tope(d: *const PxPdf, bytes: u64) {
    seguro((), || {
        if let Some(d) = doc(d) {
            d.dibujo.poner_tope(bytes.min(usize::MAX as u64) as usize);
        }
    })
}

/// La memoria que ocupa ahora lo guardado del dibujo, en bytes.
#[no_mangle]
pub extern "C" fn pxpdf_memoria(d: *const PxPdf) -> u64 {
    seguro(0, || doc(d).map(|d| d.dibujo_memoria() as u64).unwrap_or(0))
}

/// Suelta lo guardado del dibujo (con poca memoria).
#[no_mangle]
pub extern "C" fn pxpdf_vaciar(d: *const PxPdf) {
    seguro((), || {
        if let Some(d) = doc(d) {
            d.dibujo.vaciar();
        }
    })
}

/// Cancela lo que se esté pintando de este documento (desde otro hilo); `pxpdf_seguir` lo vuelve a permitir.
#[no_mangle]
pub extern "C" fn pxpdf_cancelar(d: *const PxPdf) {
    seguro((), || {
        if let Some(d) = doc(d) {
            d.cancelar();
        }
    })
}

#[no_mangle]
pub extern "C" fn pxpdf_seguir(d: *const PxPdf) {
    seguro((), || {
        if let Some(d) = doc(d) {
            d.seguir();
        }
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Tomar del PDF (dic-2026): ver `dibujo::tomar` y docs/tomar.md. Lo que devuelven estas funciones es memoria de la
// librería (NULL si falla, con el porqué en `pxpdf_ultimo_error`): se suelta con `pxpdf_liberar(p, largo, es_cadena)`.
// Las cadenas (JSON, texto) llevan un 0 al final que no cuenta en `largo`.

use crate::dibujo::tomar;

fn entregar(v: Option<Vec<u8>>, cero: bool, largo: *mut usize) -> *mut u8 {
    let Some(mut v) = v else {
        if !largo.is_null() {
            // SAFETY: `largo` es de quien llama (puede ser NULL).
            unsafe { *largo = 0 };
        }
        return std::ptr::null_mut();
    };
    let n = v.len();
    if cero {
        v.push(0);
    }
    if !largo.is_null() {
        // SAFETY: ídem.
        unsafe { *largo = n };
    }
    Box::into_raw(v.into_boxed_slice()) as *mut u8
}

/// Suelta lo que devolvió una función `pxpdf_tomar_*` (`largo`: el que dijo; `es_cadena` ≠ 0 si era una cadena, que
/// lleva además su 0).
///
/// # Safety
/// `p` sale de una `pxpdf_tomar_*` con ese `largo`, y se suelta una sola vez.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_liberar(p: *mut u8, largo: usize, es_cadena: c_int) {
    if p.is_null() {
        return;
    }
    let n = largo + usize::from(es_cadena != 0);
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)));
}

unsafe fn poligono(xy: *const f64, n: c_int) -> Option<Vec<[f64; 2]>> {
    if xy.is_null() || n < 3 {
        return None;
    }
    let v = std::slice::from_raw_parts(xy, n as usize * 2);
    Some(v.chunks_exact(2).map(|c| [c[0], c[1]]).collect())
}

fn resultado<T>(r: crate::Resultado<T>) -> Option<T> {
    r.map_err(error).ok()
}

/// Tocar (x, y en puntos de la vista: desde arriba a la izquierda de lo que se ve) con `tol` puntos de holgura y el
/// `nivel` de agrupado (0 el elemento, 1 el grupo, 2 más, 3 el bloque): la selección en JSON.
///
/// # Safety
/// `d` sale de `pxpdf_abrir`; `largo` puede ser NULL.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tomar_tocar(d: *const PxPdf, i: c_int, x: f64, y: f64, tol: f64, nivel: c_int, largo: *mut usize) -> *mut c_char {
    seguro(std::ptr::null_mut(), || {
        let r = (|| {
            let doc = doc(d)?;
            let p = resultado(tomar::elementos(doc, i.max(0) as usize))?;
            let s = tomar::agrupar(&p, i.max(0) as usize, x, y, tol, nivel.clamp(0, 3))?;
            Some(tomar::seleccion_json(&p, &s).into_bytes())
        })();
        entregar(r, true, largo) as *mut c_char
    })
}

/// Un lazo o un rectángulo (`n` puntos x, y seguidos, al menos 3): la selección en JSON.
///
/// # Safety
/// `xy` tiene `2·n` números.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tomar_region(d: *const PxPdf, i: c_int, xy: *const f64, n: c_int, largo: *mut usize) -> *mut c_char {
    seguro(std::ptr::null_mut(), || {
        let r = (|| {
            let doc = doc(d)?;
            let pol = poligono(xy, n)?;
            let p = resultado(tomar::elementos(doc, i.max(0) as usize))?;
            Some(tomar::seleccion_json(&p, &tomar::en_region(&p, i.max(0) as usize, &pol)).into_bytes())
        })();
        entregar(r, true, largo) as *mut c_char
    })
}

/// Lo que hay en una caja, con todo su detalle (trazados con su matriz, pintura y grosor; glifos con fuente, código y
/// texto; imágenes con su resolución), en JSON.
///
/// # Safety
/// `d` sale de `pxpdf_abrir`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn pxpdf_tomar_elementos(d: *const PxPdf, i: c_int, x0: f64, y0: f64, x1: f64, y1: f64, max: c_int, largo: *mut usize) -> *mut c_char {
    seguro(std::ptr::null_mut(), || {
        let r = (|| {
            let doc = doc(d)?;
            let p = resultado(tomar::elementos(doc, i.max(0) as usize))?;
            Some(tomar::elementos_json(&p, [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)], max.clamp(1, 100_000) as usize).into_bytes())
        })();
        entregar(r, true, largo) as *mut c_char
    })
}

/// Exporta las `n` órdenes de `ordenes` (las de la selección): `formato` 0 SVG, 1 PDF, 2 PNG (a `escala` px/pt).
/// `recorte`: el lazo de la selección (`n_rec` puntos) o NULL. `color_argb`: con alfa 0, sin recolorear.
///
/// # Safety
/// Los punteros tienen lo que dicen sus cuentas.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn pxpdf_tomar_exportar(
    d: *const PxPdf,
    i: c_int,
    ordenes: *const u32,
    n: c_int,
    recorte: *const f64,
    n_rec: c_int,
    formato: c_int,
    escala: f64,
    color_argb: u32,
    sin_blanco: c_int,
    grosor_min: f64,
    texto: c_int,
    largo: *mut usize,
) -> *mut u8 {
    seguro(std::ptr::null_mut(), || {
        let r = (|| {
            let doc = doc(d)?;
            if ordenes.is_null() || n <= 0 {
                error("sin órdenes");
                return None;
            }
            let os = std::slice::from_raw_parts(ordenes, n as usize);
            let rec = poligono(recorte, n_rec);
            let c = color_argb;
            let op = tomar::Opciones {
                color: (c >> 24 != 0).then(|| [((c >> 16) & 0xFF) as f32 / 255.0, ((c >> 8) & 0xFF) as f32 / 255.0, (c & 0xFF) as f32 / 255.0]),
                sin_blanco: sin_blanco != 0,
                grosor_min: if grosor_min.is_finite() { grosor_min.clamp(0.0, 50.0) } else { 0.0 },
                texto: texto != 0,
            };
            let i = i.max(0) as usize;
            match formato {
                0 => resultado(tomar::svg(doc, i, os, rec.as_deref(), &op)).map(String::into_bytes),
                1 => resultado(tomar::pdf(doc, i, os, rec.as_deref(), &op)),
                2 => resultado(tomar::png(doc, i, os, rec.as_deref(), escala, &op)).map(|x| x.2),
                _ => {
                    error("formato desconocido");
                    None
                }
            }
        })();
        entregar(r, false, largo)
    })
}

/// La imagen de la orden `orden` a su resolución original (JPEG tal cual o PNG).
///
/// # Safety
/// `d` sale de `pxpdf_abrir`.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tomar_original(d: *const PxPdf, i: c_int, orden: u32, largo: *mut usize) -> *mut u8 {
    seguro(std::ptr::null_mut(), || {
        let r = doc(d).and_then(|doc| resultado(tomar::original(doc, i.max(0) as usize, orden))).map(|x| x.0);
        entregar(r, false, largo)
    })
}

/// El texto de las órdenes elegidas, en orden de lectura (UTF-8).
///
/// # Safety
/// Los punteros tienen lo que dicen sus cuentas.
#[no_mangle]
pub unsafe extern "C" fn pxpdf_tomar_texto(d: *const PxPdf, i: c_int, ordenes: *const u32, n: c_int, recorte: *const f64, n_rec: c_int, largo: *mut usize) -> *mut c_char {
    seguro(std::ptr::null_mut(), || {
        let r = (|| {
            let doc = doc(d)?;
            let os = if ordenes.is_null() || n <= 0 { &[][..] } else { std::slice::from_raw_parts(ordenes, n as usize) };
            resultado(tomar::texto(doc, i.max(0) as usize, os, poligono(recorte, n_rec).as_deref())).map(String::into_bytes)
        })();
        entregar(r, true, largo) as *mut c_char
    })
}
