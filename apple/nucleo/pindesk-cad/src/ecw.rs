//! **Las ortofotos ECW** (Android 0.237, `planos/civil/OrtofotoDelPlano.kt`
//! con `EcwAbierto`): un ECW de las versiones 1 y 2 (las de Metashape, Global
//! Mapper y GDAL) se lee con el lector propio (`librerias/lector-ecw`, sala
//! limpia): de su piramide, la resolucion mas grande que cabe en el lado
//! pedido (sin reescalar: cada nivel es la mitad del siguiente), leyendo del
//! archivo solo los bloques de ese nivel. Su georreferencia sale de la
//! cabecera (origen y celda, desde la esquina del pixel, la de GDAL); si no
//! dice nada util (RAW o LOCAL con celda 1 y origen 0) quien lo pide prueba el
//! world file (`.eww`, `.wld`) o el marco de la IMAGE.
//!
//! ECW no guarda mascara: el fondo de fuera de la ortofoto (blanco o negro
//! exactos en las esquinas, [`lector_ecw::Ecw::fondo_probable`]) puede salir
//! transparente. ECW v3 (SDK 5, 2012+) aun no: [`Fallo::NoSoportado`] con su
//! version, y quien lo pide busca la misma exportada en otro formato.
//!
//! Sin Windows: se prueba en Linux.

use std::io::{Read, Seek};
use std::path::Path;

use pindesk_geom::civil::Georreferencia;

/// Un ECW leido reducido.
#[derive(Debug, Clone)]
pub struct Leida {
    /// RGBA por filas, de arriba abajo.
    pub rgba: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    /// Lo que mide la imagen entera.
    pub ancho_completo: u32,
    pub alto_completo: u32,
    /// La de la cabecera, ya a la escala de lo leido (`None`: no dice).
    pub geo: Option<Georreferencia>,
    pub epsg: Option<u32>,
    /// El fondo de fuera de la ortofoto, si se nota (blanco o negro).
    pub fondo: Option<[u8; 3]>,
}

/// Por que no se leyo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Un ECW que este lector no sabe leer: su version (3) o lo que trae.
    NoSoportado { version: Option<u8>, motivo: String },
    /// Roto, cortado, demasiado grande o no es un ECW.
    Roto(String),
}

impl From<lector_ecw::Error> for Fallo {
    fn from(e: lector_ecw::Error) -> Fallo {
        match e {
            lector_ecw::Error::VersionNoSoportada(v) => Fallo::NoSoportado {
                version: Some(v),
                motivo: e.to_string(),
            },
            lector_ecw::Error::NoSoportado(_) => Fallo::NoSoportado {
                version: None,
                motivo: e.to_string(),
            },
            otro => Fallo::Roto(otro.to_string()),
        }
    }
}

/// **La georreferencia de la cabecera de un ECW** como la afin de los SIG
/// (sin giro: ECW no lo guarda), para la imagen entera. `None` si no sirve
/// para colocarla ([`lector_ecw::Georreferencia::es_util`]).
pub fn georreferencia(g: &lector_ecw::Georreferencia) -> Option<Georreferencia> {
    if !g.es_util() {
        return None;
    }
    let a = Georreferencia {
        a: g.celda_x,
        b: 0.0,
        c: g.origen_x,
        d: 0.0,
        e: g.celda_y,
        f: g.origen_y,
    };
    a.valida().then_some(a)
}

/// Lee de `e` la resolucion mas grande de su piramide cuyo lado mayor no
/// pasa de `lado`, con el fondo transparente si `transparente` y se nota.
pub fn leer_de<R: Read + Seek>(
    e: &mut lector_ecw::Ecw<R>,
    lado: u32,
    transparente: bool,
) -> Result<Leida, Fallo> {
    let info = e.info().clone();
    let r = e.resolucion_hasta(lado.max(1));
    let (w, h) = info.tam_resolucion(r);
    // El fondo, de una vista diminuta; si no se puede mirar, sin fondo.
    let fondo = e.fondo_probable().unwrap_or(None);
    let op = lector_ecw::Opciones {
        fondo_transparente: fondo.filter(|_| transparente),
    };
    let rgba = e.leer_rgba(r, 0, 0, w, h, &op)?;
    // La de la imagen entera; lo leido mide w x h: la celda, a su escala en
    // cada eje (los niveles redondean hacia arriba: no siempre la mitad justa).
    let geo = georreferencia(&info.georreferencia).map(|g| {
        let (fx, fy) = (
            info.ancho as f64 / w.max(1) as f64,
            info.alto as f64 / h.max(1) as f64,
        );
        Georreferencia {
            a: g.a * fx,
            e: g.e * fy,
            ..g
        }
    });
    Ok(Leida {
        rgba,
        ancho: w,
        alto: h,
        ancho_completo: info.ancho,
        alto_completo: info.alto,
        geo,
        epsg: info.georreferencia.epsg(),
        fondo,
    })
}

/// Como [`leer_de`], abriendo `archivo`.
pub fn leer(archivo: &Path, lado: u32, transparente: bool) -> Result<Leida, Fallo> {
    let mut e = lector_ecw::Ecw::abrir(archivo)?;
    leer_de(&mut e, lado, transparente)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cabecera(proyeccion: &str, celda: f64, origen: [f64; 2]) -> lector_ecw::Georreferencia {
        lector_ecw::Georreferencia {
            celda_x: celda,
            celda_y: -celda,
            origen_x: origen[0],
            origen_y: origen[1],
            datum: "WGS84".into(),
            proyeccion: proyeccion.into(),
            ..lector_ecw::Georreferencia::por_defecto()
        }
    }

    #[test]
    fn la_cabecera_coloca_la_imagen_desde_la_esquina_del_pixel() {
        let g = georreferencia(&cabecera("SUTM19", 0.05, [500_000.0, 8_000_000.0])).unwrap();
        // La esquina de arriba a la izquierda es el origen; un pixel a la
        // derecha y uno abajo, la celda (el norte baja).
        assert_eq!([g.x(0.0, 0.0), g.y(0.0, 0.0)], [500_000.0, 8_000_000.0]);
        assert!((g.x(1.0, 1.0) - 500_000.05).abs() < 1e-9);
        assert!((g.y(1.0, 1.0) - 7_999_999.95).abs() < 1e-9);
        // Reducida a la mitad, la celda dobla y el origen no se mueve.
        let r = g.reducida(2.0);
        assert!((r.x(1.0, 0.0) - 500_000.1).abs() < 1e-9);
        assert_eq!(r.c, g.c);
    }

    #[test]
    fn sin_georreferencia_util_no_se_inventa() {
        // La de un ECW v1 (RAW, celda 1, origen 0): no dice donde va.
        assert_eq!(
            georreferencia(&lector_ecw::Georreferencia::por_defecto()),
            None
        );
        assert_eq!(georreferencia(&cabecera("LOCAL", 1.0, [0.0, 0.0])), None);
        // Una celda imposible tampoco.
        assert_eq!(
            georreferencia(&cabecera("NUTM18", f64::NAN, [1.0, 2.0])),
            None
        );
        // Caso positivo: LOCAL con otra celda si vale.
        assert!(georreferencia(&cabecera("LOCAL", 0.5, [0.0, 0.0])).is_some());
    }

    /// El ECW sintetico de las pruebas de `lector-ecw` (10 x 7, gris, dos
    /// niveles, origen (1000, 2000) y celda 0,5 en UTM 30 N).
    fn sintetico() -> lector_ecw::Ecw<std::io::Cursor<Vec<u8>>> {
        let t = include_str!("../../../librerias/lector-ecw/tests/sintetico.hex");
        let t: Vec<u8> = t.bytes().filter(u8::is_ascii_hexdigit).collect();
        let b: Vec<u8> = t
            .chunks_exact(2)
            .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
            .collect();
        lector_ecw::Ecw::desde(std::io::Cursor::new(b)).unwrap()
    }

    #[test]
    fn un_ecw_se_lee_reducido_y_cae_en_el_mismo_sitio() {
        let entera = leer_de(&mut sintetico(), 4096, true).unwrap();
        assert_eq!((entera.ancho, entera.alto), (10, 7));
        assert_eq!(entera.rgba.len(), 10 * 7 * 4);
        assert_eq!(entera.epsg, Some(32630));
        let g = entera.geo.unwrap();
        assert_eq!(
            g.esquinas(10, 7),
            [
                [1000.0, 2000.0],
                [1005.0, 2000.0],
                [1005.0, 1996.5],
                [1000.0, 1996.5]
            ]
        );
        // Con un lado de 5: el nivel de 5 x 4 (no se reescala), y sus
        // esquinas caen donde las de la entera.
        let reducida = leer_de(&mut sintetico(), 5, false).unwrap();
        assert_eq!((reducida.ancho, reducida.alto), (5, 4));
        assert_eq!((reducida.ancho_completo, reducida.alto_completo), (10, 7));
        let r = reducida.geo.unwrap().esquinas(5, 4);
        for (a, b) in r.iter().zip(g.esquinas(10, 7)) {
            assert!(
                (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9,
                "{r:?}"
            );
        }
        // Ni la mas pequena cabe en 1: la mas pequena (3 x 2).
        let minima = leer_de(&mut sintetico(), 1, false).unwrap();
        assert_eq!((minima.ancho, minima.alto), (3, 2));
    }

    #[test]
    fn un_archivo_que_no_es_ecw_es_roto_y_no_un_v3() {
        let d = std::env::temp_dir().join(format!("pindesk-ecw-{}", std::process::id()));
        std::fs::write(&d, b"no es un ecw: solo texto").unwrap();
        let f = leer(&d, 4096, true).unwrap_err();
        assert!(matches!(f, Fallo::Roto(_)), "{f:?}");
        let _ = std::fs::remove_file(&d);
        // Un v3 se dice con su version.
        assert_eq!(
            Fallo::from(lector_ecw::Error::VersionNoSoportada(3)),
            Fallo::NoSoportado {
                version: Some(3),
                motivo: lector_ecw::Error::VersionNoSoportada(3).to_string()
            }
        );
    }
}
