//! Geometria de apoyo: cajas, matrices afines y el sistema de la entidad
//! (OCS) con el «eje arbitrario» que describe la DXF Reference.

// Aritmetica de matrices de tamano fijo: los indices son constantes de los
// bucles y no pueden salirse.
#![allow(clippy::indexing_slicing)]

use crate::modelo::{P2, P3};

#[cfg(feature = "serde")]
use serde::Serialize;

/// Una caja alineada con los ejes (en 2D: lo que se ve desde arriba).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Caja {
    pub min: P2,
    pub max: P2,
}

impl Caja {
    /// Una caja vacia (que crece con [`Caja::sumar`]).
    pub const VACIA: Caja = Caja {
        min: [f64::INFINITY, f64::INFINITY],
        max: [f64::NEG_INFINITY, f64::NEG_INFINITY],
    };

    /// La caja de un punto.
    pub fn de_punto(p: P2) -> Caja {
        Caja { min: p, max: p }
    }

    /// Si no tiene nada (o tiene NaN).
    pub fn vacia(&self) -> bool {
        !(self.min[0] <= self.max[0] && self.min[1] <= self.max[1])
    }

    /// Agrega un punto (los no finitos no cuentan).
    pub fn sumar(&mut self, p: P2) {
        if !(p[0].is_finite() && p[1].is_finite()) {
            return;
        }
        self.min[0] = self.min[0].min(p[0]);
        self.min[1] = self.min[1].min(p[1]);
        self.max[0] = self.max[0].max(p[0]);
        self.max[1] = self.max[1].max(p[1]);
    }

    /// Agrega otra caja.
    pub fn unir(&mut self, o: &Caja) {
        if !o.vacia() {
            self.sumar(o.min);
            self.sumar(o.max);
        }
    }

    /// La caja agrandada `d` por cada lado.
    pub fn agrandada(&self, d: f64) -> Caja {
        Caja {
            min: [self.min[0] - d, self.min[1] - d],
            max: [self.max[0] + d, self.max[1] + d],
        }
    }

    pub fn ancho(&self) -> f64 {
        self.max[0] - self.min[0]
    }
    pub fn alto(&self) -> f64 {
        self.max[1] - self.min[1]
    }
    /// La diagonal.
    pub fn diagonal(&self) -> f64 {
        if self.vacia() {
            0.0
        } else {
            self.ancho().hypot(self.alto())
        }
    }

    /// Si se tocan.
    pub fn toca(&self, o: &Caja) -> bool {
        !(self.vacia() || o.vacia())
            && self.min[0] <= o.max[0]
            && o.min[0] <= self.max[0]
            && self.min[1] <= o.max[1]
            && o.min[1] <= self.max[1]
    }

    /// `Some(caja)` si no esta vacia.
    pub fn si_tiene(self) -> Option<Caja> {
        if self.vacia() {
            None
        } else {
            Some(self)
        }
    }
}

/// Una matriz afin 3D (3 filas x 4 columnas, la ultima es la traslacion).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matriz(pub [[f64; 4]; 3]);

impl Matriz {
    pub const IDENTIDAD: Matriz = Matriz([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]]);

    pub fn traslacion(p: P3) -> Matriz {
        let mut m = Matriz::IDENTIDAD;
        m.0[0][3] = p[0];
        m.0[1][3] = p[1];
        m.0[2][3] = p[2];
        m
    }

    pub fn giro_z(a: f64) -> Matriz {
        let (s, c) = a.sin_cos();
        Matriz([[c, -s, 0., 0.], [s, c, 0., 0.], [0., 0., 1., 0.]])
    }

    pub fn escala(e: P3) -> Matriz {
        Matriz([[e[0], 0., 0., 0.], [0., e[1], 0., 0.], [0., 0., e[2], 0.]])
    }

    /// `self · o` (primero se aplica `o`).
    pub fn por(&self, o: &Matriz) -> Matriz {
        let mut r = [[0.0; 4]; 3];
        for (i, fila) in r.iter_mut().enumerate() {
            for (j, v) in fila.iter_mut().enumerate() {
                let mut s = if j == 3 { self.0[i][3] } else { 0.0 };
                for k in 0..3 {
                    s += self.0[i][k] * o.0[k][j];
                }
                *v = s;
            }
        }
        Matriz(r)
    }

    /// Transforma un punto.
    pub fn punto(&self, p: P3) -> P3 {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }

    /// Transforma un punto y se queda con x, y.
    pub fn punto2(&self, p: P3) -> P2 {
        let m = &self.0;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        ]
    }

    /// Transforma un vector (sin la traslacion).
    pub fn vector(&self, v: P3) -> P3 {
        let m = &self.0;
        [
            m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
            m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
            m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
        ]
    }

    /// Cuanto agranda en el plano XY (media geometrica de los ejes).
    pub fn escala_media(&self) -> f64 {
        let m = &self.0;
        let a = m[0][0].hypot(m[1][0]);
        let b = m[0][1].hypot(m[1][1]);
        (a * b).sqrt().max(1e-300)
    }

    /// Si es la identidad en x, y (sin giro, escala ni traslacion).
    pub fn es_identidad(&self) -> bool {
        *self == Matriz::IDENTIDAD
    }

    /// La caja de una caja transformada (sus cuatro esquinas).
    pub fn caja(&self, c: &Caja) -> Caja {
        let mut r = Caja::VACIA;
        if c.vacia() {
            return r;
        }
        for x in [c.min[0], c.max[0]] {
            for y in [c.min[1], c.max[1]] {
                r.sumar(self.punto2([x, y, 0.0]));
            }
        }
        r
    }
}

fn normalizar(v: P3) -> Option<P3> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !l.is_finite() || l < 1e-12 {
        None
    } else {
        Some([v[0] / l, v[1] / l, v[2] / l])
    }
}

pub fn cruz(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// El paso del sistema de una entidad (OCS) al del mundo, a partir de su
/// normal (210): el «algoritmo del eje arbitrario» de la DXF Reference. Si la
/// normal es el eje Z (o no vale), es la identidad.
pub fn ocs(normal: P3) -> Matriz {
    let Some(n) = normalizar(normal) else {
        return Matriz::IDENTIDAD;
    };
    if n[0].abs() < 1e-12 && n[1].abs() < 1e-12 && n[2] > 0.0 {
        return Matriz::IDENTIDAD;
    }
    let limite = 1.0 / 64.0;
    let ax = if n[0].abs() < limite && n[1].abs() < limite {
        cruz([0.0, 1.0, 0.0], n)
    } else {
        cruz([0.0, 0.0, 1.0], n)
    };
    let ax = normalizar(ax).unwrap_or([1.0, 0.0, 0.0]);
    let ay = normalizar(cruz(n, ax)).unwrap_or([0.0, 1.0, 0.0]);
    Matriz([
        [ax[0], ay[0], n[0], 0.0],
        [ax[1], ay[1], n[1], 0.0],
        [ax[2], ay[2], n[2], 0.0],
    ])
}

/// Si una normal es (casi) el eje Z.
pub fn normal_z(n: P3) -> bool {
    n[0].abs() < 1e-12 && n[1].abs() < 1e-12 && n[2] > 0.0
}

/// Lo que se desvia la cuerda de un arco de radio `r` a la tolerancia
/// `tol`: cuantos tramos hacen falta para un barrido `ang`.
pub fn tramos_arco(r: f64, ang: f64, tol: f64, max: usize) -> usize {
    let ang = ang.abs();
    if !(r > 0.0) || !r.is_finite() || !ang.is_finite() {
        return 1;
    }
    let tol = tol.max(r * 1e-6);
    let paso = if tol >= r {
        std::f64::consts::FRAC_PI_2
    } else {
        2.0 * (1.0 - tol / r).acos()
    };
    let paso = paso.clamp(1e-4, std::f64::consts::FRAC_PI_2);
    ((ang / paso).ceil() as usize).clamp(1, max.max(1))
}
