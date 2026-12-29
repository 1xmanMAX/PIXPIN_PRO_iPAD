//! **Los niveles de aviso de las tareas con hora** (Windows ad70080e,
//! Android e1d5905a, `pindesk_frase::avisos`):
//!
//! - **1, tarjeta**: la tarjeta llamativa, que pide atencion hasta verla.
//! - **2, llamada**: la llamada de las notas de voz con hora.
//! - **3, escalonado**: tarjetas antes de la hora (`tarea-aviso:…`, ver
//!   `recordatorios::del_cuaderno`), cada una con mas fuerza, y a la hora la
//!   llamada.
//! - **4, con mi voz** (Windows e766ffbd): la llamada en la que suena la
//!   grabacion de la tarea ([`Nucleo::grabacion_de_tarea`]); sin ella, lee.
//!
//! El nivel elegido **viaja dentro del mensaje** ([`CAMPO`]): la llamada que
//! pone una persona suena en todos sus aparatos y en los de las personas del
//! chat compartido. Antes era solo de este equipo
//! (`<datos>/niveles-de-aviso.txt`, como en Windows y el movil): eso se sigue
//! leyendo para lo que ya estaba puesto. El de serie, las antelaciones y el sonido van en `[avisos]` del TOML.

use std::path::{Path, PathBuf};

use pindesk_frase::avisos::{self, Nivel, Niveles};
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::mini;
use pindesk_store::ajustes;

use crate::{ErrorNucleo, Nucleo};

const FICHERO: &str = "niveles-de-aviso.txt";

/// El campo del mensaje donde viaja: `{"<tarea sin hora>": 2}`, o
/// `{"@mensaje": 2}` si es del mensaje entero. Los demas programas lo guardan
/// tal cual aunque no lo entiendan.
pub const CAMPO: &str = "avisaComo";

fn ruta(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO)
}

/// Los niveles elegidos a mano.
pub(crate) fn niveles(raiz: &Path) -> Niveles {
    std::fs::read_to_string(ruta(raiz))
        .map(|t| avisos::leer_niveles(&t))
        .unwrap_or_default()
}

/// Lo que va en el sitio de la tarea cuando el nivel es del mensaje entero.
const EL_MENSAJE: &str = "@mensaje";

/// Lo elegido para `sitio`: lo que dice el mensaje y, si no dice nada, lo que
/// se guardo antes en este equipo.
fn elegido(niveles: &Niveles, m: &Mensaje, sitio: &str) -> Option<Nivel> {
    m.resto
        .get(CAMPO)
        .and_then(|v| v.get(sitio.trim())?.as_u64())
        .and_then(|n| Nivel::de_numero(u8::try_from(n).ok()?))
        .or_else(|| niveles.get(&avisos::clave(&m.id, sitio)).copied())
}

/// El nivel de la tarea `sin_hora` de la lista `m`, o el de serie.
pub(crate) fn nivel_de(niveles: &Niveles, m: &Mensaje, sin_hora: &str, de_serie: Nivel) -> Nivel {
    elegido(niveles, m, sin_hora).unwrap_or(de_serie)
}

/// Lo apunta en el mensaje. `false` si ya lo decia.
fn apuntar(m: &mut Mensaje, sitio: &str, n: Nivel) -> bool {
    let mut v = match m.resto.get(CAMPO) {
        Some(serde_json::Value::Object(o)) => o.clone(),
        _ => serde_json::Map::new(),
    };
    // Lo de las tareas que ya no estan no se lleva a cuestas.
    let hay: Vec<String> = mini::leer_tareas(&m.texto)
        .iter()
        .map(|t| crate::tareas::sin_hora(&t.texto).trim().to_string())
        .collect();
    v.retain(|k, _| k == EL_MENSAJE || hay.contains(k));
    v.insert(sitio.trim().to_string(), n.numero().into());
    let v = serde_json::Value::Object(v);
    if m.resto.get(CAMPO) == Some(&v) {
        return false;
    }
    m.resto.insert(CAMPO.into(), v);
    true
}

/// Como dice el propio mensaje que avise (0: no lo dice).
pub(crate) fn dice_el_mensaje(m: &Mensaje) -> u8 {
    como_avisa(&Niveles::new(), m)
}

/// Como avisa un mensaje con hora, si se eligio a mano: 1 avisa, 2 llama y 0
/// sin elegir (una nota avisa; una de voz, llama).
pub(crate) fn como_avisa(niveles: &Niveles, m: &Mensaje) -> u8 {
    match elegido(niveles, m, EL_MENSAJE) {
        Some(Nivel::Llamada) => 2,
        Some(_) => 1,
        None => 0,
    }
}

/// Lo de `[avisos]` en Ajustes › Tareas.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AjustesDeAvisos {
    /// El nivel de las tareas a las que no se les eligio otro (1, 2 o 3).
    pub predeterminado: u8,
    /// Los minutos antes de la hora de las tarjetas previas del nivel 3.
    pub antelaciones: Vec<u32>,
    /// Que la llamada final del nivel 3 suene aunque haya «No molestar».
    pub sonar_con_no_molestar: bool,
    /// Que la tarjeta suene bajito mientras pide atencion.
    pub sonido: bool,
}

impl From<&ajustes::Avisos> for AjustesDeAvisos {
    fn from(a: &ajustes::Avisos) -> Self {
        AjustesDeAvisos {
            predeterminado: a.nivel().numero(),
            antelaciones: a.antes(),
            sonar_con_no_molestar: a.sonar_con_no_molestar,
            sonido: a.sonido,
        }
    }
}

impl Nucleo {
    pub(crate) fn ajustes_de_avisos_del_toml(&self) -> ajustes::Avisos {
        ajustes::cargar(&self.ubicacion()).map(|a| a.avisos).unwrap_or_default()
    }

    /// La lista `lista` de `chat` y el texto sin hora de su tarea `indice`.
    fn tarea_sin_hora(&self, chat: &str, lista: &str, indice: u32) -> Result<Option<(Mensaje, String)>, ErrorNucleo> {
        let carpeta = self.carpeta_de_chat(chat)?;
        let c = match cuaderno::Cuaderno::leer_de(&carpeta) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        Ok(c
            .mensajes
            .into_iter()
            .find(|m| m.id == lista)
            .and_then(|m| {
                let t = mini::leer_tareas(&m.texto).into_iter().nth(indice as usize)?;
                Some((m, crate::tareas::sin_hora(&t.texto)))
            }))
    }
}

#[uniffi::export]
impl Nucleo {
    /// Lo de `[avisos]` (los de fabrica si no hay fichero).
    pub fn ajustes_de_avisos(&self) -> AjustesDeAvisos {
        AjustesDeAvisos::from(&self.ajustes_de_avisos_del_toml())
    }

    /// Guarda `[avisos]` sin tocar lo demas del TOML.
    pub fn guardar_ajustes_de_avisos(&self, nuevos: AjustesDeAvisos) -> Result<(), ErrorNucleo> {
        let u = self.ubicacion();
        let mut a = ajustes::cargar(&u)?;
        a.avisos.predeterminado = Nivel::de_numero(nuevos.predeterminado)
            .unwrap_or(Nivel::PREDETERMINADO)
            .numero();
        a.avisos.antelaciones = avisos::limpiar_antelaciones(&nuevos.antelaciones);
        a.avisos.sonar_con_no_molestar = nuevos.sonar_con_no_molestar;
        a.avisos.sonido = nuevos.sonido;
        ajustes::guardar_conservando(&u, &a)?;
        Ok(())
    }

    /// **Como avisa** la tarea `indice` de la lista `lista` (1, 2 o 3): la
    /// elegida o la de serie.
    pub fn nivel_de_tarea(&self, chat: String, lista: String, indice: u32) -> Result<u8, ErrorNucleo> {
        let de_serie = self.ajustes_de_avisos_del_toml().nivel();
        let Some((m, sin)) = self.tarea_sin_hora(&chat, &lista, indice)? else {
            return Ok(de_serie.numero());
        };
        Ok(nivel_de(&niveles(self.ruta()), &m, &sin, de_serie).numero())
    }

    /// **La grabacion de la tarea** (Windows e766ffbd, nivel 4 «con mi
    /// voz»): la ruta de su primer adjunto de audio si esta en este equipo;
    /// sin ella, la llamada lee el texto (`avisos::recado`).
    pub fn grabacion_de_tarea(&self, chat: String, lista: String, indice: u32) -> Result<Option<String>, ErrorNucleo> {
        let carpeta = self.carpeta_de_chat(&chat)?;
        let c = match cuaderno::Cuaderno::leer_de(&carpeta) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(crudo) = c
            .mensajes
            .iter()
            .find(|m| m.id == lista)
            .and_then(|m| mini::leer_tareas(&m.texto).into_iter().nth(indice as usize))
            .map(|t| t.texto)
        else {
            return Ok(None);
        };
        let ruta = pindesk_proyecto::adjuntos_de_tarea::grabacion(&crudo)
            .and_then(|e| self.resolver(&chat, &e))
            .filter(|r| r.is_file());
        Ok(avisos::recado(Nivel::Voz, ruta, String::new()).0.map(|r| r.display().to_string()))
    }

    /// **Como avisa** un mensaje con hora segun lo guardado antes en este
    /// equipo: 1 avisa, 2 llama, 0 si no se eligio. Manda lo que diga el propio
    /// mensaje ([`crate::MensajeChat::avisa`]).
    pub fn como_avisa_mensaje(&self, mensaje: String) -> u8 {
        let m = Mensaje { id: mensaje, ..Mensaje::default() };
        como_avisa(&niveles(self.ruta()), &m)
    }

    /// Que el mensaje llame a su hora, o solo avise. Viaja con el.
    pub fn poner_mensaje_llama(&self, chat: String, mensaje: String, si: bool) -> Result<(), ErrorNucleo> {
        let n = if si { Nivel::Llamada } else { Nivel::Tarjeta };
        self.apuntar_aviso(&chat, &mensaje, EL_MENSAJE, n)
    }

    /// **Que la tarea avise con `nivel`** (1, 2, 3 o 4, «con mi voz»). Viaja con
    /// su lista. `false` si la tarea ya no esta o el nivel no vale.
    pub fn poner_nivel_de_tarea(&self, chat: String, lista: String, indice: u32, nivel: u8) -> Result<bool, ErrorNucleo> {
        let Some(n) = Nivel::de_numero(nivel) else {
            return Ok(false);
        };
        let Some((_, sin)) = self.tarea_sin_hora(&chat, &lista, indice)? else {
            return Ok(false);
        };
        self.apuntar_aviso(&chat, &lista, &sin, n)?;
        Ok(true)
    }
}

impl Nucleo {
    fn apuntar_aviso(&self, chat: &str, mensaje: &str, sitio: &str, n: Nivel) -> Result<(), ErrorNucleo> {
        let carpeta = self.carpeta_de_chat(chat)?;
        cuaderno::cambiar(&carpeta, mensaje, |m| apuntar(m, sitio, n))?;
        self.soltar_cuaderno(&carpeta);
        Ok(())
    }
}

/// **El nivel que dice una frase** («… y llámame», «… y avísame antes»):
/// el texto sin esa coletilla y el nivel (0 si no dice ninguno).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct NivelDeLaFrase {
    pub texto: String,
    pub nivel: u8,
}

#[uniffi::export]
pub fn separar_nivel_de_aviso(texto: String) -> NivelDeLaFrase {
    let (t, n) = avisos::separar_nivel(&texto);
    NivelDeLaFrase { texto: t, nivel: n.map_or(0, Nivel::numero) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Ids {
        id: String,
    }

    #[test]
    fn una_nota_con_hora_llama_si_se_elige() {
        let r = std::env::temp_dir().join(format!("pixpin-llama-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap().id;
        let m = n.escribir_nota(chat.clone(), "llamar a Ana".into(), None).unwrap();
        n.volver_a_recordar(chat.clone(), m.id.clone(), crate::ahora_ms() + 3_600_000).unwrap();
        // Sin elegir nada, solo avisa.
        let dice = || n.mensajes(chat.clone(), 0, 9).unwrap().mensajes.iter().find(|x| x.id == m.id).unwrap().avisa;
        assert_eq!(dice(), 0);
        assert_eq!(n.recordatorios(0).unwrap()[0].nivel, 0);
        n.poner_mensaje_llama(chat.clone(), m.id.clone(), true).unwrap();
        assert_eq!(dice(), 2);
        assert_eq!(n.recordatorios(0).unwrap()[0].nivel, 2);
        n.poner_mensaje_llama(chat.clone(), m.id.clone(), false).unwrap();
        assert_eq!(dice(), 1);
        assert_eq!(n.recordatorios(0).unwrap()[0].nivel, 1);
        // Lo que se guardo antes, solo en este equipo, se sigue leyendo.
        let otra = n.escribir_nota(chat.clone(), "otra".into(), None).unwrap();
        let v = avisos::con_nivel(&Niveles::new(), &otra.id, EL_MENSAJE, Nivel::Llamada);
        std::fs::write(ruta(&r), avisos::escribir_niveles(&v)).unwrap();
        assert_eq!(n.como_avisa_mensaje(otra.id), 2);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_nivel_de_una_tarea_se_guarda_y_el_tres_pone_avisos_previos() {
        let r = std::env::temp_dir().join(format!("pixpin-niveles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        // Una tarea con hora dentro de dos horas (local, desfase 0).
        let local = crate::ahora_ms() + 2 * 3_600_000;
        let crudo = crate::tareas::con_hora("pagar el alquiler", local);
        let l = n.apuntar_tarea(crudo, 0).unwrap();
        let chat = Ids { id: l.chat.clone() };
        let lista = Ids { id: l.mensaje.clone() };
        let de_serie = n.nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0).unwrap();
        assert_eq!(de_serie, n.ajustes_de_avisos().predeterminado);
        assert!(n.poner_nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0, 3).unwrap());
        assert_eq!(n.nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0).unwrap(), 3);
        let rec = n.recordatorios(0).unwrap();
        assert!(rec.iter().any(|x| x.nivel == 3 && x.intensidad == 0), "{rec:?}");
        assert!(rec.iter().any(|x| x.id.starts_with(avisos::PREFIJO_PREVIO) && x.intensidad > 0), "{rec:?}");
        // Caso negativo: un nivel que no existe no se guarda.
        assert!(!n.poner_nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0, 7).unwrap());
        assert_eq!(separar_nivel_de_aviso("pagar y llámame".into()).nivel, 2);
        // Nivel 4, con mi voz: sin grabacion no hay que sonar; con ella, su ruta.
        assert!(n.poner_nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0, 4).unwrap());
        assert_eq!(n.nivel_de_tarea(chat.id.clone(), lista.id.clone(), 0).unwrap(), 4);
        assert_eq!(n.grabacion_de_tarea(chat.id.clone(), lista.id.clone(), 0).unwrap(), None);
        let voz = r.join("voz.m4a");
        std::fs::write(&voz, b"x").unwrap();
        let l = n.apuntar_tarea_con_imagenes("llamar al banco".into(), vec![voz.display().to_string()], 0).unwrap();
        let i = l.tareas.iter().find(|t| t.texto.contains("banco")).unwrap().indice;
        let g = n.grabacion_de_tarea(l.chat.clone(), l.mensaje.clone(), i).unwrap().unwrap();
        assert!(g.ends_with(".m4a") && std::path::Path::new(&g).is_file(), "{g}");
        let _ = std::fs::remove_dir_all(&r);
    }
}
