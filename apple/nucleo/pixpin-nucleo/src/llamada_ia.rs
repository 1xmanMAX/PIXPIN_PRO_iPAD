//! **La llamada con IA en el Mac** (Windows 6d42463c, 6ba29c7c, 0d73d3e2,
//! 4aadc094; Android 0.206 y 0.209–0.216): contestar una llamada de PinDesk
//! (o «Llamar a la IA…» de la barra) es querer algo. La IA, con el modelo
//! rapido sin pensar, dice que toca y lo pendiente, pregunta que hacer y
//! conversa por voz; puede **mirar las tareas** (`consultar_tareas`, solo
//! leer); **recuerda toda la llamada**; y **se le puede hablar encima**. Al
//! colgar, si se pidio algo, el pedido va al chat «Asistente», que lo hace
//! con el modelo fuerte; lo que aprende de como le gustan las llamadas va a
//! la memoria (`llamadas.md`, la misma que Windows y Android).
//!
//! Lo puro es de Windows y Android: `pindesk_ia::llamada` (turnos,
//! instrucciones, interrupcion, el pedido) y `pindesk_voz::llamada` (la
//! oreja con su detector de voz y de interrupcion, lo de al colgar). Lo del
//! Mac lo pone Swift: el microfono (AVAudioEngine, con cancelacion de eco),
//! el reconocedor de voz de Apple y la voz del sistema.

use std::sync::{Arc, Mutex};

use pindesk_ia::fechas::{self, Momento};
use pindesk_ia::llamada::{self as ll, Datos, LlamadaConIa};
use pindesk_ia::memoria::Almacen;
use pindesk_ia::motor::{Motor, Seguir};
use pindesk_ia::nube::{MotorNube, claves};
use pindesk_voz::llamada::al_colgar::{self, Dicho, Preferencias};
use pindesk_voz::llamada::interrumpir::{DetectorDeInterrupcion, EcoDelPc, Sensibilidad};
use pindesk_voz::llamada::eco_del_agente::EcoDelAgente;
use pindesk_voz::llamada::oido::{Oido, Oreja};
use pindesk_voz::llamada::turnos::FinDeTurno;
use serde_json::{Map, Value};

use crate::asistente::turno::{AjustesIa, FuenteDelMac};
use crate::{ErrorNucleo, Nucleo};

// ---------------------------------------------------------------- la oreja

/// Lo que oye la oreja de la llamada.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum EventoDeOreja {
    /// Empieza una frase.
    Empieza,
    /// Una pausa a media frase, con lo dicho hasta ahi: se pasa a texto ya y se
    /// dice en [`OrejaDeLlamada::entendido`].
    Pausa { id: u32, wav: Vec<u8> },
    /// Tras la pausa, siguio hablando.
    Sigue,
    /// **Una frase acabada**: su audio en WAV de 16 kHz, para el reconocedor.
    Frase { wav: Vec<u8>, ms_de_voz: i64 },
    /// Sono algo que no era una frase.
    Ruido,
    /// Mientras habla la IA suena algo que puede ser el usuario: bajar su voz.
    Bajar,
    /// No lo era: su voz, como estaba.
    Reanudar,
    /// **Le habla encima**: callarla ya (su frase saldra como `Frase`).
    Interrumpe,
    /// El microfono da silencio digital.
    Mudo,
}

/// **La oreja de la llamada** (`pindesk_voz::llamada::oido::Oreja`): se le
/// da el microfono a 16 kHz, mono, a trozos, y cuenta lo que oye.
#[derive(uniffi::Object)]
pub struct OrejaDeLlamada {
    oreja: Mutex<Oreja>,
    /// Lo que la IA dijo en voz alta, para no tomarlo por alguien que habla.
    eco: Mutex<EcoDelAgente>,
    ritmo: Mutex<Ritmo>,
}

/// **El ritmo de quien habla**: cuanto calla entre frase y frase. Si sigue
/// justo despues de darle por acabado, se le espera algo mas; si no, algo menos.
struct Ritmo {
    turno: FinDeTurno,
    /// Cuando callo en la ultima frase, hasta que se sepa si siguio.
    callo: Option<i64>,
}

/// Lo mas que se espera a quien dejo la frase a medias («abre el…»).
const A_MEDIAS_MS: i64 = 1_600;
/// Lo que se espera a una frase que suena acabada, al principio.
const ACABADA_MS: i64 = 420;
/// Pasado esto sin seguir, la frase estaba acabada.
const SIGUIO_MS: i64 = 1_800;

impl Ritmo {
    fn oir(&mut self, e: &Oido, ahora: i64) {
        match e {
            Oido::Frase { .. } => self.callo = Some(ahora - self.turno.ms()),
            Oido::Empieza => match self.callo.take().map(|c| ahora - c) {
                Some(p) if p < SIGUIO_MS => self.turno.pausa(p),
                Some(_) => self.turno.turno_limpio(),
                None => {}
            },
            _ => {}
        }
    }

    /// El silencio que cierra una frase que va por `texto`.
    fn espera(&self, texto: &str) -> i64 {
        if FinDeTurno::pide_mas(texto) {
            A_MEDIAS_MS
        } else {
            self.turno.ms().min(900)
        }
    }
}

#[uniffi::export]
impl OrejaDeLlamada {
    /// `sensibilidad`: 0 baja, 1 normal, 2 alta (para hablarle encima).
    /// `altavoz`: si su voz sale por el altavoz (su eco se oye mas).
    #[uniffi::constructor]
    pub fn nueva(sensibilidad: u8, altavoz: bool) -> Arc<Self> {
        let detector = DetectorDeInterrupcion::nuevo(
            Sensibilidad::de_indice(sensibilidad),
            EcoDelPc::default(),
            altavoz,
            false,
        );
        Arc::new(OrejaDeLlamada {
            oreja: Mutex::new(Oreja::nueva(None, Some(detector), None)),
            eco: Mutex::default(),
            ritmo: Mutex::new(Ritmo { turno: FinDeTurno::nuevo(ACABADA_MS), callo: None }),
        })
    }

    /// **Audio nuevo** (16 kHz, mono) que acaba en `ahora_ms`. `ia_hablando`:
    /// suena su voz; `interrumpible`: se la puede cortar.
    pub fn trozo(
        &self,
        pcm: Vec<i16>,
        ahora_ms: i64,
        ia_hablando: bool,
        interrumpible: bool,
    ) -> Vec<EventoDeOreja> {
        let mut o = self.oreja.lock().unwrap_or_else(|e| e.into_inner());
        let oido = o.trozo(&pcm, ahora_ms, ia_hablando, interrumpible);
        let mut ritmo = self.ritmo.lock().unwrap_or_else(|e| e.into_inner());
        oido.into_iter()
            .inspect(|e| ritmo.oir(e, ahora_ms))
            .filter_map(|e| match e {
                Oido::Empieza => Some(EventoDeOreja::Empieza),
                Oido::Pausa { id, audio } => Some(EventoDeOreja::Pausa {
                    id,
                    wav: pindesk_voz::llamada::oido::wav_16k(&audio),
                }),
                Oido::Sigue => Some(EventoDeOreja::Sigue),
                Oido::Frase {
                    audio, ms_de_voz, ..
                } => Some(EventoDeOreja::Frase {
                    wav: pindesk_voz::llamada::oido::wav_16k(&audio),
                    ms_de_voz,
                }),
                Oido::Ruido => Some(EventoDeOreja::Ruido),
                Oido::Bajar => Some(EventoDeOreja::Bajar),
                Oido::Reanudar => Some(EventoDeOreja::Reanudar),
                Oido::Interrumpe(_) => Some(EventoDeOreja::Interrumpe),
                Oido::Mudo => Some(EventoDeOreja::Mudo),
                Oido::Eco(_) => None,
            })
            .collect()
    }

    /// Lo que la IA se pone a decir en voz alta.
    pub fn dijo(&self, texto: String) {
        self.eco.lock().unwrap_or_else(|e| e.into_inner()).dijo(&texto, crate::ahora_ms());
    }

    /// **Si lo oido es su propia voz**, que entro por el microfono.
    pub fn es_eco(&self, oido: String) -> bool {
        self.eco.lock().unwrap_or_else(|e| e.into_inner()).es_eco(&oido, false, crate::ahora_ms())
    }

    /// **Lo entendido en la pausa `id`**: si la frase suena acabada se cierra
    /// enseguida; si se quedo a medias («abre el…»), se le espera.
    pub fn entendido(&self, id: u32, texto: String) {
        if texto.trim().is_empty() {
            return;
        }
        let ms = self.ritmo.lock().unwrap_or_else(|e| e.into_inner()).espera(&texto);
        self.oreja.lock().unwrap_or_else(|e| e.into_inner()).esperar(id, ms);
    }
}

// ----------------------------------------------------------- la conversacion

/// Lo que va diciendo la IA, frase a frase (desde el hilo del turno).
#[uniffi::export(foreign)]
pub trait FrasesDeLlamada: Send + Sync {
    /// Una frase acabada, para decirla.
    fn frase(&self, texto: String);
    /// Se pone a mirar algo (la muletilla «Un segundo, que lo miro.»).
    fn mirando(&self);
}

/// **Una llamada con IA** en curso.
#[derive(uniffi::Object)]
pub struct LlamadaIa {
    ia: Arc<LlamadaConIa>,
    rapido: Arc<dyn Motor>,
    nucleo: Arc<Nucleo>,
    nombre: String,
    desfase_ms: i64,
}

fn grupo_nuevo() -> String {
    let b = pindesk_ia::conexiones::oauth::aleatorio(10);
    format!(
        "llamada-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}

/// La fecha y la hora locales en palabras sencillas.
fn ahora_en_palabras(local_ms: i64) -> String {
    let m = Momento::de_ms_locales(local_ms);
    let (y, mes, d) = fechas::fecha_de(m.dia);
    const DIAS: [&str; 7] = [
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábado",
        "domingo",
    ];
    let dia = DIAS[fechas::dia_de_la_semana(m.dia) as usize % 7];
    format!(
        "{dia} {y}-{mes:02}-{d:02}, {:02}:{:02}",
        m.minuto / 60,
        m.minuto % 60
    )
}

/// El almacen de la memoria del asistente (el chat «Asistente», la que
/// viaja), para lo que aprende de las llamadas.
fn almacen_de_memoria(nucleo: &Nucleo) -> Option<Arc<dyn Almacen>> {
    let aparato = nucleo.identidad().ok()?.yo.codigo();
    let (proyecto, carpeta) =
        crate::automatizaciones::chat_del_asistente(nucleo.ruta(), &aparato, crate::ahora_ms())
            .ok()?;
    Some(Arc::new(crate::asistente::memoria::AlmacenQueViaja::nuevo(
        nucleo.ruta(),
        &proyecto,
        &carpeta,
        &aparato,
    )))
}

fn preferencias(nucleo: &Nucleo) -> Vec<String> {
    let Some(a) = almacen_de_memoria(nucleo) else {
        return Vec::new();
    };
    Preferencias::leer(a.leer(Preferencias::FICHERO).ok().flatten().as_deref())
}

#[uniffi::export]
impl Nucleo {
    /// **Empieza una llamada con IA.** `nombre`: quien «llama» (la nota de
    /// voz o la clase); `recado`: lo que se leyo al contestar; `la_pidio`: la
    /// pidio el usuario («Llamar a la IA…»). `idioma`: el nombre del idioma
    /// de la app en su lengua («español»). `adios` y `repite`: las frases de
    /// reserva traducidas. Falla si no hay con que preguntar.
    #[allow(clippy::too_many_arguments)]
    pub fn llamada_ia(
        self: Arc<Self>,
        nombre: String,
        recado: Option<String>,
        la_pidio: bool,
        ajustes: AjustesIa,
        idioma: String,
        adios: String,
        repite: String,
        desfase_ms: i64,
    ) -> Result<Arc<LlamadaIa>, ErrorNucleo> {
        let p = crate::asistente::turno::eleccion_publica(&ajustes.motor);
        // La IA de Apple (gratis), si se eligio o si no hay otra: aqui cabe
        // hasta en la del aparato.
        let apple = || crate::ia_apple::motor(0).map(|m| m as Arc<dyn Motor>);
        let de_la_nube = || -> Option<Arc<dyn Motor>> {
            match claves::leer(p) {
                Some(clave) => Some(Arc::new(MotorNube::nuevo(p, clave).ligero())),
                // Sin clave propia, con la cuenta: por el servidor de PinDesk
                // (Windows `llamada_con_ia.rs`).
                None => crate::cuenta::motor_por_el_servidor()
                    .map(|m| Arc::new(m.ligero()) as Arc<dyn Motor>),
            }
        };
        let rapido = if ajustes.motor == crate::ia_apple::ID {
            apple().or_else(de_la_nube)
        } else {
            de_la_nube().or_else(apple)
        }
        .ok_or_else(|| ErrorNucleo::Asistente {
            detalle: format!("Falta la clave de {}", p.nombre()),
        })?;
        let fuente = FuenteDelMac {
            nucleo: Arc::clone(&self),
            desfase_ms,
            ahora: Momento::de_ms_locales(crate::ahora_ms() + desfase_ms),
        };
        let mut filtro = Map::new();
        filtro.insert("estado".into(), Value::from("pendientes"));
        let pendientes = pindesk_ia::tareas::consultar(&filtro, &fuente).ok();
        let datos = Datos {
            segundo_idioma: None,
            nombre: nombre.clone(),
            recado,
            pendientes,
            ahora: ahora_en_palabras(crate::ahora_ms() + desfase_ms),
            idioma,
            grupo: grupo_nuevo(),
            la_pidio,
            preferencias: preferencias(&self),
        };
        let para_mirar = Arc::clone(&self);
        let mirar: ll::Mirar = Box::new(move |herramienta, argumentos| {
            if !ll::SOLO_LEER.contains(&herramienta) {
                return "ERROR: en la llamada solo se puede mirar".into();
            }
            let filtro = match pindesk_ia::herramientas::reparar_json(argumentos) {
                Some(Value::Object(m)) => m,
                _ => Map::new(),
            };
            let fuente = FuenteDelMac {
                nucleo: Arc::clone(&para_mirar),
                desfase_ms,
                ahora: Momento::de_ms_locales(crate::ahora_ms() + desfase_ms),
            };
            pindesk_ia::tareas::consultar(&filtro, &fuente)
                .unwrap_or_else(|e| format!("ERROR: {e}"))
        });
        let ia = LlamadaConIa::con_herramientas(datos, ll::herramientas_de_mirar(), mirar)
            .con_frases(&adios, &repite);
        Ok(Arc::new(LlamadaIa {
            ia: Arc::new(ia),
            rapido,
            nucleo: self,
            nombre,
            desfase_ms,
        }))
    }
}

#[uniffi::export]
impl LlamadaIa {
    /// **La respuesta de la IA** a lo oido hasta ahora (la primera, el
    /// saludo), frase a frase por `frases`. Bloquea: Swift lo llama en su
    /// hilo. Si se la interrumpe, lo que falte ni se pide ni se dice.
    pub fn contestar(&self, frases: Arc<dyn FrasesDeLlamada>) -> Result<(), ErrorNucleo> {
        let f = Arc::clone(&frases);
        self.ia
            .contestar_con(
                self.rapido.as_ref(),
                &mut || {},
                &mut || f.mirando(),
                &mut |t| frases.frase(t.to_string()),
            )
            .map(|_| ())
            .map_err(|e| ErrorNucleo::Asistente {
                detalle: e.to_string(),
            })
    }

    /// Lo que dijo el usuario (ya en texto).
    pub fn oir(&self, frase: String) {
        self.ia.oir(&frase);
    }

    /// **Le hablo encima**: lo que falte de la respuesta no se dice. `oido`:
    /// lo que llego a oir de ella.
    pub fn interrumpir(&self, oido: Option<String>) {
        self.ia.interrumpir_con(oido.as_deref());
    }

    /// Si la IA se despidio (toca colgar).
    pub fn terminada(&self) -> bool {
        self.ia.terminada()
    }

    /// Si el usuario llego a decir algo.
    pub fn hablo(&self) -> bool {
        self.ia.hablo()
    }

    /// **Al colgar** (bloquea; en su hilo): el analisis con el modelo
    /// rapido, lo aprendido de como le gustan las llamadas a la memoria y,
    /// si se pidio algo, **el pedido para el chat «Asistente»** (Swift lo
    /// escribe alli y lo hace el asistente). `None`: no se pidio nada.
    pub fn al_colgar(&self, segundos: u64) -> Option<String> {
        let turnos: Vec<Dicho> = self
            .ia
            .conversacion()
            .into_iter()
            .map(|t| Dicho {
                del_usuario: t.del_usuario,
                texto: t.texto,
            })
            .collect();
        if !turnos.iter().any(|t| t.del_usuario) {
            return None;
        }
        let sabidas = preferencias(&self.nucleo);
        let mut p = pindesk_ia::motor::Peticion::nueva(vec![
            pindesk_ia::motor::Mensaje::sistema(al_colgar::instrucciones_del_analisis(&sabidas)),
            pindesk_ia::motor::Mensaje::usuario(al_colgar::conversacion(&turnos)),
        ]);
        p.max_tokens = 500;
        p.temperatura = 0.0;
        p.pensar = false;
        let analisis = self
            .rapido
            .completar(&p, &mut |_| Seguir::Si)
            .ok()
            .and_then(|r| al_colgar::leer_analisis(&r.texto));
        if let Some(a) = &analisis
            && !a.preferencias.is_empty()
            && let Some(m) = almacen_de_memoria(&self.nucleo)
        {
            let juntas = Preferencias::fusionar(&sabidas, &a.preferencias);
            if juntas != sabidas {
                let _ = m.escribir(Preferencias::FICHERO, &Preferencias::texto(&juntas));
            }
        }
        let _ = self.desfase_ms;
        let acciones = al_colgar::decidir(&turnos, analisis.as_ref())?;
        Some(al_colgar::pedido(
            &self.nombre,
            segundos,
            &acciones,
            &turnos,
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_oreja_oye_una_frase_y_el_silencio_no() {
        let o = OrejaDeLlamada::nueva(1, false);
        // Un segundo de silencio: nada que sea una frase.
        let mut ms = 0i64;
        let mut eventos = Vec::new();
        for _ in 0..50 {
            ms += 20;
            eventos.extend(o.trozo(vec![0i16; 320], ms, false, false));
        }
        assert!(
            !eventos
                .iter()
                .any(|e| matches!(e, EventoDeOreja::Frase { .. }))
        );
        // Un tono de voz de un segundo y luego silencio: una frase.
        for k in 0..60 {
            ms += 20;
            let t: Vec<i16> = (0..320)
                .map(|i| {
                    ((((k * 320 + i) as f64) * 2.0 * std::f64::consts::PI * 220.0 / 16_000.0).sin()
                        * 8000.0) as i16
                })
                .collect();
            eventos.extend(o.trozo(t, ms, false, false));
        }
        for _ in 0..150 {
            ms += 20;
            eventos.extend(o.trozo(vec![0i16; 320], ms, false, false));
        }
        assert!(eventos.contains(&EventoDeOreja::Empieza), "{eventos:?}");
        let frase = eventos.iter().find_map(|e| match e {
            EventoDeOreja::Frase { wav, .. } => Some(wav.clone()),
            _ => None,
        });
        let wav = frase.expect("una frase");
        assert_eq!(&wav[..4], b"RIFF");
    }

    #[test]
    fn lo_acabado_se_cierra_antes_y_lo_que_queda_a_medias_se_espera() {
        // Cuanto tarda en cerrar la frase desde que calla, con ese texto.
        let tarda = |texto: &str| {
            let o = OrejaDeLlamada::nueva(1, false);
            let mut ms = 0i64;
            let voz = |k: i64| -> Vec<i16> {
                (0..320)
                    .map(|i| ((((k * 320 + i) as f64) * 2.0 * std::f64::consts::PI * 220.0 / 16_000.0).sin() * 8000.0) as i16)
                    .collect()
            };
            for k in 0..110 {
                ms += 20;
                o.trozo(if k < 50 { vec![0; 320] } else { voz(k) }, ms, false, false);
            }
            let callo = ms;
            for _ in 0..150 {
                ms += 20;
                for e in o.trozo(vec![0; 320], ms, false, false) {
                    match e {
                        EventoDeOreja::Pausa { id, wav } => {
                            assert!(wav.len() > 16_000, "con lo dicho");
                            o.entendido(id, texto.into());
                        }
                        EventoDeOreja::Frase { .. } => return ms - callo,
                        _ => {}
                    }
                }
            }
            panic!("no se cerro");
        };
        let (acabada, medias, sin_texto) = (tarda("Pasa a la siguiente página."), tarda("Ábreme el"), tarda(""));
        assert!(acabada <= 440, "{acabada}");
        assert!(medias >= 1_500, "{medias}");
        assert!((650..=760).contains(&sin_texto), "{sin_texto}");
    }

    #[test]
    fn no_se_contesta_a_si_misma() {
        let o = OrejaDeLlamada::nueva(1, true);
        o.dijo("La viga del eje B mide cuatro metros con veinticinco.".into());
        assert!(o.es_eco("viga del eje B mide cuatro metros con veinticinco".into()));
        assert!(!o.es_eco("¿Y cuánto pesa el acero de la losa?".into()));
    }

    #[test]
    fn la_hora_va_en_palabras() {
        let a = ahora_en_palabras(1_793_582_613_265);
        assert!(a.contains('-') && a.contains(':'), "{a}");
        assert!(grupo_nuevo().starts_with("llamada-"));
        assert_ne!(grupo_nuevo(), grupo_nuevo());
    }
}
