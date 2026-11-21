//! **Robot Structural Analysis en texto** (`.str`, el formato «ROBOT97»): palabras clave en mayúsculas y minúsculas
//! (`NODes`, `ELEments`, `PROperties`, `SUPports`, `LOAds`, `UNIts`) que se reconocen por sus letras mayúsculas
//! (o las tres primeras); `;` empieza un comentario.
//!
//! ```text
//! ROBOT97
//! FRAme SPAce
//! UNIts
//! LENgth=m	Force=kN
//! NODes
//!    1   0  0  0
//!    2   0  0  3
//! ELEments
//!    1   1  2
//! PROperties
//! "STEEL"
//!  1 CHS 660x25
//! SUPports
//!  1 RX RY RZ           (o «UX UY UZ RX RY RZ»: lo bloqueado)
//! LOAds
//! CASe # 1 PP
//! ```
//!
//! Las listas usan `1to4`, `8to29By3`. Z es arriba.

use std::collections::HashMap;

use crate::csi_tablas::aproximar;
use crate::modelo::*;
use crate::texto::numero;

pub fn parece(texto: &str) -> bool {
    texto
        .lines()
        .take(40)
        .any(|l| l.trim().eq_ignore_ascii_case("ROBOT97"))
}

/// Una lista de Robot («1to4 8to29By3 31»).
fn lista(w: &[&str]) -> (Vec<i64>, usize) {
    let mut v = Vec::new();
    let mut k = 0;
    while k < w.len() {
        let x = w[k].to_ascii_lowercase();
        if let Ok(n) = x.parse::<i64>() {
            v.push(n);
        } else if let Some((a, b)) = x.split_once("to") {
            let (b, paso) = match b.split_once("by") {
                Some((b, p)) => (b, p.parse::<i64>().unwrap_or(1).max(1)),
                None => (b, 1),
            };
            match (a.parse::<i64>(), b.parse::<i64>()) {
                (Ok(a), Ok(b)) if b >= a && (b - a) / paso < 2_000_000 => {
                    let mut i = a;
                    while i <= b {
                        v.push(i);
                        i += paso;
                    }
                }
                _ => break,
            }
        } else {
            break;
        }
        k += 1;
    }
    (v, k)
}

/// Si una palabra es la clave (por sus mayúsculas: «NODes» → «NOD»).
fn clave(w: &str, de: &str) -> bool {
    let u = w.to_ascii_uppercase();
    let tres: String = u.chars().take(3).collect();
    u.chars().count() >= 3 && de.starts_with(&tres) && (de.starts_with(&u) || u.starts_with(de))
}

pub fn leer(texto: &str) -> ModeloEstructural {
    let mut m = ModeloEstructural::nuevo(Formato::Robot);
    m.programa = Some("Robot".into());
    #[derive(PartialEq, Clone, Copy)]
    enum B {
        Nada,
        Nudos,
        Elementos,
        Prop,
        Apoyos,
        Cargas,
        Unidades,
    }
    let mut b = B::Nada;
    let mut nudos: Vec<(i64, [f64; 3])> = Vec::new();
    let mut elementos: Vec<(i64, Vec<i64>)> = Vec::new();
    let mut prop: HashMap<i64, String> = HashMap::new();
    let mut material_de: HashMap<i64, String> = HashMap::new();
    let mut material = String::new();
    let mut apoyos: Vec<(i64, [bool; 6])> = Vec::new();
    let mut casos = Tabla::nueva("LOAD CASES", "caso", &["Number", "Name"]);
    let mut cargas = Tabla::nueva("LOADS", "carga", &["Case", "Kind", "List", "Definition"]);
    let mut caso = String::new();
    let mut tipo_carga = String::new();
    let mut plano = false;
    for linea in texto.lines() {
        if let Some(r) = linea.trim().strip_prefix(';') {
            // Un comentario de cabecera puede decir la versión («ROBOT 97 v.24.0»).
            if m.programa.as_deref() == Some("Robot")
                && let Some(k) = r.find("ROBOT")
            {
                let v = r[k..].split('!').next().unwrap_or("").trim().to_string();
                if !v.is_empty() {
                    m.programa = Some(v);
                }
            }
            continue;
        }
        let t = linea.split(';').next().unwrap_or("").trim();
        if t.is_empty() {
            continue;
        }
        let w: Vec<&str> = t.split_whitespace().collect();
        let primero = w[0];
        if primero.parse::<i64>().is_err() && !primero.contains("to")
            || primero.starts_with('"')
            || b == B::Unidades
        {
            // Una clave.
            if clave(primero, "FRAME") && w.get(1).is_some_and(|x| clave(x, "PLANE")) {
                plano = true;
                continue;
            }
            if clave(primero, "NODES") && w.len() == 1 {
                b = B::Nudos;
                continue;
            }
            if clave(primero, "ELEMENTS") && w.len() == 1 && b != B::Cargas {
                b = B::Elementos;
                continue;
            }
            if clave(primero, "PROPERTIES") {
                b = B::Prop;
                continue;
            }
            if clave(primero, "SUPPORTS") {
                b = B::Apoyos;
                continue;
            }
            if clave(primero, "LOADS") {
                b = B::Cargas;
                continue;
            }
            if clave(primero, "UNITS") {
                b = B::Unidades;
                continue;
            }
            if clave(primero, "END") {
                break;
            }
            if b == B::Unidades {
                for p in t.split(|c: char| c.is_whitespace()) {
                    if let Some((k, v)) = p.split_once('=') {
                        let k = k.to_ascii_uppercase();
                        if k.starts_with("LEN") || k.starts_with("FOR") {
                            m.unidades.tomar(v);
                        }
                    }
                }
                b = B::Nada;
                continue;
            }
            if b == B::Prop && primero.starts_with('"') {
                material = t.trim_matches('"').to_string();
                if m.material(&material).is_none() {
                    m.materiales.push(Material {
                        nombre: material.clone(),
                        tipo: None,
                        propiedades: Vec::new(),
                    });
                }
                continue;
            }
            if b == B::Cargas && clave(primero, "CASE") {
                caso = w
                    .iter()
                    .skip(1)
                    .filter(|x| **x != "#")
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" ");
                casos.filas.push(vec![
                    w.iter()
                        .skip(1)
                        .find(|x| **x != "#")
                        .map(|x| x.to_string())
                        .unwrap_or_default(),
                    w.iter()
                        .skip(1)
                        .filter(|x| **x != "#")
                        .skip(1)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" "),
                ]);
                continue;
            }
            if b == B::Cargas {
                tipo_carga = primero.to_ascii_uppercase();
            }
            continue;
        }
        match b {
            B::Nudos => {
                let v: Vec<f64> = w.iter().filter_map(|x| numero(x)).collect();
                if v.len() >= 3 {
                    let p = if v.len() >= 4 {
                        [v[1], v[2], v[3]]
                    } else {
                        [v[1], 0.0, v[2]]
                    };
                    nudos.push((
                        v[0] as i64,
                        if plano && v.len() == 3 {
                            [v[1], 0.0, v[2]]
                        } else {
                            p
                        },
                    ));
                }
            }
            B::Elementos => {
                let v: Vec<i64> = w.iter().filter_map(|x| x.parse::<i64>().ok()).collect();
                if v.len() >= 3 {
                    elementos.push((v[0], v[1..].to_vec()));
                }
            }
            B::Prop => {
                let (ls, k) = lista(&w);
                let resto = w[k..].join(" ");
                if !resto.is_empty() {
                    for x in ls {
                        prop.insert(x, resto.clone());
                        if !material.is_empty() {
                            material_de.insert(x, material.clone());
                        }
                    }
                }
            }
            B::Apoyos => {
                let (ls, k) = lista(&w);
                let u: Vec<String> = w[k..].iter().map(|x| x.to_ascii_uppercase()).collect();
                let r = ["UX", "UY", "UZ", "RX", "RY", "RZ"].map(|g| u.iter().any(|x| x == g));
                for x in ls {
                    apoyos.push((x, r));
                }
            }
            B::Cargas => {
                let (ls, k) = lista(&w);
                if cargas.filas.len() < 50_000 {
                    cargas.filas.push(vec![
                        caso.clone(),
                        tipo_carga.clone(),
                        w[..k].join(" "),
                        w[k..].join(" "),
                    ]);
                }
                let _ = ls;
            }
            _ => {}
        }
    }
    let mut nudo_de = HashMap::new();
    for (n, p) in nudos {
        if p.iter().all(|x| x.is_finite()) && !nudo_de.contains_key(&n) {
            nudo_de.insert(n, m.nudos.len());
            m.nudos.push(Nudo {
                nombre: n.to_string(),
                p,
                piso: None,
            });
        }
    }
    let mut secciones: HashMap<String, String> = HashMap::new();
    let mut faltan = 0;
    for (n, ns) in elementos {
        let v: Option<Vec<usize>> = ns.iter().map(|x| nudo_de.get(x).copied()).collect();
        let Some(v) = v else {
            faltan += 1;
            continue;
        };
        if v.len() == 2 {
            if v[0] == v[1] {
                continue;
            }
            let seccion = prop.get(&n).map(|t| {
                secciones
                    .entry(t.clone())
                    .or_insert_with(|| {
                        let forma = aproximar(t, &m.unidades);
                        m.secciones.push(Seccion {
                            nombre: t.clone(),
                            material: material_de.get(&n).cloned(),
                            forma: forma.clone().unwrap_or(Forma::Desconocida),
                            forma_texto: t.clone(),
                            aproximada: false,
                            propiedades: Vec::new(),
                        });
                        t.clone()
                    })
                    .clone()
            });
            m.barras.push(Barra {
                nombre: n.to_string(),
                i: v[0],
                j: v[1],
                tipo: TipoBarra::Barra,
                tipo_del_archivo: false,
                seccion,
                material: material_de.get(&n).cloned(),
                piso: None,
                angulo: 0.0,
                punto_cardinal: 10,
            });
        } else if v.len() >= 3 {
            m.areas.push(Area {
                nombre: n.to_string(),
                nudos: v,
                tipo: TipoArea::Area,
                tipo_del_archivo: false,
                seccion: None,
                piso: None,
                espesor: None,
            });
        }
    }
    if faltan > 0 {
        m.avisos.push(format!(
            "{faltan} elementos nombran nudos que no están en el archivo"
        ));
    }
    for (n, r) in apoyos {
        if let Some(&i) = nudo_de.get(&n) {
            m.apoyos.push(Apoyo {
                nudo: i,
                impedidos: r,
                muelle: false,
            });
        }
    }
    if !m.unidades.declaradas {
        m.avisos
            .push("El archivo no dice sus unidades: se toman metros".into());
    }
    for t in [casos, cargas] {
        if !t.filas.is_empty() {
            m.tablas.push(t);
        }
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn listas_de_robot() {
        assert_eq!(
            lista(&["1to4", "8to14By3", "20", "FZ=1"]),
            (vec![1, 2, 3, 4, 8, 11, 14, 20], 3)
        );
    }
}
