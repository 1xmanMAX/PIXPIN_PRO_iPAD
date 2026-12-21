//! PT6c: `DisposicionDelCalendarioTest` de Android, con la zona
//! Europe/Madrid. En 2026 la hora cambia el 29 de marzo (02:00 → 03:00) y el
//! 25 de octubre (03:00 → 02:00).

use std::collections::BTreeMap;

use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formulas::zonas::Zona;
use pindesk_bases::interfaz::calendario as c;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{InstantaneaFilas, Muestras};

fn madrid() -> Zona {
    Zona::de("Europe/Madrid").unwrap()
}
fn d(m: u32, dia: u32) -> Dia {
    Dia::nuevo(2026, m, dia).unwrap()
}
fn f(id: &str) -> IdFila {
    IdFila::new(id)
}
fn todo(a: Dia, b: Option<Dia>) -> (Instante, Option<Instante>) {
    (Instante::dia(a), b.map(Instante::dia))
}
fn hm(h: u32, m: u32) -> Hora {
    Hora::hm(h, m)
}
fn con_hora(dia: Dia, h: u32, m: u32, zona: Option<&str>) -> Instante {
    Instante::con_hora(dia, hm(h, m), zona)
}
fn mad(dia: Dia, h: u32, m: u32) -> Instante {
    con_hora(dia, h, m, Some("Europe/Madrid"))
}
fn tramo(id: &str, v: &(Instante, Option<Instante>)) -> c::Tramo {
    c::tramo(&f(id), &v.0, v.1.as_ref(), &madrid())
}
fn valor(v: (Instante, Option<Instante>)) -> Valor {
    Valor::Fecha {
        inicio: v.0,
        fin: v.1,
    }
}

#[test]
fn hoy_sale_de_ahora_en_la_zona_del_aparato() {
    // 24-oct-2026 23:30 UTC.
    let ahora = Zona::utc().epoca_de(&d(10, 24), &hm(23, 30));
    assert_eq!(d(10, 25), c::hoy(ahora, &madrid()));
    assert_eq!(
        d(10, 24),
        c::hoy(ahora, &Zona::de("America/New_York").unwrap())
    );
}

#[test]
fn rejilla_del_mes_con_el_cambio_de_hora_sin_dias_perdidos_ni_repetidos() {
    let semanas = c::semanas_del_mes(2026, 10, 1);
    assert_eq!(5, semanas.len());
    assert_eq!(d(9, 28), semanas[0][0]);
    assert_eq!(d(11, 1), semanas[4][6]);
    let todos: Vec<Dia> = semanas.concat();
    assert_eq!(
        35,
        todos
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
    for w in todos.windows(2) {
        assert_eq!(w[0].mas_dias(1), w[1]);
    }
    assert_eq!(
        vec![19, 20, 21, 22, 23, 24, 25],
        semanas[3].iter().map(|x| x.dia).collect::<Vec<_>>()
    );
    let marzo = c::semanas_del_mes(2026, 3, 1);
    assert_eq!(6, marzo.len());
    assert_eq!(1, marzo.concat().iter().filter(|x| **x == d(3, 29)).count());
    assert_eq!(d(3, 30), marzo[5][0]);
}

#[test]
fn primer_dia_de_la_semana_segun_el_idioma() {
    assert_eq!(1, c::primer_dia_de_semana("es-ES"));
    assert_eq!(7, c::primer_dia_de_semana("en-US"));
    let us = c::semanas_del_mes(2026, 10, 7);
    assert_eq!(d(9, 27), us[0][0]);
    assert_eq!(7, us[0][0].dia_de_la_semana());
    assert_eq!(vec![7, 1], c::dias_de_semana(7)[..2].to_vec());
    assert_eq!(d(10, 25), c::inicio_de_semana(&d(10, 27), 7));
}

#[test]
fn un_rango_que_cruza_el_cambio_de_hora_se_pinta_como_barra_partida_en_dos_semanas() {
    let t = tramo("r", &todo(d(10, 23), Some(d(10, 27))));
    assert_eq!((d(10, 23), d(10, 27)), (t.desde, t.hasta));
    assert!(t.todo_el_dia() && t.varios_dias());
    let semanas = c::semanas_del_mes(2026, 10, 1);
    let b1 = c::barras_de_semana(&semanas[3], std::slice::from_ref(&t), false);
    assert_eq!(1, b1.len());
    assert_eq!((4, 6), (b1[0].col0, b1[0].col1));
    assert!(!b1[0].sigue_antes && b1[0].sigue_despues);
    let b2 = c::barras_de_semana(&semanas[4], std::slice::from_ref(&t), false);
    assert_eq!((0, 1), (b2[0].col0, b2[0].col1));
    assert!(b2[0].sigue_antes && !b2[0].sigue_despues);
    let tramos = vec![t];
    let dias = c::por_dia(&tramos, &semanas[0][0], &semanas[4][6]);
    assert_eq!(
        vec![23, 24, 25, 26, 27],
        dias.keys().map(|x| x.dia).collect::<Vec<_>>()
    );
}

#[test]
fn carriles_de_las_barras() {
    let semana = c::semana(&d(10, 21), 1);
    let a = tramo("a", &todo(d(10, 19), Some(d(10, 22))));
    let b = tramo("b", &todo(d(10, 21), Some(d(10, 25))));
    let cc = tramo("c", &todo(d(10, 23), Some(d(10, 24))));
    let solo = tramo("s", &todo(d(10, 20), None));
    let barras: BTreeMap<String, usize> = c::barras_de_semana(&semana, &[cc, b, a, solo], false)
        .into_iter()
        .map(|x| (x.tramo.fila.0.clone(), x.carril))
        .collect();
    assert_eq!(
        BTreeMap::from([
            ("a".to_string(), 0),
            ("b".to_string(), 1),
            ("c".to_string(), 0)
        ]),
        barras
    );
}

#[test]
fn las_de_todo_el_dia_no_se_desplazan_nunca() {
    let t = c::tramo(
        &f("x"),
        &Instante::dia(d(3, 29)),
        None,
        &Zona::de("+14:00").unwrap(),
    );
    assert_eq!((d(3, 29), d(3, 29), None), (t.desde, t.hasta, t.hora_desde));
}

#[test]
fn con_hora_y_zona_se_muestran_en_la_hora_local_del_aparato() {
    let h = |i: Instante| tramo("a", &(i, None)).hora_desde;
    assert_eq!(Some(hm(12, 0)), h(con_hora(d(10, 24), 10, 0, Some("UTC"))));
    assert_eq!(Some(hm(11, 0)), h(con_hora(d(10, 25), 10, 0, Some("UTC"))));
    assert_eq!(Some(hm(1, 30)), h(con_hora(d(3, 29), 0, 30, Some("UTC"))));
    assert_eq!(Some(hm(3, 30)), h(con_hora(d(3, 29), 1, 30, Some("UTC"))));
    let ny = tramo(
        "ny",
        &(con_hora(d(10, 31), 20, 0, Some("America/New_York")), None),
    );
    assert_eq!((d(11, 1), Some(hm(1, 0))), (ny.desde, ny.hora_desde));
    assert_eq!(Some(hm(9, 15)), h(con_hora(d(10, 25), 9, 15, None)));
}

#[test]
fn bloques_por_hora_en_la_noche_del_cambio() {
    let t = tramo("n", &(mad(d(10, 24), 22, 0), Some(mad(d(10, 25), 6, 0))));
    assert_eq!((d(10, 24), d(10, 25)), (t.desde, t.hasta));
    let tramos = vec![t];
    let sabado = c::bloques_del_dia(&d(10, 24), &tramos, 30);
    assert_eq!(
        (22 * 60, 1440),
        (sabado[0].minuto_desde, sabado[0].minuto_hasta)
    );
    let domingo = c::bloques_del_dia(&d(10, 25), &tramos, 30);
    assert_eq!(
        (0, 6 * 60),
        (domingo[0].minuto_desde, domingo[0].minuto_hasta)
    );
    let m = tramo("m", &(mad(d(10, 24), 22, 0), Some(mad(d(10, 25), 0, 0))));
    assert_eq!(d(10, 24), m.hasta);
    let tm = vec![m];
    assert_eq!(
        1440,
        c::bloques_del_dia(&d(10, 24), &tm, 30)[0].minuto_hasta
    );
    assert!(c::bloques_del_dia(&d(10, 25), &tm, 30).is_empty());
}

#[test]
fn bloques_que_se_solapan_van_en_columnas() {
    let dia = d(10, 25);
    let a = tramo("a", &(mad(dia, 9, 0), Some(mad(dia, 11, 0))));
    let b = tramo("b", &(mad(dia, 10, 0), Some(mad(dia, 12, 0))));
    let cc = tramo("c", &(mad(dia, 11, 0), Some(mad(dia, 13, 0))));
    let e = tramo("e", &(mad(dia, 15, 0), None));
    let r: BTreeMap<String, c::BloqueDeHora> = c::bloques_del_dia(&dia, &[cc, e, b, a], 30)
        .into_iter()
        .map(|x| (x.tramo.fila.0.clone(), x))
        .collect();
    assert_eq!(0, r["a"].columna);
    assert_eq!(1, r["b"].columna);
    assert_eq!(0, r["c"].columna);
    assert_eq!(2, r["a"].columnas);
    assert_eq!(1, r["e"].columnas);
    assert_eq!(15 * 60 + 30, r["e"].minuto_hasta);
}

#[test]
fn mover_una_fecha_conserva_la_hora_de_pared_la_zona_y_el_largo_del_rango() {
    let z = madrid();
    let movida = c::mover_a(
        &mad(d(3, 27), 10, 0),
        Some(&mad(d(3, 27), 11, 30)),
        &d(3, 30),
        &z,
    );
    assert_eq!(
        valor((mad(d(3, 30), 10, 0), Some(mad(d(3, 30), 11, 30)))),
        movida
    );
    let r = c::mover_a(
        &Instante::dia(d(10, 23)),
        Some(&Instante::dia(d(10, 27))),
        &d(10, 26),
        &z,
    );
    assert_eq!(valor(todo(d(10, 26), Some(d(10, 30)))), r);
    assert_eq!(
        valor(todo(d(10, 22), Some(d(10, 26)))),
        c::mover_dias(
            &Instante::dia(d(10, 23)),
            Some(&Instante::dia(d(10, 27))),
            -1,
            &z
        )
    );
    let ny = con_hora(d(10, 31), 20, 0, Some("America/New_York"));
    match c::mover_a(&ny, None, &d(11, 2), &z) {
        Valor::Fecha { inicio, .. } => {
            assert_eq!(con_hora(d(11, 1), 20, 0, Some("America/New_York")), inicio)
        }
        v => panic!("{v:?}"),
    }
}

#[test]
fn cambiar_la_hora_arrastrando_conserva_la_duracion_real() {
    let z = madrid();
    let r = c::con_hora(
        &mad(d(10, 24), 9, 0),
        Some(&mad(d(10, 24), 10, 0)),
        &d(10, 25),
        &hm(1, 30),
        &z,
    );
    assert_eq!(
        valor((mad(d(10, 25), 1, 30), Some(mad(d(10, 25), 2, 30)))),
        r
    );
    let fl = c::con_hora(
        &con_hora(d(10, 24), 9, 0, None),
        None,
        &d(10, 26),
        &hm(14, 15),
        &z,
    );
    assert_eq!(valor((con_hora(d(10, 26), 14, 15, None), None)), fl);
}

#[test]
fn repartir_filas_entre_el_calendario_y_sin_fecha() {
    let mut b = Muestras::registro_de_planos(None);
    let creado = Propiedad::nueva(
        IdProp::new("cre001"),
        "Creado",
        TipoProp::Creado,
        ConfigProp::Ninguna,
        Orden::new("zz"),
    );
    b.propiedades.push(creado.clone());
    let fecha = b.propiedad(&Muestras::entrega()).unwrap().clone();
    let ms = 1_792_886_400_000i64;
    let fila = |id: &str, v: Option<Valor>| {
        let meta = MetaFila::simple(ms, ms, None, None, &b.chat);
        let mut valores = BTreeMap::new();
        if let Some(v) = v {
            valores.insert(fecha.id.clone(), v);
        }
        Fila::nueva(IdFila::new(id), b.id.clone(), valores, Vec::new(), meta)
    };
    let fs = vec![
        fila("1", Some(valor(todo(d(10, 25), None)))),
        fila("2", None),
        fila("3", Some(valor(todo(d(10, 20), Some(d(10, 26)))))),
    ];
    let filas = InstantaneaFilas::de(b.id.clone(), fs, 1);
    let r = c::filas(&[f("3"), f("2"), f("1")], &filas, &b, &fecha.id, &madrid());
    assert_eq!(
        vec!["3", "1"],
        r.tramos
            .iter()
            .map(|t| t.fila.0.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(vec![f("2")], r.sin_fecha);
    assert_eq!(
        vec!["3", "1"],
        r.del_dia(&d(10, 25))
            .iter()
            .map(|t| t.fila.0.as_str())
            .collect::<Vec<_>>()
    );
    let cr = c::filas(&[f("1"), f("2"), f("3")], &filas, &b, &creado.id, &madrid());
    assert!(cr.sin_fecha.is_empty());
    assert_eq!(d(10, 25), cr.tramos[0].desde);
    assert_eq!(Some(hm(2, 0)), cr.tramos[0].hora_desde);
    assert!(!c::se_puede_mover(Some(&creado)) && c::se_puede_mover(Some(&fecha)));
    let esperado = match &fecha.config {
        ConfigProp::Fecha { rango: true, .. } => valor(todo(d(10, 25), Some(d(10, 25)))),
        _ => valor(todo(d(10, 25), None)),
    };
    assert_eq!(Some(esperado), c::valor_para_dia(&fecha, &d(10, 25)));
}

#[test]
fn el_dia_bajo_el_raton_al_soltar() {
    let semanas = c::semanas_del_mes(2026, 10, 1);
    assert_eq!(
        Some(d(9, 28)),
        c::dia_en_punto(1.0, 1.0, 50.0, 60.0, &semanas)
    );
    assert_eq!(
        Some(d(10, 25)),
        c::dia_en_punto(310.0, 185.0, 50.0, 60.0, &semanas)
    );
    assert_eq!(None, c::dia_en_punto(-1.0, 10.0, 50.0, 60.0, &semanas));
    assert_eq!(None, c::dia_en_punto(10.0, 301.0, 50.0, 60.0, &semanas));
    assert_eq!(9 * 60 + 15, c::minuto_en_altura(9.3 * 48.0, 48.0, 15));
}
