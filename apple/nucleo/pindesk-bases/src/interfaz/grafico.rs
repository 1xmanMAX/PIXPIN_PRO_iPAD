//! **El grafico, sin pintar** (PT6d, §9.7): `AgrupadorDeGrafico.kt` de
//! Android. De las filas que da el motor (ya filtradas y buscadas) a
//! categorias con su valor. El pintor de la aplicacion solo dibuja lo que
//! sale de aqui.

use std::collections::{BTreeMap, HashMap};

use crate::consultas::{GrupoResultado, ResultadoConsulta, inicio_de_semana, natural};
use crate::decimal::{Decimal, Redondeo};
use crate::fecha::Dia;
use crate::formateador::Formateador;
use crate::interfaz::cronograma::{opc, resto_con_opcion};
use crate::json::Json;
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::Dato;

/// Las formas del grafico. El contrato tiene Barras y Anillo; las columnas
/// (barras verticales) van en el `resto` (`opc.vertical = true`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormaDeGrafico {
    Barras,
    Columnas,
    Anillo,
}

pub fn forma_de(v: &Vista) -> FormaDeGrafico {
    let OpcionesVista::Grafico { forma, .. } = &v.opciones else {
        return FormaDeGrafico::Barras;
    };
    if *forma == FormaGrafico::Anillo {
        return FormaDeGrafico::Anillo;
    }
    if matches!(
        opc(v).and_then(|o| o.get("vertical")),
        Some(Json::Logico(true))
    ) {
        FormaDeGrafico::Columnas
    } else {
        FormaDeGrafico::Barras
    }
}

pub fn con_forma(v: &Vista, f: FormaDeGrafico) -> Vista {
    let OpcionesVista::Grafico { eje, valor, de, .. } = &v.opciones else {
        return v.clone();
    };
    let mut r = v.clone();
    r.opciones = OpcionesVista::Grafico {
        forma: if f == FormaDeGrafico::Anillo {
            FormaGrafico::Anillo
        } else {
            FormaGrafico::Barras
        },
        eje: eje.clone(),
        valor: *valor,
        de: de.clone(),
    };
    r.resto = resto_con_opcion(
        v.resto.as_ref(),
        "vertical",
        (f == FormaDeGrafico::Columnas).then_some(Json::Logico(true)),
    );
    r
}

/// Las funciones que ofrece el grafico: contar, o suma, media, minimo y
/// maximo de una propiedad numerica.
pub const FUNCIONES_DE_GRAFICO: [FuncionCalculo; 5] = [
    FuncionCalculo::Contar,
    FuncionCalculo::Suma,
    FuncionCalculo::Media,
    FuncionCalculo::Min,
    FuncionCalculo::Max,
];

/// Lo que se puede poner en el eje: lo que se puede agrupar.
pub fn es_agrupable(p: &Propiedad) -> bool {
    p.borrada.is_none()
        && matches!(
            p.tipo,
            TipoProp::Seleccion
                | TipoProp::Multi
                | TipoProp::Estado
                | TipoProp::Persona
                | TipoProp::Casilla
                | TipoProp::Relacion
                | TipoProp::Fecha
                | TipoProp::Creado
                | TipoProp::Editado
                | TipoProp::Numero
        )
}

/// Lo que puede dar el valor (suma, media…): numeros y calculadas.
pub fn es_numerica(p: &Propiedad) -> bool {
    p.borrada.is_none()
        && p.tipo != TipoProp::Boton
        && (p.tipo == TipoProp::Numero || p.tipo.es_calculado())
}

/// Una barra o un sector. `valor` nada = sin dato (la media de nada).
#[derive(Clone, Debug, PartialEq)]
pub struct Categoria {
    pub clave: String,
    pub etiqueta: String,
    pub color: Color,
    pub filas: Vec<IdFila>,
    pub valor: Option<Decimal>,
    pub vacia: bool,
    pub otros: bool,
}

/// El grafico listo para pintar. `funcion` es la que se usa de verdad
/// (contar si la pedida necesita un numero que no hay); `maximo` el valor
/// mayor (≥ 0); `suma` la de los valores, si tiene sentido sumarlos.
#[derive(Clone, Debug, PartialEq)]
pub struct DatosDeGrafico {
    pub eje: Option<IdProp>,
    pub funcion: FuncionCalculo,
    pub de: Option<IdProp>,
    pub categorias: Vec<Categoria>,
    pub maximo: Decimal,
    pub suma: Option<Decimal>,
}

impl DatosDeGrafico {
    /// Tanto por ciento de `c` sobre la suma (una cifra decimal).
    pub fn porcentaje(&self, c: &Categoria) -> Option<Decimal> {
        let s = self.suma.as_ref()?;
        let v = c.valor.as_ref()?;
        if s.signo() <= 0 {
            return None;
        }
        v.multiplicar(&Decimal::de_entero(100))?
            .dividir(s, 1, Redondeo::MitadArriba)
    }
}

/// Como mucho estas categorias; las demas van juntas en «Otros (N)».
pub const MAXIMO: usize = 20;

/// La paleta para lo que no son opciones.
pub const PALETA: [Color; 7] = [
    Color::Azul,
    Color::Verde,
    Color::Ambar,
    Color::Violeta,
    Color::Cian,
    Color::Rosa,
    Color::Rojo,
];

const CLAVE_VACIO: &str = GrupoResultado::CLAVE_VACIO;
const CLAVE_OTROS: &str = GrupoResultado::CLAVE_OTROS;

/// Por que se ordena un cubo propio.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Orden {
    Indice(usize),
    Dia(Dia),
    Numero(Decimal),
}

struct Cubo {
    clave: String,
    etiqueta: String,
    color: Option<Color>,
    orden: Option<Orden>,
    vacio: bool,
    filas: Vec<IdFila>,
}

impl Cubo {
    fn new(clave: String, etiqueta: String, color: Option<Color>, orden: Option<Orden>) -> Cubo {
        Cubo {
            clave,
            etiqueta,
            color,
            orden,
            vacio: false,
            filas: Vec::new(),
        }
    }
}

/// Lo que necesita [`agrupar`] ademas de las filas.
pub struct Contexto<'a> {
    pub base: &'a Base,
    pub filas: &'a InstantaneaFilas,
    pub fmt: &'a Formateador,
    pub hoy: Dia,
    /// Lo que suma la zona del aparato a la hora UTC (para CREADO/EDITADO).
    pub desfase_ms: i64,
}

/// **Agrupa y calcula.** `ids` son las filas del resultado en su orden; una
/// fila con varios valores cuenta en cada categoria suya (§6.6).
///
/// **Con el motor:** si la vista agrupa por el mismo eje y llega su
/// resultado, las categorias son los grupos del motor y el valor sale de
/// sus calculos cuando la vista calcula esa funcion sobre esa propiedad.
/// Si no, se agrupa aqui con las mismas reglas.
pub fn agrupar(
    cx: &Contexto,
    opciones: &OpcionesVista,
    ids: &[IdFila],
    agrupacion: Option<&Agrupacion>,
    resultado: Option<&ResultadoConsulta>,
    calculos: &BTreeMap<IdProp, FuncionCalculo>,
) -> DatosDeGrafico {
    let vacio = |funcion, de| DatosDeGrafico {
        eje: None,
        funcion,
        de,
        categorias: Vec::new(),
        maximo: Decimal::CERO,
        suma: None,
    };
    let OpcionesVista::Grafico { eje, valor, de, .. } = opciones else {
        return vacio(FuncionCalculo::Contar, None);
    };
    let base = cx.base;
    let de = de
        .as_ref()
        .and_then(|d| base.propiedad(d))
        .filter(|p| es_numerica(p));
    let funcion = if FUNCIONES_DE_GRAFICO.contains(valor)
        && (*valor == FuncionCalculo::Contar || de.is_some())
    {
        *valor
    } else {
        FuncionCalculo::Contar
    };
    let del_motor = resultado.filter(|r| {
        agrupacion.is_some_and(|a| a.ruta == *eje)
            && !r
                .grupos
                .iter()
                .any(|g| g.clave == GrupoResultado::SIN_GRUPO)
    });
    if let Some(r) = del_motor
        && let Some(p) = base.propiedad(&eje.prop).filter(|p| p.borrada.is_none())
    {
        return de_los_grupos_del_motor(cx, p, funcion, de, &r.grupos, calculos);
    }
    let de_guardada = de.filter(|p| p.tipo == TipoProp::Numero);
    let funcion = if de_guardada.is_none() {
        FuncionCalculo::Contar
    } else {
        funcion
    };
    let Some(p) = base.propiedad(&eje.prop).filter(|p| es_agrupable(p)) else {
        return vacio(funcion, de_guardada.map(|p| p.id.clone()));
    };
    let misma = agrupacion.filter(|a| a.ruta.prop == p.id && a.ruta.atraves.is_none());
    let mut cubos: Vec<Cubo> = Vec::new();
    let mut indice: HashMap<String, usize> = HashMap::new();
    let mut vivas = p.opciones().map(|o| o.vivas()).unwrap_or_default();
    if p.tipo == TipoProp::Estado {
        vivas.sort_by_key(|o| {
            o.grupo.map_or(0, |g| {
                GrupoEstado::TODOS.iter().position(|x| *x == g).unwrap_or(0)
            })
        });
    }
    for (i, o) in vivas.iter().enumerate() {
        indice.insert(o.id.0.clone(), cubos.len());
        cubos.push(Cubo::new(
            o.id.0.clone(),
            o.nombre.clone(),
            Some(o.color),
            Some(Orden::Indice(i)),
        ));
    }
    if p.tipo == TipoProp::Casilla {
        for (i, (clave, si, color)) in [("si", true, Color::Verde), ("no", false, Color::Gris)]
            .into_iter()
            .enumerate()
        {
            indice.insert(clave.into(), cubos.len());
            cubos.push(Cubo::new(
                clave.into(),
                cx.fmt.si_no(si),
                Some(color),
                Some(Orden::Indice(i)),
            ));
        }
    }
    let mut vacio_c = Cubo::new(CLAVE_VACIO.into(), cx.fmt.vacio(), Some(Color::Gris), None);
    vacio_c.vacio = true;
    for id in ids {
        let Some(f) = cx.filas.fila(id) else {
            continue;
        };
        let claves = claves_de(cx, f, p, misma);
        if claves.is_empty() {
            vacio_c.filas.push(id.clone());
        }
        for (clave, etiqueta, orden) in claves {
            let k = *indice.entry(clave.clone()).or_insert_with(|| {
                cubos.push(Cubo::new(clave, etiqueta, None, orden));
                cubos.len() - 1
            });
            cubos[k].filas.push(id.clone());
        }
    }
    match p.tipo {
        TipoProp::Seleccion | TipoProp::Multi | TipoProp::Estado | TipoProp::Casilla => {}
        TipoProp::Persona | TipoProp::Relacion => cubos
            .sort_by(|a, b| natural(&a.etiqueta, &b.etiqueta).then_with(|| a.clave.cmp(&b.clave))),
        _ => cubos.sort_by(|a, b| a.orden.cmp(&b.orden)),
    }
    if !vacio_c.filas.is_empty() {
        cubos.push(vacio_c);
    }
    terminar(
        cx,
        p,
        funcion,
        de_guardada,
        cubos.into_iter().map(|c| (c, None)).collect(),
    )
}

/// Las categorias de los grupos de primer nivel del motor (con las filas de
/// sus subgrupos).
fn de_los_grupos_del_motor(
    cx: &Contexto,
    eje: &Propiedad,
    funcion: FuncionCalculo,
    de: Option<&Propiedad>,
    grupos: &[GrupoResultado],
    calculos: &BTreeMap<IdProp, FuncionCalculo>,
) -> DatosDeGrafico {
    let usa_calculo = de.is_some_and(|d| {
        funcion != FuncionCalculo::Contar && calculos.get(&d.id) == Some(&funcion)
    });
    // Una formula o un resumen solo vale como valor si lo calcula el motor.
    if de.is_some_and(|d| d.tipo.es_calculado()) && !usa_calculo {
        return de_los_grupos_del_motor(cx, eje, FuncionCalculo::Contar, None, grupos, calculos);
    }
    let cubos = grupos
        .iter()
        .map(|g| {
            fn rec(x: &GrupoResultado, todas: &mut Vec<IdFila>) {
                for f in &x.filas {
                    if !todas.contains(f) {
                        todas.push(f.clone());
                    }
                }
                for s in &x.subgrupos {
                    rec(s, todas);
                }
            }
            let mut todas = Vec::new();
            rec(g, &mut todas);
            let color = eje
                .opciones()
                .and_then(|o| o.opcion(&IdOpcion::new(g.clave.clone())))
                .filter(|o| o.borrada.is_none())
                .map(|o| o.color)
                .or(if g.clave == CLAVE_VACIO || g.clave == CLAVE_OTROS {
                    Some(Color::Gris)
                } else if eje.tipo == TipoProp::Casilla {
                    Some(if g.clave == "si" {
                        Color::Verde
                    } else {
                        Color::Gris
                    })
                } else {
                    None
                });
            let mut c = Cubo::new(g.clave.clone(), g.etiqueta.clone(), color, None);
            c.vacio = g.clave == CLAVE_VACIO;
            c.filas = todas;
            let valorado =
                de.filter(|_| usa_calculo)
                    .map(|d| match g.calculos.get(&d.id).map(|v| &v.dato) {
                        Some(Dato::Num(n)) => Some(*n),
                        _ if funcion == FuncionCalculo::Suma => Some(Decimal::CERO),
                        _ => None,
                    });
            (c, valorado)
        })
        .collect();
    terminar(cx, eje, funcion, de, cubos)
}

/// Lo comun: «Otros (N)» a partir de [`MAXIMO`], colores, valores, maximo y
/// suma.
fn terminar(
    cx: &Contexto,
    eje: &Propiedad,
    funcion: FuncionCalculo,
    de: Option<&Propiedad>,
    cubos: Vec<(Cubo, Option<Option<Decimal>>)>,
) -> DatosDeGrafico {
    let mut juntas: Vec<(Cubo, Option<Option<Decimal>>, bool)> = Vec::new();
    if cubos.len() <= MAXIMO {
        juntas.extend(cubos.into_iter().map(|(c, v)| (c, v, false)));
    } else {
        let mut resto = cubos;
        let quedan: Vec<_> = resto.drain(..MAXIMO - 1).collect();
        let mut otros = Cubo::new(
            CLAVE_OTROS.into(),
            cx.fmt.otros(resto.len()),
            Some(Color::Gris),
            None,
        );
        for (c, _) in resto {
            for f in c.filas {
                if !otros.filas.contains(&f) {
                    otros.filas.push(f);
                }
            }
        }
        juntas.extend(quedan.into_iter().map(|(c, v)| (c, v, false)));
        juntas.push((otros, None, true));
    }
    let mut paleta = 0;
    let categorias: Vec<Categoria> = juntas
        .into_iter()
        .map(|(c, ya, es_otros)| {
            let color = c.color.unwrap_or_else(|| {
                if c.vacio || es_otros {
                    Color::Gris
                } else {
                    paleta += 1;
                    PALETA[(paleta - 1) % PALETA.len()]
                }
            });
            let valor = match ya {
                Some(v) => v.map(|n| if n.signo() == 0 { Decimal::CERO } else { n }),
                None => valor(funcion, de, &c.filas, cx.filas),
            };
            Categoria {
                otros: es_otros || c.clave == CLAVE_OTROS,
                clave: c.clave,
                etiqueta: c.etiqueta,
                color,
                filas: c.filas,
                valor,
                vacia: c.vacio,
            }
        })
        .collect();
    let maximo = categorias
        .iter()
        .filter_map(|c| c.valor)
        .max()
        .map_or(Decimal::CERO, |m| m.max(Decimal::CERO));
    let sumable = matches!(funcion, FuncionCalculo::Contar | FuncionCalculo::Suma);
    let suma = (sumable
        && categorias
            .iter()
            .all(|c| c.valor.as_ref().is_none_or(|v| v.signo() >= 0)))
    .then(|| {
        categorias
            .iter()
            .filter_map(|c| c.valor.as_ref())
            .fold(Decimal::CERO, |a, b| a.sumar(b).unwrap_or(a))
    });
    DatosDeGrafico {
        eje: Some(eje.id.clone()),
        funcion,
        de: de.map(|p| p.id.clone()),
        categorias,
        maximo,
        suma,
    }
}

/// La vista con el grafico y lo que necesita el motor para dar sus grupos y
/// calculos: agrupar por el eje (conservando lo que ya tuviera esa
/// agrupacion) y calcular la funcion sobre la propiedad numerica.
pub fn vista_con_motor(v: &Vista, o: OpcionesVista) -> Vista {
    let mut r = v.clone();
    if let OpcionesVista::Grafico { eje, valor, de, .. } = &o {
        r.agrupar = Some(
            v.agrupar
                .clone()
                .filter(|a| a.ruta == *eje)
                .unwrap_or_else(|| Agrupacion::de(eje.clone())),
        );
        if let Some(d) = de
            && *valor != FuncionCalculo::Contar
            && FUNCIONES_DE_GRAFICO.contains(valor)
        {
            r.calculos.insert(d.clone(), *valor);
        }
    }
    r.opciones = o;
    r
}

/// El valor de una categoria: recuento, o suma/media/min/max de `de`
/// ignorando las filas sin numero (§6.7).
pub fn valor(
    funcion: FuncionCalculo,
    de: Option<&Propiedad>,
    ids: &[IdFila],
    filas: &InstantaneaFilas,
) -> Option<Decimal> {
    let cuantas = Decimal::de_entero(ids.len() as i64);
    let Some(de) = de.filter(|_| funcion != FuncionCalculo::Contar) else {
        return Some(cuantas);
    };
    let nums: Vec<&Decimal> = ids
        .iter()
        .filter_map(|id| match filas.fila(id)?.valores.get(&de.id) {
            Some(Valor::Numero(n)) => Some(n),
            _ => None,
        })
        .collect();
    if nums.is_empty() {
        return (funcion == FuncionCalculo::Suma).then_some(Decimal::CERO);
    }
    let suma = || {
        nums.iter()
            .fold(Decimal::CERO, |a, b| a.sumar(b).unwrap_or(a))
    };
    let r = match funcion {
        FuncionCalculo::Suma => suma(),
        FuncionCalculo::Media => suma()
            .dividir(
                &Decimal::de_entero(nums.len() as i64),
                10,
                Redondeo::MitadArriba,
            )?
            .sin_ceros(),
        FuncionCalculo::Min => **nums.iter().min()?,
        FuncionCalculo::Max => **nums.iter().max()?,
        _ => cuantas,
    };
    Some(if r.signo() == 0 { Decimal::CERO } else { r })
}

/// Las claves de una fila en el eje: (clave, etiqueta, orden). Ninguna = va
/// a «Vacio».
fn claves_de(
    cx: &Contexto,
    f: &Fila,
    p: &Propiedad,
    a: Option<&Agrupacion>,
) -> Vec<(String, String, Option<Orden>)> {
    let v = f.valores.get(&p.id);
    let vivas = p.opciones().map(|o| o.vivas()).unwrap_or_default();
    let de_opcion = |id: &IdOpcion| {
        vivas
            .iter()
            .find(|o| o.id == *id)
            .map(|o| (o.id.0.clone(), o.nombre.clone(), None))
    };
    match p.tipo {
        TipoProp::Seleccion | TipoProp::Estado => match v {
            Some(Valor::Opcion(id)) => de_opcion(id).into_iter().collect(),
            _ => Vec::new(),
        },
        TipoProp::Multi => match v {
            Some(Valor::Opciones(ids)) => ids.iter().filter_map(de_opcion).collect(),
            _ => Vec::new(),
        },
        TipoProp::Casilla => {
            let si = matches!(v, Some(Valor::Casilla(true)));
            vec![(
                if si { "si" } else { "no" }.into(),
                cx.fmt.si_no(si),
                Some(Orden::Indice(usize::from(!si))),
            )]
        }
        TipoProp::Persona => {
            let mut r: Vec<(String, String, Option<Orden>)> = Vec::new();
            if let Some(Valor::Personas(l)) = v {
                for x in l {
                    let clave = format!("per:{}", x.id);
                    if !r.iter().any(|c| c.0 == clave) {
                        r.push((clave, x.nombre.clone(), None));
                    }
                }
            }
            r
        }
        TipoProp::Relacion => {
            let misma_base =
                matches!(&p.config, ConfigProp::Relacion { destino, .. } if *destino == cx.base.id);
            let titulo = cx.base.titulo();
            match v {
                Some(Valor::Relacion(ids)) => ids
                    .iter()
                    .map(|id| {
                        let t = if misma_base {
                            cx.filas
                                .fila(id)
                                .and_then(|fr| match fr.valores.get(&titulo?.id) {
                                    Some(Valor::Texto(t)) if !t.trim().is_empty() => {
                                        Some(t.clone())
                                    }
                                    _ => None,
                                })
                        } else {
                            None
                        };
                        (
                            format!("rel:{}", id.0),
                            t.unwrap_or_else(|| cx.fmt.textos.fila_no_disponible()),
                            None,
                        )
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
        TipoProp::Fecha | TipoProp::Creado | TipoProp::Editado => {
            let dia_de_ms = |ms: i64| Dia::de_ordinal((ms + cx.desfase_ms).div_euclid(86_400_000));
            let d = match (p.tipo, v) {
                (TipoProp::Fecha, Some(Valor::Fecha { inicio, .. })) => inicio.fecha,
                (TipoProp::Creado, _) => dia_de_ms(f.meta.creado),
                (TipoProp::Editado, _) => dia_de_ms(f.meta.editado),
                _ => return Vec::new(),
            };
            let por = a
                .map(|a| a.por)
                .filter(|p| {
                    matches!(
                        p,
                        PorGrupo::Dia | PorGrupo::Semana | PorGrupo::Mes | PorGrupo::Anio
                    )
                })
                .unwrap_or(PorGrupo::Mes);
            vec![periodo(cx, d, por)]
        }
        TipoProp::Numero => {
            let Some(Valor::Numero(n)) = v else {
                return Vec::new();
            };
            let paso = a
                .filter(|a| a.por == PorGrupo::Rango)
                .and_then(|a| a.paso)
                .filter(|p| p.signo() > 0);
            match paso.and_then(|paso| {
                let k = n
                    .dividir(&paso, 0, Redondeo::Abajo)?
                    .con_escala(0, Redondeo::Abajo)?;
                let desde = k.multiplicar(&paso)?;
                Some((k, desde, desde.sumar(&paso)?))
            }) {
                Some((k, desde, hasta)) => vec![(
                    format!("r:{}", k.texto_plano()),
                    cx.fmt.rango_numeros(&desde, &hasta),
                    Some(Orden::Numero(desde)),
                )],
                None => vec![(
                    format!("n:{}", n.sin_ceros().texto_plano()),
                    cx.fmt.numero(n, Some(&p.config)),
                    Some(Orden::Numero(*n)),
                )],
            }
        }
        _ => Vec::new(),
    }
}

fn periodo(cx: &Contexto, d: Dia, por: PorGrupo) -> (String, String, Option<Orden>) {
    match por {
        PorGrupo::Dia => (
            format!("d:{}-{}-{}", d.anio, d.mes, d.dia),
            cx.fmt.dia(&d, FormatoFecha::Corta, &cx.hoy),
            Some(Orden::Dia(d)),
        ),
        PorGrupo::Semana => {
            let l = inicio_de_semana(d, 1);
            (
                format!("s:{}-{}-{}", l.anio, l.mes, l.dia),
                cx.fmt.semana_del(&l),
                Some(Orden::Dia(l)),
            )
        }
        PorGrupo::Anio => {
            let a = Dia::nuevo(d.anio, 1, 1).unwrap_or(d);
            (
                format!("a:{}", d.anio),
                d.anio.to_string(),
                Some(Orden::Dia(a)),
            )
        }
        _ => {
            let m = Dia::nuevo(d.anio, d.mes, 1).unwrap_or(d);
            (
                format!("m:{}-{}", d.anio, d.mes),
                cx.fmt.mes(&m),
                Some(Orden::Dia(m)),
            )
        }
    }
}
