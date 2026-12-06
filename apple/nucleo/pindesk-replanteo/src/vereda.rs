//! **La revision de un levantamiento de veredas** (Android 0.256,
//! `AnalisisDeVereda.kt`; las reglas del usuario, ver `reglas`): de los
//! puntos y sus codigos saca una lista de **hallazgos**, cada uno con su
//! gravedad ([`Severidad`]), su clase (que la ventana pone en palabras, en
//! su idioma), los puntos que toca y el valor que se propone.
//!
//! **Lo que se calcula con los puntos solos** (es medida, no suposicion):
//! el eje (`EJ`), la progresiva, el lado y la distancia al eje de cada
//! punto; los bordes (`BC`) de cada lado; el **ancho de vereda disponible**
//! de cada fachada, muro o lote (`CA`, `MU`, `LP`) a su borde; las cocheras
//! (`COI` con el `COF` que le sigue); los BM (su numero, su sitio, los
//! repetidos); los codigos desconocidos.
//!
//! **Lo que depende de parametros de diseño** ([`Parametros`]; cada
//! hallazgo dice cuales supone en [`Hallazgo::supone`]): la cota de diseño
//! de la vereda (la del borde mas la altura del sardinel mas la pendiente
//! transversal por la distancia; sin borde, la de la vereda existente mas
//! cercana); la puerta y la cochera enterradas; la rampa de la cochera;
//! cuanto subir o bajar las tapas; si un poste, arbol, grifo o señal cae en
//! la calzada, la cuneta o el sardinel, y su paso libre; el corte y relleno
//! ([`crate::tin`]) en cada vertice de fachada.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::cuentas;
use crate::perfil;
use crate::puntos::Punto;
use crate::reglas::{self, Juego, Tipo};
use crate::tin::Tin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severidad {
    Error,
    Aviso,
    Info,
}

/// Lo que se ha encontrado (la ventana lo pone en palabras con los datos).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clase {
    VeredaEstrecha,
    VeredaJusta,
    SinEje,
    SinBorde,
    PuertaEnterrada,
    Cochera,
    CocheraRampa,
    CocheraEnterrada,
    CocheraSinPar,
    TapaSubir,
    TapaBajar,
    Reubicar,
    PasoLibre,
    Bm,
    BmRepetido,
    BmAsignado,
    /// Sin eje: los objetos medidos en su borde se toman por su centro.
    CentroSinEje,
    Desconocidos,
    Inferidos,
    CorteRelleno,
}

/// Los parametros de diseño de los que dependen las comprobaciones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Parametro {
    AlturaSardinel,
    Pendiente,
    CotaVereda,
    AnchoCuneta,
    AnchoSardinel,
    Rasante,
    Tamano,
}

impl Parametro {
    pub const TODOS: [Parametro; 7] = [
        Parametro::AlturaSardinel,
        Parametro::Pendiente,
        Parametro::CotaVereda,
        Parametro::AnchoCuneta,
        Parametro::AnchoSardinel,
        Parametro::Rasante,
        Parametro::Tamano,
    ];

    /// Su nombre fijo (el de Android), para guardarlo.
    pub fn id(self) -> &'static str {
        match self {
            Parametro::AlturaSardinel => "ALTURA_SARDINEL",
            Parametro::Pendiente => "PENDIENTE",
            Parametro::CotaVereda => "COTA_VEREDA",
            Parametro::AnchoCuneta => "ANCHO_CUNETA",
            Parametro::AnchoSardinel => "ANCHO_SARDINEL",
            Parametro::Rasante => "RASANTE",
            Parametro::Tamano => "TAMANO",
        }
    }
}

/// Donde cae algo, de la pista a la casa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zona {
    Calzada,
    Cuneta,
    Sardinel,
    Vereda,
}

/// El lado del eje, mirando en el sentido de la progresiva.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// Lo que va en el texto de un hallazgo: cifras ya escritas y nombres, o
/// una zona, un lado o un tipo que la ventana traduce.
#[derive(Debug, Clone, PartialEq)]
pub enum Dato {
    Texto(String),
    Zona(Zona),
    Lado(Lado),
    Tipo(Tipo),
}

impl Dato {
    pub fn texto(&self) -> Option<&str> {
        match self {
            Dato::Texto(t) => Some(t),
            _ => None,
        }
    }
}

fn t(s: impl Into<String>) -> Dato {
    Dato::Texto(s.into())
}

/// Un hallazgo: su gravedad, su clase, los puntos que toca, el valor
/// propuesto (una cota o un ancho, en metros), los datos de su texto y los
/// parametros de diseño que se han supuesto.
#[derive(Debug, Clone, PartialEq)]
pub struct Hallazgo {
    pub severidad: Severidad,
    pub clase: Clase,
    pub puntos: Vec<Punto>,
    pub valor: Option<f64>,
    pub datos: Vec<Dato>,
    pub supone: BTreeSet<Parametro>,
}

impl Hallazgo {
    fn nuevo(severidad: Severidad, clase: Clase, puntos: Vec<Punto>) -> Hallazgo {
        Hallazgo {
            severidad,
            clase,
            puntos,
            valor: None,
            datos: Vec::new(),
            supone: BTreeSet::new(),
        }
    }

    fn valor(mut self, v: Option<f64>) -> Self {
        self.valor = v;
        self
    }

    fn datos(mut self, d: Vec<Dato>) -> Self {
        self.datos = d;
        self
    }

    fn supone(mut self, s: BTreeSet<Parametro>) -> Self {
        self.supone = s;
        self
    }
}

/// **Los parametros de diseño**, con sus valores de partida: sardinel de
/// 0.15 m, pendiente transversal del 2 % hacia la pista, vereda minima 1.20
/// y recomendada 1.50 m, rampa de cochera de 12 % como mucho, paso libre de
/// 0.90 m, cuneta de 0.30 y sardinel de 0.15 m de ancho. `cota_vereda`: una
/// cota fija (`None`: del borde). `puestos`: los que ha dado el usuario; los
/// demas son supuestos.
#[derive(Debug, Clone, PartialEq)]
pub struct Parametros {
    pub altura_sardinel: f64,
    pub pendiente_transversal: f64,
    pub vereda_minima: f64,
    pub vereda_recomendada: f64,
    pub rampa_maxima: f64,
    pub paso_libre: f64,
    pub ancho_cuneta: f64,
    pub ancho_sardinel: f64,
    pub cota_vereda: Option<f64>,
    /// El tamaño tipico de los objetos medidos en su borde mas cercano al
    /// eje.
    pub tamanos: BTreeMap<Tipo, f64>,
    pub puestos: BTreeSet<Parametro>,
}

impl Default for Parametros {
    fn default() -> Self {
        Parametros {
            altura_sardinel: 0.15,
            pendiente_transversal: 0.02,
            vereda_minima: 1.20,
            vereda_recomendada: 1.50,
            rampa_maxima: 0.12,
            paso_libre: 0.90,
            ancho_cuneta: 0.30,
            ancho_sardinel: 0.15,
            cota_vereda: None,
            tamanos: Tipo::TODOS
                .into_iter()
                .filter_map(|t| t.tamano().map(|v| (t, v)))
                .collect(),
            puestos: BTreeSet::new(),
        }
    }
}

impl Parametros {
    pub fn tamano(&self, t: Option<Tipo>) -> Option<f64> {
        let t = t?;
        self.tamanos.get(&t).copied().or(t.tamano())
    }

    /// Los de `ps` que no ha dado el usuario.
    pub fn supuestos(&self, ps: &[Parametro]) -> BTreeSet<Parametro> {
        ps.iter()
            .copied()
            .filter(|p| !self.puestos.contains(p))
            .collect()
    }

    /// En texto (`clave=valor` por linea), como el movil.
    pub fn escribir(&self) -> String {
        let mut s = String::new();
        let mut p = |k: &str, v: String| {
            s.push_str(k);
            s.push('=');
            s.push_str(&v);
            s.push('\n');
        };
        p("sardinel", self.altura_sardinel.to_string());
        p("pendiente", self.pendiente_transversal.to_string());
        p("minima", self.vereda_minima.to_string());
        p("recomendada", self.vereda_recomendada.to_string());
        p("rampa", self.rampa_maxima.to_string());
        p("paso", self.paso_libre.to_string());
        p("cuneta", self.ancho_cuneta.to_string());
        p("anchoSardinel", self.ancho_sardinel.to_string());
        if let Some(c) = self.cota_vereda {
            p("cota", c.to_string());
        }
        for (t, v) in &self.tamanos {
            p(&format!("tamano.{}", t.id()), v.to_string());
        }
        p(
            "puestos",
            self.puestos
                .iter()
                .map(|x| x.id())
                .collect::<Vec<_>>()
                .join(","),
        );
        s
    }

    /// Lo que escribio [`Parametros::escribir`] (lo que no se lea, el valor
    /// de partida).
    pub fn leer(texto: &str) -> Parametros {
        let m: HashMap<&str, &str> = texto.lines().filter_map(|l| l.split_once('=')).collect();
        let d = |k: &str| m.get(k).and_then(|v| v.trim().parse::<f64>().ok());
        let base = Parametros::default();
        let mut tamanos = base.tamanos.clone();
        for (k, v) in &m {
            if let Some(id) = k.strip_prefix("tamano.")
                && let (Some(t), Ok(v)) = (Tipo::de_id(id), v.trim().parse::<f64>())
            {
                tamanos.insert(t, v);
            }
        }
        Parametros {
            altura_sardinel: d("sardinel").unwrap_or(base.altura_sardinel),
            pendiente_transversal: d("pendiente").unwrap_or(base.pendiente_transversal),
            vereda_minima: d("minima").unwrap_or(base.vereda_minima),
            vereda_recomendada: d("recomendada").unwrap_or(base.vereda_recomendada),
            rampa_maxima: d("rampa").unwrap_or(base.rampa_maxima),
            paso_libre: d("paso").unwrap_or(base.paso_libre),
            ancho_cuneta: d("cuneta").unwrap_or(base.ancho_cuneta),
            ancho_sardinel: d("anchoSardinel").unwrap_or(base.ancho_sardinel),
            cota_vereda: d("cota"),
            tamanos,
            puestos: m
                .get("puestos")
                .copied()
                .unwrap_or("")
                .split(',')
                .filter_map(|n| Parametro::TODOS.into_iter().find(|p| p.id() == n))
                .collect(),
        }
    }
}

/// Lo que sale. Los mapas van por el indice del punto en los analizados.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resultado {
    /// Los hallazgos, los errores primero.
    pub hallazgos: Vec<Hallazgo>,
    pub eje: Vec<Punto>,
    pub bordes: BTreeMap<Lado, Vec<Punto>>,
    pub etiquetas_bm: HashMap<usize, String>,
    pub tin: Option<Tin>,
    /// El sentido de la fachada en cada puerta (este, norte, unitario).
    pub sentido_de_puertas: HashMap<usize, (f64, f64)>,
    /// Diseño − terreno en cada vertice de fachada (+: relleno; −: corte).
    pub corte_relleno: Vec<(usize, f64)>,
    /// El centro estimado (este, norte) de lo medido en su borde.
    pub centros: HashMap<usize, (f64, f64)>,
}

impl Resultado {
    pub fn cuantos(&self, s: Severidad) -> usize {
        self.hallazgos.iter().filter(|h| h.severidad == s).count()
    }
}

// ------------------------------------------------------------ geometria

/// Un punto proyectado en una polilinea: su progresiva, su desplazamiento
/// (+ a la izquierda), su distancia, la cota interpolada, el pie y la
/// direccion del tramo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnPolilinea {
    pub progresiva: f64,
    pub desplazamiento: f64,
    pub distancia: f64,
    pub cota: Option<f64>,
    pub este: f64,
    pub norte: f64,
    pub dir_e: f64,
    pub dir_n: f64,
}

/// La proyeccion de (`e`, `n`) en la polilinea `ps` (el tramo mas cercano).
pub fn proyectar(ps: &[Punto], e: f64, n: f64) -> Option<EnPolilinea> {
    match ps {
        [] => return None,
        [p] => {
            return Some(EnPolilinea {
                progresiva: 0.0,
                desplazamiento: 0.0,
                distancia: (e - p.este).hypot(n - p.norte),
                cota: p.cota,
                este: p.este,
                norte: p.norte,
                dir_e: 0.0,
                dir_n: 1.0,
            });
        }
        _ => {}
    }
    let mut mejor: Option<EnPolilinea> = None;
    let mut acumulado = 0.0;
    for w in ps.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let (dx, dy) = (b.este - a.este, b.norte - a.norte);
        let largo = dx.hypot(dy);
        if largo < 1e-9 {
            continue;
        }
        let (ux, uy) = (dx / largo, dy / largo);
        let t = ((e - a.este) * ux + (n - a.norte) * uy).clamp(0.0, largo);
        let (qe, qn) = (a.este + ux * t, a.norte + uy * t);
        let dist = (e - qe).hypot(n - qn);
        if mejor.is_none_or(|m| dist < m.distancia - 1e-12) {
            let cruz = ux * (n - a.norte) - uy * (e - a.este);
            let cota = match (a.cota, b.cota) {
                (Some(za), Some(zb)) => Some(za + (zb - za) * t / largo),
                (za, zb) => za.or(zb),
            };
            mejor = Some(EnPolilinea {
                progresiva: acumulado + t,
                desplazamiento: if cruz >= 0.0 { dist } else { -dist },
                distancia: dist,
                cota,
                este: qe,
                norte: qn,
                dir_e: ux,
                dir_n: uy,
            });
        }
        acumulado += largo;
    }
    mejor
}

/// Lo que se deja pasar al comparar cotas (medio centimetro).
pub const TOLERANCIA: f64 = 0.005;

/// `BM-01`, `BM-12`.
pub fn etiqueta_bm(n: i32) -> String {
    format!("BM-{n:02}")
}

/// Una progresiva como en los planos: `0+012.50`.
pub fn progresiva(m: f64) -> String {
    perfil::progresiva(m, 2)
}

// ------------------------------------------------------------ el analisis

/// **La revision** de `puntos` con las reglas `juego`.
pub fn analizar(puntos: &[Punto], juego: &Juego, par: &Parametros, decimales: usize) -> Resultado {
    let m = |v: f64| cuentas::metros(v, decimales);
    let m2 = |v: f64| cuentas::metros(v, 2);
    let pend = |v: f64| perfil::texto_de_pendiente(v, 2);
    let mut salida: Vec<Hallazgo> = Vec::new();
    let tipos: Vec<Option<Tipo>> = puntos.iter().map(|p| juego.tipo(p)).collect();
    let es = |i: usize, ts: &[Tipo]| tipos[i].is_some_and(|t| ts.contains(&t));
    let de =
        |t: Tipo| -> Vec<usize> { (0..puntos.len()).filter(|&i| tipos[i] == Some(t)).collect() };
    let pts = |v: &[usize]| -> Vec<Punto> { v.iter().map(|&i| puntos[i].clone()).collect() };

    // El eje y los lados.
    let eje = pts(&de(Tipo::Eje));
    let con_eje = eje.len() >= 2;
    let en_eje = |e: f64, n: f64| proyectar(&eje, e, n).filter(|_| con_eje);
    let lado_en = |e: f64, n: f64| {
        en_eje(e, n).map(|q| {
            if q.desplazamiento >= 0.0 {
                Lado::Izquierda
            } else {
                Lado::Derecha
            }
        })
    };
    let lado = |p: &Punto| lado_en(p.este, p.norte);
    let lado_de = |v: &[usize]| -> Option<Lado> {
        if !con_eje || v.is_empty() {
            return None;
        }
        let media = v
            .iter()
            .filter_map(|&i| en_eje(puntos[i].este, puntos[i].norte))
            .map(|q| q.desplazamiento)
            .sum::<f64>()
            / v.len() as f64;
        Some(if media >= 0.0 {
            Lado::Izquierda
        } else {
            Lado::Derecha
        })
    };
    let bc = de(Tipo::Borde);
    let mut bordes: BTreeMap<Lado, Vec<Punto>> = BTreeMap::new();
    if con_eje {
        for &i in &bc {
            if let Some(l) = lado(&puntos[i]) {
                bordes.entry(l).or_default().push(puntos[i].clone());
            }
        }
        for v in bordes.values_mut() {
            // La progresiva de cada uno, una vez (en la comparacion se
            // proyectaba en el eje dos veces por cada comparacion: casi un
            // segundo con 10 000 puntos). El mismo orden estable.
            let mut con_progresiva: Vec<(f64, Punto)> = std::mem::take(v)
                .into_iter()
                .map(|p| (en_eje(p.este, p.norte).map_or(0.0, |q| q.progresiva), p))
                .collect();
            con_progresiva.sort_by(|a, b| a.0.total_cmp(&b.0));
            *v = con_progresiva.into_iter().map(|(_, p)| p).collect();
        }
    } else if !bc.is_empty() {
        bordes.insert(Lado::Izquierda, pts(&bc));
    }
    let borde_de = |l: Option<Lado>| -> Option<&Vec<Punto>> {
        bordes
            .get(&l.unwrap_or(Lado::Izquierda))
            .filter(|v| !v.is_empty())
    };
    let ve: Vec<&Punto> = de(Tipo::Vereda)
        .into_iter()
        .map(|i| &puntos[i])
        .filter(|p| p.cota.is_some())
        .collect();

    // Lo medido en su borde mas cercano al eje: su centro, medio tamaño mas
    // alla, lejos del eje. Sin eje, se toma por su centro (y se dice).
    let mut centros = HashMap::new();
    let en_borde: Vec<usize> = (0..puntos.len())
        .filter(|&i| tipos[i].is_some_and(Tipo::punto_en_borde_hacia_el_eje))
        .collect();
    if con_eje {
        for &i in &en_borde {
            let p = &puntos[i];
            let (Some(tam), Some(q)) = (par.tamano(tipos[i]), en_eje(p.este, p.norte)) else {
                continue;
            };
            let signo = if q.desplazamiento >= 0.0 { 1.0 } else { -1.0 };
            centros.insert(
                i,
                (
                    p.este - q.dir_n * signo * tam / 2.0,
                    p.norte + q.dir_e * signo * tam / 2.0,
                ),
            );
        }
    } else if !en_borde.is_empty() {
        salida.push(
            Hallazgo::nuevo(Severidad::Info, Clase::CentroSinEje, pts(&en_borde))
                .datos(vec![t(en_borde.len().to_string())]),
        );
    }
    let sin_eje_importa = (0..puntos.len()).any(|i| {
        es(
            i,
            &[
                Tipo::Fachada,
                Tipo::Muro,
                Tipo::Lote,
                Tipo::Poste,
                Tipo::Arbol,
                Tipo::Grifo,
                Tipo::Senal,
                Tipo::Bm,
            ],
        )
    });
    if !con_eje && sin_eje_importa {
        salida.push(Hallazgo::nuevo(Severidad::Aviso, Clase::SinEje, Vec::new()));
    }

    // La cota de diseño de la vereda en (e, n), del lado l, y lo supuesto.
    let cota_vereda = |e: f64, n: f64, l: Option<Lado>| -> Option<(f64, BTreeSet<Parametro>)> {
        if let Some(c) = par.cota_vereda {
            return Some((c, par.supuestos(&[Parametro::CotaVereda])));
        }
        if let Some(q) = borde_de(l).and_then(|b| proyectar(b, e, n))
            && let Some(z) = q.cota
        {
            return Some((
                z + par.altura_sardinel + par.pendiente_transversal * q.distancia,
                par.supuestos(&[
                    Parametro::AlturaSardinel,
                    Parametro::Pendiente,
                    Parametro::CotaVereda,
                ]),
            ));
        }
        let v = ve.iter().min_by(|a, b| {
            (a.este - e)
                .hypot(a.norte - n)
                .total_cmp(&(b.este - e).hypot(b.norte - n))
        })?;
        Some((v.cota?, par.supuestos(&[Parametro::CotaVereda])))
    };

    // Las polilineas de fachada, muro y lote, y el ancho de vereda.
    let frentes_tipos = [Tipo::Fachada, Tipo::Muro, Tipo::Lote];
    let lineas: Vec<reglas::Linea> = reglas::lineas(puntos, juego)
        .into_iter()
        .filter(|l| l.tipo.is_some_and(|t| frentes_tipos.contains(&t)))
        .collect();
    let mut frentes: Vec<Vec<usize>> = lineas.iter().map(|l| l.indices.clone()).collect();
    let en_lineas: HashSet<usize> = lineas
        .iter()
        .flat_map(|l| l.indices.iter().copied())
        .collect();
    for i in 0..puntos.len() {
        if es(i, &frentes_tipos) && !en_lineas.contains(&i) {
            frentes.push(vec![i]);
        }
    }
    let lineas_pts: Vec<Vec<Punto>> = lineas.iter().map(|l| pts(&l.indices)).collect();
    let terreno: Vec<Punto> = (0..puntos.len())
        .filter(|&i| tipos[i].is_some_and(Tipo::terreno))
        .map(|i| puntos[i].clone())
        .collect();
    let tin = Tin::de(&terreno);
    let mut corte: Vec<(usize, f64)> = Vec::new();
    let mut supuestos_corte = BTreeSet::new();
    for f in &frentes {
        let l = lado_de(f);
        let Some(borde) = borde_de(l) else {
            salida.push(
                Hallazgo::nuevo(Severidad::Aviso, Clase::SinBorde, pts(f))
                    .datos(vec![t(puntos[f[0]].descripcion.trim())]),
            );
            continue;
        };
        let (v, ancho) = f
            .iter()
            .filter_map(|&i| {
                proyectar(borde, puntos[i].este, puntos[i].norte).map(|q| (i, q.distancia))
            })
            .fold((f[0], f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
        let nombre = puntos[f[0]]
            .descripcion
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        if ancho < par.vereda_minima {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::VeredaEstrecha, pts(&[v]))
                    .valor(Some(ancho))
                    .datos(vec![t(nombre), t(m2(ancho)), t(m2(par.vereda_minima))]),
            );
        } else if ancho < par.vereda_recomendada {
            salida.push(
                Hallazgo::nuevo(Severidad::Aviso, Clase::VeredaJusta, pts(&[v]))
                    .valor(Some(ancho))
                    .datos(vec![t(nombre), t(m2(ancho)), t(m2(par.vereda_recomendada))]),
            );
        }
        if let Some(tin) = &tin {
            for &i in f {
                let p = &puntos[i];
                let (Some(diseno), Some(z)) = (
                    cota_vereda(p.este, p.norte, l),
                    tin.cota_en(p.este, p.norte),
                ) else {
                    continue;
                };
                corte.push((i, diseno.0 - z));
                supuestos_corte.extend(diseno.1);
            }
        }
    }
    if !corte.is_empty() {
        let min = corte.iter().map(|c| c.1).fold(f64::MAX, f64::min);
        let max = corte.iter().map(|c| c.1).fold(f64::MIN, f64::max);
        let indices: Vec<usize> = corte.iter().map(|c| c.0).collect();
        salida.push(
            Hallazgo::nuevo(Severidad::Info, Clase::CorteRelleno, pts(&indices))
                .datos(vec![
                    t(m((-min).max(0.0))),
                    t(m(max.max(0.0))),
                    t(corte.len().to_string()),
                ])
                .supone(supuestos_corte),
        );
    }

    // El sentido de la fachada mas cercana (para dibujar las puertas).
    let sentido_en = |p: &Punto| -> (f64, f64) {
        let cerca = lineas_pts
            .iter()
            .filter_map(|l| proyectar(l, p.este, p.norte))
            .min_by(|a, b| a.distancia.total_cmp(&b.distancia));
        if let Some(q) = cerca.filter(|q| q.distancia <= 2.0) {
            return (q.dir_e, q.dir_n);
        }
        en_eje(p.este, p.norte).map_or((1.0, 0.0), |q| (q.dir_e, q.dir_n))
    };

    // Las puertas: ¿enterradas?
    let mut sentidos = HashMap::new();
    for i in de(Tipo::Puerta) {
        let p = &puntos[i];
        sentidos.insert(i, sentido_en(p));
        let Some(z) = p.cota else { continue };
        let Some((diseno, supone)) = cota_vereda(p.este, p.norte, lado(p)) else {
            continue;
        };
        if z < diseno - TOLERANCIA {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::PuertaEnterrada, pts(&[i]))
                    .valor(Some(z))
                    .datos(vec![t(&p.nombre), t(m(z)), t(m(diseno)), t(m(z))])
                    .supone(supone),
            );
        }
    }

    // Las cocheras: cada COI con el COF que le sigue.
    let sin_par = |i: usize| {
        Hallazgo::nuevo(Severidad::Aviso, Clase::CocheraSinPar, pts(&[i]))
            .datos(vec![t(&puntos[i].nombre)])
    };
    let mut abierta: Option<usize> = None;
    let mut pares = Vec::new();
    for (i, tipo) in tipos.iter().enumerate() {
        match tipo {
            Some(Tipo::CocheraInicio) => {
                if let Some(a) = abierta {
                    salida.push(sin_par(a));
                }
                abierta = Some(i);
            }
            Some(Tipo::CocheraFin) => {
                match abierta {
                    Some(a) => pares.push((a, i)),
                    None => salida.push(sin_par(i)),
                }
                abierta = None;
            }
            _ => {}
        }
    }
    if let Some(a) = abierta {
        salida.push(sin_par(a));
    }
    for (ia, ib) in pares {
        let (a, b) = (&puntos[ia], &puntos[ib]);
        let ancho = (b.este - a.este).hypot(b.norte - a.norte);
        let (me, mn) = ((a.este + b.este) / 2.0, (a.norte + b.norte) / 2.0);
        let zs: Vec<f64> = [a.cota, b.cota].into_iter().flatten().collect();
        let l = lado(a);
        let q = borde_de(l).and_then(|b| proyectar(b, me, mn));
        let umbral = (!zs.is_empty()).then(|| zs.iter().sum::<f64>() / zs.len() as f64);
        let rampa = match (umbral, q) {
            (Some(u), Some(q)) if q.distancia > 1e-6 => q.cota.map(|z| (u - z) / q.distancia),
            _ => None,
        };
        salida.push(
            Hallazgo::nuevo(Severidad::Info, Clase::Cochera, pts(&[ia, ib]))
                .valor(Some(ancho))
                .datos(vec![
                    t(&a.nombre),
                    t(&b.nombre),
                    t(m2(ancho)),
                    t(rampa.map_or("—".to_string(), |r| pend(r * 100.0))),
                    t(m2(par.altura_sardinel)),
                ])
                .supone(par.supuestos(&[Parametro::AlturaSardinel])),
        );
        if let Some(r) = rampa
            && r.abs() > par.rampa_maxima + 1e-9
        {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::CocheraRampa, pts(&[ia, ib]))
                    .valor(Some(r * 100.0))
                    .datos(vec![
                        t(&a.nombre),
                        t(&b.nombre),
                        t(pend(r * 100.0)),
                        t(pend(par.rampa_maxima * 100.0)),
                    ]),
            );
        }
        if let Some(u) = umbral
            && let Some((diseno, supone)) = cota_vereda(me, mn, l)
            && u < diseno - TOLERANCIA
        {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::CocheraEnterrada, pts(&[ia, ib]))
                    .valor(Some(u))
                    .datos(vec![
                        t(&a.nombre),
                        t(&b.nombre),
                        t(m(u)),
                        t(m(diseno)),
                        t(m(u)),
                    ])
                    .supone(supone),
            );
        }
    }

    // La zona de un punto (de la pista a la casa) y lo supuesto.
    let zona = |p: &Punto| -> Option<(Zona, BTreeSet<Parametro>)> {
        let l = lado(p)?;
        let q = proyectar(borde_de(Some(l))?, p.este, p.norte)?;
        let o_borde = en_eje(q.este, q.norte)?.desplazamiento.abs();
        let o_p = en_eje(p.este, p.norte)?.desplazamiento.abs();
        let delta = o_p - o_borde;
        let z = if delta < -par.ancho_cuneta {
            Zona::Calzada
        } else if delta < 0.0 {
            Zona::Cuneta
        } else if delta < par.ancho_sardinel {
            Zona::Sardinel
        } else {
            Zona::Vereda
        };
        Some((
            z,
            par.supuestos(&[Parametro::AnchoCuneta, Parametro::AnchoSardinel]),
        ))
    };

    // Las tapas: a la cota de diseño.
    for i in 0..puntos.len() {
        if !es(
            i,
            &[
                Tipo::Buzon,
                Tipo::CajaAgua,
                Tipo::CajaDesague,
                Tipo::CajaLuz,
            ],
        ) {
            continue;
        }
        let p = &puntos[i];
        let Some(z) = p.cota else { continue };
        let zn = zona(p);
        let diseno = match &zn {
            Some((Zona::Calzada, sup)) => {
                let Some(q) = en_eje(p.este, p.norte) else {
                    continue;
                };
                let Some(z_eje) = q.cota else { continue };
                let mut s = par.supuestos(&[Parametro::Rasante, Parametro::Pendiente]);
                s.extend(sup.iter().copied());
                (z_eje - par.pendiente_transversal * q.distancia, s)
            }
            _ => match cota_vereda(p.este, p.norte, lado(p)) {
                Some(d) => d,
                None => continue,
            },
        };
        let dif = diseno.0 - z;
        if dif.abs() < 0.0005 {
            continue;
        }
        let sev = if dif.abs() > 0.02 {
            Severidad::Aviso
        } else {
            Severidad::Info
        };
        let clase = if dif > 0.0 {
            Clase::TapaSubir
        } else {
            Clase::TapaBajar
        };
        salida.push(
            Hallazgo::nuevo(sev, clase, pts(&[i]))
                .valor(Some(diseno.0))
                .datos(vec![
                    Dato::Tipo(tipos[i].unwrap_or(Tipo::Buzon)),
                    t(&p.nombre),
                    t(m(dif.abs())),
                    t(m(diseno.0)),
                ])
                .supone(diseno.1),
        );
    }

    // Postes, arboles, grifos y señales: ¿en la pista?, y su paso libre. El
    // lado y los puntos de cada frente, una vez (se rehacian por cada poste).
    let frentes_con_lado: Vec<(Option<Lado>, Vec<Punto>)> =
        frentes.iter().map(|f| (lado_de(f), pts(f))).collect();
    for i in 0..puntos.len() {
        if !es(i, &[Tipo::Poste, Tipo::Arbol, Tipo::Grifo, Tipo::Senal]) {
            continue;
        }
        let p = &puntos[i];
        let tipo = tipos[i].unwrap_or(Tipo::Poste);
        let Some((z, sup)) = zona(p) else { continue };
        if z != Zona::Vereda {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::Reubicar, pts(&[i]))
                    .datos(vec![Dato::Tipo(tipo), t(&p.nombre), Dato::Zona(z)])
                    .supone(sup),
            );
            continue;
        }
        let l = lado(p);
        let Some(frente) = frentes_con_lado
            .iter()
            .filter(|(lf, _)| *lf == l)
            .filter_map(|(_, f)| proyectar(f, p.este, p.norte))
            .min_by(|a, b| a.distancia.total_cmp(&b.distancia))
        else {
            continue;
        };
        let tam = if tipo.punto_en_borde_hacia_el_eje() {
            par.tamano(Some(tipo)).unwrap_or(0.0)
        } else {
            0.0
        };
        let paso = (frente.distancia - tam).max(0.0);
        if paso < par.paso_libre {
            salida.push(
                Hallazgo::nuevo(Severidad::Error, Clase::PasoLibre, pts(&[i]))
                    .valor(Some(paso))
                    .datos(vec![
                        Dato::Tipo(tipo),
                        t(&p.nombre),
                        t(m2(paso)),
                        t(m2(par.paso_libre)),
                    ])
                    .supone(if tam > 0.0 {
                        par.supuestos(&[Parametro::Tamano])
                    } else {
                        BTreeSet::new()
                    }),
            );
        }
    }

    // Los BM: su numero (los sin numero, el siguiente libre), su sitio y los
    // repetidos.
    let bms = de(Tipo::Bm);
    let numeros: Vec<Option<i32>> = bms
        .iter()
        .map(|&i| reglas::codigo(&puntos[i].descripcion).and_then(|c| c.numero))
        .collect();
    let mut usados: BTreeSet<i32> = numeros.iter().flatten().copied().collect();
    let mut siguiente = usados.iter().next_back().copied().unwrap_or(0) + 1;
    let mut etiquetas = HashMap::new();
    for (k, &i) in bms.iter().enumerate() {
        let n = match numeros[k] {
            Some(n) => n,
            None => {
                while usados.contains(&siguiente) {
                    siguiente += 1;
                }
                let asignado = siguiente;
                usados.insert(asignado);
                salida.push(
                    Hallazgo::nuevo(Severidad::Info, Clase::BmAsignado, pts(&[i]))
                        .valor(Some(f64::from(asignado)))
                        .datos(vec![t(&puntos[i].nombre), t(etiqueta_bm(asignado))]),
                );
                asignado
            }
        };
        etiquetas.insert(i, etiqueta_bm(n));
    }
    let mut por_numero: Vec<(i32, Vec<usize>)> = Vec::new();
    for (k, &i) in bms.iter().enumerate() {
        if let Some(n) = numeros[k] {
            match por_numero.iter_mut().find(|(x, _)| *x == n) {
                Some(g) => g.1.push(i),
                None => por_numero.push((n, vec![i])),
            }
        }
    }
    for (n, v) in por_numero.iter().filter(|(_, v)| v.len() > 1) {
        salida.push(
            Hallazgo::nuevo(Severidad::Aviso, Clase::BmRepetido, pts(v))
                .valor(Some(f64::from(*n)))
                .datos(vec![t(etiqueta_bm(*n)), t(v.len().to_string())]),
        );
    }
    if con_eje {
        for &i in &bms {
            let b = &puntos[i];
            let Some(q) = en_eje(b.este, b.norte) else {
                continue;
            };
            salida.push(
                Hallazgo::nuevo(Severidad::Info, Clase::Bm, pts(&[i]))
                    .valor(b.cota)
                    .datos(vec![
                        t(etiquetas[&i].clone()),
                        t(progresiva(q.progresiva)),
                        Dato::Lado(if q.desplazamiento >= 0.0 {
                            Lado::Izquierda
                        } else {
                            Lado::Derecha
                        }),
                        t(m2(q.distancia)),
                    ]),
            );
        }
    }

    // Los codigos desconocidos y, sin los de las reglas, lo deducido.
    let desconocidos: Vec<usize> = de(Tipo::Desconocido);
    if !desconocidos.is_empty() {
        let mut cuentas: Vec<(String, usize)> = Vec::new();
        for &i in &desconocidos {
            let k = reglas::codigo(&puntos[i].descripcion)
                .map(|c| c.letras)
                .unwrap_or_else(|| puntos[i].descripcion.trim().to_string());
            match cuentas.iter_mut().find(|(x, _)| *x == k) {
                Some(c) => c.1 += 1,
                None => cuentas.push((k, 1)),
            }
        }
        cuentas.sort_by_key(|c| std::cmp::Reverse(c.1));
        let lista = cuentas
            .iter()
            .map(|(k, n)| format!("{k} ({n})"))
            .collect::<Vec<_>>()
            .join(", ");
        salida.push(
            Hallazgo::nuevo(Severidad::Aviso, Clase::Desconocidos, pts(&desconocidos))
                .datos(vec![t(lista)]),
        );
    }
    if !reglas::usa_codigos_de_vereda(puntos) {
        let mut deducidos: Vec<(String, Tipo)> = Vec::new();
        for (i, p) in puntos.iter().enumerate() {
            let (Some(c), Some(tp)) = (reglas::codigo(&p.descripcion), tipos[i]) else {
                continue;
            };
            if matches!(tp, Tipo::Desconocido | Tipo::SinCodigo)
                || tp.codigos().contains(&c.letras.as_str())
            {
                continue;
            }
            if !deducidos.iter().any(|(l, x)| *l == c.letras && *x == tp) {
                deducidos.push((c.letras, tp));
            }
        }
        if !deducidos.is_empty() {
            let lista = deducidos
                .iter()
                .map(|(l, tp)| {
                    format!("{l} → {}", tp.codigos().first().copied().unwrap_or(tp.id()))
                })
                .collect::<Vec<_>>()
                .join(", ");
            salida.push(
                Hallazgo::nuevo(Severidad::Info, Clase::Inferidos, Vec::new())
                    .datos(vec![t(lista)]),
            );
        }
    }

    salida.sort_by_key(|h| h.severidad);
    Resultado {
        hallazgos: salida,
        eje: if con_eje { eje.clone() } else { Vec::new() },
        bordes: bordes.clone(),
        etiquetas_bm: etiquetas,
        tin,
        sentido_de_puertas: sentidos,
        corte_relleno: corte,
        centros,
    }
}

#[cfg(test)]
mod pruebas {
    //! `ReglasDeVeredaTest.kt`, con una calle inventada: el eje (`EJ`) por
    //! y = 0 de oeste a este, los bordes (`BC`) a 3 m a cada lado, a 99.95,
    //! y el eje a 100.00.
    use super::*;
    use crate::reglas::pruebas::p;

    fn q(n: &str, e: f64, no: f64, z: f64, d: &str) -> Punto {
        p(n, e, no, Some(z), d)
    }

    fn calle() -> Vec<Punto> {
        vec![
            q("E1", 0.0, 0.0, 100.0, "EJ"),
            q("E2", 20.0, 0.0, 100.0, "EJ"),
            q("E3", 40.0, 0.0, 100.0, "EJ"),
            q("B1", 0.0, 3.0, 99.95, "BC"),
            q("B2", 20.0, 3.0, 99.95, "BC"),
            q("B3", 40.0, 3.0, 99.95, "BC"),
            q("B4", 0.0, -3.0, 99.95, "BC"),
            q("B5", 20.0, -3.0, 99.95, "BC"),
            q("B6", 40.0, -3.0, 99.95, "BC"),
            q("T1", 10.0, 8.0, 100.6, "TN"),
            q("T2", 10.0, -8.0, 100.5, "TN"),
        ]
    }

    fn con(extra: Vec<Punto>) -> Vec<Punto> {
        let mut v = calle();
        v.extend(extra);
        v
    }

    fn analizar_con(ps: &[Punto], par: &Parametros) -> Resultado {
        analizar(ps, &reglas::para_archivo(ps), par, 3)
    }

    fn rev(ps: &[Punto]) -> Resultado {
        analizar_con(ps, &Parametros::default())
    }

    fn de(r: &Resultado, c: Clase) -> Vec<&Hallazgo> {
        r.hallazgos.iter().filter(|h| h.clase == c).collect()
    }

    fn nombres(h: &Hallazgo) -> Vec<&str> {
        h.puntos.iter().map(|p| p.nombre.as_str()).collect()
    }

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn el_ancho_de_vereda_de_una_fachada_da_error_y_aviso() {
        let ps = con(vec![
            q("C1", 0.0, 4.0, 100.2, "CA1"),
            q("C2", 10.0, 4.0, 100.2, "CA1"),
            q("C3", 20.0, 4.4, 100.2, "CA2"),
            q("C4", 40.0, 4.4, 100.2, "CA2"),
            q("M1", 0.0, -5.0, 100.2, "MU1"),
            q("M2", 40.0, -5.0, 100.2, "MU1"),
        ]);
        let r = rev(&ps);
        let error = de(&r, Clase::VeredaEstrecha);
        assert_eq!(error.len(), 1, "el muro, a 2 m, cabe");
        assert_eq!(error[0].severidad, Severidad::Error);
        assert!(cerca(error[0].valor.unwrap(), 1.0));
        let aviso = de(&r, Clase::VeredaJusta);
        assert_eq!(aviso.len(), 1);
        assert_eq!(aviso[0].severidad, Severidad::Aviso);
        assert!(cerca(aviso[0].valor.unwrap(), 1.4));
        assert_eq!(
            r.bordes.keys().copied().collect::<Vec<_>>(),
            [Lado::Izquierda, Lado::Derecha]
        );
    }

    #[test]
    fn una_puerta_enterrada_dice_a_que_cota_bajar_la_vereda_y_lo_que_supone() {
        let ps = con(vec![
            q("C1", 0.0, 4.0, 100.2, "CA1"),
            q("C2", 10.0, 4.0, 100.2, "CA1"),
            q("P1", 5.0, 4.0, 100.05, "PU"),
            q("P2", 8.0, 4.0, 100.30, "PU"),
        ]);
        let r = rev(&ps);
        let h = de(&r, Clase::PuertaEnterrada);
        assert_eq!(h.len(), 1);
        assert_eq!(nombres(h[0]), ["P1"]);
        assert!(cerca(h[0].valor.unwrap(), 100.05));
        // 99.95 + 0.15 de sardinel + 2 % × 1 m.
        assert_eq!(h[0].datos[2].texto(), Some("100.120"));
        assert!(h[0].supone.contains(&Parametro::AlturaSardinel));
        assert!(h[0].supone.contains(&Parametro::Pendiente));
        // El vano va en la linea de la fachada (de oeste a este).
        let i = ps.iter().position(|p| p.nombre == "P1").unwrap();
        assert!(cerca(r.sentido_de_puertas[&i].0, 1.0));
        let todos = Parametros {
            puestos: Parametro::TODOS.into_iter().collect(),
            ..Parametros::default()
        };
        assert!(
            de(&analizar_con(&ps, &todos), Clase::PuertaEnterrada)[0]
                .supone
                .is_empty()
        );
    }

    #[test]
    fn cada_coi_va_con_el_cof_que_le_sigue_con_su_ancho_su_rampa_y_si_esta_enterrada() {
        let ps = con(vec![
            q("G1", 10.0, -5.0, 100.40, "COI"),
            q("G2", 13.0, -5.0, 100.40, "COF"),
            q("G3", 30.0, -5.0, 100.10, "COI"),
            q("G4", 33.0, -5.0, 100.10, "COF"),
            q("G5", 36.0, -5.0, 100.10, "COF"),
        ]);
        let r = rev(&ps);
        let cocheras = de(&r, Clase::Cochera);
        assert_eq!(
            cocheras.iter().map(|h| nombres(h)).collect::<Vec<_>>(),
            [vec!["G1", "G2"], vec!["G3", "G4"]]
        );
        assert!(cerca(cocheras[0].valor.unwrap(), 3.0));
        let rampa = de(&r, Clase::CocheraRampa);
        assert_eq!(rampa.len(), 1);
        assert_eq!(rampa[0].severidad, Severidad::Error);
        assert!(cerca(rampa[0].valor.unwrap(), 22.5));
        let enterrada = de(&r, Clase::CocheraEnterrada);
        assert_eq!(enterrada.len(), 1);
        assert_eq!(nombres(enterrada[0]), ["G3", "G4"]);
        assert!(cerca(enterrada[0].valor.unwrap(), 100.10));
        assert_eq!(nombres(de(&r, Clase::CocheraSinPar)[0]), ["G5"]);
    }

    #[test]
    fn un_poste_en_la_calzada_se_reubica_y_en_la_vereda_se_mira_su_paso_libre() {
        let ps = con(vec![
            q("C3", 20.0, 4.4, 100.2, "CA2"),
            q("C4", 40.0, 4.4, 100.2, "CA2"),
            q("PO1", 15.0, 2.0, 100.0, "PO"),
            q("PO2", 35.0, 3.5, 100.1, "PO"),
            q("PO3", 25.0, 3.2, 100.1, "PO"),
            q("AR1", 15.0, -3.1, 100.0, "AR"),
        ]);
        let r = rev(&ps);
        let reubicar = de(&r, Clase::Reubicar);
        let mut n: Vec<&str> = reubicar
            .iter()
            .map(|h| h.puntos[0].nombre.as_str())
            .collect();
        n.sort_unstable();
        assert_eq!(n, ["AR1", "PO1"]);
        let zona_de = |nombre: &str| {
            reubicar
                .iter()
                .find(|h| h.puntos[0].nombre == nombre)
                .unwrap()
                .datos[2]
                .clone()
        };
        assert_eq!(zona_de("PO1"), Dato::Zona(Zona::Calzada));
        assert_eq!(
            zona_de("AR1"),
            Dato::Zona(Zona::Sardinel),
            "el arbol, en el sardinel"
        );
        let paso = de(&r, Clase::PasoLibre);
        assert_eq!(paso.len(), 1);
        assert_eq!(nombres(paso[0]), ["PO2"]);
        assert!(cerca(paso[0].valor.unwrap(), 0.60));
        assert!(paso[0].supone.contains(&Parametro::Tamano));
    }

    #[test]
    fn el_centro_de_lo_medido_en_su_borde_se_aleja_del_eje_por_los_dos_lados() {
        let ps = con(vec![
            q("PO1", 15.0, 2.0, 100.0, "PO"),
            q("AR1", 15.0, -3.6, 100.0, "AR"),
            q("BZ1", 10.0, 1.0, 99.9, "BZ"),
            q("PU1", 5.0, 4.0, 100.2, "PU"),
        ]);
        let i = |n: &str| ps.iter().position(|p| p.nombre == n).unwrap();
        let r = rev(&ps);
        let po = r.centros[&i("PO1")];
        assert!(cerca(po.0, 15.0) && cerca(po.1, 2.15));
        assert!(cerca(r.centros[&i("AR1")].1, -3.8));
        assert!(cerca(r.centros[&i("BZ1")].1, 1.3));
        assert!(!r.centros.contains_key(&i("PU1")), "una puerta, no");
        let mut grande = Parametros::default();
        grande.tamanos.insert(Tipo::Poste, 1.0);
        assert!(cerca(analizar_con(&ps, &grande).centros[&i("PO1")].1, 2.5));
    }

    #[test]
    fn sin_eje_lo_medido_en_su_borde_se_toma_por_su_centro_y_se_dice() {
        let ps = vec![
            q("B1", 0.0, 3.0, 99.95, "BC"),
            q("B2", 20.0, 3.0, 99.95, "BC"),
            q("PO1", 15.0, 3.5, 100.0, "PO"),
            q("GR1", 5.0, 3.5, 100.0, "GR"),
        ];
        let r = rev(&ps);
        assert!(r.centros.is_empty());
        let info = de(&r, Clase::CentroSinEje);
        assert_eq!(info[0].severidad, Severidad::Info);
        assert_eq!(info[0].puntos.len(), 2);
        assert_eq!(de(&r, Clase::SinEje)[0].severidad, Severidad::Aviso);
    }

    #[test]
    fn las_tapas_se_nivelan_a_la_vereda_o_a_la_rasante_en_la_calzada() {
        let ps = con(vec![
            q("BZ1", 18.0, 0.5, 99.90, "BZ"),
            q("CA1", 8.0, 3.6, 100.0, "CAG"),
        ]);
        let r = rev(&ps);
        let subir = de(&r, Clase::TapaSubir);
        let de_n = |n: &str| subir.iter().find(|h| h.puntos[0].nombre == n).unwrap();
        assert!(cerca(de_n("BZ1").valor.unwrap(), 99.99));
        assert!(de_n("BZ1").supone.contains(&Parametro::Rasante));
        assert!(cerca(de_n("CA1").valor.unwrap(), 100.112));
    }

    #[test]
    fn los_bm_se_numeran_se_avisan_los_repetidos_y_se_ubican_por_el_eje() {
        let ps = con(vec![
            q("X1", 2.0, -4.0, 100.2, "BM1"),
            q("X2", 8.0, -4.0, 100.3, "BM3"),
            q("X3", 12.0, -4.0, 100.1, "BM1"),
            q("X4", 16.0, 5.0, 100.4, "BM"),
        ]);
        let r = rev(&ps);
        let etiquetas: Vec<&str> = (11..15).map(|i| r.etiquetas_bm[&i].as_str()).collect();
        assert_eq!(etiquetas, ["BM-01", "BM-03", "BM-01", "BM-04"]);
        assert_eq!(nombres(de(&r, Clase::BmRepetido)[0]), ["X1", "X3"]);
        assert_eq!(de(&r, Clase::BmAsignado)[0].datos[1].texto(), Some("BM-04"));
        let bm = de(&r, Clase::Bm);
        let x2 = bm.iter().find(|h| h.puntos[0].nombre == "X2").unwrap();
        assert_eq!(
            x2.datos,
            [
                t("BM-03"),
                t("0+008.00"),
                Dato::Lado(Lado::Derecha),
                t("4.00")
            ]
        );
        let x4 = bm.iter().find(|h| h.puntos[0].nombre == "X4").unwrap();
        assert_eq!(x4.datos[2], Dato::Lado(Lado::Izquierda));
    }

    #[test]
    fn los_codigos_desconocidos_son_terreno_en_rojo_con_su_lista() {
        let ps = con(vec![
            q("Q1", 5.0, 5.0, 100.0, "XYZ"),
            q("Q2", 6.0, 5.0, 100.0, "XYZ"),
            q("Q3", 7.0, 5.0, 100.0, "QQ9"),
        ]);
        let juego = reglas::para_archivo(&ps);
        assert_eq!(juego.tipo(ps.last().unwrap()), Some(Tipo::Desconocido));
        assert_eq!(
            crate::leyenda::de(&ps, &juego)
                .estilo(ps.last().unwrap())
                .color,
            Some(reglas::ROJO)
        );
        let r = rev(&ps);
        let h = de(&r, Clase::Desconocidos);
        assert_eq!(h[0].severidad, Severidad::Aviso);
        assert_eq!(h[0].datos, [t("XYZ (2), QQ (1)")]);
        assert!(
            r.tin
                .as_ref()
                .unwrap()
                .puntos
                .iter()
                .any(|p| p.nombre == "Q1"),
            "son terreno"
        );
    }

    #[test]
    fn sin_los_codigos_de_vereda_se_dice_lo_deducido_de_los_nombres() {
        let ps: Vec<Punto> = ["EST", "ARBOL", "POSTE", "BUZ", "M6"]
            .iter()
            .enumerate()
            .map(|(i, d)| q(&i.to_string(), i as f64, 0.0, 10.0, d))
            .collect();
        let r = rev(&ps);
        let h = de(&r, Clase::Inferidos);
        assert!(
            h[0].datos[0].texto().unwrap().contains("ARBOL → AR"),
            "{:?}",
            h[0].datos
        );
    }

    #[test]
    fn el_corte_y_relleno_de_una_fachada_sobre_el_terreno() {
        let ps = con(vec![
            q("C1", 10.0, 5.0, 100.2, "CA1"),
            q("C2", 12.0, 5.0, 100.2, "CA1"),
        ]);
        let r = rev(&ps);
        assert!(!r.corte_relleno.is_empty());
        assert_eq!(de(&r, Clase::CorteRelleno).len(), 1);
    }

    #[test]
    fn los_parametros_se_guardan_y_se_leen() {
        let mut p = Parametros {
            altura_sardinel: 0.18,
            cota_vereda: Some(101.5),
            puestos: [Parametro::AlturaSardinel, Parametro::CotaVereda]
                .into_iter()
                .collect(),
            ..Parametros::default()
        };
        p.tamanos.insert(Tipo::Arbol, 0.7);
        assert_eq!(Parametros::leer(&p.escribir()), p);
        assert_eq!(Parametros::leer(""), Parametros::default());
        assert_eq!(progresiva(1250.0), "1+250.00");
        assert_eq!(etiqueta_bm(3), "BM-03");
    }
}
