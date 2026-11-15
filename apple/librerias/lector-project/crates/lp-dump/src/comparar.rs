//! Comparacion, como caja negra, con resultados de referencia: el volcado de un lector de confianza
//! (un JSON con tareas, recursos, asignaciones y dias laborables por archivo) y los JSON del resumen
//! para el visor producidos por otra biblioteca.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use lector_project::calendario::Calendarios;
use lector_project::json::Json;
use lector_project::{Conversion, Duracion, Proyecto, Tarea, TipoVinculo, Valor};

/// Aciertos y total de un grupo de campos.
#[derive(Default, Clone, Copy)]
struct Cuenta {
    bien: usize,
    total: usize,
}

#[derive(Default)]
struct Informe {
    /// formato -> grupo -> cuenta
    grupos: BTreeMap<String, BTreeMap<&'static str, Cuenta>>,
    /// (fallos, archivo, primeras diferencias)
    peores: Vec<(usize, String, Vec<String>)>,
    archivos: BTreeMap<String, (usize, usize)>,
}

struct Archivo<'a> {
    informe: &'a mut Informe,
    formato: String,
    fallos: usize,
    notas: Vec<String>,
}

impl Archivo<'_> {
    fn anota(&mut self, grupo: &'static str, bien: bool, detalle: impl FnOnce() -> String) {
        let c = self
            .informe
            .grupos
            .entry(self.formato.clone())
            .or_default()
            .entry(grupo)
            .or_default();
        c.total += 1;
        if bien {
            c.bien += 1;
        } else if grupo != "calendarios_listados" {
            // Los calendarios que la referencia lista de mas (eliminados, o del recurso interno) se
            // cuentan en la tabla pero no senalan al archivo.
            self.fallos += 1;
            if self.notas.len() < 400 {
                self.notas.push(format!("{grupo}: {}", detalle()));
            }
        }
    }
}

fn casi(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => (x - y).abs() <= 1e-3 * x.abs().max(y.abs()).max(1.0),
        _ => false,
    }
}

/// Los dias como los da la referencia: tambien las unidades transcurridas divididas por los
/// minutos por dia (el modelo de salida, en cambio, las pasa a dias de calendario).
fn dias_referencia(d: Duracion, conv: &Conversion) -> f64 {
    match conv.minutos_de(d.unidad) {
        Some(m) => d.valor * m / conv.minutos_dia.max(1.0),
        None => d.valor,
    }
}

fn tipo_ref(t: TipoVinculo) -> &'static str {
    match t {
        TipoVinculo::FC => "FS",
        TipoVinculo::CC => "SS",
        TipoVinculo::FF => "FF",
        TipoVinculo::CF => "SF",
    }
}

fn opt_txt(j: Option<&Json>) -> Option<String> {
    j.and_then(Json::texto).map(str::to_string)
}

fn opt_num(j: Option<&Json>) -> Option<f64> {
    j.and_then(Json::numero)
}

fn comparar_tarea(a: &mut Archivo, r: &Json, t: &Tarea, conv: &Conversion) {
    let q = format!("tarea {} «{}»", t.uid, t.nombre);
    let nula_ref = r.get("nombre").is_none_or(Json::es_nulo)
        && r.get("inicio").is_none_or(Json::es_nulo)
        && r.get("nivel").is_none_or(Json::es_nulo);
    a.anota("nula", nula_ref == t.nula, || {
        format!("{q}: ref {nula_ref} / {}", t.nula)
    });
    let id = opt_num(r.get("id")).map(|v| v as i32);
    a.anota("id", id == Some(t.id), || {
        format!("{q}: ref {id:?} / {}", t.id)
    });
    if nula_ref || t.nula {
        return;
    }
    let nombre = opt_txt(r.get("nombre")).unwrap_or_default();
    a.anota("nombre", nombre == t.nombre, || {
        format!("{q}: ref «{nombre}»")
    });
    let wbs = opt_txt(r.get("wbs"));
    // Donde la referencia no da EDT (la tarea de resumen del proyecto, o archivos de una sola
    // tarea), el modelo de salida la genera: no se cuenta como diferencia.
    a.anota("edt", wbs == t.edt || wbs.is_none(), || {
        format!("{q}: ref {wbs:?} / {:?}", t.edt)
    });
    let nivel = opt_num(r.get("nivel")).map(|v| v as i32);
    a.anota("nivel", nivel == Some(t.nivel), || {
        format!("{q}: ref {nivel:?} / {}", t.nivel)
    });
    // La referencia cuelga las tareas de primer nivel de la tarea 0; el modelo de salida no.
    let madre = opt_num(r.get("madre"))
        .map(|v| v as i32)
        .filter(|m| *m != 0);
    a.anota("madre", madre == t.madre, || {
        format!("{q}: ref {madre:?} / {:?}", t.madre)
    });
    let (ini, fin) = (opt_txt(r.get("inicio")), opt_txt(r.get("fin")));
    a.anota("inicio", ini == t.inicio.map(|f| f.to_string()), || {
        format!("{q}: ref {ini:?} / {:?}", t.inicio.map(|f| f.to_string()))
    });
    a.anota("fin", fin == t.fin.map(|f| f.to_string()), || {
        format!("{q}: ref {fin:?} / {:?}", t.fin.map(|f| f.to_string()))
    });
    let dur = opt_num(r.get("duracion_dias"));
    let mia = t.duracion.map(|d| dias_referencia(d, conv));
    a.anota("duracion", casi(dur, mia), || {
        format!("{q}: ref {dur:?} / {mia:?} ({:?})", t.duracion)
    });
    let pc = opt_num(r.get("porcentaje"));
    a.anota("porcentaje", casi(pc, t.porcentaje), || {
        format!("{q}: ref {pc:?} / {:?}", t.porcentaje)
    });
    for (clave, mio) in [
        ("hito", t.hito),
        ("resumen", t.resumen),
        ("critica", t.critica),
    ] {
        let v = r.get(clave).and_then(Json::logico).unwrap_or(false);
        let grupo: &'static str = match clave {
            "hito" => "hito",
            "resumen" => "resumen",
            _ => "critica",
        };
        a.anota(grupo, v == mio, || {
            format!("{q}: ref {v} / {mio} (holgura {:?})", t.holgura_total)
        });
    }
    let pred_ref: Vec<(i32, String, f64)> = r
        .get("predecesoras")
        .map(Json::lista)
        .unwrap_or(&[])
        .iter()
        .map(|p| {
            (
                opt_num(p.get("uid")).unwrap_or(-1.0) as i32,
                opt_txt(p.get("tipo")).unwrap_or_default(),
                opt_num(p.get("posposicion_dias")).unwrap_or(0.0),
            )
        })
        .collect();
    let mut s_ref: Vec<(i32, String)> = pred_ref.iter().map(|p| (p.0, p.1.clone())).collect();
    let mut s_mio: Vec<(i32, String)> = t
        .predecesoras
        .iter()
        .map(|v| (v.predecesora, tipo_ref(v.tipo).to_string()))
        .collect();
    s_ref.sort();
    s_mio.sort();
    a.anota("vinculos", s_ref == s_mio, || {
        format!("{q}: ref {s_ref:?} / {s_mio:?}")
    });
    for v in &t.predecesoras {
        if let Some(pr) = pred_ref
            .iter()
            .find(|p| p.0 == v.predecesora && p.1 == tipo_ref(v.tipo))
        {
            let mia = if v.posposicion.unidad.es_porcentaje() {
                v.posposicion.valor
            } else {
                dias_referencia(v.posposicion, conv)
            };
            a.anota("posposicion", casi(Some(pr.2), Some(mia)), || {
                format!(
                    "{q} <- {}: ref {} / {mia} ({:?})",
                    v.predecesora, pr.2, v.posposicion
                )
            });
        }
    }
    let lb = t.linea_base(0);
    let (li, lf) = (opt_txt(r.get("lb_inicio")), opt_txt(r.get("lb_fin")));
    let (mi, mf) = (
        lb.and_then(|l| l.inicio).map(|f| f.to_string()),
        lb.and_then(|l| l.fin).map(|f| f.to_string()),
    );
    a.anota("linea_base", li == mi && lf == mf, || {
        format!("{q}: ref {li:?}-{lf:?} / {mi:?}-{mf:?}")
    });
    // La referencia solo vuelca Text1-10 y Number1-5.
    let vacio = Json::objeto();
    let campos_ref = r.get("campos").unwrap_or(&vacio);
    let mut nombres: Vec<String> = (1..=10).map(|n| format!("Text{n}")).collect();
    nombres.extend((1..=5).map(|n| format!("Number{n}")));
    for n in nombres {
        let vr = campos_ref.get(&n);
        let vm = t.campo(&n);
        if vr.is_none() && vm.is_none() {
            continue;
        }
        let bien = match (vr, vm) {
            (Some(Json::Texto(x)), Some(Valor::Texto(y))) => x == y,
            (Some(x), Some(Valor::Numero(y))) => casi(x.numero(), Some(*y)),
            _ => false,
        };
        a.anota("campos", bien, || format!("{q} {n}: ref {vr:?} / {vm:?}"));
    }
}

fn comparar_archivo(a: &mut Archivo, r: &Json, p: &Proyecto) {
    let conv = p.propiedades.conversion;
    let vacia: [Json; 0] = [];
    let lista = |k: &str| r.get(k).map(Json::lista).unwrap_or(&vacia);
    // Tareas, por ID unico.
    let mias: HashMap<i32, &Tarea> = p.tareas.iter().map(|t| (t.uid, t)).collect();
    let mut vistos = HashSet::new();
    for tr in lista("tareas") {
        let uid = opt_num(tr.get("uid")).unwrap_or(-1.0) as i32;
        vistos.insert(uid);
        match mias.get(&uid) {
            Some(t) => {
                a.anota("tareas", true, String::new);
                comparar_tarea(a, tr, t, &conv);
            }
            None => a.anota("tareas", false, || {
                format!(
                    "falta la tarea {uid} «{}»",
                    opt_txt(tr.get("nombre")).unwrap_or_default()
                )
            }),
        }
    }
    for t in p.tareas.iter().filter(|t| !vistos.contains(&t.uid)) {
        a.anota("tareas", false, || {
            format!("sobra la tarea {} «{}» (nula {})", t.uid, t.nombre, t.nula)
        });
    }
    // Recursos (la referencia lista tambien el recurso interno sin nombre de ID unico 0).
    let mut vistos = HashSet::new();
    for rr in lista("recursos") {
        let uid = opt_num(rr.get("uid")).unwrap_or(-1.0) as i32;
        let nombre = opt_txt(rr.get("nombre"));
        if uid == 0 && nombre.is_none() {
            continue;
        }
        vistos.insert(uid);
        match p.recurso(uid) {
            Some(m) => {
                a.anota("recursos", true, String::new);
                a.anota(
                    "recurso_nombre",
                    nombre.clone().unwrap_or_default() == m.nombre,
                    || format!("recurso {uid}: ref {nombre:?} / «{}»", m.nombre),
                );
                let tipo = opt_txt(rr.get("tipo")).unwrap_or_default();
                a.anota("recurso_tipo", tipo == m.tipo.clave(), || {
                    format!(
                        "recurso {uid} «{}»: ref {tipo} / {}",
                        m.nombre,
                        m.tipo.clave()
                    )
                });
            }
            None => a.anota("recursos", false, || {
                format!("falta el recurso {uid} {nombre:?}")
            }),
        }
    }
    for m in p.recursos.iter().filter(|m| !vistos.contains(&m.uid)) {
        a.anota("recursos", false, || {
            format!("sobra el recurso {} «{}»", m.uid, m.nombre)
        });
    }
    // Asignaciones: pares (tarea, recurso) con sus unidades.
    let mut ref_asg: Vec<(i32, Option<i32>, i64)> = lista("asignaciones")
        .iter()
        .map(|x| {
            (
                opt_num(x.get("tarea")).unwrap_or(-1.0) as i32,
                opt_num(x.get("recurso"))
                    .map(|v| v as i32)
                    .filter(|v| *v != 0 || p.recurso(0).is_some()),
                (opt_num(x.get("unidades")).unwrap_or(0.0) * 100.0).round() as i64,
            )
        })
        .collect();
    let mut mias_asg: Vec<(i32, Option<i32>, i64)> = p
        .asignaciones
        .iter()
        .map(|x| {
            (
                x.tarea,
                x.recurso,
                (x.unidades.unwrap_or(0.0) * 100.0).round() as i64,
            )
        })
        .collect();
    ref_asg.sort();
    mias_asg.sort();
    let comunes = ref_asg.iter().filter(|x| mias_asg.contains(x)).count();
    for _ in 0..comunes {
        a.anota("asignaciones", true, String::new);
    }
    for x in ref_asg.iter().filter(|x| !mias_asg.contains(x)) {
        a.anota("asignaciones", false, || format!("falta {x:?}"));
    }
    for x in mias_asg.iter().filter(|x| !ref_asg.contains(x)) {
        a.anota("asignaciones", false, || format!("sobra {x:?}"));
    }
    // Calendarios: laborable o no, dia por dia, de los que ambos listan.
    let cs = Calendarios::nuevo(&p.calendarios);
    for cr in lista("calendarios") {
        let uid = opt_num(cr.get("uid")).unwrap_or(-1.0) as i32;
        let nombre = opt_txt(cr.get("nombre")).unwrap_or_default();
        if !cs.existe(uid) {
            a.anota("calendarios_listados", false, || {
                format!("la referencia lista el calendario {uid} «{nombre}»")
            });
            continue;
        }
        a.anota("calendarios_listados", true, String::new);
        let (Some(desde), Some(dias)) = (
            opt_txt(cr.get("desde")).and_then(|s| lector_project::tiempo::fecha_iso(&s)),
            opt_txt(cr.get("dias")),
        ) else {
            continue;
        };
        let mios: String = (0..dias.len() as i32)
            .map(|i| {
                if cs.horas(uid, desde.fecha.mas_dias(i)).is_empty() {
                    'N'
                } else {
                    'L'
                }
            })
            .collect();
        a.anota("calendario_dias", mios == dias, || {
            format!(
                "calendario {uid} «{nombre}» desde {}: ref {dias} / {mios}",
                desde.fecha
            )
        });
    }
}

fn imprimir(inf: &mut Informe, filtro: Option<&str>) {
    di!("\n== Aciertos por formato y grupo de campos");
    for (formato, grupos) in &inf.grupos {
        let (n, err) = inf.archivos.get(formato).copied().unwrap_or((0, 0));
        di!("\n{formato}  ({n} archivos, {err} con diferencia de error)");
        for (g, c) in grupos {
            let pc = if c.total == 0 {
                100.0
            } else {
                100.0 * c.bien as f64 / c.total as f64
            };
            di!(
                "  {g:22} {:6}/{:6}  {pc:7.3} %{}",
                c.bien,
                c.total,
                if c.bien == c.total { "" } else { "   <--" }
            );
        }
    }
    inf.peores.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    di!("\n== Archivos con diferencias: {}", inf.peores.len());
    let cuantas = if filtro.is_some() { 400 } else { 3 };
    for (n, f, notas) in inf
        .peores
        .iter()
        .take(if filtro.is_some() { 1000 } else { 40 })
    {
        di!("{n:5}  {f}");
        for x in notas.iter().take(cuantas) {
            di!("         {x}");
        }
    }
}

fn clave_formato(tipo_ref: &str, p: Option<&Proyecto>) -> String {
    match p {
        Some(p) => p.propiedades.origen.texto().to_string(),
        None => format!("({tipo_ref})"),
    }
}

/// Compara todos los archivos de un volcado de referencia.
pub fn con_oraculo(ruta: &str, filtro: Option<&str>) -> Result<(), String> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| format!("{ruta}: {e}"))?;
    let j = Json::leer(&texto).ok_or("el JSON de referencia no se entiende")?;
    let mut inf = Informe::default();
    for ar in j.get("archivos").map(Json::lista).unwrap_or(&[]) {
        let Some(f) = ar.get("ruta").and_then(Json::texto) else {
            continue;
        };
        if filtro.is_some_and(|x| !f.contains(x)) {
            continue;
        }
        let Ok(bytes) = std::fs::read(f) else {
            eprintln!("no esta {f}");
            continue;
        };
        let corto = f
            .rsplit_once("/junit/data/")
            .map(|x| x.1)
            .unwrap_or(f)
            .to_string();
        let error_ref = ar.get("error").and_then(Json::texto);
        let r = std::panic::catch_unwind(|| lector_project::leer(&bytes, Some(f)));
        let r = match r {
            Ok(r) => r,
            Err(_) => {
                inf.peores.push((usize::MAX, corto, vec!["PANICO".into()]));
                continue;
            }
        };
        let formato = clave_formato(
            ar.get("formato").and_then(Json::texto).unwrap_or("?"),
            r.as_ref().ok(),
        );
        let e = inf.archivos.entry(formato.clone()).or_default();
        e.0 += 1;
        match (&r, error_ref) {
            (Err(_), Some(_)) => {}
            (Err(mio), None) => {
                e.1 += 1;
                inf.peores.push((
                    99_999,
                    corto,
                    vec![format!("la referencia lo lee; aqui: {mio}")],
                ));
            }
            (Ok(p), Some(er)) => {
                e.1 += 1;
                inf.peores.push((
                    0,
                    corto,
                    vec![format!(
                        "la referencia da error ({er}); aqui se lee con {} tareas",
                        p.tareas.len()
                    )],
                ));
            }
            (Ok(p), None) => {
                let mut a = Archivo {
                    informe: &mut inf,
                    formato,
                    fallos: 0,
                    notas: Vec::new(),
                };
                comparar_archivo(&mut a, ar, p);
                let (fallos, notas) = (a.fallos, a.notas);
                if fallos > 0 {
                    inf.peores.push((fallos, corto, notas));
                }
            }
        }
    }
    imprimir(&mut inf, filtro);
    Ok(())
}

/// Compara el resumen para el visor con los JSON de referencia (uno por archivo, con `@` en lugar
/// de `/` en el nombre y `.json` al final; un texto que empieza por `ERROR:` es un error).
pub fn cronogramas(dir_ref: &str, dir_muestras: &str, filtro: Option<&str>) -> Result<(), String> {
    let raiz = Path::new(dir_muestras);
    let mut inf = Informe::default();
    for f in crate::archivos(raiz) {
        let rel = f
            .strip_prefix(raiz)
            .unwrap_or(&f)
            .to_string_lossy()
            .to_string();
        if filtro.is_some_and(|x| !rel.contains(x)) {
            continue;
        }
        let Ok(esperado) = std::fs::read_to_string(
            Path::new(dir_ref).join(format!("{}.json", rel.replace('/', "@"))),
        ) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&f) else {
            continue;
        };
        let r = lector_project::leer(&bytes, f.to_str());
        let formato = clave_formato(
            f.extension().and_then(|x| x.to_str()).unwrap_or("?"),
            r.as_ref().ok(),
        );
        let e = inf.archivos.entry(formato.clone()).or_default();
        e.0 += 1;
        let error_ref = esperado.strip_prefix("ERROR: ");
        match (&r, error_ref) {
            (Err(mio), Some(er)) => {
                let iguales = mio.to_string() == er;
                let mut a = Archivo {
                    informe: &mut inf,
                    formato,
                    fallos: 0,
                    notas: Vec::new(),
                };
                a.anota("mensaje_de_error", iguales, || {
                    format!("ref «{er}» / «{mio}»")
                });
                let (fallos, notas) = (a.fallos, a.notas);
                if fallos > 0 {
                    inf.peores.push((fallos, rel, notas));
                }
            }
            (Err(mio), None) => {
                e.1 += 1;
                inf.peores.push((
                    99_999,
                    rel,
                    vec![format!("la referencia lo lee; aqui: {mio}")],
                ));
            }
            (Ok(p), Some(er)) => {
                e.1 += 1;
                inf.peores.push((
                    0,
                    rel,
                    vec![format!(
                        "la referencia da error ({er}); aqui se lee con {} tareas",
                        p.tareas.len()
                    )],
                ));
            }
            (Ok(p), None) => {
                let Some(jr) = Json::leer(&esperado) else {
                    continue;
                };
                let mio = lector_project::cronograma::resumen(p);
                let mut a = Archivo {
                    informe: &mut inf,
                    formato,
                    fallos: 0,
                    notas: Vec::new(),
                };
                comparar_cronograma(&mut a, &jr, &mio);
                let (fallos, notas) = (a.fallos, a.notas);
                if fallos > 0 {
                    inf.peores.push((fallos, rel, notas));
                }
            }
        }
    }
    imprimir(&mut inf, filtro);
    Ok(())
}

fn igual_json(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Nulo, Json::Nulo) => true,
        (Json::Lista(x), Json::Lista(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| igual_json(p, q))
        }
        (x, y) if x.numero().is_some() && y.numero().is_some() => casi(x.numero(), y.numero()),
        (x, y) => x == y,
    }
}

fn comparar_cronograma(a: &mut Archivo, r: &Json, m: &Json) {
    let nulo = Json::Nulo;
    for k in ["titulo", "origen"] {
        let (x, y) = (r.get(k).unwrap_or(&nulo), m.get(k).unwrap_or(&nulo));
        a.anota(
            if k == "titulo" { "titulo" } else { "origen" },
            x == y,
            || format!("ref {x:?} / {y:?}"),
        );
    }
    let (lr, lm) = (
        r.get("libres").unwrap_or(&nulo),
        m.get("libres").unwrap_or(&nulo),
    );
    a.anota("libres", lr == lm, || {
        let s = |j: &Json| -> HashSet<String> {
            j.lista()
                .iter()
                .filter_map(|x| x.texto().map(str::to_string))
                .collect()
        };
        let (sr, sm) = (s(lr), s(lm));
        let mut sobran: Vec<_> = sm.difference(&sr).cloned().collect();
        let mut faltan: Vec<_> = sr.difference(&sm).cloned().collect();
        sobran.sort();
        faltan.sort();
        sobran.truncate(8);
        faltan.truncate(8);
        format!(
            "nulo ref {} / aqui {}; sobran {sobran:?}, faltan {faltan:?}",
            lr.es_nulo(),
            lm.es_nulo()
        )
    });
    let tr = r.get("tareas").map(Json::lista).unwrap_or(&[]);
    let tm = m.get("tareas").map(Json::lista).unwrap_or(&[]);
    let por_uid: HashMap<i64, &Json> = tm
        .iter()
        .filter_map(|t| Some((t.get("uid")?.numero()? as i64, t)))
        .collect();
    a.anota("numero_de_tareas", tr.len() == tm.len(), || {
        format!("ref {} / {}", tr.len(), tm.len())
    });
    const CLAVES: [&str; 15] = [
        "id", "codigo", "nombre", "nivel", "inicio", "fin", "dias", "avance", "hito", "resumen",
        "critica", "pred", "holgura", "costo", "vinculos",
    ];
    for (i, t) in tr.iter().enumerate() {
        let uid = t.get("uid").and_then(Json::numero).unwrap_or(-1.0) as i64;
        let Some(mia) = por_uid.get(&uid) else {
            a.anota("tareas", false, || format!("falta la tarea {uid}"));
            continue;
        };
        a.anota("tareas", true, String::new);
        a.anota(
            "orden",
            tm.get(i).and_then(|x| x.get("uid")).and_then(Json::numero) == Some(uid as f64),
            || format!("la tarea {uid} no va en el puesto {i}"),
        );
        for k in CLAVES {
            let (x, y) = (t.get(k).unwrap_or(&nulo), mia.get(k).unwrap_or(&nulo));
            a.anota(k, igual_json(x, y), || {
                format!(
                    "tarea {uid} «{}»: ref {} / {}",
                    t.get("nombre").and_then(Json::texto).unwrap_or(""),
                    x.escribir(),
                    y.escribir()
                )
            });
        }
    }
}
