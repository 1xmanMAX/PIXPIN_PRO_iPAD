//! Vectores y matrices afines (f64).

pub type V3 = [f64; 3];
pub type V2 = [f64; 2];

pub use geometria_comun::redondear;

#[inline]
pub fn suma(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn resta(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn por(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
#[inline]
pub fn punto(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cruz(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub fn largo(a: V3) -> f64 {
    punto(a, a).sqrt()
}
/// Unitario, o `None` si es casi nulo o no finito.
#[inline]
pub fn unitario(a: V3) -> Option<V3> {
    let l = largo(a);
    (l > 1e-12 && l.is_finite()).then(|| por(a, 1.0 / l))
}
#[inline]
pub fn finito(a: V3) -> bool {
    a[0].is_finite() && a[1].is_finite() && a[2].is_finite()
}

/// Una matriz afin 4x4: `m[fila][columna]`, con la traslacion en la columna 3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct M4 {
    pub m: [[f64; 4]; 4],
}

impl Default for M4 {
    fn default() -> Self {
        M4::IDENTIDAD
    }
}

impl M4 {
    pub const IDENTIDAD: M4 = M4 {
        m: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    /// De tres ejes (columnas) y un origen.
    pub fn de_ejes(x: V3, y: V3, z: V3, o: V3) -> M4 {
        M4 {
            m: [
                [x[0], y[0], z[0], o[0]],
                [x[1], y[1], z[1], o[1]],
                [x[2], y[2], z[2], o[2]],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn traslacion(t: V3) -> M4 {
        M4::de_ejes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], t)
    }

    pub fn escala(k: f64) -> M4 {
        M4::de_ejes([k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k], [0.0; 3])
    }

    pub fn por(&self, o: &M4) -> M4 {
        let mut r = [[0.0; 4]; 4];
        for (i, fila) in r.iter_mut().enumerate() {
            for (j, c) in fila.iter_mut().enumerate() {
                *c = (0..4).map(|k| self.m[i][k] * o.m[k][j]).sum();
            }
        }
        M4 { m: r }
    }

    #[inline]
    pub fn punto(&self, p: V3) -> V3 {
        let m = &self.m;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }

    #[inline]
    pub fn vector(&self, p: V3) -> V3 {
        let m = &self.m;
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
        ]
    }

    pub fn origen(&self) -> V3 {
        [self.m[0][3], self.m[1][3], self.m[2][3]]
    }

    pub fn determinante(&self) -> f64 {
        let m = &self.m;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    /// La inversa de una afin (`None` si es singular).
    pub fn inversa(&self) -> Option<M4> {
        let d = self.determinante();
        if d.abs() < 1e-300 || !d.is_finite() {
            return None;
        }
        let m = &self.m;
        let i = 1.0 / d;
        let a = [
            [
                (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * i,
                (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * i,
                (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * i,
            ],
            [
                (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * i,
                (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * i,
                (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * i,
            ],
            [
                (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * i,
                (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * i,
                (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * i,
            ],
        ];
        let t = self.origen();
        let mut r = M4::IDENTIDAD;
        for f in 0..3 {
            for c in 0..3 {
                r.m[f][c] = a[f][c];
            }
            r.m[f][3] = -(a[f][0] * t[0] + a[f][1] * t[1] + a[f][2] * t[2]);
        }
        Some(r)
    }

    pub fn finita(&self) -> bool {
        self.m.iter().flatten().all(|x| x.is_finite())
    }

    /// En columnas (`[x0,x1,x2,0, y0,…, t0,t1,t2,1]`), como la piden OpenGL,
    /// Metal y la mayoria de los visores.
    pub fn columnas(&self) -> [f64; 16] {
        let mut r = [0.0; 16];
        for c in 0..4 {
            for f in 0..4 {
                r[c * 4 + f] = self.m[f][c];
            }
        }
        r
    }
}

/// Una base ortonormal a partir de un eje Z y una X aproximada (la regla de
/// `IfcAxis2Placement3D`: X se proyecta sobre el plano normal a Z).
pub fn base(z: Option<V3>, x: Option<V3>) -> (V3, V3, V3) {
    let z = z.and_then(unitario).unwrap_or([0.0, 0.0, 1.0]);
    // Sin RefDirection: X = (1,0,0) (si es paralela a Z, abajo se elige otra).
    let x0 = x.and_then(unitario).unwrap_or([1.0, 0.0, 0.0]);
    let mut x = resta(x0, por(z, punto(x0, z)));
    if largo(x) < 1e-9 {
        // X paralela a Z: se elige otra.
        let otra = if z[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        x = resta(otra, por(z, punto(otra, z)));
    }
    let x = unitario(x).unwrap_or([1.0, 0.0, 0.0]);
    let y = cruz(z, x);
    (x, y, z)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn inversa_y_producto() {
        let (x, y, z) = base(Some([0.0, 1.0, 1.0]), Some([1.0, 0.0, 0.0]));
        let m = M4::de_ejes(por(x, 2.0), y, z, [3.0, -4.0, 5.0]);
        let i = m.inversa().unwrap();
        let p = [1.5, 2.5, -3.5];
        let q = i.punto(m.punto(p));
        assert!(largo(resta(p, q)) < 1e-12);
        assert!((largo(y) - 1.0).abs() < 1e-12 && punto(x, z).abs() < 1e-12);
        assert_eq!(M4::IDENTIDAD.por(&m), m);
        assert!(M4::escala(0.0).inversa().is_none());
    }
}
