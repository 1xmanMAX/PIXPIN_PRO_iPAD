//! **Las carpetas de paginas del chat** (26-oct-2026): un cuaderno con
//! nombre dentro de la conversacion, «como si fuera un PDF».
//!
//! El usuario: «alguien usa la plantilla de diario: el dia 1 la llena en un
//! lienzo, el dia 2 en otro, y en medio escribe mas cosas en el chat. Con los
//! dias las hojas quedan dispersas». La carpeta las junta **sin moverlas**:
//! al abrirla se ven sus paginas en orden —Dia 1, Dia 2, Dia 3…—, y al
//! exportarla sale un PDF con una pagina por cada una.
//!
//! ## Como viaja
//!
//! Una carpeta es **un mensaje mas**, de clase `MINIAPP` con la palabra
//! [`MINIAPP`] (`"carpeta"`) y el documento entero en `texto`, igual que la
//! tabla de calculo del PC (`tabla.rs`). Es el hueco que dejo PinDesk Android
//! para lo que no conoce: ante una palabra de `miniapp` que no reconoce
//! ensena el texto tal cual, sin romperse. Una clase nueva (`"CARPETA"`)
//! habria sido mas limpia aqui, pero **el movil no la sabe leer**: su
//! `enum class Clase` tiene diez palabras (`pindesk_sincro::kotlin::CLASES`)
//! y kotlinx tumba el mensaje que trae otra (el cable de sincronizar la
//! cambiaria por la de por omision, y la carpeta llegaria vacia de sentido).
//! La palabra de `miniapp` en cambio es texto libre, y la tabla viaja asi
//! desde hace semanas.
//!
//! Las paginas **siguen siendo mensajes normales** del chat: la carpeta solo
//! guarda la lista ordenada de sus `id` y el titulo de cada pagina. Asi un
//! lienzo sigue en la conversacion, se abre, se reenvia y se borra como
//! siempre, y puede estar en varias carpetas a la vez. Si se borra, la
//! carpeta no se rompe: la pagina que ya no esta se salta al leerla
//! ([`Carpeta::vivas`]) y se quita al guardar ([`Carpeta::podar`]).
//!
//! El nombre de la carpeta es el `nombre` del mensaje (lo que ensenan la
//! lista, el buscador y el movil); el documento solo lleva las paginas. Lo
//! que no se entiende del documento —un campo de una version mas nueva— se
//! conserva al reescribirlo.
//!
//! ```json
//! {"formato":1,"paginas":[{"id":"1761400000000","titulo":"Día 1"},
//!                          {"id":"1761486400000","titulo":"Día 2"}]}
//! ```
//!
//! ## La carpeta de una grabacion
//!
//! **Una clase o reunion grabada entra en el chat dentro de su carpeta**
//! (25-oct-2026, el usuario: «una grabacion completa siempre deberia ir
//! dentro de una carpeta, para que en el chat no salgan varias imagenes y un
//! audio, que ocupa mucho espacio»). Es una carpeta como las otras, con tres
//! campos mas que solo se escriben en ella (los demas aparatos, y un PC de
//! antes, los guardan tal cual en `resto` y la siguen leyendo como una
//! carpeta normal):
//!
//! - `tipo: "grabacion"` ([`TIPO_GRABACION`]): lo que dice que es una
//!   grabacion. Sin `tipo` (o vacio), una carpeta de paginas de siempre.
//! - `voz`: el `id` de su nota de voz (vacio si la nota no se pudo cerrar y
//!   solo entraron el video y las capturas).
//! - `video`: el `id` de su video, si se grabo (si no, no va).
//! - `duracionMs`: lo que duro, para la tarjeta sin leer la nota.
//!
//! Y cada pagina puede llevar `ms`, el minuto de la grabacion en que se
//! hizo (una captura; la voz y el video, `0`). Las paginas van en el orden
//! de la grabacion: la voz, el video y las capturas por su minuto.
//!
//! **Lo adjuntado a la clase** (un PDF del profesor, una foto de la
//! pizarra, una nota) tambien va en la carpeta, pero no es de la grabacion:
//! su pagina lleva `adjunto: true` y se ensena aparte, con otro color
//! ([`Carpeta::de_la_grabacion`] y [`Carpeta::adjuntos`]). Sin el campo (o
//! `false`), la pieza es de la grabacion.
//!
//! Los enlaces de siempre entre la voz y lo suyo (`capturas`, `video`,
//! `enGrabacion` en `resto`) no cambian: «Estudiar la clase» sigue yendo
//! por ellos.
//!
//! ## Lo de dentro no sale suelto en el chat
//!
//! (25-oct-2026, el usuario: «las paginas de un cuaderno tienen que estar
//! solo dentro de la carpeta».) **Lo que esta en una carpeta, de cualquier
//! tipo, no se ensena como burbuja en el chat** ([`dentro_de_carpetas`]): la
//! tarjeta de la carpeta lo representa. Sigue siendo un mensaje del chat
//! (viaja, se busca y sale en la galeria) y al quitarlo de la carpeta vuelve
//! a verse. Es una regla de lo que se ensena, no del formato: un aparato que
//! no la sepa lo ensena suelto, sin perder nada.
//!
//! ```json
//! {"formato":1,"tipo":"grabacion","voz":"1761400000001",
//!  "video":"1761400000002","duracionMs":5400000,
//!  "paginas":[{"id":"1761400000001","titulo":"","ms":0},
//!             {"id":"1761400000002","titulo":"","ms":0},
//!             {"id":"1761400000003","titulo":"⏱ 01:05","ms":65000}]}
//! ```
//!
//! ## El cuaderno como carpeta de un proyecto (17-nov-2026)
//!
//! Portado de PinDesk Android (`CarpetaDePaginas.kt`, 93a06d12). El usuario:
//! «que los cuadernos funcionen como carpetas dentro del chat en la que pueda
//! meter todo tipo de documento, lienzo y mas, para organizar mejor todo en
//! caso de proyectos». Y en el PC: «que se pueda jalar y soltar al cuaderno
//! directamente cualquier documento, de forma que los pueda ordenar tambien
//! todo de acuerdo a lo que necesite».
//!
//! - **Cualquier mensaje entra** ([`puede_meterse`]): un PDF, un Word, un
//!   plano, una foto, un video, un audio, un enlace, una nota… y **otro
//!   cuaderno** (un subcuaderno). Lo de sistema, no.
//! - **Subcuadernos sin circulos** ([`puede_ir_en`], [`descendientes`]): ni
//!   en si mismo, ni en uno suyo, ni en una grabacion. Si llegara un circulo
//!   de otro aparato, [`escondidos_del_chat`] no esconde lo que solo cuelga
//!   de el: nada desaparece sin tarjeta a la vista.
//! - **El orden es el de `paginas`**, el mismo campo de siempre: reordenar es
//!   reescribir la lista ([`Carpeta::llevar`], [`Carpeta::meter_en`]). **No
//!   hay campo nuevo** (sigue `formato: 1`): Android, el PC y los aparatos de
//!   antes leen el mismo orden. Ver `docs/manual-sincronizar-lo-nuevo.md` §5.2.
//! - **Mover entre cuadernos** ([`mover_entre`], [`mover_en_disco`]): primero
//!   entra en el nuevo y solo despues sale del viejo, asi nunca se queda sin
//!   cuaderno a medio camino.
//! - Para la pantalla: [`Grupo`], [`grupo_de`] y [`resumen`] (filtrar y la
//!   tarjeta), [`coincide`] (buscar dentro), [`ruta_de`] («Obra › Planos») y
//!   [`es_hoja`] (solo las hojas siguen la serie de titulos «Dia 3»).

use serde::{Deserialize, Serialize};

use crate::cuaderno::{Clase, Mensaje, Sello};

/// La palabra que va en `Mensaje.miniapp`. Es un dato guardado: cambiarla
/// dejaria de reconocer las carpetas ya escritas.
pub const MINIAPP: &str = "carpeta";

/// La version del documento que se escribe.
pub const FORMATO: u32 = 1;

/// Lo mas largo de un titulo de pagina, como el nombre de un lienzo.
pub const TOPE_TITULO: usize = 80;

/// El `tipo` de la carpeta de una clase o reunion grabada. Es un dato
/// guardado.
pub const TIPO_GRABACION: &str = "grabacion";

/// Una pagina de la carpeta: que mensaje es y como se llama dentro de ella.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pagina {
    /// El `id` del mensaje (`Mensaje::id`), el mismo con el que se responde
    /// a un mensaje (`respondeA`).
    pub id: String,
    /// «Dia 2». Vacio: se ensena el nombre del mensaje.
    pub titulo: String,
    /// En una grabacion, el minuto (ms desde que empezo) en que se hizo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    /// En una grabacion, que se adjunto a la clase y no es de lo grabado.
    #[serde(skip_serializing_if = "es_falso")]
    pub adjunto: bool,
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

/// El documento de una carpeta: sus paginas, en orden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Carpeta {
    pub formato: u32,
    /// Vacio: una carpeta de paginas. [`TIPO_GRABACION`]: una grabacion.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tipo: String,
    /// En una grabacion, el `id` de su nota de voz (vacio si no entro).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub voz: String,
    /// En una grabacion, el `id` de su video (vacio si no lo hay).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub video: String,
    /// En una grabacion, lo que duro.
    #[serde(rename = "duracionMs", skip_serializing_if = "es_cero")]
    pub duracion_ms: i64,
    pub paginas: Vec<Pagina>,
    /// Lo que no se entiende, tal cual.
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

impl Default for Carpeta {
    fn default() -> Self {
        Carpeta {
            formato: FORMATO,
            tipo: String::new(),
            voz: String::new(),
            video: String::new(),
            duracion_ms: 0,
            paginas: Vec::new(),
            resto: serde_json::Map::new(),
        }
    }
}

fn es_cero(n: &i64) -> bool {
    *n == 0
}

fn es_falso(b: &bool) -> bool {
    !*b
}

/// Si el mensaje es una carpeta.
pub fn es_carpeta(m: &Mensaje) -> bool {
    m.clase == Some(Clase::MiniApp) && m.miniapp.as_deref() == Some(MINIAPP)
}

/// Las carpetas de una conversacion, por su posicion en la lista.
pub fn carpetas_de(mensajes: &[Mensaje]) -> Vec<usize> {
    mensajes
        .iter()
        .enumerate()
        .filter(|(_, m)| es_carpeta(m))
        .map(|(i, _)| i)
        .collect()
}

/// **Un mensaje de carpeta nuevo**, vacio, con su nombre.
pub fn mensaje_nuevo(nombre: &str, sello: &Sello) -> Mensaje {
    let nombre: String = nombre.trim().chars().take(TOPE_TITULO).collect();
    Mensaje::miniapp(MINIAPP, &nombre, &Carpeta::default().escribir(), sello)
}

/// **La carpeta de una grabacion**, con su nombre («Clase 25-10 10h58») y
/// lo que lleva dentro ya puesto (ver [`Carpeta::grabacion`]).
pub fn mensaje_de_grabacion(nombre: &str, carpeta: &Carpeta, sello: &Sello) -> Mensaje {
    let nombre: String = limpio(nombre);
    Mensaje::miniapp(MINIAPP, &nombre, &carpeta.escribir(), sello)
}

/// Si el mensaje es la carpeta de una grabacion.
pub fn es_grabacion(m: &Mensaje) -> bool {
    Carpeta::de_mensaje(m).is_some_and(|c| c.es_grabacion())
}

/// **Si la grabacion `m` es una reunion** y no una clase (22-nov-2026, la
/// barra de soltar las separa). No hay un dato que lo diga: se mira su nota
/// de voz, y es reunion la que lleva lo que solo tiene una reunion (sus
/// temas, lo apuntado en vivo, los clips de la camara de la presencial).
/// Una clase a secas, o una grabacion sin su nota, es clase.
pub fn es_reunion(m: &Mensaje, mensajes: &[Mensaje]) -> bool {
    let Some(c) = Carpeta::de_mensaje(m).filter(|c| c.es_grabacion() && !c.voz.is_empty()) else {
        return false;
    };
    mensajes.iter().find(|v| v.id == c.voz).is_some_and(|v| {
        std::iter::once(crate::temas::TEMAS)
            .chain(crate::acta_viva::CLAVES)
            .chain(std::iter::once(crate::presencial::CLIPS))
            .any(|k| v.resto.get(k).is_some_and(|x| !x.is_null()))
    })
}

/// **Los `id` de lo que esta dentro de alguna carpeta** de la conversacion
/// (de paginas o de una grabacion): lo que el chat no ensena suelto, porque
/// lo representa la tarjeta de su carpeta.
pub fn dentro_de_carpetas(mensajes: &[Mensaje]) -> std::collections::HashSet<String> {
    mensajes
        .iter()
        .filter_map(Carpeta::de_mensaje)
        .flat_map(|c| c.paginas.into_iter().map(|p| p.id))
        .collect()
}

/// Que la pagina de un mensaje puede ir en una carpeta: lo que se ve como
/// una hoja (un lienzo, una pagina de un PDF, una foto) y tambien una nota
/// o un archivo, que salen como su texto o su primera pagina. Una carpeta
/// dentro de otra, no: una carpeta no es una pagina.
pub fn puede_ir(m: &Mensaje) -> bool {
    !es_carpeta(m) && !crate::cuaderno::es_de_sistema(m) && !m.id.is_empty()
}

impl Carpeta {
    /// Lee el documento de una carpeta. Un texto vacio es una carpeta vacia
    /// (asi nace); uno que no se entiende es un error, y quien llama no lo
    /// sobreescribe.
    pub fn leer(texto: &str) -> Result<Carpeta, serde_json::Error> {
        if texto.trim().is_empty() {
            return Ok(Carpeta::default());
        }
        serde_json::from_str(texto)
    }

    /// La carpeta de un mensaje, o `None` si no es una carpeta o su
    /// documento no se entiende.
    pub fn de_mensaje(m: &Mensaje) -> Option<Carpeta> {
        es_carpeta(m)
            .then(|| Carpeta::leer(&m.texto).ok())
            .flatten()
    }

    /// **Una carpeta de grabacion vacia**: de la nota `voz` (vacia si no
    /// entro) y que duro `duracion_ms`. Lo de dentro, con
    /// [`Carpeta::anadir_al_minuto`].
    pub fn grabacion(voz: &str, duracion_ms: i64) -> Carpeta {
        Carpeta {
            tipo: TIPO_GRABACION.into(),
            voz: voz.to_string(),
            duracion_ms: duracion_ms.max(0),
            ..Carpeta::default()
        }
    }

    /// Si es la carpeta de una grabacion.
    pub fn es_grabacion(&self) -> bool {
        self.tipo == TIPO_GRABACION
    }

    /// **Las capturas de una grabacion**: lo grabado que no es ni su nota
    /// ni su video, en su orden.
    pub fn capturas(&self) -> impl Iterator<Item = &Pagina> {
        self.de_la_grabacion()
            .filter(|p| p.id != self.voz && p.id != self.video)
    }

    /// **Lo que es de la grabacion**: la nota, el video y las capturas, en
    /// su orden. En una carpeta de paginas, todas.
    pub fn de_la_grabacion(&self) -> impl Iterator<Item = &Pagina> {
        self.paginas.iter().filter(|p| !p.adjunto)
    }

    /// **Lo adjuntado a la clase** (que no es de lo grabado), en su orden.
    pub fn adjuntos(&self) -> impl Iterator<Item = &Pagina> {
        self.paginas.iter().filter(|p| p.adjunto)
    }

    /// **Adjunta a la clase** el mensaje `id`, al final y marcado como
    /// adjunto. `false` si ya estaba.
    pub fn adjuntar(&mut self, id: &str, titulo: &str) -> bool {
        if !self.anadir(id, titulo) {
            return false;
        }
        if let Some(p) = self.paginas.last_mut() {
            p.adjunto = true;
        }
        true
    }

    /// Anade al final una pieza de la grabacion, con su minuto. Como
    /// [`Carpeta::anadir`]: `false` si ya estaba.
    pub fn anadir_al_minuto(&mut self, id: &str, titulo: &str, ms: i64) -> bool {
        if !self.anadir(id, titulo) {
            return false;
        }
        if let Some(p) = self.paginas.last_mut() {
            p.ms = Some(ms.max(0));
        }
        true
    }

    /// **Anade una pieza de la grabacion en su sitio**: delante de la
    /// primera que es de despues (o de lo adjuntado), y no al final. Es lo
    /// que llega cuando la carpeta ya esta hecha (una foto del movil subida
    /// tarde). `false` si ya estaba.
    pub fn anadir_en_su_minuto(&mut self, id: &str, titulo: &str, ms: i64) -> bool {
        if !self.anadir_al_minuto(id, titulo, ms) {
            return false;
        }
        let Some(nueva) = self.paginas.pop() else {
            return false;
        };
        let ms = ms.max(0);
        let sitio = self
            .paginas
            .iter()
            .position(|p| p.adjunto || p.ms.is_some_and(|m| m > ms))
            .unwrap_or(self.paginas.len());
        self.paginas.insert(sitio, nueva);
        true
    }

    /// **La misma carpeta con los `id` de sus mensajes cambiados** por
    /// `nuevo` (los que den `None` se quedan como estaban): sus paginas y, en
    /// una grabacion, su voz y su video (`CarpetaDePaginas.conIds` de
    /// Android). Lo usa quien recibe un paquete «como nuevo», que da un `id`
    /// nuevo a cada mensaje. El resto de cada pagina y del documento va tal
    /// cual.
    pub fn con_ids(&self, nuevo: impl Fn(&str) -> Option<String>) -> Carpeta {
        let mut c = self.clone();
        for p in &mut c.paginas {
            if let Some(n) = nuevo(&p.id) {
                p.id = n;
            }
        }
        for campo in [&mut c.voz, &mut c.video] {
            if !campo.is_empty()
                && let Some(n) = nuevo(campo)
            {
                *campo = n;
            }
        }
        c
    }

    /// El documento, para ir en `Mensaje::texto`.
    pub fn escribir(&self) -> String {
        let mut c = self.clone();
        c.formato = c.formato.max(FORMATO);
        serde_json::to_string(&c).unwrap_or_else(|_| "{}".into())
    }

    pub fn len(&self) -> usize {
        self.paginas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paginas.is_empty()
    }

    /// Donde esta el mensaje `id`, si esta.
    pub fn posicion(&self, id: &str) -> Option<usize> {
        self.paginas.iter().position(|p| p.id == id)
    }

    pub fn contiene(&self, id: &str) -> bool {
        self.posicion(id).is_some()
    }

    /// **Anade una pagina al final.** Devuelve `false` si ya estaba: la
    /// misma hoja dos veces en un cuaderno solo confunde.
    pub fn anadir(&mut self, id: &str, titulo: &str) -> bool {
        if id.is_empty() || self.contiene(id) {
            return false;
        }
        self.paginas.push(Pagina {
            id: id.to_string(),
            titulo: limpio(titulo),
            ..Pagina::default()
        });
        true
    }

    /// Quita la pagina del mensaje `id`. El mensaje no se toca.
    pub fn quitar(&mut self, id: &str) -> bool {
        match self.posicion(id) {
            Some(i) => {
                self.paginas.remove(i);
                true
            }
            None => false,
        }
    }

    /// **Lleva la pagina `desde` al puesto `hasta`** (los dos desde 0; un
    /// `hasta` de mas cae al final). Devuelve si se movio.
    pub fn mover(&mut self, desde: usize, hasta: usize) -> bool {
        if desde >= self.paginas.len() {
            return false;
        }
        let hasta = hasta.min(self.paginas.len() - 1);
        if desde == hasta {
            return false;
        }
        let p = self.paginas.remove(desde);
        self.paginas.insert(hasta, p);
        true
    }

    /// Sube una pagina un puesto.
    pub fn subir(&mut self, i: usize) -> bool {
        i > 0 && self.mover(i, i - 1)
    }

    /// Baja una pagina un puesto.
    pub fn bajar(&mut self, i: usize) -> bool {
        self.mover(i, i + 1)
    }

    /// Le pone otro titulo a la pagina `i`. Devuelve si cambio.
    pub fn renombrar(&mut self, i: usize, titulo: &str) -> bool {
        let titulo = limpio(titulo);
        match self.paginas.get_mut(i) {
            Some(p) if p.titulo != titulo => {
                p.titulo = titulo;
                true
            }
            _ => false,
        }
    }

    /// **Las paginas que siguen en el chat**, en su orden y con su posicion
    /// en `mensajes`. Una pagina cuyo mensaje se borro se salta sin mas: la
    /// carpeta no se rompe porque falte una hoja.
    pub fn vivas<'a>(&'a self, mensajes: &[Mensaje]) -> Vec<(usize, &'a Pagina)> {
        self.paginas
            .iter()
            .filter_map(|p| mensajes.iter().position(|m| m.id == p.id).map(|i| (i, p)))
            .collect()
    }

    /// Quita las paginas cuyo mensaje ya no existe. Devuelve cuantas quito.
    pub fn podar(&mut self, existe: impl Fn(&str) -> bool) -> usize {
        let antes = self.paginas.len();
        self.paginas.retain(|p| existe(&p.id));
        antes - self.paginas.len()
    }

    /// **El titulo de la pagina que viene**: el de la ultima con su numero
    /// uno mas («Dia 3» tras «Dia 2»). Sin paginas, o si la ultima no lleva
    /// numero, `por_defecto` con el puesto que le toca («Pagina 4»).
    pub fn titulo_siguiente(&self, por_defecto: &str) -> String {
        self.paginas
            .iter()
            .rev()
            .find(|p| !p.titulo.trim().is_empty())
            .and_then(|p| siguiente_titulo(&p.titulo))
            .unwrap_or_else(|| format!("{} {}", por_defecto.trim(), self.paginas.len() + 1))
    }

    /// **El titulo con el que entra una hoja que ya existia** («Añadir a
    /// carpeta…»): el siguiente de la serie si la carpeta lleva una («Dia
    /// 3»); si no, el nombre que ya tenia la hoja; si no tenia, el de serie.
    pub fn titulo_al_anadir(&self, nombre_de_la_hoja: &str, por_defecto: &str) -> String {
        let serie = self
            .paginas
            .iter()
            .rev()
            .find(|p| !p.titulo.trim().is_empty())
            .and_then(|p| siguiente_titulo(&p.titulo));
        match serie {
            Some(t) => t,
            None if !nombre_de_la_hoja.trim().is_empty() => limpio(nombre_de_la_hoja),
            None => self.titulo_siguiente(por_defecto),
        }
    }
}

/// Un titulo sin saltos de linea, sin espacios de mas y con su tope.
fn limpio(t: &str) -> String {
    t.replace(['\n', '\r'], " ")
        .trim()
        .chars()
        .take(TOPE_TITULO)
        .collect()
}

/// **El titulo siguiente a `t`**: el ultimo numero que lleva, uno mas, con
/// los mismos ceros delante («Dia 09» → «Dia 10», «Semana 4» → «Semana 5»,
/// «Pagina 7 · lunes» → «Pagina 8 · lunes»). `None` si no lleva numero.
pub fn siguiente_titulo(t: &str) -> Option<String> {
    let t = t.trim();
    let bytes = t.as_bytes();
    let fin = bytes.iter().rposition(u8::is_ascii_digit)? + 1;
    let inicio = bytes[..fin]
        .iter()
        .rposition(|b| !b.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let cifras = &t[inicio..fin];
    // Un numero enorme (una fecha pegada, un codigo) no se cuenta.
    if cifras.len() > 9 {
        return None;
    }
    let n: u64 = cifras.parse().ok()?;
    let siguiente = format!("{:0ancho$}", n + 1, ancho = cifras.len());
    Some(format!("{}{siguiente}{}", &t[..inicio], &t[fin..]))
}

/// **Cambia la carpeta `id` en el cuaderno de `dir`**, con el cerrojo
/// tomado (`cuaderno::cambiar`): lee, deja que `cambio` la toque y, si dice
/// que cambio, la reescribe. Las paginas cuyo mensaje ya no esta se quitan
/// de paso. Devuelve la carpeta como quedo, o `None` si el mensaje ya no
/// esta o no es una carpeta que se entienda (entonces no se escribe nada:
/// reescribir lo que no se entiende seria perderlo).
pub fn cambiar_en_disco(
    dir: &std::path::Path,
    id: &str,
    cambio: impl FnOnce(&mut Carpeta) -> bool,
) -> std::io::Result<Option<Carpeta>> {
    // Los ids que hay, leidos antes de tomar el cerrojo (`cambiar` lo toma
    // y no es reentrante). Lo que se borre entre medias se poda la proxima.
    let existen: std::collections::HashSet<String> = crate::cuaderno::Cuaderno::leer_de(dir)?
        .mensajes
        .into_iter()
        .map(|m| m.id)
        .collect();
    let mut resultado = None;
    crate::cuaderno::cambiar(dir, id, |m| {
        let Some(mut c) = Carpeta::de_mensaje(m) else {
            return false;
        };
        let podadas = c.podar(|p| existen.contains(p));
        let cambiada = cambio(&mut c);
        if cambiada || podadas > 0 {
            m.texto = c.escribir();
        }
        resultado = Some(c);
        cambiada || podadas > 0
    })?;
    Ok(resultado)
}

// --- El cuaderno como carpeta de un proyecto (17-nov-2026) ---------------------

/// **Lo que se puede meter en un cuaderno, sea lo que sea**: todo lo de
/// [`puede_ir`] y **tambien otro cuaderno** (un subcuaderno). Lo de sistema,
/// no (Android `puedeMeterse`).
pub fn puede_meterse(m: &Mensaje) -> bool {
    puede_ir(m) || (es_carpeta(m) && !m.id.is_empty() && !crate::cuaderno::es_de_sistema(m))
}

/// **Si `m` puede entrar en el cuaderno `carpeta`** de `mensajes`: que
/// `carpeta` sea un cuaderno, que no sea el mismo y, si `m` es otro
/// cuaderno, que `carpeta` no sea una grabacion (lo de una clase es de la
/// clase) ni cuelgue de `m` (no se hacen circulos). Android `puedeIrEn`.
pub fn puede_ir_en(m: &Mensaje, carpeta: &Mensaje, mensajes: &[Mensaje]) -> bool {
    if !puede_meterse(m) || !es_carpeta(carpeta) || m.id == carpeta.id {
        return false;
    }
    if !es_carpeta(m) {
        return true;
    }
    if es_grabacion(carpeta) {
        return false;
    }
    !descendientes(&m.id, mensajes).contains(&carpeta.id)
}

/// **Todo lo que cuelga del cuaderno `id`**, a cualquier profundidad (sus
/// piezas, las de sus subcuadernos…), sin el mismo salvo que este en un
/// circulo. Sirve para no meter un cuaderno dentro de si mismo ni de uno suyo.
pub fn descendientes(id: &str, mensajes: &[Mensaje]) -> std::collections::HashSet<String> {
    let por_id: std::collections::HashMap<&str, &Mensaje> =
        mensajes.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut vistos = std::collections::HashSet::new();
    let mut pendientes = std::collections::VecDeque::from([id.to_string()]);
    while let Some(c) = pendientes.pop_front() {
        let Some(c) = por_id.get(c.as_str()).and_then(|m| Carpeta::de_mensaje(m)) else {
            continue;
        };
        for p in c.paginas {
            if vistos.insert(p.id.clone()) {
                pendientes.push_back(p.id);
            }
        }
    }
    vistos
}

/// **Lo que no sale suelto en el chat porque lo representa una tarjeta que
/// si se ve** (Android `escondidosDelChat`). Las raices son los cuadernos de
/// `mensajes` que no estan dentro de ningun otro; se esconde todo lo que
/// cuelga de ellos, a cualquier profundidad. Lo que solo cuelga de cuadernos
/// metidos en un circulo (A dentro de B y B dentro de A: aqui no se deja
/// hacer, pero podria llegar de otro aparato) **no se esconde**.
pub fn escondidos_del_chat(mensajes: &[Mensaje]) -> std::collections::HashSet<String> {
    let mut hijos: std::collections::HashMap<String, Vec<String>> = Default::default();
    let mut orden = Vec::new();
    for m in mensajes {
        if let Some(c) = Carpeta::de_mensaje(m) {
            orden.push(m.id.clone());
            hijos.insert(m.id.clone(), c.paginas.into_iter().map(|p| p.id).collect());
        }
    }
    let contenidos: std::collections::HashSet<&String> = hijos.values().flatten().collect();
    let mut pendientes: std::collections::VecDeque<String> = orden
        .iter()
        .filter(|id| !contenidos.contains(id))
        .cloned()
        .collect();
    let mut alcanzados = std::collections::HashSet::new();
    while let Some(c) = pendientes.pop_front() {
        for h in hijos.get(&c).into_iter().flatten() {
            if alcanzados.insert(h.clone()) && hijos.contains_key(h) {
                pendientes.push_back(h.clone());
            }
        }
    }
    alcanzados
}

/// **Los cuadernos de `mensajes` que llevan dentro `id`** (directamente),
/// por su posicion.
pub fn donde_esta(id: &str, mensajes: &[Mensaje]) -> Vec<usize> {
    mensajes
        .iter()
        .enumerate()
        .filter(|(_, m)| Carpeta::de_mensaje(m).is_some_and(|c| c.contiene(id)))
        .map(|(i, _)| i)
        .collect()
}

/// **El camino de un cuaderno** desde el de mas fuera, por su posicion en
/// `mensajes`: el ultimo es el mismo. Si cuelga de varios, el primero; un
/// circulo se corta (Android `rutaDe`).
pub fn ruta_de(id: &str, mensajes: &[Mensaje]) -> Vec<usize> {
    let mut camino = Vec::new();
    let mut vistos = std::collections::HashSet::new();
    let mut actual = mensajes.iter().position(|m| m.id == id);
    while let Some(i) = actual {
        if !vistos.insert(mensajes[i].id.clone()) {
            break;
        }
        camino.insert(0, i);
        let aqui = mensajes[i].id.clone();
        actual = mensajes.iter().position(|m| {
            !vistos.contains(&m.id) && Carpeta::de_mensaje(m).is_some_and(|c| c.contiene(&aqui))
        });
    }
    camino
}

/// **De que grupo es una pieza**, para filtrar dentro de un cuaderno y para
/// el resumen de su tarjeta: lienzos y hojas, documentos, fotos, videos,
/// audio, notas y enlaces, cuadernos (y grabaciones) y lo demas. El mismo
/// orden que Android (`CarpetaDePaginas.Grupo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Grupo {
    Lienzo,
    Documento,
    Imagen,
    Video,
    Audio,
    Nota,
    Cuaderno,
    Otro,
}

impl Grupo {
    pub const TODOS: [Grupo; 8] = [
        Grupo::Lienzo,
        Grupo::Documento,
        Grupo::Imagen,
        Grupo::Video,
        Grupo::Audio,
        Grupo::Nota,
        Grupo::Cuaderno,
        Grupo::Otro,
    ];
}

/// De que [`Grupo`] es una pieza.
pub fn grupo_de(m: &Mensaje) -> Grupo {
    if es_carpeta(m) {
        return Grupo::Cuaderno;
    }
    if crate::cuaderno::es_video(m) {
        return Grupo::Video;
    }
    match &m.clase {
        Some(Clase::Dibujo | Clase::Pagina) => Grupo::Lienzo,
        Some(Clase::Otra(c)) if c == "TABLA" || c == "CROQUIS" => Grupo::Lienzo,
        Some(Clase::Imagen) => Grupo::Imagen,
        Some(Clase::Voz) => Grupo::Audio,
        Some(Clase::Nota) | None => Grupo::Nota,
        Some(Clase::Archivo) => Grupo::Documento,
        _ => Grupo::Otro,
    }
}

/// **Cuantas piezas hay de cada grupo**, en el orden de [`Grupo`] y sin los
/// que no tienen ninguna.
pub fn resumen<'a>(piezas: impl IntoIterator<Item = &'a Mensaje>) -> Vec<(Grupo, usize)> {
    let mut n = [0usize; 8];
    for m in piezas {
        n[grupo_de(m) as usize] += 1;
    }
    Grupo::TODOS
        .into_iter()
        .zip(n)
        .filter(|(_, k)| *k > 0)
        .collect()
}

/// El texto sin mayusculas ni tildes, para buscar («Cafe» encuentra «café»).
pub fn plano(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    s.to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// **Si la pieza `m`, con el titulo `titulo` en su cuaderno, sale al buscar
/// `consulta`**: por su titulo, su nombre, su texto o su transcripcion, sin
/// mirar mayusculas ni tildes. Una consulta vacia lo deja todo. El texto de
/// un subcuaderno (su JSON) no cuenta.
pub fn coincide(m: &Mensaje, titulo: &str, consulta: &str) -> bool {
    let q = plano(consulta.trim());
    if q.is_empty() {
        return true;
    }
    let texto = if es_carpeta(m) { "" } else { m.texto.as_str() };
    [
        titulo,
        m.nombre.as_str(),
        texto,
        m.transcripcion.as_deref().unwrap_or_default(),
    ]
    .iter()
    .any(|t| plano(t).contains(&q))
}

/// **Si una pieza es una hoja** (un lienzo, una pagina de un PDF, una foto):
/// las que siguen la serie de titulos del cuaderno («Dia 3» tras «Dia 2»).
/// Un documento, un audio o un subcuaderno entran sin titulo, y se ve su
/// nombre.
pub fn es_hoja(m: &Mensaje) -> bool {
    matches!(m.clase, Some(Clase::Dibujo | Clase::Pagina | Clase::Imagen)) && !es_carpeta(m)
}

impl Carpeta {
    /// **Mete una pagina delante de la de `antes_de`** (al final si es
    /// `None` o ya no esta). `false` si ya estaba o no lleva id. Es lo que
    /// hace soltar algo entre dos piezas.
    pub fn meter_antes(&mut self, id: &str, titulo: &str, antes_de: Option<&str>) -> bool {
        if !self.anadir(id, titulo) {
            return false;
        }
        if let Some(j) = antes_de.and_then(|b| self.posicion(b)) {
            let p = self.paginas.pop().expect("recien anadida");
            self.paginas.insert(j, p);
        }
        true
    }

    /// **Lleva la pagina `id` delante de la de `antes_de`** (al final si es
    /// `None`): reordenar arrastrando. Devuelve si cambio el orden; ponerla
    /// delante de si misma no lo cambia.
    pub fn colocar(&mut self, id: &str, antes_de: Option<&str>) -> bool {
        let Some(i) = self.posicion(id) else {
            return false;
        };
        if antes_de == Some(id) {
            return false;
        }
        let p = self.paginas.remove(i);
        let j = antes_de
            .and_then(|b| self.posicion(b))
            .unwrap_or(self.paginas.len());
        self.paginas.insert(j, p);
        i != j
    }
}

/// **El puesto final de lo que se arrastra** desde `desde` y se suelta en el
/// hueco `hueco` (0 es delante de la primera, `n` detras de la ultima,
/// contando la que se mueve). Soltar justo delante o detras de si misma la
/// deja donde estaba.
pub fn destino_al_soltar(desde: usize, hueco: usize) -> usize {
    if hueco > desde { hueco - 1 } else { hueco }
}

/// Lo que paso al meter (o mover) algo en un cuaderno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Movida {
    /// Entro, con este titulo (vacio: se ve su nombre).
    Puesta(String),
    /// Ya estaba (o, en el mismo, el orden no cambio).
    YaEstaba,
    /// No puede ir ahi: el mismo cuaderno, uno suyo, una grabacion, o ya no
    /// esta.
    NoPuede,
}

/// Como entra `m` en un cuaderno `c`: con el titulo de la serie si es una
/// hoja (`nombre_de_hoja` el suyo, sin extension; vacio si es el de serie),
/// sin titulo lo demas; en una grabacion, como adjunto. `misma`: se esta
/// reordenando dentro de el.
fn entrar(
    c: &mut Carpeta,
    m: &Mensaje,
    antes_de: Option<&str>,
    nombre_de_hoja: &str,
    por_defecto: &str,
    misma: bool,
) -> Movida {
    if misma {
        return if c.colocar(&m.id, antes_de) {
            Movida::Puesta(String::new())
        } else {
            Movida::YaEstaba
        };
    }
    if c.contiene(&m.id) {
        return Movida::YaEstaba;
    }
    if c.es_grabacion() {
        let t = if nombre_de_hoja.trim().is_empty() {
            m.nombre.trim().to_string()
        } else {
            nombre_de_hoja.to_string()
        };
        return if c.adjuntar(&m.id, &t) {
            Movida::Puesta(limpio(&t))
        } else {
            Movida::NoPuede
        };
    }
    let titulo = if es_hoja(m) {
        c.titulo_al_anadir(nombre_de_hoja, por_defecto)
    } else {
        String::new()
    };
    if c.meter_antes(&m.id, &titulo, antes_de) {
        Movida::Puesta(limpio(&titulo))
    } else {
        Movida::NoPuede
    }
}

/// Adonde va lo que se mete o se mueve.
#[derive(Debug, Clone, Copy)]
pub struct Destino<'a> {
    /// El `id` del cuaderno.
    pub carpeta: &'a str,
    /// Delante de que pieza (`None`: al final).
    pub antes_de: Option<&'a str>,
}

/// **Mete (o mueve) el mensaje `id` en el cuaderno `hacia`**, en memoria:
/// si viene de otro cuaderno (`desde`), sale de el solo si entro (o ya
/// estaba) en el nuevo. Con `desde == hacia`, reordena. `nombre_de_hoja` y
/// `por_defecto` son los del titulo de una hoja ([`entrar`]). Lo de dentro
/// de los cuadernos tocados se reescribe en su `texto`.
pub fn mover_entre(
    mensajes: &mut [Mensaje],
    id: &str,
    desde: Option<&str>,
    hacia: Destino<'_>,
    nombre_de_hoja: &str,
    por_defecto: &str,
) -> Movida {
    let (Some(m), Some(k)) = (
        mensajes.iter().find(|m| m.id == id).cloned(),
        mensajes.iter().position(|m| m.id == hacia.carpeta),
    ) else {
        return Movida::NoPuede;
    };
    let misma = desde == Some(hacia.carpeta);
    if !misma && !puede_ir_en(&m, &mensajes[k], mensajes) {
        return Movida::NoPuede;
    }
    let Some(mut c) = Carpeta::de_mensaje(&mensajes[k]) else {
        return Movida::NoPuede;
    };
    if misma && !c.contiene(id) {
        return Movida::NoPuede;
    }
    let r = entrar(
        &mut c,
        &m,
        hacia.antes_de,
        nombre_de_hoja,
        por_defecto,
        misma,
    );
    if matches!(r, Movida::Puesta(_)) {
        mensajes[k].texto = c.escribir();
    }
    if !misma
        && r != Movida::NoPuede
        && let Some(d) = desde
        && let Some(j) = mensajes.iter().position(|x| x.id == d)
        && let Some(mut v) = Carpeta::de_mensaje(&mensajes[j])
        && v.quitar(id)
    {
        mensajes[j].texto = v.escribir();
    }
    r
}

/// **[`mover_entre`] en el cuaderno de `dir`**, con el cerrojo tomado en
/// cada paso: primero entra en `hacia` y, solo si entro (o ya estaba), sale
/// de `desde`. Asi un corte en medio lo deja en los dos, nunca en ninguno.
pub fn mover_en_disco(
    dir: &std::path::Path,
    id: &str,
    desde: Option<&str>,
    hacia: Destino<'_>,
    nombre_de_hoja: &str,
    por_defecto: &str,
) -> std::io::Result<Movida> {
    let mensajes = crate::cuaderno::Cuaderno::leer_de(dir)?.mensajes;
    let (Some(m), Some(carpeta)) = (
        mensajes.iter().find(|m| m.id == id),
        mensajes.iter().find(|m| m.id == hacia.carpeta),
    ) else {
        return Ok(Movida::NoPuede);
    };
    let misma = desde == Some(hacia.carpeta);
    if !misma && !puede_ir_en(m, carpeta, &mensajes) {
        return Ok(Movida::NoPuede);
    }
    let mut r = Movida::NoPuede;
    cambiar_en_disco(dir, hacia.carpeta, |c| {
        if misma && !c.contiene(id) {
            return false;
        }
        r = entrar(c, m, hacia.antes_de, nombre_de_hoja, por_defecto, misma);
        matches!(r, Movida::Puesta(_))
    })?;
    if !misma
        && r != Movida::NoPuede
        && let Some(d) = desde
    {
        cambiar_en_disco(dir, d, |c| c.quitar(id))?;
    }
    Ok(r)
}

/// **Saca `id` de todos los cuadernos que lo llevan** («Sacar del
/// cuaderno» fuera de uno): el mensaje no se toca y vuelve a verse suelto en
/// el chat. Cuantos eran.
pub fn sacar_de_todas(dir: &std::path::Path, id: &str) -> std::io::Result<usize> {
    let mensajes = crate::cuaderno::Cuaderno::leer_de(dir)?.mensajes;
    let mut n = 0;
    for i in donde_esta(id, &mensajes) {
        let mut sacada = false;
        cambiar_en_disco(dir, &mensajes[i].id, |c| {
            sacada = c.quitar(id);
            sacada
        })?;
        n += usize::from(sacada);
    }
    Ok(n)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_llega_tarde_entra_en_su_minuto_y_no_al_final() {
        let mut c = Carpeta::grabacion("voz", 100_000);
        c.anadir_al_minuto("voz", "", 0);
        c.anadir_al_minuto("c1", "⏱ 0:10", 10_000);
        c.anadir_al_minuto("c3", "⏱ 1:00", 60_000);
        c.adjuntar("pdf", "Apuntes");
        assert!(c.anadir_en_su_minuto("movil", "📱 ⏱ 0:30", 30_000));
        assert!(c.anadir_en_su_minuto("tarde", "📱 ⏱ 1:30", 90_000));
        let ids: Vec<&str> = c.paginas.iter().map(|p| p.id.as_str()).collect();
        // Despues de lo grabado y antes de lo adjuntado.
        assert_eq!(ids, ["voz", "c1", "movil", "c3", "tarde", "pdf"]);
        assert_eq!(c.paginas[2].ms, Some(30_000));
        // Caso negativo: la misma no entra dos veces.
        assert!(!c.anadir_en_su_minuto("movil", "", 5));
        assert_eq!(c.len(), 6);
    }

    #[test]
    fn cambiar_en_disco_guarda_y_poda_lo_borrado() {
        let dir = std::env::temp_dir().join(format!("pixpin-carpeta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let carpeta = mensaje_nuevo("Diario", &sello(1));
        crate::cuaderno::anadir(&dir, &lienzo("a")).unwrap();
        crate::cuaderno::anadir(&dir, &carpeta).unwrap();
        let c = cambiar_en_disco(&dir, &carpeta.id, |c| {
            c.anadir("a", "Día 1") && c.anadir("fantasma", "Día 2")
        })
        .unwrap()
        .unwrap();
        // La que no existe se poda al leerla la proxima vez.
        assert_eq!(c.len(), 2);
        let c = cambiar_en_disco(&dir, &carpeta.id, |_| false)
            .unwrap()
            .unwrap();
        assert_eq!(c.len(), 1, "la pagina sin mensaje se fue");
        let leida = crate::cuaderno::Cuaderno::leer_de(&dir).unwrap();
        let m = leida.mensajes.iter().find(|m| m.id == carpeta.id).unwrap();
        assert_eq!(Carpeta::de_mensaje(m).unwrap().paginas[0].titulo, "Día 1");
        // Casos negativos: un mensaje que no es carpeta, o que no esta.
        assert!(cambiar_en_disco(&dir, "a", |_| true).unwrap().is_none());
        assert!(cambiar_en_disco(&dir, "nadie", |_| true).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn una_grabacion_es_reunion_si_su_nota_lleva_lo_de_una_reunion() {
        let c = Carpeta::grabacion("voz", 60_000);
        let clase = mensaje_de_grabacion("Clase", &c, &sello(1));
        let voz = Mensaje {
            id: "voz".into(),
            clase: Some(Clase::Voz),
            ..Default::default()
        };
        // Una nota a secas: clase.
        assert!(!es_reunion(&clase, &[voz.clone(), clase.clone()]));
        // Con sus temas, o con lo apuntado en vivo, o con clips: reunion.
        for clave in [
            crate::temas::TEMAS,
            crate::acta_viva::CLAVES[0],
            crate::presencial::CLIPS,
        ] {
            let mut v = voz.clone();
            v.resto.insert(clave.into(), serde_json::json!([]));
            assert!(es_reunion(&clase, &[v, clase.clone()]), "{clave}");
        }
        // Casos negativos: sin su nota, un cuaderno de paginas, o algo que
        // no es carpeta, no son reunion.
        let mut v = voz.clone();
        v.resto.insert("temas".into(), serde_json::json!([]));
        assert!(!es_reunion(&clase, std::slice::from_ref(&clase)));
        let paginas = mensaje_nuevo("Obra", &sello(2));
        assert!(!es_reunion(&paginas, &[v.clone(), paginas.clone()]));
        assert!(!es_reunion(&v, std::slice::from_ref(&v)));
    }

    fn sello(n: i64) -> Sello {
        Sello {
            cuando: 1_761_400_000_000 + n,
            numero: n,
            aparato: "K7Q2".into(),
            proyecto: "p1".into(),
        }
    }

    fn lienzo(id: &str) -> Mensaje {
        Mensaje {
            id: id.into(),
            clase: Some(Clase::Dibujo),
            referencia: Some(format!("dib-{id}")),
            ..Default::default()
        }
    }

    #[test]
    fn una_carpeta_nueva_es_un_mensaje_que_el_movil_ya_sabe_leer() {
        let m = mensaje_nuevo("  Diario de campo ", &sello(1));
        assert!(es_carpeta(&m));
        assert_eq!(m.nombre, "Diario de campo");
        assert_eq!(m.clase, Some(Clase::MiniApp));
        assert_eq!(m.miniapp.as_deref(), Some(MINIAPP));
        // Viaja por el hueco de las mini-apps: clase y palabra en el JSON.
        let linea = crate::cuaderno::linea_de(&m).unwrap();
        assert!(linea.contains("\"clase\":\"MINIAPP\""), "{linea}");
        assert!(linea.contains("\"miniapp\":\"carpeta\""), "{linea}");
        // Y se vuelve a leer igual de una linea del cuaderno.
        let leido = crate::cuaderno::Cuaderno::leer(&format!("{linea}\n"));
        assert_eq!(leido.mensajes.len(), 1);
        let c = Carpeta::de_mensaje(&leido.mensajes[0]).unwrap();
        assert!(c.is_empty());
        assert_eq!(c.formato, FORMATO);
        // Caso negativo: una tabla o una nota no son carpetas.
        let mut tabla = m.clone();
        tabla.miniapp = Some(crate::tabla::MINIAPP.into());
        assert!(!es_carpeta(&tabla) && Carpeta::de_mensaje(&tabla).is_none());
        assert!(!es_carpeta(&Mensaje::nota("hola", &sello(2))));
    }

    #[test]
    fn anadir_quitar_reordenar_y_renombrar() {
        let mut c = Carpeta::default();
        assert!(c.anadir("a", "Día 1"));
        assert!(c.anadir("b", "Día 2"));
        assert!(c.anadir("c", "Día 3"));
        assert!(
            !c.anadir("b", "otra vez"),
            "la misma hoja no entra dos veces"
        );
        assert!(!c.anadir("", "sin id"));
        let ids = |c: &Carpeta| c.paginas.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&c), ["a", "b", "c"]);

        assert!(c.mover(2, 0));
        assert_eq!(ids(&c), ["c", "a", "b"]);
        assert!(c.mover(0, 99), "de mas, al final");
        assert_eq!(ids(&c), ["a", "b", "c"]);
        assert!(c.subir(1));
        assert_eq!(ids(&c), ["b", "a", "c"]);
        assert!(c.bajar(1));
        assert_eq!(ids(&c), ["b", "c", "a"]);
        // Casos negativos: subir la primera, bajar la ultima, mover fuera.
        assert!(!c.subir(0));
        assert!(!c.bajar(2));
        assert!(!c.mover(5, 0));

        assert!(c.renombrar(0, "  Día\ndos  "));
        assert_eq!(c.paginas[0].titulo, "Día dos");
        assert!(!c.renombrar(0, "Día dos"), "igual no cambia nada");
        assert!(!c.renombrar(9, "x"));

        assert!(c.quitar("c"));
        assert!(!c.quitar("c"));
        assert_eq!(ids(&c), ["b", "a"]);
    }

    #[test]
    fn el_titulo_siguiente_cuenta_el_ultimo_numero() {
        assert_eq!(siguiente_titulo("Día 2").as_deref(), Some("Día 3"));
        assert_eq!(siguiente_titulo("Semana 4").as_deref(), Some("Semana 5"));
        assert_eq!(siguiente_titulo("Página 7").as_deref(), Some("Página 8"));
        assert_eq!(siguiente_titulo("Día 09").as_deref(), Some("Día 10"));
        assert_eq!(siguiente_titulo("Día 9").as_deref(), Some("Día 10"));
        assert_eq!(
            siguiente_titulo("Día 2 · lunes").as_deref(),
            Some("Día 3 · lunes")
        );
        assert_eq!(siguiente_titulo("12").as_deref(), Some("13"));
        // Casos negativos: sin numero, o un numero que no es una cuenta.
        assert_eq!(siguiente_titulo("Prólogo"), None);
        assert_eq!(siguiente_titulo(""), None);
        assert_eq!(siguiente_titulo("Foto 20261024103000"), None);

        let mut c = Carpeta::default();
        assert_eq!(c.titulo_siguiente("Página"), "Página 1");
        c.anadir("a", "Día 1");
        c.anadir("b", "Día 2");
        assert_eq!(c.titulo_siguiente("Página"), "Día 3");
        c.anadir("c", "Epílogo");
        assert_eq!(
            c.titulo_siguiente("Página"),
            "Página 4",
            "la ultima sin numero: el de serie con su puesto"
        );
    }

    #[test]
    fn una_hoja_que_ya_existia_entra_con_la_serie_o_con_su_nombre() {
        let mut c = Carpeta::default();
        assert_eq!(
            c.titulo_al_anadir("Plano de la casa", "Página"),
            "Plano de la casa"
        );
        assert_eq!(c.titulo_al_anadir("  ", "Página"), "Página 1");
        c.anadir("a", "Día 1");
        assert_eq!(c.titulo_al_anadir("Lienzo", "Página"), "Día 2");
    }

    #[test]
    fn un_mensaje_borrado_desaparece_sin_romper_la_carpeta() {
        let mut c = Carpeta::default();
        c.anadir("a", "Día 1");
        c.anadir("b", "Día 2");
        c.anadir("c", "Día 3");
        // El chat sin la «b» (se borro), y con otras cosas en medio.
        let mensajes = vec![
            lienzo("c"),
            Mensaje::nota("en medio", &sello(5)),
            lienzo("a"),
        ];
        let vivas = c.vivas(&mensajes);
        let titulos: Vec<&str> = vivas.iter().map(|(_, p)| p.titulo.as_str()).collect();
        assert_eq!(titulos, ["Día 1", "Día 3"], "en el orden de la carpeta");
        assert_eq!(vivas[0].0, 2, "con su sitio en el chat");
        assert_eq!(vivas[1].0, 0);
        let quitadas = c.podar(|id| mensajes.iter().any(|m| m.id == id));
        assert_eq!(quitadas, 1);
        assert_eq!(c.len(), 2);
        assert_eq!(c.titulo_siguiente("Página"), "Día 4");
        // Caso negativo: sin nada borrado, podar no quita nada.
        assert_eq!(c.podar(|_| true), 0);
    }

    #[test]
    fn leer_y_escribir_conserva_lo_que_no_se_entiende() {
        let texto = r#"{"formato":2,"portada":"azul","paginas":[{"id":"a","titulo":"Día 1","color":"rojo"},{"id":"b"}]}"#;
        let mut c = Carpeta::leer(texto).unwrap();
        assert_eq!(c.formato, 2, "una version mas nueva se respeta");
        assert_eq!(c.len(), 2);
        assert_eq!(c.paginas[1].titulo, "");
        c.anadir("c", "Día 3");
        let escrito = c.escribir();
        let otra = Carpeta::leer(&escrito).unwrap();
        assert_eq!(otra, c);
        assert_eq!(otra.resto.get("portada"), Some(&serde_json::json!("azul")));
        assert_eq!(
            otra.paginas[0].resto.get("color"),
            Some(&serde_json::json!("rojo"))
        );
        assert_eq!(otra.formato, 2);
        // Vacio es una carpeta vacia; lo que no es JSON, un error.
        assert!(Carpeta::leer("  ").unwrap().is_empty());
        assert!(Carpeta::leer("no es json").is_err());
    }

    #[test]
    fn que_puede_ir_en_una_carpeta() {
        assert!(puede_ir(&lienzo("a")));
        assert!(puede_ir(&Mensaje::nota("una nota", &sello(1))));
        // Casos negativos: otra carpeta y un mensaje de sistema.
        assert!(!puede_ir(&mensaje_nuevo("Otra", &sello(2))));
        let mut sistema = lienzo("x");
        sistema.id = "auto-figuras".into();
        assert!(!puede_ir(&sistema));
    }

    #[test]
    fn las_carpetas_de_una_conversacion() {
        let mensajes = vec![
            lienzo("a"),
            mensaje_nuevo("Diario", &sello(1)),
            Mensaje::nota("x", &sello(2)),
            mensaje_nuevo("Obra", &sello(3)),
        ];
        assert_eq!(carpetas_de(&mensajes), [1, 3]);
        assert!(carpetas_de(&mensajes[..1]).is_empty());
    }

    #[test]
    fn la_carpeta_de_una_grabacion_lleva_su_voz_su_duracion_y_sus_minutos() {
        let mut c = Carpeta::grabacion("v", 5_400_000);
        c.video = "video".into();
        assert!(c.es_grabacion());
        assert!(c.anadir_al_minuto("v", "", 0));
        assert!(c.anadir_al_minuto("video", "", 0));
        assert!(c.anadir_al_minuto("f1", "⏱ 01:05", 65_000));
        assert!(
            !c.anadir_al_minuto("f1", "otra vez", 9),
            "no entra dos veces"
        );
        let m = mensaje_de_grabacion("  Clase 25-10 10h58 ", &c, &sello(1));
        assert!(es_carpeta(&m) && es_grabacion(&m));
        assert_eq!(m.nombre, "Clase 25-10 10h58");
        // Lo que se escribe: el tipo, la voz, la duracion y los minutos.
        let texto = &m.texto;
        assert!(texto.contains("\"tipo\":\"grabacion\""), "{texto}");
        assert!(texto.contains("\"voz\":\"v\""), "{texto}");
        assert!(texto.contains("\"duracionMs\":5400000"), "{texto}");
        assert!(texto.contains("\"ms\":65000"), "{texto}");
        assert!(texto.contains("\"video\":\"video\""), "{texto}");
        let capturas: Vec<&str> = c.capturas().map(|p| p.id.as_str()).collect();
        assert_eq!(capturas, ["f1"], "ni la nota ni el video");
        let leida = Carpeta::de_mensaje(&m).unwrap();
        assert_eq!(leida, c);
        assert_eq!(leida.paginas[2].ms, Some(65_000));
        // Caso negativo: una carpeta de paginas no escribe nada de eso.
        let normal = mensaje_nuevo("Diario", &sello(2));
        assert!(!es_grabacion(&normal));
        assert_eq!(normal.texto, r#"{"formato":1,"paginas":[]}"#);
    }

    #[test]
    fn un_pc_de_antes_conserva_lo_de_la_grabacion_y_la_lee_como_carpeta() {
        // Lo que escribe un PC de antes de las grabaciones: sin los campos.
        let viejo = r#"{"formato":1,"paginas":[{"id":"a","titulo":"Día 1"}]}"#;
        let c = Carpeta::leer(viejo).unwrap();
        assert!(!c.es_grabacion());
        assert_eq!(c.paginas[0].ms, None);
        assert!(!c.escribir().contains("\"ms\""), "sin minuto no se escribe");
        // Y lo que lee de una grabacion lo trata como una carpeta mas.
        let nuevo = r#"{"formato":1,"tipo":"grabacion","voz":"v","duracionMs":9,"paginas":[{"id":"v","titulo":"","ms":0}]}"#;
        let c = Carpeta::leer(nuevo).unwrap();
        assert!(c.es_grabacion());
        assert_eq!((c.voz.as_str(), c.duracion_ms), ("v", 9));
        assert_eq!(Carpeta::leer(&c.escribir()).unwrap(), c);
    }

    #[test]
    fn lo_de_dentro_de_cualquier_carpeta_no_sale_suelto() {
        let mut g = Carpeta::grabacion("v", 1000);
        g.anadir_al_minuto("v", "", 0);
        g.anadir_al_minuto("f1", "", 500);
        let mut diario = Carpeta::default();
        diario.anadir("a", "Día 1");
        let mensajes = vec![
            lienzo("a"),
            Mensaje::nota("v", &sello(1)),
            mensaje_de_grabacion("Clase", &g, &sello(2)),
            Mensaje::miniapp(MINIAPP, "Diario", &diario.escribir(), &sello(3)),
        ];
        let dentro = dentro_de_carpetas(&mensajes);
        assert!(dentro.contains("v") && dentro.contains("f1"));
        assert!(dentro.contains("a"), "la pagina de un cuaderno, tambien");
        assert_eq!(dentro.len(), 3);
        // Caso negativo: sin carpetas, nada esta dentro.
        assert!(dentro_de_carpetas(&mensajes[..2]).is_empty());
    }

    #[test]
    fn lo_adjuntado_a_la_clase_va_aparte_de_lo_grabado() {
        let mut c = Carpeta::grabacion("v", 1000);
        c.anadir_al_minuto("v", "", 0);
        c.anadir_al_minuto("f1", "⏱ 0:01", 1000);
        assert!(c.adjuntar("pdf", "Apuntes"));
        assert!(!c.adjuntar("f1", "otra vez"), "lo que ya estaba no entra");
        let ids = |v: Vec<&Pagina>| v.into_iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(c.de_la_grabacion().collect()), ["v", "f1"]);
        assert_eq!(ids(c.adjuntos().collect()), ["pdf"]);
        assert_eq!(
            ids(c.capturas().collect()),
            ["f1"],
            "un adjunto no es captura"
        );
        let texto = c.escribir();
        assert!(texto.contains("\"adjunto\":true"), "{texto}");
        assert_eq!(texto.matches("adjunto").count(), 1, "solo en el adjunto");
        assert_eq!(Carpeta::leer(&texto).unwrap(), c);
    }

    // --- El cuaderno como carpeta de un proyecto (17-nov-2026) -------------

    fn cuaderno(id: &str, nombre: &str, dentro: &[&str]) -> Mensaje {
        let mut c = Carpeta::default();
        for d in dentro {
            c.anadir(d, "");
        }
        let mut m = Mensaje::miniapp(MINIAPP, nombre, &c.escribir(), &sello(9));
        m.id = id.into();
        m
    }

    fn con_clase(id: &str, clase: Clase, nombre: &str) -> Mensaje {
        Mensaje {
            id: id.into(),
            clase: Some(clase),
            nombre: nombre.into(),
            ..Default::default()
        }
    }

    fn ids_de(m: &Mensaje) -> Vec<String> {
        Carpeta::de_mensaje(m)
            .unwrap()
            .paginas
            .into_iter()
            .map(|p| p.id)
            .collect()
    }

    #[test]
    fn en_un_cuaderno_cabe_de_todo_y_tambien_otro_cuaderno() {
        let obra = cuaderno("obra", "Obra", &[]);
        let planos = cuaderno("planos", "Planos", &[]);
        let pdf = con_clase("pdf", Clase::Archivo, "Memoria.pdf");
        let todos = vec![obra.clone(), planos.clone(), pdf.clone()];
        assert!(puede_meterse(&pdf) && puede_meterse(&planos));
        assert!(puede_ir_en(&pdf, &obra, &todos));
        assert!(puede_ir_en(&planos, &obra, &todos), "un subcuaderno");
        // Casos negativos: en si mismo, en algo que no es cuaderno, lo de
        // sistema y un cuaderno dentro de una grabacion.
        assert!(!puede_ir_en(&obra, &obra, &todos));
        assert!(!puede_ir_en(&planos, &pdf, &todos));
        let mut sistema = cuaderno("auto-x", "X", &[]);
        sistema.id = "auto-x".into();
        assert!(!puede_meterse(&sistema));
        let g = mensaje_de_grabacion("Clase", &Carpeta::grabacion("v", 9), &sello(3));
        assert!(!puede_ir_en(&planos, &g, &todos));
        assert!(puede_ir_en(&pdf, &g, &todos), "un archivo, como adjunto");
    }

    #[test]
    fn no_se_hacen_circulos_ni_en_uno_de_dentro() {
        let todos = vec![
            cuaderno("obra", "Obra", &["planos"]),
            cuaderno("planos", "Planos", &["fachada", "a"]),
            cuaderno("fachada", "Fachada", &["b"]),
            lienzo("a"),
            lienzo("b"),
        ];
        let d = descendientes("obra", &todos);
        for id in ["planos", "fachada", "a", "b"] {
            assert!(d.contains(id), "{id}");
        }
        assert!(!d.contains("obra"));
        // Obra no puede entrar en Fachada (cuelga de ella), Fachada en Obra si.
        assert!(!puede_ir_en(&todos[0], &todos[2], &todos));
        assert!(puede_ir_en(&todos[2], &todos[0], &todos));
        // El camino, del de mas fuera al mismo.
        let nombres: Vec<&str> = ruta_de("fachada", &todos)
            .into_iter()
            .map(|i| todos[i].nombre.as_str())
            .collect();
        assert_eq!(nombres, ["Obra", "Planos", "Fachada"]);
        assert!(ruta_de("nadie", &todos).is_empty());
        assert_eq!(donde_esta("a", &todos), [1]);
    }

    #[test]
    fn solo_se_esconde_lo_que_tiene_su_tarjeta_a_la_vista() {
        let todos = vec![
            cuaderno("obra", "Obra", &["planos", "a"]),
            cuaderno("planos", "Planos", &["b"]),
            lienzo("a"),
            lienzo("b"),
            lienzo("suelto"),
            // Un circulo llegado de otro aparato: nada suyo se esconde.
            cuaderno("x", "X", &["y", "c"]),
            cuaderno("y", "Y", &["x"]),
            lienzo("c"),
        ];
        let e = escondidos_del_chat(&todos);
        let mut v: Vec<&str> = e.iter().map(String::as_str).collect();
        v.sort();
        assert_eq!(v, ["a", "b", "planos"]);
        assert!(!e.contains("obra") && !e.contains("suelto") && !e.contains("c"));
    }

    #[test]
    fn los_grupos_el_resumen_y_buscar_sin_tildes() {
        let mut video = con_clase("v", Clase::Archivo, "obra.mp4");
        video.texto = String::new();
        let piezas = [
            lienzo("a"),
            con_clase("p", Clase::Archivo, "Presupuesto.xlsx"),
            con_clase("f", Clase::Imagen, "foto.jpg"),
            video,
            con_clase("m", Clase::Voz, "nota.m4a"),
            Mensaje::nota("Llamar al fontanero", &sello(1)),
            cuaderno("c", "Planos", &[]),
            con_clase("t", Clase::MiniApp, "Tareas"),
        ];
        let grupos: Vec<Grupo> = piezas.iter().map(grupo_de).collect();
        assert_eq!(grupos, Grupo::TODOS);
        let r = resumen(&piezas[..3]);
        assert_eq!(
            r,
            [
                (Grupo::Lienzo, 1),
                (Grupo::Documento, 1),
                (Grupo::Imagen, 1)
            ]
        );
        assert!(resumen(std::iter::empty()).is_empty());
        let nota = &piezas[5];
        assert!(coincide(nota, "", "FONTÁNERO"));
        assert!(coincide(&piezas[1], "", "presu"));
        assert!(coincide(&piezas[0], "Día 1", "dia"));
        assert!(coincide(nota, "", "   "), "vacia lo deja todo");
        // Casos negativos: lo que no esta, y el JSON de un subcuaderno.
        assert!(!coincide(nota, "", "electricista"));
        assert!(!coincide(&piezas[6], "", "formato"));
        assert!(es_hoja(&piezas[0]) && es_hoja(&piezas[2]));
        assert!(!es_hoja(&piezas[1]) && !es_hoja(&piezas[6]));
    }

    #[test]
    fn meter_entre_dos_y_reordenar_por_id() {
        let mut c = Carpeta::default();
        for id in ["a", "b", "c"] {
            c.anadir(id, "");
        }
        let ids = |c: &Carpeta| c.paginas.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        assert!(c.meter_antes("n", "", Some("b")));
        assert_eq!(ids(&c), ["a", "n", "b", "c"]);
        assert!(c.meter_antes("z", "", None));
        assert!(c.meter_antes("y", "", Some("no-esta")), "al final");
        assert_eq!(ids(&c), ["a", "n", "b", "c", "z", "y"]);
        assert!(!c.meter_antes("a", "", Some("c")), "ya estaba");
        assert!(c.colocar("y", Some("a")));
        assert_eq!(ids(&c), ["y", "a", "n", "b", "c", "z"]);
        assert!(c.colocar("y", None));
        assert_eq!(ids(&c), ["a", "n", "b", "c", "z", "y"]);
        // Casos negativos: delante de si misma, delante de la siguiente (no
        // cambia nada) y una que no esta.
        assert!(!c.colocar("b", Some("b")));
        assert!(!c.colocar("b", Some("c")));
        assert!(!c.colocar("no", None));
        assert_eq!(ids(&c), ["a", "n", "b", "c", "z", "y"]);
    }

    #[test]
    fn el_puesto_al_soltar_cuenta_el_hueco_que_deja() {
        // De la 1 al hueco 3 (entre la 2 y la 3): queda en el puesto 2.
        assert_eq!(destino_al_soltar(1, 3), 2);
        assert_eq!(destino_al_soltar(3, 0), 0);
        assert_eq!(destino_al_soltar(0, 4), 3, "al final de cuatro");
        // Delante o detras de si misma: no se mueve.
        assert_eq!(destino_al_soltar(2, 2), 2);
        assert_eq!(destino_al_soltar(2, 3), 2);
        let mut c = Carpeta::default();
        for id in ["a", "b", "c", "d"] {
            c.anadir(id, "");
        }
        assert!(c.mover(1, destino_al_soltar(1, 3)));
        let ids: Vec<&str> = c.paginas.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "b", "d"]);
    }

    #[test]
    fn mover_entre_cuadernos_dentro_y_fuera_de_un_subcuaderno() {
        let mut todos = vec![
            cuaderno("obra", "Obra", &["planos", "a"]),
            cuaderno("planos", "Planos", &["b"]),
            lienzo("a"),
            lienzo("b"),
            con_clase("pdf", Clase::Archivo, "Memoria.pdf"),
        ];
        let aqui = |carpeta, antes_de| Destino { carpeta, antes_de };
        // Del chat a Obra, delante de «a»: un documento entra sin titulo.
        let r = mover_entre(
            &mut todos,
            "pdf",
            None,
            aqui("obra", Some("a")),
            "",
            "Página",
        );
        assert_eq!(r, Movida::Puesta(String::new()));
        assert_eq!(ids_de(&todos[0]), ["planos", "pdf", "a"]);
        // De Obra a su subcuaderno Planos (arrastrar sobre el).
        let r = mover_entre(
            &mut todos,
            "a",
            Some("obra"),
            aqui("planos", None),
            "",
            "Página",
        );
        assert_eq!(
            r,
            Movida::Puesta("Página 2".into()),
            "una hoja, con la serie"
        );
        assert_eq!(ids_de(&todos[0]), ["planos", "pdf"]);
        assert_eq!(ids_de(&todos[1]), ["b", "a"]);
        // Y de vuelta fuera (soltar en el camino «Obra ›»).
        let r = mover_entre(
            &mut todos,
            "b",
            Some("planos"),
            aqui("obra", Some("planos")),
            "Plano",
            "Página",
        );
        assert!(matches!(r, Movida::Puesta(_)));
        assert_eq!(ids_de(&todos[0]), ["b", "planos", "pdf"]);
        assert_eq!(ids_de(&todos[1]), ["a"]);
        // Reordenar en el mismo.
        let r = mover_entre(
            &mut todos,
            "pdf",
            Some("obra"),
            aqui("obra", Some("b")),
            "",
            "",
        );
        assert!(matches!(r, Movida::Puesta(_)));
        assert_eq!(ids_de(&todos[0]), ["pdf", "b", "planos"]);
        // Casos negativos: Obra dentro de Planos (circulo) no toca nada; lo
        // que ya esta da YaEstaba y sale del de origen igual.
        let antes: Vec<String> = todos.iter().map(|m| m.texto.clone()).collect();
        let r = mover_entre(&mut todos, "obra", None, aqui("planos", None), "", "");
        assert_eq!(r, Movida::NoPuede);
        assert_eq!(
            todos.iter().map(|m| m.texto.clone()).collect::<Vec<_>>(),
            antes
        );
        assert_eq!(
            mover_entre(
                &mut todos,
                "pdf",
                Some("obra"),
                aqui("obra", Some("b")),
                "",
                ""
            ),
            Movida::YaEstaba
        );
        assert_eq!(
            mover_entre(&mut todos, "nadie", None, aqui("obra", None), "", ""),
            Movida::NoPuede
        );
    }

    #[test]
    fn mover_y_sacar_en_disco() {
        let dir = std::env::temp_dir().join(format!("pixpin-cuadernos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for m in [
            cuaderno("obra", "Obra", &["a"]),
            cuaderno("planos", "Planos", &[]),
            lienzo("a"),
        ] {
            crate::cuaderno::anadir(&dir, &m).unwrap();
        }
        let r = mover_en_disco(
            &dir,
            "a",
            Some("obra"),
            Destino {
                carpeta: "planos",
                antes_de: None,
            },
            "",
            "Página",
        )
        .unwrap();
        assert!(matches!(r, Movida::Puesta(_)));
        let leidos = crate::cuaderno::Cuaderno::leer_de(&dir).unwrap().mensajes;
        let de = |id: &str| ids_de(leidos.iter().find(|m| m.id == id).unwrap());
        assert!(de("obra").is_empty());
        assert_eq!(de("planos"), ["a"]);
        // Planos dentro de Obra, y luego no se puede al reves.
        let dentro = Destino {
            carpeta: "obra",
            antes_de: None,
        };
        assert!(matches!(
            mover_en_disco(&dir, "planos", None, dentro, "", "").unwrap(),
            Movida::Puesta(_)
        ));
        let al_reves = Destino {
            carpeta: "planos",
            antes_de: None,
        };
        assert_eq!(
            mover_en_disco(&dir, "obra", None, al_reves, "", "").unwrap(),
            Movida::NoPuede
        );
        assert_eq!(sacar_de_todas(&dir, "a").unwrap(), 1);
        assert_eq!(
            sacar_de_todas(&dir, "a").unwrap(),
            0,
            "ya no esta en ninguno"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **Lo que escribe Android se lee y se reescribe byte a byte igual**
    /// (`CarpetaDePaginas.escribir`: las claves en el mismo orden). Y el orden
    /// libre no anade claves: es el de `paginas`.
    #[test]
    fn lo_de_android_se_reescribe_igual_y_el_orden_no_anade_claves() {
        let muestras = [
            r#"{"formato":1,"paginas":[]}"#,
            r#"{"formato":1,"paginas":[{"id":"1761400000000","titulo":"Día 1"},{"id":"1761486400000","titulo":"Día 2"}]}"#,
            r#"{"formato":1,"tipo":"grabacion","voz":"1761400000001","video":"1761400000002","duracionMs":5400000,"paginas":[{"id":"1761400000001","titulo":"","ms":0},{"id":"1761400000002","titulo":"","ms":0},{"id":"1761400000003","titulo":"⏱ 1:05","ms":65000},{"id":"9","titulo":"Apuntes","adjunto":true}]}"#,
            // Un subcuaderno y un PDF: solo ids, como cualquier pagina.
            r#"{"formato":1,"paginas":[{"id":"1763390000000","titulo":""},{"id":"pdf-1","titulo":""},{"id":"a","titulo":"Día 1"}]}"#,
        ];
        for t in muestras {
            assert_eq!(Carpeta::leer(t).unwrap().escribir(), t);
        }
        let mut c = Carpeta::leer(muestras[3]).unwrap();
        assert!(c.colocar("a", Some("1763390000000")));
        assert_eq!(
            c.escribir(),
            r#"{"formato":1,"paginas":[{"id":"a","titulo":"Día 1"},{"id":"1763390000000","titulo":""},{"id":"pdf-1","titulo":""}]}"#
        );
    }
}
