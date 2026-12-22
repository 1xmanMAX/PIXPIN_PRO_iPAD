//! **Que entra en el Inbox** (`ClasificadorDelInbox.kt`, Mesa v3 decision 3):
//! lo de los chats que tenga archivo o enlace. Puro.
//!
//! - Una foto (o un video), un archivo (documento, audio o video segun su
//!   extension), una nota de voz, y una nota con un enlace. Las notas de solo
//!   texto, los lienzos, las paginas de PDF, las listas y los demas
//!   documentos de la app, no.
//! - El chat de una base aporta **lo subido a esa base** (arrastrado o
//!   pegado). Lo que la 0.25.28 copio a una base desde un chat es el mismo
//!   archivo que ya esta en su chat y no sale dos veces: se reconoce porque
//!   en un chat de verdad hay otro con el mismo nombre y el mismo tamano.

use std::collections::HashSet;

use super::datos::{FotoDelSistema, MensajeDelSistema};
use super::proveedor;

/// Que es un elemento del Inbox. Su [`TipoDelInbox::id`] es el de su opcion
/// en la propiedad «Tipo» (estable, viaja).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TipoDelInbox {
    Foto,
    Video,
    Documento,
    Audio,
    Enlace,
}

impl TipoDelInbox {
    pub const TODOS: [TipoDelInbox; 5] = [
        TipoDelInbox::Foto,
        TipoDelInbox::Video,
        TipoDelInbox::Documento,
        TipoDelInbox::Audio,
        TipoDelInbox::Enlace,
    ];

    pub fn id(self) -> &'static str {
        match self {
            TipoDelInbox::Foto => "foto",
            TipoDelInbox::Video => "video",
            TipoDelInbox::Documento => "documento",
            TipoDelInbox::Audio => "audio",
            TipoDelInbox::Enlace => "enlace",
        }
    }
}

/// Las extensiones que cuentan como audio.
pub const AUDIO: [&str; 13] = [
    "m4a", "mp3", "wav", "ogg", "oga", "opus", "aac", "flac", "amr", "3gp", "wma", "mid", "midi",
];

/// El tipo de `m` en el Inbox, o nada si no entra (sin mirar de que chat es).
pub fn tipo(m: &MensajeDelSistema) -> Option<TipoDelInbox> {
    match m.clase.as_str() {
        "imagen" if m.es_video => Some(TipoDelInbox::Video),
        "imagen" => Some(TipoDelInbox::Foto),
        "archivo" if m.es_video => Some(TipoDelInbox::Video),
        "archivo" if AUDIO.contains(&extension(&m.nombre).as_str()) => Some(TipoDelInbox::Audio),
        "archivo" => Some(TipoDelInbox::Documento),
        "voz" => Some(TipoDelInbox::Audio),
        "nota" if m.enlace.is_some() => Some(TipoDelInbox::Enlace),
        _ => None,
    }
}

/// Lo de la foto que entra en el Inbox, cada uno con su tipo.
pub fn de_la_foto(foto: &FotoDelSistema) -> Vec<(&MensajeDelSistema, TipoDelInbox)> {
    let huella = |m: &MensajeDelSistema| (m.nombre.trim().to_lowercase(), m.bytes);
    let con_huella = |m: &MensajeDelSistema| !m.nombre.trim().is_empty() && m.bytes > 0;
    let mut r: Vec<_> = foto
        .mensajes
        .iter()
        .filter_map(|m| Some((m, tipo(m)?)))
        .collect();
    if !foto.de_bases.is_empty() {
        let de_chats: HashSet<_> = foto
            .mensajes
            .iter()
            .filter(|m| con_huella(m))
            .map(huella)
            .collect();
        r.extend(
            foto.de_bases
                .iter()
                .filter(|m| !con_huella(m) || !de_chats.contains(&huella(m)))
                .filter_map(|m| Some((m, tipo(m)?))),
        );
    }
    r
}

/// La extension en minusculas (de 1 a 8 signos), o vacio.
pub fn extension(nombre: &str) -> String {
    proveedor::extension(nombre).unwrap_or_default()
}

/// Lo que se ensena de un enlace: sin el protocolo, el «www.» ni la barra
/// final.
pub fn nombre_de_enlace(url: &str) -> String {
    let s = url.split_once("://").map_or(url, |(_, r)| r);
    s.strip_prefix("www.")
        .unwrap_or(s)
        .trim_end_matches('/')
        .to_string()
}

/// El nombre con que sale en el Inbox.
pub fn nombre(m: &MensajeDelSistema, t: TipoDelInbox) -> String {
    if t == TipoDelInbox::Enlace {
        nombre_de_enlace(m.enlace.as_deref().unwrap_or_default())
    } else {
        proveedor::titulo(m)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn m(id: &str, clase: &str, nombre: &str, bytes: i64) -> MensajeDelSistema {
        MensajeDelSistema {
            nombre: nombre.into(),
            bytes,
            ..MensajeDelSistema::nuevo(id, Some(id), "p1", clase, "")
        }
    }

    #[test]
    fn cada_clase_con_su_tipo() {
        assert_eq!(
            tipo(&m("1", "imagen", "a.jpg", 1)),
            Some(TipoDelInbox::Foto)
        );
        assert_eq!(
            tipo(&m("1", "archivo", "a.PDF", 1)),
            Some(TipoDelInbox::Documento)
        );
        assert_eq!(
            tipo(&m("1", "archivo", "a.MP3", 1)),
            Some(TipoDelInbox::Audio)
        );
        assert_eq!(tipo(&m("1", "voz", "", 1)), Some(TipoDelInbox::Audio));
        let video = MensajeDelSistema {
            es_video: true,
            ..m("1", "archivo", "a.mp4", 1)
        };
        assert_eq!(tipo(&video), Some(TipoDelInbox::Video));
        assert_eq!(tipo(&m("1", "nota", "", 0)), None);
        let enlace = MensajeDelSistema {
            enlace: Some("https://www.x.es/".into()),
            ..m("1", "nota", "", 0)
        };
        assert_eq!(tipo(&enlace), Some(TipoDelInbox::Enlace));
        assert_eq!(nombre(&enlace, TipoDelInbox::Enlace), "x.es");
        for c in [
            "dibujo", "pagina", "miniapp", "tabla", "croquis", "proyecto",
        ] {
            assert_eq!(tipo(&m("1", c, "a.pdf", 1)), None, "{c}");
        }
    }

    #[test]
    fn lo_copiado_a_una_base_no_sale_dos_veces() {
        let foto = FotoDelSistema {
            mensajes: vec![m("1", "archivo", "Plano.pdf", 10)],
            de_bases: vec![
                m("2", "archivo", "plano.pdf ", 10),
                m("3", "archivo", "plano.pdf", 11),
                m("4", "archivo", "otro.pdf", 10),
            ],
            ..Default::default()
        };
        let ids: Vec<_> = de_la_foto(&foto)
            .iter()
            .map(|(m, _)| m.id.clone())
            .collect();
        assert_eq!(ids, ["1", "3", "4"]);
    }
}
