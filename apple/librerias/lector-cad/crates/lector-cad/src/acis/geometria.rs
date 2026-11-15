//! El **grafo** de un modelo ACIS: de los registros a cuerpos con sus
//! caras, lazos, coaristas, aristas y vertices, y las superficies y curvas
//! que los sostienen. Las notas del formato (y lo que cambia de una version
//! a otra) estan en `docs/formato-acis.md`.

// Aritmetica de vectores y matrices de tamano fijo ([f64; 3], [u32; 3]...):
// los indices son constantes o modulo su largo y no pueden salirse.
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;

use super::registros::{Cabecera, Registro, Valor};
use crate::geom::Matriz;
use crate::modelo::P3;

/// Una B-spline (curva o superficie) con el vector de nudos completo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BSpline {
    pub grado: usize,
    /// Nudos con las multiplicidades ya expandidas (n_polos + grado + 1).
    pub nudos: Vec<f64>,
}

impl BSpline {
    /// El intervalo valido del parametro.
    pub fn dominio(&self) -> (f64, f64) {
        let a = self.nudos.get(self.grado).copied().unwrap_or(0.0);
        let n = self.nudos.len().saturating_sub(self.grado + 1);
        let b = self.nudos.get(n).copied().unwrap_or(1.0);
        (a, b)
    }

    /// El tramo de `t`, las funciones base no nulas (de Boor-Cox) y, si se
    /// piden, sus derivadas. `N` es el tamano de las tablas en la pila: 8
    /// para los grados de siempre (hasta 7), 33 para los demas.
    fn base<const N: usize>(
        &self,
        t: f64,
        n_polos: usize,
        derivadas: bool,
    ) -> Option<(usize, [f64; N], [f64; N])> {
        let p = self.grado;
        if p >= N || n_polos <= p || self.nudos.len() != n_polos + p + 1 {
            return None;
        }
        let (a, b) = self.dominio();
        let t = if t.is_finite() { t.clamp(a, b) } else { a };
        // El tramo k con nudos[k] <= t < nudos[k+1] (el ultimo cerrado).
        let mut k = p;
        let (mut lo, mut hi) = (p, n_polos);
        if t >= *self.nudos.get(n_polos)? {
            k = n_polos - 1;
        } else {
            while hi - lo > 1 {
                let m = (lo + hi) / 2;
                if t < *self.nudos.get(m)? {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            k = k.max(lo);
        }
        // Los nudos del tramo, una sola vez: nudos[k + 1 - p ..= k + p].
        let u = self.nudos.get(k + 1 - p..=k + p)?;
        let nudo = |i: usize| u.get(i + p - k - 1).copied();
        // En la pila: se llama por cada punto evaluado.
        let mut n = [0.0f64; N];
        let mut izq = [0.0f64; N];
        let mut der = [0.0f64; N];
        let mut d = [0.0f64; N];
        *n.first_mut()? = 1.0;
        for j in 1..=p {
            if derivadas && j == p {
                // `n` tiene las de grado p - 1: de ellas salen las derivadas.
                let pf = p as f64;
                for r in 0..=p {
                    let mut x = 0.0;
                    if r >= 1 {
                        let den = nudo(k + r)? - nudo(k + r - p)?;
                        if den.abs() > 1e-300 {
                            x += pf * n.get(r - 1)? / den;
                        }
                    }
                    if r < p {
                        let den = nudo(k + r + 1)? - nudo(k + r + 1 - p)?;
                        if den.abs() > 1e-300 {
                            x -= pf * n.get(r)? / den;
                        }
                    }
                    *d.get_mut(r)? = x;
                }
            }
            *izq.get_mut(j)? = t - nudo(k + 1 - j)?;
            *der.get_mut(j)? = nudo(k + j)? - t;
            let mut guardado = 0.0;
            for r in 0..j {
                let den = der.get(r + 1)? + izq.get(j - r)?;
                let temp = if den.abs() > 1e-300 {
                    n.get(r)? / den
                } else {
                    0.0
                };
                *n.get_mut(r)? = guardado + der.get(r + 1)? * temp;
                guardado = izq.get(j - r)? * temp;
            }
            *n.get_mut(j)? = guardado;
        }
        Some((k - p, n, d))
    }
}

/// Curva B-spline 3D (racional si tiene pesos).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CurvaBs {
    pub b: BSpline,
    pub polos: Vec<P3>,
    pub pesos: Vec<f64>,
    /// El `intcurve` va al reves de su B-spline (su parametro es el
    /// opuesto).
    pub invertida: bool,
}

impl CurvaBs {
    pub fn punto(&self, t: f64) -> Option<P3> {
        if self.b.grado < 8 {
            self.punto_n::<8>(t)
        } else {
            self.punto_n::<33>(t)
        }
    }

    fn punto_n<const N: usize>(&self, t: f64) -> Option<P3> {
        let (ini, n, _) = self.b.base::<N>(t, self.polos.len(), false)?;
        let mut s = [0.0; 4];
        for (j, nj) in n.iter().take(self.b.grado + 1).enumerate() {
            let p = self.polos.get(ini + j)?;
            let w = if self.pesos.is_empty() {
                1.0
            } else {
                *self.pesos.get(ini + j)?
            };
            for c in 0..3 {
                s[c] += nj * w * p[c];
            }
            s[3] += nj * w;
        }
        if s[3].abs() < 1e-300 {
            return None;
        }
        Some([s[0] / s[3], s[1] / s[3], s[2] / s[3]])
    }
}

/// Superficie B-spline (los polos con `u` variando mas rapido).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SuperficieBs {
    pub u: BSpline,
    pub v: BSpline,
    pub nu: usize,
    pub nv: usize,
    pub polos: Vec<P3>,
    pub pesos: Vec<f64>,
    /// La `spline-surface` va al reves de su B-spline: su normal es la
    /// opuesta.
    pub invertida: bool,
    /// Cerrada (o periodica) en u y en v, segun el fichero.
    pub cerrada: [bool; 2],
}

impl SuperficieBs {
    pub fn punto(&self, u: f64, v: f64) -> Option<P3> {
        if self.u.grado < 8 && self.v.grado < 8 {
            self.punto_n::<8>(u, v)
        } else {
            self.punto_n::<33>(u, v)
        }
    }

    /// El punto y las derivadas respecto a u y a v (exactas, de las
    /// funciones base: para la normal y para buscar el (u, v) de un punto).
    pub fn punto_y_derivadas(&self, u: f64, v: f64) -> Option<(P3, P3, P3)> {
        if self.u.grado < 8 && self.v.grado < 8 {
            self.derivadas_n::<8>(u, v)
        } else {
            self.derivadas_n::<33>(u, v)
        }
    }

    fn derivadas_n<const N: usize>(&self, u: f64, v: f64) -> Option<(P3, P3, P3)> {
        let (iu, bu, du) = self.u.base::<N>(u, self.nu, true)?;
        let (iv, bv, dv) = self.v.base::<N>(v, self.nv, true)?;
        // A = suma(N·w·P) y W = suma(N·w), con sus derivadas.
        let mut s = [0.0; 4];
        let mut su = [0.0; 4];
        let mut sv = [0.0; 4];
        let (pu, pv) = (self.u.grado, self.v.grado);
        for b in 0..=pv {
            let (nvb, dvb) = (*bv.get(b)?, *dv.get(b)?);
            let fila = self.polos.get((iv + b) * self.nu + iu..)?;
            let pesos = if self.pesos.is_empty() {
                None
            } else {
                Some(self.pesos.get((iv + b) * self.nu + iu..)?)
            };
            for a in 0..=pu {
                let p = fila.get(a)?;
                let w = match pesos {
                    Some(x) => *x.get(a)?,
                    None => 1.0,
                };
                let (f, fu, fv) = (
                    bu.get(a)? * nvb * w,
                    du.get(a)? * nvb * w,
                    bu.get(a)? * dvb * w,
                );
                for c in 0..3 {
                    s[c] += f * p[c];
                    su[c] += fu * p[c];
                    sv[c] += fv * p[c];
                }
                s[3] += f;
                su[3] += fu;
                sv[3] += fv;
            }
        }
        if s[3].abs() < 1e-300 {
            return None;
        }
        let q = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
        let d = |x: &[f64; 4]| {
            [
                (x[0] - x[3] * q[0]) / s[3],
                (x[1] - x[3] * q[1]) / s[3],
                (x[2] - x[3] * q[2]) / s[3],
            ]
        };
        Some((q, d(&su), d(&sv)))
    }

    fn punto_n<const N: usize>(&self, u: f64, v: f64) -> Option<P3> {
        let (iu, bu, _) = self.u.base::<N>(u, self.nu, false)?;
        let (iv, bv, _) = self.v.base::<N>(v, self.nv, false)?;
        let mut s = [0.0; 4];
        for (b, nvb) in bv.iter().take(self.v.grado + 1).enumerate() {
            for (a, nua) in bu.iter().take(self.u.grado + 1).enumerate() {
                let k = (iv + b) * self.nu + iu + a;
                let p = self.polos.get(k)?;
                let w = if self.pesos.is_empty() {
                    1.0
                } else {
                    *self.pesos.get(k)?
                };
                let f = nua * nvb * w;
                for c in 0..3 {
                    s[c] += f * p[c];
                }
                s[3] += f;
            }
        }
        if s[3].abs() < 1e-300 {
            return None;
        }
        Some([s[0] / s[3], s[1] / s[3], s[2] / s[3]])
    }
}

/// La geometria de una cara.
#[derive(Debug, Clone, PartialEq)]
pub enum Superficie {
    /// Plano: un punto, la normal y el eje u.
    Plano { origen: P3, normal: P3, eje_u: P3 },
    /// Cono (con los cilindros: seno 0): la elipse de base (centro, eje,
    /// semieje mayor y razon) y el seno y coseno del semiangulo.
    Cono {
        centro: P3,
        eje: P3,
        mayor: P3,
        razon: f64,
        seno: f64,
        coseno: f64,
    },
    Esfera {
        centro: P3,
        radio: f64,
        eje_u: P3,
        polo: P3,
    },
    /// Toro: el radio menor negativo da las normales hacia dentro.
    Toro {
        centro: P3,
        eje: P3,
        mayor: f64,
        menor: f64,
        eje_u: P3,
    },
    /// B-spline: la exacta o la aproximacion que ACIS guarda de las
    /// superficies procedurales (barridos, redondeos, desfases...).
    Spline(Box<SuperficieBs>),
    /// Desfase de otra superficie a una distancia (por su normal).
    Desfase {
        base: Box<Superficie>,
        distancia: f64,
        invertida: bool,
    },
    /// Lo que no se sabe evaluar (con el nombre del subtipo).
    Desconocida(String),
}

/// La geometria de una arista.
#[derive(Debug, Clone, PartialEq)]
pub enum Curva {
    Recta {
        origen: P3,
        dir: P3,
    },
    /// Elipse (o circulo): `centro + cos t·mayor + sin t·razon·(eje×mayor)`.
    Elipse {
        centro: P3,
        eje: P3,
        mayor: P3,
        razon: f64,
    },
    Spline(Box<CurvaBs>),
    /// Curva sobre una superficie: la superficie evaluada en una curva 2D
    /// de sus parametros (los `intcurve` que no guardan su B-spline 3D).
    SobreSuperficie {
        superficie: Box<Superficie>,
        /// Polos en (u, v, 0).
        pcurva: Box<CurvaBs>,
        invertida: bool,
    },
    Desconocida,
}

/// Una arista: sus vertices, el tramo de su curva y la curva.
#[derive(Debug, Clone, PartialEq)]
pub struct Arista {
    pub inicio: P3,
    pub fin: P3,
    /// Los parametros de los extremos si el fichero los trae (2xx).
    pub t: Option<(f64, f64)>,
    pub curva: Curva,
    /// La arista va al reves de su curva.
    pub invertida: bool,
}

/// Una coarista: el uso de una arista en un lazo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coarista {
    /// Indice en [`Modelo::aristas`].
    pub arista: usize,
    pub invertida: bool,
}

/// Una cara: su superficie y los lazos que la recortan (el primero no tiene
/// por que ser el exterior).
#[derive(Debug, Clone, PartialEq)]
pub struct Cara {
    pub superficie: Superficie,
    /// La cara mira al reves de la normal de la superficie.
    pub invertida: bool,
    /// De dos caras (laminas sueltas, REGION): se ve por los dos lados.
    pub doble: bool,
    pub lazos: Vec<Vec<Coarista>>,
}

/// Un cuerpo (BODY) con todas las caras de sus lumps y shells.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cuerpo {
    /// La transformacion del cuerpo (sus coordenadas son locales).
    pub transformacion: Option<Matriz>,
    pub caras: Vec<Cara>,
}

/// El modelo ACIS entero.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Modelo {
    pub cabecera: Cabecera,
    pub cuerpos: Vec<Cuerpo>,
    pub aristas: Vec<Arista>,
    /// Superficies sin evaluar, por subtipo (para saber la cobertura).
    pub sin_soporte: Vec<String>,
}

/// Un cursor sobre los valores de un registro.
struct Cursor<'a> {
    v: &'a [Valor],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn nuevo(r: &'a Registro, cab: &Cabecera, extra: bool) -> Cursor<'a> {
        let mut c = Cursor {
            v: &r.valores,
            i: 0,
        };
        // Cabecera de toda entidad: atributo, [id 7.0+], [puntero 2xx].
        c.ptr();
        if cab.version >= 700 && matches!(c.v.get(c.i), Some(Valor::Ent(_))) {
            c.i += 1;
        }
        if extra && matches!(c.v.get(c.i), Some(Valor::Ptr(_))) {
            c.i += 1;
        }
        c
    }
    fn mirar(&self) -> Option<&'a Valor> {
        self.v.get(self.i)
    }
    fn sig(&mut self) -> Option<&'a Valor> {
        let x = self.v.get(self.i);
        self.i += 1;
        x
    }
    fn ptr(&mut self) -> Option<usize> {
        match self.sig()? {
            Valor::Ptr(p) => usize::try_from(*p).ok(),
            _ => None,
        }
    }
    fn num(&mut self) -> Option<f64> {
        let x = self.sig()?.num()?;
        x.is_finite().then_some(x)
    }
    /// Una posicion o vector: una etiqueta de tres reales o tres numeros.
    fn tres(&mut self) -> Option<P3> {
        if let Some(Valor::Tres(t)) = self.mirar() {
            self.i += 1;
            return t.iter().all(|x| x.is_finite()).then_some(*t);
        }
        Some([self.num()?, self.num()?, self.num()?])
    }
    /// Un logico o enumerado de dos valores: `true` el primero (`forward`,
    /// `single`, `I`...).
    fn logico(&mut self) -> Option<bool> {
        Some(match self.sig()? {
            Valor::Logico(b) => *b,
            Valor::Enum(e) => *e == 0,
            Valor::Ent(e) => *e == 0,
            Valor::Id(s) => !matches!(
                s.as_str(),
                "reversed" | "reverse_v" | "reverse" | "double" | "F" | "out"
            ),
            _ => return None,
        })
    }
}

/// Lo que se lee de cada registro de topologia.
#[derive(Debug, Clone, Default)]
struct Topo {
    sig: Option<usize>,
    hijos: [Option<usize>; 4],
}

/// Normaliza un vector (o `None` si es nulo).
pub fn unitario(v: P3) -> Option<P3> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (l > 1e-300 && l.is_finite()).then(|| [v[0] / l, v[1] / l, v[2] / l])
}

impl Modelo {
    /// Interpreta los registros. Lo que no se entiende se salta: una cara
    /// sin superficie conocida queda como [`Superficie::Desconocida`].
    pub fn de_registros(cabecera: Cabecera, regs: Vec<Registro>) -> Modelo {
        let mut m = Modelo::default();
        let extra = hay_puntero_extra(&cabecera, &regs);
        let l = Lector {
            regs: &regs,
            cab: &cabecera,
            extra,
            subtipos: indice_subtipos(&regs),
        };
        let mut aristas: HashMap<usize, usize> = HashMap::new();
        for (i, r) in regs.iter().enumerate() {
            if r.tipo != "body" {
                continue;
            }
            let mut c = l.cursor(i);
            let lump = c.ptr();
            c.ptr(); // alambre
            let trf = c.ptr();
            let mut cuerpo = Cuerpo {
                transformacion: trf.and_then(|t| l.transformacion(t)),
                caras: Vec::new(),
            };
            // lumps -> shells -> (subshells) -> caras, con tope.
            let mut presupuesto = regs.len().saturating_mul(2) + 16;
            let mut lumps = Vec::new();
            l.cadena(lump, "lump", &mut lumps, &mut presupuesto);
            let mut caras = Vec::new();
            for lu in lumps {
                let t = l.topo(lu, 1);
                let mut shells = Vec::new();
                l.cadena(t.hijos[0], "shell", &mut shells, &mut presupuesto);
                for s in shells {
                    l.caras_de_shell(s, &mut caras, &mut presupuesto, 0);
                }
            }
            for f in caras {
                if let Some(cara) = l.cara(f, &mut m, &mut aristas, &mut presupuesto) {
                    cuerpo.caras.push(cara);
                }
            }
            m.cuerpos.push(cuerpo);
        }
        m.cabecera = cabecera;
        m
    }
}

/// Desde ASM (los SAB de AutoCAD 2010+) toda entidad lleva un puntero mas
/// tras el id. Se mira en el primer lump (o punto): cuantos punteros
/// seguidos tiene antes de sus datos.
fn hay_puntero_extra(cab: &Cabecera, regs: &[Registro]) -> bool {
    for r in regs {
        let esperado = match r.tipo.as_str() {
            "lump" => 4usize,
            "shell" => 6,
            "point" => 1,
            _ => continue,
        };
        let mut i = 1;
        if cab.version >= 700 && matches!(r.valores.get(1), Some(Valor::Ent(_))) {
            i = 2;
        }
        let n = r
            .valores
            .iter()
            .skip(i)
            .take_while(|v| matches!(v, Valor::Ptr(_)))
            .count();
        // El punto tiene su posicion detras: con el extra hay 1 puntero.
        return n == esperado;
    }
    cab.version >= 21200
}

/// Donde empieza cada subtipo `{ ... }` del fichero, en orden, para
/// resolver `{ ref n }`.
fn indice_subtipos(regs: &[Registro]) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    for (i, reg) in regs.iter().enumerate() {
        for (j, v) in reg.valores.iter().enumerate() {
            // `{ ref n }` usa uno ya definido: no cuenta.
            if *v == Valor::Abre && reg.valores.get(j + 1).and_then(Valor::id) != Some("ref") {
                r.push((i, j));
                if r.len() > 1_000_000 {
                    return r;
                }
            }
        }
    }
    r
}

struct Lector<'a> {
    regs: &'a [Registro],
    cab: &'a Cabecera,
    extra: bool,
    subtipos: Vec<(usize, usize)>,
}

impl<'a> Lector<'a> {
    fn reg(&self, i: usize) -> Option<&'a Registro> {
        self.regs.get(i)
    }
    fn cursor(&self, i: usize) -> Cursor<'a> {
        match self.regs.get(i) {
            Some(r) => Cursor::nuevo(r, self.cab, self.extra),
            None => Cursor { v: &[], i: 0 },
        }
    }
    /// El siguiente y hasta `n` punteros hijos de un registro de topologia.
    fn topo(&self, i: usize, n: usize) -> Topo {
        let mut c = self.cursor(i);
        let mut t = Topo {
            sig: c.ptr(),
            ..Default::default()
        };
        for h in t.hijos.iter_mut().take(n) {
            *h = c.ptr();
        }
        t
    }
    /// Una lista enlazada por «siguiente» de registros del `tipo`.
    fn cadena(&self, ini: Option<usize>, tipo: &str, r: &mut Vec<usize>, presupuesto: &mut usize) {
        let mut x = ini;
        while let Some(i) = x {
            if *presupuesto == 0 || r.contains(&i) {
                return;
            }
            *presupuesto -= 1;
            match self.reg(i) {
                Some(reg) if reg.tipo == tipo => r.push(i),
                _ => return,
            }
            x = self.topo(i, 0).sig;
        }
    }

    /// Las caras de un shell (y de sus subshells).
    fn caras_de_shell(&self, s: usize, caras: &mut Vec<usize>, presupuesto: &mut usize, prof: u8) {
        if prof > 16 {
            return;
        }
        // shell: sig, subshell, cara, alambre, lump. subshell: padre, sig,
        // hijo, cara, alambre.
        let es_sub = self.reg(s).is_some_and(|r| r.tipo == "subshell");
        let mut c = self.cursor(s);
        let (sub, cara) = if es_sub {
            c.ptr();
            c.ptr();
            (c.ptr(), c.ptr())
        } else {
            c.ptr();
            (c.ptr(), c.ptr())
        };
        let mut x = cara;
        while let Some(f) = x {
            if *presupuesto == 0 || caras.contains(&f) {
                break;
            }
            *presupuesto -= 1;
            if self.reg(f).map_or(true, |r| r.tipo != "face") {
                break;
            }
            caras.push(f);
            x = self.topo(f, 0).sig;
        }
        let mut subs = Vec::new();
        let mut y = sub;
        while let Some(ss) = y {
            if *presupuesto == 0 || subs.contains(&ss) {
                break;
            }
            *presupuesto -= 1;
            subs.push(ss);
            let mut c = self.cursor(ss);
            c.ptr();
            y = c.ptr();
        }
        for ss in subs {
            self.caras_de_shell(ss, caras, presupuesto, prof + 1);
        }
    }

    fn cara(
        &self,
        f: usize,
        m: &mut Modelo,
        aristas: &mut HashMap<usize, usize>,
        presupuesto: &mut usize,
    ) -> Option<Cara> {
        // face: sig, lazo, shell, subshell, superficie, sentido, [doble].
        let mut c = self.cursor(f);
        c.ptr();
        let lazo = c.ptr();
        c.ptr();
        c.ptr();
        let sup = c.ptr();
        let invertida = !c.logico().unwrap_or(true);
        let doble = !c.logico().unwrap_or(true);
        let superficie = match sup {
            Some(s) => self.superficie(s),
            None => Superficie::Desconocida("sin superficie".into()),
        };
        if let Superficie::Desconocida(n) = &superficie {
            m.sin_soporte.push(n.clone());
        }
        let mut lazos = Vec::new();
        let mut ids = Vec::new();
        self.cadena(lazo, "loop", &mut ids, presupuesto);
        for lz in ids {
            // loop: sig, coarista, cara.
            let mut cl = self.cursor(lz);
            cl.ptr();
            let primera = cl.ptr();
            let mut v = Vec::new();
            let mut x = primera;
            let mut vistos = Vec::new();
            while let Some(ce) = x {
                if *presupuesto == 0 || vistos.contains(&ce) {
                    break;
                }
                *presupuesto -= 1;
                vistos.push(ce);
                if self.reg(ce).map_or(true, |r| r.tipo != "coedge") {
                    break;
                }
                // coedge: sig, prev, pareja, arista, sentido, lazo, pcurva.
                let mut cc = self.cursor(ce);
                let sig = cc.ptr();
                cc.ptr();
                cc.ptr();
                let ar = cc.ptr();
                let inv = !cc.logico().unwrap_or(true);
                if let Some(a) = ar {
                    let k = match aristas.get(&a) {
                        Some(k) => *k,
                        None => match self.arista(a) {
                            Some(x) => {
                                m.aristas.push(x);
                                aristas.insert(a, m.aristas.len() - 1);
                                m.aristas.len() - 1
                            }
                            None => {
                                x = sig;
                                continue;
                            }
                        },
                    };
                    v.push(Coarista {
                        arista: k,
                        invertida: inv,
                    });
                }
                x = sig;
            }
            if !v.is_empty() {
                lazos.push(v);
            }
        }
        Some(Cara {
            superficie,
            invertida,
            doble,
            lazos,
        })
    }

    fn punto_de_vertice(&self, v: usize) -> Option<P3> {
        // vertex: arista, [n], punto: el ultimo puntero.
        let r = self.reg(v)?;
        let p = r.valores.iter().rev().find_map(|x| match x {
            Valor::Ptr(p) => usize::try_from(*p).ok(),
            _ => None,
        })?;
        let mut c = self.cursor(p);
        c.tres()
    }

    fn arista(&self, a: usize) -> Option<Arista> {
        // edge: v0, [t0], v1, [t1], coarista, curva, sentido.
        let mut c = self.cursor(a);
        let v0 = c.ptr()?;
        let t0 = match c.mirar() {
            Some(x) if x.num().is_some() => c.num(),
            _ => None,
        };
        let v1 = c.ptr()?;
        let t1 = match c.mirar() {
            Some(x) if x.num().is_some() => c.num(),
            _ => None,
        };
        c.ptr();
        let curva = c.ptr();
        let invertida = !c.logico().unwrap_or(true);
        let inicio = self.punto_de_vertice(v0)?;
        let fin = self.punto_de_vertice(v1)?;
        Some(Arista {
            inicio,
            fin,
            t: t0.zip(t1),
            curva: curva.map_or(Curva::Desconocida, |k| self.curva(k)),
            invertida,
        })
    }

    fn curva(&self, k: usize) -> Curva {
        let Some(r) = self.reg(k) else {
            return Curva::Desconocida;
        };
        let mut c = self.cursor(k);
        (|| -> Option<Curva> {
            Some(match r.tipo.as_str() {
                "straight-curve" => Curva::Recta {
                    origen: c.tres()?,
                    dir: c.tres()?,
                },
                "ellipse-curve" => Curva::Elipse {
                    centro: c.tres()?,
                    eje: unitario(c.tres()?)?,
                    mayor: c.tres()?,
                    razon: c.num()?,
                },
                "intcurve-curve" => {
                    let invertida = !c.logico().unwrap_or(true);
                    let (ri, vi) = self.subtipo_en(&r.valores, c.i)?;
                    match curva_bs(ri, vi) {
                        Some(mut b) => {
                            b.invertida = invertida;
                            Curva::Spline(Box::new(b))
                        }
                        None => self.sobre_superficie(ri, vi, invertida)?,
                    }
                }
                _ => return None,
            })
        })()
        .unwrap_or(Curva::Desconocida)
    }

    /// Un `int_cur` sin B-spline 3D: su superficie (la primera de nivel uno)
    /// y la curva 2D que va tras ella.
    fn sobre_superficie(&self, v: &'a [Valor], j: usize, invertida: bool) -> Option<Curva> {
        let ix = nivel_uno(v, j);
        for &i in &ix {
            let Some(t) = v.get(i).and_then(Valor::id) else {
                continue;
            };
            let t = t.trim_end_matches("-surface");
            if !matches!(t, "plane" | "cone" | "sphere" | "torus" | "spline") {
                continue;
            }
            let mut c = Cursor { v, i: i + 1 };
            let Some(sup) = self.superficie_en(t, &mut c, 1) else {
                continue;
            };
            let k = ix.iter().position(|&x| x >= c.i)?;
            let (pc, _) = curva_bs_en(v, &ix, k, 2)?;
            // `off_surf_int_cur`: la curva va en el desfase de la superficie;
            // la distancia sigue a los cuatro limites del final.
            let sup = if v.get(j + 1).and_then(Valor::id) == Some("off_surf_int_cur") {
                let ult = ix
                    .iter()
                    .rposition(|&x| v.get(x).and_then(Valor::id) == Some("intcurve"))?;
                let mut c = Cursor {
                    v,
                    i: *ix.get(ult + 1)?,
                };
                // Tras el intcurve anidado (fuera de nivel uno) siguen los
                // limites; se buscan en el registro desde su `}`.
                c.i = fin_subtipo(v, c.i.max(*ix.get(ult)? + 2));
                for _ in 0..4 {
                    match c.sig()? {
                        Valor::Id(s) if s == "F" => {
                            c.num();
                        }
                        Valor::Logico(false) => {
                            c.num();
                        }
                        _ => {}
                    }
                }
                let distancia = c.num()?;
                Superficie::Desfase {
                    base: Box::new(sup),
                    distancia,
                    invertida: false,
                }
            } else {
                sup
            };
            return Some(Curva::SobreSuperficie {
                superficie: Box::new(sup),
                pcurva: Box::new(pc),
                invertida,
            });
        }
        None
    }

    /// Resuelve `{ ref n }`: el registro y la posicion de la `{` del
    /// subtipo que empieza en `j` (o al que se refiere).
    fn subtipo_en(&self, v: &'a [Valor], j: usize) -> Option<(&'a [Valor], usize)> {
        let mut v = v;
        let mut j = j;
        for _ in 0..8 {
            if v.get(j) != Some(&Valor::Abre) {
                return None;
            }
            if v.get(j + 1).and_then(Valor::id) == Some("ref") {
                let n = v.get(j + 2)?.num()? as usize;
                let &(ri, rj) = self.subtipos.get(n)?;
                v = &self.reg(ri)?.valores;
                j = rj;
                continue;
            }
            return Some((v, j));
        }
        None
    }

    fn superficie(&self, s: usize) -> Superficie {
        let Some(r) = self.reg(s) else {
            return Superficie::Desconocida("?".into());
        };
        let mut c = self.cursor(s);
        let tipo = r.tipo.trim_end_matches("-surface").to_string();
        self.superficie_en(&tipo, &mut c, 0)
            .unwrap_or_else(|| Superficie::Desconocida(r.tipo.clone()))
    }

    /// Una superficie desde el cursor: la de un registro o una anidada en un
    /// subtipo (la base de un desfase). `tipo` va sin «-surface».
    fn superficie_en(&self, tipo: &str, c: &mut Cursor<'a>, prof: u8) -> Option<Superficie> {
        if prof > 8 {
            return None;
        }
        Some(match tipo {
            "plane" => {
                let origen = c.tres()?;
                let normal = unitario(c.tres()?)?;
                let eje_u = match c.mirar() {
                    Some(Valor::Tres(_)) | Some(Valor::Ent(_)) | Some(Valor::Real(_)) => {
                        unitario(c.tres()?)
                    }
                    _ => None,
                }
                .unwrap_or_else(|| perpendicular(normal));
                Superficie::Plano {
                    origen,
                    normal,
                    eje_u,
                }
            }
            "cone" => {
                let centro = c.tres()?;
                let eje = unitario(c.tres()?)?;
                let mayor = c.tres()?;
                let razon = c.num()?;
                // El intervalo de la elipse: «I I» o «F a F b».
                intervalo(c);
                let seno = c.num()?;
                let coseno = c.num()?;
                Superficie::Cono {
                    centro,
                    eje,
                    mayor,
                    razon,
                    seno,
                    coseno,
                }
            }
            "sphere" => {
                let centro = c.tres()?;
                let radio = c.num()?;
                let (eje_u, polo) = match c.mirar() {
                    Some(x) if !matches!(x, Valor::Id(_) | Valor::Logico(_)) => {
                        (unitario(c.tres()?)?, unitario(c.tres()?)?)
                    }
                    _ => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
                };
                Superficie::Esfera {
                    centro,
                    radio,
                    eje_u,
                    polo,
                }
            }
            "torus" => {
                let centro = c.tres()?;
                let eje = unitario(c.tres()?)?;
                let mayor = c.num()?;
                let menor = c.num()?;
                let eje_u = match c.mirar() {
                    Some(x) if !matches!(x, Valor::Id(_) | Valor::Logico(_)) => unitario(c.tres()?),
                    _ => None,
                }
                .unwrap_or_else(|| perpendicular(eje));
                Superficie::Toro {
                    centro,
                    eje,
                    mayor,
                    menor,
                    eje_u,
                }
            }
            "spline" => {
                let invertida = !c.logico().unwrap_or(true);
                let (vi, j) = self.subtipo_en(c.v, c.i)?;
                // Se sigue tras su `}`.
                c.i = fin_subtipo(c.v, c.i);
                let mut sup = self.spline(vi, j, prof)?;
                match &mut sup {
                    Superficie::Spline(b) => b.invertida ^= invertida,
                    Superficie::Desfase { invertida: x, .. } => *x ^= invertida,
                    _ => {}
                }
                sup
            }
            _ => return None,
        })
    }

    /// Un subtipo de `spl_sur`: la aproximacion B-spline que guarda ACIS o,
    /// si no la trae, la construccion de algunos procedurales (extrusion de
    /// una curva, desfase de otra superficie).
    fn spline(&self, v: &'a [Valor], j: usize, prof: u8) -> Option<Superficie> {
        if let Some(b) = superficie_bs(v, j) {
            return Some(Superficie::Spline(Box::new(b)));
        }
        let nombre = v.get(j + 1).and_then(Valor::id).unwrap_or("?");
        let ix = nivel_uno(v, j);
        let r = match nombre {
            // Extrusion: una curva y una direccion, S(u, v) = C(u) + v·D.
            "cyl_spl_sur" => (|| {
                let k = ix
                    .iter()
                    .position(|&i| v.get(i).and_then(Valor::id) == Some("intcurve"))?;
                let mut c = Cursor {
                    v,
                    i: *ix.get(k)? + 1,
                };
                c.logico();
                let (vc, jc) = self.subtipo_en(v, c.i)?;
                let curva = curva_bs(vc, jc)?;
                c.i = fin_subtipo(v, c.i);
                intervalo(&mut c);
                let dir = c.tres()?;
                c.tres()?;
                // Hasta los intervalos de u y v: «F a F b F c F d».
                while matches!(c.mirar(), Some(Valor::Enum(_)) | Some(Valor::Ent(_))) {
                    c.i += 1;
                }
                let mut r = [0.0f64; 4];
                for x in r.iter_mut() {
                    c.sig();
                    *x = c.num().unwrap_or(0.0);
                }
                let (v0, v1) = if r[3] > r[2] {
                    (r[2], r[3])
                } else {
                    (-1.0, 1.0)
                };
                Some(extrusion(&curva, dir, v0, v1))
            })(),
            // Desfase: la superficie base y la distancia.
            "off_spl_sur" => (|| {
                // Tras el nombre (y la version, en 2xx): el tipo de la base.
                let k = ix
                    .iter()
                    .skip(1)
                    .find(|&&i| matches!(v.get(i), Some(Valor::Id(_))))?;
                let mut c = Cursor { v, i: *k };
                let tipo = c.sig()?.id()?.trim_end_matches("-surface");
                let base = self.superficie_en(tipo, &mut c, prof + 1)?;
                // Cuatro limites («F a» o «I») y la distancia.
                for _ in 0..4 {
                    match c.sig()? {
                        Valor::Id(s) if s == "F" => {
                            c.num();
                        }
                        Valor::Logico(false) => {
                            c.num();
                        }
                        _ => {}
                    }
                }
                let distancia = c.num()?;
                Some(Superficie::Desfase {
                    base: Box::new(base),
                    distancia,
                    invertida: false,
                })
            })(),
            _ => None,
        };
        Some(r.unwrap_or_else(|| Superficie::Desconocida(format!("spline {nombre}"))))
    }

    /// `transform`: tres filas (las imagenes de x, y, z), la traslacion y la
    /// escala.
    fn transformacion(&self, t: usize) -> Option<Matriz> {
        let r = self.reg(t)?;
        if r.tipo != "transform" {
            return None;
        }
        let c = self.cursor(t);
        let mut n: Vec<f64> = Vec::with_capacity(13);
        for v in c.v.iter().skip(c.i) {
            match v {
                Valor::Tres(x) => n.extend_from_slice(x),
                v => match v.num() {
                    Some(x) => n.push(x),
                    None => break,
                },
            }
            if n.len() >= 13 {
                break;
            }
        }
        if n.len() < 12 {
            return None;
        }
        let e = n.get(12).copied().filter(|x| *x != 0.0).unwrap_or(1.0);
        let g = |i: usize| n.get(i).copied().unwrap_or(0.0);
        let m = Matriz([
            [g(0) * e, g(3) * e, g(6) * e, g(9)],
            [g(1) * e, g(4) * e, g(7) * e, g(10)],
            [g(2) * e, g(5) * e, g(8) * e, g(11)],
        ]);
        m.0.iter()
            .flatten()
            .all(|x| x.is_finite())
            .then_some(m)
            .filter(|m| !m.es_identidad())
    }
}

/// La posicion tras la `}` que cierra el subtipo que abre en `j`.
fn fin_subtipo(v: &[Valor], j: usize) -> usize {
    let mut prof = 0i32;
    for (k, x) in v.iter().enumerate().skip(j) {
        match x {
            Valor::Abre => prof += 1,
            Valor::Cierra => {
                prof -= 1;
                if prof <= 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    v.len()
}

/// La superficie de extrusion exacta de una curva B-spline (grado 1 en v).
fn extrusion(c: &CurvaBs, d: P3, v0: f64, v1: f64) -> Superficie {
    let nu = c.polos.len();
    let mut polos = Vec::with_capacity(nu * 2);
    let mut pesos = Vec::new();
    for v in [v0, v1] {
        for (i, p) in c.polos.iter().enumerate() {
            polos.push([p[0] + v * d[0], p[1] + v * d[1], p[2] + v * d[2]]);
            if let Some(w) = c.pesos.get(i) {
                pesos.push(*w);
            }
        }
    }
    Superficie::Spline(Box::new(SuperficieBs {
        u: c.b.clone(),
        v: BSpline {
            grado: 1,
            nudos: vec![v0, v0, v1, v1],
        },
        nu,
        nv: 2,
        polos,
        pesos,
        invertida: false,
        cerrada: [false, false],
    }))
}

/// Un intervalo de curva o superficie: `I` (infinito) o `F valor`, dos veces.
fn intervalo(c: &mut Cursor) {
    for _ in 0..2 {
        match c.sig() {
            Some(Valor::Id(s)) if s == "F" => {
                c.num();
            }
            Some(Valor::Logico(false)) => {
                c.num();
            }
            _ => {}
        }
    }
}

/// Un vector perpendicular cualquiera.
pub fn perpendicular(n: P3) -> P3 {
    let a = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let d = a[0] * n[0] + a[1] * n[1] + a[2] * n[2];
    unitario([a[0] - d * n[0], a[1] - d * n[1], a[2] - d * n[2]]).unwrap_or([1.0, 0.0, 0.0])
}

/// La parte de un subtipo al primer nivel (`{` en `j`): los valores hasta
/// su `}` sin los subtipos anidados, con su posicion original.
fn nivel_uno(v: &[Valor], j: usize) -> Vec<usize> {
    let mut r = Vec::new();
    let mut prof = 0i32;
    for (k, x) in v.iter().enumerate().skip(j) {
        match x {
            Valor::Abre => prof += 1,
            Valor::Cierra => {
                prof -= 1;
                if prof <= 0 {
                    break;
                }
            }
            _ if prof == 1 => r.push(k),
            _ => {}
        }
    }
    r
}

/// Nudos de ACIS (valor y multiplicidad, sin el nudo extra de cada punta)
/// a un vector completo.
fn nudos(v: &[Valor], ix: &[usize], p: &mut usize, n: usize, grado: usize) -> Option<Vec<f64>> {
    let mut r = Vec::new();
    for _ in 0..n {
        let k = v.get(*ix.get(*p)?)?.num()?;
        let m = v.get(*ix.get(*p + 1)?)?.num()?;
        *p += 2;
        if !(k.is_finite() && (1.0..=64.0).contains(&m)) {
            return None;
        }
        for _ in 0..m as usize {
            r.push(k);
        }
        if r.len() > 1_000_000 {
            return None;
        }
    }
    let primero = *r.first()?;
    let ultimo = *r.last()?;
    r.insert(0, primero);
    r.push(ultimo);
    if r.windows(2).any(|w| w.get(1) < w.first()) || grado == 0 && r.len() < 2 {
        return None;
    }
    Some(r)
}

/// Lee `n` polos (con peso si es racional) de los numeros de nivel uno.
fn polos(
    v: &[Valor],
    ix: &[usize],
    p: &mut usize,
    n: usize,
    racional: bool,
    dim: usize,
) -> Option<(Vec<P3>, Vec<f64>)> {
    let mut pts = Vec::with_capacity(n.min(1_000_000));
    let mut pesos = Vec::new();
    let nums = |p: &mut usize| -> Option<f64> {
        let x = v.get(*ix.get(*p)?)?;
        *p += 1;
        x.num().filter(|x| x.is_finite())
    };
    for _ in 0..n {
        // En SAB los polos pueden venir como una etiqueta de tres reales.
        let pt = match v.get(*ix.get(*p)?)? {
            Valor::Tres(t) if dim == 3 => {
                *p += 1;
                *t
            }
            _ if dim == 2 => [nums(p)?, nums(p)?, 0.0],
            _ => [nums(p)?, nums(p)?, nums(p)?],
        };
        pts.push(pt);
        if racional {
            let w = nums(p)?;
            if !(w > 0.0) {
                return None;
            }
            pesos.push(w);
        }
    }
    Some((pts, pesos))
}

fn es_bs(v: Option<&Valor>) -> Option<bool> {
    match v?.id()? {
        "nubs" => Some(false),
        "nurbs" => Some(true),
        _ => None,
    }
}

/// La curva B-spline 3D de un `intcurve`: la primera `nubs`/`nurbs` de
/// nivel uno cuyos polos son de tres coordenadas.
fn curva_bs(v: &[Valor], j: usize) -> Option<CurvaBs> {
    curva_bs_en(v, &nivel_uno(v, j), 0, 3).map(|x| x.0)
}

/// La primera B-spline de `dim` coordenadas (2: curva de parametros) desde
/// la posicion `desde` de `ix`, y donde acaba.
fn curva_bs_en(v: &[Valor], ix: &[usize], desde: usize, dim: usize) -> Option<(CurvaBs, usize)> {
    for (k, &i) in ix.iter().enumerate().skip(desde) {
        let Some(racional) = es_bs(v.get(i)) else {
            continue;
        };
        // El cierre es una palabra o un enumerado en SAB; algunos SAT lo
        // escriben como numero: se prueba sin saltar nada y saltando uno.
        let r = [0usize, 1].iter().find_map(|&salto| {
            (|| -> Option<(CurvaBs, usize)> {
                let mut p = k + 1;
                let grado = v.get(*ix.get(p)?)?.num()?;
                if !(1.0..=32.0).contains(&grado) {
                    return None;
                }
                let grado = grado as usize;
                p += 1;
                // Cierre (palabra o enumerado) hasta la cuenta de nudos.
                while v.get(*ix.get(p)?)?.num().is_none() {
                    p += 1;
                }
                p += salto;
                let nk = v.get(*ix.get(p)?)?.num()?;
                if !(2.0..=1e6).contains(&nk) {
                    return None;
                }
                p += 1;
                let nudos = nudos(v, ix, &mut p, nk as usize, grado)?;
                let n = nudos.len().checked_sub(grado + 1)?;
                let (polos, pesos) = polos(v, ix, &mut p, n, racional, dim)?;
                Some((
                    CurvaBs {
                        b: BSpline { grado, nudos },
                        polos,
                        pesos,
                        invertida: false,
                    },
                    p,
                ))
            })()
        });
        if r.is_some() {
            return r;
        }
    }
    None
}

/// La superficie B-spline de un `spline-surface`: la ultima de nivel uno
/// con dos grados (la aproximacion va tras los datos del subtipo).
fn superficie_bs(v: &[Valor], j: usize) -> Option<SuperficieBs> {
    let ix = nivel_uno(v, j);
    let mut mejor = None;
    for (k, &i) in ix.iter().enumerate() {
        let Some(racional) = es_bs(v.get(i)) else {
            continue;
        };
        // Cierres y singularidades como numeros en algunos SAT: se prueba
        // sin saltar, saltando los cuatro y saltando dos.
        let r = [0usize, 4, 2].iter().find_map(|&salto| {
            (|| -> Option<SuperficieBs> {
                let mut p = k + 1;
                let gu = v.get(*ix.get(p)?)?.num()?;
                let gv = v.get(*ix.get(p + 1)?)?.num()?;
                if !(1.0..=32.0).contains(&gu) || !(1.0..=32.0).contains(&gv) {
                    return None;
                }
                p += 2;
                // Racionalidad (en 2xx) y cierres: «open», «closed», «periodic»
                // (o 0, 1, 2 en SAB), u y luego v.
                let mut cierres = Vec::new();
                while v.get(*ix.get(p)?)?.num().is_none() {
                    match v.get(*ix.get(p)?)? {
                        Valor::Enum(e) => cierres.push(*e != 0),
                        Valor::Id(x) if matches!(x.as_str(), "open" | "closed" | "periodic") => {
                            cierres.push(x != "open")
                        }
                        _ => {}
                    }
                    p += 1;
                }
                for q in 0..salto.min(2) {
                    cierres.push(v.get(*ix.get(p + q)?)?.num()? != 0.0);
                }
                p += salto;
                let cerrada = [
                    cierres.first().copied().unwrap_or(false),
                    cierres.get(1).copied().unwrap_or(false),
                ];
                let nku = v.get(*ix.get(p)?)?.num()?;
                let nkv = v.get(*ix.get(p + 1)?)?.num()?;
                if !(2.0..=1e5).contains(&nku) || !(2.0..=1e5).contains(&nkv) {
                    return None;
                }
                p += 2;
                let (gu, gv) = (gu as usize, gv as usize);
                let nu_ = nudos(v, &ix, &mut p, nku as usize, gu)?;
                let nv_ = nudos(v, &ix, &mut p, nkv as usize, gv)?;
                let nu = nu_.len().checked_sub(gu + 1)?;
                let nv = nv_.len().checked_sub(gv + 1)?;
                if nu.checked_mul(nv)? > 4_000_000 {
                    return None;
                }
                let (polos, pesos) = polos(v, &ix, &mut p, nu * nv, racional, 3)?;
                Some(SuperficieBs {
                    u: BSpline {
                        grado: gu,
                        nudos: nu_,
                    },
                    v: BSpline {
                        grado: gv,
                        nudos: nv_,
                    },
                    nu,
                    nv,
                    polos,
                    pesos,
                    invertida: false,
                    cerrada,
                })
            })()
        });
        if r.is_some() {
            mejor = r;
        }
    }
    mejor
}
