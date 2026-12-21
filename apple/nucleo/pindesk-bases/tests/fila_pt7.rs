//! PT7, la fila como documento: `CuerpoDeBloquesTest`,
//! `ArrastreDeBloquesTest` y `NucleoDelEditorTest` de Android.

use std::collections::BTreeSet;

use pindesk_bases::aplicador::Resultado;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::interfaz::cuerpo::{self, Cabecera, Hueco};
use pindesk_bases::interfaz::nucleo::{EstadoActual, NucleoDelEditor, PuertaDelEditor};
use pindesk_bases::modelo::*;
use pindesk_bases::orden;
use pindesk_bases::repositorio::{Azar, Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{Aplicado, CambioBloque, Operacion};

fn t(id: &str, o: &str, s: i32, estilo: EstiloTexto) -> Bloque {
    Bloque {
        id: IdBloque::new(id),
        orden: Orden::new(o),
        sangria: s,
        clase: ClaseBloque::Texto {
            estilo,
            md: id.to_string(),
            hecha: None,
        },
        resto: None,
    }
}

fn p(id: &str, o: &str) -> Bloque {
    t(id, o, 0, EstiloTexto::Parrafo)
}

/// a, b (plegable con hijos b1 y b2), c
fn cuerpo_de_prueba() -> Vec<Bloque> {
    vec![
        p("a", "V"),
        t("b", "k", 0, EstiloTexto::Desplegable),
        t("b1", "m", 1, EstiloTexto::Parrafo),
        t("b2", "o", 1, EstiloTexto::Parrafo),
        p("c", "s"),
    ]
}

fn ids(l: &[Bloque]) -> Vec<String> {
    l.iter().map(|b| b.id.0.clone()).collect()
}

fn tras(c: &[CambioBloque]) -> Vec<String> {
    ids(&cuerpo::aplicar(&cuerpo_de_prueba(), c))
}

fn id(s: &str) -> IdBloque {
    IdBloque::new(s)
}

fn md(b: &Bloque) -> &str {
    match &b.clase {
        ClaseBloque::Texto { md, .. } => md,
        _ => "",
    }
}

#[test]
fn un_bloque_nuevo_cae_justo_detras_del_elegido_y_de_sus_hijos() {
    let c = cuerpo_de_prueba();
    let mut r = Azar::new(1);
    let n1 = cuerpo::nuevo_texto(&c, Some(&id("a")), EstiloTexto::Lista, &mut r, "", false);
    assert_eq!(
        vec!["a", &n1.id.0, "b", "b1", "b2", "c"],
        tras(&[CambioBloque::Poner(n1.clone())])
    );
    let n2 = cuerpo::nuevo_texto(&c, Some(&id("b")), EstiloTexto::Parrafo, &mut r, "", false);
    assert_eq!(
        vec!["a", "b", "b1", "b2", &n2.id.0, "c"],
        tras(&[CambioBloque::Poner(n2.clone())])
    );
    let n3 = cuerpo::nuevo_texto(&c, None, EstiloTexto::Parrafo, &mut r, "", false);
    assert_eq!(n3.id.0, tras(&[CambioBloque::Poner(n3.clone())])[0]);
    let casilla = cuerpo::nuevo_texto(&c, Some(&id("c")), EstiloTexto::Casilla, &mut r, "", false);
    assert!(matches!(
        casilla.clase,
        ClaseBloque::Texto {
            hecha: Some(false),
            ..
        }
    ));
    assert_eq!(8, casilla.id.0.len());
}

#[test]
fn subir_y_bajar_mueve_el_bloque_con_sus_hijos_y_salta_al_vecino_entero() {
    let c = cuerpo_de_prueba();
    assert_eq!(
        vec!["b", "b1", "b2", "a", "c"],
        tras(&cuerpo::mover(&c, &id("b"), true))
    );
    assert_eq!(
        vec!["a", "c", "b", "b1", "b2"],
        tras(&cuerpo::mover(&c, &id("b"), false))
    );
    assert_eq!(
        vec!["a", "c", "b", "b1", "b2"],
        tras(&cuerpo::mover(&c, &id("c"), true))
    );
    assert_eq!(
        vec!["b", "b1", "b2", "a", "c"],
        tras(&cuerpo::mover(&c, &id("a"), false))
    );
    assert_eq!(
        vec!["a", "b", "b2", "b1", "c"],
        tras(&cuerpo::mover(&c, &id("b2"), true))
    );
    assert!(cuerpo::mover(&c, &id("a"), true).is_empty());
    assert!(cuerpo::mover(&c, &id("c"), false).is_empty());
}

#[test]
fn mover_solo_cambia_el_orden_de_los_bloques_movidos() {
    let c = cuerpo_de_prueba();
    let cambios = cuerpo::mover(&c, &id("b"), true);
    let movidos: BTreeSet<String> = cambios
        .iter()
        .map(|x| match x {
            CambioBloque::Poner(b) => {
                let o = c.iter().find(|y| y.id == b.id).unwrap();
                assert_eq!(md(o), md(b));
                b.id.0.clone()
            }
            CambioBloque::Quitar(_) => panic!(),
        })
        .collect();
    assert_eq!(
        BTreeSet::from(["b".into(), "b1".into(), "b2".into()]),
        movidos
    );
}

#[test]
fn arrastrar_deja_el_bloque_delante_del_elegido() {
    let c = cuerpo_de_prueba();
    assert_eq!(
        vec!["b", "b1", "b2", "a", "c"],
        tras(&cuerpo::mover_antes_de(&c, &id("a"), Some(&id("c"))))
    );
    assert_eq!(
        vec!["c", "a", "b", "b1", "b2"],
        tras(&cuerpo::mover_antes_de(&c, &id("c"), Some(&id("a"))))
    );
    assert_eq!(
        vec!["b", "b1", "b2", "c", "a"],
        tras(&cuerpo::mover_antes_de(&c, &id("a"), None))
    );
    assert!(cuerpo::mover_antes_de(&c, &id("b"), Some(&id("b1"))).is_empty());
}

#[test]
fn sangrar_no_deja_colgar_un_bloque_de_la_nada_y_arrastra_a_los_hijos() {
    let c = cuerpo_de_prueba();
    assert!(cuerpo::sangrar(&c, &id("a"), 1).is_empty());
    let s: Vec<i32> = cuerpo::sangrar(&c, &id("b"), 1)
        .iter()
        .map(|x| match x {
            CambioBloque::Poner(b) => b.sangria,
            CambioBloque::Quitar(_) => panic!(),
        })
        .collect();
    assert_eq!(vec![1, 2, 2], s);
    assert!(cuerpo::sangrar(&c, &id("c"), -1).is_empty());
    match cuerpo::sangrar(&c, &id("b1"), -1).as_slice() {
        [CambioBloque::Poner(b)] => assert_eq!(0, b.sangria),
        x => panic!("{x:?}"),
    }
}

#[test]
fn un_plegable_cerrado_esconde_a_sus_hijos_y_borrarlo_los_borra() {
    let c = cuerpo_de_prueba();
    assert_eq!(
        vec!["a", "b", "c"],
        ids(&cuerpo::a_la_vista(&c, &BTreeSet::from([id("b")])))
    );
    assert_eq!(ids(&c), ids(&cuerpo::a_la_vista(&c, &BTreeSet::new())));
    assert_eq!(vec!["a", "c"], tras(&cuerpo::quitar(&c, &id("b"))));
    let lista = vec![
        t("x", "V", 0, EstiloTexto::Lista),
        t("y", "k", 1, EstiloTexto::Lista),
    ];
    let r = cuerpo::aplicar(&lista, &cuerpo::quitar(&lista, &id("x")));
    assert_eq!(
        vec![("y".to_string(), 0)],
        r.iter()
            .map(|b| (b.id.0.clone(), b.sangria))
            .collect::<Vec<_>>()
    );
}

#[test]
fn los_numeros_de_una_lista_numerada_siguen_el_nivel() {
    let n = EstiloTexto::Numerada;
    let l = vec![
        t("1", "1", 0, n),
        t("2", "2", 0, n),
        t("2a", "3", 1, n),
        t("2b", "4", 1, n),
        t("3", "5", 0, n),
        p("p", "6"),
        t("1b", "7", 0, n),
    ];
    let r: Vec<usize> = (0..l.len())
        .filter(|i| *i != 5)
        .map(|i| cuerpo::numero_de_lista(&l, i))
        .collect();
    assert_eq!(vec![1, 2, 1, 2, 3, 1], r);
}

#[test]
fn cambiar_de_estilo_conserva_el_texto_y_pone_o_quita_la_casilla_y_el_destacado() {
    let b = cuerpo::con_texto(&p("a", "V"), "Hola");
    let c = cuerpo::con_estilo(&b, EstiloTexto::Casilla, false);
    assert_eq!("Hola", md(&c));
    assert!(matches!(
        c.clase,
        ClaseBloque::Texto {
            hecha: Some(false),
            ..
        }
    ));
    let pa = cuerpo::con_estilo(&cuerpo::con_hecha(&c, true), EstiloTexto::Parrafo, false);
    assert!(matches!(pa.clase, ClaseBloque::Texto { hecha: None, .. }));
    let aviso = cuerpo::con_estilo(&b, EstiloTexto::Cita, true);
    assert_eq!(Some("💡".to_string()), cuerpo::aviso_de(&aviso));
    assert_eq!(
        None,
        cuerpo::aviso_de(&cuerpo::con_estilo(&aviso, EstiloTexto::Cita, false))
    );
}

#[test]
fn duplicar_copia_el_bloque_y_sus_hijos_con_ids_nuevos_justo_debajo() {
    let c = cuerpo_de_prueba();
    let cambios = cuerpo::duplicar(&c, &id("b"), &mut Azar::new(3));
    let r = cuerpo::aplicar(&c, &cambios);
    assert_eq!(8, r.len());
    assert_eq!(vec!["a", "b", "b1", "b2"], ids(&r)[..4].to_vec());
    assert_eq!(
        vec!["b", "b1", "b2"],
        r[4..7].iter().map(md).collect::<Vec<_>>()
    );
    assert_eq!("c", ids(&r).last().unwrap());
}

#[test]
fn si_las_claves_se_alargan_demasiado_se_renumera_el_cuerpo_entero() {
    let largo = format!("{}1", "V".repeat(31));
    let l = vec![p("x", &"V".repeat(31)), p("y", &largo), p("z", "W")];
    let c = cuerpo::reordenar(&l, &l[2..3], Some(&l[0].orden), Some(&l[1].orden));
    let r = cuerpo::aplicar(&l, &c);
    assert_eq!(vec!["x", "z", "y"], ids(&r));
    assert!(r.iter().all(|b| !orden::necesita_renumerar(&b.orden)));
}

#[test]
fn quinientas_inserciones_al_final_y_moverlas_mantienen_el_orden_y_claves_cortas() {
    let mut l: Vec<Bloque> = Vec::new();
    let mut r = Azar::new(9);
    for _ in 0..500 {
        let tras = l.last().map(|b| b.id.clone());
        let n = cuerpo::nuevo_texto(&l, tras.as_ref(), EstiloTexto::Parrafo, &mut r, "", false);
        l = cuerpo::aplicar(&l, &[CambioBloque::Poner(n)]);
    }
    assert_eq!(500, l.len());
    assert!(l.iter().all(|b| b.orden.0.len() <= 10));
    for _ in 0..200 {
        let i = r.siguiente(l.len());
        let arriba = r.siguiente(2) == 0;
        let id = l[i].id.clone();
        l = cuerpo::aplicar(&l, &cuerpo::mover(&l, &id, arriba));
    }
    assert_eq!(
        500,
        l.iter()
            .map(|b| b.id.clone())
            .collect::<BTreeSet<_>>()
            .len()
    );
    let mut ordenadas: Vec<Orden> = l.iter().map(|b| b.orden.clone()).collect();
    ordenadas.sort();
    assert_eq!(
        ordenadas,
        l.iter().map(|b| b.orden.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn el_icono_y_la_portada_van_en_un_registro_que_no_sale_en_el_cuerpo() {
    let c = cuerpo_de_prueba();
    let cab = Cabecera {
        icono: Some("📐".into()),
        portada: Some("MsgPortada".into()),
    };
    let mut todo = c.clone();
    todo.push(cab.como_bloque());
    let todo = cuerpo::ordenado(todo);
    assert_eq!(cab, Cabecera::de(&todo));
    assert_eq!(ids(&c), ids(&cuerpo::visibles(&todo)));
    assert!(matches!(
        Cabecera::cambio(&todo, &Cabecera::default()),
        Some(CambioBloque::Quitar(_))
    ));
    assert!(Cabecera::cambio(&c, &Cabecera::default()).is_none());
}

// ─────────────────────────────── ArrastreDeBloquesTest ───────────────────────────────

fn orden_arrastre() -> Vec<Bloque> {
    vec![
        p("a", "1"),
        t("b", "2", 0, EstiloTexto::Desplegable),
        t("b1", "3", 1, EstiloTexto::Parrafo),
        p("c", "4"),
        p("d", "5"),
    ]
}

fn huecos() -> Vec<Hueco> {
    orden_arrastre()
        .iter()
        .enumerate()
        .map(|(i, b)| Hueco {
            id: b.id.clone(),
            arriba: i as f32 * 100.0,
            abajo: i as f32 * 100.0 + 100.0,
        })
        .collect()
}

fn mover_a(i: &str, centro: f32) -> Vec<String> {
    let o = orden_arrastre();
    match cuerpo::soltar_bloque(&o, &huecos(), &id(i), centro) {
        None => ids(&o),
        Some(antes) => ids(&cuerpo::aplicar(
            &o,
            &cuerpo::mover_antes_de(&o, &id(i), antes.as_ref()),
        )),
    }
}

#[test]
fn arrastrar_abajo_y_arriba_deja_el_bloque_en_el_hueco_y_lleva_a_sus_hijos() {
    assert_eq!(vec!["b", "b1", "c", "a", "d"], mover_a("a", 360.0));
    assert_eq!(vec!["b", "b1", "c", "d", "a"], mover_a("a", 520.0));
    assert_eq!(vec!["d", "a", "b", "b1", "c"], mover_a("d", 10.0));
    assert_eq!(vec!["a", "c", "b", "b1", "d"], mover_a("b", 360.0));
}

#[test]
fn soltar_en_su_sitio_o_sobre_sus_hijos_no_mueve_nada() {
    let o = orden_arrastre();
    assert_eq!(None, cuerpo::soltar_bloque(&o, &huecos(), &id("c"), 340.0));
    assert_eq!(None, cuerpo::soltar_bloque(&o, &huecos(), &id("b"), 160.0));
    assert_eq!(None, cuerpo::soltar_bloque(&o, &huecos(), &id("a"), 40.0));
}

#[test]
fn si_el_destino_queda_fuera_de_pantalla_cae_delante_del_siguiente_que_no_se_ve() {
    let o = orden_arrastre();
    let h: Vec<Hueco> = huecos().into_iter().take(3).collect();
    assert_eq!(
        Some(Some(id("c"))),
        cuerpo::soltar_bloque(&o, &h, &id("a"), 900.0)
    );
}

// ─────────────────────────────── NucleoDelEditorTest ───────────────────────────────

struct Montaje {
    repo: RepositorioDeBasesFalso,
    base: IdBase,
    fila: IdFila,
}

impl PuertaDelEditor for Montaje {
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        self.repo.aplicar(op)
    }
    fn leer(&self) -> Option<EstadoActual> {
        self.repo
            .filas(&self.base)
            .fila(&self.fila)
            .map(|f| EstadoActual {
                cuerpo: f.cuerpo.clone(),
                valores: f.valores.clone(),
            })
    }
}

impl Montaje {
    fn cuerpo(&self) -> Vec<Bloque> {
        self.repo
            .filas(&self.base)
            .fila(&self.fila)
            .unwrap()
            .cuerpo
            .clone()
    }
    fn md(&self, i: &str) -> String {
        md(self.cuerpo().iter().find(|b| b.id.0 == i).unwrap()).to_string()
    }
    fn poner(&self, b: Bloque) -> Operacion {
        Operacion::EditarBloques {
            base: self.base.clone(),
            fila: self.fila.clone(),
            cambios: vec![CambioBloque::Poner(b)],
        }
    }
    fn valor(&self, p: &IdProp) -> Option<Valor> {
        self.repo
            .filas(&self.base)
            .fila(&self.fila)
            .unwrap()
            .valores
            .get(p)
            .cloned()
    }
    fn poner_valor(&self, p: IdProp, v: Valor) -> Operacion {
        Operacion::PonerValor {
            base: self.base.clone(),
            fila: self.fila.clone(),
            prop: p,
            v: Some(v),
        }
    }
}

fn texto(i: &str, m: &str, o: &str) -> Bloque {
    cuerpo::con_texto(&p(i, o), m)
}

fn montar() -> (Montaje, NucleoDelEditor) {
    let (repo, base) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_000), 7);
    let fila = repo.filas(&base).ids()[0].clone();
    let mut m = Montaje { repo, base, fila };
    let mut n = NucleoDelEditor::default();
    let op = m.poner(texto("bloque01", "", "V"));
    n.hacer(&mut m, op, None, 1_000).unwrap();
    (m, n)
}

#[test]
fn deshacer_y_rehacer_un_bloque_nuevo() {
    let (mut m, mut n) = montar();
    let antes = m.cuerpo().len();
    assert!(n.deshacer(&mut m, 2_000).hecho);
    assert_eq!(antes - 1, m.cuerpo().len());
    assert!(n.rehacer(&mut m, 3_000).hecho);
    assert!(m.cuerpo().iter().any(|b| b.id.0 == "bloque01"));
}

#[test]
fn lo_escrito_seguido_en_un_bloque_es_un_solo_paso_y_una_pausa_larga_abre_otro() {
    let (mut m, mut n) = montar();
    let mut ahora = 1_000;
    for s in ["H", "Ho", "Hol", "Hola"] {
        ahora += 400;
        let op = m.poner(texto("bloque01", s, "V"));
        n.hacer(&mut m, op, Some(id("bloque01")), ahora).unwrap();
        assert_eq!(s, m.md("bloque01"));
    }
    ahora += 5_000;
    let op = m.poner(texto("bloque01", "Hola mundo", "V"));
    n.hacer(&mut m, op, Some(id("bloque01")), ahora).unwrap();
    assert_eq!(3, n.cuantos());
    n.deshacer(&mut m, ahora);
    assert_eq!("Hola", m.md("bloque01"));
    n.deshacer(&mut m, ahora);
    assert_eq!("", m.md("bloque01"));
    n.rehacer(&mut m, ahora);
    n.rehacer(&mut m, ahora);
    assert_eq!("Hola mundo", m.md("bloque01"));
}

#[test]
fn cortar_separa_lo_escrito_aunque_sea_seguido() {
    let (mut m, mut n) = montar();
    let op = m.poner(texto("bloque01", "A", "V"));
    n.hacer(&mut m, op, Some(id("bloque01")), 1_000).unwrap();
    n.cortar();
    let op = m.poner(texto("bloque01", "AB", "V"));
    n.hacer(&mut m, op, Some(id("bloque01")), 1_010).unwrap();
    n.deshacer(&mut m, 1_020);
    assert_eq!("A", m.md("bloque01"));
}

#[test]
fn un_valor_de_propiedad_entra_en_la_misma_pila() {
    let (mut m, mut n) = montar();
    let antes_titulo = m.valor(&Muestras::titulo());
    let antes_estado = m.valor(&Muestras::estado());
    let op = m.poner_valor(Muestras::estado(), Valor::Opcion(IdOpcion::new("anu")));
    n.hacer(&mut m, op, None, 2_000).unwrap();
    let op = m.poner_valor(Muestras::titulo(), Valor::texto("  Nuevo título  "));
    n.hacer(&mut m, op, None, 3_000).unwrap();
    assert_eq!(
        Some(Valor::texto("Nuevo título")),
        m.valor(&Muestras::titulo())
    );
    let r1 = n.deshacer(&mut m, 4_000);
    assert!(r1.hecho && !r1.parcial);
    assert_eq!(antes_titulo, m.valor(&Muestras::titulo()));
    let r = n.deshacer(&mut m, 5_000);
    assert!(r.hecho && !r.parcial);
    assert_eq!(antes_estado, m.valor(&Muestras::estado()));
}

#[test]
fn deshacer_no_pisa_lo_que_otro_aparato_cambio_despues_y_avisa() {
    let (mut m, mut n) = montar();
    let op = Operacion::EditarBloques {
        base: m.base.clone(),
        fila: m.fila.clone(),
        cambios: vec![
            CambioBloque::Poner(texto("bloque01", "mío", "V")),
            CambioBloque::Poner(texto("bloque02", "también mío", "k")),
        ],
    };
    n.hacer(&mut m, op, None, 2_000).unwrap();
    let otro = m.poner(texto("bloque02", "de otro aparato", "k"));
    m.repo.aplicar(&otro).unwrap();
    let r = n.deshacer(&mut m, 3_000);
    assert!(r.hecho && r.parcial);
    assert_eq!("", m.md("bloque01"));
    assert_eq!("de otro aparato", m.md("bloque02"));
}

#[test]
fn deshacer_un_valor_que_otro_cambio_no_hace_nada_y_avisa() {
    let (mut m, mut n) = montar();
    let siete = Valor::Numero(Decimal::de_entero(7));
    let nueve = Valor::Numero(Decimal::de_entero(9));
    let op = m.poner_valor(Muestras::hojas(), siete);
    n.hacer(&mut m, op, None, 2_000).unwrap();
    let otro = m.poner_valor(Muestras::hojas(), nueve.clone());
    m.repo.aplicar(&otro).unwrap();
    let r = n.deshacer(&mut m, 3_000);
    assert!(!r.hecho && r.parcial);
    assert_eq!(Some(nueve), m.valor(&Muestras::hojas()));
}

#[test]
fn una_accion_nueva_tira_lo_rehecho_y_la_pila_guarda_cien_pasos() {
    let (mut m, mut n) = montar();
    n.deshacer(&mut m, 2_000);
    assert!(n.puede_rehacer());
    let op = m.poner(texto("bloque09", "x", "V"));
    n.hacer(&mut m, op, None, 3_000).unwrap();
    assert!(!n.puede_rehacer());
    let mut ahora = 3_000;
    for i in 0..120 {
        ahora += 10_000;
        let op = m.poner(texto("bloque09", &format!("x{i}"), "V"));
        n.hacer(&mut m, op, None, ahora).unwrap();
    }
    assert_eq!(100, n.cuantos());
}
