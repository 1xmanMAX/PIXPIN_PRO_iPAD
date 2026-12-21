//! **Rendimiento** (§11.4, §13.2 PT4; `RendimientoFormulasTest.kt`, Android
//! de139b00): 10.000 filas con 3 formulas en ≤ 60 ms, sin cache (motor nuevo
//! en cada pasada); se toma la mejor de varias pasadas. Tambien se mide la
//! segunda pasada (con cache) y una formula con relacion.
//!
//! Va con `#[ignore]` (en depuracion es lento):
//! `cargo test --release -p pindesk-bases --test formulas_rendimiento -- --ignored --nocapture`.

mod comun;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant as Reloj;

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Instante};
use pindesk_bases::formulas::MotorDeFormulas;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, InstantaneaFilas};
use pindesk_bases::servicios::Dato;

use comun::*;

fn sinteticas(juego: &Juego, n: usize) -> Arc<InstantaneaFilas> {
    let mut r = Azar::new(7);
    let base = juego.colecciones[0].base.id.clone();
    let estados = ["pen", "rev", "hec"];
    let inicio = Dia::nuevo(2026, 1, 1).unwrap();
    let filas = (0..n)
        .map(|i| {
            let mut v = BTreeMap::new();
            let p = IdProp::new;
            v.insert(p("tit"), Valor::texto(&format!("Plano {i}")));
            if i % 10 != 0 {
                v.insert(
                    p("hoj"),
                    Valor::Numero(Decimal::de_entero(1 + r.siguiente(59) as i64)),
                );
            }
            v.insert(
                p("pre"),
                Valor::Numero(Decimal::nuevo(100 + r.siguiente(800) as i128, 2)),
            );
            v.insert(p("est"), Valor::Opcion(IdOpcion::new(estados[i % 3])));
            v.insert(
                p("ini"),
                Valor::fecha(Instante::dia(inicio.mas_dias(r.siguiente(365) as i64))),
            );
            if i % 2 == 0 {
                v.insert(p("ok"), Valor::Casilla(true));
            }
            v.insert(p("cod"), Valor::texto(&format!("A-{i}")));
            v.insert(p("obr"), Valor::relacion([["o1", "o2", "o3"][i % 3]]));
            v.insert(p("num"), Valor::Ident(i as i64));
            let t = 1_700_000_000_000 + i as i64;
            Fila::nueva(
                IdFila::new(format!("s{i:06}")),
                base.clone(),
                v,
                Vec::new(),
                MetaFila::simple(t, t, None, None, "c"),
            )
        })
        .collect();
    Arc::new(InstantaneaFilas::de(base, filas, 1))
}

const FORMULAS: [&str; 3] = [
    "[Hojas] * [Precio]",
    "si([Aprobado]; \"Sí\"; \"No\") & \" · \" & [Estado]",
    "dias_entre([Inicio]; hoy())",
];

/// ms de evaluar las formulas en todas las filas con un motor dado.
fn pasada(
    juego: &Juego,
    m: &MotorDeFormulas,
    datos: &Arc<InstantaneaFilas>,
    fuentes: &[&str],
) -> f64 {
    let mut ctx = juego.contexto();
    let planos = juego.colecciones[0].base.id.clone();
    let obras = juego.colecciones[1].filas.clone();
    let d = datos.clone();
    ctx.otras = Arc::new(move |b: &IdBase| {
        if *b == planos {
            Some(d.clone())
        } else {
            Some(obras.clone())
        }
    });
    let esquema = &juego.colecciones[0].esquema;
    let comps: Vec<_> = fuentes
        .iter()
        .map(|f| m.compilar(f, esquema, &juego.resolver()))
        .collect();
    for c in &comps {
        assert!(c.errores.is_empty(), "{:?}", c.errores);
    }
    let t0 = Reloj::now();
    let mut errores = 0;
    for c in &comps {
        for f in datos.filas() {
            if matches!(m.evaluar(c, f, &ctx).dato, Dato::Error(_)) {
                errores += 1;
            }
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(0, errores);
    ms
}

/// **La mejor de N pasadas, adaptativa** (`MedidaEstable.mejor` de Android):
/// al menos `minimas`; mientras la mejor pase de `cota`, sigue hasta 40
/// pasadas o 20 s de reloj. Devuelve todas las medidas, en orden.
fn mejor(cota: f64, minimas: usize, mut pasada: impl FnMut() -> f64) -> Vec<f64> {
    let fin = Reloj::now() + std::time::Duration::from_secs(20);
    let mut v: Vec<f64> = Vec::new();
    while v.len() < minimas
        || (v.iter().copied().fold(f64::INFINITY, f64::min) > cota
            && v.len() < 40
            && Reloj::now() < fin)
    {
        v.push(pasada());
    }
    v
}

#[test]
#[ignore = "lento en depuracion: ejecutar con --release --ignored"]
fn diez_mil_filas_con_tres_formulas_en_60_ms() {
    let juego = cargar();
    let datos = sinteticas(&juego, 10_000);
    for _ in 0..3 {
        pasada(&juego, &MotorDeFormulas::default(), &datos, &FORMULAS);
    }
    // La mejor de 7 como minimo; si aun pasa de la cota, mas pasadas (con la
    // maquina cargada, alguna tranquila llega). Android `MedidaEstable.mejor`
    // (de9369da). Un codigo lento de verdad no baja de la cota por mucho que
    // se repita.
    let mut frias = mejor(60.0, 7, || {
        pasada(&juego, &MotorDeFormulas::default(), &datos, &FORMULAS)
    });
    let m = MotorDeFormulas::default();
    pasada(&juego, &m, &datos, &FORMULAS);
    let con_cache: Vec<f64> = (0..5)
        .map(|_| pasada(&juego, &m, &datos, &FORMULAS))
        .collect();
    let con_relacion: Vec<f64> = (0..5)
        .map(|_| {
            pasada(
                &juego,
                &MotorDeFormulas::default(),
                &datos,
                &["suma_de([Obra]; \"Presupuesto\") + [Hojas]"],
            )
        })
        .collect();
    frias.sort_by(f64::total_cmp);
    let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    println!(
        "Rendimiento PT4 (10.000 filas × 3 formulas): sin cache mejor {:.1} ms (mediana {:.1} de {}); con cache mejor {:.1} ms; 1 formula con relacion {:.1} ms",
        frias[0],
        frias[frias.len() / 2],
        frias.len(),
        min(&con_cache),
        min(&con_relacion)
    );
    assert!(frias[0] <= 60.0, "sin cache: {} ms > 60 ms", frias[0]);
}
