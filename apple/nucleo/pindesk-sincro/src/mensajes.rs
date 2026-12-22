//! Lo que se dicen los dos aparatos, en JSON.
//!
//! Las mismas clases que `sincro/Protocolo.kt`. Dos reglas de kotlinx que hay
//! que respetar o el movil no entiende lo que llega:
//!
//! - `encodeDefaults = false`: **un campo con su valor por omision no se
//!   escribe**. Por eso aqui va `skip_serializing_if` en casi todo; escribir
//!   `"bytes": 0` donde Android no escribe nada cambia el JSON, y con el los
//!   resumenes que se calculan sobre texto.
//! - `ignoreUnknownKeys = true`: lo que no se conoce se ignora en vez de
//!   fallar, que es lo que permite que una version mas nueva del movil hable
//!   con una mas vieja de aqui.

use serde::{Deserialize, Serialize};

fn es_cero_i64(v: &i64) -> bool {
    *v == 0
}

fn es_cero_u32(v: &u32) -> bool {
    *v == 0
}

fn es_falso(v: &bool) -> bool {
    !*v
}

/// Un aparato del grupo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aparato {
    pub id: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letra: Option<String>,
    #[serde(skip_serializing_if = "es_cero_i64")]
    pub desde: i64,
    /// **Que es** (dic-2026, Android `Aparato.tipo`, opcional): `"movil"`,
    /// `"tableta"` o `"pc"` ([`crate::quitar_aparatos::TIPO_PC`]). Lo pone
    /// cada aparato en su ficha y viaja con ella; nulo no se escribe. Solo se
    /// ensena en la lista de «Aparatos del grupo».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<String>,
    /// Lo que traiga la ficha y aqui no se conozca (un campo que anada otro
    /// aparato mas nuevo): se guarda y se reenvia tal cual, para no perderlo
    /// al juntar los miembros.
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

/// **Un aparato que se quito del grupo** (dic-2026, Android `Baja`,
/// `sincro/QuitarAparatos.kt`). Viaja en el saludo ([`Hola::bajas`]) y se
/// guarda en la identidad para que **todos** los del grupo lo olviden y
/// nadie lo traiga de vuelta en su lista de miembros. Vale para el aparato
/// tal como estaba al quitarlo: si se empareja de nuevo, entra con un
/// `desde` mas nuevo que `cuando` y la baja ya no le toca
/// ([`crate::quitar_aparatos::le_toca`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Baja {
    /// El [`Aparato::id`] del quitado.
    pub id: String,
    /// Cuando se quito, en la hora del aparato que lo quito. Sin `skip`: en
    /// Kotlin no tiene valor por omision y se escribe siempre.
    pub cuando: i64,
    /// Quien lo quito (su id), para saberlo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub por: Option<String>,
}

/// El saludo: quien soy, quien mas hay, que hora tengo y que version hablo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Hola {
    pub yo: Aparato,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub miembros: Vec<Aparato>,
    /// El reloj del que saluda, en milisegundos. Con el se calcula cuanto va
    /// adelantado el otro, y esa correccion se usa en toda la fusion.
    #[serde(skip_serializing_if = "es_cero_i64")]
    pub reloj: i64,
    pub version: u32,
    /// Quien llega sin letra pide una.
    #[serde(skip_serializing_if = "es_falso")]
    pub unirme: bool,
    #[serde(skip_serializing_if = "es_cero_u32")]
    pub puerto: u32,
    /// **Lo que sabe hacer ademas del protocolo** (27-oct-2026, Android
    /// `Hola.capacidades`): ver [crate::CAPACIDADES]. Solo se usa lo que
    /// dicen **los dos** (la interseccion). Un PixPin de antes no lo manda y
    /// no lo lee: con el, todo va como siempre.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capacidades: Vec<String>,
    /// **La pidio el usuario a mano** (18-nov-2026, Android 0.236,
    /// `Hola.manual`, opcional): quien atiende no la corta por una manual
    /// suya y, si esta con una automatica, la hace ceder
    /// ([`crate::turno`]). Quien no lo conoce lo ignora.
    #[serde(skip_serializing_if = "es_falso")]
    pub manual: bool,
    /// (dic-2026, Android `Hola.bajas`, opcional) **Los aparatos quitados del
    /// grupo** ([`crate::quitar_aparatos`]): quien lo recibe los olvida
    /// tambien y corta sus saludos con [`QUITADO`]. Vacio no se escribe; un
    /// aparato de antes lo ignora.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bajas: Vec<Baja>,
    /// (13-dic-2026, Android `Hola.descarga`, opcional) **Lo que este
    /// aparato baja solo** por esta conexion ([`crate::ademanda`]). Solo con
    /// `ademanda1`; quien no lo conoce lo ignora.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descarga: Option<crate::ademanda::Politica>,
}

impl Default for Hola {
    fn default() -> Self {
        Hola {
            yo: Aparato::default(),
            miembros: Vec::new(),
            reloj: 0,
            // La version no lleva `skip`: se escribe siempre, porque es lo
            // unico que evita que dos versiones incompatibles se destrocen.
            version: crate::VERSION,
            unirme: false,
            puerto: 0,
            capacidades: Vec::new(),
            manual: false,
            bajas: Vec::new(),
            descarga: None,
        }
    }
}

/// Una conversacion del otro aparato, tal como la lista.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub id: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "es_cero_u32")]
    pub mensajes: u32,
    #[serde(skip_serializing_if = "es_cero_i64")]
    pub tocado: i64,
}

/// Una linea del inventario: lo justo para saber si algo cambio sin mandarlo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Apunte {
    /// La sena: el codigo unico del mensaje, o la ruta si es un archivo.
    pub sena: String,
    // Sin `skip`: en Kotlin `creado` y `tocado` no tienen valor por
    // omision, se escriben siempre y faltar uno tumba la respuesta entera.
    pub creado: i64,
    pub tocado: i64,
    /// SHA-256 de su forma canonica. Sin esto no se sabe si de verdad cambio,
    /// y se acabaria mandando todo cada vez.
    pub resumen: String,
    #[serde(skip_serializing_if = "es_falso")]
    pub borrado: bool,
    /// El codigo de chat (`47·K7Q2`), si lo tiene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    /// [crate::BORRADOS] (Android 0.245, solo en una marca de borrado y solo
    /// con quien dice la capacidad) **El testigo**: el resumen de lo que se
    /// borro. Ver `disco::Marca::visto`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visto: Option<String>,
    /// Quien lo borro: su id y su nombre de entonces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aparato: Option<String>,
    #[serde(rename = "deNombre", skip_serializing_if = "Option::is_none")]
    pub de_nombre: Option<String>,
    /// «Borrado para siempre»: fuera tambien de las papeleras.
    #[serde(skip_serializing_if = "es_falso")]
    pub fin: bool,
}

impl Apunte {
    /// Como lo ve quien no sabe de testigos (un PinDesk de antes): sin los
    /// campos nuevos (`Apunte.deAntes`).
    pub fn de_antes(&self) -> Apunte {
        Apunte {
            visto: None,
            aparato: None,
            de_nombre: None,
            fin: false,
            ..self.clone()
        }
    }
}

/// Un archivo del otro lado.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchivoInfo {
    pub ruta: String,
    /// Resumen de su forma canonica (los de texto) o de sus bytes.
    pub resumen: String,
    // Sin `skip`, como en el apunte: `bytes` y `tocado` no tienen valor por
    // omision en Kotlin y un archivo vacio los tiene a cero.
    pub bytes: i64,
    pub tocado: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub etiqueta: String,
    /// El resumen de los bytes tal cual, que es lo que se usaba antes de que
    /// los de texto se resumieran en forma canonica.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub crudo: String,
}

/// Lo acordado la ultima vez: que resumen tenia cada cosa cuando los dos
/// quedaron iguales.
///
/// Es lo que permite saber quien cambio que. Si los dos no recuerdan lo
/// mismo, se hace como la primera vez: juntar todo y no pisar nada. Vive en
/// `base` porque su sello depende del orden de sus mapas.
pub use crate::base::Base;

/// Que un proyecto se borro, y cuando.
///
/// Es una «lapida»: sin ella, borrar un proyecto aqui no se notaria alli, y
/// a la vuelta siguiente el otro aparato lo devolveria como si fuera nuevo.
/// Llego con la version 4 del protocolo (16-sep-2026).
///
/// Que la lapida gane o no se decide con la hora: si el otro toco el
/// proyecto DESPUES de que aqui se borrara, manda lo suyo y la lapida se
/// levanta. Borrar no puede pisar trabajo posterior de nadie.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LapidaDeChat {
    /// El id del chat, que es el del proyecto.
    pub chat: String,
    /// Cuando se borro, en milisegundos.
    pub cuando: i64,
    /// En que aparato se borro.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub aparato: String,
    /// (Android 0.245, [crate::BORRADOS]; todo opcional) **Que lapida es**,
    /// igual en todos los aparatos por los que pase: `<aparato>:<cuando>` de
    /// quien borro. Con ella se reconoce la que el usuario decidio no cumplir.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// El nombre de quien borro y el del proyecto, para decirlo.
    #[serde(rename = "deNombre", skip_serializing_if = "Option::is_none")]
    pub de_nombre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nombre: Option<String>,
    /// **El testigo**: la huella del proyecto tal como se borro
    /// (`disco::huella_de_vivos`). Si en otro aparato sale la misma, alli no
    /// se toco y se borra solo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visto: Option<String>,
}

/// Unos minutos de holgura para reconocer una lapida de antes (sin `id`)
/// por su hora, que llega pasada de un reloj a otro.
const HOLGURA_DE_LAPIDA: i64 = 5 * 60_000;

impl LapidaDeChat {
    /// **La misma lapida**, haya pasado por donde haya pasado
    /// (`LapidaDeChat.esLaMisma`). Las de antes (sin `id`), por chat y hora.
    pub fn es_la_misma(&self, o: &LapidaDeChat) -> bool {
        self.chat == o.chat
            && match (&self.id, &o.id) {
                (Some(a), Some(b)) => a == b,
                _ => (self.cuando - o.cuando).abs() < HOLGURA_DE_LAPIDA,
            }
    }

    /// Como la ve quien no sabe de testigos: solo chat, hora y aparato.
    pub fn de_antes(&self) -> LapidaDeChat {
        LapidaDeChat {
            chat: self.chat.clone(),
            cuando: self.cuando,
            aparato: self.aparato.clone(),
            ..Default::default()
        }
    }
}

/// Lo que pide quien conduce la sincronizacion.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Peticion {
    /// Que se pide: `hola`, `catalogo`, `lapidas`, `inventario`, `mensajes`,
    /// `aplicar`, `archivos`, `pon`, `parche`, `damecambios`, `dame`, `base`,
    /// `borrarchat`, `adios`.
    ///
    /// La galeria (`galeria`, `galeriajunta`, `damecaptura`, `poncaptura`)
    /// llego sin subir la version: quien no la conoce contesta «No sé qué
    /// es» y se sigue sin ella.
    ///
    /// `lapidas` y `borrarchat` son de la version 4. Al que no entiende un
    /// tipo se le muere la conversacion, asi que hay que contestarlos todos,
    /// aunque sea con una respuesta vacia.
    pub t: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hola: Option<Hola>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// Las rutas de `ademanda_copias` ([`crate::ademanda`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rutas: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub senas: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub poner: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub borrar: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proyecto: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta: Option<String>,
    #[serde(skip_serializing_if = "es_cero_i64")]
    pub bytes: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Base>,
    /// El parche viaja como CADENA con JSON dentro, no como objeto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parche: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desde: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumen: Option<String>,
    /// `compartidos`, `unirme`: la ficha de este aparato como persona de un
    /// chat compartido, como CADENA con JSON dentro (Android 13-oct-2026).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// `compartidos`, `miembros`: las listas de los chats compartidos, como
    /// CADENA con JSON dentro. Ver `compartidos`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compartidos: Option<String>,
    /// [crate::REANUDAR] — `dame`: mandame desde este byte (lo que ya tengo
    /// de esa version).
    #[serde(rename = "desdeByte", skip_serializing_if = "es_cero_i64")]
    pub desde_byte: i64,
    /// [crate::REANUDAR] — `pon`: contesta cuanto tienes ya antes de que
    /// salgan los trozos; `bytes` es el largo entero y `resumen` el del
    /// archivo entero.
    #[serde(skip_serializing_if = "es_falso")]
    pub reanudar: bool,
    /// [crate::DIARIO] — `base`: los dos lados quedaron identicos en este
    /// chat; apunta tu cursor.
    #[serde(skip_serializing_if = "es_falso")]
    pub entero: bool,
    /// [crate::BORRADOS] — `aplicar`: lo que se sabe de los borrados que van
    /// en `borrar` (quien, cuando en la hora de quien manda, su testigo) y
    /// marcas que el otro no tiene, para que las guarde.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marcas: Vec<crate::disco::Marca>,
    /// [crate::BORRADOS] — `aplicar`: marcas que perdieron contra algo vivo
    /// de quien responde: que lo avise.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avisos: Vec<crate::disco::Marca>,
    /// [crate::BORRADOS] — `borrarchat`, `levantar`: la lapida de la que se
    /// habla, entera.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lapida: Option<LapidaDeChat>,
    /// [crate::diferencias::CAPACIDAD] — `inventario`: «dame tus cambios
    /// desde tu numero», el cursor de quien responde como lo recuerda quien
    /// pide, con lo cambiado aqui en `senas`. En `base` con `entero`, el
    /// cursor que apunta quien dirige.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<i64>,
    /// `inventario` por diferencias: el sello de la base de quien pide.
    #[serde(rename = "selloDeBase", skip_serializing_if = "Option::is_none")]
    pub sello_de_base: Option<String>,
}

impl Peticion {
    /// Una peticion de solo tipo, que son la mayoria.
    pub fn de(t: &str) -> Peticion {
        Peticion {
            t: t.to_string(),
            ..Default::default()
        }
    }

    /// Una peticion sobre una conversacion.
    pub fn sobre(t: &str, chat: &str) -> Peticion {
        Peticion {
            t: t.to_string(),
            chat: Some(chat.to_string()),
            ..Default::default()
        }
    }
}

/// Lo que contesta el otro. `error` lleno significa que no se hizo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Respuesta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hola: Option<Hola>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chats: Vec<Chat>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apuntes: Vec<Apunte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proyecto: Option<String>,
    #[serde(rename = "selloDeBase", skip_serializing_if = "Option::is_none")]
    pub sello_de_base: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mensajes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub archivos: Vec<ArchivoInfo>,
    #[serde(skip_serializing_if = "es_cero_i64")]
    pub bytes: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumen: Option<String>,
    #[serde(skip_serializing_if = "es_falso")]
    pub saltado: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parche: Option<String>,
    #[serde(rename = "faltaBase", skip_serializing_if = "es_falso")]
    pub falta_base: bool,
    /// Los proyectos borrados aqui (version 4). Va vacia mientras este lado
    /// no borre nada, y entonces no viaja siquiera.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lapidas: Vec<LapidaDeChat>,
    /// `galeria`: las entradas de la galeria compartida, como CADENA con
    /// JSON dentro (igual que `parche`). Ver `galeria`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub galeria: Option<String>,
    /// `galeria`: las capturas que tiene de verdad. `figuras`: las figuras
    /// propias que tiene de verdad.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tengo: Vec<String>,
    /// `figuras`: su registro de figuras propias, como CADENA con JSON
    /// dentro. Ver `figuras`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figuras: Option<String>,
    /// `compartidos`, `unirme`: la ficha de este aparato como persona de un
    /// chat compartido, como CADENA con JSON dentro (Android 13-oct-2026).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// `compartidos`, `miembros`: las listas de los chats compartidos, como
    /// CADENA con JSON dentro. Ver `compartidos`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compartidos: Option<String>,
    /// [crate::REANUDAR] — `dame`, `pon`: desde que byte van los trozos (lo
    /// que quien recibe ya tenia).
    #[serde(rename = "desdeByte", skip_serializing_if = "es_cero_i64")]
    pub desde_byte: i64,
    /// [crate::DIARIO] — `novedades`: los chats que siguen **exactamente**
    /// como quedaron la ultima vez que los dos estuvieron identicos.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quietos: Vec<String>,
    /// [crate::BORRADOS] — `borrarchat` con su lapida: `borrado`,
    /// `conservado` o `pendiente` (ver `borrados`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
    /// `catalogo` (Android 0.286, opcional): los chats **archivados** en
    /// quien contesta. No salen en `chats` y no se sincronizan: quien dirige
    /// no los pide. Ver [`crate::archivados`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub archivados: Vec<String>,
    /// [crate::diferencias::CAPACIDAD] — `inventario`: va por diferencias, y
    /// `apuntes` trae solo lo cambiado en cualquiera de los dos lados.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcial: Option<crate::diferencias::Parcial>,
    /// `base` con `entero`: el cursor que quien responde acaba de apuntar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<i64>,
    /// `inventario`: el sello de la base sin que importe el orden.
    #[serde(rename = "selloFijo", skip_serializing_if = "Option::is_none")]
    pub sello_fijo: Option<String>,
}

/// El texto que manda Android cuando ya esta sincronizando con otro.
pub const OCUPADO: &str = "Está sincronizando con otro aparato. Prueba otra vez en un momento.";

/// **El que saluda se quito del grupo** (Android `Protocolo.QUITADO`): se le
/// contesta esto y se corta. Va por el cable como cualquier error, asi que
/// tiene que ser exactamente el texto de Android.
pub const QUITADO: &str = "Este aparato se quitó del grupo. Para volver a sincronizar, emparéjalo otra vez con el código del grupo.";

/// Lo mismo visto desde quien llama (Android `Protocolo.QUITADO_ALLI`): el
/// que contesta esta quitado en este aparato.
pub const QUITADO_ALLI: &str =
    "Ese aparato se quitó del grupo. Para volver a sincronizar con él, emparéjalo otra vez.";

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_peticion_sencilla_no_escribe_campos_vacios() {
        // Android no escribe los campos con su valor por omision; si aqui se
        // escribieran, el JSON no seria el mismo y los resumenes que se
        // calculan sobre texto dejarian de cuadrar.
        let json = serde_json::to_string(&Peticion::de("catalogo")).unwrap();
        assert_eq!(json, r#"{"t":"catalogo"}"#);
        let json = serde_json::to_string(&Peticion::sobre("inventario", "general")).unwrap();
        assert_eq!(json, r#"{"t":"inventario","chat":"general"}"#);
    }

    #[test]
    fn una_respuesta_vacia_es_un_objeto_vacio() {
        assert_eq!(serde_json::to_string(&Respuesta::default()).unwrap(), "{}");
        // Y la que lleva algo, solo eso.
        let r = Respuesta {
            saltado: true,
            ..Default::default()
        };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"saltado":true}"#);
    }

    #[test]
    fn los_nombres_de_android_se_respetan_tal_cual() {
        let r = Respuesta {
            sello_de_base: Some("abc".into()),
            falta_base: true,
            ..Default::default()
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains(r#""selloDeBase":"abc""#), "{json}");
        assert!(json.contains(r#""faltaBase":true"#), "{json}");
    }

    #[test]
    fn lo_que_no_se_conoce_se_ignora_en_vez_de_fallar() {
        // Una version mas nueva del movil manda campos que aqui no existen:
        // tiene que poder hablar con esta igualmente.
        let json = r#"{"t":"hola","cosaNueva":{"x":1},"chat":"general"}"#;
        let p: Peticion = serde_json::from_str(json).unwrap();
        assert_eq!(p.t, "hola");
        assert_eq!(p.chat.as_deref(), Some("general"));
    }

    #[test]
    fn el_saludo_lleva_siempre_la_version() {
        let h = Hola::default();
        assert_eq!(h.version, crate::VERSION);
        let json = serde_json::to_string(&h).unwrap();
        // Android corta si el numero no es EXACTAMENTE el suyo: no hay
        // negociacion. Esta prueba esta para que subirlo duela y se mire.
        assert!(json.contains(r#""version":4"#), "{json}");
    }

    #[test]
    fn una_lapida_va_y_vuelve_y_no_viaja_si_no_hay_ninguna() {
        // Sin borrados, el campo no se escribe siquiera.
        assert_eq!(serde_json::to_string(&Respuesta::default()).unwrap(), "{}");

        let r = Respuesta {
            lapidas: vec![LapidaDeChat {
                chat: "pr-1".into(),
                cuando: 1_789_500_000_000,
                aparato: "K7Q2".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(
            json,
            r#"{"lapidas":[{"chat":"pr-1","cuando":1789500000000,"aparato":"K7Q2"}]}"#
        );
        let vuelta: Respuesta = serde_json::from_str(&json).unwrap();
        assert_eq!(vuelta.lapidas, r.lapidas);
        // Sin aparato, ese campo tampoco viaja.
        let sin = LapidaDeChat {
            chat: "pr-2".into(),
            cuando: 1,
            aparato: String::new(),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&sin).unwrap(),
            r#"{"chat":"pr-2","cuando":1}"#
        );
    }

    #[test]
    fn una_respuesta_de_android_con_lapidas_se_entiende() {
        // Tal como la escribiria el movil, con campos que aqui no existen.
        let json = r#"{"lapidas":[{"chat":"pr-1","cuando":1789500000000,"aparato":"9FMQ","futuro":true}],"chats":[]}"#;
        let r: Respuesta = serde_json::from_str(json).unwrap();
        assert_eq!(r.lapidas.len(), 1);
        assert_eq!(r.lapidas[0].chat, "pr-1");
        assert_eq!(r.lapidas[0].aparato, "9FMQ");
        assert!(r.error.is_none());
    }

    #[test]
    fn manual_en_el_hola_solo_viaja_si_lo_es_y_se_lee_como_android() {
        // Sin pulsar nada, el saludo de siempre: un aparato de antes no ve
        // nada nuevo.
        assert!(
            !serde_json::to_string(&Hola::default())
                .unwrap()
                .contains("manual")
        );
        let h = Hola {
            manual: true,
            ..Default::default()
        };
        assert!(
            serde_json::to_string(&h)
                .unwrap()
                .contains(r#""manual":true"#)
        );
        let leido: Hola =
            serde_json::from_str(r#"{"yo":{"id":"a","nombre":"Tel"},"version":4,"manual":true}"#)
                .unwrap();
        assert!(leido.manual);
        let de_antes: Hola =
            serde_json::from_str(r#"{"yo":{"id":"a","nombre":"Tel"},"version":4}"#).unwrap();
        assert!(!de_antes.manual);
    }

    #[test]
    fn lo_nuevo_del_diario_solo_viaja_si_se_usa() {
        // Sin capacidades, el saludo es el de siempre: el PC de antes y un
        // Android de antes leen exactamente lo mismo que leian.
        let h = Hola::default();
        assert!(!serde_json::to_string(&h).unwrap().contains("capacidades"));
        let h = Hola {
            capacidades: vec![crate::DIARIO.into(), crate::REANUDAR.into()],
            ..Default::default()
        };
        let t = serde_json::to_string(&h).unwrap();
        assert!(
            t.contains(r#""capacidades":["diario1","reanudar1"]"#),
            "{t}"
        );
        // Los nombres de Android, tal cual (§7.4 y §7.5 de su guia).
        let p = Peticion {
            ruta: Some("guardados/clase.mp4".into()),
            desde_byte: 2_097_152,
            ..Peticion::sobre("dame", "general")
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"t":"dame","chat":"general","ruta":"guardados/clase.mp4","desdeByte":2097152}"#
        );
        let p = Peticion {
            ruta: Some("guardados/obra.mp4".into()),
            bytes: 4_194_304,
            resumen: Some("r".into()),
            reanudar: true,
            ..Peticion::sobre("pon", "general")
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"t":"pon","chat":"general","ruta":"guardados/obra.mp4","bytes":4194304,"resumen":"r","reanudar":true}"#
        );
        let r: Respuesta = serde_json::from_str(r#"{"quietos":["general","p-1"]}"#).unwrap();
        assert_eq!(r.quietos, ["general", "p-1"]);
        let r: Respuesta =
            serde_json::from_str(r#"{"bytes":2097152,"desdeByte":2097152}"#).unwrap();
        assert_eq!(r.desde_byte, 2_097_152);
        let b = Peticion {
            entero: true,
            ..Peticion::sobre("base", "general")
        };
        assert_eq!(
            serde_json::to_string(&b).unwrap(),
            r#"{"t":"base","chat":"general","entero":true}"#
        );
    }

    #[test]
    fn un_apunte_va_y_vuelve_igual() {
        let a = Apunte {
            sena: "RVK5YHKCX7".into(),
            creado: 1_725_500_000_000,
            tocado: 1_725_500_001_000,
            resumen: "abc123".into(),
            borrado: false,
            alias: Some("47·K7Q2".into()),
            ..Default::default()
        };
        let json = serde_json::to_string(&a).unwrap();
        // `borrado: false` no se escribe.
        assert!(!json.contains("borrado"), "{json}");
        assert_eq!(serde_json::from_str::<Apunte>(&json).unwrap(), a);
    }
}
