//! **La barra inferior de la lista de chats** (Android 0.284, `BarraInferior`,
//! 11-dic-2026, el usuario: «parecerse mas a Telegram reciente»): una
//! pastilla abajo de la columna de la lista con **Chats**, **dos huecos** que
//! elige el usuario, **Sincronizar** y **Ajustes** (la cuenta, desde
//! Android 0.286, va arriba de los ajustes y no en la barra).
//!
//! Aqui lo puro (sin Windows, con las pruebas de `BarraInferiorTest` de
//! Android): lo que puede ir en un hueco ([`Acceso`]), los dos huecos
//! ([`Huecos`]) y como se guardan. Donde cae cada celda es de
//! `pindesk_ui::barra_inferior`; lo pinta `ventana_chat/barra_inferior.rs`.
//!
//! - Los huecos se eligen entre **los mosaicos de Funciones** que tambien
//!   tiene Android (las mismas funciones y lo mismo que hacen) mas **el
//!   asistente**, **el navegador** y **Canciones**. De fabrica, Asistente y
//!   Tareas. Un hueco puede quedar vacio.
//! - Un hueco cuya funcion esta oculta (por el catalogo o por «Funciones que
//!   uso») no sale: no se borra, vuelve cuando la funcion vuelve.
//! - Se guarda **por equipo** en `estado.toml` (`barra_hueco1` y
//!   `barra_hueco2`), como en Android por aparato: `None` es «de fabrica» y
//!   `""` es vacio a proposito.

use crate::funciones_que_uso::{Funcion, de_mosaico};

/// **Lo que puede ir en un hueco**, en el orden en que se ofrece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Acceso {
    /// El chat «Asistente».
    Asistente,
    Tareas,
    Timeline,
    Horario,
    Grabar,
    Lienzo,
    Capturas,
    Figuras,
    Cuadernos,
    /// El navegador de PinDesk (el del agente); va con el asistente en el
    /// catalogo.
    Navegador,
    /// **Canciones** (Android `e809a2d6`): la musica de los chats con su
    /// portada y un «Cantar» por cancion que entra al karaoke en un toque.
    Canciones,
}

impl Acceso {
    /// Todos, en su orden.
    pub const TODOS: [Acceso; 11] = [
        Acceso::Asistente,
        Acceso::Tareas,
        Acceso::Timeline,
        Acceso::Horario,
        Acceso::Grabar,
        Acceso::Lienzo,
        Acceso::Capturas,
        Acceso::Figuras,
        Acceso::Cuadernos,
        Acceso::Navegador,
        Acceso::Canciones,
    ];

    /// El id que se guarda: el mismo que en Android.
    pub fn id(self) -> &'static str {
        match self {
            Acceso::Asistente => "asistente",
            Acceso::Tareas => "tareas",
            Acceso::Timeline => "timeline",
            Acceso::Horario => "horario",
            Acceso::Grabar => "grabar",
            Acceso::Lienzo => "lienzo",
            Acceso::Capturas => "galeria",
            Acceso::Figuras => "figuras",
            Acceso::Cuadernos => "cuadernos",
            Acceso::Navegador => "navegador",
            Acceso::Canciones => "canciones",
        }
    }

    pub fn de_id(id: &str) -> Option<Acceso> {
        Acceso::TODOS.into_iter().find(|a| a.id() == id)
    }

    /// **El mosaico de Funciones** que hace lo mismo (su nombre estable,
    /// `pindesk_ui::funciones::Funcion::nombre`); `None` si no es un
    /// mosaico (el asistente, el navegador, Canciones).
    pub fn mosaico(self) -> Option<&'static str> {
        match self {
            Acceso::Asistente | Acceso::Navegador | Acceso::Canciones => None,
            // Los ids de Android son los nombres de los mosaicos.
            otro => Some(otro.id()),
        }
    }

    /// La funcion del catalogo de la que depende (`pindesk_cuenta::ids`).
    /// El timeline no tiene id propio en el de Windows: cuelga de las
    /// lecciones.
    pub fn del_catalogo(self) -> &'static str {
        match self {
            Acceso::Asistente | Acceso::Navegador => "asistente",
            Acceso::Tareas => "tareas",
            Acceso::Timeline => "lecciones",
            Acceso::Horario => "horario",
            Acceso::Grabar => "grabar",
            Acceso::Lienzo | Acceso::Figuras | Acceso::Cuadernos => "lienzo",
            Acceso::Capturas => "capturas",
            Acceso::Canciones => "musica",
        }
    }

    /// La de «Funciones que uso» que lo oculta (`None`: ninguna; la musica
    /// no se apaga desde ahi).
    pub fn del_usuario(self) -> Option<Funcion> {
        match self {
            Acceso::Asistente | Acceso::Navegador => Some(Funcion::Asistente),
            Acceso::Canciones => None,
            otro => otro.mosaico().and_then(de_mosaico),
        }
    }

    /// La etiqueta corta de la barra (cabe en una celda de 50 px en los
    /// catorce idiomas; las de Android).
    pub fn clave_corta(self) -> &'static str {
        match self {
            Acceso::Asistente => "barra-f-asistente",
            Acceso::Tareas => "barra-f-tareas",
            Acceso::Timeline => "barra-f-timeline",
            Acceso::Horario => "barra-f-horario",
            Acceso::Grabar => "barra-f-grabar",
            Acceso::Lienzo => "barra-f-lienzo",
            Acceso::Capturas => "barra-f-capturas",
            Acceso::Figuras => "barra-f-figuras",
            Acceso::Cuadernos => "barra-f-cuadernos",
            Acceso::Navegador => "barra-f-navegador",
            Acceso::Canciones => "barra-f-canciones",
        }
    }

    /// El nombre entero, el del menu de elegir: el del mosaico de Funciones
    /// o, sin mosaico, el suyo.
    pub fn clave_nombre(self) -> String {
        match self {
            Acceso::Asistente => "barra-f-asistente".into(),
            Acceso::Navegador => "barra-navegador".into(),
            Acceso::Canciones => "barra-canciones".into(),
            otro => format!("funciones-{}", otro.mosaico().unwrap_or_default()),
        }
    }
}

/// **Los dos huecos**; `None`, vacio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Huecos {
    pub primero: Option<Acceso>,
    pub segundo: Option<Acceso>,
}

impl Default for Huecos {
    /// De fabrica, Asistente y Tareas.
    fn default() -> Self {
        Huecos {
            primero: Some(Acceso::Asistente),
            segundo: Some(Acceso::Tareas),
        }
    }
}

impl Huecos {
    /// Lo del hueco `cual` (0 o 1).
    pub fn de(&self, cual: usize) -> Option<Acceso> {
        if cual == 0 {
            self.primero
        } else {
            self.segundo
        }
    }

    /// **Pone `a` en el hueco `cual`**. Si ya estaba en el otro, se cambian
    /// de sitio (nunca dos veces lo mismo).
    pub fn con(&self, cual: usize, a: Option<Acceso>) -> Huecos {
        let cual = cual.min(1);
        let otro = self.de(1 - cual);
        let otro_nuevo = if a.is_some() && otro == a {
            self.de(cual)
        } else {
            otro
        };
        if cual == 0 {
            Huecos {
                primero: a,
                segundo: otro_nuevo,
            }
        } else {
            Huecos {
                primero: otro_nuevo,
                segundo: a,
            }
        }
    }

    pub fn es_la_de_fabrica(&self) -> bool {
        *self == Huecos::default()
    }

    /// **Los que se ven**, con su numero de hueco: uno vacio o con su
    /// funcion oculta (`se_ve` dice que no) no ocupa sitio.
    pub fn puestos(&self, se_ve: impl Fn(Acceso) -> bool) -> Vec<(usize, Acceso)> {
        (0..2)
            .filter_map(|i| self.de(i).filter(|a| se_ve(*a)).map(|a| (i, a)))
            .collect()
    }

    /// **Si `a` esta a la vista en la barra**: en uno de los huecos y con su
    /// funcion visible (`se_ve`, como en [`Huecos::puestos`]).
    pub fn lleva(&self, a: Acceso, se_ve: impl Fn(Acceso) -> bool) -> bool {
        self.puestos(se_ve).iter().any(|(_, x)| *x == a)
    }

    /// **Lo guardado, leido**: sin nada guardado, el de fabrica; `""` es
    /// vacio a proposito; uno desconocido (de otra version), el de fabrica.
    pub fn de_texto(primero: Option<&str>, segundo: Option<&str>) -> Huecos {
        let f = Huecos::default();
        let uno = |t: Option<&str>, de_fabrica: Option<Acceso>| match t {
            None => de_fabrica,
            Some(t) if t.trim().is_empty() => None,
            Some(t) => Acceso::de_id(t.trim()).or(de_fabrica),
        };
        Huecos {
            primero: uno(primero, f.primero),
            segundo: uno(segundo, f.segundo),
        }
    }

    /// Lo que se guarda: el id de cada uno, `""` si esta vacio.
    pub fn a_texto(&self) -> (String, String) {
        let t = |a: Option<Acceso>| a.map(|a| a.id().to_string()).unwrap_or_default();
        (t(self.primero), t(self.segundo))
    }
}

/// **Si el chat «Asistente» sale en la lista de chats** (12-dic-2026, el
/// dueño): con el asistente en un hueco de la barra (`en_la_barra`, ver
/// [`Huecos::lleva`]) ya esta a un clic abajo, y en la lista era el mismo
/// sitio dos veces; sin el en la barra, sale como siempre. **Buscando si
/// sale**: el buscador es para llegar a cualquier chat por su nombre o lo
/// ultimo que dijo, y que «asis» no encontrara el del asistente pareceria
/// que se ha borrado.
///
/// Android (0.284) no lo hace: alli sigue fijo en la lista con la barra.
pub fn chat_del_asistente_en_la_lista(en_la_barra: bool, buscando: bool) -> bool {
    buscando || !en_la_barra
}

#[cfg(test)]
mod pruebas {
    //! Las de `BarraInferiorTest` de Android.
    use super::*;

    #[test]
    fn el_chat_del_asistente_sale_en_la_lista_solo_sin_el_en_la_barra() {
        let todo = |_: Acceso| true;
        let f = Huecos::default();
        assert!(
            f.lleva(Acceso::Asistente, todo),
            "de fabrica va en la barra"
        );
        assert!(!chat_del_asistente_en_la_lista(true, false));
        assert!(chat_del_asistente_en_la_lista(true, true), "buscando, si");
        // Quitado del hueco (o cambiado por otra cosa): vuelve a la lista.
        let sin = f.con(0, Some(Acceso::Timeline));
        assert!(!sin.lleva(Acceso::Asistente, todo));
        assert!(chat_del_asistente_en_la_lista(false, false));
        // En el segundo hueco tambien cuenta.
        assert!(
            f.con(1, Some(Acceso::Asistente))
                .lleva(Acceso::Asistente, todo)
        );
        // Con su funcion oculta no se ve en la barra: el chat sale en la lista.
        assert!(!f.lleva(Acceso::Asistente, |a| a != Acceso::Asistente));
    }

    #[test]
    fn de_fabrica_asistente_y_tareas() {
        let h = Huecos::default();
        assert_eq!(h.primero, Some(Acceso::Asistente));
        assert_eq!(h.segundo, Some(Acceso::Tareas));
        assert!(h.es_la_de_fabrica());
    }

    #[test]
    fn elegir_lo_que_esta_en_el_otro_hueco_los_cambia_de_sitio() {
        let f = Huecos::default();
        assert_eq!(
            f.con(0, Some(Acceso::Tareas)),
            Huecos {
                primero: Some(Acceso::Tareas),
                segundo: Some(Acceso::Asistente)
            }
        );
        assert_eq!(
            f.con(1, Some(Acceso::Timeline)),
            Huecos {
                primero: Some(Acceso::Asistente),
                segundo: Some(Acceso::Timeline)
            }
        );
        assert_eq!(
            f.con(0, None),
            Huecos {
                primero: None,
                segundo: Some(Acceso::Tareas)
            }
        );
        assert_eq!(
            f.con(0, None).con(1, None),
            Huecos {
                primero: None,
                segundo: None
            }
        );
    }

    #[test]
    fn lo_guardado_ida_y_vuelta_con_huecos_vacios_y_desconocidos() {
        for h in [
            Huecos::default(),
            Huecos {
                primero: None,
                segundo: None,
            },
            Huecos {
                primero: Some(Acceso::Navegador),
                segundo: None,
            },
            Huecos {
                primero: Some(Acceso::Capturas),
                segundo: Some(Acceso::Canciones),
            },
        ] {
            let (a, b) = h.a_texto();
            assert_eq!(Huecos::de_texto(Some(&a), Some(&b)), h);
        }
        assert_eq!(
            Huecos::de_texto(None, None),
            Huecos::default(),
            "sin nada guardado, la de fabrica"
        );
        assert_eq!(
            Huecos::de_texto(Some("teletransporte"), Some("")),
            Huecos {
                primero: Some(Acceso::Asistente),
                segundo: None
            },
            "uno de otra version vuelve al de fabrica"
        );
    }

    #[test]
    fn los_ids_son_unicos_y_los_de_android() {
        let ids: std::collections::BTreeSet<_> = Acceso::TODOS.iter().map(|a| a.id()).collect();
        assert_eq!(ids.len(), Acceso::TODOS.len());
        for a in Acceso::TODOS {
            assert_eq!(Acceso::de_id(a.id()), Some(a));
        }
        // Los de `BarraInferior.Acceso` de Android (menos «abrir» y
        // «comunidad», que el PC no tiene).
        for id in [
            "asistente",
            "tareas",
            "timeline",
            "horario",
            "grabar",
            "lienzo",
            "galeria",
            "figuras",
            "cuadernos",
            "navegador",
            "canciones",
        ] {
            assert!(Acceso::de_id(id).is_some(), "{id}");
        }
    }

    #[test]
    fn la_musica_no_se_apaga_desde_funciones_que_uso() {
        assert_eq!(Acceso::Canciones.del_catalogo(), "musica");
        assert_eq!(Acceso::Canciones.del_usuario(), None);
        assert_eq!(Acceso::Navegador.del_usuario(), Some(Funcion::Asistente));
        assert_eq!(Acceso::Capturas.del_usuario(), Some(Funcion::Capturas));
        assert_eq!(Acceso::Figuras.del_usuario(), Some(Funcion::Lienzo));
    }

    #[test]
    fn un_hueco_oculto_no_ocupa_sitio_ni_se_borra() {
        let h = Huecos::default();
        let sin_asistente = |a: Acceso| a.del_usuario() != Some(Funcion::Asistente);
        assert_eq!(h.puestos(sin_asistente), vec![(1, Acceso::Tareas)]);
        assert_eq!(h, Huecos::default(), "lo elegido sigue ahi");
        assert_eq!(
            h.puestos(|_| true),
            vec![(0, Acceso::Asistente), (1, Acceso::Tareas)]
        );
        let vacio = h.con(1, None);
        assert_eq!(vacio.puestos(|_| true), vec![(0, Acceso::Asistente)]);
    }
}
