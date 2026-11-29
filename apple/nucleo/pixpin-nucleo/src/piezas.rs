//! **Las piezas de anotar en el Mac** (Windows 8543a811 y 9738b5e7, Android
//! 0.246-0.251): la pegatina, la nota adhesiva, la cabecera, la insignia, el
//! sello, el bocadillo, el circulo y el subrayado a mano, el marcador, la
//! flecha curva, el membrete, las plantillas, el visto bueno, la nube y el
//! kit de revision. Una pieza es un grupo de elementos normales del lienzo
//! (`pindesk_motor2d::piezas`): aqui solo se ofrecen en su panel y se ponen
//! centradas en lo que se ve; los favoritos viajan con el chat como en
//! Windows y el movil.

use std::sync::Arc;

use pindesk_motor2d::piezas::catalogo::{self, Categoria, Entrada};
use pindesk_motor2d::piezas::mano::{ManoDePiezas, Toque};
use pindesk_motor2d::piezas::zona_visible::Caja;
use pindesk_motor2d::piezas::{ColorDePieza, construir, escala};

use crate::editor::EditorLienzo;
use crate::Nucleo;
use crate::textos::CatalogoDeTextos;

/// Una pieza del panel: su palabra (`nota`, `sello`…), su nombre y su signo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PiezaDelPanel {
    pub palabra: String,
    pub nombre: String,
    pub signo: String,
    /// Si se le elige el color.
    pub con_color: bool,
}

/// Una categoria del panel, con sus piezas.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CategoriaDePiezas {
    pub nombre: String,
    pub piezas: Vec<PiezaDelPanel>,
}

/// Un color de la paleta de las piezas: su palabra y sus dos tonos.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ColorDePiezaMac {
    pub palabra: String,
    pub fuerte: String,
    pub pastel: String,
}

/// **El panel de las piezas**, por categorias, en el idioma de `textos`.
#[uniffi::export]
pub fn panel_de_piezas(textos: Arc<CatalogoDeTextos>) -> Vec<CategoriaDePiezas> {
    let t = textos.catalogo();
    Categoria::TODAS
        .into_iter()
        .map(|c| CategoriaDePiezas {
            nombre: t.t(c.rotulo()),
            piezas: c
                .entradas()
                .iter()
                .map(|e| PiezaDelPanel {
                    palabra: e.palabra().into(),
                    nombre: t.t(e.rotulo()),
                    signo: e.signo().into(),
                    con_color: e.tipo().is_some_and(catalogo::lleva_color) || *e == Entrada::Kit,
                })
                .collect(),
        })
        .collect()
}

/// Los seis colores de las piezas.
#[uniffi::export]
pub fn colores_de_piezas() -> Vec<ColorDePiezaMac> {
    [
        ColorDePieza::Amarillo,
        ColorDePieza::Menta,
        ColorDePieza::Cielo,
        ColorDePieza::Coral,
        ColorDePieza::Lila,
        ColorDePieza::Naranja,
    ]
    .into_iter()
    .map(|c| ColorDePiezaMac {
        palabra: c.palabra().into(),
        fuerte: c.fuerte().into(),
        pastel: c.pastel().into(),
    })
    .collect()
}

fn fecha_corta(t: &pindesk_store::idioma::Catalogo) -> String {
    let ms = crate::ahora_ms();
    let (_, mes, dia) = pindesk_ui::fecha_y_hora::fecha_de(ms.div_euclid(86_400_000));
    format!("{dia} {}", t.t(&format!("fecha-mes-{mes}")))
}

#[uniffi::export]
impl EditorLienzo {
    /// **Pone la pieza `palabra`** del color `color`, centrada en lo que se
    /// ve (`x0, y0, x1, y1`, en unidades del lienzo), como «Poner» del panel
    /// de Windows y del movil; queda elegida, lista para moverla. Las de dos
    /// toques (el bocadillo, la flecha curva) se ponen con su forma de
    /// fabrica en el centro. `false` si la palabra no es de ninguna pieza.
    #[allow(clippy::too_many_arguments)]
    pub fn poner_pieza(
        &self,
        palabra: String,
        color: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        textos: Arc<CatalogoDeTextos>,
    ) -> bool {
        let Some(entrada) = Entrada::de_palabra(&palabra) else {
            return false;
        };
        let t = textos.catalogo();
        let tr = |k: &str| t.t(k);
        let color = ColorDePieza::de(Some(&color));
        let mut mano = ManoDePiezas::default();
        mano.zona_visible = Some(Caja {
            x1: x0.min(x1) as f64,
            y1: y0.min(y1) as f64,
            x2: x0.max(x1) as f64,
            y2: y0.max(y1) as f64,
        });
        if entrada == Entrada::Nube {
            mano.coger_nube();
        } else {
            let receta = catalogo::de_fabrica(entrada, color, &tr, &fecha_corta(t));
            let acta = (entrada == Entrada::Kit).then(|| catalogo::acta_de_fabrica(color, &tr));
            mano.coger(receta, acta);
        }
        let puestos = self.poner_con_mano(mano, x0, y0, x1, y1);
        !puestos.is_empty()
    }
}

// ------------------------------------------------------------------ los favoritos

/// Dentro de la carpeta del chat «Asistente», donde la deja la sincro del
/// movil (Windows `piezas_favoritas.rs`).
const EN_EL_CHAT: &str = "android/pins/draw/piezas-favoritas.json";
const RUTA_PORTATIL: &str = "pixpin:files/pins/draw/piezas-favoritas.json";

/// Un favorito de la galeria de piezas.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FavoritoDePieza {
    pub id: String,
    pub nombre: String,
    pub signo: String,
}

impl Nucleo {
    fn ruta_de_favoritos(&self) -> Result<(std::path::PathBuf, std::path::PathBuf, String, String), crate::ErrorNucleo> {
        let aparato = self.identidad()?.yo.codigo();
        let (chat, carpeta) = crate::automatizaciones::chat_del_asistente(self.ruta(), &aparato, crate::ahora_ms())?;
        Ok((carpeta.join(EN_EL_CHAT), carpeta, chat, aparato))
    }

    /// Pone (una vez) el mensaje ARCHIVO que hace viajar el fichero.
    fn senalar_favoritos(&self, carpeta: &std::path::Path, chat: &str, aparato: &str) -> std::io::Result<()> {
        use pindesk_proyecto::cuaderno;
        use pindesk_motor2d::piezas::favoritos as fav;
        let c = cuaderno::Cuaderno::leer_de(carpeta).unwrap_or_default();
        if c.mensajes.iter().any(|m| m.id == fav::ID_MENSAJE) {
            return Ok(());
        }
        let numero = c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1;
        let bytes = std::fs::metadata(carpeta.join(EN_EL_CHAT)).map(|m| m.len() as i64).unwrap_or(0);
        let mut m = cuaderno::Mensaje::adjunto(
            cuaderno::Clase::Archivo,
            "piezas-favoritas.json",
            RUTA_PORTATIL,
            bytes,
            &cuaderno::Sello { cuando: crate::ahora_ms(), numero, aparato: aparato.into(), proyecto: chat.into() },
        );
        m.id = fav::ID_MENSAJE.into();
        m.texto = fav::TEXTO_DEL_MENSAJE.into();
        cuaderno::anadir(carpeta, &m)
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Los favoritos de la galeria de piezas** (Windows 9738b5e7): los
    /// que viajan con el chat «Asistente».
    pub fn piezas_favoritas(&self) -> Vec<FavoritoDePieza> {
        use pindesk_motor2d::piezas::favoritos as fav;
        let Ok((ruta, ..)) = self.ruta_de_favoritos() else { return Vec::new() };
        fav::vivos(&fav::leer(&ruta))
            .into_iter()
            .map(|f| FavoritoDePieza {
                nombre: if f.nombre.trim().is_empty() { f.entrada.palabra().into() } else { f.nombre },
                signo: f.entrada.signo().into(),
                id: f.id,
            })
            .collect()
    }

    /// **★ Guarda como favorito** la pieza elegida en `editor`, con `nombre`
    /// (vacio: sin nombre). `false` si no hay una pieza elegida.
    pub fn guardar_pieza_favorita(&self, editor: Arc<EditorLienzo>, nombre: String) -> bool {
        use pindesk_motor2d::piezas::{en_escena, favoritos as fav};
        let elegidos = editor.elegidos();
        let Some(p) = editor.con_la_escena(|e, _| en_escena::marcada(e, &elegidos)) else { return false };
        let entrada = Entrada::del_tipo(p.receta.tipo).unwrap_or(Entrada::Nota);
        let Ok((ruta, carpeta, chat, aparato)) = self.ruta_de_favoritos() else { return false };
        if let Some(d) = ruta.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let hecho = fav::guardar(&ruta, fav::nuevo(entrada, &p.receta, &nombre, crate::ahora_ms()));
        if hecho {
            let _ = self.senalar_favoritos(&carpeta, &chat, &aparato);
        }
        hecho
    }

    /// Quita un favorito (queda la marca, para que no resucite al juntar).
    pub fn borrar_pieza_favorita(&self, id: String) -> bool {
        use pindesk_motor2d::piezas::favoritos as fav;
        let Ok((ruta, ..)) = self.ruta_de_favoritos() else { return false };
        fav::borrar(&ruta, &id, crate::ahora_ms())
    }

    /// **Pone el favorito `id`** centrado en lo que se ve, como una pieza.
    #[allow(clippy::too_many_arguments)]
    pub fn poner_pieza_favorita(&self, editor: Arc<EditorLienzo>, id: String, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        use pindesk_motor2d::piezas::favoritos as fav;
        let Ok((ruta, ..)) = self.ruta_de_favoritos() else { return false };
        let Some(f) = fav::vivos(&fav::leer(&ruta)).into_iter().find(|f| f.id == id) else { return false };
        editor.poner_receta(f.receta, x0, y0, x1, y1)
    }
}

impl EditorLienzo {
    /// Pone `receta` centrada en `x0..x1, y0..y1` y la deja elegida.
    fn poner_receta(&self, receta: pindesk_motor2d::piezas::Receta, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let mut mano = ManoDePiezas::default();
        mano.zona_visible = Some(Caja {
            x1: x0.min(x1) as f64,
            y1: y0.min(y1) as f64,
            x2: x0.max(x1) as f64,
            y2: y0.max(y1) as f64,
        });
        mano.coger(receta, None);
        !self.poner_con_mano(mano, x0, y0, x1, y1).is_empty()
    }

    /// Lo que hay en `mano`, centrado en lo que se ve; las de dos toques (el
    /// bocadillo, la flecha curva), de lado a lado del centro.
    fn poner_con_mano(&self, mut mano: ManoDePiezas, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<u64> {
        let ahora = crate::ahora_ms();
        self.con_la_escena_y_seleccion(|escena| {
            let k = escala::de_la_escena(escena);
            let toque = match mano.poner_a_la_vista(escena, k, &construir::medidor_real, ahora) {
                Some(t) => t,
                None => {
                    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    let a = pindesk_motor2d::Punto2::nuevo(cx - 80.0, cy + 40.0);
                    let b = pindesk_motor2d::Punto2::nuevo(cx + 80.0, cy - 40.0);
                    mano.tocar(escena, a, k, &[], &construir::medidor_real, ahora);
                    mano.tocar(escena, b, k, &[], &construir::medidor_real, ahora)
                }
            };
            match toque {
                Toque::Puesto { ids, .. } => ids,
                _ => Vec::new(),
            }
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_pieza_se_pone_en_lo_que_se_ve_y_queda_elegida() {
        let dir = std::env::temp_dir().join(format!("pixpin-piezas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("l.excalidraw");
        let ed = EditorLienzo::de_fichero(ruta.display().to_string(), true).unwrap();
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        assert!(ed.poner_pieza("nota".into(), "menta".into(), 0.0, 0.0, 800.0, 600.0, t()));
        assert!(ed.cuantos_elementos() > 1, "una pieza son varios elementos");
        assert!(ed.cuantos_elegidos() > 0);
        let caja = ed.caja().unwrap();
        assert!(caja.x0 >= 0.0 && caja.x1 <= 800.0 && caja.y0 >= 0.0 && caja.y1 <= 600.0, "{caja:?}");
        // La flecha curva, de dos toques, tambien.
        assert!(ed.poner_pieza("flecha".into(), "coral".into(), 0.0, 0.0, 800.0, 600.0, t()));
        // Caso negativo: lo que no es una pieza no pone nada.
        let n = ed.cuantos_elementos();
        assert!(!ed.poner_pieza("patata".into(), "menta".into(), 0.0, 0.0, 800.0, 600.0, t()));
        assert_eq!(ed.cuantos_elementos(), n);
        assert_eq!(panel_de_piezas(t()).len(), 5);
        // ★: la nota elegida a la galeria, y de vuelta al lienzo.
        let n = Nucleo::abrir(dir.join("datos").display().to_string(), "Mac".into()).unwrap();
        assert!(n.guardar_pieza_favorita(ed.clone(), "Mi flecha".into()), "la flecha recien puesta esta elegida");
        let favs = n.piezas_favoritas();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].nombre, "Mi flecha");
        let antes = ed.cuantos_elementos();
        assert!(n.poner_pieza_favorita(ed.clone(), favs[0].id.clone(), 0.0, 0.0, 800.0, 600.0));
        assert!(ed.cuantos_elementos() > antes);
        assert!(n.borrar_pieza_favorita(favs[0].id.clone()));
        assert!(n.piezas_favoritas().is_empty(), "caso negativo: borrado ya no sale");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
