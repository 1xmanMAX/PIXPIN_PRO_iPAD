//! `FormateadorTest.kt` (Android 8c8e9fea), con los mismos casos.

use std::sync::Arc;

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formateador::{ESPACIO, Formateador, Regional, TextosDeFormato, TextosEs};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Muestras;
use pindesk_bases::servicios::Dato;

fn hoy() -> Dia {
    Dia::nuevo(2026, 12, 13).unwrap()
}
fn n(s: &str) -> Decimal {
    Decimal::leer(s).unwrap()
}
fn num(formato: FormatoNumero) -> ConfigProp {
    ConfigProp::numero(formato)
}
fn con(
    cfg: ConfigProp,
    cambio: impl FnOnce(&mut i32, &mut bool, &mut Option<String>, &mut Option<String>),
) -> ConfigProp {
    let ConfigProp::Numero {
        formato,
        mut decimales,
        mut miles,
        mut unidad,
        mut moneda,
    } = cfg
    else {
        unreachable!()
    };
    cambio(&mut decimales, &mut miles, &mut unidad, &mut moneda);
    ConfigProp::Numero {
        formato,
        decimales,
        miles,
        unidad,
        moneda,
    }
}

#[test]
fn numeros() {
    let f = Formateador::default();
    let e = ESPACIO;
    assert_eq!(
        "1.235",
        f.numero(&n("1234.5"), Some(&num(FormatoNumero::Entero)))
    );
    assert_eq!(
        "1234",
        f.numero(
            &n("1234"),
            Some(&con(num(FormatoNumero::Entero), |_, m, _, _| *m = false))
        )
    );
    assert_eq!(
        "1.234,5",
        f.numero(&n("1234.5"), Some(&num(FormatoNumero::Decimal)))
    );
    assert_eq!(
        "1.234,50",
        f.numero(
            &n("1234.5"),
            Some(&con(num(FormatoNumero::Decimal), |d, _, _, _| *d = 2))
        )
    );
    assert_eq!(
        format!("25{e}%"),
        f.numero(&n("0.25"), Some(&num(FormatoNumero::Porcentaje)))
    );
    let eur = con(num(FormatoNumero::Moneda), |_, _, _, m| {
        *m = Some("EUR".into())
    });
    assert_eq!(format!("1.234,50{e}€"), f.numero(&n("1234.5"), Some(&eur)));
    let m2 = con(num(FormatoNumero::Unidad), |_, _, u, _| {
        *u = Some("m²".into())
    });
    assert_eq!(format!("12,5{e}m²"), f.numero(&n("12.5"), Some(&m2)));
    assert_eq!(
        "-1.000.000",
        f.numero(&n("-1000000"), Some(&num(FormatoNumero::Entero)))
    );
    assert_eq!("0,5", f.numero(&n("0.5"), None));
}

#[test]
fn numeros_en_ingles() {
    let en = Formateador::new(Regional::en_us(), Arc::new(TextosEs));
    assert_eq!(
        "1,234.5",
        en.numero(&n("1234.5"), Some(&num(FormatoNumero::Decimal)))
    );
    assert_eq!(
        "25%",
        en.numero(&n("0.25"), Some(&num(FormatoNumero::Porcentaje)))
    );
    let usd = con(num(FormatoNumero::Moneda), |_, _, _, m| {
        *m = Some("USD".into())
    });
    assert!(en.numero(&n("1234.5"), Some(&usd)).starts_with('$'));
}

#[test]
fn fechas() {
    let f = Formateador::default();
    let hoy = hoy();
    let d = Dia::nuevo(2026, 12, 8).unwrap();
    assert_eq!("8 dic 2026", f.dia(&d, FormatoFecha::Corta, &hoy));
    assert_eq!(
        "8 sep 2026",
        f.dia(&Dia::nuevo(2026, 9, 8).unwrap(), FormatoFecha::Corta, &hoy)
    );
    assert_eq!(
        "martes, 8 de diciembre de 2026",
        f.dia(&d, FormatoFecha::Larga, &hoy)
    );
    assert_eq!("hace 5 días", f.dia(&d, FormatoFecha::Relativa, &hoy));
    assert_eq!(
        "mañana",
        f.dia(&hoy.mas_dias(1), FormatoFecha::Relativa, &hoy)
    );
    assert_eq!("hoy", f.dia(&hoy, FormatoFecha::Relativa, &hoy));
    assert_eq!("2026-12-08", f.dia(&d, FormatoFecha::Iso, &hoy));
    let diez = Instante::con_hora(d, Hora::hm(10, 0), Some("Europe/Madrid"));
    assert_eq!(
        "8 dic 2026 10:00",
        f.instante(&diez, FormatoFecha::Corta, &hoy)
    );
    assert_eq!(
        "2026-12-08 10:00",
        f.instante(
            &Instante::con_hora(d, Hora::hm(10, 0), None),
            FormatoFecha::Iso,
            &hoy
        )
    );
    // Rango dentro del anio en curso: sin el anio (§6.7, «8 dic – 22 ene»).
    let cfg = ConfigProp::fecha(false, true);
    let i = Instante::dia(d);
    assert_eq!(
        "8 dic – 22 dic",
        f.fecha(&i, Some(&Instante::dia(d.mas_dias(14))), Some(&cfg), &hoy)
    );
    let ene = Instante::dia(Dia::nuevo(2027, 1, 22).unwrap());
    assert_eq!(
        "8 dic 2026 – 22 ene 2027",
        f.fecha(&i, Some(&ene), Some(&cfg), &hoy)
    );
    assert_eq!(
        "Semana del 7 dic",
        f.semana_del(&Dia::nuevo(2026, 12, 7).unwrap())
    );
    assert_eq!("Diciembre de 2026", f.mes(&d));
}

/// `TextosEs` sin sus patrones: los del idioma.
struct SinPatrones;
impl TextosDeFormato for SinPatrones {
    fn sin_titulo(&self) -> String {
        TextosEs.sin_titulo()
    }
    fn si(&self) -> String {
        TextosEs.si()
    }
    fn no(&self) -> String {
        TextosEs.no()
    }
    fn vacio(&self) -> String {
        TextosEs.vacio()
    }
    fn opcion_borrada(&self) -> String {
        TextosEs.opcion_borrada()
    }
    fn fila_no_disponible(&self) -> String {
        TextosEs.fila_no_disponible()
    }
    fn otros(&self, n: usize) -> String {
        TextosEs.otros(n)
    }
    fn grupo_estado(&self, g: GrupoEstado) -> String {
        TextosEs.grupo_estado(g)
    }
    fn semana_del(&self, d: &str) -> String {
        TextosEs.semana_del(d)
    }
    fn archivos(&self, n: usize) -> String {
        TextosEs.archivos(n)
    }
    fn relativo(&self, dias: i64) -> String {
        TextosEs.relativo(dias)
    }
    fn antes(&self, nombre: &str) -> String {
        TextosEs.antes(nombre)
    }
}

#[test]
fn fechas_en_otro_idioma_salen_de_su_configuracion_regional() {
    let en = Formateador::new(Regional::en_us(), Arc::new(SinPatrones));
    assert_eq!(
        "Dec 8, 2026",
        en.dia(
            &Dia::nuevo(2026, 12, 8).unwrap(),
            FormatoFecha::Corta,
            &hoy()
        )
    );
}

#[test]
fn valores() {
    let f = Formateador::default();
    let hoy = hoy();
    let b = Muestras::registro_de_planos(None);
    let p = |id: IdProp| b.propiedad(&id).unwrap().clone();
    let nada = |_: &IdFila| None;
    assert_eq!(
        "Sin título",
        f.valor(&p(Muestras::titulo()), None, &hoy, &nada)
    );
    assert_eq!(
        "En revisión",
        f.valor(
            &p(Muestras::estado()),
            Some(&Valor::Opcion(IdOpcion::new("rev"))),
            &hoy,
            &nada
        )
    );
    assert_eq!(
        "(opción borrada)",
        f.valor(
            &p(Muestras::estado()),
            Some(&Valor::Opcion(IdOpcion::new("zzz"))),
            &hoy,
            &nada
        )
    );
    assert_eq!(
        "Urgente, Cliente",
        f.valor(
            &p(Muestras::etiquetas()),
            Some(&Valor::opciones(["cli", "urg"])),
            &hoy,
            &nada
        )
    );
    assert_eq!(
        "P-007",
        f.valor(&p(Muestras::codigo()), Some(&Valor::Ident(7)), &hoy, &nada)
    );
    assert_eq!(
        "Sí",
        f.valor(
            &p(Muestras::revisada()),
            Some(&Valor::Casilla(true)),
            &hoy,
            &nada
        )
    );
    let url = Valor::texto("https://www.ejemplo.com/planos/e-101.pdf");
    assert_eq!(
        "ejemplo.com/planos/e-101.pdf",
        f.valor(&p(Muestras::enlace()), Some(&url), &hoy, &nada)
    );
    let lucia = Valor::Personas(vec![RefPersona::nueva("nom:Lucía R.", "Lucía R.")]);
    assert_eq!(
        "Lucía R.",
        f.valor(&p(Muestras::responsable()), Some(&lucia), &hoy, &nada)
    );
    let rel = Propiedad::nueva(
        IdProp::new("rel001"),
        "Obra",
        TipoProp::Relacion,
        ConfigProp::relacion(IdBase::new("B2"), true, true, None),
        Orden::new("V"),
    );
    let titulo = |f: &IdFila| (f.as_str() == "a").then(|| "Nave 3".to_string());
    assert_eq!(
        "Nave 3, Fila no disponible",
        f.valor(&rel, Some(&Valor::relacion(["a", "b"])), &hoy, &titulo)
    );
    let arc = Propiedad::nueva(
        IdProp::new("arc001"),
        "A",
        TipoProp::Archivos,
        ConfigProp::archivos(),
        Orden::new("V"),
    );
    let dos = Valor::Archivos(vec![
        RefArchivo::Mensaje("x".into()),
        RefArchivo::Mensaje("y".into()),
    ]);
    assert_eq!("2 archivos", f.valor(&arc, Some(&dos), &hoy, &nada));
}

#[test]
fn calculos() {
    let f = Formateador::default();
    let hoy = hoy();
    let e = ESPACIO;
    let cfg = num(FormatoNumero::Entero);
    assert_eq!(
        "1.234",
        f.calculo(FuncionCalculo::Contar, &Dato::Num(n("1234")), None, &hoy)
    );
    assert_eq!(
        format!("64,3{e}%"),
        f.calculo(
            FuncionCalculo::PctGrupoHecho,
            &Dato::Num(n("64.3")),
            None,
            &hoy
        )
    );
    assert_eq!(
        "2,3",
        f.calculo(
            FuncionCalculo::Media,
            &Dato::Num(n("2.33")),
            Some(&cfg),
            &hoy
        )
    );
    assert_eq!(
        "186",
        f.calculo(FuncionCalculo::Suma, &Dato::Num(n("186")), Some(&cfg), &hoy)
    );
    let d = Dato::Fecha {
        inicio: Instante::dia(Dia::nuevo(2026, 12, 8).unwrap()),
        fin: None,
    };
    assert_eq!(
        "8 dic 2026",
        f.calculo(FuncionCalculo::MasTemprana, &d, None, &hoy)
    );
    assert_eq!(
        "",
        f.calculo(FuncionCalculo::Suma, &Dato::Vacio, None, &hoy)
    );
}
