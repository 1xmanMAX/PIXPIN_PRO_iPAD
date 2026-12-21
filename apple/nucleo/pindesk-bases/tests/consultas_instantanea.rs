//! `InstantaneaColumnarTest.kt` (Android b3de3505): la instantanea columnar
//! cumple el contrato de la de filas (la referencia de abajo es la antigua
//! `InstantaneaFilas` del PC: lista en orden de antiguedad), sus cambios
//! incrementales dan lo mismo que reconstruirla y no tocan la anterior.

mod sinteticas;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use sinteticas::{Rng, p};

/// La referencia: la lista ordenada de antes (con las filas compartidas,
/// para que la prueba no se pase el tiempo copiandolas).
#[derive(Clone)]
struct Ref {
    version: i64,
    filas: Vec<Rc<Fila>>,
}

impl Ref {
    fn de(filas: Vec<Fila>, version: i64) -> Ref {
        Ref::de_compartidas(filas.into_iter().map(Rc::new).collect(), version)
    }

    fn de_compartidas(mut filas: Vec<Rc<Fila>>, version: i64) -> Ref {
        filas.sort_by(|a, b| Fila::por_antiguedad(a, b));
        Ref { version, filas }
    }

    fn con(&self, cambiadas: &[Fila], quitadas: &BTreeSet<IdFila>) -> Ref {
        let mut nuevas: Vec<Rc<Fila>> = self
            .filas
            .iter()
            .filter(|f| !quitadas.contains(&f.id))
            .cloned()
            .collect();
        for f in cambiadas {
            if quitadas.contains(&f.id) {
                continue;
            }
            match nuevas.iter_mut().find(|x| x.id == f.id) {
                Some(x) => *x = Rc::new(f.clone()),
                None => nuevas.push(Rc::new(f.clone())),
            }
        }
        Ref::de_compartidas(nuevas, self.version + 1)
    }

    fn ids(&self) -> Vec<IdFila> {
        self.filas.iter().map(|f| f.id.clone()).collect()
    }

    fn filas(&self) -> Vec<Fila> {
        self.filas.iter().map(|f| (**f).clone()).collect()
    }
}

/// El contrato: mismas filas, en el mismo orden, con los mismos indices.
/// `completo` = compara tambien el contenido de cada fila.
fn mismo_contrato(a: &InstantaneaFilas, b: &Ref, completo: bool) {
    assert_eq!(b.filas.len(), a.tamano());
    assert_eq!(b.ids(), a.ids());
    for (i, f) in b.filas.iter().enumerate() {
        assert_eq!(i as i64, a.indice(&f.id));
        if completo {
            assert_eq!(&**f, a.fila_en(i));
            assert_eq!(Some(&**f), a.fila(&f.id));
        }
    }
    if completo {
        assert!(a.filas().eq(b.filas.iter().map(|f| &**f)));
    }
}

fn cr(prop: &str, asc: bool) -> CriterioOrden {
    CriterioOrden {
        ruta: RutaProp::de(p(prop)),
        asc,
    }
}

fn c(prop: &str, op: Operador, v: Option<Operando>) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(p(prop)),
        op,
        valor: v,
    }
}

/// Consultas que tocan todas las familias de columna.
fn consultas() -> Vec<Vista> {
    use Operador::*;
    vec![
        sinteticas::vista(
            Some(Filtro::Grupo {
                todas: true,
                hijos: vec![
                    c(
                        "nu1",
                        Mayor,
                        Some(Operando::Lit(Valor::Numero(Decimal::de_entero(100)))),
                    ),
                    c(
                        "est",
                        NoEs,
                        Some(Operando::Lit(Valor::Opcion(IdOpcion::new("e2")))),
                    ),
                ],
            }),
            vec![cr("tit", true)],
            None,
            None,
            [(p("nu1"), FuncionCalculo::Suma)].into(),
        ),
        sinteticas::vista(
            Some(Filtro::Grupo {
                todas: false,
                hijos: vec![
                    c("tx1", Contiene, Some(Operando::Texto("planta".into()))),
                    c("ca1", Marcada, None),
                    c(
                        "mu1",
                        Contiene,
                        Some(Operando::Lista(vec![Valor::Opcion(IdOpcion::new("m2"))])),
                    ),
                ],
            }),
            vec![cr("fe1", false), cr("se1", true)],
            Some(Agrupacion::de(RutaProp::de(p("mu1")))),
            None,
            BTreeMap::new(),
        ),
        sinteticas::vista(
            Some(Filtro::Grupo {
                todas: true,
                hijos: vec![
                    c(
                        "fe3",
                        Relativa,
                        Some(Operando::FechaRel(RelativaFecha::EsteMes, 1)),
                    ),
                    c("tel", NoVacio, None),
                ],
            }),
            vec![cr("nu2", true)],
            Some(Agrupacion {
                por: PorGrupo::Semana,
                ..Agrupacion::de(RutaProp::de(p("fe2")))
            }),
            None,
            BTreeMap::new(),
        ),
    ]
}

type Resultados = Vec<(usize, String, Vec<IdFila>)>;

fn resultados(d: &InstantaneaFilas) -> Resultados {
    let base = sinteticas::esquema();
    let ctx = sinteticas::contexto();
    let m = MotorDeConsultasColumnar::default();
    consultas()
        .into_iter()
        .map(|v| {
            let mut q = Consulta {
                base: base.clone(),
                vista: v,
                filtro_extra: None,
                busqueda: None,
            };
            let r = m.ejecutar(&q, d, &ctx);
            q.busqueda = Some("planta viga".into());
            let b = m.ejecutar(&q, d, &ctx);
            (
                r.coinciden,
                format!("{:?}{:?}", r.grupos, r.calculos),
                b.filas(),
            )
        })
        .collect()
}

#[test]
fn cumple_el_contrato_aunque_la_entrada_llegue_barajada() {
    let filas = sinteticas::filas(700, 7, false);
    let r = Ref::de(filas.clone(), 0);
    let mut barajadas = filas;
    Rng::new(3).barajar(&mut barajadas);
    mismo_contrato(
        &InstantaneaFilas::de(sinteticas::base_id(), barajadas, 0),
        &r,
        true,
    );
    let vacia = InstantaneaFilas::de(sinteticas::base_id(), Vec::new(), 0);
    assert_eq!(0, vacia.tamano());
    assert_eq!(None, vacia.fila(&IdFila::new("nada")));
    assert_eq!(-1, vacia.indice(&IdFila::new("nada")));
}

#[test]
fn trescientos_cambios_incrementales_dan_lo_mismo_que_reconstruir_y_no_tocan_la_anterior() {
    let id = sinteticas::base_id();
    let mut r = Rng::new(42);
    let filas = sinteticas::filas(1500, 5, false);
    let extra: Vec<Fila> = sinteticas::filas(2000, 9, false).split_off(1500); // otras filas para «altas»
    let mut col = InstantaneaFilas::de(id.clone(), filas.clone(), 10);
    let mut referencia = Ref::de(filas, 10);
    resultados(&col); // construye las columnas: los cambios tienen que parchearlas
    let mut siguiente = 0;
    for paso in 0..300 {
        let mut cambiadas = Vec::new();
        let mut quitadas = BTreeSet::new();
        let vivas = &referencia.filas;
        match r.n(6) {
            0 | 1 => {
                // editar valores
                for _ in 0..1 + r.n(3) {
                    let mut f = (**r.de(vivas)).clone();
                    f.valores.insert(
                        p("nu1"),
                        Valor::Numero(Decimal::de_entero(r.n(1000) as i64)),
                    );
                    f.valores.remove(&p("tx1"));
                    f.valores.insert(
                        p("est"),
                        Valor::Opcion(IdOpcion::new(format!("e{}", r.n(6)))),
                    );
                    cambiadas.push(f);
                }
            }
            2 => {
                // alta reciente
                let mut f = extra[siguiente % extra.len()].clone();
                siguiente += 1;
                f.id = IdFila::new(format!("n{paso:05}"));
                cambiadas.push(f);
            }
            3 => {
                // alta con marca antigua (llega por sincronizacion): va en medio
                let mut f = extra[siguiente % extra.len()].clone();
                siguiente += 1;
                f.id = IdFila::new(format!("v{paso:05}"));
                f.meta.creado = r.de(vivas).meta.creado + 1;
                cambiadas.push(f);
            }
            4 => {
                for _ in 0..1 + r.n(4) {
                    quitadas.insert(r.de(vivas).id.clone());
                }
            }
            _ => {
                // cambia la marca
                let mut f = (**r.de(vivas)).clone();
                f.meta.creado -= 3_600_000;
                cambiadas.push(f);
            }
        }
        let antes = col.clone();
        let ids_antes = antes.ids();
        let res_antes = (paso % 50 == 0).then(|| resultados(&antes));
        col = col.con(&cambiadas, &quitadas);
        referencia = referencia.con(&cambiadas, &quitadas);
        assert_eq!(antes.version + 1, col.version);
        assert_eq!(ids_antes, antes.ids(), "la anterior no cambia");
        if let Some(x) = res_antes {
            assert_eq!(x, resultados(&antes), "la anterior da lo mismo");
        }
        mismo_contrato(&col, &referencia, paso % 10 == 0);
        if paso % 25 == 0 {
            let reconstruida = InstantaneaFilas::de(id.clone(), referencia.filas(), 0);
            assert_eq!(
                resultados(&reconstruida),
                resultados(&col),
                "paso {paso}: parcheada = reconstruida"
            );
        }
    }
    let reconstruida = InstantaneaFilas::de(id, referencia.filas(), 0);
    assert_eq!(resultados(&reconstruida), resultados(&col));
}

#[test]
fn quitar_muchas_filas_compacta_y_sigue_dando_lo_mismo() {
    let id = sinteticas::base_id();
    let filas = sinteticas::filas(1200, 7, false);
    let col = InstantaneaFilas::de(id.clone(), filas.clone(), 0);
    resultados(&col);
    let fuera: BTreeSet<IdFila> = filas
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 3 != 0)
        .map(|(_, f)| f.id.clone())
        .collect();
    let c2 = col.con(&[], &fuera);
    assert_eq!(filas.len() - fuera.len(), c2.tamano());
    assert_eq!(c2.tamano(), c2.huecos_totales()); // compactada: sin huecos vacios
    let quedan: Vec<Fila> = filas
        .into_iter()
        .filter(|f| !fuera.contains(&f.id))
        .collect();
    assert_eq!(
        resultados(&InstantaneaFilas::de(id, quedan, 0)),
        resultados(&c2)
    );
}

#[test]
fn relacion_inversa() {
    let filas = sinteticas::filas(300, 7, false);
    let col = InstantaneaFilas::de(sinteticas::base_id(), filas.clone(), 0);
    let inv = col.relacion_inversa(&p("re1"));
    for (destino, posiciones) in inv.iter() {
        assert!(!posiciones.is_empty());
        for &i in posiciones {
            match col.fila_en(i).valores.get(&p("re1")) {
                Some(Valor::Relacion(l)) => assert!(l.contains(destino)),
                otro => panic!("{otro:?}"),
            }
        }
    }
    let total: usize = filas
        .iter()
        .map(|f| match f.valores.get(&p("re1")) {
            Some(Valor::Relacion(l)) => l.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(total, inv.values().map(Vec::len).sum::<usize>());
    // Se guarda: la segunda vez es la misma.
    assert!(std::sync::Arc::ptr_eq(
        &inv,
        &col.relacion_inversa(&p("re1"))
    ));
}

#[test]
fn calentar_construye_las_columnas_y_los_cambios_las_mantienen() {
    let b = sinteticas::esquema();
    let col = InstantaneaFilas::de(b.id.clone(), sinteticas::filas(500, 1, false), 0);
    assert_eq!(0, col.columnas_construidas());
    for x in b.vivas() {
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
    let n = col.columnas_construidas();
    assert!(n >= 30, "{n}");
    let mut f = col.fila_en(10).clone();
    f.valores
        .insert(p("nu1"), Valor::Numero(Decimal::de_entero(7)));
    let c2 = col.con(&[f], &BTreeSet::new());
    assert_eq!(n, c2.columnas_construidas());
}
