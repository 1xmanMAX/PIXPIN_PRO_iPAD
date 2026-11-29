//! **El visor de puntos v2 en el Mac** (Windows `replanteo/visor.rs`,
//! Android 0.255–0.256): la vista 3D (orbita con el raton), el perfil por
//! una seccion trazada en la planta o girada por su azimut, medir de punto
//! a punto y la revision de veredas. Las cuentas son de `pindesk_replanteo`
//! (`tres_d`, `seccion`, `medida`, `vereda`), las mismas que Windows; Swift
//! solo pinta lo que sale de aqui.

use std::sync::Arc;

use pindesk_replanteo::tres_d::{self, Camara, Escena};
use pindesk_replanteo::reglas::Tipo;
use pindesk_replanteo::vereda::{Clase, Dato, Lado, Parametro, Severidad, Zona};

use crate::replanteo::ReplanteoMac;
use crate::textos::CatalogoDeTextos;

/// La camara de la vista 3D: giro e inclinacion (radianes), zoom y
/// desplazamiento en pixeles.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CamaraDePuntos {
    pub giro: f64,
    pub inclinacion: f64,
    pub zoom: f64,
    pub pan_x: f32,
    pub pan_y: f32,
}

impl From<Camara> for CamaraDePuntos {
    fn from(c: Camara) -> Self {
        CamaraDePuntos { giro: c.giro, inclinacion: c.inclinacion, zoom: c.zoom, pan_x: c.pan_x, pan_y: c.pan_y }
    }
}

impl From<CamaraDePuntos> for Camara {
    fn from(c: CamaraDePuntos) -> Self {
        Camara { giro: c.giro, inclinacion: c.inclinacion, zoom: c.zoom, pan_x: c.pan_x, pan_y: c.pan_y }
    }
}

/// La camara de partida (−30° de giro, 35° de inclinacion).
#[uniffi::export]
pub fn camara_de_puntos_inicial() -> CamaraDePuntos {
    Camara::default().into()
}

/// Girada al arrastrar `dx`, `dy` pixeles.
#[uniffi::export]
pub fn camara_de_puntos_girada(c: CamaraDePuntos, dx: f32, dy: f32) -> CamaraDePuntos {
    Camara::from(c).girada(dx, dy).into()
}

/// Acercada por `factor` (la rueda).
#[uniffi::export]
pub fn camara_de_puntos_acercada(c: CamaraDePuntos, factor: f64) -> CamaraDePuntos {
    Camara::from(c).acercada(factor).into()
}

/// Movida `dx`, `dy` pixeles (con ⌥ o el boton derecho).
#[uniffi::export]
pub fn camara_de_puntos_movida(c: CamaraDePuntos, dx: f32, dy: f32) -> CamaraDePuntos {
    Camara::from(c).movida(dx, dy).into()
}

/// Un punto en la pantalla de la vista 3D, con su palo hasta el suelo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoEn3D {
    pub nombre: String,
    pub x: f32,
    pub y: f32,
    /// Donde toca el suelo (la cota mas baja).
    pub suelo_x: f32,
    pub suelo_y: f32,
    /// Lo que se achica con la distancia (1: en el centro).
    pub escala: f64,
    /// El color por cota (`0xRRGGBB`), si se pidio y tiene cota.
    pub color_por_cota: Option<u32>,
    pub con_cota: bool,
}

/// Una raya de la pantalla.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct RayaEn3D {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// **Lo que pinta la vista 3D**: la malla del suelo y los puntos, de lo
/// mas lejano a lo mas cercano.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VistaEn3D {
    pub suelo: Vec<RayaEn3D>,
    /// El paso de la malla, en metros.
    pub paso: f64,
    pub puntos: Vec<PuntoEn3D>,
    pub z_min: f64,
    pub z_max: f64,
}

/// La seccion de ahora en la planta: sus extremos y su azimut (grados).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SeccionEnPlanta {
    pub e0: f64,
    pub n0: f64,
    pub e1: f64,
    pub n1: f64,
    pub azimut: f64,
    /// La banda a cada lado (`None`: todos los puntos).
    pub banda: Option<f64>,
}

/// Un punto en el perfil de la seccion.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoEnSeccion {
    pub nombre: String,
    pub distancia: f64,
    pub desplazamiento: f64,
    pub cota: f64,
}

/// Una medida de la cadena (A→B, B→C...).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MedidaDePuntos {
    pub desde: String,
    pub hasta: String,
    pub horizontal: f64,
    pub inclinada: Option<f64>,
    pub desnivel: Option<f64>,
    /// En %.
    pub pendiente: Option<f64>,
    pub azimut: f64,
}

/// Un hallazgo de la revision de veredas, ya dicho.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HallazgoDeVereda {
    /// `error`, `aviso` o `info`.
    pub severidad: String,
    pub texto: String,
    /// Los puntos que toca (para elegirlos).
    pub puntos: Vec<String>,
    /// «Supone (sin confirmar): …», si se supuso algo.
    pub supone: Option<String>,
}

fn clave_de_clase(c: Clase) -> &'static str {
    match c {
        Clase::VeredaEstrecha => "h-vereda-estrecha",
        Clase::VeredaJusta => "h-vereda-justa",
        Clase::SinEje => "h-sin-eje",
        Clase::SinBorde => "h-sin-borde",
        Clase::PuertaEnterrada => "h-puerta-enterrada",
        Clase::Cochera => "h-cochera",
        Clase::CocheraRampa => "h-cochera-rampa",
        Clase::CocheraEnterrada => "h-cochera-enterrada",
        Clase::CocheraSinPar => "h-cochera-sin-par",
        Clase::TapaSubir => "h-tapa-subir",
        Clase::TapaBajar => "h-tapa-bajar",
        Clase::Reubicar => "h-reubicar",
        Clase::PasoLibre => "h-paso-libre",
        Clase::Bm => "h-bm",
        Clase::BmRepetido => "h-bm-repetido",
        Clase::BmAsignado => "h-bm-asignado",
        Clase::CentroSinEje => "h-centro-sin-eje",
        Clase::Desconocidos => "h-desconocidos",
        Clase::Inferidos => "h-inferidos",
        Clase::CorteRelleno => "h-corte-relleno",
    }
}

fn texto_de_dato(t: &pindesk_store::idioma::Catalogo, d: &Dato) -> String {
    match d {
        Dato::Texto(s) => s.clone(),
        Dato::Zona(z) => t.t(match z {
            Zona::Calzada => "zona-calzada",
            Zona::Cuneta => "zona-cuneta",
            Zona::Sardinel => "zona-sardinel",
            Zona::Vereda => "zona-vereda",
        }),
        Dato::Lado(l) => t.t(match l {
            Lado::Izquierda => "lado-izquierda",
            Lado::Derecha => "lado-derecha",
        }),
        Dato::Tipo(k) => match k {
            Tipo::Poste => t.t("tipo-poste"),
            Tipo::Arbol => t.t("tipo-arbol"),
            Tipo::Grifo => t.t("tipo-grifo"),
            Tipo::Senal => t.t("tipo-senal"),
            Tipo::Buzon => t.t("tipo-buzon"),
            Tipo::CajaAgua => t.t("tipo-caja-agua"),
            Tipo::CajaDesague => t.t("tipo-caja-desague"),
            Tipo::CajaLuz => t.t("tipo-caja-luz"),
            otro => otro.codigos().first().copied().unwrap_or(otro.id()).to_string(),
        },
    }
}

fn clave_de_parametro(p: Parametro) -> &'static str {
    match p {
        Parametro::AlturaSardinel => "sup-altura-sardinel",
        Parametro::Pendiente => "sup-pendiente",
        Parametro::CotaVereda => "sup-cota-vereda",
        Parametro::AnchoCuneta => "sup-ancho-cuneta",
        Parametro::AnchoSardinel => "sup-ancho-sardinel",
        Parametro::Rasante => "sup-rasante",
        Parametro::Tamano => "sup-tamano",
    }
}

#[uniffi::export]
impl ReplanteoMac {
    /// **La vista 3D** de los puntos que se ven, en un lienzo de `ancho` ×
    /// `alto` con la camara `c` y la cota exagerada `exageracion` veces.
    pub fn vista_3d(&self, c: CamaraDePuntos, ancho: f32, alto: f32, exageracion: f64, por_cota: bool) -> VistaEn3D {
        self.con(|e| {
            let ps: Vec<_> = e.puntos().iter().filter(|p| e.se_ve(p)).cloned().collect();
            let escena = Escena::de(&ps);
            let exag = if exageracion > 0.0 { exageracion } else { 1.0 };
            let radio = escena.radio(exag);
            let cam = Camara::from(c);
            let pr = |v: [f64; 3]| tres_d::proyectar(v, &cam, ancho, alto, radio);
            let (_, _, cz) = escena.centro();
            let suelo_z = (escena.z_min - cz) * exag;
            let (paso, malla) = tres_d::malla_del_suelo(&escena, 10);
            let suelo = malla
                .iter()
                .map(|l| {
                    let (a, b) = (pr([l[0], l[1], suelo_z]), pr([l[2], l[3], suelo_z]));
                    RayaEn3D { x0: a.x, y0: a.y, x1: b.x, y1: b.y }
                })
                .collect();
            let mut puntos: Vec<(f64, PuntoEn3D)> = ps
                .iter()
                .map(|p| {
                    let v = escena.relativo_de(p, exag);
                    let a = pr(v);
                    let s = pr([v[0], v[1], suelo_z]);
                    let color = p
                        .cota
                        .filter(|_| por_cota)
                        .map(|z| tres_d::color_de_cota(z, escena.z_min, escena.z_max));
                    (
                        a.hondo,
                        PuntoEn3D {
                            nombre: p.nombre.clone(),
                            x: a.x,
                            y: a.y,
                            suelo_x: s.x,
                            suelo_y: s.y,
                            escala: a.escala,
                            color_por_cota: color,
                            con_cota: p.cota.is_some(),
                        },
                    )
                })
                .collect();
            puntos.sort_by(|a, b| b.0.total_cmp(&a.0));
            VistaEn3D {
                suelo,
                paso,
                puntos: puntos.into_iter().map(|(_, p)| p).collect(),
                z_min: escena.z_min,
                z_max: escena.z_max,
            }
        })
    }

    /// La seccion de ahora (la trazada o, sin trazar, de oeste a este por el
    /// centro), con sus extremos para dibujarla en la planta.
    pub fn seccion_en_planta(&self) -> SeccionEnPlanta {
        self.con(|e| {
            let s = e.seccion_actual();
            let ps = e.puntos();
            let escena = Escena::de(ps);
            let mitad = ((escena.e1 - escena.e0).hypot(escena.n1 - escena.n0) / 2.0).max(1.0);
            let [e0, n0, e1, n1] = s.extremos(mitad);
            SeccionEnPlanta { e0, n0, e1, n1, azimut: s.azimut, banda: e.banda }
        })
    }

    /// **Traza la seccion** de (e0, n0) a (e1, n1). `false` si es un punto.
    pub fn trazar_seccion(&self, e0: f64, n0: f64, e1: f64, n1: f64) -> bool {
        self.con(|e| e.poner_seccion(e0, n0, e1, n1))
    }

    /// Gira la seccion a `azimut` grados alrededor de su centro.
    pub fn girar_seccion(&self, azimut: f64) {
        self.con(|e| e.girar_seccion(azimut));
    }

    /// La banda a cada lado de la seccion (`None`: todos los puntos).
    pub fn poner_banda(&self, banda: Option<f64>) {
        self.con(|e| e.poner_banda(banda.filter(|b| *b > 0.0)));
    }

    /// **El perfil de la seccion**: los puntos con cota a lo largo de ella.
    pub fn perfil_de_seccion(&self) -> Vec<PuntoEnSeccion> {
        self.con(|e| {
            let mut v: Vec<PuntoEnSeccion> = e
                .proyectados()
                .into_iter()
                .filter(|p| e.se_ve(&p.punto))
                .map(|p| PuntoEnSeccion {
                    cota: p.cota(),
                    nombre: p.punto.nombre,
                    distancia: p.distancia,
                    desplazamiento: p.desplazamiento,
                })
                .collect();
            v.sort_by(|a, b| a.distancia.total_cmp(&b.distancia));
            v
        })
    }

    /// **Medir**: añade el punto `nombre` a la cadena.
    pub fn medir_en(&self, nombre: String) -> bool {
        self.con(|e| {
            let Some(p) = e.puntos().iter().find(|p| p.nombre == nombre).cloned() else { return false };
            e.medir_en(&p);
            true
        })
    }

    pub fn borrar_medidas(&self) {
        self.con(|e| e.borrar_medidas());
    }

    /// Las medidas de la cadena.
    pub fn medidas(&self) -> Vec<MedidaDePuntos> {
        self.con(|e| {
            e.medidas()
                .into_iter()
                .map(|m| MedidaDePuntos {
                    desde: m.desde.nombre,
                    hasta: m.hasta.nombre,
                    horizontal: m.horizontal,
                    inclinada: m.inclinada,
                    desnivel: m.desnivel,
                    pendiente: m.pendiente,
                    azimut: m.azimut,
                })
                .collect()
        })
    }

    /// **La revision de veredas** (con las reglas del archivo), dicha en el
    /// idioma de `textos`: los errores primero.
    pub fn revision_de_veredas(&self, textos: Arc<CatalogoDeTextos>) -> Vec<HallazgoDeVereda> {
        let t = textos.catalogo();
        self.con(|e| {
            e.analisis
                .hallazgos
                .iter()
                .map(|h| {
                    let mut a = fluent_bundle::FluentArgs::new();
                    for (k, d) in ["a", "b", "c", "d", "e"].iter().zip(&h.datos) {
                        a.set(*k, texto_de_dato(t, d));
                    }
                    let supone = (!h.supone.is_empty()).then(|| {
                        let lista: Vec<String> = h.supone.iter().map(|p| t.t(clave_de_parametro(*p))).collect();
                        let mut s = fluent_bundle::FluentArgs::new();
                        s.set("lista", lista.join(", "));
                        t.t_args("rev-supone", &s)
                    });
                    HallazgoDeVereda {
                        severidad: match h.severidad {
                            Severidad::Error => "error",
                            Severidad::Aviso => "aviso",
                            Severidad::Info => "info",
                        }
                        .into(),
                        texto: t.t_args(clave_de_clase(h.clase), &a),
                        puntos: h.puntos.iter().map(|p| p.nombre.clone()).collect(),
                        supone,
                    }
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Nucleo;

    #[test]
    fn la_vista_3d_la_seccion_medir_y_la_revision_salen_de_los_puntos() {
        let r = std::env::temp_dir().join(format!("pixpin-replanteo-v2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let f = r.join("puntos.csv");
        std::fs::write(&f, "1,1000.000,2000.000,100.000,P\n2,1000.000,2010.000,101.000,P\n3,1010.000,2000.000,99.000,P\n").unwrap();
        let rp = n.abrir_replanteo(f.display().to_string(), "puntos.csv".into()).unwrap();
        // 3D: los tres, en el lienzo, con color por cota.
        let v = rp.vista_3d(camara_de_puntos_inicial(), 400.0, 300.0, 1.0, true);
        assert_eq!(v.puntos.len(), 3);
        assert!(v.puntos.iter().all(|p| p.x.is_finite() && p.color_por_cota.is_some()));
        assert!(!v.suelo.is_empty() && v.paso > 0.0);
        assert_eq!((v.z_min, v.z_max), (99.0, 101.0));
        let girada = camara_de_puntos_girada(camara_de_puntos_inicial(), 50.0, 0.0);
        assert_ne!(girada.giro, camara_de_puntos_inicial().giro);
        // La seccion de oeste a este por el norte 1000 (PNEZD: el norte
        // primero): el 1 y el 2.
        assert!(rp.trazar_seccion(1990.0, 1000.0, 2020.0, 1000.0));
        rp.poner_banda(Some(1.0));
        let s = rp.seccion_en_planta();
        assert!((s.azimut - 90.0).abs() < 1e-6 && s.banda == Some(1.0));
        let perfil = rp.perfil_de_seccion();
        let nombres: Vec<&str> = perfil.iter().map(|p| p.nombre.as_str()).collect();
        assert_eq!(nombres, ["1", "2"]);
        // Caso negativo: una seccion de un solo sitio no se traza.
        assert!(!rp.trazar_seccion(1.0, 1.0, 1.0, 1.0));
        // Medir: de 1 a 2, 10 m y 1 m de desnivel.
        assert!(rp.medir_en("1".into()) && rp.medir_en("2".into()));
        assert!(!rp.medir_en("no-esta".into()));
        let m = rp.medidas();
        assert_eq!(m.len(), 1);
        assert!((m[0].horizontal - 10.0).abs() < 1e-6 && m[0].desnivel.is_some());
        rp.borrar_medidas();
        assert!(rp.medidas().is_empty());
        // La revision: sin los codigos de vereda, todo dicho en el idioma.
        let t = CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        let rev = rp.revision_de_veredas(t);
        assert!(rev.iter().all(|h| !h.texto.is_empty() && !h.texto.starts_with("h-")));
        let _ = std::fs::remove_dir_all(&r);
    }
}
