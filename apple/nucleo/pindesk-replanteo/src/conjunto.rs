//! **Lo que se encuadra al abrir unos puntos** (Android 0.255,
//! `EncuadreDeLosPuntos.kt`; el usuario: «que se vea todo el conjunto»): la
//! caja de los puntos sin los pocos que quedan sueltos muy lejos (una
//! coordenada mal tecleada, un punto de otra obra, un cero que se quedo en
//! el origen de un fichero en UTM), que estirarian la caja y dejarian el
//! levantamiento diminuto en un rincon.
//!
//! Es la cuenta de los planos DWG de Android (`EncuadreDelDibujo.zonaDensa`)
//! hecha aqui con los puntos: se reparten en una rejilla de [`LADO`] ×
//! [`LADO`] sobre su caja, se juntan las celdas ocupadas vecinas en grupos,
//! el de mas puntos es el nucleo y se le suman los grupos cercanos (a menos
//! de [`CERCA`] veces su tamaño) y los de peso (con al menos el
//! [`PESO_QUE_CUENTA`] de sus puntos). Lo que queda fuera, poco y lejos, no
//! cuenta; si se quito algo, otra vuelta con la caja de lo que queda. Las
//! cifras van relativas a la esquina, para que unas UTM no pierdan los
//! decimales.

use crate::puntos::Punto;

/// Las celdas por lado de la rejilla.
pub const LADO: usize = 64;
/// Cuantas vueltas como mucho.
pub const VUELTAS: usize = 8;
/// Un grupo lejano con al menos esta parte de los puntos del nucleo se queda.
pub const PESO_QUE_CUENTA: f64 = 0.3;
/// «Cercano»: a menos de esto por el tamaño del nucleo.
pub const CERCA: f64 = 2.0;
/// El margen alrededor de la zona densa, sobre su lado mayor.
pub const MARGEN: f64 = 0.03;

/// `[este0, norte0, este1, norte1]` de la zona densa de `puntos` (con
/// `todo`, la caja entera); `None` sin puntos.
pub fn caja(puntos: &[Punto], todo: bool) -> Option<[f64; 4]> {
    let primero = puntos.first()?;
    let mut entera = [primero.este, primero.norte, primero.este, primero.norte];
    for p in puntos {
        entera[0] = entera[0].min(p.este);
        entera[1] = entera[1].min(p.norte);
        entera[2] = entera[2].max(p.este);
        entera[3] = entera[3].max(p.norte);
    }
    if todo || puntos.len() < 3 {
        return Some(entera);
    }
    let (e0, n0) = (entera[0], entera[1]);
    let xs: Vec<f64> = puntos.iter().map(|p| p.este - e0).collect();
    let ys: Vec<f64> = puntos.iter().map(|p| p.norte - n0).collect();
    let mut vivos: Vec<usize> = (0..puntos.len())
        .filter(|&i| xs[i].is_finite() && ys[i].is_finite())
        .collect();
    let mut quito = false;
    for _ in 0..VUELTAS {
        let Some(quedan) = quitar_lo_lejano(&xs, &ys, &vivos) else {
            break;
        };
        if quedan.len() == vivos.len() {
            break;
        }
        vivos = quedan;
        quito = true;
    }
    if !quito || vivos.is_empty() {
        return Some(entera);
    }
    let dentro: Vec<&Punto> = vivos.iter().map(|&i| &puntos[i]).collect();
    let a0 = dentro.iter().map(|p| p.este).fold(f64::MAX, f64::min);
    let a1 = dentro.iter().map(|p| p.este).fold(f64::MIN, f64::max);
    let b0 = dentro.iter().map(|p| p.norte).fold(f64::MAX, f64::min);
    let b1 = dentro.iter().map(|p| p.norte).fold(f64::MIN, f64::max);
    let m = (a1 - a0).max(b1 - b0) * MARGEN;
    Some([
        (a0 - m).max(entera[0]),
        (b0 - m).max(entera[1]),
        (a1 + m).min(entera[2]),
        (b1 + m).min(entera[3]),
    ])
}

/// Si `p` queda dentro de `caja` (los que quedan fuera del encuadre).
pub fn dentro(caja: &[f64; 4], p: &Punto) -> bool {
    (caja[0]..=caja[2]).contains(&p.este) && (caja[1]..=caja[3]).contains(&p.norte)
}

/// Una pasada: los de `vivos` que se quedan, o `None` si estan todos en el
/// mismo sitio.
fn quitar_lo_lejano(xs: &[f64], ys: &[f64], vivos: &[usize]) -> Option<Vec<usize>> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &i in vivos {
        x0 = x0.min(xs[i]);
        x1 = x1.max(xs[i]);
        y0 = y0.min(ys[i]);
        y1 = y1.max(ys[i]);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    if !(w > 0.0 || h > 0.0) {
        return None;
    }
    let nx = if w > 0.0 { LADO } else { 1 };
    let ny = if h > 0.0 { LADO } else { 1 };
    let celda = |i: usize| {
        let cx = if w > 0.0 {
            (((xs[i] - x0) / w * nx as f64) as usize).min(nx - 1)
        } else {
            0
        };
        let cy = if h > 0.0 {
            (((ys[i] - y0) / h * ny as f64) as usize).min(ny - 1)
        } else {
            0
        };
        cy * nx + cx
    };
    let celdas = nx * ny;
    let mut cuenta = vec![0usize; celdas];
    for &i in vivos {
        cuenta[celda(i)] += 1;
    }
    // Los grupos de celdas ocupadas que se tocan (tambien en diagonal).
    let mut grupo = vec![usize::MAX; celdas];
    let mut pesos: Vec<usize> = Vec::new();
    let mut pila = Vec::new();
    for c in 0..celdas {
        if cuenta[c] == 0 || grupo[c] != usize::MAX {
            continue;
        }
        let g = pesos.len();
        let mut peso = 0;
        grupo[c] = g;
        pila.push(c);
        while let Some(e) = pila.pop() {
            peso += cuenta[e];
            let (ex, ey) = ((e % nx) as i64, (e / nx) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (vx, vy) = (ex + dx, ey + dy);
                    if vx < 0 || vy < 0 || vx >= nx as i64 || vy >= ny as i64 {
                        continue;
                    }
                    let v = vy as usize * nx + vx as usize;
                    if cuenta[v] > 0 && grupo[v] == usize::MAX {
                        grupo[v] = g;
                        pila.push(v);
                    }
                }
            }
        }
        pesos.push(peso);
    }
    if pesos.len() <= 1 {
        return Some(vivos.to_vec());
    }
    let mut cajas = vec![[f64::MAX, f64::MAX, f64::MIN, f64::MIN]; pesos.len()];
    for &i in vivos {
        let b = &mut cajas[grupo[celda(i)]];
        b[0] = b[0].min(xs[i]);
        b[1] = b[1].min(ys[i]);
        b[2] = b[2].max(xs[i]);
        b[3] = b[3].max(ys[i]);
    }
    // El nucleo (el primero de los de mas peso) y lo que se le suma.
    let mut nucleo = 0;
    for g in 1..pesos.len() {
        if pesos[g] > pesos[nucleo] {
            nucleo = g;
        }
    }
    let mut metidos = vec![false; pesos.len()];
    metidos[nucleo] = true;
    let mut k = cajas[nucleo];
    let minimo = pesos[nucleo] as f64 * PESO_QUE_CUENTA;
    let mut cambio = true;
    while cambio {
        cambio = false;
        let tamano = (k[2] - k[0]).max(k[3] - k[1]).max(w.max(h) / LADO as f64);
        for g in 0..pesos.len() {
            if metidos[g] {
                continue;
            }
            let b = cajas[g];
            let hueco = (b[0] - k[2])
                .max(k[0] - b[2])
                .max(b[1] - k[3])
                .max(k[1] - b[3])
                .max(0.0);
            if hueco <= CERCA * tamano || pesos[g] as f64 >= minimo {
                metidos[g] = true;
                cambio = true;
                k = [
                    k[0].min(b[0]),
                    k[1].min(b[1]),
                    k[2].max(b[2]),
                    k[3].max(b[3]),
                ];
            }
        }
    }
    Some(
        vivos
            .iter()
            .copied()
            .filter(|&i| metidos[grupo[celda(i)]])
            .collect(),
    )
}

#[cfg(test)]
mod pruebas {
    //! `PlanoDeLosPuntosTest.kt` (el encuadre), con puntos inventados.
    use super::*;
    use crate::puntos::leer;

    /// Una rejilla de 10 × 10 puntos cada 2 m, en UTM.
    fn rejilla(sufijo: &str, de_mas: f64) -> String {
        let mut s = String::new();
        let mut n = 1;
        for i in 0..10 {
            for j in 0..10 {
                s.push_str(&format!(
                    "{n}{sufijo},M6,{:.3},{:.3},100.000\n",
                    450000.0 + de_mas + f64::from(i) * 2.0,
                    4600000.0 + f64::from(j) * 2.0
                ));
                n += 1;
            }
        }
        s
    }

    #[test]
    fn el_encuadre_deja_fuera_el_punto_suelto_lejos() {
        let ps = leer(&(rejilla("", 0.0) + "999,M6,0.000,0.000,0.000\n"), None).puntos;
        assert_eq!(caja(&ps, true).unwrap()[0], 0.0);
        let c = caja(&ps, false).unwrap();
        assert!(c[0] > 449_990.0 && c[2] < 450_030.0, "{c:?}");
        assert!(c[1] > 4_599_990.0 && c[3] < 4_600_030.0, "{c:?}");
        assert!(!dentro(&c, ps.last().unwrap()));
        assert!(ps[..ps.len() - 1].iter().all(|p| dentro(&c, p)));
    }

    #[test]
    fn sin_nada_suelto_se_encuadra_todo_y_dos_zonas_de_peso_se_quedan() {
        let pocos = leer(
            "01,EST,0.000,0.000,0.000\n02,EST,0.000,5.000,0.000\n7,M6,2.440,5.048,0.131\n11,M6,5.038,4.004,0.543\n",
            None,
        )
        .puntos;
        let c = caja(&pocos, false).unwrap();
        assert!(pocos.iter().all(|p| dentro(&c, p)));
        let dos = leer(&(rejilla("", 0.0) + &rejilla("b", 5000.0)), None).puntos;
        let d = caja(&dos, false).unwrap();
        assert!(dos.iter().all(|p| dentro(&d, p)));
        assert!(caja(&[], false).is_none());
    }
}
