//! `ValidacionTest.kt` (Android 8c8e9fea): validacion al escribir (§3),
//! casos positivos y negativos por tipo. Mismos casos y valores.

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::{CodigoDeAviso, CodigoDeValidacion as C};
use pindesk_bases::validacion::{ContextoDeValidacion, Validacion, validar};

fn base() -> IdBase {
    IdBase::new("B1")
}

fn ctx() -> ContextoDeValidacion<'static> {
    let mut c = ContextoDeValidacion::nuevo(base());
    c.fila = Some(IdFila::new("f1"));
    c.chat_de_la_base = Some("chat-b1".into());
    c.zona = "Europe/Madrid".into();
    c
}

fn prop(tipo: TipoProp, cfg: ConfigProp) -> Propiedad {
    Propiedad::nueva(IdProp::new("p00001"), "P", tipo, cfg, Orden::new("V"))
}

fn opciones() -> ConfigProp {
    let mut borrada = Opcion::nueva(
        "ob",
        "Borrada",
        Color::Gris,
        "s",
        Some(GrupoEstado::EnCurso),
    );
    borrada.borrada = Some(5);
    ConfigProp::Opciones(Opciones::de(vec![
        Opcion::nueva("o1", "Uno", Color::Azul, "V", Some(GrupoEstado::PorHacer)),
        Opcion::nueva("o2", "Dos", Color::Rojo, "k", Some(GrupoEstado::Hecho)),
        borrada,
    ]))
}

#[track_caller]
fn ok_con(p: &Propiedad, v: Valor, c: &ContextoDeValidacion) -> Option<Valor> {
    match validar(p, Some(&v), c) {
        Validacion::Ok { valor, .. } => valor,
        r => panic!("debia valer: {v:?} → {r:?}"),
    }
}
#[track_caller]
fn ok(p: &Propiedad, v: Valor) -> Option<Valor> {
    ok_con(p, v, &ctx())
}
#[track_caller]
fn no_con(p: &Propiedad, v: Valor, codigo: C, c: &ContextoDeValidacion) {
    assert_eq!(Validacion::Rechazo(codigo), validar(p, Some(&v), c));
}
#[track_caller]
fn no(p: &Propiedad, v: Valor, codigo: C) {
    no_con(p, v, codigo, &ctx());
}
fn n(s: &str) -> Valor {
    Valor::Numero(Decimal::leer(s).unwrap())
}
fn plano(v: Option<Valor>) -> String {
    match v {
        Some(Valor::Numero(d)) => d.texto_plano(),
        otro => panic!("{otro:?}"),
    }
}

#[test]
fn titulo() {
    let p = prop(TipoProp::Titulo, ConfigProp::Ninguna);
    assert_eq!(
        Some(Valor::texto("Plano E-101 rev B")),
        ok(&p, Valor::texto("  Plano E-101\nrev B "))
    );
    assert_eq!(None, ok(&p, Valor::texto("   ")));
    no(&p, Valor::Texto("x".repeat(2_001)), C::TituloDemasiadoLargo);
    no(&p, n("1"), C::TipoNoCoincide);
}

#[test]
fn texto() {
    let p = prop(TipoProp::Texto, ConfigProp::texto());
    assert_eq!(
        Some(Valor::texto("a\nb\nc")),
        ok(&p, Valor::texto("a\r\nb\rc"))
    );
    assert!(ok(&p, Valor::Texto("ñ".repeat(32_768))).is_some()); // 64 KB justos
    no(&p, Valor::Texto("ñ".repeat(32_769)), C::DemasiadoTexto);
}

#[test]
fn numero() {
    let p = prop(TipoProp::Numero, ConfigProp::numero(FormatoNumero::Decimal));
    assert_eq!("12.5", plano(ok(&p, n("12.500"))));
    assert_eq!("0", plano(ok(&p, n("-0.00"))));
    assert_eq!("1200", plano(ok(&p, n("1.2E+3"))));
    assert!(ok(&p, n("123456789012345678")).is_some()); // 18 cifras
    no(&p, n("1234567890123456789"), C::DemasiadasCifras);
    no(&p, Valor::texto("12"), C::TipoNoCoincide);
}

#[test]
fn seleccion_y_estado() {
    for t in [TipoProp::Seleccion, TipoProp::Estado] {
        let p = prop(t, opciones());
        assert_eq!(
            Some(Valor::Opcion(IdOpcion::new("o2"))),
            ok(&p, Valor::Opcion(IdOpcion::new("o2")))
        );
        no(&p, Valor::Opcion(IdOpcion::new("zz")), C::OpcionNoExiste);
        no(&p, Valor::Opcion(IdOpcion::new("ob")), C::OpcionBorrada);
    }
}

#[test]
fn multi() {
    let p = prop(TipoProp::Multi, opciones());
    assert_eq!(
        Some(Valor::opciones(["o1", "o2"])),
        ok(&p, Valor::opciones(["o2", "o1"]))
    );
    assert_eq!(None, ok(&p, Valor::opciones([])));
    no(&p, Valor::opciones(["o1", "ob"]), C::OpcionBorrada);
    let muchas: Vec<Opcion> = (1..=101)
        .map(|i| Opcion::nueva(&format!("m{i}"), &format!("M{i}"), Color::Gris, "V", None))
        .collect();
    let todas = Valor::Opciones(muchas.iter().map(|o| o.id.clone()).collect());
    no(
        &prop(TipoProp::Multi, ConfigProp::Opciones(Opciones::de(muchas))),
        todas,
        C::DemasiadasOpciones,
    );
}

#[test]
fn fecha() {
    let d8 = Dia::nuevo(2026, 12, 8).unwrap();
    let con_todo = prop(TipoProp::Fecha, ConfigProp::fecha(true, true));
    // Con hora y sin zona: se pone la del aparato. Al reves: se intercambian y se avisa.
    let v = Valor::rango(
        Instante::con_hora(d8.mas_dias(2), Hora::hm(10, 0), None),
        Instante::con_hora(d8, Hora::hm(9, 0), None),
    );
    let Validacion::Ok { valor, avisos, .. } = validar(&con_todo, Some(&v), &ctx()) else {
        panic!("no vale");
    };
    let esperado = Valor::rango(
        Instante::con_hora(d8, Hora::hm(9, 0), Some("Europe/Madrid")),
        Instante::con_hora(d8.mas_dias(2), Hora::hm(10, 0), Some("Europe/Madrid")),
    );
    assert_eq!(Some(esperado), valor);
    assert_eq!(vec![CodigoDeAviso::FechasIntercambiadas], avisos);
    // Sin hora: se redondea al dia y no lleva zona.
    let sin_hora = prop(TipoProp::Fecha, ConfigProp::fecha(false, false));
    let diez = Valor::fecha(Instante::con_hora(
        d8,
        Hora::hm(10, 0),
        Some("Europe/Madrid"),
    ));
    assert_eq!(Some(Valor::fecha(Instante::dia(d8))), ok(&sin_hora, diez));
    no(
        &sin_hora,
        Valor::rango(Instante::dia(d8), Instante::dia(d8.mas_dias(1))),
        C::RangoNoPermitido,
    );
    no(
        &con_todo,
        Valor::fecha(Instante::con_hora(d8, Hora::MEDIODIA, Some("Marte/Olimpo"))),
        C::ZonaNoValida,
    );
}

#[test]
fn persona() {
    let una = prop(TipoProp::Persona, ConfigProp::Persona { varias: false });
    let varias = prop(TipoProp::Persona, ConfigProp::Persona { varias: true });
    let l = vec![
        RefPersona::nueva("nom:Zoe", "Zoe"),
        RefPersona::nueva("ap:K7Q2", "Lucía R."),
    ];
    let mut ordenadas = l.clone();
    ordenadas.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(
        Some(Valor::Personas(ordenadas)),
        ok(&varias, Valor::Personas(l.clone()))
    );
    no(&una, Valor::Personas(l), C::VariasNoPermitidas);
    no(
        &varias,
        Valor::Personas(vec![RefPersona::nueva("xx:1", "A")]),
        C::PersonaNoValida,
    );
    no(
        &varias,
        Valor::Personas(vec![RefPersona::nueva("ap:K7Q2", " ")]),
        C::PersonaNoValida,
    );
}

#[test]
fn casilla() {
    let p = prop(TipoProp::Casilla, ConfigProp::Ninguna);
    assert_eq!(Some(Valor::Casilla(true)), ok(&p, Valor::Casilla(true)));
    assert_eq!(None, ok(&p, Valor::Casilla(false))); // false = vacio, no se guarda
    no(&p, Valor::texto("sí"), C::TipoNoCoincide);
}

#[test]
fn url() {
    let p = prop(TipoProp::Url, ConfigProp::Ninguna);
    assert_eq!(
        Some(Valor::texto("https://ejemplo.com/planos")),
        ok(&p, Valor::texto("ejemplo.com/planos"))
    );
    assert_eq!(
        Some(Valor::texto("http://ejemplo.com")),
        ok(&p, Valor::texto(" http://ejemplo.com "))
    );
    no(&p, Valor::texto("ftp://ejemplo.com"), C::UrlNoValida);
    no(&p, Valor::texto("no es una url"), C::UrlNoValida);
}

#[test]
fn correo() {
    let p = prop(TipoProp::Correo, ConfigProp::Ninguna);
    assert_eq!(
        Some(Valor::texto("ana@ejemplo.es")),
        ok(&p, Valor::texto(" ana@ejemplo.es "))
    );
    no(&p, Valor::texto("ana@ejemplo"), C::CorreoNoValido);
    no(&p, Valor::texto("ana ejemplo.es"), C::CorreoNoValido);
}

#[test]
fn telefono() {
    let p = prop(TipoProp::Telefono, ConfigProp::Ninguna);
    assert_eq!(
        Some(Valor::texto("+34 600 11-22 (33)")),
        ok(&p, Valor::texto("+34 600 11-22 (33)"))
    );
    no(&p, Valor::texto("12"), C::TelefonoNoValido);
    no(&p, Valor::texto("600-ABC"), C::TelefonoNoValido);
    no(&p, Valor::Texto("1".repeat(21)), C::TelefonoNoValido);
}

#[test]
fn archivos() {
    let p = prop(TipoProp::Archivos, ConfigProp::archivos());
    let mut c = ctx();
    c.chat_de_mensaje =
        Box::new(|m| Some(if m == "otro" { "chat-otro" } else { "chat-b1" }.to_string()));
    let v = Valor::Archivos(vec![
        RefArchivo::Mensaje("m1".into()),
        RefArchivo::Mensaje("otro".into()),
        RefArchivo::Enlace("https://e.com/a.pdf".into()),
    ]);
    let Validacion::Ok { avisos, copiar, .. } = validar(&p, Some(&v), &c) else {
        panic!("no vale");
    };
    assert_eq!(vec!["otro".to_string()], copiar); // de otro chat: se copia (§5.5)
    assert_eq!(vec![CodigoDeAviso::ArchivoCopiado], avisos);
    no(
        &p,
        Valor::Archivos(
            (1..=51)
                .map(|i| RefArchivo::Mensaje(format!("m{i}")))
                .collect(),
        ),
        C::DemasiadosArchivos,
    );
    let uno = prop(
        TipoProp::Archivos,
        ConfigProp::Archivos {
            tipos: Default::default(),
            varios: false,
        },
    );
    no(
        &uno,
        Valor::Archivos(vec![
            RefArchivo::Mensaje("a".into()),
            RefArchivo::Mensaje("b".into()),
        ]),
        C::VariasNoPermitidas,
    );
}

#[test]
fn relacion() {
    let otra = prop(
        TipoProp::Relacion,
        ConfigProp::relacion(IdBase::new("B2"), true, true, None),
    );
    let mut c = ctx();
    c.existe_fila = Box::new(|_, f| Some(f.as_str() != "nada"));
    assert_eq!(
        Some(Valor::relacion(["a", "b"])),
        ok_con(&otra, Valor::relacion(["b", "a"]), &c)
    );
    no_con(
        &otra,
        Valor::relacion(["nada"]),
        C::RelacionDestinoNoExiste,
        &c,
    );
    no_con(&otra, Valor::relacion(["f1"]), C::RelacionASiMisma, &c);
    let una = prop(
        TipoProp::Relacion,
        ConfigProp::relacion(IdBase::new("B2"), false, true, None),
    );
    no_con(&una, Valor::relacion(["a", "b"]), C::VariasNoPermitidas, &c);
    // «Padre» en la misma base: f1 → a, y a ya cuelga de f1 → ciclo.
    let padre = prop(
        TipoProp::Relacion,
        ConfigProp::relacion(base(), false, true, None),
    );
    let mut con_ciclo = ctx();
    con_ciclo.padre_de = Box::new(|f| (f.as_str() == "a").then(|| IdFila::new("f1")));
    no_con(&padre, Valor::relacion(["a"]), C::CicloEnPadre, &con_ciclo);
    assert_eq!(
        Some(Valor::relacion(["b"])),
        ok_con(&padre, Valor::relacion(["b"]), &con_ciclo)
    );
}

#[test]
fn id_y_calculados() {
    let id = prop(TipoProp::Id, ConfigProp::id("P-", 3));
    no(&id, Valor::Ident(3), C::NoEditable);
    let mut permitir = ctx();
    permitir.permitir_id = true;
    assert_eq!(
        Some(Valor::Ident(3)),
        ok_con(&id, Valor::Ident(3), &permitir)
    );
    no_con(&id, Valor::Ident(-1), C::IdNoValido, &permitir);
    for t in TipoProp::CALCULADOS {
        no(
            &prop(t, ConfigProp::Ninguna),
            Valor::texto("x"),
            C::PropiedadCalculada,
        );
    }
    let mut borrada = prop(TipoProp::Texto, ConfigProp::Ninguna);
    borrada.borrada = Some(1);
    no(&borrada, Valor::texto("x"), C::PropiedadBorrada);
}
