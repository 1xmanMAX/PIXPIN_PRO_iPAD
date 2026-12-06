//! **La version de antes** de `puntos_del_trazo` y `contorno_de_puntos`
//! (hasta la optimizacion del trazo que crece, como Android 0.261), congelada
//! solo para las pruebas: lo nuevo tiene que dar exactamente lo mismo.

use super::*;

pub(super) fn puntos_del_trazo(entrada: &[Entrada], o: &Opciones) -> Vec<PuntoTrazo> {
    if entrada.is_empty() {
        return Vec::new();
    }
    let t = MIN_STREAMLINE_T + (1.0 - o.streamline) * STREAMLINE_T_RANGE;
    let mut pts: Vec<Entrada> = entrada.to_vec();

    // Dos puntos se convierten en cinco. `lrp` del original devuelve solo
    // x,y, asi que los interpolados PIERDEN la presion: se copia eso.
    if pts.len() == 2 {
        let ultimo = pts[1];
        pts.truncate(1);
        for i in 1..5 {
            let q = lrp([pts[0].x, pts[0].y], [ultimo.x, ultimo.y], i as f64 / 4.0);
            pts.push(Entrada {
                x: q[0],
                y: q[1],
                presion: None,
            });
        }
    }
    // Uno se duplica desplazado (1,1), este SI conserva la presion.
    if pts.len() == 1 {
        let p = pts[0];
        pts.push(Entrada {
            x: p.x + 1.0,
            y: p.y + 1.0,
            presion: p.presion,
        });
    }

    let mut salida = vec![PuntoTrazo {
        point: [pts[0].x, pts[0].y],
        pressure: valida(pts[0].presion).unwrap_or(DEFAULT_FIRST_PRESSURE),
        vector: [1.0, 1.0],
        distance: 0.0,
        running_length: 0.0,
    }];
    let mut alcanzado = false;
    let mut recorrido = 0.0;
    let mut prev = salida[0];
    let max = pts.len() - 1;

    for (i, p) in pts.iter().enumerate().skip(1) {
        let point = if o.last && i == max {
            [p.x, p.y]
        } else {
            lrp(prev.point, [p.x, p.y], t)
        };
        if prev.point == point {
            continue;
        }
        let distance = dist(point, prev.point);
        // El recorrido suma aunque el punto se descarte abajo: asi lo hace
        // el original, y cambia cuando se alcanza el largo minimo.
        recorrido += distance;
        if i < max && !alcanzado {
            if recorrido < o.size {
                continue;
            }
            alcanzado = true;
        }
        prev = PuntoTrazo {
            point,
            pressure: valida(p.presion).unwrap_or(DEFAULT_PRESSURE),
            vector: uni(sub(prev.point, point)),
            distance,
            running_length: recorrido,
        };
        salida.push(prev);
    }
    salida[0].vector = salida.get(1).map_or([0.0, 0.0], |s| s.vector);
    salida
}

fn simular_presion(anterior: f64, distancia: f64, size: f64) -> f64 {
    let sp = (distancia / size).min(1.0);
    let rp = (1.0 - sp).min(1.0);
    (anterior + (rp - anterior) * (sp * RATE_OF_PRESSURE_CHANGE)).min(1.0)
}

fn radio(size: f64, thinning: f64, presion: f64, easing: fn(f64) -> f64) -> f64 {
    size * easing(0.5 - thinning * (0.5 - presion))
}

pub(super) fn contorno_de_puntos(puntos: &[PuntoTrazo], o: &Opciones) -> Vec<V> {
    if puntos.is_empty() || o.size <= 0.0 {
        return Vec::new();
    }
    let n = puntos.len();
    let total = puntos[n - 1].running_length;
    let min_distance = (o.size * o.smoothing).powi(2);
    let mut izquierda: Vec<V> = Vec::new();
    let mut derecha: Vec<V> = Vec::new();

    let mut prev_pressure = puntos.iter().take(10).fold(puntos[0].pressure, |acc, p| {
        let presion = if o.simular_presion {
            simular_presion(acc, p.distance, o.size)
        } else {
            p.pressure
        };
        (acc + presion) / 2.0
    });
    let mut radius = radio(o.size, o.thinning, puntos[n - 1].pressure, o.easing);
    let mut first_radius: Option<f64> = None;
    let mut prev_vector = puntos[0].vector;
    let mut prev_left = puntos[0].point;
    let mut prev_right = prev_left;
    let mut temp_left = prev_left;
    let mut temp_right = prev_right;
    let mut is_prev_sharp = false;

    for i in 0..n {
        let PuntoTrazo {
            point,
            vector,
            distance,
            running_length,
            mut pressure,
        } = puntos[i];
        let is_last = i == n - 1;
        if !is_last && total - running_length < END_NOISE_THRESHOLD {
            continue;
        }
        if o.thinning != 0.0 {
            if o.simular_presion {
                pressure = simular_presion(prev_pressure, distance, o.size);
            }
            radius = radio(o.size, o.thinning, pressure, o.easing);
        } else {
            radius = o.size / 2.0;
        }
        if first_radius.is_none() {
            first_radius = Some(radius);
        }
        // Sin afilado las dos fuerzas valen 1: queda solo el minimo.
        radius = radius.max(MIN_RADIUS);

        let next_vector = if is_last {
            vector
        } else {
            puntos[i + 1].vector
        };
        let next_dpr = if is_last {
            1.0
        } else {
            dpr(vector, next_vector)
        };
        let prev_dpr = dpr(vector, prev_vector);
        let is_point_sharp = prev_dpr < 0.0 && !is_prev_sharp;
        let is_next_sharp = next_dpr < 0.0;

        if is_point_sharp || is_next_sharp {
            let offset = mul(per(prev_vector), radius);
            let step = 1.0 / CORNER_CAP_SEGMENTS;
            let mut t = 0.0;
            while t <= 1.0 {
                temp_left = rot_around(sub(point, offset), point, FIXED_PI * t);
                izquierda.push(temp_left);
                temp_right = rot_around(add(point, offset), point, FIXED_PI * -t);
                derecha.push(temp_right);
                t += step;
            }
            prev_left = temp_left;
            prev_right = temp_right;
            if is_next_sharp {
                is_prev_sharp = true;
            }
            continue;
        }
        is_prev_sharp = false;

        if is_last {
            let offset = mul(per(vector), radius);
            izquierda.push(sub(point, offset));
            derecha.push(add(point, offset));
            continue;
        }

        let offset = mul(per(lrp(next_vector, vector, next_dpr)), radius);
        temp_left = sub(point, offset);
        if i <= 1 || dist2(prev_left, temp_left) > min_distance {
            izquierda.push(temp_left);
            prev_left = temp_left;
        }
        temp_right = add(point, offset);
        if i <= 1 || dist2(prev_right, temp_right) > min_distance {
            derecha.push(temp_right);
            prev_right = temp_right;
        }
        prev_pressure = pressure;
        prev_vector = vector;
    }

    let first_point = puntos[0].point;
    let last_point = if n > 1 {
        puntos[n - 1].point
    } else {
        add(puntos[0].point, [1.0, 1.0])
    };

    // Un solo punto: un circulo. `(firstRadius || radius)` en JS: un cero
    // cuenta como ausente.
    if n == 1 {
        let r = match first_radius {
            Some(r) if r != 0.0 => r,
            _ => radius,
        };
        let start = prj(first_point, uni(per(sub(first_point, last_point))), -r);
        let step = 1.0 / START_CAP_SEGMENTS;
        let mut punto = Vec::new();
        let mut t = step;
        while t <= 1.0 {
            punto.push(rot_around(start, first_point, FIXED_PI * 2.0 * t));
            t += step;
        }
        return punto;
    }

    let mut tapa_inicio = Vec::new();
    let step = 1.0 / START_CAP_SEGMENTS;
    let mut t = step;
    while t <= 1.0 {
        tapa_inicio.push(rot_around(derecha[0], first_point, FIXED_PI * t));
        t += step;
    }

    let direction = per(neg(puntos[n - 1].vector));
    let start = prj(last_point, direction, radius);
    let mut tapa_fin = Vec::new();
    let step = 1.0 / END_CAP_SEGMENTS;
    let mut t = step;
    while t < 1.0 {
        tapa_fin.push(rot_around(start, last_point, FIXED_PI * 3.0 * t));
        t += step;
    }

    izquierda.extend(tapa_fin);
    izquierda.extend(derecha.into_iter().rev());
    izquierda.extend(tapa_inicio);
    izquierda
}

/// `getStroke` de antes.
pub(super) fn contorno(entrada: &[Entrada], o: &Opciones) -> Vec<V> {
    contorno_de_puntos(&puntos_del_trazo(entrada, o), o)
}
