//! **PCD** (Point Cloud Library): texto, binario y binario comprimido (LZF, y
//! con los datos por columnas).

use crate::bytes::{Tipo, linea, u32_en};
use crate::recoger::{Llega, Recoger};

struct Campo {
    nombre: String,
    tipo: Tipo,
    ancho: usize,
    cuantos: usize,
}

pub fn leer(b: &[u8], r: &mut Recoger) -> Result<(), String> {
    let (mut nombres, mut anchos, mut letras, mut cuentas) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut puntos, mut ancho, mut alto) = (0u64, 0u64, 1u64);
    let mut q = b;
    let forma = loop {
        if q.is_empty() {
            return Err("la cabecera del PCD no acaba".into());
        }
        let (l, sigue) = linea(q);
        q = sigue;
        let l = String::from_utf8_lossy(l).into_owned();
        let mut p = l.split_whitespace();
        let Some(que) = p.next() else { continue };
        let resto: Vec<String> = p.map(String::from).collect();
        let uno = || resto.first().and_then(|x| x.parse().ok()).unwrap_or(0);
        match que {
            "FIELDS" | "COLUMNS" => nombres = resto,
            "SIZE" => anchos = resto,
            "TYPE" => letras = resto,
            "COUNT" => cuentas = resto,
            "WIDTH" => ancho = uno(),
            "HEIGHT" => alto = uno(),
            "POINTS" => puntos = uno(),
            "DATA" => break resto.first().cloned().unwrap_or_default(),
            _ => {}
        }
    };
    let puntos = if puntos == 0 { ancho.saturating_mul(alto) } else { puntos };
    let mut campos = Vec::new();
    for (i, n) in nombres.iter().enumerate() {
        let ancho: usize = anchos.get(i).and_then(|x| x.parse().ok()).unwrap_or(4);
        let letra = letras.get(i).map_or("F", String::as_str);
        let tipo = match (letra, ancho) {
            ("F", 4) => Tipo::F32,
            ("F", 8) => Tipo::F64,
            ("U", 1) => Tipo::U8,
            ("U", 2) => Tipo::U16,
            ("U", 4) => Tipo::U32,
            ("I", 1) => Tipo::I8,
            ("I", 2) => Tipo::I16,
            ("I", 4) => Tipo::I32,
            // Uno de 8 bytes que no se usa: solo cuenta lo que ocupa.
            _ => Tipo::U8,
        };
        campos.push(Campo {
            nombre: n.to_ascii_lowercase(),
            tipo,
            ancho,
            cuantos: cuentas.get(i).and_then(|x| x.parse().ok()).unwrap_or(1),
        });
    }
    let en = |n: &str| campos.iter().position(|c| c.nombre == n);
    let (Some(x), Some(y), Some(z)) = (en("x"), en("y"), en("z")) else {
        return Err("el PCD no trae x, y, z".into());
    };
    let (rgb, inten) = (en("rgb").or(en("rgba")), en("intensity"));
    let clase = en("label").or(en("classification"));
    // El color son cuatro bytes metidos en un `float` (o en un entero).
    let color = |v: f64, t: Tipo| {
        let u = if t == Tipo::F32 { (v as f32).to_bits() } else { v as u32 };
        [(u >> 16 & 255) as u16, (u >> 8 & 255) as u16, (u & 255) as u16]
    };
    let llega = |v: &dyn Fn(usize) -> f64| Llega {
        p: [v(x), v(y), v(z)],
        color: rgb.map(|c| color(v(c), campos[c].tipo)),
        intensidad: inten.map(|i| v(i) as f32),
        clase: clase.map(|i| v(i).clamp(0.0, 255.0) as u8),
    };
    r.blanco = 255;
    // Donde empieza cada campo en un punto.
    let mut sitios = Vec::new();
    let (mut largo, mut columnas) = (0, 0);
    for c in &campos {
        sitios.push((largo, columnas));
        largo += c.ancho * c.cuantos;
        columnas += c.cuantos;
    }
    match forma.as_str() {
        "ascii" => {
            let reparto = r.reparto(puntos);
            for i in 0..puntos {
                if q.is_empty() {
                    break;
                }
                let (l, sigue) = linea(q);
                q = sigue;
                if !reparto.se_queda(i) {
                    continue;
                }
                let l = String::from_utf8_lossy(l);
                let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap_or(f64::NAN)).collect();
                if v.len() >= columnas {
                    r.poner(llega(&|k| v[sitios[k].1]));
                }
            }
        }
        "binary" => {
            let n = puntos.min((q.len() / largo.max(1)) as u64);
            let reparto = r.reparto(n);
            for i in (0..n).filter(|i| reparto.se_queda(*i)) {
                let f = &q[i as usize * largo..];
                r.poner(llega(&|k| campos[k].tipo.leer(f, sitios[k].0, false)));
            }
        }
        "binary_compressed" => {
            let (chico, grande) = (u32_en(q, 0) as usize, u32_en(q, 4) as usize);
            let d = lzf(q.get(8..).map(|x| &x[..chico.min(x.len())]).unwrap_or(&[]), grande)?;
            let n = (d.len() / largo.max(1)).min(puntos as usize);
            let reparto = r.reparto(n as u64);
            for i in (0..n).filter(|i| reparto.se_queda(*i as u64)) {
                // Primero todas las x, luego todas las y...
                r.poner(llega(&|k| {
                    let c = &campos[k];
                    c.tipo.leer(&d, sitios[k].0 * n + i * c.ancho * c.cuantos, false)
                }));
            }
        }
        otra => return Err(format!("un PCD con datos «{otra}» no se lee")),
    }
    Ok(())
}

/// LZF (libLZF): copias literales y copias de lo ya salido.
fn lzf(b: &[u8], sale: usize) -> Result<Vec<u8>, String> {
    let roto = || "el PCD comprimido esta roto".to_string();
    let mut o = Vec::with_capacity(sale.min(b.len().saturating_mul(300)));
    let mut i = 0;
    while i < b.len() {
        let c = usize::from(b[i]);
        i += 1;
        if c < 32 {
            o.extend_from_slice(b.get(i..i + c + 1).ok_or_else(roto)?);
            i += c + 1;
        } else {
            let mut n = c >> 5;
            if n == 7 {
                n += usize::from(*b.get(i).ok_or_else(roto)?);
                i += 1;
            }
            let atras = (c & 31) << 8 | usize::from(*b.get(i).ok_or_else(roto)?);
            i += 1;
            let de = o.len().checked_sub(atras + 1).ok_or_else(roto)?;
            for k in 0..n + 2 {
                o.push(o[de + k]);
            }
        }
        if o.len() > sale {
            return Err(roto());
        }
    }
    Ok(o)
}
