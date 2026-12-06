//! **El panel lateral del chat** (25-nov-2026, como PinDesk Android 0.256,
//! `PanelLateralDelChat`): el boton de la cabecera del chat lo abre, con un
//! buscador y, por este orden, **Cuadernos**, **Clases grabadas** y
//! **Reuniones**. Pulsar uno lo abre.
//!
//! **Desde el 29-nov-2026 el panel no lleva los chats** (el dueno: «todo
//! menos la lista de chats»; [`en_el_panel`]) y si las acciones del chat, lo
//! que era el menu de los tres puntos ([`acciones_que_casan`]); se abre
//! dentro de la ventana del chat (`cajon_lateral`). Ese mismo dia se fue la
//! barra de soltar del borde de la pantalla, que salia al arrastrar algo del
//! chat para soltarlo en un chat o un cuaderno (el dueno: «arrastro para
//! mandarlo a otra aplicacion, no para ordenarlo dentro de PinDesk»).
//!
//! Aqui va lo que se decide sin ventana, para probarlo: **que ensena**
//! ([`secciones`], [`filtrar`], [`tipo_de_grabacion`], [`duracion`],
//! [`una_linea`]). Donde cae cada fila y que fila hay bajo el cursor son de
//! `lista_lateral::Disposicion`. Quien lee los chats y sus cuadernos y quien
//! pinta es la app (`ventana_chat::panel_del_chat`).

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

/// **Dentro de un chat concreto, solo lo suyo** (Android afb3ef4d,
/// 29-nov-2026, el usuario: «en el panel lateral no tiene que tener el
/// listado de chats, solo los cuadernos, clases, reuniones — dentro del
/// chat, no el universal»): de `carpetas`, solo los cuadernos, las clases y
/// las reuniones del chat `chat`, en las secciones que `ve` la edicion, sin
/// la de chats. Si no tiene ninguno, ninguna seccion: el panel dice con una
/// sola linea que ese chat aun no tiene nada. «Mensajes guardados» es la
/// universal: ahi va [`secciones`] con todo.
pub fn secciones_de_un_chat(
    carpetas: Vec<Elemento>,
    chat: &str,
    ve: impl Fn(Tipo) -> bool,
) -> Vec<Seccion> {
    let suyas: Vec<Elemento> = carpetas
        .into_iter()
        .filter(|e| e.tipo != Tipo::Chat && e.proyecto == chat)
        .collect();
    let s = secciones(Vec::new(), suyas, |t| t != Tipo::Chat && ve(t));
    if s.iter().all(|s| s.elementos.is_empty()) {
        Vec::new()
    } else {
        s
    }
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

/// **Si la seccion `t` sale en el panel lateral**: todas menos los chats
/// (ya estan en la lista de la izquierda).
pub fn en_el_panel(t: Tipo) -> bool {
    t != Tipo::Chat
}

/// **Las acciones del chat que casan con `consulta`** (sus rotulos,
/// `rotulos`), por su posicion: sin tildes ni mayusculas; sin nada escrito,
/// todas.
pub fn acciones_que_casan<S: AsRef<str>>(rotulos: &[S], consulta: &str) -> Vec<usize> {
    let aguja = consulta.trim();
    rotulos
        .iter()
        .enumerate()
        .filter(|(_, r)| aguja.is_empty() || hay_coincidencia(r.as_ref(), aguja))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dentro_de_un_chat_no_salen_chats_sino_sus_cuadernos_clases_y_reuniones() {
        let obra = secciones_de_un_chat(carpetas(), "obra", |_| true);
        assert_eq!(
            obra.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Cuaderno, Tipo::Clase, Tipo::Reunion]
        );
        assert!(
            obra.iter()
                .flat_map(|s| &s.elementos)
                .all(|e| e.proyecto == "obra" && e.tipo != Tipo::Chat)
        );
        let nombres = |s: &Seccion| {
            s.elementos
                .iter()
                .map(|e| e.nombre.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nombres(&obra[0]), vec!["Mediciones"]);
        assert!(obra[1].elementos.is_empty(), "la clase es de la tesis");
        assert_eq!(nombres(&obra[2]), vec!["Visita de obra"]);
        let tesis = secciones_de_un_chat(carpetas(), "tesis", |_| true);
        assert_eq!(nombres(&tesis[0]), vec!["Apuntes de estructuras"]);
        assert_eq!(nombres(&tesis[1]), vec!["Clase de cálculo"]);
    }

    #[test]
    fn un_chat_sin_cuadernos_clases_ni_reuniones_no_tiene_secciones() {
        assert!(secciones_de_un_chat(carpetas(), "vacio", |_| true).is_empty());
        // Y lo que la edicion esconde sigue fuera.
        let solo = secciones_de_un_chat(carpetas(), "obra", |t| {
            t == Tipo::Cuaderno || t == Tipo::Chat
        });
        assert_eq!(
            solo.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Cuaderno]
        );
    }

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
    fn el_panel_no_lleva_los_chats_pero_si_lo_demas() {
        assert!(!en_el_panel(Tipo::Chat));
        assert!(en_el_panel(Tipo::Cuaderno));
        assert!(en_el_panel(Tipo::Clase));
        assert!(en_el_panel(Tipo::Reunion));
        let s = todas(en_el_panel);
        assert_eq!(
            s.iter().map(|s| s.tipo).collect::<Vec<_>>(),
            vec![Tipo::Cuaderno, Tipo::Clase, Tipo::Reunion]
        );
        // Ni buscando sale un chat.
        assert!(
            filtrar(&s, "olmo")
                .iter()
                .all(|s| s.elementos.iter().all(|e| e.tipo != Tipo::Chat))
        );
    }

    #[test]
    fn las_acciones_se_buscan_por_su_rotulo_sin_tildes() {
        let rotulos = ["Fondo del chat", "Añadir arrastrando", "Conversación nueva"];
        assert_eq!(acciones_que_casan(&rotulos, ""), vec![0, 1, 2]);
        assert_eq!(acciones_que_casan(&rotulos, "  "), vec![0, 1, 2]);
        assert_eq!(acciones_que_casan(&rotulos, "conversacion"), vec![2]);
        assert_eq!(acciones_que_casan(&rotulos, "ANADIR"), vec![1]);
        assert!(acciones_que_casan(&rotulos, "zzz").is_empty());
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
