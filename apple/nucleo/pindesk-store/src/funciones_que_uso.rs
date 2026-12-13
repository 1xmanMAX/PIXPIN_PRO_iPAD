//! **Las funciones que uso** (Android `FuncionesElegidas`, 7-dic-2026, el
//! usuario: «un usuario puede no querer usar el chat; quiere la app como
//! recordatorio, para abrir todo tipo de formato y para Tareas. Que elija
//! que funciones habilita y que al entrar vaya directo a lo que eligio»).
//!
//! Es **una capa encima del catalogo** (`pindesk_cuenta::ve`, lo que el
//! servidor deja ver), y solo de la interfaz:
//! - Apagar una funcion la **oculta** (su entrada del menu del icono, del
//!   panel de la bandeja, del menu rapido y su mosaico de Funciones);
//!   **nunca borra nada** y se vuelve a encender cuando se quiera.
//! - **Lo de fondo no se entera**: los recordatorios, el horario, la
//!   sincronizacion y los atajos de teclado siguen mirando solo el catalogo.
//!   Un recordatorio puesto suena aunque Tareas este oculta.
//!
//! Se guarda **por equipo** (`[funciones_que_uso]` de `ajustes.toml`, que no
//! viaja con la sincronizacion). Se guardan las **apagadas**, no las
//! encendidas: una funcion nueva de una version futura sale encendida. Sin
//! nada guardado, todo encendido y se entra por los chats, como siempre.
//!
//! Aqui todo es puro (sin Windows), con las pruebas de
//! `FuncionesElegidasTest` de Android.

use serde::{Deserialize, Serialize};

/// Cada funcion que se puede apagar, en el orden de la pantalla. El id es el
/// que se guarda (el mismo que en Android).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Funcion {
    Chats,
    Tareas,
    Horario,
    Timeline,
    Lecciones,
    Archivos,
    Capturas,
    Lienzo,
    Grabar,
    Asistente,
    Sincronizar,
    Comunidad,
}

impl Funcion {
    pub const TODAS: [Funcion; 12] = [
        Funcion::Chats,
        Funcion::Tareas,
        Funcion::Horario,
        Funcion::Timeline,
        Funcion::Lecciones,
        Funcion::Archivos,
        Funcion::Capturas,
        Funcion::Lienzo,
        Funcion::Grabar,
        Funcion::Asistente,
        Funcion::Sincronizar,
        Funcion::Comunidad,
    ];

    /// El id que se guarda (estable).
    pub fn id(self) -> &'static str {
        match self {
            Funcion::Chats => "chats",
            Funcion::Tareas => "tareas",
            Funcion::Horario => "horario",
            Funcion::Timeline => "timeline",
            Funcion::Lecciones => "lecciones",
            Funcion::Archivos => "archivos",
            Funcion::Capturas => "capturas",
            Funcion::Lienzo => "lienzo",
            Funcion::Grabar => "grabar",
            Funcion::Asistente => "asistente",
            Funcion::Sincronizar => "sincronizar",
            Funcion::Comunidad => "comunidad",
        }
    }

    pub fn de_id(id: &str) -> Option<Funcion> {
        Funcion::TODAS.into_iter().find(|f| f.id() == id)
    }

    /// La clave de su nombre en el catalogo de idiomas.
    pub fn clave_titulo(self) -> String {
        format!("fqu-f-{}", self.id())
    }

    /// La clave de su linea de explicacion.
    pub fn clave_detalle(self) -> String {
        format!("fqu-f-{}-desc", self.id())
    }
}

/// **Con que pantalla se abre PinDesk.** `pide`: la funcion que tiene que
/// estar encendida (`None`: siempre se puede).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Inicio {
    /// La ventana de PinDesk con la lista de chats.
    Chats,
    /// La ventana de PinDesk con la rejilla de Funciones.
    Funciones,
    /// Lo guardado y compartido de todos los chats (en el PC, el buscador
    /// en su pestana «Archivos»).
    Archivos,
    Tareas,
    Horario,
    Timeline,
    Lecciones,
}

impl Inicio {
    pub const TODOS: [Inicio; 7] = [
        Inicio::Chats,
        Inicio::Funciones,
        Inicio::Archivos,
        Inicio::Tareas,
        Inicio::Horario,
        Inicio::Timeline,
        Inicio::Lecciones,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Inicio::Chats => "chats",
            Inicio::Funciones => "funciones",
            Inicio::Archivos => "archivos",
            Inicio::Tareas => "tareas",
            Inicio::Horario => "horario",
            Inicio::Timeline => "timeline",
            Inicio::Lecciones => "lecciones",
        }
    }

    pub fn de_id(id: &str) -> Option<Inicio> {
        Inicio::TODOS.into_iter().find(|i| i.id() == id)
    }

    /// La funcion que tiene que estar encendida para poder elegirla.
    pub fn pide(self) -> Option<Funcion> {
        match self {
            Inicio::Chats => Some(Funcion::Chats),
            Inicio::Funciones => None,
            Inicio::Archivos => Some(Funcion::Archivos),
            Inicio::Tareas => Some(Funcion::Tareas),
            Inicio::Horario => Some(Funcion::Horario),
            Inicio::Timeline => Some(Funcion::Timeline),
            Inicio::Lecciones => Some(Funcion::Lecciones),
        }
    }

    /// La clave de su nombre en el catalogo de idiomas.
    pub fn clave_titulo(self) -> String {
        format!("fqu-inicio-{}", self.id())
    }
}

/// **Lo elegido**: lo apagado y la pantalla al abrir. La de fabrica: nada
/// apagado, por los chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eleccion {
    /// Las apagadas, en el orden de [`Funcion::TODAS`] y sin repetir.
    apagadas: Vec<Funcion>,
    pub inicio: Inicio,
}

impl Default for Eleccion {
    fn default() -> Self {
        Eleccion {
            apagadas: Vec::new(),
            inicio: Inicio::Chats,
        }
    }
}

impl Eleccion {
    /// Con estas apagadas (se ordenan y se quitan las repetidas). Si fueran
    /// todas, la de fabrica: siempre queda al menos una.
    pub fn nueva(apagadas: impl IntoIterator<Item = Funcion>, inicio: Inicio) -> Eleccion {
        let mut a: Vec<Funcion> = apagadas.into_iter().collect();
        a.sort();
        a.dedup();
        if a.len() >= Funcion::TODAS.len() {
            return Eleccion::default();
        }
        Eleccion {
            apagadas: a,
            inicio,
        }
    }

    pub fn apagadas(&self) -> &[Funcion] {
        &self.apagadas
    }

    pub fn usa(&self, f: Funcion) -> bool {
        !self.apagadas.contains(&f)
    }

    pub fn activas(&self) -> Vec<Funcion> {
        Funcion::TODAS
            .into_iter()
            .filter(|f| self.usa(*f))
            .collect()
    }

    pub fn es_la_de_fabrica(&self) -> bool {
        self.apagadas.is_empty() && self.inicio == Inicio::Chats
    }

    /// Encender o apagar una. **Siempre queda al menos una encendida**:
    /// apagar la ultima no hace nada (devuelve la misma eleccion).
    pub fn con(&self, f: Funcion, encendida: bool) -> Eleccion {
        let mut nuevas = self.apagadas.clone();
        if encendida {
            nuevas.retain(|x| *x != f);
        } else if !nuevas.contains(&f) {
            nuevas.push(f);
        }
        if nuevas.len() >= Funcion::TODAS.len() {
            return self.clone();
        }
        Eleccion::nueva(nuevas, self.inicio)
    }

    /// Si se puede apagar `f` (no es la ultima encendida).
    pub fn se_puede_apagar(&self, f: Funcion) -> bool {
        !self.usa(f) || self.activas().len() > 1
    }

    /// Las pantallas al abrir que se pueden elegir ahora: las de lo
    /// encendido.
    pub fn inicios_posibles(&self) -> Vec<Inicio> {
        Inicio::TODOS
            .into_iter()
            .filter(|i| i.pide().is_none_or(|f| self.usa(f)))
            .collect()
    }

    /// **La pantalla con que se abre de verdad**: la elegida si su funcion
    /// sigue encendida; si se apago, los chats si estan, y si no, Funciones
    /// (que siempre esta).
    pub fn inicio_efectivo(&self) -> Inicio {
        if self.inicio.pide().is_none_or(|f| self.usa(f)) {
            self.inicio
        } else if self.usa(Funcion::Chats) {
            Inicio::Chats
        } else {
            Inicio::Funciones
        }
    }

    /// La misma, con otra pantalla al abrir.
    pub fn con_inicio(&self, inicio: Inicio) -> Eleccion {
        Eleccion {
            apagadas: self.apagadas.clone(),
            inicio,
        }
    }
}

/// **Los atajos de un toque.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Todo encendido, por los chats (la de fabrica).
    Todo,
    /// Tareas, Horario y Archivos; se abre en Tareas.
    Tareas,
    /// Archivos, Capturas y Lienzo; se abre en Archivos.
    Archivos,
    /// Tareas, Horario, Timeline, Lecciones, Archivos, Lienzo y Grabar; se
    /// abre en Horario.
    Estudio,
}

impl Preset {
    pub const TODOS: [Preset; 4] = [
        Preset::Todo,
        Preset::Tareas,
        Preset::Archivos,
        Preset::Estudio,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Preset::Todo => "todo",
            Preset::Tareas => "tareas",
            Preset::Archivos => "archivos",
            Preset::Estudio => "estudio",
        }
    }

    pub fn clave_titulo(self) -> String {
        format!("fqu-preset-{}", self.id())
    }

    /// Las encendidas (`None`: todas).
    fn encendidas(self) -> Option<&'static [Funcion]> {
        use Funcion as F;
        match self {
            Preset::Todo => None,
            Preset::Tareas => Some(&[F::Tareas, F::Horario, F::Archivos]),
            Preset::Archivos => Some(&[F::Archivos, F::Capturas, F::Lienzo]),
            Preset::Estudio => Some(&[
                F::Tareas,
                F::Horario,
                F::Timeline,
                F::Lecciones,
                F::Archivos,
                F::Lienzo,
                F::Grabar,
            ]),
        }
    }

    fn inicio(self) -> Inicio {
        match self {
            Preset::Todo => Inicio::Chats,
            Preset::Tareas => Inicio::Tareas,
            Preset::Archivos => Inicio::Archivos,
            Preset::Estudio => Inicio::Horario,
        }
    }

    pub fn eleccion(self) -> Eleccion {
        let apagadas = match self.encendidas() {
            None => Vec::new(),
            Some(e) => Funcion::TODAS
                .into_iter()
                .filter(|f| !e.contains(f))
                .collect(),
        };
        Eleccion::nueva(apagadas, self.inicio())
    }
}

/// El atajo que es justo lo elegido (para marcarlo), o `None` si se toco una
/// a una.
pub fn preset_de(e: &Eleccion) -> Option<Preset> {
    Preset::TODOS.into_iter().find(|p| p.eleccion() == *e)
}

/// **Que funcion de aqui oculta cada una del catalogo** (los ids de
/// `pindesk_cuenta::ids`); `None`: ninguna (no se apaga desde aqui: la
/// cuenta, los pines, los visores por dentro…). El timeline no tiene id
/// propio en el catalogo de Windows (cuelga de las lecciones): su entrada
/// la mira quien la pinta.
pub fn de_la_del_catalogo(id: &str) -> Option<Funcion> {
    Some(match id {
        "chats" => Funcion::Chats,
        "tareas" => Funcion::Tareas,
        "horario" => Funcion::Horario,
        "lecciones" => Funcion::Lecciones,
        "visores" => Funcion::Archivos,
        "capturas" => Funcion::Capturas,
        "lienzo" => Funcion::Lienzo,
        "grabar" => Funcion::Grabar,
        "asistente" | "asistente.documentos" | "agente.conectores" => Funcion::Asistente,
        "sincronizar" => Funcion::Sincronizar,
        "comunidad" => Funcion::Comunidad,
        _ => return None,
    })
}

/// **Que funcion de aqui oculta cada mosaico de Funciones** (por su nombre
/// estable, `pindesk_ui::funciones::Funcion::nombre`; Android
/// `FuncionesElegidas.delMosaico`). `None`: ninguna (el color del tema
/// siempre esta).
pub fn de_mosaico(nombre: &str) -> Option<Funcion> {
    Some(match nombre {
        "grabar" => Funcion::Grabar,
        "lienzo" | "cuaderno-lienzo" | "figuras" | "cuadernos" => Funcion::Lienzo,
        "tareas" => Funcion::Tareas,
        "timeline" => Funcion::Timeline,
        "horario" => Funcion::Horario,
        "galeria" => Funcion::Capturas,
        "abrir" => Funcion::Archivos,
        _ => return None,
    })
}

/// Si el mosaico `nombre` se ve con lo elegido.
pub fn mosaico_visible(nombre: &str, e: &Eleccion) -> bool {
    de_mosaico(nombre).is_none_or(|f| e.usa(f))
}

/// **`[funciones_que_uso]` de `ajustes.toml`**: tal cual se guarda. Lo que
/// no se conoce (de una version futura) se queda escrito y se ignora.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FuncionesQueUso {
    /// Los ids de las apagadas.
    pub apagadas: Vec<String>,
    /// El id de la pantalla al abrir.
    pub inicio: String,
    /// **Al abrir, el chat** (Android 0.285, `inicio_a_chats_0284`): ya se
    /// volvio una vez a los chats, o la pantalla se eligio despues a
    /// proposito en Ajustes. Ver [`FuncionesQueUso::volver_una_vez_a_los_chats`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inicio_a_chats_hecho: bool,
}

impl Default for FuncionesQueUso {
    fn default() -> Self {
        FuncionesQueUso {
            apagadas: Vec::new(),
            inicio: Inicio::Chats.id().to_string(),
            inicio_a_chats_hecho: false,
        }
    }
}

impl FuncionesQueUso {
    /// Lo guardado, leido: lo que no se conoce se ignora; si viniera todo
    /// apagado, la de fabrica.
    pub fn eleccion(&self) -> Eleccion {
        let a: Vec<Funcion> = self
            .apagadas
            .iter()
            .filter_map(|s| Funcion::de_id(s.trim()))
            .collect();
        Eleccion::nueva(
            a,
            Inicio::de_id(self.inicio.trim()).unwrap_or(Inicio::Chats),
        )
    }

    /// Lo elegido, para guardarlo.
    pub fn de(e: &Eleccion) -> FuncionesQueUso {
        FuncionesQueUso {
            apagadas: e.apagadas().iter().map(|f| f.id().to_string()).collect(),
            inicio: e.inicio.id().to_string(),
            inicio_a_chats_hecho: false,
        }
    }

    /// Lo elegido a proposito en Ajustes: se respeta, tambien la pantalla al
    /// abrir (ya no se vuelve a los chats por su cuenta).
    pub fn elegir(&mut self, e: &Eleccion) {
        *self = FuncionesQueUso {
            inicio_a_chats_hecho: true,
            ..FuncionesQueUso::de(e)
        };
    }

    /// **Al abrir, el chat** (Android 0.285, `FuncionesElegidas.asegurar`):
    /// quien dejo Tareas u otra pantalla como inicio al probar «Funciones que
    /// uso» se encontraba esa pantalla al abrir y no los chats. Una sola vez
    /// se vuelve a los chats (si estan encendidos); lo que se elija despues
    /// en Ajustes ([`FuncionesQueUso::elegir`]) se respeta. Devuelve si
    /// cambio algo, para guardarlo.
    pub fn volver_una_vez_a_los_chats(&mut self) -> bool {
        if self.inicio_a_chats_hecho {
            return false;
        }
        let e = self.eleccion();
        if !e.usa(Funcion::Chats) || e.inicio == Inicio::Chats {
            return false;
        }
        self.inicio = Inicio::Chats.id().to_string();
        self.inicio_a_chats_hecho = true;
        true
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `FuncionesElegidasTest` de Android.
    use super::*;

    #[test]
    fn de_fabrica_todo_encendido_y_por_los_chats() {
        let e = Eleccion::default();
        assert!(e.es_la_de_fabrica());
        assert_eq!(e.activas().len(), Funcion::TODAS.len());
        assert_eq!(e.inicio_efectivo(), Inicio::Chats);
        assert_eq!(preset_de(&e), Some(Preset::Todo));
        assert_eq!(FuncionesQueUso::default().eleccion(), e);
    }

    #[test]
    fn nunca_se_apaga_todo() {
        let mut e = Eleccion::default();
        for f in Funcion::TODAS {
            e = e.con(f, false);
        }
        // La ultima sigue encendida.
        assert_eq!(e.activas(), vec![Funcion::Comunidad]);
        assert!(!e.se_puede_apagar(Funcion::Comunidad));
        assert!(e.se_puede_apagar(Funcion::Chats));
        // Lo guardado con todo apagado (a mano) se lee de fabrica.
        let todo = FuncionesQueUso {
            apagadas: Funcion::TODAS.iter().map(|f| f.id().into()).collect(),
            inicio: "tareas".into(),
            ..Default::default()
        };
        assert_eq!(todo.eleccion(), Eleccion::default());
    }

    #[test]
    fn los_atajos_de_un_toque() {
        let t = Preset::Tareas.eleccion();
        assert_eq!(
            t.activas(),
            vec![Funcion::Tareas, Funcion::Horario, Funcion::Archivos]
        );
        assert_eq!(t.inicio_efectivo(), Inicio::Tareas);
        assert!(!t.usa(Funcion::Chats));
        assert_eq!(preset_de(&t), Some(Preset::Tareas));
        assert_eq!(Preset::Archivos.eleccion().inicio, Inicio::Archivos);
        assert_eq!(Preset::Estudio.eleccion().activas().len(), 7);
        assert_eq!(Preset::Estudio.eleccion().inicio, Inicio::Horario);
        // Tocada una a una ya no es un atajo.
        assert_eq!(preset_de(&t.con(Funcion::Lienzo, true)), None);
        // «Todo» lo devuelve.
        assert!(Preset::Todo.eleccion().es_la_de_fabrica());
    }

    #[test]
    fn la_pantalla_al_abrir_sigue_a_lo_encendido() {
        let e = Eleccion::default().con_inicio(Inicio::Timeline);
        assert_eq!(e.inicio_efectivo(), Inicio::Timeline);
        // Apagado el timeline: los chats.
        let sin = e.con(Funcion::Timeline, false);
        assert_eq!(sin.inicio_efectivo(), Inicio::Chats);
        assert!(!sin.inicios_posibles().contains(&Inicio::Timeline));
        // Sin chats tampoco: Funciones, que siempre esta.
        let sin_chats = sin.con(Funcion::Chats, false);
        assert_eq!(sin_chats.inicio_efectivo(), Inicio::Funciones);
        assert!(sin_chats.inicios_posibles().contains(&Inicio::Funciones));
    }

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let e = Preset::Estudio.eleccion();
        let g = FuncionesQueUso::de(&e);
        assert_eq!(g.inicio, "horario");
        assert_eq!(g.eleccion(), e);
        // Lo desconocido se ignora; un inicio desconocido es «chats».
        let raro = FuncionesQueUso {
            apagadas: vec!["chats".into(), "de-otra-version".into(), " tareas ".into()],
            inicio: "universo".into(),
            ..Default::default()
        };
        let r = raro.eleccion();
        assert_eq!(r.apagadas(), &[Funcion::Chats, Funcion::Tareas]);
        assert_eq!(r.inicio, Inicio::Chats);
        // Y por el TOML.
        let texto = toml::to_string(&g).unwrap();
        let leido: FuncionesQueUso = toml::from_str(&texto).unwrap();
        assert_eq!(leido, g);
    }

    #[test]
    fn que_oculta_cada_una_del_catalogo() {
        assert_eq!(de_la_del_catalogo("visores"), Some(Funcion::Archivos));
        assert_eq!(
            de_la_del_catalogo("agente.conectores"),
            Some(Funcion::Asistente)
        );
        assert_eq!(de_la_del_catalogo("chats"), Some(Funcion::Chats));
        // Lo que no se apaga desde aqui.
        assert_eq!(de_la_del_catalogo("pines"), None);
        assert_eq!(de_la_del_catalogo("cuenta"), None);
        for f in Funcion::TODAS {
            assert_eq!(Funcion::de_id(f.id()), Some(f));
        }
        for i in Inicio::TODOS {
            assert_eq!(Inicio::de_id(i.id()), Some(i));
        }
    }

    // Las de `AlAbrirElChatTest` de Android.

    #[test]
    fn tareas_elegido_al_probar_vuelve_una_vez_a_los_chats() {
        let mut g = FuncionesQueUso::de(&Eleccion::default().con_inicio(Inicio::Tareas));
        assert!(g.volver_una_vez_a_los_chats());
        assert_eq!(g.eleccion().inicio, Inicio::Chats);
        // Una sola vez: lo que se elija despues se respeta.
        g.elegir(&g.eleccion().con_inicio(Inicio::Horario));
        assert!(!g.volver_una_vez_a_los_chats());
        assert_eq!(g.eleccion().inicio, Inicio::Horario);
        // Y sobrevive al TOML.
        let leido: FuncionesQueUso = toml::from_str(&toml::to_string(&g).unwrap()).unwrap();
        assert_eq!(leido, g);
    }

    #[test]
    fn por_los_chats_o_sin_chats_no_se_toca_nada() {
        let mut g = FuncionesQueUso::default();
        assert!(!g.volver_una_vez_a_los_chats());
        assert_eq!(
            g,
            FuncionesQueUso::default(),
            "ni se apunta: nada que guardar"
        );
        // Sin chats encendidos, el inicio elegido (Tareas) se queda.
        let mut t = FuncionesQueUso::de(&Preset::Tareas.eleccion());
        assert!(!t.volver_una_vez_a_los_chats());
        assert_eq!(t.eleccion().inicio_efectivo(), Inicio::Tareas);
        // Un fichero de antes, sin la marca, se lee sin ella.
        let viejo: FuncionesQueUso = toml::from_str("inicio = \"tareas\"\n").unwrap();
        assert!(!viejo.inicio_a_chats_hecho);
        // Elegido en Ajustes: aunque sea Tareas con los chats encendidos.
        let mut a = FuncionesQueUso::default();
        a.elegir(&Eleccion::default().con_inicio(Inicio::Tareas));
        assert!(!a.volver_una_vez_a_los_chats());
        assert_eq!(a.eleccion().inicio, Inicio::Tareas);
    }
}
