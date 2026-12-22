//! **Bases sinteticas** para las pruebas de PT3 (`BasesSinteticas.kt`; datos
//! inventados, deterministas por semilla): 30 propiedades de todos los tipos
//! guardados, con vacios, opciones, personas, fechas con y sin hora, archivos
//! y relaciones a otra base. El generador es propio (el de Kotlin no se puede
//! reproducir), asi que los datos no son los mismos que en Android, solo la
//! forma.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use pindesk_bases::consultas::{EvaluadorDeFormulas, SinFormulas};
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, InstantaneaFilas};

pub fn base_id() -> IdBase {
    IdBase::new("sintetica1")
}

pub fn otra_id() -> IdBase {
    IdBase::new("sintetica2")
}

pub fn ahora() -> Ahora {
    Ahora::leer("2026-12-09T10:00:00+01:00[Europe/Madrid]").unwrap()
}

const PALABRAS: [&str; 20] = [
    "hormigón",
    "forjado",
    "planta",
    "alzado",
    "sección",
    "cimentación",
    "pilar",
    "viga",
    "fachada",
    "cubierta",
    "instalaciones",
    "saneamiento",
    "electricidad",
    "medición",
    "presupuesto",
    "replanteo",
    "zapata",
    "muro",
    "escalera",
    "ascensor",
];

const NOMBRES: [&str; 8] = [
    "Lucía R.",
    "Marcos T.",
    "Irene P.",
    "Óscar M.",
    "Ana B.",
    "Julián V.",
    "Sara G.",
    "Pablo N.",
];

pub fn p(id: &str) -> IdProp {
    IdProp::new(id)
}

/// Generador determinista (el `Azar` del repositorio falso).
pub struct Rng(Azar);

impl Rng {
    pub fn new(semilla: u64) -> Rng {
        Rng(Azar::new(semilla))
    }

    /// En `[0, n)`.
    pub fn n(&mut self, n: usize) -> usize {
        self.0.siguiente(n)
    }

    /// En `[a, b)`.
    pub fn entre(&mut self, a: i64, b: i64) -> i64 {
        a + self.0.siguiente((b - a) as usize) as i64
    }

    pub fn doble(&mut self) -> f64 {
        self.0.siguiente(1 << 30) as f64 / (1u64 << 30) as f64
    }

    pub fn si(&mut self) -> bool {
        self.n(2) == 0
    }

    pub fn de<'a, T>(&mut self, l: &'a [T]) -> &'a T {
        &l[self.n(l.len())]
    }

    pub fn barajar<T>(&mut self, l: &mut [T]) {
        for i in (1..l.len()).rev() {
            let j = self.n(i + 1);
            l.swap(i, j);
        }
    }
}

fn opciones(prefijo: &str, n: usize, estado: bool) -> ConfigProp {
    let colores = Color::TODOS;
    ConfigProp::Opciones(Opciones::de(
        (0..n)
            .map(|i| {
                Opcion::nueva(
                    &format!("{prefijo}{i}"),
                    &format!("{} opción {i}", prefijo.to_uppercase()),
                    colores[i % colores.len()],
                    &char::from(b'B' + i as u8).to_string(),
                    estado.then(|| GrupoEstado::TODOS[i % 3]),
                )
            })
            .collect(),
    ))
}

fn numero(decimales: i32) -> ConfigProp {
    ConfigProp::Numero {
        formato: FormatoNumero::Decimal,
        decimales,
        miles: true,
        unidad: None,
        moneda: None,
    }
}

pub fn base(
    id: IdBase,
    nombre: &str,
    chat: &str,
    propiedades: Vec<Propiedad>,
    vistas: Vec<Vista>,
) -> Base {
    Base {
        id,
        nombre: nombre.into(),
        icono: None,
        chat: chat.into(),
        propiedades,
        vistas,
        plantillas: Vec::new(),
        reglas: Vec::new(),
        dentro_de: None,
        permisos: Permisos::default(),
        fuente: None,
        resto: Vec::new(),
        resto_cabecera: None,
        formato: FORMATO_ACTUAL,
        descripcion: None,
        en_papelera: None,
    }
}

/// El esquema: 30 propiedades vivas (mas una borrada).
pub fn esquema() -> Base {
    let mut ps = Vec::new();
    let mut add = |id: &str, t: TipoProp, c: ConfigProp| {
        let o = Orden::new(format!("A{:03}", ps.len()));
        ps.push(Propiedad::nueva(p(id), id, t, c, o));
    };
    add("tit", TipoProp::Titulo, ConfigProp::Ninguna);
    add("tx1", TipoProp::Texto, ConfigProp::texto());
    add("tx2", TipoProp::Texto, ConfigProp::texto());
    for i in 1..=5 {
        add(&format!("nu{i}"), TipoProp::Numero, numero(i % 3));
    }
    add("se1", TipoProp::Seleccion, opciones("s", 5, false));
    add("se2", TipoProp::Seleccion, opciones("t", 3, false));
    add("se3", TipoProp::Seleccion, opciones("w", 8, false));
    add("est", TipoProp::Estado, opciones("e", 6, true));
    add("mu1", TipoProp::Multi, opciones("m", 6, false));
    add("mu2", TipoProp::Multi, opciones("n", 4, false));
    add("fe1", TipoProp::Fecha, ConfigProp::fecha(false, false));
    add("fe2", TipoProp::Fecha, ConfigProp::fecha(false, true));
    add("fe3", TipoProp::Fecha, ConfigProp::fecha(true, false));
    add(
        "pe1",
        TipoProp::Persona,
        ConfigProp::Persona { varias: false },
    );
    add(
        "pe2",
        TipoProp::Persona,
        ConfigProp::Persona { varias: true },
    );
    add("ca1", TipoProp::Casilla, ConfigProp::Ninguna);
    add("ca2", TipoProp::Casilla, ConfigProp::Ninguna);
    add("ca3", TipoProp::Casilla, ConfigProp::Ninguna);
    add("url", TipoProp::Url, ConfigProp::Ninguna);
    add("cor", TipoProp::Correo, ConfigProp::Ninguna);
    add("tel", TipoProp::Telefono, ConfigProp::Ninguna);
    add("arc", TipoProp::Archivos, ConfigProp::archivos());
    add(
        "re1",
        TipoProp::Relacion,
        ConfigProp::relacion(otra_id(), true, true, None),
    );
    add(
        "re2",
        TipoProp::Relacion,
        ConfigProp::Relacion {
            destino: base_id(),
            varias: false,
            duenia: true,
            inversa: None,
            limite_misma_base: true,
        },
    );
    add("ide", TipoProp::Id, ConfigProp::id("P-", 4));
    add("cre", TipoProp::Creado, ConfigProp::Ninguna);
    ps.push(Propiedad {
        borrada: Some(5),
        ..Propiedad::nueva(
            p("bor"),
            "borrada",
            TipoProp::Numero,
            numero(0),
            Orden::new("Z"),
        )
    });
    assert_eq!(30, ps.iter().filter(|x| x.borrada.is_none()).count());
    base(base_id(), "Sintética", "chat-sint", ps, vec![vista_todo()])
}

pub fn otra() -> Base {
    base(
        otra_id(),
        "Obras",
        "chat-obras",
        vec![
            Propiedad::nueva(
                p("otit"),
                "Obra",
                TipoProp::Titulo,
                ConfigProp::Ninguna,
                Orden::new("A"),
            ),
            Propiedad::nueva(
                p("onum"),
                "Presupuesto",
                TipoProp::Numero,
                numero(0),
                Orden::new("B"),
            ),
        ],
        Vec::new(),
    )
}

pub fn filas_otra() -> Vec<Fila> {
    (0..40)
        .map(|i| {
            let mut v = BTreeMap::new();
            v.insert(
                p("otit"),
                Valor::texto(&format!("Obra {} {i}", PALABRAS[i % PALABRAS.len()])),
            );
            if i % 5 != 0 {
                v.insert(
                    p("onum"),
                    Valor::Numero(Decimal::de_entero(i as i64 * 1000)),
                );
            }
            let mut meta =
                MetaFila::simple(1000 + i as i64, 1000 + i as i64, None, None, "chat-obras");
            meta.aparato_creador = "AP01".into();
            Fila::nueva(
                IdFila::new(format!("ob{i:04}")),
                otra_id(),
                v,
                Vec::new(),
                meta,
            )
        })
        .collect()
}

pub fn vista_todo() -> Vista {
    Vista {
        id: IdVista::new("vsint"),
        nombre: "Todo".into(),
        tipo: TipoVista::Tabla,
        orden: Orden::new("V"),
        filtro: None,
        ordenes: Vec::new(),
        agrupar: None,
        subagrupar: None,
        visibles: Vec::new(),
        calculos: BTreeMap::new(),
        opciones: OpcionesVista::tabla(),
        plantilla_por_defecto: None,
        manual: BTreeMap::new(),
        borrada: None,
        resto: None,
    }
}

pub fn vista(
    filtro: Option<Filtro>,
    ordenes: Vec<CriterioOrden>,
    agrupar: Option<Agrupacion>,
    sub: Option<Agrupacion>,
    calculos: BTreeMap<IdProp, FuncionCalculo>,
) -> Vista {
    Vista {
        filtro,
        ordenes,
        agrupar,
        subagrupar: sub,
        calculos,
        ..vista_todo()
    }
}

/// `n` filas. Con `sencilla` solo se generan valores en los que el motor de
/// referencia y el de PT3 tienen la misma semantica (sin opciones borradas,
/// fechas sin hora, sin relaciones rotas, sin telefonos sin cifras).
pub fn filas(n: usize, semilla: u64, sencilla: bool) -> Vec<Fila> {
    let mut r = Rng::new(semilla);
    (0..n)
        .map(|i| {
            let mut v: BTreeMap<IdProp, Valor> = BTreeMap::new();
            let mut put = |id: &str, x: Option<Valor>| {
                if let Some(x) = x {
                    v.insert(p(id), x);
                }
            };
            macro_rules! o {
                ($x:expr, $f:expr) => {
                    if r.doble() < $x { Some($f) } else { None }
                };
            }
            put(
                "tit",
                o!(0.95, {
                    let l = ["E", "A", "I"][r.n(3)];
                    let k = r.n(400);
                    let a = *r.de(&PALABRAS);
                    let b = *r.de(&PALABRAS);
                    Valor::texto(&format!("{l}-{k} {a} {b}"))
                }),
            );
            put(
                "tx1",
                o!(0.7, {
                    let k = 1 + r.n(8);
                    let ws: Vec<&str> = (0..k).map(|_| *r.de(&PALABRAS)).collect();
                    Valor::texto(&ws.join(" "))
                }),
            );
            put(
                "tx2",
                o!(0.3, {
                    if r.n(10) == 0 {
                        Valor::texto("   ")
                    } else {
                        Valor::texto(&format!("Nota {}", r.n(50)))
                    }
                }),
            );
            for k in 1..=5 {
                put(
                    &format!("nu{k}"),
                    o!(
                        0.8,
                        Valor::Numero(Decimal::nuevo(r.entre(-500, 5000) as i128, k % 3))
                    ),
                );
            }
            for (id, pre, m) in [("se1", "s", 5), ("se2", "t", 3), ("se3", "w", 8)] {
                put(
                    id,
                    o!(
                        0.85,
                        Valor::Opcion(IdOpcion::new(format!("{pre}{}", r.n(m))))
                    ),
                );
            }
            put(
                "est",
                o!(0.9, Valor::Opcion(IdOpcion::new(format!("e{}", r.n(6))))),
            );
            put(
                "mu1",
                o!(0.7, {
                    let k = r.n(4);
                    let ids: Vec<String> = (0..k).map(|_| format!("m{}", r.n(6))).collect();
                    Valor::opciones(ids.iter().map(String::as_str))
                }),
            );
            put(
                "mu2",
                o!(0.4, {
                    let k = 1 + r.n(2);
                    let ids: Vec<String> = (0..k).map(|_| format!("n{}", r.n(4))).collect();
                    Valor::opciones(ids.iter().map(String::as_str))
                }),
            );
            let inicio = Dia::nuevo(2026, 11, 1).unwrap();
            let dia = |r: &mut Rng| inicio.mas_dias(r.entre(0, 90));
            put("fe1", o!(0.75, Valor::fecha(Instante::dia(dia(&mut r)))));
            put(
                "fe2",
                o!(0.5, {
                    let a = dia(&mut r);
                    Valor::rango(Instante::dia(a), Instante::dia(a.mas_dias(r.entre(0, 15))))
                }),
            );
            put(
                "fe3",
                o!(0.6, {
                    if sencilla {
                        Valor::fecha(Instante::dia(dia(&mut r)))
                    } else {
                        let d = dia(&mut r);
                        let h = Hora::hm(r.n(24) as u32, r.n(60) as u32);
                        let z = if r.n(4) == 0 {
                            "America/New_York"
                        } else {
                            "Europe/Madrid"
                        };
                        Valor::fecha(Instante::con_hora(d, h, Some(z)))
                    }
                }),
            );
            put(
                "pe1",
                o!(0.7, {
                    let n = *r.de(&NOMBRES);
                    Valor::Personas(vec![RefPersona::nueva(&format!("nom:{n}"), n)])
                }),
            );
            put(
                "pe2",
                o!(0.5, {
                    let mut l = NOMBRES.to_vec();
                    r.barajar(&mut l);
                    let k = 1 + r.n(3);
                    let mut ps: Vec<RefPersona> = l[..k]
                        .iter()
                        .map(|n| RefPersona::nueva(&format!("nom:{n}"), n))
                        .collect();
                    ps.sort_by(|a, b| a.id.cmp(&b.id));
                    Valor::Personas(ps)
                }),
            );
            for k in 1..=3 {
                if r.n(3) == 0 {
                    put(&format!("ca{k}"), Some(Valor::Casilla(true)));
                }
            }
            put(
                "url",
                o!(
                    0.4,
                    Valor::texto(&format!("https://ejemplo.com/planos/{}.pdf", r.n(999)))
                ),
            );
            put(
                "cor",
                o!(
                    0.3,
                    Valor::texto(&format!("persona{}@ejemplo.com", r.n(99)))
                ),
            );
            put(
                "tel",
                o!(
                    0.3,
                    Valor::texto(&format!("+34 6{}", r.entre(10_000_000, 99_999_999)))
                ),
            );
            put(
                "arc",
                o!(0.3, {
                    let k = 1 + r.n(3);
                    Valor::Archivos(
                        (0..k)
                            .map(|j| {
                                if j % 2 == 0 {
                                    RefArchivo::mensaje(format!("msg{}", r.n(9999)))
                                } else {
                                    RefArchivo::Enlace(format!("https://ejemplo.com/f{j}.jpg"))
                                }
                            })
                            .collect(),
                    )
                }),
            );
            put(
                "re1",
                o!(0.6, {
                    let k = 1 + r.n(3);
                    let tope = if sencilla { 40 } else { 45 };
                    Valor::Relacion(
                        (0..k)
                            .map(|_| IdFila::new(format!("ob{:04}", r.n(tope))))
                            .collect(),
                    )
                }),
            );
            if i > 0 {
                put(
                    "re2",
                    o!(
                        0.3,
                        Valor::Relacion([IdFila::new(format!("f{:06}", r.n(i)))].into())
                    ),
                );
            }
            put("ide", Some(Valor::Ident(i as i64 + 1)));
            let cuerpo = if r.n(5) == 0 {
                vec![Bloque {
                    id: IdBloque::new(format!("bq{i}")),
                    orden: Orden::new("V"),
                    sangria: 0,
                    clase: ClaseBloque::Texto {
                        estilo: EstiloTexto::Parrafo,
                        md: format!("Observaciones sobre {}", r.de(&PALABRAS)),
                        hecha: None,
                    },
                    resto: None,
                }]
            } else {
                Vec::new()
            };
            let creado =
                1_765_000_000_000 + i as i64 * 60_000 + if r.n(50) == 0 { -30_000 } else { 0 };
            let mut meta = MetaFila::simple(
                creado,
                creado + r.entre(0, 1_000_000),
                Some(&format!("ap:A{}", i % 3)),
                Some(&format!("ap:A{}", i % 4)),
                "chat-sint",
            );
            meta.aparato_creador = format!("AP{}", i % 2);
            Fila::nueva(IdFila::new(format!("f{i:06}")), base_id(), v, cuerpo, meta)
        })
        .collect()
}

pub fn contexto() -> Contexto {
    contexto_con(None)
}

pub fn contexto_con(otras: Option<Arc<InstantaneaFilas>>) -> Contexto {
    let o = otras.unwrap_or_else(|| Arc::new(InstantaneaFilas::de(otra_id(), filas_otra(), 0)));
    let ob = Arc::new(otra());
    let mut c = Contexto::new(
        ahora(),
        Arc::new(move |b| (b == &otra_id()).then(|| o.clone())),
        Arc::new(move |b| (b == &otra_id()).then(|| ob.clone())),
    );
    c.yo = ["ap:A1".to_string(), "nom:Lucía R.".to_string()].into();
    c
}

/// Sin formulas (las bases sinteticas no tienen calculados).
pub fn sin_formulas() -> Arc<dyn EvaluadorDeFormulas> {
    Arc::new(SinFormulas)
}
