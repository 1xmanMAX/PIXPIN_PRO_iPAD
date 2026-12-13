//! Los ajustes de la aplicacion, en TOML.
//!
//! Dos reglas gobiernan el formato, y las dos existen para que el fichero se
//! pueda editar a mano sin miedo:
//!
//! - **Todo campo que falte se rellena con su valor por defecto.** Un usuario
//!   que solo quiere cambiar un atajo escribe dos lineas, no el fichero entero.
//! - **Las claves desconocidas se ignoran.** Un fichero escrito por una version
//!   mas nueva no impide arrancar a una mas vieja.

use std::fs;
use std::path::PathBuf;

use pindesk_sistema::Atajo;
use serde::{Deserialize, Serialize};

use crate::rutas::Ubicacion;

#[derive(Debug, thiserror::Error)]
pub enum ErrorAjustes {
    #[error("no se pudo leer {ruta}: {fuente}")]
    Lectura {
        ruta: PathBuf,
        #[source]
        fuente: std::io::Error,
    },
    #[error("no se pudo escribir {ruta}: {fuente}")]
    Escritura {
        ruta: PathBuf,
        #[source]
        fuente: std::io::Error,
    },
    #[error("el fichero de ajustes tiene un error: {0}")]
    Formato(#[from] toml::de::Error),
    #[error("no se pudieron serializar los ajustes: {0}")]
    Serializacion(#[from] toml::ser::Error),
    /// La del guardado que conserva comentarios, que usa otro escritor.
    #[error("no se pudieron serializar los ajustes: {0}")]
    SerializacionConservando(#[from] toml_edit::ser::Error),
}

/// El idioma elegido en los ajustes. En el TOML se escribe con la etiqueta
/// corta de siempre (`es`, `en`) y, para los demas, con la parte de idioma
/// de su etiqueta (`fr`, `ja`…) salvo chino y portugues, que llevan la
/// region (`zh-CN`, `pt-BR`) porque el dia que haya chino tradicional o
/// portugues de Portugal seran otra opcion. Los alias aceptan la etiqueta
/// entera (`es-ES`, `fr-FR`) y la corta, para que un fichero escrito a mano
/// no falle por eso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PreferenciaIdioma {
    /// Se toma del idioma de Windows.
    #[default]
    Sistema,
    #[serde(rename = "es", alias = "es-ES")]
    Espanol,
    #[serde(rename = "en", alias = "en-US")]
    Ingles,
    #[serde(rename = "zh-CN", alias = "zh", alias = "zh-Hans")]
    ChinoSimplificado,
    #[serde(rename = "hi", alias = "hi-IN")]
    Hindi,
    #[serde(rename = "ar", alias = "ar-SA")]
    Arabe,
    #[serde(rename = "pt-BR", alias = "pt")]
    Portugues,
    #[serde(rename = "fr", alias = "fr-FR")]
    Frances,
    #[serde(rename = "de", alias = "de-DE")]
    Aleman,
    #[serde(rename = "ja", alias = "ja-JP")]
    Japones,
    #[serde(rename = "ru", alias = "ru-RU")]
    Ruso,
    #[serde(rename = "ko", alias = "ko-KR")]
    Coreano,
    #[serde(rename = "it", alias = "it-IT")]
    Italiano,
    #[serde(rename = "id", alias = "id-ID")]
    Indonesio,
    #[serde(rename = "tr", alias = "tr-TR")]
    Turco,
}

impl PreferenciaIdioma {
    /// El idioma forzado, o `None` si se sigue al sistema.
    pub fn idioma(self) -> Option<crate::Idioma> {
        use crate::Idioma as I;
        Some(match self {
            PreferenciaIdioma::Sistema => return None,
            PreferenciaIdioma::Espanol => I::Espanol,
            PreferenciaIdioma::Ingles => I::Ingles,
            PreferenciaIdioma::ChinoSimplificado => I::ChinoSimplificado,
            PreferenciaIdioma::Hindi => I::Hindi,
            PreferenciaIdioma::Arabe => I::Arabe,
            PreferenciaIdioma::Portugues => I::Portugues,
            PreferenciaIdioma::Frances => I::Frances,
            PreferenciaIdioma::Aleman => I::Aleman,
            PreferenciaIdioma::Japones => I::Japones,
            PreferenciaIdioma::Ruso => I::Ruso,
            PreferenciaIdioma::Coreano => I::Coreano,
            PreferenciaIdioma::Italiano => I::Italiano,
            PreferenciaIdioma::Indonesio => I::Indonesio,
            PreferenciaIdioma::Turco => I::Turco,
        })
    }

    /// La preferencia que fuerza `idioma`.
    pub fn de(idioma: crate::Idioma) -> Self {
        use crate::Idioma as I;
        match idioma {
            I::Espanol => PreferenciaIdioma::Espanol,
            I::Ingles => PreferenciaIdioma::Ingles,
            I::ChinoSimplificado => PreferenciaIdioma::ChinoSimplificado,
            I::Hindi => PreferenciaIdioma::Hindi,
            I::Arabe => PreferenciaIdioma::Arabe,
            I::Portugues => PreferenciaIdioma::Portugues,
            I::Frances => PreferenciaIdioma::Frances,
            I::Aleman => PreferenciaIdioma::Aleman,
            I::Japones => PreferenciaIdioma::Japones,
            I::Ruso => PreferenciaIdioma::Ruso,
            I::Coreano => PreferenciaIdioma::Coreano,
            I::Italiano => PreferenciaIdioma::Italiano,
            I::Indonesio => PreferenciaIdioma::Indonesio,
            I::Turco => PreferenciaIdioma::Turco,
        }
    }

    /// Las opciones del selector de los ajustes, en su orden: primero «el
    /// de Windows» y despues cada idioma en el orden de [`crate::Idioma::TODOS`].
    pub fn opciones() -> impl Iterator<Item = PreferenciaIdioma> {
        std::iter::once(PreferenciaIdioma::Sistema)
            .chain(crate::Idioma::TODOS.into_iter().map(PreferenciaIdioma::de))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PreferenciaNivel {
    /// La aplicacion mide el equipo al arrancar y decide.
    #[default]
    Auto,
    Completo,
    Ligero,
}

/// «Ahorro de energia» (`[rendimiento] ahorro`, P10): que adornos de la
/// interfaz se quitan para gastar menos (`pindesk_ui::ahorro`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PreferenciaAhorro {
    /// Con el ahorro de bateria de Windows, todo; en nivel Ligero, solo lo
    /// que adorna.
    #[default]
    Auto,
    /// Siempre, aunque este enchufado.
    Siempre,
    /// Nunca, aunque Windows este ahorrando.
    Nunca,
}

/// **Lo elegido para una optimizacion** (Ajustes → General → Rendimiento,
/// Android v0.200): automatica (de fabrica: lo decide el equipo), activada o
/// desactivada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Eleccion {
    #[default]
    Auto,
    Si,
    No,
}

/// `[rendimiento.optimizaciones]`: una por cada optimizacion con nombre
/// (`pindesk_ui::rendimiento::OPTIMIZACIONES`, por su id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Optimizaciones {
    pub animaciones: Eleccion,
    pub efectos: Eleccion,
    pub fondo: Eleccion,
    pub precarga: Eleccion,
    pub rueda: Eleccion,
    pub detalle: Eleccion,
    /// «PDF: dibujo ligero» (Android `rendimiento_pdf_ligero`).
    pub pdf_ligero: Eleccion,
    pub imagenes: Eleccion,
}

impl Optimizaciones {
    /// La de `id` (el de `pindesk_ui::rendimiento`).
    pub fn de(&self, id: &str) -> Eleccion {
        match id {
            "animaciones" => self.animaciones,
            "efectos" => self.efectos,
            "fondo" => self.fondo,
            "precarga" => self.precarga,
            "rueda" => self.rueda,
            "detalle" => self.detalle,
            "pdf-ligero" => self.pdf_ligero,
            "imagenes" => self.imagenes,
            _ => Eleccion::Auto,
        }
    }

    /// Pone la de `id`; un id que no es, nada.
    pub fn poner(&mut self, id: &str, e: Eleccion) {
        let campo = match id {
            "animaciones" => &mut self.animaciones,
            "efectos" => &mut self.efectos,
            "fondo" => &mut self.fondo,
            "precarga" => &mut self.precarga,
            "rueda" => &mut self.rueda,
            "detalle" => &mut self.detalle,
            "pdf-ligero" => &mut self.pdf_ligero,
            "imagenes" => &mut self.imagenes,
            _ => return,
        };
        *campo = e;
    }
}

/// Seccion `[rendimiento]` del fichero de ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rendimiento {
    /// `auto` deja decidir a los hechos; `completo` y `ligero` fuerzan el
    /// nivel. Forzar `ligero` en una maquina potente es legitimo y util:
    /// es como se prueba la ruta ligera sin tener hardware flojo delante.
    pub nivel: PreferenciaNivel,
    /// Registrar cada 60 fotogramas del editor cuanto se tarda en vaciar la
    /// cola, pintar, presentar y esperar (D129). Es para diagnosticar en el
    /// equipo del usuario sin entrada sintetizada; apagado no registra nada.
    pub medir_fotogramas: bool,
    /// Empezar el fotograma JUSTO ANTES del plazo de DWM en vez de nada mas
    /// poder (B1 de la investigacion del 2026-09-19). Los puntos del lapiz
    /// entran mas frescos y la punta va menos retrasada, a cambio de que un
    /// calculo fallado pierda un refresco.
    ///
    /// Apagado de fabrica: es un cambio de ritmo del bucle y una regresion
    /// se apaga con esta linea, sin volver a compilar.
    pub ritmo: bool,
    /// Desplazar y acercar moviendo el visual de la escena en el compositor
    /// en vez de repintarla (A3). Encendido de fabrica: es la diferencia
    /// entre panear a 15-83 ms por fotograma y no pintar nada hasta parar.
    /// A `false` vuelve el repintado por fotograma de siempre.
    pub paneo_por_composicion: bool,
    /// «Ahorro de energia»: `auto` (de fabrica), `siempre` o `nunca`. Vale
    /// al momento, sin reiniciar.
    pub ahorro: PreferenciaAhorro,
    /// Repintar en el chat solo el trozo que cambio (la rayita, el medidor
    /// de la voz, la fila bajo el raton) y presentar solo ese trozo (P8).
    /// Encendido de fabrica; a `false` vuelve a pintarse entero, al momento.
    pub repintado_parcial: bool,
    /// Las optimizaciones con nombre, cada una automatica, activada o
    /// desactivada (Android v0.200). Valen al momento.
    pub optimizaciones: Optimizaciones,
    /// «Avisar si va lento»: si el chat o un visor va a saltos un rato, se
    /// ofrece aligerarlo (nunca a mitad de un gesto). Encendido de fabrica.
    pub avisar_si_va_lento: bool,
    /// «Inercia al mover los planos»: al soltar el plano arrastrado con
    /// prisa, sigue un poco y se frena solo (Android v0.205). Encendido de
    /// fabrica; vale al momento.
    pub inercia_planos: bool,
}

impl Default for Rendimiento {
    fn default() -> Self {
        Self {
            nivel: PreferenciaNivel::default(),
            medir_fotogramas: false,
            ritmo: false,
            paneo_por_composicion: true,
            ahorro: PreferenciaAhorro::default(),
            repintado_parcial: true,
            optimizaciones: Optimizaciones::default(),
            avisar_si_va_lento: true,
            inercia_planos: true,
        }
    }
}

/// Como se suaviza el trazo a mano (`[tinta] suavizado`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Suavizado {
    /// Lo de siempre: solo el `streamline` de perfect-freehand, que es lo
    /// que hace Excalidraw. Los ficheros salen identicos a los de antes.
    #[default]
    Excalidraw,
    /// Ademas, el filtro de 1 euro delante (`pindesk-tinta`). Quita el
    /// temblor de la mano parada sin retrasar la punta cuando se va deprisa,
    /// que es donde `streamline` se siente como una goma. Cambia un poco la
    /// forma del trazo: por eso no es el de por defecto.
    Natural,
}

/// Seccion `[tinta]` del fichero de ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tinta {
    pub suavizado: Suavizado,
    /// `mincutoff` del filtro de 1 euro, en hercios: el corte con el lapiz
    /// quieto. Bajarlo quita mas temblor y retrasa mas al arrancar.
    /// `None` = el valor conservador del propio motor.
    pub corte_minimo: Option<f32>,
    /// `beta`: cuanto sube el corte con la velocidad. Subirlo pega mas la
    /// punta al cursor a costa de dejar pasar mas temblor.
    pub beta: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormatoColor {
    #[default]
    Hex,
    Rgb,
    Hsl,
}

/// **El juego de colores** (Android 0.220, `EstiloDeColor`): el de siempre
/// (con su tema Cosmos) o Aurora, con su dia y su noche. El dia o la noche
/// los sigue decidiendo Windows. Ver `pindesk_ui::aurora`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EstiloColor {
    #[default]
    Clasico,
    Aurora,
}

/// **Con que empieza la ventana del chat** (Android PT5, `VistaPrincipal`):
/// la conversacion de siempre o Mesa, con las paginas y las colecciones. Sin
/// la clave en el TOML, el chat. No cambia ningun dato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VistaPrincipal {
    #[default]
    Chat,
    Mesa,
}

/// **El color del tema** (Android 0.242, `ColorDeTema`): «¿Qué color de
/// tema quieres?». Con uno de la paleta ([`ColorTema::semilla`]) toda la
/// interfaz se tiñe de ese color, de dia y de noche (lo calcula
/// `pindesk_ui::aurora::tema_de_semilla`) y manda sobre el «Estilo de color»;
/// [`ColorTema::DeSiempre`] deja mandar al estilo, como hasta ahora (el de
/// fabrica). [`ColorTema::Negro`]: de noche, los fondos a `#000000`, con los
/// acentos del ultimo color elegido (o grafito). [`ColorTema::DeWindows`] es
/// el «Del fondo de pantalla» del movil: el color de enfasis de Windows.
///
/// Se guarda por su nombre (`color_tema = "azul"`) y lo que no se reconoce
/// (un fichero de una version futura) se lee como el de siempre. No viaja a
/// otros aparatos: en el movil tampoco.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ColorTema {
    #[default]
    DeSiempre,
    Negro,
    DeWindows,
    Azul,
    Indigo,
    Violeta,
    Rosa,
    Rojo,
    Naranja,
    Ambar,
    Verde,
    VerdeAzulado,
    Cian,
    Grafito,
    Arena,
}

impl ColorTema {
    /// Todos, en el orden de las muestras de Ajustes.
    pub const TODOS: [ColorTema; 15] = [
        ColorTema::DeSiempre,
        ColorTema::Negro,
        ColorTema::DeWindows,
        ColorTema::Azul,
        ColorTema::Indigo,
        ColorTema::Violeta,
        ColorTema::Rosa,
        ColorTema::Rojo,
        ColorTema::Naranja,
        ColorTema::Ambar,
        ColorTema::Verde,
        ColorTema::VerdeAzulado,
        ColorTema::Cian,
        ColorTema::Grafito,
        ColorTema::Arena,
    ];

    /// El color de partida (`0xRRGGBB`) de los de la paleta; los del movil.
    pub fn semilla(self) -> Option<u32> {
        Some(match self {
            ColorTema::DeSiempre | ColorTema::Negro | ColorTema::DeWindows => return None,
            ColorTema::Azul => 0x1A73E8,
            ColorTema::Indigo => 0x3F51B5,
            ColorTema::Violeta => 0x7E57C2,
            ColorTema::Rosa => 0xD81B60,
            ColorTema::Rojo => 0xD32F2F,
            ColorTema::Naranja => 0xF4511E,
            ColorTema::Ambar => 0xFFB300,
            ColorTema::Verde => 0x2E7D32,
            ColorTema::VerdeAzulado => 0x00897B,
            ColorTema::Cian => 0x00ACC1,
            ColorTema::Grafito => 0x5F6368,
            ColorTema::Arena => 0xC2A878,
        })
    }

    /// Los doce de la paleta, los que tienen semilla.
    pub fn paleta() -> impl Iterator<Item = ColorTema> {
        ColorTema::TODOS
            .into_iter()
            .filter(|c| c.semilla().is_some())
    }

    /// El nombre con que se guarda.
    pub fn nombre(self) -> &'static str {
        match self {
            ColorTema::DeSiempre => "de-siempre",
            ColorTema::Negro => "negro",
            ColorTema::DeWindows => "de-windows",
            ColorTema::Azul => "azul",
            ColorTema::Indigo => "indigo",
            ColorTema::Violeta => "violeta",
            ColorTema::Rosa => "rosa",
            ColorTema::Rojo => "rojo",
            ColorTema::Naranja => "naranja",
            ColorTema::Ambar => "ambar",
            ColorTema::Verde => "verde",
            ColorTema::VerdeAzulado => "verde-azulado",
            ColorTema::Cian => "cian",
            ColorTema::Grafito => "grafito",
            ColorTema::Arena => "arena",
        }
    }

    /// La clave de su nombre en el catalogo (`color-tema-azul`…).
    pub fn clave(self) -> &'static str {
        match self {
            ColorTema::DeSiempre => "color-tema-de-siempre",
            ColorTema::Negro => "color-tema-negro",
            ColorTema::DeWindows => "color-tema-de-windows",
            ColorTema::Azul => "color-tema-azul",
            ColorTema::Indigo => "color-tema-indigo",
            ColorTema::Violeta => "color-tema-violeta",
            ColorTema::Rosa => "color-tema-rosa",
            ColorTema::Rojo => "color-tema-rojo",
            ColorTema::Naranja => "color-tema-naranja",
            ColorTema::Ambar => "color-tema-ambar",
            ColorTema::Verde => "color-tema-verde",
            ColorTema::VerdeAzulado => "color-tema-verde-azulado",
            ColorTema::Cian => "color-tema-cian",
            ColorTema::Grafito => "color-tema-grafito",
            ColorTema::Arena => "color-tema-arena",
        }
    }

    /// La semilla con que se pinta: la suya; con el negro, la del ultimo
    /// color elegido o grafito (`TemaDeSemilla.semillaDe`); con el de Windows,
    /// su color de enfasis si se sabe. `None`: sin color propio.
    pub fn semilla_con(self, ultimo: Option<ColorTema>, de_windows: Option<u32>) -> Option<u32> {
        match self {
            ColorTema::DeSiempre => None,
            ColorTema::Negro => ultimo
                .and_then(ColorTema::semilla)
                .or(ColorTema::Grafito.semilla()),
            ColorTema::DeWindows => de_windows,
            c => c.semilla(),
        }
    }
}

/// **El «Aspecto»** (Android `ModoNoche`, 22-nov-2026): si la app va de
/// dia o de noche. «Sistema» (el de fabrica) sigue a Windows, como hasta
/// ahora; «Claro» y «Oscuro» no le hacen caso; «Automatico» va de noche de
/// ocho de la tarde a siete de la manana. El Cosmos del movil, que alli es una
/// opcion mas de esta lista, aqui sigue siendo [`Ajustes::tema_cosmos`]
/// (Ajustes lo ensena como la primera opcion). Se guarda por su nombre
/// (`modo_noche = "oscuro"`) y lo que no se reconoce es «Sistema». No viaja:
/// en el movil tampoco.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ModoNoche {
    #[default]
    Sistema,
    Claro,
    Oscuro,
    Automatico,
}

impl ModoNoche {
    /// Todos, en el orden de Ajustes (detras de Cosmos).
    pub const TODOS: [ModoNoche; 4] = [
        ModoNoche::Sistema,
        ModoNoche::Claro,
        ModoNoche::Oscuro,
        ModoNoche::Automatico,
    ];

    /// El nombre con que se guarda.
    pub fn nombre(self) -> &'static str {
        match self {
            ModoNoche::Sistema => "sistema",
            ModoNoche::Claro => "claro",
            ModoNoche::Oscuro => "oscuro",
            ModoNoche::Automatico => "automatico",
        }
    }

    /// La clave de su nombre en el catalogo (`modo-noche-claro`…).
    pub fn clave(self) -> &'static str {
        match self {
            ModoNoche::Sistema => "modo-noche-sistema",
            ModoNoche::Claro => "modo-noche-claro",
            ModoNoche::Oscuro => "modo-noche-oscuro",
            ModoNoche::Automatico => "modo-noche-auto",
        }
    }
}

impl From<String> for ModoNoche {
    fn from(s: String) -> Self {
        ModoNoche::TODOS
            .into_iter()
            .find(|m| m.nombre() == s)
            .unwrap_or_default()
    }
}

impl From<ModoNoche> for String {
    fn from(m: ModoNoche) -> Self {
        m.nombre().to_string()
    }
}

impl From<String> for ColorTema {
    fn from(s: String) -> Self {
        ColorTema::TODOS
            .into_iter()
            .find(|c| c.nombre() == s)
            .unwrap_or_default()
    }
}

impl From<ColorTema> for String {
    fn from(c: ColorTema) -> Self {
        c.nombre().to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Atajos {
    /// Capturar region y mostrar la barra de resultado. Es el unico atajo
    /// de fabrica (D140): lleva a la seleccion y alli se elige que hacer.
    pub region: Option<Atajo>,
    /// Capturar region y copiar directo al portapapeles, sin confirmacion.
    pub copiar: Option<Atajo>,
    /// Captura larga con scroll.
    pub scroll: Option<Atajo>,
    /// Cuentagotas global. Sin atajo por defecto (D81).
    pub cuentagotas: Option<Atajo>,
    /// Recortar y dejar flotando como pin (S2).
    pub pin: Option<Atajo>,
    /// Pinear el contenido del portapapeles (S2-B).
    pub portapapeles: Option<Atajo>,
    /// Anotar sobre la pantalla con la capa viva (S3-C).
    pub anotar: Option<Atajo>,
    /// Anotar sobre una captura estatica de la pantalla (S3-C, D56). Sin
    /// atajo por defecto (D81).
    pub anotar_congelada: Option<Atajo>,
}

impl Default for Atajos {
    fn default() -> Self {
        // `expect` es correcto aqui: si una constante del propio codigo no
        // parsea, es un fallo de programacion y debe verse en el primer test.
        Self {
            // El unico atajo de fabrica (D140). Los demas nacen sin atajo:
            // lo rapido va por los gestos con Alt, y quien quiera alguno lo
            // escribe en el TOML.
            region: Some("Ctrl+Alt+X".parse().expect("atajo por defecto valido")),
            copiar: None,
            scroll: None,
            cuentagotas: None,
            pin: None,
            portapapeles: None,
            anotar: None,
            anotar_congelada: None,
        }
    }
}

/// Lo que se recuerda de una grabacion a la siguiente.
///
/// Ajustar el ritmo cada vez seria un impuesto: quien graba interfaces
/// suele quedarse en el mismo numero durante meses. El retardo esta por
/// lo mismo que en el original: da tiempo a poner el raton donde toca
/// antes de que empiece a contar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gif {
    /// Fotogramas por segundo. Se guarda el numero y no el indice de la
    /// lista para que el fichero siga significando lo mismo si algun dia
    /// se ofrecen otros ritmos.
    pub por_segundo: u32,
    /// Segundos de cortesia entre pulsar «Grabar» y el primer fotograma.
    pub retardo_s: u32,
}

impl Default for Gif {
    fn default() -> Self {
        Self {
            por_segundo: 10,
            retardo_s: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub idioma: PreferenciaIdioma,
    /// La tabla vieja, de cuando cada atajo era un campo. Se sigue leyendo
    /// para no romper el fichero de nadie, pero lo que manda es `comandos`.
    pub atajos: Atajos,
    /// Nombre de comando -> atajo, la tabla nueva (ver `comandos.rs`). Lo
    /// que no se nombra conserva su atajo por defecto; una cadena vacia deja
    /// el comando sin atajo.
    pub comandos: std::collections::BTreeMap<String, String>,
    /// Si es `None` se usa la carpeta Imagenes del usuario.
    pub carpeta_capturas: Option<PathBuf>,
    pub formato_color: FormatoColor,
    pub rendimiento: Rendimiento,
    /// Como se siente el lapiz (`[tinta]`). Vacio = como siempre.
    pub tinta: Tinta,
    pub arranque_con_windows: bool,
    /// M1: el tema Cosmos del movil fuera del universo: el cielo estrellado
    /// detras de la lista de proyectos del chat y sus colores de noche. En
    /// el movil es una opcion del «Modo noche» (y la de fabrica); aqui, que
    /// no hay modo noche propio, una casilla, apagada de fabrica para no
    /// cambiarle el aspecto a nadie sin pedirlo.
    pub tema_cosmos: bool,
    /// El estilo de color (Android 0.220): el de siempre o Aurora. Aurora no
    /// se lleva con Cosmos (Cosmos es su propio juego, siempre de noche):
    /// Ajustes apaga uno al poner el otro.
    pub estilo_color: EstiloColor,
    /// Con que empieza la ventana del chat (Ajustes › Aspecto › «Vista
    /// principal»): el chat o Mesa.
    pub vista_principal: VistaPrincipal,
    /// El color del tema (Android 0.242, ver [`ColorTema`]): manda sobre
    /// `estilo_color` si no es el de siempre; con Cosmos, Cosmos (Ajustes
    /// apaga uno al poner el otro).
    pub color_tema: ColorTema,
    /// El ultimo de la paleta que se eligio: los acentos del negro puro.
    pub color_tema_ultimo: Option<ColorTema>,
    /// El «Aspecto» (Android `ModoNoche`): dia o noche como Windows, siempre
    /// claro, siempre oscuro o por la hora. Con Cosmos, Cosmos (de noche).
    pub modo_noche: ModoNoche,
    /// Tope de altura de la captura con scroll. Sin el, una pagina infinita
    /// capturaria hasta agotar la memoria.
    pub limite_scroll_px: u32,
    /// Lo que se recuerda de la grabacion (P5b).
    pub gif: Gif,
    /// Programas delante de los cuales los atajos no actuan (P1.8).
    ///
    /// Se nombran por ejecutable, con o sin `.exe`, sin distinguir
    /// mayusculas. Por defecto esta vacia: nadie ha pedido que PinDesk
    /// deje de responder, y una lista con algo dentro de fabrica seria
    /// una sorpresa muy dificil de averiguar.
    pub ignorar_programas: Vec<String>,
    /// Segundos que espera la captura con retardo antes de abrirse
    /// (P2.1). Tres es lo justo para desplegar un menu y soltar el raton.
    pub retardo_captura_s: u32,
    /// Zonas guardadas con nombre, cada una con su atajo (P2.3).
    ///
    /// Es una tabla repetible (`[[regiones]]`) y por eso va DESPUES de
    /// las claves sueltas en el fichero, como cualquier seccion.
    pub regiones: Vec<crate::regiones::Region>,
    /// Salir en «Abrir con» de Windows para imagenes y videos.
    ///
    /// Es lo UNICO que escribe en el registro estando en modo portable, y
    /// por eso tiene interruptor: el modo portable promete no dejar rastro
    /// en el equipo. Apagarlo borra lo escrito, no solo deja de escribir.
    pub abrir_con: bool,
    /// **Vista rapida**: el espacio en el Explorador (o el escritorio) abre
    /// en PinDesk lo elegido que sabe abrir (10-oct-2026).
    pub vista_rapida: bool,
    /// **Al abrir PinDesk: solo los pines de un grupo** (15-nov-2026, el
    /// usuario: «solo los que tenian grupo aparezcan al abrir la app»).
    /// Encendido de fabrica: al arrancar vuelven, a su sitio, solo los pines
    /// que estan en un grupo de color; los sueltos no salen (siguen en el
    /// historial y «Restaurar ultimo pin» los devuelve). Apagado: vuelven
    /// todos los que quedaron abiertos, como antes.
    pub pines_al_abrir_solo_grupos: bool,
    /// A que se pega el cursor al dibujar (fase B.6).
    ///
    /// El tipo vive en el motor y no aqui, aunque eso ate `pindesk-store` a
    /// `pindesk-motor2d`: la alternativa era una copia del struct con los
    /// mismos campos y una traduccion, o sea dos sitios que hay que
    /// acordarse de tocar a la vez -y un campo que se olvide en la copia es
    /// un ajuste que se guarda y no se lee-. La regla de capas lo permite:
    /// store es capa 2 y motor2d es capa 1.
    pub enganche: pindesk_motor2d::enganche::Ajustes,
    /// Las guias de alineacion al mover (`[guias]`): los bordes y el centro
    /// de lo que se arrastra en el lienzo casan con los de alrededor. De
    /// fabrica apagadas, y aparte del iman: el iman es de poner puntos al
    /// trazar; esto, de colocar lo ya dibujado. Tabla, como `enganche`, y por
    /// lo mismo el tipo vive en el motor.
    pub guias: pindesk_motor2d::guias_alineacion::AjustesGuias,
    /// Arrastrar en el lienzo (`[arrastre]`): predecir el raton (encendido
    /// de fabrica) y el cursor dibujado en la capa de lo que se arrastra
    /// (apagado). Tabla, y el tipo en el motor, como `guias`.
    pub arrastre: pindesk_motor2d::prediccion_arrastre::AjustesArrastre,
    /// Sincronizar con el movil.
    ///
    /// Es una tabla (`[sincro]`) y por eso va al final, detras de las claves
    /// sueltas: en TOML, lo que sigue a una cabecera de tabla es suyo.
    pub sincro: Sincro,
    /// La pila de capturas (`[capturas]`). Tabla, asi que tambien al final.
    pub capturas: Capturas,
    /// Aligerar los PDF que entran al chat (`[pdf]`). Tabla: al final.
    pub pdf: Pdf,
    /// Que herramientas de dibujo salen en el lienzo, el lector, los pines
    /// y el anotador de pantalla (`[herramientas]`). Tabla: al final.
    pub herramientas: crate::herramientas::Herramientas,
    /// Pasar notas de voz a texto con dos idiomas (`[voz]`). Tabla: al final.
    pub voz: Voz,
    /// Las palabras magicas propias (`[pinear]`). Tabla: al final.
    pub pinear: Pinear,
    /// El asistente local (`[asistente]`). Tabla: al final.
    pub asistente: Asistente,
    /// Las palabras de cada urgencia de las tareas (`[tareas]`). Tabla: al
    /// final.
    pub tareas: Tareas,
    /// Con que se reconoce el texto de las imagenes (`[ocr]`). Tabla: al
    /// final.
    pub ocr: Ocr,
    /// Que funciones usan Jev, de TypeSafe (`[jev]`, 28-oct-2026). La clave
    /// NO va aqui: va cifrada en su fichero (`pindesk_typesafe::claves`).
    /// Tabla: al final.
    pub jev: Jev,
    /// Las otras apps del usuario con las que habla PinDesk (`[integraciones]`,
    /// 8-nov-2026, docs/integraciones.md). Tabla: al final.
    pub integraciones: Integraciones,
    /// La llamada con IA: con que oye, con que voz habla y como se turnan
    /// (`[llamada]`, Android 0.209–0.216). Tabla: al final.
    pub llamada: Llamada,
    /// El agente en todas las pantallas (`[agente]`, Android 0.216). Tabla:
    /// al final.
    pub agente: Agente,
    /// El navegador del agente («Navegar», `[navegar]`, Android 0.221).
    /// Tabla: al final.
    pub navegar: Navegar,
    /// Como avisan las tareas con hora (`[avisos]`, Android `e1d5905a`).
    /// Tabla: al final.
    pub avisos: Avisos,
    /// Que funciones se ven y con que pantalla se abre PinDesk
    /// (`[funciones_que_uso]`, Android 0.278). Solo interfaz y solo de este
    /// equipo. Tabla: al final.
    pub funciones_que_uso: crate::funciones_que_uso::FuncionesQueUso,
}

/// Seccion `[avisos]`: los niveles de aviso de las tareas con hora (Android
/// `AjustesDeAvisos`, `pindesk_frase::avisos`). El nivel de cada tarea no va
/// aqui: es solo de este equipo y va en su fichero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Avisos {
    /// El nivel de las tareas a las que no se les eligio otro: 1 tarjeta, 2
    /// llamada, 3 escalonado.
    pub predeterminado: u8,
    /// Los minutos antes de la hora de las tarjetas previas del nivel 3.
    pub antelaciones: Vec<u32>,
    /// Que la llamada final del nivel 3 suene aunque Windows este en «No
    /// molestar». De fabrica, no.
    pub sonar_con_no_molestar: bool,
    /// Que la tarjeta suene bajito (unas pocas veces, con tope) mientras
    /// pide atencion. Con «No molestar», nunca.
    pub sonido: bool,
}

impl Default for Avisos {
    fn default() -> Self {
        Avisos {
            predeterminado: pindesk_frase::avisos::Nivel::PREDETERMINADO.numero(),
            antelaciones: pindesk_frase::avisos::ANTELACIONES.to_vec(),
            sonar_con_no_molestar: false,
            sonido: true,
        }
    }
}

impl Avisos {
    /// El nivel de fabrica de las tareas, ya entendido.
    pub fn nivel(&self) -> pindesk_frase::avisos::Nivel {
        pindesk_frase::avisos::Nivel::de_numero(self.predeterminado)
            .unwrap_or(pindesk_frase::avisos::Nivel::PREDETERMINADO)
    }

    /// Las antelaciones, limpias.
    pub fn antes(&self) -> Vec<u32> {
        pindesk_frase::avisos::limpiar_antelaciones(&self.antelaciones)
    }
}

/// Seccion `[navegar]`: el navegador del agente (Android `agente_navegar`,
/// 14-nov-2026). Encendido de serie; ademas pide el asistente del catalogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Navegar {
    /// Si el asistente puede abrir su navegador y navegar por ti.
    pub encendido: bool,
}

impl Default for Navegar {
    fn default() -> Self {
        Navegar { encendido: true }
    }
}

/// Seccion `[llamada]`: el «oido» y la voz de la llamada con IA (Ajustes ›
/// Voz, Android `757db20a`, `17c5cf1b`, `d7011b37`). Lo aprendido del eco y
/// de como le gustan las llamadas no va aqui (va en `<datos>/turnos` y en
/// la memoria del asistente).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Llamada {
    /// Con que se oye: vacio (automatico), `whisper`, `vosk`, `windows` o
    /// `servidor` (`pindesk_voz::llamada::oido::EleccionDelOido`).
    pub oido: String,
    /// Con que voz habla: vacio (automatica: la de Microsoft si hay red, la
    /// de Windows si no), `windows`, o el nombre corto de una voz de
    /// Microsoft (`es-ES-ElviraNeural`).
    pub voz: String,
    /// Interrumpirla hablandole encima.
    pub interrumpir: bool,
    /// Cuanto cuesta interrumpirla: 0 baja, 1 normal, 2 alta.
    pub sensibilidad: u8,
    /// Silero y Smart Turn (y bajar sus modelos, 11 MB).
    pub turnos_listos: bool,
    /// Pedir la respuesta en la pausa, antes de que acabe la frase.
    pub adelantar: bool,
    /// «Vale.», «Mmm, a ver…» si tarda en contestar.
    pub muletillas: bool,
    /// **Entender ingles y espanol a la vez** (Android `49ee1085`): la
    /// llamada y la pildora del agente oyen en el idioma de la app y en el
    /// segundo de `[voz]` (o en ingles), mezclados.
    pub dos_idiomas: bool,
}

impl Default for Llamada {
    fn default() -> Self {
        Llamada {
            oido: String::new(),
            voz: String::new(),
            interrumpir: true,
            sensibilidad: 1,
            turnos_listos: true,
            adelantar: true,
            muletillas: true,
            dos_idiomas: true,
        }
    }
}

/// Seccion `[agente]`: la barra del agente (Android `f0629e03`), que en el
/// PC es una barra flotante que se abre con su atajo o desde la bandeja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agente {
    /// Si la barra se puede abrir.
    pub encendido: bool,
    /// Si contesta tambien en voz alta (con la voz de la llamada).
    pub voz: bool,
    /// **Dejar que el agente maneje la app** (Android `a1642fd5`,
    /// `agenteManejar`): que lea lo que hay abierto de PinDesk (el arbol de
    /// la pantalla) y lo pulse por el usuario, e `ir_en_la_app`. Lo que
    /// borra, manda o comparte se pregunta igual.
    pub manejar: bool,
    /// **La voz en la nube de alta precision** (Android `deccefb7`,
    /// `voz_en_vivo`): Soniox en streaming con la clave del usuario (la de
    /// Ajustes › Agente, cifrada aparte, nunca aqui). De fabrica si: sin
    /// clave o sin red se oye como siempre.
    pub voz_en_vivo: bool,
    /// **La barra lateral del asistente** (Android `900e7d60`, 7-dic-2026;
    /// el usuario: «que deje de aparecer siempre; solo desde el chat del
    /// asistente»): la pildora a la vista desde que arranca PinDesk. **Oculta
    /// de serie** y solo se enciende o apaga en los tres puntos del chat
    /// «Asistente». Clave nueva: nada de lo de antes la enciende. Abrir la
    /// pildora con su atajo o desde la bandeja sigue igual (`encendido`).
    pub barra_lateral: bool,
}

impl Default for Agente {
    fn default() -> Self {
        Agente {
            encendido: true,
            voz: true,
            manejar: true,
            voz_en_vivo: true,
            barra_lateral: false,
        }
    }
}

/// **Que hacer con la pildora al leer lo guardado** (Android `70c9ac4c`:
/// «lo guardado de la barra lateral solo manda al cambiar»). `antes`: lo
/// guardado que ya se aplico (`None`, la primera vez, al arrancar);
/// `ahora`: lo guardado de ahora. Solo cuando cambia (o al arrancar,
/// encendida) se abre o se cierra: si no, lo que el usuario hizo a mano
/// (cerrarla con Esc, abrirla con su atajo) se respeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarraLateral {
    Abrir,
    Cerrar,
    Dejar,
}

pub fn barra_lateral_tras_lo_guardado(antes: Option<bool>, ahora: bool) -> BarraLateral {
    match (antes, ahora) {
        (None, true) | (Some(false), true) => BarraLateral::Abrir,
        (Some(true), false) => BarraLateral::Cerrar,
        _ => BarraLateral::Dejar,
    }
}

/// Seccion `[integraciones]`: si se ofrece cada app del usuario. Encendidas
/// de fabrica: sin la app instalada no sale nada que no funcione (se dice
/// donde bajarla), y apagarla quita sus entradas de los menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Integraciones {
    /// PixAgent, el agente avanzado: «Enviar a PixAgent» en el menu del
    /// mensaje, en la barra de la captura y en la bandeja.
    pub pixagent: bool,
    /// Fijar en pantalla lo que vuelve de PixAgent (ademas de traerlo al
    /// chat). Lo que el propio agente pide fijar se fija siempre.
    pub pixagent_fijar: bool,
    /// Lectura Veloz: «⚡ Lectura veloz» del menu del mensaje, de la nota y
    /// de lo elegido en los lectores.
    pub lectura_veloz: bool,
    /// rustyfiles (7-dic-2026): «Mostrar en carpeta», «Abrir ubicacion» y
    /// abrir una carpeta van a rustyfiles en vez del Explorador. `None` (sin
    /// tocar) vale «si esta instalado» (`pindesk_explorador::con_rustyfiles`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rustyfiles: Option<bool>,
}

impl Default for Integraciones {
    fn default() -> Self {
        Integraciones {
            pixagent: true,
            pixagent_fijar: false,
            lectura_veloz: true,
            rustyfiles: None,
        }
    }
}

/// Seccion `[jev]`: que funciones le preguntan a Jev (`docs/jev.md`). Todas
/// encendidas de fabrica: sin la clave de TypeSafe ninguna hace nada y todo
/// sigue como siempre, asi que encenderlas solo cuenta cuando hay clave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jev {
    /// Las partes importantes de una clase o reunion (tareas, decisiones,
    /// preguntas, examen) al acabar de pasarla a texto.
    pub reunion: bool,
    /// Mandar a Anki solo las tarjetas de una clase que valen la pena.
    pub anki: bool,
    /// La prioridad de cada tarea segun su contexto, en Tareas.
    pub urgencia: bool,
    /// Elegir el modelo del asistente segun lo dificil del pedido.
    pub modelo: bool,
    /// Marcar los temas de la reunion que ya se trataron, mientras se graba
    /// (lo oido se pasa a texto en vivo, por tramos).
    pub temas: bool,
    // Lo que se oye en la reunion, frase a frase y en una sola peticion por
    // frase (29-oct-2026, `pindesk_typesafe::en_la_reunion`). Todo se propone
    // y se acepta o descarta en la barra; solo la urgencia se aplica sola,
    // con «Deshacer».
    /// «Yo me encargo de mandar la cotización el viernes» → una tarea
    /// propuesta.
    pub tareas_dichas: bool,
    /// «Esto es para hoy» → sube la prioridad de una tarea que ya existe.
    pub urgencia_en_vivo: bool,
    /// Avisar cerca del final previsto si quedan temas sin tratar.
    pub tema_olvidado: bool,
    /// Los minutos de cada tema de la agenda.
    pub tiempo_por_tema: bool,
    /// Las decisiones, con su minuto.
    pub decisiones: bool,
    /// Las preguntas que nadie contesto.
    pub preguntas_pendientes: bool,
    /// «Nos vemos el martes a las 3» → un evento propuesto para el horario.
    pub fechas_al_horario: bool,
    /// **Dictar al chat** (29-oct-2026): al dictar en la caja del chat,
    /// «anota en el chat de la obra que…» propone anotarlo en ese chat.
    pub dictado: bool,
    /// **Repasar en voz alta** (29-oct-2026): en «Estudiar la clase», se
    /// explica la clase de viva voz y se ve que puntos clave se cubren.
    pub repaso: bool,
    /// **Navegar** (Android 0.221-0.222): Jev hace los pasos del navegador
    /// del agente (Claude da la orden una vez).
    pub navegar: bool,
    /// **Ir rapido por la app** (Android `a1642fd5`, `Funcion.EN_LA_APP`):
    /// Jev elige a que sitio del mapa de PinDesk lleva lo que pide el agente.
    pub en_la_app: bool,
}

impl Default for Jev {
    fn default() -> Self {
        Jev {
            reunion: true,
            anki: true,
            urgencia: true,
            modelo: true,
            temas: true,
            tareas_dichas: true,
            urgencia_en_vivo: true,
            tema_olvidado: true,
            tiempo_por_tema: true,
            decisiones: true,
            preguntas_pendientes: true,
            fechas_al_horario: true,
            dictado: true,
            repaso: true,
            navegar: true,
            en_la_app: true,
        }
    }
}

/// Que motor lee el texto de las capturas, los pines, la galeria, los PDF
/// escaneados y las herramientas del asistente (`docs/ocr.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MotorOcr {
    /// `Windows.Media.Ocr`: viene con Windows, no se baja nada.
    #[default]
    Windows,
    /// Indra OCR (Datalab): mejor con fotos, escaneos y paginas torcidas;
    /// se baja aparte (unos 26 MB) y solo si el usuario lo pide, por la
    /// licencia de sus pesos.
    Indra,
}

/// Seccion `[ocr]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ocr {
    pub motor: MotorOcr,
    /// Corregir con el diccionario espanol las palabras que Indra lee con
    /// poca confianza (solo en paginas en espanol; nunca cifras ni codigos).
    pub corregir: bool,
    /// «Mi vocabulario»: nombres, siglas y terminos que Indra debe preferir,
    /// uno por linea o separados por comas.
    pub vocabulario: String,
}

impl Default for Ocr {
    fn default() -> Self {
        Self {
            motor: MotorOcr::Windows,
            corregir: true,
            vocabulario: String::new(),
        }
    }
}

/// Seccion `[pinear]`: las palabras magicas que pone el usuario.
///
/// En el movil es una cadena que puede no existir (`palabrasMagicas`, null =
/// las de fabrica). Aqui son dos claves porque el guardado que conserva los
/// comentarios no borra lo que ya no esta: con una sola opcional, volver a
/// las de fabrica dejaria escrita la lista vieja.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Pinear {
    /// Si mandan las de aqui. Apagado: las de fabrica, diga lo que diga la
    /// lista.
    pub palabras_propias: bool,
    /// Una por linea, `palabra=APP`, el formato del movil
    /// (`MagicWord.escribir`): «reloj=TIMER». Vacia con `palabras_propias`
    /// es «ninguna».
    pub palabras: String,
}

impl Pinear {
    /// Lo guardado como lo lee `magia::leer`: `None` es «las de fabrica».
    pub fn guardadas(&self) -> Option<&str> {
        self.palabras_propias.then_some(self.palabras.as_str())
    }
}

/// Cuanto se aprieta un PDF: los cuatro perfiles de pdfsqueeze, con los
/// nombres del movil (`ComprimirPdf.NIVELES`). En el TOML se aceptan tambien
/// los de pdfsqueeze (`lossless`, `balanced`, `small`, `extreme`), que son
/// los que alguien copiaria de su documentacion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NivelPdf {
    /// Ni un pixel cambia: solo se ordena y se aprieta por dentro.
    #[serde(alias = "lossless")]
    SinPerdida,
    /// No se nota a la vista: fotos a 200 ppp, cada una comprobada. El del
    /// movil de fabrica (`NIVEL_POR_DEFECTO = EQUILIBRADO`).
    #[default]
    #[serde(alias = "balanced")]
    Equilibrado,
    /// Para leer en pantalla: 150 ppp, y en los escaneos el texto se separa
    /// del papel y sigue nitido.
    #[serde(alias = "small")]
    Pequeno,
    /// Lo minimo que se sigue leyendo bien.
    #[serde(alias = "extreme")]
    Extremo,
}

/// Seccion `[pdf]`: aligerar los PDF al meterlos al chat.
///
/// En el movil es un solo ajuste con un «No comprimir» entre los niveles;
/// aqui son dos porque la fila de opciones de la ventana de ajustes no tiene
/// sitio para cinco, y porque asi apagarlo no olvida el nivel elegido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pdf {
    /// Al entrar un PDF al chat, se aligera despues, en segundo plano.
    /// Encendido de fabrica, como en el movil.
    pub aligerar_al_entrar: bool,
    /// Con que nivel. Al entrar solo se usan Exacto y Medio: si aqui dice
    /// Chico o Max, al entrar se usa Medio y esos dos quedan para «Aligerar el
    /// PDF» pedido a mano (ver `apps/pindesk/src/aligerar.rs`).
    pub nivel: NivelPdf,
    /// **El dibujo del boton «Tomar» de los visores** (Android 18c99979,
    /// `Settings.iconoDeTomar`, 5-dic-2026, el usuario: «que el boton de
    /// Tomar tenga opciones»): uno para todos los visores. Se elige con el
    /// clic derecho sobre el boton del riel o en Ajustes › PDF.
    pub icono_de_tomar: IconoDeTomar,
    /// **El boton «Tomar» en el riel de los visores** (Android
    /// `Settings.botonTomarEnVisores`, 13-dic-2026, el usuario: «los botones
    /// del ladron [...] saturan la pantalla; que se puedan activar y
    /// desactivar en Ajustes»). De fabrica, puesto: no se le esconde a quien
    /// ya lo usa, y un fichero viejo sin la clave lo deja puesto.
    pub boton_de_tomar: bool,
}

impl Default for Pdf {
    fn default() -> Self {
        Self {
            aligerar_al_entrar: true,
            nivel: NivelPdf::default(),
            icono_de_tomar: IconoDeTomar::DE_FABRICA,
            boton_de_tomar: true,
        }
    }
}

/// **El dibujo de «Tomar»** (Android `IconoDeTomar`, 18c99979 y 1771c1aa):
/// el ladron con cizalla, el cirujano con bisturi o el estudiante con libro
/// y tijeras. En el TOML va con el mismo nombre que en el movil (`ladron`,
/// `cirujano`, `estudiante`); uno desconocido (de una version mas nueva, o
/// roto) es el de fabrica y no estropea el resto de los ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum IconoDeTomar {
    #[default]
    Ladron,
    Cirujano,
    Estudiante,
}

impl IconoDeTomar {
    pub const DE_FABRICA: IconoDeTomar = IconoDeTomar::Ladron;
    /// En el orden del menu y de la tarjeta de los ajustes.
    pub const TODOS: [IconoDeTomar; 3] = [
        IconoDeTomar::Ladron,
        IconoDeTomar::Cirujano,
        IconoDeTomar::Estudiante,
    ];

    /// Su nombre en el fichero (el `id` del movil, y el de su dibujo,
    /// `tomar_<id>.xml`).
    pub fn id(self) -> &'static str {
        match self {
            IconoDeTomar::Ladron => "ladron",
            IconoDeTomar::Cirujano => "cirujano",
            IconoDeTomar::Estudiante => "estudiante",
        }
    }

    /// El de `id`; uno desconocido, el de fabrica.
    pub fn de(id: &str) -> IconoDeTomar {
        Self::TODOS
            .into_iter()
            .find(|i| i.id() == id.trim())
            .unwrap_or(Self::DE_FABRICA)
    }

    /// La clave de su nombre en los catalogos de textos.
    pub fn clave_del_nombre(self) -> &'static str {
        match self {
            IconoDeTomar::Ladron => "tomar-icono-ladron",
            IconoDeTomar::Cirujano => "tomar-icono-cirujano",
            IconoDeTomar::Estudiante => "tomar-icono-estudiante",
        }
    }

    /// Su sitio en [`Self::TODOS`].
    pub fn indice(self) -> usize {
        Self::TODOS.iter().position(|i| *i == self).unwrap_or(0)
    }
}

impl From<String> for IconoDeTomar {
    fn from(id: String) -> Self {
        IconoDeTomar::de(&id)
    }
}

impl From<IconoDeTomar> for String {
    fn from(i: IconoDeTomar) -> Self {
        i.id().to_string()
    }
}

/// Seccion `[capturas]`: las capturas agrupadas y la bandeja temporal.
///
/// El usuario la pidio asi: varias capturas seguidas se juntan en un
/// montoncito y un solo Ctrl+V las pega todas. Desde el 13-dic-2026 el
/// montoncito ya no es un recuadro aparte en una esquina: es **un elemento
/// de grupo de la bandeja temporal**, y lo que hacia el recuadro (ensenar la
/// captura un momento, armar la agrupacion) lo hace la pestana del borde de
/// la pantalla. Se apaga entera poniendo `apilar_segundos = 0`: una captura,
/// una imagen en el portapapeles y un elemento suelto en la bandeja.
///
/// La clave vieja `esquina` (donde salia el recuadro) ya no se usa: un TOML
/// que la traiga se sigue leyendo (sin `deny_unknown_fields`) y al guardar
/// desaparece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capturas {
    /// **Cero apaga la pila entera**; cualquier otro valor la enciende.
    ///
    /// Nacio como un plazo (segundos desde la ultima captura para que la
    /// siguiente se apilara) y el 2-oct el usuario lo cambio por un
    /// interruptor: «Agrupar» (en la ventana de la bandeja o en el menu de su
    /// pestana) arma la tanda y agrupa sin plazo hasta soltarla. El numero ya
    /// no mide nada; se conserva el nombre para no romper los TOML que ya lo
    /// llevan.
    pub apilar_segundos: u32,
    /// Segundos que la pestana de la bandeja ensena la ultima captura; una
    /// captura dentro de ese plazo se suma a la misma tanda (lo que hacia el
    /// recuadro de la esquina mientras se veia). Cero: sin destello, y solo
    /// se agrupa con la tanda armada.
    ///
    /// Ocho porque son los justos para ver que la captura se hizo y tomar la
    /// siguiente si van juntas.
    pub icono_segundos: u32,
    /// **La pestana de la bandeja en el borde de la pantalla** (13-dic-2026),
    /// en todo Windows. Encendida de fabrica.
    #[serde(default = "encendido")]
    pub pestana_bandeja: bool,
    /// **Guardar lo que copio** en la bandeja (13-dic-2026): todo lo que se
    /// copia al portapapeles en cualquier aplicacion (salvo lo que pide no
    /// guardarse, como las contrasenas). Encendido de fabrica.
    #[serde(default = "encendido")]
    pub guardar_copiado: bool,
    /// **Dias que aguanta una captura antes de irse sola** a la papelera de
    /// Windows (`apps/pindesk/src/caducidad_capturas.rs`), salvo las
    /// conservadas. Cero = no se va ninguna. Siete de fabrica: lo que pidio
    /// el usuario el 3-oct («por ejemplo 1 semana»). Un fichero de antes,
    /// sin esta clave, sigue en siete.
    #[serde(default = "dias_caducidad_de_fabrica")]
    pub dias_caducidad: u32,
}

fn dias_caducidad_de_fabrica() -> u32 {
    7
}

fn encendido() -> bool {
    true
}

impl Default for Capturas {
    fn default() -> Self {
        Self {
            apilar_segundos: 10,
            icono_segundos: 8,
            pestana_bandeja: true,
            guardar_copiado: true,
            dias_caducidad: dias_caducidad_de_fabrica(),
        }
    }
}

/// Lo de sincronizar que se puede tocar a mano.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sincro {
    /// Dejarse encontrar por el grupo mientras PinDesk esta abierto.
    ///
    /// Encendido, PinDesk escucha en el puerto de sincronizar y se anuncia en
    /// la red local desde que arranca, como hace `Presencia` en el movil: es
    /// lo que hace que el movil vea el ordenador sin esperar uno o dos
    /// minutos. Apagado, no se abre ninguna puerta ni se anuncia nada —desde
    /// aqui se puede seguir llamando al movil, pero el movil no podra llamar.
    ///
    /// Viene encendido porque es lo que el usuario espera de «Sincronizar»;
    /// tiene interruptor porque una puerta abierta en la red local es algo
    /// que cada uno tiene derecho a no querer.
    pub presencia: bool,
    /// «Lo mio manda»: al sincronizar, lo de ESTE equipo se impone.
    ///
    /// Con el encendido, un proyecto que ya esta aqui se queda tal cual y del
    /// otro lado solo llega lo que aqui no existe. Es el `loMioManda` del
    /// movil (v0.79), y nacio de un accidente real: alguien vacio un portatil
    /// creyendo que el telefono lo volveria a llenar, y al juntar los dos
    /// aparatos los borrados eran lo mas reciente y se llevaron por delante
    /// lo del telefono.
    ///
    /// **Apagado de fabrica**: sincronizar es ponerse de acuerdo, y que un
    /// lado mande siempre es la excepcion que se pide a proposito, no lo que
    /// alguien espera sin haberlo tocado.
    pub lo_mio_manda: bool,
    /// **Sincronizar solo, con la aplicacion abierta** (8-oct-2026). Con
    /// los aparatos del grupo que contesten: al aparecer en la red, al
    /// cambiar algo aqui (tras 30 s sin mas cambios) y cada diez minutos.
    /// Sin globos salvo si llega algo o falla varias veces seguidas. Pide la
    /// presencia encendida: sin sonda no se sabe quien contesta.
    ///
    /// Tambien lleva **las tareas al instante** (10-oct-2026): lo que se
    /// tacha, apunta o quita sale en cuanto se deja de tocar (600 ms) solo
    /// con su chat. Apagada esta, tampoco.
    pub automatica: bool,
}

impl Default for Sincro {
    fn default() -> Self {
        Self {
            presencia: true,
            lo_mio_manda: false,
            automatica: true,
        }
    }
}

// --- Voz (B6): dos idiomas en una nota -----------------------------------

/// Que hace Whisper con dos idiomas mezclados. Las palabras del TOML son las
/// del movil (`MODO_CADA_IDIOMA = "cada_uno"`, `MODO_TODO_EN_UNO`), para que
/// signifiquen lo mismo en los dos aparatos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModoDeIdiomas {
    /// Cada trozo en el idioma en que se dijo.
    #[default]
    #[serde(rename = "cada_uno")]
    CadaUno,
    /// Todo en el primer idioma (lo del otro, traducido).
    #[serde(rename = "todo_en_uno")]
    TodoEnUno,
}

/// Con que motor se pasan a texto las notas y las grabaciones (25-oct-2026,
/// ver `docs/voz-qwen3.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MotorDeVoz {
    /// Whisper *base*: el de siempre, unos 160 MB, rapido.
    #[default]
    Whisper,
    /// Qwen3-ASR-0.6B (Apache-2.0): mucho mejor en castellano, en reuniones
    /// y en clase; se baja aparte (unos 988 MB) solo si se elige, y pide
    /// ~1,5 GB de memoria mientras transcribe. Sin bajar, o si falla, se
    /// pasa con Whisper.
    Qwen3,
}

/// Con que se escucha en vivo una reunion que se graba (1-nov-2026, los
/// temas y lo demas de la reunion con Jev).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MotorEnVivo {
    /// El reconocedor de Windows si sabe el idioma; si no, Whisper *base*
    /// (unos 3 s desde que se deja de hablar).
    #[default]
    Sistema,
    /// Vosk (Apache-2.0, unos 55 MB con el modelo del idioma, que se baja
    /// al elegirlo): lo que se va oyendo mientras se habla y la frase a las
    /// decimas de callarse. Sin bajar, o si falla, el de `Sistema`.
    Vosk,
}

/// Seccion `[voz]`: pasar notas de voz a texto.
///
/// `segundoIdiomaDeVoz` y `modoDeIdiomas` del movil (`SettingsRepository`):
/// el primer idioma es el de la interfaz (ver `apps/pindesk/src/voz.rs`), y
/// el segundo, vacio = ninguno.
///
/// **El motor de voz unico** (17-nov-2026, Android `45d9962e`): toda la app
/// oye con el de gama alta o baja (`gama`, ver `pindesk_voz::motor_unico`).
/// `motor` y `en_vivo` **ya no se eligen**: solo se leen una vez para pasar
/// lo de antes a la gama ([`Ajustes::migrar_motor_de_voz`]) y se escriben de
/// fabrica desde entonces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Voz {
    /// Codigo corto (`en`, `pt`…) o vacio.
    pub segundo_idioma: String,
    pub modo_de_idiomas: ModoDeIdiomas,
    /// Solo para migrar (ver arriba).
    pub motor: MotorDeVoz,
    /// Solo para migrar (ver arriba).
    pub en_vivo: MotorEnVivo,
    /// **El motor de voz de toda la app**: vacio (el recomendado para este
    /// equipo), `alta` o `baja`. Se escribe siempre, tambien vacio: si no,
    /// al volver a «automatico» se quedaria la de antes en el fichero
    /// (`guardar_conservando` no borra lo que no escribe).
    pub gama: String,
}

// --- Tareas (18-oct-2026) -------------------------------------------------

/// Seccion `[tareas]`: las palabras que, escritas en una tarea, la hacen
/// urgente o muy urgente (`pindesk_frase::tarea`). Sin ninguna, todo es
/// normal. El plugin de Flow las lee de aqui con `Palabras::de_toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tareas {
    pub urgente: Vec<String>,
    pub muy_urgente: Vec<String>,
}

impl Default for Tareas {
    fn default() -> Self {
        let p = pindesk_frase::tarea::Palabras::preestablecidas();
        Tareas {
            urgente: p.urgente,
            muy_urgente: p.muy_urgente,
        }
    }
}

impl Tareas {
    /// Las palabras como las usa el parser.
    pub fn palabras(&self) -> pindesk_frase::tarea::Palabras {
        pindesk_frase::tarea::Palabras {
            urgente: self.urgente.clone(),
            muy_urgente: self.muy_urgente.clone(),
        }
    }
}

// --- Asistente (13-oct-2026) ---------------------------------------------

/// Seccion `[asistente]`: el asistente del chat (`crates/pindesk-ia`), que
/// desde el 27-oct-2026 contesta solo con la nube.
///
/// El modelo local se quito ese dia (como en Android): `modelo`,
/// `respaldo_local` y `mejor_vista` ya no existen. Un TOML viejo que los
/// traiga se sigue leyendo (sin `deny_unknown_fields`) y al guardar
/// desaparecen; un `motor` vacio o `local` pasa a la nube (ver `motor`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Asistente {
    /// Si piensa antes de contestar (lo que piensa se ve, plegable, en la
    /// burbuja del chat). `None`: automatico, solo en las tareas complejas
    /// (`pindesk_ia::complejidad`, 15-oct).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pensar: Option<bool>,
    /// Quien contesta (13-oct-2026): `claude` (Claude Haiku 5.5) o
    /// `deepseek` (DeepSeek V4.1 Flash). Vacio —o `local`, de cuando habia
    /// modelo en este PC— es «el que tenga clave», y sin ninguna, Claude
    /// (`asistente::nube::eleccion` en la app). Las claves NO van aqui: van
    /// cifradas en su fichero propio (`pindesk_ia::nube::claves`).
    pub motor: String,
    /// **La calidad de las respuestas** con Claude (12-nov-2026, Android
    /// v0.206 `asistente_calidad`): vacio = automatica (Sonnet para
    /// conversar, Opus para crear y calcular), `maxima` (siempre Opus) o
    /// `ahorro` (siempre Sonnet pensando poco). Ver
    /// `pindesk_ia::nube::calidad`. Vacio no se escribe: un TOML de antes
    /// sigue igual byte a byte.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub calidad: String,
    /// Si con un motor de la nube se le pueden mandar trozos de los
    /// documentos propios (`buscar_en_mis_cosas`): vacio = preguntar la
    /// primera vez, `si` o `no` (13-oct-2026).
    pub documentos_a_la_nube: String,
    /// Voz (13-oct-2026): lo dicho al microfono del asistente se deja en la
    /// caja para repasarlo antes de enviarlo, en vez de enviarse solo.
    pub revisar_lo_dicho: bool,
    // `leer_respuestas` (leer cada respuesta sola al acabar) se quito el
    // 17-oct-2026 a peticion del usuario: el TOML viejo que lo traiga se
    // sigue leyendo (sin `deny_unknown_fields`) y al guardar desaparece.
}

impl Ajustes {
    /// **Lo de antes, al motor de voz unico** (Android `MotorDeVoz.migrar`,
    /// se hace una vez y sin decir nada): quien eligio Qwen3-ASR para las
    /// notas (`[voz] motor = "qwen3"`) pasa a la gama alta si cabe en el
    /// equipo (`alta_posible`) y no habia elegido otra; lo demas (Whisper, el
    /// reconocedor de Windows o Vosk en vivo) ya no es una eleccion. Las
    /// claves viejas se dejan de fabrica, asi que no se vuelve a migrar.
    /// Devuelve si cambio algo (hay que guardar).
    pub fn migrar_motor_de_voz(&mut self, alta_posible: bool) -> bool {
        let mut cambio = false;
        if self.voz.motor == MotorDeVoz::Qwen3 {
            if self.voz.gama.trim().is_empty() && alta_posible {
                self.voz.gama = "alta".to_string();
            }
            self.voz.motor = MotorDeVoz::default();
            cambio = true;
        }
        if self.voz.en_vivo != MotorEnVivo::default() {
            self.voz.en_vivo = MotorEnVivo::default();
            cambio = true;
        }
        cambio
    }
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            idioma: PreferenciaIdioma::default(),
            atajos: Atajos::default(),
            comandos: std::collections::BTreeMap::new(),
            carpeta_capturas: None,
            formato_color: FormatoColor::default(),
            rendimiento: Rendimiento::default(),
            tinta: Tinta::default(),
            // Encendido de fabrica: el usuario lo pidio con estas palabras,
            // «que apenas prendo se encienda la app». Vive en la bandeja y no
            // roba nada al arrancar, y quien no lo quiera lo apaga en los
            // ajustes o pone `arranque_con_windows = false` en el TOML. En
            // modo portable no toca el registro, se quiera o no.
            arranque_con_windows: true,
            tema_cosmos: false,
            estilo_color: EstiloColor::Clasico,
            vista_principal: VistaPrincipal::Chat,
            color_tema: ColorTema::DeSiempre,
            color_tema_ultimo: None,
            modo_noche: ModoNoche::Sistema,
            limite_scroll_px: 30_000,
            gif: Gif::default(),
            ignorar_programas: Vec::new(),
            retardo_captura_s: 3,
            regiones: Vec::new(),
            abrir_con: true,
            vista_rapida: true,
            pines_al_abrir_solo_grupos: true,
            enganche: pindesk_motor2d::enganche::Ajustes::default(),
            guias: pindesk_motor2d::guias_alineacion::AjustesGuias::default(),
            arrastre: pindesk_motor2d::prediccion_arrastre::AjustesArrastre::default(),
            sincro: Sincro::default(),
            capturas: Capturas::default(),
            pdf: Pdf::default(),
            herramientas: crate::herramientas::Herramientas::default(),
            voz: Voz::default(),
            pinear: Pinear::default(),
            asistente: Asistente::default(),
            tareas: Tareas::default(),
            ocr: Ocr::default(),
            jev: Jev::default(),
            integraciones: Integraciones::default(),
            llamada: Llamada::default(),
            agente: Agente::default(),
            navegar: Navegar::default(),
            avisos: Avisos::default(),
            funciones_que_uso: crate::funciones_que_uso::FuncionesQueUso::default(),
        }
    }
}

/// Lee los ajustes. Si el fichero no existe, devuelve los valores por defecto.
pub fn cargar(ubicacion: &Ubicacion) -> Result<Ajustes, ErrorAjustes> {
    let ruta = ubicacion.fichero_ajustes();
    let texto = match fs::read_to_string(&ruta) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Ajustes::default()),
        Err(fuente) => return Err(ErrorAjustes::Lectura { ruta, fuente }),
    };
    Ok(toml::from_str(&texto)?)
}

/// Escribe los ajustes, creando el directorio si hace falta.
pub fn guardar(ubicacion: &Ubicacion, ajustes: &Ajustes) -> Result<(), ErrorAjustes> {
    let ruta = ubicacion.fichero_ajustes();
    if let Some(padre) = ruta.parent() {
        fs::create_dir_all(padre).map_err(|fuente| ErrorAjustes::Escritura {
            ruta: padre.to_path_buf(),
            fuente,
        })?;
    }
    let texto = toml::to_string_pretty(ajustes)?;
    // Entero o nada y bajado al disco (`duradero`): antes se escribia
    // encima y un corte dejaba los ajustes a medias.
    pindesk_sistema::duradero::escribir(&ruta, texto.as_bytes())
        .map_err(|fuente| ErrorAjustes::Escritura { ruta, fuente })
}

/// Guarda los ajustes SIN perder los comentarios ni el orden del
/// fichero (P6).
///
/// `guardar` serializa la estructura entera y reescribe el fichero de
/// cero: sirve para crearlo, pero usarlo desde la ventana de ajustes le
/// borraria al usuario todas las explicaciones que tiene escritas dentro,
/// que en este fichero son la mitad del contenido. Esto lee lo que hay,
/// cambia solo los VALORES, y devuelve el resto tal cual: comentarios,
/// orden, lineas en blanco y hasta las claves que no conocemos.
///
/// La fusion es generica y no campo a campo a proposito. Escribir a mano
/// «pon idioma, pon comandos, pon gif...» significa que el dia que se
/// anada un ajuste, alguien se olvidara de anadirlo aqui y ese ajuste
/// dejara de guardarse sin que falle nada. Lo vigila ademas la prueba
/// `ningun_ajuste_se_queda_sin_guardar`.
pub fn guardar_conservando(ubicacion: &Ubicacion, ajustes: &Ajustes) -> Result<(), ErrorAjustes> {
    let ruta = ubicacion.fichero_ajustes();
    if let Some(padre) = ruta.parent() {
        fs::create_dir_all(padre).map_err(|fuente| ErrorAjustes::Escritura {
            ruta: padre.to_path_buf(),
            fuente,
        })?;
    }
    // Si no hay fichero, o el que hay no se puede leer como TOML, se
    // empieza de uno vacio. No se aborta: quedarse sin poder guardar
    // porque el fichero de antes estaba roto seria dejar al usuario
    // atrapado, y lo que va a escribirse es valido de todas formas.
    let existente = fs::read_to_string(&ruta).unwrap_or_default();
    let mut documento = existente
        .parse::<toml_edit::DocumentMut>()
        .unwrap_or_default();
    let nuevo = toml_edit::ser::to_document(ajustes)?;
    fusionar(documento.as_table_mut(), nuevo.as_table());
    pindesk_sistema::duradero::escribir(&ruta, documento.to_string().as_bytes())
        .map_err(|fuente| ErrorAjustes::Escritura { ruta, fuente })
}

/// Copia los valores de `origen` sobre `destino`, entrando en las tablas
/// en vez de reemplazarlas.
///
/// Reemplazar la tabla entera se llevaria por delante los comentarios de
/// cada linea de dentro, que es justo lo que hay que conservar. Y lo que
/// esta en `destino` y no en `origen` se QUEDA: si el usuario escribio una
/// clave que no conocemos, no es asunto nuestro borrarsela.
fn fusionar(destino: &mut toml_edit::Table, origen: &toml_edit::Table) {
    for (clave, valor) in origen.iter() {
        // Si los dos lados son una tabla, se entra. Ojo: el serializador
        // produce tablas EN LINEA (`{ a = 1 }`) donde el fichero escrito a
        // mano tiene secciones (`[a]`), asi que hay que reconocer las dos
        // formas. Sin esto, `[comandos]` se sustituia entera por una tabla
        // en linea y se perdian de golpe el comentario de la seccion y el
        // de cada atajo de dentro.
        if let (Some(toml_edit::Item::Table(d)), Some(o)) =
            (destino.get_mut(clave), como_tabla(valor))
        {
            fusionar(d, &o);
            continue;
        }
        // El adorno de la clave (sus comentarios y su sangria) va pegado a
        // la clave y no al valor, asi que asignar el valor los conserva
        // sin hacer nada mas.
        destino[clave] = valor.clone();
    }
}

/// Ve un elemento como tabla, venga como seccion o como tabla en linea.
fn como_tabla(item: &toml_edit::Item) -> Option<toml_edit::Table> {
    match item {
        toml_edit::Item::Table(t) => Some(t.clone()),
        toml_edit::Item::Value(toml_edit::Value::InlineTable(t)) => Some(t.clone().into_table()),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {

    #[test]
    fn la_barra_lateral_esta_oculta_de_serie_y_solo_manda_al_cambiar() {
        assert!(!Agente::default().barra_lateral);
        // Un fichero de antes, sin la clave, la deja oculta.
        let a: Agente = toml::from_str("encendido = true\nvoz = true").unwrap();
        assert!(!a.barra_lateral);
        use BarraLateral::*;
        assert_eq!(barra_lateral_tras_lo_guardado(None, true), Abrir);
        assert_eq!(barra_lateral_tras_lo_guardado(Some(false), true), Abrir);
        assert_eq!(barra_lateral_tras_lo_guardado(Some(true), false), Cerrar);
        // Caso negativo: lo guardado sin cambiar no reabre lo cerrado a mano
        // ni cierra lo abierto con el atajo; apagada al arrancar, nada.
        assert_eq!(barra_lateral_tras_lo_guardado(Some(true), true), Dejar);
        assert_eq!(barra_lateral_tras_lo_guardado(Some(false), false), Dejar);
        assert_eq!(barra_lateral_tras_lo_guardado(None, false), Dejar);
    }
    use super::*;
    use std::fs;

    fn temporal(etiqueta: &str) -> Ubicacion {
        let dir = std::env::temp_dir().join(format!("pixpin-ajustes-{etiqueta}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Ubicacion::Instalado { raiz: dir }
    }

    /// Los idiomas del mundo (1-nov-2026): los ficheros de antes (`es`,
    /// `en`, `sistema`) se siguen leyendo igual, los nuevos se escriben con
    /// su etiqueta y cada uno vuelve a leerse como el mismo.
    #[test]
    fn el_idioma_de_antes_se_lee_igual_y_los_nuevos_ida_y_vuelta() {
        for (toml_viejo, esperado) in [
            ("idioma = \"es\"\n", PreferenciaIdioma::Espanol),
            ("idioma = \"en\"\n", PreferenciaIdioma::Ingles),
            ("idioma = \"sistema\"\n", PreferenciaIdioma::Sistema),
            ("", PreferenciaIdioma::Sistema),
            ("idioma = \"fr-FR\"\n", PreferenciaIdioma::Frances),
            ("idioma = \"zh\"\n", PreferenciaIdioma::ChinoSimplificado),
        ] {
            let a: Ajustes = toml::from_str(toml_viejo).unwrap();
            assert_eq!(a.idioma, esperado, "{toml_viejo:?}");
        }
        for p in PreferenciaIdioma::opciones() {
            let a = Ajustes {
                idioma: p,
                ..Ajustes::default()
            };
            let texto = toml::to_string(&a).unwrap();
            let vuelta: Ajustes = toml::from_str(&texto).unwrap();
            assert_eq!(vuelta.idioma, p);
            if let Some(i) = p.idioma() {
                assert_eq!(PreferenciaIdioma::de(i), p);
            }
        }
        assert_eq!(PreferenciaIdioma::opciones().count(), 15);
        // Lo que se escribe para es/en no cambia: un PixPin de antes lo lee.
        let a = Ajustes {
            idioma: PreferenciaIdioma::Espanol,
            ..Ajustes::default()
        };
        assert!(toml::to_string(&a).unwrap().contains("idioma = \"es\""));
        assert!(toml::from_str::<Ajustes>("idioma = \"klingon\"\n").is_err());
    }

    /// Las palabras de urgencia de las tareas (18-oct-2026): de fabrica las
    /// del parser, se guardan en `[tareas]` y el plugin de Flow las lee del
    /// fichero tal como lo escriben los dos guardados.
    #[test]
    fn las_palabras_de_urgencia_se_guardan_y_las_lee_flow() {
        let d = Ajustes::default();
        assert_eq!(
            d.tareas.palabras(),
            pindesk_frase::tarea::Palabras::preestablecidas()
        );
        let u = temporal("tareas-urgencia");
        let mut a = Ajustes::default();
        a.tareas.urgente = vec!["pronto".into(), "con \"comillas\"".into()];
        a.tareas.muy_urgente = vec![];
        guardar(&u, &a).unwrap();
        let texto = fs::read_to_string(u.fichero_ajustes()).unwrap();
        assert_eq!(
            pindesk_frase::tarea::Palabras::de_toml(&texto),
            a.tareas.palabras()
        );
        assert_eq!(cargar(&u).unwrap().tareas, a.tareas);
        a.tareas.muy_urgente = vec!["ya".into()];
        guardar_conservando(&u, &a).unwrap();
        let texto = fs::read_to_string(u.fichero_ajustes()).unwrap();
        assert_eq!(
            pindesk_frase::tarea::Palabras::de_toml(&texto),
            a.tareas.palabras()
        );
        // Un TOML de antes, sin `[tareas]`: las de fabrica.
        let viejo: Ajustes = toml::from_str("idioma = \"es\"\n").unwrap();
        assert_eq!(viejo.tareas, Tareas::default());
    }

    /// `[avisos]` (Android `e1d5905a`): de fabrica, la tarjeta y los avisos
    /// previos de 4 h, 1 h, 30 y 15 min; lo raro se lee limpio.
    #[test]
    fn los_avisos_de_las_tareas_de_fabrica_y_limpios() {
        let viejo: Ajustes = toml::from_str("idioma = \"es\"\n").unwrap();
        assert_eq!(viejo.avisos, Avisos::default());
        assert_eq!(viejo.avisos.nivel(), pindesk_frase::avisos::Nivel::Tarjeta);
        assert_eq!(viejo.avisos.antes(), [240, 60, 30, 15]);
        assert!(viejo.avisos.sonido && !viejo.avisos.sonar_con_no_molestar);
        let a: Ajustes =
            toml::from_str("[avisos]\npredeterminado = 3\nantelaciones = [5, 0, 120, 5]\n")
                .unwrap();
        assert_eq!(a.avisos.nivel(), pindesk_frase::avisos::Nivel::Escalonado);
        assert_eq!(a.avisos.antes(), [120, 5]);
        // Caso negativo: un nivel que no existe es el de fabrica.
        let raro: Ajustes = toml::from_str("[avisos]\npredeterminado = 9\n").unwrap();
        assert_eq!(raro.avisos.nivel(), pindesk_frase::avisos::Nivel::Tarjeta);
        let vuelta: Ajustes = toml::from_str(&toml::to_string(&a).unwrap()).unwrap();
        assert_eq!(vuelta.avisos, a.avisos);
    }

    /// `[integraciones]` (8-nov-2026): un TOML de antes no la trae y sale
    /// todo encendido salvo fijar lo de PixAgent; apagar una se guarda.
    #[test]
    fn las_integraciones_de_fabrica_y_apagadas() {
        let viejo: Ajustes = toml::from_str("idioma = \"es\"\n").unwrap();
        assert_eq!(viejo.integraciones, Integraciones::default());
        assert!(viejo.integraciones.pixagent && viejo.integraciones.lectura_veloz);
        assert!(!viejo.integraciones.pixagent_fijar);
        let a: Ajustes = toml::from_str("[integraciones]\npixagent = false\n").unwrap();
        assert!(!a.integraciones.pixagent);
        assert!(a.integraciones.lectura_veloz, "lo que no dice, de fabrica");
        let vuelta: Ajustes = toml::from_str(&toml::to_string(&a).unwrap()).unwrap();
        assert_eq!(vuelta.integraciones, a.integraciones);
    }

    /// `[integraciones] rustyfiles` (7-dic-2026): sin tocar no se escribe
    /// (vale «si esta instalado»); apagado o encendido a mano, se guarda.
    #[test]
    fn rustyfiles_sin_tocar_no_se_escribe_y_lo_elegido_se_guarda() {
        let viejo: Ajustes = toml::from_str("idioma = \"es\"\n").unwrap();
        assert_eq!(viejo.integraciones.rustyfiles, None);
        assert!(!toml::to_string(&viejo).unwrap().contains("rustyfiles"));
        for elegido in [false, true] {
            let mut a = viejo.clone();
            a.integraciones.rustyfiles = Some(elegido);
            let texto = toml::to_string(&a).unwrap();
            assert!(
                texto.contains(&format!("rustyfiles = {elegido}")),
                "{texto}"
            );
            let vuelta: Ajustes = toml::from_str(&texto).unwrap();
            assert_eq!(vuelta.integraciones.rustyfiles, Some(elegido));
        }
    }

    /// «Leer siempre las respuestas» se quito (17-oct-2026): un TOML que
    /// lo trae encendido (el del usuario) se sigue leyendo entero, y al
    /// guardar desaparece.
    #[test]
    fn el_viejo_leer_respuestas_se_lee_y_se_olvida() {
        let u = temporal("leer-respuestas");
        fs::write(
            u.fichero_ajustes(),
            "[asistente]
motor = \"claude\"
revisar_lo_dicho = true
leer_respuestas = true
",
        )
        .unwrap();
        let a = cargar(&u).unwrap();
        assert_eq!(a.asistente.motor, "claude");
        assert!(a.asistente.revisar_lo_dicho, "lo demas de la seccion sigue");
        guardar(&u, &a).unwrap();
        let texto = fs::read_to_string(u.fichero_ajustes()).unwrap();
        assert!(!texto.contains("leer_respuestas"), "{texto}");
    }

    /// Unos ajustes con TODO cambiado respecto a los de fabrica.
    ///
    /// Que no quede ni un campo en su valor por defecto es lo que hace
    /// util la prueba de ida y vuelta: si un campo se quedara sin
    /// guardar, volveria a su valor por defecto y la comparacion no lo
    /// notaria si ese ya era su valor.
    fn todo_cambiado() -> Ajustes {
        let atajos = Atajos {
            copiar: Some("Ctrl+Shift+F9".parse().unwrap()),
            ..Atajos::default()
        };
        let mut comandos = std::collections::BTreeMap::new();
        comandos.insert("grabar-gif".to_string(), "Ctrl+Alt+G".to_string());
        Ajustes {
            idioma: PreferenciaIdioma::Ingles,
            atajos,
            comandos,
            carpeta_capturas: Some(PathBuf::from("C:/capturas")),
            formato_color: FormatoColor::Hsl,
            arranque_con_windows: true,
            limite_scroll_px: 12_345,
            gif: Gif {
                por_segundo: 25,
                retardo_s: 4,
            },
            ignorar_programas: vec!["juego.exe".into()],
            retardo_captura_s: 7,
            regiones: vec![crate::regiones::Region {
                nombre: "panel".into(),
                x: 1,
                y: 2,
                ancho: 300,
                alto: 200,
                atajo: Some("Ctrl+Alt+1".into()),
            }],
            enganche: pindesk_motor2d::enganche::Ajustes {
                activo: false,
                esquinas: false,
                medios: false,
                centros: false,
                radio_px: 20.0,
            },
            rendimiento: Rendimiento {
                nivel: PreferenciaNivel::Ligero,
                medir_fotogramas: true,
                ..Rendimiento::default()
            },
            capturas: Capturas {
                apilar_segundos: 25,
                icono_segundos: 3,
                pestana_bandeja: false,
                guardar_copiado: false,
                dias_caducidad: 30,
            },
            pdf: Pdf {
                aligerar_al_entrar: false,
                nivel: NivelPdf::Extremo,
                icono_de_tomar: IconoDeTomar::Estudiante,
                boton_de_tomar: false,
            },
            herramientas: crate::herramientas::Herramientas {
                apagadas: vec!["lazo".into(), "mosaico".into()],
                ..Default::default()
            },
            pinear: Pinear {
                palabras_propias: true,
                palabras: "reloj=TIMER
sorteito=RULETA"
                    .into(),
            },
            ..Ajustes::default()
        }
    }

    /// Las palabras propias sobreviven a cerrar y abrir PinDesk, y volver a
    /// las de fabrica tambien, aunque el guardado conserve lo que habia.
    #[test]
    fn las_palabras_propias_sobreviven_a_reiniciar_y_volver_a_fabrica_tambien() {
        let u = temporal("palabras");
        let mut a = Ajustes::default();
        assert_eq!(a.pinear.guardadas(), None, "de fabrica, las de fabrica");
        a.pinear = Pinear {
            palabras_propias: true,
            palabras: "reloj=TIMER".into(),
        };
        guardar_conservando(&u, &a).unwrap();
        let leidos = cargar(&u).unwrap();
        assert_eq!(leidos.pinear.guardadas(), Some("reloj=TIMER"));
        // «Ninguna» (vacia) es distinto de «las de fabrica».
        a.pinear.palabras.clear();
        guardar_conservando(&u, &a).unwrap();
        assert_eq!(cargar(&u).unwrap().pinear.guardadas(), Some(""));
        // De fabrica otra vez: la lista vieja puede quedarse escrita, pero
        // ya no manda.
        a.pinear = Pinear::default();
        guardar_conservando(&u, &a).unwrap();
        assert_eq!(cargar(&u).unwrap().pinear.guardadas(), None);
    }

    #[test]
    fn ningun_ajuste_se_queda_sin_guardar() {
        // La red de seguridad de `guardar_conservando`: como la fusion es
        // generica, anadir un ajuste nuevo NO deberia pedir tocarla. Esta
        // prueba lo comprueba de verdad, con todos los campos cambiados y
        // una vuelta completa por el disco.
        let u = temporal("conservando-todo");
        let esperado = todo_cambiado();
        guardar_conservando(&u, &esperado).unwrap();
        assert_eq!(cargar(&u).unwrap(), esperado);
    }

    #[test]
    fn guardar_no_se_lleva_por_delante_los_comentarios() {
        // Es la razon de ser de esta funcion. `guardar` a secas reescribe
        // el fichero de cero y borraria todo esto, que en el fichero real
        // del usuario es la mitad del contenido.
        let u = temporal("conservando-comentarios");
        let antes = "# Lo que explica el fichero entero.
\n                     limite_scroll_px = 100

\n                     # Lo que explica los comandos.
\n                     [comandos]
\n                     # Este captura y copia.
\n                     capturar-y-copiar = \"Ctrl+Alt+C\"
\n                     # Una clave que no conocemos, escrita a mano.
\n                     invento-del-usuario = \"Ctrl+F12\"
";
        fs::write(u.fichero_ajustes(), antes).unwrap();

        let mut a = cargar(&u).unwrap();
        a.limite_scroll_px = 999;
        guardar_conservando(&u, &a).unwrap();

        let despues = fs::read_to_string(u.fichero_ajustes()).unwrap();
        assert!(despues.contains("# Lo que explica el fichero entero."));
        assert!(despues.contains("# Lo que explica los comandos."));
        assert!(despues.contains("# Este captura y copia."));
        // Lo que el usuario escribio y nosotros no entendemos SE QUEDA:
        // borrarselo no es asunto nuestro.
        assert!(
            despues.contains("invento-del-usuario"),
            "se perdio una clave ajena:
{despues}"
        );
        // Y el valor si cambio.
        assert_eq!(cargar(&u).unwrap().limite_scroll_px, 999);
    }

    #[test]
    fn un_fichero_roto_no_impide_guardar() {
        // Caso negativo: quedarse sin poder guardar porque lo que habia
        // antes estaba mal escrito dejaria al usuario atrapado, sin manera
        // de arreglarlo desde el programa. Se empieza de cero y se guarda.
        let u = temporal("conservando-roto");
        fs::write(u.fichero_ajustes(), "esto no [[[ es TOML").unwrap();
        let a = Ajustes {
            limite_scroll_px: 42,
            ..Ajustes::default()
        };
        guardar_conservando(&u, &a).unwrap();
        assert_eq!(cargar(&u).unwrap().limite_scroll_px, 42);
    }

    #[test]
    fn una_clave_suelta_tras_una_seccion_no_es_del_nivel_de_arriba() {
        // Esto no prueba nuestro codigo, prueba TOML â y esta aqui porque
        // ya me costo un fallo en el fichero del usuario: puse
        // `ignorar_programas` DEBAJO de `[gif]`, y TOML lo leyo como
        // `gif.ignorar_programas`. Serde ignora lo que no conoce, asi que
        // el ajuste desaparecio sin una sola queja.
        //
        // Una clave de primer nivel tiene que ir ANTES de la primera
        // seccion. Si algun dia se genera este fichero desde codigo, esta
        // prueba dice por que el orden importa.
        let mal = "[gif]
por_segundo = 20
ignorar_programas = ['x.exe']
";
        let a: Ajustes = toml::from_str(mal).expect("carga igual, y ese es el problema");
        assert_eq!(a.gif.por_segundo, 20);
        assert!(
            a.ignorar_programas.is_empty(),
            "la clave se perdio dentro de [gif], como se esperaba"
        );
        // Puesta donde toca, si llega.
        let bien = "ignorar_programas = ['x.exe']
[gif]
por_segundo = 20
";
        let a: Ajustes = toml::from_str(bien).unwrap();
        assert_eq!(a.ignorar_programas, vec!["x.exe".to_string()]);
        assert_eq!(a.gif.por_segundo, 20);
    }

    #[test]
    fn lo_que_se_elige_al_grabar_vuelve_igual() {
        let u = temporal("gif");
        let mut a = Ajustes::default();
        assert_eq!(a.gif.por_segundo, 10);
        assert_eq!(a.gif.retardo_s, 0);
        a.gif.por_segundo = 25;
        a.gif.retardo_s = 3;
        guardar(&u, &a).unwrap();
        assert_eq!(cargar(&u).unwrap().gif, a.gif);
    }

    #[test]
    fn un_fichero_sin_la_seccion_de_grabar_sigue_valiendo() {
        // Caso negativo del que se rompe al anadir un ajuste: el fichero
        // de quien ya tenia la aplicacion no lleva la seccion nueva, y no
        // puede dejar de cargar por eso. Lo que falta toma su valor por
        // defecto y el resto se respeta.
        let u = temporal("gif-viejo");
        fs::write(
            u.fichero_ajustes(),
            "limite_scroll_px = 1234
arranque_con_windows = true
",
        )
        .unwrap();
        let a = cargar(&u).unwrap();
        assert_eq!(a.limite_scroll_px, 1234);
        assert!(a.arranque_con_windows);
        assert_eq!(a.gif, Gif::default());
    }

    #[test]
    fn los_valores_por_defecto_son_los_del_diseno() {
        let a = Ajustes::default();
        // Un solo atajo general (D140); lo demas va por gesto (Alt + boton)
        // y por la bandeja.
        assert_eq!(
            a.atajos.region.map(|r| r.to_string()).as_deref(),
            Some("Ctrl+Alt+X")
        );
        for otro in [
            a.atajos.copiar,
            a.atajos.scroll,
            a.atajos.cuentagotas,
            a.atajos.pin,
            a.atajos.portapapeles,
            a.atajos.anotar,
            a.atajos.anotar_congelada,
        ] {
            assert_eq!(otro, None, "ningun otro atajo de fabrica");
        }
        assert_eq!(a.idioma, PreferenciaIdioma::Sistema);
        assert_eq!(a.formato_color, FormatoColor::Hex);
        // Arranca con Windows de fabrica: lo pidio el usuario («que apenas
        // prendo se encienda la app»). Vive en la bandeja, asi que no se
        // pone delante de nadie; quien no lo quiera lo apaga en los ajustes.
        assert!(a.arranque_con_windows);
    }

    #[test]
    fn la_pila_de_capturas_y_la_bandeja_nacen_encendidas() {
        let a = Ajustes::default();
        assert_eq!(a.capturas.apilar_segundos, 10);
        assert_eq!(a.capturas.icono_segundos, 8);
        assert!(a.capturas.pestana_bandeja);
        assert!(a.capturas.guardar_copiado);
        // Un fichero de antes, sin las claves nuevas: encendidas.
        let viejo: Ajustes = toml::from_str("[capturas]\napilar_segundos = 25").unwrap();
        assert!(viejo.capturas.pestana_bandeja && viejo.capturas.guardar_copiado);
        // Caso negativo: apagadas a mano se quedan apagadas.
        let no: Ajustes =
            toml::from_str("[capturas]\npestana_bandeja = false\nguardar_copiado = false").unwrap();
        assert!(!no.capturas.pestana_bandeja && !no.capturas.guardar_copiado);
    }

    #[test]
    fn la_pila_se_lee_del_toml_y_se_apaga_entera_con_un_cero() {
        let a: Ajustes =
            toml::from_str("[capturas]\napilar_segundos = 25\nesquina = \"arriba-izquierda\"")
                .unwrap();
        // La `esquina` del recuadro de antes ya no se usa, pero se lee igual.
        assert_eq!(a.capturas.apilar_segundos, 25);
        // Lo que no se nombra conserva su valor de fabrica, como el resto.
        assert_eq!(a.capturas.icono_segundos, 8);

        // El interruptor de apagado: `0` y no un booleano aparte, porque «no
        // apilar» es exactamente «la ventana de apilado dura cero».
        let apagada: Ajustes = toml::from_str("[capturas]\napilar_segundos = 0").unwrap();
        assert_eq!(apagada.capturas.apilar_segundos, 0);

        // Y un fichero de antes de que esto existiera sigue abriendo con la
        // pila encendida: es la funcion nueva, no una migracion.
        let viejo: Ajustes = toml::from_str("limite_scroll_px = 100").unwrap();
        assert_eq!(viejo.capturas, Capturas::default());
    }

    #[test]
    fn las_capturas_caducan_a_los_siete_dias_y_un_fichero_viejo_sigue_igual() {
        assert_eq!(Ajustes::default().capturas.dias_caducidad, 7);
        // Un fichero de antes, con `[capturas]` pero sin la clave nueva.
        let viejo: Ajustes = toml::from_str("[capturas]\napilar_segundos = 25").unwrap();
        assert_eq!(viejo.capturas.dias_caducidad, 7);
        let a: Ajustes = toml::from_str("[capturas]\ndias_caducidad = 30").unwrap();
        assert_eq!(a.capturas.dias_caducidad, 30);
        // Caso negativo: cero no cae al de fabrica, es «no se va ninguna».
        let nunca: Ajustes = toml::from_str("[capturas]\ndias_caducidad = 0").unwrap();
        assert_eq!(nunca.capturas.dias_caducidad, 0);
    }

    #[test]
    fn la_esquina_del_recuadro_de_antes_ya_no_cuenta_ni_rompe() {
        // El recuadro de la esquina se fundio con la bandeja (13-dic-2026):
        // un TOML con cualquier `esquina` se sigue leyendo.
        let a: Ajustes = toml::from_str("[capturas]\nesquina = \"centro\"").unwrap();
        assert_eq!(a.capturas, Capturas::default());
        // Caso negativo: al guardar ya no se escribe.
        assert!(!toml::to_string(&a).unwrap().contains("esquina ="));
    }

    #[test]
    fn al_abrir_solo_los_pines_de_un_grupo_viene_encendido_y_se_guarda() {
        assert!(Ajustes::default().pines_al_abrir_solo_grupos);
        // Un fichero de antes, sin la clave: la regla nueva, encendida.
        let viejo: Ajustes = toml::from_str("vista_rapida = true\n").unwrap();
        assert!(viejo.pines_al_abrir_solo_grupos);
        let todos = Ajustes {
            pines_al_abrir_solo_grupos: false,
            ..Ajustes::default()
        };
        let texto = toml::to_string_pretty(&todos).unwrap();
        assert!(
            !toml::from_str::<Ajustes>(&texto)
                .unwrap()
                .pines_al_abrir_solo_grupos
        );
    }

    #[test]
    fn el_tema_cosmos_viene_apagado_se_guarda_y_un_fichero_viejo_lo_deja_apagado() {
        assert!(!Ajustes::default().tema_cosmos);
        let a = Ajustes {
            tema_cosmos: true,
            ..Default::default()
        };
        let texto = toml::to_string_pretty(&a).unwrap();
        assert!(toml::from_str::<Ajustes>(&texto).unwrap().tema_cosmos);
        // Caso negativo: un TOML de antes, sin la clave.
        let viejo: Ajustes = toml::from_str("arranque_con_windows = true\n").unwrap();
        assert!(!viejo.tema_cosmos);
    }

    #[test]
    fn el_color_del_tema_viene_de_siempre_se_guarda_y_lo_raro_es_el_de_siempre() {
        assert_eq!(Ajustes::default().color_tema, ColorTema::DeSiempre);
        let a = Ajustes {
            color_tema: ColorTema::VerdeAzulado,
            color_tema_ultimo: Some(ColorTema::VerdeAzulado),
            ..Default::default()
        };
        let texto = toml::to_string_pretty(&a).unwrap();
        assert!(texto.contains("color_tema = \"verde-azulado\""), "{texto}");
        let leido = toml::from_str::<Ajustes>(&texto).unwrap();
        assert_eq!(leido.color_tema, ColorTema::VerdeAzulado);
        assert_eq!(leido.color_tema_ultimo, Some(ColorTema::VerdeAzulado));
        // Un nombre que no se conoce (de una version futura), el de siempre;
        // y un fichero de antes, sin la clave, tambien.
        let raro: Ajustes = toml::from_str("color_tema = \"fucsia\"\n").unwrap();
        assert_eq!(raro.color_tema, ColorTema::DeSiempre);
        let viejo: Ajustes = toml::from_str("tema_cosmos = true\n").unwrap();
        assert_eq!(viejo.color_tema, ColorTema::DeSiempre);
    }

    #[test]
    fn el_aspecto_viene_en_sistema_se_guarda_y_lo_raro_es_sistema() {
        assert_eq!(Ajustes::default().modo_noche, ModoNoche::Sistema);
        for m in ModoNoche::TODOS {
            let a = Ajustes {
                modo_noche: m,
                ..Default::default()
            };
            let texto = toml::to_string_pretty(&a).unwrap();
            assert!(
                texto.contains(&format!("modo_noche = \"{}\"", m.nombre())),
                "{texto}"
            );
            assert_eq!(toml::from_str::<Ajustes>(&texto).unwrap().modo_noche, m);
        }
        // Un nombre de una version futura, o un fichero de antes: «Sistema».
        let raro: Ajustes = toml::from_str("modo_noche = \"cosmos\"\n").unwrap();
        assert_eq!(raro.modo_noche, ModoNoche::Sistema);
        let viejo: Ajustes = toml::from_str("tema_cosmos = true\n").unwrap();
        assert_eq!(viejo.modo_noche, ModoNoche::Sistema);
    }

    #[test]
    fn la_paleta_son_doce_colores_y_el_negro_toma_el_ultimo() {
        let semillas: std::collections::HashSet<u32> =
            ColorTema::paleta().filter_map(ColorTema::semilla).collect();
        assert_eq!(semillas.len(), 12, "doce, sin repetir");
        assert_eq!(
            ColorTema::Negro.semilla_con(Some(ColorTema::Verde), None),
            ColorTema::Verde.semilla()
        );
        assert_eq!(
            ColorTema::Negro.semilla_con(None, None),
            ColorTema::Grafito.semilla()
        );
        assert_eq!(
            ColorTema::DeSiempre.semilla_con(Some(ColorTema::Verde), None),
            None
        );
        assert_eq!(
            ColorTema::DeWindows.semilla_con(None, Some(0x0078D4)),
            Some(0x0078D4)
        );
        assert_eq!(ColorTema::DeWindows.semilla_con(None, None), None);
        for c in ColorTema::TODOS {
            assert_eq!(ColorTema::from(String::from(c)), c);
            assert!(c.clave().starts_with("color-tema-"));
        }
    }

    #[test]
    fn la_vista_principal_viene_en_el_chat_y_mesa_se_guarda() {
        assert_eq!(Ajustes::default().vista_principal, VistaPrincipal::Chat);
        let a = Ajustes {
            vista_principal: VistaPrincipal::Mesa,
            ..Default::default()
        };
        let texto = toml::to_string_pretty(&a).unwrap();
        assert!(texto.contains("vista_principal = \"mesa\""), "{texto}");
        assert_eq!(
            toml::from_str::<Ajustes>(&texto).unwrap().vista_principal,
            VistaPrincipal::Mesa
        );
        let viejo: Ajustes = toml::from_str("tema_cosmos = true\n").unwrap();
        assert_eq!(viejo.vista_principal, VistaPrincipal::Chat);
    }

    #[test]
    fn el_estilo_de_color_viene_clasico_y_aurora_se_guarda() {
        assert_eq!(Ajustes::default().estilo_color, EstiloColor::Clasico);
        let a = Ajustes {
            estilo_color: EstiloColor::Aurora,
            ..Default::default()
        };
        let texto = toml::to_string_pretty(&a).unwrap();
        assert!(texto.contains("estilo_color = \"aurora\""), "{texto}");
        assert_eq!(
            toml::from_str::<Ajustes>(&texto).unwrap().estilo_color,
            EstiloColor::Aurora
        );
        // Caso negativo: un TOML de antes, sin la clave, sigue con el de siempre.
        let viejo: Ajustes = toml::from_str("tema_cosmos = true\n").unwrap();
        assert_eq!(viejo.estilo_color, EstiloColor::Clasico);
    }

    #[test]
    fn sobrevive_la_ida_y_vuelta_por_toml() {
        let original = Ajustes {
            idioma: PreferenciaIdioma::Ingles,
            arranque_con_windows: true,
            atajos: Atajos {
                region: Some("Ctrl+Shift+F1".parse().unwrap()),
                ..Default::default()
            },
            ..Default::default()
        };

        let texto = toml::to_string_pretty(&original).unwrap();
        let vuelta: Ajustes = toml::from_str(&texto).unwrap();

        assert_eq!(original, vuelta);
    }

    #[test]
    fn si_no_hay_fichero_se_usan_los_valores_por_defecto() {
        let u = temporal("sin-fichero");
        let a = cargar(&u).unwrap();
        assert_eq!(a, Ajustes::default());
    }

    #[test]
    fn un_fichero_a_medias_completa_con_los_valores_por_defecto() {
        // Es el caso real de un usuario que edita el TOML a mano y solo
        // escribe lo que quiere cambiar. No debe romper nada.
        let u = temporal("parcial");
        fs::write(u.fichero_ajustes(), "arranque_con_windows = true\n").unwrap();

        let a = cargar(&u).unwrap();

        assert!(a.arranque_con_windows);
        assert_eq!(a.atajos, Atajos::default());
    }

    /// **La automatica, encendida salvo que el usuario la apague**
    /// (27-oct-2026, guia de Android §5): sin nada guardado —instalacion
    /// nueva o un fichero de antes, con o sin `[sincro]`— vale `true`, para
    /// los aparatos y para las personas de los chats compartidos; un `false`
    /// escrito a mano se respeta y sobrevive a guardar.
    #[test]
    fn la_automatica_sin_guardar_esta_encendida_y_apagada_a_mano_se_respeta() {
        assert!(Ajustes::default().sincro.automatica);
        let viejo: Ajustes = toml::from_str("idioma = \"es\"\n").unwrap();
        assert!(viejo.sincro.automatica, "sin [sincro]");
        let viejo: Ajustes = toml::from_str("[sincro]\npresencia = true\n").unwrap();
        assert!(viejo.sincro.automatica, "con [sincro] pero sin la clave");
        let u = temporal("automatica-apagada");
        fs::write(u.fichero_ajustes(), "[sincro]\nautomatica = false\n").unwrap();
        let a = cargar(&u).unwrap();
        assert!(!a.sincro.automatica, "caso negativo: la apago el usuario");
        guardar(&u, &a).unwrap();
        assert!(!cargar(&u).unwrap().sincro.automatica);
    }

    #[test]
    fn las_claves_desconocidas_se_ignoran() {
        // Compatibilidad hacia atras: un fichero escrito por una version mas
        // nueva no debe impedir que arranque una version mas vieja.
        let u = temporal("desconocidas");
        fs::write(
            u.fichero_ajustes(),
            "arranque_con_windows = true\nfuncion_del_futuro = 42\n",
        )
        .unwrap();

        let a = cargar(&u).unwrap();

        assert!(a.arranque_con_windows);
    }

    #[test]
    fn un_atajo_invalido_da_error_con_mensaje_util() {
        let u = temporal("atajo-malo");
        fs::write(u.fichero_ajustes(), "[atajos]\nregion = \"NoEsUnAtajo\"\n").unwrap();

        let e = cargar(&u).unwrap_err();

        assert!(
            e.to_string().contains("NoEsUnAtajo"),
            "el error debe decir que valor concreto esta mal, dijo: {e}"
        );
    }

    #[test]
    fn el_repintado_parcial_va_encendido_de_fabrica() {
        let viejo: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert!(viejo.rendimiento.repintado_parcial);
        let a: Ajustes = toml::from_str("[rendimiento]\nrepintado_parcial = false").unwrap();
        assert!(
            !a.rendimiento.repintado_parcial,
            "caso negativo: se puede apagar"
        );
    }

    #[test]
    fn la_inercia_de_los_planos_viene_encendida_y_se_apaga() {
        assert!(Ajustes::default().rendimiento.inercia_planos);
        // Un fichero de antes, sin la clave: encendida.
        let viejo: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert!(viejo.rendimiento.inercia_planos);
        let a: Ajustes = toml::from_str("[rendimiento]\ninercia_planos = false").unwrap();
        assert!(
            !a.rendimiento.inercia_planos,
            "caso negativo: se puede apagar"
        );
    }

    #[test]
    fn el_ahorro_de_energia_se_lee_y_por_defecto_es_auto() {
        // Las optimizaciones con nombre: de fabrica automaticas y con aviso.
        let d = Ajustes::default();
        assert_eq!(d.rendimiento.optimizaciones.de("detalle"), Eleccion::Auto);
        assert!(d.rendimiento.avisar_si_va_lento);
        let a: Ajustes = toml::from_str(
            "[rendimiento]\navisar_si_va_lento = false\n[rendimiento.optimizaciones]\ndetalle = \"si\"\nimagenes = \"no\"",
        )
        .unwrap();
        assert_eq!(a.rendimiento.optimizaciones.detalle, Eleccion::Si);
        assert_eq!(a.rendimiento.optimizaciones.de("imagenes"), Eleccion::No);
        assert!(!a.rendimiento.avisar_si_va_lento);
        let mut o = Optimizaciones::default();
        o.poner("rueda", Eleccion::Si);
        o.poner("no-existe", Eleccion::No);
        assert_eq!((o.rueda, o.de("no-existe")), (Eleccion::Si, Eleccion::Auto));
        // «PDF: dibujo ligero» (Android `rendimiento_pdf_ligero`): de
        // fabrica automatico, y se lee y se pone por su id.
        assert_eq!(
            d.rendimiento.optimizaciones.de("pdf-ligero"),
            Eleccion::Auto
        );
        o.poner("pdf-ligero", Eleccion::No);
        assert_eq!(o.pdf_ligero, Eleccion::No);
        let a: Ajustes =
            toml::from_str("[rendimiento.optimizaciones]\npdf_ligero = \"si\"").unwrap();
        assert_eq!(a.rendimiento.optimizaciones.de("pdf-ligero"), Eleccion::Si);
        let a: Ajustes = toml::from_str("[rendimiento]\nahorro = \"siempre\"").unwrap();
        assert_eq!(a.rendimiento.ahorro, PreferenciaAhorro::Siempre);
        let a: Ajustes = toml::from_str("[rendimiento]\nahorro = \"nunca\"").unwrap();
        assert_eq!(a.rendimiento.ahorro, PreferenciaAhorro::Nunca);
        // Un fichero de antes, sin la linea: automatico.
        let viejo: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert_eq!(viejo.rendimiento.ahorro, PreferenciaAhorro::Auto);
        // Caso negativo: un valor que no existe no se acepta.
        assert!(toml::from_str::<Ajustes>("[rendimiento]\nahorro = \"turbo\"").is_err());
        // Y de ida y vuelta.
        let mut a = Ajustes::default();
        a.rendimiento.ahorro = PreferenciaAhorro::Nunca;
        let texto = toml::to_string(&a).unwrap();
        let b: Ajustes = toml::from_str(&texto).unwrap();
        assert_eq!(b.rendimiento.ahorro, PreferenciaAhorro::Nunca);
    }

    #[test]
    fn el_nivel_de_rendimiento_se_lee_y_por_defecto_es_auto() {
        let ajustes: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert_eq!(ajustes.rendimiento.nivel, PreferenciaNivel::Ligero);
        // Un fichero sin la seccion conserva el valor por defecto: la regla
        // de "todo campo que falte se rellena" tambien vale para secciones.
        let vacios: Ajustes = toml::from_str("").unwrap();
        assert_eq!(vacios.rendimiento.nivel, PreferenciaNivel::Auto);
    }

    #[test]
    fn la_tinta_nace_como_siempre_y_el_toml_la_puede_poner_natural() {
        // Lo que no se escribe no cambia el trazo: un fichero sin `[tinta]`
        // tiene que dar exactamente el lapiz de antes.
        let vacios: Ajustes = toml::from_str("").unwrap();
        assert_eq!(vacios.tinta.suavizado, Suavizado::Excalidraw);
        assert_eq!(vacios.tinta.corte_minimo, None);

        let a: Ajustes = toml::from_str("[tinta]\nsuavizado = \"natural\"\nbeta = 0.05").unwrap();
        assert_eq!(a.tinta.suavizado, Suavizado::Natural);
        assert_eq!(a.tinta.beta, Some(0.05));
        // Lo que no se nombra sigue en `None`, que significa «el valor
        // conservador del motor», no cero.
        assert_eq!(a.tinta.corte_minimo, None);
    }

    #[test]
    fn un_suavizado_desconocido_da_error_en_vez_de_adivinar() {
        // Caso negativo: si "suabe" pasara por bueno, el usuario creeria
        // haber encendido algo que no esta pasando.
        assert!(toml::from_str::<Ajustes>("[tinta]\nsuavizado = \"suabe\"").is_err());
    }

    #[test]
    fn un_nivel_desconocido_da_error_en_vez_de_adivinar() {
        // Caso negativo: "turbo" no existe. Adivinar seria peor que fallar,
        // porque el usuario cree haber forzado algo que no esta pasando.
        let resultado = toml::from_str::<Ajustes>("[rendimiento]\nnivel = \"turbo\"");
        assert!(resultado.is_err());
    }

    #[test]
    fn medir_fotogramas_se_lee_y_por_defecto_esta_apagado() {
        let a: Ajustes = toml::from_str("[rendimiento]\nmedir_fotogramas = true").unwrap();
        assert!(a.rendimiento.medir_fotogramas);
        assert_eq!(
            a.rendimiento.nivel,
            PreferenciaNivel::Auto,
            "lo que no se nombra conserva su valor"
        );
        // Caso negativo: un fichero de antes no tiene la clave y no mide nada.
        let viejo: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert!(!viejo.rendimiento.medir_fotogramas);
    }

    #[test]
    fn el_ritmo_y_el_paneo_por_composicion_se_leen_del_toml() {
        // Las dos palancas de la tarea A3/B1: una regresion se apaga con una
        // linea del fichero, sin volver a compilar.
        let a: Ajustes =
            toml::from_str("[rendimiento]\nritmo = true\npaneo_por_composicion = false").unwrap();
        assert!(a.rendimiento.ritmo);
        assert!(!a.rendimiento.paneo_por_composicion);
    }

    #[test]
    fn un_fichero_viejo_no_enciende_el_ritmo_pero_si_el_paneo_por_composicion() {
        // Caso negativo: el ritmo cambia CUANDO se pinta, asi que nace
        // apagado; el paneo por composicion solo cambia COMO se mueve lo ya
        // pintado y es la mejora que se viene a dar, asi que nace encendido.
        let viejo: Ajustes = toml::from_str("[rendimiento]\nnivel = \"ligero\"").unwrap();
        assert!(!viejo.rendimiento.ritmo);
        assert!(viejo.rendimiento.paneo_por_composicion);
    }

    #[test]
    fn guardar_crea_el_directorio_si_no_existe() {
        let dir = std::env::temp_dir().join("pixpin-ajustes-crear/anidado");
        let _ = fs::remove_dir_all(dir.parent().unwrap());
        let u = Ubicacion::Instalado { raiz: dir.clone() };

        guardar(&u, &Ajustes::default()).unwrap();

        assert!(u.fichero_ajustes().is_file());
        assert_eq!(cargar(&u).unwrap(), Ajustes::default());
    }

    #[test]
    fn los_ajustes_del_iman_van_y_vuelven() {
        let mut a = Ajustes::default();
        a.enganche.centros = false;
        a.enganche.radio_px = 20.0;

        let texto = toml::to_string(&a).expect("serializa");
        let vuelta: Ajustes = toml::from_str(&texto).expect("deserializa");

        assert!(!vuelta.enganche.centros);
        assert_eq!(vuelta.enganche.radio_px, 20.0);
        assert!(vuelta.enganche.activo, "lo no tocado conserva su valor");
    }

    #[test]
    fn un_fichero_viejo_sin_iman_sigue_abriendo() {
        // Nadie tiene la seccion `[enganche]` en su fichero todavia. Si
        // faltar la rompiera, la actualizacion le borraria los ajustes.
        // El TOML de abajo se parece a un fichero real de hoy -claves
        // sueltas, `[atajos]`, `[comandos]`, `[gif]`, `[rendimiento]` y una
        // tabla repetible `[[regiones]]`- y no a un minimo artificial que
        // no ejercite el caso.
        let viejo = "arranque_con_windows = true
limite_scroll_px = 20000
retardo_captura_s = 5
abrir_con = true

[atajos]
copiar = \"Ctrl+Alt+C\"
scroll = \"Ctrl+Alt+S\"
pin = \"Ctrl+Alt+F\"
portapapeles = \"Ctrl+Alt+V\"
anotar = \"Ctrl+Alt+A\"

[comandos]
capturar-y-copiar = \"Ctrl+Alt+C\"

[gif]
por_segundo = 15
retardo_s = 2

[rendimiento]
nivel = \"auto\"

[[regiones]]
nombre = \"panel\"
x = 1
y = 2
ancho = 300
alto = 200
";
        let a: Ajustes = toml::from_str(viejo).expect("un fichero viejo tiene que abrir");
        assert!(a.enganche.activo, "el iman nace encendido");
        assert_eq!(a.enganche.radio_px, 14.0);
        // Y el resto del fichero viejo se sigue leyendo tal cual.
        assert_eq!(a.limite_scroll_px, 20000);
        assert_eq!(a.regiones.len(), 1);
    }

    #[test]
    fn el_iman_sobrevive_la_ida_y_vuelta_con_regiones_de_por_medio() {
        // Esta prueba fija un supuesto del que dependemos sin haberlo
        // escrito en ningun sitio: que `toml` coloca las TABLAS (una
        // seccion `[tabla]`, o una tabla repetible `[[tabla]]`) despues de
        // las claves sueltas del fichero de salida, sin importar en que
        // orden aparecen los campos en el struct de Rust. Por eso
        // `abrir_con` (booleano suelto) y `enganche` (tabla) pueden
        // convivir con `regiones` (tabla repetible) sin que el fichero
        // salga invalido, aunque `abrir_con` y `enganche` esten declarados
        // DESPUES de `regiones` en el struct `Ajustes`.
        //
        // Las otras pruebas de ida-y-vuelta no lo cubren: las de `toml`
        // puro (`sobrevive_la_ida_y_vuelta_por_toml`,
        // `los_ajustes_del_iman_van_y_vuelven`) parten de `regiones`
        // vacio, y la que si tiene `regiones` poblado
        // (`ningun_ajuste_se_queda_sin_guardar`) pasa por
        // `guardar_conservando` -> `toml_edit` -> `fusionar`, que asigna
        // por nombre de clave y no tiene la restriccion de orden que aqui
        // se comprueba. Esta prueba usa `toml::to_string_pretty` sobre el
        // struct entero, que es lo que hace `guardar()`.
        let original = Ajustes {
            regiones: vec![crate::regiones::Region {
                nombre: "panel".into(),
                x: 1,
                y: 2,
                ancho: 300,
                alto: 200,
                atajo: Some("Ctrl+Alt+1".into()),
            }],
            enganche: pindesk_motor2d::enganche::Ajustes {
                activo: false,
                esquinas: false,
                medios: false,
                centros: false,
                radio_px: 20.0,
            },
            ..Ajustes::default()
        };

        let texto = toml::to_string_pretty(&original).expect("serializa");
        let vuelta: Ajustes = toml::from_str(&texto).expect("un fichero valido tiene que releerse");

        assert_eq!(
            vuelta.regiones, original.regiones,
            "las regiones sobreviven a la ida y vuelta:\n{texto}"
        );
        assert_eq!(
            vuelta.enganche, original.enganche,
            "el iman sobrevive a la ida y vuelta con regiones de por medio:\n{texto}"
        );
    }

    #[test]
    fn las_guias_al_mover_nacen_apagadas_y_sobreviven_a_guardar_y_leer() {
        // De fabrica, mover no ajusta a nada: es lo que se pidio.
        let a = Ajustes::default();
        assert!(!a.guias.activo);
        assert!(a.enganche.activo, "y no tienen que ver con el iman");
        // Un fichero de antes, sin `[guias]`, se lee con ellas apagadas.
        let viejo: Ajustes = toml::from_str("[enganche]\nactivo = true\n").expect("se lee");
        assert!(!viejo.guias.activo);
        assert_eq!(viejo.guias.umbral_px, 6.0);
        // Encendidas, con regiones y el iman de por medio (tablas las tres).
        let original = Ajustes {
            regiones: vec![crate::regiones::Region {
                nombre: "panel".into(),
                x: 1,
                y: 2,
                ancho: 300,
                alto: 200,
                atajo: None,
            }],
            guias: pindesk_motor2d::guias_alineacion::AjustesGuias {
                activo: true,
                umbral_px: 8.0,
            },
            ..Ajustes::default()
        };
        let texto = toml::to_string_pretty(&original).expect("serializa");
        assert!(texto.contains("[guias]"), "{texto}");
        let vuelta: Ajustes = toml::from_str(&texto).expect("se relee");
        assert_eq!(vuelta.guias, original.guias);
        assert_eq!(vuelta.enganche, original.enganche);
    }

    #[test]
    fn arrastrar_predice_de_fabrica_y_sobrevive_a_guardar_y_leer() {
        let a = Ajustes::default();
        assert!(a.arrastre.predecir);
        assert!(!a.arrastre.cursor_dibujado);
        // Un fichero de antes, sin `[arrastre]`, se lee con lo de fabrica.
        let viejo: Ajustes = toml::from_str("[guias]\nactivo = true\n").expect("se lee");
        assert_eq!(viejo.arrastre, a.arrastre);
        // Cambiados, con otras tablas de por medio.
        let original = Ajustes {
            arrastre: pindesk_motor2d::prediccion_arrastre::AjustesArrastre {
                predecir: false,
                cursor_dibujado: true,
            },
            guias: pindesk_motor2d::guias_alineacion::AjustesGuias {
                activo: true,
                umbral_px: 8.0,
            },
            ..Ajustes::default()
        };
        let texto = toml::to_string_pretty(&original).expect("serializa");
        assert!(texto.contains("[arrastre]"), "{texto}");
        let vuelta: Ajustes = toml::from_str(&texto).expect("se relee");
        assert_eq!(vuelta.arrastre, original.arrastre);
        assert_eq!(vuelta.guias, original.guias);
    }

    #[test]
    fn la_llamada_entiende_dos_idiomas_de_fabrica_y_se_puede_quitar() {
        assert!(Ajustes::default().llamada.dos_idiomas);
        // Un fichero de antes (sin la clave) se queda con el de fabrica.
        let a: Ajustes = toml::from_str("[llamada]\nmuletillas = false\n").unwrap();
        assert!(a.llamada.dos_idiomas);
        let b: Ajustes = toml::from_str("[llamada]\ndos_idiomas = false\n").unwrap();
        assert!(!b.llamada.dos_idiomas);
    }

    #[test]
    fn la_voz_viene_sin_segundo_idioma_y_cada_trozo_como_se_dijo() {
        let a: Ajustes = toml::from_str("").unwrap();
        assert_eq!(a.voz.segundo_idioma, "");
        assert_eq!(a.voz.modo_de_idiomas, ModoDeIdiomas::CadaUno);
        assert_eq!(a.voz.motor, MotorDeVoz::Whisper, "de fabrica, Whisper");
    }

    #[test]
    fn el_motor_de_voz_se_escribe_y_se_lee() {
        let a: Ajustes = toml::from_str("[voz]\nmotor = \"qwen3\"\n").unwrap();
        assert_eq!(a.voz.motor, MotorDeVoz::Qwen3);
        let texto = toml::to_string(&a).unwrap();
        assert!(texto.contains("motor = \"qwen3\""), "{texto}");
        let b: Ajustes = toml::from_str(&texto).unwrap();
        assert_eq!(b.voz, a.voz);
        // Unos ajustes de antes (sin `motor`) siguen con Whisper.
        let c: Ajustes = toml::from_str("[voz]\nsegundo_idioma = \"en\"\n").unwrap();
        assert_eq!(c.voz.motor, MotorDeVoz::Whisper);
    }

    #[test]
    fn el_motor_de_antes_pasa_una_vez_a_la_gama() {
        // Qwen3-ASR para las notas: gama alta si cabe.
        let mut a: Ajustes = toml::from_str("[voz]\nmotor = \"qwen3\"\n").unwrap();
        assert!(a.migrar_motor_de_voz(true));
        assert_eq!(a.voz.gama, "alta");
        assert_eq!(a.voz.motor, MotorDeVoz::Whisper);
        // Leido otra vez de lo escrito: ya no se migra.
        let texto = toml::to_string(&a).unwrap();
        assert!(texto.contains("gama = \"alta\""), "{texto}");
        let mut b: Ajustes = toml::from_str(&texto).unwrap();
        assert!(!b.migrar_motor_de_voz(true));
        assert_eq!(b.voz.gama, "alta");
        // Sin sitio para Qwen3-ASR: sin elegir (vale la recomendada).
        let mut c: Ajustes = toml::from_str("[voz]\nmotor = \"qwen3\"\n").unwrap();
        assert!(c.migrar_motor_de_voz(false));
        assert_eq!(c.voz.gama, "");
        // Lo elegido ya no se pisa.
        let mut d: Ajustes = toml::from_str("[voz]\nmotor = \"qwen3\"\ngama = \"baja\"\n").unwrap();
        d.migrar_motor_de_voz(true);
        assert_eq!(d.voz.gama, "baja");
        // Vosk en vivo ya no es una eleccion: se quita sin tocar la gama.
        let mut e: Ajustes = toml::from_str("[voz]\nen_vivo = \"vosk\"\n").unwrap();
        assert!(e.migrar_motor_de_voz(true));
        assert_eq!(e.voz.en_vivo, MotorEnVivo::Sistema);
        assert_eq!(e.voz.gama, "");
        // Unos ajustes nuevos no cambian.
        assert!(!Ajustes::default().migrar_motor_de_voz(true));
    }

    #[test]
    fn el_modo_de_idiomas_se_escribe_con_las_palabras_del_movil() {
        let a: Ajustes =
            toml::from_str("[voz]\nsegundo_idioma = \"en\"\nmodo_de_idiomas = \"todo_en_uno\"\n")
                .unwrap();
        assert_eq!(a.voz.segundo_idioma, "en");
        assert_eq!(a.voz.modo_de_idiomas, ModoDeIdiomas::TodoEnUno);
        let texto = toml::to_string(&a).unwrap();
        assert!(
            texto.contains("modo_de_idiomas = \"todo_en_uno\""),
            "{texto}"
        );
        // Caso negativo: una palabra que no es del movil no se acepta callada.
        assert!(toml::from_str::<Ajustes>("[voz]\nmodo_de_idiomas = \"mezcla\"\n").is_err());
    }

    #[test]
    fn aligerar_los_pdf_viene_encendido_y_en_equilibrado_como_en_el_movil() {
        let a: Ajustes = toml::from_str("").unwrap();
        assert!(a.pdf.aligerar_al_entrar);
        assert_eq!(a.pdf.nivel, NivelPdf::Equilibrado);
    }

    #[test]
    fn el_nivel_del_pdf_se_lee_con_su_nombre_o_con_el_de_pdfsqueeze() {
        let a: Ajustes = toml::from_str("[pdf]\nnivel = \"pequeno\"\n").unwrap();
        assert_eq!(a.pdf.nivel, NivelPdf::Pequeno);
        assert!(
            a.pdf.aligerar_al_entrar,
            "lo que no se escribe sigue de fabrica"
        );
        let b: Ajustes =
            toml::from_str("[pdf]\nnivel = \"lossless\"\naligerar_al_entrar = false\n").unwrap();
        assert_eq!(b.pdf.nivel, NivelPdf::SinPerdida);
        assert!(!b.pdf.aligerar_al_entrar);
        // Caso negativo: un nivel que no existe es un error, no un nivel
        // cualquiera en silencio.
        assert!(toml::from_str::<Ajustes>("[pdf]\nnivel = \"maximo\"\n").is_err());
    }

    #[test]
    fn el_ajuste_del_pdf_va_y_vuelve_por_el_fichero() {
        let donde = temporal("pdf");
        let a = Ajustes {
            pdf: Pdf {
                aligerar_al_entrar: false,
                nivel: NivelPdf::SinPerdida,
                icono_de_tomar: IconoDeTomar::Cirujano,
                boton_de_tomar: false,
            },
            ..Ajustes::default()
        };
        guardar_conservando(&donde, &a).unwrap();
        let texto = fs::read_to_string(donde.fichero_ajustes()).unwrap();
        assert!(texto.contains("sin-perdida"), "{texto}");
        assert_eq!(cargar(&donde).unwrap().pdf, a.pdf);
    }

    #[test]
    fn el_dibujo_de_tomar_es_el_ladron_de_fabrica_y_va_y_vuelve_con_el_nombre_del_movil() {
        // De fabrica, el ladron (Android `IconoDeTomar.DE_FABRICA`).
        let a: Ajustes = toml::from_str("").unwrap();
        assert_eq!(a.pdf.icono_de_tomar, IconoDeTomar::Ladron);
        let b: Ajustes = toml::from_str("[pdf]\nicono_de_tomar = \"cirujano\"\n").unwrap();
        assert_eq!(b.pdf.icono_de_tomar, IconoDeTomar::Cirujano);
        let texto = toml::to_string(&b).unwrap();
        assert!(texto.contains("icono_de_tomar = \"cirujano\""), "{texto}");
        // Los tres, con su nombre y su texto, distintos.
        let ids: Vec<&str> = IconoDeTomar::TODOS.iter().map(|i| i.id()).collect();
        assert_eq!(ids, ["ladron", "cirujano", "estudiante"]);
        for i in IconoDeTomar::TODOS {
            assert_eq!(IconoDeTomar::de(i.id()), i);
            assert_eq!(IconoDeTomar::TODOS[i.indice()], i);
            assert!(i.clave_del_nombre().starts_with("tomar-icono-"));
        }
        // Caso negativo: uno desconocido (de una version mas nueva) es el de
        // fabrica, sin estropear el resto de los ajustes.
        let c: Ajustes =
            toml::from_str("[pdf]\nicono_de_tomar = \"pirata\"\nnivel = \"pequeno\"\n").unwrap();
        assert_eq!(c.pdf.icono_de_tomar, IconoDeTomar::DE_FABRICA);
        assert_eq!(c.pdf.nivel, NivelPdf::Pequeno);
    }

    #[test]
    fn el_boton_de_tomar_esta_puesto_de_fabrica_y_en_ficheros_viejos() {
        // De fabrica, puesto (Android `botonTomarEnVisores = true`).
        assert!(Ajustes::default().pdf.boton_de_tomar);
        // Un fichero de antes, sin la clave: sigue puesto, y lo demas de
        // `[pdf]` se respeta.
        let viejo: Ajustes =
            toml::from_str("[pdf]\nicono_de_tomar = \"cirujano\"\nnivel = \"pequeno\"\n").unwrap();
        assert!(viejo.pdf.boton_de_tomar);
        assert_eq!(viejo.pdf.icono_de_tomar, IconoDeTomar::Cirujano);
        // Quitado, va y vuelve por el fichero.
        let quitado: Ajustes = toml::from_str("[pdf]\nboton_de_tomar = false\n").unwrap();
        assert!(!quitado.pdf.boton_de_tomar);
        let texto = toml::to_string(&quitado).unwrap();
        assert!(texto.contains("boton_de_tomar = false"), "{texto}");
        // Caso negativo: un valor que no es si/no no se toma por bueno.
        assert!(toml::from_str::<Ajustes>("[pdf]\nboton_de_tomar = \"quiza\"\n").is_err());
    }

    #[test]
    fn el_motor_de_ocr_es_el_de_windows_de_fabrica_y_va_y_vuelve() {
        let a = Ajustes::default();
        assert_eq!(a.ocr.motor, MotorOcr::Windows);
        assert!(a.ocr.corregir);
        let b: Ajustes =
            toml::from_str("[ocr]\nmotor = \"indra\"\nvocabulario = \"E030, Arequipa\"\n").unwrap();
        assert_eq!(b.ocr.motor, MotorOcr::Indra);
        assert!(b.ocr.corregir, "lo que no se escribe sigue de fabrica");
        assert!(toml::from_str::<Ajustes>("[ocr]\nmotor = \"tesseract\"\n").is_err());
        let donde = temporal("ocr");
        let a = Ajustes {
            ocr: Ocr {
                motor: MotorOcr::Indra,
                corregir: false,
                vocabulario: "sismorresistente".into(),
            },
            ..Ajustes::default()
        };
        guardar_conservando(&donde, &a).unwrap();
        assert_eq!(cargar(&donde).unwrap().ocr, a.ocr);
    }
}
