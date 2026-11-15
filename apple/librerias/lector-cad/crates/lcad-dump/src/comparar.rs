//! La comparacion con el oraculo: dos ficheros de lineas JSON (una por
//! plano, el formato de `--resumen`) y la tasa de aciertos por version.
//!
//! - **tipos**: por plano y tipo de entidad del espacio modelo,
//!   suma de min(a, b) / suma de max(a, b).
//! - **capas**: nombres en comun / nombres en la union; y de las comunes,
//!   cuantas coinciden en color, apagada, congelada y grosor.
//! - **extension**: $EXTMIN/$EXTMAX iguales (a 1e-6 de la diagonal).
//! - **geometria**: las firmas (tipo + coordenadas redondeadas a 0,01) en
//!   comun / las del mayor de los dos.
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::Value;

fn cargar(p: &Path) -> Result<HashMap<String, Value>, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut m = HashMap::new();
    for l in t.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(l).map_err(|e| e.to_string())?;
        if let Some(a) = v.get("archivo").and_then(Value::as_str) {
            m.insert(a.to_string(), v);
        }
    }
    Ok(m)
}

#[derive(Default)]
struct Cuenta {
    planos: usize,
    leidos: usize,
    oraculo_falla: usize,
    tipos: (f64, f64),
    capas: (f64, f64),
    props: (f64, f64),
    ext: (f64, f64),
    firmas: (f64, f64),
    ms_nuestro: f64,
    ms_oraculo: f64,
}

fn tasa(p: (f64, f64)) -> String {
    if p.1 == 0.0 {
        "  -   ".into()
    } else {
        format!("{:5.1}%", 100.0 * p.0 / p.1)
    }
}

/// El numero de un bloque anonimo (`*U12`) lo pone cada lector a su manera:
/// en las firmas se quita.
fn sin_numero_anonimo(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    let mut it = s.split(' ');
    if let (Some(t), Some(b)) = (it.next(), it.next()) {
        r.push_str(t);
        r.push(' ');
        if t == "INSERT" && b.starts_with('*') && b.len() > 2 {
            let letra = b.get(..2).unwrap_or(b);
            if b.get(2..)
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
            {
                r.push_str(letra);
            } else {
                r.push_str(b);
            }
        } else {
            r.push_str(b);
        }
        for x in it {
            r.push(' ');
            r.push_str(x);
        }
        return r;
    }
    s.to_string()
}

fn multiconjunto(v: Option<&Value>) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    if let Some(a) = v.and_then(Value::as_array) {
        for s in a.iter().filter_map(Value::as_str) {
            *m.entry(sin_numero_anonimo(s)).or_default() += 1;
        }
    }
    m
}

pub fn comparar(oraculo: &Path, nuestro: &Path) -> Result<(), String> {
    let o = cargar(oraculo)?;
    let n = cargar(nuestro)?;
    let mut por_version: BTreeMap<String, Cuenta> = BTreeMap::new();
    let mut peores: Vec<(f64, String)> = Vec::new();
    let mut archivos: Vec<&String> = o.keys().collect();
    archivos.sort();
    for a in archivos {
        let (Some(vo), Some(vn)) = (o.get(a), n.get(a)) else {
            continue;
        };
        let version = vo
            .get("version")
            .and_then(Value::as_str)
            .or_else(|| vn.get("version").and_then(Value::as_str))
            .unwrap_or("?")
            .to_string();
        let tipo = if a.to_lowercase().ends_with(".dxf") {
            if a.contains("-bin") {
                "DXFB"
            } else {
                "DXF"
            }
        } else {
            "DWG"
        };
        let c = por_version.entry(format!("{tipo} {version}")).or_default();
        c.planos += 1;
        if vo.get("error").is_some() {
            c.oraculo_falla += 1;
            if vn.get("error").is_none() {
                c.leidos += 1;
            }
            continue;
        }
        if vn.get("error").is_some() {
            peores.push((0.0, format!("{a}: {}", vn["error"])));
            c.tipos.1 += 1.0;
            c.firmas.1 += 1.0;
            c.capas.1 += 1.0;
            c.ext.1 += 1.0;
            continue;
        }
        c.leidos += 1;
        c.ms_nuestro += vn.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
        c.ms_oraculo += vo.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
        // Tipos.
        let to = vo.get("tipos").and_then(Value::as_object);
        let tn = vn.get("tipos").and_then(Value::as_object);
        let mut claves: Vec<&String> = to.map(|m| m.keys().collect()).unwrap_or_default();
        if let Some(m) = tn {
            claves.extend(m.keys());
        }
        claves.sort();
        claves.dedup();
        let (mut mn, mut mx) = (0.0, 0.0);
        let mut difs = Vec::new();
        for k in claves {
            let x = to
                .and_then(|m| m.get(k))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let y = tn
                .and_then(|m| m.get(k))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            mn += x.min(y);
            mx += x.max(y);
            if x != y {
                difs.push(format!("{k} {x}/{y}"));
            }
        }
        c.tipos.0 += mn;
        c.tipos.1 += mx;
        // Capas.
        let co = vo.get("capas").and_then(Value::as_object);
        let cn = vn.get("capas").and_then(Value::as_object);
        if let (Some(co), Some(cn)) = (co, cn) {
            let lower = |m: &serde_json::Map<String, Value>| -> HashMap<String, Value> {
                m.iter()
                    .map(|(k, v)| (k.to_lowercase(), v.clone()))
                    .collect()
            };
            let (co, cn) = (lower(co), lower(cn));
            let comunes: Vec<&String> = co.keys().filter(|k| cn.contains_key(*k)).collect();
            let union = co.len() + cn.len() - comunes.len();
            c.capas.0 += comunes.len() as f64;
            c.capas.1 += union as f64;
            for k in comunes {
                let (x, y) = (&co[k], &cn[k]);
                for campo in ["color", "apagada", "congelada", "grosor"] {
                    c.props.1 += 1.0;
                    if x.get(campo) == y.get(campo) {
                        c.props.0 += 1.0;
                    } else if difs.len() < 12 {
                        difs.push(format!("capa {k}.{campo} {}/{}", x[campo], y[campo]));
                    }
                }
            }
        }
        // Extension.
        let eo = vo.get("extension").and_then(Value::as_array);
        let en = vn.get("extension").and_then(Value::as_array);
        if let Some(eo) = eo {
            let f = |v: &Vec<Value>| -> Vec<f64> { v.iter().filter_map(Value::as_f64).collect() };
            let eo = f(eo);
            let util = eo.len() == 4 && eo.iter().all(|v| v.abs() < 1e19);
            if util {
                c.ext.1 += 1.0;
                if let Some(en) = en.map(f) {
                    let diag = ((eo[2] - eo[0]).powi(2) + (eo[3] - eo[1]).powi(2))
                        .sqrt()
                        .max(1e-9);
                    if en.len() == 4
                        && eo
                            .iter()
                            .zip(&en)
                            .all(|(a, b)| (a - b).abs() <= diag * 1e-6)
                    {
                        c.ext.0 += 1.0;
                    } else {
                        difs.push(format!("extension {eo:?}/{en:?}"));
                    }
                } else {
                    difs.push("extension -/null".into());
                }
            }
        }
        // Firmas.
        let fo = multiconjunto(vo.get("firmas"));
        let fnn = multiconjunto(vn.get("firmas"));
        let comun: usize = fo
            .iter()
            .map(|(k, x)| (*x).min(*fnn.get(k).unwrap_or(&0)))
            .sum();
        let total = fo.values().sum::<usize>().max(fnn.values().sum::<usize>());
        c.firmas.0 += comun as f64;
        c.firmas.1 += total as f64;
        let nota = if total == 0 {
            1.0
        } else {
            comun as f64 / total as f64
        };
        if nota < 0.999 || !difs.is_empty() {
            peores.push((
                nota,
                format!("{a} ({:.1}%): {}", nota * 100.0, difs.join(", ")),
            ));
        }
    }
    println!(
        "{:<12} {:>6} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>10} {:>10}",
        "version",
        "planos",
        "leidos",
        "tipos",
        "capas",
        "props",
        "ext",
        "geom",
        "ms nuestro",
        "ms oraculo"
    );
    for (v, c) in &por_version {
        println!(
            "{:<12} {:>6} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>10.1} {:>10.1}{}",
            v,
            c.planos,
            c.leidos,
            tasa(c.tipos),
            tasa(c.capas),
            tasa(c.props),
            tasa(c.ext),
            tasa(c.firmas),
            c.ms_nuestro,
            c.ms_oraculo,
            if c.oraculo_falla > 0 {
                format!("  (el oraculo no lee {})", c.oraculo_falla)
            } else {
                String::new()
            }
        );
    }
    peores.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !peores.is_empty() {
        println!("\nCon diferencias:");
        for (_, p) in peores.iter().take(40) {
            println!("  {p}");
        }
    }
    Ok(())
}
