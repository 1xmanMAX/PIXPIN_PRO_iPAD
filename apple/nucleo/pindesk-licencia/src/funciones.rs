//! **Las funciones de PinDesk, por su id del catalogo** (7-nov-2026).
//!
//! Los ids son los MISMOS que en Android (`cuenta/Disponible.kt`) y en el
//! servidor (`servidor/pindesk/src/catalogo-inicial.mjs`): una sola lista
//! para todas las apps, y desde el panel se cambia cada una para todas a la
//! vez. Lo que solo existe en Windows lleva su id propio ([`WINDOWS`]); el
//! servidor lo acepta tal cual (el panel admite cualquier id), y mientras el
//! dueno no lo anada al catalogo esta **oculto** en la edicion restringida.
//! La tabla de que es cada uno en Windows esta en docs/licencias.md.

/// **El estado de una funcion** en el catalogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Estado {
    /// No se ve en absoluto (ni con candado) y nada suyo arranca de fondo.
    Oculta,
    /// Para todos.
    Gratis,
    /// Con Pro (pagado o la prueba de 30 dias) o regalada a esa persona.
    Pro,
}

impl Estado {
    pub fn de_texto(s: &str) -> Option<Estado> {
        match s {
            "oculta" => Some(Estado::Oculta),
            "gratis" => Some(Estado::Gratis),
            "pro" => Some(Estado::Pro),
            _ => None,
        }
    }

    pub fn texto(self) -> &'static str {
        match self {
            Estado::Oculta => "oculta",
            Estado::Gratis => "gratis",
            Estado::Pro => "pro",
        }
    }
}

// ---------------------------------------------------------------------------
// Los de Android (y del servidor)

pub const VISORES: &str = "visores";
pub const ASISTENTE: &str = "asistente";
pub const TAREAS: &str = "tareas";
pub const CUENTA: &str = "cuenta";
pub const PINES: &str = "pines";
pub const RIEL_MARCADOR: &str = "riel.marcador";
pub const RIEL_LAPIZ: &str = "riel.lapiz";
pub const RIEL_MARCO: &str = "riel.marco";
pub const MARCAS_TEXTO: &str = "marcas.texto";
pub const COMENTARIOS: &str = "comentarios";
pub const EXPORTAR: &str = "exportar";
pub const CHATS: &str = "chats";
pub const CAPTURAS: &str = "capturas";
pub const GRABAR: &str = "grabar";
pub const LIENZO: &str = "lienzo";
pub const HORARIO: &str = "horario";
pub const LECCIONES: &str = "lecciones";
pub const SINCRONIZAR: &str = "sincronizar";
pub const ESCANER: &str = "escaner";
pub const MUSICA: &str = "musica";
pub const ANKI: &str = "anki";
pub const PLANOS_MEDIR: &str = "planos.medir";
pub const WIDGETS: &str = "widgets";
pub const JEV: &str = "jev";
pub const COMUNIDAD: &str = "comunidad";
/// **PinDesk dentro de Flow Launcher** (`p …`, Android `Disponible.FLOW`):
/// en Windows, lo que el plugin (`pindesk-lanzador`) le pide a la app y lo
/// que ensena al buscar (`apps/pindesk/src/puerta_de_flow.rs`).
pub const FLOW: &str = "flow";
/// **Excel, Word, PowerPoint y PDF de verdad del asistente**, hechos en el
/// servidor con las skills de Claude (12-nov-2026, Android v0.206
/// `Disponible.ASISTENTE_DOCUMENTOS`). Pide tambien [`ASISTENTE`].
pub const ASISTENTE_DOCUMENTOS: &str = "asistente.documentos";
/// **La memoria de las clases grabadas**: resumenes por niveles, preguntas
/// con su minuto y apuntes en PDF (Android `Disponible.MEMORIA_CLASES`).
pub const MEMORIA_CLASES: &str = "memoria.clases";
/// **Los conectores del agente** (servidores MCP: Drive, Notion, GitHub…;
/// Android `Disponible.CONECTORES`, `751dab1a`). Oculta de fabrica, como en
/// `catalogo-inicial.mjs`: se abre desde el panel.
pub const CONECTORES: &str = "agente.conectores";

/// Todos los de Android, en el orden de `Disponible.kt`.
pub const DE_ANDROID: [&str; 29] = [
    VISORES,
    ASISTENTE,
    TAREAS,
    CUENTA,
    PINES,
    RIEL_MARCADOR,
    RIEL_LAPIZ,
    RIEL_MARCO,
    MARCAS_TEXTO,
    COMENTARIOS,
    EXPORTAR,
    CHATS,
    CAPTURAS,
    GRABAR,
    LIENZO,
    HORARIO,
    LECCIONES,
    SINCRONIZAR,
    ESCANER,
    MUSICA,
    ANKI,
    PLANOS_MEDIR,
    WIDGETS,
    JEV,
    COMUNIDAD,
    FLOW,
    ASISTENTE_DOCUMENTOS,
    MEMORIA_CLASES,
    CONECTORES,
];

// ---------------------------------------------------------------------------
// Los que solo trae el servidor

/// **La voz a texto en la nube** (Whisper en Groq, por el servidor;
/// `catalogo-inicial.mjs` revision 5, Android `03173ea3`): la llamada con IA
/// y la pildora del agente la usan si esta; sin ella, o quitada a la cuenta,
/// se oye solo con lo del PC. **Gratis de fabrica** (como en el servidor),
/// para que nadie la pierda con un catalogo de antes que no la trae. El modo
/// de cada persona (plan, ilimitado, limitado o solo de pago) lo decide el
/// servidor en cada peticion (`pindesk_cuenta::voz_a_texto`).
pub const VOZ_NUBE: &str = "voz.nube";

/// Los ids del catalogo del servidor que no son de una pantalla de Android
/// ni solo de Windows.
pub const DEL_SERVIDOR: [&str; 1] = [VOZ_NUBE];

// ---------------------------------------------------------------------------
// Los que solo tiene Windows

/// Abrir y editar planos CAD (DWG/DXF) con su editor.
pub const PLANOS_CAD: &str = "planos.cad";
/// La IA de PinDesk Plantillas (sin IA, Plantillas es de todos).
pub const PLANTILLAS_IA: &str = "plantillas.ia";
/// Los grupos de ventanas (abrir de golpe las de un trabajo).
pub const GRUPOS_VENTANAS: &str = "grupos.ventanas";

/// Los ids que solo tiene Windows.
pub const WINDOWS: [&str; 3] = [PLANOS_CAD, PLANTILLAS_IA, GRUPOS_VENTANAS];

/// **El catalogo de fabrica**: el del relanzamiento, el mismo que Android
/// (`Disponible.DE_FABRICA`, 0.184.0) y que la revision 3 de
/// `catalogo-inicial.mjs`: solo **los visores** (para ver), **las tareas** y
/// **la cuenta**. El asistente, los pines, PinDesk en Flow y todo lo demas
/// se abren desde el panel. Lo que no esta aqui, oculto (tambien los ids de
/// [`WINDOWS`]). Manda sin servidor, o hasta que llega el primer catalogo
/// firmado. Y, de la revision 5, [`VOZ_NUBE`] gratis: un catalogo firmado
/// de antes que no la trae la deja como estaba (gratis).
pub const DE_FABRICA: [(&str, Estado); 4] = [
    (VISORES, Estado::Gratis),
    (TAREAS, Estado::Gratis),
    (CUENTA, Estado::Gratis),
    (VOZ_NUBE, Estado::Gratis),
];

/// La revision de `catalogo-inicial.mjs` con la que se copio
/// [`DE_FABRICA`] (sube al cambiar la de Android).
pub const REVISION_DE_FABRICA: u32 = 3;

/// El estado de fabrica de `id`.
pub fn de_fabrica(id: &str) -> Estado {
    DE_FABRICA
        .iter()
        .find(|(i, _)| *i == id)
        .map_or(Estado::Oculta, |(_, e)| *e)
}

/// Si `id` tiene la forma que admite el panel del servidor
/// (`^[a-z0-9.\-_]{2,60}$`).
pub fn id_valido(id: &str) -> bool {
    (2..=60).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_ids_son_los_de_android_y_validos_para_el_panel() {
        let mut vistos = std::collections::HashSet::new();
        for id in DE_ANDROID
            .iter()
            .chain(WINDOWS.iter())
            .chain(DEL_SERVIDOR.iter())
        {
            assert!(id_valido(id), "{id}");
            assert!(vistos.insert(*id), "repetido: {id}");
        }
        assert!(!id_valido("A"));
        assert!(!id_valido("con espacio"));
    }

    #[test]
    fn el_de_fabrica_es_el_del_relanzamiento() {
        assert_eq!(de_fabrica(VISORES), Estado::Gratis);
        assert_eq!(de_fabrica(TAREAS), Estado::Gratis);
        assert_eq!(de_fabrica(CUENTA), Estado::Gratis);
        // Revision 5: la voz en la nube, gratis (como en el servidor).
        assert_eq!(de_fabrica(VOZ_NUBE), Estado::Gratis);
        // Revision 3 (Android 0.184.0): ocultos de fabrica.
        assert_eq!(de_fabrica(ASISTENTE), Estado::Oculta);
        assert_eq!(de_fabrica(PINES), Estado::Oculta);
        assert_eq!(de_fabrica(FLOW), Estado::Oculta);
        assert_eq!(de_fabrica(CHATS), Estado::Oculta);
        assert_eq!(de_fabrica(PLANOS_CAD), Estado::Oculta);
        assert_eq!(de_fabrica("teletransporte"), Estado::Oculta);
    }

    #[test]
    fn los_estados_van_y_vuelven() {
        for e in [Estado::Oculta, Estado::Gratis, Estado::Pro] {
            assert_eq!(Estado::de_texto(e.texto()), Some(e));
        }
        assert_eq!(Estado::de_texto("raro"), None);
    }

    #[test]
    fn el_catalogo_del_servidor_trae_los_de_android() {
        // Las muestras se hicieron con el catalogo de fabrica de
        // `catalogo-inicial.mjs`: cada id suyo es uno de los de aqui.
        let m: serde_json::Value =
            serde_json::from_str(include_str!("../pruebas/servidor.json")).unwrap();
        let k = crate::Publica::de_base64(m["publica"].as_str().unwrap()).unwrap();
        let c = k.comprobar(&m["catalogo"]).unwrap();
        // (Desde la revision 3 el servidor trae tambien los de Windows.)
        for id in c["funciones"].as_object().unwrap().keys() {
            assert!(
                DE_ANDROID.contains(&id.as_str())
                    || WINDOWS.contains(&id.as_str())
                    || DEL_SERVIDOR.contains(&id.as_str()),
                "id nuevo del servidor: {id}"
            );
        }
    }
}
