//! Lo que tarda ordenar y filtrar por un rollup de otra base grande. Fuera de
//! la tanda normal: `cargo test --release -- --ignored`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formateador::Formateador;
use pindesk_bases::formulas::{Ahora, MotorDeFormulas};
use pindesk_bases::interfaz::EstadoDeBase;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::Dato;

fn base(id: &str, props: Vec<Propiedad>) -> Base {
    let mut b = Muestras::registro_de_planos(Some(IdBase::new(id)));
    b.propiedades = props;
    b.vistas.truncate(1);
    let v = &mut b.vistas[0];
    v.agrupar = None;
    v.calculos.clear();
    v.ordenes = vec![CriterioOrden {
        ruta: RutaProp::de(IdProp::new("t")),
        asc: true,
    }];
    b
}

fn prop(id: &str, t: TipoProp, c: ConfigProp) -> Propiedad {
    Propiedad::nueva(IdProp::new(id), id, t, c, Orden::new("V"))
}

fn fila(b: &str, i: usize, valores: Vec<(&str, Valor)>) -> Fila {
    let v = valores.into_iter().map(|(k, v)| (IdProp::new(k), v));
    let meta = MetaFila::simple(i as i64, 0, None, None, "c");
    let id = IdFila::new(format!("{b}{i}"));
    Fila::nueva(id, IdBase::new(b), v.collect(), Vec::new(), meta)
}

#[test]
#[ignore = "medida: ejecutar con --release --ignored"]
fn diez_mil_filas_ordenadas_por_un_rollup_de_treinta_mil() {
    let mut repo = RepositorioDeBasesFalso::new(Default::default(), "PC", Box::new(|| 1), 1);
    let imp = prop(
        "imp",
        TipoProp::Numero,
        ConfigProp::numero(FormatoNumero::Decimal),
    );
    let gastos = (0..30_000)
        .map(|i| {
            let n = Decimal::de_entero((i * 7919 % 1000) as i64);
            fila("g", i, vec![("imp", Valor::Numero(n))])
        })
        .collect();
    repo.sembrar(base("g", vec![imp]), gastos);
    let rel = ConfigProp::relacion(IdBase::new("g"), true, true, None);
    let suma = ConfigProp::Resumen {
        relacion: IdProp::new("rel"),
        propiedad: Some(IdProp::new("imp")),
        funcion: FuncionResumen::Suma,
        filtro: None,
    };
    let obras = (0..10_000)
        .map(|i| {
            let l = (0..3).map(|k| IdFila::new(format!("g{}", i * 3 + k)));
            fila("o", i, vec![("rel", Valor::Relacion(l.collect()))])
        })
        .collect();
    let props = vec![
        prop("rel", TipoProp::Relacion, rel),
        prop("t", TipoProp::Resumen, suma),
    ];
    repo.sembrar(base("o", props), obras);
    let ahora = || Ahora {
        fecha: Dia::nuevo(2026, 12, 23).unwrap(),
        hora: Hora::hm(9, 0),
        zona: "UTC".into(),
    };
    let motor = Arc::new(MotorDeFormulas::default());
    let consultas =
        MotorDeConsultasColumnar::new(Formateador::default()).con_formulas(motor.clone());
    let repo = Rc::new(RefCell::new(repo));
    let mut e =
        EstadoDeBase::new(IdBase::new("o"), repo, Box::new(ahora)).con_motor(Box::new(consultas));
    for vez in ["la primera", "otra vez, sin cambios"] {
        let t = Instant::now();
        e.recargar();
        println!("{vez}: {} ms", t.elapsed().as_millis());
    }
    let v = e.valores(motor, 0).unwrap();
    let p = e.base().unwrap().propiedad(&IdProp::new("t")).unwrap();
    let l: Vec<Decimal> = e
        .resultado()
        .filas()
        .iter()
        .map(|f| match v.calculado(e.filas().fila(f).unwrap(), p) {
            Dato::Num(n) => n,
            otro => panic!("{otro:?}"),
        })
        .collect();
    assert_eq!(10_000, l.len());
    assert!(l.is_sorted());
}
