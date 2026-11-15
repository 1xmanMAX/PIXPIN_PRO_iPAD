//! El BC3 segun la norma **FIEBDC-3/2024** (fiebdc.es) y los casos de
//! archivos reales que documenta ogorhc/BC3 (Presto 8.7/8.8/25, Arquimedes,
//! TCQ): puerto de `Bc3NormaTest.kt` (Android v0.183.0) con sus mismos
//! casos —porcentajes en la descomposicion, el campo 3 de `~D`, capitulos
//! citados sin `#`, descomposiciones partidas en varias lineas, bytes nulos,
//! `~Y`/`~N`, subtotales y formulas en `~M`, etiquetas— y alguno mas: la
//! muestra `certificacion-2024.bc3`, el aviso de descuadre y la Gantt con
//! una barra al final.

use super::{BC3_2024, Catalogo};
use crate::presupuesto::{self, Presupuesto, TipoLinea, expresion};
use crate::{cronograma, pagina};

/// Un BC3 escrito aqui, en Windows-1252 (lo que dice su `~V`).
fn lee(s: &str) -> Presupuesto {
    let bytes: Vec<u8> = s
        .chars()
        .map(|c| u8::try_from(u32::from(c)).expect("cabe en un byte"))
        .collect();
    presupuesto::leer(&bytes).expect("se lee")
}

fn cerca(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn porcentaje_sobre_las_lineas_anteriores_con_su_mascara() {
    // Ejemplo de la norma: «O%N0001\\0.03\» = 3 % de las lineas anteriores
    // cuyo codigo empieza por O.
    let o = lee(r#"~V|Prueba|FIEBDC-3/2024|Presto 25||ANSI||2|
~C|OBRA##||Obra|||0|
~C|01#||Tabiques|||0|
~C|P1|m2|Tabique de ladrillo||||
~C|OMO1|h|Oficial|20||1|
~C|OMO2|h|Peón|15||1|
~C|MAT1|ud|Ladrillo|0.5||3|
~C|O%N0001|%|Medios auxiliares|||
~C|%CI|%|Costes indirectos|||
~D|OBRA##|01#\\1\|
~D|01#|P1\\10\|
~D|P1|OMO1\\1\OMO2\\2\MAT1\\40\O%N0001\\0.03\%CI\\0.05\|
"#);
    let p = &o.raiz.hijos[0].hijos[0];
    let pct = p.hijos.iter().find(|h| h.codigo == "O%N0001").unwrap();
    cerca(pct.precio, 20.0 + 30.0); // solo OMO1 y OMO2: empiezan por O
    cerca(pct.importe(), 1.5);
    let ci = p.hijos.iter().find(|h| h.codigo == "%CI").unwrap();
    // Sin mascara: todas las anteriores, porcentajes incluidos.
    cerca(ci.precio, 20.0 + 30.0 + 20.0 + 1.5);
    cerca(p.precio, 71.5 * 1.05);
    cerca(o.raiz.importe(), 10.0 * 71.5 * 1.05);
    assert_eq!(o.partidas, 1);
}

#[test]
fn campo_3_con_codigos_de_porcentaje_y_capitulos_sin_almohadilla() {
    // El capitulo se cita sin «#» en ~D (la norma lo permite) y la partida
    // trae el campo 3 con «PCT1;» en las lineas a las que se aplica.
    let o = lee(r#"~V||FIEBDC-3/2016\150126|TCQ 6.2||ANSI||2||||
~C|R##||Raíz|||0|
~C|CAP#||Capítulo|||0|
~C|U1|m3|Hormigón||||
~C|A|h|Mano de obra|10||1|
~C|B|t|Cemento|100||3|
~C|PCT1|%|Pérdidas|||
~D|R|CAP\\\\|
~D|CAP|U1\1\2\|
~D|U1||A\1\1\PCT1;\B\1\1\\PCT1\1\0.1\\|
"#);
    let cap = &o.raiz.hijos[0];
    assert_eq!(o.raiz.hijos.len(), 1);
    assert!(cap.es_capitulo);
    let u = &cap.hijos[0];
    assert_eq!(cap.hijos.len(), 1);
    cerca(u.cantidad, 2.0);
    // Solo la linea A lleva PCT1.
    cerca(
        u.hijos.iter().find(|h| h.codigo == "PCT1").unwrap().precio,
        10.0,
    );
    cerca(u.precio, 111.0);
    cerca(o.raiz.importe(), 222.0);
}

#[test]
fn multilinea_de_arquimedes_nulos_y_fin_de_archivo() {
    let texto = "~V|CYPE INGENIEROS, S.A.|FIEBDC-3/2012|ARQUIMEDES||ANSI|Presupuesto|2|\r\n\
        ~C|Q##||Vivienda|||0|\r\n~C|C1#||Uno|||0|\r\n~C|C2#||Dos|||0|\r\n~C|X|ud|Equis|7||0|\r\n\
        ~D|Q##\r\n|C1#\\\\1\r\n\\C2#\\\\1\r\n\\|\r\n~D|C1#\r\n|X\\\\3\r\n\\|\r\n~D|C2#|X\\\\1\\|\r\n\u{1A}";
    // Presto 8.8: un byte nulo detras de cada letra.
    let con_nulos: String = texto.chars().flat_map(|c| [c, '\0']).collect();
    for t in [texto, con_nulos.as_str()] {
        let o = lee(t);
        let resumenes: Vec<&str> = o.raiz.hijos.iter().map(|h| h.resumen.as_str()).collect();
        assert_eq!(resumenes, ["Uno", "Dos"]);
        cerca(o.raiz.importe(), 28.0);
        assert_eq!(o.programa, "ARQUIMEDES");
    }
}

#[test]
fn anadir_descomposicion_y_mediciones_subtotales_y_formulas() {
    // Tipo\Comentario\Unidades\Largo\Ancho\Alto por linea: una normal, un
    // subtotal parcial y una formula.
    let lineas_x = [
        "", "Sala", "2", "3", "1", "", "1", "", "", "", "", "", "3", "a*b/2", "4", "3", "", "",
    ]
    .join("\\")
        + "\\";
    let o = lee(&format!(
        r#"~V||FIEBDC-3/2020|Presto||ANSI||3|2|
~C|R##||Raíz|||0|
~C|C1#||Uno|||0|
~C|X|m2|Solera|10||0|
~C|Y|m|Zócalo|5||0|
~D|R##|C1#\\1\|
~D|C1#|X\\1\|
~Y|C1#|Y\\4\|
~M|C1#\X|1\1\|12|{lineas_x}|2.10|
~N|C1#\X|1\1\|0||
~M|C1#\Y|1\2\|4|\Pasillo\\4\\\|
~M|R\C1#|1\|1||A-27b|
"#
    ));
    let c1 = &o.raiz.hijos[0];
    assert_eq!(c1.hijos[1].codigo, "Y", "~Y añadio la linea");
    let x = &c1.hijos[0];
    let m = x.medicion.as_ref().unwrap();
    let l = &m.lineas;
    cerca(l[0].parcial.unwrap(), 6.0); // 2 × 3 × 1
    cerca(l[1].parcial.unwrap(), 6.0); // subtotal parcial
    assert_eq!(l[1].tipo, TipoLinea::Subtotal);
    cerca(l[2].parcial.unwrap(), 6.0); // a*b/2 con a=4, b=3
    cerca(x.cantidad, 12.0);
    assert_eq!(m.etiqueta, "2.10");
    assert!(o.certificacion);
    assert_eq!(o.numero_certificacion, "2");
    let html = pagina::presupuesto(&o, &Catalogo::de("es-ES"));
    assert!(
        html.contains(">2.10<") && html.contains(">A-27b<"),
        "{html}"
    );
    assert!(html.contains("Certificación n.º 2"), "{html}");
    assert!(html.contains("<i>Subtotal</i>"));
    cerca(o.raiz.importe(), 12.0 * 10.0 + 4.0 * 5.0);
}

#[test]
fn formulas() {
    let v = |e: &str, a: f64, b: f64| expresion::valor(e, [a, b, 0.0, 0.0]);
    cerca(v("2*(a+b)", 3.0, 4.0).unwrap(), 14.0);
    cerca(v("p*a^2", 2.0, 0.0).unwrap(), std::f64::consts::PI * 4.0);
    cerca(v("SIN(90)", 0.0, 0.0).unwrap(), 1.0);
    cerca(v("ROUND(2.71828,2)", 0.0, 0.0).unwrap(), 2.72);
    cerca(v("ROUND(2.675,2)", 0.0, 0.0).unwrap(), 2.68);
    cerca(v("INT(-2.7) + ABS(-1)", 0.0, 0.0).unwrap(), -1.0);
    cerca(v("2^3^2", 0.0, 0.0).unwrap(), 512.0);
    // Casos negativos: un comentario, un parentesis sin cerrar, una
    // funcion que no existe y una division por cero.
    assert_eq!(v("muro norte", 1.0, 1.0), None);
    assert_eq!(v("(a+b", 1.0, 1.0), None);
    assert_eq!(v("LOG(a)", 1.0, 1.0), None);
    assert_eq!(v("a/0", 1.0, 1.0), None);
}

#[test]
fn la_muestra_de_certificacion_2024() {
    let o = presupuesto::leer(BC3_2024).unwrap();
    assert_eq!(o.titulo, "Edificio de oficinas Mirador");
    assert_eq!(o.programa, "Presto 25");
    assert!(o.certificacion);
    assert_eq!(o.numero_certificacion, "4");
    assert_eq!(o.partidas, 3);
    assert_eq!(o.total_del_archivo, None);
    assert!(!o.descuadre());
    let tierras = &o.raiz.hijos[0];
    let estructura = &o.raiz.hijos[1];
    assert_eq!(tierras.medicion.as_ref().unwrap().etiqueta, "1");
    // «02» va sin «#» en ~D y ~Y: es el mismo capitulo, con sus dos
    // partidas.
    assert!(estructura.es_capitulo);
    assert_eq!(estructura.hijos.len(), 2);
    assert_eq!(estructura.hijos[1].codigo, "E03");

    // Excavacion: medios auxiliares sobre lo que empieza por M y costes
    // indirectos sobre todo.
    let e01 = &tierras.hijos[0];
    assert_eq!(e01.resumen, "Excavación de zanjas");
    let directo = 0.25 * 17.85 + 0.12 * 48.0;
    assert!((e01.precio - directo * 1.02 * 1.03).abs() < 1e-9);
    // ~N sumo la zanja de acometida al total y a las lineas.
    assert!((e01.cantidad - (34.33 + 1.92)).abs() < 1e-9);
    let l = &e01.medicion.as_ref().unwrap().lineas;
    assert_eq!(l.len(), 6);
    assert_eq!(l[2].tipo, TipoLinea::Subtotal);
    assert!((l[2].parcial.unwrap() - (24.0 * 0.6 * 1.2 + 18.5 * 0.6 * 1.2)).abs() < 1e-9);
    // La formula sirve para su linea y la siguiente.
    assert_eq!(l[3].tipo, TipoLinea::Formula);
    let pozo = |d: f64, h: f64| std::f64::consts::PI * (d / 2.0).powi(2) * h;
    assert!((l[3].parcial.unwrap() - pozo(1.2, 1.5)).abs() < 1e-9);
    assert!((l[4].parcial.unwrap() - pozo(1.2, 1.8)).abs() < 1e-9);
    assert_eq!(l[5].comentario, "Zanja de acometida");

    // Hormigon: el campo 3 de ~D, y el subtotal acumulado.
    let e02 = &estructura.hijos[0];
    let directo = 0.4 * 21.40 + 0.8 * 17.85 + 1.05 * 82.30 + 40.0 * 0.98;
    assert!((e02.precio - directo * 1.03).abs() < 1e-9);
    let l = &e02.medicion.as_ref().unwrap().lineas;
    assert_eq!(l[2].tipo, TipoLinea::SubtotalAcumulado);
    assert!((l[2].parcial.unwrap() - (4.0 * 1.8 * 1.8 * 0.6 + 2.0 * 2.2 * 2.2 * 0.7)).abs() < 1e-9);

    let html = pagina::presupuesto(&o, &Catalogo::de("es-ES"));
    for s in [
        ">1.1<",
        ">2.1<",
        ">2.2<",
        "Certificación n.º 4 (valorización)",
        "<i>Subtotal</i>",
        "<i>Subtotal acumulado</i>",
        "Medios auxiliares",
        "hecho con Presto 25",
        "3 partidas",
    ] {
        assert!(html.contains(s), "falta {s}");
    }
    assert!(!html.contains("class=\"d av\""));
}

#[test]
fn avisa_si_el_total_no_cuadra_con_el_del_archivo() {
    let bc3 = |total: &str| {
        lee(&format!(
            r#"~V||FIEBDC-3/2024|Presto||ANSI||2|
~C|R##||Raíz|{total}||0|
~C|C1#||Uno|||0|
~C|X|ud|Equis|7||0|
~D|R##|C1#\\1\|
~D|C1#|X\\4\|
"#
        ))
    };
    // 28 calculado; el archivo dice 1000.
    let o = bc3("1000");
    cerca(o.raiz.importe(), 28.0);
    assert_eq!(o.total_del_archivo, Some(1000.0));
    assert!(o.descuadre());
    let html = pagina::presupuesto(&o, &Catalogo::de("es-ES"));
    assert!(html.contains("El archivo dice 1,000.00"), "{html}");
    // Casos negativos: dentro del 0,5 %, o sin total en el archivo.
    assert!(!bc3("28.1").descuadre());
    assert!(!bc3("").descuadre());
}

#[test]
fn un_ciclo_en_la_descomposicion_no_cuelga() {
    let o = lee(r#"~V||FIEBDC-3/2024|Presto||ANSI||2|
~C|R##||Raíz|||0|
~C|C1#||Uno|||0|
~C|A|ud|A||||
~C|B|ud|B|3||0|
~D|R##|C1#\\1\|
~D|C1#|A\\2\|
~D|A|B\\1\A\\1\|
"#);
    // A se contiene a si misma: esa linea no se sigue.
    let a = &o.raiz.hijos[0].hijos[0];
    assert!(a.precio.is_finite());
    assert!(o.raiz.importe().is_finite());
}

#[test]
fn la_gantt_con_una_barra_pegada_al_final() {
    // B empieza a las 23:59 del ultimo dia: su barra (con su ancho minimo)
    // no se sale del dibujo, que acaba con holgura despues del fin.
    let xml = br#"<?xml version="1.0"?><Project xmlns="http://schemas.microsoft.com/project"><Name>Fin</Name><MinutesPerDay>480</MinutesPerDay><Tasks>
<Task><UID>1</UID><ID>1</ID><Name>A</Name><OutlineLevel>1</OutlineLevel><Start>2026-01-05T08:00:00</Start><Finish>2026-01-05T17:00:00</Finish><Duration>PT8H0M0S</Duration></Task>
<Task><UID>2</UID><ID>2</ID><Name>B</Name><OutlineLevel>1</OutlineLevel><Start>2026-01-06T23:59:00</Start><Finish>2026-01-06T23:59:00</Finish><Duration>PT1H0M0S</Duration></Task>
</Tasks></Project>"#;
    let p = cronograma::mspdi(xml, "fin.xml").unwrap();
    let html = pagina::cronograma_con_hoy(&p, &Catalogo::de("es-ES"), None);
    let ancho: f64 = html
        .split_once(r#"<svg class="gantt" width=""#)
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
        .parse()
        .unwrap();
    // Las barras: `<rect x=".." y=".." width=".." height="12" rx="3" class="b"/>`.
    let barras: Vec<&str> = html
        .split("<rect x=\"")
        .skip(1)
        .filter(|t| {
            t.split_once("/>")
                .is_some_and(|(r, _)| r.ends_with("class=\"b\""))
        })
        .collect();
    assert_eq!(barras.len(), 2, "{html}");
    for trozo in barras {
        let (x, resto) = trozo.split_once('"').unwrap();
        let w = resto
            .split_once(r#"width=""#)
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0;
        let fin = x.parse::<f64>().unwrap() + w.parse::<f64>().unwrap();
        assert!(fin <= ancho, "{x} + {w} > {ancho}");
        assert!(w.parse::<f64>().unwrap() >= 3.0, "ancho minimo");
    }
}
