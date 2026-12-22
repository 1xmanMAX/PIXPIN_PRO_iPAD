//! Que hay que hacer para que dos aparatos queden iguales.
//!
//! Puerto de `sincro/Diferencia.kt`. Es el corazon de sincronizar, y esta
//! aqui sin red a proposito: quien gana cuando los dos tocaron lo mismo, que
//! pasa si uno lo borro, todo vive en una funcion pura que se prueba sin dos
//! aparatos. Lo que va por el cable es lo facil; lo que se decide aqui es lo
//! que se puede hacer mal sin que se note hasta que alguien pierde un plano.
//!
//! El [Apunte] es el mismo que viaja en el inventario (`mensajes::Apunte`):
//! no se duplica.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::canonico::comparar_como_kotlin;
pub use crate::mensajes::Apunte;

/// El prefijo de una marca de borrado de antes de los codigos, que solo
/// sabe la sena del mensaje (`sena:47a`).
pub const MARCA_VIEJA: &str = "sena:";

/// Un paso del plan de sincronizacion.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Paso {
    /// Me lo traigo del otro (o su borrado, si alli se borro).
    Traer(String),
    /// Se lo mando al otro (o mi borrado).
    Mandar(String),
    /// Cambio en los dos: se juntan (15-sep-2026). Ya no se pregunta ni
    /// manda un aparato; se suma lo de cada lado figura por figura, celda
    /// por celda, parrafo por parrafo. Ver `fusion`.
    Fusionar(String),
}

impl Paso {
    pub fn sena(&self) -> &str {
        match self {
            Paso::Traer(s) | Paso::Mandar(s) | Paso::Fusionar(s) => s,
        }
    }
}

/// El plan para ponerse al dia con el otro aparato.
///
/// `mio` y `suyo` son los inventarios de cada uno. `base` es lo que se
/// acordo la ultima vez con este aparato: la clave y el resumen que tenian
/// cuando termino aquella sincronizacion. Con ella se sabe quien se movio:
/// el que difiere de la base.
///
/// Nadie manda (lo pidio el usuario el 15-sep-2026, tras perder lienzos con
/// un aparato de maestro):
///
/// - Cambio en un solo lado: pasa al otro.
/// - Cambio en los dos (o nunca se acordo nada y son distintos): se fusiona.
/// - Borrado en un lado y sin tocar en el otro: se borra en los dos.
/// - Borrado en un lado y cambiado en el otro (o sin base con que saberlo):
///   se queda lo cambiado, en los dos. Borrar quita lo que uno vio; lo que
///   no vio, sobrevive.
///
/// Los pasos salen ordenados por clave para que dos aparatos calculen la
/// misma lista en el mismo orden.
pub fn plan(mio: &[Apunte], suyo: &[Apunte], base: &BTreeMap<String, String>) -> Vec<Paso> {
    plan_con(mio, suyo, base, base, false)
}

/// [plan] con las reglas de los borrados con testigo (Android 0.245,
/// `Diferencia.plan(mio, suyo, base, recuerdo, conTestigo)`,
/// `docs/sincro-borrados.md` §2.2). Sin `con_testigo`, exactamente [plan].
///
/// **Como se sabe si se toco** lo vivo contra una marca de borrado:
///
/// 1. Si la marca trae su testigo ([Apunte::visto]) y lo vivo **es eso
///    mismo**: sin tocar, se borra (haya algo acordado o no).
/// 2. Si no, por lo acordado; y si lo acordado no vale esta vez (los dos no
///    recuerdan lo mismo), por `recuerdo`, lo que este aparato apunto la
///    ultima vez: lo vivo igual a eso tampoco se toco.
/// 3. Si nada de eso lo demuestra, se queda lo vivo (y quien lo aplica deja
///    un aviso a la vista).
///
/// Ademas, una marca de algo que este aparato nunca tuvo **se trae igual**
/// (para pasarsela a un tercero que si lo tenga; las de antes de los
/// codigos no), y un «para siempre» ([Apunte::fin]) pasa al lado que no lo
/// sabe.
pub fn plan_con(
    mio: &[Apunte],
    suyo: &[Apunte],
    base: &BTreeMap<String, String>,
    recuerdo: &BTreeMap<String, String>,
    con_testigo: bool,
) -> Vec<Paso> {
    let aqui = por_sena(con_marcas_viejas(mio, suyo));
    let alli = por_sena(con_marcas_viejas(suyo, mio));
    let mut senas: Vec<&String> = aqui.keys().chain(alli.keys()).collect();
    // El orden es el de Kotlin (`sorted()` sobre String), por si una clave
    // lleva letras fuera del plano basico.
    senas.sort_by(|a, b| comparar_como_kotlin(a, b));
    senas.dedup();
    let mut pasos = Vec::new();
    for sena in senas {
        let a = aqui.get(sena);
        let b = alli.get(sena);
        match (a, b) {
            // Solo el lo tiene. Si lo suyo es una marca de borrado, no hay
            // nada que traerse: lo que el borro yo ni siquiera lo llegue a
            // tener.
            (None, Some(b)) => {
                if !b.borrado || (con_testigo && !b.sena.starts_with(MARCA_VIEJA)) {
                    pasos.push(Paso::Traer(sena.clone()));
                }
            }
            (None, None) => {}
            // Solo yo lo tengo: se lo mando, borrado incluido. La marca
            // tambien viaja, o el me lo devolveria en la siguiente vuelta.
            (Some(_), None) => pasos.push(Paso::Mandar(sena.clone())),
            (Some(a), Some(b)) => {
                if a.borrado && b.borrado {
                    // De acuerdo en que no esta. Un «para siempre» pasa al
                    // que aun lo guarda en la papelera.
                    if con_testigo && a.fin != b.fin {
                        pasos.push(if b.fin {
                            Paso::Traer(sena.clone())
                        } else {
                            Paso::Mandar(sena.clone())
                        });
                    }
                    continue;
                }
                if a.resumen == b.resumen && !a.borrado && !b.borrado {
                    // Identicos.
                    continue;
                }
                // Lo acordado antes de los codigos va por la sena: se busca
                // tambien por ella, primero la mia y luego la suya.
                let acordado = base
                    .get(sena)
                    .or_else(|| a.alias.as_ref().and_then(|al| base.get(al)))
                    .or_else(|| b.alias.as_ref().and_then(|al| base.get(al)));
                let recordado = if con_testigo {
                    recuerdo
                        .get(sena)
                        .or_else(|| a.alias.as_ref().and_then(|al| recuerdo.get(al)))
                        .or_else(|| b.alias.as_ref().and_then(|al| recuerdo.get(al)))
                } else {
                    None
                };
                pasos.push(que_hacer_con_los_dos(
                    sena,
                    a,
                    b,
                    acordado.map(String::as_str),
                    recordado.map(String::as_str),
                    con_testigo,
                ));
            }
        }
    }
    pasos
}

fn que_hacer_con_los_dos(
    sena: &str,
    a: &Apunte,
    b: &Apunte,
    base: Option<&str>,
    recuerdo: Option<&str>,
    con_testigo: bool,
) -> Paso {
    let sena = sena.to_string();
    if a.borrado != b.borrado {
        let vivo_es_mio = b.borrado;
        let (vivo, marca) = if vivo_es_mio { (a, b) } else { (b, a) };
        // Lo modificado gana a lo borrado. Sin base no se sabe si se toco:
        // se conserva. Con testigo: lo vivo que es justo lo que se borro no
        // se toco, haya base o no.
        let tocado = if con_testigo {
            !intacto(vivo, marca, base.or(recuerdo))
        } else {
            base.is_none_or(|base| vivo.resumen != base)
        };
        return if tocado {
            if vivo_es_mio {
                Paso::Mandar(sena)
            } else {
                Paso::Traer(sena)
            }
        } else if vivo_es_mio {
            // Intacto contra borrado: el borrado pasa al lado que aun lo
            // tenia.
            Paso::Traer(sena)
        } else {
            Paso::Mandar(sena)
        };
    }
    let Some(base) = base else {
        return Paso::Fusionar(sena);
    };
    let yo_me_movi = a.resumen != base;
    let el_se_movio = b.resumen != base;
    match (yo_me_movi, el_se_movio) {
        (false, true) => Paso::Traer(sena),
        (true, false) => Paso::Mandar(sena),
        _ => Paso::Fusionar(sena),
    }
}

/// **Lo vivo no se ha tocado desde que se borro en el otro lado**: es lo que
/// la marca dice haber borrado ([Apunte::visto]), o es lo acordado
/// (`Diferencia.intacto`).
pub fn intacto(vivo: &Apunte, marca: &Apunte, acordado: Option<&str>) -> bool {
    marca.visto.as_deref() == Some(vivo.resumen.as_str())
        || acordado.is_some_and(|a| a == vivo.resumen)
}

/// `associateBy { it.sena }`: de dos apuntes con la misma sena se queda el
/// ultimo.
fn por_sena(lista: Vec<Apunte>) -> HashMap<String, Apunte> {
    let mut salida = HashMap::with_capacity(lista.len());
    for ap in lista {
        salida.insert(ap.sena.clone(), ap);
    }
    salida
}

/// Las marcas de borrado de antes de los codigos solo sabian la sena
/// (`47a`). Si el otro aparato tiene vivo un mensaje con esa sena, la marca
/// pasa a llevar su codigo unico, y asi se sigue reconociendo como el
/// borrado de ese mensaje. Si aqui ya hay vivo uno con ese codigo, la marca
/// sobra y se tira.
pub fn con_marcas_viejas(lista: &[Apunte], del_otro: &[Apunte]) -> Vec<Apunte> {
    let es_vieja = |ap: &Apunte| ap.borrado && ap.sena.starts_with(MARCA_VIEJA);
    if !lista.iter().any(es_vieja) {
        return lista.to_vec();
    }
    // Una sena de antes (`47a`) que llevan dos mensajes distintos (dos
    // aparatos con la misma letra) no dice cual se borro: ante la duda, la
    // marca no se aplica a ninguno (Android 29-nov-2026). `None`: compartida.
    let mut por_alias: HashMap<&str, Option<&str>> = HashMap::new();
    for ap in del_otro.iter().chain(lista.iter()) {
        if !ap.borrado {
            if let Some(alias) = &ap.alias {
                por_alias
                    .entry(alias)
                    .and_modify(|v| {
                        if *v != Some(ap.sena.as_str()) {
                            *v = None;
                        }
                    })
                    .or_insert(Some(&ap.sena));
            }
        }
    }
    let vivos: HashSet<&str> = lista
        .iter()
        .filter(|ap| !ap.borrado)
        .map(|ap| ap.sena.as_str())
        .collect();
    lista
        .iter()
        .filter_map(|ap| {
            if !es_vieja(ap) {
                return Some(ap.clone());
            }
            let sena_vieja = &ap.sena[MARCA_VIEJA.len()..];
            let Some(&Some(clave)) = por_alias.get(sena_vieja) else {
                return Some(ap.clone());
            };
            if vivos.contains(clave) {
                None
            } else {
                Some(Apunte {
                    sena: clave.to_string(),
                    ..ap.clone()
                })
            }
        })
        .collect()
}

/// Donde va cada mensaje que llega: por su hora de creacion.
///
/// Si el orden dependiera de cuando llego, cada aparato tendria el chat en
/// un orden distinto y «mira el 47» dejaria de senalar el mismo sitio. A
/// igualdad de hora ordena la sena, que es unica: ni dos mensajes creados
/// en el mismo milisegundo en dos aparatos dejan el orden al azar.
pub fn ordenar(apuntes: &[Apunte]) -> Vec<Apunte> {
    let mut salida = apuntes.to_vec();
    salida.sort_by(|a, b| {
        a.creado
            .cmp(&b.creado)
            .then_with(|| comparar_como_kotlin(&a.sena, &b.sena))
    });
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ap(sena: &str, resumen: &str) -> Apunte {
        Apunte {
            sena: sena.into(),
            resumen: resumen.into(),
            ..Default::default()
        }
    }

    fn creado(sena: &str, resumen: &str, creado: i64) -> Apunte {
        Apunte {
            creado,
            tocado: creado,
            ..ap(sena, resumen)
        }
    }

    fn borrado(sena: &str, resumen: &str) -> Apunte {
        Apunte {
            borrado: true,
            ..ap(sena, resumen)
        }
    }

    fn base(pares: &[(&str, &str)]) -> BTreeMap<String, String> {
        pares
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn sin_base() -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    #[test]
    fn lo_que_solo_tiene_el_otro_me_lo_traigo() {
        let p = plan(&[], &[ap("1t", "x")], &sin_base());
        assert_eq!(p, vec![Paso::Traer("1t".into())]);
    }

    #[test]
    fn lo_que_solo_tengo_yo_se_lo_mando() {
        let p = plan(&[ap("1a", "x")], &[], &sin_base());
        assert_eq!(p, vec![Paso::Mandar("1a".into())]);
    }

    #[test]
    fn lo_identico_no_mueve_nada() {
        let p = plan(&[ap("1a", "x")], &[ap("1a", "x")], &sin_base());
        assert!(p.is_empty(), "sincronizar dos veces seguidas no manda nada");
    }

    #[test]
    fn si_cambio_solo_uno_gana_ese_sin_preguntar() {
        let b = base(&[("1a", "viejo")]);
        assert_eq!(
            plan(&[ap("1a", "viejo")], &[ap("1a", "nuevo")], &b),
            vec![Paso::Traer("1a".into())]
        );
        assert_eq!(
            plan(&[ap("1a", "nuevo")], &[ap("1a", "viejo")], &b),
            vec![Paso::Mandar("1a".into())]
        );
    }

    #[test]
    fn si_cambiaron_los_dos_se_fusiona_sin_preguntar() {
        let p = plan(
            &[ap("1a", "mio")],
            &[ap("1a", "suyo")],
            &base(&[("1a", "viejo")]),
        );
        assert_eq!(p, vec![Paso::Fusionar("1a".into())]);
    }

    #[test]
    fn sin_haber_sincronizado_antes_dos_distintos_se_fusionan() {
        // Sin base no se sabe quien se movio: se junta todo, que perder algo
        // es peor que tener de mas.
        let p = plan(&[ap("1a", "mio")], &[ap("1a", "suyo")], &sin_base());
        assert_eq!(p, vec![Paso::Fusionar("1a".into())]);
    }

    #[test]
    fn borrar_deja_rastro_y_el_rastro_viaja() {
        // Si la marca no se mandara, el otro me devolveria el mensaje y lo
        // resucitaria.
        let p = plan(&[borrado("1a", "x")], &[], &sin_base());
        assert_eq!(p, vec![Paso::Mandar("1a".into())]);
    }

    #[test]
    fn lo_que_el_otro_borro_y_yo_nunca_tuve_no_se_trae() {
        let p = plan(&[], &[borrado("1t", "x")], &sin_base());
        assert!(p.is_empty());
    }

    #[test]
    fn borrado_en_uno_e_intacto_en_el_otro_se_borra_en_los_dos() {
        let b = base(&[("1a", "x")]);
        let p = plan(&[borrado("1a", "x")], &[ap("1a", "x")], &b);
        assert_eq!(p, vec![Paso::Mandar("1a".into())]);
        let al_reves = plan(&[ap("1a", "x")], &[borrado("1a", "x")], &b);
        assert_eq!(al_reves, vec![Paso::Traer("1a".into())]);
    }

    #[test]
    fn borrado_en_uno_y_cambiado_en_el_otro_se_queda_lo_cambiado() {
        // Borrar quita lo que uno vio: una mejora que el otro no vio
        // sobrevive (add-wins).
        let p = plan(
            &[borrado("1a", "x")],
            &[ap("1a", "mejorado")],
            &base(&[("1a", "x")]),
        );
        assert_eq!(p, vec![Paso::Traer("1a".into())]);
        // Y sin base con que saber si se toco, tambien se queda.
        assert_eq!(
            plan(&[ap("1a", "y")], &[borrado("1a", "x")], &sin_base()),
            vec![Paso::Mandar("1a".into())]
        );
    }

    #[test]
    fn una_marca_de_borrado_de_antes_de_los_codigos_se_reconoce_por_su_sena() {
        let vivo = Apunte {
            alias: Some("47a".into()),
            ..ap("K7Q2ABCDEF", "x")
        };
        let marca = Apunte {
            alias: Some("47a".into()),
            ..borrado(&format!("{MARCA_VIEJA}47a"), "borrado")
        };
        // Lo acordado antes iba por la sena.
        let p = plan(&[marca], &[vivo], &base(&[("47a", "x")]));
        assert_eq!(p, vec![Paso::Mandar("K7Q2ABCDEF".into())]);
    }

    #[test]
    fn una_marca_vieja_de_un_mensaje_que_aqui_sigue_vivo_se_tira() {
        // Si el mensaje con ese codigo sigue vivo en esta lista, la marca es
        // de una version anterior que ya se deshizo: no cuenta.
        let vivo = Apunte {
            alias: Some("47a".into()),
            ..ap("K7Q2ABCDEF", "x")
        };
        let marca = Apunte {
            alias: Some("47a".into()),
            ..borrado(&format!("{MARCA_VIEJA}47a"), "borrado")
        };
        let lista = con_marcas_viejas(&[vivo.clone(), marca.clone()], &[]);
        assert_eq!(lista, vec![vivo]);
        // Y una marca vieja que nadie reconoce se queda como esta.
        let sola = con_marcas_viejas(std::slice::from_ref(&marca), &[]);
        assert_eq!(sola, vec![marca]);
    }

    #[test]
    fn una_marca_vieja_se_pasa_a_su_mensaje_solo_si_la_sena_es_de_uno_solo() {
        // Dos aparatos con la misma letra: los dos tienen un `1a` de antes. La
        // marca que solo sabe `1a` no dice cual se borro (Android 29-nov-2026).
        let vieja = Apunte {
            alias: Some("1a".into()),
            ..borrado(&format!("{MARCA_VIEJA}1a"), crate::disco::BORRADO)
        };
        let del_pad = Apunte {
            alias: Some("1a".into()),
            ..ap("UIDDELPAD1", "r1")
        };
        let del_phone = Apunte {
            alias: Some("1a".into()),
            ..ap("UIDDELPHO2", "r2")
        };
        assert_eq!(
            con_marcas_viejas(std::slice::from_ref(&vieja), &[del_pad.clone(), del_phone]),
            vec![vieja.clone()]
        );
        assert_eq!(
            con_marcas_viejas(std::slice::from_ref(&vieja), &[del_pad])[0].sena,
            "UIDDELPAD1"
        );
    }

    #[test]
    fn si_los_dos_lo_borraron_no_hay_nada_que_hacer() {
        let p = plan(&[borrado("1a", "x")], &[borrado("1a", "y")], &sin_base());
        assert!(p.is_empty());
    }

    #[test]
    fn el_chat_se_ordena_por_la_hora_de_creacion_y_no_por_cuando_llego() {
        let desordenados = [creado("9a", "x", 300), creado("2t", "x", 100)];
        assert_eq!(
            ordenar(&desordenados)
                .iter()
                .map(|a| a.sena.clone())
                .collect::<Vec<_>>(),
            vec!["2t", "9a"]
        );
    }

    #[test]
    fn a_la_misma_hora_ordena_la_sena_y_no_el_azar() {
        let a = creado("5t", "x", 100);
        let b = creado("5a", "x", 100);
        let senas = |l: &[Apunte]| {
            ordenar(l)
                .iter()
                .map(|a| a.sena.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(senas(&[a.clone(), b.clone()]), vec!["5a", "5t"]);
        assert_eq!(senas(&[b, a]), vec!["5a", "5t"]);
    }

    #[test]
    fn el_plan_sale_en_el_mismo_orden_en_los_dos_aparatos() {
        let mio = [ap("9a", "x"), ap("2t", "y")];
        let suyo = [ap("2t", "z")];
        let p = plan(&mio, &suyo, &sin_base());
        let senas: Vec<&str> = p.iter().map(Paso::sena).collect();
        assert_eq!(senas, vec!["2t", "9a"]);
    }

    // ---------------------------------------------- borrados con testigo
    // Los vectores de `BorradosReglasTest` de Android 0.245, tal cual.

    fn vivo(k: &str, resumen: &str) -> Apunte {
        Apunte {
            creado: 1,
            tocado: 1,
            ..ap(k, resumen)
        }
    }

    fn marca(k: &str, visto: Option<&str>, fin: bool) -> Apunte {
        Apunte {
            creado: 2,
            tocado: 2,
            visto: visto.map(str::to_string),
            fin,
            ..borrado(k, crate::disco::BORRADO)
        }
    }

    fn con(
        mio: Option<Apunte>,
        suyo: Option<Apunte>,
        base: Option<&str>,
        recuerdo: Option<&str>,
        con_testigo: bool,
    ) -> Vec<Paso> {
        let mapa = |v: Option<&str>| -> BTreeMap<String, String> {
            v.map(|v| ("m".to_string(), v.to_string()))
                .into_iter()
                .collect()
        };
        plan_con(
            &mio.into_iter().collect::<Vec<_>>(),
            &suyo.into_iter().collect::<Vec<_>>(),
            &mapa(base),
            &mapa(recuerdo),
            con_testigo,
        )
    }

    fn t(k: &str) -> Vec<Paso> {
        vec![Paso::Traer(k.into())]
    }

    fn m(k: &str) -> Vec<Paso> {
        vec![Paso::Mandar(k.into())]
    }

    #[test]
    fn lo_vivo_que_es_justo_lo_que_se_borro_se_borra_aunque_no_haya_nada_acordado() {
        let r1 = Some("r1");
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", r1, false)),
                None,
                None,
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(marca("m", r1, false)),
                Some(vivo("m", "r1")),
                None,
                None,
                true
            ),
            m("m")
        );
        // Antes: sin base ganaba siempre lo vivo.
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", r1, false)),
                None,
                None,
                false
            ),
            m("m")
        );
        assert_eq!(
            con(
                Some(marca("m", r1, false)),
                Some(vivo("m", "r1")),
                None,
                None,
                false
            ),
            t("m")
        );
    }

    #[test]
    fn lo_vivo_distinto_de_lo_que_se_borro_gana_se_cambio_despues() {
        let r1 = Some("r1");
        assert_eq!(
            con(
                Some(vivo("m", "r2")),
                Some(marca("m", r1, false)),
                None,
                None,
                true
            ),
            m("m")
        );
        assert_eq!(
            con(
                Some(marca("m", r1, false)),
                Some(vivo("m", "r2")),
                None,
                None,
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(vivo("m", "r2")),
                Some(marca("m", r1, false)),
                r1,
                r1,
                true
            ),
            m("m")
        );
    }

    #[test]
    fn quien_borro_lo_habia_cambiado_justo_antes_lo_acordado_dice_que_el_otro_no_lo_toco() {
        let r2 = Some("r2");
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", r2, false)),
                Some("r1"),
                Some("r1"),
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", r2, false)),
                None,
                None,
                true
            ),
            m("m")
        );
    }

    #[test]
    fn si_lo_acordado_no_vale_esta_vez_sirve_lo_que_yo_recuerdo() {
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", None, false)),
                None,
                Some("r1"),
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", None, false)),
                None,
                None,
                true
            ),
            m("m")
        );
    }

    #[test]
    fn una_marca_sin_testigo_se_decide_por_lo_acordado_como_siempre() {
        let b = Some("r1");
        assert_eq!(
            con(
                Some(vivo("m", "r1")),
                Some(marca("m", None, false)),
                b,
                b,
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(vivo("m", "r2")),
                Some(marca("m", None, false)),
                b,
                b,
                true
            ),
            m("m")
        );
        // Restaurado de la papelera: lo acordado era «borrado» y lo vivo es
        // otra cosa → vuelve.
        let bo = Some(crate::disco::BORRADO);
        assert_eq!(
            con(
                Some(vivo("m", "r1+devuelto")),
                Some(marca("m", None, false)),
                bo,
                bo,
                true
            ),
            m("m")
        );
    }

    #[test]
    fn una_marca_de_algo_que_nunca_tuve_se_trae_para_pasarla_y_las_de_antes_de_los_codigos_no() {
        assert_eq!(
            con(None, Some(marca("m", Some("r1"), false)), None, None, true),
            t("m")
        );
        assert!(con(None, Some(marca("m", Some("r1"), false)), None, None, false).is_empty());
        let vieja = Apunte {
            alias: Some("47a".into()),
            ..borrado(&format!("{MARCA_VIEJA}47a"), crate::disco::BORRADO)
        };
        assert!(plan_con(&[], &[vieja], &sin_base(), &sin_base(), true).is_empty());
        assert_eq!(
            con(Some(marca("m", None, false)), None, None, None, true),
            m("m")
        );
    }

    #[test]
    fn borrado_para_siempre_pasa_al_que_aun_lo_guarda() {
        assert_eq!(
            con(
                Some(marca("m", None, false)),
                Some(marca("m", None, true)),
                None,
                None,
                true
            ),
            t("m")
        );
        assert_eq!(
            con(
                Some(marca("m", None, true)),
                Some(marca("m", None, false)),
                None,
                None,
                true
            ),
            m("m")
        );
        assert!(
            con(
                Some(marca("m", None, true)),
                Some(marca("m", None, true)),
                None,
                None,
                true
            )
            .is_empty()
        );
        assert!(
            con(
                Some(marca("m", None, false)),
                Some(marca("m", None, false)),
                None,
                None,
                true
            )
            .is_empty()
        );
        assert!(
            con(
                Some(marca("m", None, false)),
                Some(marca("m", None, true)),
                None,
                None,
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn sin_testigo_el_plan_es_el_de_siempre() {
        let mios = [
            vivo("a", "1"),
            vivo("b", "2"),
            marca("c", None, false),
            vivo("d", "4"),
        ];
        let suyos = [
            vivo("a", "1"),
            marca("b", None, false),
            vivo("c", "3"),
            vivo("e", "5"),
        ];
        let b = base(&[("a", "1"), ("b", "2"), ("c", "x")]);
        assert_eq!(
            plan(&mios, &suyos, &b),
            vec![
                Paso::Traer("b".into()),
                Paso::Traer("c".into()),
                Paso::Mandar("d".into()),
                Paso::Traer("e".into())
            ]
        );
        assert_eq!(
            plan(&mios, &suyos, &b),
            plan_con(&mios, &suyos, &b, &b, true)
        );
    }

    #[test]
    fn la_misma_lapida_se_reconoce_pase_por_donde_pase() {
        use crate::mensajes::LapidaDeChat;
        let l = LapidaDeChat {
            chat: "p".into(),
            cuando: 100,
            aparato: "a".into(),
            id: Some("a:100".into()),
            ..Default::default()
        };
        assert!(l.es_la_misma(&LapidaDeChat {
            cuando: 250,
            ..l.clone()
        }));
        assert!(!l.es_la_misma(&LapidaDeChat {
            id: Some("a:300".into()),
            ..l.clone()
        }));
        let vieja = LapidaDeChat {
            chat: "p".into(),
            cuando: 100,
            ..Default::default()
        };
        assert!(vieja.es_la_misma(&LapidaDeChat {
            aparato: "x".into(),
            ..vieja.clone()
        }));
        assert!(!vieja.es_la_misma(&LapidaDeChat {
            chat: "q".into(),
            ..vieja.clone()
        }));
    }
}
