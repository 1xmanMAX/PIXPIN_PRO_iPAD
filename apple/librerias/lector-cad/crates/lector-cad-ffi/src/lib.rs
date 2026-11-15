//! **La API en C de lector-cad** (cdylib y staticlib `lector_cad`). Todo
//! esta en `include/lector_cad.h`; este fichero y la cabecera se mantienen
//! juntos y la prueba `prueba_c` compila un programa en C contra la
//! cabecera y compara cada `sizeof` con [`lc_struct_size`].
//!
//! Reglas: los punteros opacos (`LcDrawing`, `LcMesh`) se liberan con su
//! funcion `_free`; las cadenas que se devuelven dentro de las estructuras
//! son del objeto y valen hasta liberarlo; ningun panico cruza la frontera
//! (se atrapan y se devuelve un error `LC_ERR_PANIC`).
#![allow(clippy::missing_safety_doc)]

#[cfg(feature = "jni")]
mod jni_android;
mod tres_d;

pub use tres_d::{
    lc_entity_mesh3d, lc_entity_mesh3d_free, lc_entity_mesh3d_get, lc_model3d, lc_model3d_free,
    lc_model3d_info, lc_model3d_mesh_get, lc_model3d_pack, lc_model3d_placed_get, paquete_de_bytes,
    LcEntityMesh3d, LcMesh3d, LcModel3d, LcModel3dInfo, LcModel3dOptions, LcPlaced3d,
};

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

use nucleo::teselar::{Clase, Detalle, OpcionesTeselado, Teselado};
use nucleo::{Color, Dibujo, Entidad, Error, Formato, Opciones, Version};

// ------------------------------------------------------------- errores

pub const LC_OK: i32 = 0;
pub const LC_ERR_INVALID_ARGUMENT: i32 = 8;
pub const LC_ERR_PANIC: i32 = 9;

#[repr(C)]
pub struct LcError {
    pub code: i32,
    pub message: [c_char; 256],
}

thread_local! {
    static ULTIMO: RefCell<CString> = RefCell::new(CString::default());
}

pub(crate) fn poner_error(err: *mut LcError, code: i32, msg: &str) {
    ULTIMO.with(|u| {
        *u.borrow_mut() = CString::new(msg.replace('\0', " ")).unwrap_or_default();
    });
    if err.is_null() {
        return;
    }
    // SAFETY: el llamador da un LcError valido o NULL.
    let e = unsafe { &mut *err };
    e.code = code;
    let b = msg.as_bytes();
    let n = b.len().min(255);
    // Cortar en un limite de caracter UTF-8.
    let mut n = n;
    while n > 0 && !msg.is_char_boundary(n) {
        n -= 1;
    }
    for (d, s) in e.message.iter_mut().zip(b.iter().take(n)) {
        *d = *s as c_char;
    }
    if let Some(x) = e.message.get_mut(n) {
        *x = 0;
    }
}

pub(crate) fn limpiar_error(err: *mut LcError) {
    if !err.is_null() {
        // SAFETY: como arriba.
        let e = unsafe { &mut *err };
        e.code = LC_OK;
        if let Some(x) = e.message.first_mut() {
            *x = 0;
        }
    }
}

pub(crate) fn de_error(err: *mut LcError, e: &Error) {
    poner_error(err, e.codigo(), &e.to_string());
}

/// Ejecuta `f` atrapando los panicos.
pub(crate) fn proteger<T>(err: *mut LcError, def: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            poner_error(err, LC_ERR_PANIC, "Error interno del lector");
            def
        }
    }
}

// ------------------------------------------------------------- el plano

/// Un plano abierto, con sus cadenas en C ya hechas.
pub struct LcDrawing {
    pub d: Dibujo,
    codigo_version: CString,
    capas: Vec<(CString, CString)>,
    tipos: Vec<(CString, CString)>,
    estilos: Vec<[CString; 4]>,
    bloques: Vec<(CString, CString)>,
    presentaciones: Vec<(CString, CString)>,
    nombres_tipo: HashMap<String, CString>,
    avisos: Vec<CString>,
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

impl LcDrawing {
    fn nuevo(d: Dibujo) -> LcDrawing {
        let mut nombres_tipo = HashMap::new();
        for b in &d.bloques {
            for e in &b.entidades {
                nombres_tipo
                    .entry(e.tipo().to_string())
                    .or_insert_with(|| c(e.tipo()));
            }
        }
        LcDrawing {
            codigo_version: c(d.version.codigo()),
            capas: d
                .capas
                .iter()
                .map(|x| (c(&x.nombre), c(&x.tipo_linea)))
                .collect(),
            tipos: d
                .tipos_linea
                .iter()
                .map(|x| (c(&x.nombre), c(&x.descripcion)))
                .collect(),
            estilos: d
                .estilos_texto
                .iter()
                .map(|x| {
                    [
                        c(&x.nombre),
                        c(&x.fuente),
                        c(&x.fuente_grande),
                        c(x.familia_ttf.as_deref().unwrap_or("")),
                    ]
                })
                .collect(),
            bloques: d
                .bloques
                .iter()
                .map(|x| (c(&x.nombre), c(&x.ruta_xref)))
                .collect(),
            presentaciones: d
                .presentaciones
                .iter()
                .map(|x| (c(&x.nombre), c(&x.bloque)))
                .collect(),
            avisos: d.avisos.iter().map(|a| c(a)).collect(),
            nombres_tipo,
            d,
        }
    }
}

/// La version de la libreria («0.1.0»).
#[no_mangle]
pub extern "C" fn lc_version() -> *const c_char {
    static V: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();
    V.as_ptr() as *const c_char
}

/// El ultimo error de este hilo ("" si no hubo).
#[no_mangle]
pub extern "C" fn lc_error_message() -> *const c_char {
    ULTIMO.with(|u| u.borrow().as_ptr())
}

/// Como se abre un plano en la API en C: con la caja de cada entidad
/// (`LcEntity` la lleva y `lc_to_json` la escribe).
pub(crate) fn opciones_con_cajas() -> Opciones {
    Opciones {
        cajas: true,
        ..Default::default()
    }
}

fn abrir_bytes(datos: &[u8], err: *mut LcError) -> *mut LcDrawing {
    match nucleo::leer(datos, &opciones_con_cajas()) {
        Ok(d) => {
            limpiar_error(err);
            Box::into_raw(Box::new(LcDrawing::nuevo(d)))
        }
        Err(e) => {
            de_error(err, &e);
            std::ptr::null_mut()
        }
    }
}

/// Lee un plano de memoria. NULL si falla (detalle en `err`, que puede ser NULL).
#[no_mangle]
pub unsafe extern "C" fn lc_open_bytes(
    data: *const u8,
    len: usize,
    err: *mut LcError,
) -> *mut LcDrawing {
    proteger(err, std::ptr::null_mut(), || {
        if data.is_null() && len > 0 {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "datos NULL");
            return std::ptr::null_mut();
        }
        let datos: &[u8] = if len == 0 {
            &[]
        } else {
            // SAFETY: el llamador da `len` bytes legibles en `data`.
            unsafe { std::slice::from_raw_parts(data, len) }
        };
        abrir_bytes(datos, err)
    })
}

/// Lee un plano de un fichero (ruta en UTF-8). No existe en Wasm.
#[cfg(not(target_family = "wasm"))]
#[no_mangle]
pub unsafe extern "C" fn lc_open_path(path: *const c_char, err: *mut LcError) -> *mut LcDrawing {
    proteger(err, std::ptr::null_mut(), || {
        if path.is_null() {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "ruta NULL");
            return std::ptr::null_mut();
        }
        // SAFETY: cadena C terminada en NUL.
        let ruta = unsafe { CStr::from_ptr(path) }
            .to_string_lossy()
            .into_owned();
        match nucleo::leer_archivo(std::path::Path::new(&ruta), &opciones_con_cajas()) {
            Ok(d) => {
                limpiar_error(err);
                Box::into_raw(Box::new(LcDrawing::nuevo(d)))
            }
            Err(e) => {
                de_error(err, &e);
                std::ptr::null_mut()
            }
        }
    })
}

/// Libera un plano y todas sus cadenas.
#[no_mangle]
pub unsafe extern "C" fn lc_free(p: *mut LcDrawing) {
    if !p.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: viene de lc_open_*.
            drop(unsafe { Box::from_raw(p) });
        }));
    }
}

/// SAFETY: `p` es NULL o un LcDrawing vivo.
pub(crate) unsafe fn plano<'a>(p: *const LcDrawing) -> Option<&'a LcDrawing> {
    if p.is_null() {
        None
    } else {
        Some(unsafe { &*p })
    }
}

// --------------------------------------------------------- estructuras

pub const LC_FORMAT_DWG: i32 = 0;
pub const LC_FORMAT_DXF: i32 = 1;
pub const LC_FORMAT_DXF_BINARY: i32 = 2;

#[repr(C)]
pub struct LcInfo {
    pub format: i32,
    /// 12, 13, 14, 2000, 2004, 2007, 2010, 2013, 2018.
    pub version: i32,
    pub version_code: *const c_char,
    pub insunits: i32,
    pub lunits: i32,
    /// 0 imperial, 1 metrico, -1 sin dato.
    pub measurement: i32,
    pub has_extents: u8,
    pub _reserved: [u8; 3],
    pub ext_min: [f64; 3],
    pub ext_max: [f64; 3],
    pub ltscale: f64,
    pub layer_count: u32,
    pub linetype_count: u32,
    pub style_count: u32,
    pub block_count: u32,
    pub layout_count: u32,
    pub model_block: u32,
    pub warning_count: u32,
    pub _reserved2: u32,
}

#[repr(C)]
pub struct LcLayer {
    pub name: *const c_char,
    pub linetype: *const c_char,
    pub rgb: u32,
    pub aci: i32,
    pub lineweight: i16,
    pub on: u8,
    pub frozen: u8,
    pub locked: u8,
    pub plot: u8,
    pub _reserved: [u8; 2],
}

#[repr(C)]
pub struct LcLinetype {
    pub name: *const c_char,
    pub description: *const c_char,
    pub length: f64,
    pub dash_count: u32,
    pub _reserved: u32,
    pub dashes: *const f64,
}

#[repr(C)]
pub struct LcTextStyle {
    pub name: *const c_char,
    pub font: *const c_char,
    pub bigfont: *const c_char,
    pub ttf_family: *const c_char,
    pub height: f64,
    pub width_factor: f64,
    pub oblique: f64,
    pub is_ttf: u8,
    pub is_shape: u8,
    pub _reserved: [u8; 6],
}

#[repr(C)]
pub struct LcBlock {
    pub name: *const c_char,
    pub xref_path: *const c_char,
    pub base: [f64; 3],
    pub entity_count: u32,
    pub anonymous: u8,
    pub xref: u8,
    pub is_model: u8,
    pub is_paper: u8,
}

#[repr(C)]
pub struct LcLayout {
    pub name: *const c_char,
    pub block: *const c_char,
    pub tab_order: i32,
    pub _reserved: i32,
    pub lim_min: [f64; 2],
    pub lim_max: [f64; 2],
}

#[repr(C)]
pub struct LcEntity {
    pub type_name: *const c_char,
    pub handle: u64,
    pub layer: u32,
    /// 256 por capa, 0 por bloque, 1-255 indice; para RGB, el indice mas cercano.
    pub aci: i32,
    /// `0xRRGGBB` si el color es concreto (indice o RGB); si no, 0.
    pub rgb: u32,
    pub true_color: u8,
    pub invisible: u8,
    pub lineweight: i16,
    pub has_bbox: u8,
    pub _reserved: [u8; 7],
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
}

fn version_num(v: Version) -> i32 {
    match v {
        Version::R12 => 12,
        Version::R13 => 13,
        Version::R14 => 14,
        Version::R2000 => 2000,
        Version::R2004 => 2004,
        Version::R2007 => 2007,
        Version::R2010 => 2010,
        Version::R2013 => 2013,
        Version::R2018 => 2018,
    }
}

/// Cabecera y cuentas del plano. 1 si se lleno `out`.
#[no_mangle]
pub unsafe extern "C" fn lc_info(p: *const LcDrawing, out: *mut LcInfo) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let (Some(x), false) = (unsafe { plano(p) }, out.is_null()) else {
            return 0;
        };
        let d = &x.d;
        let c = &d.cabecera;
        let info = LcInfo {
            format: match d.formato {
                Formato::Dwg => LC_FORMAT_DWG,
                Formato::DxfAscii => LC_FORMAT_DXF,
                Formato::DxfBinario => LC_FORMAT_DXF_BINARY,
            },
            version: version_num(d.version),
            version_code: x.codigo_version.as_ptr(),
            insunits: c.insunits as i32,
            lunits: c.lunits as i32,
            measurement: c.medicion.map_or(-1, |m| m as i32),
            has_extents: (c.ext_min.is_some() && c.ext_max.is_some()) as u8,
            _reserved: [0; 3],
            ext_min: c.ext_min.unwrap_or([0.0; 3]),
            ext_max: c.ext_max.unwrap_or([0.0; 3]),
            ltscale: c.ltscale,
            layer_count: d.capas.len() as u32,
            linetype_count: d.tipos_linea.len() as u32,
            style_count: d.estilos_texto.len() as u32,
            block_count: d.bloques.len() as u32,
            layout_count: d.presentaciones.len() as u32,
            model_block: d.indice_modelo().unwrap_or(0) as u32,
            warning_count: d.avisos.len() as u32,
            _reserved2: 0,
        };
        // SAFETY: `out` apunta a un LcInfo.
        unsafe { out.write(info) };
        1
    })
}

/// Un aviso (lo que no se pudo leer del todo). NULL si `i` no existe.
#[no_mangle]
pub unsafe extern "C" fn lc_warning(p: *const LcDrawing, i: usize) -> *const c_char {
    proteger(std::ptr::null_mut(), std::ptr::null(), || {
        unsafe { plano(p) }
            .and_then(|x| x.avisos.get(i))
            .map_or(std::ptr::null(), |s| s.as_ptr())
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_layer_get(p: *const LcDrawing, i: usize, out: *mut LcLayer) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let (Some(k), Some(s), false) = (x.d.capas.get(i), x.capas.get(i), out.is_null()) else {
            return 0;
        };
        let v = LcLayer {
            name: s.0.as_ptr(),
            linetype: s.1.as_ptr(),
            rgb: k.color.rgb().unwrap_or(0xffffff),
            aci: k.color.aci(),
            lineweight: k.grosor,
            on: k.encendida as u8,
            frozen: k.congelada as u8,
            locked: k.bloqueada as u8,
            plot: k.imprimible as u8,
            _reserved: [0; 2],
        };
        unsafe { out.write(v) };
        1
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_linetype_get(
    p: *const LcDrawing,
    i: usize,
    out: *mut LcLinetype,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let (Some(t), Some(s), false) = (x.d.tipos_linea.get(i), x.tipos.get(i), out.is_null())
        else {
            return 0;
        };
        let v = LcLinetype {
            name: s.0.as_ptr(),
            description: s.1.as_ptr(),
            length: t.largo,
            dash_count: t.trazos.len() as u32,
            _reserved: 0,
            dashes: t.trazos.as_ptr(),
        };
        unsafe { out.write(v) };
        1
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_style_get(p: *const LcDrawing, i: usize, out: *mut LcTextStyle) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let (Some(t), Some(s), false) = (x.d.estilos_texto.get(i), x.estilos.get(i), out.is_null())
        else {
            return 0;
        };
        let v = LcTextStyle {
            name: s[0].as_ptr(),
            font: s[1].as_ptr(),
            bigfont: s[2].as_ptr(),
            ttf_family: if t.familia_ttf.is_some() {
                s[3].as_ptr()
            } else {
                std::ptr::null()
            },
            height: t.alto,
            width_factor: t.factor_ancho,
            oblique: t.oblicuo,
            is_ttf: t.es_ttf as u8,
            is_shape: t.es_forma as u8,
            _reserved: [0; 6],
        };
        unsafe { out.write(v) };
        1
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_block_get(p: *const LcDrawing, i: usize, out: *mut LcBlock) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let (Some(b), Some(s), false) = (x.d.bloques.get(i), x.bloques.get(i), out.is_null())
        else {
            return 0;
        };
        let v = LcBlock {
            name: s.0.as_ptr(),
            xref_path: s.1.as_ptr(),
            base: b.base,
            entity_count: b.entidades.len() as u32,
            anonymous: b.anonimo as u8,
            xref: b.es_xref as u8,
            is_model: b.es_modelo() as u8,
            is_paper: b.es_papel() as u8,
        };
        unsafe { out.write(v) };
        1
    })
}

/// El indice de un bloque por nombre (sin distinguir mayusculas); -1 si no esta.
#[no_mangle]
pub unsafe extern "C" fn lc_block_index(p: *const LcDrawing, name: *const c_char) -> i64 {
    proteger(std::ptr::null_mut(), -1, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return -1;
        };
        if name.is_null() {
            return -1;
        }
        let n = unsafe { CStr::from_ptr(name) }.to_string_lossy();
        x.d.indice_bloque(&n).map_or(-1, |i| i as i64)
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_layout_get(p: *const LcDrawing, i: usize, out: *mut LcLayout) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let (Some(l), Some(s), false) = (
            x.d.presentaciones.get(i),
            x.presentaciones.get(i),
            out.is_null(),
        ) else {
            return 0;
        };
        let v = LcLayout {
            name: s.0.as_ptr(),
            block: s.1.as_ptr(),
            tab_order: l.orden,
            _reserved: 0,
            lim_min: l.lim_min,
            lim_max: l.lim_max,
        };
        unsafe { out.write(v) };
        1
    })
}

fn entidad_c(x: &LcDrawing, e: &Entidad, caja: Option<nucleo::Caja>) -> LcEntity {
    LcEntity {
        type_name: x
            .nombres_tipo
            .get(e.tipo())
            .map_or(std::ptr::null(), |s| s.as_ptr()),
        handle: e.handle,
        layer: e.capa,
        aci: e.color.aci(),
        rgb: e.color.rgb().unwrap_or(0),
        true_color: matches!(e.color, Color::Rgb(_)) as u8,
        invisible: e.invisible as u8,
        lineweight: e.grosor,
        has_bbox: caja.is_some() as u8,
        _reserved: [0; 7],
        bbox_min: caja.map_or([0.0; 2], |k| k.min),
        bbox_max: caja.map_or([0.0; 2], |k| k.max),
    }
}

/// La entidad `i` del bloque `block` (indice en lc_block_get). 1 si existe.
#[no_mangle]
pub unsafe extern "C" fn lc_entity_get(
    p: *const LcDrawing,
    block: usize,
    i: usize,
    out: *mut LcEntity,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { plano(p) }) else {
            return 0;
        };
        let Some(b) = x.d.bloques.get(block) else {
            return 0;
        };
        let Some(e) = b.entidades.get(i) else {
            return 0;
        };
        if out.is_null() {
            return 0;
        }
        let v = entidad_c(x, e, b.caja(i));
        unsafe { out.write(v) };
        1
    })
}

/// La entidad en JSON (su forma con toda la geometria). Liberar con lc_string_free.
#[no_mangle]
pub unsafe extern "C" fn lc_entity_json(
    p: *const LcDrawing,
    block: usize,
    i: usize,
) -> *mut c_char {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(x) = (unsafe { plano(p) }) else {
            return std::ptr::null_mut();
        };
        let Some(e) = x.d.bloques.get(block).and_then(|b| b.entidades.get(i)) else {
            return std::ptr::null_mut();
        };
        // El nombre del tipo de linea sale del plano.
        a_cadena(nucleo::modelo::con_nombres(&x.d, || {
            serde_json::to_string(e).unwrap_or_default()
        }))
    })
}

fn a_cadena(s: String) -> *mut c_char {
    CString::new(s.replace('\0', ""))
        .unwrap_or_default()
        .into_raw()
}

/// Todo el plano en JSON (el modelo de la libreria, claves en espanol).
#[no_mangle]
pub unsafe extern "C" fn lc_to_json(p: *const LcDrawing) -> *mut c_char {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(x) = (unsafe { plano(p) }) else {
            return std::ptr::null_mut();
        };
        a_cadena(serde_json::to_string(&x.d).unwrap_or_default())
    })
}

/// El plano como DXF R12 (para exportar un DWG a algo que abre cualquier
/// programa de CAD). Liberar con lc_string_free.
#[no_mangle]
pub unsafe extern "C" fn lc_to_dxf(p: *const LcDrawing) -> *mut c_char {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(x) = (unsafe { plano(p) }) else {
            return std::ptr::null_mut();
        };
        a_cadena(nucleo::escribir::a_dxf_r12(&x.d))
    })
}

/// Libera una cadena de lc_to_json, lc_entity_json o lc_to_dxf.
#[no_mangle]
pub unsafe extern "C" fn lc_string_free(s: *mut c_char) {
    if !s.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: viene de CString::into_raw.
            drop(unsafe { CString::from_raw(s) });
        }));
    }
}

// ------------------------------------------------------------ teselado

/// Un teselado (las polilineas listas para pintar).
pub struct LcMesh {
    pub t: Teselado,
    textos: Vec<(CString, CString)>,
}

impl LcMesh {
    fn nuevo(t: Teselado) -> LcMesh {
        let textos = t
            .textos
            .iter()
            .map(|x| (c(&x.texto), c(&x.estilo)))
            .collect();
        LcMesh { t, textos }
    }
}

#[repr(C)]
pub struct LcTessOptions {
    /// Tolerancia de la cuerda en unidades del plano; 0 = automatica.
    pub tolerance: f64,
    /// Nombre de la presentacion; NULL = el espacio modelo.
    pub layout: *const c_char,
    pub include_hidden_layers: u8,
    pub hatch_patterns: u8,
    /// 1: trocear rectas y curvas con su tipo de linea (a rayas).
    pub linetypes: u8,
    /// LC_TESS_NO_WIREFRAME_3D | LC_TESS_NO_JOIN.
    pub flags: u8,
    /// Tope de puntos (0 = 50 millones).
    pub max_points: u32,
}

/// No dibujar en alambre los solidos, superficies y MESH.
pub const LC_TESS_NO_WIREFRAME_3D: u8 = 1;
/// No unir en una polilinea los trazos seguidos que se tocan.
pub const LC_TESS_NO_JOIN: u8 = 2;

pub const LC_CLASS_LINE: u8 = 0;
pub const LC_CLASS_CURVE: u8 = 1;
pub const LC_CLASS_FILL: u8 = 2;
pub const LC_CLASS_HATCH: u8 = 3;
pub const LC_CLASS_POINT: u8 = 4;
/// Bit en LcPolyline.color: el color 7 (blanco o negro segun el fondo).
pub const LC_COLOR_7: u32 = nucleo::teselar::COLOR_7;

#[repr(C)]
pub struct LcPolyline {
    pub layer: u32,
    /// `0xRRGGBB` o LC_COLOR_7.
    pub color: u32,
    pub lineweight: i16,
    pub class: u8,
    pub closed: u8,
    pub filled: u8,
    pub _reserved: [u8; 3],
    /// Los rellenos de un mismo HATCH comparten grupo (par-impar entre ellos).
    pub group: u32,
    pub point_count: u32,
    /// x0, y0, x1, y1... (point_count pares).
    pub points: *const f64,
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
}

#[repr(C)]
pub struct LcText {
    pub layer: u32,
    pub color: u32,
    pub text: *const c_char,
    pub style: *const c_char,
    pub pos: [f64; 2],
    pub height: f64,
    pub rotation: f64,
    pub width_factor: f64,
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
}

fn clase_c(c: Clase) -> u8 {
    match c {
        Clase::Linea => LC_CLASS_LINE,
        Clase::Arco => LC_CLASS_CURVE,
        Clase::Relleno => LC_CLASS_FILL,
        Clase::Trama => LC_CLASS_HATCH,
        Clase::Punto => LC_CLASS_POINT,
    }
}

/// Trocea el plano (opciones NULL = las de por defecto). NULL si falla.
#[no_mangle]
pub unsafe extern "C" fn lc_tessellate(
    p: *const LcDrawing,
    opts: *const LcTessOptions,
    err: *mut LcError,
) -> *mut LcMesh {
    proteger(err, std::ptr::null_mut(), || {
        let Some(x) = (unsafe { plano(p) }) else {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "plano NULL");
            return std::ptr::null_mut();
        };
        let mut o = OpcionesTeselado::default();
        if !opts.is_null() {
            // SAFETY: un LcTessOptions valido.
            let op = unsafe { &*opts };
            if op.tolerance.is_finite() && op.tolerance > 0.0 {
                o.tolerancia = op.tolerance;
            }
            if !op.layout.is_null() {
                o.presentacion = Some(
                    unsafe { CStr::from_ptr(op.layout) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
            o.capas_ocultas = op.include_hidden_layers != 0;
            o.rayar_patrones = op.hatch_patterns != 0;
            o.tipos_de_linea = op.linetypes != 0;
            o.alambre_3d = op.flags & LC_TESS_NO_WIREFRAME_3D == 0;
            o.unir_trazos = op.flags & LC_TESS_NO_JOIN == 0;
            if op.max_points > 0 {
                o.max_puntos = op.max_points as usize;
            }
        }
        limpiar_error(err);
        Box::into_raw(Box::new(LcMesh::nuevo(nucleo::teselar::teselar(&x.d, &o))))
    })
}

/// Una version mas ligera del teselado (nivel de detalle): polilineas
/// simplificadas a `tolerance` y fuera lo menor que ella.
#[no_mangle]
pub unsafe extern "C" fn lc_mesh_simplified(m: *const LcMesh, tolerance: f64) -> *mut LcMesh {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(x) = (unsafe { malla(m) }) else {
            return std::ptr::null_mut();
        };
        Box::into_raw(Box::new(LcMesh::nuevo(x.t.simplificado(tolerance))))
    })
}

unsafe fn malla<'a>(m: *const LcMesh) -> Option<&'a LcMesh> {
    if m.is_null() {
        None
    } else {
        Some(unsafe { &*m })
    }
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_free(m: *mut LcMesh) {
    if !m.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(m) })));
    }
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_polyline_count(m: *const LcMesh) -> usize {
    unsafe { malla(m) }.map_or(0, |x| x.t.trazos.len())
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_point_count(m: *const LcMesh) -> usize {
    unsafe { malla(m) }.map_or(0, |x| x.t.puntos())
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_tolerance(m: *const LcMesh) -> f64 {
    unsafe { malla(m) }.map_or(0.0, |x| x.t.tolerancia)
}

/// La caja de todo lo troceado. 1 si hay algo.
#[no_mangle]
pub unsafe extern "C" fn lc_mesh_bounds(m: *const LcMesh, min: *mut f64, max: *mut f64) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(c) = unsafe { malla(m) }.and_then(|x| x.t.caja) else {
            return 0;
        };
        if min.is_null() || max.is_null() {
            return 0;
        }
        unsafe {
            min.write(c.min[0]);
            min.add(1).write(c.min[1]);
            max.write(c.max[0]);
            max.add(1).write(c.max[1]);
        }
        1
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_polyline_get(
    m: *const LcMesh,
    i: usize,
    out: *mut LcPolyline,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { malla(m) }) else {
            return 0;
        };
        let Some(t) = x.t.trazos.get(i) else {
            return 0;
        };
        if out.is_null() {
            return 0;
        }
        let (e, puntos) = (x.t.estilo_de(t), x.t.puntos_de(t));
        let v = LcPolyline {
            layer: e.capa,
            color: e.color,
            lineweight: e.grosor,
            class: clase_c(t.clase),
            closed: t.cerrado as u8,
            filled: e.relleno as u8,
            _reserved: [0; 3],
            group: t.grupo,
            point_count: puntos.len() as u32,
            points: puntos.as_ptr() as *const f64,
            bbox_min: t.caja.min,
            bbox_max: t.caja.max,
        };
        unsafe { out.write(v) };
        1
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_text_count(m: *const LcMesh) -> usize {
    unsafe { malla(m) }.map_or(0, |x| x.t.textos.len())
}

#[no_mangle]
pub unsafe extern "C" fn lc_mesh_text_get(m: *const LcMesh, i: usize, out: *mut LcText) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { malla(m) }) else {
            return 0;
        };
        let (Some(t), Some(s), false) = (x.t.textos.get(i), x.textos.get(i), out.is_null()) else {
            return 0;
        };
        let v = LcText {
            layer: t.capa,
            color: t.color,
            text: s.0.as_ptr(),
            style: s.1.as_ptr(),
            pos: t.pos,
            height: t.alto,
            rotation: t.giro,
            width_factor: t.factor_ancho,
            bbox_min: t.caja.min,
            bbox_max: t.caja.max,
        };
        unsafe { out.write(v) };
        1
    })
}

/// Lo que se pinta en una vista: escribe en `out` (hasta `cap`) los
/// indices de las polilineas que tocan la vista y no son mas pequenas que
/// lo que pide el nivel de detalle (`moving` = 1 mientras se arrastra;
/// `level` 0-3, como CalidadDelPlano de Android). Devuelve cuantas hay (aunque
/// no quepan).
#[no_mangle]
pub unsafe extern "C" fn lc_mesh_visible(
    m: *const LcMesh,
    view_min: *const f64,
    view_max: *const f64,
    px_per_unit: f64,
    moving: i32,
    level: i32,
    out: *mut u32,
    cap: usize,
) -> usize {
    proteger(std::ptr::null_mut(), 0, || {
        let Some(x) = (unsafe { malla(m) }) else {
            return 0;
        };
        if view_min.is_null() || view_max.is_null() {
            return 0;
        }
        let vista = unsafe {
            nucleo::Caja {
                min: [*view_min, *view_min.add(1)],
                max: [*view_max, *view_max.add(1)],
            }
        };
        let det = Detalle::de(moving != 0, level.max(0) as usize);
        let mut n = 0usize;
        for (i, t) in x.t.trazos.iter().enumerate() {
            if !nucleo::teselar::visible(t, &vista, px_per_unit, &det) {
                continue;
            }
            if n < cap && !out.is_null() {
                unsafe { out.add(n).write(i as u32) };
            }
            n += 1;
        }
        n
    })
}

/// El teselado empaquetado en un bufer (lo que usa el puente de Android):
/// ver `empaquetar`. Liberar con lc_buffer_free(ptr, len).
#[no_mangle]
pub unsafe extern "C" fn lc_mesh_pack(m: *const LcMesh, len: *mut usize) -> *mut u8 {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        let Some(x) = (unsafe { malla(m) }) else {
            return std::ptr::null_mut();
        };
        let v = empaquetar(&x.t).into_boxed_slice();
        if !len.is_null() {
            unsafe { len.write(v.len()) };
        }
        Box::into_raw(v) as *mut u8
    })
}

#[no_mangle]
pub unsafe extern "C" fn lc_buffer_free(p: *mut u8, len: usize) {
    if !p.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: viene de lc_mesh_pack con ese largo.
            drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, len)) });
        }));
    }
}

/// **El teselado empaquetado** (little-endian), para pasarlo de una vez a
/// Kotlin/Java o JavaScript:
///
/// ```text
/// "LCM1"  u32 trazos  f64 origen_x  f64 origen_y  f64 tolerancia
/// por trazo: u32 capa  u32 color  i16 grosor  u8 clase  u8 flags (1 cerrado, 2 relleno)
///            u32 grupo  u32 puntos  y (x, y) en f32 restados al origen
/// ```
///
/// Con el origen restado los f32 conservan la precision aunque el plano
/// este en coordenadas UTM.
pub fn empaquetar(t: &Teselado) -> Vec<u8> {
    let origen = t.caja.map_or([0.0, 0.0], |c| c.min);
    let mut v = Vec::with_capacity(32 + t.trazos.len() * 20 + t.puntos() * 8);
    v.extend_from_slice(b"LCM1");
    v.extend_from_slice(&(t.trazos.len() as u32).to_le_bytes());
    v.extend_from_slice(&origen[0].to_le_bytes());
    v.extend_from_slice(&origen[1].to_le_bytes());
    v.extend_from_slice(&t.tolerancia.to_le_bytes());
    for (x, e, puntos) in t.recorrer() {
        v.extend_from_slice(&e.capa.to_le_bytes());
        v.extend_from_slice(&e.color.to_le_bytes());
        v.extend_from_slice(&e.grosor.to_le_bytes());
        v.push(clase_c(x.clase));
        v.push(x.cerrado as u8 | (e.relleno as u8) << 1);
        v.extend_from_slice(&x.grupo.to_le_bytes());
        v.extend_from_slice(&(puntos.len() as u32).to_le_bytes());
        for p in puntos {
            v.extend_from_slice(&((p[0] - origen[0]) as f32).to_le_bytes());
            v.extend_from_slice(&((p[1] - origen[1]) as f32).to_le_bytes());
        }
    }
    v
}

// ---------------------------------------------------------------- Wasm

/// Memoria del modulo para copiar el fichero desde JavaScript.
#[cfg(target_family = "wasm")]
#[no_mangle]
pub extern "C" fn lc_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len].into_boxed_slice();
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[cfg(target_family = "wasm")]
#[no_mangle]
pub unsafe extern "C" fn lc_dealloc(p: *mut u8, len: usize) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, len)) });
    }
}

// ----------------------------------------------------------------- ABI

pub const LC_STRUCT_ERROR: i32 = 0;
pub const LC_STRUCT_INFO: i32 = 1;
pub const LC_STRUCT_LAYER: i32 = 2;
pub const LC_STRUCT_LINETYPE: i32 = 3;
pub const LC_STRUCT_STYLE: i32 = 4;
pub const LC_STRUCT_BLOCK: i32 = 5;
pub const LC_STRUCT_LAYOUT: i32 = 6;
pub const LC_STRUCT_ENTITY: i32 = 7;
pub const LC_STRUCT_TESS_OPTIONS: i32 = 8;
pub const LC_STRUCT_POLYLINE: i32 = 9;
pub const LC_STRUCT_TEXT: i32 = 10;
pub const LC_STRUCT_MODEL3D_OPTIONS: i32 = 11;
pub const LC_STRUCT_MODEL3D_INFO: i32 = 12;
pub const LC_STRUCT_MESH3D: i32 = 13;
pub const LC_STRUCT_PLACED3D: i32 = 14;

/// `sizeof` de cada estructura del lado de Rust (LC_STRUCT_*); 0 si no existe.
#[no_mangle]
pub extern "C" fn lc_struct_size(kind: i32) -> usize {
    use std::mem::size_of;
    match kind {
        LC_STRUCT_ERROR => size_of::<LcError>(),
        LC_STRUCT_INFO => size_of::<LcInfo>(),
        LC_STRUCT_LAYER => size_of::<LcLayer>(),
        LC_STRUCT_LINETYPE => size_of::<LcLinetype>(),
        LC_STRUCT_STYLE => size_of::<LcTextStyle>(),
        LC_STRUCT_BLOCK => size_of::<LcBlock>(),
        LC_STRUCT_LAYOUT => size_of::<LcLayout>(),
        LC_STRUCT_ENTITY => size_of::<LcEntity>(),
        LC_STRUCT_TESS_OPTIONS => size_of::<LcTessOptions>(),
        LC_STRUCT_POLYLINE => size_of::<LcPolyline>(),
        LC_STRUCT_TEXT => size_of::<LcText>(),
        LC_STRUCT_MODEL3D_OPTIONS => size_of::<LcModel3dOptions>(),
        LC_STRUCT_MODEL3D_INFO => size_of::<LcModel3dInfo>(),
        LC_STRUCT_MESH3D => size_of::<LcMesh3d>(),
        LC_STRUCT_PLACED3D => size_of::<LcPlaced3d>(),
        _ => 0,
    }
}
