//! **Las figuras propias, «Mías»** (Windows cb9ffa39 y 72a42b25, Android
//! 9d8453b7 y 4813c2ee): PNG en `figuras-propias/` de la raiz de datos, que
//! viajan por Wi-Fi con el paso «figuras» de la sincro (las altas y, con su
//! lapida, las bajas). Lo que llega con transparencia se guarda tal cual; lo
//! opaco pasa por el taller: recuadro, lazo, quitar el fondo o solo las
//! lineas, y el pincel. Todo lo decide `pindesk_motor2d::figuras_propias`;
//! Swift solo pinta el taller y manda lo elegido.

use pindesk_codec::imagen::{self as img, ImagenRgba};
use pindesk_motor2d::figuras_propias::{libreria, recortes};

use crate::{ErrorNucleo, Nucleo};

/// Una figura de «Mías», la ultima primero.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FiguraPropia {
    pub id: String,
    pub ruta: String,
    pub cuando: i64,
}

impl From<libreria::Figura> for FiguraPropia {
    fn from(f: libreria::Figura) -> Self {
        FiguraPropia {
            id: f.id,
            ruta: f.ruta.display().to_string(),
            cuando: f.cuando,
        }
    }
}

/// Una imagen en RGBA (sin premultiplicar) para el taller.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImagenDelTaller {
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
    /// Si algun pixel no es opaco: ya es una figura (se guarda tal cual).
    pub con_transparencia: bool,
}

/// Lo que se hace a toda la imagen en el taller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EfectoDelTaller {
    Ninguno,
    QuitarFondo,
    SoloLineas,
}

/// Un punto en fracciones de la imagen (0..1).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct PuntoDelTaller {
    pub x: f64,
    pub y: f64,
}

/// Un trazo del pincel: borra o devuelve lo que habia.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TrazoDelTaller {
    pub puntos: Vec<PuntoDelTaller>,
    /// En fraccion del lado mayor.
    pub radio: f64,
    pub restaurar: bool,
}

/// **Todo lo elegido en el taller**, combinable (`AjustesDeFigura`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AjustesDelTaller {
    pub lazo: Option<Vec<PuntoDelTaller>>,
    /// El recuadro: x1, y1, x2, y2 en fracciones.
    pub recorte: Vec<f64>,
    pub efecto: EfectoDelTaller,
    pub tolerancia: u32,
    pub fuerza: u32,
    pub trazos: Vec<TrazoDelTaller>,
}

impl From<&AjustesDelTaller> for recortes::AjustesDeFigura {
    fn from(a: &AjustesDelTaller) -> Self {
        let r = match a.recorte.as_slice() {
            [x1, y1, x2, y2] => recortes::RecorteEnFracciones::default().con(*x1, *y1, *x2, *y2),
            _ => recortes::RecorteEnFracciones::default(),
        };
        let pares = |v: &[PuntoDelTaller]| v.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>();
        recortes::AjustesDeFigura {
            lazo: a.lazo.as_deref().filter(|l| l.len() >= 3).map(pares),
            recorte: r,
            efecto: match a.efecto {
                EfectoDelTaller::Ninguno => recortes::EfectoDeFigura::Ninguno,
                EfectoDelTaller::QuitarFondo => recortes::EfectoDeFigura::QuitarFondo,
                EfectoDelTaller::SoloLineas => recortes::EfectoDeFigura::SoloLineas,
            },
            tolerancia: a.tolerancia,
            fuerza: a.fuerza,
            color_de_linea: None,
            trazos: a
                .trazos
                .iter()
                .map(|t| recortes::TrazoDeRetoque {
                    puntos: pares(&t.puntos),
                    radio: t.radio,
                    restaurar: t.restaurar,
                })
                .collect(),
        }
    }
}

fn mapa_de(i: &ImagenDelTaller) -> Result<recortes::Mapa, ErrorNucleo> {
    recortes::Mapa::de_rgba(i.ancho as usize, i.alto as usize, &i.rgba).ok_or_else(|| ErrorNucleo::Argumento {
        detalle: "la imagen no cuadra con sus medidas".into(),
    })
}

fn del_mapa(m: &recortes::Mapa) -> ImagenDelTaller {
    ImagenDelTaller {
        ancho: m.ancho as u32,
        alto: m.alto as u32,
        rgba: m.a_rgba(),
        con_transparencia: m.con_transparencia(),
    }
}

fn error(e: impl std::fmt::Display) -> ErrorNucleo {
    ErrorNucleo::Argumento { detalle: e.to_string() }
}

/// **Una imagen para el taller** desde sus bytes (un fichero, el
/// portapapeles): derecha por su EXIF y reducida a `LADO_MAXIMO`.
#[uniffi::export]
pub fn imagen_para_el_taller(bytes: Vec<u8>) -> Result<ImagenDelTaller, ErrorNucleo> {
    let i = img::cargar_bytes(&bytes).map_err(error)?;
    let m = recortes::Mapa::de_rgba(i.ancho as usize, i.alto as usize, &i.pixeles)
        .ok_or_else(|| error("imagen vacia"))?;
    let (w, h) = recortes::medida_reducida(m.ancho, m.alto, recortes::LADO_MAXIMO);
    let m = if (w, h) == (m.ancho, m.alto) { m } else { recortes::reducir(&m, w, h) };
    Ok(del_mapa(&m))
}

/// **Lo que sale del taller** con `ajustes` (sin el margen transparente).
#[uniffi::export]
pub fn procesar_en_el_taller(original: ImagenDelTaller, ajustes: AjustesDelTaller) -> Result<ImagenDelTaller, ErrorNucleo> {
    let m = mapa_de(&original)?;
    let r = recortes::procesar(&m, &(&ajustes).into());
    Ok(del_mapa(&r.mapa))
}

#[uniffi::export]
impl Nucleo {
    /// **Las figuras de «Mías»**, la ultima primero.
    pub fn figuras_propias(&self) -> Vec<FiguraPropia> {
        libreria::todas(&libreria::carpeta(self.ruta()))
            .into_iter()
            .map(FiguraPropia::from)
            .collect()
    }

    /// **Guarda una figura** desde los bytes de un PNG con transparencia que
    /// ya cabe (tal cual, byte a byte) o desde lo que salio del taller. Si
    /// ya habia una igual, devuelve esa.
    pub fn guardar_figura_propia(
        &self,
        png: Option<Vec<u8>>,
        imagen: Option<ImagenDelTaller>,
    ) -> Result<FiguraPropia, ErrorNucleo> {
        let bytes = match (png, imagen) {
            (Some(b), _) if libreria::es_png(&b) => b,
            (_, Some(i)) => img::codificar_png(&ImagenRgba {
                ancho: i.ancho,
                alto: i.alto,
                pixeles: i.rgba,
            })
            .map_err(error)?,
            _ => return Err(error("ni PNG ni imagen")),
        };
        let (f, _) = libreria::guardar_png(&libreria::carpeta(self.ruta()), &bytes, crate::ahora_ms())?;
        Ok(f.into())
    }

    /// Borra una figura de «Mías» (y, al sincronizar, de los demas).
    pub fn borrar_figura_propia(&self, id: String) -> bool {
        libreria::borrar(&libreria::carpeta(self.ruta()), &id)
    }
}

/// **Una foto para poner sobre la pagina** («Foto», Windows cb9ffa39): un
/// PNG derecho por su EXIF y con su lado mayor a 2048 px como mucho.
#[uniffi::export]
pub fn foto_para_poner(ruta: String) -> Result<Vec<u8>, ErrorNucleo> {
    use pindesk_motor2d::figuras_propias::foto::LADO_DE_FOTO;
    let i = img::cargar(std::path::Path::new(&ruta)).map_err(error)?;
    let (w, h) = recortes::medida_reducida(i.ancho as usize, i.alto as usize, LADO_DE_FOTO);
    let i = if (w as u32, h as u32) == (i.ancho, i.alto) {
        i
    } else {
        img::redimensionar(i, w as u32, h as u32).map_err(error)?
    };
    img::codificar_png(&i).map_err(error)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(ancho: u32, alto: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> ImagenDelTaller {
        let mut rgba = Vec::new();
        for y in 0..alto {
            for x in 0..ancho {
                rgba.extend_from_slice(&f(x, y));
            }
        }
        ImagenDelTaller { ancho, alto, rgba, con_transparencia: false }
    }

    #[test]
    fn el_taller_quita_el_fondo_y_la_figura_se_guarda_una_vez() {
        let r = std::env::temp_dir().join(format!("pixpin-mias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        // Un cuadrado rojo sobre blanco.
        let i = imagen(40, 40, |x, y| {
            if (10..30).contains(&x) && (10..30).contains(&y) { [220, 0, 0, 255] } else { [255, 255, 255, 255] }
        });
        let a = AjustesDelTaller {
            lazo: None,
            recorte: vec![0.0, 0.0, 1.0, 1.0],
            efecto: EfectoDelTaller::QuitarFondo,
            tolerancia: 30,
            fuerza: 50,
            trazos: vec![],
        };
        let hecha = procesar_en_el_taller(i, a).unwrap();
        assert!(hecha.con_transparencia || hecha.ancho < 40, "{}x{}", hecha.ancho, hecha.alto);
        let f = n.guardar_figura_propia(None, Some(hecha.clone())).unwrap();
        let otra = n.guardar_figura_propia(None, Some(hecha)).unwrap();
        assert_eq!(f.id, otra.id, "la misma no se duplica");
        assert_eq!(n.figuras_propias().len(), 1);
        assert!(n.borrar_figura_propia(f.id.clone()));
        assert!(n.figuras_propias().is_empty());
        // Caso negativo: un id con ruta no borra nada.
        assert!(!n.borrar_figura_propia("../x".into()));
        let _ = std::fs::remove_dir_all(&r);
    }
}

/// **La figura vectorial de «Mías» en pixeles** (Windows
/// `figura_vectorial::reserva_a_lado`, Android `94caf066`): lo tomado de un
/// PDF se guarda como el SVG propio de la libreria; el Mac lo pinta a la
/// medida que se va a ver (`lado`, el lado mayor en px, hasta 2048) para que
/// salga nitido en la miniatura y al ponerlo. `None` si no es un SVG que se
/// sepa pintar.
#[uniffi::export]
pub fn png_de_figura_vectorial(ruta: String, lado: u32) -> Option<Vec<u8>> {
    use pindesk_motor2d::figuras_propias::vectorial;
    let bytes = std::fs::read(&ruta).ok()?;
    if bytes.len() > vectorial::MAX_BYTES || !vectorial::es_svg(&bytes) {
        return None;
    }
    let d = vectorial::leer(std::str::from_utf8(&bytes).ok()?)?;
    let lado = f64::from(lado.clamp(1, vectorial::LADO_DE_RESERVA));
    let ancho = if d.ancho >= d.alto { lado } else { lado * d.ancho / d.alto.max(1e-9) };
    let decodificar = |b: &[u8]| pindesk_codec::imagen::cargar_bytes(b).ok().map(|i| (i.ancho, i.alto, i.pixeles));
    let (w, h, px) = vectorial::rasterizar(&d, (ancho.round() as u32).max(1), &decodificar)?;
    pindesk_codec::imagen::codificar_png(&pindesk_codec::ImagenRgba { ancho: w, alto: h, pixeles: px }).ok()
}

#[cfg(test)]
mod pruebas_vectorial {
    #[test]
    fn la_figura_vectorial_se_pinta_a_la_medida_pedida() {
        let d = std::env::temp_dir().join(format!("pixpin-figura-vectorial-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let svg = d.join("f.svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" width="200" height="100"><path d="M0 0 L200 0 L200 100 Z" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        let png = super::png_de_figura_vectorial(svg.display().to_string(), 400).expect("se pinta");
        let i = pindesk_codec::imagen::cargar_bytes(&png).unwrap();
        assert_eq!((i.ancho, i.alto), (400, 200), "el lado mayor, con su proporcion");
        // Caso negativo: lo que no es un SVG no se pinta.
        let png_falso = d.join("g.svg");
        std::fs::write(&png_falso, b"no soy un svg").unwrap();
        assert!(super::png_de_figura_vectorial(png_falso.display().to_string(), 400).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
