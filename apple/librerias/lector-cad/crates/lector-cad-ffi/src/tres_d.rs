//! La API en C del modelo 3D (`lc_model3d_*`): las mallas compartidas, las
//! partes ya colocadas en el mundo (cada repeticion de un bloque con su
//! matriz) y el bufer «LC3D» (ver `nucleo::tres_d::empaquetar`).

use std::ffi::CString;
use std::os::raw::c_char;

use crate::{
    limpiar_error, plano, poner_error, proteger, LcDrawing, LcError, LC_ERR_INVALID_ARGUMENT,
};
use nucleo::tres_d::{Modelo3d, Opciones3d};

/// Opciones del modelo 3D (todo a 0 = lo de por defecto).
#[repr(C)]
pub struct LcModel3dOptions {
    /// Nivel de detalle 0 (bajo) a 3 (maximo); -1 o fuera de rango = 2.
    pub level: i32,
    /// Niveles de suavizado de los MESH; -1 = los del plano.
    pub mesh_level: i32,
    /// Desvio de las cuerdas respecto al tamano de cada solido (0 = el del
    /// nivel).
    pub relative_tolerance: f64,
    /// Desvio absoluto maximo en unidades del plano (0 = sin tope).
    pub tolerance: f64,
    /// Angulo maximo entre normales vecinas en radianes (0 = el del nivel).
    pub angle: f64,
    /// Tope de triangulos (0 = 20 millones).
    pub max_triangles: u64,
    pub include_hidden_layers: u8,
    /// Hilos para teselar los solidos ACIS: 0 = los de la maquina (hasta
    /// 8), 1 = sin hilos.
    pub threads: u8,
    pub _reserved: [u8; 6],
}

/// Resumen del modelo 3D.
#[repr(C)]
pub struct LcModel3dInfo {
    pub mesh_count: u32,
    pub block_count: u32,
    /// Partes colocadas (lc_model3d_placed_get).
    pub placed_count: u32,
    pub layer_count: u32,
    /// Triangulos de las mallas (sin repetir) y de todo lo colocado.
    pub triangle_count: u64,
    pub placed_triangle_count: u64,
    pub has_bbox: u32,
    /// 1 si se paro por el tope de triangulos.
    pub truncated: u32,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub meters_per_unit: f64,
    /// Caras de solidos ACIS: exactas, aproximadas (plano de sus lazos) y
    /// que no salieron; modelos ACIS que no se pudieron leer.
    pub acis_faces_exact: u32,
    pub acis_faces_approx: u32,
    pub acis_faces_failed: u32,
    pub acis_unreadable: u32,
}

/// Una malla (en el sistema de su bloque, o del mundo si es del modelo).
#[repr(C)]
pub struct LcMesh3d {
    pub vertex_count: u32,
    pub index_count: u32,
    /// x, y, z por vertice (f64).
    pub positions: *const f64,
    /// Normales unitarias, una por vertice.
    pub normals: *const f64,
    /// Triangulos antihorarios vistos desde fuera.
    pub indices: *const u32,
    /// 1 si se ve por los dos lados (laminas, 3DFACE, espesores).
    pub double_sided: u32,
    pub _reserved: u32,
}

/// Una malla colocada en el mundo: p' = M·p + t.
#[repr(C)]
pub struct LcPlaced3d {
    pub handle: u64,
    pub mesh: u32,
    pub layer: u32,
    /// 0xAARRGGBB ya resuelto (capa, PorBloque del INSERT...).
    pub color: u32,
    pub _reserved: u32,
    /// 3x3 por filas y la traslacion.
    pub matrix: [f64; 12],
    /// El tipo DXF de la entidad (propiedad del modelo).
    pub entity_type: *const c_char,
}

pub struct LcModel3d {
    m: Modelo3d,
    colocadas: Vec<(u64, u32, u32, u32, [f64; 12], usize)>,
    tipos: Vec<CString>,
}

fn opciones(o: Option<&LcModel3dOptions>) -> Opciones3d {
    let Some(o) = o else {
        return Opciones3d::default();
    };
    let nivel = if (0..=3).contains(&o.level) {
        o.level as u8
    } else {
        2
    };
    let mut r = Opciones3d::nivel(nivel);
    if o.mesh_level >= 0 {
        r.nivel_mesh = Some(o.mesh_level.min(6) as u32);
    }
    if o.relative_tolerance.is_finite() && o.relative_tolerance > 0.0 {
        r.tolerancia_relativa = o.relative_tolerance.max(1e-7);
    }
    if o.tolerance.is_finite() && o.tolerance > 0.0 {
        r.tolerancia = o.tolerance;
    }
    if o.angle.is_finite() && o.angle > 0.0 {
        r.angulo = o.angle.clamp(0.01, 1.5);
    }
    if o.max_triangles > 0 {
        r.max_triangulos = o.max_triangles.min(usize::MAX as u64) as usize;
    }
    r.capas_ocultas = o.include_hidden_layers != 0;
    r.hilos = o.threads as usize;
    r
}

impl LcModel3d {
    fn nuevo(m: Modelo3d) -> LcModel3d {
        let mut colocadas = Vec::new();
        let mut tipos: Vec<CString> = Vec::new();
        m.recorrer(&mut |p, t, capa, c| {
            let k = match tipos.iter().position(|x| x.to_bytes() == p.tipo.as_bytes()) {
                Some(k) => k,
                None => {
                    tipos.push(CString::new(p.tipo.replace('\0', "")).unwrap_or_default());
                    tipos.len() - 1
                }
            };
            let a = &t.0;
            let matriz = [
                a[0][0], a[0][1], a[0][2], a[1][0], a[1][1], a[1][2], a[2][0], a[2][1], a[2][2],
                a[0][3], a[1][3], a[2][3],
            ];
            let color = u32::from_be_bytes([c[3], c[0], c[1], c[2]]);
            colocadas.push((p.handle, p.malla, capa, color, matriz, k));
        });
        LcModel3d {
            m,
            colocadas,
            tipos,
        }
    }
}

/// El modelo 3D del espacio modelo (`opts` NULL = por defecto). NULL si
/// falla. Liberar con lc_model3d_free.
///
/// # Safety
/// `p` es un plano vivo o NULL; `opts` NULL o un LcModel3dOptions legible.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d(
    p: *const LcDrawing,
    opts: *const LcModel3dOptions,
    err: *mut LcError,
) -> *mut LcModel3d {
    proteger(err, std::ptr::null_mut(), || {
        // SAFETY: contrato.
        let Some(x) = (unsafe { plano(p) }) else {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "plano NULL");
            return std::ptr::null_mut();
        };
        // SAFETY: contrato.
        let o = opciones(unsafe { opts.as_ref() });
        limpiar_error(err);
        Box::into_raw(Box::new(LcModel3d::nuevo(nucleo::tres_d::modelo(&x.d, &o))))
    })
}

/// La malla 3D de una entidad sola (`lc_entity_mesh3d`).
pub struct LcEntityMesh3d {
    m: nucleo::tres_d::MallaEntidad,
}

/// La malla 3D de la entidad `i` del bloque `block`, en **sus** coordenadas
/// (las de su bloque): no despliega INSERT ni aplica su matriz. NULL si la
/// entidad no tiene nada 3D (`err.code` = LC_OK) o si su ACIS no se puede
/// leer (`err.code` = LC_ERR_*). Liberar con lc_entity_mesh3d_free.
///
/// # Safety
/// `p` es un plano vivo o NULL; `opts` NULL o un LcModel3dOptions legible.
#[no_mangle]
pub unsafe extern "C" fn lc_entity_mesh3d(
    p: *const LcDrawing,
    block: usize,
    i: usize,
    opts: *const LcModel3dOptions,
    err: *mut LcError,
) -> *mut LcEntityMesh3d {
    proteger(err, std::ptr::null_mut(), || {
        // SAFETY: contrato.
        let Some(x) = (unsafe { plano(p) }) else {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "plano NULL");
            return std::ptr::null_mut();
        };
        let Some(e) = x.d.bloques.get(block).and_then(|b| b.entidades.get(i)) else {
            poner_error(err, LC_ERR_INVALID_ARGUMENT, "no hay esa entidad");
            return std::ptr::null_mut();
        };
        // SAFETY: contrato.
        let o = opciones(unsafe { opts.as_ref() });
        match nucleo::tres_d::malla_de_entidad(e, &o) {
            Ok(Some(m)) => {
                limpiar_error(err);
                Box::into_raw(Box::new(LcEntityMesh3d { m }))
            }
            Ok(None) => {
                limpiar_error(err);
                std::ptr::null_mut()
            }
            Err(e) => {
                crate::de_error(err, &e);
                std::ptr::null_mut()
            }
        }
    })
}

/// La malla en `out` (los punteros valen hasta lc_entity_mesh3d_free) y,
/// si no son NULL, las caras ACIS exactas, aproximadas y fallidas en
/// `faces[3]`. 1 si hay malla, 0 si no.
///
/// # Safety
/// `m` lo que dio lc_entity_mesh3d o NULL; `out` escribible; `faces` NULL o
/// tres u32 escribibles.
#[no_mangle]
pub unsafe extern "C" fn lc_entity_mesh3d_get(
    m: *const LcEntityMesh3d,
    out: *mut LcMesh3d,
    faces: *mut u32,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        // SAFETY: contrato.
        let (Some(x), false) = (unsafe { m.as_ref() }, out.is_null()) else {
            return 0;
        };
        let malla = &x.m.malla;
        let r = LcMesh3d {
            vertex_count: malla.posiciones.len() as u32,
            index_count: malla.indices.len() as u32,
            positions: malla.posiciones.as_ptr().cast::<f64>(),
            normals: malla.normales.as_ptr().cast::<f64>(),
            indices: malla.indices.as_ptr(),
            double_sided: u32::from(malla.dos_caras),
            _reserved: 0,
        };
        // SAFETY: contrato.
        unsafe { out.write(r) };
        if !faces.is_null() {
            let inf = &x.m.informe;
            for (k, v) in [inf.exactas, inf.aproximadas, inf.fallidas]
                .into_iter()
                .enumerate()
            {
                // SAFETY: contrato (tres u32).
                unsafe { faces.add(k).write(v.min(u32::MAX as usize) as u32) };
            }
        }
        1
    })
}

/// # Safety
/// `m` es NULL o lo que dio lc_entity_mesh3d.
#[no_mangle]
pub unsafe extern "C" fn lc_entity_mesh3d_free(m: *mut LcEntityMesh3d) {
    if !m.is_null() {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: viene de lc_entity_mesh3d.
            drop(unsafe { Box::from_raw(m) });
        }));
    }
}

/// # Safety
/// `m` es NULL o lo que dio lc_model3d.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d_free(m: *mut LcModel3d) {
    if !m.is_null() {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: viene de lc_model3d.
            drop(unsafe { Box::from_raw(m) });
        }));
    }
}

unsafe fn modelo<'a>(m: *const LcModel3d) -> Option<&'a LcModel3d> {
    // SAFETY: contrato de quien llama.
    unsafe { m.as_ref() }
}

/// El resumen en `out`: 1 si hay modelo, 0 si no.
///
/// # Safety
/// `m` un modelo vivo o NULL; `out` escribible.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d_info(m: *const LcModel3d, out: *mut LcModel3dInfo) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        // SAFETY: contrato.
        let (Some(x), false) = (unsafe { modelo(m) }, out.is_null()) else {
            return 0;
        };
        let (a, b) = x.m.caja.unwrap_or(([0.0; 3], [0.0; 3]));
        let colocados: u64 = x
            .colocadas
            .iter()
            .map(|c| {
                x.m.mallas
                    .get(c.1 as usize)
                    .map_or(0, |m| m.triangulos() as u64)
            })
            .sum();
        let i = &x.m.informe;
        let info = LcModel3dInfo {
            mesh_count: x.m.mallas.len() as u32,
            block_count: x.m.bloques.len() as u32,
            placed_count: x.colocadas.len() as u32,
            layer_count: x.m.capas.len() as u32,
            triangle_count: x.m.triangulos() as u64,
            placed_triangle_count: colocados,
            has_bbox: u32::from(x.m.caja.is_some()),
            truncated: u32::from(i.truncado),
            bbox_min: a,
            bbox_max: b,
            meters_per_unit: x.m.metros_por_unidad,
            acis_faces_exact: i.caras_exactas as u32,
            acis_faces_approx: i.caras_aproximadas as u32,
            acis_faces_failed: i.caras_fallidas as u32,
            acis_unreadable: i.acis_rotos as u32,
        };
        // SAFETY: contrato.
        unsafe { out.write(info) };
        1
    })
}

/// La malla `i` en `out`: 1 si existe, 0 si no. Los punteros valen hasta
/// lc_model3d_free.
///
/// # Safety
/// `m` un modelo vivo o NULL; `out` escribible.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d_mesh_get(
    m: *const LcModel3d,
    i: usize,
    out: *mut LcMesh3d,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        // SAFETY: contrato.
        let (Some(x), false) = (unsafe { modelo(m) }, out.is_null()) else {
            return 0;
        };
        let Some(malla) = x.m.mallas.get(i) else {
            return 0;
        };
        let r = LcMesh3d {
            vertex_count: malla.posiciones.len() as u32,
            index_count: malla.indices.len() as u32,
            positions: malla.posiciones.as_ptr().cast::<f64>(),
            normals: malla.normales.as_ptr().cast::<f64>(),
            indices: malla.indices.as_ptr(),
            double_sided: u32::from(malla.dos_caras),
            _reserved: 0,
        };
        // SAFETY: contrato.
        unsafe { out.write(r) };
        1
    })
}

/// La parte colocada `i` en `out`: 1 si existe, 0 si no.
///
/// # Safety
/// `m` un modelo vivo o NULL; `out` escribible.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d_placed_get(
    m: *const LcModel3d,
    i: usize,
    out: *mut LcPlaced3d,
) -> i32 {
    proteger(std::ptr::null_mut(), 0, || {
        // SAFETY: contrato.
        let (Some(x), false) = (unsafe { modelo(m) }, out.is_null()) else {
            return 0;
        };
        let Some(&(handle, mesh, layer, color, matrix, k)) = x.colocadas.get(i) else {
            return 0;
        };
        let r = LcPlaced3d {
            handle,
            mesh,
            layer,
            color,
            _reserved: 0,
            matrix,
            entity_type: x.tipos.get(k).map_or(std::ptr::null(), |s| s.as_ptr()),
        };
        // SAFETY: contrato.
        unsafe { out.write(r) };
        1
    })
}

/// El modelo en el bufer «LC3D». Liberar con lc_buffer_free(ptr, len).
///
/// # Safety
/// `m` un modelo vivo o NULL; `len` escribible o NULL.
#[no_mangle]
pub unsafe extern "C" fn lc_model3d_pack(m: *const LcModel3d, len: *mut usize) -> *mut u8 {
    proteger(std::ptr::null_mut(), std::ptr::null_mut(), || {
        // SAFETY: contrato.
        let Some(x) = (unsafe { modelo(m) }) else {
            return std::ptr::null_mut();
        };
        let v = nucleo::tres_d::empaquetar(&x.m).into_boxed_slice();
        if !len.is_null() {
            // SAFETY: contrato.
            unsafe { len.write(v.len()) };
        }
        Box::into_raw(v).cast::<u8>()
    })
}

/// El modelo 3D de unos bytes, empaquetado (lo que usan JNI y Wasm).
pub fn paquete_de_bytes(datos: &[u8], nivel: i32) -> Result<Vec<u8>, String> {
    let d = nucleo::leer(datos, &nucleo::Opciones::default()).map_err(|e| e.to_string())?;
    let o = LcModel3dOptions {
        level: nivel,
        mesh_level: -1,
        relative_tolerance: 0.0,
        tolerance: 0.0,
        angle: 0.0,
        max_triangles: 0,
        include_hidden_layers: 0,
        threads: 0,
        _reserved: [0; 6],
    };
    Ok(nucleo::tres_d::empaquetar(&nucleo::tres_d::modelo(
        &d,
        &opciones(Some(&o)),
    )))
}
