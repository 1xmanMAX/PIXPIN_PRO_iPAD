//! PT6d: `AgrupadorDeGraficoTest` de Android (el grafico sin pintar).

use std::collections::BTreeMap;

use pindesk_bases::consultas::{GrupoResultado, ResultadoConsulta};
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Instante};
use pindesk_bases::formateador::Formateador;
use pindesk_bases::interfaz::grafico::*;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{InstantaneaFilas, Muestras};
use pindesk_bases::servicios::{Dato, ValorCalculado};

fn num(n: i64) -> Decimal {
    Decimal::de_entero(n)
}

fn fila(b: &Base, id: &str, v: Vec<(IdProp, Valor)>) -> Fila {
    Fila::nueva(
        IdFila::new(id),
        b.id.clone(),
        v.into_iter().collect(),
        Vec::new(),
        MetaFila::simple(0, 0, None, None, "c"),
    )
}

fn op(id: &str) -> Valor {
    Valor::Opcion(IdOpcion::new(id))
}

fn grafico(eje: IdProp, valor: FuncionCalculo, de: Option<IdProp>) -> OpcionesVista {
    OpcionesVista::Grafico {
        forma: FormaGrafico::Barras,
        eje: RutaProp::de(eje),
        valor,
        de,
    }
}

struct Caso {
    base: Base,
    filas: InstantaneaFilas,
    ids: Vec<IdFila>,
    fmt: Formateador,
}

impl Caso {
    fn new(fs: Vec<Fila>) -> Caso {
        let base = Muestras::registro_de_planos(None);
        let ids = fs.iter().map(|f| f.id.clone()).collect();
        Caso {
            filas: InstantaneaFilas::de(base.id.clone(), fs, 1),
            base,
            ids,
            fmt: Formateador::default(),
        }
    }
    fn agrupar(&self, o: &OpcionesVista, a: Option<&Agrupacion>) -> DatosDeGrafico {
        let cx = Contexto {
            base: &self.base,
            filas: &self.filas,
            fmt: &self.fmt,
            hoy: Dia::nuevo(2026, 5, 1).unwrap(),
            desfase_ms: 0,
        };
        agrupar(&cx, o, &self.ids, a, None, &BTreeMap::new())
    }
}

fn caso_de_planos() -> Caso {
    let b = Muestras::registro_de_planos(None);
    let d = Muestras::disciplina();
    let h = Muestras::hojas();
    Caso::new(vec![
        fila(
            &b,
            "a",
            vec![(d.clone(), op("arq")), (h.clone(), Valor::Numero(num(4)))],
        ),
        fila(
            &b,
            "b",
            vec![(d.clone(), op("arq")), (h.clone(), Valor::Numero(num(6)))],
        ),
        fila(
            &b,
            "c",
            vec![(d.clone(), op("ins")), (h.clone(), Valor::Numero(num(1)))],
        ),
        fila(&b, "d", vec![]),
    ])
}

#[test]
fn las_opciones_van_todas_y_en_su_orden_con_vacio_al_final() {
    let c = caso_de_planos();
    let g = c.agrupar(
        &grafico(Muestras::disciplina(), FuncionCalculo::Contar, None),
        None,
    );
    let claves: Vec<&str> = g.categorias.iter().map(|c| c.clave.as_str()).collect();
    assert_eq!(claves, ["arq", "est", "ins", GrupoResultado::CLAVE_VACIO]);
    let valores: Vec<Decimal> = g.categorias.iter().map(|c| c.valor.unwrap()).collect();
    assert_eq!(valores, [num(2), num(0), num(1), num(1)]);
    assert_eq!(g.categorias[0].color, Color::Azul);
    assert!(g.categorias[3].vacia);
    assert_eq!(g.categorias[3].color, Color::Gris);
    assert_eq!(g.maximo, num(2));
    assert_eq!(g.suma, Some(num(4)));
    assert_eq!(g.porcentaje(&g.categorias[0]), Decimal::leer("50.0"));
}

#[test]
fn suma_y_media_de_una_propiedad_numerica() {
    let c = caso_de_planos();
    let g = c.agrupar(
        &grafico(
            Muestras::disciplina(),
            FuncionCalculo::Suma,
            Some(Muestras::hojas()),
        ),
        None,
    );
    assert_eq!(g.funcion, FuncionCalculo::Suma);
    assert_eq!(g.categorias[0].valor, Some(num(10)));
    assert_eq!(g.categorias[1].valor, Some(num(0)));
    let m = c.agrupar(
        &grafico(
            Muestras::disciplina(),
            FuncionCalculo::Media,
            Some(Muestras::hojas()),
        ),
        None,
    );
    assert_eq!(m.categorias[0].valor, Some(num(5)));
    // La media de nada no tiene dato, y las medias no se suman.
    assert_eq!(m.categorias[1].valor, None);
    assert_eq!(m.suma, None);
}

#[test]
fn sin_propiedad_numerica_cuenta() {
    let c = caso_de_planos();
    let g = c.agrupar(
        &grafico(Muestras::disciplina(), FuncionCalculo::Suma, None),
        None,
    );
    assert_eq!(g.funcion, FuncionCalculo::Contar);
}

#[test]
fn casilla_si_y_no() {
    let b = Muestras::registro_de_planos(None);
    let r = Muestras::revisada();
    let c = Caso::new(vec![
        fila(&b, "a", vec![(r.clone(), Valor::Casilla(true))]),
        fila(&b, "b", vec![]),
        fila(&b, "c", vec![(r.clone(), Valor::Casilla(false))]),
    ]);
    let g = c.agrupar(&grafico(r, FuncionCalculo::Contar, None), None);
    let v: Vec<(&str, Decimal)> = g
        .categorias
        .iter()
        .map(|c| (c.clave.as_str(), c.valor.unwrap()))
        .collect();
    assert_eq!(v, [("si", num(1)), ("no", num(2))]);
}

#[test]
fn fechas_por_mes_en_orden_y_multi_cuenta_en_cada_una() {
    let b = Muestras::registro_de_planos(None);
    let e = Muestras::entrega();
    let et = Muestras::etiquetas();
    let fecha = |s: &str| Valor::fecha(Instante::dia(Dia::leer(s).unwrap()));
    let c = Caso::new(vec![
        fila(
            &b,
            "a",
            vec![
                (e.clone(), fecha("2026-03-10")),
                (et.clone(), Valor::opciones(["urg", "cli"])),
            ],
        ),
        fila(&b, "b", vec![(e.clone(), fecha("2026-01-02"))]),
        fila(&b, "c", vec![(e.clone(), fecha("2026-03-30"))]),
    ]);
    let g = c.agrupar(&grafico(e, FuncionCalculo::Contar, None), None);
    let v: Vec<(&str, Decimal)> = g
        .categorias
        .iter()
        .map(|c| (c.clave.as_str(), c.valor.unwrap()))
        .collect();
    assert_eq!(v, [("m:2026-1", num(1)), ("m:2026-3", num(2))]);
    // Colores de la paleta para lo que no son opciones.
    assert_eq!(g.categorias[0].color, PALETA[0]);
    assert_eq!(g.categorias[1].color, PALETA[1]);
    let m = c.agrupar(&grafico(et, FuncionCalculo::Contar, None), None);
    let v: Vec<Decimal> = m.categorias.iter().map(|c| c.valor.unwrap()).collect();
    assert_eq!(v, [num(1), num(1), num(2)]);
}

#[test]
fn numeros_por_rango() {
    let b = Muestras::registro_de_planos(None);
    let h = Muestras::hojas();
    let c = Caso::new(
        [3, 12, 17, 25]
            .iter()
            .map(|n| {
                fila(
                    &b,
                    &format!("f{n}"),
                    vec![(h.clone(), Valor::Numero(num(*n)))],
                )
            })
            .collect(),
    );
    let mut a = Agrupacion::de(RutaProp::de(h.clone()));
    a.por = PorGrupo::Rango;
    a.paso = Some(num(10));
    let g = c.agrupar(&grafico(h, FuncionCalculo::Contar, None), Some(&a));
    let v: Vec<(&str, Decimal)> = g
        .categorias
        .iter()
        .map(|c| (c.clave.as_str(), c.valor.unwrap()))
        .collect();
    assert_eq!(v, [("r:0", num(1)), ("r:1", num(2)), ("r:2", num(1))]);
}

#[test]
fn mas_de_veinte_se_juntan_en_otros() {
    let b = Muestras::registro_de_planos(None);
    let h = Muestras::hojas();
    let c = Caso::new(
        (0..30)
            .map(|n| {
                fila(
                    &b,
                    &format!("f{n}"),
                    vec![(h.clone(), Valor::Numero(num(n)))],
                )
            })
            .collect(),
    );
    let g = c.agrupar(&grafico(h, FuncionCalculo::Contar, None), None);
    assert_eq!(g.categorias.len(), MAXIMO);
    let otros = g.categorias.last().unwrap();
    assert!(otros.otros);
    assert_eq!(otros.filas.len(), 11);
    assert_eq!(otros.color, Color::Gris);
}

#[test]
fn con_los_grupos_y_calculos_del_motor() {
    let c = caso_de_planos();
    let d = Muestras::disciplina();
    let h = Muestras::hojas();
    let grupo = |clave: &str, etiqueta: &str, filas: &[&str], suma: Option<i64>| GrupoResultado {
        clave: clave.into(),
        etiqueta: etiqueta.into(),
        filas: filas.iter().map(|f| IdFila::new(*f)).collect(),
        subgrupos: Vec::new(),
        calculos: suma
            .map(|s| {
                (
                    h.clone(),
                    ValorCalculado {
                        dato: Dato::Num(num(s)),
                        texto: s.to_string(),
                    },
                )
            })
            .into_iter()
            .collect(),
    };
    let mut r = ResultadoConsulta::vacio();
    r.grupos = vec![
        grupo("arq", "Arquitectura", &["a", "b"], Some(10)),
        grupo(GrupoResultado::CLAVE_VACIO, "Vacío", &["d"], None),
    ];
    let o = grafico(d.clone(), FuncionCalculo::Suma, Some(h.clone()));
    let v = vista_con_motor(&Muestras::registro_de_planos(None).vistas[0], o.clone());
    assert_eq!(v.agrupar.as_ref().map(|a| &a.ruta.prop), Some(&d));
    assert_eq!(v.calculos.get(&h), Some(&FuncionCalculo::Suma));
    let cx = Contexto {
        base: &c.base,
        filas: &c.filas,
        fmt: &c.fmt,
        hoy: Dia::nuevo(2026, 5, 1).unwrap(),
        desfase_ms: 0,
    };
    let g = agrupar(&cx, &o, &c.ids, v.agrupar.as_ref(), Some(&r), &v.calculos);
    assert_eq!(g.categorias.len(), 2);
    assert_eq!(g.categorias[0].color, Color::Azul);
    assert_eq!(g.categorias[0].valor, Some(num(10)));
    assert!(g.categorias[1].vacia);
    // Sin calculo en un grupo, la suma es cero.
    assert_eq!(g.categorias[1].valor, Some(num(0)));
}

#[test]
fn la_forma_columnas_va_en_el_resto() {
    let mut v = Muestras::registro_de_planos(None).vistas[0].clone();
    v.opciones = grafico(Muestras::disciplina(), FuncionCalculo::Contar, None);
    assert_eq!(forma_de(&v), FormaDeGrafico::Barras);
    let c = con_forma(&v, FormaDeGrafico::Columnas);
    assert_eq!(forma_de(&c), FormaDeGrafico::Columnas);
    let a = con_forma(&c, FormaDeGrafico::Anillo);
    assert_eq!(forma_de(&a), FormaDeGrafico::Anillo);
    assert_eq!(a.resto, None);
    assert_eq!(
        forma_de(&con_forma(&a, FormaDeGrafico::Barras)),
        FormaDeGrafico::Barras
    );
}
