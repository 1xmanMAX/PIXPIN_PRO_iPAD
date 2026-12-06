//! **ETABS en texto** (`.e2k` y su copia de seguridad `.$et`). El archivo va por apartados que empiezan con
//! `$ NOMBRE` y renglones de palabras (lo de entre comillas, una sola):
//!
//! ```text
//! $ CONTROLS
//!   UNITS  "N"  "MM"  "C"
//! $ STORIES - IN SEQUENCE FROM TOP
//!   STORY "Story2"  HEIGHT 3000
//!   STORY "Story1"  HEIGHT 3000
//!   STORY "Base"  ELEV 0
//! $ POINT COORDINATES
//!   POINT "1"  0 0            (en planta; un tercer número es lo que baja respecto del piso)
//! $ LINE CONNECTIVITIES
//!   LINE  "C1"  COLUMN  "1"  "1"  1     (el último número: cuántos pisos más abajo está el primer punto)
//!   LINE  "B1"  BEAM  "1"  "2"  0
//! $ AREA CONNECTIVITIES
//!   AREA "F1"  FLOOR  4  "1" "2" "3" "4"  0 0 0 0   (y cuántos pisos más abajo está cada punto)
//! $ LINE ASSIGNS
//!   LINEASSIGN  "C1"  "Story1"  SECTION "C50X50"  ANG 0  CARDINALPT 8
//! ```
//!
//! Los puntos, las líneas y las áreas son **en planta**: cada `…ASSIGN` con su piso pone el objeto en ese piso.
//! Una línea o un área sin ninguna asignación no existe en el modelo (ETABS no la escribe).

use std::collections::HashMap;

use crate::csi_tablas::{aproximar, rejilla};
use crate::modelo::*;
use crate::secciones;
use crate::texto::{numero, palabras};
use crate::unidades::Unidades;

/// Si el texto parece un `.e2k`.
pub fn parece(texto: &str) -> bool {
    let mut apartados = 0;
    for l in texto.lines().take(300) {
        let t = l.trim_start();
        if t.starts_with("$ ") {
            let u = t.to_ascii_uppercase();
            if u.contains("PROGRAM INFORMATION")
                || u.contains("STORIES")
                || u.contains("POINT COORDINATES")
                || u.contains("CONTROLS")
            {
                return true;
            }
            apartados += 1;
        }
        if t.to_ascii_uppercase().starts_with("PROGRAM") && t.to_ascii_uppercase().contains("ETABS")
        {
            return true;
        }
    }
    apartados >= 3
}

struct Linea {
    nombre: String,
    tipo: TipoBarra,
    i: String,
    j: String,
    /// Cuántos pisos más abajo está el punto i.
    baja: i64,
}

struct AreaE {
    nombre: String,
    tipo: TipoArea,
    puntos: Vec<String>,
    bajan: Vec<i64>,
}

/// **Lee un `.e2k`.**
pub fn leer(texto: &str) -> ModeloEstructural {
    let mut m = ModeloEstructural::nuevo(Formato::Etabs);
    let mut apartado = String::new();
    // Los pisos, de arriba abajo como vienen: (nombre, altura, cota).
    let mut pisos_arriba: Vec<(String, Option<f64>, Option<f64>)> = Vec::new();
    let mut puntos: HashMap<String, ([f64; 2], f64)> = HashMap::new();
    let mut lineas: Vec<Linea> = Vec::new();
    let mut areas: Vec<AreaE> = Vec::new();
    let mut asigna_lineas: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut asigna_areas: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut asigna_puntos: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut cargas: Vec<(char, String, String, Vec<String>)> = Vec::new();
    let mut xs: Vec<(String, f64)> = Vec::new();
    let mut ys: Vec<(String, f64)> = Vec::new();
    let mut tabla_patrones =
        Tabla::nueva("LOAD PATTERNS", "caso", &["Name", "Type", "Self weight"]);
    let mut tabla_casos = Tabla::nueva("LOAD CASES", "caso", &["Name", "Definition"]);
    let mut tabla_diafragmas = Tabla::nueva("DIAPHRAGMS", "definicion", &["Name", "Type"]);
    let mut tabla_combos =
        Tabla::nueva("LOAD COMBINATIONS", "combinacion", &["Name", "Definition"]);
    let mut tabla_cargas = Tabla::nueva(
        "OBJECT LOADS",
        "carga",
        &["Object", "Story", "Kind", "Pattern", "Definition"],
    );
    let mut raros = 0usize;

    for linea in texto.lines() {
        let t = linea.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(r) = t.strip_prefix('$') {
            apartado = r.trim().to_ascii_uppercase();
            continue;
        }
        let w = palabras(t);
        if w.is_empty() {
            continue;
        }
        let clave = w[0].to_ascii_uppercase();
        let num = |k: usize| w.get(k).and_then(|s| numero(s));
        // El valor que sigue a una palabra («D 500»).
        let tras = |palabra: &str| -> Option<&str> {
            w.iter()
                .position(|x| x.eq_ignore_ascii_case(palabra))
                .and_then(|k| w.get(k + 1))
                .map(String::as_str)
        };
        match clave.as_str() {
            "PROGRAM" => {
                let p = w.get(1).cloned().unwrap_or_default();
                let v = tras("VERSION").unwrap_or("");
                m.programa = Some(format!("{p} {v}").trim().to_string());
            }
            "UNITS" => {
                let mut u = Unidades::desconocidas();
                for x in &w[1..] {
                    u.tomar(x);
                }
                m.unidades = u;
            }
            "TITLE1" | "TITLE2" if m.titulo.is_none() => {
                m.titulo = w.get(1).filter(|s| !s.trim().is_empty()).cloned();
            }
            "STORY" => {
                let n = w.get(1).cloned().unwrap_or_default();
                pisos_arriba.push((
                    n,
                    tras("HEIGHT").and_then(numero),
                    tras("ELEV").and_then(numero),
                ));
            }
            "GRID" => {
                let (Some(l), Some(d), Some(c)) =
                    (tras("LABEL"), tras("DIR"), tras("COORD").and_then(numero))
                else {
                    continue;
                };
                if d.eq_ignore_ascii_case("X") {
                    xs.push((l.into(), c));
                } else if d.eq_ignore_ascii_case("Y") {
                    ys.push((l.into(), c));
                }
            }
            "MATERIAL" => {
                let Some(n) = w.get(1) else { continue };
                if m.material(n).is_none() {
                    m.materiales.push(Material {
                        nombre: n.clone(),
                        tipo: None,
                        propiedades: Vec::new(),
                    });
                }
                let mat = m
                    .materiales
                    .iter_mut()
                    .find(|x| x.nombre.eq_ignore_ascii_case(n))
                    .unwrap();
                let mut k = 2;
                while k + 1 < w.len() {
                    let (a, b) = (w[k].to_ascii_uppercase(), w[k + 1].clone());
                    if (a == "TYPE" || a == "DESIGNTYPE")
                        && mat
                            .tipo
                            .as_deref()
                            .is_none_or(|t| t.eq_ignore_ascii_case("isotropic"))
                    {
                        mat.tipo = Some(b.clone());
                    }
                    if !mat.propiedades.iter().any(|(x, _)| *x == a) {
                        mat.propiedades.push((a, b));
                    }
                    k += 2;
                }
            }
            "FRAMESECTION" => {
                let Some(n) = w.get(1).cloned() else { continue };
                if m.seccion(&n).is_some() {
                    continue;
                }
                let forma_texto = tras("SHAPE").unwrap_or("").to_string();
                let g = |p: &str| tras(p).and_then(numero).unwrap_or(0.0);
                let (h, b, tf, tw) = (g("D"), g("B"), g("TF"), g("TW"));
                let (bb, tfb) = (g("BB").max(g("B2")), g("TFB").max(g("TF2")));
                let mut forma = secciones::de_csi(&forma_texto, h, b, tf, tw, bb, tfb);
                let mut aproximada = false;
                if !forma.valida()
                    && let Some(f) =
                        aproximar(&forma_texto, &m.unidades).or_else(|| aproximar(&n, &m.unidades))
                {
                    forma = f;
                    aproximada = true;
                }
                let mut propiedades = Vec::new();
                let mut k = 2;
                while k + 1 < w.len() {
                    let a = w[k].to_ascii_uppercase();
                    if !matches!(a.as_str(), "MATERIAL" | "SHAPE" | "FILE") {
                        propiedades.push((a, w[k + 1].clone()));
                    }
                    k += 2;
                }
                m.secciones.push(Seccion {
                    nombre: n,
                    material: tras("MATERIAL").map(Into::into),
                    forma,
                    forma_texto,
                    aproximada,
                    propiedades,
                });
            }
            "SHELLPROP" => {
                let Some(n) = w.get(1).cloned() else { continue };
                let espesor = [
                    "SLABTHICKNESS",
                    "WALLTHICKNESS",
                    "TM",
                    "DECKSLABDEPTH",
                    "SLABDEPTH",
                    "THICKNESS",
                ]
                .iter()
                .find_map(|p| tras(p).and_then(numero))
                .filter(|x| *x > 0.0);
                let tipo = tras("PROPTYPE").map(Into::into);
                let material = tras("MATERIAL")
                    .or_else(|| tras("CONCMATERIAL"))
                    .map(Into::into);
                match m
                    .secciones_de_area
                    .iter_mut()
                    .find(|s| s.nombre.eq_ignore_ascii_case(&n))
                {
                    Some(s) => {
                        s.espesor = s.espesor.or(espesor);
                        s.tipo = s.tipo.take().or(tipo);
                        s.material = s.material.take().or(material);
                    }
                    None => m.secciones_de_area.push(SeccionDeArea {
                        nombre: n,
                        material,
                        espesor,
                        tipo,
                        propiedades: Vec::new(),
                    }),
                }
            }
            "POINT" if apartado.starts_with("POINT COORD") => {
                let (Some(n), Some(x), Some(y)) = (w.get(1), num(2), num(3)) else {
                    raros += 1;
                    continue;
                };
                puntos.insert(n.clone(), ([x, y], num(4).unwrap_or(0.0)));
            }
            "LINE" if apartado.starts_with("LINE CONNECT") => {
                let (Some(n), Some(tp), Some(i), Some(j)) =
                    (w.get(1), w.get(2), w.get(3), w.get(4))
                else {
                    raros += 1;
                    continue;
                };
                let tipo = match tp.to_ascii_uppercase().as_str() {
                    "BEAM" => TipoBarra::Viga,
                    "COLUMN" => TipoBarra::Columna,
                    "BRACE" => TipoBarra::Arriostre,
                    "LINK" => TipoBarra::Enlace,
                    _ => TipoBarra::Barra,
                };
                lineas.push(Linea {
                    nombre: n.clone(),
                    tipo,
                    i: i.clone(),
                    j: j.clone(),
                    baja: num(5).unwrap_or(0.0) as i64,
                });
            }
            "AREA" if apartado.starts_with("AREA CONNECT") => {
                let (Some(n), Some(tp), Some(k)) = (w.get(1), w.get(2), num(3)) else {
                    raros += 1;
                    continue;
                };
                let k = k.max(0.0) as usize;
                if k < 3 || w.len() < 4 + k {
                    raros += 1;
                    continue;
                }
                let tipo = match tp.to_ascii_uppercase().as_str() {
                    "FLOOR" => TipoArea::Losa,
                    "PANEL" | "WALL" => TipoArea::Muro,
                    "RAMP" => TipoArea::Rampa,
                    _ => TipoArea::Area,
                };
                let pts: Vec<String> = w[4..4 + k].to_vec();
                let bajan: Vec<i64> = (0..k)
                    .map(|q| num(4 + k + q).unwrap_or(0.0) as i64)
                    .collect();
                areas.push(AreaE {
                    nombre: n.clone(),
                    tipo,
                    puntos: pts,
                    bajan,
                });
            }
            "LINEASSIGN" => {
                if let (Some(n), Some(p)) = (w.get(1), w.get(2)) {
                    asigna_lineas.push((n.clone(), p.clone(), w[3..].to_vec()));
                }
            }
            "AREAASSIGN" => {
                if let (Some(n), Some(p)) = (w.get(1), w.get(2)) {
                    asigna_areas.push((n.clone(), p.clone(), w[3..].to_vec()));
                }
            }
            "POINTASSIGN" => {
                if let (Some(n), Some(p)) = (w.get(1), w.get(2)) {
                    asigna_puntos.push((n.clone(), p.clone(), w[3..].to_vec()));
                }
            }
            "POINTLOAD" | "LINELOAD" | "AREALOAD" => {
                if let (Some(n), Some(p)) = (w.get(1), w.get(2)) {
                    let c = clave.chars().next().unwrap_or('P');
                    cargas.push((c, n.clone(), p.clone(), w[3..].to_vec()));
                }
            }
            "LOADPATTERN" => {
                tabla_patrones.filas.push(vec![
                    w.get(1).cloned().unwrap_or_default(),
                    tras("TYPE").unwrap_or("").into(),
                    tras("SELFWEIGHT").unwrap_or("").into(),
                ]);
            }
            // Los de ETABS 9 («$ STATIC LOADS»): LOADCASE "DEAD" TYPE "DEAD" SELFWEIGHT 1.
            "LOADCASE" if apartado.starts_with("STATIC LOADS") => {
                tabla_patrones.filas.push(vec![
                    w.get(1).cloned().unwrap_or_default(),
                    tras("TYPE").unwrap_or("").into(),
                    tras("SELFWEIGHT").unwrap_or("").into(),
                ]);
            }
            "LOADCASE" => {
                tabla_casos.filas.push(vec![
                    w.get(1).cloned().unwrap_or_default(),
                    w[2..].join(" "),
                ]);
            }
            "DIAPHRAGM" if apartado.starts_with("DIAPHRAGM") => {
                tabla_diafragmas.filas.push(vec![
                    w.get(1).cloned().unwrap_or_default(),
                    tras("TYPE").unwrap_or("").into(),
                ]);
            }
            "COMBO" => {
                tabla_combos.filas.push(vec![
                    w.get(1).cloned().unwrap_or_default(),
                    w[2..].join(" "),
                ]);
            }
            _ => {}
        }
    }

    // --- Los pisos, de abajo arriba.
    let mut cota = None;
    let mut pisos: Vec<(String, f64)> = Vec::new();
    for (n, h, e) in pisos_arriba.iter().rev() {
        let c = match (e, cota) {
            (Some(e), None) => *e,
            (Some(e), Some(_)) if h.is_none() => *e,
            (_, Some(c)) => c + h.unwrap_or(0.0),
            (None, None) => 0.0,
        };
        pisos.push((n.clone(), c));
        cota = Some(c);
    }
    let piso_de: HashMap<String, usize> = pisos
        .iter()
        .enumerate()
        .map(|(k, (n, _))| (n.to_ascii_uppercase(), k))
        .collect();
    m.pisos = pisos
        .iter()
        .map(|(n, c)| Piso {
            nombre: n.clone(),
            cota: *c,
            deducido: false,
        })
        .collect();
    if m.pisos.is_empty() {
        m.pisos.push(Piso {
            nombre: "Base".into(),
            cota: 0.0,
            deducido: true,
        });
    }

    // --- Cada objeto en su piso.
    let mut nudo_de: HashMap<(String, usize), usize> = HashMap::new();
    let mut faltan = 0usize;
    let mut nudo = |m: &mut ModeloEstructural, nombre: &str, piso: usize| -> Option<usize> {
        if let Some(&k) = nudo_de.get(&(nombre.to_string(), piso)) {
            return Some(k);
        }
        let (xy, baja) = puntos.get(nombre)?;
        let z = m.pisos.get(piso).map(|p| p.cota).unwrap_or(0.0) - baja;
        let k = m.nudos.len();
        m.nudos.push(Nudo {
            nombre: nombre.to_string(),
            p: [xy[0], xy[1], z],
            piso: Some(piso),
        });
        nudo_de.insert((nombre.to_string(), piso), k);
        Some(k)
    };
    let linea_de: HashMap<&str, usize> = lineas
        .iter()
        .enumerate()
        .map(|(k, l)| (l.nombre.as_str(), k))
        .collect();
    let area_de: HashMap<&str, usize> = areas
        .iter()
        .enumerate()
        .map(|(k, a)| (a.nombre.as_str(), k))
        .collect();
    let mut barra_de: HashMap<(String, usize), usize> = HashMap::new();
    let mut areas_de: HashMap<(String, usize), usize> = HashMap::new();
    for (n, p, resto) in &asigna_lineas {
        let (Some(&k), Some(&piso)) = (
            linea_de.get(n.as_str()),
            piso_de.get(&p.to_ascii_uppercase()),
        ) else {
            faltan += 1;
            continue;
        };
        let l = &lineas[k];
        let abajo = (piso as i64 - l.baja).max(0) as usize;
        let (Some(i), Some(j)) = (nudo(&mut m, &l.i, abajo), nudo(&mut m, &l.j, piso)) else {
            faltan += 1;
            continue;
        };
        if i == j || m.nudos[i].p == m.nudos[j].p {
            continue;
        }
        let tras = |palabra: &str| -> Option<&str> {
            resto
                .iter()
                .position(|x| x.eq_ignore_ascii_case(palabra))
                .and_then(|k| resto.get(k + 1))
                .map(String::as_str)
        };
        let b = Barra {
            nombre: l.nombre.clone(),
            i,
            j,
            tipo: l.tipo,
            tipo_del_archivo: l.tipo != TipoBarra::Barra,
            seccion: tras("SECTION").map(Into::into),
            material: None,
            piso: Some(piso),
            angulo: tras("ANG").and_then(numero).unwrap_or(0.0),
            punto_cardinal: tras("CARDINALPT")
                .and_then(|c| c.parse().ok())
                .filter(|c| (1..=11).contains(c))
                .unwrap_or(10),
        };
        barra_de.insert((l.nombre.clone(), piso), m.barras.len());
        m.barras.push(b);
    }
    for (n, p, resto) in &asigna_areas {
        let (Some(&k), Some(&piso)) = (
            area_de.get(n.as_str()),
            piso_de.get(&p.to_ascii_uppercase()),
        ) else {
            faltan += 1;
            continue;
        };
        let a = &areas[k];
        let mut nudos = Vec::new();
        for (q, pt) in a.puntos.iter().enumerate() {
            let en = (piso as i64 - a.bajan.get(q).copied().unwrap_or(0)).max(0) as usize;
            match nudo(&mut m, pt, en) {
                Some(i) => nudos.push(i),
                None => break,
            }
        }
        if nudos.len() != a.puntos.len() {
            faltan += 1;
            continue;
        }
        nudos.dedup();
        if nudos.len() < 3 {
            continue;
        }
        let tras = |palabra: &str| -> Option<&str> {
            resto
                .iter()
                .position(|x| x.eq_ignore_ascii_case(palabra))
                .and_then(|k| resto.get(k + 1))
                .map(String::as_str)
        };
        let seccion: Option<String> = tras("SECTION").map(Into::into);
        let espesor = seccion
            .as_deref()
            .and_then(|s| m.seccion_de_area(s))
            .and_then(|s| s.espesor);
        areas_de.insert((a.nombre.clone(), piso), m.areas.len());
        m.areas.push(Area {
            nombre: a.nombre.clone(),
            nudos,
            tipo: a.tipo,
            tipo_del_archivo: true,
            seccion,
            piso: Some(piso),
            espesor,
        });
    }
    if faltan > 0 {
        m.avisos.push(format!(
            "{faltan} asignaciones nombran objetos, puntos o pisos que no están en el archivo"
        ));
    }
    if raros > 0 {
        m.avisos
            .push(format!("{raros} renglones de geometría no se entendieron"));
    }

    // --- Los apoyos y muelles.
    for (n, p, resto) in &asigna_puntos {
        let Some(&piso) = piso_de.get(&p.to_ascii_uppercase()) else {
            continue;
        };
        let tras = |palabra: &str| -> Option<&str> {
            resto
                .iter()
                .position(|x| x.eq_ignore_ascii_case(palabra))
                .and_then(|k| resto.get(k + 1))
                .map(String::as_str)
        };
        let r = tras("RESTRAINT").map(|r| {
            let u = r.to_ascii_uppercase();
            let w: Vec<&str> = u.split_whitespace().collect();
            ["UX", "UY", "UZ", "RX", "RY", "RZ"].map(|g| w.contains(&g))
        });
        let muelle = tras("SPRINGPROP").or_else(|| tras("SPRING")).is_some();
        if r.is_some_and(|r| r.iter().any(|x| *x)) || muelle {
            let Some(i) = nudo(&mut m, n, piso) else {
                continue;
            };
            m.apoyos.push(Apoyo {
                nudo: i,
                impedidos: r.unwrap_or([false; 6]),
                muelle,
            });
        }
    }

    // --- Las cargas.
    for (c, n, p, resto) in &cargas {
        let piso = piso_de.get(&p.to_ascii_uppercase()).copied();
        let tras = |palabra: &str| -> Option<&str> {
            resto
                .iter()
                .position(|x| x.eq_ignore_ascii_case(palabra))
                .and_then(|k| resto.get(k + 1))
                .map(String::as_str)
        };
        let patron = tras("LC")
            .or_else(|| tras("LOADPAT"))
            .or_else(|| tras("PATTERN"))
            .unwrap_or("")
            .to_string();
        let definicion: Vec<String> = {
            let mut v = Vec::new();
            let mut k = 0;
            while k < resto.len() {
                if resto[k].eq_ignore_ascii_case("LC") {
                    k += 2;
                    continue;
                }
                v.push(resto[k].clone());
                k += 1;
            }
            v
        };
        let texto = definicion.join(" ");
        let sobre = piso.and_then(|piso| match c {
            'P' => nudo_de.get(&(n.clone(), piso)).map(|&i| Sobre::Nudo(i)),
            'L' => barra_de.get(&(n.clone(), piso)).map(|&i| Sobre::Barra(i)),
            _ => areas_de.get(&(n.clone(), piso)).map(|&i| Sobre::Area(i)),
        });
        if let Some(s) = sobre {
            m.cargas.push(Carga {
                patron: patron.clone(),
                sobre: s,
                texto: texto.clone(),
            });
        }
        let clase = match c {
            'P' => "POINT",
            'L' => "LINE",
            _ => "AREA",
        };
        if tabla_cargas.filas.len() < 50_000 {
            tabla_cargas
                .filas
                .push(vec![n.clone(), p.clone(), clase.into(), patron, texto]);
        }
    }
    rejilla(&mut m, &xs, &ys);
    for t in [
        tabla_patrones,
        tabla_casos,
        tabla_combos,
        tabla_diafragmas,
        tabla_cargas,
    ] {
        if !t.filas.is_empty() {
            m.tablas.push(t);
        }
    }
    if !m.unidades.declaradas {
        m.avisos
            .push("El archivo no dice sus unidades: se toman metros".into());
    }
    m
}
