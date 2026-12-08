//! Las de `NivelesDelPdfTest` de Android (`2becaa6d`), con lo del PC: el 0
//! planea en cada fotograma y las pausas del raton no cuentan.

use super::*;
use crate::teselas::{self, Caja};

fn clave(nivel: i32, x: i64) -> Clave {
    Clave {
        hoja: 0,
        nivel,
        x,
        y: 0,
        ancho: 1000,
    }
}

fn n0() -> NivelesDelPdf {
    NivelesDelPdf::de(0)
}

fn ultimo() -> NivelesDelPdf {
    NivelesDelPdf::de(MAXIMO)
}

// ------------------------------------------------------------------ la escala

#[test]
fn el_cero_es_el_lector_de_siempre() {
    assert_eq!(margen(&n0(), 0.5), 0.5);
    assert_eq!(margen(&n0(), 0.25), 0.25);
    assert!(arriba(&n0(), true));
    assert!(!arriba(&n0(), false));
    assert_eq!(presupuesto(&n0(), 120), 120);
    assert_eq!(
        n0().planear_cada_ms,
        0,
        "en el PC el 0 planea en cada fotograma"
    );
    assert_eq!(n0().espera_al_parar, 0);
    for nivel in 1..teselas::NIVEL_MAXIMO {
        assert_eq!(nivel_de_teselas(nivel, &n0(), true), nivel);
        assert_eq!(nivel_de_teselas(nivel, &n0(), false), nivel);
    }
    let t = vec![
        (clave(2, 0), 1),
        (clave(3, 0), 2),
        (clave(4, 0), 3),
        (clave(4, 1), 4),
    ];
    assert_eq!(a_dibujar(t.clone(), &n0(), true), t);
    assert!(filtrar(&n0(), true));
    assert!(!n0().modo_imagen);
    // El plan del 0 es el plan de siempre.
    let visto = Caja {
        l: 300.0,
        t: 300.0,
        r: 700.0,
        b: 900.0,
    };
    let hojas = [(0, 4, visto, 1000.0, 1414.0)];
    assert_eq!(
        teselas::plan_de_hojas_con(
            &hojas,
            presupuesto(&n0(), 200),
            margen(&n0(), teselas::MARGEN),
            arriba(&n0(), true)
        ),
        teselas::plan_de_hojas(&hojas, 200)
    );
    // Un PDF ligero sin nada aprendido empieza en el 0.
    let ligero = HuellaDelPdf {
        bytes: 80_000,
        paginas: 3,
        ancho_pt: 595.0,
        alto_pt: 842.0,
        ordenes: 400,
    };
    assert_eq!(
        LoAprendidoDelPdf::partida(
            &ligero,
            &LoAprendidoDelPdf::default(),
            &AprendizDeNiveles::nuevo(MAXIMO)
        ),
        (0, None, Origen::NadaAprendido)
    );
    assert_eq!(RitmoDelPdf::default().puesto(), 0);
}

#[test]
fn cada_nivel_cuesta_lo_mismo_o_menos_que_el_anterior() {
    assert!((9..=11).contains(&MAXIMO), "unos diez niveles");
    for n in 1..=MAXIMO {
        let (a, b) = (NivelesDelPdf::de(n - 1), NivelesDelPdf::de(n));
        assert!(b.margen <= a.margen, "anillo {n}");
        assert!(!b.arriba || a.arriba, "arriba {n}");
        assert!(b.presupuesto <= a.presupuesto, "presupuesto {n}");
        assert!(b.planear_cada_ms >= a.planear_cada_ms, "cadencia {n}");
        assert!(b.capas_al_moverse <= a.capas_al_moverse, "capas {n}");
        assert!(!b.filtrar_al_moverse || a.filtrar_al_moverse, "filtro {n}");
        assert_eq!(b.modo_imagen, n == MAXIMO, "modo imagen solo el ultimo");
        assert!(!NivelesDelPdf::que_hace(n).trim().is_empty());
    }
}

#[test]
fn menos_anillo_y_sin_arriba_piden_menos() {
    let visto = Caja {
        l: 300.0,
        t: 300.0,
        r: 700.0,
        b: 900.0,
    };
    let todo = teselas::plan_con(0, 4, visto, 1000.0, 1414.0, 1000, 0.5, true);
    let sin = teselas::plan_con(0, 4, visto, 1000.0, 1414.0, 1000, 0.0, false);
    let visto_solo = teselas::cubren(0, 4, visto, 1000.0, 1414.0, (500.0, 600.0)).len();
    assert!(sin.len() < todo.len());
    assert!(sin.iter().all(|k| k.nivel <= 4), "sin el nivel de arriba");
    assert!(todo.iter().any(|k| k.nivel == 5));
    // Lo que se ve entra siempre entero.
    assert!(sin.len() >= visto_solo);
}

#[test]
fn el_ultimo_es_el_modo_imagen_y_no_pide_vectores_al_moverse() {
    assert!(ultimo().modo_imagen);
    for nivel in 0..=teselas::NIVEL_MAXIMO {
        assert_eq!(nivel_de_teselas(nivel, &ultimo(), true), -1);
        assert_eq!(nivel_de_teselas(nivel, &ultimo(), false), -1);
    }
    assert!(a_dibujar(vec![(clave(3, 0), 1)], &ultimo(), false).is_empty());
    for n in 8..MAXIMO {
        assert_eq!(nivel_de_teselas(4, &NivelesDelPdf::de(n), true), -1);
        assert_eq!(nivel_de_teselas(4, &NivelesDelPdf::de(n), false), 4);
    }
}

#[test]
fn las_teselas_bastas_solo_al_moverse_y_las_capas_de_encima() {
    let n6 = NivelesDelPdf::de(6);
    assert_eq!(nivel_de_teselas(4, &n6, true), 2);
    assert_eq!(nivel_de_teselas(4, &n6, false), 4);
    assert_eq!(
        nivel_de_teselas(2, &n6, true),
        -1,
        "sin teselas por debajo: la hoja base"
    );
    let t = vec![
        (clave(2, 0), 1),
        (clave(3, 0), 2),
        (clave(4, 0), 3),
        (clave(4, 1), 4),
    ];
    assert_eq!(
        a_dibujar(t.clone(), &n6, true),
        vec![(clave(4, 0), 3), (clave(4, 1), 4)]
    );
    assert_eq!(a_dibujar(t.clone(), &n6, false), t);
    assert_eq!(
        a_dibujar(t.clone(), &NivelesDelPdf::de(3), true),
        vec![(clave(3, 0), 2), (clave(4, 0), 3), (clave(4, 1), 4)]
    );
    let plan = vec![clave(2, 0), clave(2, 1), clave(1, 0)];
    assert_eq!(
        recortar_plan(plan.clone(), |_| 2, &n6, true),
        vec![clave(2, 0), clave(2, 1)]
    );
    assert_eq!(recortar_plan(plan.clone(), |_| 4, &n6, false), plan);
    assert_eq!(recortar_plan(plan.clone(), |_| 2, &n0(), true), plan);
    assert!(!filtrar(&n6, true));
    assert!(filtrar(&n6, false));
}

// ------------------------------------------------------------------ en marcha

/// Mueve `fotogramas` seguidos con un equipo que tarda `ms(nivel)` por fotograma.
fn mover(r: &mut RitmoDelPdf, fotogramas: usize, desde: i64, ms: impl Fn(usize) -> i64) -> i64 {
    let mut t = desde;
    for _ in 0..fotogramas {
        t += ms(r.puesto());
        r.fotograma(t, true);
    }
    t
}

/// Un PDF pesado al que le hace falta `necesita`: por debajo, 40 ms por
/// fotograma; desde el, 14.
fn equipo(necesita: usize) -> impl Fn(usize) -> i64 {
    move |n| if n >= necesita { 14 } else { 40 }
}

#[test]
fn con_fotogramas_lentos_sube_y_se_para_al_ir_bien() {
    for necesita in [0, 1, 3, 6, 9, MAXIMO] {
        let mut r = RitmoDelPdf::default();
        r.al_empezar();
        mover(&mut r, 2_000, 1_000, equipo(necesita));
        assert_eq!(r.puesto(), necesita, "necesita {necesita}");
        assert_eq!(
            r.control.observacion(),
            Some(necesita),
            "lo que fue bien, {necesita}"
        );
    }
}

#[test]
fn muy_lento_sube_a_saltos() {
    let mut r = RitmoDelPdf::default();
    r.al_empezar();
    let (mut k, mut t) = (0, 1_000);
    while r.puesto() < 3 && k < 40 {
        t += if r.puesto() >= 6 { 14 } else { 300 };
        r.fotograma(t, true);
        k += 1;
    }
    assert!(r.puesto() >= 3 && k <= 8, "puesto {} tras {k}", r.puesto());
}

#[test]
fn baja_solo_entre_gestos() {
    let mut r = RitmoDelPdf::nuevo(5);
    r.al_empezar();
    let mut t = 1_000;
    for _ in 0..3_000 {
        t += 8;
        r.fotograma(t, true);
        assert_eq!(r.puesto(), 5, "bajo a mitad del gesto");
    }
    assert!(r.control.nivel() < 5, "lo medido pide menos");
    r.al_parar(t);
    assert!(r.puesto() < 5, "al parar, uno menos");
    assert!(!r.en_marcha());
}

#[test]
fn sin_moverse_no_cuenta() {
    let mut r = RitmoDelPdf::default();
    r.al_empezar();
    let mut t = 1_000;
    for _ in 0..500 {
        t += 500;
        r.fotograma(t, false);
        t += 14;
        r.fotograma(t, true);
    }
    assert_eq!(r.puesto(), 0);
    assert_eq!(r.control.muy_lentos(), 0);
}

#[test]
fn las_pausas_del_raton_no_cuentan() {
    // La rueda a saltos: un fotograma de 5 ms cada 120 ms. Lo que pasa entre
    // uno y otro es el raton, no la tarjeta: ni sube ni se mide.
    let mut r = RitmoDelPdf::default();
    let mut t = 1_000;
    for _ in 0..400 {
        r.vuelta(t, true, false);
        r.pintado(t + 5);
        t += 120;
    }
    assert_eq!(r.puesto(), 0);
    assert_eq!(r.control.medidos(), 0);
    // Con la tarjeta lenta de verdad (cada fotograma empieza al acabar el
    // anterior y tarda 60 ms) si sube.
    let mut r = RitmoDelPdf::default();
    let mut t = 1_000;
    for _ in 0..60 {
        r.vuelta(t, true, false);
        t += 60;
        r.pintado(t);
        t += 1;
    }
    assert!(r.puesto() > 0, "puesto {}", r.puesto());
}

#[test]
fn vuelta_empieza_y_para_y_avisa_cuando() {
    let mut r = RitmoDelPdf::nuevo(9);
    r.vuelta(1_000, true, false);
    assert!(r.en_marcha());
    assert_eq!(r.gestos, 1);
    // Moviendose, el 9 no planea.
    assert!(!r.toca_planear(1_010));
    let parar = r.plazo(false).expect("plazo de parar");
    assert!(parar > 1_000);
    assert!(!r.vence(parar - 1, false));
    assert!(r.vence(parar, false));
    r.vuelta(parar, false, false);
    assert!(!r.en_marcha());
    // Al parar, el 9 espera 200 ms antes de pedir lo nitido.
    assert!(!r.toca_planear(parar + 100));
    let plan = r.plazo(false).expect("plazo del plan de al parar");
    assert_eq!(plan, parar + 201);
    assert!(r.toca_planear(plan));
    assert!(r.vence(plan, false));
    assert!(!r.vence(plan + 50, false), "avisa una sola vez");
    r.apuntar_plan(plan, 30);
    assert_eq!(r.plazo(false), None);
    assert_eq!((r.planes_al_parar, r.teselas_al_parar), (1, 30));
    // Con el boton pulsado una pausa es el mismo gesto.
    r.vuelta(5_000, true, true);
    r.vuelta(5_400, false, true);
    assert!(r.en_marcha());
}

#[test]
fn la_cadencia_del_nivel() {
    let mut r = RitmoDelPdf::nuevo(5);
    r.vuelta(1_000, true, false);
    assert!(r.toca_planear(1_000));
    r.apuntar_plan(1_000, 4);
    assert!(!r.toca_planear(1_150), "el 5 planea cada 200 ms");
    assert!(r.toca_planear(1_200));
    let mut r0 = RitmoDelPdf::default();
    r0.vuelta(1_000, true, false);
    r0.apuntar_plan(1_000, 4);
    assert!(r0.toca_planear(1_001), "el 0 en cada fotograma");
}

#[test]
fn el_nivel_a_mano_no_lo_cambia_lo_medido() {
    let mut r = RitmoDelPdf {
        forzado: Some(MAXIMO),
        ..RitmoDelPdf::default()
    };
    r.al_empezar();
    mover(&mut r, 500, 1_000, |_| 200);
    assert_eq!(r.puesto(), MAXIMO);
    assert_eq!(r.control.medidos(), 0);
    assert!(r.niveles().modo_imagen);
}

// ------------------------------------------------------------------ aprender y predecir

fn plano_a3() -> HuellaDelPdf {
    HuellaDelPdf {
        bytes: 9_400_000,
        paginas: 1,
        ancho_pt: 1191.0,
        alto_pt: 842.0,
        ordenes: 420_000,
    }
}

fn otro_plano_a3() -> HuellaDelPdf {
    HuellaDelPdf {
        bytes: 8_900_000,
        paginas: 1,
        ancho_pt: 1191.0,
        alto_pt: 842.0,
        ordenes: 390_000,
    }
}

fn apuntes() -> HuellaDelPdf {
    HuellaDelPdf {
        bytes: 300_000,
        paginas: 24,
        ancho_pt: 595.0,
        alto_pt: 842.0,
        ordenes: 2_500,
    }
}

fn huella(bytes: u64, paginas: usize, ancho_pt: f64, ordenes: usize) -> HuellaDelPdf {
    HuellaDelPdf {
        bytes,
        paginas,
        ancho_pt,
        alto_pt: 842.0,
        ordenes,
    }
}

#[test]
fn la_complejidad_crece_con_lo_que_pesa() {
    assert!(plano_a3().complejidad() > 10 * apuntes().complejidad());
    assert!(
        huella(1_000, 1, 1191.0, 10_000).complejidad()
            > huella(1_000, 1, 595.0, 10_000).complejidad()
    );
    assert!(
        huella(30_000_000, 10, 595.0, 10).complejidad()
            > huella(300_000, 10, 595.0, 10).complejidad()
    );
    assert_ne!(plano_a3().clave(), otro_plano_a3().clave());
    // Sin tamano de pagina: como un A4; nunca cero.
    let rara = HuellaDelPdf {
        bytes: 0,
        paginas: 0,
        ancho_pt: f64::NAN,
        alto_pt: 0.0,
        ordenes: 0,
    };
    assert_eq!(rara.complejidad(), 1);
}

#[test]
fn aprende_este_pdf_y_predice_para_uno_nuevo_parecido() {
    let equipo_pc = "procesador|grafica";
    let mut cada = LoAprendidoDelPdf::default();
    let mut parecidos = AprendizDeNiveles::nuevo(MAXIMO);
    let mut r = RitmoDelPdf::default();
    r.al_empezar();
    let t = mover(&mut r, 2_000, 1_000, equipo(6));
    r.al_parar(t);
    let visto = r.control.observacion().expect("fue bien");
    assert_eq!(visto, 6);
    cada.apuntar(&plano_a3().clave(), visto);
    parecidos.apuntar(plano_a3().complejidad(), visto);
    cada.apuntar(&apuntes().clave(), 0);
    parecidos.apuntar(apuntes().complejidad(), 0);

    assert_eq!(
        LoAprendidoDelPdf::partida(&plano_a3(), &cada, &parecidos),
        (6, Some(6), Origen::EstePdf)
    );
    let (inicial, predicho, origen) =
        LoAprendidoDelPdf::partida(&otro_plano_a3(), &cada, &parecidos);
    assert_eq!(origen, Origen::Parecidos);
    let predicho = predicho.expect("predicho");
    assert!((5..=6).contains(&predicho), "predicho {predicho}");
    assert_eq!(inicial, predicho - 1);
    assert_eq!(
        LoAprendidoDelPdf::partida(&huella(250_000, 20, 595.0, 2_000), &cada, &parecidos).0,
        0
    );

    let mut nuevo = RitmoDelPdf::default();
    nuevo.empezar_en(inicial, Some(predicho));
    assert_eq!(nuevo.puesto(), inicial);
    assert_eq!(nuevo.control.predicho, Some(predicho));
    let mut movido = RitmoDelPdf::default();
    movido.al_empezar();
    mover(&mut movido, 30, 1_000, |_| 14);
    movido.empezar_en(7, Some(8));
    assert_eq!(movido.puesto(), 0, "si ya se movio, lo medido manda");

    let texto = cada.a_texto(equipo_pc);
    assert_eq!(
        LoAprendidoDelPdf::de_texto(Some(&texto), equipo_pc).get(&plano_a3().clave()),
        Some(6)
    );
    assert_eq!(
        LoAprendidoDelPdf::de_texto(Some(&texto), "otro equipo").get(&plano_a3().clave()),
        None
    );
    assert_eq!(
        LoAprendidoDelPdf::de_texto(Some("basura|||"), equipo_pc).cuantos(),
        0
    );
    assert_eq!(LoAprendidoDelPdf::de_texto(None, equipo_pc).cuantos(), 0);
}

#[test]
fn lo_de_cada_pdf_esta_acotado() {
    let mut a = LoAprendidoDelPdf::default();
    let max = LoAprendidoDelPdf::MAXIMO;
    for k in 0..max + 50 {
        a.apuntar(&format!("pdf{k}"), k % 11);
    }
    assert_eq!(a.cuantos(), max);
    assert_eq!(a.get("pdf0"), None, "se va el mas viejo");
    assert_eq!(a.get(&format!("pdf{}", max + 49)), Some((max + 49) % 11));
    // Volver a apuntar uno lo hace el mas reciente.
    a.apuntar("pdf60", 3);
    a.apuntar("otro", 1);
    assert_eq!(a.get("pdf60"), Some(3));
    assert_eq!(a.cuantos(), max);
    // Y el texto lo conserva en orden.
    let b = LoAprendidoDelPdf::de_texto(Some(&a.a_texto("x")), "x");
    assert_eq!(b.cuantos(), max);
    assert_eq!(b.get("otro"), Some(1));
}
