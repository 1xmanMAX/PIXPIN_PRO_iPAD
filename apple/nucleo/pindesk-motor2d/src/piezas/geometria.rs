//! **La geometria de las piezas a mano**: el circulo que no cierra, el
//! subrayado ondulado, la flecha curva, la colita del bocadillo, el visto y
//! la rubrica. Pura y en medidas de diseno (pixeles CSS a 100 %, antes de la
//! escala de la capa), con el mismo azar que el movil (`AzarDeJava`): un
//! trazo rehecho en cualquiera de los dos aparatos sale igual.

use std::f64::consts::PI;

use super::AzarDeJava;

/// Un punto en medidas de diseno.
pub type P = (f64, f64);

/// **Un ovalo de rotulador alrededor de la caja** `w`×`h` (esquina en el
/// origen): algo mas de una vuelta (2π + 0,42), el radio temblando un 3,5 %
/// y abriendose un 6 % segun avanza, como sale a mano (`Piezas.circulo`).
pub fn circulo(w: f64, h: f64, azar: &mut AzarDeJava) -> Vec<P> {
    let w = w.max(4.0);
    let h = h.max(4.0);
    let rx = w / 2.0 * 1.14 + 5.0;
    let ry = h / 2.0 * 1.22 + 5.0;
    let empieza = -2.5 + azar.doble() * 0.5;
    let fase = azar.doble() * 2.0 * PI;
    let pasos = 60;
    (0..=pasos)
        .map(|i| {
            let f = i as f64 / pasos as f64;
            let t = empieza + f * (2.0 * PI + 0.42);
            let radio = 1.0
                + 0.035 * (3.0 * t + fase).sin()
                + 0.06 * (f - 0.5)
                + (azar.doble() - 0.5) * 0.012;
            (
                w / 2.0 + rx * radio * t.cos(),
                h / 2.0 + ry * radio * t.sin(),
            )
        })
        .collect()
}

/// **La raya ondulada bajo un renglon** de la caja `(x0, y0, x1, y1)`: algo
/// por debajo de su base, de onda y amplitud segun su alto, cayendo un poco
/// a lo largo. `None` si la caja no mide nada.
pub fn subrayado(caja: (f64, f64, f64, f64), azar: &mut AzarDeJava) -> Option<Vec<P>> {
    let (x0, y0, x1, y1) = caja;
    let h = y1 - y0;
    if !(x1 > x0 && h > 0.0) {
        return None;
    }
    let base = y1 + (h * 0.08).max(1.5);
    let amplitud = (h * 0.07).clamp(1.2, 4.0);
    let onda = (h * 0.9).clamp(8.0, 22.0);
    let paso = onda / 6.0;
    let fase = azar.doble() * 2.0 * PI;
    let cae = (azar.doble() - 0.5) * amplitud;
    let n = (((x1 - x0) / paso).ceil() as usize).max(2);
    Some(
        (0..=n)
            .map(|i| {
                let x = (x0 + i as f64 * paso).min(x1);
                let f = (x - x0) / (x1 - x0);
                (
                    x,
                    base + amplitud * (2.0 * PI * (x - x0) / onda + fase).sin()
                        + cae * f
                        + (azar.doble() - 0.5) * amplitud * 0.3,
                )
            })
            .collect(),
    )
}

/// **La flecha curva**: del origen a `(dx, dy)` pasando por un punto de en
/// medio que se aparta `panza` del largo a la izquierda.
pub fn flecha_curva(dx: f64, dy: f64, panza: f64) -> [P; 3] {
    [
        (0.0, 0.0),
        (dx / 2.0 - dy * panza, dy / 2.0 + dx * panza),
        (dx, dy),
    ]
}

/// **La colita de un bocadillo** centrado en el origen, de `ancho`×`alto`,
/// hasta el punto `(dx, dy)`: sale de su borde, con un poco de panza. `None`
/// si el punto cae dentro de la caja o casi.
pub fn colita(ancho: f64, alto: f64, dx: f64, dy: f64) -> Option<[P; 3]> {
    let largo = dx.hypot(dy);
    if largo <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / largo, dy / largo);
    let borde = f64::min(
        if ux.abs() > 1e-9 {
            ancho / 2.0 / ux.abs()
        } else {
            f64::MAX
        },
        if uy.abs() > 1e-9 {
            alto / 2.0 / uy.abs()
        } else {
            f64::MAX
        },
    );
    if largo <= borde + 8.0 {
        return None;
    }
    let (sx, sy) = (ux * (borde - 2.0), uy * (borde - 2.0));
    let tramo = largo - borde;
    let medio = (
        (sx + dx) / 2.0 - uy * tramo * 0.08,
        (sy + dy) / 2.0 + ux * tramo * 0.08,
    );
    Some([(sx, sy), medio, (dx, dy)])
}

/// **El visto ✓** de lado `s`, centrado en el origen, con su temblor.
pub fn visto(s: f64, azar: &mut AzarDeJava) -> Vec<P> {
    const FORMA: [P; 9] = [
        (-0.44, 0.02),
        (-0.34, 0.14),
        (-0.22, 0.30),
        (-0.14, 0.40),
        (-0.04, 0.22),
        (0.10, -0.02),
        (0.26, -0.26),
        (0.42, -0.46),
        (0.54, -0.58),
    ];
    FORMA
        .iter()
        .map(|(x, y)| {
            let tx = (azar.doble() - 0.5) * 0.05 * s;
            let ty = (azar.doble() - 0.5) * 0.05 * s;
            (x * s + tx, y * s + ty)
        })
        .collect()
}

/// **La rubrica** sobre la raya de firmar, de `x0` a lo `ancho`.
pub fn rubrica(x0: f64, ancho: f64, azar: &mut AzarDeJava) -> Vec<P> {
    let fase = azar.doble() * 2.0;
    let pasos = 80;
    (0..=pasos)
        .map(|i| {
            let t = i as f64 / pasos as f64;
            (
                x0 + 14.0 + t * (ancho - 34.0) + 9.0 * (t * 15.0 + fase).sin(),
                -14.0 - 13.0 * (t * 21.0 + fase).sin() * (1.0 - t * 0.55) - 5.0 * (t * 4.5).sin(),
            )
        })
        .collect()
}

/// Un punto girado `rad` alrededor de `centro`.
pub fn girar(p: P, centro: P, rad: f64) -> P {
    let (s, c) = rad.sin_cos();
    let (dx, dy) = (p.0 - centro.0, p.1 - centro.1);
    (centro.0 + dx * c - dy * s, centro.1 + dx * s + dy * c)
}

/// `x0,y0,x1,y1;…` a cajas (las del subrayado). Lo que no se entienda, fuera.
pub fn cajas_de(texto: &str) -> Vec<[f64; 4]> {
    texto
        .split(';')
        .filter_map(|trozo| {
            let v: Vec<f64> = trozo
                .split(',')
                .filter_map(|n| n.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
                .collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        })
        .collect()
}

/// Las cajas, escritas para la receta (tres decimales, punto).
pub fn cajas_a_texto(cajas: &[[f64; 4]]) -> String {
    cajas
        .iter()
        .map(|c| {
            c.iter()
                .map(|v| format!("{v:.3}"))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// `Nombre=60` por renglon, a nombre y tanto por ciento (0…100).
pub fn filas_de_avance(texto: &str) -> Vec<(String, u32)> {
    texto
        .split('\n')
        .filter_map(|fila| {
            let (nombre, tanto) = match fila.rfind('=') {
                Some(i) => (&fila[..i], &fila[i + 1..]),
                None => (fila, "0"),
            };
            let nombre = nombre.trim();
            if nombre.is_empty() {
                return None;
            }
            let tanto = tanto
                .trim()
                .trim_end_matches('%')
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            Some((nombre.to_string(), (tanto as i64).clamp(0, 100) as u32))
        })
        .collect()
}
