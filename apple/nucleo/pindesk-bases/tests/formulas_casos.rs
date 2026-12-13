//! **Ejecutor de `docs/casos-formulas.json`** (§13.2 PT4; `CasosFormulasTest.kt`,
//! Android de139b00): cada caso se compila y se evalua y se compara el dato,
//! el texto, el tipo o el error (codigo, mensaje y posicion exactos). Android
//! ejecuta los mismos casos.

mod comun;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use pindesk_bases::formulas::{MotorDeFormulas, TextosFormulasEs, nombres_de_funciones};
use pindesk_bases::modelo::IdFila;
use pindesk_bases::servicios::{Dato, ErrorDeFormula};

use comun::*;

fn error_de(o: &pindesk_bases::json::Objeto) -> ErrorDeFormula {
    ErrorDeFormula {
        codigo: texto(o, "codigo").unwrap(),
        mensaje: texto(o, "mensaje").unwrap(),
        desde: entero(o, "desde"),
        hasta: entero(o, "hasta"),
    }
}

#[test]
fn todos_los_casos_dan_lo_esperado() {
    let juego = cargar();
    assert_eq!(juego.casos.len(), 377);
    let mut motores: HashMap<String, MotorDeFormulas> = HashMap::new();
    let resolver = juego.resolver();
    let ctx = juego.contexto();
    let mut fallos = Vec::new();
    for (n, caso) in juego.casos.iter().enumerate() {
        let f = texto(caso, "f").unwrap();
        let idioma = texto(caso, "idioma").unwrap_or_else(|| "es-ES".into());
        let m = motores
            .entry(idioma.clone())
            .or_insert_with(|| MotorDeFormulas::con_idioma(&idioma, Arc::new(TextosFormulasEs)));
        let col = match texto(caso, "coleccion") {
            Some(c) => juego.col(&c),
            None => &juego.colecciones[0],
        };
        let comp = m.compilar(&f, &col.esquema, &resolver);
        let donde = format!("#{n} «{f}»");
        if let Some(compila) = objeto(caso, "compila") {
            let esperado = error_de(compila);
            if comp.errores.first() != Some(&esperado) {
                fallos.push(format!(
                    "{donde}: se esperaba {esperado:?} y da {:?}",
                    comp.errores
                ));
            }
            continue;
        }
        if !comp.errores.is_empty() {
            fallos.push(format!("{donde}: no compila: {:?}", comp.errores));
            continue;
        }
        if let Some(t) = texto(caso, "tipo")
            && comp.tipo.map(|x| x.nombre()) != Some(t.as_str())
        {
            fallos.push(format!("{donde}: tipo {:?}, se esperaba {t}", comp.tipo));
        }
        let id = texto(caso, "fila").unwrap_or_else(|| col.filas.fila_en(0).id.0.clone());
        let fila = col.filas.fila(&IdFila::new(id)).expect("fila");
        let v = m.evaluar(&comp, fila, &ctx);
        let da = objeto(caso, "da").unwrap();
        if let Some(e) = objeto(da, "error") {
            let esperado = error_de(e);
            let da = match &v.dato {
                Dato::Error(e) => Some(e),
                _ => None,
            };
            if da != Some(&esperado) {
                fallos.push(format!(
                    "{donde}: se esperaba el error {esperado:?} y da {:?}",
                    v.dato
                ));
            }
            continue;
        }
        let esperado = dato(da);
        if !iguales(&v.dato, &esperado) {
            fallos.push(format!(
                "{donde}: da {:?}, se esperaba {esperado:?}",
                v.dato
            ));
        }
        if let Some(t) = texto(caso, "texto")
            && v.texto != t
        {
            fallos.push(format!("{donde}: texto «{}», se esperaba «{t}»", v.texto));
        }
    }
    assert!(
        fallos.is_empty(),
        "{} de {} casos fallan:\n{}",
        fallos.len(),
        juego.casos.len(),
        fallos.join("\n")
    );
}

fn es_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `(?<![\p{L}\p{N}_])nombre\(`.
fn llama(f: &str, nombre: &str) -> bool {
    let patron = format!("{nombre}(");
    f.match_indices(&patron)
        .any(|(i, _)| f[..i].chars().next_back().is_none_or(|c| !es_palabra(c)))
}

/// §13.2: cada funcion con al menos 3 casos, uno de ellos con vacio.
#[test]
fn cada_funcion_tiene_tres_casos_y_uno_con_vacio() {
    let juego = cargar();
    let mut faltan = Vec::new();
    for nombre in nombres_de_funciones() {
        let suyos: Vec<_> = juego
            .casos
            .iter()
            .filter(|c| llama(&texto(c, "f").unwrap(), nombre) && !c.contains_key("compila"))
            .collect();
        let con_vacio = suyos.iter().any(|c| {
            let f = texto(c, "f").unwrap();
            f.contains("vacio")
                || matches!(texto(c, "fila").as_deref(), Some("f4" | "o3"))
                || objeto(c, "da").is_some_and(|d| d.contains_key("vacio"))
        });
        if suyos.len() < 3 || !con_vacio {
            faltan.push(format!(
                "{nombre} ({} casos, con vacio: {con_vacio})",
                suyos.len()
            ));
        }
    }
    assert!(
        faltan.is_empty(),
        "funciones sin casos suficientes:\n{}",
        faltan.join("\n")
    );
}

/// §13.2: cada error de §7.4 con su codigo, mensaje y posicion (E-TIEMPO,
/// aparte, con un reloj falso).
#[test]
fn cada_error_tiene_un_caso_con_posicion_y_texto() {
    let juego = cargar();
    let codigos: BTreeSet<String> = juego
        .casos
        .iter()
        .filter_map(|c| {
            objeto(c, "compila")
                .or_else(|| objeto(c, "da").and_then(|d| objeto(d, "error")))
                .and_then(|e| texto(e, "codigo"))
        })
        .collect();
    for p in [
        "E-SINTAXIS",
        "E-PROP",
        "E-FUNC",
        "E-ARGS",
        "E-TIPO",
        "E-DIV0",
        "E-CICLO",
        "E-PROFUNDA",
        "E-REL",
        "E-RESUMEN-CADENA",
    ] {
        assert!(codigos.contains(p), "falta un caso de {p}");
    }
}
