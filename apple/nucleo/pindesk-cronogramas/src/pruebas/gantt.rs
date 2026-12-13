//! La Gantt a la manera de Project (`CronogramaGanttTest.kt` de Android
//! v0.196.0): escala, alto de las filas, dias libres, flechas y hoy. Y la
//! pagina de un original de Project que no se deja leer.

use super::Catalogo;
use crate::cronograma::{Origen, Predecesora, Proyecto, Relacion, Tarea};
use crate::fecha::Fecha;
use crate::pagina::{self, Escala};

fn t(id: &str, ini: &str, fin: &str, vinculos: &[(&str, Relacion)], resumen: bool) -> Tarea {
    Tarea {
        id: id.into(),
        codigo: id.into(),
        nombre: format!("Tarea {id}"),
        nivel: if resumen { 0 } else { 1 },
        inicio: Fecha::de_iso(ini),
        fin: Fecha::de_iso(fin),
        duracion_dias: Some(1.0),
        avance: Some(0.0),
        hito: false,
        resumen,
        critica: false,
        predecesoras: vinculos
            .iter()
            .map(|(p, r)| Predecesora {
                codigo: p.to_string(),
                id: p.to_string(),
                relacion: Some(*r),
            })
            .collect(),
        holgura_dias: None,
        costo: None,
    }
}

fn proyecto(libres: Option<Vec<i64>>) -> Proyecto {
    Proyecto {
        nombre: "Prueba".into(),
        tareas: vec![
            t("R", "2025-11-28T08:00", "2025-12-05T18:00", &[], true),
            t("A", "2025-11-28T08:00", "2025-11-29T18:00", &[], false),
            t(
                "B",
                "2025-12-01T08:00",
                "2025-12-02T18:00",
                &[("A", Relacion::FinComienzo)],
                false,
            ),
            t(
                "C",
                "2025-12-01T08:00",
                "2025-12-05T18:00",
                &[
                    ("B", Relacion::ComienzoComienzo),
                    ("A", Relacion::FinFin),
                    // Caso negativo: una predecesora que no esta no dibuja
                    // nada.
                    ("Z", Relacion::FinComienzo),
                ],
                false,
            ),
        ],
        origen: Origen::MsProjectMpp,
        libres,
    }
}

fn dia(a: i32, m: u8, d: u8) -> i64 {
    Fecha::nueva(a, m, d, 0, 0, 0).unwrap().dias()
}

#[test]
fn la_escala_va_segun_lo_largo() {
    assert_eq!(Escala::para(57), Escala::Dias);
    assert_eq!(Escala::para(150), Escala::Dias);
    assert_eq!(Escala::para(300), Escala::Semanas);
    assert_eq!(Escala::para(1200), Escala::Meses);
}

#[test]
fn el_nombre_largo_pide_mas_lineas_hasta_seis() {
    assert_eq!(pagina::lineas_del_nombre("Reunion de KOM", 3), 1);
    let largo = "Coordinación y exámenes médicos para la visita de campo del personal";
    assert!(
        pagina::lineas_del_nombre(largo, 1) > 1,
        "uno largo no cabe en una línea"
    );
    assert!(pagina::lineas_del_nombre(largo, 6) >= pagina::lineas_del_nombre(largo, 0));
    assert!(pagina::lineas_con_letra(largo, 1, true) >= pagina::lineas_con_letra(largo, 1, false));
    assert_eq!(pagina::lineas_del_nombre(&"x".repeat(900), 0), 6);
    assert_eq!(pagina::lineas_del_nombre("", 0), 1);
}

/// Lo que hay en el `d` del camino de una clase (`fl`, `pf`, `nl`...).
fn trazo(h: &str, clase: &str) -> Option<String> {
    let fin = format!(r#"" class="{clase}"/>"#);
    let k = h.find(&fin)?;
    let ini = h[..k].rfind(r#"d=""#)? + 3;
    Some(h[ini..k].to_string())
}

/// Solo la Gantt (sin la escala), donde van los caminos de las filas.
fn gantt(h: &str) -> String {
    let i = h.find(r#"<svg class="gantt""#).unwrap();
    let f = h[i..].find("</svg>").unwrap();
    h[i..i + f].to_string()
}

#[test]
fn la_pagina_lleva_filas_que_casan_vinculos_libres_y_fechas() {
    let es = Catalogo::de("es-ES");
    let libres = vec![dia(2025, 11, 30), dia(2025, 12, 8)];
    let plan = proyecto(Some(libres));
    let h = pagina::cronograma_con_hoy(&plan, &es, None);
    // Una fila por tarea en los nombres y en los datos, con el mismo alto.
    let i_nom = h.find(r#"<div class="nom">"#).unwrap();
    let i_dat = h.find(r#"<div class="dat">"#).unwrap();
    let i_gan = h.find(r#"<div class="gan">"#).unwrap();
    let (nom, dat) = (&h[i_nom..i_dat], &h[i_dat..i_gan]);
    let altos = |s: &str| -> Vec<String> {
        s.split(r#"<div class="f "#)
            .skip(1)
            .map(|x| x.split(['"', ' ']).next().unwrap().to_string())
            .collect()
    };
    assert_eq!(altos(nom).len(), plan.tareas.len());
    assert_eq!(altos(nom), altos(dat));
    assert!(
        !nom.contains("style="),
        "sin estilos por fila en los nombres"
    );
    // La Gantt mide lo que las filas.
    let alto: usize = altos(nom)
        .iter()
        .map(|l| 28 + (l[1..].parse::<usize>().unwrap() - 1) * 16)
        .sum();
    let g = gantt(&h);
    assert!(g.contains(&format!(r#" height="{alto}""#)), "{g}");
    // Un camino y una punta por vinculo (A→B, B→C CC, A→C FF; la Z no
    // esta), y ninguno entre dos criticas.
    assert_eq!(trazo(&g, "fl").unwrap().matches('M').count(), 3, "{g}");
    assert_eq!(trazo(&g, "pf").unwrap().matches('M').count(), 3);
    assert_eq!(trazo(&g, "fl c"), None);
    let mut critico = proyecto(None);
    critico.tareas[1].critica = true;
    critico.tareas[2].critica = true;
    let gc = gantt(&pagina::cronograma_con_hoy(&critico, &es, None));
    assert_eq!(trazo(&gc, "pf c").unwrap().matches('M').count(), 1);
    // Los libres del calendario (empieza el lunes 24-11, a 24 px el dia):
    // el domingo 30 si, el sabado 29 no.
    let nl = trazo(&g, "nl").unwrap();
    assert!(nl.contains("M144,0h24V"), "{nl}");
    assert!(!nl.contains("M120,0"));
    // Sin calendario, sabado y domingo juntos en una figura.
    let sin = gantt(&pagina::cronograma_con_hoy(&proyecto(None), &es, None));
    assert!(trazo(&sin, "nl").unwrap().contains("M120,0h48V"));
    // Las fechas junto a la barra, la fase en barra fina y la escala.
    assert!(g.contains(">29 nov<") && g.contains(">2 dic<"), "{g}");
    assert!(g.contains(r#"class="rs""#));
    assert!(
        h.contains(">L</text>") && h.contains(">D</text>") && h.contains(">24 nov 2025</text>")
    );
    assert!(h.contains("MS Project (.mpp)"));
    // Sin hoy, sin su raya; con hoy dentro, con ella y su tarjeta.
    assert!(!h.contains(r#"class="hoy""#));
    let hoy = Fecha::nueva(2025, 12, 3, 0, 0, 0);
    let con = pagina::cronograma_con_hoy(&proyecto(None), &es, hoy);
    assert!(
        con.contains(r#"class="hoy""#)
            && con.contains("Día 6 de 8")
            && con.contains("Quedan 2 días"),
        "{con}"
    );
    // Y en ingles, con sus letras y sus rotulos.
    let en = pagina::cronograma_con_hoy(&proyecto(None), &Catalogo::de("en-US"), None);
    assert!(en.contains(">Task Name<") && en.contains(">W</text>") && en.contains("Non-working"));
}

#[test]
fn lo_que_importa_de_la_obra_va_arriba() {
    let es = Catalogo::de("es-ES");
    let mut plan = proyecto(None);
    plan.tareas[1].avance = Some(100.0);
    plan.tareas[2].avance = Some(50.0);
    plan.tareas[3].critica = true;
    let hoy = Fecha::nueva(2025, 12, 4, 0, 0, 0);
    let h = pagina::cronograma_con_hoy(&plan, &es, hoy);
    assert!(
        h.contains("<b>8 días</b>") && h.contains("28 nov 2025 → 5 dic 2025"),
        "{h}"
    );
    // El avance, pesado por duracion (las tres duran un dia): 50 %.
    assert!(h.contains("<b>50%</b>"), "{h}");
    assert!(
        h.contains("Previsto a hoy") && h.contains("pts de atraso"),
        "{h}"
    );
    assert!(
        h.contains(r#"<span class="e">Ruta crítica</span><b>1</b>"#),
        "{h}"
    );
    // Sin hoy, sin lo previsto ni la tarjeta de hoy.
    let sin = pagina::cronograma_con_hoy(&plan, &es, None);
    assert!(!sin.contains("Previsto a hoy") && !sin.contains(r#"class="e">Hoy<"#));
    // Un plan sin nada hecho no esta «atrasado»: no se sabe.
    let cero = pagina::cronograma_con_hoy(&proyecto(None), &es, hoy);
    assert!(cero.contains("Sin avance apuntado") && !cero.contains("pts de atraso"));
}

#[test]
fn el_dia_y_la_noche_sin_un_color_fijo() {
    let es = Catalogo::de("es-ES");
    let h = pagina::cronograma_con_hoy(&proyecto(None), &es, None);
    assert!(pagina::tiene_tema(&h) && h.contains(r#"name="color-scheme" content="light dark""#));
    // Los dos juegos: los mismos nombres y la noche no es el dia.
    let dia: Vec<_> = pagina::BASE_DIA.iter().chain(pagina::CRONO_DIA).collect();
    let noche: Vec<_> = pagina::BASE_NOCHE
        .iter()
        .chain(pagina::CRONO_NOCHE)
        .collect();
    assert_eq!(
        dia.iter().map(|x| x.0).collect::<Vec<_>>(),
        noche.iter().map(|x| x.0).collect::<Vec<_>>()
    );
    assert!(dia.iter().zip(&noche).all(|(d, n)| d.1 != n.1));
    // De dia en html; de noche con la clase o con el sistema (sin la clase
    // de dia); al imprimir, de dia otra vez.
    assert!(h.contains("html{--papel:#ffffff;"));
    assert!(h.contains("@media (prefers-color-scheme:dark){html:not(.dia){--papel:#0f1217;"));
    assert!(h.contains("html.noche{--papel:#0f1217;"));
    assert!(h.contains("@media print{html:root{--papel:#ffffff;"));
    // Fuera de los juegos, ni un color: todo por variables.
    let i = h.find("@media print{html:root{").unwrap();
    let resto = &h[i + h[i..].find("}}").unwrap()..];
    let fijo = resto.match_indices('#').find(|(i, _)| {
        resto[i + 1..]
            .chars()
            .take(3)
            .all(|c| c.is_ascii_hexdigit())
    });
    assert_eq!(
        fijo.map(|(i, _)| &resto[i.saturating_sub(40)..i + 10]),
        None
    );
    assert!(!resto.contains("rgb("));
    // Al imprimir, el plan de una pieza y encogido.
    assert!(h.contains(".plan{display:inline-flex;vertical-align:top;zoom:var(--zp,"));
    // Lo de anotada: nada pegado, y lo de ventana estrecha solo sin anotar.
    assert!(h.contains(
        "html.anotada .cabeza,html.anotada .nom,html.anotada .th,html.anotada .regla{position:static}"
    ));
    let estrecha = &h[h.find("@media (max-width:520px){").unwrap() + 25..];
    let estrecha = &estrecha[..estrecha.find("}}").unwrap() + 1];
    let reglas: Vec<&str> = estrecha
        .split('}')
        .map(str::trim)
        .filter(|r| r.contains('{'))
        .collect();
    assert!(reglas.len() > 3);
    assert!(
        reglas.iter().all(|r| r.starts_with("html:not(.anotada) ")),
        "{reglas:?}"
    );
    // El guion de acercar y anotar (ver `fijo`).
    assert!(h.contains("window.cronoAnotar=") && h.contains("window.cronoZoom="));
    assert!(h.contains("@container (max-width:448px)"));
}

#[test]
fn se_comparte_de_dia_y_al_pdf_va_entera_en_a3() {
    let es = Catalogo::de("es-ES");
    let h = pagina::cronograma_con_hoy(&proyecto(None), &es, None);
    let dia = pagina::de_dia(&h);
    assert!(
        dia.contains(r#"<html lang="es-ES" class="dia">"#),
        "{}",
        &dia[..80]
    );
    // Dos veces es lo mismo: no se apilan clases.
    assert_eq!(pagina::de_dia(&dia), dia);
    let ancho = pagina::ancho_del_plan(&h).unwrap();
    assert!(ancho > 460 + 194);
    let pdf = pagina::para_pdf(&h);
    assert!(pdf.contains("@page{size:A3 landscape;margin:15mm}") && pdf.contains("html{--zp:"));
    assert!(pdf.contains(r#"class="dia""#));
    // Caso negativo: una pagina ajena no se toca.
    assert_eq!(
        pagina::de_dia("<html><body>x</body></html>"),
        "<html><body>x</body></html>"
    );
    assert_eq!(pagina::ancho_del_plan("<html></html>"), None);
}

#[test]
fn ligera_con_miles_de_filas() {
    let es = Catalogo::de("es-ES");
    let mut p = proyecto(None);
    let base = p.tareas[1].clone();
    p.tareas = (0..4000)
        .map(|i| Tarea {
            id: format!("T{i}"),
            codigo: format!("T{i}"),
            nombre: format!("Partida de obra numero {i}"),
            ..base.clone()
        })
        .collect();
    let h = pagina::cronograma_con_hoy(&p, &es, None);
    assert!(h.len() < 4000 * 1000, "{} bytes", h.len());
    // El fondo en unos pocos trazos, no uno por fila.
    assert!(gantt(&h).matches("<path").count() < 12);
}

#[test]
fn un_plan_largo_va_por_semanas_o_por_meses_sin_letras_de_dias() {
    let es = Catalogo::de("es-ES");
    let mut p = proyecto(None);
    p.tareas[3].fin = Fecha::de_iso("2026-09-30T17:00");
    let h = pagina::cronograma_con_hoy(&p, &es, None);
    assert!(!h.contains(">X</text>") && h.contains(">dic 2025<"), "{h}");
    p.tareas[3].fin = Fecha::de_iso("2029-09-30T17:00");
    let h = pagina::cronograma_con_hoy(&p, &es, None);
    assert!(h.contains(">2027<") && h.contains(">jun<"), "{h}");
    // Por meses no se sombrean los dias (serian rayas de 2,5 px).
    assert_eq!(trazo(&gantt(&h), "nl"), None);
}
#[test]
fn la_pagina_de_un_original_que_no_se_lee() {
    let es = Catalogo::de("es-ES");
    let h = pagina::no_se_lee(
        "Plan <obra>.mpp",
        crate::lector_project::codigo::CONTRASENA,
        "El archivo está protegido con contraseña",
        &es,
    );
    assert!(h.contains("Plan &lt;obra&gt;.mpp"));
    assert!(h.contains("protegido con contraseña"));
    assert!(h.contains("Abrir con…"));
    assert!(h.contains("<details>"));
    assert!(!h.contains("<script"));
    // Sin mensaje de la libreria, sin el desplegable.
    let h = pagina::no_se_lee("x.mpp", 99, " ", &Catalogo::de("de-DE"));
    assert!(!h.contains("<details>") && h.contains("Öffnen mit…"));
}

/// **Alejarse** (Android `CronogramaGanttTest.seAlejaSinPerderLoPegado`,
/// 12-dic-2026): sin anotar va con `minimum-scale=1` y el zoom es de la
/// propia pagina (el `zoom` del plan, ver `fijo`); ya anotada no lleva nada
/// pegado y la amplia el visor. Al imprimir, nada pegado.
#[test]
fn se_aleja_sin_perder_lo_pegado() {
    let es = Catalogo::de("es-ES");
    let h = pagina::cronograma_con_hoy(&proyecto(None), &es, None);
    assert!(h.contains("minimum-scale=1\""));
    assert!(
        h.contains("window.cronoZoom=")
            && h.contains("window.cronoAnotar=")
            && h.contains("e.touches.length!=2")
    );
    assert!(
        !h.contains("lejos") && !h.contains("cronoAlejar") && !h.contains("cronoVisor"),
        "ya no hay nada que se recoloque con un guion"
    );
    assert!(h.contains(
        "@media print{.crono{width:auto}.cabeza{position:static;width:auto}.nom,.th,.regla{position:static}"
    ));
    // La cabeza de una anotada mide lo de su columna, no lo de la pantalla.
    assert!(h.contains("html.anotada .crono,html.anotada .cabeza{width:auto}"));
    assert!(h.contains("@container (max-width:448px)") && !h.contains("@media (max-width:480px)"));
}

/// La rueda del guion hace las cuentas de `vista` con sus mismas
/// constantes: si una cambia en Rust, la prueba pide cambiarla en el guion.
#[test]
fn el_guion_del_zoom_lleva_las_constantes_de_la_vista() {
    use crate::vista::*;
    let constantes = format!(
        "var PM={POR_MUESCA},GP={GANANCIA_DEL_PELLIZCO},MP={MAXIMO_POR_PASO},PXM={PX_POR_MUESCA};"
    );
    assert!(pagina::ACERCAR.contains(&constantes), "{constantes}");
    // Caso negativo: ya no le pide nada al visor (ni el zoom del WebView2 ni
    // el de ahora) ni transforma la pagina para la tinta.
    for no in [
        "pixpin_crono",
        "cronoVisor",
        "__pixpinZoomPropio",
        "chrome.webview",
    ] {
        assert!(!pagina::ACERCAR.contains(no), "{no}");
    }
}
