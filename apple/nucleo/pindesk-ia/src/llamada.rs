//! **La llamada con IA** (Android v0.206.0 y `49a3cfb8`, 11-nov-2026; el
//! usuario: «cuando llame para recordar, que la IA responda a lo que le pida
//! en ese momento, como anadir una tarea o marcarla como hecha; que conteste
//! en vivo con su voz; esta conversacion, con el modelo mas barato, y lo
//! hablado se pasa a una IA mas fuerte que lo ejecuta y responde por el chat
//! de IA»).
//!
//! Cualquier llamada de la app (la llamada secreta de una nota de voz, la
//! clase del horario): si se cuelga sin contestar, fue un recordatorio; si se
//! contesta, tras el recado **habla la IA**:
//!
//! 1. **El modelo rapido** (Claude Haiku o DeepSeek Flash, sin pensar) dice
//!    que toca y lo mas urgente de lo pendiente, y conversa por turnos. **No
//!    toca nada**: entiende que se quiere y pregunta lo que falte. Puede
//!    **mirar** las tareas (`consultar_tareas`, solo leer, en el PC y al
//!    instante).
//! 2. **Al colgar**, lo hablado ([`LlamadaConIa::pedido`]) va al chat
//!    «Asistente» y lo hace **el modelo fuerte** con las herramientas de
//!    siempre.
//!
//! **Recuerda toda la llamada**: cada turno lleva la conversacion entera
//! (lo dicho, lo que miro y lo cortado). **Se la puede interrumpir**
//! ([`LlamadaConIa::interrumpir`]): lo que aun no dijo ni se pide ni se dice,
//! y lo ya dicho queda acabado en «…». **Frase a frase**: la respuesta llega
//! en streaming y cada frase acabada sale en cuanto llega, para que la voz
//! empiece con la primera mientras el modelo escribe el resto.
//!
//! Aqui lo que no necesita Windows (es `asistente/LlamadaConIa.kt`): las
//! instrucciones, los turnos, el fin, la interrupcion y el pedido. La
//! ventana, el microfono y la voz son de la app (`apps/pindesk/src/llamada`).
//!
//! **Turnos mas fluidos** (Android `17c5cf1b` y `d7011b37`, 14-nov-2026,
//! con ideas de Pipecat y LiveKit Agents, reescritas):
//! - **Las marcas ● ◐ ○** ([`Marca`]): la respuesta empieza diciendo si lo
//!   ultimo del usuario estaba completo; con ◐ (se corto a media frase) u ○
//!   (pidio tiempo) no se dice nada y se le sigue escuchando.
//! - **El primer trozo antes** ([`sacar_frases_desde`]): sin frase acabada,
//!   la primera coma tras cinco palabras (o lo que haya a las doce): la voz
//!   empieza antes. Sin partir en «Sr.».
//! - **Al cortarla queda lo que se oyo** ([`LlamadaConIa::interrumpir_con`]).
//! - **La respuesta adelantada** ([`LlamadaConIa::oir_adelantado`],
//!   [`LlamadaConIa::retirar`]): se pide en la pausa y se tira si sigue.
//! - **Lo que aprendio de como le gustan las llamadas** ([`Datos::preferencias`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use crate::ErrorIa;
use crate::herramientas::Herramienta;
#[cfg(test)]
use crate::motor::LlamadaCruda;
use crate::motor::{Mensaje, Motor, Parte, Peticion, Rol, Seguir, Trozo};

/// Lo que la IA pone al final para colgar.
pub const FIN: &str = "[COLGAR]";
/// Respuestas cortas: una o dos frases.
pub const MAX_TOKENS: u32 = 300;
/// Las veces que puede mirar en la app en un mismo turno.
pub const VUELTAS: usize = 3;
/// Lo que puede mirar en una llamada: solo leer.
pub const SOLO_LEER: [&str; 1] = ["consultar_tareas"];
/// Lo mas de lo pendiente que va en las instrucciones.
pub const MAX_PENDIENTES: usize = 6_000;
/// El primer «mensaje» del usuario: acaba de contestar.
pub const CONTESTO: &str = "(El usuario acaba de contestar la llamada.)";
/// Le toca a la IA sin que el usuario haya dicho nada.
pub const SILENCIO: &str = "(El usuario no dice nada.)";
/// Callado esto, la IA pregunta si sigue ahi (antes 20 s, y se notaba
/// muerto); la segunda vez, [`SILENCIO_OTRA_MS`]; a la tercera se despide.
pub const SILENCIO_MS: u64 = 9_000;
pub const SILENCIO_OTRA_MS: u64 = 10_000;
/// Tras ◐ (se corto) y tras ○ (pidio tiempo), lo que se le deja antes de
/// empujarle.
pub const ESPERA_CORTADA_MS: u64 = 5_000;
pub const ESPERA_TIEMPO_MS: u64 = 10_000;
/// Se quedo callado sin acabar la frase.
pub const NO_ACABO: &str = "(Se quedó callado sin acabar la frase: contéstale con lo que tengas o pregúntale cómo seguía. Empieza con ●.)";
/// Ya paso un rato desde que pidio tiempo.
pub const PIDIO_TIEMPO: &str = "(Ya ha pasado un rato desde que pidió tiempo: pregúntale con calma si ya lo tiene. Empieza con ●.)";
/// El primer trozo: la primera coma tras estas palabras…
pub const PALABRAS_PRIMER_TROZO: usize = 5;
/// …o lo que haya a las doce.
pub const PALABRAS_SIN_COMA: usize = 12;

/// **Como acabo lo ultimo que dijo el usuario**, segun la marca con que
/// empieza la respuesta (el `UserTurnCompletionMixin` de Pipecat, BSD-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    /// Completo: la IA contesta.
    Completa,
    /// Se corto a media frase: se espera a que siga.
    Cortada,
    /// Pidio tiempo: se le deja.
    PideTiempo,
}

impl Marca {
    pub fn signo(self) -> char {
        match self {
            Marca::Completa => '●',
            Marca::Cortada => '◐',
            Marca::PideTiempo => '○',
        }
    }

    fn de_u8(n: u8) -> Option<Marca> {
        match n {
            1 => Some(Marca::Completa),
            2 => Some(Marca::Cortada),
            3 => Some(Marca::PideTiempo),
            _ => None,
        }
    }

    fn a_u8(m: Option<Marca>) -> u8 {
        match m {
            None => 0,
            Some(Marca::Completa) => 1,
            Some(Marca::Cortada) => 2,
            Some(Marca::PideTiempo) => 3,
        }
    }
}
/// La pausa que da por acabada una frase (lo oido deja de cambiar).
pub const FIN_DE_FRASE_MS: u64 = 700;
/// Lo que dura como mucho una llamada con IA.
pub const MAXIMO_MS: u64 = 10 * 60_000;
/// Las palabras que tiene que haber para que hablarle encima la corte.
pub const PALABRAS_PARA_CORTAR: usize = 2;

/// Un turno de la conversacion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turno {
    pub del_usuario: bool,
    pub texto: String,
}

/// Lo que sabe la llamada al empezar.
#[derive(Debug, Clone, Default)]
pub struct Datos {
    /// Quien «llama» (el nombre de la llamada o de la clase).
    pub nombre: String,
    /// Lo que se le leyo al contestar («Recuerda: comprar el cargador»).
    pub recado: Option<String>,
    /// Lo pendiente, como lo da `consultar_tareas`, o `None` si no se leyo.
    pub pendientes: Option<String>,
    /// La fecha y la hora de ahora, en palabras.
    pub ahora: String,
    /// El idioma en que contestar, con su nombre («español», «English»).
    pub idioma: String,
    /// **El segundo idioma que entiende** (Android `49ee1085`, «inglés», o
    /// `None`): con el, contesta en el idioma de la ultima frase del usuario
    /// (en el primero si duda); sin el, en el primero, como siempre.
    pub segundo_idioma: Option<String>,
    /// El id de esta llamada: todos sus turnos van con el al servidor
    /// (`x-pindesk-grupo`).
    pub grupo: String,
    /// La llamada la pidio el usuario («Llamar a la IA…» de la bandeja) y
    /// no un recordatorio.
    pub la_pidio: bool,
    /// **Lo que sabe de como le gustan las llamadas** (lo apuntado al colgar
    /// las anteriores, `llamadas.md` de la memoria): da forma al saludo.
    pub preferencias: Vec<String>,
}

/// **En que idioma contesta** (sin el punto final): en `idioma`; con un
/// `segundo` distinto, en el de la ultima frase del usuario (si mezcla o no
/// esta claro, en el primero). Android `DosIdiomas.comoContestar`.
pub fn como_contestar(idioma: &str, segundo: Option<&str>) -> String {
    let Some(s) = segundo
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(idioma.trim()))
    else {
        return format!("Contesta en {idioma}");
    };
    format!(
        "Te puede hablar en {idioma} o en {s}, y mezclarlos (lo que oyes puede venir mitad y mitad). Contesta en el idioma de su última frase: si te habla en {s}, en {s}; si mezcla o dudas, en {idioma}"
    )
}

/// Lo que hace una herramienta de mirar (nombre y argumentos en JSON):
/// el resultado, o «ERROR: …».
pub type Mirar = Box<dyn Fn(&str, &str) -> String + Send + Sync>;

#[derive(Default)]
struct Dentro {
    turnos: Vec<Turno>,
    /// **Toda la conversacion** tal como la ve el modelo: va entera en cada
    /// turno.
    historial: Vec<Mensaje>,
    /// Donde iba la conversacion al interrumpir: lo ya dicho de la respuesta
    /// cortada va ahi, antes de lo que siguio.
    corte: Option<(usize, usize)>,
    /// La ronda de [`LlamadaConIa::contestar`] que esta escribiendo (0:
    /// ninguna).
    respondiendo: u64,
    /// Lo que el usuario llego a oir de la respuesta cortada.
    oido_al_cortar: Option<String>,
    /// Donde quedo la ultima respuesta entera, por si se la corta mientras
    /// aun suena.
    ultima: Option<(usize, usize)>,
    /// Donde estaba la conversacion antes de lo dicho con
    /// [`LlamadaConIa::oir_adelantado`].
    antes_del_adelanto: Option<(usize, usize)>,
}

/// **Una llamada con IA** en curso. Se comparte entre hilos: el de la
/// ventana oye e interrumpe; el del turno contesta.
pub struct LlamadaConIa {
    datos: Datos,
    herramientas: Vec<Herramienta>,
    mirar: Mirar,
    dentro: Mutex<Dentro>,
    /// La respuesta en curso: [`LlamadaConIa::interrumpir`] la pasa a la
    /// siguiente, y lo que falte de la anterior ni se pide ni se dice.
    ronda: AtomicU64,
    terminada: AtomicBool,
    /// La marca de la ultima respuesta, y la de la que esta llegando (0: aun
    /// no se sabe).
    marca: AtomicU8,
    marca_de_ahora: AtomicU8,
    /// Lo que se dice si no salio nada (la despedida o «¿me lo repites?»).
    adios: String,
    repite: String,
}

impl LlamadaConIa {
    /// Una llamada sin nada que mirar.
    pub fn nueva(datos: Datos) -> LlamadaConIa {
        LlamadaConIa::con_herramientas(
            datos,
            Vec::new(),
            Box::new(|_, _| "ERROR: no disponible".into()),
        )
    }

    /// Con lo que puede mirar ([`SOLO_LEER`]) y como se mira.
    pub fn con_herramientas(
        datos: Datos,
        herramientas: Vec<Herramienta>,
        mirar: Mirar,
    ) -> LlamadaConIa {
        LlamadaConIa {
            datos,
            herramientas,
            mirar,
            dentro: Mutex::new(Dentro::default()),
            ronda: AtomicU64::new(0),
            terminada: AtomicBool::new(false),
            marca: AtomicU8::new(1),
            marca_de_ahora: AtomicU8::new(0),
            adios: "Hasta luego.".into(),
            repite: "Perdona, ¿me lo repites?".into(),
        }
    }

    /// Las dos frases de reserva, en el idioma de la app.
    pub fn con_frases(mut self, adios: &str, repite: &str) -> LlamadaConIa {
        self.adios = adios.to_string();
        self.repite = repite.to_string();
        self
    }

    pub fn grupo(&self) -> &str {
        &self.datos.grupo
    }

    fn dentro(&self) -> std::sync::MutexGuard<'_, Dentro> {
        self.dentro.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Lo hablado, en orden.
    pub fn conversacion(&self) -> Vec<Turno> {
        self.dentro().turnos.clone()
    }

    /// Si la IA ya se despidio (dijo [`FIN`]): tras decirlo, se cuelga.
    pub fn terminada(&self) -> bool {
        self.terminada.load(Ordering::SeqCst)
    }

    /// La marca de la ultima respuesta.
    pub fn marca(&self) -> Marca {
        Marca::de_u8(self.marca.load(Ordering::SeqCst)).unwrap_or(Marca::Completa)
    }

    /// La marca de la respuesta que esta llegando, en cuanto se sabe
    /// (`None`: aun nada; para no decir una muletilla si va a ser ◐ u ○).
    pub fn marca_de_ahora(&self) -> Option<Marca> {
        Marca::de_u8(self.marca_de_ahora.load(Ordering::SeqCst))
    }

    /// **Las instrucciones** del modelo rapido.
    pub fn instrucciones(&self) -> String {
        let d = &self.datos;
        let mut s = String::new();
        if d.la_pidio {
            s.push_str("Eres la voz de PinDesk en una llamada con su usuario, en su PC. La llamada la empezó él desde PinDesk: quiere algo.\n");
        } else {
            s.push_str(&format!(
                "Eres la voz de PinDesk en una llamada con su usuario, en su PC. La llamada la hizo un recordatorio programado: «{}».\n",
                d.nombre
            ));
        }
        if let Some(r) = d.recado.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            s.push_str(&format!("Al contestar ya se le leyó: «{r}».\n"));
        }
        s.push_str(&format!("Ahora es {}.\n\n", d.ahora));
        let idioma = if d.idioma.trim().is_empty() {
            "español"
        } else {
            d.idioma.trim()
        };
        let como = como_contestar(idioma, d.segundo_idioma.as_deref());
        s.push_str(&format!(
            "Cómo hablar: es una llamada y la fluidez es lo primero. {como}, natural y MUY corto (una o dos frases, como mucho unas 35 palabras), empezando por lo importante. Sin listas, sin emojis, sin markdown, sin enlaces: todo se lee en voz alta.\n"
        ));
        s.push_str("Lo que oyes viene de un reconocedor de voz y puede traer errores (sin puntuación, palabras partidas o pegadas, homófonos, nombres escritos como suenan, palabras de otro idioma): entiende lo que quiso decir con sentido común y sigue; pregunta solo si de verdad no se deduce.\n");
        s.push_str("Puede interrumpirte hablándote encima: si tu última respuesta acaba en «…», solo llegó a oír hasta ahí. No repitas lo que ya oyó: atiende a lo que dice él y, si hace falta, termina lo que te faltaba en pocas palabras.\n\n");
        s.push_str("Empieza SIEMPRE tu respuesta con una de estas marcas, sin nada antes:\n");
        s.push_str("● si lo último que dijo está completo y le contestas (lo normal). Después de ● va tu respuesta.\n");
        s.push_str("◐ si se ha cortado a media frase y está claro que va a seguir («apúntame para el…», «y luego quiero que», «llama a»). Escribe solo ◐, nada más.\n");
        s.push_str("○ si te pide tiempo o que esperes («espera», «déjame pensar», «un momento», «a ver…»). Escribe solo ○, nada más.\n");
        s.push_str("Si dudas, usa ●. Ejemplos: «añade leche» → ● Vale, apunto leche. · «y también quiero que me» → ◐ · «espera que lo miro» → ○\n");
        s.push_str("Recuerda todo lo que se ha dicho en esta llamada y no vuelvas a preguntar lo que ya te dijo.\n\n");
        s.push_str("Qué hacer:\n");
        s.push_str("1. Al empezar, di en una frase qué toca ahora y lo más urgente de lo pendiente (lo vencido o de hoy), y pregunta si quiere hacer algo. Si abajo pone cómo le gusta que le cuentes las cosas, empieza por lo que ahí dice.\n");
        s.push_str("2. Si pregunta qué le falta, qué hay en una lista, qué hizo o cuándo vence algo, contesta con los datos: lo pendiente está abajo; para lo demás (hechas, otra lista, buscar) usa consultar_tareas. Antes de usarla di solo «Déjame mirar.», y luego contesta corto: lo más importante y cuántas quedan, no la lista entera.\n");
        s.push_str("3. Escucha lo que pide: añadir tareas, marcarlas como hechas, cambiarles la hora, moverlas de lista, borrarlas, apuntar una nota, que le vuelvas a llamar... Pregunta solo lo que de verdad falte (para cuándo, en qué lista). No inventes tareas ni datos.\n");
        s.push_str("4. Tú no cambias nada en esta llamada: al colgar, otro asistente hará lo acordado y lo contará en el chat «Asistente» de PinDesk. Nunca digas que ya está hecho; di «lo apunto» o «queda pedido».\n");
        s.push_str("5. Cuando parezca que ya no quiere nada más, repite lo acordado en una frase y pregunta si es correcto.\n");
        s.push_str(&format!(
            "6. Si se despide, confirma o dice que no quiere nada, despídete en pocas palabras y termina la respuesta con {FIN}. Si no pidió nada, despídete igual con {FIN}.\n\n"
        ));
        s.push_str("Lo pendiente en PinDesk al empezar la llamada:\n");
        match d
            .pendientes
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            Some(p) => s.push_str(&p.chars().take(MAX_PENDIENTES).collect::<String>()),
            None => s.push_str("(no se pudo leer: usa consultar_tareas)"),
        }
        s.push('\n');
        if !d.preferencias.is_empty() {
            s.push_str("\nCómo le gusta que le llames (lo aprendido en llamadas anteriores; tenlo en cuenta desde el saludo):\n");
            for p in &d.preferencias {
                s.push_str(&format!("- {p}\n"));
            }
        }
        s
    }

    /// **La peticion de este turno**: las instrucciones y la llamada entera
    /// hasta ahora.
    pub fn peticion(&self) -> Peticion {
        let mut ms = vec![
            Mensaje::sistema(self.instrucciones()),
            Mensaje::usuario(CONTESTO),
        ];
        for m in &self.dentro().historial {
            // Dos del usuario seguidos (una frase cortada en dos) van juntos.
            let ultimo = ms.last().expect("hay dos");
            if m.rol == Rol::Usuario && ultimo.rol == Rol::Usuario && ultimo.llamadas.is_empty() {
                let junto = format!("{} {}", ultimo.texto_entero(), m.texto_entero());
                *ms.last_mut().expect("hay dos") = Mensaje::usuario(junto);
            } else {
                ms.push(m.clone());
            }
        }
        if ms.last().is_some_and(|m| m.rol == Rol::Asistente) {
            ms.push(Mensaje::usuario(SILENCIO));
        }
        let mut p = Peticion::nueva(ms);
        p.herramientas = self.herramientas.clone();
        p.max_tokens = MAX_TOKENS;
        p.temperatura = 0.5;
        p.pensar = false;
        p
    }

    /// **Lo que dijo el usuario** (una frase del reconocedor).
    pub fn oir(&self, frase: &str) {
        let t = frase.trim();
        if t.is_empty() {
            return;
        }
        let mut d = self.dentro();
        d.antes_del_adelanto = None;
        d.turnos.push(Turno {
            del_usuario: true,
            texto: t.to_string(),
        });
        d.historial.push(Mensaje::usuario(t));
    }

    /// **Lo que parece que dijo** (la respuesta adelantada): como
    /// [`oir`](Self::oir), pero puede seguir hablando; [`retirar`](Self::retirar)
    /// lo deja todo como estaba.
    pub fn oir_adelantado(&self, frase: &str) {
        let t = frase.trim();
        if t.is_empty() {
            return;
        }
        let mut d = self.dentro();
        d.antes_del_adelanto = Some((d.historial.len(), d.turnos.len()));
        d.turnos.push(Turno {
            del_usuario: true,
            texto: t.to_string(),
        });
        d.historial.push(Mensaje::usuario(t));
    }

    /// **Era de verdad** lo adelantado: ya no se puede retirar. Con
    /// `corregido` (Android 0.248, `pindesk_voz::llamada::como_el_dictado`),
    /// la version corregida de la frase, con el mismo sentido: es la que
    /// queda en la conversacion (lo que se ve, lo que va al chat al colgar y
    /// lo que lee el modelo en los turnos siguientes).
    pub fn confirmar_adelantado(&self, corregido: Option<&str>) {
        let mut d = self.dentro();
        let Some((h, t)) = d.antes_del_adelanto.take() else {
            return;
        };
        let Some(c) = corregido.map(str::trim).filter(|c| !c.is_empty()) else {
            return;
        };
        if t < d.turnos.len() && d.turnos[t].del_usuario && d.turnos[t].texto != c {
            d.turnos[t].texto = c.to_string();
        }
        if h < d.historial.len() && d.historial[h].rol == Rol::Usuario {
            d.historial[h] = Mensaje::usuario(c);
        }
    }

    /// **Fuera lo adelantado**: lo que contestaba se corta sin dejar nada y
    /// la conversacion vuelve a como estaba. Sin adelanto, nada.
    pub fn retirar(&self) {
        let mut d = self.dentro();
        let Some((h, t)) = d.antes_del_adelanto.take() else {
            return;
        };
        if d.respondiendo != 0 && d.respondiendo == self.ronda.load(Ordering::SeqCst) {
            d.oido_al_cortar = Some(String::new());
            d.corte = None;
        }
        self.ronda.fetch_add(1, Ordering::SeqCst);
        d.historial.truncate(h);
        d.turnos.truncate(t);
        d.ultima = None;
        self.terminada.store(false, Ordering::SeqCst);
    }

    /// **El usuario hablo encima**: lo que aun no se dijo de la respuesta en
    /// curso se tira, y su peticion se corta. Lo ya dicho queda, en «…».
    pub fn interrumpir(&self) {
        self.interrumpir_con(None);
    }

    /// Como [`interrumpir`](Self::interrumpir), con **lo que llego a sonar de
    /// verdad** (`oido`): en la conversacion queda solo eso (como LiveKit, que
    /// guarda lo reproducido). Vale tambien si la respuesta ya estaba entera
    /// y aun se decia: se recorta. Si se despedia y le cortaron, ya no cuelga.
    pub fn interrumpir_con(&self, oido: Option<&str>) {
        let mut d = self.dentro();
        if d.respondiendo != 0 && d.respondiendo == self.ronda.load(Ordering::SeqCst) {
            d.corte = Some((d.historial.len(), d.turnos.len()));
            d.oido_al_cortar = oido.map(str::to_string);
        } else if let Some(o) = oido
            && let Some((h, t)) = d.ultima.take()
        {
            let texto = cortado(o);
            if h < d.historial.len()
                && d.historial[h].rol == Rol::Asistente
                && t < d.turnos.len()
                && !d.turnos[t].del_usuario
            {
                if texto.is_empty() {
                    d.historial.remove(h);
                    d.turnos.remove(t);
                } else {
                    d.historial[h] = Mensaje::texto(Rol::Asistente, texto.clone());
                    d.turnos[t].texto = texto;
                }
                self.terminada.store(false, Ordering::SeqCst);
            }
        }
        self.ronda.fetch_add(1, Ordering::SeqCst);
    }

    /// **Le dejo la palabra a medias** (◐ u ○) y ya no siguio: se le dice a
    /// la IA para el siguiente turno, que ahora si contesta.
    pub fn no_siguio(&self, marca: Marca) {
        let t = if marca == Marca::PideTiempo {
            PIDIO_TIEMPO
        } else {
            NO_ACABO
        };
        self.dentro().historial.push(Mensaje::usuario(t));
    }

    /// **Lo que contesta la IA** a lo dicho hasta ahora, ya listo para leer
    /// (sin [`FIN`]). Bloquea: fuera del hilo de la ventana. `al_frase`
    /// recibe cada frase en cuanto se acaba, para leerla ya. Si mira algo
    /// ([`SOLO_LEER`]), lo hace aqui y sigue, como mucho [`VUELTAS`] veces.
    pub fn contestar(
        &self,
        motor: &dyn Motor,
        al_frase: &mut dyn FnMut(&str),
    ) -> Result<String, ErrorIa> {
        self.contestar_con(motor, &mut || {}, &mut || {}, al_frase)
    }

    /// Como [`contestar`](Self::contestar), avisando del primer trozo del
    /// modelo (la latencia) y de cuando se pone a mirar algo (la muletilla
    /// «Un segundo, que lo miro.»). Con ◐ u ○ no dice nada y devuelve vacio
    /// ([`marca`](Self::marca)).
    pub fn contestar_con(
        &self,
        motor: &dyn Motor,
        al_primer_trozo: &mut dyn FnMut(),
        al_mirar: &mut dyn FnMut(),
        al_frase: &mut dyn FnMut(&str),
    ) -> Result<String, ErrorIa> {
        let mia = {
            let mut d = self.dentro();
            let m = self.ronda.fetch_add(1, Ordering::SeqCst) + 1;
            d.respondiendo = m;
            d.oido_al_cortar = None;
            d.ultima = None;
            m
        };
        self.marca_de_ahora.store(0, Ordering::SeqCst);
        let cortada = || self.ronda.load(Ordering::SeqCst) != mia;
        fn sale(
            f: String,
            cortada: bool,
            dichas: &mut Vec<String>,
            al_frase: &mut dyn FnMut(&str),
        ) {
            if cortada || f.trim().is_empty() {
                return;
            }
            al_frase(&f);
            dichas.push(f);
        }
        let mut dichas: Vec<String> = Vec::new();
        let mut de_marca: Option<Marca> = None;
        let mut primero = true;
        let mut fin = false;
        let mut vueltas = 0;
        loop {
            let mut llegado = String::new();
            let peticion = self.peticion();
            let r = motor.completar(&peticion, &mut |t| {
                if cortada() {
                    return Seguir::Parar;
                }
                if let Trozo::Texto(x) = t {
                    if primero {
                        primero = false;
                        al_primer_trozo();
                    }
                    llegado.push_str(x);
                    // La marca del principio: con ◐ u ○ no se dice nada.
                    if de_marca.is_none() {
                        let Some(m) = leer_marca(&mut llegado) else {
                            return Seguir::Si;
                        };
                        de_marca = Some(m);
                        if !cortada() {
                            self.marca_de_ahora
                                .store(Marca::a_u8(Some(m)), Ordering::SeqCst);
                        }
                        if m != Marca::Completa {
                            return Seguir::Parar;
                        }
                    }
                    for f in sacar_frases_desde(&mut llegado, dichas.is_empty()) {
                        sale(f, cortada(), &mut dichas, al_frase);
                    }
                }
                Seguir::Si
            })?;
            if de_marca.is_none() {
                llegado.push(' ');
                let m = leer_marca(&mut llegado).unwrap_or(Marca::Completa);
                de_marca = Some(m);
                if !cortada() {
                    self.marca_de_ahora
                        .store(Marca::a_u8(Some(m)), Ordering::SeqCst);
                }
            }
            if de_marca != Some(Marca::Completa) {
                break;
            }
            sale(limpiar(&llegado).0, cortada(), &mut dichas, al_frase);
            if limpiar(&r.texto).1 {
                fin = true;
            }
            if !cortada() && !r.llamadas.is_empty() && vueltas < VUELTAS {
                vueltas += 1;
                al_mirar();
                let resultados: Vec<(String, String)> = r
                    .llamadas
                    .iter()
                    .map(|l| (l.id.clone(), (self.mirar)(&l.nombre, &l.argumentos)))
                    .collect();
                let mut d = self.dentro();
                d.historial.push(Mensaje {
                    rol: Rol::Asistente,
                    partes: vec![Parte::Texto(r.texto.clone())],
                    llamadas: r.llamadas.clone(),
                    id_llamada: None,
                });
                for (id, t) in resultados {
                    d.historial.push(Mensaje::resultado(&id, t));
                }
                continue;
            }
            break;
        }
        let m = de_marca.unwrap_or(Marca::Completa);
        self.marca.store(Marca::a_u8(Some(m)), Ordering::SeqCst);
        if m != Marca::Completa {
            // No contesta: lo del usuario queda pendiente y lo siguiente que
            // diga va junto ([`peticion`]).
            let mut d = self.dentro();
            if d.respondiendo == mia {
                d.respondiendo = 0;
            }
            return Ok(String::new());
        }
        if dichas.is_empty() && !cortada() {
            let reserva = if fin {
                self.adios.clone()
            } else {
                self.repite.clone()
            };
            sale(reserva, cortada(), &mut dichas, al_frase);
        }
        let mut d = self.dentro();
        let corto = cortada();
        let dicho = if corto {
            let oido = d.oido_al_cortar.take().unwrap_or_else(|| dichas.join(" "));
            cortado(&oido)
        } else {
            dichas.join(" ")
        };
        if d.respondiendo == mia {
            d.respondiendo = 0;
        }
        // Cortada antes de que sonara nada: como si no hubiera contestado.
        if !(corto && dicho.trim().is_empty()) {
            let (h, t) = d
                .corte
                .filter(|_| corto)
                .unwrap_or((d.historial.len(), d.turnos.len()));
            let t = t.min(d.turnos.len());
            d.turnos.insert(
                t,
                Turno {
                    del_usuario: false,
                    texto: dicho.clone(),
                },
            );
            let h = h.min(d.historial.len());
            let texto = if dicho.trim().is_empty() {
                "…".to_string()
            } else {
                dicho.clone()
            };
            d.historial.insert(h, Mensaje::texto(Rol::Asistente, texto));
            if !corto {
                d.ultima = Some((h, t));
            }
        }
        if fin && !corto {
            self.terminada.store(true, Ordering::SeqCst);
        }
        Ok(dicho)
    }

    /// Si el usuario llego a decir algo (si no, no hay nada que hacer).
    pub fn hablo(&self) -> bool {
        self.dentro().turnos.iter().any(|t| t.del_usuario)
    }

    /// **El pedido para el chat «Asistente»**: lo hablado, para que el modelo
    /// fuerte lo haga. `segundos`: lo que duro. `None` si el usuario no dijo
    /// nada.
    pub fn pedido(&self, segundos: u64) -> Option<String> {
        if !self.hablo() {
            return None;
        }
        let mut s = format!(
            "📞 Llamada «{}» ({}:{:02})\n\n",
            self.datos.nombre,
            segundos / 60,
            segundos % 60
        );
        s.push_str("Esto es lo que hablamos por teléfono (lo mío viene del reconocedor de voz y puede tener errores):\n");
        for t in self.conversacion() {
            s.push_str(if t.del_usuario { "Yo: " } else { "PinDesk: " });
            s.push_str(&t.texto);
            s.push('\n');
        }
        s.push('\n');
        s.push_str(
            "Haz ahora lo que acordamos en la llamada (añadir, marcar, cambiar o mover tareas, notas...) con tus herramientas. \
             Si algo no quedó claro, no lo adivines: hazlo solo si es seguro y dime qué falta. Al acabar, resume en pocas líneas qué hiciste.",
        );
        Some(s)
    }
}

/// **Decir la respuesta segun llega, y corto** (Android `4ce6cbcb`,
/// `HablaEnStreaming`; el dueno: «respuestas mas cortas y mas rapidas»): la
/// voz empieza con **el primer trozo** ([`sacar_frases_desde`] con
/// `primera`: la primera coma tras unas palabras, o la primera frase), sin
/// esperar a la respuesta entera, y en voz alta no pasa de unas dos frases
/// ([`HablaEnStreaming::MAX_LETRAS`]); el resto queda escrito. Si se pidio
/// detalle ([`HablaEnStreaming::pide_detalle`]: «explícame», «léeme», «en
/// detalle»…), se dice entero. Lo de markdown se quita ([`limpiar`]).
#[derive(Debug, Clone)]
pub struct HablaEnStreaming {
    /// Desde el 17-nov-2026 los trozos los corta [`pindesk_frase::troceo`] (Android
    /// `1bd0915e`): el primero de 5 a 8 palabras y luego unos diez, en las
    /// comas, los puntos o antes de una conjuncion.
    troceo: pindesk_frase::troceo::TroceoDeVoz,
    max_letras: usize,
    letras: usize,
    trozos: usize,
    cortada: bool,
    /// Si lo ultimo dado acababa una frase (ahi se puede dejar de hablar).
    en_fin_de_frase: bool,
}

impl HablaEnStreaming {
    /// Lo que se dice de serie: unas dos frases.
    pub const MAX_LETRAS: usize = 260;
    /// Pidiendo detalle, todo (con un tope por si acaso).
    pub const MAX_LETRAS_CON_DETALLE: usize = 4_000;
    /// Sin un fin de frase a la vista, se para igual al pasar del tope por
    /// esto: se para **al acabar una frase**, no a media frase.
    pub const TOPE_DURO: f64 = 1.6;

    pub fn nueva(max_letras: usize) -> HablaEnStreaming {
        HablaEnStreaming {
            troceo: pindesk_frase::troceo::TroceoDeVoz::nuevo(),
            max_letras,
            letras: 0,
            trozos: 0,
            cortada: false,
            en_fin_de_frase: true,
        }
    }

    /// La de un pedido: corta de serie, entera si pide detalle.
    pub fn para(pedido: &str) -> HablaEnStreaming {
        HablaEnStreaming::nueva(if Self::pide_detalle(pedido) {
            Self::MAX_LETRAS_CON_DETALLE
        } else {
            Self::MAX_LETRAS
        })
    }

    /// Si el pedido pide una respuesta larga.
    pub fn pide_detalle(pedido: &str) -> bool {
        let t = pedido.to_lowercase();
        let palabras: Vec<&str> = t
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let empieza = |w: &str| {
            [
                "explica", "explíca", "detall", "léeme", "leeme", "explain", "detail",
            ]
            .iter()
            .any(|e| w.starts_with(e))
        };
        palabras.iter().any(|w| empieza(w))
            || [
                "en detalle",
                "con detalle",
                "paso a paso",
                "cuéntame más",
                "cuentame mas",
                "cuéntamelo todo",
                "por qué",
                "step by step",
                "in detail",
                "tell me more",
                "read it",
                "read me",
            ]
            .iter()
            .any(|f| t.contains(f))
    }

    /// Si ya se dijo algo.
    pub fn empezo(&self) -> bool {
        self.trozos > 0
    }

    /// Si se llego al tope (lo que falta solo se lee).
    pub fn cortada(&self) -> bool {
        self.cortada
    }

    /// **Llega texto**: lo que ya se puede decir.
    pub fn meter(&mut self, t: &str) -> Vec<String> {
        if self.cortada || t.is_empty() {
            return Vec::new();
        }
        let f = self.troceo.meter(t);
        self.limitar(f)
    }

    /// **Acabo la respuesta**: lo que quedaba (si no se paso del tope).
    pub fn acabar(&mut self) -> Vec<String> {
        if self.cortada {
            return Vec::new();
        }
        let f = self.troceo.acabar();
        self.limitar(f)
    }

    fn limitar(&mut self, trozos: Vec<pindesk_frase::troceo::Trozo>) -> Vec<String> {
        let mut v = Vec::new();
        for f in trozos {
            if self.cortada {
                break;
            }
            let n = f.texto.chars().count();
            let pasa = self.letras + n > self.max_letras;
            let duro = (self.letras + n) as f64 > self.max_letras as f64 * Self::TOPE_DURO;
            if self.trozos > 0 && pasa && (self.en_fin_de_frase || duro) {
                self.cortada = true;
                break;
            }
            self.trozos += 1;
            self.letras += n;
            self.en_fin_de_frase = f.acaba_frase;
            v.push(f.texto);
        }
        v
    }
}

/// **Las frases ya acabadas** de lo llegado (hasta el ultimo «. », «? »,
/// «! » o «… »), listas para leer; se quitan de `llegado` y queda lo que aun
/// esta a medias (tambien un «[COLGAR]» que llega en trozos).
pub fn sacar_frases(llegado: &mut String) -> Vec<String> {
    sacar_frases_desde(llegado, false)
}

const ABREVIATURAS: [&str; 22] = [
    "sr", "sra", "srta", "dr", "dra", "etc", "ej", "pág", "pag", "núm", "num", "aprox", "tel",
    "av", "ud", "uds", "vd", "dña", "dn", "lic", "ing", "prof",
];

/// Si el punto en `punto` (posicion en bytes) es de una abreviatura («Sr.»,
/// «p.»): no acaba la frase.
fn es_abreviatura(t: &str, punto: usize) -> bool {
    if t.as_bytes().get(punto) != Some(&b'.') {
        return false;
    }
    let antes = &t[..punto];
    let palabra: String = antes
        .chars()
        .rev()
        .take_while(|c| c.is_alphabetic())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let p = palabra.to_lowercase();
    if ABREVIATURAS.contains(&p.as_str()) {
        return true;
    }
    p.chars().count() == 1 && !["y", "o", "a"].contains(&p.as_str())
}

/// Las palabras de `t`.
fn cuenta_palabras(t: &str) -> usize {
    t.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Como [`sacar_frases`]; con `primera` (aun no ha salido nada), **el
/// primer trozo antes**: sin frase acabada, la primera coma (o «;», «:»)
/// tras [`PALABRAS_PRIMER_TROZO`] palabras, o lo que haya a las
/// [`PALABRAS_SIN_COMA`] (el `SentenceAggregator` de Pipecat).
pub fn sacar_frases_desde(llegado: &mut String, primera: bool) -> Vec<String> {
    let mut fin = None;
    let mut anterior: Option<(usize, char)> = None;
    for (i, c) in llegado.char_indices() {
        if let Some((j, p)) = anterior
            && matches!(p, '.' | '!' | '?' | '…')
            && c.is_whitespace()
            && !es_abreviatura(llegado, j)
        {
            fin = Some(j + p.len_utf8());
        }
        anterior = Some((i, c));
    }
    let fin = match fin {
        Some(f) => f,
        None if primera => match primer_trozo(llegado) {
            Some(f) => f,
            None => return Vec::new(),
        },
        None => return Vec::new(),
    };
    let hecho: String = llegado.drain(..fin).collect();
    let t = limpiar(&hecho).0;
    if t.trim().is_empty() {
        Vec::new()
    } else {
        vec![t]
    }
}

/// Donde acaba el primer trozo (en bytes), si ya se puede cortar.
fn primer_trozo(t: &str) -> Option<usize> {
    let mut anterior: Option<(usize, char)> = None;
    for (i, c) in t.char_indices() {
        if let Some((j, p)) = anterior
            && matches!(p, ',' | ';' | ':')
            && c.is_whitespace()
            && cuenta_palabras(&t[..j]) >= PALABRAS_PRIMER_TROZO
        {
            return Some(j + p.len_utf8());
        }
        anterior = Some((i, c));
    }
    // Sin coma: hasta el espacio tras la palabra doce (si hay mas detras).
    if cuenta_palabras(t) < PALABRAS_SIN_COMA + 1 {
        return None;
    }
    let mut n = 0;
    let mut en_palabra = false;
    for (i, c) in t.char_indices() {
        if c.is_whitespace() {
            if en_palabra {
                n += 1;
                if n == PALABRAS_SIN_COMA {
                    return Some(i);
                }
            }
            en_palabra = false;
        } else {
            en_palabra = true;
        }
    }
    None
}

/// Lo cortado, acabado en «…» (nada si no se oyo nada).
pub fn cortado(oido: &str) -> String {
    let t = oido.trim();
    if t.is_empty() {
        String::new()
    } else {
        format!("{t}…")
    }
}

/// **La marca del principio** de `llegado` (y la quita), o `None` si aun no
/// ha llegado nada que no sea espacio. Sin marca, ●.
pub fn leer_marca(llegado: &mut String) -> Option<Marca> {
    let primera = llegado.char_indices().find(|(_, c)| !c.is_whitespace());
    let (i, c) = primera?;
    let m = [Marca::Completa, Marca::Cortada, Marca::PideTiempo]
        .into_iter()
        .find(|m| m.signo() == c);
    match m {
        Some(m) => {
            llegado.drain(..i + c.len_utf8());
            Some(m)
        }
        None => Some(Marca::Completa),
    }
}

const ACUSES: [&str; 20] = [
    "si", "vale", "aja", "mhm", "mm", "mmm", "hm", "claro", "ok", "okay", "ya", "bueno", "eh",
    "ah", "uhum", "aha", "venga", "perfecto", "exacto", "entiendo",
];

/// **Si es solo asentir** («si», «vale», «aja»): mientras habla la IA no es
/// una interrupcion (lo que LiveKit llama *backchannel*).
pub fn es_acuse(t: &str) -> bool {
    let p = palabras(t);
    !p.is_empty() && p.len() <= 3 && p.iter().all(|w| ACUSES.contains(&w.as_str()))
}

/// Las palabras, sin tildes ni mayusculas.
fn palabras(t: &str) -> Vec<String> {
    crate::acciones::normalizar(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// **Si lo oido mientras habla la IA es el usuario interrumpiendo** y no el
/// eco de su voz: al menos [`PALABRAS_PARA_CORTAR`] palabras, y la mayoria
/// no estan en lo que esta diciendo la IA.
pub fn es_interrupcion(oido: &str, lo_que_dice: &str) -> bool {
    let o = palabras(oido);
    if o.len() < PALABRAS_PARA_CORTAR {
        return false;
    }
    let dice: std::collections::HashSet<String> = palabras(lo_que_dice).into_iter().collect();
    o.iter().filter(|p| !dice.contains(*p)).count() * 2 > o.len()
}

/// Donde esta el [`FIN`], en cualquier caja. Es ASCII: un byte suyo nunca
/// cae a media letra de otra, asi que la posicion vale para cortar.
fn buscar_fin(t: &str) -> Option<usize> {
    t.as_bytes()
        .windows(FIN.len())
        .position(|w| w.eq_ignore_ascii_case(FIN.as_bytes()))
}

/// **El texto listo para leer**, y si la IA quiere colgar.
pub fn limpiar(t: &str) -> (String, bool) {
    let fin = buscar_fin(t).is_some();
    // Fuera el [COLGAR] (en cualquier caja) y lo que no se lee.
    let mut sin_fin = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = buscar_fin(resto) {
        sin_fin.push_str(&resto[..i]);
        sin_fin.push(' ');
        resto = &resto[i + FIN.len()..];
    }
    sin_fin.push_str(resto);
    let limpio: String = sin_fin
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '#' | '`' | '>'))
        .map(|c| {
            if matches!(c, '●' | '◐' | '○') {
                ' '
            } else {
                c
            }
        })
        .collect();
    (limpio.split_whitespace().collect::<Vec<_>>().join(" "), fin)
}

/// Las herramientas de mirar de una llamada, del catalogo de acciones.
pub fn herramientas_de_mirar() -> Vec<Herramienta> {
    SOLO_LEER
        .iter()
        .filter_map(|n| crate::acciones::por_nombre(n))
        .map(crate::acciones::herramienta)
        .collect()
}

/// Para las pruebas: una respuesta que mira algo.
#[cfg(test)]
fn respuesta_que_mira(texto: &str, nombre: &str, argumentos: &str) -> crate::Respuesta {
    crate::Respuesta {
        texto: texto.to_string(),
        pensamiento: String::new(),
        llamadas: vec![LlamadaCruda {
            id: "t1".into(),
            nombre: nombre.into(),
            argumentos: argumentos.into(),
        }],
        fin: crate::motor::Fin::Herramientas,
        medidas: Default::default(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Respuesta;
    use crate::motor::MotorGuionado;
    use std::sync::Arc;

    #[test]
    fn la_voz_empieza_con_el_primer_trozo_y_se_queda_en_dos_frases() {
        let mut h = HablaEnStreaming::para("¿qué tengo hoy?");
        assert!(h.meter("Tienes tres tareas").is_empty());
        let mut dicho = h.meter(" para hoy, y una reunión a las cinco. ");
        assert!(!dicho.is_empty() && h.empezo());
        for _ in 0..10 {
            dicho.extend(h.meter("Esta es otra frase de relleno para pasar del tope de la voz. "));
        }
        dicho.extend(h.acabar());
        let n: usize = dicho.iter().map(|f| f.chars().count()).sum();
        assert!(n <= HablaEnStreaming::MAX_LETRAS, "{n}: {dicho:?}");
        assert!(h.cortada());
        // Pidiendo detalle, entero.
        assert!(HablaEnStreaming::pide_detalle(
            "explícame el plano paso a paso"
        ));
        assert!(!HablaEnStreaming::pide_detalle("abre las tareas"));
        let mut d = HablaEnStreaming::para("léeme la nota");
        let largo = "Una frase bastante larga para la prueba. ".repeat(12);
        let mut todo = d.meter(&largo);
        todo.extend(d.acabar());
        let n: usize = todo.iter().map(|f| f.chars().count()).sum();
        assert!(n >= 400, "{n}");
        assert!(!d.cortada());
    }

    #[test]
    fn lo_dicho_en_voz_alta_para_al_acabar_una_frase() {
        let mut h = HablaEnStreaming::nueva(60);
        let texto = "He abierto el documento del contrato, y la cláusula tercera dice que la entrega es en marzo. \
            Además hay una penalización. Y otra cosa más que no se dice.";
        let letras: Vec<char> = texto.chars().collect();
        let mut dicho = Vec::new();
        for c in letras.chunks(5) {
            dicho.extend(h.meter(&c.iter().collect::<String>()));
        }
        dicho.extend(h.acabar());
        assert!(h.cortada());
        // Lo ultimo dicho acaba una frase: no se queda a medias en la coma.
        assert!(dicho.last().unwrap().ends_with('.'), "{dicho:?}");
        assert!(!dicho.join(" ").contains("otra cosa"));
    }

    fn datos() -> Datos {
        Datos {
            nombre: "Comprar el cargador".into(),
            recado: Some("Recuerda: comprar el cargador".into()),
            pendientes: Some("Inbox: 1. llamar al banco (vence hoy 17:00)".into()),
            ahora: "martes 11 de noviembre, 18:30".into(),
            idioma: "español".into(),
            segundo_idioma: None,
            grupo: "llamada-abc123def456".into(),
            la_pidio: false,
            preferencias: Vec::new(),
        }
    }

    fn contestar(c: &LlamadaConIa, m: &MotorGuionado) -> String {
        c.contestar(m, &mut |_| {}).unwrap()
    }

    #[test]
    fn la_ia_empieza_al_contestar_y_sabe_lo_pendiente() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto(
            "Toca comprar el cargador, y tienes vencido llamar al banco. ¿Hacemos algo?",
        )]);
        assert_eq!(
            contestar(&c, &m),
            "Toca comprar el cargador, y tienes vencido llamar al banco. ¿Hacemos algo?"
        );
        let p = m.recibido.lock().unwrap()[0].clone();
        assert_eq!(p.mensajes[0].rol, Rol::Sistema);
        assert!(p.mensajes[0].texto_entero().contains("llamar al banco"));
        assert!(p.mensajes[0].texto_entero().contains("Comprar el cargador"));
        assert_eq!(p.mensajes[1].texto_entero(), CONTESTO);
        assert_eq!(p.max_tokens, MAX_TOKENS);
        assert!(!p.pensar, "el rapido, sin pensar");
        assert!(!c.terminada());
        // Sin que el usuario diga nada, no hay nada que hacer.
        assert!(c.pedido(30).is_none());
    }

    #[test]
    fn conversa_por_turnos_y_al_despedirse_cuelga() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![
            Respuesta::de_texto("¿Qué hacemos?"),
            Respuesta::de_texto(
                "Marco el cargador como hecho y apunto pagar la luz para mañana. ¿Correcto?",
            ),
            Respuesta::de_texto("Perfecto, hasta luego. [COLGAR]"),
        ]);
        contestar(&c, &m);
        c.oir("ya compré el cargador");
        c.oir("y apúntame pagar la luz mañana");
        contestar(&c, &m);
        let segunda = m.recibido.lock().unwrap()[1].mensajes.clone();
        assert_eq!(
            segunda.iter().map(|x| x.rol).collect::<Vec<_>>(),
            [Rol::Sistema, Rol::Usuario, Rol::Asistente, Rol::Usuario]
        );
        assert_eq!(
            segunda.last().unwrap().texto_entero(),
            "ya compré el cargador y apúntame pagar la luz mañana"
        );
        c.oir("sí, gracias");
        assert_eq!(contestar(&c, &m), "Perfecto, hasta luego.");
        assert!(c.terminada());
        let pedido = c.pedido(75).unwrap();
        assert!(pedido.starts_with("📞 Llamada «Comprar el cargador» (1:15)"));
        assert!(pedido.contains("Yo: ya compré el cargador"));
        assert!(pedido.contains("PinDesk: Marco el cargador como hecho"));
        assert!(!pedido.contains(FIN));
    }

    #[test]
    fn la_pedida_a_mano_no_dice_que_la_hizo_un_recordatorio() {
        let mut d = datos();
        assert!(
            LlamadaConIa::nueva(d.clone())
                .instrucciones()
                .contains("recordatorio programado")
        );
        d.la_pidio = true;
        let i = LlamadaConIa::nueva(d).instrucciones();
        assert!(!i.contains("recordatorio programado"));
        assert!(i.contains("Contesta en español"));
    }

    #[test]
    fn con_dos_idiomas_contesta_en_el_de_la_ultima_frase() {
        let mut d = datos();
        d.segundo_idioma = Some("inglés".into());
        let i = LlamadaConIa::nueva(d).instrucciones();
        assert!(i.contains("Te puede hablar en español o en inglés"), "{i}");
        assert!(i.contains("si te habla en inglés, en inglés; si mezcla o dudas, en español"));
        assert!(!i.contains("Contesta en español,"));
        // El mismo o vacio es como uno solo.
        assert_eq!(
            como_contestar("español", Some("Español")),
            "Contesta en español"
        );
        assert_eq!(como_contestar("español", Some(" ")), "Contesta en español");
        assert_eq!(como_contestar("English", None), "Contesta en English");
    }

    #[test]
    fn si_el_usuario_calla_la_ia_lo_sabe() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![
            Respuesta::de_texto("¿Hacemos algo?"),
            Respuesta::de_texto("¿Sigues ahí?"),
        ]);
        contestar(&c, &m);
        contestar(&c, &m);
        let r = m.recibido.lock().unwrap();
        assert_eq!(r[1].mensajes.last().unwrap().texto_entero(), SILENCIO);
    }

    #[test]
    fn limpiar_quita_el_fin_y_lo_que_no_se_lee() {
        assert_eq!(
            limpiar("**Hasta luego.** [colgar]"),
            ("Hasta luego.".to_string(), true)
        );
        assert_eq!(
            limpiar("Vale,\n lo apunto."),
            ("Vale, lo apunto.".to_string(), false)
        );
        assert_eq!(limpiar("Adiós [Colgar] ya"), ("Adiós ya".to_string(), true));
    }

    #[test]
    fn la_respuesta_sale_frase_a_frase_segun_llega() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto(
            "Vale, lo apunto. ¿Para qué hora lo quieres? Dime y listo",
        )]);
        let mut frases = Vec::new();
        c.contestar(&m, &mut |f| frases.push(f.to_string()))
            .unwrap();
        assert_eq!(
            frases,
            [
                "Vale, lo apunto.",
                "¿Para qué hora lo quieres?",
                "Dime y listo"
            ]
        );
    }

    #[test]
    fn el_fin_que_llega_en_trozos_no_se_lee() {
        // El guion llega a trozos por espacios: el «[COLGAR]» va en el
        // ultimo y no se lee, aunque cuelga.
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto("Hasta luego. [COLGAR]")]);
        let mut frases = Vec::new();
        c.contestar(&m, &mut |f| frases.push(f.to_string()))
            .unwrap();
        assert_eq!(frases, ["Hasta luego."]);
        assert!(c.terminada());
        // Y uno partido a medias en el texto que queda.
        let mut l = "Adiós. [COL".to_string();
        assert_eq!(sacar_frases(&mut l), ["Adiós."]);
        l.push_str("GAR]");
        assert_eq!(limpiar(&l), (String::new(), true));
    }

    #[test]
    fn puede_mirar_las_tareas_y_sigue_contestando() {
        let mirado = Arc::new(Mutex::new(Vec::<String>::new()));
        let m2 = Arc::clone(&mirado);
        let c = LlamadaConIa::con_herramientas(
            Datos {
                nombre: "Comprar".into(),
                ahora: "hoy".into(),
                grupo: "llamada-abc123def456".into(),
                ..Datos::default()
            },
            herramientas_de_mirar(),
            Box::new(move |n, a| {
                m2.lock().unwrap().push(format!("{n} {a}"));
                "Compras: leche, pan (2 pendientes)".into()
            }),
        );
        let m = MotorGuionado::nuevo(vec![
            respuesta_que_mira(
                "Déjame mirar.",
                "consultar_tareas",
                r#"{"lista":"Compras"}"#,
            ),
            Respuesta::de_texto("Te faltan la leche y el pan."),
        ]);
        c.oir("qué me falta de compras");
        let mut frases = Vec::new();
        assert_eq!(
            c.contestar(&m, &mut |f| frases.push(f.to_string()))
                .unwrap(),
            "Déjame mirar. Te faltan la leche y el pan."
        );
        assert_eq!(frases, ["Déjame mirar.", "Te faltan la leche y el pan."]);
        assert_eq!(
            *mirado.lock().unwrap(),
            [r#"consultar_tareas {"lista":"Compras"}"#]
        );
        let r = m.recibido.lock().unwrap();
        assert!(
            r[0].herramientas
                .iter()
                .any(|h| h.nombre == "consultar_tareas")
        );
        // La segunda vuelta lleva lo que miro: recuerda todo.
        let ultima = r[1].mensajes.last().unwrap();
        assert_eq!(ultima.rol, Rol::Herramienta);
        assert!(ultima.texto_entero().contains("leche"));
    }

    #[test]
    fn recuerda_toda_la_conversacion() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo((0..4).map(|_| Respuesta::de_texto("Vale.")).collect());
        contestar(&c, &m);
        c.oir("apunta comprar pilas");
        contestar(&c, &m);
        c.oir("y llamar a Ana");
        contestar(&c, &m);
        c.oir("qué te dije primero");
        contestar(&c, &m);
        let r = m.recibido.lock().unwrap();
        let ultima: String = r
            .last()
            .unwrap()
            .mensajes
            .iter()
            .map(Mensaje::texto_entero)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(ultima.contains("comprar pilas"));
        assert!(ultima.contains("llamar a Ana"));
        assert!(ultima.contains("qué te dije primero"));
    }

    #[test]
    fn al_interrumpirse_se_corta_lo_que_faltaba() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto(
            "Tienes tres cosas. La primera es larga. La segunda también. ",
        )]);
        let mut frases = Vec::new();
        let dicho = c
            .contestar(&m, &mut |f| {
                frases.push(f.to_string());
                if frases.len() == 1 {
                    c.interrumpir();
                }
            })
            .unwrap();
        assert_eq!(frases, ["Tienes tres cosas."]);
        assert_eq!(dicho, "Tienes tres cosas.…");
        assert!(!c.terminada());
        // Lo cortado queda en la conversacion, con su «…».
        assert_eq!(c.conversacion()[0].texto, "Tienes tres cosas.…");
    }

    #[test]
    fn el_eco_no_interrumpe() {
        let dice = "Tienes pendiente llamar al banco y comprar el cargador";
        assert!(!es_interrupcion("llamar al banco", dice));
        assert!(!es_interrupcion("espera", dice));
        assert!(es_interrupcion("no espera eso ya lo hice", dice));
        assert!(es_interrupcion("No, ESPERA: eso ya lo hice", dice));
    }

    #[test]
    fn sacar_frases_deja_lo_que_esta_a_medias() {
        let mut l = "Hola. ¿Qué tal".to_string();
        assert_eq!(sacar_frases(&mut l), ["Hola."]);
        assert_eq!(l, " ¿Qué tal");
        let mut l = "Sin punto".to_string();
        assert!(sacar_frases(&mut l).is_empty());
        assert_eq!(l, "Sin punto");
        let mut l = "Espera… vale. ".to_string();
        assert_eq!(sacar_frases(&mut l), ["Espera… vale."]);
    }

    // Los de `TurnosDeLaLlamadaTest.kt` (Android 17c5cf1b y d7011b37).

    #[test]
    fn cortada_mientras_aun_sonaba_queda_solo_lo_que_oyo() {
        let c = LlamadaConIa::nueva(datos());
        c.oir("qué tengo");
        let m = MotorGuionado::nuevo(vec![
            Respuesta::de_texto(
                "Tienes que llamar al banco. Y comprar el cargador. Y pagar la luz.",
            ),
            Respuesta::de_texto("● Vale."),
        ]);
        assert_eq!(
            contestar(&c, &m),
            "Tienes que llamar al banco. Y comprar el cargador. Y pagar la luz."
        );
        c.interrumpir_con(Some("Tienes que llamar al banco. Y comprar"));
        c.interrumpir_con(Some("Tienes"));
        c.oir("espera, eso ya lo hice");
        contestar(&c, &m);
        let ms = m.recibido.lock().unwrap()[1].mensajes.clone();
        assert_eq!(
            ms.iter().map(|x| x.rol).collect::<Vec<_>>(),
            [Rol::Sistema, Rol::Usuario, Rol::Asistente, Rol::Usuario]
        );
        assert_eq!(
            ms[2].texto_entero(),
            "Tienes que llamar al banco. Y comprar…"
        );
    }

    #[test]
    fn si_se_despedia_y_le_corta_ya_no_cuelga() {
        let c = LlamadaConIa::nueva(datos());
        c.oir("nada más");
        contestar(
            &c,
            &MotorGuionado::nuevo(vec![Respuesta::de_texto("Perfecto, hasta luego. [COLGAR]")]),
        );
        assert!(c.terminada());
        c.interrumpir_con(Some("Perfecto"));
        assert!(!c.terminada());
    }

    #[test]
    fn con_la_marca_completa_contesta_y_sin_marca_tambien() {
        let c = LlamadaConIa::nueva(datos());
        c.oir("añade leche");
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto("● Vale, apunto leche.")]);
        assert_eq!(contestar(&c, &m), "Vale, apunto leche.");
        assert_eq!(c.marca(), Marca::Completa);
        let i = c.instrucciones();
        assert!(i.contains('●') && i.contains('◐') && i.contains('○'));
    }

    #[test]
    fn si_se_corto_o_pide_tiempo_no_dice_nada_y_lo_suyo_sigue_junto() {
        for (marca, signo) in [(Marca::Cortada, "◐"), (Marca::PideTiempo, "○")] {
            let c = LlamadaConIa::nueva(datos());
            c.oir("apúntame para el");
            let mut frases = Vec::new();
            let m = MotorGuionado::nuevo(vec![Respuesta::de_texto(signo)]);
            assert_eq!(
                c.contestar(&m, &mut |f| frases.push(f.to_string()))
                    .unwrap(),
                ""
            );
            assert_eq!(c.marca(), marca);
            assert!(frases.is_empty());
            assert!(c.conversacion().iter().all(|t| t.del_usuario));
            c.oir("jueves");
            let m = MotorGuionado::nuevo(vec![Respuesta::de_texto("● Para el jueves.")]);
            contestar(&c, &m);
            let r = m.recibido.lock().unwrap();
            assert!(
                r[0].mensajes
                    .last()
                    .unwrap()
                    .texto_entero()
                    .ends_with("apúntame para el jueves")
            );
        }
    }

    #[test]
    fn si_no_sigue_se_le_empuja() {
        let c = LlamadaConIa::nueva(datos());
        c.oir("déjame pensar");
        contestar(&c, &MotorGuionado::nuevo(vec![Respuesta::de_texto("○")]));
        c.no_siguio(Marca::PideTiempo);
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto("● ¿Ya lo tienes?")]);
        assert_eq!(contestar(&c, &m), "¿Ya lo tienes?");
        assert!(
            m.recibido.lock().unwrap()[0]
                .mensajes
                .last()
                .unwrap()
                .texto_entero()
                .contains(PIDIO_TIEMPO)
        );
    }

    #[test]
    fn el_primer_trozo_sale_en_la_coma_tras_cinco_palabras_o_a_las_doce() {
        let mut b = "Vale, mira, lo que tienes para hoy es esto, ".to_string();
        assert_eq!(
            sacar_frases_desde(&mut b, true),
            ["Vale, mira, lo que tienes para hoy es esto,"]
        );
        assert!(sacar_frases_desde(&mut "Vale, lo ".to_string(), true).is_empty());
        let mut largo =
            "tienes que llamar al banco antes de las cinco porque luego cierra y no ".to_string();
        let t = sacar_frases_desde(&mut largo, true);
        assert_eq!(t[0].split(' ').count(), 12);
        assert!(
            sacar_frases_desde(
                &mut "Vale, mira, lo que tienes para hoy es esto, ".to_string(),
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn no_se_parte_por_una_abreviatura() {
        let mut b = "Llama al Sr. García y a la Dra. Pérez. Luego ".to_string();
        assert_eq!(
            sacar_frases(&mut b),
            ["Llama al Sr. García y a la Dra. Pérez."]
        );
        assert_eq!(
            sacar_frases(&mut "Son 3.5 euros. Y ".to_string()),
            ["Son 3.5 euros."]
        );
        assert!(sacar_frases(&mut "Habla con el Sr. ".to_string()).is_empty());
    }

    #[test]
    fn asentir_no_es_interrumpir() {
        assert!(es_acuse("sí"));
        assert!(es_acuse("vale, vale"));
        assert!(!es_acuse("vale pero no"));
        assert!(!es_acuse(""));
    }

    #[test]
    fn lo_adelantado_se_retira_sin_dejar_nada() {
        let c = LlamadaConIa::nueva(datos());
        c.oir_adelantado("apunta leche");
        let m = MotorGuionado::nuevo(vec![Respuesta::de_texto("● Apunto leche.")]);
        contestar(&c, &m);
        assert_eq!(c.conversacion().len(), 2);
        c.retirar();
        assert!(c.conversacion().is_empty());
        // Confirmado, ya no se retira.
        c.oir_adelantado("apunta pan");
        c.confirmar_adelantado(None);
        c.retirar();
        assert_eq!(c.conversacion().len(), 1);
    }

    /// Lo del usuario que lee el modelo en la peticion `i` (sin las marcas
    /// de la llamada).
    fn leido(m: &MotorGuionado, i: usize) -> Vec<String> {
        m.recibido.lock().unwrap()[i]
            .mensajes
            .iter()
            .filter(|x| x.rol == Rol::Usuario)
            .map(Mensaje::texto_entero)
            .filter(|t| t != CONTESTO && t != SILENCIO)
            .collect()
    }

    #[test]
    fn lo_adelantado_se_suelta_con_el_mismo_sentido_y_queda_la_version_corregida() {
        // `LlamadaComoElDictadoTest.kt` (Android 0.248).
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![
            Respuesta::de_texto("● Vale."),
            Respuesta::de_texto("● Vale."),
        ]);
        // La pausa con el texto rapido: se pide ya.
        c.oir_adelantado("eh apunta comprar pan");
        contestar(&c, &m);
        // La frase cerrada, con la segunda pasada y el mismo sentido: se
        // suelta y la conversacion se queda con la corregida.
        c.confirmar_adelantado(Some("Apunta comprar pan."));
        let conv = c.conversacion();
        assert_eq!(
            conv.iter().rfind(|t| t.del_usuario).unwrap().texto,
            "Apunta comprar pan."
        );
        // El turno siguiente: el modelo lee la version corregida.
        c.oir("y leche");
        contestar(&c, &m);
        let l = leido(&m, 1);
        assert_eq!(l, ["Apunta comprar pan.", "y leche"], "{l:?}");
    }

    #[test]
    fn lo_adelantado_se_tira_si_la_correccion_cambia_el_sentido() {
        let c = LlamadaConIa::nueva(datos());
        let m = MotorGuionado::nuevo(vec![
            Respuesta::de_texto("● Vale."),
            Respuesta::de_texto("● Vale."),
        ]);
        c.oir_adelantado("apunta comprar flan");
        contestar(&c, &m);
        c.retirar();
        c.oir("Apunta comprar pan.");
        contestar(&c, &m);
        assert_eq!(leido(&m, 1), ["Apunta comprar pan."]);
        let del: Vec<String> = c
            .conversacion()
            .into_iter()
            .filter(|t| t.del_usuario)
            .map(|t| t.texto)
            .collect();
        assert_eq!(del, ["Apunta comprar pan."]);
    }

    #[test]
    fn la_proxima_llamada_empieza_por_lo_que_le_gusta() {
        let mut d = datos();
        d.preferencias = vec!["Quiere oír primero las tareas más atrasadas".into()];
        let i = LlamadaConIa::nueva(d).instrucciones();
        assert!(i.contains("- Quiere oír primero las tareas más atrasadas"));
    }
}
