//! **El fondo de satelite en el Mac** (Windows 143cd308, a738b3f4 y
//! 4123e1a2; Android 0.256+): el visor de puntos con la foto de satelite
//! debajo, encajada al metro con el dibujo. Las cuentas (que teselas, a que
//! nivel, su malla en la UTM del plano, los afines que se solapan para no
//! dejar rendijas, la cache del disco con tope de 200 MB) son
//! `pindesk_geom::civil::teselas`, las mismas que Windows; aqui se lleva la
//! cola de lo que falta y lo que ya esta en el disco. Las descargas las hace
//! Swift (URLSession, sin nada del usuario) y pinta cada pieza con su
//! imagen de la cache, en afines ya en pixeles de la pantalla.
//!
//! La fuente es Esri World Imagery; su atribucion se enseña siempre que el
//! fondo esta puesto ([`atribucion_de_satelite`]).

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pindesk_geom::civil::Sistema;
use pindesk_geom::civil::teselas::{self, CacheDeTeselas, Tesela, esri};

use crate::replanteo::ReplanteoMac;
use crate::textos::CatalogoDeTextos;

/// Cuanto se espera para volver a pedir una que fallo.
const REINTENTO: Duration = Duration::from_secs(15);

/// **Lo que se ve**: el tamaño en pixeles, el este y el norte del pixel de
/// arriba a la izquierda, los metros de un pixel y el sistema (su `id`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct VistaDeSatelite {
    pub ancho: u32,
    pub alto: u32,
    pub este0: f64,
    pub norte0: f64,
    pub metros_por_pixel: f64,
    pub sistema: String,
}

/// Un trozo de una imagen (`fuente`: x, y, ancho, alto, en pixeles de una
/// tesela de 256) puesto en el paralelogramo de `esquinas` (tres puntos de
/// la pantalla: la esquina de arriba a la izquierda, la de la derecha y la
/// de abajo).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AfinDeSatelite {
    pub fuente: Vec<f32>,
    pub esquinas: Vec<f32>,
}

/// **Una tesela para pintar**: el archivo de su imagen (la suya o, mientras
/// llega, la de un nivel mas grueso) y sus afines.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PiezaDeSatelite {
    pub ruta: String,
    pub afines: Vec<AfinDeSatelite>,
}

/// **El fondo de una vista**.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FondoDeSatelite {
    pub piezas: Vec<PiezaDeSatelite>,
    /// Si se esta estirando el nivel mas fino.
    pub sobremuestreo: bool,
    pub sin_red: bool,
    /// Si quedan descargas (para repintar al llegar).
    pub pendientes: bool,
}

/// La vista del visor de planos: su tamaño en pixeles, la camara (el
/// centro y las unidades del dibujo por pixel) y el sistema y las unidades
/// del dibujo (`$INSUNITS`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct VistaDelPlanoSatelite {
    pub ancho: u32,
    pub alto: u32,
    pub centro_x: f64,
    pub centro_y: f64,
    pub px: f64,
    pub sistema: Option<String>,
    pub datum: Option<String>,
    pub unidades: i32,
}

/// Un cuadrilatero del fondo en el dibujo (arriba-izquierda,
/// arriba-derecha, abajo-derecha, abajo-izquierda) con su trozo de imagen
/// (`u0 v0 u1 v1`, en fraccion).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CuadroDeSatelite {
    pub ruta: String,
    pub esquinas: Vec<f64>,
    pub uv: Vec<f32>,
}

/// **El fondo de un plano**.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FondoDelPlano {
    pub cuadros: Vec<CuadroDeSatelite>,
    pub sobremuestreo: bool,
    pub sin_red: bool,
    pub pendientes: bool,
}

/// Una tesela que bajar.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TeselaQuePedir {
    pub clave: String,
    pub url: String,
}

#[derive(Default)]
struct Estado {
    listas: HashSet<String>,
    vacias: HashSet<String>,
    fallos: std::collections::HashMap<String, Instant>,
    cola: VecDeque<Tesela>,
    en_marcha: HashSet<String>,
    sin_red: bool,
}

/// **La capa** de un visor: la cola y la cache del disco.
#[derive(uniffi::Object)]
pub struct CapaSatelite {
    m: Mutex<Estado>,
    disco: Mutex<CacheDeTeselas>,
}

fn en_disco(t: &Tesela) -> String {
    format!("{}/{}/{}/{}", esri::EN_DISCO, t.z, t.x, t.y)
}

fn de_clave(clave: &str) -> Option<Tesela> {
    let mut p = clave.rsplitn(4, '/');
    let y = p.next()?.parse().ok()?;
    let x = p.next()?.parse().ok()?;
    let z = p.next()?.parse().ok()?;
    (p.next()? == esri::EN_DISCO).then_some(Tesela { z, x, y })
}

/// La atribucion que se enseña con el fondo puesto.
#[uniffi::export]
pub fn atribucion_de_satelite() -> String {
    esri::ATRIBUCION.into()
}

/// Lo que se vela el satelite para que se lea el dibujo encima.
#[uniffi::export]
pub fn velo_de_satelite() -> f32 {
    0.38
}

/// Una tesela con su imagen (la suya o la de arriba, recortada a
/// `fuente`) y su malla en las coordenadas que de `a_plano`.
struct Trozo {
    ruta: PathBuf,
    n: usize,
    malla: Vec<[f64; 2]>,
    fuente: [f32; 4],
}

struct Trozos {
    trozos: Vec<Trozo>,
    sobremuestreo: bool,
    sin_red: bool,
    pendientes: bool,
}

/// El sistema para el satelite en un plano (como Windows y Android): el
/// del dibujo y, si no trae, UTM 19S WGS84.
fn sistema_del_plano(sistema: Option<&str>, datum: Option<&str>) -> Sistema {
    sistema.and_then(|s| Sistema::de_id(s, datum)).unwrap_or(teselas::SISTEMA_POR_DEFECTO)
}

/// **Por que no se puede poner el satelite en un plano** mirando a
/// (`x`, `y`) del dibujo (coordenadas locales), o `None` si se puede.
#[uniffi::export]
pub fn motivo_sin_satelite_en_plano(
    x: f64,
    y: f64,
    sistema: Option<String>,
    datum: Option<String>,
    unidades: i32,
    textos: Arc<CatalogoDeTextos>,
) -> Option<String> {
    let s = sistema_del_plano(sistema.as_deref(), datum.as_deref());
    let mpu = pindesk_geom::civil::sistema::metros_por_unidad(unidades);
    teselas::motivo(x * mpu, y * mpu, Some(&s)).map(|m| {
        textos.catalogo().t(match m {
            teselas::Motivo::Locales => "satelite-locales",
            teselas::Motivo::SinSistema => "satelite-sin-sistema",
        })
    })
}

impl CapaSatelite {
    fn trozos(
        &self,
        ancho: u32,
        alto: u32,
        mpp: f64,
        a_geo: &dyn Fn(f64, f64) -> Option<[f64; 2]>,
        a_plano: &dyn Fn(f64, f64) -> Option<[f64; 2]>,
    ) -> Option<Trozos> {
        let plan = teselas::plan(ancho, alto, mpp, a_geo, esri::ZOOM_MAXIMO, teselas::MAX_TESELAS)?;
        let mut m = self.m.lock().unwrap_or_else(|p| p.into_inner());
        let mut d = self.disco.lock().unwrap_or_else(|p| p.into_inner());
        // Lo que ya esta en el disco de otra vez cuenta como listo.
        for t in &plan.teselas {
            let mut a = Some(*t);
            for _ in 0..=teselas::SUBIDA_MAXIMA {
                let Some(p) = a else { break };
                let k = en_disco(&p);
                if !m.listas.contains(&k) && d.archivo(&k).is_some_and(|f| f.is_file()) && d.leer(&k).is_some() {
                    m.listas.insert(k);
                }
                a = p.padre();
            }
        }
        let ahora = Instant::now();
        let cola: VecDeque<Tesela> = teselas::que_pedir(
            &plan.teselas,
            |t| m.listas.contains(&en_disco(t)),
            |t| m.vacias.contains(&en_disco(t)),
            |t| {
                let k = en_disco(t);
                m.en_marcha.contains(&k) || m.fallos.get(&k).is_some_and(|f| ahora - *f < REINTENTO)
            },
        )
        .into();
        m.cola = cola;
        let mut trozos = Vec::new();
        for t in &plan.teselas {
            let hallada = if m.listas.contains(&en_disco(t)) {
                Some((*t, [0.0, 0.0, 1.0, 1.0]))
            } else {
                teselas::recorte_de_arriba(t, |p| m.listas.contains(&en_disco(p)))
            };
            let Some((de, fuente)) = hallada else { continue };
            let Some(ruta) = d.archivo(&en_disco(&de)) else { continue };
            let n = teselas::divisiones(t.z);
            let Some(malla) = teselas::malla(t, n, a_plano) else { continue };
            trozos.push(Trozo { ruta, n, malla, fuente });
        }
        Some(Trozos {
            trozos,
            sobremuestreo: plan.sobremuestreo,
            sin_red: m.sin_red,
            pendientes: !m.cola.is_empty() || !m.en_marcha.is_empty(),
        })
    }
}

#[uniffi::export]
impl CapaSatelite {
    /// Una capa con su cache en `carpeta` (la de las caches del Mac).
    #[uniffi::constructor]
    pub fn nueva(carpeta: String) -> Arc<CapaSatelite> {
        Arc::new(CapaSatelite {
            m: Mutex::new(Estado::default()),
            disco: Mutex::new(CacheDeTeselas::nueva(PathBuf::from(carpeta), teselas::TOPE)),
        })
    }

    /// **El fondo de `v`** (el visor de puntos): lo que falta, a la cola
    /// (las del centro primero; lo que ya no se ve, fuera); de cada tesela,
    /// su imagen o la de un nivel mas grueso recortada, en afines de la
    /// pantalla.
    pub fn fondo(&self, v: VistaDeSatelite) -> FondoDeSatelite {
        let mut fondo = FondoDeSatelite { piezas: Vec::new(), sobremuestreo: false, sin_red: false, pendientes: false };
        let Some(s) = Sistema::de_id(&v.sistema, None) else { return fondo };
        let mpp = v.metros_por_pixel;
        let a_geo = |x: f64, y: f64| {
            let g = s.a_geograficas(v.este0 + x * mpp, v.norte0 - y * mpp);
            g.iter().all(|c| c.is_finite()).then_some(g)
        };
        let a_plano = |la: f64, lo: f64| {
            let p = s.de_geograficas(la, lo);
            p.iter().all(|c| c.is_finite()).then_some(p)
        };
        let Some(t) = self.trozos(v.ancho, v.alto, mpp, &a_geo, &a_plano) else { return fondo };
        (fondo.sobremuestreo, fondo.sin_red, fondo.pendientes) = (t.sobremuestreo, t.sin_red, t.pendientes);
        let lado = teselas::LADO as f32;
        let pantalla = |p: [f64; 2]| [((p[0] - v.este0) / mpp) as f32, ((v.norte0 - p[1]) / mpp) as f32];
        for tr in t.trozos {
            let (n, f) = (tr.n, tr.fuente);
            let p = |fi: usize, co: usize| pantalla(tr.malla[fi * (n + 1) + co]);
            let mut afines = Vec::new();
            for fi in 0..n {
                for co in 0..n {
                    let celda = [
                        (f[0] + f[2] * co as f32 / n as f32) * lado,
                        (f[1] + f[3] * fi as f32 / n as f32) * lado,
                        f[2] / n as f32 * lado,
                        f[3] / n as f32 * lado,
                    ];
                    let esquinas = [p(fi, co), p(fi, co + 1), p(fi + 1, co + 1), p(fi + 1, co)];
                    for a in teselas::afines(celda, esquinas, [lado, lado]) {
                        afines.push(AfinDeSatelite {
                            fuente: a.fuente.to_vec(),
                            esquinas: a.esquinas.iter().flatten().copied().collect(),
                        });
                    }
                }
            }
            fondo.piezas.push(PiezaDeSatelite { ruta: tr.ruta.display().to_string(), afines });
        }
        fondo
    }

    /// **El fondo del visor de planos** (Windows 4123e1a2): cada celda de la
    /// malla de cada tesela, un cuadrilatero en coordenadas del dibujo con
    /// su trozo de imagen (`uv`), para pintarlo con la tarjeta debajo de las
    /// rayas como la ortofoto.
    pub fn fondo_del_plano(&self, v: VistaDelPlanoSatelite) -> FondoDelPlano {
        let mut fondo = FondoDelPlano { cuadros: Vec::new(), sobremuestreo: false, sin_red: false, pendientes: false };
        let s = sistema_del_plano(v.sistema.as_deref(), v.datum.as_deref());
        let mpu = pindesk_geom::civil::sistema::metros_por_unidad(v.unidades);
        if !(v.px > 0.0) || !(mpu > 0.0) {
            return fondo;
        }
        let (w, h) = (f64::from(v.ancho), f64::from(v.alto));
        let a_geo = |x: f64, y: f64| {
            let (px, py) = (v.centro_x + (x - w / 2.0) * v.px, v.centro_y - (y - h / 2.0) * v.px);
            let g = s.a_geograficas(px * mpu, py * mpu);
            (g.iter().all(|c| c.is_finite()) && g[0].abs() <= 90.0).then_some(g)
        };
        let a_plano = |la: f64, lo: f64| {
            let q = s.de_geograficas(la, lo);
            q.iter().all(|c| c.is_finite()).then(|| [q[0] / mpu, q[1] / mpu])
        };
        let Some(t) = self.trozos(v.ancho, v.alto, v.px * mpu, &a_geo, &a_plano) else { return fondo };
        (fondo.sobremuestreo, fondo.sin_red, fondo.pendientes) = (t.sobremuestreo, t.sin_red, t.pendientes);
        for tr in t.trozos {
            let (n, f) = (tr.n, tr.fuente);
            let ruta = tr.ruta.display().to_string();
            let p = |fi: usize, co: usize| tr.malla[fi * (n + 1) + co];
            for fi in 0..n {
                for co in 0..n {
                    let esquinas = [p(fi, co), p(fi, co + 1), p(fi + 1, co + 1), p(fi + 1, co)];
                    let u = |c: usize| f[0] + f[2] * c as f32 / n as f32;
                    let vv = |r: usize| f[1] + f[3] * r as f32 / n as f32;
                    fondo.cuadros.push(CuadroDeSatelite {
                        ruta: ruta.clone(),
                        esquinas: esquinas.iter().flatten().copied().collect(),
                        uv: vec![u(co), vv(fi), u(co + 1), vv(fi + 1)],
                    });
                }
            }
        }
        fondo
    }

    /// **La siguiente que bajar** (Swift lleva cuatro a la vez).
    pub fn tomar_pedido(&self) -> Option<TeselaQuePedir> {
        let mut m = self.m.lock().unwrap_or_else(|p| p.into_inner());
        let t = m.cola.pop_front()?;
        let clave = en_disco(&t);
        m.en_marcha.insert(clave.clone());
        Some(TeselaQuePedir { clave, url: esri::url(&t) })
    }

    /// **Llego** `clave`: a la cache del disco. `false` si no se guardo.
    pub fn llego(&self, clave: String, bytes: Vec<u8>) -> bool {
        let guardada = de_clave(&clave).is_some()
            && !bytes.is_empty()
            && self.disco.lock().unwrap_or_else(|p| p.into_inner()).guardar(&clave, &bytes).is_some();
        let mut m = self.m.lock().unwrap_or_else(|p| p.into_inner());
        m.en_marcha.remove(&clave);
        if guardada {
            m.fallos.remove(&clave);
            m.sin_red = false;
            m.listas.insert(clave);
        } else {
            m.fallos.insert(clave, Instant::now());
        }
        guardada
    }

    /// La fuente no la tiene (un 404): se pide un nivel mas grueso.
    pub fn no_esta(&self, clave: String) {
        let mut m = self.m.lock().unwrap_or_else(|p| p.into_inner());
        m.en_marcha.remove(&clave);
        m.sin_red = false;
        m.vacias.insert(clave);
    }

    /// Fallo (`sin_red`: por la red); se vuelve a probar al rato.
    pub fn fallo(&self, clave: String, sin_red: bool) {
        let mut m = self.m.lock().unwrap_or_else(|p| p.into_inner());
        m.en_marcha.remove(&clave);
        m.fallos.insert(clave, Instant::now());
        if sin_red {
            m.sin_red = true;
        }
    }

    /// Si la ultima descarga fallo por la red.
    pub fn sin_red(&self) -> bool {
        self.m.lock().unwrap_or_else(|p| p.into_inner()).sin_red
    }

    /// Fuera lo pedido (al apagar el fondo).
    pub fn cancelar(&self) {
        self.m.lock().unwrap_or_else(|p| p.into_inner()).cola.clear();
    }
}

/// Un datum para elegir el sistema.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DatumDeSistema {
    pub id: String,
    pub nombre: String,
}

/// El sistema por partes, para la hoja de elegirlo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SistemaPorPartes {
    pub datum: String,
    pub zona: u8,
    pub sur: bool,
}

/// Los datums que se pueden elegir.
#[uniffi::export]
pub fn datums_de_sistema() -> Vec<DatumDeSistema> {
    pindesk_geom::civil::Datum::TODOS
        .iter()
        .map(|d| DatumDeSistema { id: d.id().into(), nombre: d.nombre().into() })
        .collect()
}

#[uniffi::export]
impl ReplanteoMac {
    /// El `id` del sistema del archivo o el elegido (viaja con el avance).
    pub fn sistema(&self) -> Option<String> {
        self.con(|e| e.sistema().map(|s| s.id()))
    }

    /// «WGS 84 / UTM zona 19S».
    pub fn nombre_del_sistema(&self, textos: Arc<CatalogoDeTextos>) -> Option<String> {
        let zona = textos.catalogo().t("civil-zona");
        self.con(|e| e.sistema().map(|s| s.nombre(&zona)))
    }

    /// El que se propone en la hoja: el puesto, o el de por defecto.
    pub fn sistema_propuesto(&self) -> SistemaPorPartes {
        let s = self.con(|e| e.sistema()).unwrap_or(teselas::SISTEMA_POR_DEFECTO);
        SistemaPorPartes { datum: s.datum.id().into(), zona: s.zona, sur: s.sur }
    }

    /// **Pone el sistema** (`None`: solo las coordenadas del dibujo). `false`
    /// si no se conoce.
    pub fn poner_sistema(&self, sistema: Option<SistemaPorPartes>) -> bool {
        let s = match sistema {
            None => None,
            Some(p) => {
                let Some(d) = pindesk_geom::civil::Datum::TODOS.into_iter().find(|d| d.id() == p.datum) else {
                    return false;
                };
                if !(1..=60).contains(&p.zona) {
                    return false;
                }
                Some(Sistema { datum: d, zona: p.zona, sur: p.sur })
            }
        };
        self.con(|e| e.poner_sistema(s));
        true
    }

    /// **El sistema para el mapa** (Windows 82a82ba0, `pindesk_replanteo::zona`):
    /// el elegido para este archivo, el que dice el archivo o, si no, la zona
    /// UTM deducida por el pais y la zona horaria del Mac (la de su longitud
    /// o las de al lado, la que pone los puntos cerca). `None` si no se sabe:
    /// hay que preguntar.
    pub fn sistema_para_el_mapa(&self, pais: Option<String>, zona_horaria: Option<String>) -> Option<String> {
        self.con(|e| {
            let pistas = pindesk_replanteo::zona::Pistas {
                elegida: e.sistema_elegido(),
                del_archivo: e.leido.sistema,
                ubicacion: None,
                pais,
                zona_horaria,
            };
            pindesk_replanteo::zona::deducir(centro(e), &pistas).map(|d| d.sistema.id())
        })
    }

    /// **Por que no se puede poner el satelite**, dicho, o `None` si se
    /// puede: sin sistema (ni deducido), o las coordenadas no parecen UTM.
    pub fn motivo_sin_satelite(
        &self,
        pais: Option<String>,
        zona_horaria: Option<String>,
        textos: Arc<CatalogoDeTextos>,
    ) -> Option<String> {
        let t = textos.catalogo();
        let s = self.sistema_para_el_mapa(pais, zona_horaria).and_then(|id| Sistema::de_id(&id, None));
        let (este, norte) = self.con(|e| centro(e));
        let m = teselas::motivo(este, norte, s.as_ref())?;
        Some(t.t(match m {
            teselas::Motivo::Locales => "satelite-locales",
            teselas::Motivo::SinSistema => "satelite-sin-sistema",
        }))
    }
}

/// El centro de los puntos (este, norte).
fn centro(e: &pindesk_replanteo::estado::Estado) -> (f64, f64) {
    let ps = e.puntos();
    let n = ps.len().max(1) as f64;
    ps.iter().fold((0.0, 0.0), |(a, b), p| (a + p.este / n, b + p.norte / n))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_capa_pide_lo_que_falta_y_pinta_lo_que_llega() {
        let r = std::env::temp_dir().join(format!("pixpin-satelite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let capa = CapaSatelite::nueva(r.display().to_string());
        // Santiago, en WGS84 / UTM 19S, a medio metro por pixel.
        let v = VistaDeSatelite {
            ancho: 400,
            alto: 300,
            este0: 346_000.0,
            norte0: 6_300_000.0,
            metros_por_pixel: 0.5,
            sistema: "WGS84.UTM-19S".into(),
        };
        let f = capa.fondo(v.clone());
        assert!(f.piezas.is_empty() && f.pendientes && !f.sin_red);
        let p = capa.tomar_pedido().expect("una que bajar");
        assert!(p.url.starts_with("https://server.arcgisonline.com/") && p.url.contains("blankTile=false"));
        assert!(capa.llego(p.clave.clone(), vec![0xFF, 0xD8, 0xFF]));
        let f = capa.fondo(v.clone());
        assert_eq!(f.piezas.len(), 1, "la que llego, con su archivo");
        assert!(std::path::Path::new(&f.piezas[0].ruta).is_file());
        let a = &f.piezas[0].afines[0];
        assert_eq!((a.fuente.len(), a.esquinas.len()), (4, 6));
        // Caso negativo: lo que falla por la red se dice y no se pide al
        // momento; un sistema que no se conoce no da nada.
        let q = capa.tomar_pedido().unwrap();
        capa.fallo(q.clave.clone(), true);
        let f = capa.fondo(v.clone());
        assert!(f.sin_red);
        let mut otra = Vec::new();
        while let Some(t) = capa.tomar_pedido() {
            otra.push(t.clave);
        }
        assert!(!otra.contains(&q.clave));
        assert!(capa.fondo(VistaDeSatelite { sistema: "patata".into(), ..v }).piezas.is_empty());
        assert!(!capa.llego("../fuera".into(), vec![1]));
        // En un plano en metros con su GEODATA, lo ya bajado sale en
        // cuadros del dibujo, cerca de lo que se mira.
        let pl = capa.fondo_del_plano(VistaDelPlanoSatelite {
            ancho: 400,
            alto: 300,
            centro_x: 346_100.0,
            centro_y: 6_299_925.0,
            px: 0.5,
            sistema: Some("UTM84-19S".into()),
            datum: None,
            unidades: 6,
        });
        let c = pl.cuadros.first().expect("lo bajado, en el plano");
        assert_eq!((c.esquinas.len(), c.uv.len()), (8, 4));
        assert!((c.esquinas[0] - 346_100.0).abs() < 2_000.0 && (c.esquinas[1] - 6_299_925.0).abs() < 2_000.0);
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        assert!(motivo_sin_satelite_en_plano(346_100.0, 6_299_925.0, None, None, 6, t()).is_none());
        assert!(motivo_sin_satelite_en_plano(100.0, 200.0, None, None, 6, t()).is_some(), "locales");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn la_zona_se_deduce_del_pais_y_sin_pistas_se_pregunta() {
        let r = std::env::temp_dir().join(format!("pixpin-zona-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = crate::Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        // Lima en UTM 18S (PNEZD: el norte primero).
        let f = r.join("lima.csv");
        std::fs::write(&f, "1,8665000.000,280000.000,100.000,P\n2,8665010.000,280010.000,101.000,P\n").unwrap();
        let rp = n.abrir_replanteo(f.display().to_string(), "lima.csv".into()).unwrap();
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        let s = rp.sistema_para_el_mapa(Some("PE".into()), Some("America/Lima".into())).expect("deducida");
        assert!(s.ends_with("UTM-18S"), "{s}");
        assert!(rp.motivo_sin_satelite(Some("PE".into()), None, t()).is_none());
        // Caso negativo: sin pais ni zona horaria, no se sabe y se pregunta.
        assert!(rp.sistema_para_el_mapa(None, None).is_none());
        assert!(rp.motivo_sin_satelite(None, None, t()).is_some());
        let _ = std::fs::remove_dir_all(&r);
    }
}
