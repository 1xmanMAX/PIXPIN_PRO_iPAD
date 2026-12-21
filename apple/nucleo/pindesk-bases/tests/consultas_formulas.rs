//! `IntegracionConFormulasTest.kt` (Android b3de3505): el motor de PT3 con el
//! motor de formulas de verdad (PT4) sobre las colecciones de
//! `casos-formulas.json`. Cada calculado filtra, ordena y suma como evaluarlo
//! a mano; da igual que el contexto traiga o no la propia base.

mod comun;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use comun::{Coleccion, Juego};
use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::formulas::{Contexto, MotorDeFormulas};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_bases::servicios::Dato;

struct Prueba {
    juego: Juego,
    formulas: Arc<MotorDeFormulas>,
    motor: MotorDeConsultasColumnar,
}

impl Prueba {
    fn new() -> Prueba {
        let formulas = Arc::new(MotorDeFormulas::default());
        Prueba {
            juego: comun::cargar(),
            motor: MotorDeConsultasColumnar::default().con_formulas(formulas.clone()),
            formulas,
        }
    }

    fn planos(&self) -> &Coleccion {
        &self.juego.colecciones[0]
    }

    fn obras(&self) -> &Coleccion {
        &self.juego.colecciones[1]
    }

    fn completo(&self) -> Contexto {
        self.juego.contexto()
    }

    /// Como lo daria un llamador descuidado: `otras` y `bases` sin la propia
    /// base.
    fn sin_propia(&self, b: &IdBase) -> Contexto {
        let mut c = self.juego.contexto();
        let (o, s) = (c.otras.clone(), c.bases.clone());
        let (b1, b2) = (b.clone(), b.clone());
        c.otras = Arc::new(move |x| if x == &b1 { None } else { o(x) });
        c.bases = Arc::new(move |x| if x == &b2 { None } else { s(x) });
        c
    }

    fn q(&self, b: &Base, d: &InstantaneaFilas, v: Vista, c: &Contexto) -> ResultadoConsulta {
        let consulta = Consulta {
            base: b.clone(),
            vista: v,
            filtro_extra: None,
            busqueda: None,
        };
        self.motor.ejecutar(&consulta, d, c)
    }

    /// El valor de `p` en cada fila, evaluado directamente con PT4 y el
    /// contexto completo.
    fn a_mano(&self, col: &Coleccion, p: &Propiedad) -> BTreeMap<IdFila, Dato> {
        let comp =
            self.formulas
                .compilar_propiedad(&p.id, &col.base.propiedades, &self.juego.resolver());
        let ctx = self.completo();
        col.filas
            .filas()
            .map(|f| {
                let d = if comp.errores.is_empty() {
                    self.formulas.evaluar(&comp, f, &ctx).dato
                } else {
                    Dato::Vacio
                };
                (f.id.clone(), d)
            })
            .collect()
    }
}

fn vista(
    filtro: Option<Filtro>,
    ordenes: Vec<CriterioOrden>,
    calculos: BTreeMap<IdProp, FuncionCalculo>,
) -> Vista {
    Vista {
        id: IdVista::new("v1"),
        nombre: "Vista".into(),
        tipo: TipoVista::Tabla,
        orden: Orden::new("V"),
        filtro,
        ordenes,
        agrupar: None,
        subagrupar: None,
        visibles: Vec::new(),
        calculos,
        opciones: OpcionesVista::tabla(),
        plantilla_por_defecto: None,
        manual: BTreeMap::new(),
        borrada: None,
        resto: None,
    }
}

fn filtrada(f: Filtro) -> Vista {
    vista(Some(f), Vec::new(), BTreeMap::new())
}

fn cond(p: &IdProp, op: Operador, valor: Option<Operando>, atraves: Option<&IdProp>) -> Filtro {
    Filtro::Grupo {
        todas: true,
        hijos: vec![Filtro::Condicion {
            ruta: RutaProp {
                prop: p.clone(),
                atraves: atraves.cloned(),
            },
            op,
            valor,
        }],
    }
}

fn num(v: &str) -> Option<Operando> {
    Some(Operando::Lit(Valor::Numero(Decimal::leer(v).unwrap())))
}

fn calculados(b: &Base) -> Vec<Propiedad> {
    b.propiedades
        .iter()
        .filter(|p| p.borrada.is_none() && matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen))
        .cloned()
        .collect()
}

/// Lo que el motor toma por vacio (D6: error o vacio = vacio; una lista sin
/// nada, tambien).
fn vacio(x: &Dato) -> bool {
    match x {
        Dato::Vacio | Dato::Error(_) => true,
        Dato::Txt(t) => t.trim().is_empty(),
        Dato::Filas(f) => f.is_empty(),
        Dato::Lista(l) => l.iter().all(vacio),
        _ => false,
    }
}

fn prop_llamada<'a>(b: &'a Base, nombre: &str) -> &'a Propiedad {
    b.propiedades.iter().find(|p| p.nombre == nombre).unwrap()
}

fn ids(l: &[IdFila]) -> Vec<&str> {
    l.iter().map(IdFila::as_str).collect()
}

#[test]
fn cada_calculado_filtra_ordena_y_suma_como_evaluarlo_a_mano_con_pt4() {
    let t = Prueba::new();
    let mut numericos = 0;
    for col in &t.juego.colecciones {
        for p in calculados(&col.base) {
            let esperado = t.a_mano(col, &p);
            let llenas: BTreeSet<IdFila> = esperado
                .iter()
                .filter(|(_, d)| !vacio(d))
                .map(|(k, _)| k.clone())
                .collect();
            let r = t.q(
                &col.base,
                &col.filas,
                filtrada(cond(&p.id, Operador::NoVacio, None, None)),
                &t.completo(),
            );
            assert_eq!(
                llenas,
                r.filas().into_iter().collect::<BTreeSet<_>>(),
                "{}.{} no vacio",
                col.base.nombre,
                p.nombre
            );
            // Solo las que dan numeros (o nada) en todas las filas: orden,
            // umbral y suma.
            if llenas.is_empty()
                || esperado
                    .values()
                    .any(|d| !vacio(d) && !matches!(d, Dato::Num(_)))
            {
                continue;
            }
            numericos += 1;
            let valores: BTreeMap<IdFila, Decimal> = llenas
                .iter()
                .map(|k| match &esperado[k] {
                    Dato::Num(n) => (k.clone(), *n),
                    _ => unreachable!(),
                })
                .collect();
            let orden = t
                .q(
                    &col.base,
                    &col.filas,
                    vista(
                        None,
                        vec![CriterioOrden {
                            ruta: RutaProp::de(p.id.clone()),
                            asc: true,
                        }],
                        BTreeMap::new(),
                    ),
                    &t.completo(),
                )
                .filas();
            let delante = &orden[..llenas.len()];
            assert_eq!(
                llenas,
                delante.iter().cloned().collect::<BTreeSet<_>>(),
                "{}: las vacias van al final",
                p.nombre
            );
            let vs: Vec<Decimal> = delante.iter().map(|k| valores[k]).collect();
            let mut ordenados = vs.clone();
            ordenados.sort();
            assert_eq!(ordenados, vs, "{}: ascendente", p.nombre);

            let mut todos: Vec<Decimal> = valores.values().copied().collect();
            todos.sort();
            let umbral = todos[todos.len() / 2];
            let mayores: BTreeSet<IdFila> = t
                .q(
                    &col.base,
                    &col.filas,
                    filtrada(cond(
                        &p.id,
                        Operador::Mayor,
                        num(&umbral.texto_plano()),
                        None,
                    )),
                    &t.completo(),
                )
                .filas()
                .into_iter()
                .collect();
            let esperados: BTreeSet<IdFila> = valores
                .iter()
                .filter(|(_, v)| **v > umbral)
                .map(|(k, _)| k.clone())
                .collect();
            assert_eq!(
                esperados,
                mayores,
                "{} > {}",
                p.nombre,
                umbral.texto_plano()
            );

            let suma = t
                .q(
                    &col.base,
                    &col.filas,
                    vista(
                        None,
                        Vec::new(),
                        [(p.id.clone(), FuncionCalculo::Suma)].into(),
                    ),
                    &t.completo(),
                )
                .calculos[&p.id]
                .dato
                .clone();
            let total = valores
                .values()
                .fold(Decimal::CERO, |a, b| a.sumar(b).unwrap());
            assert_eq!(Dato::Num(total), suma, "{}: suma", p.nombre);
        }
    }
    assert!(
        numericos >= 10,
        "hay calculados numericos que probar ({numericos})"
    );
}

#[test]
fn da_igual_que_el_contexto_traiga_o_no_la_propia_base() {
    let t = Prueba::new();
    for col in &t.juego.colecciones {
        for p in calculados(&col.base) {
            let v = vista(
                Some(cond(&p.id, Operador::NoVacio, None, None)),
                vec![CriterioOrden {
                    ruta: RutaProp::de(p.id.clone()),
                    asc: false,
                }],
                [(p.id.clone(), FuncionCalculo::ContarValores)].into(),
            );
            let a = t.q(&col.base, &col.filas, v.clone(), &t.completo());
            let b = t.q(&col.base, &col.filas, v, &t.sin_propia(&col.base.id));
            assert_eq!(
                a.filas(),
                b.filas(),
                "{}.{}: filas",
                col.base.nombre,
                p.nombre
            );
            assert_eq!(
                a.calculos, b.calculos,
                "{}.{}: calculo",
                col.base.nombre, p.nombre
            );
        }
    }
    // «% hechas» resume los Subelementos (lado inverso de Padre, en la misma
    // base): Planta baja tiene dos, uno hecho.
    let pl = t.planos();
    let pct = prop_llamada(&pl.base, "% hechas");
    let r = t.q(
        &pl.base,
        &pl.filas,
        filtrada(cond(&pct.id, Operador::Igual, num("50"), None)),
        &t.sin_propia(&pl.base.id),
    );
    assert_eq!(vec!["f1"], ids(&r.filas()));
}

#[test]
fn resumen_con_filtro_por_filtrar_filas() {
    let t = Prueba::new();
    let ob = t.obras();
    let sin_hacer = prop_llamada(&ob.base, "Sin hacer").clone();
    let esperado = t.a_mano(ob, &sin_hacer);
    assert_eq!(
        Some(&Dato::Num(Decimal::UNO)),
        esperado.get(&IdFila::new("o1"))
    );
    let r = t.q(
        &ob.base,
        &ob.filas,
        filtrada(cond(&sin_hacer.id, Operador::Mayor, num("0"), None)),
        &t.completo(),
    );
    assert_eq!(vec!["o1"], ids(&r.filas()));
    let total = t.q(
        &ob.base,
        &ob.filas,
        vista(
            None,
            Vec::new(),
            [(sin_hacer.id.clone(), FuncionCalculo::Suma)].into(),
        ),
        &t.completo(),
    );
    assert_eq!(Dato::Num(Decimal::UNO), total.calculos[&sin_hacer.id].dato);
}

#[test]
fn formula_y_resumen_de_la_otra_base_a_traves_de_la_relacion() {
    let t = Prueba::new();
    let (pl, ob) = (t.planos(), t.obras());
    let obra = prop_llamada(&pl.base, "Obra").id.clone();
    let doble = prop_llamada(&ob.base, "Doble").id.clone();
    let hojas = prop_llamada(&ob.base, "Hojas totales").id.clone();
    // Edificio Norte: presupuesto 150.000 (doble 300.000), con Planta baja
    // (12 hojas) y Planta primera (8).
    assert_eq!(
        vec!["f1", "f2"],
        ids(&t
            .q(
                &pl.base,
                &pl.filas,
                filtrada(cond(&doble, Operador::Mayor, num("200000"), Some(&obra))),
                &t.completo()
            )
            .filas())
    );
    assert_eq!(
        vec!["f1", "f2"],
        ids(&t
            .q(
                &pl.base,
                &pl.filas,
                filtrada(cond(&hojas, Operador::Igual, num("20"), Some(&obra))),
                &t.sin_propia(&pl.base.id)
            )
            .filas())
    );
    // Descendente por Obra.Doble: los dos de Edificio Norte (empate: por
    // antiguedad), Cubierta (Nave Sur, 160.001) y al final el plano sin obra.
    let v = vista(
        None,
        vec![CriterioOrden {
            ruta: RutaProp {
                prop: doble.clone(),
                atraves: Some(obra.clone()),
            },
            asc: false,
        }],
        BTreeMap::new(),
    );
    assert_eq!(
        vec!["f1", "f2", "f3", "f4"],
        ids(&t.q(&pl.base, &pl.filas, v, &t.completo()).filas())
    );
    let entre = Some(Operando::Rango(
        Valor::Numero(Decimal::de_entero(100_000)),
        Valor::Numero(Decimal::de_entero(200_000)),
    ));
    assert_eq!(
        vec!["f3"],
        ids(&t
            .q(
                &pl.base,
                &pl.filas,
                filtrada(cond(&doble, Operador::Entre, entre, Some(&obra))),
                &t.completo()
            )
            .filas())
    );
}

#[test]
fn una_formula_sobre_los_subelementos_ordena_la_vista() {
    let t = Prueba::new();
    let pl = t.planos();
    // Una propiedad nueva en Planos: cuantos subelementos tiene cada plano
    // (relacion con la misma base).
    let nueva = Propiedad::nueva(
        IdProp::new("nsub"),
        "Nº de subelementos",
        TipoProp::Formula,
        ConfigProp::Formula {
            fuente: "contar([Subelementos])".into(),
        },
        Orden::new("Z"),
    );
    let mut base = (*pl.base).clone();
    base.propiedades.push(nueva.clone());
    let v = vista(
        Some(cond(&nueva.id, Operador::Mayor, num("0"), None)),
        Vec::new(),
        [(nueva.id.clone(), FuncionCalculo::Suma)].into(),
    );
    for c in [t.completo(), t.sin_propia(&base.id)] {
        let r = t.q(&base, &pl.filas, v.clone(), &c);
        assert_eq!(vec!["f1"], ids(&r.filas()));
        assert_eq!(Dato::Num(Decimal::de_entero(2)), r.calculos[&nueva.id].dato);
    }
}
