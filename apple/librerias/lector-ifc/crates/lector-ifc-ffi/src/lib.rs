//! **API en C de lector-ifc** (y, con la feature `jni`, el puente para
//! Android; compilada para `wasm32-unknown-unknown`, el modulo web).
//!
//! El contrato esta en `include/lector_ifc.h` (escrito a mano; la prueba
//! `prueba_c` compila un programa en C contra el y la `staticlib`, y compara
//! los `sizeof` de cada estructura con [`lifc_struct_size`]).
//!
//! Reglas de la frontera:
//! - Un modelo abierto es un puntero opaco (`LifcModel*`) que se libera con
//!   [`lifc_free`]. Es de solo lectura: se puede leer desde varios hilos.
//! - La geometria se pide elemento a elemento: [`lifc_geometry_start`],
//!   [`lifc_geometry_next`] hasta que devuelve 0, [`lifc_geometry_free`].
//!   Con la feature `hilos` se triangula en otro hilo mientras se pinta.
//! - Las cadenas de `LifcElement` y los punteros de las mallas valen hasta la
//!   siguiente llamada a `lifc_geometry_next` (las cadenas) o hasta
//!   `lifc_geometry_free` (las mallas). Las de `*_json` se liberan con
//!   [`lifc_string_free`].
//! - Ningun panico cruza la frontera (`catch_unwind`).
//!
//! `unsafe`: solo aqui, para leer los punteros que llegan de C (su validez la
//! promete quien llama: cada funcion lo dice en «Safety») y para devolver
//! cadenas con `CString::into_raw/from_raw`.

#![deny(unsafe_op_in_unsafe_fn)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
#[cfg(any(test, not(target_family = "wasm")))]
use std::ffi::CStr;
use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::Arc;

use nucleo::{GeometriaElemento, Malla, Modelo, Opciones, Resumen};

#[cfg(feature = "jni")]
mod jni_android;

pub const LIFC_OK: i32 = 0;
pub const LIFC_ERR_FORMAT: i32 = 1;
pub const LIFC_ERR_TRUNCATED: i32 = 2;
pub const LIFC_ERR_SYNTAX: i32 = 3;
pub const LIFC_ERR_LIMIT: i32 = 4;
pub const LIFC_ERR_ZIP: i32 = 5;
pub const LIFC_ERR_IO: i32 = 6;
pub const LIFC_ERR_INVALID_ARGUMENT: i32 = 7;
pub const LIFC_ERR_PANIC: i32 = 8;

/// Error de apertura: codigo `LIFC_ERR_*` y mensaje (en espanol) truncado a
/// 255 bytes UTF-8, terminado en NUL.
#[repr(C)]
pub struct LifcError {
    pub code: i32,
    pub message: [c_char; 256],
}

/// Como triangular (ver [`lifc_options_default`]).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LifcOptions {
    pub subtract_openings: u8,
    pub include_openings: u8,
    pub include_spaces: u8,
    pub _reserved: u8,
    pub circle_segments: u32,
    /// 0 = los de la maquina.
    pub threads: u32,
    pub max_triangles_csg: u32,
}

/// Una malla colocada.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LifcInstance {
    /// El mismo id en todas las instancias de una forma compartida.
    pub mesh_id: u32,
    pub shared: u32,
    pub color: [f32; 4],
    /// De la malla al mundo (metros), por columnas.
    pub matrix: [f64; 16],
    pub positions: *const f32,
    pub normals: *const f32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub indices: *const u32,
}

/// Un elemento con su geometria.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LifcElement {
    pub id: u32,
    /// Id del `IfcBuildingStorey`, 0 si no esta en ninguna planta.
    pub storey: u32,
    pub triangles: u32,
    pub instance_count: u32,
    pub type_name: *const c_char,
    pub global_id: *const c_char,
    pub name: *const c_char,
    pub instances: *const LifcInstance,
    pub bbox: [f64; 6],
    pub has_bbox: u32,
    pub _reserved: u32,
}

/// Un modelo abierto.
pub struct LifcModel {
    modelo: Arc<Modelo<'static>>,
}

/// Una geometria en curso.
pub struct LifcGeometry {
    fuente: Fuente,
    tipo: CString,
    gid: CString,
    nombre: CString,
    instancias: Vec<LifcInstance>,
    /// Las mallas entregadas, vivas hasta liberar la geometria.
    mallas: HashMap<u32, Arc<Malla>>,
    enviadas: HashSet<u32>,
    paquete: Vec<u8>,
    resumen: Resumen,
}

enum Fuente {
    #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
    Hilo {
        rx: Option<std::sync::mpsc::Receiver<GeometriaElemento>>,
        hilo: Option<std::thread::JoinHandle<()>>,
        parar: Arc<std::sync::atomic::AtomicBool>,
        resumen: Arc<std::sync::Mutex<Option<Resumen>>>,
    },
    #[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
    Secuencial {
        modelo: Arc<Modelo<'static>>,
        trabajo: nucleo::Trabajo,
        k: usize,
    },
}

impl Drop for LifcGeometry {
    fn drop(&mut self) {
        #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
        #[allow(irrefutable_let_patterns)]
        if let Fuente::Hilo {
            rx, hilo, parar, ..
        } = &mut self.fuente
        {
            parar.store(true, std::sync::atomic::Ordering::Relaxed);
            drop(rx.take());
            if let Some(h) = hilo.take() {
                let _ = h.join();
            }
        }
    }
}

thread_local! {
    static ULTIMO_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn codigo(e: &nucleo::Error) -> i32 {
    match e {
        nucleo::Error::FormatoDesconocido => LIFC_ERR_FORMAT,
        nucleo::Error::Truncado(_) => LIFC_ERR_TRUNCATED,
        nucleo::Error::Sintaxis { .. } => LIFC_ERR_SYNTAX,
        nucleo::Error::Limite(_) => LIFC_ERR_LIMIT,
        nucleo::Error::Zip(_) => LIFC_ERR_ZIP,
    }
}

/// Anota el error en el hilo y, si hay, en `err`.
///
/// # Safety
/// `err` es NULL o apunta a un `LifcError` escribible.
unsafe fn anotar(err: *mut LifcError, code: i32, mensaje: &str) {
    let limpio = mensaje.replace('\0', " ");
    ULTIMO_ERROR.with(|u| *u.borrow_mut() = CString::new(limpio.clone()).unwrap_or_default());
    // SAFETY: lo promete quien llama.
    if let Some(e) = unsafe { err.as_mut() } {
        e.code = code;
        e.message = [0; 256];
        let mut n = limpio.len().min(255);
        while !limpio.is_char_boundary(n) {
            n -= 1;
        }
        for (d, s) in e.message.iter_mut().zip(limpio.as_bytes()[..n].iter()) {
            *d = *s as c_char;
        }
    }
}

fn guarda<T>(defecto: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(defecto)
}

fn a_c(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap_or_default()
}

fn json_c(v: &serde_json::Value) -> *mut c_char {
    match serde_json::to_string(v) {
        Ok(s) => CString::new(s)
            .map(CString::into_raw)
            .unwrap_or(ptr::null_mut()),
        Err(_) => ptr::null_mut(),
    }
}

// ─────────────────────────── abrir / cerrar ───────────────────────────

/// La version de la libreria. Cadena estatica.
#[unsafe(no_mangle)]
pub extern "C" fn lifc_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

/// El mensaje del ultimo error de este hilo (vacio si no hubo).
#[unsafe(no_mangle)]
pub extern "C" fn lifc_error_message() -> *const c_char {
    guarda(ptr::null(), || ULTIMO_ERROR.with(|u| u.borrow().as_ptr()))
}

pub(crate) fn abrir_vec(datos: Vec<u8>) -> Result<LifcModel, (i32, String)> {
    match catch_unwind(AssertUnwindSafe(|| Modelo::abrir_propio(datos))) {
        Ok(Ok(m)) => Ok(LifcModel {
            modelo: Arc::new(m),
        }),
        Ok(Err(e)) => Err((codigo(&e), e.to_string())),
        Err(_) => Err((LIFC_ERR_PANIC, "Error interno del lector".into())),
    }
}

fn abrir(datos: Vec<u8>, err: *mut LifcError) -> *mut LifcModel {
    match abrir_vec(datos) {
        Ok(m) => {
            // SAFETY: `err` lo valido quien llamo a lifc_open_*.
            unsafe { anotar(err, LIFC_OK, "") };
            Box::into_raw(Box::new(m))
        }
        Err((c, m)) => {
            // SAFETY: idem.
            unsafe { anotar(err, c, &m) };
            ptr::null_mut()
        }
    }
}

/// Abre un IFC (o `.ifczip`) desde memoria. Los bytes se copian: se pueden
/// liberar al volver. NULL si falla (detalle en `err` y `lifc_error_message`).
///
/// # Safety
/// `data` apunta a `len` bytes legibles (o es NULL con `len == 0`); `err` es
/// NULL o un `LifcError` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_open_bytes(
    data: *const u8,
    len: usize,
    err: *mut LifcError,
) -> *mut LifcModel {
    if data.is_null() && len != 0 {
        // SAFETY: contrato de `err`.
        unsafe { anotar(err, LIFC_ERR_INVALID_ARGUMENT, "data es NULL") };
        return ptr::null_mut();
    }
    let bytes = if len == 0 {
        Vec::new()
    } else {
        // SAFETY: `data` tiene `len` bytes (contrato).
        unsafe { std::slice::from_raw_parts(data, len) }.to_vec()
    };
    abrir(bytes, err)
}

/// # Safety
/// `s` es NULL o una cadena C terminada en NUL.
#[cfg(not(target_family = "wasm"))]
unsafe fn cadena<'a>(s: *const c_char) -> Option<&'a str> {
    if s.is_null() {
        return None;
    }
    // SAFETY: lo promete quien llama.
    unsafe { CStr::from_ptr(s) }.to_str().ok()
}

/// Abre un IFC desde un archivo (ruta UTF-8). No existe en Wasm.
///
/// # Safety
/// `path` es una cadena C; `err` es NULL o un `LifcError` escribible.
#[cfg(not(target_family = "wasm"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_open_path(
    path: *const c_char,
    err: *mut LifcError,
) -> *mut LifcModel {
    // SAFETY: contrato de `path`.
    let Some(ruta) = (unsafe { cadena(path) }) else {
        // SAFETY: contrato de `err`.
        unsafe { anotar(err, LIFC_ERR_INVALID_ARGUMENT, "ruta NULL o no UTF-8") };
        return ptr::null_mut();
    };
    match std::fs::read(ruta) {
        Ok(b) => abrir(b, err),
        Err(e) => {
            // SAFETY: contrato de `err`.
            unsafe { anotar(err, LIFC_ERR_IO, &format!("No se puede leer {ruta}: {e}")) };
            ptr::null_mut()
        }
    }
}

/// Libera un modelo. NULL no hace nada. Una geometria en curso sigue valida.
///
/// # Safety
/// `m` es NULL o vino de `lifc_open_*` y no se libero antes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_free(m: *mut LifcModel) {
    if !m.is_null() {
        // SAFETY: vino de Box::into_raw (contrato).
        guarda((), || drop(unsafe { Box::from_raw(m) }));
    }
}

/// # Safety
/// `m` es NULL o un modelo vivo.
unsafe fn modelo<'a>(m: *const LifcModel) -> Option<&'a LifcModel> {
    // SAFETY: lo promete quien llama.
    unsafe { m.as_ref() }
}

/// Libera una cadena de las funciones `*_json`. NULL no hace nada.
///
/// # Safety
/// `s` es NULL o vino de una funcion `*_json` y no se libero antes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: vino de CString::into_raw (contrato).
        guarda((), || drop(unsafe { CString::from_raw(s) }));
    }
}

// ─────────────────────────── JSON ───────────────────────────

pub(crate) fn info(m: &Modelo<'_>) -> serde_json::Value {
    let (rotas, _) = m.entidades_rotas();
    let tipos = m.conteo_por_tipo();
    let productos: Vec<(&str, usize)> = tipos
        .iter()
        .copied()
        .filter(|(t, _)| nucleo::esquema::es_producto(t))
        .collect();
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "esquema": m.esquema().nombre(),
        "cabecera": m.cabecera(),
        "unidades": m.unidades(),
        "entidades": m.num_entidades(),
        "entidades_rotas": rotas,
        "productos": productos,
        "tipos": tipos,
    })
}

pub(crate) fn espacial(m: &Modelo<'_>) -> serde_json::Value {
    let e = m.estructura();
    serde_json::json!({"raices": e.raices, "plantas": e.plantas})
}

pub(crate) fn elemento(m: &Modelo<'_>, id: u32) -> serde_json::Value {
    let Some(tipo) = m.tipo_de(id) else {
        return serde_json::Value::Null;
    };
    let tipo_objeto = m
        .tipo_del_objeto(id)
        .map(|t| serde_json::json!({"id": t, "tipo": m.tipo_de(t), "nombre": m.nombre(t)}));
    serde_json::json!({
        "id": id,
        "tipo": tipo,
        "global_id": m.global_id(id),
        "nombre": m.nombre(id),
        "descripcion": m.texto(id, 3),
        "planta": m.planta_de(id),
        "tipo_objeto": tipo_objeto,
        "material": m.material(id),
        "propiedades": m.propiedades(id),
    })
}

/// Cabecera, esquema, unidades y cuantas entidades hay de cada tipo, en JSON.
///
/// # Safety
/// `m` es NULL o un modelo vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_info_json(m: *const LifcModel) -> *mut c_char {
    // SAFETY: contrato.
    let Some(m) = (unsafe { modelo(m) }) else {
        return ptr::null_mut();
    };
    guarda(ptr::null_mut(), || json_c(&info(&m.modelo)))
}

/// La estructura espacial (arbol y plantas) en JSON.
///
/// # Safety
/// `m` es NULL o un modelo vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_spatial_json(m: *const LifcModel) -> *mut c_char {
    // SAFETY: contrato.
    let Some(m) = (unsafe { modelo(m) }) else {
        return ptr::null_mut();
    };
    guarda(ptr::null_mut(), || json_c(&espacial(&m.modelo)))
}

/// Un elemento: nombre, planta, tipo, material y propiedades, en JSON
/// (`null` si no existe).
///
/// # Safety
/// `m` es NULL o un modelo vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_element_json(m: *const LifcModel, id: u32) -> *mut c_char {
    // SAFETY: contrato.
    let Some(m) = (unsafe { modelo(m) }) else {
        return ptr::null_mut();
    };
    guarda(ptr::null_mut(), || json_c(&elemento(&m.modelo, id)))
}

// ─────────────────────────── geometria ───────────────────────────

/// Rellena las opciones por defecto (restar huecos, espacios incluidos,
/// 24 segmentos por circulo, todos los hilos).
///
/// # Safety
/// `o` es NULL o un `LifcOptions` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_options_default(o: *mut LifcOptions) {
    // SAFETY: contrato.
    if let Some(o) = unsafe { o.as_mut() } {
        *o = opciones_c(&Opciones::default());
    }
}

fn opciones_c(op: &Opciones) -> LifcOptions {
    LifcOptions {
        subtract_openings: u8::from(op.restar_huecos),
        include_openings: u8::from(op.incluir_huecos),
        include_spaces: u8::from(op.incluir_espacios),
        _reserved: 0,
        circle_segments: op.segmentos_circulo,
        threads: op.hilos as u32,
        max_triangles_csg: op.max_triangulos_csg.min(u32::MAX as usize) as u32,
    }
}

pub(crate) fn opciones(o: Option<&LifcOptions>) -> Opciones {
    let mut op = Opciones::default();
    if let Some(o) = o {
        op.restar_huecos = o.subtract_openings != 0;
        op.incluir_huecos = o.include_openings != 0;
        op.incluir_espacios = o.include_spaces != 0;
        if o.circle_segments > 0 {
            op.segmentos_circulo = o.circle_segments.clamp(3, 256);
        }
        op.hilos = o.threads as usize;
        if o.max_triangles_csg > 0 {
            op.max_triangulos_csg = o.max_triangles_csg as usize;
        }
    }
    op
}

pub(crate) fn empezar(m: &Arc<Modelo<'static>>, op: Opciones) -> LifcGeometry {
    #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
    let fuente = {
        let (tx, rx) = std::sync::mpsc::sync_channel::<GeometriaElemento>(64);
        let parar = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let resumen = Arc::new(std::sync::Mutex::new(None));
        let (m2, p2, r2) = (m.clone(), parar.clone(), resumen.clone());
        let hilo = std::thread::Builder::new()
            .name("lector-ifc".into())
            .spawn(move || {
                let r = catch_unwind(AssertUnwindSafe(|| {
                    m2.geometria_hasta(&op, |g| {
                        !p2.load(std::sync::atomic::Ordering::Relaxed) && tx.send(g).is_ok()
                    })
                }));
                if let (Ok(r), Ok(mut x)) = (r, r2.lock()) {
                    *x = Some(r);
                }
            })
            .ok();
        Fuente::Hilo {
            rx: Some(rx),
            hilo,
            parar,
            resumen,
        }
    };
    #[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
    let fuente = Fuente::Secuencial {
        modelo: m.clone(),
        trabajo: m.preparar_geometria(&op),
        k: 0,
    };
    LifcGeometry {
        fuente,
        tipo: CString::default(),
        gid: CString::default(),
        nombre: CString::default(),
        instancias: Vec::new(),
        mallas: HashMap::new(),
        enviadas: HashSet::new(),
        paquete: Vec::new(),
        resumen: Resumen::default(),
    }
}

impl LifcGeometry {
    /// El siguiente elemento (bloquea hasta que este).
    pub(crate) fn siguiente(&mut self) -> Option<GeometriaElemento> {
        let g = match &mut self.fuente {
            #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
            Fuente::Hilo { rx, resumen, .. } => match rx.as_ref().and_then(|r| r.recv().ok()) {
                Some(g) => Some(g),
                None => {
                    // El del hilo cuenta lo mismo y trae ademas los avisos.
                    if let Ok(mut r) = resumen.lock()
                        && let Some(r) = r.take()
                    {
                        self.resumen = r;
                    }
                    None
                }
            },
            #[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
            Fuente::Secuencial { modelo, trabajo, k } => loop {
                if *k >= trabajo.len() {
                    let a = trabajo.avisos();
                    self.resumen.sin_soporte = a.sin_soporte;
                    self.resumen.avisos = a.avisos;
                    self.resumen.huecos_restados = a.huecos_restados;
                    self.resumen.huecos_sin_restar = a.huecos_sin_restar;
                    self.resumen.triangulos_repetidos = a.triangulos_repetidos;
                    self.resumen.lados_cosidos = a.lados_cosidos;
                    break None;
                }
                let r = trabajo.procesar(modelo, *k);
                *k += 1;
                if r.is_some() {
                    break r;
                }
            },
        }?;
        let r = &mut self.resumen;
        r.elementos += 1;
        if !g.instancias.is_empty() {
            r.con_geometria += 1;
        }
        r.triangulos += g.triangulos;
        r.instancias += g.instancias.len();
        for i in &g.instancias {
            if let std::collections::hash_map::Entry::Vacant(v) = self.mallas.entry(i.malla_id) {
                r.mallas += 1;
                if i.compartida {
                    r.mallas_compartidas += 1;
                }
                v.insert(i.malla.clone());
            }
        }
        Some(g)
    }

    fn llenar(&mut self, g: &GeometriaElemento, out: &mut LifcElement) {
        self.tipo = a_c(&g.tipo);
        self.gid = a_c(&g.global_id);
        self.nombre = a_c(&g.nombre);
        self.instancias = g
            .instancias
            .iter()
            .map(|i| LifcInstance {
                mesh_id: i.malla_id,
                shared: u32::from(i.compartida),
                color: i.color,
                matrix: i.matriz,
                positions: i.malla.posiciones.as_ptr(),
                normals: i.malla.normales.as_ptr(),
                vertex_count: (i.malla.posiciones.len() / 3) as u32,
                index_count: i.malla.indices.len() as u32,
                indices: i.malla.indices.as_ptr(),
            })
            .collect();
        *out = LifcElement {
            id: g.id,
            storey: g.planta.unwrap_or(0),
            triangles: g.triangulos.min(u32::MAX as usize) as u32,
            instance_count: self.instancias.len() as u32,
            type_name: self.tipo.as_ptr(),
            global_id: self.gid.as_ptr(),
            name: self.nombre.as_ptr(),
            instances: self.instancias.as_ptr(),
            bbox: g.caja.unwrap_or([0.0; 6]),
            has_bbox: u32::from(g.caja.is_some()),
            _reserved: 0,
        };
    }

    /// El elemento empaquetado en binario (ver la cabecera C): las mallas van
    /// solo la primera vez que aparecen.
    pub(crate) fn empaquetar(&mut self, g: &GeometriaElemento) -> &[u8] {
        let p = &mut self.paquete;
        p.clear();
        let u32_ = |p: &mut Vec<u8>, v: u32| p.extend_from_slice(&v.to_le_bytes());
        let texto = |p: &mut Vec<u8>, s: &str| {
            let b = s.as_bytes();
            p.extend_from_slice(&(b.len() as u32).to_le_bytes());
            p.extend_from_slice(b);
        };
        p.extend_from_slice(b"LIFC");
        u32_(p, g.id);
        u32_(p, g.planta.unwrap_or(0));
        u32_(p, g.triangulos.min(u32::MAX as usize) as u32);
        u32_(p, g.instancias.len() as u32);
        u32_(p, u32::from(g.caja.is_some()));
        for c in g.caja.unwrap_or([0.0; 6]) {
            p.extend_from_slice(&c.to_le_bytes());
        }
        texto(p, &g.tipo);
        texto(p, &g.global_id);
        texto(p, &g.nombre);
        for i in &g.instancias {
            let nueva = self.enviadas.insert(i.malla_id);
            u32_(p, i.malla_id);
            u32_(p, u32::from(i.compartida) | (u32::from(nueva) << 1));
            for c in i.color {
                p.extend_from_slice(&c.to_le_bytes());
            }
            for x in i.matriz {
                p.extend_from_slice(&x.to_le_bytes());
            }
            if nueva {
                let m = &i.malla;
                u32_(p, (m.posiciones.len() / 3) as u32);
                u32_(p, m.indices.len() as u32);
                for x in m.posiciones.iter().chain(&m.normales) {
                    p.extend_from_slice(&x.to_le_bytes());
                }
                for x in &m.indices {
                    p.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        &self.paquete
    }
}

/// Empieza a triangular. `options` puede ser NULL (por defecto). El modelo
/// se puede liberar antes que la geometria.
///
/// # Safety
/// `m` es NULL o un modelo vivo; `options` es NULL o un `LifcOptions` legible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_geometry_start(
    m: *const LifcModel,
    options: *const LifcOptions,
) -> *mut LifcGeometry {
    // SAFETY: contrato.
    let Some(m) = (unsafe { modelo(m) }) else {
        return ptr::null_mut();
    };
    // SAFETY: contrato.
    let op = opciones(unsafe { options.as_ref() });
    guarda(ptr::null_mut(), || {
        Box::into_raw(Box::new(empezar(&m.modelo, op)))
    })
}

/// El siguiente elemento en `out`: 1 si hay, 0 si se acabo, -1 si fallo.
/// Lo que apunta `out` vale hasta la siguiente llamada (las mallas, hasta
/// `lifc_geometry_free`).
///
/// # Safety
/// `g` es una geometria viva; `out` un `LifcElement` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_geometry_next(g: *mut LifcGeometry, out: *mut LifcElement) -> i32 {
    // SAFETY: contrato.
    let (Some(g), Some(out)) = (unsafe { g.as_mut() }, unsafe { out.as_mut() }) else {
        return -1;
    };
    guarda(-1, || match g.siguiente() {
        Some(e) => {
            g.llenar(&e, out);
            1
        }
        None => 0,
    })
}

/// Como `lifc_geometry_next` pero empaquetado (para JNI y Wasm). Devuelve el
/// puntero a los bytes (validos hasta la siguiente llamada) y su largo en
/// `len`, o NULL al terminar.
///
/// # Safety
/// `g` es una geometria viva; `len` un `size_t` escribible.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_geometry_next_packed(
    g: *mut LifcGeometry,
    len: *mut usize,
) -> *const u8 {
    // SAFETY: contrato.
    let (Some(g), Some(len)) = (unsafe { g.as_mut() }, unsafe { len.as_mut() }) else {
        return ptr::null();
    };
    *len = 0;
    guarda(ptr::null(), || match g.siguiente() {
        Some(e) => {
            let p = g.empaquetar(&e);
            *len = p.len();
            p.as_ptr()
        }
        None => ptr::null(),
    })
}

/// Lo que paso (elementos, triangulos, tipos sin soporte…) en JSON. Completo
/// cuando `lifc_geometry_next` ya devolvio 0.
///
/// # Safety
/// `g` es NULL o una geometria viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_geometry_summary_json(g: *const LifcGeometry) -> *mut c_char {
    // SAFETY: contrato.
    let Some(g) = (unsafe { g.as_ref() }) else {
        return ptr::null_mut();
    };
    guarda(ptr::null_mut(), || {
        json_c(&serde_json::to_value(&g.resumen).unwrap_or_default())
    })
}

/// Libera la geometria (y sus mallas). Si sigue triangulando, se para.
///
/// # Safety
/// `g` es NULL o vino de `lifc_geometry_start` y no se libero antes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_geometry_free(g: *mut LifcGeometry) {
    if !g.is_null() {
        // SAFETY: vino de Box::into_raw (contrato).
        guarda((), || drop(unsafe { Box::from_raw(g) }));
    }
}

// ─────────────────────────── Wasm ───────────────────────────

/// Solo en Wasm: reserva `len` bytes para que JavaScript copie el archivo
/// antes de `lifc_open_bytes`. Se devuelve con `lifc_dealloc(ptr, len)`.
#[cfg(target_family = "wasm")]
#[unsafe(no_mangle)]
pub extern "C" fn lifc_alloc(len: usize) -> *mut u8 {
    guarda(ptr::null_mut(), || {
        let mut v = std::mem::ManuallyDrop::new(Vec::<u8>::with_capacity(len.max(1)));
        v.as_mut_ptr()
    })
}

/// Solo en Wasm: libera lo reservado con `lifc_alloc` (el mismo `len`).
///
/// # Safety
/// `p` vino de `lifc_alloc(len)` y no se libero antes.
#[cfg(target_family = "wasm")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lifc_dealloc(p: *mut u8, len: usize) {
    if !p.is_null() {
        // SAFETY: `p` es un Vec<u8> de capacidad `len.max(1)` (contrato).
        drop(unsafe { Vec::from_raw_parts(p, 0, len.max(1)) });
    }
}

// ─────────────────────────── ABI ───────────────────────────

/// `sizeof` de cada estructura del lado de Rust (`LIFC_STRUCT_*`), para que
/// los enlaces comprueben su declaracion. 0 si no se conoce.
#[unsafe(no_mangle)]
pub extern "C" fn lifc_struct_size(kind: i32) -> usize {
    use std::mem::size_of;
    match kind {
        0 => size_of::<LifcError>(),
        1 => size_of::<LifcOptions>(),
        2 => size_of::<LifcInstance>(),
        3 => size_of::<LifcElement>(),
        _ => 0,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const IFC: &str = "ISO-10303-21;HEADER;FILE_SCHEMA(('IFC4'));ENDSEC;DATA;
#1=IFCPROJECT('p',$,'Proyecto',$,$,$,$,$,#9);
#9=IFCUNITASSIGNMENT((#10));
#10=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#2=IFCBUILDINGSTOREY('s',$,'Planta 1',$,$,$,$,$,.ELEMENT.,3000.);
#3=IFCRELAGGREGATES('r',$,$,$,#1,(#2));
#4=IFCWALL('w',$,'Muro',$,$,#20,#30,$,$);
#5=IFCRELCONTAINEDINSPATIALSTRUCTURE('c',$,$,$,(#4),#2);
#20=IFCLOCALPLACEMENT($,#21);
#21=IFCAXIS2PLACEMENT3D(#22,$,$);
#22=IFCCARTESIANPOINT((0.,0.,0.));
#30=IFCPRODUCTDEFINITIONSHAPE($,$,(#31));
#31=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#32));
#32=IFCEXTRUDEDAREASOLID(#33,$,#35,2500.);
#33=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,4000.,200.);
#35=IFCDIRECTION((0.,0.,1.));
ENDSEC;END-ISO-10303-21;";

    #[test]
    fn abrir_triangular_y_empaquetar() {
        let mut err = LifcError {
            code: -1,
            message: [0; 256],
        };
        // SAFETY: punteros validos de esta prueba.
        let m = unsafe { lifc_open_bytes(IFC.as_ptr(), IFC.len(), &mut err) };
        assert!(!m.is_null());
        assert_eq!(err.code, LIFC_OK);
        // SAFETY: modelo vivo.
        let g = unsafe { lifc_geometry_start(m, ptr::null()) };
        // SAFETY: el modelo se puede liberar antes que la geometria.
        unsafe { lifc_free(m) };
        let mut len = 0usize;
        // SAFETY: geometria viva.
        let p = unsafe { lifc_geometry_next_packed(g, &mut len) };
        assert!(!p.is_null() && len > 64);
        // SAFETY: `p` tiene `len` bytes.
        let b = unsafe { std::slice::from_raw_parts(p, len) };
        assert_eq!(&b[..4], b"LIFC");
        assert_eq!(u32::from_le_bytes([b[4], b[5], b[6], b[7]]), 4);
        assert_eq!(u32::from_le_bytes([b[8], b[9], b[10], b[11]]), 2);
        // SAFETY: geometria viva.
        assert!(unsafe { lifc_geometry_next_packed(g, &mut len) }.is_null());
        // SAFETY: geometria viva.
        let s = unsafe { lifc_geometry_summary_json(g) };
        // SAFETY: cadena de la libreria.
        let txt = unsafe { CStr::from_ptr(s) }.to_str().unwrap().to_owned();
        assert!(txt.contains("\"triangulos\":12"), "{txt}");
        // SAFETY: liberar lo pedido.
        unsafe {
            lifc_string_free(s);
            lifc_geometry_free(g);
        }
    }

    #[test]
    fn errores_sin_panico() {
        let mut err = LifcError {
            code: 0,
            message: [0; 256],
        };
        // SAFETY: punteros validos.
        let m = unsafe { lifc_open_bytes(b"hola".as_ptr(), 4, &mut err) };
        assert!(m.is_null());
        assert_eq!(err.code, LIFC_ERR_FORMAT);
        // SAFETY: NULL vale en todas.
        unsafe {
            assert!(lifc_info_json(ptr::null()).is_null());
            assert!(lifc_geometry_start(ptr::null(), ptr::null()).is_null());
            assert_eq!(lifc_geometry_next(ptr::null_mut(), ptr::null_mut()), -1);
            lifc_free(ptr::null_mut());
            lifc_geometry_free(ptr::null_mut());
            lifc_string_free(ptr::null_mut());
        }
    }
}
