//! `RendimientoConsultasTest.kt` (Android b3de3505): una consulta de 3
//! condiciones y 2 ordenes sobre 10.000 filas x 30 propiedades, y el cambio
//! incremental de una fila. Lenta en depuracion:
//!
//! ```text
//! cargo test --release -p pindesk-bases --test consultas_rendimiento -- --ignored --nocapture
//! ```

mod sinteticas;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use sinteticas::{Rng, p};

fn mediana(n: usize, mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..n)
        .map(|_| {
            let a = Instant::now();
            f();
            a.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[n / 2]
}

fn vista() -> Vista {
    let c = |prop: &str, op: Operador, v: Operando| Filtro::Condicion {
        ruta: RutaProp::de(p(prop)),
        op,
        valor: Some(v),
    };
    sinteticas::vista(
        Some(Filtro::Grupo {
            todas: true,
            hijos: vec![
                c("tx1", Operador::Contiene, Operando::Texto("planta".into())),
                c(
                    "est",
                    Operador::NoEs,
                    Operando::Lit(Valor::Opcion(IdOpcion::new("e2"))),
                ),
                c(
                    "nu1",
                    Operador::Mayor,
                    Operando::Lit(Valor::Numero(Decimal::de_entero(100))),
                ),
            ],
        }),
        vec![
            CriterioOrden {
                ruta: RutaProp::de(p("se1")),
                asc: true,
            },
            CriterioOrden {
                ruta: RutaProp::de(p("nu2")),
                asc: false,
            },
        ],
        None,
        None,
        BTreeMap::new(),
    )
}

#[test]
#[ignore = "lento en depuracion: ejecutar con --release --ignored"]
fn filtro_de_3_condiciones_y_2_ordenes_sobre_10000_x_30() {
    let base = sinteticas::esquema();
    let filas = sinteticas::filas(10_000, 1, false);
    let ctx = sinteticas::contexto();
    let motor = MotorDeConsultasColumnar::default();
    let c = Consulta {
        base: base.clone(),
        vista: vista(),
        filtro_extra: None,
        busqueda: None,
    };
    let fria = InstantaneaFilas::de(base.id.clone(), filas.clone(), 0);
    let t0 = Instant::now();
    let r0 = motor.ejecutar(&c, &fria, &ctx);
    let en_frio = t0.elapsed().as_secs_f64() * 1000.0;
    let col = InstantaneaFilas::de(base.id.clone(), filas.clone(), 0);
    for _ in 0..15 {
        motor.ejecutar(&c, &col, &ctx); // construye las columnas
    }
    let caliente = mediana(25, || {
        motor.ejecutar(&c, &col, &ctx);
    });
    // Construye la instantanea y sus columnas.
    let primera = mediana(5, || {
        motor.ejecutar(
            &c,
            &InstantaneaFilas::de(base.id.clone(), filas.clone(), 0),
            &ctx,
        );
    });
    let sencillo = MotorDeConsultasSencillo::default();
    let ref_ms = mediana(5, || {
        sencillo.ejecutar(&c, &col, &ctx);
    });
    assert_eq!(sencillo.ejecutar(&c, &col, &ctx).filas(), r0.filas());
    println!(
        "RENDIMIENTO consulta 10000x30 (3 condiciones, 2 ordenes; coinciden {}): PT3 {caliente:.1} ms \
         (instantanea nueva con sus columnas: {primera:.1} ms; la primera: {en_frio:.1} ms) · \
         motor de referencia {ref_ms:.1} ms",
        r0.coinciden
    );
    assert!(
        caliente <= 40.0 || caliente * 5.0 <= ref_ms,
        "consulta: {caliente} ms (referencia {ref_ms} ms)"
    );
}

#[test]
#[ignore = "lento en depuracion: ejecutar con --release --ignored"]
fn actualizacion_incremental_de_una_fila() {
    let base = sinteticas::esquema();
    let filas = sinteticas::filas(10_000, 1, false);
    let col = InstantaneaFilas::de(base.id.clone(), filas.clone(), 0);
    // Las 30 columnas construidas: el cambio tiene que parchearlas todas.
    for x in base.vivas() {
        let fam = match x.tipo {
            TipoProp::Titulo | TipoProp::Texto | TipoProp::Url | TipoProp::Correo => Familia::Texto,
            TipoProp::Telefono => {
                col.calentar(&x.id, Familia::Texto);
                Familia::Telefono
            }
            TipoProp::Numero | TipoProp::Id => Familia::Numero,
            TipoProp::Seleccion | TipoProp::Estado => Familia::Opcion,
            TipoProp::Multi | TipoProp::Persona | TipoProp::Relacion | TipoProp::Archivos => {
                Familia::Lista
            }
            TipoProp::Fecha => Familia::Fecha,
            TipoProp::Casilla => Familia::Casilla,
            _ => continue,
        };
        col.calentar(&x.id, fam);
    }
    col.calentar(&p("tit"), Familia::Cuerpo);
    let construidas = col.columnas_construidas();
    assert!(construidas >= 30);
    let mut actual = col.clone();
    let mut r = Rng::new(1);
    let cambio = |actual: &mut InstantaneaFilas, r: &mut Rng| {
        let mut f = actual.fila_en(r.n(actual.tamano())).clone();
        f.valores.insert(
            p("nu1"),
            Valor::Numero(Decimal::de_entero(r.n(9999) as i64)),
        );
        f.valores
            .insert(p("tx1"), Valor::texto(&format!("cambio {}", r.n(1 << 30))));
        *actual = actual.con(&[f], &BTreeSet::new());
    };
    for _ in 0..300 {
        cambio(&mut actual, &mut r);
    }
    let t = mediana(301, || cambio(&mut actual, &mut r));
    let mut k = 0;
    let alta = mediana(101, || {
        let mut f = filas[r.n(filas.len())].clone();
        k += 1;
        f.id = IdFila::new(format!("alta{k:06}"));
        f.meta.creado = i64::MAX / 2 + r.n(1 << 30) as i64;
        actual = actual.con(&[f], &BTreeSet::new());
    });
    let reconstruir = mediana(5, || {
        let c = InstantaneaFilas::de(base.id.clone(), actual.filas().cloned().collect(), 0);
        c.calentar(&p("tx1"), Familia::Texto);
        c.calentar(&p("nu1"), Familia::Numero);
    });
    assert_eq!(construidas, actual.columnas_construidas());
    println!(
        "RENDIMIENTO actualizacion incremental (10000x30, {construidas} columnas construidas): \
         cambiar 1 fila {t:.3} ms · alta de 1 fila {alta:.3} ms · reconstruir con 2 columnas {reconstruir:.1} ms"
    );
    assert!(
        t <= 2.0 || t * 50.0 <= reconstruir,
        "cambio de 1 fila: {t} ms"
    );
    assert!(
        alta <= 2.0 || alta * 50.0 <= reconstruir,
        "alta de 1 fila: {alta} ms"
    );
}
