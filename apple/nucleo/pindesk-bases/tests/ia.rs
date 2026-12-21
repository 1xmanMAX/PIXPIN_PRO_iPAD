//! IA dentro de Colecciones (PT10): `LectorDeRespuestaTest`,
//! `InterpreteTest`, `AsistenteDeFilasTest` y `PrecisionDeCamposTest` de
//! Android (231537ab3b), con un proveedor falso. Nada sale a la red.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use pindesk_bases::conectores::json_ordenado::{self as jo, Valor as V};
use pindesk_bases::conversion::ContextoDeConversion;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::ia::interprete::normal;
use pindesk_bases::ia::*;
use pindesk_bases::json::Json;
use pindesk_bases::modelo::*;
use pindesk_bases::orden;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{CodigoDeValidacion, Operacion};

// ─────────────────────────────── Apoyo ───────────────────────────────

fn hoy() -> Dia {
    Dia::nuevo(2026, 12, 13).unwrap()
}

fn dia(a: i32, m: u32, d: u32) -> Dia {
    Dia::nuevo(a, m, d).unwrap()
}

fn base_de(id: &str, nombre: &str, props: Vec<Propiedad>) -> Base {
    let mut b = Muestras::registro_de_planos(Some(IdBase::new(id)));
    b.nombre = nombre.into();
    let mut v = b.vistas[0].clone();
    v.ordenes.clear();
    v.agrupar = None;
    v.calculos.clear();
    v.visibles = props
        .iter()
        .map(|p| ColumnaVisible::de(p.id.clone()))
        .collect();
    b.vistas = vec![v];
    b.propiedades = props;
    b
}

fn opciones(l: Vec<Opcion>) -> ConfigProp {
    ConfigProp::Opciones(Opciones::de(l))
}

fn acuerdos_con(id: &str) -> Base {
    let ord = orden::renumerar(6);
    let o = Opcion::nueva;
    let props = vec![
        Propiedad::nueva(
            IdProp::new("tit101"),
            "Acuerdo",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            ord[0].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("res101"),
            "Responsable",
            TipoProp::Persona,
            ConfigProp::Persona { varias: false },
            ord[1].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("lim101"),
            "Fecha límite",
            TipoProp::Fecha,
            ConfigProp::fecha(false, false),
            ord[2].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("est101"),
            "Estado",
            TipoProp::Estado,
            opciones(vec![
                o(
                    "pen",
                    "Pendiente",
                    Color::Gris,
                    "V",
                    Some(GrupoEstado::PorHacer),
                ),
                o(
                    "cur",
                    "En curso",
                    Color::Ambar,
                    "k",
                    Some(GrupoEstado::EnCurso),
                ),
                o("hec", "Hecho", Color::Verde, "s", Some(GrupoEstado::Hecho)),
            ]),
            ord[3].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("obr101"),
            "Obra",
            TipoProp::Seleccion,
            opciones(vec![
                o("nv3", "Nave 3", Color::Azul, "V", None),
                o("olm", "Calle Olmo", Color::Violeta, "k", None),
                o("csu", "Colegio Sur", Color::Cian, "s", None),
            ]),
            ord[4].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("arc101"),
            "Origen",
            TipoProp::Archivos,
            ConfigProp::archivos(),
            ord[5].clone(),
        ),
    ];
    base_de(id, "Acuerdos de obra", props)
}

fn acuerdos() -> Base {
    acuerdos_con("Acuerdos01")
}

fn mediciones() -> Base {
    let ord = orden::renumerar(7);
    let o = Opcion::nueva;
    let props = vec![
        Propiedad::nueva(
            IdProp::new("tit201"),
            "Partida",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            ord[0].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("cap201"),
            "Capítulo",
            TipoProp::Seleccion,
            opciones(vec![
                o("dem", "Demoliciones", Color::Gris, "V", None),
                o("cim", "Cimentación", Color::Ambar, "c", None),
                o("est", "Estructura", Color::Violeta, "k", None),
                o("alb", "Albañilería", Color::Rojo, "p", None),
                o("ins", "Instalaciones", Color::Cian, "s", None),
            ]),
            ord[1].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("uni201"),
            "Unidad",
            TipoProp::Seleccion,
            opciones(vec![
                o("m1", "m", Color::Gris, "V", None),
                o("m2", "m²", Color::Gris, "c", None),
                o("m3", "m³", Color::Gris, "k", None),
                o("ud", "ud", Color::Gris, "p", None),
                o("kg", "kg", Color::Gris, "s", None),
            ]),
            ord[2].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("can201"),
            "Cantidad",
            TipoProp::Numero,
            ConfigProp::Numero {
                formato: FormatoNumero::Decimal,
                decimales: 2,
                miles: true,
                unidad: None,
                moneda: None,
            },
            ord[3].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("pre201"),
            "Precio unitario",
            TipoProp::Numero,
            ConfigProp::Numero {
                formato: FormatoNumero::Moneda,
                decimales: 0,
                miles: true,
                unidad: None,
                moneda: Some("EUR".into()),
            },
            ord[4].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("rev201"),
            "Revisada",
            TipoProp::Casilla,
            ConfigProp::Ninguna,
            ord[5].clone(),
        ),
        Propiedad::nueva(
            IdProp::new("arc201"),
            "Origen",
            TipoProp::Archivos,
            ConfigProp::archivos(),
            ord[6].clone(),
        ),
    ];
    base_de("Medicion01", "Mediciones", props)
}

fn planos() -> Base {
    Muestras::registro_de_planos(None)
}

fn por_nombre(n: &str) -> Base {
    match n {
        "acuerdos" => acuerdos(),
        "mediciones" => mediciones(),
        "planos" => planos(),
        otro => panic!("coleccion de prueba desconocida: {otro}"),
    }
}

fn prop(b: &Base, id: &str) -> Propiedad {
    b.propiedad(&IdProp::new(id)).unwrap().clone()
}

/// El proveedor falso: contesta lo que se le dice y apunta lo que recibe.
struct ProveedorFalso {
    disponible: Disponibilidad,
    lee_pdf: bool,
    ve_imagenes: bool,
    contestar: Box<dyn Fn(&PeticionDeIa) -> String>,
    recibidas: Rc<RefCell<Vec<PeticionDeIa>>>,
}

impl ProveedorFalso {
    fn new(contestar: impl Fn(&PeticionDeIa) -> String + 'static) -> Self {
        ProveedorFalso {
            disponible: Disponibilidad::Lista("Falso".into()),
            lee_pdf: false,
            ve_imagenes: true,
            contestar: Box::new(contestar),
            recibidas: Rc::default(),
        }
    }

    fn fijo(s: &str) -> Self {
        let s = s.to_string();
        Self::new(move |_| s.clone())
    }

    fn que_no_pide() -> Self {
        Self::new(|_| panic!("no debe pedir"))
    }

    fn con(mut self, d: Disponibilidad) -> Self {
        self.disponible = d;
        self
    }
}

impl ProveedorDeIa for ProveedorFalso {
    fn disponibilidad(&self) -> Disponibilidad {
        self.disponible.clone()
    }
    fn lee_pdf(&self) -> bool {
        self.lee_pdf
    }
    fn ve_imagenes(&self) -> bool {
        self.ve_imagenes
    }
    fn pedir(&self, p: &PeticionDeIa) -> Result<String, FalloDeIa> {
        self.recibidas.borrow_mut().push(p.clone());
        Ok((self.contestar)(p))
    }
}

fn asistente(p: ProveedorFalso) -> AsistenteDeFilas {
    AsistenteDeFilas::new(Box::new(p), hoy(), "UTC")
        .con_azar(pindesk_bases::repositorio::Azar::new(9))
}

fn interprete(b: &Base) -> Interprete<'static> {
    asistente(ProveedorFalso::fijo("")).interprete_de(b, TitulosDeRelacion::ninguna())
}

fn j(s: &str) -> V {
    jo::leer(s).unwrap_or_else(|| panic!("json de prueba: {s}"))
}

// ─────────────────────────────── LectorDeRespuesta ───────────────────────────────

fn titulos(l: Option<lector_de_respuesta::Leido>) -> Vec<String> {
    l.unwrap()
        .filas
        .iter()
        .map(|f| match f {
            V::Objeto(o) => match &o.iter().find(|(k, _)| k == "t").unwrap().1 {
                V::Texto(s) => s.clone(),
                otro => panic!("{otro:?}"),
            },
            otro => panic!("{otro:?}"),
        })
        .collect()
}

#[test]
fn lector_json_limpio() {
    let l = LectorDeRespuesta::leer(r#"{"filas":[{"t":"a"},{"t":"b"}]}"#);
    assert!(!l.as_ref().unwrap().reparada);
    assert_eq!(titulos(l), ["a", "b"]);
}

#[test]
fn lector_bloque_de_codigo_y_frases_alrededor() {
    let l =
        LectorDeRespuesta::leer("Aquí tienes:\n```json\n{\"filas\":[{\"t\":\"a\"}]}\n```\nSaludos");
    assert!(l.as_ref().unwrap().reparada);
    assert_eq!(titulos(l), ["a"]);
}

#[test]
fn lector_frase_delante_sin_bloque() {
    assert_eq!(
        titulos(LectorDeRespuesta::leer(
            "Estas son: {\"filas\":[{\"t\":\"a\"}]} ¡listo!"
        )),
        ["a"]
    );
}

#[test]
fn lector_lista_suelta_y_objeto_suelto() {
    assert_eq!(
        titulos(LectorDeRespuesta::leer(r#"[{"t":"a"},{"t":"b"}]"#)),
        ["a", "b"]
    );
    assert_eq!(titulos(LectorDeRespuesta::leer(r#"{"t":"a"}"#)), ["a"]);
    assert_eq!(
        titulos(LectorDeRespuesta::leer(r#"{"rows":[{"t":"a"}]}"#)),
        ["a"]
    );
}

#[test]
fn lector_comas_colgando_comentarios_y_comillas_tipograficas() {
    let l = LectorDeRespuesta::leer(
        "{“filas”: [ {“t”: “a”,}, // nota\n {\"t\": \"b\" /* otra */ }, ], }",
    );
    assert!(l.as_ref().unwrap().reparada);
    assert_eq!(titulos(l), ["a", "b"]);
}

#[test]
fn lector_una_coma_dentro_de_un_texto_no_se_toca() {
    assert_eq!(
        titulos(LectorDeRespuesta::leer(r#"{"filas":[{"t":"a, }"}]}"#)),
        ["a, }"]
    );
}

#[test]
fn lector_respuesta_cortada_hasta_el_ultimo_elemento_completo() {
    let l = LectorDeRespuesta::leer(r#"{"filas":[{"t":"a"},{"t":"b"},{"t":"c","x":"sin term"#);
    assert!(l.as_ref().unwrap().cortada);
    assert_eq!(titulos(l), ["a", "b"]);
}

#[test]
fn lector_lo_que_no_es_json_no_se_lee() {
    assert!(LectorDeRespuesta::leer("").is_none());
    assert!(LectorDeRespuesta::leer("No he encontrado ninguna tabla en la imagen.").is_none());
    assert!(LectorDeRespuesta::leer("\"solo una cadena\"").is_none());
    assert!(LectorDeRespuesta::leer("{{{{").is_none());
}

#[test]
fn lector_objeto_vacio_son_cero_filas() {
    assert_eq!(LectorDeRespuesta::leer("{}").unwrap().filas.len(), 0);
    assert_eq!(
        LectorDeRespuesta::leer(r#"{"filas":[]}"#)
            .unwrap()
            .filas
            .len(),
        0
    );
}

// ─────────────────────────────── Interprete ───────────────────────────────

fn numero(v: &ValorPropuesto) -> Decimal {
    match v.valor.as_ref().unwrap() {
        Valor::Numero(n) => *n,
        otro => panic!("{otro:?}"),
    }
}

fn op(id: &str) -> Valor {
    Valor::Opcion(IdOpcion::new(id))
}

fn ops(ids: &[&str]) -> Valor {
    Valor::Opciones(ids.iter().map(|i| IdOpcion::new(*i)).collect())
}

fn d(s: &str) -> Decimal {
    Decimal::leer(s).unwrap()
}

#[test]
fn interprete_numeros_tal_cual_y_raros() {
    let med = mediciones();
    let im = interprete(&med);
    let can = prop(&med, "can201");
    assert_eq!(
        im.valor(&can, &j("12.5"), None).unwrap().estado,
        EstadoDeValor::Bien
    );
    let n = |s: &str| numero(&im.valor(&can, &j(s), None).unwrap());
    assert_eq!(n("\"42,75 m3\""), d("42.75"));
    assert_eq!(n("\"3.850\""), d("3850"));
    assert_eq!(n("\"1.250,00 €\""), d("1250"));
    assert_eq!(n("\"23,80 €/m2\""), d("23.8"));
    assert_eq!(n("\"aprox. 3 ud\""), d("3"));
    assert_eq!(
        im.valor(&can, &j("\"42,75 m3\""), None).unwrap().estado,
        EstadoDeValor::Convertido
    );
    let mal = im.valor(&can, &j("\"dos\""), None).unwrap();
    assert_eq!(mal.estado, EstadoDeValor::Rechazado);
    assert_eq!(mal.motivo, Some(CodigoDeValidacion::NumeroNoValido));
    assert!(mal.valor.is_none());
    assert_eq!(
        im.valor(&can, &j("true"), None).unwrap().estado,
        EstadoDeValor::Rechazado
    );
}

#[test]
fn interprete_la_validacion_manda_19_cifras_se_rechazan() {
    let med = mediciones();
    let r = interprete(&med)
        .valor(&prop(&med, "can201"), &j("1234567890123456789"), None)
        .unwrap();
    assert_eq!(r.estado, EstadoDeValor::Rechazado);
    assert_eq!(r.motivo, Some(CodigoDeValidacion::DemasiadasCifras));
}

#[test]
fn interprete_opciones_exactas_sin_tildes_con_errata_y_sin_casar() {
    let (med, acu, pla) = (mediciones(), acuerdos(), planos());
    let (im, ia, ip) = (interprete(&med), interprete(&acu), interprete(&pla));
    let uni = prop(&med, "uni201");
    let o = |s: &str| im.valor(&uni, &j(s), None).unwrap();
    let m2 = o("\"m²\"");
    assert_eq!((m2.valor, m2.estado), (Some(op("m2")), EstadoDeValor::Bien));
    assert_eq!(o("\"m3\"").valor, Some(op("m3")));
    assert_eq!(o("\"m2\"").valor, Some(op("m2")));
    assert_eq!(o("\"unidades\"").estado, EstadoDeValor::Rechazado);
    let est = prop(&pla, "est001");
    assert_eq!(
        ip.valor(&est, &j("\"Emitida\""), None).unwrap().valor,
        Some(op("emi"))
    );
    assert_eq!(
        ip.valor(&est, &j("\"en revision\""), None).unwrap().valor,
        Some(op("rev"))
    );
    assert_eq!(
        ip.valor(&prop(&pla, "dis001"), &j("\"Estructuras\""), None)
            .unwrap()
            .valor,
        Some(op("est"))
    );
    assert_eq!(
        ia.valor(&prop(&acu, "est101"), &j("\"Completado\""), None)
            .unwrap()
            .estado,
        EstadoDeValor::Rechazado
    );
    assert_eq!(
        ia.valor(&prop(&acu, "obr101"), &j("\"Nave 4\""), None)
            .unwrap()
            .motivo,
        Some(CodigoDeValidacion::OpcionNoExiste)
    );
    assert_eq!(
        ia.valor(&prop(&acu, "est101"), &j(r#"{"nombre":"En curso"}"#), None)
            .unwrap()
            .valor,
        Some(op("cur"))
    );
    assert_eq!(
        ia.valor(&prop(&acu, "est101"), &j(r#"["En curso"]"#), None)
            .unwrap()
            .estado,
        EstadoDeValor::Convertido
    );
}

#[test]
fn interprete_opcion_borrada_no_se_acepta() {
    let mut b = planos();
    for p in b
        .propiedades
        .iter_mut()
        .filter(|p| p.id.as_str() == "est001")
    {
        if let ConfigProp::Opciones(o) = &p.config {
            let l = o
                .vivas()
                .into_iter()
                .cloned()
                .map(|mut x| {
                    if x.id.as_str() == "anu" {
                        x.borrada = Some(1);
                    }
                    x
                })
                .collect();
            p.config = ConfigProp::Opciones(Opciones::de(l));
        }
    }
    let est = prop(&b, "est001");
    assert_eq!(
        interprete(&b)
            .valor(&est, &j("\"Anulado\""), None)
            .unwrap()
            .estado,
        EstadoDeValor::Rechazado
    );
}

#[test]
fn interprete_multi_con_lista_texto_separado_y_alguna_sin_casar() {
    let pla = planos();
    let ip = interprete(&pla);
    let eti = prop(&pla, "eti001");
    let r = ip
        .valor(&eti, &j(r#"["Urgente","Cliente"]"#), None)
        .unwrap();
    assert_eq!(
        (r.valor, r.estado),
        (Some(ops(&["urg", "cli"])), EstadoDeValor::Bien)
    );
    assert_eq!(
        ip.valor(&eti, &j("\"urgente; cliente\""), None)
            .unwrap()
            .estado,
        EstadoDeValor::Convertido
    );
    assert_eq!(
        ip.valor(&eti, &j(r#"["Urgente","Otra"]"#), None)
            .unwrap()
            .valor,
        Some(ops(&["urg"]))
    );
    assert_eq!(
        ip.valor(&eti, &j(r#"["Otra"]"#), None).unwrap().estado,
        EstadoDeValor::Rechazado
    );
}

fn fecha(a: i32, m: u32, dd: u32) -> Option<Valor> {
    Some(Valor::fecha(pindesk_bases::fecha::Instante::dia(dia(
        a, m, dd,
    ))))
}

#[test]
fn interprete_fechas_iso_escritas_y_con_hora_en_una_sin_hora() {
    let acu = acuerdos();
    let ia = interprete(&acu);
    let lim = prop(&acu, "lim101");
    let v = |s: &str| ia.valor(&lim, &j(s), None).unwrap();
    let r = v("\"2027-01-15\"");
    assert_eq!(
        (r.valor, r.estado),
        (fecha(2027, 1, 15), EstadoDeValor::Bien)
    );
    assert_eq!(v("\"15/01/2027\"").valor, fecha(2027, 1, 15));
    assert_eq!(v("\"8 dic 2026\"").valor, fecha(2026, 12, 8));
    assert_eq!(v("\"12 de diciembre de 2026\"").valor, fecha(2026, 12, 12));
    let r = v("\"2026-12-18T10:30\"");
    assert_eq!(r.valor, fecha(2026, 12, 18));
    assert_eq!(r.estado, EstadoDeValor::Convertido);
    assert_eq!(
        v("\"la semana que viene\"").estado,
        EstadoDeValor::Rechazado
    );
    assert_eq!(v("\"2026-02-30\"").estado, EstadoDeValor::Rechazado);
}

#[test]
fn interprete_rango_de_fechas_con_extremos_al_reves() {
    let p = Propiedad::nueva(
        IdProp::new("plz001"),
        "Plazo",
        TipoProp::Fecha,
        ConfigProp::fecha(true, true),
        orden::primera(),
    );
    let mut b = acuerdos();
    b.propiedades.push(p.clone());
    let r = interprete(&b)
        .valor(
            &p,
            &j(r#"{"inicio":"2026-12-20T09:00","fin":"2026-12-18"}"#),
            None,
        )
        .unwrap();
    let Some(Valor::Fecha { inicio, fin }) = r.valor else {
        panic!("{r:?}")
    };
    assert_eq!(inicio.fecha, dia(2026, 12, 18));
    assert_eq!(fin.unwrap().hora, Some(Hora::hm(9, 0)));
    assert_eq!(r.estado, EstadoDeValor::Convertido);
}

#[test]
fn interprete_casilla_persona_url_correo_y_telefono() {
    let (med, acu, pla) = (mediciones(), acuerdos(), planos());
    let (im, ia, ip) = (interprete(&med), interprete(&acu), interprete(&pla));
    let rev = prop(&med, "rev201");
    assert_eq!(
        im.valor(&rev, &j("true"), None).unwrap().valor,
        Some(Valor::Casilla(true))
    );
    assert_eq!(
        im.valor(&rev, &j("\"sí\""), None).unwrap().estado,
        EstadoDeValor::Convertido
    );
    assert!(im.valor(&rev, &j("\"no\""), None).is_none());
    assert_eq!(
        im.valor(&rev, &j("\"pendiente\""), None).unwrap().estado,
        EstadoDeValor::Rechazado
    );
    let res = prop(&acu, "res101");
    let una = ia
        .valor(&res, &j(r#"["Irene Paredes","Marcos Tejada"]"#), None)
        .unwrap();
    let Some(Valor::Personas(l)) = &una.valor else {
        panic!()
    };
    assert_eq!(
        l.iter().map(|p| p.nombre.as_str()).collect::<Vec<_>>(),
        ["Irene Paredes"]
    );
    assert_eq!(una.estado, EstadoDeValor::Convertido);
    let Some(Valor::Personas(l)) = ia.valor(&res, &j("\"Ana Castro\""), None).unwrap().valor else {
        panic!()
    };
    assert_eq!(l[0].id, "nom:Ana Castro");
    let url = prop(&pla, "url001");
    assert_eq!(
        ip.valor(&url, &j("\"planos.ejemplo.invalid/a103\""), None)
            .unwrap()
            .valor,
        Some(Valor::Texto("https://planos.ejemplo.invalid/a103".into()))
    );
    assert_eq!(
        ip.valor(&url, &j("\"no es una web\""), None)
            .unwrap()
            .estado,
        EstadoDeValor::Rechazado
    );
    let correo = Propiedad::nueva(
        IdProp::new("cor001"),
        "Correo",
        TipoProp::Correo,
        ConfigProp::Ninguna,
        orden::primera(),
    );
    let tel = Propiedad::nueva(
        IdProp::new("tel001"),
        "Teléfono",
        TipoProp::Telefono,
        ConfigProp::Ninguna,
        orden::primera(),
    );
    let mut b = planos();
    b.propiedades.push(correo.clone());
    b.propiedades.push(tel.clone());
    let i = interprete(&b);
    assert_eq!(
        i.valor(&correo, &j("\"ana.castro@\""), None)
            .unwrap()
            .motivo,
        Some(CodigoDeValidacion::CorreoNoValido)
    );
    assert_eq!(
        i.valor(&tel, &j("\"+34 600 000 000\""), None)
            .unwrap()
            .estado,
        EstadoDeValor::Bien
    );
    assert_eq!(
        i.valor(&tel, &j("\"llamar a Ana\""), None).unwrap().motivo,
        Some(CodigoDeValidacion::TelefonoNoValido)
    );
}

#[test]
fn interprete_titulos_con_saltos_se_aplanan_y_los_enormes_se_rechazan() {
    let acu = acuerdos();
    let ia = interprete(&acu);
    let t = prop(&acu, "tit101");
    let r = ia
        .valor(&t, &j("\"Cerrar con el instalador\\nla fecha\""), None)
        .unwrap();
    assert_eq!(
        r.valor,
        Some(Valor::Texto("Cerrar con el instalador la fecha".into()))
    );
    assert_eq!(r.estado, EstadoDeValor::Convertido);
    let largo = format!("\"{}\"", "a".repeat(2_001));
    assert_eq!(
        ia.valor(&t, &j(&largo), None).unwrap().motivo,
        Some(CodigoDeValidacion::TituloDemasiadoLargo)
    );
    assert_eq!(
        ia.valor(&t, &j(r#"{"a":{"b":1}}"#), None).unwrap().estado,
        EstadoDeValor::Rechazado
    );
}

#[test]
fn interprete_vacios_no_proponen_nada() {
    let acu = acuerdos();
    let ia = interprete(&acu);
    let t = prop(&acu, "tit101");
    assert!(ia.valor(&t, &j("null"), None).is_none());
    assert!(ia.valor(&t, &j("\"  \""), None).is_none());
    assert!(ia.valor(&t, &j("[]"), None).is_none());
}

#[test]
fn interprete_relacion_por_titulo_con_el_buscador_de_la_conversion() {
    let rel = Propiedad::nueva(
        IdProp::new("rel001"),
        "Obra",
        TipoProp::Relacion,
        ConfigProp::Relacion {
            destino: IdBase::new("Obras"),
            varias: true,
            duenia: true,
            inversa: None,
            limite_misma_base: false,
        },
        orden::primera(),
    );
    let mut b = acuerdos();
    b.propiedades.push(rel.clone());
    let mut c = ContextoDeConversion::nuevo(b.id.clone(), hoy(), "UTC");
    c.fila_por_titulo = Box::new(|t| (t == "Nave 3").then(|| IdFila::new("F1")));
    let i = Interprete::new(b.clone(), c, TitulosDeRelacion::ninguna());
    assert_eq!(
        i.valor(&rel, &j(r#"["Nave 3"]"#), None).unwrap().valor,
        Some(Valor::Relacion([IdFila::new("F1")].into()))
    );
    assert_eq!(
        i.valor(&rel, &j(r#"["Nave 9"]"#), None).unwrap().estado,
        EstadoDeValor::Rechazado
    );
    assert!(
        EsquemaParaIa::campos(&b, false, &[])
            .iter()
            .all(|p| p.id != rel.id)
    );
    assert!(
        EsquemaParaIa::campos(&b, true, &[])
            .iter()
            .any(|p| p.id == rel.id)
    );
}

#[test]
fn esquema_deja_fuera_calculadas_id_archivos_y_ocultas() {
    let (acu, pla) = (acuerdos(), planos());
    let ids: Vec<String> = EsquemaParaIa::campos(&pla, false, &[])
        .iter()
        .map(|p| p.id.as_str().to_string())
        .collect();
    assert!(!ids.contains(&"cod001".to_string()));
    let ids: Vec<String> = EsquemaParaIa::campos(&acu, false, &[])
        .iter()
        .map(|p| p.id.as_str().to_string())
        .collect();
    assert_eq!(ids, ["tit101", "res101", "lim101", "est101", "obr101"]);
    assert_eq!(
        EsquemaParaIa::propiedad_de_origen(&acu)
            .unwrap()
            .id
            .as_str(),
        "arc101"
    );
    assert!(EsquemaParaIa::propiedad_de_origen(&pla).is_none());
}

#[test]
fn normal_quita_tildes_signos_y_mayusculas() {
    assert_eq!(normal("  Fecha  límite! "), "fecha limite");
    assert_eq!(normal("Çà-ñØ"), "ca no");
}

// ─────────────────────────────── AsistenteDeFilas ───────────────────────────────

const RESPUESTA_ACTA: &str = r#"{"filas":[
    {"tit101":"Replanteo de la solera","res101":"Marcos Tejada","lim101":"2026-12-18","est101":"Pendiente","obr101":"Nave 3"},
    {"tit101":"Pedido de carpintería","res101":"Lucía Romero","lim101":"15/01/2027","est101":"en curso","obr101":"Nave 3"},
    {"tit101":"Pruebas de PCI","res101":"Irene Paredes","est101":"Completado","obr101":"Nave 3"}]}"#;

fn repo_con(b: &Base) -> RepositorioDeBasesFalso {
    let mut r = RepositorioDeBasesFalso::new(
        ["ap:PRUEBA".to_string()].into(),
        "PRUEBA",
        Box::new(|| 1_765_000_000_000),
        3,
    );
    r.sembrar(b.clone(), Vec::new());
    r
}

/// Guarda que apunta y enlaza las fotos y los PDF a `uid`.
struct GuardaQueApunta {
    uid: String,
    llamadas: Rc<RefCell<usize>>,
}

impl GuardaQueApunta {
    fn new(uid: &str) -> (Self, Rc<RefCell<usize>>) {
        let l = Rc::new(RefCell::new(0));
        (
            GuardaQueApunta {
                uid: uid.into(),
                llamadas: l.clone(),
            },
            l,
        )
    }
}

impl GuardaDeOrigen for GuardaQueApunta {
    fn enlazar(&mut self, origen: &Origen, base: &Base) -> EnlaceDeOrigen {
        *self.llamadas.borrow_mut() += 1;
        let refs = vec![RefArchivo::Mensaje(self.uid.clone())];
        match origen {
            Origen::Foto { .. } => EnlaceDeOrigen {
                refs,
                mensaje: Some(self.uid.clone()),
                modo: Some(ModoMedio::Imagen),
            },
            Origen::Pdf { .. } => EnlaceDeOrigen {
                refs,
                mensaje: Some(self.uid.clone()),
                modo: Some(ModoMedio::Archivo),
            },
            Origen::Texto { .. } => EnlaceSoloDeMensajes.enlazar(origen, base),
        }
    }
}

fn foto() -> Origen {
    Origen::Foto {
        bytes: vec![1, 2, 3],
        mime: "image/jpeg".into(),
        nombre: "acta-14.jpg".into(),
        mensaje: None,
    }
}

fn pdf(nombre: &str, texto: &str, hojas: Vec<(Vec<u8>, String)>) -> Origen {
    Origen::Pdf {
        bytes: vec![7, 7],
        nombre: nombre.into(),
        texto: Some(texto.into()),
        paginas: Some(1),
        hojas,
        mensaje: None,
    }
}

fn texto(t: &str, nombre: &str, mensajes: &[&str]) -> Origen {
    Origen::Texto {
        texto: t.into(),
        nombre: nombre.into(),
        mensajes: mensajes.iter().map(|m| m.to_string()).collect(),
    }
}

fn escribir_en(repo: &mut RepositorioDeBasesFalso) -> impl FnMut(&Operacion) -> bool + '_ {
    move |op| repo.aplicar(op).is_ok()
}

fn titulo_de(f: &Fila, p: &str) -> String {
    match f.valores.get(&IdProp::new(p)) {
        Some(Valor::Texto(s)) => s.clone(),
        otro => panic!("{otro:?}"),
    }
}

fn proponer(
    a: &AsistenteDeFilas,
    b: &Base,
    modo: &ModoIa,
    o: Option<&Origen>,
) -> Result<Propuesta, FalloDeIa> {
    a.proponer(
        b,
        modo,
        o,
        false,
        &TitulosDeRelacion::ninguna(),
        &a.interprete_de(b, TitulosDeRelacion::ninguna()),
    )
}

#[test]
fn asistente_proponer_y_editar_no_escriben_nada_ni_guardan_el_origen() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    let prov = ProveedorFalso::fijo(RESPUESTA_ACTA);
    let recibidas = prov.recibidas.clone();
    let (guarda, llamadas) = GuardaQueApunta::new("MsgOrigen1");
    let mut a = asistente(prov).con_guarda(Box::new(guarda));
    let mut p = proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap();
    let i = a.interprete_de(&base, TitulosDeRelacion::ninguna());
    p = EdicionDePropuesta::descartar(&p, p.filas[0].clave, true);
    p = EdicionDePropuesta::escribir(&p, p.filas[2].clave, "Hecho", &i, &prop(&base, "est101"));
    assert_eq!(recibidas.borrow().len(), 1);
    assert!(
        repo.historial.is_empty(),
        "el repositorio no se toca antes de confirmar"
    );
    assert_eq!(repo.filas(&base.id).tamano(), 0);
    assert_eq!(
        *llamadas.borrow(),
        0,
        "el origen no se guarda antes de confirmar"
    );
    let n = a.confirmar(
        &p,
        &base,
        Some(&foto()),
        Some("Creada con IA"),
        None,
        &mut escribir_en(&mut repo),
    );
    assert_eq!(n, 2);
    assert_eq!(repo.historial.len(), 1);
    let Operacion::Lote { ops, etiqueta, .. } = &repo.historial[0] else {
        panic!()
    };
    assert_eq!(etiqueta, AsistenteDeFilas::ETIQUETA_CREAR);
    assert_eq!(ops.len(), 2);
    assert_eq!(*llamadas.borrow(), 1);
    let filas = repo.filas(&base.id);
    let titulos: BTreeSet<String> = filas.filas().map(|f| titulo_de(f, "tit101")).collect();
    assert_eq!(
        titulos,
        [
            "Pedido de carpintería".to_string(),
            "Pruebas de PCI".to_string()
        ]
        .into()
    );
    let pci = filas
        .filas()
        .find(|f| titulo_de(f, "tit101") == "Pruebas de PCI")
        .unwrap()
        .clone();
    assert_eq!(pci.valores.get(&IdProp::new("est101")), Some(&op("hec")));
}

#[test]
fn asistente_descartar_todas_no_escribe() {
    let base = acuerdos();
    let mut a = asistente(ProveedorFalso::fijo(RESPUESTA_ACTA));
    let p = EdicionDePropuesta::incluir_todas(
        &proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap(),
        false,
    );
    assert_eq!(p.por_escribir(), 0);
    let n = a.confirmar(&p, &base, Some(&foto()), None, None, &mut |_| {
        panic!("no debe escribir")
    });
    assert_eq!(n, 0);
}

#[test]
fn asistente_un_valor_rechazado_nunca_se_escribe() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    let mut a = asistente(ProveedorFalso::fijo(
        r#"{"filas":[{"est101":"Completado","obr101":"Nave 9"},{"tit101":"Vale"}]}"#,
    ));
    let p = proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap();
    assert_eq!(p.filas.len(), 2);
    assert_eq!(p.incluidas().len(), 1);
    assert_eq!(p.filas[0].rechazados(), 2);
    a.confirmar(&p, &base, None, None, None, &mut escribir_en(&mut repo));
    let Operacion::Lote { ops, .. } = &repo.historial[0] else {
        panic!()
    };
    assert_eq!(ops.len(), 1);
    let Operacion::CrearFila { valores, .. } = &ops[0] else {
        panic!()
    };
    assert_eq!(
        *valores,
        BTreeMap::from([(IdProp::new("tit101"), Valor::Texto("Vale".into()))])
    );
}

#[test]
fn asistente_sin_conexion_no_se_manda_nada() {
    let base = acuerdos();
    let prov = ProveedorFalso::que_no_pide().con(Disponibilidad::SinConexion);
    let a = asistente(prov);
    assert!(!AsistenteDeFilas::puede_usarse(&a.disponibilidad(), false));
    let f = proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap_err();
    assert_eq!(f.codigo, CodigoDeFalloIa::SinConexion);
}

#[test]
fn asistente_sin_clave_tampoco_y_en_solo_lectura_no_se_ofrece() {
    let base = acuerdos();
    let a = asistente(ProveedorFalso::que_no_pide().con(Disponibilidad::SinClave("Claude".into())));
    assert_eq!(
        proponer(&a, &base, &ModoIa::Crear, Some(&foto()))
            .unwrap_err()
            .codigo,
        CodigoDeFalloIa::SinClave
    );
    let lista = asistente(ProveedorFalso::que_no_pide());
    assert!(!AsistenteDeFilas::puede_usarse(
        &lista.disponibilidad(),
        true
    ));
    let i = lista.interprete_de(&base, TitulosDeRelacion::ninguna());
    let f = lista
        .proponer(
            &base,
            &ModoIa::Crear,
            Some(&foto()),
            true,
            &TitulosDeRelacion::ninguna(),
            &i,
        )
        .unwrap_err();
    assert_eq!(f.codigo, CodigoDeFalloIa::SoloLectura);
}

#[test]
fn asistente_respuesta_ilegible_o_sin_filas() {
    let base = acuerdos();
    let a = asistente(ProveedorFalso::fijo("Lo siento, no puedo leer la imagen."));
    assert_eq!(
        proponer(&a, &base, &ModoIa::Crear, Some(&foto()))
            .unwrap_err()
            .codigo,
        CodigoDeFalloIa::RespuestaIlegible
    );
    let a = asistente(ProveedorFalso::fijo(r#"{"filas":[{"zzz":1}, 3]}"#));
    assert_eq!(
        proponer(&a, &base, &ModoIa::Crear, Some(&foto()))
            .unwrap_err()
            .codigo,
        CodigoDeFalloIa::SinFilas
    );
}

fn marca(b: &Bloque, k: &str) -> Option<String> {
    match AsistenteDeFilas::marca_de(b)?.get(k)? {
        Json::Texto(s) => Some(s.clone()),
        _ => None,
    }
}

#[test]
fn asistente_foto_en_archivos_y_primer_bloque_con_la_marca() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    let (g, _) = GuardaQueApunta::new("MsgFoto1");
    let mut a =
        asistente(ProveedorFalso::fijo(RESPUESTA_ACTA).con(Disponibilidad::Lista("Claude".into())))
            .con_guarda(Box::new(g));
    let p = proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap();
    a.confirmar(
        &p,
        &base,
        Some(&foto()),
        Some("Creada con IA desde acta-14.jpg"),
        None,
        &mut escribir_en(&mut repo),
    );
    let filas = repo.filas(&base.id);
    assert_eq!(filas.tamano(), 3);
    for f in filas.filas() {
        assert_eq!(
            f.valores.get(&IdProp::new("arc101")),
            Some(&Valor::Archivos(vec![RefArchivo::Mensaje(
                "MsgFoto1".into()
            )]))
        );
        assert_eq!(f.cuerpo.len(), 1);
        let b = &f.cuerpo[0];
        let ClaseBloque::Medio { msg, modo, pie, .. } = &b.clase else {
            panic!("{b:?}")
        };
        assert_eq!(msg, "MsgFoto1");
        assert_eq!(modo, &ModoMedio::Imagen);
        assert_eq!(pie.as_deref(), Some("Creada con IA desde acta-14.jpg"));
        assert_eq!(marca(b, "origen").as_deref(), Some("foto"));
        assert_eq!(marca(b, "servicio").as_deref(), Some("Claude"));
    }
}

#[test]
fn asistente_pdf_en_una_coleccion_sin_archivos_queda_en_el_cuerpo() {
    let base = planos();
    let mut repo = repo_con(&base);
    let o = pdf("listado.pdf", "A-301 Planta de cubiertas", Vec::new());
    let (g, _) = GuardaQueApunta::new("MsgPdf1");
    let mut a = asistente(ProveedorFalso::fijo(
        r#"{"filas":[{"tit001":"A-301 Planta de cubiertas","hoj001":1}]}"#,
    ))
    .con_guarda(Box::new(g));
    let p = proponer(&a, &base, &ModoIa::Crear, Some(&o)).unwrap();
    a.confirmar(
        &p,
        &base,
        Some(&o),
        Some("Creada con IA"),
        None,
        &mut escribir_en(&mut repo),
    );
    let filas = repo.filas(&base.id);
    let f = filas.filas().next().unwrap();
    let ClaseBloque::Medio { msg, modo, .. } = &f.cuerpo[0].clase else {
        panic!()
    };
    assert_eq!(msg, "MsgPdf1");
    assert_eq!(modo, &ModoMedio::Archivo);
    assert_eq!(marca(&f.cuerpo[0], "origen").as_deref(), Some("pdf"));
}

#[test]
fn asistente_mensajes_de_un_chat_en_archivos_y_una_cita() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    let chat = texto(
        "Marcos: pido el certificado de la grúa antes del lunes",
        "Obra Nave 3",
        &["MsgA", "MsgB"],
    );
    let mut a = asistente(ProveedorFalso::fijo(
        r#"[{"tit101":"Pedir el certificado de la grúa","res101":"Marcos Tejada"}]"#,
    ));
    let p = proponer(&a, &base, &ModoIa::Crear, Some(&chat)).unwrap();
    a.confirmar(
        &p,
        &base,
        Some(&chat),
        None,
        None,
        &mut escribir_en(&mut repo),
    );
    let filas = repo.filas(&base.id);
    let f = filas.filas().next().unwrap();
    assert_eq!(
        f.valores.get(&IdProp::new("arc101")),
        Some(&Valor::Archivos(vec![
            RefArchivo::Mensaje("MsgA".into()),
            RefArchivo::Mensaje("MsgB".into())
        ]))
    );
    let ClaseBloque::Texto { estilo, md, .. } = &f.cuerpo[0].clase else {
        panic!()
    };
    assert_eq!(estilo, &EstiloTexto::Cita);
    assert!(md.starts_with("Marcos: pido el certificado"));
    assert_eq!(marca(&f.cuerpo[0], "origen").as_deref(), Some("texto"));
    let Json::Lista(m) = AsistenteDeFilas::marca_de(&f.cuerpo[0])
        .unwrap()
        .get("mensajes")
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(m.len(), 2);
}

#[test]
fn asistente_rellenar_solo_lo_vacio_y_no_pisa_lo_que_cambio_mientras() {
    let (mut repo, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_000_000_000), 3);
    let base = repo.base(&id).unwrap().clone();
    let filas = repo.filas(&id);
    let buscar = |pre: &str| {
        filas
            .filas()
            .find(|f| titulo_de(f, "tit001").starts_with(pre))
            .unwrap()
            .clone()
    };
    let alzados = buscar("A-202");
    let sanea = buscar("I-301");
    let respuesta = format!(
        r#"{{"filas":[
        {{"_fila":"{}","hoj001":4,"res001":"Marcos Tejada","est001":"Emitido"}},
        {{"_fila":"{}","ent001":"2026-12-22"}},
        {{"_fila":"NoExiste01","hoj001":9}}]}}"#,
        alzados.id.as_str(),
        sanea.id.as_str()
    );
    let prov = ProveedorFalso::fijo(&respuesta);
    let recibidas = prov.recibidas.clone();
    let mut a = asistente(prov);
    let modo = ModoIa::Rellenar(vec![alzados.clone(), sanea.clone()]);
    let p = proponer(&a, &base, &modo, None).unwrap();
    let fa = p
        .filas
        .iter()
        .find(|f| f.fila.as_ref() == Some(&alzados.id))
        .unwrap();
    assert!(fa.valor(&Muestras::estado()).is_none());
    assert_eq!(p.aviso(AvisoDeIa::FueraDeLoPedido), 1);
    assert_eq!(p.aviso(AvisoDeIa::ClavesDesconocidas), 1);
    assert_eq!(p.por_escribir(), 3);
    let pet = recibidas.borrow()[0].clone();
    assert!(pet.usuario.contains(alzados.id.as_str()));
    assert!(pet.sistema.contains("_fila"));
    // Mientras se revisaba, alguien puso las hojas de A-202 a mano.
    repo.aplicar(&Operacion::PonerValor {
        base: id.clone(),
        fila: alzados.id.clone(),
        prop: Muestras::hojas(),
        v: Some(Valor::Numero(Decimal::de_entero(2))),
    })
    .unwrap();
    let antes = repo.historial.len();
    let ahora = repo.filas(&id);
    let actuales = |f: &IdFila| ahora.fila(f).cloned();
    a.confirmar(
        &p,
        &base,
        None,
        None,
        Some(&actuales),
        &mut escribir_en(&mut repo),
    );
    assert_eq!(repo.historial.len(), antes + 1);
    let Operacion::Lote { ops, etiqueta, .. } = &repo.historial[antes] else {
        panic!()
    };
    assert_eq!(etiqueta, AsistenteDeFilas::ETIQUETA_RELLENAR);
    assert_eq!(ops.len(), 2);
    let ahora = repo.filas(&id);
    let fa = ahora.fila(&alzados.id).unwrap();
    assert_eq!(
        fa.valores.get(&Muestras::hojas()),
        Some(&Valor::Numero(Decimal::de_entero(2)))
    );
    let Some(Valor::Personas(l)) = fa.valores.get(&Muestras::responsable()) else {
        panic!()
    };
    assert_eq!(l[0].nombre, "Marcos Tejada");
    assert!(
        ahora
            .fila(&sanea.id)
            .unwrap()
            .valores
            .contains_key(&Muestras::entrega())
    );
}

#[test]
fn asistente_rellenar_con_un_documento_lo_enlaza_al_final_del_cuerpo() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    repo.aplicar(&Operacion::CrearFila {
        base: base.id.clone(),
        valores: BTreeMap::from([(
            IdProp::new("tit101"),
            Valor::Texto("Revisar barandillas".into()),
        )]),
        cuerpo: Vec::new(),
        plantilla: None,
        id: None,
        marca: None,
        padre: None,
    })
    .unwrap();
    let fila = repo.filas(&base.id).filas().next().unwrap().clone();
    let o = pdf(
        "acta-15.pdf",
        "Barandillas: Javier, para el 9/12",
        Vec::new(),
    );
    let (g, _) = GuardaQueApunta::new("MsgPdf9");
    let mut a = asistente(ProveedorFalso::fijo(&format!(
        r#"{{"filas":[{{"_fila":"{}","res101":"Javier Molina"}}]}}"#,
        fila.id.as_str()
    )))
    .con_guarda(Box::new(g));
    let p = proponer(&a, &base, &ModoIa::Rellenar(vec![fila.clone()]), Some(&o)).unwrap();
    let antes = repo.historial.len();
    let ahora = repo.filas(&base.id);
    let actuales = |f: &IdFila| ahora.fila(f).cloned();
    a.confirmar(
        &p,
        &base,
        Some(&o),
        Some("Creada con IA"),
        Some(&actuales),
        &mut escribir_en(&mut repo),
    );
    assert_eq!(repo.historial.len(), antes + 1);
    let filas = repo.filas(&base.id);
    let f = filas.fila(&fila.id).unwrap();
    assert_eq!(
        f.valores.get(&IdProp::new("arc101")),
        Some(&Valor::Archivos(vec![RefArchivo::Mensaje(
            "MsgPdf9".into()
        )]))
    );
    let ClaseBloque::Medio { msg, .. } = &f.cuerpo[0].clase else {
        panic!()
    };
    assert_eq!(msg, "MsgPdf9");
}

#[test]
fn asistente_nada_que_rellenar() {
    let base = acuerdos();
    let a = asistente(ProveedorFalso::que_no_pide());
    assert_eq!(
        proponer(&a, &base, &ModoIa::Rellenar(Vec::new()), None)
            .unwrap_err()
            .codigo,
        CodigoDeFalloIa::NadaQueRellenar
    );
}

#[test]
fn asistente_todo_lo_creado_se_deshace_con_la_inversa_del_lote() {
    let base = acuerdos();
    let mut repo = repo_con(&base);
    let mut a = asistente(ProveedorFalso::fijo(RESPUESTA_ACTA));
    let p = proponer(&a, &base, &ModoIa::Crear, Some(&foto())).unwrap();
    let mut inversa = None;
    a.confirmar(&p, &base, Some(&foto()), None, None, &mut |op| {
        inversa = Some(repo.aplicar(op).unwrap().inversa);
        true
    });
    assert_eq!(repo.filas(&base.id).tamano(), 3);
    repo.aplicar(&inversa.unwrap()).unwrap();
    assert_eq!(repo.filas(&base.id).tamano(), 0);
}

fn peticion(a: &AsistenteDeFilas, b: &Base, o: &Origen) -> Result<PeticionDeIa, FalloDeIa> {
    let r = TitulosDeRelacion::ninguna();
    let campos = a.campos(b, &ModoIa::Crear, false, &r);
    a.peticion(b, &ModoIa::Crear, Some(o), &campos, &r)
}

#[test]
fn asistente_la_peticion_pide_json_con_el_esquema() {
    let base = mediciones();
    let a = asistente(ProveedorFalso::fijo(""));
    let p = peticion(
        &a,
        &base,
        &texto("01.01 m² Demolición 86,40", "pegado", &[]),
    )
    .unwrap();
    for t in [
        "can201",
        "Cantidad",
        "número",
        "«m²»",
        "«Demoliciones»",
        "uni201",
        "casilla, true o false",
        "Contesta ÚNICAMENTE con un objeto JSON",
        "2026-12-13",
    ] {
        assert!(p.sistema.contains(t), "falta «{t}»");
    }
    assert!(!p.sistema.contains("arc201"), "ARCHIVOS no se pide");
    assert!(p.usuario.contains("Demolición 86,40"));
    assert!(p.imagenes.is_empty());
    assert!(p.pdf.is_none());
}

#[test]
fn asistente_el_pdf_va_entero_a_quien_lo_lee_y_en_texto_o_imagenes_a_quien_no() {
    let base = acuerdos();
    let hojas = vec![(vec![1u8], "image/jpeg".to_string())];
    let o = pdf("acta.pdf", "texto del acta", hojas.clone());
    let mut lee = ProveedorFalso::fijo("");
    lee.lee_pdf = true;
    assert!(peticion(&asistente(lee), &base, &o).unwrap().pdf.is_some());
    let sin_pdf = peticion(&asistente(ProveedorFalso::fijo("")), &base, &o).unwrap();
    assert!(sin_pdf.pdf.is_none());
    assert!(sin_pdf.usuario.contains("texto del acta"));
    let escaneado = pdf("acta.pdf", "", hojas);
    assert_eq!(
        peticion(&asistente(ProveedorFalso::fijo("")), &base, &escaneado)
            .unwrap()
            .imagenes
            .len(),
        1
    );
    let mut ciego = ProveedorFalso::fijo("");
    ciego.ve_imagenes = false;
    assert_eq!(
        peticion(&asistente(ciego), &base, &escaneado)
            .unwrap_err()
            .codigo,
        CodigoDeFalloIa::OrigenIlegible
    );
}

#[test]
fn asistente_ninguna_peticion_lleva_nada_con_pinta_de_clave() {
    let a = asistente(ProveedorFalso::fijo(""));
    let p = peticion(&a, &acuerdos(), &texto("acta", "x", &[])).unwrap();
    for t in [&p.sistema, &p.usuario] {
        assert!(!t.contains("x-api-key") && !t.contains("Bearer "));
        assert!(
            !t.as_bytes()
                .windows(4)
                .any(|w| w.starts_with(b"sk-") && w[3].is_ascii_alphanumeric())
        );
    }
}

#[test]
fn asistente_relacion_por_titulo_entre_las_filas_destino_sin_ambiguedades() {
    let mut obras = acuerdos_con("Obras00001");
    obras.nombre = "Obras".into();
    obras.propiedades.retain(|p| p.tipo == TipoProp::Titulo);
    let rel = Propiedad::nueva(
        IdProp::new("rel101"),
        "Obra (rel.)",
        TipoProp::Relacion,
        ConfigProp::Relacion {
            destino: obras.id.clone(),
            varias: false,
            duenia: true,
            inversa: None,
            limite_misma_base: false,
        },
        Orden::new("y"),
    );
    let mut acu = acuerdos();
    acu.propiedades.push(rel);
    let mut repo = repo_con(&acu);
    repo.sembrar(obras.clone(), Vec::new());
    for t in ["Nave 3", "Calle Olmo", "Repetida", "Repetida"] {
        repo.aplicar(&Operacion::CrearFila {
            base: obras.id.clone(),
            valores: BTreeMap::from([(IdProp::new("tit101"), Valor::Texto(t.into()))]),
            cuerpo: Vec::new(),
            plantilla: None,
            id: None,
            marca: None,
            padre: None,
        })
        .unwrap();
    }
    let titulos = TitulosDeRelacion::de(&[(obras.clone(), repo.filas(&obras.id))]);
    let nave = repo
        .filas(&obras.id)
        .filas()
        .find(|f| titulo_de(f, "tit101") == "Nave 3")
        .unwrap()
        .id
        .clone();
    let prov = ProveedorFalso::fijo(
        r#"{"filas":[{"tit101":"Uno","rel101":["nave 3"]},{"tit101":"Dos","rel101":"Repetida"},{"tit101":"Tres","rel101":["Nave 9"]}]}"#,
    );
    let recibidas = prov.recibidas.clone();
    let mut a = asistente(prov);
    // Sin los titulos, la relacion ni se pide.
    assert!(
        !peticion(&a, &acu, &texto("x", "x", &[]))
            .unwrap()
            .sistema
            .contains("rel101")
    );
    let i = a.interprete_de(&acu, titulos.clone());
    let origen = texto("acta", "x", &[]);
    let p = a
        .proponer(&acu, &ModoIa::Crear, Some(&origen), false, &titulos, &i)
        .unwrap();
    let sistema = recibidas.borrow()[0].sistema.clone();
    assert!(
        sistema.contains("rel101")
            && sistema.contains("«Nave 3»")
            && sistema.contains("«Calle Olmo»"),
        "{sistema}"
    );
    let rid = IdProp::new("rel101");
    assert_eq!(
        p.filas[0].valor(&rid).unwrap().valor,
        Some(Valor::Relacion([nave.clone()].into()))
    );
    assert_eq!(
        p.filas[1].valor(&rid).unwrap().estado,
        EstadoDeValor::Rechazado
    );
    assert_eq!(
        p.filas[2].valor(&rid).unwrap().estado,
        EstadoDeValor::Rechazado
    );
    a.confirmar(&p, &acu, None, None, None, &mut escribir_en(&mut repo));
    let filas = repo.filas(&acu.id);
    let uno = filas
        .filas()
        .find(|f| titulo_de(f, "tit101") == "Uno")
        .unwrap();
    assert_eq!(uno.valores.get(&rid), Some(&Valor::Relacion([nave].into())));
}

// ─────────────────────────────── Precision de campos ───────────────────────────────

struct Documento {
    id: String,
    texto: String,
    coleccion: String,
    esperado: Vec<BTreeMap<String, String>>,
    respuesta: String,
}

fn documentos() -> Vec<Documento> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/datos/colecciones-ia");
    let mut nombres: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| {
            n.starts_with("doc")
                && n.ends_with(".txt")
                && !n.contains("respuesta")
                && n.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
        })
        .collect();
    nombres.sort();
    nombres
        .into_iter()
        .map(|n| {
            let id = n[..5].to_string();
            let leer = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
            let V::Objeto(esp) = j(&leer(&format!("{id}-esperado.json"))) else {
                panic!()
            };
            let campo = |k: &str| {
                esp.iter()
                    .find(|(c, _)| c == k)
                    .map(|(_, v)| v.clone())
                    .unwrap()
            };
            let V::Texto(coleccion) = campo("coleccion") else {
                panic!()
            };
            let V::Lista(filas) = campo("filas") else {
                panic!()
            };
            let esperado = filas
                .iter()
                .map(|f| {
                    let V::Objeto(o) = f else { panic!() };
                    o.iter()
                        .map(|(k, v)| {
                            let s = match v {
                                V::Texto(s) | V::Numero(s) | V::Literal(s) => s.clone(),
                                V::Logico(b) => b.to_string(),
                                otro => panic!("{otro:?}"),
                            };
                            (k.clone(), s)
                        })
                        .collect()
                })
                .collect();
            Documento {
                texto: leer(&n),
                respuesta: leer(&format!("{id}-respuesta.txt")),
                id,
                coleccion,
                esperado,
            }
        })
        .collect()
}

fn proponer_doc(d: &Documento) -> Option<Propuesta> {
    let base = por_nombre(&d.coleccion);
    let a = asistente(ProveedorFalso::fijo(&d.respuesta));
    proponer(
        &a,
        &base,
        &ModoIa::Crear,
        Some(&texto(&d.texto, &d.id, &[])),
    )
    .ok()
}

#[derive(Clone, Copy, Default, Debug)]
struct Medida {
    esperados: usize,
    acertados: usize,
    fallados: usize,
    ausentes: usize,
    sobrantes: usize,
}

impl Medida {
    fn precision(&self) -> f64 {
        if self.esperados == 0 {
            1.0
        } else {
            self.acertados as f64 / self.esperados as f64
        }
    }
    fn exactitud(&self) -> f64 {
        let n = self.acertados + self.fallados + self.sobrantes;
        if n == 0 {
            1.0
        } else {
            self.acertados as f64 / n as f64
        }
    }
    fn mas(self, o: Medida) -> Medida {
        Medida {
            esperados: self.esperados + o.esperados,
            acertados: self.acertados + o.acertados,
            fallados: self.fallados + o.fallados,
            ausentes: self.ausentes + o.ausentes,
            sobrantes: self.sobrantes + o.sobrantes,
        }
    }
}

fn parecido(a: &str, b: &str) -> u8 {
    if a.is_empty() || b.is_empty() {
        0
    } else if a == b {
        3
    } else if a.contains(b) || b.contains(a) {
        2
    } else if a.split(' ').take(3).eq(b.split(' ').take(3)) {
        1
    } else {
        0
    }
}

fn canonico(p: &Propiedad, v: &Valor) -> String {
    let nombre = |id: &IdOpcion| {
        p.config
            .opciones()
            .and_then(|o| o.opcion(id))
            .map(|o| o.nombre.clone())
    };
    match v {
        Valor::Texto(s) => s.clone(),
        Valor::Numero(n) => n.sin_ceros().texto_plano(),
        Valor::Opcion(id) => nombre(id).unwrap_or_else(|| id.as_str().into()),
        Valor::Opciones(ids) => {
            let mut l: Vec<String> = ids.iter().filter_map(nombre).collect();
            l.sort();
            l.join(", ")
        }
        Valor::Fecha { inicio, .. } => match &inicio.hora {
            Some(h) => format!("{}T{:02}:{:02}", inicio.fecha, h.hora, h.minuto),
            None => inicio.fecha.to_string(),
        },
        Valor::Personas(l) => l
            .iter()
            .map(|p| p.nombre.clone())
            .collect::<Vec<_>>()
            .join(", "),
        Valor::Casilla(b) => b.to_string(),
        Valor::Archivos(l) => l.len().to_string(),
        otro => format!("{otro:?}"),
    }
}

fn igual(p: &Propiedad, esperado: &str, propuesto: &str) -> bool {
    match p.tipo {
        TipoProp::Numero => {
            matches!((Decimal::leer(esperado), Decimal::leer(propuesto)), (Some(a), Some(b)) if a == b)
        }
        TipoProp::Titulo | TipoProp::Texto => {
            let (a, b) = (normal(esperado), normal(propuesto));
            a == b || a.contains(&b) || b.contains(&a)
        }
        _ => normal(esperado) == normal(propuesto) || esperado == propuesto,
    }
}

fn medir(
    base: &Base,
    esperado: &[BTreeMap<String, String>],
    propuesta: Option<&Propuesta>,
) -> Medida {
    let titulo = base.titulo().unwrap().clone();
    let mut filas: Vec<&FilaPropuesta> = propuesta
        .map(|p| p.filas.iter().collect())
        .unwrap_or_default();
    let texto_de = |f: &FilaPropuesta| match f.validos().into_iter().find(|(k, _)| *k == titulo.id)
    {
        Some((_, Valor::Texto(s))) => s,
        _ => String::new(),
    };
    let mut m = Medida::default();
    for e in esperado {
        let t_esp = normal(e.get(&titulo.nombre).map(String::as_str).unwrap_or(""));
        let mejor = filas
            .iter()
            .enumerate()
            .map(|(i, f)| (i, parecido(&t_esp, &normal(&texto_de(f)))))
            .filter(|(_, n)| *n > 0)
            .max_by_key(|(i, n)| (*n, std::cmp::Reverse(*i)));
        let f = mejor.map(|(i, _)| filas.remove(i));
        let validos: BTreeMap<IdProp, Valor> = f
            .map(|f| f.validos().into_iter().collect())
            .unwrap_or_default();
        for p in EsquemaParaIa::campos(base, false, &[]) {
            let esp = e.get(&p.nombre);
            let canon = validos.get(&p.id).map(|v| canonico(&p, v));
            match (esp, canon) {
                (None, None) => {}
                (None, Some(_)) => m.sobrantes += 1,
                (Some(_), None) => {
                    m.esperados += 1;
                    m.ausentes += 1;
                }
                (Some(a), Some(b)) => {
                    m.esperados += 1;
                    if igual(&p, a, &b) {
                        m.acertados += 1;
                    } else {
                        m.fallados += 1;
                    }
                }
            }
        }
    }
    for f in filas {
        m.sobrantes += f.validos().len();
    }
    m
}

#[test]
fn precision_hay_diez_documentos_con_su_esperado_y_su_respuesta() {
    let docs = documentos();
    assert_eq!(docs.len(), 10);
    let colecciones: BTreeSet<&str> = docs.iter().map(|d| d.coleccion.as_str()).collect();
    assert_eq!(colecciones, ["acuerdos", "mediciones", "planos"].into());
    for d in &docs {
        assert!(
            !d.esperado.is_empty() && !d.respuesta.trim().is_empty(),
            "{}",
            d.id
        );
    }
}

#[test]
fn precision_de_campos_con_el_proveedor_falso() {
    let mut total = Medida::default();
    let mut por_doc = BTreeMap::new();
    for d in documentos() {
        let base = por_nombre(&d.coleccion);
        let m = medir(&base, &d.esperado, proponer_doc(&d).as_ref());
        println!(
            "{} {:<10} esp {:>3} ok {:>3} mal {:>2} faltan {:>2} sobran {:>2} precision {:5.1}% exactitud {:5.1}%",
            d.id,
            d.coleccion,
            m.esperados,
            m.acertados,
            m.fallados,
            m.ausentes,
            m.sobrantes,
            m.precision() * 100.0,
            m.exactitud() * 100.0
        );
        total = total.mas(m);
        por_doc.insert(d.id.clone(), m);
    }
    println!(
        "TOTAL {total:?} precision {:.3} exactitud {:.3}",
        total.precision(),
        total.exactitud()
    );
    for id in ["doc01", "doc02", "doc05", "doc08"] {
        assert_eq!(por_doc[id].precision(), 1.0, "{id}: {:?}", por_doc[id]);
    }
    assert!(total.exactitud() >= 0.95, "exactitud {}", total.exactitud());
    assert!(total.precision() >= 0.85, "precision {}", total.precision());
}

#[test]
fn precision_lo_malformado_se_trata_como_se_espera() {
    let docs = documentos();
    let p = |id: &str| proponer_doc(docs.iter().find(|d| d.id == id).unwrap()).unwrap();
    let suma = |p: &Propuesta, f: fn(&FilaPropuesta) -> usize| p.filas.iter().map(f).sum::<usize>();
    let x = p("doc02");
    assert_eq!(x.aviso(AvisoDeIa::RespuestaReparada), 1);
    assert_eq!(x.filas.len(), 3);
    let x = p("doc03");
    assert_eq!(x.filas.len(), 5);
    assert!(suma(&x, FilaPropuesta::convertidos) >= 4);
    let x = p("doc04");
    assert_eq!(x.filas.len(), 3);
    assert_eq!(suma(&x, FilaPropuesta::rechazados), 1);
    assert_eq!(x.aviso(AvisoDeIa::ClavesDesconocidas), 1);
    let x = p("doc06");
    assert_eq!(x.filas.len(), 5);
    assert_eq!(suma(&x, FilaPropuesta::rechazados), 1);
    let x = p("doc07");
    assert_eq!(x.filas.len(), 3);
    assert_eq!(x.aviso(AvisoDeIa::RespuestaCortada), 1);
    let x = p("doc09");
    assert_eq!(x.aviso(AvisoDeIa::FilasNoValidas), 1);
    assert_eq!(x.aviso(AvisoDeIa::ClavesDesconocidas), 2);
    assert!(
        x.filas
            .iter()
            .all(|f| f.valores.iter().all(|v| v.prop.as_str() != "cod001"))
    );
    assert_eq!(x.filas.len(), 5);
    let x = p("doc10");
    assert_eq!(x.filas.len(), 3);
    assert_eq!(suma(&x, FilaPropuesta::rechazados), 1);
}
