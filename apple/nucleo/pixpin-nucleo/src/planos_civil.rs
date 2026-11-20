//! **Lo de Civil 3D y las presentaciones del plano en el Mac** (Windows
//! 0.24.2–0.24.3, Android 0.236–0.237): al abrir un DWG/DXF se lee una vez
//! mas (de fondo) lo que no va en el plano por capas: las presentaciones con
//! algo dibujado, el sistema de coordenadas (GEODATA), los puntos COGO y la
//! IMAGE de la ortofoto. Las cuentas son de `pindesk_cad::civil`,
//! `pindesk_cad::ortofoto` (con el lector propio de ECW) y
//! `pindesk_geom::civil`, las mismas que Windows.

use std::path::{Path, PathBuf};

use pindesk_cad::civil::LoCivil;
use pindesk_cad::ortofoto::{self, Resultado};

use crate::Nucleo;
use crate::textos::CatalogoDeTextos;

/// Un punto COGO (numero y coordenadas del dibujo).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoCogoMac {
    pub numero: i64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// **Lo de mas del plano**: sus presentaciones y lo de Civil 3D.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ExtrasDelPlano {
    pub presentaciones: Vec<String>,
    /// El codigo CS-MAP (`UTM84-19S`) y el datum, si lo hay.
    pub sistema: Option<String>,
    pub datum: Option<String>,
    /// «WGS 84 / UTM zona 19S», si es un sistema conocido.
    pub sistema_nombre: Option<String>,
    /// `$INSUNITS`.
    pub unidades: i32,
    pub puntos: Vec<PuntoCogoMac>,
    /// Si trae una IMAGE (la ortofoto).
    pub con_ortofoto: bool,
    /// Todo lo de Civil, en JSON (para pedir la ortofoto sin leer otra vez).
    pub civil: String,
}

/// **La ortofoto leida**: RGBA reducida y sus cuatro esquinas en el dibujo
/// (arriba-izquierda, arriba-derecha, abajo-derecha, abajo-izquierda;
/// coordenadas absolutas, `x0 y0 x1 y1...`), o por que no.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OrtofotoDelPlano {
    pub rgba: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    pub esquinas: Vec<f64>,
    /// Sin imagen: lo que se dice (ya en el idioma de la app).
    pub aviso: Option<String>,
}

#[uniffi::export]
impl Nucleo {
    /// **Las presentaciones y lo de Civil 3D** de un DWG/DXF. Bloquea (lee
    /// el plano otra vez): Swift lo llama de fondo.
    pub fn extras_del_plano(
        &self,
        ruta: String,
        textos: std::sync::Arc<CatalogoDeTextos>,
    ) -> ExtrasDelPlano {
        let Ok(doc) = pindesk_cad::leer::leer(Path::new(&ruta)) else {
            return ExtrasDelPlano {
                presentaciones: Vec::new(),
                sistema: None,
                datum: None,
                sistema_nombre: None,
                unidades: 0,
                puntos: Vec::new(),
                con_ortofoto: false,
                civil: String::new(),
            };
        };
        let presentaciones = pindesk_cad::presentaciones::nombres(&doc);
        let civil = LoCivil::de_dibujo(&doc).unwrap_or_default();
        let zona = textos.t("civil-zona".into());
        ExtrasDelPlano {
            presentaciones,
            sistema: civil.sistema.clone(),
            datum: civil.datum.clone(),
            sistema_nombre: civil.sistema_del_dibujo().map(|s| s.nombre(&zona)),
            unidades: civil.unidades,
            puntos: civil
                .puntos
                .iter()
                .map(|p| PuntoCogoMac {
                    numero: p.numero,
                    x: p.x,
                    y: p.y,
                    z: p.z,
                })
                .collect(),
            con_ortofoto: civil.imagen_principal().is_some(),
            civil: civil.a_json(),
        }
    }

    /// **La ortofoto del plano** (bloquea): la IMAGE mas grande, buscada
    /// junto al plano (y en la cache, reducida). `None`: no hay IMAGE.
    pub fn ortofoto_del_plano(
        &self,
        ruta: String,
        civil: String,
        transparente: bool,
        textos: std::sync::Arc<CatalogoDeTextos>,
    ) -> Option<OrtofotoDelPlano> {
        let civil = LoCivil::de_json(&civil);
        let plano = PathBuf::from(&ruta);
        let raices: Vec<PathBuf> = plano
            .parent()
            .map(|p| vec![p.to_path_buf()])
            .unwrap_or_default();
        let nombre = plano.file_stem().map(|s| s.to_string_lossy().to_string());
        let cache = self.ruta().join("cache").join("ortofotos");
        let _ = std::fs::create_dir_all(&cache);
        let r = ortofoto::preparar(
            &civil,
            nombre.as_deref(),
            &raices,
            &[],
            Some(&cache),
            transparente,
        )?;
        let con = |clave: &str, k: &str, v: String| {
            textos.con_argumentos(
                clave.into(),
                std::collections::HashMap::from([(k.to_string(), v)]),
            )
        };
        let sin = |aviso: String| OrtofotoDelPlano {
            rgba: Vec::new(),
            ancho: 0,
            alto: 0,
            esquinas: Vec::new(),
            aviso: Some(aviso),
        };
        Some(match r {
            Resultado::Hecha(l) => OrtofotoDelPlano {
                rgba: l.rgba,
                ancho: l.ancho,
                alto: l.alto,
                esquinas: l.esquinas.iter().flat_map(|p| [p[0], p[1]]).collect(),
                aviso: None,
            },
            Resultado::SinLeer { extension, nombre } => sin(con(
                if extension == "ecw" {
                    "civil-ortofoto-ecw-v3"
                } else {
                    "civil-ortofoto-jp2"
                },
                "nombre",
                nombre,
            )),
            Resultado::NoEsta { nombre } => sin(con("civil-ortofoto-no-esta", "nombre", nombre)),
            Resultado::Rota { motivo } => sin(con("civil-ortofoto-rota", "motivo", motivo)),
        })
    }
}

/// **Latitud y longitud** (WGS84, grados) de un punto del dibujo con su
/// sistema (`sistema` y `datum` de [`ExtrasDelPlano`]). `None` sin sistema
/// conocido.
#[uniffi::export]
pub fn geograficas_del_plano(
    sistema: String,
    datum: Option<String>,
    unidades: i32,
    x: f64,
    y: f64,
) -> Option<Vec<f64>> {
    let s = pindesk_geom::civil::Sistema::de_id(&sistema, datum.as_deref())?;
    pindesk_geom::civil::geograficas(&s, x, y, unidades).map(|g| g.to_vec())
}
