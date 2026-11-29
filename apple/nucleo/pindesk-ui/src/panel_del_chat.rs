//! **El panel lateral del chat** (25-nov-2026, como PinDesk Android 0.256,
//! `PanelLateralDelChat`): la barra que sale del borde de la pantalla
//! (`barra_de_soltar`) ya no sale solo al arrastrar algo; su boton de la
//! cabecera del chat la abre cuando se quiera, con un buscador y, por este
//! orden, **Chats**, **Cuadernos**, **Clases grabadas** y **Reuniones** de
//! todos los chats. Pulsar uno lo abre; soltar encima lo arrastrado (una
//! burbuja, ficheros del Explorador) lo mete en ese chat o ese cuaderno.
//!
//! Aqui va lo que se decide sin ventana, para probarlo:
//! - **que ensena** ([`secciones`], [`filtrar`], [`tipo_de_grabacion`],
//!   [`duracion`], [`una_linea`]);
//! - **que se hace al soltar** sobre cada cosa ([`al_soltar`]).
//!
//! Donde cae cada fila, que fila hay bajo el cursor y el desplazamiento solo
//! cerca de los bordes son de la barra (`barra_de_soltar::Disposicion`).
//! Quien lee los chats y sus cuadernos, quien pinta y quien suelta es la app
//! (`ventana_chat::panel_del_chat`).

use crate::resaltado::hay_coincidencia;

/// Las secciones del panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tipo {
    Chat,
    Cuaderno,
    Clase,
    Reunion,
}

/// El orden en que salen, el que pidio el usuario.
pub const ORDEN: [Tipo; 4] = [Tipo::Chat, Tipo::Cuaderno, Tipo::Clase, Tipo::Reunion];

/// Lo mas que se ensena de la ultima linea de un chat.
pub const LARGO_DEL_DETALLE: usize = 80;

/// **Un elemento del panel.** `clave` es unica en todo el panel (por ella
/// se sabe cual es al rehacer la lista); `proyecto`, el chat (el suyo, si
/// es un cuaderno); `carpeta`, el `id` del mensaje del cuaderno o la
/// grabacion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elemento {
    pub tipo: Tipo,
    pub clave: String,
    pub proyecto: String,
    pub nombre: String,
    /// La linea de debajo: la ultima del chat, o el chat de un cuaderno.
    pub detalle: String,
    /// Cuando se toco (milisegundos desde 1970): ordena los cuadernos.
    pub cuando: i64,
    pub carpeta: Option<String>,
}

impl Elemento {
    /// Un chat de la lista.
    pub fn chat(proyecto: &str, nombre: &str, detalle: &str, cuando: i64) -> Elemento {
        Elemento {
            tipo: Tipo::Chat,
            clave: clave_de_chat(proyecto),
            proyecto: proyecto.to_string(),
            nombre: nombre.to_string(),
            detalle: una_linea(detalle, LARGO_DEL_DETALLE),
            cuando,
            carpeta: None,
        }
    }

    /// Un cuaderno, una clase o una reunion (`carpeta`, su mensaje) del
    /// chat `proyecto`.
    pub fn carpeta(
        tipo: Tipo,
        proyecto: &str,
        carpeta: &str,
        nombre: &str,
        detalle: &str,
        cuando: i64,
    ) -> Elemento {
        Elemento {
            tipo,
            clave: clave_de_carpeta(proyecto, carpeta),
            proyecto: proyecto.to_string(),
            nombre: nombre.to_string(),
            detalle: detalle.to_string(),
            cuando,
            carpeta: Some(carpeta.to_string()),
        }
    }
}

/// Una seccion con lo suyo, ya en su orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seccion {
    pub tipo: Tipo,
    pub elementos: Vec<Elemento>,
}

/// La clave del chat `proyecto`.
pub fn clave_de_chat(proyecto: &str) -> String {
    format!("chat:{proyecto}")
}

/// La clave del cuaderno o la grabacion `carpeta` del chat `proyecto`.
pub fn clave_de_carpeta(proyecto: &str, carpeta: &str) -> String {
    format!("carpeta:{proyecto}/{carpeta}")
}

/// Un texto en una linea, sin saltos ni espacios de mas a los lados, de
/// `largo` letras como mucho.
pub fn una_linea(s: &str, largo: usize) -> String {
    s.replace(['\n', '\r'], " ")
        .trim()
        .chars()
        .take(largo)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// **Si una grabacion es una reunion o una clase.** Las dos se guardan
/// igual; lo que tiene una reunion lo mira quien llama en su nota de voz
/// (`reunion_por_lo_que_lleva`: sus temas, lo apuntado en vivo, los clips
/// de la camara de la presencial, `carpeta_de_paginas::es_reunion`). Si
/// nada de eso, por su nombre («Reunión 25 nov…», `prefijo_de_reunion`, de
/// tres letras al menos); si tampoco, es una clase.
pub fn tipo_de_grabacion(
    reunion_por_lo_que_lleva: bool,
    nombre: &str,
    prefijo_de_reunion: Option<&str>,
) -> Tipo {
    if reunion_por_lo_que_lleva {
        return Tipo::Reunion;
    }
    let plegar =
        |s: &str| -> String { s.trim().chars().map(crate::resaltado::normalizar).collect() };
    match prefijo_de_reunion.map(plegar) {
        Some(p) if p.chars().count() >= 3 && plegar(nombre).starts_with(&p) => Tipo::Reunion,
        _ => Tipo::Clase,
    }
}

/// Lo que dura, `12:34` o `1:02:03`, para la linea de debajo de una
/// grabacion (con cifras de siempre en cualquier idioma).
pub fn duracion(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let s = ms / 1000;
    let (h, m, ss) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{ss:02}")
    } else {
        format!("{m}:{ss:02}")
    }
}

/// **Las cuatro secciones**: los chats como en la lista (`chats`, ya en su
/// orden) y los cuadernos, las clases y las reuniones de todos los chats
/// (`carpetas`, cada una con su `tipo`), lo mas reciente arriba y, a la
/// par, por su nombre. `ve` dice que secciones ensena la edicion: las demas
/// no salen del todo. Una seccion vacia sale igual (dice que no hay).
pub fn secciones(
    chats: Vec<Elemento>,
    carpetas: Vec<Elemento>,
    ve: impl Fn(Tipo) -> bool,
) -> Vec<Seccion> {
    let de = |t: Tipo| -> Vec<Elemento> {
        if t == Tipo::Chat {
            return chats
                .iter()
                .filter(|e| e.tipo == Tipo::Chat)
                .cloned()
                .collect();
        }
        let mut v: Vec<Elemento> = carpetas.iter().filter(|e| e.tipo == t).cloned().collect();
        v.sort_by(|a, b| {
            b.cuando
                .cmp(&a.cuando)
                .then_with(|| a.nombre.cmp(&b.nombre))
        });
        v
    };
    ORDEN
        .iter()
        .filter(|&&t| ve(t))
        .map(|&t| Seccion {
            tipo: t,
            elementos: de(t),
        })
        .collect()
}

/// **Lo que casa con `consulta`**, sin mirar tildes ni mayusculas, por su
/// nombre o su linea de debajo. Sin nada escrito, todo. Las secciones que
/// se quedan sin nada no salen: al buscar, una cabecera vacia es ruido.
pub fn filtrar(secciones: &[Seccion], consulta: &str) -> Vec<Seccion> {
    let aguja = consulta.trim();
    if aguja.is_empty() {
        return secciones.to_vec();
    }
    secciones
        .iter()
        .filter_map(|s| {
            let quedan: Vec<Elemento> = s
                .elementos
                .iter()
                .filter(|e| {
                    hay_coincidencia(&e.nombre, aguja) || hay_coincidencia(&e.detalle, aguja)
                })
                .cloned()
                .collect();
            (!quedan.is_empty()).then_some(Seccion {
                tipo: s.tipo,
                elementos: quedan,
            })
        })
        .collect()
}

/// Lo que se hace con lo soltado sobre un elemento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    /// Nada (un mensaje soltado en su propio chat ya esta ahi).
    Nada,
    /// Entra en el chat `.0`: un mensaje, como «Reenviar»; ficheros, como
    /// si se soltaran en el.
    AlChat(String),
    /// Entra en el cuaderno o la grabacion `carpeta` del chat `proyecto`,
    /// como «Añadir a cuaderno…». Un cuaderno es de un chat: lo de otro
    /// (`copiar_antes`) se copia primero a ese chat y entra la copia.
    AlCuaderno {
        carpeta: String,
        proyecto: String,
        copiar_antes: bool,
    },
}

/// **Que se hace al soltar sobre `destino`**: un mensaje del chat `origen`
/// (`es_mensaje`) o ficheros de fuera, que no son de ningun chat.
/// `se_puede_meter`: si ese mensaje puede ir en un cuaderno.
pub fn al_soltar(
    destino: &Elemento,
    es_mensaje: bool,
    origen: Option<&str>,
    se_puede_meter: bool,
) -> Accion {
    match destino.tipo {
        Tipo::Chat if es_mensaje && origen == Some(destino.proyecto.as_str()) => Accion::Nada,
        Tipo::Chat => Accion::AlChat(destino.proyecto.clone()),
        Tipo::Cuaderno | Tipo::Clase | Tipo::Reunion => match &destino.carpeta {
            Some(carpeta) if !es_mensaje || se_puede_meter => Accion::AlCuaderno {
                carpeta: carpeta.clone(),
                proyecto: destino.proyecto.clone(),
                copiar_antes: !es_mensaje || origen != Some(destino.proyecto.as_str()),
            },
            _ => Accion::Nada,
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los chats como los da la lista: «Mensajes guardados» primero.
    fn chats() -> Vec<Elemento> {
        vec![
            Elemento::chat("guardados", "Mensajes guardados", "una nota", 20),
            Elemento::chat("obra", "Reforma Olmo", "Visita de obra", 600),
            Elemento::chat("tesis", "Tesis", "Clase de cálculo\nsegunda linea", 500),
        ]
    }

    fn carpetas() -> Vec<Elemento> {
        vec![
            Elemento::carpeta(
                Tipo::Cuaderno,
                "tesis",
                "c1",
                "Apuntes de estructuras",
                "Tesis",
                300,
            ),
            Elemento::carpeta(
                Tipo::Cuaderno,
                "obra",
                "c2",
                "Mediciones",
                "Reforma Olmo",
                400,
            ),
            Elemento::carpeta(
                Tipo::Clase,
                "tesis",
                "g1",
                "Clase de cálculo",
                "Tesis · 2:05",
                500,
            ),
            Elemento::carpeta(
                Tipo::Reunion,
                "obra",
                "g2",
                "Visita de obra",
                "Reforma Olmo · 45:00",
                600,
            ),
        ]
    }

    fn todas(ve: impl Fn(Tipo) -> bool) -> Vec<Seccion> {
        secciones(chats(), carpetas(), ve)
    }

    #[test]
    fn las_cuatro_secciones_salen_en_su_orden() {
        let tipos: Vec<Tipo> = todas(|_| true).iter().map(|s| s.tipo).collect();
        assert_eq!(
            tipos,
            vec![Tipo::Chat, Tipo::Cuaderno, Tipo::Clase, Tipo::Reunion]
        );
    }

    #[test]
    fn los_chats_como_en_la_lista_la_general_primero() {
        let s = todas(|_| true);
        let chats = &s[0].elementos;
        assert_eq!(chats[0].nombre, "Mensajes guardados");
        assert_eq!(chats[0].clave, "chat:guardados");
        assert_eq!(
            chats.iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(),
            ["Mensajes guardados", "Reforma Olmo", "Tesis"]
        );
        // La linea de debajo, en una sola linea.
        assert_eq!(chats[2].detalle, "Clase de cálculo segunda linea");
    }

    #[test]
    fn los_cuadernos_de_todos_los_chats_lo_mas_reciente_arriba() {
        let s = todas(|_| true);
        let cuadernos = &s[1].elementos;
        assert_eq!(
            cuadernos
                .iter()
                .map(|e| e.nombre.as_str())
                .collect::<Vec<_>>(),
            ["Mediciones", "Apuntes de estructuras"]
        );
        assert_eq!(cuadernos[0].detalle, "Reforma Olmo");
        assert_eq!(cuadernos[0].proyecto, "obra");
        assert_eq!(cuadernos[0].carpeta.as_deref(), Some("c2"));
        // A la par de fecha, por su nombre.
        let mismos = vec![
            Elemento::carpeta(Tipo::Cuaderno, "a", "2", "Zeta", "", 7),
            Elemento::carpeta(Tipo::Cuaderno, "a", "1", "Alfa", "", 7),
        ];
        let s = secciones(Vec::new(), mismos, |_| true);
        assert_eq!(s[1].elementos[0].nombre, "Alfa");
    }

    #[test]
    fn las_clases_y_las_reuniones_cada_una_en_la_suya() {
        let s = todas(|_| true);
        assert_eq!(s[2].elementos[0].nombre, "Clase de cálculo");
        assert_eq!(s[2].elementos.len(), 1);
        assert_eq!(s[3].elementos[0].nombre, "Visita de obra");
        assert_eq!(s[3].elementos.len(), 1);
    }

    #[test]
    fn una_grabacion_es_reunion_por_lo_que_lleva_o_por_su_nombre() {
        assert_eq!(
            tipo_de_grabacion(true, "Clase 25-10", Some("Reunión")),
            Tipo::Reunion
        );
        assert_eq!(
            tipo_de_grabacion(false, "Reunión 25 nov", Some("Reunión")),
            Tipo::Reunion
        );
        // Sin tildes ni mayusculas.
        assert_eq!(
            tipo_de_grabacion(false, "  reunion de obra", Some("Reunión ")),
            Tipo::Reunion
        );
        assert_eq!(
            tipo_de_grabacion(false, "Reunión 25 nov", None),
            Tipo::Clase
        );
        assert_eq!(
            tipo_de_grabacion(false, "Clase de cálculo", Some("Reunión")),
            Tipo::Clase
        );
        // Un prefijo de menos de tres letras no vale (todo casaria).
        assert_eq!(tipo_de_grabacion(false, "Re", Some("Re")), Tipo::Clase);
    }

    #[test]
    fn la_edicion_esconde_las_secciones_que_no_ve() {
        let s = todas(|t| t == Tipo::Clase || t == Tipo::Reunion);
        assert_eq!(
            s.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Clase, Tipo::Reunion]
        );
        assert!(todas(|_| false).is_empty());
    }

    #[test]
    fn una_seccion_vacia_sale_igual() {
        let s = secciones(chats(), Vec::new(), |_| true);
        assert_eq!(s.len(), 4);
        assert!(s[1].elementos.is_empty() && s[3].elementos.is_empty());
    }

    #[test]
    fn el_buscador_filtra_todo_sin_mirar_tildes_y_quita_las_secciones_vacias() {
        let s = todas(|_| true);
        let f = filtrar(&s, "calculo");
        // La clase y el chat «Tesis», cuya ultima linea es esa clase.
        assert_eq!(
            f.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Chat, Tipo::Clase]
        );
        assert_eq!(f[0].elementos.len(), 1);
        assert_eq!(f[0].elementos[0].nombre, "Tesis");
        assert_eq!(f[1].elementos[0].nombre, "Clase de cálculo");
        // Por la linea de debajo: el chat de cada cosa.
        let olmo = filtrar(&s, "OLMO");
        assert_eq!(
            olmo.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Chat, Tipo::Cuaderno, Tipo::Reunion]
        );
        assert_eq!(filtrar(&s, "  "), s);
        assert!(filtrar(&s, "zzz").is_empty());
    }

    #[test]
    fn al_soltar_un_mensaje_en_un_chat_se_envia_y_en_el_suyo_nada() {
        let chat = Elemento::chat("obra", "Reforma Olmo", "", 0);
        assert_eq!(
            al_soltar(&chat, true, Some("guardados"), true),
            Accion::AlChat("obra".into())
        );
        assert_eq!(al_soltar(&chat, true, Some("obra"), true), Accion::Nada);
        // Unos ficheros de fuera entran aunque sea el chat abierto.
        assert_eq!(
            al_soltar(&chat, false, Some("obra"), true),
            Accion::AlChat("obra".into())
        );
    }

    #[test]
    fn al_soltar_en_un_cuaderno_entra_copiado_antes_si_es_de_otro_chat() {
        let cuaderno = Elemento::carpeta(Tipo::Cuaderno, "obra", "9", "Mediciones", "", 0);
        let en = |copiar_antes| Accion::AlCuaderno {
            carpeta: "9".into(),
            proyecto: "obra".into(),
            copiar_antes,
        };
        assert_eq!(al_soltar(&cuaderno, true, Some("obra"), true), en(false));
        assert_eq!(al_soltar(&cuaderno, true, Some("tesis"), true), en(true));
        assert_eq!(al_soltar(&cuaderno, true, None, true), en(true));
        assert_eq!(
            al_soltar(&cuaderno, true, Some("obra"), false),
            Accion::Nada
        );
        // Los ficheros siempre entran antes en el chat del cuaderno.
        assert_eq!(al_soltar(&cuaderno, false, Some("obra"), false), en(true));
        let clase = Elemento::carpeta(Tipo::Clase, "tesis", "5", "Clase", "", 0);
        assert_eq!(
            al_soltar(&clase, true, Some("tesis"), true),
            Accion::AlCuaderno {
                carpeta: "5".into(),
                proyecto: "tesis".into(),
                copiar_antes: false,
            }
        );
        // Un cuaderno sin su mensaje (no deberia pasar): nada.
        let roto = Elemento {
            carpeta: None,
            ..cuaderno
        };
        assert_eq!(al_soltar(&roto, false, None, true), Accion::Nada);
    }

    #[test]
    fn la_duracion_sin_cifras_de_otros_idiomas() {
        assert_eq!(duracion(125_000), "2:05");
        assert_eq!(duracion(3_723_000), "1:02:03");
        assert_eq!(duracion(0), "");
        assert_eq!(duracion(-5), "");
    }

    #[test]
    fn una_linea_corta_y_sin_saltos() {
        assert_eq!(una_linea("  hola\nmundo  ", 80), "hola mundo");
        assert_eq!(una_linea("abcdef", 3), "abc");
        assert_eq!(una_linea("ab cd", 3), "ab");
        assert_eq!(una_linea("", 10), "");
    }
}
