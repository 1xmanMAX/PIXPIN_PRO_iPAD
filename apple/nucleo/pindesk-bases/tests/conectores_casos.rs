//! **El archivo de casos de importacion** de Android
//! (`docs/casos-importacion.json`, copia sin tocar en `tests/datos/`, §13.2
//! PT9; `CasosDeImportacionTest.kt`): codificaciones, separadores, comillas,
//! celdas de varias lineas, fechas en varios formatos, numeros en varios
//! idiomas y celdas raras. Cada caso se codifica, se lee con su lector, se
//! comprueba lo detectado y se importa a una coleccion nueva; despues se
//! mira el texto exportado de las celdas pedidas. Datos inventados.

use std::collections::BTreeSet;

use pindesk_bases::conectores::exportadores::TextoDeCelda;
use pindesk_bases::conectores::importador::{
    Importador, PlanDeImportacion, TablaLeida, VistaPrevia,
};
use pindesk_bases::conectores::lector_csv::{self, Opciones};
use pindesk_bases::conectores::{formato_json, lector_markdown, texto_de_archivo};
use pindesk_bases::json::{self, Json};
use pindesk_bases::modelo::TipoProp;
use pindesk_bases::repositorio::{RepositorioDeBases, RepositorioDeBasesFalso};

fn codificar(texto: &str, cod: &str) -> Vec<u8> {
    let utf16 = |be: bool| -> Vec<u8> {
        texto
            .encode_utf16()
            .flat_map(|u| if be { u.to_be_bytes() } else { u.to_le_bytes() })
            .collect()
    };
    match cod {
        "utf-8" => texto.as_bytes().to_vec(),
        "utf-8-bom" => [&[0xEF, 0xBB, 0xBF][..], texto.as_bytes()].concat(),
        "utf-16le-bom" => [vec![0xFF, 0xFE], utf16(false)].concat(),
        "utf-16be-bom" => [vec![0xFE, 0xFF], utf16(true)].concat(),
        "utf-16le" => utf16(false),
        "windows-1252" => texto_de_archivo::a_windows1252(texto),
        "latin-1" => texto.chars().map(|c| c as u32 as u8).collect(),
        otra => panic!("codificacion {otra}"),
    }
}

/// Lee un caso como lo haria el asistente: segun su formato.
fn leer(formato: &str, nombre: &str, bytes: &[u8]) -> TablaLeida {
    match formato {
        "csv" => {
            let l = lector_csv::leer_bytes(bytes, nombre, &Opciones::default());
            let mut t = TablaLeida::nueva(l.tabla, "csv");
            t.separador = Some(l.separador);
            t.codificacion = Some(l.codificacion);
            t
        }
        "md" => TablaLeida::nueva(
            lector_markdown::leer_texto(&texto_de_archivo::leer(bytes, None).texto, true)
                .expect("tabla md"),
            "md",
        ),
        "json" => TablaLeida::nueva(
            formato_json::tabla(&texto_de_archivo::leer(bytes, None).texto).expect("tabla json"),
            "json",
        )
        .con_decimal('.'),
        otro => panic!("{otro}"),
    }
}

fn texto(e: &Json) -> String {
    e.contenido().expect("texto")
}

fn entero(e: &Json) -> usize {
    texto(e).parse().expect("entero")
}

fn lista(e: &Json) -> Vec<Json> {
    match e {
        Json::Lista(l) => l.clone(),
        _ => panic!("lista"),
    }
}

fn comprobar(o: &json::Objeto) -> Result<(), String> {
    let esperado = o["esperado"].como_objeto().expect("esperado");
    let bytes = codificar(&texto(&o["contenido"]), &texto(&o["codificacion"]));
    let leida = leer(&texto(&o["formato"]), &texto(&o["archivo"]), &bytes);
    let t = &leida.tabla;
    let igual = |que: &str, a: String, b: String| {
        if a == b {
            Ok(())
        } else {
            Err(format!("{que}: esperado {a:?}, sale {b:?}"))
        }
    };
    if let Some(e) = esperado.get("codificacion") {
        igual(
            "codificacion",
            texto(e),
            leida
                .codificacion
                .map(|c| c.nombre().to_string())
                .unwrap_or_default(),
        )?;
    }
    if let Some(e) = esperado.get("separador") {
        igual(
            "separador",
            texto(e),
            leida.separador.map(String::from).unwrap_or_default(),
        )?;
    }
    if let Some(e) = esperado.get("cabeceras") {
        igual(
            "cabeceras",
            format!("{:?}", lista(e).iter().map(texto).collect::<Vec<_>>()),
            format!("{:?}", t.cabeceras),
        )?;
    }
    if let Some(e) = esperado.get("tipos") {
        igual(
            "tipos",
            format!("{:?}", lista(e).iter().map(texto).collect::<Vec<_>>()),
            format!(
                "{:?}",
                t.tipos_sugeridos
                    .iter()
                    .map(|x| x.nombre().to_uppercase())
                    .collect::<Vec<_>>()
            ),
        )?;
    }
    if let Some(e) = esperado.get("filas") {
        igual("filas", entero(e).to_string(), t.filas.len().to_string())?;
    }

    // Importar a una coleccion nueva con lo sugerido y mirar lo que queda.
    let mut repo = RepositorioDeBasesFalso::new(
        BTreeSet::from(["ap:prueba".to_string()]),
        "PRUEBA",
        Box::new(|| 1_765_000_000_000),
        1,
    );
    let previa = VistaPrevia::de(&leida, None);
    let plan = PlanDeImportacion {
        destinos: previa.destinos(),
        clave: None,
        nombre_base: "Caso".into(),
    };
    // La zona del aparato (en Android, la de la JVM de las pruebas): las
    // horas sin zona se guardan con ella y no salen con «Z» al exportar.
    let mut importador = Importador::new(2);
    importador.zona = "Europe/Madrid".into();
    let informe = importador.importar(
        &mut repo,
        &leida,
        &plan,
        None,
        None,
        "importar",
        &mut |_| true,
    );
    if !informe.ok() {
        return Err(format!("importa: {:?}", informe.error));
    }
    if let Some(e) = esperado.get("sinConvertir") {
        igual(
            "sin convertir",
            entero(e).to_string(),
            informe.total_sin_convertir.to_string(),
        )?;
    }
    let base = RepositorioDeBases::base(&repo, informe.base.as_ref().unwrap()).unwrap();
    let filas = RepositorioDeBases::filas(&repo, &base.id);
    igual(
        "filas importadas",
        t.filas.len().to_string(),
        filas.tamano().to_string(),
    )?;
    let textos = TextoDeCelda::new('.');
    for e in esperado.get("celdas").map(lista).unwrap_or_default() {
        let c = lista(&e);
        let (fi, col, valor) = (entero(&c[0]), texto(&c[1]), texto(&c[2]));
        let vivas = base.vivas();
        let p = vivas.iter().find(|p| p.nombre == col).ok_or_else(|| {
            format!(
                "no hay columna «{col}» (hay {:?})",
                vivas.iter().map(|p| &p.nombre).collect::<Vec<_>>()
            )
        })?;
        let f = filas.fila(&informe.filas_creadas[fi]).unwrap();
        let esperado = if p.tipo == TipoProp::Casilla && valor.is_empty() {
            "false".to_string()
        } else {
            valor
        };
        igual(&format!("fila {fi}, «{col}»"), esperado, textos.de(f, p))?;
    }
    Ok(())
}

#[test]
fn todos_los_casos_del_archivo() {
    let raiz = json::leer(include_str!("datos/casos-importacion.json")).unwrap();
    let casos = lista(&raiz.como_objeto().unwrap()["casos"]);
    assert!(casos.len() >= 40, "hay al menos 40 casos");
    let mut fallos = Vec::new();
    for c in &casos {
        let o = c.como_objeto().unwrap();
        if let Err(e) = comprobar(o) {
            fallos.push(format!("{}: {e}", texto(&o["nombre"])));
        }
    }
    assert!(
        fallos.is_empty(),
        "Fallan {} casos:\n{}",
        fallos.len(),
        fallos.join("\n")
    );
}
