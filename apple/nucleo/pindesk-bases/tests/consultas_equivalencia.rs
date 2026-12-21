//! `EquivalenciaConSencilloTest.kt` (Android b3de3505): 400 consultas
//! aleatorias (semilla fija) sobre 600 filas sinteticas dan lo mismo en el
//! motor de PT3 (por la ruta rapida y por la generica) que en el de
//! referencia. Las filas son «sencillas»: solo valores en los que los dos
//! motores tienen la misma semantica.

mod sinteticas;

use std::collections::{BTreeMap, BTreeSet};

use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Instante};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use sinteticas::{Rng, p};

fn texto(r: &mut Rng) -> Operando {
    Operando::Texto(
        r.de(&[
            "a",
            "plan",
            "HORMIGÓN",
            "ción",
            "E-1",
            "nota 1",
            "viga",
            "@ejemplo",
            "pdf",
            "zz",
        ])
        .to_string(),
    )
}

fn num(r: &mut Rng) -> Valor {
    let c = r.entre(-600, 5200);
    Valor::Numero(Decimal::nuevo(c as i128, r.n(3) as i32))
}

fn dia(r: &mut Rng) -> Valor {
    Valor::fecha(Instante::dia(
        Dia::nuevo(2026, 11, 1).unwrap().mas_dias(r.entre(0, 90)),
    ))
}

fn ops(r: &mut Rng, pre: &str, n: usize) -> Operando {
    let k = 1 + r.n(3);
    Operando::Lista(
        (0..k)
            .map(|_| Valor::Opcion(IdOpcion::new(format!("{pre}{}", r.n(n)))))
            .collect(),
    )
}

fn persona(r: &mut Rng) -> Valor {
    let n = *r.de(&["Lucía R.", "Marcos T.", "Irene P.", "Óscar M."]);
    Valor::Personas(vec![RefPersona::nueva(&format!("nom:{n}"), n)])
}

fn c(prop: &str, op: Operador, valor: Option<Operando>) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(p(prop)),
        op,
        valor,
    }
}

fn cond(r: &mut Rng) -> Filtro {
    use Operador::*;
    match r.n(14) {
        0 | 1 => {
            let prop = *r.de(&["tit", "tx1", "tx2", "url", "cor"]);
            let op = *r.de(&[
                Es, NoEs, Contiene, NoContiene, Empieza, Termina, Vacio, NoVacio,
            ]);
            c(prop, op, Some(texto(r)))
        }
        2 => {
            let op = *r.de(&[Contiene, NoContiene, Vacio]);
            c("tel", op, Some(Operando::Texto(format!("6{}", r.n(10)))))
        }
        3 | 4 => {
            let op = *r.de(&[
                Igual, Distinto, Mayor, MayorIgual, Menor, MenorIgual, Entre, Vacio, NoVacio,
            ]);
            let prop = *r.de(&["nu1", "nu2", "nu3", "nu4", "nu5", "ide"]);
            let v = if op == Entre {
                Operando::Rango(num(r), num(r))
            } else {
                Operando::Lit(num(r))
            };
            c(prop, op, Some(v))
        }
        5 => {
            let (id, pre, n) = *r.de(&[("se1", "s", 5), ("se2", "t", 3), ("se3", "w", 8)]);
            let op = *r.de(&[Es, NoEs, AlgunaDe, NingunaDe, Vacio, NoVacio]);
            let v = if op == Es || op == NoEs {
                Operando::Lit(Valor::Opcion(IdOpcion::new(format!("{pre}{}", r.n(n)))))
            } else {
                ops(r, pre, n)
            };
            c(id, op, Some(v))
        }
        6 => {
            if r.si() {
                c(
                    "est",
                    GrupoEs,
                    Some(Operando::Grupo(*r.de(GrupoEstado::TODOS))),
                )
            } else {
                let op = *r.de(&[Es, NoEs, NingunaDe]);
                c("est", op, Some(ops(r, "e", 6)))
            }
        }
        7 => {
            let prop = if r.si() { "mu1" } else { "mu2" };
            let op = *r.de(&[Contiene, NoContiene, TodasDe, Vacio, NoVacio]);
            let pre = if r.si() { "m" } else { "n" };
            c(prop, op, Some(ops(r, pre, 4)))
        }
        8 | 9 => {
            let op = *r.de(&[
                Es, NoEs, Antes, Despues, EnOAntes, EnODespues, Entre, Relativa, Vacio,
            ]);
            let v = match op {
                Entre => Operando::Rango(dia(r), dia(r)),
                Relativa => Operando::FechaRel(*r.de(RelativaFecha::TODOS), r.entre(1, 6) as i32),
                _ => {
                    if r.n(4) == 0 {
                        Operando::FechaRel(*r.de(RelativaFecha::TODOS), 3)
                    } else {
                        Operando::Lit(dia(r))
                    }
                }
            };
            let prop = *r.de(&["fe1", "fe2", "fe3", "cre"]);
            c(prop, op, Some(v))
        }
        10 => {
            let prop = if r.si() { "pe1" } else { "pe2" };
            let op = *r.de(&[Contiene, NoContiene, SoyYo, Vacio]);
            c(prop, op, Some(Operando::Lit(persona(r))))
        }
        11 => {
            let prop = *r.de(&["ca1", "ca2", "ca3", "arc"]);
            let mut op = *r.de(&[Marcada, NoMarcada, Vacio, NoVacio]);
            if r.n(4) == 0 {
                op = NoVacio;
            }
            if prop == "arc" && op != Vacio {
                op = NoVacio;
            }
            c(prop, op, None)
        }
        12 => {
            let op = *r.de(&[Contiene, NoContiene, Vacio, NoVacio]);
            let id = IdFila::new(format!("ob{:04}", r.n(40)));
            c("re1", op, Some(Operando::Lit(Valor::Relacion([id].into()))))
        }
        _ => {
            let op = *r.de(&[Mayor, Menor, Vacio]);
            Filtro::Condicion {
                ruta: RutaProp {
                    prop: p("onum"),
                    atraves: Some(p("re1")),
                },
                op,
                valor: Some(Operando::Lit(Valor::Numero(Decimal::de_entero(
                    r.n(40_000) as i64,
                )))),
            }
        }
    }
}

fn filtro(r: &mut Rng, nivel: u32) -> Filtro {
    let todas = r.si();
    let k = if nivel == 1 { 1 + r.n(3) } else { r.n(4) };
    let hijos = (0..k)
        .map(|_| {
            if nivel < 3 && r.n(4) == 0 {
                filtro(r, nivel + 1)
            } else {
                cond(r)
            }
        })
        .collect();
    Filtro::Grupo { todas, hijos }
}

fn agr(prop: &str) -> Agrupacion {
    Agrupacion::de(RutaProp::de(p(prop)))
}

fn agrupacion(r: &mut Rng) -> Agrupacion {
    match r.n(9) {
        0 => agr("se1"),
        1 => Agrupacion {
            por: if r.si() {
                PorGrupo::GrupoEstado
            } else {
                PorGrupo::Valor
            },
            ocultar_vacios: r.si(),
            ..agr("est")
        },
        2 => Agrupacion {
            orden_manual: if r.si() {
                vec!["m3".into(), "m1".into()]
            } else {
                Vec::new()
            },
            ..agr("mu1")
        },
        3 => agr("pe2"),
        4 => agr("ca1"),
        5 => Agrupacion {
            por: PorGrupo::Rango,
            paso: Some(Decimal::de_entero(1000)),
            ..agr("nu1")
        },
        6 => Agrupacion {
            por: *r.de(&[
                PorGrupo::Dia,
                PorGrupo::Semana,
                PorGrupo::Mes,
                PorGrupo::Anio,
            ]),
            ..agr("fe1")
        },
        7 => Agrupacion {
            por: PorGrupo::Dia,
            ..agr("cre")
        },
        _ => Agrupacion {
            ocultar_vacios: true,
            ..agr("se2")
        },
    }
}

fn plano(gs: &[GrupoResultado], sangria: &str, out: &mut Vec<String>) {
    for g in gs {
        let filas: Vec<&str> = g.filas.iter().map(|f| f.as_str()).collect();
        let calc: Vec<String> = g
            .calculos
            .iter()
            .map(|(k, v)| format!("{k:?}={v:?}"))
            .collect();
        out.push(format!(
            "{sangria}[{}|{}|{}|{}]",
            g.clave,
            g.etiqueta,
            filas.join(","),
            calc.join(", ")
        ));
        plano(&g.subgrupos, &format!("{sangria}  "), out);
    }
}

fn comparar(a: &ResultadoConsulta, b: &ResultadoConsulta, que: &str) {
    assert_eq!(a.total, b.total, "{que}: total");
    assert_eq!(a.coinciden, b.coinciden, "{que}: coinciden");
    let (mut x, mut y) = (Vec::new(), Vec::new());
    plano(&a.grupos, "", &mut x);
    plano(&b.grupos, "", &mut y);
    assert_eq!(x.join("\n"), y.join("\n"), "{que}: grupos");
    assert_eq!(a.calculos, b.calculos, "{que}: calculos");
    let avisos = |r: &ResultadoConsulta| {
        r.avisos
            .iter()
            .map(|a| (format!("{:?}", a.codigo), a.prop.clone()))
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(avisos(a), avisos(b), "{que}: avisos");
}

#[test]
fn cuatrocientas_consultas_aleatorias_dan_lo_mismo_que_el_motor_de_referencia() {
    let base = sinteticas::esquema();
    let filas = sinteticas::filas(600, 11, true);
    let ctx = sinteticas::contexto();
    let datos = InstantaneaFilas::de(base.id.clone(), filas, 0);
    let sencillo = MotorDeConsultasSencillo::default();
    let motores = [
        MotorDeConsultasColumnar::default(),
        MotorDeConsultasColumnar::default().sin_ruta_rapida(),
    ];
    let ordenables = [
        "tit", "tx1", "nu1", "nu2", "nu5", "se1", "se3", "est", "mu1", "fe1", "fe2", "fe3", "pe1",
        "pe2", "ca1", "arc", "tel", "ide", "cre", "url",
    ];
    use FuncionCalculo::*;
    let calculables: Vec<(&str, Vec<FuncionCalculo>)> = vec![
        (
            "tit",
            vec![Contar, ContarValores, ContarVacias, PctVacias, Distintos],
        ),
        (
            "nu1",
            vec![Suma, Media, Mediana, Min, Max, Rango, PctNoVacias],
        ),
        ("nu2", vec![Media, Suma]),
        ("est", vec![PctGrupoHecho, Distintos]),
        ("mu1", vec![Distintos, ContarValores]),
        ("ca1", vec![Marcadas, PctMarcadas]),
        ("fe2", vec![MasTemprana, MasTardia, Rango, Min, Max]),
        ("pe2", vec![Distintos]),
    ];
    let mut r = Rng::new(2026);
    let mut con_filas = 0;
    for n in 0..400 {
        let k = r.n(4);
        let ordenes: Vec<CriterioOrden> = (0..k)
            .map(|_| CriterioOrden {
                ruta: RutaProp::de(p(r.de(&ordenables))),
                asc: r.si(),
            })
            .collect();
        let agrupar = (r.n(3) > 0).then(|| agrupacion(&mut r));
        let sub = (agrupar.is_some() && r.n(3) == 0).then(|| agrupacion(&mut r));
        let mut idx: Vec<usize> = (0..calculables.len()).collect();
        r.barajar(&mut idx);
        let k = r.n(4);
        let calculos: BTreeMap<IdProp, FuncionCalculo> = idx[..k]
            .iter()
            .map(|&i| (p(calculables[i].0), *r.de(&calculables[i].1)))
            .collect();
        let f = filtro(&mut r, 1);
        let v = sinteticas::vista(Some(f), ordenes, agrupar, sub, calculos);
        let c = Consulta {
            base: base.clone(),
            vista: v,
            filtro_extra: None,
            busqueda: None,
        };
        let esperado = sencillo.ejecutar(&c, &datos, &ctx);
        if esperado.coinciden > 0 {
            con_filas += 1;
        }
        for m in &motores {
            let obtenido = m.ejecutar(&c, &datos, &ctx);
            comparar(
                &esperado,
                &obtenido,
                &format!("consulta {n} (rapido={}) {:?}", m.rapido, c.vista),
            );
        }
    }
    // Que el filtro aleatorio no lo deje todo vacio.
    assert!(con_filas > 150, "consultas con alguna fila: {con_filas}");
}
