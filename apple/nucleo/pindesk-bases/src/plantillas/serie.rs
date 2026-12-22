//! **Las plantillas de coleccion de serie** (§10.3, PT8; `PlantillasDeSerie`
//! de Android): obra (planos, consultas tecnicas o RFI, incidencias de obra
//! y actas) y estudios (asignaturas, trabajos y examenes). Todas con filas
//! de ejemplo **inventadas** y con sus plantillas de fila (una por defecto en
//! cada vista). Las de obra traen la relacion «Obra → Chats» configurada,
//! para que la pagina de cada obra enseñe lo suyo con una vista enlazada.
//!
//! Los textos van por clave (`col-plt-<clave>`, con `_` como `-`): quien
//! construye da el catalogo.

use std::collections::BTreeMap;

use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::modelo::*;
use crate::orden;
use crate::servicios::PlantillaDeBase;

/// Los textos de las plantillas, por clave (sin el prefijo `col-plt-`).
pub trait TextosDePlantillas {
    fn t(&self, clave: &str) -> String;
}

impl<F: Fn(&str) -> String> TextosDePlantillas for F {
    fn t(&self, clave: &str) -> String {
        self(clave)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrupoDePlantillas {
    Obra,
    Estudios,
}

impl GrupoDePlantillas {
    /// La clave de su nombre.
    pub fn clave(self) -> &'static str {
        match self {
            GrupoDePlantillas::Obra => "grupo_obra",
            GrupoDePlantillas::Estudios => "grupo_estudios",
        }
    }
}

/// Una plantilla de serie: su id, su grupo, su icono y como se construye.
pub struct PlantillaDeSerie {
    pub id: &'static str,
    pub grupo: GrupoDePlantillas,
    pub icono: &'static str,
    prefijo: &'static str,
    hacer: fn(&mut Constructor),
}

impl PlantillaDeSerie {
    pub fn nombre(&self, t: &dyn TextosDePlantillas) -> String {
        t.t(&format!("{}_nombre", self.prefijo))
    }

    pub fn descripcion(&self, t: &dyn TextosDePlantillas) -> String {
        t.t(&format!("{}_desc", self.prefijo))
    }

    /// La plantilla en el idioma de `t`, con las fechas de ejemplo
    /// alrededor de `hoy`.
    pub fn construir(&self, t: &dyn TextosDePlantillas, hoy: Dia) -> PlantillaDeBase {
        let mut c = Constructor {
            t,
            hoy,
            base: IdBase::new(format!("plantilla:{}", self.id)),
            props: Vec::new(),
            vistas: Vec::new(),
            plantillas: Vec::new(),
            filas: Vec::new(),
            n_bloques: 0,
        };
        (self.hacer)(&mut c);
        let nombre = self.nombre(t);
        let filas = c
            .filas
            .iter()
            .enumerate()
            .map(|(i, (v, cuerpo))| {
                Fila::nueva(
                    IdFila::new(format!("ejemplo{}", i + 1)),
                    c.base.clone(),
                    v.clone(),
                    cuerpo.clone(),
                    MetaFila::simple(0, 0, None, None, ""),
                )
            })
            .collect();
        let esquema = Base {
            chat: String::new(),
            id: c.base.clone(),
            nombre: nombre.clone(),
            icono: Some(self.icono.into()),
            propiedades: c.props,
            vistas: c.vistas,
            plantillas: c.plantillas,
            reglas: Vec::new(),
            dentro_de: None,
            permisos: Permisos::default(),
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        };
        PlantillaDeBase {
            id: self.id.into(),
            nombre,
            esquema,
            filas_de_ejemplo: filas,
        }
    }
}

/// Lo que se escribe en una plantilla de serie (ids fijos: cada coleccion
/// creada es un documento aparte).
pub struct Constructor<'a> {
    t: &'a dyn TextosDePlantillas,
    hoy: Dia,
    base: IdBase,
    props: Vec<Propiedad>,
    vistas: Vec<Vista>,
    plantillas: Vec<Plantilla>,
    filas: Vec<(BTreeMap<IdProp, Valor>, Vec<Bloque>)>,
    n_bloques: usize,
}

type Valores = Vec<(IdProp, Valor)>;

impl Constructor<'_> {
    fn tx(&self, clave: &str) -> String {
        self.t.t(clave)
    }

    fn prop_con(
        &mut self,
        id: &str,
        clave: &str,
        tipo: TipoProp,
        config: ConfigProp,
        ficha: bool,
    ) -> IdProp {
        let n = self.props.len();
        let mut p = Propiedad::nueva(
            IdProp::new(id),
            &self.tx(clave),
            tipo,
            config,
            orden::renumerar(40)[n].clone(),
        );
        p.ver_en_ficha = ficha;
        self.props.push(p);
        IdProp::new(id)
    }

    fn prop(&mut self, id: &str, clave: &str, tipo: TipoProp, config: ConfigProp) -> IdProp {
        self.prop_con(id, clave, tipo, config, false)
    }

    /// Opciones `(id, clave, color, grupo)` en su orden.
    fn opciones(&self, l: &[(&str, &str, Color, Option<GrupoEstado>)]) -> ConfigProp {
        let o = orden::renumerar(8);
        ConfigProp::Opciones(Opciones::de(
            l.iter()
                .enumerate()
                .map(|(i, (id, clave, color, g))| {
                    Opcion::nueva(id, &self.tx(clave), *color, o[i].as_str(), *g)
                })
                .collect(),
        ))
    }

    fn estado(&self, l: &[(&str, &str, Color, GrupoEstado)]) -> ConfigProp {
        let v: Vec<(&str, &str, Color, Option<GrupoEstado>)> = l
            .iter()
            .map(|(a, b, c, g)| (*a, *b, *c, Some(*g)))
            .collect();
        self.opciones(&v)
    }

    /// La relacion «Obra → Chats» ya configurada.
    fn relacion_con_chats(&mut self, id: &str, clave: &str) -> IdProp {
        self.prop_con(
            id,
            clave,
            TipoProp::Relacion,
            ConfigProp::Relacion {
                destino: IdBase::new(format!("{}chats", IdBase::PREFIJO_SISTEMA)),
                varias: false,
                duenia: true,
                inversa: None,
                limite_misma_base: false,
            },
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn vista(
        &mut self,
        id: &str,
        clave: &str,
        tipo: TipoVista,
        opciones: OpcionesVista,
        visibles: &[&IdProp],
        filtro: Option<Filtro>,
        ordenes: Vec<CriterioOrden>,
        agrupar: Option<&IdProp>,
        calculos: &[(&IdProp, FuncionCalculo)],
        plantilla: &str,
    ) {
        let n = self.vistas.len();
        self.vistas.push(Vista {
            id: IdVista::new(id),
            nombre: self.tx(clave),
            tipo,
            orden: orden::renumerar(8)[n].clone(),
            filtro,
            ordenes,
            agrupar: agrupar.map(|p| Agrupacion::de(RutaProp::de(p.clone()))),
            subagrupar: None,
            visibles: visibles
                .iter()
                .map(|p| ColumnaVisible::de((*p).clone()))
                .collect(),
            calculos: calculos.iter().map(|(p, f)| ((*p).clone(), *f)).collect(),
            opciones,
            plantilla_por_defecto: Some(plantilla.into()),
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        });
    }

    fn bloque(&mut self, estilo: EstiloTexto, md: String) -> Bloque {
        let id = format!("pl{:06}", self.n_bloques);
        self.n_bloques += 1;
        Bloque {
            id: IdBloque::new(id),
            orden: Orden::new("V"),
            sangria: 0,
            clase: ClaseBloque::Texto {
                estilo,
                md,
                hecha: (estilo == EstiloTexto::Casilla).then_some(false),
            },
            resto: None,
        }
    }

    fn h2(&mut self, clave: &str) -> Bloque {
        let t = self.tx(clave);
        self.bloque(EstiloTexto::Titulo2, t)
    }

    fn parrafo(&mut self) -> Bloque {
        self.bloque(EstiloTexto::Parrafo, String::new())
    }

    fn casilla(&mut self, clave: &str) -> Bloque {
        let t = self.tx(clave);
        self.bloque(EstiloTexto::Casilla, t)
    }

    fn ordenar(cuerpo: Vec<Bloque>) -> Vec<Bloque> {
        let o = orden::renumerar(cuerpo.len().max(1));
        cuerpo
            .into_iter()
            .enumerate()
            .map(|(i, b)| Bloque {
                orden: o[i].clone(),
                ..b
            })
            .collect()
    }

    fn plantilla(
        &mut self,
        id: &str,
        clave: &str,
        valores: Vec<(IdProp, ValorPlantilla)>,
        cuerpo: Vec<Bloque>,
    ) {
        let n = self.plantillas.len();
        self.plantillas.push(Plantilla {
            id: id.into(),
            nombre: self.tx(clave),
            valores: valores.into_iter().collect(),
            cuerpo: Self::ordenar(cuerpo),
            orden: orden::renumerar(8)[n].clone(),
            borrada: None,
            resto: None,
        });
    }

    fn ejemplo(&mut self, valores: Valores, cuerpo: Vec<Bloque>) {
        self.filas
            .push((valores.into_iter().collect(), Self::ordenar(cuerpo)));
    }

    // Valores de ejemplo.
    fn texto(&self, clave: &str) -> Valor {
        Valor::Texto(self.tx(clave))
    }
    fn dia(&self, d: i64) -> Valor {
        Valor::fecha(Instante::dia(self.hoy.mas_dias(d)))
    }
    fn dia_y_hora(&self, d: i64, h: u32, m: u32) -> Valor {
        Valor::fecha(Instante::con_hora(
            self.hoy.mas_dias(d),
            Hora::hm(h, m),
            None,
        ))
    }
}

fn opcion(id: &str) -> Valor {
    Valor::Opcion(IdOpcion::new(id))
}
fn numero(n: &str) -> Valor {
    Valor::Numero(Decimal::leer(n).unwrap_or(Decimal::CERO))
}
fn literal(s: &str) -> Valor {
    Valor::Texto(s.into())
}
fn persona(nombres: &[&str]) -> Valor {
    Valor::Personas(
        nombres
            .iter()
            .map(|n| RefPersona {
                id: format!("nom:{n}"),
                nombre: (*n).into(),
            })
            .collect(),
    )
}
fn casilla_v(si: bool) -> Valor {
    Valor::Casilla(si)
}
fn fijo(v: Valor) -> ValorPlantilla {
    ValorPlantilla::Fijo(v)
}
fn cond(p: &IdProp, op: Operador, valor: Operando) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(p.clone()),
        op,
        valor: Some(valor),
    }
}
fn todas(hijos: Vec<Filtro>) -> Option<Filtro> {
    Some(Filtro::Grupo { todas: true, hijos })
}
fn por(p: &IdProp, asc: bool) -> Vec<CriterioOrden> {
    vec![CriterioOrden {
        ruta: RutaProp::de(p.clone()),
        asc,
    }]
}
fn tablero(p: &IdProp) -> OpcionesVista {
    OpcionesVista::Tablero {
        columnas_por: RutaProp::de(p.clone()),
        carriles: None,
        portada: None,
        tamano: Tamano::M,
    }
}
fn lista() -> OpcionesVista {
    OpcionesVista::Lista { mostrar: 3 }
}
fn calendario(p: &IdProp) -> OpcionesVista {
    OpcionesVista::Calendario {
        fecha: p.clone(),
        modo: ModoCal::Mes,
    }
}
fn fecha_sin_hora() -> ConfigProp {
    ConfigProp::fecha(false, false)
}
fn decimal1() -> ConfigProp {
    ConfigProp::Numero {
        formato: FormatoNumero::Decimal,
        decimales: 1,
        miles: true,
        unidad: None,
        moneda: None,
    }
}
fn linea() -> ConfigProp {
    ConfigProp::Texto { multilinea: false }
}

fn disciplina(c: &mut Constructor) -> IdProp {
    let cfg = c.opciones(&[
        ("arq", "planos_o_arquitectura", Color::Azul, None),
        ("est", "planos_o_estructura", Color::Violeta, None),
        ("ins", "planos_o_instalaciones", Color::Cian, None),
    ]);
    c.prop("dis", "planos_p_disciplina", TipoProp::Seleccion, cfg)
}

fn planos(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop(
        "tit",
        "planos_p_titulo",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let cod = c.prop("cod", "p_id", TipoProp::Id, ConfigProp::id("P-", 3));
    let cfg = c.estado(&[
        ("bor", "planos_o_borrador", Color::Gris, PorHacer),
        ("rev", "planos_o_revision", Color::Ambar, EnCurso),
        ("emi", "planos_o_emitido", Color::Verde, Hecho),
        ("anu", "planos_o_anulado", Color::Rojo, Hecho),
    ]);
    let est = c.prop("est", "p_estado", TipoProp::Estado, cfg);
    let dis = disciplina(c);
    let rev = c.prop(
        "rvn",
        "planos_p_revision",
        TipoProp::Numero,
        ConfigProp::numero(FormatoNumero::Entero),
    );
    let ent = c.prop("ent", "planos_p_entrega", TipoProp::Fecha, fecha_sin_hora());
    let res = c.prop(
        "res",
        "p_responsable",
        TipoProp::Persona,
        ConfigProp::Persona { varias: false },
    );
    let obra = c.relacion_con_chats("obr", "p_obra");
    c.prop(
        "arc",
        "planos_p_archivo",
        TipoProp::Archivos,
        ConfigProp::archivos(),
    );
    let cuerpo = vec![
        c.h2("planos_s_cambios"),
        c.parrafo(),
        c.h2("planos_s_observaciones"),
        c.parrafo(),
    ];
    c.plantilla(
        "nuevo",
        "planos_t_nuevo",
        vec![
            (est.clone(), fijo(opcion("bor"))),
            (res.clone(), ValorPlantilla::Yo),
            (obra, ValorPlantilla::EstaPagina),
        ],
        cuerpo,
    );
    c.vista(
        "todos",
        "v_todos",
        TipoVista::Tabla,
        OpcionesVista::tabla(),
        &[&tit, &cod, &est, &dis, &rev, &ent, &res],
        None,
        por(&tit, true),
        Some(&dis),
        &[
            (&tit, FuncionCalculo::Contar),
            (&est, FuncionCalculo::PctGrupoHecho),
        ],
        "nuevo",
    );
    c.vista(
        "estado",
        "v_por_estado",
        TipoVista::Tablero,
        tablero(&est),
        &[&tit, &dis, &rev],
        todas(vec![cond(
            &est,
            Operador::NoEs,
            Operando::Lit(opcion("anu")),
        )]),
        Vec::new(),
        Some(&est),
        &[],
        "nuevo",
    );
    for (e, o, d, r, dia, quien) in [
        ("planos_e1", "emi", "arq", "2", -12, "Marta G."),
        ("planos_e2", "rev", "arq", "1", 5, "Marta G."),
        ("planos_e3", "rev", "est", "3", 9, "Íñigo L."),
        ("planos_e4", "bor", "ins", "0", 21, "Sara P."),
    ] {
        let v = vec![
            (tit.clone(), c.texto(e)),
            (est.clone(), opcion(o)),
            (dis.clone(), opcion(d)),
            (rev.clone(), numero(r)),
            (ent.clone(), c.dia(dia)),
            (res.clone(), persona(&[quien])),
        ];
        c.ejemplo(v, Vec::new());
    }
}

fn rfi(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop(
        "tit",
        "rfi_p_pregunta",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let cod = c.prop("cod", "p_id", TipoProp::Id, ConfigProp::id("RFI-", 3));
    let cfg = c.estado(&[
        ("abi", "rfi_o_abierta", Color::Rojo, PorHacer),
        ("res", "rfi_o_respondida", Color::Ambar, EnCurso),
        ("cer", "rfi_o_cerrada", Color::Verde, Hecho),
    ]);
    let est = c.prop("est", "p_estado", TipoProp::Estado, cfg);
    let para = c.prop(
        "par",
        "rfi_p_dirigida",
        TipoProp::Persona,
        ConfigProp::Persona { varias: false },
    );
    let plazo = c.prop("plz", "rfi_p_plazo", TipoProp::Fecha, fecha_sin_hora());
    let dis = disciplina(c);
    let obra = c.relacion_con_chats("obr", "p_obra");
    let resp = c.prop(
        "rsp",
        "rfi_p_respuesta",
        TipoProp::Texto,
        ConfigProp::texto(),
    );
    let cuerpo = vec![
        c.h2("rfi_s_pregunta"),
        c.parrafo(),
        c.h2("rfi_s_respuesta"),
        c.parrafo(),
        c.h2("rfi_s_documentos"),
        c.parrafo(),
    ];
    c.plantilla(
        "nueva",
        "rfi_t_nueva",
        vec![
            (est.clone(), fijo(opcion("abi"))),
            (obra, ValorPlantilla::EstaPagina),
        ],
        cuerpo,
    );
    c.vista(
        "abiertas",
        "rfi_v_abiertas",
        TipoVista::Tabla,
        OpcionesVista::tabla(),
        &[&tit, &cod, &est, &para, &plazo, &dis],
        todas(vec![cond(
            &est,
            Operador::NoEs,
            Operando::Lit(opcion("cer")),
        )]),
        por(&plazo, true),
        None,
        &[(&tit, FuncionCalculo::Contar)],
        "nueva",
    );
    c.vista(
        "estado",
        "v_por_estado",
        TipoVista::Tablero,
        tablero(&est),
        &[&tit, &para, &plazo],
        None,
        Vec::new(),
        Some(&est),
        &[],
        "nueva",
    );
    for (e, o, quien, dia, d, r) in [
        ("rfi_e1", "abi", "Íñigo L.", 3, "est", None),
        ("rfi_e2", "res", "Marta G.", -2, "arq", Some("rfi_r2")),
        ("rfi_e3", "abi", "Sara P.", 6, "ins", None),
        ("rfi_e4", "cer", "Marta G.", -15, "arq", Some("rfi_r4")),
    ] {
        let mut v = vec![
            (tit.clone(), c.texto(e)),
            (est.clone(), opcion(o)),
            (para.clone(), persona(&[quien])),
            (plazo.clone(), c.dia(dia)),
            (dis.clone(), opcion(d)),
        ];
        if let Some(r) = r {
            v.push((resp.clone(), c.texto(r)));
        }
        c.ejemplo(v, Vec::new());
    }
}

fn incidencias(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop(
        "tit",
        "inc_p_descripcion",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let cod = c.prop("cod", "p_id", TipoProp::Id, ConfigProp::id("INC-", 3));
    let cfg = c.estado(&[
        ("pen", "o_pendiente", Color::Rojo, PorHacer),
        ("cur", "o_en_curso", Color::Ambar, EnCurso),
        ("res", "inc_o_resuelta", Color::Verde, Hecho),
    ]);
    let est = c.prop("est", "p_estado", TipoProp::Estado, cfg);
    let cfg = c.opciones(&[
        ("alt", "inc_o_alta", Color::Rojo, None),
        ("med", "inc_o_media", Color::Ambar, None),
        ("baj", "inc_o_baja", Color::Gris, None),
    ]);
    let pri = c.prop("pri", "inc_p_prioridad", TipoProp::Seleccion, cfg);
    let zona = c.prop("zon", "inc_p_zona", TipoProp::Texto, linea());
    let res = c.prop(
        "res",
        "p_responsable",
        TipoProp::Persona,
        ConfigProp::Persona { varias: false },
    );
    let lim = c.prop("lim", "inc_p_limite", TipoProp::Fecha, fecha_sin_hora());
    c.prop(
        "fot",
        "inc_p_fotos",
        TipoProp::Archivos,
        ConfigProp::archivos(),
    );
    let obra = c.relacion_con_chats("obr", "p_obra");
    let cuerpo = vec![
        c.h2("inc_s_que"),
        c.parrafo(),
        c.h2("inc_s_fotos"),
        c.h2("inc_s_solucion"),
        c.parrafo(),
    ];
    c.plantilla(
        "nueva",
        "inc_t_nueva",
        vec![
            (est.clone(), fijo(opcion("pen"))),
            (pri.clone(), fijo(opcion("med"))),
            (obra, ValorPlantilla::EstaPagina),
        ],
        cuerpo,
    );
    c.vista(
        "estado",
        "v_por_estado",
        TipoVista::Tablero,
        tablero(&est),
        &[&tit, &cod, &pri, &zona],
        None,
        Vec::new(),
        Some(&est),
        &[],
        "nueva",
    );
    c.vista(
        "urgentes",
        "inc_v_urgentes",
        TipoVista::Lista,
        lista(),
        &[&tit, &zona, &lim, &res],
        todas(vec![
            cond(&pri, Operador::Es, Operando::Lit(opcion("alt"))),
            cond(&est, Operador::NoEs, Operando::Lit(opcion("res"))),
        ]),
        por(&lim, true),
        None,
        &[],
        "nueva",
    );
    c.vista(
        "todos",
        "v_todos",
        TipoVista::Tabla,
        OpcionesVista::tabla(),
        &[&tit, &cod, &est, &pri, &zona, &res, &lim],
        None,
        Vec::new(),
        None,
        &[
            (&tit, FuncionCalculo::Contar),
            (&est, FuncionCalculo::PctGrupoHecho),
        ],
        "nueva",
    );
    for (e, o, p, z, quien, dia) in [
        ("inc_e1", "pen", "alt", "inc_z1", "Íñigo L.", 2),
        ("inc_e2", "pen", "med", "inc_z2", "Sara P.", 7),
        ("inc_e3", "cur", "baj", "inc_z3", "Marta G.", 4),
        ("inc_e4", "res", "med", "inc_z4", "Íñigo L.", -3),
    ] {
        let v = vec![
            (tit.clone(), c.texto(e)),
            (est.clone(), opcion(o)),
            (pri.clone(), opcion(p)),
            (zona.clone(), c.texto(z)),
            (res.clone(), persona(&[quien])),
            (lim.clone(), c.dia(dia)),
        ];
        c.ejemplo(v, Vec::new());
    }
}

fn actas(c: &mut Constructor) {
    let tit = c.prop(
        "tit",
        "actas_p_titulo",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let fecha = c.prop_con(
        "fec",
        "actas_p_fecha",
        TipoProp::Fecha,
        ConfigProp::fecha(true, false),
        true,
    );
    let cfg = c.opciones(&[
        ("sem", "actas_o_semanal", Color::Azul, None),
        ("ext", "actas_o_extraordinaria", Color::Ambar, None),
        ("rec", "actas_o_recepcion", Color::Verde, None),
    ]);
    let tipo = c.prop("tip", "actas_p_tipo", TipoProp::Seleccion, cfg);
    let asis = c.prop(
        "asi",
        "actas_p_asistentes",
        TipoProp::Persona,
        ConfigProp::Persona { varias: true },
    );
    let acu = c.prop(
        "acu",
        "actas_p_acuerdos",
        TipoProp::Texto,
        ConfigProp::texto(),
    );
    let firm = c.prop(
        "fir",
        "actas_p_firmada",
        TipoProp::Casilla,
        ConfigProp::Ninguna,
    );
    let obra = c.relacion_con_chats("obr", "p_obra");
    let base_t = |tipo_: &str| {
        vec![
            (fecha.clone(), ValorPlantilla::Ahora),
            (tipo.clone(), fijo(opcion(tipo_))),
            (asis.clone(), ValorPlantilla::Yo),
            (obra.clone(), ValorPlantilla::EstaPagina),
        ]
    };
    let cuerpo = vec![
        c.h2("actas_s_asistentes"),
        c.parrafo(),
        c.h2("actas_s_trabajos"),
        c.parrafo(),
        c.h2("actas_s_acuerdos"),
        c.parrafo(),
        c.h2("inc_s_fotos"),
    ];
    c.plantilla("semanal", "actas_t_semanal", base_t("sem"), cuerpo);
    let cuerpo = vec![
        c.h2("actas_s_estancias"),
        c.casilla("actas_s_cocina"),
        c.casilla("actas_s_banos"),
        c.casilla("actas_s_dormitorios"),
        c.h2("inc_s_fotos"),
    ];
    c.plantilla("recepcion", "actas_t_recepcion", base_t("rec"), cuerpo);
    c.vista(
        "recientes",
        "actas_v_recientes",
        TipoVista::Lista,
        lista(),
        &[&tit, &fecha, &tipo, &firm],
        None,
        por(&fecha, false),
        None,
        &[],
        "semanal",
    );
    c.vista(
        "calendario",
        "v_calendario",
        TipoVista::Calendario,
        calendario(&fecha),
        &[&tit, &tipo],
        None,
        Vec::new(),
        None,
        &[],
        "semanal",
    );
    let a1 = c.tx("actas_a1");
    let cuerpo = vec![c.h2("actas_s_trabajos"), c.bloque(EstiloTexto::Parrafo, a1)];
    let v = vec![
        (tit.clone(), c.texto("actas_e1")),
        (fecha.clone(), c.dia_y_hora(-14, 10, 0)),
        (tipo.clone(), opcion("sem")),
        (asis.clone(), persona(&["Marta G.", "Íñigo L."])),
        (acu.clone(), c.texto("actas_a1")),
        (firm.clone(), casilla_v(true)),
    ];
    c.ejemplo(v, cuerpo);
    let v = vec![
        (tit.clone(), c.texto("actas_e2")),
        (fecha.clone(), c.dia_y_hora(-7, 10, 0)),
        (tipo.clone(), opcion("sem")),
        (asis.clone(), persona(&["Marta G.", "Sara P."])),
        (firm.clone(), casilla_v(true)),
    ];
    c.ejemplo(v, Vec::new());
    let v = vec![
        (tit.clone(), c.texto("actas_e3")),
        (fecha.clone(), c.dia_y_hora(-3, 17, 30)),
        (tipo.clone(), opcion("ext")),
        (asis.clone(), persona(&["Marta G."])),
        (acu.clone(), c.texto("actas_a3")),
        (firm.clone(), casilla_v(false)),
    ];
    c.ejemplo(v, Vec::new());
    let v = vec![
        (tit, c.texto("actas_e4")),
        (fecha, c.dia_y_hora(4, 9, 30)),
        (tipo, opcion("rec")),
        (asis, persona(&["Marta G.", "Íñigo L.", "Sara P."])),
    ];
    c.ejemplo(v, Vec::new());
}

fn asignaturas(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop(
        "tit",
        "asig_p_nombre",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let cfg = c.opciones(&[
        ("c1", "asig_o_primero", Color::Azul, None),
        ("c2", "asig_o_segundo", Color::Violeta, None),
    ]);
    let cua = c.prop("cua", "asig_p_cuatrimestre", TipoProp::Seleccion, cfg);
    let prof = c.prop("pro", "asig_p_profesor", TipoProp::Texto, linea());
    let cred = c.prop("cre", "asig_p_creditos", TipoProp::Numero, decimal1());
    let cfg = c.estado(&[
        ("pen", "o_pendiente", Color::Gris, PorHacer),
        ("cur", "asig_o_cursando", Color::Azul, EnCurso),
        ("apr", "asig_o_aprobada", Color::Verde, Hecho),
    ]);
    let est = c.prop("est", "p_estado", TipoProp::Estado, cfg);
    let nota = c.prop("not", "asig_p_nota", TipoProp::Numero, decimal1());
    c.prop(
        "url",
        "asig_p_aula_virtual",
        TipoProp::Url,
        ConfigProp::Ninguna,
    );
    let cuerpo = vec![
        c.h2("asig_s_temario"),
        c.parrafo(),
        c.h2("asig_s_evaluacion"),
        c.parrafo(),
        c.h2("asig_s_apuntes"),
        c.parrafo(),
    ];
    c.plantilla(
        "nueva",
        "asig_t_nueva",
        vec![(est.clone(), fijo(opcion("cur")))],
        cuerpo,
    );
    c.vista(
        "todos",
        "v_todos",
        TipoVista::Tabla,
        OpcionesVista::tabla(),
        &[&tit, &cua, &prof, &cred, &est, &nota],
        None,
        Vec::new(),
        Some(&cua),
        &[
            (&cred, FuncionCalculo::Suma),
            (&nota, FuncionCalculo::Media),
        ],
        "nueva",
    );
    c.vista(
        "estado",
        "v_por_estado",
        TipoVista::Tablero,
        tablero(&est),
        &[&tit, &cua, &cred],
        None,
        Vec::new(),
        Some(&est),
        &[],
        "nueva",
    );
    for (e, q, p, cr, o, n) in [
        ("asig_e1", "c1", "Dra. Ruiz", "6", "apr", Some("7.5")),
        ("asig_e2", "c2", "Dr. Okafor", "6", "cur", None),
        ("asig_e3", "c1", "Prof. Lindqvist", "4.5", "cur", None),
        ("asig_e4", "c2", "Dra. Ferrer", "3", "pen", None),
    ] {
        let mut v = vec![
            (tit.clone(), c.texto(e)),
            (cua.clone(), opcion(q)),
            (prof.clone(), literal(p)),
            (cred.clone(), numero(cr)),
            (est.clone(), opcion(o)),
        ];
        if let Some(n) = n {
            v.push((nota.clone(), numero(n)));
        }
        c.ejemplo(v, Vec::new());
    }
}

fn trabajos(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop(
        "tit",
        "trab_p_titulo",
        TipoProp::Titulo,
        ConfigProp::Ninguna,
    );
    let asig = c.prop("asi", "asig_p_nombre", TipoProp::Texto, linea());
    let ent = c.prop_con(
        "ent",
        "trab_p_entrega",
        TipoProp::Fecha,
        fecha_sin_hora(),
        true,
    );
    let cfg = c.estado(&[
        ("emp", "trab_o_por_empezar", Color::Gris, PorHacer),
        ("cur", "o_en_curso", Color::Ambar, EnCurso),
        ("ent", "trab_o_entregado", Color::Verde, Hecho),
    ]);
    let est = c.prop("est", "p_estado", TipoProp::Estado, cfg);
    let grupo = c.prop(
        "gru",
        "trab_p_en_grupo",
        TipoProp::Casilla,
        ConfigProp::Ninguna,
    );
    let nota = c.prop("not", "asig_p_nota", TipoProp::Numero, decimal1());
    c.prop("url", "trab_p_enlace", TipoProp::Url, ConfigProp::Ninguna);
    let cuerpo = vec![
        c.h2("trab_s_enunciado"),
        c.parrafo(),
        c.h2("trab_s_borrador"),
        c.parrafo(),
        c.h2("trab_s_entregado"),
        c.parrafo(),
    ];
    c.plantilla(
        "nueva",
        "trab_t_nuevo",
        vec![(est.clone(), fijo(opcion("emp")))],
        cuerpo,
    );
    c.vista(
        "estado",
        "v_por_estado",
        TipoVista::Tablero,
        tablero(&est),
        &[&tit, &asig, &ent],
        None,
        Vec::new(),
        Some(&est),
        &[],
        "nueva",
    );
    c.vista(
        "calendario",
        "v_calendario",
        TipoVista::Calendario,
        calendario(&ent),
        &[&tit, &asig],
        None,
        Vec::new(),
        None,
        &[],
        "nueva",
    );
    c.vista(
        "todos",
        "v_todos",
        TipoVista::Tabla,
        OpcionesVista::tabla(),
        &[&tit, &asig, &ent, &est, &grupo, &nota],
        None,
        por(&ent, true),
        None,
        &[],
        "nueva",
    );
    for (e, a, dia, o, g, n) in [
        ("trab_e1", "asig_e2", 6, "cur", Some(true), None),
        ("trab_e2", "asig_e3", 20, "emp", Some(true), None),
        ("trab_e3", "asig_e1", -4, "ent", None, Some("8")),
        ("trab_e4", "asig_e4", 12, "emp", None, None),
    ] {
        let mut v = vec![
            (tit.clone(), c.texto(e)),
            (asig.clone(), c.texto(a)),
            (ent.clone(), c.dia(dia)),
            (est.clone(), opcion(o)),
        ];
        if let Some(g) = g {
            v.push((grupo.clone(), casilla_v(g)));
        }
        if let Some(n) = n {
            v.push((nota.clone(), numero(n)));
        }
        c.ejemplo(v, Vec::new());
    }
}

fn examenes(c: &mut Constructor) {
    use GrupoEstado::*;
    let tit = c.prop("tit", "exa_p_examen", TipoProp::Titulo, ConfigProp::Ninguna);
    let fecha = c.prop_con(
        "fec",
        "exa_p_fecha",
        TipoProp::Fecha,
        ConfigProp::fecha(true, false),
        true,
    );
    let aula = c.prop("aul", "exa_p_aula", TipoProp::Texto, linea());
    let cfg = c.opciones(&[
        ("par", "exa_o_parcial", Color::Azul, None),
        ("fin", "exa_o_final", Color::Rojo, None),
        ("rec", "exa_o_recuperacion", Color::Ambar, None),
    ]);
    let tipo = c.prop("tip", "exa_p_tipo", TipoProp::Seleccion, cfg);
    let temas = c.prop("tem", "exa_p_temas", TipoProp::Texto, ConfigProp::texto());
    let cfg = c.estado(&[
        ("sin", "exa_o_sin_empezar", Color::Gris, PorHacer),
        ("rep", "exa_o_repasando", Color::Ambar, EnCurso),
        ("lis", "exa_o_listo", Color::Verde, Hecho),
    ]);
    let prep = c.prop("pre", "exa_p_preparacion", TipoProp::Estado, cfg);
    let nota = c.prop("not", "asig_p_nota", TipoProp::Numero, decimal1());
    let cuerpo = vec![
        c.h2("exa_s_temas"),
        c.parrafo(),
        c.h2("exa_s_dudas"),
        c.parrafo(),
        c.h2("exa_s_resumen"),
        c.parrafo(),
    ];
    c.plantilla(
        "nuevo",
        "exa_t_nuevo",
        vec![
            (tipo.clone(), fijo(opcion("par"))),
            (prep.clone(), fijo(opcion("sin"))),
        ],
        cuerpo,
    );
    c.vista(
        "proximos",
        "exa_v_proximos",
        TipoVista::Lista,
        lista(),
        &[&tit, &fecha, &aula, &prep],
        todas(vec![cond(
            &fecha,
            Operador::EnODespues,
            Operando::FechaRel(RelativaFecha::Hoy, 0),
        )]),
        por(&fecha, true),
        None,
        &[],
        "nuevo",
    );
    c.vista(
        "calendario",
        "v_calendario",
        TipoVista::Calendario,
        calendario(&fecha),
        &[&tit, &aula],
        None,
        Vec::new(),
        None,
        &[],
        "nuevo",
    );
    for (e, (d, h, m), a, t, te, p, n) in [
        (
            "exa_e1",
            (8, 9, 0),
            "A-2.3",
            "par",
            Some("exa_t1"),
            "rep",
            None,
        ),
        ("exa_e2", (25, 16, 0), "B-1.1", "fin", None, "sin", None),
        ("exa_e3", (15, 11, 30), "T-04", "par", None, "sin", None),
        (
            "exa_e4",
            (-10, 10, 0),
            "A-0.2",
            "rec",
            None,
            "lis",
            Some("6.5"),
        ),
    ] {
        let mut v = vec![
            (tit.clone(), c.texto(e)),
            (fecha.clone(), c.dia_y_hora(d, h, m)),
            (aula.clone(), literal(a)),
            (tipo.clone(), opcion(t)),
            (prep.clone(), opcion(p)),
        ];
        if let Some(te) = te {
            v.push((temas.clone(), c.texto(te)));
        }
        if let Some(n) = n {
            v.push((nota.clone(), numero(n)));
        }
        c.ejemplo(v, Vec::new());
    }
}

/// Todas, en el orden en que se enseñan.
pub const TODAS: [PlantillaDeSerie; 7] = [
    PlantillaDeSerie {
        id: "planos",
        grupo: GrupoDePlantillas::Obra,
        icono: "📐",
        prefijo: "planos",
        hacer: planos,
    },
    PlantillaDeSerie {
        id: "rfi",
        grupo: GrupoDePlantillas::Obra,
        icono: "❓",
        prefijo: "rfi",
        hacer: rfi,
    },
    PlantillaDeSerie {
        id: "incidencias",
        grupo: GrupoDePlantillas::Obra,
        icono: "⚠️",
        prefijo: "inc",
        hacer: incidencias,
    },
    PlantillaDeSerie {
        id: "actas",
        grupo: GrupoDePlantillas::Obra,
        icono: "📝",
        prefijo: "actas",
        hacer: actas,
    },
    PlantillaDeSerie {
        id: "asignaturas",
        grupo: GrupoDePlantillas::Estudios,
        icono: "📚",
        prefijo: "asig",
        hacer: asignaturas,
    },
    PlantillaDeSerie {
        id: "trabajos",
        grupo: GrupoDePlantillas::Estudios,
        icono: "📄",
        prefijo: "trab",
        hacer: trabajos,
    },
    PlantillaDeSerie {
        id: "examenes",
        grupo: GrupoDePlantillas::Estudios,
        icono: "🗓️",
        prefijo: "exa",
        hacer: examenes,
    },
];

/// La de ese id.
pub fn de(id: &str) -> Option<&'static PlantillaDeSerie> {
    TODAS.iter().find(|p| p.id == id)
}
