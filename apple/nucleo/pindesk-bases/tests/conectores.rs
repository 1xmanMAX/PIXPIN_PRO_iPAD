//! Exportar, pegar, mensaje → fila, tareas y tablas ↔ coleccion, copia JSON
//! y restaurar (`ExportadoresTest.kt`, `FilasDeFueraTest.kt` y
//! `FormatoJsonTest.kt` de Android, con los mismos casos).

use std::collections::{BTreeMap, BTreeSet};

use pindesk_bases::conectores::exportadores::{
    Alcance, ExportadorCsv, ExportadorMarkdown, ExportadorXlsx, TextoDeCelda, exportar_json,
};
use pindesk_bases::conectores::filas_de_fuera::{
    Contexto, ConvertirEnColeccion, FilasDeFuera, MensajeParaFila, NombresDeTareas, TareaParaFila,
};
use pindesk_bases::conectores::importador::{
    Destino, ErrorDeImportacion, Importador, PlanDeImportacion, TablaLeida, VistaPrevia,
};
use pindesk_bases::conectores::lector_csv::{self, Opciones};
use pindesk_bases::conectores::{formato_json, lector_markdown, pegar, restaurar};
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formato::basedatos;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, Muestras, RepositorioDeBases, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{CambioBloque, Operacion};

fn repo_vacio(semilla: u64) -> RepositorioDeBasesFalso {
    RepositorioDeBasesFalso::new(
        BTreeSet::from(["ap:PRUEBA".to_string()]),
        "PRUEBA",
        Box::new(|| 1_765_000_000_000),
        semilla,
    )
}

fn con_ejemplos() -> (RepositorioDeBasesFalso, IdBase) {
    let mut t = 1_765_000_000_000_i64;
    RepositorioDeBasesFalso::con_ejemplos(
        Box::new(move || {
            t += 1;
            t
        }),
        3,
    )
}

fn importar(
    repo: &mut RepositorioDeBasesFalso,
    leida: &TablaLeida,
    plan: &PlanDeImportacion,
) -> pindesk_bases::conectores::importador::InformeDeImportacion {
    Importador::new(5).importar(repo, leida, plan, None, None, "importar", &mut |_| true)
}

fn textos_de(b: &Base, f: &Fila) -> Vec<String> {
    let t = TextoDeCelda::new('.');
    b.vivas()
        .iter()
        .filter(|p| !p.oculta)
        .map(|p| t.de(f, p))
        .collect()
}

// ─────────────── Exportar ───────────────

#[test]
fn csv_con_bom_punto_y_coma_y_coma_decimal_y_vuelve_a_importarse_igual() {
    let (repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let filas = RepositorioDeBases::filas(&repo, &id);
    let mut bytes = Vec::new();
    ExportadorCsv::new(';')
        .escribir(&base, &Alcance::entera(&base, &filas), &filas, &mut bytes)
        .unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    let texto = String::from_utf8(bytes[3..].to_vec()).unwrap();
    let lineas: Vec<&str> = texto.split("\r\n").collect();
    assert_eq!(
        lineas[0],
        "Código y título;ID;Estado;Disciplina;Etiquetas;Hojas;Entrega;Revisada;Responsable;Enlace"
    );
    assert!(lineas.iter().any(|l| l.starts_with(
        "E-102 Forjado de planta primera;P-002;En revisión;Estructura;Urgente;2;2026-12-08;false;Lucía R.;"
    )));
    let l = lector_csv::leer_bytes(&bytes, "x.csv", &Opciones::default());
    assert_eq!(l.separador, ';');
    let leida = TablaLeida::nueva(l.tabla, "csv");
    let mut otro = repo_vacio(4);
    let previa = VistaPrevia::de(&leida, None);
    let inf = importar(
        &mut otro,
        &leida,
        &PlanDeImportacion {
            destinos: previa.destinos(),
            clave: None,
            nombre_base: "Copia".into(),
        },
    );
    let b2 = RepositorioDeBases::base(&otro, inf.base.as_ref().unwrap()).unwrap();
    let f2 = RepositorioDeBases::filas(&otro, &b2.id);
    let originales: Vec<Vec<String>> = filas
        .ids()
        .iter()
        .map(|i| textos_de(&base, filas.fila(i).unwrap()))
        .collect();
    let copias: Vec<Vec<String>> = inf
        .filas_creadas
        .iter()
        .map(|i| textos_de(&b2, f2.fila(i).unwrap()))
        .collect();
    // Las opciones nuevas se crean en el orden en que aparecen: una lista
    // «Urgente, Cliente» puede volver como «Cliente, Urgente».
    let normal = |v: Vec<Vec<String>>| -> Vec<Vec<String>> {
        v.into_iter()
            .map(|f| {
                f.into_iter()
                    .map(|c| {
                        let mut e: Vec<&str> = c.split(", ").collect();
                        e.sort();
                        e.join(", ")
                    })
                    .collect()
            })
            .collect()
    };
    assert_eq!(normal(originales), normal(copias));
}

#[test]
fn markdown_escapa_barras_y_saltos_y_se_vuelve_a_leer() {
    let (repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let filas = RepositorioDeBases::filas(&repo, &id);
    let md = ExportadorMarkdown::default().texto(&base, &Alcance::entera(&base, &filas), &filas);
    let t = lector_markdown::leer_texto(&md, true).unwrap();
    let nombres: Vec<String> = base
        .vivas()
        .iter()
        .filter(|p| !p.oculta)
        .map(|p| p.nombre.clone())
        .collect();
    assert_eq!(t.cabeceras, nombres);
    assert_eq!(t.filas.len(), filas.tamano());
    assert!(md.lines().nth(1).unwrap().contains("---:"));
}

#[test]
fn xlsx_con_cabecera_fija_autofiltro_numeros_y_fechas_y_lo_abre_el_lector_de_hojas() {
    let (repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let filas = RepositorioDeBases::filas(&repo, &id);
    let a = Alcance::entera(&base, &filas);
    let x = ExportadorXlsx::default();
    let hoja = x.hoja("Planos", &base, &a, &filas);
    let partes = pindesk_bases::conectores::libro_de_coleccion::partes(std::slice::from_ref(&hoja));
    let xml = &partes
        .iter()
        .find(|(n, _)| n == "xl/worksheets/sheet1.xml")
        .unwrap()
        .1;
    assert!(xml.contains("state=\"frozen\"") && xml.contains("ySplit=\"1\""));
    assert!(xml.contains("<autoFilter ref=\"A1:J7\"/>"));
    assert!(xml.contains("<v>3</v>"), "las hojas son numeros");
    assert!(
        xml.contains(">46364</v>"),
        "las fechas son numeros de serie"
    );
    assert!(
        partes
            .iter()
            .any(|(n, c)| n == "xl/styles.xml" && c.contains("<b/>"))
    );

    // El lector de hojas de la app lo abre: cabecera, numeros y fechas.
    let bytes = x.escribir(&base, &a, &filas);
    let libro = pindesk_hojas::Libro::desde_bytes(bytes, pindesk_hojas::Regional::en_us()).unwrap();
    let mut h = libro.abrir_hoja(0);
    h.cargar_todo();
    let texto = |f: u32, c: u32| {
        h.celda(f, c)
            .map(|x| libro.texto_crudo(&h, x))
            .unwrap_or_default()
    };
    assert_eq!(texto(0, 0), "Código y título");
    assert_eq!(h.max_fila() + 1, 7);
    let e102 = (1..7).find(|&f| texto(f, 0).starts_with("E-102")).unwrap();
    assert_eq!(texto(e102, 5), "2");
    assert_eq!(texto(e102, 6), "46364");
    assert_eq!(texto(e102, 7), "FALSE");
}

#[test]
fn columnas_visibles_de_una_vista_para_exportar() {
    let b = Muestras::registro_de_planos(None);
    let mut v = b.vistas_vivas()[0].clone();
    v.visibles = vec![
        ColumnaVisible::de(Muestras::hojas()),
        ColumnaVisible::de(Muestras::titulo()),
    ];
    let a = Alcance::de_vista(&b, &v, Vec::new());
    assert_eq!(a.columnas, vec![Muestras::hojas(), Muestras::titulo()]);
}

// ─────────────── Pegar ───────────────

#[test]
fn lo_pegado_de_excel_de_una_web_y_de_markdown_se_entiende_igual() {
    let excel = pegar::celdas(Some("A\tB\r\n1\t\"dos\nlíneas\"\r\n"), None);
    assert_eq!(excel, vec![vec!["A", "B"], vec!["1", "dos\nlíneas"]]);
    let html = pegar::celdas(
        Some("A\tB"),
        Some(
            "<meta charset='utf-8'><table><tr><th>A</th><th colspan=\"2\">B &amp; C</th></tr><tr><td>1<br>2</td><td>x</td><td>&#8364;</td></tr></table>",
        ),
    );
    assert_eq!(html, vec![vec!["A", "B & C", ""], vec!["1\n2", "x", "€"]]);
    assert_eq!(
        pegar::celdas(Some("| A | B |\n|---|---|\n| 1 | 2 |"), None),
        vec![vec!["A", "B"], vec!["1", "2"]]
    );
    assert_eq!(
        pegar::celdas(Some("uno\ndos\n"), None),
        vec![vec!["uno"], vec!["dos"]]
    );
}

#[test]
fn pegar_dentro_de_las_columnas_rellena_desde_la_celda_activa_y_crea_las_que_faltan() {
    let (mut repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let filas = RepositorioDeBases::filas(&repo, &id);
    let columnas: Vec<IdProp> = base.vistas_vivas()[0]
        .visibles
        .iter()
        .map(|c| c.prop.clone())
        .collect();
    let orden = filas.ids();
    let celdas = pegar::celdas(Some("7\t2026-12-24\n9\tno es fecha\n4\t01/01/2027\n"), None);
    assert!(pegar::cabe(&celdas, &columnas, &Muestras::hojas()));
    let p = pegar::rellenar(
        &base,
        &filas,
        &orden,
        &columnas,
        Some(&orden[4]),
        &Muestras::hojas(),
        &celdas,
        ',',
    );
    assert_eq!((p.cambiadas, p.creadas, p.sin_convertir), (2, 1, 1));
    repo.aplicar(p.op.as_ref().unwrap()).unwrap();
    let despues = RepositorioDeBases::filas(&repo, &id);
    let f = despues.fila(&orden[4]).unwrap();
    assert_eq!(
        f.valores.get(&Muestras::hojas()),
        Some(&Valor::Numero(Decimal::de_entero(7)))
    );
    assert_eq!(
        f.valores.get(&Muestras::entrega()),
        Some(&Valor::fecha(Instante::dia(
            Dia::nuevo(2026, 12, 24).unwrap()
        )))
    );
    assert_eq!(despues.tamano(), 7);
}

#[test]
fn si_no_cabe_se_ofrece_crear_filas_nuevas_y_la_cabecera_manda() {
    let (mut repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let columnas: Vec<IdProp> = base.vistas_vivas()[0]
        .visibles
        .iter()
        .map(|c| c.prop.clone())
        .collect();
    let celdas = pegar::celdas(
        Some("Hojas;Código y título;Estado\n3;S-01 Seguridad;Emitido\n5;S-02 Salud;Nuevo estado\n"),
        None,
    );
    assert!(!pegar::cabe(&celdas, &columnas, columnas.last().unwrap()));
    let p = pegar::como_filas_nuevas(&base, &columnas, &celdas, ',');
    assert_eq!(p.creadas, 2);
    repo.aplicar(p.op.as_ref().unwrap()).unwrap();
    let b2 = RepositorioDeBases::base(&repo, &id).unwrap();
    let estado = b2.propiedad(&Muestras::estado()).unwrap();
    assert!(
        estado
            .opciones()
            .unwrap()
            .vivas()
            .iter()
            .any(|o| o.nombre == "Nuevo estado")
    );
    assert_eq!(RepositorioDeBases::filas(&repo, &id).tamano(), 8);
}

// ─────────────── Mensaje y lo soltado → fila ───────────────

fn con_archivos() -> Base {
    let mut b = Muestras::registro_de_planos(None);
    b.propiedades.push(Propiedad::nueva(
        IdProp::new("arc001"),
        "Planos",
        TipoProp::Archivos,
        ConfigProp::archivos(),
        Orden::new("z"),
    ));
    b
}

fn cx(azar: &mut Azar) -> Contexto<'_> {
    Contexto {
        hoy: Dia::nuevo(2026, 12, 13).unwrap(),
        ahora: Hora::hm(10, 30),
        yo: None,
        azar,
    }
}

fn valores(op: &Operacion) -> (&BTreeMap<IdProp, Valor>, &Vec<Bloque>, Option<&String>) {
    match op {
        Operacion::CrearFila {
            valores,
            cuerpo,
            plantilla,
            ..
        } => (valores, cuerpo, plantilla.as_ref()),
        _ => panic!("no es CrearFila"),
    }
}

#[test]
fn un_mensaje_pasa_a_fila_con_su_texto_de_titulo_y_el_archivo_en_archivos() {
    let b = con_archivos();
    let mut azar = Azar::new(1);
    let m = MensajeParaFila {
        uid: Some("U1".into()),
        texto: String::new(),
        nombre: "Plano E-104.pdf".into(),
        modo: Some(ModoMedio::Plano),
    };
    let op = FilasDeFuera::de_mensaje(&b, &m, None, &mut cx(&mut azar));
    let (v, cuerpo, _) = valores(&op);
    assert_eq!(
        v.get(&Muestras::titulo()),
        Some(&Valor::texto("Plano E-104.pdf"))
    );
    assert_eq!(
        v.get(&IdProp::new("arc001")),
        Some(&Valor::Archivos(vec![RefArchivo::Mensaje("U1".into())]))
    );
    assert!(cuerpo.is_empty());
}

#[test]
fn una_nota_larga_corta_el_titulo_y_sin_archivos_el_adjunto_va_al_cuerpo() {
    let b = Muestras::registro_de_planos(None);
    let largo = "Revisar con la dirección facultativa el replanteo de los pilares de la planta primera antes del hormigonado del viernes";
    let mut azar = Azar::new(1);
    let m = MensajeParaFila {
        uid: Some("U2".into()),
        texto: format!("{largo}\n\nSegundo párrafo"),
        nombre: "foto.jpg".into(),
        modo: Some(ModoMedio::Imagen),
    };
    let op = FilasDeFuera::de_mensaje(&b, &m, None, &mut cx(&mut azar));
    let (v, cuerpo, _) = valores(&op);
    let Some(Valor::Texto(titulo)) = v.get(&Muestras::titulo()) else {
        panic!("titulo")
    };
    assert!(
        titulo.chars().count() <= 81 && titulo.ends_with('…'),
        "{titulo}"
    );
    let textos: Vec<&str> = cuerpo
        .iter()
        .filter_map(|b| match &b.clase {
            ClaseBloque::Texto { md, .. } => Some(md.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(textos, vec![largo, "Segundo párrafo"]);
    let medios: Vec<&str> = cuerpo
        .iter()
        .filter_map(|b| match &b.clase {
            ClaseBloque::Medio { msg, .. } => Some(msg.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(medios, vec!["U2"]);
}

#[test]
fn con_plantilla_se_ponen_sus_valores() {
    let b = Muestras::registro_de_planos(None);
    let pl = Plantilla {
        id: "t1".into(),
        nombre: "Pendiente".into(),
        valores: BTreeMap::from([
            (
                Muestras::estado(),
                ValorPlantilla::Fijo(Valor::Opcion(IdOpcion::new("bor"))),
            ),
            (Muestras::entrega(), ValorPlantilla::Hoy),
        ]),
        cuerpo: Vec::new(),
        orden: Orden::new("V"),
        borrada: None,
        resto: None,
    };
    let mut azar = Azar::new(1);
    let m = MensajeParaFila {
        uid: None,
        texto: "Llamar al cliente".into(),
        nombre: String::new(),
        modo: None,
    };
    let op = FilasDeFuera::de_mensaje(&b, &m, Some(&pl), &mut cx(&mut azar));
    let (v, _, plantilla) = valores(&op);
    assert_eq!(
        v.get(&Muestras::estado()),
        Some(&Valor::Opcion(IdOpcion::new("bor")))
    );
    assert_eq!(
        v.get(&Muestras::entrega()),
        Some(&Valor::fecha(Instante::dia(
            Dia::nuevo(2026, 12, 13).unwrap()
        )))
    );
    assert_eq!(plantilla.map(String::as_str), Some("t1"));
}

#[test]
fn lo_soltado_usa_el_asunto_de_titulo_y_los_archivos_van_a_archivos() {
    let b = con_archivos();
    let mut azar = Azar::new(1);
    let archivos = [
        MensajeParaFila {
            uid: Some("A1".into()),
            texto: String::new(),
            nombre: "acta.pdf".into(),
            modo: Some(ModoMedio::Archivo),
        },
        MensajeParaFila {
            uid: Some("A2".into()),
            texto: String::new(),
            nombre: "foto.jpg".into(),
            modo: Some(ModoMedio::Imagen),
        },
    ];
    let op = FilasDeFuera::de_compartido(
        &b,
        "https://ejemplo.org/acta\nnotas",
        "Acta de obra 12",
        &archivos,
        None,
        &mut cx(&mut azar),
    );
    let (v, cuerpo, _) = valores(&op);
    assert_eq!(
        v.get(&Muestras::titulo()),
        Some(&Valor::texto("Acta de obra 12"))
    );
    let Some(Valor::Archivos(a)) = v.get(&IdProp::new("arc001")) else {
        panic!("archivos")
    };
    assert_eq!(a.len(), 2);
    assert_eq!(cuerpo.len(), 1);
}

// ─────────────── Convertir ───────────────

#[test]
fn tareas_a_coleccion_copia_con_titulo_hecha_lista_hora_y_etiquetas() {
    let hoy = Dia::nuevo(2026, 12, 13).unwrap();
    let tareas = vec![
        TareaParaFila {
            lista: "Obra".into(),
            texto: "Pedir hormigón".into(),
            hecha: false,
            hora: Some(Instante::con_hora(hoy, Hora::hm(9, 0), None)),
            etiquetas: vec!["compras".into()],
        },
        TareaParaFila {
            lista: "Obra".into(),
            texto: "Revisar armado".into(),
            hecha: true,
            hora: None,
            etiquetas: Vec::new(),
        },
        TareaParaFila {
            lista: "Casa".into(),
            texto: "Pagar luz".into(),
            hecha: false,
            hora: Some(Instante::dia(hoy.mas_dias(2))),
            etiquetas: vec!["casa".into(), "compras".into()],
        },
    ];
    let nombres = NombresDeTareas {
        titulo: "Título".into(),
        hecha: "Hecha".into(),
        lista: "Lista".into(),
        hora: "Hora".into(),
        etiquetas: "Etiquetas".into(),
    };
    let (leida, plan) = ConvertirEnColeccion::de_tareas(&tareas, &nombres, "Tareas");
    let mut repo = repo_vacio(2);
    let mut imp = Importador::new(3);
    imp.zona = "Europe/Madrid".into();
    let inf = imp.importar(
        &mut repo,
        &leida,
        &plan,
        None,
        None,
        "importar",
        &mut |_| true,
    );
    let b = RepositorioDeBases::base(&repo, inf.base.as_ref().unwrap()).unwrap();
    assert_eq!(
        b.vivas().iter().map(|p| p.tipo).collect::<Vec<_>>(),
        vec![
            TipoProp::Titulo,
            TipoProp::Casilla,
            TipoProp::Seleccion,
            TipoProp::Fecha,
            TipoProp::Multi
        ]
    );
    assert_eq!(inf.total_sin_convertir, 0);
    let f = RepositorioDeBases::filas(&repo, &b.id);
    assert_eq!(
        textos_de(&b, f.fila(&inf.filas_creadas[0]).unwrap()),
        vec![
            "Pedir hormigón",
            "false",
            "Obra",
            "2026-12-13T09:00",
            "compras"
        ]
    );
    assert_eq!(
        textos_de(&b, f.fila(&inf.filas_creadas[2]).unwrap()),
        vec!["Pagar luz", "false", "Casa", "2026-12-15", "compras, casa"]
    );
}

#[test]
fn una_tabla_del_chat_pasa_a_coleccion_y_vuelve_a_tabla() {
    let s = |f: &[&str]| f.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let valores = vec![
        s(&["", "", "", ""]),
        s(&["", "Material", "Precio", "Pedido"]),
        s(&["", "Cemento", "7.5", "03/12/2026"]),
        s(&["", "Arena", "2", "05/12/2026"]),
        s(&["", "", "", ""]),
    ];
    let (leida, plan) = ConvertirEnColeccion::de_tabla(&valores, "Materiales", '.');
    assert_eq!(leida.tabla.cabeceras, vec!["Material", "Precio", "Pedido"]);
    assert_eq!(
        leida.tabla.tipos_sugeridos,
        vec![TipoProp::Titulo, TipoProp::Numero, TipoProp::Fecha]
    );
    let mut repo = repo_vacio(2);
    let inf = importar(&mut repo, &leida, &plan);
    assert!(inf.ok());
    let b = RepositorioDeBases::base(&repo, inf.base.as_ref().unwrap()).unwrap();
    let f = RepositorioDeBases::filas(&repo, &b.id);
    let a = Alcance {
        filas: inf.filas_creadas.clone(),
        columnas: Alcance::columnas_de(&b),
    };
    let vuelta = ConvertirEnColeccion::a_tabla(&b, &a, &f, &TextoDeCelda::new('.'));
    assert_eq!(
        vuelta,
        vec![
            s(&["Material", "Precio", "Pedido"]),
            s(&["Cemento", "7.5", "2026-12-03"]),
            s(&["Arena", "2", "2026-12-05"])
        ]
    );
}

#[test]
fn importar_a_una_coleccion_existente_con_columna_clave_actualiza_en_vez_de_duplicar() {
    let (mut repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let l = lector_csv::leer_texto(
        "Código y título;Hojas;Nueva\nE-101 Cimentación;9;x1\nZ-999 Otro;1;x2\n",
        &Opciones::default(),
    );
    let leida = TablaLeida::nueva(l.tabla, "csv");
    let previa = VistaPrevia::de(&leida, Some(&base));
    assert_eq!(
        previa.columnas[0].destino,
        Destino::Existente(Muestras::titulo())
    );
    assert_eq!(
        previa.columnas[1].destino,
        Destino::Existente(Muestras::hojas())
    );
    assert!(matches!(previa.columnas[2].destino, Destino::Nueva { .. }));
    let plan = PlanDeImportacion {
        destinos: previa.destinos(),
        clave: Some(0),
        nombre_base: String::new(),
    };
    let inf = Importador::new(1).importar(
        &mut repo,
        &leida,
        &plan,
        Some(&id),
        None,
        "importar",
        &mut |_| true,
    );
    assert_eq!((inf.actualizadas, inf.creadas), (1, 1));
    let filas = RepositorioDeBases::filas(&repo, &id);
    assert_eq!(filas.tamano(), 7);
    let e101 = filas
        .filas()
        .find(|f| f.valores.get(&Muestras::titulo()) == Some(&Valor::texto("E-101 Cimentación")))
        .unwrap();
    assert_eq!(
        e101.valores.get(&Muestras::hojas()),
        Some(&Valor::Numero(Decimal::de_entero(9)))
    );
    assert!(
        RepositorioDeBases::base(&repo, &id)
            .unwrap()
            .vivas()
            .iter()
            .any(|p| p.nombre == "Nueva")
    );
    // Y es un solo paso de deshacer.
    assert!(matches!(
        repo.historial.last(),
        Some(Operacion::Lote { .. })
    ));
}

#[test]
fn cancelar_mientras_se_prepara_no_deja_nada_escrito() {
    let mut repo = repo_vacio(2);
    let texto = std::iter::once("A,B".to_string())
        .chain((1..=3000).map(|i| format!("f{i},{i}")))
        .collect::<Vec<_>>()
        .join("\n");
    let l = lector_csv::leer_texto(&texto, &Opciones::default());
    let plan = PlanDeImportacion {
        destinos: vec![
            Destino::Nueva {
                nombre: "A".into(),
                tipo: TipoProp::Titulo,
            },
            Destino::Nueva {
                nombre: "B".into(),
                tipo: TipoProp::Numero,
            },
        ],
        ..Default::default()
    };
    let inf = Importador::default().importar(
        &mut repo,
        &TablaLeida::nueva(l.tabla, "csv"),
        &plan,
        None,
        None,
        "importar",
        &mut |p| p <= 0.1,
    );
    assert_eq!(inf.error, Some(ErrorDeImportacion::Cancelada));
    assert!(RepositorioDeBases::bases(&repo).is_empty());
}

// ─────────────── Copia JSON ───────────────

#[test]
fn una_fila_por_linea_y_legible() {
    let b = Muestras::registro_de_planos(None);
    let t = formato_json::texto(&b, &[]);
    assert!(t.starts_with("{\"formato\":\"pindesk-coleccion\",\"version\":1,"));
    assert!(formato_json::leer(&t).is_some());
    assert!(formato_json::leer("[{\"a\":1}]").is_none());
    assert!(formato_json::leer("no es json").is_none());
}

#[test]
fn lo_desconocido_y_las_lineas_que_no_son_json_se_conservan() {
    let b0 = Muestras::registro_de_planos(None);
    let texto = basedatos::escribir(&b0)
        + "\n{\"id\":\"zz1\",\"k\":\"zeta\",\"nuevo\":[1,2]}\nesto no es JSON {";
    let b = basedatos::leer(&texto, &b0.id, &b0.chat).ok().unwrap();
    assert_eq!(b.resto.len(), 2);
    let t1 = formato_json::texto(&b, &[]);
    let c = formato_json::leer(&t1).unwrap();
    let mut a: Vec<&str> = texto.split('\n').collect();
    let escrito = basedatos::escribir(&c.base);
    let mut e: Vec<&str> = escrito.split('\n').collect();
    a.sort();
    e.sort();
    assert_eq!(a, e);
    assert_eq!(t1, formato_json::texto(&c.base, &c.filas));
    assert!(t1.contains("\"esto no es JSON {\""));
}

#[test]
fn restaurar_en_un_repositorio_conserva_ids_marcas_valores_y_cuerpo() {
    let (mut repo, id) = con_ejemplos();
    let base = RepositorioDeBases::base(&repo, &id).unwrap();
    let primera = RepositorioDeBases::filas(&repo, &id).ids()[0].clone();
    let bloque = Bloque {
        id: IdBloque::new("b0000001"),
        orden: Orden::new("V"),
        sangria: 0,
        clase: ClaseBloque::Texto {
            estilo: EstiloTexto::Parrafo,
            md: "Revisar con la DF".into(),
            hecha: None,
        },
        resto: None,
    };
    repo.aplicar(&Operacion::EditarBloques {
        base: id.clone(),
        fila: primera,
        cambios: vec![CambioBloque::Poner(bloque)],
    })
    .unwrap();
    let filas = RepositorioDeBases::filas(&repo, &id);
    let mut salida = Vec::new();
    exportar_json(&base, &Alcance::entera(&base, &filas), &filas, &mut salida).unwrap();
    let c = formato_json::leer(&String::from_utf8(salida.clone()).unwrap()).unwrap();
    assert_eq!(c.filas.len(), filas.tamano());
    // Ida y vuelta exacta del documento.
    assert_eq!(formato_json::texto(&c.base, &c.filas).into_bytes(), salida);

    let mut otro = repo_vacio(9);
    let r = restaurar::coleccion(&mut otro, &c, None, None);
    assert_eq!(r.error, None);
    let nueva = RepositorioDeBases::base(&otro, r.base.as_ref().unwrap()).unwrap();
    let nuevas = RepositorioDeBases::filas(&otro, &nueva.id);
    let mut esperada = base.clone();
    esperada.id = nueva.id.clone();
    esperada.chat = nueva.chat.clone();
    esperada.permisos = nueva.permisos.clone();
    assert_eq!(basedatos::escribir(&esperada), basedatos::escribir(&nueva));
    assert_eq!(filas.ids(), nuevas.ids());
    for f in filas.filas() {
        let g = nuevas.fila(&f.id).unwrap();
        assert_eq!(f.valores, g.valores);
        assert_eq!(f.cuerpo, g.cuerpo);
        assert_eq!(f.meta.marca(), g.meta.marca());
    }
}
