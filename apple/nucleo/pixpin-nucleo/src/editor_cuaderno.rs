//! **El cuaderno en el lienzo del Mac** (Windows 1ba5eebe, Android 8137b43d,
//! 7adbf793, cf37ec86, c146f643 y 0e58e357): las «hojas» son marcos con
//! papel. Se pintan debajo de todo, del color del papel del lienzo (de noche,
//! oscuras con sus rayas de noche), con su pauta (una de las 28 de
//! `pindesk_motor2d::pautas_de_hoja`, al detalle del aumento) y su folio. El
//! clic derecho ofrece «Añadir hoja» y, sobre una hoja, subirla, bajarla, su
//! papel y quitarla (`pindesk_motor2d::cuaderno`, con deshacer). El formato
//! en disco es el de Windows y Android (`tipoDePauta` en el `.excalidraw`).

use pindesk_motor2d::cuaderno;
use pindesk_motor2d::escena::Escena;
use pindesk_motor2d::vector::Punto2;
use pindesk_motor2d::marco;
use pindesk_motor2d::pautas_de_hoja::{self as pautas, TipoPauta};
use pindesk_motor2d::pintado::Orden;

use crate::editor::EditorLienzo;

/// Las ordenes del papel de las hojas que caen en `ventana` (todas sin ella).
pub(crate) fn ordenes_de_las_hojas(
    escena: &Escena,
    zoom: f32,
    ventana: Option<(f32, f32, f32, f32)>,
) -> Vec<Orden> {
    let hojas = cuaderno::paginas(&escena.elementos);
    let total = hojas.len();
    let mut salida = Vec::new();
    for (i, h) in hojas.iter().enumerate() {
        let (x0, y0, x1, y1) = h.caja();
        if let Some((vx0, vy0, vx1, vy1)) = ventana
            && (x1 < vx0 || x0 > vx1 || y1 < vy0 || y0 > vy1)
        {
            continue;
        }
        let folio = (total > 1).then(|| (i + 1).to_string());
        salida.extend(marco::ordenes_del_papel_con(h, zoom, escena.fondo, folio.as_deref()));
    }
    salida
}

/// Una hoja del cuaderno bajo el raton.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HojaDelCuaderno {
    pub id: u64,
    /// Su numero (desde 1) y cuantas hay.
    pub numero: u32,
    pub total: u32,
    /// La clave de su pauta (`cuadros`, `rayada`...).
    pub pauta: String,
}

/// Una de las 28 pautas: su clave y la de su nombre en los catalogos.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PautaDeHoja {
    pub clave: String,
    /// `lienzo-pauta-<clave>` (con guiones).
    pub nombre: String,
}

/// **Las 28 pautas**, en su orden.
#[uniffi::export]
pub fn pautas_de_hoja() -> Vec<PautaDeHoja> {
    TipoPauta::TODAS
        .iter()
        .map(|t| PautaDeHoja {
            clave: t.clave().to_string(),
            nombre: format!("lienzo-pauta-{}", t.clave().replace('_', "-")),
        })
        .collect()
}

#[uniffi::export]
impl EditorLienzo {
    /// La hoja bajo el punto del mundo `(x, y)`, si hay.
    pub fn hoja_en(&self, x: f32, y: f32) -> Option<HojaDelCuaderno> {
        let st = self.tomar();
        let id = marco::hoja_en(&st.escena.elementos, Punto2::nuevo(x, y))?;
        let (n, total) = cuaderno::numero(&st.escena.elementos, id)?;
        let e = st.escena.elementos.iter().find(|e| e.id == id)?;
        Some(HojaDelCuaderno {
            id,
            numero: n as u32,
            total: total as u32,
            pauta: pautas::tipo_de(e).clave().to_string(),
        })
    }

    /// **Añadir hoja**: debajo de la ultima, con su ancho y su pauta (la
    /// primera, A4 cuadriculada, en `(x, y)`).
    pub fn anadir_hoja(&self, x: f32, y: f32) -> u64 {
        let id = {
            let mut st = self.tomar();
            cuaderno::anadir_hoja(&mut st.escena, Punto2::nuevo(x, y))
        };
        self.cambio_del_cuaderno();
        id
    }

    /// Subir (`delta` = -1) o bajar (+1) la hoja `id`, con lo que tiene.
    pub fn mover_hoja(&self, id: u64, delta: i32) -> bool {
        let hecho = cuaderno::mover_hoja(&mut self.tomar().escena, id, delta);
        if hecho {
            self.cambio_del_cuaderno();
        }
        hecho
    }

    /// Quitar la hoja `id` con lo suyo (la ultima que queda, no).
    pub fn quitar_hoja(&self, id: u64) -> bool {
        let hecho = cuaderno::quitar_hoja(&mut self.tomar().escena, id);
        if hecho {
            self.cambio_del_cuaderno();
        }
        hecho
    }

    /// El papel (`clave` de la pauta) de la hoja `id`, o de todas (`None`).
    pub fn poner_pauta(&self, id: Option<u64>, clave: String) -> bool {
        let Some(t) = TipoPauta::de_clave(&clave) else {
            return false;
        };
        let hecho = cuaderno::poner_pauta(&mut self.tomar().escena, id, t);
        if hecho {
            self.cambio_del_cuaderno();
        }
        hecho
    }
}

impl EditorLienzo {
    fn cambio_del_cuaderno(&self) {
        self.subir_cambios();
        self.subir_version();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_cuaderno_crece_y_se_pinta_con_su_papel() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-cuaderno-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("cuaderno.excalidraw");
        let ed = EditorLienzo::de_fichero(ruta.to_string_lossy().into(), true).unwrap();
        let a = ed.anadir_hoja(0.0, 0.0);
        let b = ed.anadir_hoja(0.0, 0.0);
        assert_ne!(a, b);
        let h = {
            let st = ed.tomar();
            let e = st.escena.elementos.iter().find(|e| e.id == b).unwrap();
            let (x0, y0, x1, y1) = e.caja();
            ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
        };
        let hoja = ed.hoja_en(h.0, h.1).expect("la segunda hoja");
        assert_eq!((hoja.numero, hoja.total), (2, 2));
        assert!(ed.poner_pauta(Some(b), "rayada".into()));
        assert_eq!(ed.hoja_en(h.0, h.1).unwrap().pauta, "rayada");
        // El papel se pinta (relleno y rayas).
        let st = ed.tomar();
        assert!(ordenes_de_las_hojas(&st.escena, 1.0, None).len() > 2);
        drop(st);
        // Casos negativos: una pauta que no existe no se pone; fuera de las
        // hojas no hay hoja.
        assert!(!ed.poner_pauta(Some(b), "no-existe".into()));
        assert!(ed.hoja_en(-50_000.0, -50_000.0).is_none());
        assert_eq!(pautas_de_hoja().len(), 28);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
