//! Las mallas de subdivision (MESH): la caja de control y, con su nivel de
//! suavizado, la subdivision de Catmull-Clark con los pliegues de sus
//! aristas (un pliegue de n niveles se mantiene afilado n subdivisiones; -1
//! para siempre).

// Aritmetica de vectores de tamano fijo ([f64; 3]).
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;

use super::superficie::{cruz, por, resta, suma};
use super::Malla;
use crate::acis::unitario;
use crate::modelo::{MallaSubd, P3};

struct Poli {
    v: Vec<P3>,
    f: Vec<Vec<u32>>,
    /// Pliegue de cada arista (sin orden).
    pliegue: HashMap<(u32, u32), f64>,
}

fn clave(a: u32, b: u32) -> (u32, u32) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Un paso de Catmull-Clark.
fn subdividir(p: &Poli) -> Poli {
    let nv = p.v.len();
    // Punto de cada cara.
    let fp: Vec<P3> =
        p.f.iter()
            .map(|c| {
                let s = c.iter().fold([0.0; 3], |s, &i| {
                    suma(s, p.v.get(i as usize).copied().unwrap_or([0.0; 3]))
                });
                por(s, 1.0 / c.len().max(1) as f64)
            })
            .collect();
    // Caras de cada arista.
    let mut caras_de: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (k, c) in p.f.iter().enumerate() {
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            caras_de.entry(clave(a, b)).or_default().push(k);
        }
    }
    // Cuanto de afilada es una arista en este paso: 1 las de borde y las
    // de pliegue entero (o -1, para siempre); la fraccion que le quede a un
    // pliegue a medias (2,5 es afilado dos pasos y la mitad en el tercero);
    // 0 las lisas.
    let filo = |e: &(u32, u32), caras: usize| -> f64 {
        if caras != 2 {
            return 1.0;
        }
        match p.pliegue.get(e) {
            Some(&c) if !(0.0..1.0).contains(&c) => 1.0,
            Some(&c) if c > 0.0 => c,
            _ => 0.0,
        }
    };
    let mezcla = |a: P3, b: P3, t: f64| suma(por(a, 1.0 - t), por(b, t));
    // Punto de cada arista (indice nv + nf + k).
    let nf = p.f.len();
    let mut ep: HashMap<(u32, u32), u32> = HashMap::new();
    let mut v: Vec<P3> = Vec::with_capacity(nv + nf + caras_de.len());
    v.resize(nv, [0.0; 3]);
    v.extend_from_slice(&fp);
    let mut aristas: Vec<(&(u32, u32), &Vec<usize>)> = caras_de.iter().collect();
    aristas.sort_unstable_by_key(|x| *x.0);
    for (e, cs) in &aristas {
        let a = p.v.get(e.0 as usize).copied().unwrap_or([0.0; 3]);
        let b = p.v.get(e.1 as usize).copied().unwrap_or([0.0; 3]);
        let medio = por(suma(a, b), 0.5);
        let w = filo(e, cs.len());
        let q = if w >= 1.0 {
            medio
        } else {
            let f = cs.iter().fold([0.0; 3], |s, &k| suma(s, fp[k]));
            let liso = por(suma(suma(a, b), f), 1.0 / (2.0 + cs.len() as f64));
            mezcla(liso, medio, w)
        };
        ep.insert(**e, v.len() as u32);
        v.push(q);
    }
    // Los vertices viejos.
    let mut vecinos: Vec<Vec<(u32, u32)>> = vec![Vec::new(); nv];
    for (e, _) in &aristas {
        if let Some(x) = vecinos.get_mut(e.0 as usize) {
            x.push(**e);
        }
        if let Some(x) = vecinos.get_mut(e.1 as usize) {
            x.push(**e);
        }
    }
    let mut caras_v: Vec<Vec<usize>> = vec![Vec::new(); nv];
    for (k, c) in p.f.iter().enumerate() {
        for &i in c {
            if let Some(x) = caras_v.get_mut(i as usize) {
                x.push(k);
            }
        }
    }
    for i in 0..nv {
        let pv = p.v[i];
        let es = &vecinos[i];
        let afiladas: Vec<(&(u32, u32), f64)> = es
            .iter()
            .map(|e| (e, filo(e, caras_de.get(e).map_or(0, Vec::len))))
            .filter(|x| x.1 > 0.0)
            .collect();
        let otro = |e: &(u32, u32)| if e.0 as usize == i { e.1 } else { e.0 };
        // La regla lisa de Catmull-Clark.
        let liso = || {
            let n = es.len().max(1) as f64;
            let f = caras_v[i].iter().fold([0.0; 3], |s, &k| suma(s, fp[k]));
            let f = por(f, 1.0 / caras_v[i].len().max(1) as f64);
            let r = es.iter().fold([0.0; 3], |s, e| {
                let q = p.v.get(otro(e) as usize).copied().unwrap_or(pv);
                suma(s, por(suma(pv, q), 0.5))
            });
            let r = por(r, 1.0 / n);
            por(suma(suma(f, por(r, 2.0)), por(pv, n - 3.0)), 1.0 / n)
        };
        // Lo afilado del vertice: la media de sus aristas afiladas.
        let w = afiladas.iter().map(|x| x.1).sum::<f64>() / afiladas.len().max(1) as f64;
        v[i] = match afiladas.len() {
            // Ninguna o una sola (un pliegue que acaba aqui): liso.
            0 | 1 => liso(),
            2 => {
                let a = p.v.get(otro(afiladas[0].0) as usize).copied().unwrap_or(pv);
                let b = p.v.get(otro(afiladas[1].0) as usize).copied().unwrap_or(pv);
                let pliegue = por(suma(suma(a, b), por(pv, 6.0)), 1.0 / 8.0);
                if w >= 1.0 {
                    pliegue
                } else {
                    mezcla(liso(), pliegue, w)
                }
            }
            // Tres o mas: una esquina.
            _ => {
                if w >= 1.0 {
                    pv
                } else {
                    mezcla(liso(), pv, w)
                }
            }
        };
    }
    // Las caras nuevas: un cuadrilatero por esquina.
    let mut f = Vec::with_capacity(p.f.iter().map(Vec::len).sum());
    let mut pliegue: HashMap<(u32, u32), f64> = HashMap::new();
    for (k, c) in p.f.iter().enumerate() {
        let n = c.len();
        let cf = (nv + k) as u32;
        for j in 0..n {
            let (a, b, z) = (c[(j + n - 1) % n], c[j], c[(j + 1) % n]);
            let (Some(&e1), Some(&e2)) = (ep.get(&clave(a, b)), ep.get(&clave(b, z))) else {
                continue;
            };
            f.push(vec![b, e2, cf, e1]);
        }
    }
    // Los pliegues bajan un nivel en las dos mitades.
    for (e, &c) in &p.pliegue {
        // Un pliegue a medias (0,5) se acaba en este paso: no pasa a -0,5,
        // que seria «para siempre».
        let nuevo = if c < 0.0 { c } else { (c - 1.0).max(0.0) };
        if nuevo == 0.0 {
            continue;
        }
        if let Some(&m) = ep.get(e) {
            pliegue.insert(clave(e.0, m), nuevo);
            pliegue.insert(clave(m, e.1), nuevo);
        }
    }
    Poli { v, f, pliegue }
}

/// La malla de un MESH con `nivel` subdivisiones (si no, la suya), sin pasar
/// de unos `max_caras`.
pub fn malla(m: &MallaSubd, nivel: Option<u32>, max_caras: usize) -> Malla {
    let mut p = Poli {
        v: m.vertices.clone(),
        f: m.caras
            .iter()
            .filter(|c| c.len() >= 3 && c.iter().all(|&i| (i as usize) < m.vertices.len()))
            .cloned()
            .collect(),
        pliegue: m
            .aristas
            .iter()
            .zip(&m.pliegues)
            .filter(|(_, &c)| c != 0.0)
            .map(|(e, &c)| (clave(e[0], e[1]), c))
            .collect(),
    };
    let niveles = nivel.unwrap_or(m.nivel).min(6);
    for _ in 0..niveles {
        let n: usize = p.f.iter().map(Vec::len).sum();
        if n > max_caras {
            break;
        }
        p = subdividir(&p);
    }
    let mut r = Malla::default();
    let suave = niveles > 0;
    // Normales: las de las caras (sin suavizar) o promediadas por vertice.
    let normal_cara = |c: &Vec<u32>| -> P3 {
        let mut n = [0.0; 3];
        let p0 = p.v.get(c[0] as usize).copied().unwrap_or([0.0; 3]);
        for i in 1..c.len().saturating_sub(1) {
            let a = p.v.get(c[i] as usize).copied().unwrap_or(p0);
            let b = p.v.get(c[i + 1] as usize).copied().unwrap_or(p0);
            n = suma(n, cruz(resta(a, p0), resta(b, p0)));
        }
        n
    };
    if suave {
        let mut nv = vec![[0.0; 3]; p.v.len()];
        for c in &p.f {
            let n = normal_cara(c);
            for &i in c {
                if let Some(x) = nv.get_mut(i as usize) {
                    *x = suma(*x, n);
                }
            }
        }
        r.posiciones = p.v.clone();
        r.normales = nv
            .into_iter()
            .map(|n| unitario(n).unwrap_or([0.0, 0.0, 1.0]))
            .collect();
        for c in &p.f {
            for i in 1..c.len() - 1 {
                r.indices.extend_from_slice(&[c[0], c[i], c[i + 1]]);
            }
        }
    } else {
        for c in &p.f {
            let n = unitario(normal_cara(c)).unwrap_or([0.0, 0.0, 1.0]);
            let base = r.posiciones.len() as u32;
            for &i in c {
                r.posiciones
                    .push(p.v.get(i as usize).copied().unwrap_or([0.0; 3]));
                r.normales.push(n);
            }
            for i in 1..c.len() as u32 - 1 {
                r.indices.extend_from_slice(&[base, base + i, base + i + 1]);
            }
        }
    }
    r
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod pruebas {
    use super::*;

    fn cubo() -> MallaSubd {
        MallaSubd {
            nivel: 0,
            vertices: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
            caras: vec![
                vec![0, 3, 2, 1],
                vec![4, 5, 6, 7],
                vec![0, 1, 5, 4],
                vec![1, 2, 6, 5],
                vec![2, 3, 7, 6],
                vec![3, 0, 4, 7],
            ],
            aristas: vec![],
            pliegues: vec![],
        }
    }

    #[test]
    fn cubo_sin_suavizar_y_suavizado() {
        let m = malla(&cubo(), None, 1 << 20);
        assert_eq!(m.triangulos(), 12);
        let (v, _) = m.volumen_y_area();
        assert!((v - 1.0).abs() < 1e-12);
        // Suavizado: cerrado, mas pequeno que el cubo y simetrico.
        let s = malla(&cubo(), Some(3), 1 << 20);
        assert_eq!(s.triangulos(), 6 * 64 * 2);
        assert_eq!(s.aristas_abiertas(1e-9), 0);
        let (v, _) = s.volumen_y_area();
        // El limite de Catmull-Clark del cubo unidad encoge mucho (las
        // esquinas van a 2/9 en el primer paso).
        assert!(v > 0.3 && v < 0.5, "{v}");
    }

    #[test]
    fn pliegue_siempre_afilado_mantiene_las_esquinas() {
        let mut c = cubo();
        // Todas las aristas del cubo con pliegue -1: se queda el cubo.
        for f in c.caras.clone() {
            for i in 0..f.len() {
                c.aristas.push([f[i], f[(i + 1) % f.len()]]);
                c.pliegues.push(-1.0);
            }
        }
        let s = malla(&c, Some(2), 1 << 20);
        let (v, _) = s.volumen_y_area();
        assert!((v - 1.0).abs() < 1e-9, "{v}");
    }

    #[test]
    fn pliegue_a_medias_queda_entre_liso_y_afilado() {
        // Las cuatro aristas de arriba del cubo con pliegue 0 (liso), 0,5 y
        // 1 (afilado un paso): el borde de arriba queda cada vez mas vivo.
        let ancho_arriba = |pliegue: f64| {
            let mut m = cubo();
            m.nivel = 1;
            m.aristas = vec![[4, 5], [5, 6], [6, 7], [7, 4]];
            m.pliegues = vec![pliegue; 4];
            let r = malla(&m, None, 1_000_000);
            assert_eq!(r.aristas_abiertas(1e-9), 0);
            // Hasta donde llega hacia la arista de arriba (x + z maximo).
            r.posiciones.iter().fold(0.0f64, |a, p| a.max(p[0] + p[2]))
        };
        let (liso, medio, afilado) = (ancho_arriba(0.0), ancho_arriba(0.5), ancho_arriba(1.0));
        assert!(liso < medio && medio < afilado, "{liso} {medio} {afilado}");
        // Y con dos niveles, 0,5 no se queda afilado para siempre: el borde
        // de arriba se redondea mas que con el pliegue -1.
        let borde = |pliegue: f64| {
            let mut m = cubo();
            m.nivel = 2;
            m.aristas = vec![[4, 5], [5, 6], [6, 7], [7, 4]];
            m.pliegues = vec![pliegue; 4];
            malla(&m, None, 1_000_000)
                .posiciones
                .iter()
                .fold(0.0f64, |a, p| a.max(p[0] + p[2]))
        };
        assert!(borde(0.5) < borde(-1.0));
    }
}
