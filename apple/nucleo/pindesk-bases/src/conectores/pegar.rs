//! **Pegar una tabla** (`Pegar.kt`, §8.4): texto con tabuladores (lo que
//! copia Excel), una tabla HTML (lo que copia una pagina web o un documento),
//! una tabla Markdown o, si no, un CSV.
//!
//! - Si lo pegado **cabe** en las columnas visibles desde la celda activa,
//!   rellena desde ahi: las filas que ya hay debajo se cambian y las que
//!   faltan se crean ([`rellenar`]).
//! - Si no, «Crear filas nuevas» ([`como_filas_nuevas`]).
//!
//! Siempre en una sola operacion (deshacer de un toque). Por encima de
//! [`CONFIRMAR`] celdas, la interfaz pide confirmacion.

use std::collections::{BTreeMap, HashMap};

use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::Operacion;
use crate::validacion::{self, ContextoDeValidacion, Validacion};

use super::detector_de_tipos::clave;
use super::importador::{self, Destino, Importador, PlanDeImportacion, TablaLeida};
use super::lector_csv::{self, Tablas};
use super::lector_de_celdas::{LectorDeCeldas, OrdenFecha};
use super::lector_markdown;
use super::{TablaImportada, en_blanco};

pub const CONFIRMAR: usize = 10_000;

/// Las celdas de lo pegado. `html`: el `text/html` del portapapeles, si lo
/// trae (manda sobre el texto).
pub fn celdas(texto: Option<&str>, html: Option<&str>) -> Vec<Vec<String>> {
    if let Some(h) = html
        && !en_blanco(h)
        && h.to_lowercase().contains("<table")
    {
        let t = tabla_html(h);
        if !t.is_empty() {
            return t;
        }
    }
    let Some(t) = texto else { return Vec::new() };
    let t = t.strip_prefix('\u{feff}').unwrap_or(t);
    if en_blanco(t) {
        return Vec::new();
    }
    if let Some(m) = lector_markdown::tablas(t).into_iter().next() {
        return m;
    }
    if t.contains('\t') {
        return lector_csv::partir(t, '\t', usize::MAX);
    }
    let sep = lector_csv::adivinar_separador(t);
    let filas = lector_csv::partir(t, sep, usize::MAX);
    // Sin separador que valga: una celda por linea (pegar una columna).
    if filas.iter().all(|f| f.len() <= 1) {
        t.trim_end_matches('\n')
            .split('\n')
            .map(|l| vec![l.trim_end_matches('\r').to_string()])
            .collect()
    } else {
        filas
    }
}

/// Busca `etiqueta` (sin mayusculas) desde `i`; devuelve donde empieza.
fn buscar(bajo: &str, aguja: &str, i: usize) -> Option<usize> {
    bajo.get(i..)?.find(aguja).map(|x| x + i)
}

/// `<table>` → filas de celdas (`<th>`/`<td>`, `colspan` repetido como
/// vacias, `<br>` como salto de linea).
pub fn tabla_html(html: &str) -> Vec<Vec<String>> {
    let bajo = html.to_ascii_lowercase();
    let Some(t0) = buscar(&bajo, "<table", 0) else {
        return Vec::new();
    };
    let Some(t1) = buscar(&bajo, ">", t0) else {
        return Vec::new();
    };
    let Some(t2) = buscar(&bajo, "</table>", t1) else {
        return Vec::new();
    };
    let mut filas = Vec::new();
    let mut i = t1 + 1;
    while let Some(r0) = buscar(&bajo, "<tr", i).filter(|&x| x < t2) {
        let Some(r1) = buscar(&bajo, ">", r0) else {
            break;
        };
        let Some(r2) = buscar(&bajo, "</tr>", r1).filter(|&x| x <= t2) else {
            break;
        };
        let mut fila = Vec::new();
        let mut j = r1 + 1;
        loop {
            let td = buscar(&bajo, "<td", j).filter(|&x| x < r2);
            let th = buscar(&bajo, "<th", j).filter(|&x| x < r2);
            let (c0, cierre) = match (td, th) {
                (Some(a), Some(b)) if b < a => (b, "</th>"),
                (Some(a), _) => (a, "</td>"),
                (None, Some(b)) => (b, "</th>"),
                (None, None) => break,
            };
            let Some(c1) = buscar(&bajo, ">", c0) else {
                break;
            };
            let Some(c2) = buscar(&bajo, cierre, c1).filter(|&x| x <= r2) else {
                break;
            };
            let atributos = &bajo[c0 + 3..c1];
            let span = atributos
                .find("colspan")
                .and_then(|k| {
                    let r = atributos[k + 7..].trim_start().strip_prefix('=')?;
                    let r = r.trim_start().trim_start_matches('"');
                    let n: String = r.chars().take_while(char::is_ascii_digit).collect();
                    n.parse::<usize>().ok()
                })
                .unwrap_or(1)
                .clamp(1, 50);
            fila.push(texto_html(&html[c1 + 1..c2]));
            fila.extend(std::iter::repeat_n(String::new(), span - 1));
            j = c2 + cierre.len();
        }
        if !fila.is_empty() {
            filas.push(fila);
        }
        i = r2 + 5;
    }
    filas
}

fn texto_html(s: &str) -> String {
    // <br> y </p><p> como saltos; las demas etiquetas fuera.
    let mut out = String::new();
    let bajo = s.to_ascii_lowercase();
    let mut i = 0;
    while i < s.len() {
        if s.as_bytes()[i] == b'<'
            && let Some(f) = s[i..].find('>')
        {
            let etiqueta = &bajo[i + 1..i + f];
            let nombre: String = etiqueta
                .trim_start_matches('/')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let parrafo = nombre == "p" && !etiqueta.starts_with('/') && !out.is_empty();
            if nombre == "br" || (parrafo && !out.ends_with('\n')) {
                out.push('\n');
            }
            i += f + 1;
            continue;
        }
        let ch = s[i..].chars().next().expect("caracter");
        out.push(ch);
        i += ch.len_utf8();
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    let mut r = String::new();
    let mut resto = out.as_str();
    while let Some(k) = resto.find("&#") {
        r.push_str(&resto[..k]);
        let tras = &resto[k + 2..];
        let n: String = tras.chars().take_while(char::is_ascii_digit).collect();
        if !n.is_empty()
            && tras[n.len()..].starts_with(';')
            && let Some(c) = n.parse::<u32>().ok().and_then(char::from_u32)
        {
            r.push(c);
            resto = &tras[n.len() + 1..];
        } else {
            r.push_str("&#");
            resto = tras;
        }
    }
    r.push_str(resto);
    r.replace("&amp;", "&").trim().to_string()
}

/// El resultado: la operacion (nula si no hay nada que hacer), cuantas
/// filas se crean y cambian, y lo que no entro.
#[derive(Clone, Debug, PartialEq)]
pub struct Pegado {
    pub op: Option<Operacion>,
    pub creadas: usize,
    pub cambiadas: usize,
    pub sin_convertir: usize,
}

/// Si `celdas` cabe en las `columnas` visibles desde `columna_activa`.
pub fn cabe(celdas: &[Vec<String>], columnas: &[IdProp], columna_activa: &IdProp) -> bool {
    let Some(i) = columnas.iter().position(|c| c == columna_activa) else {
        return false;
    };
    let ancho = celdas.iter().map(Vec::len).max().unwrap_or(0);
    ancho >= 1 && ancho <= columnas.len() - i
}

/// Rellena desde la celda activa (`fila_activa` en `orden`, las filas de la
/// vista; `None` = crear desde la primera fila nueva) y la columna
/// `columna_activa` de `columnas` (las visibles).
#[allow(clippy::too_many_arguments)]
pub fn rellenar(
    base: &Base,
    filas: &InstantaneaFilas,
    orden: &[IdFila],
    columnas: &[IdProp],
    fila_activa: Option<&IdFila>,
    columna_activa: &IdProp,
    celdas: &[Vec<String>],
    decimal: char,
) -> Pegado {
    let c0 = columnas
        .iter()
        .position(|c| c == columna_activa)
        .unwrap_or(0);
    let r0 = fila_activa
        .and_then(|f| orden.iter().position(|x| x == f))
        .unwrap_or(orden.len());
    let ancho = celdas.iter().map(Vec::len).max().unwrap_or(0);
    let props: Vec<Option<&Propiedad>> = (0..ancho)
        .map(|c| columnas.get(c0 + c).and_then(|id| base.propiedad(id)))
        .collect();
    let lectores: Vec<LectorDeCeldas> = (0..ancho)
        .map(|c| {
            let m: Vec<&str> = celdas
                .iter()
                .filter_map(|f| f.get(c).map(String::as_str).filter(|s| !en_blanco(s)))
                .collect();
            LectorDeCeldas::para_columna(&m, decimal, OrdenFecha::DiaMes)
        })
        .collect();
    let mut ctx = ContextoDeValidacion::nuevo(base.id.clone());
    ctx.chat_de_la_base = Some(base.chat.clone());
    let mut ops = Vec::new();
    let (mut creadas, mut cambiadas, mut sin) = (0, 0, 0);
    for (r, fila) in celdas.iter().enumerate() {
        let destino = orden.get(r0 + r);
        let mut valores: BTreeMap<IdProp, Option<Valor>> = BTreeMap::new();
        for (c, texto) in fila.iter().enumerate() {
            let Some(p) = props.get(c).copied().flatten() else {
                continue;
            };
            if p.tipo.es_de_solo_lectura() {
                continue;
            }
            if en_blanco(texto) {
                if destino.is_some() {
                    valores.insert(p.id.clone(), None);
                }
                continue;
            }
            let v = importador::convertir(texto, p, &lectores[c], &mut |n| {
                p.opciones()?
                    .vivas()
                    .into_iter()
                    .find(|o| clave(&o.nombre) == clave(n))
                    .map(|o| o.id.clone())
            });
            let ok = v
                .as_ref()
                .and_then(|v| match validacion::validar(p, Some(v), &ctx) {
                    Validacion::Ok { valor, .. } => Some(valor),
                    Validacion::Rechazo(_) => None,
                });
            match ok {
                Some(valor) => {
                    valores.insert(p.id.clone(), valor);
                }
                None => sin += 1,
            }
        }
        if let Some(d) = destino {
            let antes = filas.fila(d).map(|f| &f.valores);
            let mut cambio = false;
            for (p, v) in valores {
                if antes.and_then(|a| a.get(&p)) != v.as_ref() {
                    ops.push(Operacion::PonerValor {
                        base: base.id.clone(),
                        fila: d.clone(),
                        prop: p,
                        v,
                    });
                    cambio = true;
                }
            }
            if cambio {
                cambiadas += 1;
            }
        } else {
            let llenos: BTreeMap<IdProp, Valor> = valores
                .into_iter()
                .filter_map(|(k, v)| Some((k, v?)))
                .collect();
            if !llenos.is_empty() {
                ops.push(Operacion::crear_fila(base.id.clone(), llenos, Vec::new()));
                creadas += 1;
            }
        }
    }
    Pegado {
        op: (!ops.is_empty()).then(|| Operacion::Lote {
            base: base.id.clone(),
            ops,
            etiqueta: "pegar".into(),
        }),
        creadas,
        cambiadas,
        sin_convertir: sin,
    }
}

/// «Crear filas nuevas»: lo pegado como una importacion a esta coleccion.
/// Si al menos la mitad de la primera fila son nombres de propiedades, es la
/// cabecera; si no, las columnas van por posicion a las `columnas` visibles.
pub fn como_filas_nuevas(
    base: &Base,
    columnas: &[IdProp],
    celdas: &[Vec<String>],
    decimal: char,
) -> Pegado {
    let vacio = Pegado {
        op: None,
        creadas: 0,
        cambiadas: 0,
        sin_convertir: 0,
    };
    let Some(primera) = celdas.first() else {
        return vacio;
    };
    let vivas = base.vivas();
    let mut nombres: HashMap<String, &Propiedad> = HashMap::new();
    for p in &vivas {
        nombres.insert(clave(&p.nombre), p);
    }
    let con_cabecera = primera
        .iter()
        .filter(|s| nombres.contains_key(&clave(s)))
        .count()
        * 2
        >= primera.len()
        && celdas.len() > 1;
    let ancho = celdas.iter().map(Vec::len).max().unwrap_or(0);
    let cab: Vec<String> = (0..ancho)
        .map(|i| {
            if con_cabecera {
                primera.get(i).cloned().unwrap_or_default()
            } else {
                columnas
                    .get(i)
                    .and_then(|c| base.propiedad(c))
                    .map(|p| p.nombre.clone())
                    .unwrap_or_default()
            }
        })
        .collect();
    let cuerpo: Vec<Vec<String>> = celdas[usize::from(con_cabecera)..]
        .iter()
        .map(|f| {
            (0..ancho)
                .map(|i| f.get(i).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    let destinos: Vec<Destino> = (0..ancho)
        .map(|i| {
            let p = if con_cabecera {
                nombres.get(&clave(&cab[i])).copied()
            } else {
                columnas.get(i).and_then(|c| base.propiedad(c))
            };
            match p {
                Some(p) if !p.tipo.es_de_solo_lectura() => Destino::Existente(p.id.clone()),
                _ => Destino::Ignorar,
            }
        })
        .collect();
    let leida = TablaLeida::nueva(
        TablaImportada {
            cabeceras: Tablas::cabeceras_limpias(&cab),
            filas: cuerpo,
            tipos_sugeridos: Vec::new(),
        },
        "pegar",
    )
    .con_decimal(decimal);
    let prep = Importador::default().preparar(
        &leida,
        &PlanDeImportacion {
            destinos,
            ..Default::default()
        },
        Some(base),
        None,
        &mut |_| true,
    );
    Pegado {
        op: (!prep.lote.is_empty()).then(|| Operacion::Lote {
            base: base.id.clone(),
            ops: prep.lote,
            etiqueta: "pegar".into(),
        }),
        creadas: prep.informe.creadas,
        cambiadas: 0,
        sin_convertir: prep.informe.total_sin_convertir,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn celdas_de_cada_formato() {
        assert_eq!(celdas(Some("a\tb\n1\t2"), None)[1], vec!["1", "2"]);
        let h = "<table><tr><th>A</th><th colspan=\"2\">B &amp; C</th></tr><tr><td>1<br>2</td><td>x</td><td>&#241;</td></tr></table>";
        let t = celdas(Some("ignorado"), Some(h));
        assert_eq!(t[0], vec!["A", "B & C", ""]);
        assert_eq!(t[1], vec!["1\n2", "x", "ñ"]);
        assert_eq!(
            celdas(Some("uno\ndos\n"), None),
            vec![vec!["uno"], vec!["dos"]]
        );
        assert_eq!(
            celdas(Some("| a | b |\n|---|---|\n| 1 | 2 |"), None)[1],
            vec!["1", "2"]
        );
    }
}
