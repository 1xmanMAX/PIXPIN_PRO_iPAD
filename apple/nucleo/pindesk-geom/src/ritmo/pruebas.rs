//! Las pruebas de Android (ControlDeNivelesTest, AprendizDeNivelesTest y
//! MarchaDelGestoTest), en Rust.

use super::*;

/// Mueve `fotogramas` con un equipo que tarda lo que diga `ms` segun el
/// nivel puesto.
fn mover(r: &mut ControlDeNiveles, fotogramas: usize, ms: impl Fn(usize) -> f32) {
    for _ in 0..fotogramas {
        let t = ms(r.puesto());
        r.anotar(t);
    }
}

/// Un equipo al que le hace falta el nivel `necesita`: por debajo, 35 ms;
/// desde el, 16,7.
fn equipo(necesita: usize) -> impl Fn(usize) -> f32 {
    move |n| if n >= necesita { 16.7 } else { 35.0 }
}

const MAX: usize = 7;

#[test]
fn sube_hasta_que_va_bien_y_ahi_se_queda() {
    for necesita in 0..=MAX {
        let mut r = ControlDeNiveles::nuevo(MAX, 0);
        mover(&mut r, 1000, equipo(necesita));
        assert_eq!(r.puesto(), necesita, "necesita {necesita}");
        assert_eq!(r.observacion(), Some(necesita), "necesita {necesita}");
    }
}

#[test]
fn en_los_primeros_momentos_sube_enseguida() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    let mut n = 0;
    while r.puesto() < 3 && n < 1000 {
        let t = equipo(3)(r.puesto());
        r.anotar(t);
        n += 1;
    }
    assert_eq!(r.puesto(), 3);
    assert!(
        n <= 3 * (ControlDeNiveles::MUESTRAS + ControlDeNiveles::TRAS_CAMBIO as usize),
        "tardo {n}"
    );
}

#[test]
fn si_ni_con_lo_maximo_llega_se_queda_ahi_y_se_aprende_el_maximo() {
    let mut r = ControlDeNiveles::nuevo(5, 0);
    mover(&mut r, 2000, |_| 60.0);
    assert_eq!((r.puesto(), r.nivel()), (5, 5));
    assert_eq!(r.observacion(), Some(5));
    assert_eq!(r.maximo_puesto(), 5);
}

#[test]
fn probar_uno_menos_y_quedarse_si_va_bien() {
    let mut r = ControlDeNiveles::nuevo(6, 2);
    mover(&mut r, 400, equipo(2));
    assert_eq!((r.puesto(), r.observacion()), (2, Some(2)));
    let mut q = ControlDeNiveles::nuevo(6, 2);
    mover(&mut q, 400, equipo(3));
    assert_eq!((q.puesto(), q.observacion()), (3, Some(3)));
    assert!(q.fue_lento(2) && q.fue_bien(3));
}

#[test]
fn sin_mover_bastante_no_se_aprende_nada() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    mover(&mut r, 20, |_| 16.7);
    assert_eq!(r.observacion(), None);
    for _ in 0..500 {
        r.anotar(0.0);
        r.anotar(16.7);
    }
    assert_eq!(r.observacion(), None);
}

#[test]
fn los_primeros_fotogramas_de_cada_gesto_no_cuentan() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    for _ in 0..100 {
        r.anotar(0.0);
        r.anotar(80.0);
        r.anotar(80.0);
        for _ in 0..30 {
            r.anotar(16.7);
        }
    }
    assert_eq!(r.puesto(), 0);
    assert_eq!(r.observacion(), Some(0));
    assert!((r.mediana(0) - 16.7).abs() < 0.01);
}

#[test]
fn con_el_equipo_caliente_sube_para_ir_fluido_pero_no_se_aprende() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    r.termico = true;
    mover(&mut r, 500, equipo(4));
    assert_eq!(r.puesto(), 4);
    assert_eq!(r.observacion(), None);
    r.termico = false;
    mover(&mut r, 200, equipo(4));
    assert_eq!(r.observacion(), Some(4));
}

#[test]
fn mientras_se_carga_el_modelo_no_se_aprende() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    r.cargando = true;
    mover(&mut r, 300, |_| 60.0);
    assert_eq!(r.observacion(), None);
    assert!(r.puesto() > 0);
}

#[test]
fn un_tiron_de_vez_en_cuando_no_es_ir_mal() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    for k in 0..600 {
        r.anotar(if k % 10 == 0 { 60.0 } else { 16.7 });
    }
    assert_eq!(r.puesto(), 0);
    assert!(r.fue_bien(0) && !r.fue_lento(0));
    assert_eq!(r.observacion(), Some(0));
}

#[test]
fn lo_lento_que_luego_fue_bien_cuenta_como_bien() {
    let mut r = ControlDeNiveles::nuevo(6, 1);
    mover(
        &mut r,
        ControlDeNiveles::CALENTAR as usize + ControlDeNiveles::MUESTRAS,
        |_| 40.0,
    );
    assert_eq!(r.puesto(), 2);
    r.al_parar();
    mover(&mut r, ControlDeNiveles::RECUPERAR as usize + 40, |_| 16.7);
    r.al_parar();
    assert_eq!(r.puesto(), 1);
    mover(&mut r, 300, |_| 16.7);
    assert_eq!(r.puesto(), 1);
    assert_eq!(r.observacion(), Some(1));
}

#[test]
fn tras_aprenderlo_se_olvida() {
    let mut r = ControlDeNiveles::nuevo(6, 0);
    mover(&mut r, 400, equipo(2));
    assert_eq!(r.observacion(), Some(2));
    r.olvidar_lo_medido();
    assert_eq!(r.observacion(), None);
    assert_eq!(r.medidos_con(2), 0);
}

// ------------------------------------------------------------ lo aprendido

#[test]
fn sin_nada_aprendido_se_empieza_en_cero() {
    let a = AprendizDeNiveles::nuevo(7);
    assert_eq!(a.prediccion(1_000_000), None);
    assert_eq!(a.nivel_predicho(1_000_000), None);
    assert_eq!(a.nivel_inicial(1_000_000), 0);
    assert!(a.curva().is_empty());
}

#[test]
fn se_empieza_uno_menos_de_lo_predicho() {
    let mut a = AprendizDeNiveles::nuevo(7);
    a.apuntar(2_000_000, 5);
    assert_eq!(a.nivel_predicho(2_000_000), Some(5));
    assert_eq!(a.nivel_inicial(2_000_000), 4);
    let mut b = AprendizDeNiveles::nuevo(7);
    b.apuntar(100_000, 0);
    assert_eq!(b.nivel_inicial(100_000), 0);
}

#[test]
fn un_modelo_pequeno_no_hereda_lo_de_uno_enorme() {
    let mut a = AprendizDeNiveles::nuevo(7);
    a.apuntar(2_000_000, 5);
    let chico = a.nivel_predicho(100_000).unwrap();
    assert!(chico <= 1, "predijo {chico}");
    assert!(a.nivel_inicial(100_000) <= 1);
    assert!(a.nivel_predicho(8_000_000).unwrap() >= 5);
    assert_eq!(a.nivel_predicho(1_000_000_000), Some(7));
}

#[test]
fn interpola_entre_lo_aprendido() {
    let mut a = AprendizDeNiveles::nuevo(7);
    a.apuntar(1 << 16, 0);
    a.apuntar(1 << 22, 6);
    assert!((a.prediccion(1 << 19).unwrap() - 3.0).abs() < 1e-9);
    assert_eq!(a.nivel_predicho(1 << 19), Some(3));
    assert!((a.prediccion(1 << 17).unwrap() - 1.0).abs() < 1e-9);
    assert!((a.prediccion(1 << 23).unwrap() - 7.0).abs() < 1e-9);
    assert!(a.prediccion(1 << 12).unwrap().abs() < 1e-9);
}

#[test]
fn la_curva_nunca_baja() {
    let mut s = 7u64;
    let mut azar = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % n
    };
    for _ in 0..20 {
        let mut a = AprendizDeNiveles::nuevo(6);
        for _ in 0..40 {
            let c = 1000 + azar(20_000_000);
            let n = azar(7) as usize;
            a.apuntar(c, n);
        }
        let c = a.curva();
        for k in 1..c.len() {
            assert!(
                c[k].nivel >= c[k - 1].nivel - 1e-9,
                "{:?} > {:?}",
                c[k - 1],
                c[k]
            );
        }
        let (mut antes, mut x) = (-1.0, 500u64);
        while x < 50_000_000 {
            let p = a.prediccion(x).unwrap();
            assert!(
                p >= antes - 1e-9 && (0.0..=6.0).contains(&p),
                "en {x}: {p} < {antes}"
            );
            antes = p;
            x = x * 5 / 4;
        }
    }
}

#[test]
fn si_uno_mas_pequeno_pidio_mas_que_uno_mayor_quedan_en_su_media() {
    let mut a = AprendizDeNiveles::nuevo(7);
    a.apuntar(1 << 18, 4);
    a.apuntar(1 << 20, 2);
    let c = a.curva();
    assert_eq!(c.len(), 2);
    assert!((c[0].nivel - 3.0).abs() < 1e-9 && (c[1].nivel - 3.0).abs() < 1e-9);
}

#[test]
fn una_vez_rara_no_mueve_la_curva() {
    let mut a = AprendizDeNiveles::nuevo(7);
    for (i, n) in [2, 2, 6, 2, 2].into_iter().enumerate() {
        a.apuntar(1_000_000 + i as u64 * 1000, n);
    }
    assert_eq!(a.nivel_predicho(1_000_000), Some(2));
    assert_eq!(a.curva().len(), 1);
}

#[test]
fn las_ultimas_veces_mandan_sobre_las_viejas() {
    let mut a = AprendizDeNiveles::nuevo(7);
    for _ in 0..5 {
        a.apuntar(500_000, 4);
    }
    assert_eq!(a.nivel_predicho(500_000), Some(4));
    for _ in 0..3 {
        a.apuntar(500_000, 1);
    }
    assert_eq!(a.nivel_predicho(500_000), Some(1));
    for _ in 0..2 {
        a.apuntar(500_000, 1);
    }
    assert_eq!(a.puntos().len(), AprendizDeNiveles::POR_TRAMO);
    assert!(a.puntos().iter().all(|p| p.nivel == 1));
}

#[test]
fn esta_acotado() {
    let mut a = AprendizDeNiveles::nuevo(7);
    let mut c = 1000u64;
    for i in 0..500 {
        a.apuntar(c, (i / 10).min(7));
        c = c * 21 / 20 + 1;
    }
    assert!(a.puntos().len() <= AprendizDeNiveles::MAX_PUNTOS);
    a.apuntar(100, 99);
    assert_eq!(a.puntos().last().unwrap().nivel, 7);
    a.apuntar(0, 3);
    assert_eq!(a.puntos().last().unwrap().complejidad, 100);
}

#[test]
fn se_guarda_y_se_lee_igual() {
    let mut a = AprendizDeNiveles::nuevo(6);
    a.apuntar(120_000, 0);
    a.apuntar(900_000, 2);
    a.apuntar(6_000_000, 5);
    a.apuntar(6_100_000, 4);
    let h = "NVIDIA GeForce RTX 3060/2560x1440";
    let texto = a.a_texto(h);
    let b = AprendizDeNiveles::de_texto(6, Some(&texto), h);
    assert_eq!(a.puntos(), b.puntos());
    assert_eq!(a.curva(), b.curva());
    for x in [50_000u64, 300_000, 2_000_000, 20_000_000] {
        assert_eq!(a.prediccion(x), b.prediccion(x));
    }
    // De otro equipo: de cero.
    assert!(
        AprendizDeNiveles::de_texto(6, Some(&texto), "Intel UHD 620/1920x1080")
            .puntos()
            .is_empty()
    );
    // Roto, de otra version o vacio: de cero, sin romper.
    assert!(
        AprendizDeNiveles::de_texto(6, Some("basura"), "x")
            .puntos()
            .is_empty()
    );
    assert!(
        AprendizDeNiveles::de_texto(6, Some("v9|x|1:2"), "x")
            .puntos()
            .is_empty()
    );
    assert!(
        AprendizDeNiveles::de_texto(6, None, "x")
            .puntos()
            .is_empty()
    );
    // Un punto roto no se lleva los demas.
    let r = AprendizDeNiveles::de_texto(6, Some("v1|x|1000:1;abc;2000:x;5000000:3"), "x");
    assert_eq!(r.puntos().len(), 2);
    let raro = a.a_texto("a|b");
    assert_eq!(
        AprendizDeNiveles::de_texto(6, Some(&raro), "a|b").puntos(),
        a.puntos()
    );
    assert!(a.texto().starts_with("curva "));
}

// ------------------------------------------------------------ la marcha

#[derive(Clone, Copy, PartialEq, Debug)]
enum Boton {
    Mueve,
    Quieto,
    Fuera,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Foto {
    t: i64,
    en_marcha: bool,
    boton: Boton,
    puesto: usize,
}

fn simular(
    marcha: &mut MarchaDelGesto,
    guion: &[(i64, Boton)],
    ritmo: &mut ControlDeNiveles,
) -> Vec<Foto> {
    let mut fotos = Vec::new();
    let (mut t, mut fin_del_anterior, mut aviso, mut pedido, mut ultimo_movido, mut n) =
        (0.0f64, 0i64, i64::MAX, false, 0i64, 0);
    let boton_en = |ms: i64| {
        let mut a = 0;
        for (dura, b) in guion {
            if ms < a + dura {
                return *b;
            }
            a += dura;
        }
        Boton::Fuera
    };
    let total = guion.iter().map(|x| x.0).sum::<i64>() + 2000;
    while t < total as f64 {
        let ms = t as i64;
        let b = boton_en(ms);
        let puesto = b != Boton::Fuera;
        while aviso <= ms {
            let falta = marcha.falta_para_parar(aviso, puesto);
            if falta > 0 {
                aviso += if puesto {
                    falta.min(MarchaDelGesto::SONDEO_MS)
                } else {
                    falta
                };
            } else {
                pedido = true;
                aviso = i64::MAX;
            }
        }
        let se_movio = b == Boton::Mueve;
        if se_movio || pedido {
            pedido = false;
            let en_marcha = marcha.fotograma(ms, se_movio, puesto);
            if se_movio {
                ritmo.anotar(MarchaDelGesto::intervalo(
                    ms,
                    ultimo_movido,
                    fin_del_anterior,
                    ms - 2,
                ));
                ultimo_movido = ms;
            } else {
                ultimo_movido = 0;
            }
            fin_del_anterior = ms + 4;
            if marcha.acaba_de_parar || marcha.empieza_otro {
                ritmo.al_parar();
            }
            if en_marcha {
                aviso = ms + MarchaDelGesto::QUIETO_MS + MarchaDelGesto::MARGEN_MS;
            }
            fotos.push(Foto {
                t: ms,
                en_marcha,
                boton: b,
                puesto: ritmo.puesto(),
            });
        }
        n += 1;
        t += if n % 12 == 5 { 33.3 } else { 16.7 };
    }
    fotos
}

const ARRASTRE: [(i64, Boton); 11] = [
    (600, Boton::Mueve),
    (300, Boton::Quieto),
    (400, Boton::Mueve),
    (180, Boton::Quieto),
    (90, Boton::Mueve),
    (450, Boton::Quieto),
    (700, Boton::Mueve),
    (1200, Boton::Fuera),
    (150, Boton::Mueve),
    (900, Boton::Fuera),
    (250, Boton::Mueve),
];

fn ritmo(n: usize) -> ControlDeNiveles {
    ControlDeNiveles::nuevo(Ritmo3d::NIVEL_MAXIMO, n)
}

#[test]
fn con_el_boton_puesto_una_pausa_no_es_parar() {
    let fotos = simular(&mut MarchaDelGesto::default(), &ARRASTRE, &mut ritmo(0));
    assert!(
        fotos
            .iter()
            .filter(|f| f.boton != Boton::Fuera)
            .all(|f| f.en_marcha)
    );
    let enteros: Vec<&Foto> = fotos.iter().filter(|f| !f.en_marcha).collect();
    assert_eq!(enteros.len(), 3);
    assert!(enteros.iter().all(|f| f.boton == Boton::Fuera));
}

#[test]
fn con_la_regla_de_antes_iba_y_venia_a_mitad_del_gesto() {
    let fotos = simular(&mut MarchaDelGesto::con(140, 140), &ARRASTRE, &mut ritmo(0));
    let con: Vec<&Foto> = fotos.iter().filter(|f| f.boton != Boton::Fuera).collect();
    let idas = con
        .windows(2)
        .filter(|w| w[0].en_marcha != w[1].en_marcha)
        .count();
    assert!(idas >= 4, "idas y vueltas: {idas}");
}

#[test]
fn al_soltar_el_entero_llega_pronto() {
    let fotos = simular(
        &mut MarchaDelGesto::default(),
        &[(800, Boton::Mueve), (1500, Boton::Fuera)],
        &mut ritmo(0),
    );
    let ultimo = fotos
        .iter()
        .rev()
        .find(|f| f.en_marcha && f.boton == Boton::Mueve)
        .unwrap()
        .t;
    let enteros: Vec<&Foto> = fotos.iter().filter(|f| !f.en_marcha).collect();
    assert_eq!(enteros.len(), 1);
    assert!(enteros[0].t - ultimo <= MarchaDelGesto::QUIETO_MS + MarchaDelGesto::MARGEN_MS + 40);
    assert_eq!(*enteros[0], *fotos.last().unwrap());
}

#[test]
fn una_pausa_larga_con_el_boton_puesto_si_es_parar() {
    let guion = [
        (500, Boton::Mueve),
        (1000, Boton::Quieto),
        (500, Boton::Mueve),
        (600, Boton::Fuera),
    ];
    let fotos = simular(&mut MarchaDelGesto::default(), &guion, &mut ritmo(0));
    let enteros: Vec<&Foto> = fotos.iter().filter(|f| !f.en_marcha).collect();
    assert_eq!(enteros.len(), 2);
    assert_eq!(enteros[0].boton, Boton::Quieto);
    let antes = fotos
        .iter()
        .rev()
        .find(|f| f.t < enteros[0].t && f.boton == Boton::Mueve)
        .unwrap()
        .t;
    assert!(enteros[0].t - antes >= MarchaDelGesto::QUIETO_CON_BOTON_MS);
}

#[test]
fn dentro_de_un_gesto_el_nivel_puesto_nunca_vuelve_a_mas_caro() {
    let mut largo: Vec<(i64, Boton)> = Vec::new();
    for _ in 0..6 {
        largo.push((1500, Boton::Mueve));
        largo.push((200, Boton::Quieto));
    }
    largo.push((1000, Boton::Fuera));
    largo.push((3000, Boton::Mueve));
    let fotos = simular(&mut MarchaDelGesto::default(), &largo, &mut ritmo(3));
    let mut anterior: Option<usize> = None;
    for f in &fotos {
        if !f.en_marcha {
            anterior = None;
            continue;
        }
        if let Some(a) = anterior {
            assert!(f.puesto >= a, "de {a} a {} en t={}", f.puesto, f.t);
        }
        anterior = Some(f.puesto);
    }
    assert_eq!(fotos[0].puesto, 3);
    assert!(fotos.iter().any(|f| f.puesto == 2));
}

#[test]
fn el_boton_parado_no_cuenta_como_un_fotograma_lento() {
    assert_eq!(MarchaDelGesto::intervalo(1016, 1000, 1004, 1010), 16.0);
    assert_eq!(MarchaDelGesto::intervalo(1040, 1000, 1030, 1020), 40.0);
    assert_eq!(MarchaDelGesto::intervalo(1074, 1000, 1060, 1062), 74.0);
    assert_eq!(MarchaDelGesto::intervalo(1216, 1000, 1004, 1200), 0.0);
    assert_eq!(MarchaDelGesto::intervalo(1016, 0, 1004, 1010), 0.0);
}

#[test]
fn con_pausas_a_mitad_de_los_gestos_tambien_se_nota_que_va_sobrado() {
    let mut gestos = Vec::new();
    for _ in 0..4 {
        gestos.extend([
            (1500, Boton::Mueve),
            (200, Boton::Quieto),
            (1500, Boton::Mueve),
            (600, Boton::Fuera),
        ]);
    }
    let mut r = ritmo(3);
    simular(&mut MarchaDelGesto::default(), &gestos, &mut r);
    assert!(r.nivel() <= 2, "nivel {}", r.nivel());
}

#[test]
fn un_gesto_nuevo_tras_una_pausa_sin_fotograma_de_parada_cuenta_como_otro() {
    let mut m = MarchaDelGesto::default();
    assert!(m.fotograma(0, true, true));
    assert!(!m.empieza_otro);
    assert!(m.fotograma(16, true, true));
    assert!(m.fotograma(416, true, false));
    assert!(m.empieza_otro && !m.acaba_de_parar);
    assert!(m.fotograma(816, true, true));
    assert!(!m.empieza_otro);
    assert_eq!(m.paradas, 0);
    assert!(!m.fotograma(1100, false, false));
    assert!(m.acaba_de_parar);
    assert_eq!(m.paradas, 1);
    assert!(!m.fotograma(1500, false, false));
    assert!(!m.acaba_de_parar);
    assert_eq!(m.paradas, 1);
}

#[test]
fn los_niveles_del_3d_van_de_menos_a_mas() {
    assert!(!Ritmo3d::sin_aristas(0) && Ritmo3d::sin_aristas(1));
    assert_eq!(Ritmo3d::minimo_px(1, 1.0), 1.0);
    assert_eq!(Ritmo3d::minimo_px(2, 1.0), Ritmo3d::DIMINUTO_PX);
    assert_eq!(Ritmo3d::minimo_px(5, 1.0), Ritmo3d::PEQUENO_PX);
    // Las cajas, solo en los ultimos.
    assert!((0..4).all(|n| Ritmo3d::barato_bajo_px(n) == 0.0));
    assert!(Ritmo3d::barato_bajo_px(5) > Ritmo3d::barato_bajo_px(4));
    assert_eq!(Ritmo3d::complejidad(0, 0), 1);
    assert_eq!(Ritmo3d::complejidad(100, 50), 125);
}

/// **Lo muy lento si cuenta en el 3D** (Android 0.217, ControlDeNivelesTest:
/// «al mover el modelo vibra y al soltar se teletransporta»): a 400 ms por
/// fotograma, antes ninguno pasaba de [`ControlDeNiveles::HUECO_MS`] y el
/// nivel no subia nunca.
#[test]
fn en_el_3d_los_fotogramas_muy_lentos_suben_a_saltos_y_en_los_planos_siguen_siendo_huecos() {
    // Como era (y como sigue en los planos): 400 ms no es seguido, no sube.
    let mut plano = ControlDeNiveles::nuevo(6, 0);
    for _ in 0..200 {
        plano.anotar(400.0);
    }
    assert_eq!(plano.puesto(), 0);
    assert_eq!(plano.muy_lentos(), 0);
    // El 3D: dos muy lentos seguidos tras arrancar, y sube varios de golpe.
    let mut r = Ritmo3d::control(0);
    let mut n = 0;
    while r.puesto() < Ritmo3d::NIVEL_MAXIMO && n < 100 {
        r.anotar(400.0);
        n += 1;
    }
    assert_eq!(r.puesto(), Ritmo3d::NIVEL_MAXIMO);
    assert!(n <= 12, "tardo {n}");
    assert!(r.muy_lentos() > 0);
    // Lo aprendido: hasta el maximo hubo que ir por lento.
    assert!(r.fue_lento(0));
    // Un tiron suelto (uno de 150 ms entre fotogramas buenos) no sube nada.
    let mut t = Ritmo3d::control(0);
    for _ in 0..ControlDeNiveles::CALENTAR {
        t.anotar(16.0);
    }
    for _ in 0..50 {
        for ms in [16.0, 150.0, 16.0, 16.0, 16.0] {
            t.anotar(ms);
        }
    }
    assert_eq!(t.puesto(), 0);
    // Mas de dos segundos sigue siendo un hueco, tambien en el 3D.
    let mut h = Ritmo3d::control(0);
    for _ in 0..50 {
        h.anotar(2_500.0);
    }
    assert_eq!((h.puesto(), h.medidos()), (0, 0));
    // Los saltos: uno por cada doble de lo lento, hasta tres.
    assert_eq!(ControlDeNiveles::saltos(100.0), 2);
    assert_eq!(
        ControlDeNiveles::saltos(400.0),
        ControlDeNiveles::SALTO_MAXIMO
    );
    assert_eq!(ControlDeNiveles::saltos(40.0), 1);
}

/// Tras un salto, el gesto siguiente empieza con lo medido (no vuelve atras)
/// y un gesto que acaba no deja muy lentos a medias para el siguiente.
#[test]
fn en_el_3d_un_muy_lento_suelto_al_final_de_un_gesto_no_se_suma_al_siguiente() {
    let mut r = Ritmo3d::control(0);
    for _ in 0..ControlDeNiveles::CALENTAR {
        r.anotar(16.0);
    }
    r.anotar(300.0);
    r.al_parar();
    for _ in 0..ControlDeNiveles::CALENTAR {
        r.anotar(16.0);
    }
    r.anotar(300.0);
    assert_eq!(r.puesto(), 0);
    r.anotar(300.0);
    assert_eq!(r.puesto(), ControlDeNiveles::SALTO_MAXIMO);
    r.al_parar();
    assert_eq!(r.puesto(), ControlDeNiveles::SALTO_MAXIMO);
}

#[test]
fn lo_que_se_entrega_al_moverlo_en_el_3d() {
    let mut t = TarjetaEnMarcha::default();
    assert!(t.texto().contains("sin fotogramas en marcha"));
    assert!(t.texto().contains("sin medir"));
    t.fotograma(0);
    t.fotograma(3);
    t.fotograma(3);
    t.fotograma(99);
    t.espera(0.2, false, 30.0);
    t.espera(120.0, false, 410.0);
    t.espera(250.0, true, 500.0);
    assert_eq!(t.por_nivel[3], 2);
    assert_eq!(t.por_nivel[Ritmo3d::NIVEL_MAXIMO], 1);
    assert_eq!((t.esperas, t.agotadas), (2, 1));
    assert_eq!(t.retraso_medio_ms(), Some(940.0 / 3.0));
    let s = t.texto();
    assert!(s.contains("0: 1 · 3: 2 · 5: 1"), "{s}");
    assert!(s.contains("313 ms de media, 500 el peor"), "{s}");
    assert!(s.contains("la mayor 250 ms, 1 agotadas"), "{s}");
    t.sin_vallas = true;
    assert!(t.texto().contains("sin vallas"));
}
