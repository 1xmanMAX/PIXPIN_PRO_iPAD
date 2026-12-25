//! **El cuaderno en el lienzo del Mac** (Windows 1ba5eebe, Android 8137b43d,
//! 7adbf793, cf37ec86, c146f643 y 0e58e357): las «hojas» son marcos con
//! papel. Se pintan debajo de todo, del color del papel del lienzo (de noche,
//! oscuras con sus rayas de noche), con su pauta (una de las 28 de
//! `pindesk_motor2d::pautas_de_hoja`, al detalle del aumento) y su folio. El
//! clic derecho ofrece «Añadir hoja» y, sobre una hoja, subirla, bajarla, su
//! papel y quitarla (`pindesk_motor2d::cuaderno`, con deshacer). El formato
//! en disco es el de Windows y Android (`tipoDePauta` en el `.excalidraw`).

use pindesk_motor2d::cuaderno;
use pindesk_motor2d::elemento::ColorRgba;
use pindesk_motor2d::escena::Escena;
use pindesk_motor2d::vector::Punto2;
use pindesk_motor2d::marco;
use pindesk_motor2d::pautas_de_hoja::{self as pautas, TipoPauta};
use pindesk_motor2d::pintado::Orden;

use crate::editor::EditorLienzo;

/// Las ordenes del papel de las hojas que caen en `ventana` (todas sin ella),
/// del color `papel` (el del lienzo o, de noche, el que se ensena).
pub(crate) fn ordenes_de_las_hojas(
    escena: &Escena,
    papel: ColorRgba,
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
        salida.extend(marco::ordenes_del_papel_con(h, zoom, papel, folio.as_deref()));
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

/// **El modo de solo hojas** (Windows 7e14a5c6, `ventana_editor/cuaderno.rs`):
/// cuantas hojas hay y el color de la mesa (0xRRGGBB) alrededor del papel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ModoCuaderno {
    pub hojas: u32,
    pub mesa: u32,
}

/// La hoja que se esta mirando: su indice (desde 0), su id y cuantas hay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct HojaALaVista {
    pub indice: u32,
    pub id: u64,
    pub total: u32,
}

/// Una camara del mundo: el punto de la esquina de arriba a la izquierda y
/// los puntos de pantalla por unidad.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CamaraDelCuaderno {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

fn a_rgb(c: pindesk_motor2d::elemento::ColorRgba) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(c.r) << 16) | (b(c.g) << 8) | b(c.b)
}

#[uniffi::export]
impl EditorLienzo {
    /// Si el lienzo es un cuaderno (tiene hojas con papel): cuantas y la
    /// mesa. `None`: un lienzo de siempre.
    pub fn modo_cuaderno(&self) -> Option<ModoCuaderno> {
        let st = self.tomar();
        let n = cuaderno::paginas(&st.escena.elementos).len();
        (n > 0).then(|| ModoCuaderno {
            hojas: n as u32,
            mesa: a_rgb(cuaderno::color_de_la_mesa(st.papel_de_vista.unwrap_or(st.escena.fondo))),
        })
    }

    /// **El papel con que se ensena** (`[r, g, b]` de 0 a 1; `None`, el suyo):
    /// de noche, las hojas y la mesa van oscuras como la tinta que se adapta
    /// encima. No es un cambio del dibujo: ni se guarda ni se deshace.
    pub fn poner_papel_de_vista(&self, papel: Option<Vec<f32>>) {
        let nuevo = papel
            .filter(|p| p.len() == 3)
            .map(|p| ColorRgba::opaco(p[0], p[1], p[2]));
        let cambia = {
            let mut st = self.tomar();
            let cambia = st.papel_de_vista != nuevo;
            st.papel_de_vista = nuevo;
            cambia
        };
        if cambia {
            self.subir_version();
        }
    }

    /// **Al abrir un cuaderno**: sus hojas clavadas y en fila con lo suyo
    /// (`cuaderno::normalizar`). No entra en el historial. `true` si cambio.
    pub fn normalizar_cuaderno(&self) -> bool {
        let hecho = cuaderno::normalizar(&mut self.tomar().escena);
        if hecho {
            self.cambio_del_cuaderno();
        }
        hecho
    }

    /// La hoja con mas alto a la vista entre `arriba` y `abajo` (el mundo).
    pub fn hoja_a_la_vista(&self, arriba: f32, abajo: f32) -> Option<HojaALaVista> {
        let st = self.tomar();
        let hojas = cuaderno::paginas(&st.escena.elementos);
        let i = cuaderno::hoja_a_la_vista(&hojas, arriba, abajo)?;
        Some(HojaALaVista { indice: i as u32, id: hojas[i].id, total: hojas.len() as u32 })
    }

    /// **La camara que va a la hoja `indice`** (se queda en la ultima si se
    /// pasa): `ancho` (la hoja de ancho, como al abrir), `entera` (la hoja
    /// entera) o `aqui` (sin cambiar el aumento: Re Pag / Av Pag).
    pub fn camara_de_hoja(
        &self,
        indice: u32,
        como: String,
        ancho_vista: f32,
        alto_vista: f32,
        actual: CamaraDelCuaderno,
    ) -> Option<CamaraDelCuaderno> {
        let st = self.tomar();
        let hojas = cuaderno::paginas(&st.escena.elementos);
        let h = hojas.get((indice as usize).min(hojas.len().checked_sub(1)?))?;
        let c = match como.as_str() {
            "entera" => cuaderno::camara_hoja_entera(h, ancho_vista, alto_vista),
            "aqui" => cuaderno::camara_en_la_hoja(
                h,
                &pindesk_motor2d::camara::Camara { x: actual.x, y: actual.y, zoom: actual.zoom },
                ancho_vista,
            ),
            _ => cuaderno::camara_al_ancho(h, ancho_vista),
        };
        Some(CamaraDelCuaderno { x: c.x, y: c.y, zoom: c.zoom })
    }

    /// **Insertar hoja debajo** de `id`, con su papel; las de debajo bajan
    /// con lo suyo. Su id.
    pub fn insertar_hoja_debajo(&self, id: u64) -> Option<u64> {
        let nueva = cuaderno::insertar_hoja_debajo(&mut self.tomar().escena, id)?;
        self.cambio_del_cuaderno();
        Some(nueva)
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
        assert!(ordenes_de_las_hojas(&st.escena, st.escena.fondo, 1.0, None).len() > 2);
        drop(st);
        // De noche, la mesa va oscura y no cuenta como un cambio del dibujo.
        let (de_dia, cambios) = (ed.modo_cuaderno().unwrap().mesa, ed.cambios());
        ed.poner_papel_de_vista(Some(vec![0.1, 0.1, 0.1]));
        assert!(ed.modo_cuaderno().unwrap().mesa < 0x40_40_40);
        assert_eq!(ed.cambios(), cambios);
        ed.poner_papel_de_vista(None);
        assert_eq!(ed.modo_cuaderno().unwrap().mesa, de_dia);
        // Casos negativos: una pauta que no existe no se pone; fuera de las
        // hojas no hay hoja.
        assert!(!ed.poner_pauta(Some(b), "no-existe".into()));
        assert!(ed.hoja_en(-50_000.0, -50_000.0).is_none());
        assert_eq!(pautas_de_hoja().len(), 28);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_modo_de_solo_hojas_lleva_la_camara_de_hoja_en_hoja() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-solo-hojas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ed = EditorLienzo::de_fichero(dir.join("c.excalidraw").to_string_lossy().into(), true).unwrap();
        // Sin hojas, un lienzo de siempre.
        assert!(ed.modo_cuaderno().is_none());
        assert!(ed.hoja_a_la_vista(0.0, 100.0).is_none());
        let a = ed.anadir_hoja(0.0, 0.0);
        let _b = ed.anadir_hoja(0.0, 0.0);
        let m = ed.modo_cuaderno().expect("es un cuaderno");
        assert_eq!(m.hojas, 2);
        let actual = CamaraDelCuaderno { x: 0.0, y: 0.0, zoom: 1.0 };
        let c0 = ed.camara_de_hoja(0, "ancho".into(), 800.0, 600.0, actual).unwrap();
        let c1 = ed.camara_de_hoja(1, "aqui".into(), 800.0, 600.0, c0).unwrap();
        assert!(c1.y > c0.y);
        assert_eq!(c1.zoom, c0.zoom);
        // Pasarse se queda en la ultima.
        assert_eq!(ed.camara_de_hoja(9, "aqui".into(), 800.0, 600.0, c0), Some(c1));
        let ver = |c: CamaraDelCuaderno| ed.hoja_a_la_vista(c.y, c.y + 600.0 / c.zoom).unwrap();
        assert_eq!(ver(c0).indice, 0);
        assert_eq!(ver(c1).indice, 1);
        // Insertar debajo de la primera: ahora son tres.
        assert!(ed.insertar_hoja_debajo(a).is_some());
        assert_eq!(ed.modo_cuaderno().unwrap().hojas, 3);
        assert!(ed.insertar_hoja_debajo(u64::MAX).is_none());
        let _ = ed.normalizar_cuaderno();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
