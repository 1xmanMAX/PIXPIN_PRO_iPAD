//! Las mallas: lo que se construye (en f64, con una normal por vertice y
//! caras planas) y lo que se entrega (en f32).

use super::mat::{self, M4, V2, V3};
use super::triangular;

/// Una malla lista para pintar, en las coordenadas de su forma (las de su
/// colocacion o las de su `IfcRepresentationMap`). Triangulos con normales
/// por vertice (caras planas: cada cara lleva sus vertices).
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Malla {
    /// x, y, z por vertice.
    pub posiciones: Vec<f32>,
    /// x, y, z por vertice (unitarias).
    pub normales: Vec<f32>,
    /// Tres por triangulo, en sentido antihorario visto desde fuera.
    pub indices: Vec<u32>,
    /// El color de su estilo, si lo trae (si no, el del elemento).
    pub color: Option<[f32; 4]>,
}

impl Malla {
    pub fn triangulos(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn vertices(&self) -> usize {
        self.posiciones.len() / 3
    }
}

/// Lo que se va construyendo.
#[derive(Debug, Clone, Default)]
pub(crate) struct Constructor {
    pub p: Vec<V3>,
    pub n: Vec<V3>,
    pub t: Vec<[u32; 3]>,
}

impl Constructor {
    pub fn vacio(&self) -> bool {
        self.t.is_empty()
    }

    pub fn triangulos(&self) -> usize {
        self.t.len()
    }

    /// Un triangulo suelto con su normal.
    pub fn triangulo(&mut self, a: V3, b: V3, c: V3) {
        let Some(n) = mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(c, a))) else {
            return;
        };
        if !(mat::finito(a) && mat::finito(b) && mat::finito(c)) {
            return;
        }
        let k = self.p.len() as u32;
        self.p.extend_from_slice(&[a, b, c]);
        self.n.extend_from_slice(&[n, n, n]);
        self.t.push([k, k + 1, k + 2]);
    }

    /// Una cara plana con huecos en 3D. Se proyecta sobre el plano de su
    /// normal (Newell), se triangula y se orienta segun el contorno.
    pub fn cara(&mut self, contorno: &[V3], huecos: &[Vec<V3>]) {
        if contorno.len() < 3 {
            return;
        }
        if contorno.len() == 3 && huecos.is_empty() {
            self.triangulo(contorno[0], contorno[1], contorno[2]);
            return;
        }
        let Some(n) = normal_newell(contorno) else {
            return;
        };
        // Base del plano: u, v con u x v = n.
        let (u, v, _) = mat::base(Some(n), None);
        let proy = |q: &V3| -> V2 { [mat::punto(*q, u), mat::punto(*q, v)] };
        let mut p3: Vec<V3> = contorno.to_vec();
        let mut p2: Vec<V2> = contorno.iter().map(proy).collect();
        let ext: Vec<u32> = (0..contorno.len() as u32).collect();
        let mut hs = Vec::with_capacity(huecos.len());
        for h in huecos {
            let ini = p3.len() as u32;
            p3.extend_from_slice(h);
            p2.extend(h.iter().map(proy));
            hs.push((ini..ini + h.len() as u32).collect::<Vec<u32>>());
        }
        let tri = triangular::triangular_indices(&p2, &ext, &hs);
        // En el plano (u, v) antihorario equivale a la normal n.
        let mut usados: Vec<u32> = vec![u32::MAX; p3.len()];
        for t in tri {
            let mut out = [0u32; 3];
            for (o, &i) in out.iter_mut().zip(t.iter()) {
                let i = i as usize;
                if usados[i] == u32::MAX {
                    usados[i] = self.p.len() as u32;
                    self.p.push(p3[i]);
                    self.n.push(n);
                }
                *o = usados[i];
            }
            self.t.push(out);
        }
    }

    /// Junta otra malla a esta.
    pub fn agregar(&mut self, otro: &Constructor) {
        let k = self.p.len() as u32;
        self.p.extend_from_slice(&otro.p);
        self.n.extend_from_slice(&otro.n);
        self.t
            .extend(otro.t.iter().map(|t| [t[0] + k, t[1] + k, t[2] + k]));
    }

    /// Aplica una matriz (las normales con la inversa traspuesta; si la
    /// matriz invierte, se da vuelta el sentido de los triangulos).
    pub fn transformar(&mut self, m: &M4) {
        if *m == M4::IDENTIDAD {
            return;
        }
        for q in &mut self.p {
            *q = m.punto(*q);
        }
        let inv = m.inversa();
        for n in &mut self.n {
            let r = match &inv {
                Some(i) => {
                    // (M^-1)^T * n
                    let a = &i.m;
                    [
                        a[0][0] * n[0] + a[1][0] * n[1] + a[2][0] * n[2],
                        a[0][1] * n[0] + a[1][1] * n[1] + a[2][1] * n[2],
                        a[0][2] * n[0] + a[1][2] * n[1] + a[2][2] * n[2],
                    ]
                }
                None => m.vector(*n),
            };
            *n = mat::unitario(r).unwrap_or(*n);
        }
        if m.determinante() < 0.0 {
            for t in &mut self.t {
                t.swap(1, 2);
            }
        }
    }

    pub fn caja(&self) -> Option<[f64; 6]> {
        caja_de(self.p.iter().copied())
    }

    /// Da vuelta todas las caras.
    pub fn invertir(&mut self) {
        for t in &mut self.t {
            t.swap(1, 2);
        }
        for n in &mut self.n {
            *n = mat::por(*n, -1.0);
        }
    }

    pub fn a_malla(&self, color: Option<[f32; 4]>) -> Malla {
        Malla {
            posiciones: self.p.iter().flat_map(|q| q.map(|x| x as f32)).collect(),
            normales: self.n.iter().flat_map(|q| q.map(|x| x as f32)).collect(),
            indices: self.t.iter().flatten().copied().collect(),
            color,
        }
    }

    /// Como [`Constructor::a_malla`], soltando cada parte en cuanto esta
    /// copiada: con una malla de millones de triangulos no estan las dos
    /// enteras a la vez.
    pub fn en_malla(self, color: Option<[f32; 4]>) -> Malla {
        let Constructor { p, n, t } = self;
        let posiciones = p.iter().flat_map(|q| q.map(|x| x as f32)).collect();
        drop(p);
        let normales = n.iter().flat_map(|q| q.map(|x| x as f32)).collect();
        drop(n);
        let indices = t.iter().flatten().copied().collect();
        Malla {
            posiciones,
            normales,
            indices,
            color,
        }
    }

    /// De una malla de vuelta a construccion (para operar con ella).
    pub fn de_malla(m: &Malla) -> Constructor {
        let tres = |v: &[f32]| -> Vec<V3> {
            v.chunks_exact(3)
                .map(|c| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])])
                .collect()
        };
        let p = tres(&m.posiciones);
        let mut n = tres(&m.normales);
        n.resize(p.len(), [0.0, 0.0, 1.0]);
        let np = p.len() as u32;
        Constructor {
            p,
            n,
            t: m.indices
                .chunks_exact(3)
                .filter(|t| t.iter().all(|&i| i < np))
                .map(|t| [t[0], t[1], t[2]])
                .collect(),
        }
    }
}

pub(crate) fn caja_de(it: impl Iterator<Item = V3>) -> Option<[f64; 6]> {
    let mut c = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    let mut alguno = false;
    for q in it {
        alguno = true;
        for k in 0..3 {
            c[k] = c[k].min(q[k]);
            c[k + 3] = c[k + 3].max(q[k]);
        }
    }
    alguno.then_some(c)
}

/// La normal de un poligono 3D (metodo de Newell): robusta con poligonos
/// concavos y casi planos.
pub(crate) fn normal_newell(p: &[V3]) -> Option<V3> {
    let mut n = [0.0; 3];
    let o = *p.first()?;
    for k in 0..p.len() {
        let a = mat::resta(p[k], o);
        let b = mat::resta(p[(k + 1) % p.len()], o);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    mat::unitario(n)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cara_con_hueco_mira_hacia_su_normal() {
        let mut c = Constructor::default();
        let ext = [
            [0.0, 0.0, 1.0],
            [0.0, 4.0, 1.0],
            [4.0, 4.0, 1.0],
            [4.0, 0.0, 1.0],
        ];
        let hueco = vec![
            [1.0, 1.0, 1.0],
            [2.0, 1.0, 1.0],
            [2.0, 2.0, 1.0],
            [1.0, 2.0, 1.0],
        ];
        c.cara(&ext, &[hueco]);
        assert_eq!(c.t.len(), 8);
        // Horario visto desde +z: la normal mira a -z.
        assert!(c.n.iter().all(|n| n[2] < -0.99));
        for t in &c.t {
            let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
            let n = mat::cruz(mat::resta(b, a), mat::resta(d, a));
            assert!(n[2] < 0.0);
        }
    }

    #[test]
    fn transformar_con_espejo_da_vuelta_los_triangulos() {
        let mut c = Constructor::default();
        c.triangulo([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let espejo = M4::de_ejes([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]);
        c.transformar(&espejo);
        let t = c.t[0];
        let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
        let n = mat::cruz(mat::resta(b, a), mat::resta(d, a));
        assert!(n[2] > 0.0 && c.n[0][2] > 0.99);
    }
}
