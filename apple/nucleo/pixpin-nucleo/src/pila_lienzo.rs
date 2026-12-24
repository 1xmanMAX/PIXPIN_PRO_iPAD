//! **Mandar fotos y texto a un lienzo por su nombre** (`pila_lienzo.rs` de
//! Windows, 17-oct-2026; el usuario: «poder ingresar o mandar directamente
//! fotos y texto a un canvas con solo saber su nombre, que sea igual que
//! mandarle a un chat, y que se vayan apilando para que luego pueda
//! organizarlos»). Es el pedido `al_lienzo` (`pindesk://`, Atajos, la
//! consola).
//!
//! - **Se apilan**: cada cosa va debajo de la anterior que llego, en una
//!   columna a la derecha de lo que ya habia ([`sitio_en_la_pila`]), y nunca
//!   encima de nada. Lo apilado se reconoce por su id (`pila-…`), que viaja
//!   con el `.excalidraw`: la pila sigue igual tras cerrar y abrir.
//! - **En vivo si esta abierto**: en el Mac la escena del editor abierto es
//!   de Rust ([`crate::editor`]), asi que lo mandado entra en ella con su
//!   cerrojo, como lo del asistente, y Swift repinta; si no esta abierto, se
//!   abre un editor sobre el fichero, se apila y se guarda. Las dos con las
//!   piezas de siempre: la foto como una pegada (`meter_png`) y el texto con
//!   `Gesto::pegar_texto`.

use pindesk_motor2d::Escena;
use pindesk_motor2d::elemento::Elemento;
use pindesk_motor2d::vector::Punto2;
use pindesk_proyecto::{almacen, cuaderno};

use crate::editor::EditorLienzo;
use crate::editor_imagenes::{elemento_imagen, medidas_png};
use crate::lienzo::ImagenDelLienzo;
use crate::{ErrorNucleo, Nucleo};

/// El principio del id de lo apilado.
pub const PREFIJO: &str = "pila-";
/// Lo mas ancho que entra una foto o un texto en la pila.
pub const ANCHO_COLUMNA: f32 = 480.0;
/// Entre dos cosas de la pila.
pub const HUECO: f32 = 24.0;
/// Entre lo que ya habia y la columna nueva.
pub const AIRE_COLUMNA: f32 = 80.0;

fn es_de_la_pila(e: &Elemento) -> bool {
    e.extras.id_de_fichero.as_deref().is_some_and(|i| i.starts_with(PREFIJO))
}

fn finita(c: (f32, f32, f32, f32)) -> bool {
    [c.0, c.1, c.2, c.3].iter().all(|v| v.is_finite())
}

/// **Donde va lo siguiente de la pila** (su esquina de arriba a la
/// izquierda), de tamano `tam`: debajo de lo ultimo apilado o, la primera
/// vez, en una columna a la derecha de todo; bajando hasta que no pise nada.
/// `excepto`: un elemento que no cuenta (el que se esta colocando).
pub fn sitio_en_la_pila(escena: &Escena, tam: (f32, f32), excepto: Option<u64>) -> (f32, f32) {
    let (w, h) = (tam.0.max(1.0), tam.1.max(1.0));
    let cajas: Vec<(f32, f32, f32, f32)> = escena
        .visibles()
        .filter(|e| Some(e.id) != excepto)
        .map(Elemento::caja)
        .filter(|c| finita(*c))
        .collect();
    let ultima = escena
        .visibles()
        .filter(|e| Some(e.id) != excepto && es_de_la_pila(e))
        .last()
        .map(Elemento::caja)
        .filter(|c| finita(*c));
    let (x, mut y) = match ultima {
        Some(u) => (u.0, u.3 + HUECO),
        None => match cajas
            .iter()
            .copied()
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
        {
            Some(t) => (t.2 + AIRE_COLUMNA, t.1),
            None => (0.0, 0.0),
        },
    };
    for _ in 0..10_000 {
        let estorba = cajas
            .iter()
            .filter(|c| {
                c.0 < x + w + HUECO / 2.0 && c.2 > x - HUECO / 2.0 && c.1 < y + h + HUECO / 2.0 && c.3 > y - HUECO / 2.0
            })
            .map(|c| c.3)
            .reduce(f32::max);
        match estorba {
            Some(abajo) => y = abajo + HUECO,
            None => break,
        }
    }
    (x, y)
}

/// El tamano con que entra una foto: el suyo, o reducida a lo ancho de la
/// columna.
pub fn tamano_en_la_pila(ancho: u32, alto: u32) -> (f32, f32) {
    let (w, h) = (ancho.max(1) as f32, alto.max(1) as f32);
    let f = (ANCHO_COLUMNA / w).min(1.0);
    (w * f, h * f)
}

impl EditorLienzo {
    /// **Apila lo enviado en la escena**: las fotos (PNG) una debajo de otra
    /// y el texto debajo, todo en un paso de deshacer. Devuelve las fotos
    /// nuevas (para que Swift las pinte) y cuantas cosas entraron.
    pub(crate) fn apilar(&self, texto: Option<&str>, pngs: &[Vec<u8>], ahora: i64) -> (Vec<ImagenDelLienzo>, usize) {
        let antes = self.tomar().escena.pasos_cerrados();
        let mut n = 0u32;
        let mut id_nuevo = || {
            n += 1;
            format!("{PREFIJO}{ahora:x}-{n}")
        };
        let mut fotos = Vec::new();
        let mut entraron = 0;
        for png in pngs {
            let Some((pw, ph)) = medidas_png(png) else { continue };
            let (w, h) = tamano_en_la_pila(pw, ph);
            let (x, y) = sitio_en_la_pila(&self.tomar().escena, (w, h), None);
            let marca = id_nuevo();
            let hecho = self.meter_png(png, |id_objeto| {
                let mut e = elemento_imagen(id_objeto, x, y, w, h);
                e.extras.id_de_fichero = Some(marca);
                (e, false)
            });
            if let Ok(f) = hecho {
                fotos.push(f);
                entraron += 1;
            }
        }
        if let Some(t) = texto.map(str::trim).filter(|t| !t.is_empty()) {
            let marca = id_nuevo();
            let puesto = self.con_la_escena(|escena, _| {
                let mut g = pindesk_motor2d::gesto::Gesto::nuevo();
                let id = g.pegar_texto(escena, t, Punto2::nuevo(0.0, 0.0), ANCHO_COLUMNA)?;
                let c = escena.buscar(id).map(Elemento::caja).unwrap_or((0.0, 0.0, 1.0, 1.0));
                let (x, y) = sitio_en_la_pila(escena, (c.2 - c.0, c.3 - c.1), Some(id));
                escena.abrir_paso();
                escena.apuntar_edicion(id);
                if let Some(e) = escena.buscar_mut(id) {
                    e.x += x - c.0;
                    e.y += y - c.1;
                    e.extras.id_de_fichero = Some(marca);
                    e.tocar();
                }
                escena.cerrar_paso();
                Some(id)
            });
            if puesto.is_some() {
                entraron += 1;
            }
        }
        self.con_la_escena(|escena, _| {
            if escena.pasos_cerrados().saturating_sub(antes) >= 2 {
                escena.juntar_pasos(antes);
            }
        });
        (fotos, entraron)
    }
}

/// Un lienzo encontrado por su nombre.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LienzoPorNombre {
    pub chat: String,
    pub referencia: String,
    pub nombre: String,
}

/// Lo que paso al mandar.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Apilado {
    /// Si estaba abierto (entro en vivo: Swift repinta y apunta las fotos).
    pub en_vivo: bool,
    /// Cuantas cosas entraron.
    pub cosas: u32,
    /// Las fotos nuevas, para el editor abierto.
    pub fotos: Vec<ImagenDelLienzo>,
}

#[uniffi::export]
impl Nucleo {
    /// **El lienzo que se llama asi**: en `proyecto` si se dice, si no en
    /// todos; el nombre entero gana a uno que solo lo contiene y, a la par,
    /// el mas nuevo.
    pub fn lienzo_por_nombre(&self, nombre: String, proyecto: Option<String>) -> Option<LienzoPorNombre> {
        use crate::asistente::chat as ch;
        let raiz = self.ruta();
        let ids: Vec<String> = match proyecto.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => vec![p.to_string()],
            None => almacen::Indice::leer_si_esta(raiz).ok()?.proyectos.into_iter().map(|f| f.id).collect(),
        };
        let buscado = ch::sin_tildes(nombre.trim());
        let mut mejor: Option<(bool, i64, LienzoPorNombre)> = None;
        for id in ids {
            let Ok(c) = cuaderno::Cuaderno::leer_de(&almacen::carpeta(raiz, &id)) else { continue };
            let Some(i) = ch::lienzo_por_nombre(&c.mensajes, &nombre) else { continue };
            let m = &c.mensajes[i];
            let Some(r) = m.referencia.clone() else { continue };
            let suyo = ch::nombre_de_lienzo(m);
            let exacto = ch::sin_tildes(&suyo) == buscado;
            if mejor.as_ref().is_none_or(|(ex, cuando, _)| (exacto, m.cuando) > (*ex, *cuando)) {
                mejor = Some((exacto, m.cuando, LienzoPorNombre { chat: id, referencia: r, nombre: suyo }));
            }
        }
        mejor.map(|(_, _, l)| l)
    }

    /// **Apila texto y fotos (PNG) en el lienzo `referencia` del chat**: en
    /// el editor abierto si lo esta, si no en su fichero.
    pub fn apilar_en_lienzo(
        &self,
        chat: String,
        referencia: String,
        texto: Option<String>,
        pngs: Vec<Vec<u8>>,
    ) -> Result<Apilado, ErrorNucleo> {
        crate::chats::validar_chat(&chat)?;
        let vacio = texto.as_deref().is_none_or(|t| t.trim().is_empty()) && pngs.is_empty();
        if vacio {
            return Err(ErrorNucleo::Argumento { detalle: "al_lienzo sin texto ni imagenes".into() });
        }
        let ruta = almacen::lienzo(self.ruta(), &chat, &referencia);
        let ahora = crate::ahora_ms();
        if let Some(e) = crate::editor::abierto_de(&ruta) {
            let (fotos, cosas) = e.apilar(texto.as_deref(), &pngs, ahora);
            return Ok(Apilado { en_vivo: true, cosas: cosas as u32, fotos });
        }
        let e = self.editar_lienzo(chat, referencia)?;
        let (_, cosas) = e.apilar(texto.as_deref(), &pngs, ahora);
        e.guardar()?;
        Ok(Apilado { en_vivo: false, cosas: cosas as u32, fotos: Vec::new() })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn png(ancho: u32, alto: u32) -> Vec<u8> {
        let img = pindesk_codec::ImagenRgba { ancho, alto, pixeles: vec![200; (ancho * alto * 4) as usize] };
        pindesk_codec::imagen::codificar_png(&img).unwrap()
    }

    #[test]
    fn lo_mandado_a_un_lienzo_por_su_nombre_se_apila_y_sigue_apilado_al_reabrir() {
        let d = std::env::temp_dir().join(format!("pixpin-nucleo-pila-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let n = Nucleo::abrir(d.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap().id;
        let m = n.crear_lienzo(chat.clone(), Some("Ideas de la fachada".into())).unwrap();
        let l = n.lienzo_por_nombre("ideas de la FACHADA".into(), None).unwrap();
        assert_eq!((l.chat.as_str(), l.referencia.as_str()), (chat.as_str(), m.referencia.as_deref().unwrap()));
        assert_eq!(n.lienzo_por_nombre("fachada".into(), Some(chat.clone())).map(|l| l.nombre), Some("Ideas de la fachada".into()));
        // Caso negativo: un nombre que no esta no se inventa.
        assert_eq!(n.lienzo_por_nombre("cocina".into(), None), None);
        assert!(n.apilar_en_lienzo(chat.clone(), l.referencia.clone(), Some("  ".into()), vec![]).is_err());

        // Cerrado: va al fichero. Una foto ancha se reduce a la columna.
        let a = n.apilar_en_lienzo(chat.clone(), l.referencia.clone(), Some("Primera idea".into()), vec![png(960, 480)]).unwrap();
        assert_eq!((a.en_vivo, a.cosas), (false, 2));
        let e = n.editar_lienzo(chat.clone(), l.referencia.clone()).unwrap();
        let cajas: Vec<(f32, f32, f32, f32)> = {
            let st = e.tomar();
            st.escena.visibles().filter(|x| es_de_la_pila(x)).map(Elemento::caja).collect()
        };
        assert_eq!(cajas.len(), 2, "la foto y el texto, con su marca de la pila");
        assert!((cajas[0].2 - cajas[0].0 - ANCHO_COLUMNA).abs() < 0.5);
        assert!(cajas[1].1 >= cajas[0].3 + HUECO - 0.5, "el texto, debajo de la foto");

        // Abierto: entra en vivo, debajo de lo ultimo apilado, sin pisar.
        let b = n.apilar_en_lienzo(chat.clone(), l.referencia.clone(), None, vec![png(100, 50)]).unwrap();
        assert_eq!((b.en_vivo, b.cosas, b.fotos.len()), (true, 1, 1));
        let st = e.tomar();
        let pila: Vec<_> = st.escena.visibles().filter(|x| es_de_la_pila(x)).map(Elemento::caja).collect();
        assert_eq!(pila.len(), 3);
        assert!(pila[2].1 >= pila[1].3 + HUECO - 0.5);
        assert!((pila[2].0 - pila[0].0).abs() < 0.5, "en la misma columna");
        drop(st);
        let _ = std::fs::remove_dir_all(&d);
    }
}
