//! Ordenes para explorar el grafo de objetos: los registros de cada
//! particion, un registro en hexadecimal o leido campo a campo, y el censo
//! de cuantos objetos se leen enteros con el esquema.

use crate::hex;
use lector_rvt::Revit;
use lector_rvt::grafo::{self, cadena, objeto};
use std::collections::BTreeMap;

fn reglas(r: &Revit) -> Result<(lector_rvt::Esquema, cadena::Reglas), String> {
    let e = r.esquema().map_err(|e| e.to_string())?;
    let g = grafo::reglas(&e, r.info().version).ok_or("el esquema no tiene ElementHeader")?;
    Ok((e, g))
}

/// Cuantos registros de cada clase y documento tiene cada particion.
pub fn registros(r: &Revit) -> Result<(), String> {
    let (e, g) = reglas(r)?;
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        let t = cadena::recorrer(&d.datos, &g, usize::MAX);
        let cab0 = t
            .iter()
            .filter(|x| x.documento == 0 && x.clase == cadena::Clase::Cabecera)
            .count();
        let cue0 = t
            .iter()
            .filter(|x| x.documento == 0 && x.clase == cadena::Clase::Cuerpo)
            .count();
        let docs = t.last().map(|x| x.documento + 1).unwrap_or(0);
        let fin = t.last().map(|x| x.siguiente()).unwrap_or(0);
        println!(
            "{} bytes {} registros {} (documento 0: {cab0} cabeceras, {cue0} cuerpos) documentos {docs} hasta {fin:#x}",
            p.ruta,
            d.datos.len(),
            t.len()
        );
        // Cuanto ocupa el documento del archivo (lo demas son las familias
        // cargadas, que no se leen) y los registros mas grandes: de ahi sale
        // el pico de memoria de una lectura.
        let fin0 = t
            .iter()
            .filter(|x| x.documento == 0)
            .map(|x| x.siguiente())
            .max()
            .unwrap_or(0);
        println!(
            "  documento 0: hasta {fin0:#x} ({} MB de {} MB)",
            fin0 / 1_000_000,
            d.datos.len() / 1_000_000
        );
        let mut grandes: Vec<&cadena::Tramo> = t.iter().collect();
        grandes.sort_by_key(|x| std::cmp::Reverse(x.fin.saturating_sub(x.objeto)));
        for x in grandes.iter().take(12) {
            println!(
                "  {:>10} bytes  documento {:<3} id {:<8} {:?} {}",
                x.fin.saturating_sub(x.objeto),
                x.documento,
                x.id,
                x.clase,
                e.por_etiqueta(x.etiqueta)
                    .map(|c| c.nombre.as_str())
                    .unwrap_or("?")
            );
        }
    }
    Ok(())
}

/// Los registros de un id: en hexadecimal y leidos campo a campo.
pub fn registro(r: &Revit, id: u64, bytes: usize, traza: bool) -> Result<(), String> {
    let (e, g) = reglas(r)?;
    let mut planos = objeto::Planos::para(&e);
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        for t in cadena::recorrer(&d.datos, &g, usize::MAX) {
            if t.id != id {
                continue;
            }
            let nombre = e.por_etiqueta(t.etiqueta).map(|c| c.nombre.clone());
            println!(
                "== {} @ {:#x} {:?} {nombre:?} objeto {} bytes, documento {}",
                p.ruta,
                t.inicio,
                t.clase,
                t.fin - t.objeto,
                t.documento
            );
            if !traza {
                hex(&d.datos[t.inicio..(t.siguiente()).min(t.inicio + bytes)]);
                continue;
            }
            let mut l = objeto::Lector::nuevo(&d.datos[..t.fin], t.objeto + 2, &e, &mut planos);
            l.traza = Some(Vec::new());
            let res = l.leer(t.etiqueta);
            for s in l.traza.take().unwrap_or_default() {
                println!("{s}");
            }
            match res {
                Ok(x) if x.fin == t.fin => println!("ENTERO"),
                Ok(x) => println!("CORTO: termina en {:#x}, el eco en {:#x}", x.fin, t.fin),
                Err(f) => {
                    println!("FALLO en {:#x}: {}", f.en, f.que);
                    hex(&d.datos[f.en.saturating_sub(32)..(f.en + 96).min(t.fin)]);
                }
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Cuenta {
    total: usize,
    bien: usize,
    ejemplo: Option<(String, usize, String)>,
}

/// Cuantos objetos de cada clase se leen enteros con el esquema.
pub fn censo(r: &Revit, por_clase: bool) -> Result<(usize, usize), String> {
    let (e, g) = reglas(r)?;
    let mut planos = objeto::Planos::para(&e);
    let mut c: BTreeMap<(String, String), Cuenta> = BTreeMap::new();
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        for t in cadena::recorrer(&d.datos, &g, usize::MAX) {
            let nombre = e
                .por_etiqueta(t.etiqueta)
                .map(|c| c.nombre.clone())
                .unwrap_or_default();
            let k = format!(
                "{}{}",
                if t.clase == cadena::Clase::Cabecera {
                    "cab"
                } else {
                    "cue"
                },
                if t.documento == 0 { "" } else { "-fam" }
            );
            let x = c.entry((k, nombre)).or_default();
            x.total += 1;
            match grafo::leer_tramo(&d.datos, &t, &e, &mut planos) {
                Ok(_) => x.bien += 1,
                Err(f) => {
                    if x.ejemplo.is_none() {
                        x.ejemplo = Some((p.ruta.clone(), t.objeto, f.que));
                    }
                }
            }
        }
    }
    let mut por_grupo: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for ((k, _), x) in &c {
        let g = por_grupo.entry(k.clone()).or_default();
        g.0 += x.bien;
        g.1 += x.total;
    }
    for (k, (b, t)) in &por_grupo {
        println!(
            "{k:<8} {b:>8} / {t:<8} {:.2}%",
            100.0 * *b as f64 / (*t).max(1) as f64
        );
    }
    if por_clase {
        let mut v: Vec<_> = c.iter().filter(|(_, x)| x.bien < x.total).collect();
        v.sort_by_key(|(_, x)| std::cmp::Reverse(x.total - x.bien));
        for ((k, n), x) in v.iter().take(40) {
            println!(
                "  {k:<8} {n:<40} {:>6} / {:<6} {:?}",
                x.bien, x.total, x.ejemplo
            );
        }
    }
    let b = c.values().map(|x| x.bien).sum();
    let t = c.values().map(|x| x.total).sum();
    Ok((b, t))
}

/// Los registros de un id, leidos y escritos como arbol.
pub fn elemento(r: &Revit, id: u64, todo: bool) -> Result<(), String> {
    let (e, g) = reglas(r)?;
    let mut planos = objeto::Planos::para(&e);
    let o = grafo::texto::Opciones {
        ocultar_vacios: !todo,
        ..Default::default()
    };
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        for t in cadena::recorrer(&d.datos, &g, usize::MAX) {
            if t.id != id || t.documento != 0 {
                continue;
            }
            println!("== {} @ {:#x} {:?}", p.ruta, t.inicio, t.clase);
            match grafo::leer_tramo(&d.datos, &t, &e, &mut planos) {
                Ok(l) => println!("{}", grafo::texto::arbol(&l, &e, o)),
                Err(f) => println!("FALLO en {:#x}: {}", f.en, f.que),
            }
        }
    }
    Ok(())
}

/// Cuantos cuerpos de cada clase tiene el documento (y en que particiones).
pub fn clases(r: &Revit) -> Result<(), String> {
    let (e, g) = reglas(r)?;
    let mut c: BTreeMap<String, (usize, Vec<u64>)> = BTreeMap::new();
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        for t in cadena::recorrer(&d.datos, &g, usize::MAX) {
            if t.documento != 0 || t.clase != cadena::Clase::Cuerpo {
                continue;
            }
            let n = e
                .por_etiqueta(t.etiqueta)
                .map(|c| c.nombre.clone())
                .unwrap_or_default();
            let x = c.entry(n).or_default();
            x.0 += 1;
            if x.1.len() < 4 {
                x.1.push(t.id);
            }
        }
    }
    let mut v: Vec<_> = c.into_iter().collect();
    v.sort_by_key(|(_, x)| std::cmp::Reverse(x.0));
    for (n, (k, ids)) in v {
        println!("{k:>7} {n:<40} {ids:?}");
    }
    Ok(())
}

/// La geometria: triangulos por categoria y la caja de cada elemento
/// teselado comparada con la de su cabecera. Con `salida`, el bufer binario.
pub fn geometria(r: &Revit, salida: Option<&str>, detalle: usize) -> Result<(), String> {
    use lector_rvt::geometria::{Detalle, buffer};
    let det = match detalle {
        0 => Detalle::Bajo,
        2 => Detalle::Alto,
        _ => Detalle::Medio,
    };
    let t0 = std::time::Instant::now();
    let m = r.modelo().map_err(|e| e.to_string())?;
    let t1 = std::time::Instant::now();
    let g = r.geometria(det).map_err(|e| e.to_string())?;
    let t2 = std::time::Instant::now();
    eprintln!(
        "modelo {:.2} s, geometria {:.2} s, {} elementos con geometria, {} triangulos (cada tipo una vez)",
        (t1 - t0).as_secs_f64(),
        (t2 - t1).as_secs_f64(),
        g.elementos.len(),
        g.triangulos()
    );
    #[derive(Default)]
    struct C {
        n: usize,
        con: usize,
        tri: usize,
        dentro: usize,
        llena: usize,
        malas: Vec<u32>,
    }
    let mut c: BTreeMap<String, C> = BTreeMap::new();
    let (mut caras, mut fallidas, mut descuadradas) = (0, 0, 0);
    for x in g.elementos.values() {
        caras += x.caras;
        fallidas += x.caras_fallidas;
        descuadradas += x.caras_descuadradas;
    }
    for e in &m.elementos {
        if e.es_tipo || e.caja.is_none() {
            continue;
        }
        let Some(cat) = e.categoria_nombre.clone() else {
            continue;
        };
        let k = c.entry(cat).or_default();
        k.n += 1;
        let w = g.mundo(e.id);
        if w.vacia() {
            continue;
        }
        k.con += 1;
        k.tri += w.triangulos();
        let (Some(a), Some(b)) = (w.caja(), e.caja) else {
            continue;
        };
        let tol = 0.05;
        let holgura = |i: usize| tol + 0.01 * (b[i + 3] - b[i]).abs();
        let dentro = (0..3).all(|i| a[i] >= b[i] - holgura(i) && a[i + 3] <= b[i + 3] + holgura(i));
        let llena = (0..3).all(|i| (a[i + 3] - a[i]) >= 0.9 * (b[i + 3] - b[i]) - tol);
        k.dentro += usize::from(dentro);
        k.llena += usize::from(dentro && llena);
        if !(dentro && llena) && k.malas.len() < 4 {
            k.malas.push(e.id);
            if std::env::var_os("LRVT_CAJAS").is_some() {
                eprintln!(
                    "{} {:?}\n   malla {:?}\n   cab   {:?}",
                    e.id, e.categoria_nombre, a, b
                );
            }
        }
    }
    if let Some(ruta) = std::env::var_os("LRVT_CAJAS_JSON") {
        let mut cajas = serde_json::Map::new();
        for e in &m.elementos {
            if e.es_tipo {
                continue;
            }
            let w = g.mundo(e.id);
            if let Some(c) = w.caja() {
                cajas.insert(
                    e.id.to_string(),
                    serde_json::json!({"caja": c, "tri": w.triangulos()}),
                );
            }
        }
        std::fs::write(ruta, serde_json::Value::Object(cajas).to_string())
            .map_err(|e| e.to_string())?;
    }
    println!("caras teseladas {caras}, sin teselar {fallidas}, descuadradas {descuadradas}");
    println!(
        "{:<32} {:>7} {:>7} {:>9} {:>7} {:>7}  ejemplos",
        "categoria", "elem", "con geo", "triang", "dentro", "caja"
    );
    let mut v: Vec<_> = c.into_iter().collect();
    v.sort_by_key(|(_, k)| std::cmp::Reverse(k.n));
    for (n, k) in v.iter().take(40) {
        println!(
            "{n:<32} {:>7} {:>7} {:>9} {:>7} {:>7}  {:?}",
            k.n, k.con, k.tri, k.dentro, k.llena, k.malas
        );
    }
    if let Some(s) = salida {
        let ids: std::collections::BTreeSet<u32> = m
            .elementos
            .iter()
            .filter(|e| !e.es_tipo && e.categoria.is_some_and(|c| c < 0) && e.vista.is_none())
            .map(|e| e.id)
            .collect();
        let b = buffer::serializar(&g, &|i| ids.contains(&i));
        std::fs::write(s, &b).map_err(|e| e.to_string())?;
        eprintln!("bufer: {} bytes", b.len());
    }
    Ok(())
}

/// Por clase: cuantos, cuantos nodos de cada clase y unos ids de ejemplo.
type PorClase = BTreeMap<String, (usize, BTreeMap<String, usize>, Vec<u32>)>;

/// Que nodos llevan los graficos de lo que es de una vista (anotaciones) y
/// de los tipos de las categorias de anotacion: clase del cuerpo, categoria
/// y cuantos nodos de cada clase cuelgan de su `GElement`.
pub fn nodos2d(r: &Revit) -> Result<(), String> {
    use lector_rvt::grafo::documento::{self, Que};
    let (e, g) = reglas(r)?;
    let mut c: PorClase = BTreeMap::new();
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta).map_err(|e| e.to_string())?;
        let que = Que {
            cabecera: true,
            cuerpo: false,
            grafico: true,
            familias: false,
        };
        documento::leer_particion(&d.datos, &g, &e, que, usize::MAX, |x| {
            let (Some(cab), Some(gra)) = (x.cabecera.as_ref(), x.grafico.as_ref()) else {
                return;
            };
            let a = grafo::Acceso::nuevo(cab, &e);
            let vista = a.id(0, "m_ownerViewId").unwrap_or(-1);
            let cat = a.id(0, "m_categroryId").unwrap_or(-1);
            let clase = a
                .sub(0, "m_classDef")
                .and_then(|k| match a.campo(k, "m_ref") {
                    Some(objeto::Valor::Clase(t)) => e.por_etiqueta(*t).map(|c| c.nombre.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if gra.objetos.len() < 2 {
                return;
            }
            let k = format!(
                "{clase} cat {cat} {}",
                if vista > 0 { "de vista" } else { "" }
            );
            let en = c.entry(k).or_default();
            en.0 += 1;
            if en.2.len() < 3 {
                en.2.push(x.id);
            }
            for o in &gra.objetos {
                let n = e
                    .por_etiqueta(o.clase)
                    .map(|c| c.nombre.clone())
                    .unwrap_or_default();
                *en.1.entry(n).or_default() += 1;
            }
        });
    }
    for (k, (n, nodos, ids)) in c {
        let mut v: Vec<_> = nodos.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        let s: Vec<String> = v.iter().take(14).map(|(a, b)| format!("{a}:{b}")).collect();
        println!("{n:>6} {k:<60} {ids:?}\n        {}", s.join(" "));
    }
    Ok(())
}
