//! **Los triangulos de un modelo 3D, para chocar con ellos** (10-nov-2026,
//! el modo paseo; `RejillaDeChoques.kt` de Android v0.203). Lo justo para no
//! depender de la ventana ni de como se guarda el modelo: cuantos hay, sus
//! tres vertices y de que elemento salen ([`SopaDeTriangulos`]).
//!
//! [`RejillaDeChoques`] es **una rejilla en planta** sobre ellos: cada celda
//! sabe que triangulos la pisan (por su caja en planta), y los muy grandes
//! (una losa entera, el terreno en cuatro triangulos) van aparte, en una
//! lista que se mira siempre: asi un modelo de un millon de triangulos no
//! llena la memoria de referencias. Se construye una vez, fuera del hilo de
//! la ventana; luego solo se lee.
//!
//! Responde a lo que necesita el paseo, en unidades del modelo:
//! - [`RejillaDeChoques::suelo`]: lo mas alto bajo un punto en planta que no
//!   pase de una cota (un rayo hacia abajo);
//! - [`RejillaDeChoques::techo`]: lo mas bajo por encima de una cota;
//! - [`RejillaDeChoques::empujar`]: unas esferas (el cuerpo) sacadas de lo
//!   que tocan, de lado (resbalando por la pared).
//!
//! [`RejillaDeChoques::filtro`] decide en cada consulta si un triangulo
//! cuenta, con el punto tocado: lo escondido y lo que queda fuera de la caja
//! de seccion no se pisa ni se choca.

/// Los triangulos de un modelo, sin saber como se guardan.
pub trait SopaDeTriangulos {
    /// Cuantos triangulos hay.
    fn n(&self) -> usize;
    /// El vertice `j` (0..3) del triangulo `t`: un numero de vertice.
    fn vertice(&self, t: usize, j: usize) -> usize;
    /// La coordenada `k` (0 x, 1 y, 2 z) del vertice `v`.
    fn coord(&self, v: usize, k: usize) -> f32;
    /// De que elemento sale el triangulo `t`.
    fn elemento(&self, t: usize) -> u32;
}

/// Una sopa en vectores: `xyz`, tres reales por vertice; `tri`, tres
/// vertices por triangulo; `elem`, el elemento de cada triangulo (si no, 0).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SopaEnArrays {
    pub xyz: Vec<f32>,
    pub tri: Vec<u32>,
    pub elem: Option<Vec<u32>>,
}

impl SopaDeTriangulos for SopaEnArrays {
    fn n(&self) -> usize {
        self.tri.len() / 3
    }
    fn vertice(&self, t: usize, j: usize) -> usize {
        self.tri[t * 3 + j] as usize
    }
    fn coord(&self, v: usize, k: usize) -> f32 {
        self.xyz.get(v * 3 + k).copied().unwrap_or(f32::NAN)
    }
    fn elemento(&self, t: usize) -> u32 {
        self.elem
            .as_ref()
            .and_then(|e| e.get(t).copied())
            .unwrap_or(0)
    }
}

/// Si un triangulo cuenta en una consulta: su numero, su elemento y el
/// punto tocado.
pub type Filtro = Box<dyn Fn(usize, u32, f64, f64, f64) -> bool + Send + Sync>;

/// Mas de esto, en celdas, y un triangulo va a la lista de los grandes.
const CELDAS_POR_TRIANGULO: u64 = 256;
/// Lo mas que se guarda de referencias (4 bytes cada una): si no cabe,
/// celdas mas grandes.
const REFERENCIAS_MAX: u64 = 12_000_000;

/// La rejilla en planta sobre una [`SopaDeTriangulos`] (ver el modulo).
pub struct RejillaDeChoques<S> {
    sopa: S,
    x0: f64,
    y0: f64,
    celda: f64,
    nx: usize,
    ny: usize,
    inicio: Vec<usize>,
    lista: Vec<u32>,
    grandes: Vec<u32>,
    incluido: Vec<bool>,
    /// Si un triangulo cuenta (ver [`Filtro`]); sin el, todos.
    pub filtro: Option<Filtro>,
}

impl<S> std::fmt::Debug for RejillaDeChoques<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RejillaDeChoques")
            .field("celda", &self.celda)
            .field("nx", &self.nx)
            .field("ny", &self.ny)
            .field("grandes", &self.grandes.len())
            .finish()
    }
}

fn leer<S: SopaDeTriangulos>(sopa: &S, t: usize) -> [f64; 9] {
    let mut p = [0.0; 9];
    for j in 0..3 {
        let v = sopa.vertice(t, j);
        for k in 0..3 {
            p[j * 3 + k] = sopa.coord(v, k) as f64;
        }
    }
    p
}

fn min3(a: f64, b: f64, c: f64) -> f64 {
    a.min(b).min(c)
}
fn max3(a: f64, b: f64, c: f64) -> f64 {
    a.max(b).max(c)
}

/// La cota del triangulo en planta en (x, y), o `None` si no cae dentro (o
/// es vertical).
fn cota_en(p: &[f64; 9], x: f64, y: f64) -> Option<f64> {
    let (ax, ay, bx, by, cx, cy) = (p[0], p[1], p[3], p[4], p[6], p[7]);
    let det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
    let escala = ((bx - ax).abs() + (by - ay).abs() + (cx - ax).abs() + (cy - ay).abs()).max(1e-30);
    if det.abs() < 1e-9 * escala * escala {
        return None;
    }
    let l1 = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / det;
    let l2 = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / det;
    let l3 = 1.0 - l1 - l2;
    // Un poco de holgura en los bordes: entre dos triangulos de la misma
    // losa no se cae.
    let e = -1e-7;
    if l1 < e || l2 < e || l3 < e {
        return None;
    }
    Some(l1 * p[2] + l2 * p[5] + l3 * p[8])
}

impl<S: SopaDeTriangulos> RejillaDeChoques<S> {
    /// [`RejillaDeChoques::construir_con`] con 256 celdas por lado y todos
    /// los triangulos.
    pub fn construir(sopa: S, celda_minima: f64) -> Self {
        Self::construir_con(sopa, celda_minima, 256, |_| true)
    }

    /// Construye la rejilla (lento con millones de triangulos: fuera del
    /// hilo de la ventana). `celda_minima` en unidades del modelo (como un
    /// metro); `lado` celdas como mucho por lado; `cuenta` dice si un
    /// triangulo se tiene en cuenta por su elemento (ver
    /// [`crate::paseo::atraviesa`]).
    pub fn construir_con(
        sopa: S,
        celda_minima: f64,
        lado: usize,
        cuenta: impl Fn(u32) -> bool,
    ) -> Self {
        let n = sopa.n();
        let mut incluido = vec![false; n];
        let (mut ax, mut ay, mut bx, mut by) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for (t, dentro) in incluido.iter_mut().enumerate() {
            if !cuenta(sopa.elemento(t)) {
                continue;
            }
            let p = leer(&sopa, t);
            if p.iter().any(|v| !v.is_finite()) {
                continue;
            }
            *dentro = true;
            ax = ax.min(min3(p[0], p[3], p[6]));
            bx = bx.max(max3(p[0], p[3], p[6]));
            ay = ay.min(min3(p[1], p[4], p[7]));
            by = by.max(max3(p[1], p[4], p[7]));
        }
        if ax > bx {
            return RejillaDeChoques {
                sopa,
                x0: 0.0,
                y0: 0.0,
                celda: 1.0,
                nx: 1,
                ny: 1,
                inicio: vec![0, 0],
                lista: Vec::new(),
                grandes: Vec::new(),
                incluido,
                filtro: None,
            };
        }
        let lado = lado.max(1) as f64;
        let mut celda = celda_minima.max((bx - ax).max(by - ay) / lado).max(1e-9);
        loop {
            let nx = (((bx - ax) / celda).ceil() as usize + 1).max(1);
            let ny = (((by - ay) / celda).ceil() as usize + 1).max(1);
            let rango = |p: &[f64; 9]| {
                let i = |v: f64| (((v - ax) / celda).floor().max(0.0) as usize).min(nx - 1);
                let j = |v: f64| (((v - ay) / celda).floor().max(0.0) as usize).min(ny - 1);
                (
                    i(min3(p[0], p[3], p[6])),
                    i(max3(p[0], p[3], p[6])),
                    j(min3(p[1], p[4], p[7])),
                    j(max3(p[1], p[4], p[7])),
                )
            };
            let mut por_celda = vec![0usize; nx * ny];
            let mut total: u64 = 0;
            let mut n_grandes = 0usize;
            for t in (0..n).filter(|t| incluido[*t]) {
                let (i0, i1, j0, j1) = rango(&leer(&sopa, t));
                let c = (i1 - i0 + 1) as u64 * (j1 - j0 + 1) as u64;
                if c > CELDAS_POR_TRIANGULO {
                    n_grandes += 1;
                    continue;
                }
                total += c;
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        por_celda[j * nx + i] += 1;
                    }
                }
            }
            if total > REFERENCIAS_MAX && celda < 1e12 {
                celda *= 2.0;
                continue;
            }
            let mut inicio = vec![0usize; nx * ny + 1];
            for c in 0..nx * ny {
                inicio[c + 1] = inicio[c] + por_celda[c];
            }
            let mut lleno = inicio.clone();
            let mut lista = vec![0u32; total as usize];
            let mut grandes = Vec::with_capacity(n_grandes);
            for t in (0..n).filter(|t| incluido[*t]) {
                let (i0, i1, j0, j1) = rango(&leer(&sopa, t));
                if (i1 - i0 + 1) as u64 * (j1 - j0 + 1) as u64 > CELDAS_POR_TRIANGULO {
                    grandes.push(t as u32);
                    continue;
                }
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let c = j * nx + i;
                        lista[lleno[c]] = t as u32;
                        lleno[c] += 1;
                    }
                }
            }
            return RejillaDeChoques {
                sopa,
                x0: ax,
                y0: ay,
                celda,
                nx,
                ny,
                inicio,
                lista,
                grandes,
                incluido,
                filtro: None,
            };
        }
    }

    /// Lo que mide una celda (unidades del modelo).
    pub fn celda(&self) -> f64 {
        self.celda
    }

    /// Cuantos triangulos entraron.
    pub fn triangulos(&self) -> usize {
        self.incluido.iter().filter(|b| **b).count()
    }

    /// De que elemento es el triangulo `t` (para el filtro).
    pub fn elemento(&self, t: usize) -> u32 {
        self.sopa.elemento(t)
    }

    fn cuenta(&self, t: usize, x: f64, y: f64, z: f64) -> bool {
        self.filtro
            .as_ref()
            .is_none_or(|f| f(t, self.sopa.elemento(t), x, y, z))
    }

    /// Los triangulos que pueden pisar la caja en planta dada (con
    /// repetidos; quien pregunta se queda con el mejor).
    fn cerca(&self, xa: f64, ya: f64, xb: f64, yb: f64, mut f: impl FnMut(usize)) {
        for t in &self.grandes {
            f(*t as usize);
        }
        if !(xb >= self.x0 && yb >= self.y0) {
            return;
        }
        let celda = |v: f64, o: f64| ((v - o) / self.celda).floor();
        let (i0, i1) = (celda(xa, self.x0).max(0.0), celda(xb, self.x0));
        let (j0, j1) = (celda(ya, self.y0).max(0.0), celda(yb, self.y0));
        if !(i0 <= i1 && j0 <= j1) || i0 >= self.nx as f64 || j0 >= self.ny as f64 {
            return;
        }
        let (i0, i1) = (i0 as usize, (i1 as usize).min(self.nx - 1));
        let (j0, j1) = (j0 as usize, (j1 as usize).min(self.ny - 1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let c = j * self.nx + i;
                for k in self.inicio[c]..self.inicio[c + 1] {
                    f(self.lista[k] as usize);
                }
            }
        }
    }

    /// Lo mas alto bajo (x, y) que no pase de `z_desde`, o `None` si no hay
    /// nada.
    pub fn suelo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        self.suelo_de(x, y, z_desde, None)
    }

    /// Como [`Self::suelo`], con `solo` solo los triangulos de los elementos
    /// que diga (para empezar el paseo en un suelo de verdad, Android
    /// 1dfc436e: ver [`crate::paseo::es_suelo`]).
    pub fn suelo_de(
        &self,
        x: f64,
        y: f64,
        z_desde: f64,
        solo: Option<&dyn Fn(u32) -> bool>,
    ) -> Option<f64> {
        let mut mejor = f64::NEG_INFINITY;
        self.cerca(x, y, x, y, |t| {
            if let Some(z) = cota_en(&leer(&self.sopa, t), x, y)
                && z <= z_desde
                && z > mejor
                && self.cuenta(t, x, y, z)
                && solo.is_none_or(|f| f(self.sopa.elemento(t)))
            {
                mejor = z;
            }
        });
        (mejor > f64::NEG_INFINITY).then_some(mejor)
    }

    /// Lo mas bajo sobre (x, y) desde `z_desde` hacia arriba, o `None`.
    pub fn techo(&self, x: f64, y: f64, z_desde: f64) -> Option<f64> {
        let mut mejor = f64::INFINITY;
        self.cerca(x, y, x, y, |t| {
            if let Some(z) = cota_en(&leer(&self.sopa, t), x, y)
                && z >= z_desde
                && z < mejor
                && self.cuenta(t, x, y, z)
            {
                mejor = z;
            }
        });
        (mejor < f64::INFINITY).then_some(mejor)
    }

    /// **Saca de lo que tocan unas esferas** de radio `r` en (x, y,
    /// `alturas`) moviendolas solo en planta: se busca la que mas se mete,
    /// se saca lo justo en la direccion contraria al punto tocado y se
    /// repite (dos paredes en una esquina se resuelven en pocas vueltas). Lo
    /// que toca casi solo por arriba o por abajo (un techo, el borde de un
    /// peldano bajo) no empuja de lado: eso lo llevan [`Self::suelo`] y
    /// [`Self::techo`]. Devuelve (x, y).
    pub fn empujar(&self, x: f64, y: f64, alturas: &[f64], r: f64) -> (f64, f64) {
        let (mut px, mut py) = (x, y);
        if alturas.is_empty() {
            return (px, py);
        }
        let z_min = alturas.iter().copied().fold(f64::INFINITY, f64::min) - r;
        let z_max = alturas.iter().copied().fold(f64::NEG_INFINITY, f64::max) + r;
        for _ in 0..6 {
            let (mut mas, mut dx, mut dy) = (0.0f64, 0.0f64, 0.0f64);
            self.cerca(px - r, py - r, px + r, py + r, |t| {
                let p = leer(&self.sopa, t);
                if max3(p[2], p[5], p[8]) < z_min || min3(p[2], p[5], p[8]) > z_max {
                    return;
                }
                if max3(p[0], p[3], p[6]) < px - r || min3(p[0], p[3], p[6]) > px + r {
                    return;
                }
                if max3(p[1], p[4], p[7]) < py - r || min3(p[1], p[4], p[7]) > py + r {
                    return;
                }
                for &z in alturas {
                    let q = mas_cercano(&p, px, py, z);
                    let (ex, ey, ez) = (px - q[0], py - q[1], z - q[2]);
                    let d2 = ex * ex + ey * ey + ez * ez;
                    if d2 >= r * r {
                        continue;
                    }
                    let h = (ex * ex + ey * ey).sqrt();
                    // Casi en vertical: un techo o un suelo, no una pared.
                    if h < 0.35 * d2.sqrt() || h < 1e-12 {
                        continue;
                    }
                    let falta = (r * r - ez * ez).sqrt() - h;
                    if falta > mas && self.cuenta(t, q[0], q[1], q[2]) {
                        mas = falta;
                        dx = ex / h;
                        dy = ey / h;
                    }
                }
            });
            if mas <= 0.0 {
                break;
            }
            let holgura = r * 1e-3;
            px += dx * (mas + holgura);
            py += dy * (mas + holgura);
        }
        (px, py)
    }
}

/// El punto del triangulo `p` (9 reales) mas cercano a (x, y, z) (Ericson,
/// «Real-Time Collision Detection»).
pub fn mas_cercano(p: &[f64; 9], x: f64, y: f64, z: f64) -> [f64; 3] {
    let (abx, aby, abz) = (p[3] - p[0], p[4] - p[1], p[5] - p[2]);
    let (acx, acy, acz) = (p[6] - p[0], p[7] - p[1], p[8] - p[2]);
    let (apx, apy, apz) = (x - p[0], y - p[1], z - p[2]);
    let d1 = abx * apx + aby * apy + abz * apz;
    let d2 = acx * apx + acy * apy + acz * apz;
    if d1 <= 0.0 && d2 <= 0.0 {
        return [p[0], p[1], p[2]];
    }
    let (bpx, bpy, bpz) = (x - p[3], y - p[4], z - p[5]);
    let d3 = abx * bpx + aby * bpy + abz * bpz;
    let d4 = acx * bpx + acy * bpy + acz * bpz;
    if d3 >= 0.0 && d4 <= d3 {
        return [p[3], p[4], p[5]];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [p[0] + abx * v, p[1] + aby * v, p[2] + abz * v];
    }
    let (cpx, cpy, cpz) = (x - p[6], y - p[7], z - p[8]);
    let d5 = abx * cpx + aby * cpy + abz * cpz;
    let d6 = acx * cpx + acy * cpy + acz * cpz;
    if d6 >= 0.0 && d5 <= d6 {
        return [p[6], p[7], p[8]];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [p[0] + acx * w, p[1] + acy * w, p[2] + acz * w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [
            p[3] + (p[6] - p[3]) * w,
            p[4] + (p[7] - p[4]) * w,
            p[5] + (p[8] - p[5]) * w,
        ];
    }
    let den = 1.0 / (va + vb + vc);
    if !den.is_finite() {
        return [p[0], p[1], p[2]];
    }
    let (v, w) = (vb * den, vc * den);
    [
        p[0] + abx * v + acx * w,
        p[1] + aby * v + acy * w,
        p[2] + abz * v + acz * w,
    ]
}
