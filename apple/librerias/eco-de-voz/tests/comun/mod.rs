//! **Señales de mentira para las pruebas** (todas generadas aquí; ninguna grabación real va al repositorio): una voz
//! sintética (sílabas sonoras con su tono y formantes, y fricativas de ruido), la respuesta de una sala (camino directo
//! y reverberación que decae), ruido, y cómo medir.

#![allow(dead_code)]

pub const HZ: usize = 16_000;

/// Un generador pseudoaleatorio repetible (xorshift).
pub struct Azar(u64);

impl Azar {
    pub fn nuevo(semilla: u64) -> Self {
        Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn u(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
    pub fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.u()
    }
    /// Aproximadamente normal (suma de doce uniformes).
    pub fn normal(&mut self) -> f32 {
        (0..12).map(|_| self.u()).sum::<f32>() - 6.0
    }
}

/// Lo que «dice» cada muestra: si es voz (para medir solo donde la hay).
pub struct Voz {
    pub pcm: Vec<f32>,
    pub activa: Vec<bool>,
}

/// **Una voz sintética** de `segundos`, con el tono alrededor de `f0` Hz, a `rms_db` dBFS en lo que suena: sílabas
/// sonoras (un tren de pulsos glotales con su entonación, su temblor y algo de aspiración, por tres formantes que se
/// mueven de una sílaba a la siguiente) y fricativas de ruido, con huecos y pausas de frase.
pub fn voz(semilla: u64, segundos: f32, f0: f32, rms_db: f32) -> Voz {
    let n = (segundos * HZ as f32) as usize;
    let mut a = Azar::nuevo(semilla);
    let mut pcm = vec![0.0f32; n];
    let mut activa = vec![false; n];
    let mut t = (a.entre(0.05, 0.3) * HZ as f32) as usize;
    let mut fase = 0.0f32;
    let mut silabas = 0;
    // Los formantes de ahora (se mueven hacia los de cada sílaba) y los estados de sus resonadores.
    let mut fs = [500.0f32, 1500.0, 2600.0];
    let mut z = [[0.0f32; 2]; 3];
    let mut deriva_tono = 0.0f32;
    while t < n {
        let dur = (a.entre(0.12, 0.30) * HZ as f32) as usize;
        let fricativa = a.u() < 0.18;
        let objetivo = [a.entre(300.0, 850.0), a.entre(900.0, 2300.0), a.entre(2300.0, 3300.0)];
        let tono0 = f0 * a.entre(0.85, 1.2);
        let tono1 = tono0 * a.entre(0.8, 1.2);
        let amp = a.entre(0.6, 1.0);
        let fc = a.entre(2500.0, 5500.0);
        let (mut q1, mut q2) = (0.0f32, 0.0f32);
        for i in 0..dur {
            let k = t + i;
            if k >= n {
                break;
            }
            let x = i as f32 / dur as f32;
            let env = (std::f32::consts::PI * x).sin().powf(0.6) * amp;
            let v = if fricativa {
                let r = 0.9f32;
                let th = 2.0 * std::f32::consts::PI * fc / HZ as f32;
                let y = a.normal() * 0.25 + 2.0 * r * th.cos() * q1 - r * r * q2;
                q2 = q1;
                q1 = y;
                y * 0.3
            } else {
                // La entonación (de un tono a otro en la sílaba), un temblor lento y el de cada periodo.
                deriva_tono = 0.995 * deriva_tono + 0.005 * a.normal();
                let f = (tono0 + (tono1 - tono0) * x) * (1.0 + 0.03 * deriva_tono + 0.01 * a.normal());
                fase += f / HZ as f32;
                // Un pulso glotal por periodo (la derivada de un pulso de Rosenberg, aproximada) y aspiración.
                let mut e = 0.0f32;
                if fase >= 1.0 {
                    fase -= 1.0;
                    e = a.entre(0.9, 1.1);
                }
                let e = e - 0.02 + 0.06 * a.normal();
                // Los formantes se mueven hacia los de esta sílaba.
                let mut s = 0.0f32;
                for j in 0..3 {
                    fs[j] += 0.002 * (objetivo[j] - fs[j]);
                    let bw = [90.0, 130.0, 200.0][j];
                    let r = (-std::f32::consts::PI * bw / HZ as f32).exp();
                    let th = 2.0 * std::f32::consts::PI * fs[j] / HZ as f32;
                    let y = e + 2.0 * r * th.cos() * z[j][0] - r * r * z[j][1];
                    z[j][1] = z[j][0];
                    z[j][0] = y;
                    s += [1.0, 0.7, 0.4][j] * y;
                }
                s
            };
            pcm[k] += v * env;
            activa[k] = true;
        }
        t += dur;
        silabas += 1;
        let hueco = if silabas % 7 == 0 { a.entre(0.3, 0.6) } else { a.entre(0.02, 0.12) };
        t += (hueco * HZ as f32) as usize;
    }
    let (mut s, mut c) = (0.0f64, 0usize);
    for (v, &on) in pcm.iter().zip(&activa) {
        if on {
            s += (*v as f64).powi(2);
            c += 1;
        }
    }
    let rms = (s / c.max(1) as f64).sqrt() as f32;
    let g = 10f32.powf(rms_db / 20.0) / rms.max(1e-9);
    pcm.iter_mut().for_each(|v| *v *= g);
    Voz { pcm, activa }
}

/// **La respuesta de una sala**: `retardo` muestras de nada, el camino directo y la reverberación (ruido que decae con
/// `rt60` s), `largo` muestras; con ganancia total `ganancia_db` (en energía).
pub fn sala(semilla: u64, retardo: usize, largo: usize, rt60: f32, ganancia_db: f32) -> Vec<f32> {
    let mut a = Azar::nuevo(semilla);
    let mut h = vec![0.0f32; retardo + largo];
    h[retardo] = 1.0;
    // Unas primeras reflexiones.
    for _ in 0..4 {
        let k = retardo + (a.entre(0.002, 0.012) * HZ as f32) as usize;
        if k < h.len() {
            h[k] += a.entre(-0.6, 0.6);
        }
    }
    for i in 1..largo {
        let t = i as f32 / HZ as f32;
        h[retardo + i] += 0.25 * a.normal() * (-6.9 * t / rt60).exp();
    }
    let e: f32 = h.iter().map(|v| v * v).sum();
    let g = 10f32.powf(ganancia_db / 20.0) / e.sqrt();
    h.iter_mut().for_each(|v| *v *= g);
    h
}

/// `x * h` (los primeros `x.len()`).
pub fn convolucion(x: &[f32], h: &[f32]) -> Vec<f32> {
    let mut y = vec![0.0f32; x.len()];
    let nz: Vec<(usize, f32)> = h.iter().copied().enumerate().filter(|(_, v)| v.abs() > 1e-7).collect();
    for (i, yi) in y.iter_mut().enumerate() {
        let mut s = 0.0f32;
        for &(k, hk) in &nz {
            if k > i {
                break;
            }
            s += hk * x[i - k];
        }
        *yi = s;
    }
    y
}

pub fn ruido(semilla: u64, n: usize, db: f32) -> Vec<f32> {
    let mut a = Azar::nuevo(semilla);
    let g = 10f32.powf(db / 20.0);
    (0..n).map(|_| a.normal() * g).collect()
}

pub fn a_i16(x: &[f32]) -> Vec<i16> {
    x.iter().map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16).collect()
}

pub fn a_f32(x: &[i16]) -> Vec<f32> {
    x.iter().map(|&v| v as f32 / 32768.0).collect()
}

/// La energía de `x[i]` en las muestras de `desde..hasta` donde `cuenta(i)`.
pub fn energia(x: &[f32], desde: usize, hasta: usize, cuenta: impl Fn(usize) -> bool) -> f64 {
    (desde..hasta.min(x.len())).filter(|&i| cuenta(i)).map(|i| (x[i] as f64).powi(2)).sum()
}

pub fn db(a: f64, b: f64) -> f64 {
    10.0 * (a / b.max(1e-30)).log10()
}

/// Pasa todo por el cancelador en trozos de `trozo` muestras (como el micrófono del teléfono, 100 ms), y devuelve la
/// salida ya **alineada** con la entrada (sin su latencia).
pub fn procesar(c: &mut eco_de_voz::Cancelador, mic: &[f32], referencia: &[f32], trozo: usize) -> Vec<f32> {
    let m = a_i16(mic);
    let r = a_i16(referencia);
    let mut salida = vec![0i16; m.len()];
    let mut i = 0;
    while i < m.len() {
        let j = (i + trozo).min(m.len());
        c.procesar(&m[i..j], Some(&r[i..j]), &mut salida[i..j]);
        i = j;
    }
    let lat = c.latencia_muestras();
    let mut s = a_f32(&salida);
    s.drain(..lat.min(s.len()));
    s.resize(m.len(), 0.0);
    s
}
