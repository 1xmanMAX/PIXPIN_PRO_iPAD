//! **E57** (ASTM E2807): lo que sacan los escaneres laser. Un XML dice que
//! escaneos trae, como se giran y donde van, y que guarda cada punto; los
//! puntos van aparte, cada dato en su chorro de bits.
//!
//! Todo el fichero va en paginas de 1024 bytes con cuatro de comprobacion al
//! final, que aqui se saltan: hay dos cuentas de donde esta algo, la del
//! fichero (fisica) y la de los datos sin esos cuatro (logica).

use crate::bytes::{f32_en, f64_en, u16_en, u64_en};
use crate::recoger::{Llega, Recoger};

struct Paginas<'a> {
    b: &'a [u8],
    pagina: usize,
}

impl Paginas<'_> {
    fn logica(&self, fisica: u64) -> usize {
        let f = fisica as usize;
        f - f / self.pagina * 4
    }

    /// `n` bytes desde `desde` (logica), a `sale`. `false` si no los hay.
    fn leer(&self, desde: usize, n: usize, sale: &mut Vec<u8>) -> bool {
        sale.clear();
        let util = self.pagina - 4;
        let (mut i, mut falta) = (desde, n);
        while falta > 0 {
            let (p, d) = (i / util, i % util);
            let k = falta.min(util - d);
            let Some(x) = self.b.get(p * self.pagina + d..p * self.pagina + d + k) else { return false };
            sale.extend_from_slice(x);
            i += k;
            falta -= k;
        }
        true
    }
}

#[derive(Debug, Clone, Copy)]
enum Dato {
    Simple,
    Doble,
    /// Un entero de `bits`, desde `menor`, por `por` y mas `mas`.
    Entero { bits: u32, menor: i64, por: f64, mas: f64 },
}

struct Campo {
    nombre: String,
    dato: Dato,
    menor: Option<f64>,
    mayor: Option<f64>,
}

type Nodo<'a, 'b> = roxmltree::Node<'a, 'b>;

fn hijo<'a, 'b>(n: Nodo<'a, 'b>, que: &str) -> Option<Nodo<'a, 'b>> {
    n.children().find(|c| c.tag_name().name() == que)
}

fn valor(n: Nodo, que: &str) -> Option<f64> {
    hijo(n, que).map(|c| c.text().unwrap_or("").trim().parse().unwrap_or(0.0))
}

impl Campo {
    fn de(n: Nodo) -> Campo {
        let real = |a: &str| n.attribute(a).and_then(|v| v.trim().parse::<f64>().ok());
        let entero = |a: &str, si_no: i64| n.attribute(a).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(si_no);
        let bits = |menor: i64, mayor: i64| {
            let r = i128::from(mayor) - i128::from(menor);
            if r <= 0 { 0 } else { r.ilog2() + 1 }
        };
        let dato = match n.attribute("type") {
            Some("Float") if n.attribute("precision") == Some("single") => Dato::Simple,
            Some("Float") => Dato::Doble,
            otro => {
                let (a, b) = (entero("minimum", i64::MIN), entero("maximum", i64::MAX));
                let con = otro == Some("ScaledInteger");
                Dato::Entero {
                    bits: bits(a, b),
                    menor: a,
                    por: if con { real("scale").unwrap_or(1.0) } else { 1.0 },
                    mas: if con { real("offset").unwrap_or(0.0) } else { 0.0 },
                }
            }
        };
        let de = |v: Option<f64>| match dato {
            Dato::Entero { por, mas, .. } => v.map(|v| v * por + mas),
            _ => v,
        };
        Campo { nombre: n.tag_name().name().into(), dato, menor: de(real("minimum")), mayor: de(real("maximum")) }
    }

    fn bits(&self) -> usize {
        match self.dato {
            Dato::Simple => 32,
            Dato::Doble => 64,
            Dato::Entero { bits, .. } => bits as usize,
        }
    }

    /// El valor numero `i` de los que hay en `b`.
    fn leer(&self, b: &[u8], i: usize) -> f64 {
        match self.dato {
            Dato::Simple => f64::from(f32_en(b, i * 4)),
            Dato::Doble => f64_en(b, i * 8),
            Dato::Entero { bits: 0, menor, por, mas } => menor as f64 * por + mas,
            Dato::Entero { bits, menor, por, mas } => {
                let d = i * bits as usize;
                let (byte, corre) = (d / 8, d % 8);
                let mut v = 0u128;
                for k in 0..(corre + bits as usize).div_ceil(8) {
                    v |= u128::from(b.get(byte + k).copied().unwrap_or(0)) << (k * 8);
                }
                let u = (v >> corre) as u64 & (u64::MAX >> (64 - bits));
                (u as i64).wrapping_add(menor) as f64 * por + mas
            }
        }
    }
}

struct Escaneo {
    fisica: u64,
    puntos: u64,
    campos: Vec<Campo>,
    /// Los tres ejes y donde va.
    ejes: [[f64; 3]; 3],
    mas: [f64; 3],
    color: Option<(f64, f64)>,
    intensidad: Option<(f64, f64)>,
}

fn escaneo(n: Nodo) -> Option<Escaneo> {
    let p = hijo(n, "points")?;
    let proto = hijo(p, "prototype")?;
    let atributo = |a: &str| p.attribute(a).and_then(|v| v.trim().parse::<u64>().ok());
    let (mut ejes, mut mas) = ([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.0; 3]);
    if let Some(pose) = hijo(n, "pose") {
        if let Some(q) = hijo(pose, "rotation") {
            let v = |e| valor(q, e).unwrap_or(0.0);
            let (w, x, y, z) = (v("w"), v("x"), v("y"), v("z"));
            if w * w + x * x + y * y + z * z > 0.5 {
                ejes = [
                    [w * w + x * x - y * y - z * z, 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
                    [2.0 * (x * y + w * z), w * w + y * y - x * x - z * z, 2.0 * (y * z - w * x)],
                    [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), w * w + z * z - x * x - y * y],
                ];
            }
        }
        if let Some(t) = hijo(pose, "translation") {
            mas = ["x", "y", "z"].map(|e| valor(t, e).unwrap_or(0.0));
        }
    }
    let limites = |que: &str, a: &str, b: &str| {
        let l = hijo(n, que)?;
        Some((valor(l, a)?, valor(l, b)?)).filter(|(a, b)| b > a)
    };
    Some(Escaneo {
        fisica: atributo("fileOffset")?,
        puntos: atributo("recordCount")?,
        campos: proto.children().filter(Nodo::is_element).map(Campo::de).collect(),
        ejes,
        mas,
        color: limites("colorLimits", "colorRedMinimum", "colorRedMaximum"),
        intensidad: limites("intensityLimits", "intensityMinimum", "intensityMaximum"),
    })
}

pub fn leer(b: &[u8], r: &mut Recoger) -> Result<(), String> {
    let pagina = u64_en(b, 40) as usize;
    if !(64..=1 << 20).contains(&pagina) {
        return Err("la cabecera del E57 esta rota".into());
    }
    let p = Paginas { b, pagina };
    let mut xml = Vec::new();
    if !p.leer(p.logica(u64_en(b, 24)), (u64_en(b, 32) as usize).min(b.len()), &mut xml) {
        return Err("al E57 le falta su indice".into());
    }
    let xml = String::from_utf8_lossy(&xml);
    let d = roxmltree::Document::parse(&xml).map_err(|e| format!("el indice del E57 no se entiende: {e}"))?;
    let escaneos: Vec<Escaneo> = hijo(d.root_element(), "data3D")
        .into_iter()
        .flat_map(|n| n.children().filter(|c| c.is_element() && c.tag_name().name() == "vectorChild"))
        .filter_map(escaneo)
        .collect();
    let reparto = r.reparto(escaneos.iter().map(|e| e.puntos).sum());
    r.blanco = 65535;
    let mut desde = 0;
    for e in &escaneos {
        puntos(&p, e, r, |i| reparto.se_queda(desde + i))?;
        desde += e.puntos;
    }
    Ok(())
}

fn puntos(p: &Paginas, e: &Escaneo, r: &mut Recoger, toca: impl Fn(u64) -> bool) -> Result<(), String> {
    let en = |n: &str| e.campos.iter().position(|c| c.nombre == n);
    let tres = |a, b, c| Some([en(a)?, en(b)?, en(c)?]);
    let recto = tres("cartesianX", "cartesianY", "cartesianZ");
    let esfera = tres("sphericalRange", "sphericalAzimuth", "sphericalElevation");
    if recto.is_none() && esfera.is_none() {
        return Ok(());
    }
    let nulo = en("cartesianInvalidState").filter(|_| recto.is_some()).or(en("sphericalInvalidState"));
    let (color, inten) = (tres("colorRed", "colorGreen", "colorBlue"), en("intensity"));
    let limites = |k: usize, l: Option<(f64, f64)>| {
        let c = &e.campos[k];
        l.or(c.menor.zip(c.mayor)).filter(|(a, b)| b > a)
    };
    let del_color = color.and_then(|c| limites(c[0], e.color)).unwrap_or((0.0, 255.0));
    let de_inten = inten.and_then(|i| limites(i, e.intensidad)).unwrap_or((0.0, 1.0));

    let mut trozo = Vec::new();
    if !p.leer(p.logica(e.fisica), 32, &mut trozo) || trozo[0] != 1 {
        return Err("a un escaneo del E57 le faltan sus puntos".into());
    }
    let mut i = p.logica(u64_en(&trozo, 16));
    // Lo que llega de cada dato y aun no se uso.
    let mut chorros: Vec<(Vec<u8>, usize)> = vec![(Vec::new(), 0); e.campos.len()];
    let mut hechos = 0;
    while hechos < e.puntos {
        if !p.leer(i, 6, &mut trozo) {
            break;
        }
        let (que, largo) = (trozo[0], usize::from(u16_en(&trozo, 2)) + 1);
        if que != 1 {
            if que > 2 {
                return Err("un paquete del E57 no se entiende".into());
            }
            i += largo;
            continue;
        }
        let cuantos = usize::from(u16_en(&trozo, 4));
        if cuantos != e.campos.len() || !p.leer(i, largo, &mut trozo) {
            return Err("un paquete del E57 esta roto".into());
        }
        i += largo;
        let mut j = 6 + cuantos * 2;
        for (k, (c, usados)) in chorros.iter_mut().enumerate() {
            // Lo ya leido, fuera (por bytes enteros).
            c.drain(..*usados / 8);
            *usados %= 8;
            let n = usize::from(u16_en(&trozo, 6 + k * 2));
            c.extend_from_slice(trozo.get(j..j + n).ok_or("un paquete del E57 esta cortado")?);
            j += n;
        }
        // Cuantos puntos enteros hay ya. (Con un dato de cero bits, siempre.)
        let hay = chorros
            .iter()
            .zip(&e.campos)
            .filter(|(_, c)| c.bits() > 0)
            .map(|((v, usados), c)| (v.len() * 8 - usados) / c.bits())
            .min()
            .unwrap_or((e.puntos - hechos) as usize)
            .min((e.puntos - hechos) as usize);
        // Los enteros pueden empezar a medio byte.
        let v = |k: usize, i: usize| {
            let (b, usados) = &chorros[k];
            if *usados == 0 { e.campos[k].leer(b, i) } else { e.campos[k].leer_desde(b, *usados, i) }
        };
        for q in 0..hay {
            if !toca(hechos + q as u64) || nulo.is_some_and(|k| v(k, q) != 0.0) {
                continue;
            }
            let c = match (recto, esfera) {
                (Some(c), _) => c.map(|k| v(k, q)),
                (_, Some(c)) => {
                    let [d, a, h] = c.map(|k| v(k, q));
                    [d * h.cos() * a.cos(), d * h.cos() * a.sin(), d * h.sin()]
                }
                _ => return Ok(()),
            };
            let de = |x: f64, (a, b): (f64, f64)| ((x - a) / (b - a)).clamp(0.0, 1.0);
            r.poner(Llega {
                p: [0, 1, 2].map(|f| e.ejes[f][0] * c[0] + e.ejes[f][1] * c[1] + e.ejes[f][2] * c[2] + e.mas[f]),
                color: color.map(|c| c.map(|k| (de(v(k, q), del_color) * 65535.0) as u16)),
                intensidad: inten.map(|k| de(v(k, q), de_inten) as f32),
                clase: None,
            });
        }
        for ((_, usados), c) in chorros.iter_mut().zip(&e.campos) {
            *usados += hay * c.bits();
        }
        hechos += hay as u64;
    }
    Ok(())
}

impl Campo {
    /// Como [`Campo::leer`], con los primeros `antes` bits ya usados.
    fn leer_desde(&self, b: &[u8], antes: usize, i: usize) -> f64 {
        let n = self.bits();
        let d = antes + i * n;
        let (byte, corre) = (d / 8, d % 8);
        let mut v = 0u128;
        for k in 0..(corre + n).div_ceil(8) {
            v |= u128::from(b.get(byte + k).copied().unwrap_or(0)) << (k * 8);
        }
        let u = (v >> corre) as u64;
        match self.dato {
            Dato::Simple => f64::from(f32::from_bits(u as u32)),
            Dato::Doble => f64::from_bits(u),
            Dato::Entero { bits, menor, por, mas } => {
                let u = if bits == 0 { 0 } else { u & (u64::MAX >> (64 - bits)) };
                (u as i64).wrapping_add(menor) as f64 * por + mas
            }
        }
    }
}
