//! `ConversionTest.kt` (Android 8c8e9fea): un caso por celda de la tabla
//! §3.1 (origen × destino), la conversion de una columna entera y el cambio
//! de tipo como lote que se deshace. Mismos casos y valores.

use pindesk_bases::conversion::{
    self as conv, ContextoDeConversion, EstadoConversion, LectorDeTexto, ResultadoConversion,
    sin_acentos,
};
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formateador::Regional;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::Dato;

fn dia8() -> Dia {
    Dia::nuevo(2026, 12, 8).unwrap()
}

fn ctx() -> ContextoDeConversion<'static> {
    let mut c = ContextoDeConversion::nuevo(
        IdBase::new("B1"),
        Dia::nuevo(2026, 12, 13).unwrap(),
        "Europe/Madrid",
    );
    c.persona_por_nombre =
        Box::new(|n| (n.to_lowercase() == "lucía").then(|| RefPersona::nueva("ap:K7Q2", "Lucía")));
    c.fila_por_titulo =
        Box::new(|t| (sin_acentos(t.trim()) == "plano a").then(|| IdFila::new("fA")));
    c.titulo_de = Box::new(|f| (f.as_str() == "fA").then(|| "Plano A".to_string()));
    c
}

fn o(id: &str, n: &str) -> Opcion {
    let orden = format!("{}V", id.chars().last().unwrap());
    Opcion::nueva(id, n, Color::Azul, &orden, None)
}
fn opc(l: Vec<Opcion>) -> ConfigProp {
    ConfigProp::Opciones(Opciones::de(l))
}
fn p(tipo: TipoProp, cfg: ConfigProp) -> Propiedad {
    Propiedad::nueva(IdProp::new("p00001"), "Prop", tipo, cfg, Orden::new("V"))
}

/// Opciones del destino, ya preparadas.
fn destino() -> ConfigProp {
    opc(vec![
        o("d1", "Alta"),
        o("d2", "12"),
        o("d3", "8 dic 2026"),
        o("d4", "Sí"),
        o("d5", "No"),
        o("d6", "Lucía"),
        o("d7", "Plano A"),
        o("d8", "Pedro"),
    ])
}

fn sel() -> Propiedad {
    p(
        TipoProp::Seleccion,
        opc(vec![
            o("s1", "Alta"),
            o("s2", "12"),
            o("s3", "08/12/2026"),
            o("s4", "sí"),
            o("s5", "ejemplo.com"),
            o("s6", "Lucía"),
            o("s7", "Plano A"),
        ]),
    )
}
fn multi() -> Propiedad {
    p(
        TipoProp::Multi,
        opc(vec![
            o("m1", "Alta"),
            o("m2", "Baja"),
            o("m3", "7"),
            o("m4", "Lucía"),
            o("m5", "Plano A"),
        ]),
    )
}
fn texto() -> Propiedad {
    p(TipoProp::Texto, ConfigProp::texto())
}
fn numero() -> Propiedad {
    p(TipoProp::Numero, ConfigProp::numero(FormatoNumero::Decimal))
}
fn fecha() -> Propiedad {
    p(TipoProp::Fecha, ConfigProp::fecha(false, true))
}
fn casilla() -> Propiedad {
    p(TipoProp::Casilla, ConfigProp::Ninguna)
}
fn persona() -> Propiedad {
    p(TipoProp::Persona, ConfigProp::Persona { varias: true })
}
fn cfg_rel() -> ConfigProp {
    ConfigProp::relacion(IdBase::new("B2"), true, true, None)
}
fn relacion() -> Propiedad {
    p(TipoProp::Relacion, cfg_rel())
}

fn cfg_de(a: TipoProp) -> ConfigProp {
    match a {
        TipoProp::Texto => ConfigProp::texto(),
        TipoProp::Numero => ConfigProp::numero(FormatoNumero::Decimal),
        TipoProp::Seleccion | TipoProp::Estado | TipoProp::Multi => destino(),
        TipoProp::Fecha => ConfigProp::fecha(false, false),
        TipoProp::Persona => ConfigProp::Persona { varias: true },
        TipoProp::Relacion => cfg_rel(),
        _ => ConfigProp::Ninguna,
    }
}

fn c(v: Option<Valor>, de: &Propiedad, a: TipoProp) -> ResultadoConversion {
    cc(v, de, a, &cfg_de(a))
}
fn cc(v: Option<Valor>, de: &Propiedad, a: TipoProp, cfg: &ConfigProp) -> ResultadoConversion {
    conv::convertir(v.as_ref(), de, a, cfg, &ctx())
}
#[track_caller]
fn ok(esperado: Option<Valor>, r: ResultadoConversion) {
    assert_eq!(EstadoConversion::Convertido, r.estado, "resultado {r:?}");
    assert_eq!(esperado, r.valor);
}
#[track_caller]
fn sin(r: ResultadoConversion, antes: Option<&str>) {
    assert_eq!(EstadoConversion::SinConvertir, r.estado, "resultado {r:?}");
    if let Some(a) = antes {
        assert_eq!(Some(a.to_string()), r.antes);
    }
}
fn t(s: &str) -> Option<Valor> {
    Some(Valor::texto(s))
}
fn n(s: &str) -> Option<Valor> {
    Some(Valor::Numero(Decimal::leer(s).unwrap()))
}
fn op(id: &str) -> Option<Valor> {
    Some(Valor::Opcion(IdOpcion::new(id)))
}
fn ops(ids: &[&str]) -> Option<Valor> {
    Some(Valor::opciones(ids.iter().copied()))
}
fn f(d: Dia) -> Option<Valor> {
    Some(Valor::fecha(Instante::dia(d)))
}
fn lucia() -> RefPersona {
    RefPersona::nueva("ap:K7Q2", "Lucía")
}
fn personas(l: Vec<RefPersona>) -> Option<Valor> {
    Some(Valor::Personas(l))
}
fn casi(b: bool) -> Option<Valor> {
    Some(Valor::Casilla(b))
}

// ───────── Fila TEXTO ─────────

#[test]
fn texto_a_texto_y_titulo() {
    ok(
        t("hola\nmundo"),
        c(t("hola\nmundo"), &texto(), TipoProp::Texto),
    );
    ok(
        t("hola mundo"),
        c(t("hola\nmundo"), &texto(), TipoProp::Titulo),
    );
}
#[test]
fn texto_a_numero() {
    ok(n("1234.5"), c(t("1.234,5 €"), &texto(), TipoProp::Numero));
    ok(n("0.25"), c(t("25 %"), &texto(), TipoProp::Numero));
    sin(c(t("doce"), &texto(), TipoProp::Numero), Some("doce"));
}
#[test]
fn texto_a_seleccion_y_estado() {
    ok(op("d1"), c(t("alta"), &texto(), TipoProp::Seleccion));
    ok(op("d1"), c(t("ALTA"), &texto(), TipoProp::Estado));
    sin(c(t("Media"), &texto(), TipoProp::Seleccion), None);
}
#[test]
fn texto_a_multi() {
    ok(
        ops(&["d1", "d2"]),
        c(t("Alta; 12"), &texto(), TipoProp::Multi),
    );
}
#[test]
fn texto_a_fecha() {
    ok(f(dia8()), c(t("08/12/2026"), &texto(), TipoProp::Fecha));
    ok(f(dia8()), c(t("8 dic 2026"), &texto(), TipoProp::Fecha));
    ok(
        f(dia8()),
        c(
            t("martes, 8 de diciembre de 2026"),
            &texto(),
            TipoProp::Fecha,
        ),
    );
    let diez = Valor::fecha(Instante::con_hora(
        dia8(),
        Hora::hm(10, 0),
        Some("Europe/Madrid"),
    ));
    ok(
        Some(diez),
        cc(
            t("2026-12-08 10:00"),
            &texto(),
            TipoProp::Fecha,
            &ConfigProp::fecha(true, false),
        ),
    );
    sin(c(t("mañana"), &texto(), TipoProp::Fecha), None);
}
#[test]
fn texto_a_casilla() {
    ok(casi(true), c(t("✓"), &texto(), TipoProp::Casilla));
    ok(casi(true), c(t("Sí"), &texto(), TipoProp::Casilla));
    ok(None, c(t("no"), &texto(), TipoProp::Casilla));
    sin(c(t("quizá"), &texto(), TipoProp::Casilla), None);
}
#[test]
fn texto_a_url_correo_y_telefono() {
    ok(
        t("https://ejemplo.com"),
        c(t("ejemplo.com"), &texto(), TipoProp::Url),
    );
    ok(
        t("ana@ejemplo.es"),
        c(t("ana@ejemplo.es"), &texto(), TipoProp::Correo),
    );
    sin(c(t("hola"), &texto(), TipoProp::Correo), Some("hola"));
    ok(
        t("600 112 233"),
        c(t("600 112 233"), &texto(), TipoProp::Telefono),
    );
}
#[test]
fn texto_a_persona() {
    ok(
        personas(vec![lucia()]),
        c(t("Lucía"), &texto(), TipoProp::Persona),
    );
    ok(
        personas(vec![RefPersona::nueva("nom:Pedro", "Pedro")]),
        c(t("Pedro"), &texto(), TipoProp::Persona),
    );
}
#[test]
fn texto_a_relacion() {
    ok(
        Some(Valor::relacion(["fA"])),
        c(t("plano a"), &texto(), TipoProp::Relacion),
    );
    sin(c(t("Plano Z"), &texto(), TipoProp::Relacion), None);
}

// ───────── Fila NUMERO ─────────

#[test]
fn numero_a_texto_con_formato() {
    ok(t("1.234,5"), c(n("1234.5"), &numero(), TipoProp::Texto));
}
#[test]
fn numero_a_numero() {
    ok(n("12"), c(n("12"), &numero(), TipoProp::Numero));
}
#[test]
fn numero_a_seleccion_una_opcion_por_valor() {
    ok(op("d2"), c(n("12"), &numero(), TipoProp::Seleccion));
}
#[test]
fn numero_a_multi() {
    ok(ops(&["d2"]), c(n("12"), &numero(), TipoProp::Multi));
}
#[test]
fn numero_a_fecha_sin_conversion_directa() {
    sin(c(n("12"), &numero(), TipoProp::Fecha), Some("12"));
}
#[test]
fn numero_a_casilla_distinto_de_cero() {
    ok(casi(true), c(n("-3"), &numero(), TipoProp::Casilla));
    ok(None, c(n("0"), &numero(), TipoProp::Casilla));
}
#[test]
fn numero_a_url_correo_telefono_pasando_por_texto() {
    ok(
        t("600112233"),
        c(n("600112233"), &numero(), TipoProp::Telefono),
    );
    sin(c(n("12"), &numero(), TipoProp::Correo), None);
}
#[test]
fn numero_a_persona_no() {
    sin(c(n("12"), &numero(), TipoProp::Persona), None);
}
#[test]
fn numero_a_relacion_no() {
    sin(c(n("12"), &numero(), TipoProp::Relacion), None);
}

// ───────── Fila SELECCION ─────────

#[test]
fn seleccion_a_texto_el_nombre() {
    ok(t("Alta"), c(op("s1"), &sel(), TipoProp::Texto));
}
#[test]
fn seleccion_a_numero_lee_el_nombre() {
    ok(n("12"), c(op("s2"), &sel(), TipoProp::Numero));
}
#[test]
fn seleccion_a_estado_conserva_los_ids_y_lo_nuevo_va_a_por_hacer() {
    let s = sel();
    let col = conv::columna(
        &[(IdFila::new("f1"), op("s1"))],
        &s,
        TipoProp::Estado,
        &opc(Vec::new()),
        &ctx(),
        &mut || "nuevo".into(),
    );
    ok(op("s1"), col.resultado(&IdFila::new("f1")).unwrap().clone());
    let cfg = col.config.opciones().unwrap();
    let ids = |o: &Opciones| o.vivas().iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(s.opciones().unwrap()), ids(cfg));
    assert!(
        cfg.opciones
            .iter()
            .all(|x| x.grupo == Some(GrupoEstado::PorHacer))
    );
}
#[test]
fn seleccion_a_multi_un_elemento() {
    let s = sel();
    ok(ops(&["s1"]), cc(op("s1"), &s, TipoProp::Multi, &s.config));
}
#[test]
fn seleccion_a_fecha_lee_el_nombre() {
    ok(f(dia8()), c(op("s3"), &sel(), TipoProp::Fecha));
}
#[test]
fn seleccion_a_casilla_lee_el_nombre() {
    ok(casi(true), c(op("s4"), &sel(), TipoProp::Casilla));
}
#[test]
fn seleccion_a_url_lee_el_nombre() {
    ok(t("https://ejemplo.com"), c(op("s5"), &sel(), TipoProp::Url));
}
#[test]
fn seleccion_a_persona_por_nombre() {
    ok(
        personas(vec![lucia()]),
        c(op("s6"), &sel(), TipoProp::Persona),
    );
}
#[test]
fn seleccion_a_relacion_por_titulo() {
    ok(
        Some(Valor::relacion(["fA"])),
        c(op("s7"), &sel(), TipoProp::Relacion),
    );
}

// ───────── Fila MULTI ─────────

#[test]
fn multi_a_texto_nombres_unidos_en_el_orden_de_las_opciones() {
    ok(
        t("Alta, Baja"),
        c(ops(&["m2", "m1"]), &multi(), TipoProp::Texto),
    );
}
#[test]
fn multi_a_numero_solo_con_un_elemento() {
    ok(n("7"), c(ops(&["m3"]), &multi(), TipoProp::Numero));
    sin(c(ops(&["m1", "m3"]), &multi(), TipoProp::Numero), None);
}
#[test]
fn multi_a_seleccion_la_primera_y_con_mas_entera_a_antes() {
    let m = multi();
    ok(
        op("m1"),
        cc(ops(&["m1"]), &m, TipoProp::Seleccion, &m.config),
    );
    sin(
        cc(ops(&["m1", "m2"]), &m, TipoProp::Seleccion, &m.config),
        Some("Alta, Baja"),
    );
}
#[test]
fn multi_a_multi() {
    let m = multi();
    ok(
        ops(&["m1", "m2"]),
        cc(ops(&["m1", "m2"]), &m, TipoProp::Multi, &m.config),
    );
}
#[test]
fn multi_a_fecha_no() {
    sin(c(ops(&["m1"]), &multi(), TipoProp::Fecha), None);
}
#[test]
fn multi_a_casilla_no_vacio() {
    ok(casi(true), c(ops(&["m2"]), &multi(), TipoProp::Casilla));
}
#[test]
fn multi_a_url_no() {
    sin(c(ops(&["m1"]), &multi(), TipoProp::Url), None);
}
#[test]
fn multi_a_persona_por_nombre() {
    ok(
        personas(vec![lucia()]),
        c(ops(&["m4"]), &multi(), TipoProp::Persona),
    );
}
#[test]
fn multi_a_relacion_por_titulo_de_cada_una() {
    ok(
        Some(Valor::relacion(["fA"])),
        c(ops(&["m5"]), &multi(), TipoProp::Relacion),
    );
}

// ───────── Fila FECHA ─────────

#[test]
fn fecha_a_texto_con_el_formato_mostrado() {
    ok(t("8 dic 2026"), c(f(dia8()), &fecha(), TipoProp::Texto));
}
#[test]
fn fecha_a_numero_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Numero), None);
}
#[test]
fn fecha_a_seleccion_una_opcion_por_dia() {
    ok(op("d3"), c(f(dia8()), &fecha(), TipoProp::Seleccion));
}
#[test]
fn fecha_a_multi_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Multi), None);
}
#[test]
fn fecha_a_fecha_quitando_hora_y_rango() {
    let con_hora = p(TipoProp::Fecha, ConfigProp::fecha(true, true));
    let v = Valor::rango(
        Instante::con_hora(dia8(), Hora::hm(23, 30), Some("Europe/Madrid")),
        Instante::con_hora(dia8().mas_dias(2), Hora::hm(9, 0), Some("Europe/Madrid")),
    );
    let r = cc(
        Some(v.clone()),
        &con_hora,
        TipoProp::Fecha,
        &ConfigProp::fecha(false, false),
    );
    assert_eq!(Some("2026-12-10".to_string()), r.antes);
    ok(f(dia8()), r);
    let rango = Valor::rango(Instante::dia(dia8()), Instante::dia(dia8().mas_dias(2)));
    ok(
        Some(rango),
        cc(
            Some(v),
            &con_hora,
            TipoProp::Fecha,
            &ConfigProp::fecha(false, true),
        ),
    );
}
#[test]
fn fecha_a_casilla_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Casilla), None);
}
#[test]
fn fecha_a_url_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Url), None);
}
#[test]
fn fecha_a_persona_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Persona), None);
}
#[test]
fn fecha_a_relacion_no() {
    sin(c(f(dia8()), &fecha(), TipoProp::Relacion), None);
}

// ───────── Fila CASILLA ─────────

fn ids() -> impl FnMut() -> String {
    let mut i = 0;
    move || {
        let s = format!("n{i}");
        i += 1;
        s
    }
}

#[test]
fn casilla_a_texto_si_o_vacio() {
    ok(t("Sí"), c(casi(true), &casilla(), TipoProp::Texto));
}
#[test]
fn casilla_a_numero_uno_o_vacio() {
    ok(n("1"), c(casi(true), &casilla(), TipoProp::Numero));
}
#[test]
fn casilla_a_seleccion_opciones_si_y_no() {
    ok(op("d4"), c(casi(true), &casilla(), TipoProp::Seleccion));
    ok(op("d5"), c(casi(false), &casilla(), TipoProp::Seleccion));
    // En la columna, las sin marcar tambien pasan a «No».
    let col = conv::columna(
        &[(IdFila::new("a"), casi(true)), (IdFila::new("b"), None)],
        &casilla(),
        TipoProp::Seleccion,
        &opc(Vec::new()),
        &ctx(),
        &mut ids(),
    );
    let cfg = col.config.opciones().unwrap();
    let mut nombres: Vec<&str> = cfg.vivas().iter().map(|x| x.nombre.as_str()).collect();
    nombres.sort();
    assert_eq!(vec!["No", "Sí"], nombres);
    let no = cfg
        .vivas()
        .into_iter()
        .find(|x| x.nombre == "No")
        .unwrap()
        .id
        .clone();
    assert_eq!(
        Some(Valor::Opcion(no)),
        col.resultado(&IdFila::new("b")).unwrap().valor
    );
}
#[test]
fn casilla_a_multi_no() {
    sin(c(casi(true), &casilla(), TipoProp::Multi), None);
}
#[test]
fn casilla_a_fecha_no() {
    sin(c(casi(true), &casilla(), TipoProp::Fecha), None);
}
#[test]
fn casilla_a_casilla() {
    ok(casi(true), c(casi(true), &casilla(), TipoProp::Casilla));
}
#[test]
fn casilla_a_url_no() {
    sin(c(casi(true), &casilla(), TipoProp::Url), None);
}
#[test]
fn casilla_a_persona_no() {
    sin(c(casi(true), &casilla(), TipoProp::Persona), None);
}
#[test]
fn casilla_a_relacion_no() {
    sin(c(casi(true), &casilla(), TipoProp::Relacion), None);
}

// ───────── Fila PERSONA ─────────

fn dos() -> Option<Valor> {
    personas(vec![lucia(), RefPersona::nueva("nom:Pedro", "Pedro")])
}
fn una() -> Option<Valor> {
    personas(vec![lucia()])
}

#[test]
fn persona_a_texto_nombres() {
    ok(t("Lucía, Pedro"), c(dos(), &persona(), TipoProp::Texto));
}
#[test]
fn persona_a_numero_no() {
    sin(c(una(), &persona(), TipoProp::Numero), None);
}
#[test]
fn persona_a_seleccion_una_opcion_por_persona() {
    ok(op("d6"), c(una(), &persona(), TipoProp::Seleccion));
    sin(
        c(dos(), &persona(), TipoProp::Seleccion),
        Some("Lucía, Pedro"),
    );
}
#[test]
fn persona_a_multi_una_opcion_por_persona() {
    ok(ops(&["d6", "d8"]), c(dos(), &persona(), TipoProp::Multi));
}
#[test]
fn persona_a_fecha_no() {
    sin(c(una(), &persona(), TipoProp::Fecha), None);
}
#[test]
fn persona_a_casilla_no() {
    sin(c(una(), &persona(), TipoProp::Casilla), None);
}
#[test]
fn persona_a_url_no() {
    sin(c(una(), &persona(), TipoProp::Url), None);
}
#[test]
fn persona_a_persona() {
    ok(dos(), c(dos(), &persona(), TipoProp::Persona));
}
#[test]
fn persona_a_relacion_no() {
    sin(c(una(), &persona(), TipoProp::Relacion), None);
}

// ───────── Fila RELACION ─────────

fn rel() -> Option<Valor> {
    Some(Valor::relacion(["fA"]))
}

#[test]
fn relacion_a_texto_titulos() {
    ok(t("Plano A"), c(rel(), &relacion(), TipoProp::Texto));
}
#[test]
fn relacion_a_numero_no() {
    sin(c(rel(), &relacion(), TipoProp::Numero), None);
}
#[test]
fn relacion_a_seleccion_una_opcion_por_titulo() {
    ok(op("d7"), c(rel(), &relacion(), TipoProp::Seleccion));
}
#[test]
fn relacion_a_multi() {
    ok(ops(&["d7"]), c(rel(), &relacion(), TipoProp::Multi));
}
#[test]
fn relacion_a_fecha_no() {
    sin(c(rel(), &relacion(), TipoProp::Fecha), None);
}
#[test]
fn relacion_a_casilla_no() {
    sin(c(rel(), &relacion(), TipoProp::Casilla), None);
}
#[test]
fn relacion_a_url_no() {
    sin(c(rel(), &relacion(), TipoProp::Url), None);
}
#[test]
fn relacion_a_persona_no() {
    sin(c(rel(), &relacion(), TipoProp::Persona), None);
}
#[test]
fn relacion_a_relacion_sin_cambiar_de_destino() {
    ok(rel(), c(rel(), &relacion(), TipoProp::Relacion));
    let otra = ConfigProp::relacion(IdBase::new("B3"), true, true, None);
    sin(cc(rel(), &relacion(), TipoProp::Relacion, &otra), None);
}

// ───────── Calculados: materializar ─────────

fn m(d: Dato, a: TipoProp) -> ResultadoConversion {
    let formula = p(
        TipoProp::Formula,
        ConfigProp::Formula { fuente: "x".into() },
    );
    conv::materializar(&d, &formula, a, &cfg_de(a), &ctx())
}
fn dn(s: &str) -> Dato {
    Dato::Num(Decimal::leer(s).unwrap())
}

#[test]
fn calculado_a_texto() {
    ok(t("12,5"), m(dn("12.5"), TipoProp::Texto));
    ok(t("abc"), m(Dato::Txt("abc".into()), TipoProp::Texto));
}
#[test]
fn calculado_a_numero() {
    ok(n("12.5"), m(dn("12.50"), TipoProp::Numero));
}
#[test]
fn calculado_a_seleccion() {
    ok(op("d1"), m(Dato::Txt("Alta".into()), TipoProp::Seleccion));
}
#[test]
fn calculado_a_multi_no() {
    sin(m(Dato::Txt("Alta".into()), TipoProp::Multi), None);
}
#[test]
fn calculado_a_fecha() {
    let d = Dato::Fecha {
        inicio: Instante::dia(dia8()),
        fin: None,
    };
    ok(f(dia8()), m(d, TipoProp::Fecha));
}
#[test]
fn calculado_a_casilla() {
    ok(casi(true), m(Dato::Logico(true), TipoProp::Casilla));
}
#[test]
fn calculado_a_url_no() {
    sin(m(Dato::Txt("ejemplo.com".into()), TipoProp::Url), None);
}
#[test]
fn calculado_a_persona_no() {
    sin(m(Dato::Txt("Lucía".into()), TipoProp::Persona), None);
}
#[test]
fn calculado_a_relacion_no() {
    sin(m(Dato::Txt("Plano A".into()), TipoProp::Relacion), None);
}

// ───────── Reglas generales ─────────

#[test]
fn a_un_tipo_calculado_lo_guardado_se_conserva_en_antes() {
    let uno = ConfigProp::Formula { fuente: "1".into() };
    sin(
        cc(t("hola"), &texto(), TipoProp::Formula, &uno),
        Some("hola"),
    );
    sin(cc(n("3"), &numero(), TipoProp::Resumen, &uno), Some("3"));
}

#[test]
fn lo_vacio_queda_vacio() {
    assert_eq!(
        EstadoConversion::Vacio,
        c(None, &texto(), TipoProp::Numero).estado
    );
    assert_eq!(
        EstadoConversion::Vacio,
        c(t("  "), &texto(), TipoProp::Numero).estado
    );
}

#[test]
fn una_columna_de_texto_a_seleccion_crea_una_opcion_por_valor_distinto_con_colores_rotando() {
    let v = [
        (IdFila::new("a"), t("Alta")),
        (IdFila::new("b"), t("alta ")),
        (IdFila::new("c"), t("Baja")),
        (IdFila::new("d"), None),
        (IdFila::new("e"), t("Média")),
    ];
    let col = conv::columna(
        &v,
        &texto(),
        TipoProp::Seleccion,
        &opc(Vec::new()),
        &ctx(),
        &mut ids(),
    );
    let cfg = col.config.opciones().unwrap();
    assert_eq!(
        vec!["Alta", "Baja", "Média"],
        cfg.vivas()
            .iter()
            .map(|x| x.nombre.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![Color::Gris, Color::Azul, Color::Verde],
        cfg.vivas().iter().map(|x| x.color).collect::<Vec<_>>()
    );
    assert_eq!(4, col.convertidos());
    assert_eq!(1, col.vacios());
    assert_eq!(0, col.sin_convertir());
}

#[test]
fn mas_de_quinientas_opciones_cancela() {
    let v: Vec<(IdFila, Option<Valor>)> = (1..=501)
        .map(|i| (IdFila::new(format!("f{i}")), t(&format!("Valor {i}"))))
        .collect();
    assert!(
        conv::columna(
            &v,
            &texto(),
            TipoProp::Seleccion,
            &opc(Vec::new()),
            &ctx(),
            &mut ids()
        )
        .cancelada
    );
}

#[test]
fn el_cambio_de_tipo_es_un_lote_con_antes_que_se_deshace() {
    let (mut repo, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_000_000_000), 7);
    let b = repo.base(&id).unwrap().clone();
    let filas: Vec<Fila> = repo.filas(&id).filas().cloned().collect();
    // Titulo → numero: casi nada convierte, va a «(antes) …».
    let (col, lote) = conv::plan_cambio_de_tipo(
        &b,
        &filas,
        &Muestras::titulo(),
        TipoProp::Numero,
        &ConfigProp::numero(FormatoNumero::Entero),
        &ctx(),
        &mut ids(),
        &|n| format!("(antes) {n}"),
    )
    .unwrap();
    assert_eq!(6, col.sin_convertir());
    let ap = repo.aplicar(&lote).unwrap();
    let b2 = repo.base(&id).unwrap().clone();
    let antes: Vec<&Propiedad> = b2.propiedades.iter().filter(|p| p.oculta).collect();
    assert_eq!(1, antes.len());
    assert_eq!("(antes) Código y título", antes[0].nombre);
    assert_eq!(
        TipoProp::Numero,
        b2.propiedad(&Muestras::titulo()).unwrap().tipo
    );
    assert!(
        repo.filas(&id)
            .filas()
            .all(|f| !f.valores.contains_key(&Muestras::titulo())
                && matches!(f.valores.get(&antes[0].id), Some(Valor::Texto(_))))
    );
    repo.aplicar(&ap.inversa).unwrap();
    assert_eq!(b.propiedades, repo.base(&id).unwrap().propiedades);
    let valores = |l: &[Fila]| l.iter().map(|f| f.valores.clone()).collect::<Vec<_>>();
    assert_eq!(
        valores(&filas),
        valores(&repo.filas(&id).filas().cloned().collect::<Vec<_>>())
    );
}

#[test]
fn leer_numeros_y_fechas_escritos_a_mano() {
    let es = Regional::es_es();
    let d = |s: &str| Decimal::leer(s);
    assert_eq!(d("1234567.89"), LectorDeTexto::numero("1.234.567,89", &es));
    assert_eq!(d("1234"), LectorDeTexto::numero("1.234", &es));
    assert_eq!(d("1.5"), LectorDeTexto::numero("1.5", &es));
    assert_eq!(d("1234.5"), LectorDeTexto::numero("1,234.5", &es));
    assert_eq!(d("-3"), LectorDeTexto::numero("−3", &es));
    assert_eq!(None, LectorDeTexto::numero("1,2,3", &es));
    assert_eq!(
        Some(Instante::dia(Dia::nuevo(2026, 3, 1).unwrap())),
        LectorDeTexto::fecha("1/3/26", &es)
    );
    assert_eq!(
        Some(Instante::dia(dia8())),
        LectorDeTexto::fecha("Dec 8, 2026", &es)
    );
    assert_eq!(None, LectorDeTexto::fecha("31/02/2026", &es));
}

#[test]
fn azar_sin_excepciones() {
    let mut r = Azar::new(9);
    let tipos: Vec<TipoProp> = TipoProp::TODOS
        .iter()
        .copied()
        .filter(|t| !t.es_calculado())
        .collect();
    let origenes = [
        texto(),
        numero(),
        sel(),
        multi(),
        fecha(),
        casilla(),
        persona(),
        relacion(),
    ];
    let valores = [
        t("12"),
        n("3.5"),
        op("s1"),
        ops(&["m1", "m2"]),
        f(dia8()),
        casi(true),
        una(),
        rel(),
        t("ana@e.es"),
        t(""),
    ];
    for _ in 0..2_000 {
        let de = &origenes[r.siguiente(origenes.len())];
        let a = tipos[r.siguiente(tipos.len())];
        c(valores[r.siguiente(valores.len())].clone(), de, a);
    }
}
