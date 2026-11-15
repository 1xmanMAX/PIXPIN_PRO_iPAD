//! **Las tablas de planificación de un Revit** (12-nov-2026): la de puertas, la de ventanas, la de habitaciones, la
//! lista de láminas, la de revisiones… con sus columnas y sus filas, para verlas en la app como una hoja de cálculo
//! y dibujarlas en la lámina donde están puestas.
//!
//! El archivo guarda de cada tabla qué cuenta (su categoría), qué columnas tiene (el parámetro de cada una), cómo se
//! ordena y si va una fila por ejemplar o por grupo; **no guarda el texto de las celdas de parámetro** (Revit las
//! rellena al abrir). Aquí se rellenan igual: se toman los elementos de esa categoría, se lee de cada uno el
//! parámetro de cada columna (del ejemplar o de su tipo), se agrupan y se ordenan. Lo que no se sabe aplicar son los
//! filtros de la tabla: una tabla con filtros se marca como **aproximada** (puede traer filas de más).
//!
//! Va al lado del modelo leído, en `<modelo>.px3d.tablas.json`.

use super::datos::{Objeto, lista, texto};
use super::vistas::Fuente;
use lector_rvt::tablas::Tabla;
use std::cmp::Ordering;

/// La versión de este JSON.
pub const VERSION: u32 = 1;

/// Cuántas filas se guardan de una tabla (una de 20 000 elementos no se lee en un teléfono).
const MAX_FILAS: usize = 4000;

/// Una tabla ya rellena.
#[derive(Debug, Clone, PartialEq)]
pub struct Hecha {
    pub id: u32,
    pub nombre: String,
    /// La categoría de lo que cuenta, como la dice Revit en inglés («Doors»).
    pub categoria: Option<String>,
    pub columnas: Vec<String>,
    pub filas: Vec<Vec<String>>,
    /// Tiene filtros que no se aplican, o las filas no cuadran con las que Revit dejó guardadas.
    pub aproximada: bool,
}

/// Compara como una persona: los números dentro del texto, por su valor («2» antes que «10», «A2» antes que «A10»).
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut s = String::new();
                    while let Some(k) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(k);
                        it.next();
                    }
                    s
                };
                let (p, q) = (n(&mut x), n(&mut y));
                let (p2, q2) = (p.trim_start_matches('0'), q.trim_start_matches('0'));
                let o = p2.len().cmp(&q2.len()).then_with(|| p2.cmp(q2));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Rellena una tabla; `None` si no es de las que se enseñan (una plantilla, una sin columnas).
fn hacer(f: &Fuente<'_>, t: &Tabla) -> Option<Hecha> {
    if t.es_plantilla || t.campos.is_empty() {
        return None;
    }
    let m = f.m;
    let categoria = t
        .categoria
        .and_then(lector_rvt::elementos::categorias::integrada)
        .map(|c| c.2.to_string());
    let visibles: Vec<usize> = (0..t.campos.len())
        .filter(|k| !t.campos[*k].oculto)
        .collect();
    // Las filas en crudo: el valor de cada campo (todos, también los ocultos: se ordena por ellos).
    let mut crudas: Vec<Vec<String>> = Vec::new();
    match t.categoria {
        // La lista de láminas.
        Some(-2003100) => {
            for h in m.hojas.iter().filter(|h| h.numero.is_some()) {
                let e = m.elemento(h.id);
                crudas.push(
                    t.campos
                        .iter()
                        .map(|c| f.de_hoja(h, e, c.parametro).unwrap_or_default())
                        .collect(),
                );
            }
        }
        // La tabla de revisiones.
        Some(-2006070) => {
            for r in &m.revisiones {
                crudas.push(
                    t.campos
                        .iter()
                        .map(|c| {
                            match c.parametro {
                                -1011951 => r
                                    .numero
                                    .clone()
                                    .or_else(|| r.secuencia.map(|s| s.to_string())),
                                -1011952 => r.descripcion.clone(),
                                -1011953 => r.fecha.clone(),
                                -1011950 => r.secuencia.map(|s| s.to_string()),
                                -1011954 => r.emitida_a.clone(),
                                -1011955 => r.emitida_por.clone(),
                                _ => None,
                            }
                            .unwrap_or_default()
                        })
                        .collect(),
                );
            }
        }
        Some(cat) => {
            for e in m
                .elementos
                .iter()
                .filter(|e| e.categoria == Some(cat) && !e.es_tipo && e.contenedor.is_none())
            {
                // Lo que no está puesto (una habitación sin colocar) no cuenta.
                if e.clase == "RoomElem" && e.caja.is_none() {
                    continue;
                }
                crudas.push(
                    t.campos
                        .iter()
                        .map(|c| {
                            if c.fuente == 2 {
                                "1".to_string()
                            } else {
                                f.de_elemento(e, c.parametro).unwrap_or_default()
                            }
                        })
                        .collect(),
                );
            }
        }
        None => {}
    }
    let guardadas = t
        .filas
        .iter()
        .filter(|r| r.iter().any(|c| c.tipo == 2 || c.tipo == 6))
        .count();
    let mut aproximada = t.cuantos_filtros > 0;
    let mut filas: Vec<Vec<String>>;
    if crudas.is_empty() {
        // No se sabe rellenar: lo que Revit dejó escrito (los encabezados, lo calculado).
        filas = t
            .filas
            .iter()
            .skip(1)
            .map(|r| r.iter().map(|c| c.texto.clone()).collect::<Vec<String>>())
            .filter(|r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty()))
            .collect();
        if filas.is_empty() {
            return None;
        }
        aproximada = true;
        let n = filas.iter().map(Vec::len).max().unwrap_or(0);
        let columnas: Vec<String> = (0..n)
            .map(|k| {
                visibles
                    .get(k)
                    .map(|i| t.campos[*i].cabecera.clone())
                    .unwrap_or_default()
            })
            .collect();
        filas.truncate(MAX_FILAS);
        return Some(Hecha {
            id: t.id,
            nombre: t.nombre.clone(),
            categoria,
            columnas,
            filas,
            aproximada,
        });
    }
    // Ordenadas por sus campos de orden (y, para que salga siempre igual, por toda la fila).
    let pos = |id: i64| t.campos.iter().position(|c| c.id == id);
    let claves: Vec<(usize, bool)> = t
        .orden
        .iter()
        .filter_map(|(id, baja)| Some((pos(*id)?, *baja)))
        .collect();
    crudas.sort_by(|a, b| {
        for (k, baja) in &claves {
            let o = natural(&a[*k], &b[*k]);
            if o != Ordering::Equal {
                return if *baja { o.reverse() } else { o };
            }
        }
        a.cmp(b)
    });
    if t.por_ejemplar || claves.is_empty() {
        filas = crudas
            .iter()
            .map(|r| visibles.iter().map(|k| r[*k].clone()).collect())
            .collect();
    } else {
        // Una fila por grupo: los que coinciden en los campos de orden; el recuento, cuántos son; lo que no
        // coincide dentro del grupo, «<varies>» como en Revit.
        filas = Vec::new();
        let mut i = 0;
        while i < crudas.len() {
            let mut j = i + 1;
            while j < crudas.len() && claves.iter().all(|(k, _)| crudas[j][*k] == crudas[i][*k]) {
                j += 1;
            }
            let fila: Vec<String> = visibles
                .iter()
                .map(|k| {
                    if t.campos[*k].fuente == 2 {
                        (j - i).to_string()
                    } else if crudas[i..j].iter().all(|r| r[*k] == crudas[i][*k]) {
                        crudas[i][*k].clone()
                    } else {
                        "<varies>".to_string()
                    }
                })
                .collect();
            filas.push(fila);
            i = j;
        }
    }
    if guardadas > 0 && guardadas != filas.len() {
        aproximada = true;
    }
    filas.truncate(MAX_FILAS);
    Some(Hecha {
        id: t.id,
        nombre: t.nombre.clone(),
        categoria,
        columnas: visibles
            .iter()
            .map(|k| t.campos[*k].cabecera.clone())
            .collect(),
        filas,
        aproximada,
    })
}

/// Todas las tablas del modelo, rellenas, por id.
pub fn hacer_todas(f: &Fuente<'_>) -> Vec<Hecha> {
    f.m.tablas.iter().filter_map(|t| hacer(f, t)).collect()
}

/// El JSON de las tablas. Las que Revit hace solas para cada cajetín («<Revision Schedule> 2») van una vez.
pub fn json(tablas: &[Hecha]) -> String {
    let mut vistas: Vec<&str> = Vec::new();
    let mut o = Objeto::nuevo();
    o.crudo("version", &VERSION.to_string());
    o.crudo(
        "tablas",
        &lista(tablas.iter().filter_map(|t| {
            if t.nombre.starts_with('<') {
                let base = t.nombre.split('>').next().unwrap_or(&t.nombre);
                if vistas.contains(&base) {
                    return None;
                }
                vistas.push(base);
            }
            let mut x = Objeto::nuevo();
            x.crudo("id", &t.id.to_string());
            x.texto(
                "nombre",
                Some(
                    t.nombre
                        .trim_start_matches('<')
                        .split('>')
                        .next()
                        .unwrap_or(&t.nombre),
                ),
            );
            x.texto("categoria", t.categoria.as_deref());
            x.crudo("columnas", &lista(t.columnas.iter().map(|c| texto(c))));
            x.crudo(
                "filas",
                &lista(t.filas.iter().map(|r| lista(r.iter().map(|c| texto(c))))),
            );
            if t.aproximada {
                x.crudo("aproximada", "true");
            }
            Some(x.fin())
        })),
    );
    o.fin()
}

/// Dibuja una tabla en una lámina, con su esquina de arriba a la izquierda en `origen` (metros de papel): su
/// título, sus encabezados y sus filas, con su rejilla. `raya(de_tabla, p, q)` y `letrero(p, alto, alineación, texto)`.
#[allow(clippy::type_complexity)]
pub fn dibujar(
    raya: &mut dyn FnMut(bool, [f64; 2], [f64; 2]),
    letrero: &mut dyn FnMut([f64; 2], f64, u8, &str),
    t: &Hecha,
    origen: [f64; 2],
) {
    const ALTO: f64 = 0.0022;
    const FILA: f64 = 0.0048;
    const MAX_EN_HOJA: usize = 80;
    let n = t.columnas.len();
    if n == 0 {
        return;
    }
    let filas = &t.filas[..t.filas.len().min(MAX_EN_HOJA)];
    // El ancho de cada columna, por su texto más largo (a ojo: una letra mide 0,6 de su alto), con tope.
    let anchos: Vec<f64> = (0..n)
        .map(|k| {
            let largo = filas
                .iter()
                .filter_map(|r| r.get(k))
                .map(|c| c.chars().count())
                .chain([t.columnas[k].chars().count()])
                .max()
                .unwrap_or(1);
            (largo.min(40) as f64 * ALTO * 0.62 + 0.003).max(0.008)
        })
        .collect();
    let ancho: f64 = anchos.iter().sum();
    let (x0, mut y) = (origen[0], origen[1]);
    // El título.
    letrero(
        [x0 + ancho / 2.0, y - FILA * 0.75],
        ALTO * 1.25,
        2,
        &t.nombre,
    );
    y -= FILA * 1.5;
    let arriba = y;
    let mut escribir = |y: f64, celdas: &[String]| {
        let mut x = x0;
        for (k, a) in anchos.iter().enumerate() {
            if let Some(c) = celdas.get(k) {
                let c: String = c.chars().take(40).collect();
                letrero([x + 0.0015, y - FILA / 2.0], ALTO, 0, &c);
            }
            x += a;
        }
    };
    escribir(y, &t.columnas);
    y -= FILA;
    raya(true, [x0, y], [x0 + ancho, y]);
    for r in filas {
        escribir(y, r);
        y -= FILA;
        raya(true, [x0, y], [x0 + ancho, y]);
    }
    // El marco y las columnas.
    raya(true, [x0, origen[1]], [x0 + ancho, origen[1]]);
    raya(true, [x0, arriba], [x0 + ancho, arriba]);
    raya(true, [x0, origen[1]], [x0, y]);
    raya(true, [x0 + ancho, origen[1]], [x0 + ancho, y]);
    let mut x = x0;
    for a in &anchos[..n - 1] {
        x += a;
        raya(true, [x, arriba], [x, y]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_orden_natural_cuenta_los_numeros() {
        let mut v = vec!["A10", "A2", "a1", "B1", "10", "9", "", "A2b"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, vec!["", "9", "10", "a1", "A2", "A2b", "A10", "B1"]);
        assert_eq!(natural("007", "7"), Ordering::Equal);
    }

    #[test]
    fn una_tabla_se_dibuja_con_su_rejilla_y_sale_en_el_json() {
        let t = Hecha {
            id: 7,
            nombre: "<Revision Schedule> 2".into(),
            categoria: None,
            columnas: vec!["No.".into(), "Date".into()],
            filas: vec![vec!["1".into(), "6/1/2023".into()]],
            aproximada: true,
        };
        let (mut rayas, mut textos) = (0, Vec::new());
        dibujar(
            &mut |_, _, _| rayas += 1,
            &mut |_, _, _, s: &str| textos.push(s.to_string()),
            &t,
            [0.1, 0.2],
        );
        // Marco (4), bajo los encabezados y bajo la fila (2), una separación de columnas.
        assert_eq!(rayas, 7);
        assert_eq!(
            textos,
            vec!["<Revision Schedule> 2", "No.", "Date", "1", "6/1/2023"]
        );
        let j = json(&[
            t.clone(),
            Hecha {
                id: 8,
                nombre: "<Revision Schedule> 3".into(),
                ..t
            },
        ]);
        assert_eq!(
            j,
            "{\"version\":1,\"tablas\":[{\"id\":7,\"nombre\":\"Revision Schedule\",\"columnas\":[\"No.\",\"Date\"],\"filas\":[[\"1\",\"6/1/2023\"]],\"aproximada\":true}]}"
        );
        // Caso negativo: sin columnas no se dibuja nada.
        let n = std::cell::Cell::new(0);
        dibujar(
            &mut |_, _, _| n.set(n.get() + 1),
            &mut |_, _, _, _| n.set(n.get() + 1),
            &Hecha {
                id: 1,
                nombre: "x".into(),
                categoria: None,
                columnas: vec![],
                filas: vec![],
                aproximada: false,
            },
            [0.0, 0.0],
        );
        assert_eq!(n.get(), 0);
    }
}
