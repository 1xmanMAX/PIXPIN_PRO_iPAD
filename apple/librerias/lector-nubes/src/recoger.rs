//! Lo que se queda de una nube: los puntos que caben, repartidos, y barajados.

/// Una nube lista para pintar.
#[derive(Debug, Clone, Default)]
pub struct Nube {
    /// «LAS», «E57»...
    pub formato: &'static str,
    /// El origen de `puntos`, en las coordenadas del fichero.
    pub origen: [f64; 3],
    /// Respecto al origen.
    pub puntos: Vec<[f32; 3]>,
    pub colores: Vec<[u8; 3]>,
    pub con_color: bool,
    /// De 0 a 255, con el contraste ya puesto.
    pub intensidad: Vec<u8>,
    pub con_intensidad: bool,
    pub clases: Vec<u8>,
    pub con_clases: bool,
    /// Los que trae el fichero.
    pub total: u64,
    /// Sin los pocos puntos sueltos muy lejos: para encuadrar.
    pub caja: [f32; 6],
}

/// Un punto que llega de un lector.
#[derive(Debug, Clone, Copy, Default)]
pub struct Llega {
    pub p: [f64; 3],
    pub color: Option<[u16; 3]>,
    pub intensidad: Option<f32>,
    pub clase: Option<u8>,
}

/// Los guardados de un trozo (varios trozos a la vez, uno por hilo).
#[derive(Debug, Default)]
pub struct Trozo {
    p: Vec<[f64; 3]>,
    color: Vec<[u16; 3]>,
    intensidad: Vec<f32>,
    clase: Vec<u8>,
    hay: [bool; 3],
}

impl Trozo {
    pub fn poner(&mut self, l: Llega) {
        if !l.p.iter().all(|v| v.is_finite()) {
            return;
        }
        self.p.push(l.p);
        self.color.push(l.color.unwrap_or_default());
        self.intensidad.push(l.intensidad.unwrap_or_default());
        self.clase.push(l.clase.unwrap_or_default());
        self.hay[0] |= l.color.is_some();
        self.hay[1] |= l.intensidad.is_some();
        self.hay[2] |= l.clase.is_some();
    }
}

/// Cuales se quedan de `total` si caben `tope`: repartidos por igual.
#[derive(Debug, Clone, Copy)]
pub struct Reparto {
    total: u64,
    tope: u64,
}

impl Reparto {
    pub fn se_queda(self, i: u64) -> bool {
        if self.total <= self.tope {
            return true;
        }
        let en = |x: u64| u128::from(x) * u128::from(self.tope) / u128::from(self.total);
        en(i + 1) > en(i)
    }
}

pub struct Recoger {
    tope: usize,
    t: Trozo,
    /// Sin saber cuantos hay: uno de cada `paso`, que se dobla al llenarse.
    paso: u64,
    vistos: u64,
    total: u64,
    /// Con que valor el color es entero (255 o 65535); 0, lo dicen ellos.
    pub blanco: u16,
}

impl Recoger {
    pub fn nuevo(tope: usize) -> Self {
        Self { tope, t: Trozo::default(), paso: 1, vistos: 0, total: 0, blanco: 0 }
    }

    /// Para los formatos que dicen cuantos traen.
    pub fn reparto(&mut self, total: u64) -> Reparto {
        self.total += total;
        Reparto { total, tope: self.tope as u64 }
    }

    pub fn junta(&mut self, mut t: Trozo) {
        self.t.p.append(&mut t.p);
        self.t.color.append(&mut t.color);
        self.t.intensidad.append(&mut t.intensidad);
        self.t.clase.append(&mut t.clase);
        for i in 0..3 {
            self.t.hay[i] |= t.hay[i];
        }
    }

    /// Un punto de los que toca guardar (con [`Recoger::reparto`]).
    pub fn poner(&mut self, l: Llega) {
        self.t.poner(l);
    }

    /// Un punto de un fichero que no dice cuantos trae.
    pub fn suelto(&mut self, l: Llega) {
        let i = self.vistos;
        self.vistos += 1;
        self.total += 1;
        if i % self.paso != 0 {
            return;
        }
        self.t.poner(l);
        if self.t.p.len() >= self.tope * 2 {
            self.paso *= 2;
            let t = &mut self.t;
            uno_de_cada_dos(&mut t.p);
            uno_de_cada_dos(&mut t.color);
            uno_de_cada_dos(&mut t.intensidad);
            uno_de_cada_dos(&mut t.clase);
        }
    }

    pub fn acabar(self, formato: &'static str) -> Result<Nube, String> {
        let Recoger { t, total, blanco, tope, .. } = self;
        let n = t.p.len();
        if n == 0 {
            return Err("no trae puntos".into());
        }
        // Barajados: con un generador fijo, que la misma nube salga igual.
        let mut orden: Vec<u32> = (0..n as u32).collect();
        let mut s = 0x9E37_79B9_7F4A_7C15u64;
        for i in (1..n).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            orden.swap(i, (s % (i as u64 + 1)) as usize);
        }
        orden.truncate(tope);
        // El centro de lo que se ve, en un numero redondo.
        let c = medio(&t.p, &orden);
        let origen = [c[0].floor(), c[1].floor(), c[2].floor()];
        let puntos: Vec<[f32; 3]> = orden
            .iter()
            .map(|&i| {
                let p = t.p[i as usize];
                [(p[0] - origen[0]) as f32, (p[1] - origen[1]) as f32, (p[2] - origen[2]) as f32]
            })
            .collect();
        // El color va de 0 a 65535, pero muchos programas ponen de 0 a 255.
        let mayor = t.color.iter().flatten().copied().max().unwrap_or(0);
        let corto = if blanco == 0 { mayor <= 255 } else { blanco == 255 };
        let ocho = |v: u16| if corto { v.min(255) as u8 } else { (v >> 8) as u8 };
        let con_color = t.hay[0] && mayor > 0;
        let (bajo, alto) = extremos(&t.intensidad, &orden);
        let con_intensidad = t.hay[1] && alto > bajo;
        Ok(Nube {
            formato,
            origen,
            colores: orden
                .iter()
                .map(|&i| if con_color { t.color[i as usize].map(ocho) } else { [200; 3] })
                .collect(),
            con_color,
            intensidad: orden
                .iter()
                .map(|&i| {
                    let k = (t.intensidad[i as usize] - bajo) / (alto - bajo).max(f32::MIN_POSITIVE);
                    if con_intensidad { (k.clamp(0.0, 1.0) * 255.0) as u8 } else { 0 }
                })
                .collect(),
            con_intensidad,
            con_clases: t.hay[2] && t.clase.iter().any(|c| *c > 1),
            clases: orden.iter().map(|&i| t.clase[i as usize]).collect(),
            total: total.max(puntos.len() as u64),
            caja: caja(&puntos),
            puntos,
        })
    }
}

fn uno_de_cada_dos<T: Copy>(v: &mut Vec<T>) {
    let n = v.len().div_ceil(2);
    for i in 0..n {
        v[i] = v[i * 2];
    }
    v.truncate(n);
}

/// Una muestra de como mucho 20 000, ordenada (los puntos ya van barajados).
fn muestra<T: Copy>(n: usize, de: impl Fn(usize) -> T, menor: impl Fn(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    let mut v: Vec<T> = (0..n.min(20_000)).map(de).collect();
    v.sort_by(menor);
    v
}

fn medio(p: &[[f64; 3]], orden: &[u32]) -> [f64; 3] {
    [0, 1, 2].map(|e| {
        let v = muestra(orden.len(), |i| p[orden[i] as usize][e], f64::total_cmp);
        v[v.len() / 2]
    })
}

fn extremos(v: &[f32], orden: &[u32]) -> (f32, f32) {
    let m = muestra(orden.len(), |i| v[orden[i] as usize], f32::total_cmp);
    (m[m.len() / 50], m[m.len() - 1 - m.len() / 50])
}

fn caja(p: &[[f32; 3]]) -> [f32; 6] {
    let mut c = [0.0; 6];
    for e in 0..3 {
        let v = muestra(p.len(), |i| p[i][e], f32::total_cmp);
        let (a, b) = (v[v.len() / 200], v[v.len() - 1 - v.len() / 200]);
        // Lo que queda fuera por poco, dentro.
        let aire = (b - a) * 0.02;
        c[e] = (a - aire).max(v[0]);
        c[e + 3] = (b + aire).min(v[v.len() - 1]);
    }
    c
}
