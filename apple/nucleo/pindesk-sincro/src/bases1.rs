//! **Las reglas de la capacidad `bases1`** (especificacion de Colecciones
//! §5.2–§5.4, decision 9). Porte de `bases/sincro/ReglasBases1.kt` de
//! PinDesk Android (rama de integracion, 231537ab). Puras: la
//! sincronizacion las llama en sus puntos de siempre.
//!
//! - **`propiedades` sin `bases1`**: a un par que no la anuncia no se le
//!   mandan (ni en los mensajes ni en el proyecto) y su ausencia en lo que
//!   llega de el **no es un borrado**: se mantiene el valor de aqui.
//! - **Rescate** (§5.2): si un par sin `bases1` fusiono por parrafos un
//!   documento de registros y perdio una alta de aqui, lo que llega se
//!   vuelve a juntar con lo de aqui desde lo acordado
//!   ([`crate::registros`]).
//! - **Permisos** (decision 9, de cortesia): de una coleccion de solo
//!   lectura no se aplican los cambios de un aparato sin permiso de edicion,
//!   y un aparato sin permiso no manda los suyos.
//!
//! El protocolo (`VERSION`) sigue en 4.

use std::collections::BTreeSet;

use pindesk_bases::formato::documento::{self, DocumentoDeRegistros};
use pindesk_bases::json::Json as JsonB;
use pindesk_bases::modelo::Permisos;

use crate::canonico::Json;
use crate::fusion::Cuenta;
use crate::kotlin;
use crate::registros;

/// La capacidad del saludo.
pub const CAPACIDAD: &str = "bases1";

const CLAVE: &str = "\"propiedades\"";

/// El JSON portatil de un mensaje (o de un proyecto) listo para un par:
/// igual, byte a byte, salvo que el par no tenga `bases1` y lleve
/// `propiedades`, que entonces se quitan (el resto en su orden y forma).
pub fn para_par(portatil: &str, con_bases1: bool) -> String {
    if con_bases1 || !portatil.contains(CLAVE) {
        return portatil.to_string();
    }
    let Ok(Json::Objeto(mut o)) = Json::analizar(portatil) else {
        return portatil.to_string();
    };
    if o.quitar("propiedades").is_none() {
        return portatil.to_string();
    }
    Json::Objeto(o).a_texto()
}

pub fn proyecto_para_par(portatil: Option<&str>, con_bases1: bool) -> Option<String> {
    portatil.map(|p| para_par(p, con_bases1))
}

fn propiedades(o: &Json) -> Option<&Json> {
    o.como_objeto()?
        .obtener("propiedades")
        .filter(|v| !matches!(v, Json::Nulo))
}

/// Lo que llega de un par (mensaje o proyecto): sin `bases1`, que no
/// traiga `propiedades` no las borra aqui.
pub fn al_recibir(llega: Json, aqui: Option<&Json>, con_bases1: bool) -> Json {
    let Some(de_aqui) = aqui.and_then(propiedades) else {
        return llega;
    };
    if con_bases1 || propiedades(&llega).is_some() {
        return llega;
    }
    match llega {
        Json::Objeto(mut o) => {
            o.poner("propiedades", de_aqui.clone());
            Json::Objeto(o)
        }
        otro => otro,
    }
}

/// Un documento rescatado: el texto nuevo y los registros `(k, id)` que
/// volvieron.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rescate {
    pub texto: String,
    pub registros: Vec<(String, String)>,
}

/// **Rescate tras un par sin `bases1`** (§5.2, §11.2): `llega` es lo que el
/// par antiguo dejo tras fusionar por lineas; `aqui`, lo de este aparato y
/// `acordado`, lo de la ultima vez en comun. `None` si no hay que rescatar.
pub fn rescatar(acordado: Option<&str>, aqui: &str, llega: &str) -> Option<Rescate> {
    if aqui == llega
        || !registros::es_documento(Some(llega))
        || !registros::es_documento(Some(aqui))
    {
        return None;
    }
    let mut cuenta = Cuenta::default();
    let junto = registros::juntar(acordado, aqui, llega, false, &mut cuenta)?;
    let canonico_llega = registros::canonico(&DocumentoDeRegistros::leer(llega)?);
    if junto == canonico_llega {
        return None;
    }
    let antes: BTreeSet<(String, String)> = DocumentoDeRegistros::leer(&canonico_llega)?
        .registros
        .into_iter()
        .map(|r| (r.k, r.id))
        .collect();
    let vuelven = DocumentoDeRegistros::leer(&junto)?
        .registros
        .into_iter()
        .map(|r| (r.k, r.id))
        .filter(|c| !antes.contains(c))
        .collect();
    Some(Rescate {
        texto: junto,
        registros: vuelven,
    })
}

fn texto_de(m: &Json) -> Option<&str> {
    kotlin::cadena(m, "texto")
}

fn es_basedatos(m: &Json) -> bool {
    DocumentoDeRegistros::tipo_de(texto_de(m)).as_deref() == Some("basedatos")
}

/// Los permisos de la coleccion de un chat (el `cab` de su `basedatos`);
/// `None` si el chat no es una coleccion.
pub fn permisos_de<'a>(mensajes_del_chat: impl IntoIterator<Item = &'a Json>) -> Option<Permisos> {
    let doc = mensajes_del_chat.into_iter().find(|m| es_basedatos(m))?;
    let cab = DocumentoDeRegistros::leer(texto_de(doc)?)?.cabecera;
    let solo = cab.get("soloLectura").and_then(JsonB::contenido).as_deref() == Some("true");
    let editores = match cab.get("editores") {
        Some(JsonB::Lista(l)) => l
            .iter()
            .filter_map(|e| e.como_texto().map(str::to_string))
            .collect(),
        _ => BTreeSet::new(),
    };
    Some(Permisos {
        solo_lectura: solo,
        editores,
        propietario: cab
            .get("propietario")
            .and_then(JsonB::como_texto)
            .map(str::to_string),
    })
}

const CLAVES_DE_PERMISOS: [&str; 3] = ["soloLectura", "editores", "propietario"];

/// La identidad de un aparato en los permisos (`ap:<id>`).
pub fn identidad(aparato: &str) -> BTreeSet<String> {
    [format!("ap:{aparato}")].into()
}

/// **Nadie se da derechos a si mismo** (revision S4, M2 y N1): si lo que
/// llega de `aparato` cambia los permisos de la `basedatos` de aqui dandole
/// mas derechos a el y no es el propietario, se queda con los permisos de
/// aqui (lo demas del documento, si entra).
pub fn sin_cambios_de_permisos(aqui: Option<&Json>, llega: Json, aparato: Option<&str>) -> Json {
    let (Some(aparato), Some(aqui)) = (aparato, aqui) else {
        return llega;
    };
    if !es_basedatos(aqui) || !es_basedatos(&llega) {
        return llega;
    }
    let (Some(antes), Some(despues)) = (
        permisos_de(std::iter::once(aqui)),
        permisos_de(std::iter::once(&llega)),
    ) else {
        return llega;
    };
    if antes == despues {
        return llega;
    }
    let quien = format!("ap:{aparato}");
    if antes.propietario.as_deref().is_none_or(|p| p == quien) {
        return llega;
    }
    let se_da_derechos = despues.propietario != antes.propietario
        || (despues.editores.contains(&quien) && !antes.editores.contains(&quien))
        || (antes.solo_lectura
            && !despues.solo_lectura
            && !antes.puede_editar(&identidad(aparato)));
    if !se_da_derechos {
        return llega;
    }
    let (Some(da), Some(dl)) = (
        texto_de(aqui).and_then(DocumentoDeRegistros::leer),
        texto_de(&llega).and_then(DocumentoDeRegistros::leer),
    ) else {
        return llega;
    };
    let mut cab = dl.cabecera.clone();
    for k in CLAVES_DE_PERMISOS {
        match da.cabecera.get(k) {
            Some(v) => {
                cab.insert(k.to_string(), v.clone());
            }
            None => {
                cab.remove(k);
            }
        }
    }
    let regs: Vec<_> = dl.registros.iter().map(|r| r.json.clone()).collect();
    let texto = documento::escribir(&cab, &regs, &dl.sueltas);
    match llega {
        Json::Objeto(mut o) => {
            o.poner("texto", Json::Cadena(texto));
            Json::Objeto(o)
        }
        otro => otro,
    }
}

/// **Cambios que llegan de la nube** (revision S4, I3): se aceptan salvo en
/// una coleccion de solo lectura sin editores en el aparato de su
/// propietario (`yo`).
pub fn acepta_de_la_nube<'a>(
    yo: Option<&str>,
    mensajes_del_chat: impl IntoIterator<Item = &'a Json>,
) -> bool {
    let Some(p) = permisos_de(mensajes_del_chat) else {
        return true;
    };
    !(p.solo_lectura
        && p.editores.is_empty()
        && yo.is_some_and(|yo| p.propietario.as_deref() == Some(&format!("ap:{yo}"))))
}

/// Si los cambios que llegan de `aparato` a este chat se aplican: siempre,
/// salvo en una coleccion de solo lectura en la que no es ni propietario ni
/// editor.
pub fn acepta_cambios_de<'a>(
    aparato: Option<&str>,
    mensajes_del_chat: impl IntoIterator<Item = &'a Json>,
) -> bool {
    let Some(aparato) = aparato else {
        return true;
    };
    permisos_de(mensajes_del_chat).is_none_or(|p| p.puede_editar(&identidad(aparato)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn msg(texto: &str) -> Json {
        Json::analizar(&format!(
            "{{\"id\":\"m1\",\"texto\":{}}}",
            Json::Cadena(texto.into()).a_texto()
        ))
        .unwrap()
    }

    #[test]
    fn para_par_quita_las_propiedades_solo_sin_bases1() {
        let p = r#"{"id":"a","propiedades":{"B":{"p":1}},"texto":"x"}"#;
        assert_eq!(para_par(p, true), p);
        assert_eq!(para_par(p, false), r#"{"id":"a","texto":"x"}"#);
        let sin = r#"{"id":"a","texto":"\"propiedades\""}"#;
        assert_eq!(para_par(sin, false), sin);
    }

    #[test]
    fn al_recibir_sin_bases1_no_borra() {
        let aqui = Json::analizar(r#"{"id":"a","propiedades":{"B":{"p":1}}}"#).unwrap();
        let llega = Json::analizar(r#"{"id":"a","texto":"n"}"#).unwrap();
        let r = al_recibir(llega.clone(), Some(&aqui), false);
        assert_eq!(propiedades(&r), propiedades(&aqui));
        let r = al_recibir(llega.clone(), Some(&aqui), true);
        assert_eq!(r, llega);
    }

    #[test]
    fn permisos_y_nadie_se_da_derechos() {
        let cab = r#"{"base":"B","doc":"basedatos","formato":1,"k":"cab","propietario":"ap:DUENO","soloLectura":true}"#;
        let aqui = msg(cab);
        assert!(!acepta_cambios_de(Some("OTRO"), [&aqui]));
        assert!(acepta_cambios_de(Some("DUENO"), [&aqui]));
        assert!(acepta_cambios_de(None, [&aqui]));
        let trampa = msg(
            r#"{"base":"B","doc":"basedatos","editores":["ap:OTRO"],"formato":1,"k":"cab","propietario":"ap:DUENO","soloLectura":true}"#,
        );
        let r = sin_cambios_de_permisos(Some(&aqui), trampa, Some("OTRO"));
        assert_eq!(kotlin::cadena(&r, "texto"), Some(cab));
        assert!(!acepta_de_la_nube(Some("DUENO"), [&aqui]));
        assert!(acepta_de_la_nube(Some("OTRO"), [&aqui]));
    }

    #[test]
    fn rescate_devuelve_lo_que_perdio_un_par_antiguo() {
        let cab = r#"{"base":"B","doc":"fila","formato":1,"k":"cab"}"#;
        let acordado = format!("{cab}\n{{\"id\":\"a\",\"k\":\"x\",\"v\":1}}");
        let aqui = format!("{acordado}\n{{\"id\":\"b\",\"k\":\"x\",\"v\":2}}");
        let llega = format!("{cab}\n{{\"id\":\"a\",\"k\":\"x\",\"v\":3}}");
        let r = rescatar(Some(&acordado), &aqui, &llega).unwrap();
        assert_eq!(r.registros, vec![("x".to_string(), "b".to_string())]);
        assert!(r.texto.contains("\"v\":3"));
        assert!(rescatar(Some(&acordado), &aqui, &aqui).is_none());
    }
}
