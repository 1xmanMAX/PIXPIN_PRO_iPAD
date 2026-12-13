//! `OrdenFraccionarioTest.kt` e `IdsAutomaticosTest.kt` (Android 8c8e9fea),
//! con los mismos casos.

use pindesk_bases::ids;
use pindesk_bases::modelo::*;
use pindesk_bases::orden;
use pindesk_bases::repositorio::Azar;
use pindesk_bases::servicios::Operacion;

fn o(s: &str) -> Orden {
    Orden::new(s)
}

// ───────── Orden fraccionario (§4.4) ─────────

#[test]
fn diez_mil_inserciones_aleatorias_mantienen_el_orden_con_largo_medio_de_seis_o_menos() {
    let mut r = Azar::new(2026);
    let mut l: Vec<Orden> = Vec::new();
    for _ in 0..10_000 {
        let i = r.siguiente(l.len() + 1);
        let a = if i > 0 { l.get(i - 1) } else { None };
        let n = orden::entre(a, l.get(i));
        l.insert(i, n);
    }
    for i in 1..l.len() {
        assert!(l[i - 1] < l[i], "{:?} < {:?}", l[i - 1], l[i]);
    }
    assert!(l.iter().all(|x| orden::es_valida(x.as_str())));
    let media = l.iter().map(|x| x.as_str().len()).sum::<usize>() as f64 / l.len() as f64;
    assert!(media <= 6.0, "largo medio {media}");
}

#[test]
fn insertar_siempre_al_final_o_al_principio_crece_despacio() {
    let mut a: Option<Orden> = None;
    let mut fin = Vec::new();
    for _ in 0..1_000 {
        let n = orden::despues(a.as_ref());
        fin.push(n.clone());
        a = Some(n);
    }
    assert!(fin.windows(2).all(|w| w[0] < w[1]));
    assert!(fin.last().unwrap().as_str().len() <= 20);
    let mut b: Option<Orden> = None;
    for _ in 0..1_000 {
        let n = orden::antes(b.as_ref());
        if let Some(b) = &b {
            assert!(&n < b);
        }
        b = Some(n);
    }
}

#[test]
fn entre_claves_contiguas_se_alarga_un_caracter() {
    assert_eq!(o("V"), orden::entre(None, None));
    let m = orden::entre(Some(&o("a")), Some(&o("b")));
    assert!(o("a") < m && m < o("b"));
    assert_eq!(2, m.as_str().len());
    let n = orden::entre(Some(&o("a")), Some(&o("a1")));
    assert!(o("a") < n && n < o("a1"));
    let k = orden::entre(Some(&o("az")), Some(&o("b")));
    assert!(o("az") < k && k < o("b"));
}

#[test]
fn sin_hueco_no_hay_clave() {
    assert_eq!(None, orden::entre_o_nula(Some(&o("b")), Some(&o("b"))));
    assert_eq!(None, orden::entre_o_nula(Some(&o("c")), Some(&o("b"))));
    assert_eq!(None, orden::entre_o_nula(None, Some(&o("0"))));
    assert_eq!(None, orden::entre_o_nula(Some(&o("¿")), None));
}

#[test]
fn varias_claves_repartidas_y_renumerar() {
    let v = orden::varias(Some(&o("1")), Some(&o("2")), 100);
    assert_eq!(100, v.len());
    assert!(v.windows(2).all(|w| w[0] < w[1]));
    assert!(o("1") < v[0] && v[99] < o("2"));
    let r = orden::renumerar(500);
    assert!(r.windows(2).all(|w| w[0] < w[1]));
    assert!(r.iter().all(|x| x.as_str().len() <= 3));
    assert!(orden::necesita_renumerar(&o(&"V".repeat(33))));
}

#[test]
fn el_mismo_orden_se_desempata_por_id() {
    let a = Opcion::nueva("b", "B", Color::Azul, "V", None);
    let b = Opcion::nueva("a", "A", Color::Azul, "V", None);
    let cfg = Opciones::de(vec![a, b]);
    let ids: Vec<&str> = cfg.vivas().iter().map(|x| x.id.as_str()).collect();
    assert_eq!(vec!["a", "b"], ids);
}

// ───────── ID automatico (decision 4) ─────────

fn p() -> IdProp {
    IdProp::new("idp001")
}
fn base() -> IdBase {
    IdBase::new("B1")
}

fn fila(id: &str, n: Option<i64>, ms: i64, aparato: &str) -> Fila {
    let valores = n
        .map(|n| [(p(), Valor::Ident(n))].into())
        .unwrap_or_default();
    let quien = format!("ap:{aparato}");
    let mut meta = MetaFila::simple(ms, ms, Some(&quien), Some(&quien), "chat");
    meta.aparato_creador = aparato.into();
    Fila::nueva(IdFila::new(id), base(), valores, Vec::new(), meta)
}

fn par(id: &str, n: i64) -> (IdFila, i64) {
    (IdFila::new(id), n)
}

#[test]
fn siguiente_es_el_maximo_mas_uno() {
    assert_eq!(1, ids::siguiente([], &p()));
    let f = [
        fila("a", Some(3), 1, "A"),
        fila("b", Some(14), 2, "A"),
        fila("c", None, 3, "A"),
    ];
    assert_eq!(15, ids::siguiente(&f, &p()));
}

#[test]
fn ante_un_choque_la_mas_antigua_conserva_el_numero_y_las_nuevas_van_detras_por_antiguedad() {
    let filas = [
        fila("x1", Some(14), 1_000, "A"),
        fila("a15", Some(15), 2_000, "A"),
        fila("b15", Some(15), 1_999, "B"),
        fila("b15bis", Some(15), 5_000, "B"),
        fila("a16", Some(16), 3_000, "A"),
        fila("b16", Some(16), 3_000, "B"),
    ];
    let d = ids::duplicados(&filas, &p());
    assert_eq!(vec![15, 16], d.keys().copied().collect::<Vec<_>>());
    assert_eq!(
        vec!["b15", "a15", "b15bis"],
        d[&15].iter().map(|f| f.id.as_str()).collect::<Vec<_>>()
    );
    let r = ids::renumerar(&filas, &p());
    assert_eq!(vec![par("a15", 17), par("b16", 18), par("b15bis", 19)], r);
}

#[test]
fn la_misma_marca_y_el_mismo_aparato_desempatan_por_id() {
    let filas = [fila("zz", Some(1), 10, "A"), fila("aa", Some(1), 10, "A")];
    assert_eq!(vec![par("zz", 2)], ids::renumerar(&filas, &p()));
}

#[test]
fn sin_duplicados_no_hay_operacion_y_renumerar_todo_va_de_uno_a_n_por_antiguedad() {
    let filas = [
        fila("c", Some(7), 30, "A"),
        fila("a", Some(3), 10, "A"),
        fila("b", Some(9), 20, "B"),
    ];
    assert!(ids::operacion_renumerar(&base(), &filas, &p(), "renumerar").is_none());
    assert_eq!(
        vec![par("a", 1), par("b", 2), par("c", 3)],
        ids::renumerar_todo(&filas, &p())
    );
}

#[test]
fn la_operacion_de_renumerar_es_un_lote_de_poner_valor() {
    let filas = [fila("a", Some(1), 10, "A"), fila("b", Some(1), 20, "B")];
    let Some(Operacion::Lote { ops, .. }) =
        ids::operacion_renumerar(&base(), &filas, &p(), "renumerar")
    else {
        panic!("sin lote");
    };
    let esperado = Operacion::PonerValor {
        base: base(),
        fila: IdFila::new("b"),
        prop: p(),
        v: Some(Valor::Ident(2)),
    };
    assert_eq!(vec![esperado], ops);
}

#[test]
fn orden_por_antiguedad_estable_y_texto_con_relleno() {
    let mut filas = [
        fila("b", Some(1), 20, "A"),
        fila("a", Some(1), 20, "A"),
        fila("c", Some(1), 5, "Z"),
    ];
    filas.sort_by(Fila::por_antiguedad);
    assert_eq!(
        vec!["c", "a", "b"],
        filas.iter().map(|f| f.id.as_str()).collect::<Vec<_>>()
    );
    let m = |ms, a: &str| MarcaDeCreacion {
        ms,
        aparato: a.into(),
    };
    assert!(m(5, "B") > m(5, "A"));
    assert_eq!("P-014", ids::texto(14, &ConfigProp::id("P-", 3)));
    assert_eq!("1234", ids::texto(1234, &ConfigProp::id("", 3)));
}
