//! **Las nubes de puntos para Metal** (LAS, LAZ, E57, PLY, PCD, XYZ, splats):
//! las lee `lector-nubes` y cruzan a Swift en dos buferes, uno con el sitio y
//! el color de cada punto y otro con su intensidad y su clase. La camara es la
//! de los modelos 3D ([`crate::modelos3d`]).

use std::path::Path;
use std::sync::Arc;

use rayon::prelude::*;

use crate::ErrorNucleo;
use crate::modelos3d::{Caja3d, Camara3d, Modelo3dApple, PiezaDeMalla, Punto3d, camara_matriz};

/// Lo que se sabe de la nube al abrirla.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ResumenNube {
    pub formato: String,
    /// Los puntos del fichero, y los que se ensenan.
    pub total: u64,
    pub cuantos: u64,
    pub origen: Punto3d,
    pub caja: Caja3d,
    pub con_color: bool,
    pub con_intensidad: bool,
    pub con_clases: bool,
}

#[derive(uniffi::Object)]
pub struct NubeApple {
    n: lector_nubes::Nube,
}

/// Si `ruta` se abre como nube de puntos (un PLY, solo si no trae caras).
#[uniffi::export]
pub fn es_nube_de_puntos(ruta: String) -> bool {
    let r = Path::new(&ruta);
    let ext = extension(r);
    lector_nubes::se_abre(&ext) && (ext != "ply" || !lector_nubes::ply_es_malla(r))
}

fn extension(r: &Path) -> String {
    r.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Si `ruta` es una malla de las que lee `lector-nubes` (glTF, GLB, 3MF, OFF).
#[uniffi::export]
pub fn es_malla_de_escaner(ruta: String) -> bool {
    lector_nubes::malla::EXTENSIONES.contains(&extension(Path::new(&ruta)).as_str())
}

/// Una de ellas, como los demas modelos 3D. Bloquea.
#[uniffi::export]
pub fn abrir_malla_de_escaner(ruta: String) -> Result<Arc<Modelo3dApple>, ErrorNucleo> {
    let (piezas, y_arriba) =
        lector_nubes::malla::leer(Path::new(&ruta)).map_err(|detalle| ErrorNucleo::Argumento { detalle })?;
    let bytes = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let piezas = piezas
        .into_iter()
        .map(|p| PiezaDeMalla {
            nombre: p.nombre,
            posiciones: bytes(&p.posiciones),
            normales: bytes(&p.normales),
            indices: p.indices.iter().flat_map(|x| x.to_le_bytes()).collect(),
            color: crate::modelos3d::Color3d { r: p.color[0], g: p.color[1], b: p.color[2], a: p.color[3] },
            colores: p.colores,
        })
        .collect();
    Ok(Modelo3dApple::de_malla(piezas, y_arriba))
}

#[uniffi::export]
impl NubeApple {
    /// **Lee la nube** con `tope` puntos como mucho. Bloquea (usa todos los
    /// nucleos): fuera del hilo principal.
    #[uniffi::constructor]
    pub fn abrir(ruta: String, tope: u32) -> Result<Arc<NubeApple>, ErrorNucleo> {
        lector_nubes::leer(Path::new(&ruta), tope as usize)
            .map(|n| Arc::new(NubeApple { n }))
            .map_err(|detalle| ErrorNucleo::Argumento { detalle })
    }

    pub fn resumen(&self) -> ResumenNube {
        let (n, c) = (&self.n, self.n.caja);
        ResumenNube {
            formato: n.formato.into(),
            total: n.total,
            cuantos: n.puntos.len() as u64,
            origen: Punto3d { x: n.origen[0], y: n.origen[1], z: n.origen[2] },
            caja: Caja3d { x0: c[0], y0: c[1], z0: c[2], x1: c[3], y1: c[4], z1: c[5] },
            con_color: n.con_color,
            con_intensidad: n.con_intensidad,
            con_clases: n.con_clases,
        }
    }

    /// 16 bytes por punto: el sitio (3 `f32`) y el color (RGBA).
    pub fn vertices(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.n.puntos.len() * 16);
        for (p, c) in self.n.puntos.iter().zip(&self.n.colores) {
            p.iter().for_each(|x| v.extend_from_slice(&x.to_le_bytes()));
            v.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        v
    }

    /// 2 bytes por punto: la intensidad y la clase.
    pub fn atributos(&self) -> Vec<u8> {
        self.n.intensidad.iter().zip(&self.n.clases).flat_map(|(i, c)| [*i, *c]).collect()
    }

    /// **El punto que se toca**: de los que caen a menos de `cerca` pixeles de
    /// `(x, y)`, el de delante (y no el de detras que se ve por un hueco).
    pub fn elegir(&self, camara: Camara3d, x: f64, y: f64, ancho: u32, alto: u32, cerca: f64, radio: f64) -> Option<Punto3d> {
        let m = camara_matriz(camara, ancho, alto, radio);
        let (w, h) = (f64::from(ancho), f64::from(alto));
        let mejor = self
            .n
            .puntos
            .par_iter()
            .filter_map(|p| {
                let e = |c: usize| p[0] * m[c] + p[1] * m[4 + c] + p[2] * m[8 + c] + m[12 + c];
                let lejos = e(3);
                if lejos <= 0.0 {
                    return None;
                }
                let sx = (f64::from(e(0) / lejos) + 1.0) * 0.5 * w - x;
                let sy = (1.0 - f64::from(e(1) / lejos)) * 0.5 * h - y;
                let d = (sx * sx + sy * sy).sqrt();
                // Los de al lado pagan algo, que gane el de debajo del dedo.
                (d <= cerca).then(|| (f64::from(lejos) * (1.0 + d / cerca * 0.05), p))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        Some(Punto3d { x: f64::from(mejor[0]), y: f64::from(mejor[1]), z: f64::from(mejor[2]) })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_nube_se_abre_y_se_toca() {
        let r = std::env::temp_dir().join(format!("pindesk-nube-{}.xyz", std::process::id()));
        let mut t = String::new();
        for i in 0..400 {
            t.push_str(&format!("{} {} {} {} 20 30\n", 500_000 + i % 20, 8_000_000 + i / 20, i % 7, i % 256));
        }
        std::fs::write(&r, t).unwrap();
        let ruta = r.display().to_string();
        assert!(es_nube_de_puntos(ruta.clone()));
        let n = NubeApple::abrir(ruta, 1000).unwrap();
        let s = n.resumen();
        assert_eq!((s.formato.as_str(), s.total, s.cuantos, s.con_color), ("XYZ", 400, 400, true));
        assert_eq!((n.vertices().len(), n.atributos().len()), (6400, 800));
        assert!((s.origen.x - 500_010.0).abs() < 2.0, "el origen, en el medio: {:?}", s.origen);
        let c = crate::modelos3d::camara_encuadrar(s.caja, 800, 600);
        assert!(n.elegir(c, 400.0, 300.0, 800, 600, 60.0, 20.0).is_some());
        assert!(n.elegir(c, 2.0, 2.0, 800, 600, 5.0, 20.0).is_none());
        std::fs::remove_file(&r).unwrap();
    }

    #[test]
    fn un_glb_es_un_modelo() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../librerias/lector-nubes/tests/muestras/BoxTextured.glb");
        let ruta = r.display().to_string();
        assert!(es_malla_de_escaner(ruta.clone()) && !es_nube_de_puntos(ruta.clone()));
        assert!(!abrir_malla_de_escaner(ruta).unwrap().resumen().vacio);
    }
}
