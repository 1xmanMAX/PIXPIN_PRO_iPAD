//! Lo de la verificacion: el JSON normalizado (el mismo esquema que escribe
//! el oraculo de rvt-rs, ver `verificacion/README.md`), la comparacion por
//! grupos de campos y los tiempos.

use lector_rvt::Revit;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// FNV-1a de 64 bits: el mismo que usa el oraculo.
pub fn fnv(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in b {
        h ^= u64::from(*x);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

pub fn expandir(rutas: &[String]) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for r in rutas.iter().filter(|r| !r.starts_with("--")) {
        let p = Path::new(r);
        if p.is_dir() {
            let mut d: Vec<PathBuf> = std::fs::read_dir(p)
                .map(|x| x.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            d.retain(|f| {
                matches!(
                    f.extension()
                        .and_then(|e| e.to_str())
                        .map(str::to_ascii_lowercase)
                        .as_deref(),
                    Some("rvt" | "rfa" | "rte" | "rft")
                )
            });
            d.sort();
            v.extend(d);
        } else {
            v.push(p.to_path_buf());
        }
    }
    v
}

/// Un archivo en el esquema del oraculo.
pub fn normalizar(ruta: &Path) -> Value {
    let t0 = Instant::now();
    let mut o = Map::new();
    o.insert("ruta".into(), json!(ruta.to_string_lossy()));
    let r = match Revit::abrir_archivo(ruta) {
        Ok(r) => r,
        Err(e) => {
            o.insert("error".into(), json!(e.to_string()));
            return Value::Object(o);
        }
    };
    let mut streams: Vec<&str> = r.flujos().iter().map(|f| f.ruta.as_str()).collect();
    streams.sort();
    o.insert("streams".into(), json!(streams));
    let i = r.info();
    o.insert("version".into(), json!(i.version));
    o.insert("build".into(), json!(i.build));
    o.insert("guid".into(), json!(i.guid));
    o.insert("locale".into(), json!(i.idioma));
    o.insert("worksharing".into(), json!(i.trabajo_compartido));
    o.insert("compartido".into(), json!(i.compartido));
    o.insert("usuario".into(), json!(i.usuario));
    o.insert("central".into(), json!(i.ruta_central));
    o.insert("ultima_ruta".into(), json!(i.ruta_guardado));
    o.insert("incrementos".into(), json!(i.incrementos));
    o.insert(
        "propiedades".into(),
        json!(
            i.propiedades
                .iter()
                .map(|(k, v)| json!([k, v]))
                .collect::<Vec<_>>()
        ),
    );
    if let Some(a) = r.familia() {
        o.insert("atom_titulo".into(), json!(a.titulo));
        o.insert("atom_id".into(), json!(a.id));
        o.insert("atom_updated".into(), json!(a.actualizado));
        o.insert("atom_omniclass".into(), json!(a.omniclass));
        o.insert(
            "atom_categorias".into(),
            json!(
                a.categorias
                    .iter()
                    .map(|c| json!([c.termino, c.esquema]))
                    .collect::<Vec<_>>()
            ),
        );
        o.insert(
            "atom_taxonomias".into(),
            json!(
                a.taxonomias
                    .iter()
                    .map(|(t, l)| json!([t, l]))
                    .collect::<Vec<_>>()
            ),
        );
    }
    if let Some(p) = r.proyecto() {
        o.insert("pi_titulo".into(), json!(p.titulo));
        o.insert("pi_updated".into(), json!(p.actualizado));
    }
    if let Ok(Some(m)) = r.miniatura() {
        o.insert("preview_len".into(), json!(m.png.len()));
        o.insert("preview_hash".into(), json!(fnv(&m.png)));
    }
    let mut parts = Vec::new();
    for p in r.particiones() {
        match r.inflar_flujo(&p.ruta) {
            Ok(d) => parts.push(json!({"nombre": p.ruta, "guardado": p.guardado, "miembros": d.fines.len(), "inflado": d.datos.len(), "hash": fnv(&d.datos)})),
            Err(e) => parts.push(json!({"nombre": p.ruta, "error": e.to_string()})),
        }
    }
    o.insert("particiones".into(), json!(parts));
    for g in [
        "Global/Latest",
        "Global/ElemTable",
        "Global/PartitionTable",
        "Formats/Latest",
        "Global/History",
        "Global/ContentDocuments",
        "Global/DocumentIncrementTable",
    ] {
        if r.flujos().iter().any(|f| f.ruta == g) {
            let (n, b, h) = match r.inflar_flujo(g) {
                Ok(d) => (d.fines.len(), d.datos.len(), fnv(&d.datos)),
                Err(_) => (0, 0, fnv(&[])),
            };
            o.insert(
                format!("inflado:{g}"),
                json!({"miembros": n, "bytes": b, "hash": h}),
            );
        }
    }
    if let Ok(t) = r.elementos() {
        let ids: Vec<u8> = t
            .elementos
            .iter()
            .flat_map(|e| e.id.to_le_bytes())
            .collect();
        let duenos: Vec<u8> = t
            .elementos
            .iter()
            .flat_map(|e| e.dueno.unwrap_or(u32::MAX).to_le_bytes())
            .collect();
        o.insert("elem_n".into(), json!(t.elementos.len()));
        o.insert("elem_ids_hash".into(), json!(fnv(&ids)));
        o.insert(
            "elem_primero".into(),
            json!(t.elementos.first().map(|e| e.id)),
        );
        o.insert(
            "elem_ultimo".into(),
            json!(t.elementos.last().map(|e| e.id)),
        );
        o.insert(
            "elem_con_dueno".into(),
            json!(t.elementos.iter().filter(|e| e.dueno.is_some()).count()),
        );
        o.insert("elem_duenos_hash".into(), json!(fnv(&duenos)));
    }
    if let Ok(e) = r.esquema() {
        o.insert("gram_n".into(), json!(e.clases.len()));
        let t: String = e
            .clases
            .iter()
            .map(|c| {
                format!(
                    "{}:{}:{}\n",
                    c.etiqueta,
                    c.nombre,
                    c.base.map_or(-1, i64::from)
                )
            })
            .collect();
        o.insert("gram_hash".into(), json!(fnv(t.as_bytes())));
        o.insert(
            "gram_plane".into(),
            json!(e.por_nombre("Plane").map(|c| c.etiqueta)),
        );
    }
    if let Ok(n) = r.niveles() {
        o.insert(
            "niveles".into(),
            json!(
                n.iter()
                    .map(|x| json!([x.id, x.nombre, x.cota_pies]))
                    .collect::<Vec<_>>()
            ),
        );
    }
    o.insert("ms".into(), json!(t0.elapsed().as_secs_f64() * 1000.0));
    Value::Object(o)
}

pub fn normalizar_rutas(rutas: &[String]) -> Value {
    Value::Array(expandir(rutas).iter().map(|p| normalizar(p)).collect())
}

#[derive(Default)]
struct Cuenta {
    bien: usize,
    total: usize,
}

struct Comparacion<'a> {
    grupos: BTreeMap<&'static str, Cuenta>,
    difs: Vec<String>,
    archivo: &'a str,
}

impl Comparacion<'_> {
    fn punto(&mut self, grupo: &'static str, campo: &str, oraculo: &Value, nuestro: &Value) {
        let c = self.grupos.entry(grupo).or_default();
        c.total += 1;
        if oraculo == nuestro {
            c.bien += 1;
        } else {
            self.difs.push(format!(
                "{} · {grupo}/{campo}: rvt-rs {oraculo} / lector-rvt {nuestro}",
                self.archivo
            ));
        }
    }
}

const GRUPOS: &[(&str, &[&str])] = &[
    ("version", &["version", "build"]),
    ("identidad", &["guid", "locale", "incrementos"]),
    (
        "worksharing",
        &["worksharing", "compartido", "usuario", "central"],
    ),
    ("rutas", &["ultima_ruta"]),
    (
        "familia",
        &[
            "atom_titulo",
            "atom_id",
            "atom_updated",
            "atom_omniclass",
            "atom_categorias",
            "atom_taxonomias",
        ],
    ),
    ("proyecto", &["pi_titulo", "pi_updated"]),
    ("miniatura", &["preview_len", "preview_hash"]),
    ("flujos", &["streams"]),
    (
        "elementos",
        &[
            "elem_n",
            "elem_ids_hash",
            "elem_primero",
            "elem_ultimo",
            "elem_con_dueno",
            "elem_duenos_hash",
        ],
    ),
    ("esquema", &["gram_n", "gram_hash", "gram_plane"]),
];

/// Compara el oraculo con lo nuestro y escribe la tasa por grupo.
pub fn comparar(oraculo: &str, detalle: bool) -> Result<(), String> {
    let t = std::fs::read_to_string(oraculo).map_err(|e| format!("{oraculo}: {e}"))?;
    let ora: Vec<Value> = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    let mut total: BTreeMap<&'static str, Cuenta> = BTreeMap::new();
    let mut difs = Vec::new();
    let (mut ms_ora, mut ms_nuestro) = (0.0, 0.0);
    for o in &ora {
        let ruta = o["ruta"].as_str().unwrap_or_default();
        let n = normalizar(Path::new(ruta));
        ms_ora += o["ms"].as_f64().unwrap_or(0.0);
        ms_nuestro += n["ms"].as_f64().unwrap_or(0.0);
        let nombre = Path::new(ruta)
            .file_name()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut c = Comparacion {
            grupos: BTreeMap::new(),
            difs: Vec::new(),
            archivo: &nombre,
        };
        c.punto(
            "lee",
            "abre",
            &json!(o.get("error").is_none()),
            &json!(n.get("error").is_none()),
        );
        for (g, campos) in GRUPOS {
            for k in *campos {
                if o.get(*k).is_some() || n.get(*k).is_some() {
                    let (a, b) = (
                        o.get(*k).unwrap_or(&Value::Null),
                        n.get(*k).unwrap_or(&Value::Null),
                    );
                    if *k == "atom_categorias" {
                        // rvt-rs deja el esquema de cada categoria en null
                        // (el XML lo trae): se comparan solo los terminos.
                        let terminos = |v: &Value| {
                            json!(
                                v.as_array()
                                    .map(|a| a.iter().map(|x| x[0].clone()).collect::<Vec<_>>())
                            )
                        };
                        c.punto(g, k, &terminos(a), &terminos(b));
                    } else {
                        c.punto(g, k, a, b);
                    }
                }
            }
        }
        // Propiedades: cada par clave/valor del oraculo.
        let nuestras: Vec<&Value> = n["propiedades"]
            .as_array()
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        for p in o["propiedades"].as_array().into_iter().flatten() {
            let esta = nuestras.contains(&p);
            c.punto(
                "propiedades",
                &p[0].to_string(),
                p,
                if esta { p } else { &Value::Null },
            );
        }
        // Particiones y flujos globales descomprimidos.
        let mias: BTreeMap<String, &Value> = n["particiones"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| (p["nombre"].as_str().unwrap_or_default().to_string(), p))
            .collect();
        for p in o["particiones"].as_array().into_iter().flatten() {
            let nom = p["nombre"].as_str().unwrap_or_default();
            let m = mias.get(nom).copied().unwrap_or(&Value::Null);
            for k in ["guardado", "miembros", "inflado", "hash"] {
                c.punto("particiones", &format!("{nom}/{k}"), &p[k], &m[k]);
            }
        }
        for (k, v) in o.as_object().into_iter().flatten() {
            if let Some(f) = k.strip_prefix("inflado:") {
                for x in ["miembros", "bytes", "hash"] {
                    c.punto("globales", &format!("{f}/{x}"), &v[x], &n[k.as_str()][x]);
                }
            }
        }
        // Niveles: los del oraculo que estan iguales; los que sobran restan.
        let on: Vec<&Value> = o["niveles"]
            .as_array()
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        let nn: Vec<&Value> = n["niveles"]
            .as_array()
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        for x in &on {
            c.punto(
                "niveles",
                &x.to_string(),
                x,
                if nn.contains(x) { x } else { &Value::Null },
            );
        }
        for x in nn.iter().filter(|x| !on.contains(x)) {
            c.punto("niveles", "sobra", &Value::Null, x);
        }
        for (g, k) in c.grupos {
            let t = total.entry(g).or_default();
            t.bien += k.bien;
            t.total += k.total;
        }
        difs.extend(c.difs);
    }
    let (mut b, mut tt) = (0, 0);
    println!("{:<14} {:>8} {:>8} {:>8}", "grupo", "bien", "total", "tasa");
    for (g, k) in &total {
        b += k.bien;
        tt += k.total;
        println!(
            "{g:<14} {:>8} {:>8} {:>7.2}%",
            k.bien,
            k.total,
            100.0 * k.bien as f64 / k.total.max(1) as f64
        );
    }
    println!(
        "{:<14} {b:>8} {tt:>8} {:>7.2}%",
        "TODO",
        100.0 * b as f64 / tt.max(1) as f64
    );
    println!(
        "archivos {} · rvt-rs {:.0} ms · lector-rvt {:.0} ms (mismas tareas)",
        ora.len(),
        ms_ora,
        ms_nuestro
    );
    if detalle {
        for d in &difs {
            println!("  {d}");
        }
    } else if !difs.is_empty() {
        println!("{} diferencias (--detalle para verlas)", difs.len());
    }
    Ok(())
}

pub fn pico_de_memoria_kb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    s.lines()
        .find(|l| l.starts_with("VmHWM:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Tiempos por tarea, la mediana de N repeticiones.
pub fn tiempos(args: &[String]) {
    let rep = args
        .iter()
        .position(|a| a == "--repeticiones")
        .and_then(|i| args.get(i + 1))
        .and_then(|x| x.parse().ok())
        .unwrap_or(5usize);
    let rutas: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|(i, a)| !a.starts_with("--") && !(*i > 0 && args[i - 1] == "--repeticiones"))
        .map(|(_, a)| a.clone())
        .collect();
    let med = |f: &mut dyn FnMut()| {
        let mut v: Vec<f64> = (0..rep)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    println!(
        "{:<34} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "archivo (ms, mediana)", "MB", "abrir", "miniat.", "elem.", "indexar", "niveles"
    );
    for p in expandir(&rutas) {
        let mb = std::fs::metadata(&p)
            .map(|m| m.len() as f64 / 1e6)
            .unwrap_or(0.0);
        let abrir = med(&mut || {
            let _ = Revit::abrir_archivo(&p);
        });
        let Ok(r) = Revit::abrir_archivo(&p) else {
            continue;
        };
        let mini = med(&mut || {
            let _ = r.miniatura();
        });
        let elem = med(&mut || {
            let _ = r.elementos();
        });
        let ix = med(&mut || {
            let _ = r.indexar_particiones();
        });
        let niv = med(&mut || {
            let _ = r.niveles();
        });
        println!(
            "{:<34} {mb:>9.2} {abrir:>9.2} {mini:>9.2} {elem:>9.2} {ix:>9.1} {niv:>9.1}",
            p.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    if let Some(kb) = pico_de_memoria_kb() {
        println!("pico de memoria del proceso: {:.1} MB", kb as f64 / 1024.0);
    }
}
