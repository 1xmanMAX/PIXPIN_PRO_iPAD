//! La comparacion con otro lector (por su JSON, ver `verificacion/README.md`)
//! y los tiempos.
//!
//! El JSON del otro lector, por archivo:
//! `{"archivo": ruta, "ms": n, "elementos": [{"id", "tipo", "tris", "caja": [6]}],
//!   "niveles": [{"id", "nombre", "cota"}], "nivel_de": {"id": nivel}}`,
//! dentro de `{"archivos": [...]}`. Las cajas en metros, en el mundo.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use lector_ifc::{Modelo, Opciones};
use serde_json::{Value, json};

/// Lo nuestro en el formato de comparacion.
pub fn normalizado(m: &Modelo<'_>, op: &Opciones) -> Value {
    let est = m.estructura();
    let mut elementos = Vec::new();
    let mut nivel_de = serde_json::Map::new();
    m.geometria(op, |g| {
        if g.triangulos == 0 {
            return;
        }
        if let Some(p) = g.planta {
            nivel_de.insert(g.id.to_string(), json!(p));
        }
        elementos.push(json!({
            "id": g.id, "tipo": g.tipo, "tris": g.triangulos, "caja": g.caja, "area": area(&g),
        }));
    });
    let niveles: Vec<Value> = est
        .plantas
        .iter()
        .map(|p| json!({"id": p.id, "nombre": p.nombre, "cota": p.cota}))
        .collect();
    json!({"elementos": elementos, "niveles": niveles, "nivel_de": nivel_de})
}

/// La superficie de un elemento en el mundo (m²): no depende del marco.
fn area(g: &lector_ifc::GeometriaElemento) -> f64 {
    let mut s = 0.0;
    for i in &g.instancias {
        let m = &i.matriz;
        let p = |k: u32| -> [f64; 3] {
            let k = k as usize * 3;
            let (x, y, z) = (
                f64::from(i.malla.posiciones[k]),
                f64::from(i.malla.posiciones[k + 1]),
                f64::from(i.malla.posiciones[k + 2]),
            );
            [
                m[0] * x + m[4] * y + m[8] * z + m[12],
                m[1] * x + m[5] * y + m[9] * z + m[13],
                m[2] * x + m[6] * y + m[10] * z + m[14],
            ]
        };
        for t in i.malla.indices.chunks_exact(3) {
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let x = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            s += 0.5 * (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
        }
    }
    s
}

/// Las cajas iguales (1 % de la diagonal o 1 cm).
fn caja_bien(a: &Value, b: &Value) -> bool {
    match (caja(&a["caja"]), caja(&b["caja"])) {
        (Some(x), Some(y)) => {
            let diag =
                ((x[3] - x[0]).powi(2) + (x[4] - x[1]).powi(2) + (x[5] - x[2]).powi(2)).sqrt();
            let tol = (0.01 * diag).max(0.01);
            (0..6).all(|k| (x[k] - y[k]).abs() <= tol)
        }
        _ => false,
    }
}

/// Los elementos de un JSON, sin los huecos (aqui se restan y no se entregan).
fn elementos(v: &Value) -> HashMap<u64, Value> {
    v["elementos"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter(|e| {
                    !e["tipo"]
                        .as_str()
                        .unwrap_or("")
                        .to_ascii_uppercase()
                        .starts_with("IFCOPENING")
                })
                .filter_map(|e| Some((e["id"].as_u64()?, e.clone())))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Default)]
struct Cuentas {
    en_sitio: usize,
    areas_bien: usize,
    areas_comparadas: usize,
    archivos: usize,
    errores_nuestros: Vec<String>,
    // elementos
    comunes: usize,
    solo_oraculo: usize,
    solo_nuestros: usize,
    // por tipo
    tipo_min: usize,
    tipo_max: usize,
    // cajas y triangulos de los comunes
    cajas_bien: usize,
    tris_bien: usize,
    tris_oraculo: usize,
    tris_nuestros: usize,
    // niveles
    niveles_oraculo: usize,
    niveles_bien: usize,
    nivel_de_comunes: usize,
    nivel_de_bien: usize,
    ms_oraculo: f64,
    ms_nuestros: f64,
    tipos_que_faltan: BTreeMap<String, usize>,
    tipos_de_mas: BTreeMap<String, usize>,
}

fn pct(a: usize, b: usize) -> String {
    if b == 0 {
        "—".into()
    } else {
        format!("{:.1} %", a as f64 * 100.0 / b as f64)
    }
}

fn caja(v: &Value) -> Option<[f64; 6]> {
    let a = v.as_array()?;
    let mut c = [0.0; 6];
    for (k, x) in c.iter_mut().enumerate() {
        *x = a.get(k)?.as_f64()?;
    }
    Some(c)
}

pub fn comparar(oraculo: &str, rutas: &[String]) -> Result<(), String> {
    let texto = std::fs::read_to_string(oraculo).map_err(|e| format!("{oraculo}: {e}"))?;
    let o: Value = serde_json::from_str(&texto).map_err(|e| format!("{oraculo}: {e}"))?;
    let por_ruta: HashMap<String, &Value> = o["archivos"]
        .as_array()
        .ok_or("el oraculo no tiene «archivos»")?
        .iter()
        .filter_map(|a| Some((a["archivo"].as_str()?.to_owned(), a)))
        .collect();
    let mut c = Cuentas::default();
    let mut peores: Vec<(f64, String)> = Vec::new();
    let rutas: Vec<String> = if rutas.is_empty() {
        let mut v: Vec<String> = por_ruta.keys().cloned().collect();
        v.sort();
        v
    } else {
        rutas.to_vec()
    };
    for ruta in &rutas {
        let Some(or) = por_ruta.get(ruta) else {
            continue;
        };
        if !or["error"].is_null() {
            continue;
        }
        let bytes = std::fs::read(ruta).map_err(|e| format!("{ruta}: {e}"))?;
        let t = Instant::now();
        let m = match Modelo::abrir_archivo(&bytes) {
            Ok(m) => m,
            Err(e) => {
                c.errores_nuestros.push(format!("{ruta}: {e}"));
                continue;
            }
        };
        // El otro lector da las coordenadas en el mundo en unos archivos y
        // relativas al sitio en otros: se compara en el marco que coincide.
        let mundo = normalizado(&m, &Opciones::default());
        c.ms_nuestros += t.elapsed().as_secs_f64() * 1000.0;
        c.ms_oraculo += or["ms"].as_f64().unwrap_or(0.0);
        c.archivos += 1;
        let sitio = normalizado(
            &m,
            &Opciones {
                relativo_al_sitio: true,
                ..Opciones::default()
            },
        );
        let eo = elementos(or);
        let bien = |e: &HashMap<u64, Value>| {
            eo.iter()
                .filter(|(k, a)| e.get(k).is_some_and(|b| caja_bien(a, b)))
                .count()
        };
        let (em, es) = (elementos(&mundo), elementos(&sitio));
        let nuestro = if bien(&es) > bien(&em) {
            c.en_sitio += 1;
            sitio
        } else {
            mundo
        };
        let en = elementos(&nuestro);
        let mut comunes_archivo = 0;
        let mut bien_archivo = 0;
        for (id, a) in &eo {
            match en.get(id) {
                Some(b) => {
                    c.comunes += 1;
                    comunes_archivo += 1;
                    let (ta, tb) = (
                        a["tris"].as_u64().unwrap_or(0),
                        b["tris"].as_u64().unwrap_or(0),
                    );
                    c.tris_oraculo += ta as usize;
                    c.tris_nuestros += tb as usize;
                    let r = tb as f64 / (ta as f64).max(1.0);
                    if (0.67..=1.5).contains(&r) {
                        c.tris_bien += 1;
                    }
                    if caja_bien(a, b) {
                        c.cajas_bien += 1;
                        bien_archivo += 1;
                    }
                    if let (Some(x), Some(y)) = (a["area"].as_f64(), b["area"].as_f64()) {
                        c.areas_comparadas += 1;
                        if (x - y).abs() <= 0.05 * x.max(y) + 1e-6 {
                            c.areas_bien += 1;
                        }
                    }
                }
                None => {
                    c.solo_oraculo += 1;
                    let t = a["tipo"].as_str().unwrap_or("").to_ascii_uppercase();
                    *c.tipos_que_faltan.entry(t).or_default() += 1;
                }
            }
        }
        let mut de_mas = 0;
        for (id, b) in &en {
            if !eo.contains_key(id) {
                de_mas += 1;
                c.solo_nuestros += 1;
                let t = b["tipo"].as_str().unwrap_or("").to_ascii_uppercase();
                *c.tipos_de_mas.entry(t).or_default() += 1;
            }
        }
        // Por tipo.
        let conteo = |e: &HashMap<u64, Value>| -> HashMap<String, usize> {
            let mut m = HashMap::new();
            for v in e.values() {
                *m.entry(v["tipo"].as_str().unwrap_or("").to_ascii_uppercase())
                    .or_default() += 1;
            }
            m
        };
        let (co, cn) = (conteo(&eo), conteo(&en));
        let tipos: HashSet<&String> = co.keys().chain(cn.keys()).collect();
        for t in tipos {
            let (a, b) = (
                co.get(t).copied().unwrap_or(0),
                cn.get(t).copied().unwrap_or(0),
            );
            c.tipo_min += a.min(b);
            c.tipo_max += a.max(b);
        }
        // Niveles.
        let niveles = |v: &Value| -> Vec<(u64, String, f64)> {
            v["niveles"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter_map(|n| {
                            Some((
                                n["id"].as_u64()?,
                                n["nombre"].as_str()?.to_owned(),
                                n["cota"].as_f64()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let (no, nn) = (niveles(or), niveles(&nuestro));
        c.niveles_oraculo += no.len();
        for (id, nombre, cota) in &no {
            if nn
                .iter()
                .any(|(i, n, z)| i == id && n == nombre && (z - cota).abs() < 1e-3)
            {
                c.niveles_bien += 1;
            }
        }
        if let (Some(a), Some(b)) = (or["nivel_de"].as_object(), nuestro["nivel_de"].as_object()) {
            for (k, v) in a {
                if let Some(w) = b.get(k) {
                    c.nivel_de_comunes += 1;
                    if v == w {
                        c.nivel_de_bien += 1;
                    }
                }
            }
        }
        let total = eo.len().max(en.len()).max(1);
        let nota = (bien_archivo as f64) / total as f64;
        peores.push((
            nota,
            format!(
                "{ruta}: {comunes_archivo}/{} comunes, {bien_archivo} cajas bien, {de_mas} de mas",
                eo.len()
            ),
        ));
    }
    peores.sort_by(|a, b| a.0.total_cmp(&b.0));
    if std::env::var_os("LIFC_TODOS").is_some() {
        for (_, l) in &peores {
            println!("  {l}");
        }
    }
    let union = c.comunes + c.solo_oraculo + c.solo_nuestros;
    println!("archivos comparados: {}", c.archivos);
    for e in &c.errores_nuestros {
        println!("  no se pudo abrir: {e}");
    }
    println!(
        "elementos con geometria: {} comunes, {} solo en el oraculo, {} solo nuestros → coincidencia {}",
        c.comunes,
        c.solo_oraculo,
        c.solo_nuestros,
        pct(c.comunes, union)
    );
    println!("conteo por tipo: {}", pct(c.tipo_min, c.tipo_max));
    println!(
        "(comparados en el marco del sitio: {} archivos; en el del mundo: el resto)",
        c.en_sitio
    );
    println!(
        "superficie de cada elemento (±5 %): {}",
        pct(c.areas_bien, c.areas_comparadas)
    );
    println!(
        "cajas (tolerancia 1 % de la diagonal o 1 cm): {}",
        pct(c.cajas_bien, c.comunes)
    );
    println!(
        "triangulos (entre 0,67x y 1,5x): {}; en total {} nuestros / {} del oraculo",
        pct(c.tris_bien, c.comunes),
        c.tris_nuestros,
        c.tris_oraculo
    );
    println!(
        "plantas (id, nombre y cota): {}",
        pct(c.niveles_bien, c.niveles_oraculo)
    );
    println!(
        "planta de cada elemento: {}",
        pct(c.nivel_de_bien, c.nivel_de_comunes)
    );
    println!(
        "tiempo total: {:.0} ms nuestros, {:.0} ms del oraculo",
        c.ms_nuestros, c.ms_oraculo
    );
    if !c.tipos_que_faltan.is_empty() {
        println!("faltan (por tipo): {:?}", c.tipos_que_faltan);
    }
    if !c.tipos_de_mas.is_empty() {
        println!("de mas (por tipo): {:?}", c.tipos_de_mas);
    }
    println!("peores archivos:");
    for (_, l) in peores.iter().take(12) {
        println!("  {l}");
    }
    Ok(())
}

fn archivos(rutas: &[String]) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut pila: Vec<std::path::PathBuf> = rutas.iter().map(Into::into).collect();
    while let Some(p) = pila.pop() {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                pila.extend(rd.flatten().map(|e| e.path()));
            }
        } else {
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "ifc" || ext == "ifczip" {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// El pico de memoria residente del proceso (Linux), en MB.
fn pico_mb() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let l = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: f64 = l.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024.0)
}

pub fn tiempos(rutas: &[String], rep: usize, hilos: usize) {
    let op = Opciones {
        hilos,
        ..Opciones::default()
    };
    let (mut total_mb, mut total_s) = (0.0, 0.0);
    for p in archivos(rutas) {
        let Ok(bytes) = std::fs::read(&p) else {
            continue;
        };
        let mb = bytes.len() as f64 / 1e6;
        let (mut ab, mut es, mut ge) = (f64::MAX, f64::MAX, f64::MAX);
        let mut tris = 0;
        let mut ok = true;
        for _ in 0..rep.max(1) {
            let t = Instant::now();
            let Ok(m) = Modelo::abrir_archivo(&bytes) else {
                ok = false;
                break;
            };
            ab = ab.min(t.elapsed().as_secs_f64());
            let t = Instant::now();
            let _ = m.estructura();
            es = es.min(t.elapsed().as_secs_f64());
            let t = Instant::now();
            // Con `LIFC_RETENER`, se guardan todas las mallas (como un visor).
            let mut todo = Vec::new();
            let retener = std::env::var_os("LIFC_RETENER").is_some();
            let r = m.geometria(&op, |g| {
                if retener {
                    todo.push(g);
                }
            });
            std::hint::black_box(&todo);
            ge = ge.min(t.elapsed().as_secs_f64());
            tris = r.triangulos;
        }
        if !ok {
            println!("{}: no se pudo abrir", p.display());
            continue;
        }
        total_mb += mb;
        total_s += ab + es + ge;
        println!(
            "{:>8.2} MB  abrir {:>8.1} ms ({:>6.0} MB/s)  estructura {:>7.1} ms  geometria {:>8.1} ms  {:>9} triangulos  {}",
            mb,
            ab * 1000.0,
            mb / ab.max(1e-9),
            es * 1000.0,
            ge * 1000.0,
            tris,
            p.display()
        );
    }
    println!("total: {total_mb:.1} MB en {:.2} s", total_s);
    if let Some(p) = pico_mb() {
        println!("pico de memoria: {p:.0} MB");
    }
}
