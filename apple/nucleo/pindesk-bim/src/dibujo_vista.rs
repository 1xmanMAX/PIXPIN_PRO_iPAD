//! **El dibujo de una vista de Revit, sacado del modelo 3D y de lo que la
//! vista anota** (13-nov-2026, `DibujoDeVista.kt` y `PlantaDeCorte.kt` de
//! Android 0.209-0.216). De un modelo ya leido ([`Modelo3d`]) y una vista
//! ([`Vista`], su renglon de `vistas.jsonl`) sale un **DXF** que el visor de
//! planos abre como cualquier DWG (capas, medir, acotar, imprimir, PDF):
//!
//! - **Plantas y plantas de techo**: el modelo cortado por el plano de corte
//!   de la vista y lo que se ve hasta su fondo, recortado a la caja de la
//!   vista; lo macizo cortado, **junto** ([`Union`]: un muro que toca a otro
//!   o a un pilar es un solo contorno).
//! - **Secciones y alzados**: el modelo cortado por el plano de la vista y
//!   proyectado hasta su fondo, **quitando lo tapado** con un lienzo de
//!   profundidades.
//! - Encima, **lo que la vista anota**: textos, cotas, etiquetas, lineas y
//!   componentes de detalle, regiones, marcas de seccion, niveles y ejes (y
//!   en planta los ejes de la rejilla, tambien en arco, con su nombre en cada
//!   extremo y hasta el recorte).
//! - **Laminas**: el cajetin relleno y cada vista en su ventana, a su escala
//!   y en su sitio, en milimetros de papel ([`componer`]).
//! - **La planta de cada nivel** de cualquier modelo ([`planta_de_nivel`]).
//!
//! Portable y sin Windows (se prueba en cualquier sitio).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use pindesk_cad::modelo3d::{Modelo3d, tipo_legible};

use crate::al_lado::{Datos, Letrero, Resumen, Vista};

/// El lado mayor del lienzo de profundidades con que se quita lo tapado.
pub const LIENZO: usize = 1800;

/// Cuantas siluetas se apuntan como mucho (pares de lado y elemento).
const MAX_SILUETAS: usize = 1_500_000;

/// Cuanto por encima del corte se sigue viendo una escalera en planta (m).
const SOBRE_EL_CORTE: f64 = 2.2;
const SOBRE_EL_CORTE_TIPOS: [&str; 5] = [
    "ifcstair",
    "ifcstairflight",
    "ifcrailing",
    "ifcramp",
    "ifcrampflight",
];

/// Las clases cuyo corte va con grosor (lo macizo).
const MACIZAS: [&str; 11] = [
    "ifcwall",
    "ifcwallstandardcase",
    "ifccolumn",
    "ifcslab",
    "ifcfooting",
    "ifcmember",
    "ifcbeam",
    "ifcpile",
    "ifcstair",
    "ifcstairflight",
    "ifcroof",
];

/// A que altura sobre el nivel se corta si el archivo no dice otra cosa (la
/// de Revit de fabrica: 4 pies).
pub const ALTURA_DE_CORTE: f64 = 1.2;

/// Cuanto por debajo del nivel se sigue viendo (el canto de su losa).
pub const BAJO_EL_NIVEL: f64 = 0.35;

/// Los colores (indice de AutoCAD) y grosores (centesimas de milimetro) de
/// las capas de lo anotado, por su numero (`vistas::CAPAS`).
const COLOR_DE_ANOTACION: [i32; 12] = [7, 5, 6, 8, 9, 3, 30, 1, 1, 7, 7, 8];
const GROSOR_DE_ANOTACION: [i32; 12] = [18, 13, 18, 18, 9, 18, 13, 13, 25, 25, 13, 13];

/// Una capa del dibujo: su nombre, color, grosor y si sus rayas llevan
/// ancho (lo macizo cortado).
#[derive(Debug, Clone, PartialEq)]
pub struct Capa {
    pub nombre: String,
    pub color: i32,
    pub grosor: i32,
    pub ancho: bool,
}

/// **Lo que se junta para un dibujo**: rayas, arcos, triangulos rellenos y
/// textos, cada uno en su capa.
#[derive(Debug, Clone, Default)]
pub struct Trazos {
    pub capas: Vec<Capa>,
    por_nombre: HashMap<String, usize>,
    /// x0, y0, x1, y1 y su capa.
    pub rayas: Vec<([f64; 4], usize)>,
    /// cx, cy, r, a0, a1 (grados, antihorario) y su capa.
    pub arcos: Vec<([f64; 5], usize)>,
    /// Tres puntos y su capa.
    pub rellenos: Vec<([f64; 6], usize)>,
    pub letreros: Vec<Letrero>,
    vistas: HashSet<i64>,
}

impl Trazos {
    /// La capa `nombre` (se crea si no esta).
    pub fn capa(&mut self, nombre: &str, color: i32, grosor: i32, ancho: bool) -> usize {
        if let Some(k) = self.por_nombre.get(nombre) {
            return *k;
        }
        self.capas.push(Capa {
            nombre: nombre.to_string(),
            color,
            grosor,
            ancho,
        });
        let k = self.capas.len() - 1;
        self.por_nombre.insert(nombre.to_string(), k);
        k
    }

    /// Una raya; con `unica`, la misma dos veces (dos triangulos vecinos,
    /// una arista repetida) sale una.
    pub fn raya(&mut self, c: usize, s: [f64; 4], unica: bool) {
        if !s.iter().all(|x| x.is_finite()) {
            return;
        }
        if unica {
            let q = |x: f64, y: f64| {
                ((x * 1000.0).round() as i64).wrapping_mul(73_856_093)
                    ^ ((y * 1000.0).round() as i64).wrapping_mul(19_349_663)
            };
            let (a, b) = (q(s[0], s[1]), q(s[2], s[3]));
            if a == b {
                return;
            }
            let clave = a
                .wrapping_add(b)
                .wrapping_mul(31)
                .wrapping_add(a ^ b)
                .wrapping_add((c as i64).wrapping_mul(1_000_003));
            if !self.vistas.insert(clave) {
                return;
            }
        }
        self.rayas.push((s, c));
    }

    /// Un arco de `a0` a `a1` grados, antihorario (entero si dan la vuelta).
    pub fn arco(&mut self, c: usize, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) {
        if [cx, cy, r, a0, a1].iter().all(|x| x.is_finite()) && r > 0.0 {
            self.arcos.push(([cx, cy, r, a0, a1], c));
        }
    }

    pub fn relleno(&mut self, c: usize, p: [f64; 6]) {
        if p.iter().all(|x| x.is_finite()) {
            self.rellenos.push((p, c));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn letrero(
        &mut self,
        c: usize,
        x: f64,
        y: f64,
        alto: f64,
        giro: f64,
        h: u8,
        v: u8,
        t: &str,
    ) {
        if !t.trim().is_empty() && x.is_finite() && y.is_finite() && alto > 0.0 {
            self.letreros.push(Letrero {
                capa: c,
                x,
                y,
                alto,
                giro,
                h,
                v,
                texto: t.to_string(),
            });
        }
    }

    pub fn vacio(&self) -> bool {
        self.rayas.is_empty()
            && self.arcos.is_empty()
            && self.rellenos.is_empty()
            && self.letreros.is_empty()
    }

    /// La caja de lo dibujado (x0, y0, x1, y1); sin los letreros con
    /// `con_letreros` falso.
    pub fn caja(&self, con_letreros: bool) -> Option<[f64; 4]> {
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut p = |x: f64, y: f64| {
            c[0] = c[0].min(x);
            c[1] = c[1].min(y);
            c[2] = c[2].max(x);
            c[3] = c[3].max(y);
        };
        for (s, _) in &self.rayas {
            p(s[0], s[1]);
            p(s[2], s[3]);
        }
        for (a, _) in &self.arcos {
            p(a[0] - a[2], a[1] - a[2]);
            p(a[0] + a[2], a[1] + a[2]);
        }
        if con_letreros {
            for l in &self.letreros {
                p(l.x, l.y);
            }
        }
        (c[0] <= c[2]).then_some(c)
    }

    /// Lo de `otro` dentro de este, puesto con `p' = o + k·R(p)` (`cuartos`
    /// de vuelta antihorarios), recortado a `caja` (en las coordenadas de
    /// `otro`) si se da: una vista en su ventana de una lamina.
    #[allow(clippy::too_many_arguments)]
    pub fn poner(
        &mut self,
        otro: &Trazos,
        k: f64,
        ox: f64,
        oy: f64,
        cuartos: i64,
        caja: Option<[f64; 4]>,
        hasta_x: Option<f64>,
    ) {
        let (c, s) = match cuartos.rem_euclid(4) {
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            3 => (0.0, -1.0),
            _ => (1.0, 0.0),
        };
        let tx = |x: f64, y: f64| ox + k * (c * x - s * y);
        let ty = |x: f64, y: f64| oy + k * (s * x + c * y);
        let de: Vec<usize> = otro
            .capas
            .iter()
            .map(|x| self.capa(&x.nombre, x.color, x.grosor, x.ancho))
            .collect();
        for (seg, capa) in &otro.rayas {
            let mut seg = *seg;
            if let Some(c) = caja
                && !recortar(&mut seg, c)
            {
                continue;
            }
            self.raya(
                de[*capa],
                [
                    tx(seg[0], seg[1]),
                    ty(seg[0], seg[1]),
                    tx(seg[2], seg[3]),
                    ty(seg[2], seg[3]),
                ],
                false,
            );
        }
        let dentro =
            |x: f64, y: f64| caja.is_none_or(|c| x >= c[0] && x <= c[2] && y >= c[1] && y <= c[3]);
        for (a, capa) in &otro.arcos {
            if !dentro(a[0], a[1]) {
                continue;
            }
            let g = cuartos as f64 * 90.0;
            self.arco(
                de[*capa],
                tx(a[0], a[1]),
                ty(a[0], a[1]),
                a[2] * k,
                a[3] + g,
                a[4] + g,
            );
        }
        for (r, capa) in &otro.rellenos {
            if !(dentro(r[0], r[1]) && dentro(r[2], r[3]) && dentro(r[4], r[5])) {
                continue;
            }
            self.relleno(
                de[*capa],
                [
                    tx(r[0], r[1]),
                    ty(r[0], r[1]),
                    tx(r[2], r[3]),
                    ty(r[2], r[3]),
                    tx(r[4], r[5]),
                    ty(r[4], r[5]),
                ],
            );
        }
        for l in &otro.letreros {
            if !dentro(l.x, l.y) {
                continue;
            }
            let Some(texto) = recortar_texto(l, hasta_x) else {
                continue;
            };
            self.letrero(
                de[l.capa],
                tx(l.x, l.y),
                ty(l.x, l.y),
                l.alto * k,
                l.giro + cuartos as f64 * 90.0,
                l.h,
                l.v,
                &texto,
            );
        }
    }
}

/// El texto de `l` sin lo que pasaria de `hasta_x`: un renglon horizontal
/// alineado a la izquierda que se sale de su vista en una lamina se corta en
/// su borde. `None` si no cabe ni una letra. Una letra mide unos 0,6 de su
/// alto.
pub fn recortar_texto(l: &Letrero, hasta_x: Option<f64>) -> Option<String> {
    let Some(hasta_x) = hasta_x.filter(|x| x.is_finite()) else {
        return Some(l.texto.clone());
    };
    if l.h != 0 || l.giro.rem_euclid(360.0).abs() > 1e-6 || l.alto <= 0.0 {
        return Some(l.texto.clone());
    }
    let letra = 0.6 * l.alto;
    let n = l.texto.chars().count();
    if l.x + letra * n as f64 <= hasta_x {
        return Some(l.texto.clone());
    }
    let caben = ((hasta_x - l.x) / letra).floor();
    if caben < 1.0 {
        return None;
    }
    let t: String = l.texto.chars().take(caben as usize).collect();
    Some(t.trim_end().to_string())
}

/// Recorta el segmento `s` (x0, y0, x1, y1) a la `caja`, en el sitio; falso
/// si queda fuera.
pub fn recortar(s: &mut [f64; 4], caja: [f64; 4]) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let mut lado = |p: f64, q: f64| -> bool {
        if p == 0.0 {
            return q >= 0.0;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return false;
            }
            if r > t0 {
                t0 = r;
            }
        } else {
            if r < t0 {
                return false;
            }
            if r < t1 {
                t1 = r;
            }
        }
        true
    };
    if !(lado(-dx, s[0] - caja[0])
        && lado(dx, caja[2] - s[0])
        && lado(-dy, s[1] - caja[1])
        && lado(dy, caja[3] - s[1]))
    {
        return false;
    }
    let (x0, y0) = (s[0], s[1]);
    *s = [x0 + dx * t0, y0 + dy * t0, x0 + dx * t1, y0 + dy * t1];
    true
}

/// **Lo macizo cortado, junto**: cada elemento macizo deja en el plano de
/// corte su contorno cerrado; aqui se juntan todos y sale solo el contorno
/// de la union (de cada raya, partida donde la cruzan las de otros, queda el
/// trozo con lo macizo a un lado y nada al otro). «Dentro» se sabe con una
/// semirrecta a la derecha (par o impar, por elemento); las rayas se guardan
/// por filas para mirar solo las de su altura. Los elementos cuyo corte no
/// se cierra salen tal cual y no cuentan para lo de dentro.
#[derive(Default)]
pub struct Union {
    x: Vec<[f64; 4]>,
    el: Vec<i64>,
    capa: Vec<usize>,
    y0: f64,
    alto: f64,
    filas: usize,
    inicio: Vec<usize>,
    de_fila: Vec<usize>,
    abierto: HashSet<i64>,
}

/// Un par de milimetros a cada lado de una raya: lo justo para saber que
/// hay a cada uno.
const LADO: f64 = 0.002;

impl Union {
    pub fn poner(&mut self, s: [f64; 4], elemento: i64, capa: usize) {
        if (s[2] - s[0]).hypot(s[3] - s[1]) < 1e-7 {
            return;
        }
        self.x.push(s);
        self.el.push(elemento);
        self.capa.push(capa);
    }

    pub fn vacia(&self) -> bool {
        self.x.is_empty()
    }

    fn fila(&self, y: f64) -> usize {
        (((y - self.y0) / self.alto).max(0.0) as usize).min(self.filas - 1)
    }

    /// Arma las filas; despues ya no se ponen mas rayas.
    pub fn cerrar(&mut self) {
        let n = self.x.len();
        if n == 0 {
            return;
        }
        let clave =
            |e: i64, p: f64, q: f64| (e, (p * 1e4).round() as i64, (q * 1e4).round() as i64);
        let mut puntas: HashMap<(i64, i64, i64), u32> = HashMap::with_capacity(n * 2);
        for (s, e) in self.x.iter().zip(&self.el) {
            *puntas.entry(clave(*e, s[0], s[1])).or_default() += 1;
            *puntas.entry(clave(*e, s[2], s[3])).or_default() += 1;
        }
        for (s, e) in self.x.iter().zip(&self.el) {
            if puntas[&clave(*e, s[0], s[1])] % 2 == 1 || puntas[&clave(*e, s[2], s[3])] % 2 == 1 {
                self.abierto.insert(*e);
            }
        }
        let (mut a, mut b) = (f64::MAX, f64::MIN);
        for s in &self.x {
            a = a.min(s[1].min(s[3]));
            b = b.max(s[1].max(s[3]));
        }
        self.y0 = a - 1e-6;
        self.filas = (n / 8).clamp(1, 4096);
        self.alto = ((b - a + 2e-6) / self.filas as f64).max(1e-6);
        let mut cuenta = vec![0usize; self.filas + 1];
        for s in &self.x {
            let (f0, f1) = (self.fila(s[1].min(s[3])), self.fila(s[1].max(s[3])));
            for f in f0..=f1 {
                cuenta[f + 1] += 1;
            }
        }
        for f in 0..self.filas {
            cuenta[f + 1] += cuenta[f];
        }
        self.de_fila = vec![0; cuenta[self.filas]];
        let mut puesto = vec![0usize; self.filas];
        for (i, s) in self.x.iter().enumerate() {
            let (f0, f1) = (self.fila(s[1].min(s[3])), self.fila(s[1].max(s[3])));
            for f in f0..=f1 {
                self.de_fila[cuenta[f] + puesto[f]] = i;
                puesto[f] += 1;
            }
        }
        self.inicio = cuenta;
    }

    /// Si el punto esta dentro de algun elemento macizo.
    pub fn dentro(&self, px: f64, py: f64) -> bool {
        if self.x.is_empty() || py < self.y0 || py >= self.y0 + self.alto * self.filas as f64 {
            return false;
        }
        let f = self.fila(py);
        let mut impares: Vec<i64> = Vec::new();
        for &i in &self.de_fila[self.inicio[f]..self.inicio[f + 1]] {
            if self.abierto.contains(&self.el[i]) {
                continue;
            }
            let s = self.x[i];
            if (s[1] <= py) == (s[3] <= py) {
                continue;
            }
            let cruce = s[0] + (py - s[1]) / (s[3] - s[1]) * (s[2] - s[0]);
            if cruce <= px {
                continue;
            }
            let e = self.el[i];
            if let Some(k) = impares.iter().position(|x| *x == e) {
                impares.swap_remove(k);
            } else {
                impares.push(e);
            }
        }
        !impares.is_empty()
    }

    /// Donde cruzan a la raya `a`-`b` las de los demas (las de `menos` no):
    /// sus parametros de 0 a 1, ordenados.
    fn partir(&self, a: [f64; 2], b: [f64; 2], menos: i64) -> Vec<f64> {
        let mut cortes = Vec::new();
        let mut apunta = |s: f64| {
            if s > 1e-6 && s < 1.0 - 1e-6 {
                cortes.push(s);
            }
        };
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        if l2 < 1e-14 {
            return cortes;
        }
        let (f0, f1) = (self.fila(a[1].min(b[1])), self.fila(a[1].max(b[1])));
        let mut vistos = HashSet::new();
        for f in f0..=f1 {
            for &i in &self.de_fila[self.inicio[f]..self.inicio[f + 1]] {
                if self.el[i] == menos || !vistos.insert(i) {
                    continue;
                }
                let s = self.x[i];
                let (cx, cy, ex, ey) = (s[0], s[1], s[2] - s[0], s[3] - s[1]);
                let den = dx * ey - dy * ex;
                if den.abs() < 1e-12 * (l2 * (ex * ex + ey * ey)).sqrt().max(1.0) {
                    // Paralelas: si van por la misma recta, parten sus extremos.
                    if ((cx - a[0]) * dy - (cy - a[1]) * dx).abs() > 2e-3 * l2.sqrt() {
                        continue;
                    }
                    apunta(((cx - a[0]) * dx + (cy - a[1]) * dy) / l2);
                    apunta(((cx + ex - a[0]) * dx + (cy + ey - a[1]) * dy) / l2);
                    continue;
                }
                let t = ((cx - a[0]) * ey - (cy - a[1]) * ex) / den;
                let u = ((cx - a[0]) * dy - (cy - a[1]) * dx) / den;
                if !(-1e-6..=1.0 + 1e-6).contains(&u) {
                    continue;
                }
                apunta(t);
            }
        }
        cortes.sort_by(f64::total_cmp);
        cortes
    }

    fn trozos(
        &self,
        a: [f64; 2],
        b: [f64; 2],
        menos: i64,
        mut cada: impl FnMut(f64, f64, bool, bool),
    ) {
        let cortes = self.partir(a, b, menos);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (nx, ny) = (-(b[1] - a[1]) / l * LADO, (b[0] - a[0]) / l * LADO);
        let mut s0 = 0.0;
        for s1 in cortes.iter().copied().chain(std::iter::once(1.0)) {
            if s1 - s0 > 1e-6 {
                let m = (s0 + s1) / 2.0;
                let (mx, my) = (a[0] + (b[0] - a[0]) * m, a[1] + (b[1] - a[1]) * m);
                cada(
                    s0,
                    s1,
                    self.dentro(mx + nx, my + ny),
                    self.dentro(mx - nx, my - ny),
                );
            }
            s0 = s1;
        }
    }

    /// El contorno de la union: cada trozo de raya con lo macizo a un solo
    /// lado; lo de un corte abierto, entero.
    pub fn contorno(&self, mut cada: impl FnMut([f64; 4], usize)) {
        for i in 0..self.x.len() {
            let s = self.x[i];
            if self.abierto.contains(&self.el[i]) {
                cada(s, self.capa[i]);
                continue;
            }
            let (a, b) = ([s[0], s[1]], [s[2], s[3]]);
            self.trozos(a, b, self.el[i], |s0, s1, x, y| {
                if x != y {
                    cada(
                        [
                            a[0] + (b[0] - a[0]) * s0,
                            a[1] + (b[1] - a[1]) * s0,
                            a[0] + (b[0] - a[0]) * s1,
                            a[1] + (b[1] - a[1]) * s1,
                        ],
                        self.capa[i],
                    );
                }
            });
        }
    }

    /// Lo de una raya que queda fuera de lo macizo cortado (ni dentro ni
    /// sobre su borde).
    pub fn fuera(&self, s: [f64; 4], mut cada: impl FnMut([f64; 4])) {
        if (s[2] - s[0]).hypot(s[3] - s[1]) < 1e-7 {
            return;
        }
        let (a, b) = ([s[0], s[1]], [s[2], s[3]]);
        self.trozos(a, b, -1, |s0, s1, x, y| {
            if !x && !y {
                cada([
                    a[0] + (b[0] - a[0]) * s0,
                    a[1] + (b[1] - a[1]) * s0,
                    a[0] + (b[0] - a[0]) * s1,
                    a[1] + (b[1] - a[1]) * s1,
                ]);
            }
        });
    }
}

/// Lo que resulto, para decirlo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hecho {
    pub cortes: usize,
    pub vistas: usize,
    pub anotaciones: usize,
    pub tapadas: bool,
}

/// Como mira una vista al modelo: donde corta y que franja de profundidad
/// ve (en el eje hacia quien mira, m desde el origen de la vista).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mirada {
    pub corte: f64,
    pub cerca: f64,
    pub lejos: f64,
    pub quitar_lo_tapado: bool,
}

/// La mirada de una vista segun su clase; `None` si no mira al modelo (una
/// vista de diseno, una leyenda, una lamina).
pub fn mirada_de(v: &Vista) -> Option<Mirada> {
    let oz = v.o[2];
    match v.resumen.clase.as_str() {
        "planta" => {
            let nivel = v.resumen.cota_nivel;
            let corte = match v.corte {
                Some(c) => c,
                None => nivel? + ALTURA_DE_CORTE,
            };
            // Una planta de emplazamiento o de cubiertas corta muy arriba y
            // lo ve todo desde el cielo: ahi hay que quitar lo tapado.
            let desde_arriba = nivel.is_none_or(|n| corte - n > 4.0);
            let fondo = if desde_arriba {
                -1e9
            } else {
                let n = nivel.unwrap_or(0.0);
                v.suelo.unwrap_or(-1e9).max(n - 1.2).min(n - BAJO_EL_NIVEL)
            };
            Some(Mirada {
                corte: corte - oz,
                cerca: corte - oz,
                lejos: fondo - oz,
                quitar_lo_tapado: desde_arriba,
            })
        }
        "techo" => {
            // Se mira hacia arriba desde el corte: la profundidad va al reves.
            let nivel = v.resumen.cota_nivel?;
            let corte = v
                .corte
                .filter(|c| *c > nivel && *c < nivel + 6.0)
                .unwrap_or(nivel + 2.3);
            let techo = v
                .techo
                .filter(|t| *t > corte && *t < corte + 12.0)
                .unwrap_or(corte + 3.0);
            Some(Mirada {
                corte: corte - oz,
                cerca: corte - oz,
                lejos: techo - oz,
                quitar_lo_tapado: false,
            })
        }
        "seccion" | "alzado" => Some(Mirada {
            corte: 0.0,
            cerca: 0.0,
            lejos: -v.fondo.unwrap_or(1e9),
            quitar_lo_tapado: true,
        }),
        _ => None,
    }
}

/// El lienzo de profundidades: en cada casilla, lo mas cercano.
struct Lienzo {
    z: Vec<f32>,
    ancho: usize,
    alto: usize,
    x0: f64,
    y0: f64,
    px: f64,
}

impl Lienzo {
    /// Un triangulo (ya en el plano, con su profundidad) pintado.
    fn pintar(&mut self, p: [[f64; 3]; 3]) {
        let f = |q: [f64; 3]| ((q[0] - self.x0) / self.px, (q[1] - self.y0) / self.px, q[2]);
        let ((fx0, fy0, aw), (fx1, fy1, bw), (fx2, fy2, cw)) = (f(p[0]), f(p[1]), f(p[2]));
        let area = (fx1 - fx0) * (fy2 - fy0) - (fx2 - fx0) * (fy1 - fy0);
        if area.abs() < 1e-9 {
            return;
        }
        let i0 = fx0.min(fx1).min(fx2).floor().max(0.0) as usize;
        let i1 = (fx0.max(fx1).max(fx2).ceil().min(self.ancho as f64 - 1.0)).max(-1.0);
        let j0 = fy0.min(fy1).min(fy2).floor().max(0.0) as usize;
        let j1 = (fy0.max(fy1).max(fy2).ceil().min(self.alto as f64 - 1.0)).max(-1.0);
        if i1 < 0.0 || j1 < 0.0 {
            return;
        }
        let (i1, j1) = (i1 as usize, j1 as usize);
        if i0 > i1 || j0 > j1 {
            return;
        }
        let inv = 1.0 / area;
        for j in j0..=j1 {
            let y = j as f64 + 0.5;
            for i in i0..=i1 {
                let x = i as f64 + 0.5;
                let l0 = ((fx1 - x) * (fy2 - y) - (fx2 - x) * (fy1 - y)) * inv;
                let l1 = ((fx2 - x) * (fy0 - y) - (fx0 - x) * (fy2 - y)) * inv;
                let l2 = 1.0 - l0 - l1;
                if l0 < -1e-9 || l1 < -1e-9 || l2 < -1e-9 {
                    continue;
                }
                let w = (l0 * aw + l1 * bw + l2 * cw) as f32;
                let k = j * self.ancho + i;
                if w > self.z[k] {
                    self.z[k] = w;
                }
            }
        }
    }

    /// Si el punto se ve: lo tapa lo que el lienzo tiene claramente delante
    /// en su casilla y en la mayoria de las de alrededor.
    fn se_ve(&self, a: f64, b: f64, w: f64, holgura: f64) -> bool {
        let i = ((a - self.x0) / self.px).floor();
        let j = ((b - self.y0) / self.px).floor();
        if i < 0.0 || j < 0.0 || i >= self.ancho as f64 || j >= self.alto as f64 {
            return true;
        }
        let (i, j) = (i as i64, j as i64);
        let tope = (w + holgura) as f32;
        if self.z[j as usize * self.ancho + i as usize] <= tope {
            return true;
        }
        let mut tapan = 0;
        for dj in -1..=1 {
            for di in -1..=1 {
                let (ii, jj) = (i + di, j + dj);
                if ii >= 0
                    && jj >= 0
                    && (ii as usize) < self.ancho
                    && (jj as usize) < self.alto
                    && self.z[jj as usize * self.ancho + ii as usize] > tope
                {
                    tapan += 1;
                }
            }
        }
        tapan < 5
    }
}

/// **Lo que el modelo deja en la vista**: lo cortado por su plano y lo que
/// se ve detras, en `t` y en el plano de la vista (m). `ocultos`: los
/// elementos (indices del modelo) que la vista esconde.
pub fn modelo(
    m: &Modelo3d,
    v: &Vista,
    mirada: Mirada,
    ocultos: &HashSet<u32>,
    t: &mut Trazos,
) -> Hecho {
    let u = if m.metros > 0.0 {
        f64::from(m.metros)
    } else {
        1.0
    };
    let (o, ex, ey) = (v.o, v.x, v.y);
    // Una planta de techo se mira desde abajo: la profundidad crece hacia
    // arriba, y «mas cerca» es mas abajo.
    let al_reves = mirada.lejos > mirada.corte;
    let ez = if al_reves { v.z.map(|c| -c) } else { v.z };
    let wc = if al_reves {
        -mirada.corte
    } else {
        mirada.corte
    };
    let wl = if al_reves {
        -mirada.lejos
    } else {
        mirada.lejos
    };
    let base = |e: [f64; 3]| {
        (m.origen[0] * u - o[0]) * e[0]
            + (m.origen[1] * u - o[1]) * e[1]
            + (m.origen[2] * u - o[2]) * e[2]
    };
    let (a0, b0, w0) = (base(ex), base(ey), base(ez));
    let punto = |i: u32| -> [f64; 3] {
        let p = m.vertices[i as usize].pos;
        let (x, y, z) = (
            f64::from(p[0]) * u,
            f64::from(p[1]) * u,
            f64::from(p[2]) * u,
        );
        [
            a0 + x * ex[0] + y * ex[1] + z * ex[2],
            b0 + x * ey[0] + y * ey[1] + z * ey[2],
            w0 + x * ez[0] + y * ez[1] + z * ez[2],
        ]
    };
    let elemento = |i: u32| m.vertices[i as usize].elemento;
    let recorte = v.recorte;
    let tipo = |e: u32| {
        m.elementos
            .get(e as usize)
            .map(|x| x.tipo.as_str())
            .unwrap_or("")
    };
    let mut de_corte: HashMap<String, usize> = HashMap::new();
    let mut de_vista: HashMap<String, usize> = HashMap::new();
    let mut capa_de_corte = |t: &mut Trazos, e: u32| -> usize {
        let tp = tipo(e);
        *de_corte.entry(tp.to_string()).or_insert_with(|| {
            let maciza = MACIZAS.contains(&tp.to_ascii_lowercase().as_str());
            t.capa(
                &format!("Corte - {}", tipo_legible(tp)),
                if maciza { 7 } else { 4 },
                if maciza { 50 } else { 25 },
                maciza,
            )
        })
    };
    let mut capa_de_vista = |t: &mut Trazos, e: u32| -> usize {
        let tp = tipo(e);
        *de_vista
            .entry(tp.to_string())
            .or_insert_with(|| t.capa(&format!("Vista - {}", tipo_legible(tp)), 8, 13, false))
    };
    // En una planta, la escalera y su barandilla se ven enteras: tambien lo
    // que sube por encima del corte.
    let en_planta = !al_reves && !mirada.quitar_lo_tapado && v.resumen.clase == "planta";
    let alta: Vec<bool> = m
        .elementos
        .iter()
        .map(|x| en_planta && SOBRE_EL_CORTE_TIPOS.contains(&x.tipo.to_ascii_lowercase().as_str()))
        .collect();
    let sobre_el_corte = |e: u32| alta.get(e as usize).copied().unwrap_or(false);
    let (mut cortes, mut vistas) = (0usize, 0usize);

    // --- El lienzo de profundidades: la caja de lo que se va a ver ---
    let mut lienzo: Option<Lienzo> = None;
    if mirada.quitar_lo_tapado {
        let caja = recorte.or_else(|| {
            let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for &i in &m.aristas {
                let p = punto(i);
                if p[2] <= wc && p[2] >= wl {
                    c = [
                        c[0].min(p[0]),
                        c[1].min(p[1]),
                        c[2].max(p[0]),
                        c[3].max(p[1]),
                    ];
                }
            }
            (c[0] <= c[2]).then_some(c)
        });
        if let Some(c) = caja
            && c[2] - c[0] > 1e-6
            && c[3] - c[1] > 1e-6
        {
            let px = (c[2] - c[0]).max(c[3] - c[1]) / LIENZO as f64;
            let ancho = (((c[2] - c[0]) / px).ceil() as usize).clamp(1, LIENZO + 1);
            let alto = (((c[3] - c[1]) / px).ceil() as usize).clamp(1, LIENZO + 1);
            lienzo = Some(Lienzo {
                z: vec![f32::NEG_INFINITY; ancho * alto],
                ancho,
                alto,
                x0: c[0],
                y0: c[1],
                px,
            });
        }
    }

    // --- Los triangulos: lo que cortan, lo que tapan y sus siluetas ---
    let mut union = Union::default();
    // Las siluetas: lados que comparten un triangulo que mira a quien ve y
    // otro que mira al otro lado (superficies lisas), por elemento.
    let mut lados: HashMap<u64, u8> = HashMap::new();
    let mut siluetas: Vec<(u64, u32)> = Vec::new();
    let mut elemento_de_la_tabla = u32::MAX;
    for (lista, tapan) in [(&m.opacos, true), (&m.transparentes, false)] {
        for tri in lista.chunks_exact(3) {
            let (ia, ib, ic) = (tri[0], tri[1], tri[2]);
            let e = elemento(ia);
            if ocultos.contains(&e) {
                continue;
            }
            let p = [punto(ia), punto(ib), punto(ic)];
            let tope = if sobre_el_corte(e) {
                wc + SOBRE_EL_CORTE
            } else {
                wc
            };
            if p.iter().all(|q| q[2] > tope) || p.iter().all(|q| q[2] < wl) {
                continue;
            }
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area.abs() > 1e-12 {
                if e != elemento_de_la_tabla {
                    lados.clear();
                    elemento_de_la_tabla = e;
                }
                let cara: u8 = if area > 0.0 { 1 } else { 2 };
                for (i, j) in [(ia, ib), (ib, ic), (ic, ia)] {
                    let clave = if i < j {
                        (u64::from(i) << 32) | u64::from(j)
                    } else {
                        (u64::from(j) << 32) | u64::from(i)
                    };
                    match lados.get_mut(&clave) {
                        None => {
                            lados.insert(clave, cara);
                        }
                        Some(c) if *c == 3 || *c == cara => {}
                        Some(c) => {
                            *c = 3;
                            if siluetas.len() < MAX_SILUETAS {
                                siluetas.push((clave, e));
                            }
                        }
                    }
                }
            }
            if p.iter().all(|q| q[2] > wc) {
                continue;
            }
            let detras = p.iter().all(|q| q[2] < wc);
            if !detras && !(p[0][2] == p[1][2] && p[1][2] == p[2][2]) {
                // Cruza el plano de corte: su raya.
                let mut seg = [0.0; 4];
                let mut k = 0;
                for j in 0..3 {
                    let j2 = (j + 1) % 3;
                    let (d0, d1) = (p[j][2] - wc, p[j2][2] - wc);
                    if (d0 < 0.0 && d1 >= 0.0) || (d0 >= 0.0 && d1 < 0.0) {
                        let f = d0 / (d0 - d1);
                        seg[k * 2] = p[j][0] + (p[j2][0] - p[j][0]) * f;
                        seg[k * 2 + 1] = p[j][1] + (p[j2][1] - p[j][1]) * f;
                        k += 1;
                        if k == 2 {
                            break;
                        }
                    }
                }
                if k == 2 {
                    let capa = capa_de_corte(t, e);
                    if t.capas[capa].ancho {
                        union.poner(seg, i64::from(e), capa);
                    } else if recorte.is_none_or(|r| recortar(&mut seg, r)) {
                        t.raya(capa, seg, true);
                        cortes += 1;
                    }
                }
            }
            let Some(lz) = lienzo.as_mut().filter(|_| tapan) else {
                continue;
            };
            if detras {
                lz.pintar(p);
                continue;
            }
            // Lo que queda detras del plano de corte (3 o 4 lados).
            let mut q: Vec<[f64; 3]> = Vec::with_capacity(4);
            for j in 0..3 {
                let j2 = (j + 1) % 3;
                let (dentro, dentro2) = (p[j][2] <= wc, p[j2][2] <= wc);
                if dentro {
                    q.push(p[j]);
                }
                if dentro != dentro2 {
                    let f = (wc - p[j][2]) / (p[j2][2] - p[j][2]);
                    q.push([
                        p[j][0] + (p[j2][0] - p[j][0]) * f,
                        p[j][1] + (p[j2][1] - p[j][1]) * f,
                        wc,
                    ]);
                }
            }
            for j in 1..q.len().saturating_sub(1) {
                lz.pintar([q[0], q[j], q[j + 1]]);
            }
        }
    }

    // --- Lo macizo cortado, ya junto: solo el contorno de fuera ---
    union.cerrar();
    let mut juntas: Vec<([f64; 4], usize)> = Vec::new();
    union.contorno(|s, capa| juntas.push((s, capa)));
    for (mut s, capa) in juntas {
        if recorte.is_none_or(|r| recortar(&mut s, r)) {
            t.raya(capa, s, true);
            cortes += 1;
        }
    }

    // --- Las aristas y las siluetas: lo de la franja, sin lo tapado ---
    let px = lienzo.as_ref().map_or(1.0, |l| l.px);
    let holgura = (px * 1.6).max(0.03);
    // Lo mas corto que se dibuja de lo que se ve: 0,15 mm de papel.
    let minimo = v.resumen.escala.unwrap_or(100) as f64 * 0.00015;
    let mut vista = |t: &mut Trazos, e: u32, s: [f64; 4]| {
        if (s[2] - s[0]).hypot(s[3] - s[1]) < minimo {
            return;
        }
        let capa = capa_de_vista(t, e);
        if union.vacia() {
            t.raya(capa, s, true);
            vistas += 1;
            return;
        }
        union.fuera(s, |x| {
            t.raya(capa, x, true);
            vistas += 1;
        });
    };
    let mut arista = |t: &mut Trazos, ia: u32, ib: u32, e: u32| {
        let (pa, pb) = (punto(ia), punto(ib));
        let tope = if sobre_el_corte(e) {
            wc + SOBRE_EL_CORTE
        } else {
            wc
        };
        if (pa[2] > tope && pb[2] > tope) || (pa[2] < wl && pb[2] < wl) {
            return;
        }
        let (mut xa, mut ya, mut wa, mut xb, mut yb, mut wb) =
            (pa[0], pa[1], pa[2], pb[0], pb[1], pb[2]);
        for (limite, arriba) in [(tope, true), (wl, false)] {
            let (fa, fb) = if arriba {
                (wa > limite, wb > limite)
            } else {
                (wa < limite, wb < limite)
            };
            if fa == fb {
                continue;
            }
            let f = (limite - wa) / (wb - wa);
            let (x, y) = (xa + (xb - xa) * f, ya + (yb - ya) * f);
            if fa {
                (xa, ya, wa) = (x, y, limite);
            } else {
                (xb, yb, wb) = (x, y, limite);
            }
        }
        let mut seg = [xa, ya, xb, yb];
        if let Some(r) = recorte {
            if !recortar(&mut seg, r) {
                return;
            }
            let l = (xb - xa).hypot(yb - ya);
            if l > 1e-9 {
                let f0 = (seg[0] - xa).hypot(seg[1] - ya) / l;
                let f1 = (seg[2] - xa).hypot(seg[3] - ya) / l;
                let w0b = wa + (wb - wa) * f0;
                wb = wa + (wb - wa) * f1;
                wa = w0b;
            }
        }
        let Some(lz) = lienzo.as_ref() else {
            vista(t, e, seg);
            return;
        };
        // A pasos de menos de una casilla: los tramos seguidos que se ven.
        let largo = (seg[2] - seg[0]).hypot(seg[3] - seg[1]);
        let pasos = ((largo / (lz.px * 0.75)) as usize).clamp(1, 4000);
        let mut desde: Option<usize> = None;
        let en = |f: f64| {
            [
                seg[0] + (seg[2] - seg[0]) * f,
                seg[1] + (seg[3] - seg[1]) * f,
            ]
        };
        for k in 0..=pasos {
            let f = k as f64 / pasos as f64;
            let q = en(f);
            let ve = lz.se_ve(q[0], q[1], (wa + (wb - wa) * f).min(wc), holgura);
            if ve && desde.is_none() {
                desde = Some(k);
            }
            if let Some(d) = desde
                && (!ve || k == pasos)
            {
                let hasta = if ve { k } else { k - 1 };
                if hasta > d || pasos == 1 {
                    let (p0, p1) = (en(d as f64 / pasos as f64), en(hasta as f64 / pasos as f64));
                    vista(t, e, [p0[0], p0[1], p1[0], p1[1]]);
                }
                desde = None;
            }
        }
    };
    for par in m.aristas.chunks_exact(2) {
        let e = elemento(par[0]);
        if !ocultos.contains(&e) {
            arista(t, par[0], par[1], e);
        }
    }
    for (clave, e) in siluetas {
        arista(t, (clave >> 32) as u32, clave as u32, e);
    }
    Hecho {
        cortes,
        vistas,
        anotaciones: 0,
        tapadas: lienzo.is_some(),
    }
}

/// Lo que la vista anota (ya en su plano), en `t`, con las capas de `capas`
/// (los nombres por su numero) y, si el archivo los dice, sus `estilos`
/// (color y grosor de cada una: ver [`crate::al_lado::Indice::estilos`]).
pub fn anotaciones(v: &Vista, capas: &[String], estilos: &[[i32; 2]], t: &mut Trazos) -> usize {
    let mut de: HashMap<usize, usize> = HashMap::new();
    let mut capa = |t: &mut Trazos, k: usize| -> usize {
        *de.entry(k).or_insert_with(|| {
            let [color, grosor] = estilos.get(k).copied().unwrap_or([
                COLOR_DE_ANOTACION.get(k).copied().unwrap_or(7),
                GROSOR_DE_ANOTACION.get(k).copied().unwrap_or(18),
            ]);
            t.capa(
                capas.get(k).map_or("Anotacion", String::as_str),
                color,
                grosor,
                false,
            )
        })
    };
    for l in v.rayas.chunks_exact(5) {
        let c = capa(t, l[0].max(0.0) as usize);
        t.raya(c, [l[1], l[2], l[3], l[4]], false);
    }
    for a in v.arcos.chunks_exact(6) {
        let c = capa(t, a[0].max(0.0) as usize);
        t.arco(c, a[1], a[2], a[3], a[4], a[5]);
    }
    for r in v.rellenos.chunks_exact(7) {
        let c = capa(t, r[0].max(0.0) as usize);
        t.relleno(c, [r[1], r[2], r[3], r[4], r[5], r[6]]);
    }
    for x in &v.letreros {
        let c = capa(t, x.capa);
        t.letrero(c, x.x, x.y, x.alto, x.giro, x.h, x.v, &x.texto);
    }
    v.rayas.len() / 5 + v.arcos.len() / 6 + v.letreros.len()
}

/// El alto de letra con que `nombre` cabe en el circulo de radio `radio`.
pub fn alto_en_circulo(radio: f64, nombre: &str) -> f64 {
    (radio * 0.8).min(radio * 1.7 / (0.6 * nombre.chars().count().max(1) as f64))
}

fn corto(nombre: &str) -> String {
    nombre.chars().take(8).collect()
}

/// **Los ejes de la rejilla en una planta**, con su nombre en un circulo en
/// cada extremo; devuelve cuantos. Con la vista recortada, cada eje acaba en
/// el recorte y su circulo va ahi, como en Revit; sin recorte, los que pasan
/// cerca de lo dibujado, enteros.
pub fn ejes(v: &Vista, datos: Option<&Datos>, t: &mut Trazos) -> usize {
    let Some(datos) = datos.filter(|d| !d.ejes.is_empty()) else {
        return 0;
    };
    let recorte = v.recorte;
    let Some(caja) = recorte.or_else(|| t.caja(true)) else {
        return 0;
    };
    let capa = t.capa("Ejes", 1, 13, false);
    let lado = (caja[2] - caja[0]).max(caja[3] - caja[1]).max(1.0);
    // El circulo: 4 mm de papel a la escala de la vista.
    let radio = (4.0 * v.resumen.escala.unwrap_or(100) as f64 / 1000.0).min(lado / 40.0);
    let amplia = recorte.unwrap_or([
        caja[0] - lado,
        caja[1] - lado,
        caja[2] + lado,
        caja[3] + lado,
    ]);
    let mut puestos = 0;
    for g in &datos.ejes {
        if g.m.is_some() {
            if eje_en_arco(g, v.o[0], v.o[1], amplia, radio, capa, t, recorte.is_some()) {
                puestos += 1;
            }
            continue;
        }
        let mut seg = [
            g.a[0] - v.o[0],
            g.a[1] - v.o[1],
            g.b[0] - v.o[0],
            g.b[1] - v.o[1],
        ];
        if !recortar(&mut seg, amplia) {
            continue;
        }
        let (dx, dy) = (seg[2] - seg[0], seg[3] - seg[1]);
        let l = dx.hypot(dy);
        if l < 1e-6 {
            continue;
        }
        puestos += 1;
        t.raya(capa, seg, false);
        let n = corto(&g.nombre);
        for s in [-1.0, 1.0] {
            let (px0, py0) = if s < 0.0 {
                (seg[0], seg[1])
            } else {
                (seg[2], seg[3])
            };
            let (cx, cy) = (px0 + dx / l * radio * s, py0 + dy / l * radio * s);
            t.arco(capa, cx, cy, radio, 0.0, 360.0);
            t.letrero(capa, cx, cy, alto_en_circulo(radio, &n), 0.0, 2, 1, &n);
        }
    }
    puestos
}

/// Un eje en arco (pasa por sus extremos y su punto de en medio), desde el
/// origen `ox`, `oy` de la vista, con su nombre en un circulo pasado cada
/// extremo. Falso si no cae cerca de `amplia` o sus tres puntos estan en
/// linea. Con `recortado`, el arco se queda en lo que cae dentro.
#[allow(clippy::too_many_arguments)]
pub fn eje_en_arco(
    g: &crate::al_lado::Eje,
    ox: f64,
    oy: f64,
    amplia: [f64; 4],
    radio: f64,
    capa: usize,
    t: &mut Trazos,
    recortado: bool,
) -> bool {
    let Some(m) = g.m else { return false };
    let (ax, ay, bx, by) = (g.a[0] - ox, g.a[1] - oy, g.b[0] - ox, g.b[1] - oy);
    let (mx, my) = (m[0] - ox, m[1] - oy);
    if ax.max(bx).max(mx) < amplia[0]
        || ax.min(bx).min(mx) > amplia[2]
        || ay.max(by).max(my) < amplia[1]
        || ay.min(by).min(my) > amplia[3]
    {
        return false;
    }
    // El centro: el cruce de las mediatrices de a–m y m–b.
    let d = 2.0 * (ax * (my - by) + mx * (by - ay) + bx * (ay - my));
    if d.abs() < 1e-12 {
        return false;
    }
    let (a2, m2, b2) = (ax * ax + ay * ay, mx * mx + my * my, bx * bx + by * by);
    let cx = (a2 * (my - by) + m2 * (by - ay) + b2 * (ay - my)) / d;
    let cy = (a2 * (bx - mx) + m2 * (ax - bx) + b2 * (mx - ax)) / d;
    let r = (ax - cx).hypot(ay - cy);
    if !(r > 1e-6 && r.is_finite()) {
        return false;
    }
    let angulo = |x: f64, y: f64| (y - cy).atan2(x - cx).to_degrees().rem_euclid(360.0);
    let (ga, gm, gb) = (angulo(ax, ay), angulo(mx, my), angulo(bx, by));
    let barre = |desde: f64, hasta: f64| (hasta - desde + 360.0) % 360.0;
    let (mut a0, mut a1) = if barre(ga, gm) <= barre(ga, gb) {
        (ga, gb)
    } else {
        (gb, ga)
    };
    let mut extremos = vec![(ax, ay), (bx, by)];
    if recortado {
        let Some(trozo) = arco_en_caja(cx, cy, r, a0, a0 + barre(a0, a1), amplia) else {
            return false;
        };
        a0 = trozo[0] % 360.0;
        a1 = trozo[1] % 360.0;
        let en = |g: f64| (cx + r * g.to_radians().cos(), cy + r * g.to_radians().sin());
        extremos = vec![en(a0), en(a1)];
    }
    t.arco(capa, cx, cy, r, a0, a1);
    let g_medio = (a0 + barre(a0, a1) / 2.0).to_radians();
    let (sx, sy) = (cx + r * g_medio.cos(), cy + r * g_medio.sin());
    let n = corto(&g.nombre);
    for (px, py) in extremos {
        // La tangente en el extremo, hacia fuera del arco.
        let (mut tx, mut ty) = (-(py - cy) / r, (px - cx) / r);
        if tx * (sx - px) + ty * (sy - py) > 0.0 {
            tx = -tx;
            ty = -ty;
        }
        let (qx, qy) = (px + tx * radio, py + ty * radio);
        t.arco(capa, qx, qy, radio, 0.0, 360.0);
        t.letrero(capa, qx, qy, alto_en_circulo(radio, &n), 0.0, 2, 1, &n);
    }
    true
}

/// Lo de un arco (de `g0` a `g1` grados, antihorario, `g1 ≥ g0`) que cae
/// dentro de la caja `c`: del primer trozo de dentro al ultimo, en grados.
pub fn arco_en_caja(cx: f64, cy: f64, r: f64, g0: f64, g1: f64, c: [f64; 4]) -> Option<[f64; 2]> {
    let mut cortes = vec![g0, g1];
    let mut pon = |x: f64, y: f64| {
        let mut g = (y - cy).atan2(x - cx).to_degrees();
        while g < g0 {
            g += 360.0;
        }
        if g <= g1 {
            cortes.push(g);
        }
    };
    for x in [c[0], c[2]] {
        let d = r * r - (x - cx) * (x - cx);
        if d >= 0.0 {
            let h = d.sqrt();
            pon(x, cy + h);
            pon(x, cy - h);
        }
    }
    for y in [c[1], c[3]] {
        let d = r * r - (y - cy) * (y - cy);
        if d >= 0.0 {
            let h = d.sqrt();
            pon(cx + h, y);
            pon(cx - h, y);
        }
    }
    cortes.sort_by(f64::total_cmp);
    let (mut desde, mut hasta) = (None, None);
    for w in cortes.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b - a < 1e-9 {
            continue;
        }
        let gm = ((a + b) / 2.0).to_radians();
        let (x, y) = (cx + r * gm.cos(), cy + r * gm.sin());
        if x >= c[0] && x <= c[2] && y >= c[1] && y <= c[3] {
            desde.get_or_insert(a);
            hasta = Some(b);
        }
    }
    Some([desde?, hasta?])
}

/// **El dibujo de una vista**, en su plano y en metros: lo que el modelo
/// deja en ella (si lo mira) y lo que anota. `None` si no hay nada. Lo que
/// ya trae todo dibujado (un modelo de calculo, [`Vista::solo_anotado`]) no
/// corta el modelo: se pondria encima lo mismo, peor.
pub fn dibujar(
    m: Option<&Modelo3d>,
    v: &Vista,
    datos: Option<&Datos>,
    capas: &[String],
    estilos: &[[i32; 2]],
) -> Option<(Trazos, Hecho)> {
    let mut t = Trazos::default();
    let mut hecho = Hecho::default();
    let mirada = if v.solo_anotado { None } else { mirada_de(v) };
    if let (Some(m), Some(mirada)) = (m, mirada) {
        let ocultos: HashSet<u32> = match datos {
            Some(d) if !v.ocultos.is_empty() => {
                let ids: HashSet<i64> = v.ocultos.iter().copied().collect();
                d.elementos
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| ids.contains(&e.id))
                    .map(|(k, _)| k as u32)
                    .collect()
            }
            _ => HashSet::new(),
        };
        hecho = modelo(m, v, mirada, &ocultos, &mut t);
        if matches!(v.resumen.clase.as_str(), "planta" | "techo") {
            ejes(v, datos, &mut t);
        }
    }
    hecho.anotaciones = anotaciones(v, capas, estilos, &mut t);
    (!t.vacio()).then_some((t, hecho))
}

/// **Una lamina compuesta**, en milimetros de papel: su cajetin y cada
/// vista en su ventana, a su escala y en su sitio, con su titulo debajo.
/// `vista_de` da lo que dibuja cada vista. Los trazos y cuantas vistas se
/// pusieron.
pub fn componer(
    m: Option<&Modelo3d>,
    lamina: &Vista,
    vista_de: &dyn Fn(i64) -> Option<Vista>,
    datos: Option<&Datos>,
    capas: &[String],
    estilos: &[[i32; 2]],
) -> (Trazos, usize) {
    let mut hoja = Trazos::default();
    let mut puestas = 0;
    let titulos = hoja.capa("Titulos de vista", 7, 18, false);
    for w in &lamina.ventanas {
        let Some(v) = vista_de(w.vista) else { continue };
        let Some((t, _)) = dibujar(m, &v, datos, capas, estilos) else {
            continue;
        };
        // De metros del modelo a milimetros de papel; los renglones que se
        // salen de lo dibujado de la vista, cortados en su borde.
        let borde = t.caja(false).map(|c| c[2]);
        let cuartos = match w.giro.clamp(0, 3) {
            2 => 3,
            g => g,
        };
        hoja.poner(
            &t,
            w.escala * 1000.0,
            w.o[0] * 1000.0,
            w.o[1] * 1000.0,
            cuartos,
            None,
            borde,
        );
        puestas += 1;
        if let Some(r) = w.rotulo {
            // El titulo de la vista: su numero de detalle, su nombre y su escala.
            let (x, y) = (r[0] * 1000.0, r[1] * 1000.0);
            let inv = 1.0 / w.escala;
            let escala = if inv >= 1.0 {
                format!("1 : {}", inv.round())
            } else {
                format!("{} : 1", w.escala.round())
            };
            if let Some(d) = &w.detalle {
                hoja.arco(titulos, x - 6.0, y + 1.0, 5.0, 0.0, 360.0);
                let d: String = d.chars().take(4).collect();
                hoja.letrero(titulos, x - 6.0, y + 1.0, 4.0, 0.0, 2, 1, &d);
            }
            hoja.letrero(titulos, x + 1.5, y + 1.2, 3.5, 0.0, 0, 2, &v.resumen.nombre);
            let largo = (v.resumen.nombre.chars().count() as f64 * 2.6).max(40.0);
            hoja.raya(titulos, [x, y, x + largo, y], false);
            hoja.letrero(titulos, x + 1.5, y - 1.2, 2.5, 0.0, 0, 0, &escala);
        }
    }
    let mut cajetin = Trazos::default();
    anotaciones(lamina, capas, estilos, &mut cajetin);
    hoja.poner(&cajetin, 1000.0, 0.0, 0.0, 0, None, None);
    (hoja, puestas)
}

/// Un texto para un DXF en ASCII: lo que no lo es, con su escape
/// `\U+XXXX`; sin saltos de renglon.
pub fn en_dxf(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\n' | '\r' => o.push(' '),
            ' '..='~' => o.push(c),
            c => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b) {
                    let _ = write!(o, "\\U+{u:04X}");
                }
            }
        }
    }
    o
}

fn n(x: f64) -> String {
    format!("{x:.4}")
}

/// **Escribe `t` como DXF** (el de 1992 con el grosor de linea de cada
/// capa, que el lector de planos entiende). `milimetros`: las unidades del
/// dibujo (una lamina; si no, metros). `titulo`: un renglon bajo el dibujo.
pub fn escribir_dxf(t: &mut Trazos, milimetros: bool, titulo: Option<&str>) -> String {
    let mut w = String::with_capacity(64 * (t.rayas.len() + t.letreros.len()) + 1024);
    let par = |w: &mut String, codigo: i32, valor: &str| {
        let _ = write!(w, "{codigo}\n{valor}\n");
    };
    let caja = t.caja(true);
    let capa_titulo = (titulo.is_some() && caja.is_some()).then(|| t.capa("Titulo", 2, 18, false));
    for (c, v) in [
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1009"),
        (9, "$INSUNITS"),
    ] {
        par(&mut w, c, v);
    }
    par(&mut w, 70, if milimetros { "4" } else { "6" });
    par(&mut w, 0, "ENDSEC");
    for (c, v) in [(0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER")] {
        par(&mut w, c, v);
    }
    par(&mut w, 70, &t.capas.len().to_string());
    let nombres: Vec<String> = t.capas.iter().map(|c| en_dxf(&c.nombre)).collect();
    for (c, nombre) in t.capas.iter().zip(&nombres) {
        par(&mut w, 0, "LAYER");
        par(&mut w, 2, nombre);
        par(&mut w, 70, "0");
        par(&mut w, 62, &c.color.to_string());
        par(&mut w, 6, "CONTINUOUS");
        par(&mut w, 370, &c.grosor.to_string());
    }
    for (c, v) in [
        (0, "ENDTAB"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
    ] {
        par(&mut w, c, v);
    }
    // Primero lo relleno, luego lo que se ve, luego lo cortado y lo anotado.
    for (r, c) in &t.rellenos {
        par(&mut w, 0, "SOLID");
        par(&mut w, 8, &nombres[*c]);
        for (k, (cx, cy)) in [(10, 20), (11, 21), (12, 22), (13, 23)]
            .into_iter()
            .enumerate()
        {
            let j = k.min(2) * 2;
            par(&mut w, cx, &n(r[j]));
            par(&mut w, cy, &n(r[j + 1]));
        }
    }
    // El ancho de lo macizo cortado: medio milimetro de papel, a ojo.
    let lado = caja.map_or(1.0, |c| (c[2] - c[0]).max(c[3] - c[1]));
    let ancho = if milimetros {
        0.35
    } else {
        (lado / 2500.0).clamp(0.015, 0.05)
    };
    for pasada in 0..2 {
        for (s, c) in &t.rayas {
            let gruesa = t.capas[*c].ancho;
            if gruesa != (pasada == 1) {
                continue;
            }
            let nombre = &nombres[*c];
            if gruesa {
                par(&mut w, 0, "POLYLINE");
                par(&mut w, 8, nombre);
                par(&mut w, 66, "1");
                par(&mut w, 70, "0");
                par(&mut w, 40, &n(ancho));
                par(&mut w, 41, &n(ancho));
                for k in [0, 2] {
                    par(&mut w, 0, "VERTEX");
                    par(&mut w, 8, nombre);
                    par(&mut w, 10, &n(s[k]));
                    par(&mut w, 20, &n(s[k + 1]));
                }
                par(&mut w, 0, "SEQEND");
            }
            // Lo macizo lleva ademas su raya (de noche los rellenos se apagan).
            par(&mut w, 0, "LINE");
            par(&mut w, 8, nombre);
            par(&mut w, 10, &n(s[0]));
            par(&mut w, 20, &n(s[1]));
            par(&mut w, 11, &n(s[2]));
            par(&mut w, 21, &n(s[3]));
        }
    }
    for (a, c) in &t.arcos {
        if a[4] - a[3] >= 359.999 {
            par(&mut w, 0, "CIRCLE");
            par(&mut w, 8, &nombres[*c]);
            par(&mut w, 10, &n(a[0]));
            par(&mut w, 20, &n(a[1]));
            par(&mut w, 40, &n(a[2]));
        } else {
            par(&mut w, 0, "ARC");
            par(&mut w, 8, &nombres[*c]);
            par(&mut w, 10, &n(a[0]));
            par(&mut w, 20, &n(a[1]));
            par(&mut w, 40, &n(a[2]));
            par(&mut w, 50, &n(a[3].rem_euclid(360.0)));
            par(&mut w, 51, &n(a[4].rem_euclid(360.0)));
        }
    }
    let texto = |w: &mut String, capa: &str, l: &Letrero| {
        let mut par = |codigo: i32, valor: &str| {
            let _ = write!(w, "{codigo}\n{valor}\n");
        };
        par(0, "TEXT");
        par(8, capa);
        par(10, &n(l.x));
        par(20, &n(l.y));
        par(40, &n(l.alto));
        par(1, &en_dxf(&l.texto));
        if l.giro.abs() > 1e-6 {
            par(50, &n(l.giro));
        }
        // 72: 0 izquierda, 1 centro, 2 derecha. 73: 0 base, 2 medio, 3
        // arriba (lo de abajo de Revit se apoya en su linea de base).
        par(
            72,
            match l.h {
                1 => "2",
                2 => "1",
                _ => "0",
            },
        );
        par(
            73,
            match l.v {
                0 => "3",
                1 => "2",
                _ => "0",
            },
        );
        par(11, &n(l.x));
        par(21, &n(l.y));
    };
    for l in &t.letreros {
        texto(&mut w, &nombres[l.capa], l);
    }
    if let (Some(c), Some(caja), Some(titulo)) = (capa_titulo, caja, titulo) {
        let alto = if milimetros {
            4.0
        } else {
            (lado / 110.0).clamp(0.1, 1.5)
        };
        let l = Letrero {
            capa: c,
            x: (caja[0] + caja[2]) / 2.0,
            y: caja[1] - alto * 2.5,
            alto,
            giro: 0.0,
            h: 2,
            // Colgado de su borde de arriba, bajo el dibujo (como Android:
            // apoyado en su linea de base bajaba un alto de mas).
            v: 0,
            texto: titulo.to_string(),
        };
        texto(&mut w, &en_dxf("Titulo"), &l);
    }
    par(&mut w, 0, "ENDSEC");
    par(&mut w, 0, "EOF");
    w
}

/// **El DXF de la vista `v`** (o de la lamina, compuesta); `None` si no hay
/// nada que dibujar. `vista_de`: lo que dibuja cada vista de una lamina.
pub fn dxf_de_vista(
    m: Option<&Modelo3d>,
    v: &Vista,
    datos: Option<&Datos>,
    capas: &[String],
    estilos: &[[i32; 2]],
    vista_de: &dyn Fn(i64) -> Option<Vista>,
) -> Option<(String, Hecho)> {
    let r = &v.resumen;
    let (mut t, hecho) = if r.es_lamina() {
        let (t, puestas) = componer(m, v, vista_de, datos, capas, estilos);
        (
            t,
            Hecho {
                vistas: puestas,
                anotaciones: v.rayas.len() / 5 + v.letreros.len(),
                ..Default::default()
            },
        )
    } else {
        dibujar(m, v, datos, capas, estilos)?
    };
    if t.vacio() {
        return None;
    }
    let titulo = (!r.es_lamina()).then(|| {
        let e = r.escala.map(|e| format!("  -  1:{e}")).unwrap_or_default();
        format!("{}{e}", r.nombre)
    });
    Some((
        escribir_dxf(&mut t, r.es_lamina(), titulo.as_deref()),
        hecho,
    ))
}

/// La altura de corte de un nivel: la de su planta de Revit si la hay y cae
/// sobre el; si no, [`ALTURA_DE_CORTE`] sobre el nivel.
pub fn corte_de(cota: f64, datos: Option<&Datos>) -> f64 {
    datos
        .and_then(|d| {
            d.vistas.iter().find_map(|v| {
                let (c, n) = (v.corte?, v.cota_nivel?);
                (v.clase == "planta" && (n - cota).abs() < 0.02 && c > cota + 0.3 && c < cota + 3.0)
                    .then_some(c)
            })
        })
        .unwrap_or(cota + ALTURA_DE_CORTE)
}

/// **La planta del nivel `k` de `m`, sacada del modelo** (`PlantaDeCorte`):
/// lo cortado (lo macizo junto), lo que se ve debajo, las siluetas, la
/// escalera entera, los ejes de la rejilla y las habitaciones del nivel. El
/// DXF y lo hecho; `None` si el nivel no existe o el corte no toca nada.
/// `titulo` recibe el nombre del nivel y la cota del corte.
pub fn planta_de_nivel(
    m: &Modelo3d,
    k: usize,
    datos: Option<&Datos>,
    titulo: &dyn Fn(&str, f64) -> String,
) -> Option<(String, Hecho)> {
    let nivel = m.niveles.get(k)?;
    let corte = corte_de(nivel.cota, datos);
    let mut v = Vista::vacia(Resumen {
        clase: "planta".into(),
        nombre: nivel.nombre.clone(),
        escala: Some(100),
        nivel: Some(nivel.nombre.clone()),
        cota_nivel: Some(nivel.cota),
        ..Default::default()
    });
    v.corte = Some(corte);
    v.suelo = Some(nivel.cota - BAJO_EL_NIVEL);
    let mut t = Trazos::default();
    let mirada = Mirada {
        corte,
        cerca: corte,
        lejos: nivel.cota - BAJO_EL_NIVEL,
        quitar_lo_tapado: false,
    };
    let mut hecho = modelo(m, &v, mirada, &HashSet::new(), &mut t);
    if hecho.cortes == 0 && hecho.vistas == 0 {
        return None;
    }
    let caja = t.caja(true)?;
    ejes(&v, datos, &mut t);
    let lado = (caja[2] - caja[0]).max(caja[3] - caja[1]).max(1.0);
    let letra = (lado / 220.0).clamp(0.12, 0.6);
    let capa = t.capa("Habitaciones", 3, 18, false);
    for h in datos.map(|d| d.habitaciones.as_slice()).unwrap_or(&[]) {
        let suya = match h.cota_nivel {
            Some(c) => (c - nivel.cota).abs() < 0.05,
            None => h.caja[2] <= corte && h.caja[5] >= corte,
        };
        if !suya {
            continue;
        }
        let c = h.centro();
        t.letrero(
            capa,
            c[0],
            c[1] + letra * 0.2,
            letra,
            0.0,
            2,
            2,
            h.nombre.as_deref().unwrap_or(""),
        );
        if let Some(num) = &h.numero {
            t.letrero(capa, c[0], c[1] - letra * 0.3, letra * 0.8, 0.0, 2, 0, num);
        }
        hecho.anotaciones += 1;
    }
    let titulo = titulo(&nivel.nombre, corte);
    Some((escribir_dxf(&mut t, false, Some(&titulo)), hecho))
}

/// El tamano en puntos de la pagina de una lamina de `ancho` × `alto`
/// unidades de `mm_por_unidad` milimetros: su papel redondeado (A1: 2384 ×
/// 1684 pt), sin pasar de lo que admite un PDF (200 pulgadas) ni bajar de
/// una pulgada.
pub fn pagina_de(ancho: f64, alto: f64, mm_por_unidad: f64) -> (u32, u32) {
    let pt = 72.0 / 25.4;
    let (mut w, mut h) = (ancho * mm_por_unidad * pt, alto * mm_por_unidad * pt);
    let f = (14_400.0 / w.max(h).max(1e-9)).min(1.0);
    w *= f;
    h *= f;
    (
        w.clamp(72.0, 14_400.0).round() as u32,
        h.clamp(72.0, 14_400.0).round() as u32,
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::al_lado::Eje;
    use pindesk_cad::modelo3d::Constructor3d;

    /// El titulo bajo el dibujo, centrado y colgado de su borde de arriba
    /// (72 = 1, 73 = 3), como el `escribirDxf` de Android.
    #[test]
    fn el_titulo_cuelga_bajo_el_dibujo() {
        let mut t = Trazos::default();
        let c = t.capa("Muros", 7, 35, false);
        t.raya(c, [0.0, 0.0, 10.0, 0.0], false);
        let dxf = escribir_dxf(&mut t, false, Some("Planta 1"));
        let i = dxf.find("\nPlanta 1\n").unwrap();
        let resto = &dxf[i..];
        assert!(resto.contains("\n72\n1\n73\n3\n"), "{resto}");
        // Caso negativo: sin titulo, ningun texto.
        let mut t = Trazos::default();
        let c = t.capa("Muros", 7, 35, false);
        t.raya(c, [0.0, 0.0, 10.0, 0.0], false);
        assert!(!escribir_dxf(&mut t, false, None).contains("TEXT"));
    }

    /// Una caja de `a` a `b` (m) como elemento `tipo`.
    fn caja(c: &mut Constructor3d, tipo: &str, a: [f64; 3], b: [f64; 3]) {
        let e = c.elemento(tipo, tipo);
        let p = [
            [a[0], a[1], a[2]],
            [b[0], a[1], a[2]],
            [b[0], b[1], a[2]],
            [a[0], b[1], a[2]],
            [a[0], a[1], b[2]],
            [b[0], a[1], b[2]],
            [b[0], b[1], b[2]],
            [a[0], b[1], b[2]],
        ];
        let i = [
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7,
            6, 3, 0, 4, 3, 4, 7,
        ];
        let marca = c.marca();
        c.malla_lisa(e, &p, &i, [0.8, 0.8, 0.8, 1.0], 30.0);
        let ar: Vec<[[f64; 3]; 2]> = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ]
        .iter()
        .map(|(x, y)| [p[*x], p[*y]])
        .collect();
        c.aristas(e, marca, &ar);
    }

    fn dos_muros() -> Modelo3d {
        let mut c = Constructor3d::nuevo();
        // Dos muros en L que se tocan y una mesa baja.
        caja(&mut c, "IfcWall", [0.0, 0.0, 0.0], [5.0, 0.2, 3.0]);
        caja(&mut c, "IfcWall", [0.0, 0.0, 0.0], [0.2, 4.0, 3.0]);
        caja(
            &mut c,
            "IfcFurnishingElement",
            [2.0, 2.0, 0.0],
            [3.0, 3.0, 0.75],
        );
        let mut m = c.terminar();
        m.metros = 1.0;
        m.niveles = vec![pindesk_cad::modelo3d::Nivel {
            nombre: "Nivel 1".into(),
            cota: 0.0,
            clave: String::new(),
        }];
        m
    }

    #[test]
    fn la_planta_junta_lo_macizo_y_ve_lo_de_abajo() {
        let m = dos_muros();
        let datos = Datos {
            ejes: vec![
                Eje {
                    nombre: "A".into(),
                    a: [0.0, -1.0],
                    b: [0.0, 5.0],
                    m: None,
                },
                Eje {
                    nombre: "1".into(),
                    a: [-1.0, 0.0],
                    b: [4.0, 3.0],
                    m: Some([2.5, 0.5]),
                },
            ],
            ..Default::default()
        };
        let (dxf, h) = planta_de_nivel(&m, 0, Some(&datos), &|n, c| format!("{n} {c:.2}")).unwrap();
        assert!(h.cortes > 0 && h.vistas > 0, "{h:?}");
        assert!(dxf.starts_with("0\nSECTION\n2\nHEADER"));
        assert!(dxf.contains("Corte - Muro"));
        assert!(dxf.contains("Vista - "));
        assert!(dxf.contains("POLYLINE"));
        assert!(dxf.contains("\nEjes\n"));
        assert!(dxf.contains("Nivel 1 1.20"));
        assert!(dxf.trim_end().ends_with("EOF"));
        // Lo macizo junto: donde el muro corto toca al largo no queda la
        // raya de en medio (de x=0 a 0,2 en y=0,2... solo el contorno).
        let mut t = Trazos::default();
        let mut v = Vista::vacia(Resumen {
            clase: "planta".into(),
            cota_nivel: Some(0.0),
            ..Default::default()
        });
        v.corte = Some(1.2);
        let mirada = mirada_de(&v).unwrap();
        modelo(&m, &v, mirada, &HashSet::new(), &mut t);
        let dentro = t.rayas.iter().any(|(s, c)| {
            t.capas[*c].ancho
                && (s[1] - 0.2).abs() < 1e-6
                && (s[3] - 0.2).abs() < 1e-6
                && (s[0] + s[2]) / 2.0 < 0.19
        });
        assert!(!dentro, "una raya del corte quedo dentro de lo macizo");
        // Caso negativo: un nivel que no esta.
        assert!(planta_de_nivel(&m, 3, None, &|n, _| n.into()).is_none());
    }

    #[test]
    fn una_seccion_quita_lo_tapado() {
        let mut c = Constructor3d::nuevo();
        caja(&mut c, "IfcWall", [0.0, 1.0, 0.0], [4.0, 1.2, 3.0]);
        // Una mesa detras del muro (y mas lejos de quien mira).
        caja(
            &mut c,
            "IfcFurnishingElement",
            [1.0, 3.0, 0.0],
            [2.0, 4.0, 0.7],
        );
        let mut m = c.terminar();
        m.metros = 1.0;
        // Mira hacia +y desde y=0: z de la vista = -y.
        let mut v = Vista::vacia(Resumen {
            clase: "seccion".into(),
            ..Default::default()
        });
        v.x = [1.0, 0.0, 0.0];
        v.y = [0.0, 0.0, 1.0];
        v.z = [0.0, -1.0, 0.0];
        let (t, h) = dibujar(Some(&m), &v, None, &[], &[]).unwrap();
        assert!(h.tapadas);
        // Las aristas de la mesa (x de 1 a 2, z hasta 0,7) quedan tapadas.
        let de_mesa = |t: &Trazos| {
            t.rayas.iter().any(|(s, _)| {
                [s[0], s[2]].iter().all(|x| *x > 0.9 && *x < 2.1)
                    && s[1].max(s[3]) > 0.05
                    && s[1].max(s[3]) < 0.75
            })
        };
        assert!(!de_mesa(&t), "{:?}", t.rayas);
        // Caso negativo: sin el muro, la mesa se ve.
        let mut c = Constructor3d::nuevo();
        caja(
            &mut c,
            "IfcFurnishingElement",
            [1.0, 3.0, 0.0],
            [2.0, 4.0, 0.7],
        );
        let mut m2 = c.terminar();
        m2.metros = 1.0;
        let (t2, _) = dibujar(Some(&m2), &v, None, &[], &[]).unwrap();
        assert!(de_mesa(&t2));
    }

    #[test]
    fn una_lamina_pone_cada_vista_a_su_escala() {
        let mut planta = Vista::vacia(Resumen {
            id: 5,
            clase: "dibujo".into(),
            nombre: "Detalle".into(),
            ..Default::default()
        });
        planta.rayas = vec![0.0, 0.0, 0.0, 1.0, 0.0];
        planta.letreros = vec![Letrero {
            capa: 0,
            x: 0.5,
            y: 0.0,
            alto: 0.1,
            giro: 0.0,
            h: 0,
            v: 0,
            texto: "Una nota muy larga que se sale".into(),
        }];
        let mut lam = Vista::vacia(Resumen {
            id: 9,
            clase: "lamina".into(),
            nombre: "Planta".into(),
            numero: Some("A1".into()),
            ..Default::default()
        });
        lam.rayas = vec![9.0, 0.0, 0.0, 0.841, 0.0];
        lam.ventanas = vec![crate::al_lado::Ventana {
            vista: 5,
            nombre: "Detalle".into(),
            clase: "dibujo".into(),
            escala: 0.02,
            o: [0.1, 0.1],
            giro: 0,
            detalle: Some("3".into()),
            rotulo: Some([0.1, 0.05]),
        }];
        let p = planta.clone();
        let (t, n) = componer(
            None,
            &lam,
            &|id| (id == 5).then(|| p.clone()),
            None,
            &[],
            &[],
        );
        assert_eq!(n, 1);
        // La raya de 1 m a 1:50 son 20 mm de papel, desde (100, 100) mm.
        assert!(
            t.rayas
                .iter()
                .any(|(s, _)| (s[0] - 100.0).abs() < 1e-9 && (s[2] - 120.0).abs() < 1e-9)
        );
        // El cajetin, en mm: 841 mm.
        assert!(t.rayas.iter().any(|(s, _)| (s[2] - 841.0).abs() < 1e-9));
        // La nota se corta en el borde de la vista.
        assert!(
            t.letreros
                .iter()
                .any(|l| l.texto.len() < 30 && l.texto.starts_with("Una"))
        );
        assert!(t.letreros.iter().any(|l| l.texto == "1 : 50"));
        let (dxf, _) = dxf_de_vista(None, &lam, None, &[], &[], &|id| {
            (id == 5).then(|| p.clone())
        })
        .unwrap();
        assert!(dxf.contains("$INSUNITS\n70\n4"));
        // Caso negativo: una vista vacia no da dibujo.
        let vacia = Vista::vacia(Resumen::default());
        assert!(dxf_de_vista(None, &vacia, None, &[], &[], &|_| None).is_none());
    }

    #[test]
    fn los_ejes_en_arco_y_los_recortes() {
        // Un cuarto de circulo de radio 10 alrededor del origen.
        let a = arco_en_caja(0.0, 0.0, 10.0, 0.0, 90.0, [-1.0, -1.0, 5.0, 20.0]).unwrap();
        assert!(
            (a[0] - 60.0).abs() < 1e-6 && (a[1] - 90.0).abs() < 1e-6,
            "{a:?}"
        );
        assert!(arco_en_caja(0.0, 0.0, 10.0, 0.0, 90.0, [20.0, 20.0, 30.0, 30.0]).is_none());
        let mut s = [-1.0, 0.5, 2.0, 0.5];
        assert!(recortar(&mut s, [0.0, 0.0, 1.0, 1.0]));
        assert_eq!(s, [0.0, 0.5, 1.0, 0.5]);
        let mut s = [-1.0, 2.0, 2.0, 2.0];
        assert!(!recortar(&mut s, [0.0, 0.0, 1.0, 1.0]));
        assert!(alto_en_circulo(1.0, "Block 39") < 0.8);
        assert_eq!(alto_en_circulo(1.0, "A"), 0.8);
        assert_eq!(en_dxf("Ñu\n1"), "\\U+00D1u 1");
        assert_eq!(pagina_de(841.0, 594.0, 1.0), (2384, 1684));
        assert_eq!(pagina_de(1.0, 1.0, 1.0), (72, 72));
        // Un eje recto que pasa fuera de la vista recortada no se pone.
        let mut v = Vista::vacia(Resumen {
            clase: "planta".into(),
            ..Default::default()
        });
        v.recorte = Some([0.0, 0.0, 10.0, 10.0]);
        let d = Datos {
            ejes: vec![
                Eje {
                    nombre: "A".into(),
                    a: [5.0, -50.0],
                    b: [5.0, 50.0],
                    m: None,
                },
                Eje {
                    nombre: "Z".into(),
                    a: [50.0, -50.0],
                    b: [50.0, 50.0],
                    m: None,
                },
            ],
            ..Default::default()
        };
        let mut t = Trazos::default();
        assert_eq!(ejes(&v, Some(&d), &mut t), 1);
        // El eje acaba en el recorte y su nombre va en cada extremo.
        assert!(t.rayas.iter().any(|(s, _)| s[1] == 0.0 && s[3] == 10.0));
        assert_eq!(t.letreros.iter().filter(|l| l.texto == "A").count(), 2);
    }
}
