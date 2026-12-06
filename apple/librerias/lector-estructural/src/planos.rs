//! **Las plantas y los alzados de un modelo de cálculo, dibujados** (29-nov-2026, el usuario, con un `.edb` real:
//! la planta de un piso salía como «una rejilla de líneas finas y un cuadrado grueso: prácticamente inútil»).
//!
//! De cada piso sale **su planta estructural** y de cada eje de la rejilla **su alzado**, como los dibuja un
//! programa de cálculo, en metros y en el plano de la vista:
//!
//! - **planta**: las columnas que llegan al piso con su sección rellena (su forma de verdad, girada y en su punto de
//!   inserción), las vigas del piso con su ancho y el nombre de su sección, las losas sombreadas, los muros con su
//!   espesor, los arriostres que llegan al piso, los apoyos, los ejes con su nombre en un círculo en cada extremo,
//!   las cotas entre ejes (parciales y total) y el nombre y la cota del piso;
//! - **alzado** de un eje: lo que está en su plano (columnas y vigas con su canto, arriostres con su grosor, muros),
//!   las vigas que lo cruzan cortadas con su sección, las losas que lo cruzan con su espesor, los niveles con su
//!   nombre y su cota, los ejes que lo cruzan con su círculo y las cotas entre ellos y entre pisos.
//!
//! Cada cosa en su capa ([`CAPAS`], con su color de AutoCAD y su grosor de línea): la app las pasa a DXF y las abre
//! en el visor de planos, con su lista de capas para encender y apagar.

use crate::geometria::{SeccionPuesta, orejas, seccion_puesta};
use crate::modelo::*;
use crate::texto::corto;

/// Una capa: su nombre, su color (índice de AutoCAD) y su grosor de línea (centésimas de milímetro).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capa {
    pub nombre: &'static str,
    pub color: u8,
    pub grosor: u16,
}

const fn capa(nombre: &'static str, color: u8, grosor: u16) -> Capa {
    Capa {
        nombre,
        color,
        grosor,
    }
}

/// Las capas de los dibujos, por su número.
pub const CAPAS: [Capa; 16] = [
    capa("Estructura - Ejes", 8, 13),
    capa("Estructura - Rotulos de ejes", 7, 25),
    capa("Estructura - Cotas", 7, 13),
    capa("Estructura - Losas", 9, 13),
    capa("Estructura - Bordes de losa", 8, 18),
    capa("Estructura - Vigas de acero", 30, 25),
    capa("Estructura - Vigas de hormigon", 42, 25),
    capa("Estructura - Columnas de acero", 5, 25),
    capa("Estructura - Columnas de hormigon", 8, 25),
    capa("Estructura - Muros", 8, 35),
    capa("Estructura - Arriostres", 3, 25),
    capa("Estructura - Apoyos", 1, 25),
    capa("Estructura - Niveles", 7, 13),
    capa("Estructura - Etiquetas", 8, 9),
    capa("Estructura - Titulo", 7, 25),
    capa("Estructura - Otras barras", 6, 18),
];
const EJES: usize = 0;
const ROTULOS: usize = 1;
const COTAS: usize = 2;
const LOSAS: usize = 3;
const BORDES: usize = 4;
const VIGAS_ACERO: usize = 5;
const VIGAS_HORMIGON: usize = 6;
const COLUMNAS_ACERO: usize = 7;
const COLUMNAS_HORMIGON: usize = 8;
const MUROS: usize = 9;
const ARRIOSTRES: usize = 10;
const APOYOS: usize = 11;
const NIVELES: usize = 12;
const ETIQUETAS: usize = 13;
const TITULO: usize = 14;
const OTRAS: usize = 15;

/// Un texto ya colocado: `h` 0 izquierda, 1 derecha, 2 centro; `v` 0 arriba, 1 medio, 2 abajo; `giro` en grados.
#[derive(Debug, Clone, PartialEq)]
pub struct Letrero {
    pub capa: usize,
    pub x: f64,
    pub y: f64,
    pub alto: f64,
    pub giro: f64,
    pub h: u8,
    pub v: u8,
    pub texto: String,
}

/// Lo que se dibuja, en metros y en el plano de la vista.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dibujo {
    /// capa, x0, y0, x1, y1.
    pub rayas: Vec<(usize, [f64; 4])>,
    /// capa, cx, cy, radio, a0, a1 (grados, antihorario).
    pub arcos: Vec<(usize, [f64; 5])>,
    /// capa, x0, y0, x1, y1, x2, y2.
    pub rellenos: Vec<(usize, [f64; 6])>,
    pub letreros: Vec<Letrero>,
}

impl Dibujo {
    fn raya(&mut self, c: usize, a: [f64; 2], b: [f64; 2]) {
        if a.iter().chain(b.iter()).all(|x| x.is_finite())
            && (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-9
        {
            self.rayas.push((c, [a[0], a[1], b[0], b[1]]));
        }
    }
    fn contorno(&mut self, c: usize, p: &[[f64; 2]]) {
        for k in 0..p.len() {
            self.raya(c, p[k], p[(k + 1) % p.len()]);
        }
    }
    fn circulo(&mut self, c: usize, o: [f64; 2], r: f64) {
        self.arcos.push((c, [o[0], o[1], r, 0.0, 360.0]));
    }
    fn relleno(&mut self, c: usize, p: &[[f64; 2]]) {
        if p.len() < 3 {
            return;
        }
        for [i, j, k] in orejas(p) {
            self.rellenos
                .push((c, [p[i][0], p[i][1], p[j][0], p[j][1], p[k][0], p[k][1]]));
        }
    }
    /// Un anillo (la sección de un tubo o de un cajón): el de fuera y el de dentro con los mismos puntos.
    fn anillo(&mut self, c: usize, fuera: &[[f64; 2]], dentro: &[[f64; 2]]) {
        let n = fuera.len();
        if n < 3 || dentro.len() != n {
            self.relleno(c, fuera);
            return;
        }
        // El de dentro viene al revés: se le da la vuelta y se busca el punto que casa con el primero de fuera.
        let mut d: Vec<[f64; 2]> = dentro.to_vec();
        d.reverse();
        let k0 = (0..n)
            .min_by(|&a, &b| {
                let da = (d[a][0] - fuera[0][0]).hypot(d[a][1] - fuera[0][1]);
                let db = (d[b][0] - fuera[0][0]).hypot(d[b][1] - fuera[0][1]);
                da.total_cmp(&db)
            })
            .unwrap_or(0);
        for k in 0..n {
            let (a, b) = (fuera[k], fuera[(k + 1) % n]);
            let (p, q) = (d[(k + k0) % n], d[(k + 1 + k0) % n]);
            self.rellenos
                .push((c, [a[0], a[1], b[0], b[1], q[0], q[1]]));
            self.rellenos
                .push((c, [a[0], a[1], q[0], q[1], p[0], p[1]]));
        }
    }
    fn letrero(
        &mut self,
        c: usize,
        p: [f64; 2],
        alto: f64,
        giro: f64,
        h: u8,
        v: u8,
        t: impl Into<String>,
    ) {
        let texto = t.into();
        if !texto.is_empty() && p[0].is_finite() && p[1].is_finite() && alto > 0.0 {
            self.letreros.push(Letrero {
                capa: c,
                x: p[0],
                y: p[1],
                alto,
                giro,
                h,
                v,
                texto,
            });
        }
    }

    /// La caja de lo dibujado (sin los textos): x0, y0, x1, y1.
    pub fn caja(&self) -> Option<[f64; 4]> {
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut pon = |x: f64, y: f64| {
            c[0] = c[0].min(x);
            c[1] = c[1].min(y);
            c[2] = c[2].max(x);
            c[3] = c[3].max(y);
        };
        for (_, r) in &self.rayas {
            pon(r[0], r[1]);
            pon(r[2], r[3]);
        }
        for (_, r) in &self.rellenos {
            pon(r[0], r[1]);
            pon(r[2], r[3]);
            pon(r[4], r[5]);
        }
        for (_, a) in &self.arcos {
            pon(a[0] - a[2], a[1] - a[2]);
            pon(a[0] + a[2], a[1] + a[2]);
        }
        (c[0] <= c[2]).then_some(c)
    }

    /// Si no hay nada.
    pub fn vacio(&self) -> bool {
        self.rayas.is_empty() && self.arcos.is_empty() && self.rellenos.is_empty()
    }
}

/// Una vista dibujada: una planta de un piso o el alzado de un eje.
#[derive(Debug, Clone, PartialEq)]
pub struct Vista2d {
    /// «planta» o «alzado».
    pub clase: &'static str,
    pub nombre: String,
    /// El piso de una planta y su cota (m).
    pub nivel: Option<String>,
    pub cota: Option<f64>,
    /// El plano de la vista: origen (m) y ejes (a la derecha, arriba, hacia quien mira).
    pub o: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
    pub dibujo: Dibujo,
}

/// Lo que se calcula una vez para todas las vistas: dónde está cada nudo y la sección de cada barra, en metros.
struct Previo<'a> {
    m: &'a ModeloEstructural,
    a: f64,
    nudos: Vec<[f64; 3]>,
    secciones: Vec<Option<SeccionPuesta>>,
    /// El radio del círculo de los ejes y el alto de los textos pequeños.
    radio: f64,
    letra: f64,
    /// Lo que se tolera al decir que algo está en una cota o en un plano (m).
    tol: f64,
}

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn xy(p: [f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}
fn mas(a: [f64; 2], b: [f64; 2], s: f64) -> [f64; 2] {
    [a[0] + b[0] * s, a[1] + b[1] * s]
}

/// Un giro de texto que se lee (entre −90° y 90°).
fn legible(g: f64) -> f64 {
    let mut g = g % 360.0;
    if g > 90.0 {
        g -= 180.0;
    }
    if g <= -90.0 {
        g += 180.0;
    }
    if g > 90.0 { g - 180.0 } else { g }
}

/// El alto de letra con que `t` cabe en un círculo de radio `r`.
fn alto_en_circulo(r: f64, t: &str) -> f64 {
    (r * 0.8).min(r * 1.7 / (0.6 * t.chars().count().max(1) as f64))
}

/// Si la barra es de acero (o de lo que no es hormigón).
fn de_hormigon(m: &ModeloEstructural, b: &Barra) -> bool {
    m.material_de_barra(b)
        .map(|n| {
            m.material(n)
                .map(|x| x.clase())
                .unwrap_or_else(|| clase_de_material(n))
        })
        .is_some_and(|c| matches!(c, ClaseDeMaterial::Hormigon | ClaseDeMaterial::Albanileria))
}

/// **Las vistas del modelo**: la planta de cada piso (de abajo arriba) y el alzado de cada eje recto.
pub fn vistas(m: &ModeloEstructural) -> Vec<Vista2d> {
    let a = m.unidades.a_metros;
    let Some((c0, c1)) = crate::geometria::caja(m) else {
        return Vec::new();
    };
    let lado = ((c1[0] - c0[0]).max(c1[1] - c0[1]) * a).max(1.0);
    let fino = (lado * 0.003).clamp(0.05, 0.3);
    let nudos: Vec<[f64; 3]> = m
        .nudos
        .iter()
        .map(|n| [n.p[0] * a, n.p[1] * a, n.p[2] * a])
        .collect();
    let secciones = m
        .barras
        .iter()
        .map(|b| seccion_puesta(m, b, 16, fino))
        .collect();
    let radio = (lado * 0.008).clamp(0.25, 1.2);
    let pr = Previo {
        m,
        a,
        nudos,
        secciones,
        radio,
        letra: (radio * 0.3).clamp(0.08, 0.35),
        tol: (lado * 1e-5).clamp(0.002, 0.02),
    };
    let mut v = Vec::new();
    for k in 0..m.pisos.len().min(200) {
        if let Some(x) = planta(&pr, k) {
            v.push(x);
        }
    }
    for g in m.ejes.iter().take(300) {
        if let Some(x) = alzado(&pr, g) {
            v.push(x);
        }
    }
    v
}

/// Los ejes de la rejilla en metros (los que tienen largo).
fn ejes_en_metros(pr: &Previo) -> Vec<(String, [f64; 2], [f64; 2])> {
    pr.m.ejes
        .iter()
        .map(|g| {
            (
                g.nombre.clone(),
                [g.a[0] * pr.a, g.a[1] * pr.a],
                [g.b[0] * pr.a, g.b[1] * pr.a],
            )
        })
        .filter(|(_, a, b)| (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-6)
        .collect()
}

/// Una cadena de cotas entre las posiciones `pos` (ya ordenadas) a lo largo de `dir`, en la recta que pasa por
/// `base` (la posición 0 está en `base`); `fuera`: hacia dónde quedan los textos. Con la total más afuera.
fn cotas(d: &mut Dibujo, pr: &Previo, pos: &[f64], base: [f64; 2], dir: [f64; 2], fuera: [f64; 2]) {
    if pos.len() < 2 {
        return;
    }
    let r = pr.radio;
    let giro = legible(dir[1].atan2(dir[0]).to_degrees());
    let punto = |s: f64, o: f64| mas(mas(base, dir, s), fuera, o);
    let tic = |d: &mut Dibujo, s: f64, o: f64| {
        let p = punto(s, o);
        let t = [
            (dir[0] + fuera[0]) * r * 0.25,
            (dir[1] + fuera[1]) * r * 0.25,
        ];
        d.raya(
            COTAS,
            [p[0] - t[0], p[1] - t[1]],
            [p[0] + t[0], p[1] + t[1]],
        );
        // La línea de referencia, corta.
        d.raya(COTAS, punto(s, o - r * 0.4), punto(s, o + r * 0.4));
    };
    let alto = pr.letra * 1.2;
    let fila = |d: &mut Dibujo, ps: &[f64], o: f64| {
        d.raya(COTAS, punto(ps[0], o), punto(ps[ps.len() - 1], o));
        for &s in ps {
            tic(d, s, o);
        }
        for w in ps.windows(2) {
            let medida = (w[1] - w[0]) / pr.a;
            if medida.abs() < 1e-9 {
                continue;
            }
            // Apoyado en la línea, hacia su «arriba» (el texto no la pisa, se lea como se lea).
            let g = giro.to_radians();
            let arriba = [-g.sin(), g.cos()];
            let p = mas(punto((w[0] + w[1]) / 2.0, o), arriba, alto * 0.3);
            d.letrero(COTAS, p, alto, giro, 2, 2, corto(medida));
        }
    };
    fila(d, pos, 0.0);
    if pos.len() > 2 {
        fila(d, &[pos[0], pos[pos.len() - 1]], r * 1.6);
    }
}

/// **La planta del piso `k`**.
fn planta(pr: &Previo, k: usize) -> Option<Vista2d> {
    let m = pr.m;
    let piso = m.pisos.get(k)?;
    let zs = piso.cota * pr.a;
    let tol = pr.tol;
    let mut d = Dibujo::default();
    let en = |z: f64| (z - zs).abs() <= tol;

    // --- Las losas del piso (horizontales a su cota), sombreadas, y sus bordes.
    for ar in &m.areas {
        if ar.tipo == TipoArea::Muro || ar.nudos.len() < 3 {
            continue;
        }
        let pts: Vec<[f64; 3]> = ar.nudos.iter().map(|&i| pr.nudos[i]).collect();
        if !pts.iter().all(|p| en(p[2])) {
            continue;
        }
        let p2: Vec<[f64; 2]> = pts.iter().map(|p| xy(*p)).collect();
        d.relleno(LOSAS, &p2);
        d.contorno(BORDES, &p2);
    }

    // --- Los muros que llegan al piso: su huella con su espesor.
    for ar in &m.areas {
        if ar.nudos.len() < 3 {
            continue;
        }
        let pts: Vec<[f64; 3]> = ar.nudos.iter().map(|&i| pr.nudos[i]).collect();
        let (zmin, zmax) = pts
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
        let vertical = ar.tipo == TipoArea::Muro
            || (ar.tipo != TipoArea::Losa
                && zmax - zmin > tol
                && crate::geometria::newell(&pts).is_some_and(|n| n[2].abs() < 0.1));
        if !vertical || !(zmax >= zs - tol && zmin < zs - tol) || zmax > zs + tol {
            continue;
        }
        // Los dos puntos más lejanos en planta: la línea del muro.
        let mut mejor = (0.0, 0, 0);
        for i in 0..pts.len() {
            for j in i + 1..pts.len() {
                let l = (pts[i][0] - pts[j][0]).hypot(pts[i][1] - pts[j][1]);
                if l > mejor.0 {
                    mejor = (l, i, j);
                }
            }
        }
        if mejor.0 < 1e-6 {
            continue;
        }
        let (p, q) = (xy(pts[mejor.1]), xy(pts[mejor.2]));
        let u = [(q[0] - p[0]) / mejor.0, (q[1] - p[1]) / mejor.0];
        let n = [-u[1], u[0]];
        let t = ar
            .espesor
            .map(|t| t * pr.a)
            .filter(|t| *t > 0.0 && t.is_finite())
            .unwrap_or(0.2)
            / 2.0;
        let r = [mas(p, n, -t), mas(q, n, -t), mas(q, n, t), mas(p, n, t)];
        d.relleno(MUROS, &r);
        d.contorno(MUROS, &r);
    }

    // --- Las barras: columnas que llegan al piso, vigas del piso y arriostres que llegan a él.
    let primero = k == 0;
    for (kb, b) in m.barras.iter().enumerate() {
        let (p, q) = (pr.nudos[b.i], pr.nudos[b.j]);
        let (bajo, alto) = if p[2] <= q[2] { (p, q) } else { (q, p) };
        let l = crate::modelo::distancia(p, q);
        if l <= 0.0 {
            continue;
        }
        let vertical = (alto[2] - bajo[2]) / l > 0.99;
        let horizontal = (alto[2] - bajo[2]).abs() <= tol;
        let hormigon = de_hormigon(m, b);
        let sec = pr.secciones[kb].as_ref();
        if vertical || b.tipo == TipoBarra::Columna && !horizontal {
            // Las que llegan desde abajo, las que lo atraviesan y, en el piso más bajo, las que salen de él.
            let llega = en(alto[2]) && bajo[2] < zs - tol;
            let cruza = bajo[2] < zs - tol && alto[2] > zs + tol;
            let sale = primero && en(bajo[2]);
            if !(llega || cruza || sale) {
                continue;
            }
            let c = if hormigon {
                COLUMNAS_HORMIGON
            } else {
                COLUMNAS_ACERO
            };
            // El punto del eje a la cota del piso (o su extremo).
            let s = ((zs - bajo[2]) / (alto[2] - bajo[2]).max(1e-12)).clamp(0.0, 1.0);
            let o = [
                bajo[0] + (alto[0] - bajo[0]) * s,
                bajo[1] + (alto[1] - bajo[1]) * s,
            ];
            if let Some(sp) = sec {
                let cs: Vec<Vec<[f64; 2]>> = sp
                    .contornos
                    .iter()
                    .map(|cc| cc.iter().map(|v| [o[0] + v[0], o[1] + v[1]]).collect())
                    .collect();
                if cs.len() >= 2 {
                    d.anillo(c, &cs[0], &cs[1]);
                } else if let Some(f) = cs.first() {
                    d.relleno(c, f);
                }
                for f in &cs {
                    d.contorno(c, f);
                }
                let maxx = cs[0].iter().map(|v| v[0]).fold(f64::MIN, f64::max);
                let maxy = cs[0].iter().map(|v| v[1]).fold(f64::MIN, f64::max);
                d.letrero(
                    ETIQUETAS,
                    [maxx + pr.letra * 0.3, maxy + pr.letra * 0.3],
                    pr.letra,
                    0.0,
                    0,
                    2,
                    b.nombre.clone(),
                );
            }
        } else if horizontal {
            if !en(p[2]) {
                continue;
            }
            let c = if hormigon {
                VIGAS_HORMIGON
            } else {
                VIGAS_ACERO
            };
            let (p2, q2) = (xy(p), xy(q));
            let lp = (q2[0] - p2[0]).hypot(q2[1] - p2[1]);
            let u = [(q2[0] - p2[0]) / lp, (q2[1] - p2[1]) / lp];
            let n = [-u[1], u[0]];
            let (w0, w1) = sec
                .and_then(|sp| sp.contornos.first())
                .map(|cc| {
                    cc.iter()
                        .map(|v| dot2([v[0], v[1]], n))
                        .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))
                })
                .filter(|(a, b)| b > a)
                .unwrap_or((-0.05, 0.05));
            let r = [
                mas(p2, n, w0),
                mas(q2, n, w0),
                mas(q2, n, w1),
                mas(p2, n, w1),
            ];
            d.contorno(c, &r);
            // El nombre de su sección, a lo largo, a su lado (si cabe).
            if let Some(s) = b.seccion.as_deref()
                && lp > pr.letra * (s.len() as f64 * 0.7 + 4.0)
            {
                let medio = [(p2[0] + q2[0]) / 2.0, (p2[1] + q2[1]) / 2.0];
                let giro = legible(u[1].atan2(u[0]).to_degrees());
                // Del lado de +n girado como el texto: encima de la viga en lo que se lee.
                let arriba = if (giro - u[1].atan2(u[0]).to_degrees()).abs() < 1.0 {
                    1.0
                } else {
                    -1.0
                };
                let w = if arriba > 0.0 { w1 } else { -w0 };
                d.letrero(
                    ETIQUETAS,
                    mas(medio, n, arriba * (w + pr.letra * 0.3)),
                    pr.letra,
                    giro,
                    2,
                    2,
                    s.to_string(),
                );
            }
        } else {
            // Inclinadas: las que llegan al piso, en planta.
            if !en(alto[2]) {
                continue;
            }
            let c = if b.tipo == TipoBarra::Arriostre {
                ARRIOSTRES
            } else {
                OTRAS
            };
            d.raya(c, xy(bajo), xy(alto));
            let u = [alto[0] - bajo[0], alto[1] - bajo[1]];
            if u[0].hypot(u[1]) > pr.letra * 6.0 {
                let medio = [(bajo[0] + alto[0]) / 2.0, (bajo[1] + alto[1]) / 2.0];
                d.letrero(
                    ETIQUETAS,
                    medio,
                    pr.letra,
                    legible(u[1].atan2(u[0]).to_degrees()),
                    2,
                    2,
                    b.nombre.clone(),
                );
            }
        }
    }

    // --- Los apoyos del piso.
    for ap in &m.apoyos {
        let Some(p) = pr.nudos.get(ap.nudo) else {
            continue;
        };
        if en(p[2]) {
            apoyo_en_planta(&mut d, pr, xy(*p), ap);
        }
    }

    let caja_estructura = d.caja();
    // --- Los ejes, con su círculo y su nombre en cada extremo, y las cotas entre ellos.
    ejes_en_planta(&mut d, pr);
    if d.vacio() {
        return None;
    }
    let caja = d.caja().or(caja_estructura)?;
    // --- El nombre del piso y su cota, arriba a la izquierda.
    let u = m.unidades.l();
    let alto = pr.radio * 0.9;
    d.letrero(
        TITULO,
        [caja[0], caja[3] + alto * 1.2],
        alto,
        0.0,
        0,
        2,
        format!(
            "{}   Z = {}{}{}",
            piso.nombre,
            if piso.cota > 0.0 { "+" } else { "" },
            corto(piso.cota),
            if u.is_empty() {
                String::new()
            } else {
                format!(" {u}")
            }
        ),
    );
    Some(Vista2d {
        clase: "planta",
        nombre: piso.nombre.clone(),
        nivel: Some(piso.nombre.clone()),
        cota: Some(zs),
        o: [0.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
        dibujo: d,
    })
}

/// El símbolo de un apoyo en planta: un cuadrado lleno (empotrado), un triángulo (articulado) o un triángulo con su
/// raya (deslizante, muelle).
fn apoyo_en_planta(d: &mut Dibujo, pr: &Previo, o: [f64; 2], ap: &Apoyo) {
    let s = pr.radio * 0.35;
    match ap.clase() {
        ClaseDeApoyo::Empotrado => {
            let r = [
                [o[0] - s, o[1] - s],
                [o[0] + s, o[1] - s],
                [o[0] + s, o[1] + s],
                [o[0] - s, o[1] + s],
            ];
            d.relleno(APOYOS, &r);
            d.contorno(APOYOS, &r);
        }
        c => {
            let t = [
                [o[0] - s, o[1] - s * 0.8],
                [o[0] + s, o[1] - s * 0.8],
                [o[0], o[1] + s],
            ];
            d.contorno(APOYOS, &t);
            if c != ClaseDeApoyo::Articulado {
                d.raya(
                    APOYOS,
                    [o[0] - s * 1.2, o[1] - s * 1.1],
                    [o[0] + s * 1.2, o[1] - s * 1.1],
                );
            }
        }
    }
}

/// Los ejes en planta y sus cotas.
fn ejes_en_planta(d: &mut Dibujo, pr: &Previo) {
    let ejes = ejes_en_metros(pr);
    let r = pr.radio;
    for (n, a, b) in &ejes {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        d.raya(EJES, *a, *b);
        for (p, s) in [(*a, -1.0), (*b, 1.0)] {
            let c = mas(p, u, r * s);
            d.circulo(ROTULOS, c, r);
            d.letrero(ROTULOS, c, alto_en_circulo(r, n), 0.0, 2, 1, n.clone());
        }
    }
    // Las cotas: por familias de ejes paralelos, a lo ancho, delante de sus círculos del principio.
    let mut familias: Vec<(f64, Vec<usize>)> = Vec::new();
    for (k, (_, a, b)) in ejes.iter().enumerate() {
        let mut ang = (b[1] - a[1])
            .atan2(b[0] - a[0])
            .to_degrees()
            .rem_euclid(180.0);
        if ang > 179.5 {
            ang -= 180.0;
        }
        match familias.iter_mut().find(|(g, _)| (g - ang).abs() < 0.5) {
            Some((_, v)) => v.push(k),
            None => familias.push((ang, vec![k])),
        }
    }
    for (ang, v) in familias {
        if v.len() < 2 {
            continue;
        }
        let u = [ang.to_radians().cos(), ang.to_radians().sin()];
        let n = [-u[1], u[0]];
        let mut pos: Vec<f64> = v.iter().map(|&k| dot2(ejes[k].1, n)).collect();
        pos.sort_by(f64::total_cmp);
        pos.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let t0 = v
            .iter()
            .map(|&k| dot2(ejes[k].1, u).min(dot2(ejes[k].2, u)))
            .fold(f64::MAX, f64::min);
        // La recta de las cotas: más allá de los círculos del principio.
        let t = t0 - r * 3.2;
        let base = mas([0.0, 0.0], u, t);
        cotas(d, pr, &pos, base, n, [-u[0], -u[1]]);
    }
}

/// **El alzado del eje `g`**: lo que cae en su plano vertical.
fn alzado(pr: &Previo, g: &Eje) -> Option<Vista2d> {
    let m = pr.m;
    let a0 = [g.a[0] * pr.a, g.a[1] * pr.a];
    let b0 = [g.b[0] * pr.a, g.b[1] * pr.a];
    let l = (b0[0] - a0[0]).hypot(b0[1] - a0[1]);
    if l <= 1e-6 {
        return None;
    }
    let u = [(b0[0] - a0[0]) / l, (b0[1] - a0[1]) / l];
    let n = [-u[1], u[0]];
    let tol = pr.tol.max(0.01);
    // Un punto del modelo en el plano de la vista: (a lo largo del eje, cota).
    let en_vista = |p: [f64; 3]| [dot2([p[0] - a0[0], p[1] - a0[1]], u), p[2]];
    let fuera_del_plano = |p: [f64; 3]| dot2([p[0] - a0[0], p[1] - a0[1]], n);
    let en_plano = |p: [f64; 3]| fuera_del_plano(p).abs() <= tol;
    let mut d = Dibujo::default();

    // --- Las losas que lo cruzan: su espesor bajo su cota, a lo largo de lo que cortan.
    for ar in &m.areas {
        if ar.tipo == TipoArea::Muro || ar.nudos.len() < 3 {
            continue;
        }
        let pts: Vec<[f64; 3]> = ar.nudos.iter().map(|&i| pr.nudos[i]).collect();
        let z = pts[0][2];
        if !pts.iter().all(|p| (p[2] - z).abs() <= pr.tol) {
            continue;
        }
        // Dónde corta el eje a sus lados.
        let mut cortes: Vec<f64> = Vec::new();
        for k in 0..pts.len() {
            let (p, q) = (pts[k], pts[(k + 1) % pts.len()]);
            let (dp, dq) = (fuera_del_plano(p), fuera_del_plano(q));
            if (dp > tol && dq > tol) || (dp < -tol && dq < -tol) {
                continue;
            }
            if (dp - dq).abs() <= 1e-12 {
                // El lado va por el eje: sus dos extremos.
                cortes.push(en_vista(p)[0]);
                cortes.push(en_vista(q)[0]);
                continue;
            }
            let s = (dp / (dp - dq)).clamp(0.0, 1.0);
            let c = [p[0] + (q[0] - p[0]) * s, p[1] + (q[1] - p[1]) * s, z];
            cortes.push(en_vista(c)[0]);
        }
        cortes.sort_by(f64::total_cmp);
        cortes.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        if cortes.len() < 2 {
            continue;
        }
        let t = ar
            .espesor
            .map(|t| t * pr.a)
            .filter(|t| *t > 0.0 && t.is_finite())
            .unwrap_or(0.0)
            .max(0.02);
        let (s0, s1) = (cortes[0], cortes[cortes.len() - 1]);
        let r = [[s0, z - t], [s1, z - t], [s1, z], [s0, z]];
        d.relleno(LOSAS, &r);
        d.contorno(BORDES, &r);
    }

    // --- Los muros en su plano.
    for ar in &m.areas {
        let pts: Vec<[f64; 3]> = ar.nudos.iter().map(|&i| pr.nudos[i]).collect();
        if pts.len() < 3 || !pts.iter().all(|p| en_plano(*p)) {
            continue;
        }
        let es_muro = ar.tipo == TipoArea::Muro
            || crate::geometria::newell(&pts).is_some_and(|n| n[2].abs() < 0.1);
        if !es_muro {
            continue;
        }
        let p2: Vec<[f64; 2]> = pts.iter().map(|p| en_vista(*p)).collect();
        d.relleno(MUROS, &p2);
        d.contorno(MUROS, &p2);
    }

    // --- Las barras: las de su plano con su canto o su ancho; las que lo cruzan, cortadas.
    let mut hay_barras = false;
    for (kb, b) in m.barras.iter().enumerate() {
        let (p, q) = (pr.nudos[b.i], pr.nudos[b.j]);
        let Some(sp) = pr.secciones[kb].as_ref() else {
            continue;
        };
        let hormigon = de_hormigon(m, b);
        let (ip, iq) = (en_plano(p), en_plano(q));
        let c = match b.tipo {
            TipoBarra::Columna => {
                if hormigon {
                    COLUMNAS_HORMIGON
                } else {
                    COLUMNAS_ACERO
                }
            }
            TipoBarra::Viga => {
                if hormigon {
                    VIGAS_HORMIGON
                } else {
                    VIGAS_ACERO
                }
            }
            TipoBarra::Arriostre => ARRIOSTRES,
            _ => OTRAS,
        };
        let Some(f) = sp.contornos.first() else {
            continue;
        };
        if ip && iq {
            hay_barras = true;
            // En su plano: la barra con lo que ocupa su sección en el plano, perpendicular a ella.
            let (pv, qv) = (en_vista(p), en_vista(q));
            let dl = [qv[0] - pv[0], qv[1] - pv[1]];
            let ll = dl[0].hypot(dl[1]);
            if ll <= 1e-9 {
                continue;
            }
            let t = [-dl[1] / ll, dl[0] / ll];
            let (w0, w1) = f
                .iter()
                .map(|v| {
                    let w = en_vista([v[0] + a0[0], v[1] + a0[1], v[2]]);
                    dot2([w[0], w[1]], t)
                })
                .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            if w1.is_nan() || w0.is_nan() || w1 <= w0 {
                d.raya(c, pv, qv);
                continue;
            }
            let r = [
                mas(pv, t, w0),
                mas(qv, t, w0),
                mas(qv, t, w1),
                mas(pv, t, w1),
            ];
            if b.tipo == TipoBarra::Columna || b.tipo == TipoBarra::Arriostre {
                d.relleno(c, &r);
            }
            d.contorno(c, &r);
        } else if (ip || iq) && (sp.e1[0] * n[0] + sp.e1[1] * n[1]).abs() > 0.9 {
            // La cruza (sale del plano casi de frente): su sección, cortada.
            hay_barras = true;
            let o = if ip { p } else { q };
            let cs: Vec<Vec<[f64; 2]>> = sp
                .contornos
                .iter()
                .map(|cc| {
                    cc.iter()
                        .map(|v| en_vista([o[0] + v[0], o[1] + v[1], o[2] + v[2]]))
                        .collect()
                })
                .collect();
            if cs.len() >= 2 {
                d.anillo(c, &cs[0], &cs[1]);
            } else {
                d.relleno(c, &cs[0]);
            }
            for f in &cs {
                d.contorno(c, f);
            }
        }
    }
    if !hay_barras {
        return None;
    }

    // --- Los apoyos de su plano.
    for ap in &m.apoyos {
        let Some(p) = pr.nudos.get(ap.nudo) else {
            continue;
        };
        if !en_plano(*p) {
            continue;
        }
        let o = en_vista(*p);
        let s = pr.radio * 0.4;
        let t = [
            [o[0] - s, o[1] - s * 1.4],
            [o[0] + s, o[1] - s * 1.4],
            [o[0], o[1]],
        ];
        if ap.clase() == ClaseDeApoyo::Empotrado {
            d.relleno(APOYOS, &t);
        }
        d.contorno(APOYOS, &t);
        if !matches!(
            ap.clase(),
            ClaseDeApoyo::Empotrado | ClaseDeApoyo::Articulado
        ) {
            d.raya(
                APOYOS,
                [o[0] - s * 1.3, o[1] - s * 1.7],
                [o[0] + s * 1.3, o[1] - s * 1.7],
            );
        }
    }

    let caja = d.caja()?;
    let r = pr.radio;
    let (s0, s1) = (caja[0] - r * 2.0, caja[2] + r * 2.0);
    // --- Los niveles: su raya, su nombre y su cota a la derecha.
    let u_l = m.unidades.l();
    let mut cotas_niv: Vec<f64> = Vec::new();
    for p in &m.pisos {
        let z = p.cota * pr.a;
        cotas_niv.push(z);
        d.raya(NIVELES, [s0, z], [s1 + r, z]);
        let tri = [
            [s1 + r, z],
            [s1 + r * 1.4, z + r * 0.5],
            [s1 + r * 0.6, z + r * 0.5],
        ];
        d.contorno(NIVELES, &tri);
        d.letrero(
            NIVELES,
            [s1 + r * 1.8, z + r * 0.15],
            pr.letra * 1.6,
            0.0,
            0,
            2,
            p.nombre.clone(),
        );
        d.letrero(
            NIVELES,
            [s1 + r * 1.8, z - r * 0.15],
            pr.letra * 1.3,
            0.0,
            0,
            0,
            format!(
                "{}{}{}",
                if p.cota > 0.0 { "+" } else { "" },
                corto(p.cota),
                if u_l.is_empty() {
                    String::new()
                } else {
                    format!(" {u_l}")
                }
            ),
        );
    }
    // --- Los ejes que lo cruzan: su raya vertical, su círculo arriba y las cotas entre ellos abajo.
    let (zb, zt) = (caja[1] - r * 1.0, caja[3] + r * 1.0);
    let mut cruces: Vec<f64> = Vec::new();
    for (nombre, a, b) in ejes_en_metros(pr) {
        let w = [b[0] - a[0], b[1] - a[1]];
        let den = u[0] * w[1] - u[1] * w[0];
        if den.abs() < 1e-6 * w[0].hypot(w[1]) {
            continue;
        }
        // a0 + u s = a + w t
        let dx = [a[0] - a0[0], a[1] - a0[1]];
        let s = (dx[0] * w[1] - dx[1] * w[0]) / den;
        let t = (dx[0] * u[1] - dx[1] * u[0]) / den;
        if !(-0.05..=1.05).contains(&t) || s < caja[0] - l || s > caja[2] + l {
            continue;
        }
        cruces.push(s);
        d.raya(EJES, [s, zb], [s, zt]);
        let c = [s, zt + r];
        d.circulo(ROTULOS, c, r);
        d.letrero(ROTULOS, c, alto_en_circulo(r, &nombre), 0.0, 2, 1, nombre);
    }
    cruces.sort_by(f64::total_cmp);
    cruces.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    cotas(
        &mut d,
        pr,
        &cruces,
        [0.0, zb - r * 1.5],
        [1.0, 0.0],
        [0.0, -1.0],
    );
    // Y las alturas de los pisos, a la izquierda.
    cotas_niv.sort_by(f64::total_cmp);
    cotas(
        &mut d,
        pr,
        &cotas_niv,
        [s0 - r * 1.5, 0.0],
        [0.0, 1.0],
        [-1.0, 0.0],
    );
    let caja = d.caja()?;
    d.letrero(
        TITULO,
        [caja[0], caja[3] + r * 1.1],
        r * 0.9,
        0.0,
        0,
        2,
        g.nombre.clone(),
    );
    let x = [u[0], u[1], 0.0];
    Some(Vista2d {
        clase: "alzado",
        nombre: g.nombre.clone(),
        nivel: None,
        cota: None,
        o: [a0[0], a0[1], 0.0],
        x,
        y: [0.0, 0.0, 1.0],
        // Hacia quien mira: x × y.
        z: [x[1], -x[0], 0.0],
        dibujo: d,
    })
}

/// **Un dibujo en SVG** (para mirarlo en el ordenador: fondo blanco, cada capa con su color).
pub fn a_svg(v: &Vista2d, ancho_px: f64) -> String {
    use std::fmt::Write;
    let d = &v.dibujo;
    let Some(c) = d.caja() else {
        return String::new();
    };
    // Con los textos (a ojo: 0,6 de su alto por letra).
    let mut c = c;
    for l in &d.letreros {
        let w = l.alto * 0.6 * l.texto.chars().count() as f64;
        c[0] = c[0].min(l.x - w);
        c[2] = c[2].max(l.x + w);
        c[1] = c[1].min(l.y - l.alto);
        c[3] = c[3].max(l.y + l.alto);
    }
    let margen = (c[2] - c[0]).max(c[3] - c[1]) * 0.02;
    let (x0, y0, x1, y1) = (c[0] - margen, c[1] - margen, c[2] + margen, c[3] + margen);
    let esc = ancho_px / (x1 - x0);
    let alto_px = (y1 - y0) * esc;
    let px = |x: f64| (x - x0) * esc;
    let py = |y: f64| (y1 - y) * esc;
    let color = |k: usize| -> &'static str {
        match CAPAS[k].color {
            1 => "#d01010",
            3 => "#109010",
            5 => "#1f5fd6",
            6 => "#b020b0",
            8 => "#707070",
            9 => "#d8d8d8",
            30 => "#f08000",
            42 => "#c09050",
            _ => "#000000",
        }
    };
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns='http://www.w3.org/2000/svg' width='{:.0}' height='{:.0}' viewBox='0 0 {:.1} {:.1}'><rect width='100%' height='100%' fill='white'/>",
        ancho_px, alto_px, ancho_px, alto_px
    );
    for (k, t) in &d.rellenos {
        let _ = write!(
            s,
            "<polygon points='{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}' fill='{}' stroke='{}' stroke-width='0.3'/>",
            px(t[0]),
            py(t[1]),
            px(t[2]),
            py(t[3]),
            px(t[4]),
            py(t[5]),
            color(*k),
            color(*k)
        );
    }
    for (k, r) in &d.rayas {
        let w = (CAPAS[*k].grosor as f64 / 25.0).max(0.4);
        let _ = write!(
            s,
            "<line x1='{:.1}' y1='{:.1}' x2='{:.1}' y2='{:.1}' stroke='{}' stroke-width='{:.2}'/>",
            px(r[0]),
            py(r[1]),
            px(r[2]),
            py(r[3]),
            color(*k),
            w
        );
    }
    for (k, a) in &d.arcos {
        let _ = write!(
            s,
            "<circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='none' stroke='{}' stroke-width='0.8'/>",
            px(a[0]),
            py(a[1]),
            a[2] * esc,
            color(*k)
        );
    }
    for l in &d.letreros {
        let anchor = match l.h {
            1 => "end",
            2 => "middle",
            _ => "start",
        };
        let base = match l.v {
            0 => "hanging",
            1 => "middle",
            _ => "alphabetic",
        };
        let t = l
            .texto
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let _ = write!(
            s,
            "<text x='{:.1}' y='{:.1}' font-family='sans-serif' font-size='{:.1}' text-anchor='{anchor}' dominant-baseline='{base}' fill='{}' transform='rotate({:.1} {:.1} {:.1})'>{t}</text>",
            px(l.x),
            py(l.y),
            l.alto * esc,
            color(l.capa),
            -l.giro,
            px(l.x),
            py(l.y)
        );
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn giros_legibles_y_letras_en_circulos() {
        assert_eq!(legible(0.0), 0.0);
        assert_eq!(legible(90.0), 90.0);
        assert_eq!(legible(180.0), 0.0);
        assert_eq!(legible(-90.0), 90.0);
        assert_eq!(legible(270.0), 90.0);
        assert!(alto_en_circulo(1.0, "A") > alto_en_circulo(1.0, "Block 39"));
    }

    #[test]
    fn un_anillo_se_rellena_sin_el_hueco() {
        let mut d = Dibujo::default();
        let c = |r: f64| -> Vec<[f64; 2]> {
            (0..8)
                .map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / 8.0;
                    [r * a.cos(), r * a.sin()]
                })
                .collect()
        };
        let mut dentro = c(0.5);
        dentro.reverse();
        d.anillo(0, &c(1.0), &dentro);
        assert_eq!(d.rellenos.len(), 16);
        // Ningún triángulo cubre el centro.
        let cubre = d.rellenos.iter().any(|(_, t)| {
            let s = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let (a, b, cc) = ([t[0], t[1]], [t[2], t[3]], [t[4], t[5]]);
            let (x, y, z) = (
                s(a, b, [0.0, 0.0]),
                s(b, cc, [0.0, 0.0]),
                s(cc, a, [0.0, 0.0]),
            );
            (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
        });
        assert!(!cubre);
    }
}
