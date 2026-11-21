//! **STAAD.Pro** (`.std`): órdenes en inglés, que se pueden abreviar a sus primeras cuatro letras, separadas por
//! renglones o por `;`; un renglón que acaba en `-` sigue en el siguiente; `*` empieza un comentario.
//!
//! ```text
//! STAAD SPACE
//! UNIT METER KN
//! JOINT COORDINATES
//! 1 0 0 0; 2 0 3 0; 3 5 3 0;
//! MEMBER INCIDENCES
//! 1 1 2; 2 2 3;
//! ELEMENT INCIDENCES SHELL
//! 10 2 3 6 5;
//! MEMBER PROPERTY AMERICAN
//! 1 TABLE ST W12X26
//! 2 PRIS YD 0.5 ZD 0.3
//! SUPPORTS
//! 1 FIXED
//! LOAD 1 LOADTYPE Dead TITLE DL
//! MEMBER LOAD
//! 2 UNI GY -10
//! ```
//!
//! Y es la vertical (salvo con `SET Z UP`): se gira a Z arriba. Las listas de números admiten `TO` y `BY`. La
//! generación de nudos y barras con `REPEAT` no se sigue (se avisa).

use std::collections::HashMap;

use crate::csi_tablas::aproximar;
use crate::modelo::*;
use crate::secciones;
use crate::texto::numero;

/// Si el texto parece de STAAD.
pub fn parece(texto: &str) -> bool {
    texto.lines().take(60).any(|l| {
        let u = l.trim().to_ascii_uppercase();
        u.starts_with("STAAD ") || u == "STAAD"
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bloque {
    Nada,
    Nudos,
    Barras,
    Elementos,
    PropBarras,
    PropElementos,
    Apoyos,
    Material,
    Constantes,
    Carga,
    CargaNudos,
    CargaBarras,
    CargaElementos,
    Combinacion,
    Saltar,
}

/// Una lista de números de STAAD («1 2 5 TO 9 12 TO 20 BY 2»), o `ALL`. Para en la primera palabra que no es de la
/// lista y devuelve cuántas tomó.
fn lista(w: &[String], todos: &[i64]) -> (Vec<i64>, usize) {
    let mut v = Vec::new();
    let mut k = 0;
    while k < w.len() {
        let u = w[k].to_ascii_uppercase();
        if u == "ALL" {
            v.extend_from_slice(todos);
            k += 1;
            continue;
        }
        if (u == "TO" || u == "-TO") && !v.is_empty() {
            let Some(b) = w.get(k + 1).and_then(|s| s.parse::<i64>().ok()) else {
                break;
            };
            let a = *v.last().unwrap();
            let mut paso = 1;
            let mut usados = 2;
            if w.get(k + 2).is_some_and(|s| s.eq_ignore_ascii_case("BY"))
                && let Some(p) = w.get(k + 3).and_then(|s| s.parse::<i64>().ok())
            {
                paso = p.max(1);
                usados = 4;
            }
            if b > a && (b - a) / paso < 2_000_000 {
                let mut x = a + paso;
                while x <= b {
                    v.push(x);
                    x += paso;
                }
            }
            k += usados;
            continue;
        }
        match w[k].parse::<i64>() {
            Ok(x) => v.push(x),
            Err(_) => break,
        }
        k += 1;
    }
    (v, k)
}

/// Si la palabra abrevia la orden (las cuatro primeras letras bastan).
fn es(palabra: &str, orden: &str) -> bool {
    let p = palabra.to_ascii_uppercase();
    p.len() >= 4.min(orden.len()) && orden.starts_with(&p) || p.starts_with(orden)
}

/// **Lee un `.std`.**
pub fn leer(texto: &str) -> ModeloEstructural {
    let mut m = ModeloEstructural::nuevo(Formato::Staad);
    m.programa = Some("STAAD.Pro".into());
    // Los renglones lógicos: sin comentarios, con las continuaciones unidas y partidos por `;`.
    let mut ordenes: Vec<String> = Vec::new();
    let mut sigue = String::new();
    for l in texto.lines() {
        let t = l.trim();
        if t.starts_with('*') || t.starts_with("<!") || t.starts_with("!>") {
            continue;
        }
        let t = t.split('!').next().unwrap_or("").trim();
        if let Some(r) = t
            .strip_suffix('-')
            .filter(|r| r.ends_with(' ') || r.is_empty())
        {
            sigue.push_str(r);
            sigue.push(' ');
            continue;
        }
        sigue.push_str(t);
        for parte in sigue.split(';') {
            let p = parte.trim();
            if !p.is_empty() {
                ordenes.push(p.to_string());
            }
        }
        sigue.clear();
    }

    let mut z_arriba = false;
    let mut nudos: Vec<(i64, [f64; 3])> = Vec::new();
    let mut barras: Vec<(i64, i64, i64)> = Vec::new();
    let mut elementos: Vec<(i64, Vec<i64>)> = Vec::new();
    let mut prop_barra: HashMap<i64, String> = HashMap::new();
    let mut espesor_de: HashMap<i64, f64> = HashMap::new();
    let mut beta: HashMap<i64, f64> = HashMap::new();
    let mut material_de: HashMap<i64, String> = HashMap::new();
    let mut apoyos: Vec<(i64, [bool; 6], bool)> = Vec::new();
    let mut tipo_de: HashMap<i64, TipoBarra> = HashMap::new();
    let mut cargas: Vec<(String, char, i64, String)> = Vec::new();
    let mut tabla_casos = Tabla::nueva("LOAD CASES", "caso", &["Number", "Type", "Title"]);
    let mut tabla_combos = Tabla::nueva(
        "LOAD COMBINATIONS",
        "combinacion",
        &["Number", "Title", "Factors"],
    );
    let mut tabla_cargas = Tabla::nueva(
        "LOADS",
        "carga",
        &["Load case", "Kind", "List", "Definition"],
    );
    let mut caso = String::new();
    let mut bloque = Bloque::Nada;
    let mut repite = false;
    // Las secciones por su texto («PRIS YD 0.5 ZD 0.3», «TABLE ST W6X9»): una por cada texto distinto.
    let mut secciones_por_texto: HashMap<String, String> = HashMap::new();
    let mut unidades_vistas = false;

    for o in &ordenes {
        let w: Vec<String> = o.split_whitespace().map(str::to_string).collect();
        if w.is_empty() {
            continue;
        }
        let u0 = w[0].to_ascii_uppercase();
        let u1 = w.get(1).map(|s| s.to_ascii_uppercase()).unwrap_or_default();
        let empieza_con_numero = w[0].parse::<i64>().is_ok() || w[0].eq_ignore_ascii_case("ALL");
        if !empieza_con_numero {
            // Una orden nueva.
            if u0 == "STAAD" {
                if m.titulo.is_none() && w.len() > 2 {
                    m.titulo = Some(w[2..].join(" "));
                }
                continue;
            }
            if es(&u0, "UNIT") {
                for x in &w[1..] {
                    if m.unidades.tomar(x) {
                        unidades_vistas = true;
                    }
                }
                continue;
            }
            if u0 == "SET" && u1 == "Z" && w.get(2).is_some_and(|s| s.eq_ignore_ascii_case("UP")) {
                z_arriba = true;
                continue;
            }
            if u0 == "FINISH" {
                break;
            }
            if u0 == "REPEAT" {
                repite = true;
                continue;
            }
            bloque = if es(&u0, "JOINT") && es(&u1, "COORDINATES") {
                Bloque::Nudos
            } else if es(&u0, "MEMBER") && es(&u1, "INCIDENCES") {
                Bloque::Barras
            } else if es(&u0, "ELEMENT") && es(&u1, "INCIDENCES") {
                Bloque::Elementos
            } else if es(&u0, "MEMBER") && es(&u1, "PROPERTY") {
                Bloque::PropBarras
            } else if es(&u0, "ELEMENT") && es(&u1, "PROPERTY") {
                Bloque::PropElementos
            } else if es(&u0, "SUPPORTS") {
                Bloque::Apoyos
            } else if es(&u0, "CONSTANTS") {
                Bloque::Constantes
            } else if u0 == "DEFINE" && es(&u1, "MATERIAL") {
                Bloque::Material
            } else if u0 == "END" && w.get(1).is_some_and(|s| es(s, "DEFINE")) {
                Bloque::Nada
            } else if u0 == "MEMBER"
                && (es(&u1, "TRUSS")
                    || es(&u1, "CABLE")
                    || es(&u1, "TENSION")
                    || es(&u1, "COMPRESSION"))
            {
                let t = if es(&u1, "CABLE") {
                    TipoBarra::Cable
                } else {
                    TipoBarra::Barra
                };
                if w.len() > 2 {
                    let todos: Vec<i64> = barras.iter().map(|b| b.0).collect();
                    for k in lista(&w[2..], &todos).0 {
                        tipo_de.insert(k, t);
                    }
                }
                Bloque::Saltar
            } else if u0 == "LOAD" && es(&u1, "COMBINATION") {
                let n = w.get(2).cloned().unwrap_or_default();
                let titulo = w.get(3..).map(|x| x.join(" ")).unwrap_or_default();
                tabla_combos.filas.push(vec![n, titulo, String::new()]);
                Bloque::Combinacion
            } else if u0 == "LOAD" && !u1.is_empty() && !es(&u1, "LIST") && !es(&u1, "GENERATION") {
                caso = w[1].clone();
                let tipo = w
                    .iter()
                    .position(|x| x.eq_ignore_ascii_case("LOADTYPE"))
                    .and_then(|k| w.get(k + 1))
                    .cloned()
                    .unwrap_or_default();
                let titulo = w
                    .iter()
                    .position(|x| x.eq_ignore_ascii_case("TITLE"))
                    .map(|k| w[k + 1..].join(" "))
                    .unwrap_or_default();
                if !titulo.is_empty() || !tipo.is_empty() {
                    caso = format!(
                        "{} {}",
                        w[1],
                        if titulo.is_empty() {
                            tipo.clone()
                        } else {
                            titulo.clone()
                        }
                    )
                    .trim()
                    .to_string();
                }
                tabla_casos.filas.push(vec![w[1].clone(), tipo, titulo]);
                Bloque::Carga
            } else if es(&u0, "JOINT") && es(&u1, "LOAD") {
                Bloque::CargaNudos
            } else if es(&u0, "MEMBER") && es(&u1, "LOAD") {
                Bloque::CargaBarras
            } else if es(&u0, "ELEMENT") && es(&u1, "LOAD") || es(&u0, "FLOOR") && es(&u1, "LOAD") {
                Bloque::CargaElementos
            } else if es(&u0, "SELFWEIGHT") && !caso.is_empty() {
                if tabla_cargas.filas.len() < 50_000 {
                    tabla_cargas.filas.push(vec![
                        caso.clone(),
                        "SELFWEIGHT".into(),
                        String::new(),
                        w[1..].join(" "),
                    ]);
                }
                bloque
            } else if matches!(bloque, Bloque::Material) {
                bloque
            } else if es(&u0, "PERFORM")
                || es(&u0, "PARAMETER")
                || es(&u0, "PRINT")
                || es(&u0, "CHECK")
                || es(&u0, "SELECT")
                || es(&u0, "DEFINE")
                || es(&u0, "START")
                || es(&u0, "MEMBER")
                || es(&u0, "ELEMENT")
                || es(&u0, "FLOOR")
                || es(&u0, "SPRING")
                || es(&u0, "CUT")
                || es(&u0, "INPUT")
                || es(&u0, "SET")
                || es(&u0, "PAGE")
                || es(&u0, "END")
            {
                Bloque::Saltar
            } else {
                bloque
            };
            // «MEMBER PROPERTY AMERICAN» u otro catálogo; «JOINT COORDINATES CYLINDRICAL» no se sigue.
            if bloque == Bloque::Nudos && w.iter().skip(2).any(|x| es(x, "CYLINDRICAL")) {
                m.avisos
                    .push("Nudos en coordenadas cilíndricas: se toman como cartesianas".into());
            }
            if bloque == Bloque::Material && u0 != "DEFINE" {
                // Dentro de DEFINE MATERIAL: ISOTROPIC nombre / TYPE … / E … : se guardan.
                if es(&u0, "ISOTROPIC") || es(&u0, "ORTHOTROPIC") {
                    if let Some(n) = w.get(1) {
                        m.materiales.push(Material {
                            nombre: n.clone(),
                            tipo: None,
                            propiedades: Vec::new(),
                        });
                    }
                } else if let Some(mat) = m.materiales.last_mut() {
                    if u0 == "TYPE" {
                        mat.tipo = w.get(1).cloned();
                    } else {
                        mat.propiedades.push((u0.clone(), w[1..].join(" ")));
                    }
                }
            }
            if bloque == Bloque::Constantes && w.len() >= 2 {
                constante(&w, &mut beta, &mut material_de, &barras, &elementos);
            }
            if bloque == Bloque::Combinacion && w.len() >= 2 && !(u0 == "LOAD") {
                if let Some(f) = tabla_combos.filas.last_mut() {
                    f[2] = format!("{} {}", f[2], w.join(" ")).trim().to_string();
                }
            }
            continue;
        }
        // Un renglón de datos del bloque. Las listas enteras solo si el renglón dice ALL (hacerlas en cada renglón
        // era cuadrático en un modelo grande).
        let con_all = w.iter().any(|x| x.eq_ignore_ascii_case("ALL"));
        let todos_b: Vec<i64> = if con_all {
            barras.iter().map(|b| b.0).collect()
        } else {
            Vec::new()
        };
        let todos_e: Vec<i64> = if con_all {
            elementos.iter().map(|b| b.0).collect()
        } else {
            Vec::new()
        };
        let todos_n: Vec<i64> = if con_all {
            nudos.iter().map(|b| b.0).collect()
        } else {
            Vec::new()
        };
        match bloque {
            Bloque::Nudos => {
                let v: Vec<f64> = w.iter().filter_map(|x| numero(x)).collect();
                if v.len() >= 4 {
                    let n = v[0] as i64;
                    let p = [v[1], v[2], v[3]];
                    // «i xi yi zi j xj yj zj [k]»: los de en medio, repartidos.
                    if v.len() >= 8 {
                        let (n2, q) = (v[4] as i64, [v[5], v[6], v[7]]);
                        let paso = v.get(8).map(|x| *x as i64).unwrap_or(1).max(1);
                        let tramos = (n2 - n) / paso;
                        if tramos > 0 && tramos < 100_000 {
                            for k in 0..=tramos {
                                let t = k as f64 / tramos as f64;
                                nudos.push((
                                    n + k * paso,
                                    [
                                        p[0] + (q[0] - p[0]) * t,
                                        p[1] + (q[1] - p[1]) * t,
                                        p[2] + (q[2] - p[2]) * t,
                                    ],
                                ));
                            }
                            continue;
                        }
                    }
                    nudos.push((n, p));
                } else if v.len() == 3 {
                    // En 2D (STAAD PLANE): «n x y».
                    nudos.push((v[0] as i64, [v[1], v[2], 0.0]));
                }
            }
            Bloque::Barras => {
                let v: Vec<i64> = w.iter().filter_map(|x| x.parse::<i64>().ok()).collect();
                if v.len() >= 3 {
                    barras.push((v[0], v[1], v[2]));
                    // «m i j m2 [minc [jinc]]»: la generación.
                    if v.len() >= 4 {
                        let (hasta, mi) = (v[3], v.get(4).copied().unwrap_or(1).max(1));
                        let ji = v.get(5).copied().unwrap_or(1);
                        let mut k = 1;
                        while v[0] + k * mi <= hasta && k < 100_000 {
                            barras.push((v[0] + k * mi, v[1] + k * ji, v[2] + k * ji));
                            k += 1;
                        }
                    }
                }
            }
            Bloque::Elementos => {
                // «e n1 n2 n3 [n4] [TO e2 [einc [ninc]]]»
                let corte = w
                    .iter()
                    .position(|x| x.eq_ignore_ascii_case("TO"))
                    .unwrap_or(w.len());
                let v: Vec<i64> = w[..corte]
                    .iter()
                    .filter_map(|x| x.parse::<i64>().ok())
                    .collect();
                if v.len() >= 4 {
                    let nodos = v[1..v.len().min(5)].to_vec();
                    elementos.push((v[0], nodos.clone()));
                    if corte < w.len() {
                        let g: Vec<i64> = w[corte + 1..]
                            .iter()
                            .filter_map(|x| x.parse::<i64>().ok())
                            .collect();
                        if let Some(&hasta) = g.first() {
                            let (ei, ni) = (
                                g.get(1).copied().unwrap_or(1).max(1),
                                g.get(2).copied().unwrap_or(1),
                            );
                            let mut k = 1;
                            while v[0] + k * ei <= hasta && k < 100_000 {
                                elementos.push((
                                    v[0] + k * ei,
                                    nodos.iter().map(|n| n + k * ni).collect(),
                                ));
                                k += 1;
                            }
                        }
                    }
                }
            }
            Bloque::PropBarras => {
                let (ls, k) = lista(&w, &todos_b);
                let resto = w[k..].join(" ");
                if resto.is_empty() {
                    continue;
                }
                let nombre = secciones_por_texto
                    .entry(resto.to_ascii_uppercase())
                    .or_insert_with(|| nombre_de_seccion(&resto))
                    .clone();
                if m.seccion(&nombre).is_none() {
                    let s = seccion_de_staad(&nombre, &resto, &m);
                    m.secciones.push(s);
                }
                for b in ls {
                    prop_barra.insert(b, nombre.clone());
                }
            }
            Bloque::PropElementos => {
                let (ls, k) = lista(&w, &todos_e);
                let mut e = None;
                let mut q = k;
                while q < w.len() {
                    if es(&w[q], "THICKNESS") {
                        e = w.get(q + 1).and_then(|x| numero(x));
                        break;
                    }
                    q += 1;
                }
                if let Some(e) = e {
                    for x in ls {
                        espesor_de.insert(x, e);
                    }
                }
            }
            Bloque::Apoyos => {
                let (ls, k) = lista(&w, &todos_n);
                let resto: Vec<String> = w[k..].iter().map(|x| x.to_ascii_uppercase()).collect();
                let (r, muelle) = restricciones(&resto);
                for n in ls {
                    apoyos.push((n, r, muelle));
                }
            }
            Bloque::Constantes => constante(&w, &mut beta, &mut material_de, &barras, &elementos),
            Bloque::Combinacion => {
                if let Some(f) = tabla_combos.filas.last_mut() {
                    f[2] = format!("{} {}", f[2], w.join(" ")).trim().to_string();
                }
            }
            Bloque::CargaNudos | Bloque::CargaBarras | Bloque::CargaElementos => {
                let todos = match bloque {
                    Bloque::CargaNudos => &todos_n,
                    Bloque::CargaBarras => &todos_b,
                    _ => &todos_e,
                };
                let (ls, k) = lista(&w, todos);
                let def = w[k..].join(" ");
                let c = match bloque {
                    Bloque::CargaNudos => 'N',
                    Bloque::CargaBarras => 'B',
                    _ => 'E',
                };
                if tabla_cargas.filas.len() < 50_000 {
                    let kind = match c {
                        'N' => "JOINT LOAD",
                        'B' => "MEMBER LOAD",
                        _ => "ELEMENT LOAD",
                    };
                    tabla_cargas.filas.push(vec![
                        caso.clone(),
                        kind.into(),
                        w[..k].join(" "),
                        def.clone(),
                    ]);
                }
                for x in ls.into_iter().take(100_000) {
                    cargas.push((caso.clone(), c, x, def.clone()));
                }
            }
            _ => {}
        }
    }
    if !unidades_vistas {
        m.avisos
            .push("El archivo no dice sus unidades: se toman metros".into());
    }
    if repite {
        m.avisos
            .push("El archivo genera nudos o barras con REPEAT: esos no se dibujan".into());
    }

    // --- Al modelo, con Z arriba.
    m.y_arriba = !z_arriba;
    let girar = |p: [f64; 3]| if z_arriba { p } else { [p[0], -p[2], p[1]] };
    let mut nudo_de: HashMap<i64, usize> = HashMap::new();
    for (n, p) in nudos {
        if nudo_de.contains_key(&n) || p.iter().any(|x| !x.is_finite()) {
            continue;
        }
        nudo_de.insert(n, m.nudos.len());
        m.nudos.push(Nudo {
            nombre: n.to_string(),
            p: girar(p),
            piso: None,
        });
    }
    let mut faltan = 0;
    let mut barra_de: HashMap<i64, usize> = HashMap::new();
    for (n, i, j) in barras {
        match (nudo_de.get(&i), nudo_de.get(&j)) {
            (Some(&i), Some(&j)) if i != j => {
                barra_de.insert(n, m.barras.len());
                m.barras.push(Barra {
                    nombre: n.to_string(),
                    i,
                    j,
                    tipo: tipo_de.get(&n).copied().unwrap_or(TipoBarra::Barra),
                    tipo_del_archivo: tipo_de.contains_key(&n),
                    seccion: prop_barra.get(&n).cloned(),
                    material: material_de.get(&n).cloned(),
                    piso: None,
                    angulo: beta.get(&n).copied().unwrap_or(0.0),
                    punto_cardinal: 10,
                });
            }
            (Some(_), Some(_)) => {}
            _ => faltan += 1,
        }
    }
    let mut area_de: HashMap<i64, usize> = HashMap::new();
    for (n, ns) in elementos {
        let v: Option<Vec<usize>> = ns.iter().map(|x| nudo_de.get(x).copied()).collect();
        let Some(mut v) = v else {
            faltan += 1;
            continue;
        };
        v.dedup();
        if v.len() < 3 {
            continue;
        }
        area_de.insert(n, m.areas.len());
        m.areas.push(Area {
            nombre: n.to_string(),
            nudos: v,
            tipo: TipoArea::Area,
            tipo_del_archivo: false,
            seccion: None,
            piso: None,
            espesor: espesor_de.get(&n).copied(),
        });
    }
    if faltan > 0 {
        m.avisos.push(format!(
            "{faltan} barras o placas nombran nudos que no están en el archivo"
        ));
    }
    for (n, r, muelle) in apoyos {
        if let Some(&i) = nudo_de.get(&n) {
            m.apoyos.push(Apoyo {
                nudo: i,
                impedidos: r,
                muelle,
            });
        }
    }
    for (caso, c, x, def) in cargas {
        let sobre = match c {
            'N' => nudo_de.get(&x).map(|&i| Sobre::Nudo(i)),
            'B' => barra_de.get(&x).map(|&i| Sobre::Barra(i)),
            _ => area_de.get(&x).map(|&i| Sobre::Area(i)),
        };
        if let Some(s) = sobre {
            m.cargas.push(Carga {
                patron: caso,
                sobre: s,
                texto: def,
            });
        }
    }
    for t in [tabla_casos, tabla_combos, tabla_cargas] {
        if !t.filas.is_empty() {
            m.tablas.push(t);
        }
    }
    m
}

/// `BETA 90 MEMB 1 TO 5`, `MATERIAL STEEL MEMB 2 3` o `… ALL`.
fn constante(
    w: &[String],
    beta: &mut HashMap<i64, f64>,
    material_de: &mut HashMap<i64, String>,
    barras: &[(i64, i64, i64)],
    elementos: &[(i64, Vec<i64>)],
) {
    let u0 = w[0].to_ascii_uppercase();
    let que = if es(&u0, "BETA") {
        0
    } else if es(&u0, "MATERIAL") {
        1
    } else {
        return;
    };
    let Some(valor) = w.get(1).cloned() else {
        return;
    };
    let todos: Vec<i64> = barras
        .iter()
        .map(|b| b.0)
        .chain(elementos.iter().map(|e| e.0))
        .collect();
    let mut k = 2;
    if w.get(k)
        .is_some_and(|x| es(x, "MEMBER") || es(x, "ELEMENT"))
    {
        k += 1;
    }
    let (ls, _) = lista(&w[k.min(w.len())..], &todos);
    for b in ls {
        if que == 0 {
            if let Some(a) = numero(&valor) {
                beta.insert(b, a);
            }
        } else {
            material_de.insert(b, valor.clone());
        }
    }
}

/// Lo impedido de un apoyo de STAAD («FIXED», «PINNED», «FIXED BUT FX MZ», «ENFORCED BUT FZ», con muelles «KFY»).
fn restricciones(w: &[String]) -> ([bool; 6], bool) {
    let mut r = [false; 6];
    let muelle = w.iter().any(|x| {
        x.starts_with("KF")
            || x.starts_with("KM")
            || x == "SPRING"
            || x == "ELASTIC"
            || x == "FOUNDATION"
    });
    let base = w.first().map(String::as_str).unwrap_or("");
    if base.starts_with("FIX") || base.starts_with("ENF") {
        r = [true; 6];
        if let Some(k) = w.iter().position(|x| x == "BUT") {
            for x in &w[k + 1..] {
                let i = match x.as_str() {
                    "FX" => 0,
                    "FY" => 1,
                    "FZ" => 2,
                    "MX" => 3,
                    "MY" => 4,
                    "MZ" => 5,
                    _ => continue,
                };
                r[i] = false;
            }
        }
    } else if base.starts_with("PIN") {
        r = [true, true, true, false, false, false];
    }
    // De ejes de STAAD (Y arriba) a Z arriba: FY ↔ FZ y MY ↔ MZ.
    r.swap(1, 2);
    r.swap(4, 5);
    (r, muelle)
}

/// Un nombre corto para una sección de STAAD por su texto («TABLE ST W6X9» → «W6X9»; «PRIS YD 0.5 ZD 0.3» →
/// «PRIS 0.5x0.3»).
fn nombre_de_seccion(t: &str) -> String {
    let w: Vec<&str> = t.split_whitespace().collect();
    let u: Vec<String> = w.iter().map(|x| x.to_ascii_uppercase()).collect();
    if let Some(k) = u.iter().position(|x| {
        x == "ST"
            || x == "D"
            || x == "T"
            || x == "TC"
            || x == "TB"
            || x == "SD"
            || x == "LD"
            || x == "CM"
            || x == "FR"
    }) {
        if u.first().is_some_and(|x| x.starts_with("TAB")) {
            return w
                .get(k + 1)
                .map(|s| s.to_string())
                .unwrap_or_else(|| t.to_string());
        }
    }
    if u.first().is_some_and(|x| x.starts_with("PRIS")) {
        let v = |c: &str| {
            u.iter()
                .position(|x| x == c)
                .and_then(|k| w.get(k + 1))
                .map(|s| s.to_string())
        };
        return match (v("YD"), v("ZD")) {
            (Some(a), Some(b)) => format!("PRIS {a}x{b}"),
            (Some(a), None) => format!("PRIS Ø{a}"),
            _ => t.to_string(),
        };
    }
    t.to_string()
}

/// La sección de un texto de STAAD.
fn seccion_de_staad(nombre: &str, t: &str, m: &ModeloEstructural) -> Seccion {
    let u: Vec<String> = t
        .split_whitespace()
        .map(|x| x.to_ascii_uppercase())
        .collect();
    let v = |c: &str| {
        u.iter()
            .position(|x| x == c)
            .and_then(|k| u.get(k + 1))
            .and_then(|s| numero(s))
    };
    let primero = u.first().cloned().unwrap_or_default();
    let (forma, aproximada, forma_texto) = if primero.starts_with("PRIS") {
        let f = match (v("YD"), v("ZD")) {
            (Some(h), Some(b)) => Forma::Rectangular { h, b },
            (Some(d), None) => Forma::Circular { d },
            _ => Forma::Desconocida,
        };
        (f, false, "PRISMATIC".to_string())
    } else if primero.starts_with("PIPE") {
        let f = match (v("OD"), v("ID")) {
            (Some(d), Some(i)) if i < d => Forma::Tubo {
                d,
                t: (d - i) / 2.0,
            },
            (Some(d), _) => Forma::Circular { d },
            _ => Forma::Desconocida,
        };
        (f, false, "PIPE".to_string())
    } else if primero.starts_with("TUBE") {
        let f = match (v("DT"), v("WT"), v("TH")) {
            (Some(h), Some(b), Some(e)) if 2.0 * e < h.min(b) => {
                Forma::Cajon { h, b, tf: e, tw: e }
            }
            (Some(h), Some(b), _) => Forma::Rectangular { h, b },
            _ => Forma::Desconocida,
        };
        (f, false, "TUBE".to_string())
    } else if primero.starts_with("TAPE") {
        // TAPERED d1 tw d2 wtf tf [wbf tbf]: con el canto del medio.
        let n: Vec<f64> = u[1..].iter().filter_map(|x| numero(x)).collect();
        let f = if n.len() >= 5 {
            let h = (n[0] + n[2]) / 2.0;
            secciones::de_csi(
                "I/Wide Flange",
                h,
                n[3],
                n[4],
                n[1],
                n.get(5).copied().unwrap_or(0.0),
                n.get(6).copied().unwrap_or(0.0),
            )
        } else {
            Forma::Desconocida
        };
        (f, false, "TAPERED".to_string())
    } else if primero.starts_with("TAB") {
        let f = aproximar(nombre, &m.unidades);
        (
            f.clone().unwrap_or(Forma::Desconocida),
            f.is_some(),
            t.to_string(),
        )
    } else {
        (Forma::Desconocida, false, t.to_string())
    };
    Seccion {
        nombre: nombre.into(),
        material: None,
        forma,
        forma_texto,
        aproximada,
        propiedades: vec![("STAAD".into(), t.to_string())],
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn listas_de_staad() {
        assert_eq!(
            lista(&w("1 2 5 TO 8 20 TO 26 BY 3 TABLE ST W6X9"), &[]),
            (vec![1, 2, 5, 6, 7, 8, 20, 23, 26], 10)
        );
        assert_eq!(lista(&w("ALL"), &[3, 4]).0, vec![3, 4]);
        assert_eq!(lista(&w("TO 5"), &[]).0, Vec::<i64>::new());
    }

    #[test]
    fn apoyos_de_staad() {
        let (r, _) = restricciones(&w("FIXED BUT FX MZ"));
        // FX libre; MZ (de STAAD, alrededor de Z, que es horizontal) pasa a ser RY.
        assert_eq!(r, [false, true, true, true, false, true]);
        assert_eq!(
            restricciones(&w("PINNED")).0,
            [true, true, true, false, false, false]
        );
    }
}
