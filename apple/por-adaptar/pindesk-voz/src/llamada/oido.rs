//! **El oido de la llamada con IA** (`OidoDeLaLlamada.kt` y `OidoPropio.kt`,
//! Android `72093540`, `4a558148`, `7830ab7b`).
//!
//! - **Con que se oye** ([`orden`]): como en Android, el reconocedor del
//!   aparato que mejor va primero, el servidor si ha dicho que si, el del
//!   sistema despues y el servidor sin confirmar el ultimo. En el PC el «de
//!   corriente» puede ser Whisper (el de siempre de la llamada) o Vosk; el
//!   del sistema es el de Windows.
//! - **Que texto vale** ([`decidir_texto`]): el del servidor (Whisper en
//!   Groq, `POST /v1/voz-a-texto`) si llega en 1,5 s; si no, el del PC.
//! - **Lo que contesta el servidor** ([`leer_estado`], [`leer_texto`]) y el
//!   WAV que se le manda ([`wav_16k`]).
//! - **La oreja** ([`Oreja`]): el microfono a frases con
//!   [`super::micro::VadDeEnergia`] (y Silero si esta), las pausas a media
//!   frase (para adelantar la respuesta y preguntar a Smart Turn) y, mientras
//!   habla la IA, la interrupcion ([`super::interrumpir`]).

use std::sync::Arc;

use super::interrumpir::{
    DetectorDeInterrupcion, EcoDelPc, EventoEncima, Interrupcion, ReferenciaDeLaVoz,
};
use super::micro::{self, Cierre, EventoVad, VadDeEnergia, VigiaDelSilencio};
use super::silero::PuertaDeSilero;

/// **Un reconocedor** de la llamada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconocedor {
    /// Whisper en el PC (con ONNX Runtime), frase a frase.
    Whisper,
    /// Vosk en el PC.
    Vosk,
    /// El reconocedor de voz de Windows (SAPI).
    Windows,
    /// El servidor de PinDesk (`/v1/voz-a-texto`, Whisper en Groq).
    Servidor,
}

/// Lo que se eligio en Ajustes › Voz (`[llamada] oido`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EleccionDelOido {
    Automatico,
    Solo(Reconocedor),
}

impl EleccionDelOido {
    pub const OPCIONES: [EleccionDelOido; 5] = [
        EleccionDelOido::Automatico,
        EleccionDelOido::Solo(Reconocedor::Whisper),
        EleccionDelOido::Solo(Reconocedor::Vosk),
        EleccionDelOido::Solo(Reconocedor::Windows),
        EleccionDelOido::Solo(Reconocedor::Servidor),
    ];

    pub fn de(guardada: &str) -> EleccionDelOido {
        match guardada.trim() {
            "whisper" => EleccionDelOido::Solo(Reconocedor::Whisper),
            "vosk" => EleccionDelOido::Solo(Reconocedor::Vosk),
            "windows" => EleccionDelOido::Solo(Reconocedor::Windows),
            "servidor" => EleccionDelOido::Solo(Reconocedor::Servidor),
            _ => EleccionDelOido::Automatico,
        }
    }

    pub fn guardar(self) -> &'static str {
        match self {
            EleccionDelOido::Automatico => "",
            EleccionDelOido::Solo(Reconocedor::Whisper) => "whisper",
            EleccionDelOido::Solo(Reconocedor::Vosk) => "vosk",
            EleccionDelOido::Solo(Reconocedor::Windows) => "windows",
            EleccionDelOido::Solo(Reconocedor::Servidor) => "servidor",
        }
    }
}

/// **Lo que hay en este PC para oir.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OidosDelPc {
    /// Whisper bajado y ONNX Runtime a mano.
    pub whisper: bool,
    /// El modelo de Vosk del idioma, bajado.
    pub vosk: bool,
    /// Windows tiene reconocedor de ese idioma.
    pub windows: bool,
    /// Hay sesion de PinDesk con el asistente: el servidor puede oir.
    pub servidor: bool,
    /// Y el servidor lo ha confirmado (`GET /v1/voz-a-texto`).
    pub servidor_confirmado: bool,
}

/// **El orden de los reconocedores.** Elegido uno a mano, ese primero y los
/// demas de reserva (nunca se queda sin oir si hay con que).
pub fn orden(e: EleccionDelOido, t: OidosDelPc) -> Vec<Reconocedor> {
    let mut v = Vec::new();
    let local = if t.whisper {
        Some(Reconocedor::Whisper)
    } else if t.vosk {
        Some(Reconocedor::Vosk)
    } else {
        None
    };
    if let Some(l) = local {
        v.push(l);
    } else if t.servidor && t.servidor_confirmado {
        // Sin modelo en el PC: mejor el servidor confirmado que el de
        // Windows, que entiende mal el habla natural.
        v.push(Reconocedor::Servidor);
    }
    if t.windows {
        v.push(Reconocedor::Windows);
    }
    if local.is_none() && t.servidor && !t.servidor_confirmado {
        v.push(Reconocedor::Servidor);
    }
    if local == Some(Reconocedor::Whisper) && t.vosk {
        v.insert(1, Reconocedor::Vosk);
    }
    if let EleccionDelOido::Solo(r) = e {
        let posible = match r {
            Reconocedor::Whisper => t.whisper,
            Reconocedor::Vosk => t.vosk,
            Reconocedor::Windows => t.windows,
            Reconocedor::Servidor => t.servidor,
        };
        if posible {
            v.retain(|x| *x != r);
            v.insert(0, r);
        }
    }
    v
}

/// Si la frase va tambien al servidor mientras el PC la pasa a texto: con
/// su si, y si el primero no es ya el servidor.
pub fn con_servidor_a_la_vez(primero: Option<Reconocedor>, t: OidosDelPc) -> bool {
    t.servidor && t.servidor_confirmado && primero.is_some_and(|p| p != Reconocedor::Servidor)
}

// ---------------------------------------------------------------- que texto vale

/// Lo que se espera al servidor teniendo ya el texto del PC.
pub const ESPERA_NUBE_MS: i64 = 1_500;
/// Lo que se le espera si el PC no entendio nada.
pub const ESPERA_SIN_LOCAL_MS: i64 = 4_000;

/// Como va el servidor con esta frase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nube {
    NoHay,
    Pendiente,
    Llego(String),
    /// `definitivo`: no merece la pena volver a intentarlo en esta llamada.
    Fallo {
        motivo: String,
        definitivo: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Texto {
    Esperar,
    Usar { texto: String, del_servidor: bool },
    Nada,
}

/// Que hacer con una frase acabada hace `pasado_ms`, con el texto `local`
/// del PC (vacio: nada) y el servidor asi.
pub fn decidir_texto(local: &str, nube: &Nube, pasado_ms: i64) -> Texto {
    let l = local.trim();
    let con_local = if l.is_empty() {
        Texto::Nada
    } else {
        Texto::Usar {
            texto: l.to_string(),
            del_servidor: false,
        }
    };
    match nube {
        Nube::Llego(t) => {
            let t = t.trim();
            if t.is_empty() || es_invento(t) {
                con_local
            } else {
                Texto::Usar {
                    texto: t.to_string(),
                    del_servidor: true,
                }
            }
        }
        Nube::Fallo { .. } | Nube::NoHay => con_local,
        Nube::Pendiente => {
            let espera = if l.is_empty() {
                ESPERA_SIN_LOCAL_MS
            } else {
                ESPERA_NUBE_MS
            };
            if pasado_ms >= espera {
                con_local
            } else {
                Texto::Esperar
            }
        }
    }
}

/// Lo que Whisper «oye» cuando solo hay ruido: los creditos de los
/// subtitulos con los que aprendio.
pub fn es_invento(texto: &str) -> bool {
    const INVENTOS: [&str; 8] = [
        "amara.org",
        "subtitulos realizados",
        "subtitulos por",
        "gracias por ver",
        "suscribete",
        "thanks for watching",
        "subtitles by",
        "untertitel",
    ];
    let t = super::normalizar(texto);
    INVENTOS.iter().any(|i| t.contains(i))
}

// ---------------------------------------------------------------- el servidor

/// **Por que la voz en la nube no es para esta cuenta** (el servidor,
/// Android `03173ea3`: la funcion `voz.nube` del catalogo y el modo de cada
/// persona en el panel, plan, ilimitado, limitado o solo de pago). Se le
/// dice al usuario una vez y se oye con lo del PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinNube {
    /// `voz_no_permitida`: su plan (o el panel) no le da la voz en la nube.
    NoPermitida,
    /// `voz_solo_pago`: solo con Pro, lo pagado o la prueba.
    SoloPago,
    /// `cupo_de_voz_agotado`: se acabo lo de hoy.
    CupoAgotado,
}

impl SinNube {
    /// El de un codigo de error del servidor.
    pub fn de_codigo(codigo: &str) -> Option<SinNube> {
        match codigo.trim() {
            "voz_no_permitida" => Some(SinNube::NoPermitida),
            "voz_solo_pago" => Some(SinNube::SoloPago),
            "cupo_de_voz_agotado" => Some(SinNube::CupoAgotado),
            _ => None,
        }
    }

    /// El de una respuesta de error del POST (`{"error": "…"}`), o `None`.
    pub fn de_respuesta(cuerpo: &str) -> Option<SinNube> {
        serde_json::from_str::<serde_json::Value>(cuerpo)
            .ok()
            .and_then(|v| v.get("error")?.as_str().and_then(SinNube::de_codigo))
    }

    /// Para guardarlo en un atomico (0 es «ninguno»).
    pub fn numero(self) -> u8 {
        match self {
            SinNube::NoPermitida => 1,
            SinNube::SoloPago => 2,
            SinNube::CupoAgotado => 3,
        }
    }

    pub fn de_numero(n: u8) -> Option<SinNube> {
        match n {
            1 => Some(SinNube::NoPermitida),
            2 => Some(SinNube::SoloPago),
            3 => Some(SinNube::CupoAgotado),
            _ => None,
        }
    }

    /// La clave del texto para el usuario (`crates/pindesk-store/i18n`).
    pub fn clave_del_aviso(self) -> &'static str {
        match self {
            SinNube::NoPermitida => "voz-nube-no-permitida",
            SinNube::SoloPago => "voz-nube-solo-pago",
            SinNube::CupoAgotado => "voz-nube-cupo-agotado",
        }
    }
}

/// Lo que dice `GET /v1/voz-a-texto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoDelServidor {
    pub configurada: bool,
    /// Si esta cuenta puede usarla (un servidor de antes no lo dice: si).
    pub permitida: bool,
    /// Por que no, si lo dice (`error`: `voz_no_permitida`, `voz_solo_pago`).
    pub error: Option<String>,
    /// Lo que queda del cupo de voz de hoy, si lo dice.
    pub quedan: Option<i64>,
    /// El modelo de Whisper que le toca (el del panel o el suyo), si lo dice.
    pub modelo: Option<String>,
    /// Su modo en el panel (`plan`, `ilimitado`, `limitado`, `pago`).
    pub modo: Option<String>,
}

impl EstadoDelServidor {
    /// Si se puede oir con el: configurado, permitido y con cupo.
    pub fn vale(&self) -> bool {
        self.configurada && self.permitida && self.quedan.is_none_or(|q| q > 0)
    }

    /// **Lo que hay que decirle al usuario**, si la nube no es para el (no
    /// lo es por su plan o su cupo; sin la clave en el servidor no se dice
    /// nada: se oye con lo del PC como siempre).
    pub fn sin_nube(&self) -> Option<SinNube> {
        if !self.permitida {
            return Some(
                self.error
                    .as_deref()
                    .and_then(SinNube::de_codigo)
                    .unwrap_or(SinNube::NoPermitida),
            );
        }
        (self.configurada && self.quedan.is_some_and(|q| q <= 0)).then_some(SinNube::CupoAgotado)
    }
}

/// `{"configurada": true, "permitida": true, "modelo": …, "modo": "plan",
/// "cupo": {"quedan": 120, …}}`; sin permiso, `configurada: false`,
/// `permitida: false` y su `error`.
pub fn leer_estado(json: &str) -> Option<EstadoDelServidor> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let configurada = v.get("configurada")?.as_bool()?;
    let texto = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };
    let quedan = v
        .get("cupo")
        .and_then(|c| c.get("quedan"))
        .and_then(serde_json::Value::as_i64);
    Some(EstadoDelServidor {
        configurada,
        permitida: v
            .get("permitida")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true),
        error: texto("error"),
        quedan,
        modelo: texto("modelo"),
        modo: texto("modo"),
    })
}

/// `{"texto": "…"}` del POST.
pub fn leer_texto(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(v.get("texto")?.as_str()?.trim().to_string())
}

/// Si un fallo del servidor deja fuera la nube lo que queda de llamada (sin
/// configurar, sin sesion, sin asistente, sin cupo, sin permiso o solo de
/// pago).
pub fn fallo_definitivo(codigo: u32, cuerpo: &str) -> bool {
    matches!(codigo, 401 | 403)
        || [
            "voz_no_configurada",
            "cupo_de_voz_agotado",
            "asistente_no_disponible",
            "voz_no_permitida",
            "voz_solo_pago",
        ]
        .iter()
        .any(|e| cuerpo.contains(e))
}

/// **El WAV** (PCM de 16 bits, mono, 16 kHz) que se le manda al servidor.
pub fn wav_16k(pcm: &[i16]) -> Vec<u8> {
    let datos = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + pcm.len() * 2);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + datos).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&16_000u32.to_le_bytes());
    w.extend_from_slice(&32_000u32.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&datos.to_le_bytes());
    for m in pcm {
        w.extend_from_slice(&m.to_le_bytes());
    }
    w
}

/// Lo que mas tarda en dar texto una frase de la llamada: el servidor no
/// acepta mas de 30 s y la frase se cierra a los 12.
pub const MAXIMO_POR_FRASE_S: usize = 30;

// ---------------------------------------------------------------- la oreja

/// Lo que cuenta la [`Oreja`].
#[derive(Debug, Clone, PartialEq)]
pub enum Oido {
    /// Empieza una frase.
    Empieza,
    /// **Una pausa a media frase** ([`PAUSA_MS`] de silencio): con su audio
    /// se puede adelantar la respuesta y preguntar a Smart Turn.
    Pausa { id: u32, audio: Vec<i16> },
    /// Tras una pausa, siguio hablando.
    Sigue,
    /// **Una frase acabada**, con su audio (16 kHz).
    Frase {
        audio: Vec<i16>,
        ms_de_voz: i64,
        ms: i64,
        cierre: Cierre,
    },
    /// Sono algo que no era una frase.
    Ruido,
    /// Mientras habla la IA suena algo que puede ser el usuario: bajar su voz.
    Bajar,
    /// No lo era: su voz, como estaba.
    Reanudar,
    /// **Le habla encima**: callarla ya. Su frase sigue y saldra como
    /// [`Oido::Frase`], con lo oido desde que empezo.
    Interrumpe(Interrupcion),
    /// Lo aprendido de su eco en este turno de la IA (para recordarlo).
    Eco(EcoDelPc),
    /// El microfono da silencio digital.
    Mudo,
}

/// La pausa a media frase que se avisa.
pub const PAUSA_MS: i64 = 200;
/// Lo de antes de la voz que va con la frase.
pub const ANTES_MS: i64 = 300;
const HZ: i64 = 16;
/// Lo que se guarda sin frase en marcha (para no perder el principio de una
/// interrupcion).
const GUARDAR_MS: i64 = 3_000;

/// Quien recibe el audio limpio de la oreja ([`Oreja::con_pcm_limpio`]).
pub type PcmLimpio = Box<dyn FnMut(&[i16]) + Send>;

/// **La oreja de la llamada**: se le da el audio del microfono a 16 kHz a
/// trozos ([`Oreja::trozo`]) y cuenta lo que oye.
pub struct Oreja {
    vad: VadDeEnergia,
    /// El silencio que cierra la frase de fabrica (lo aprendido).
    pub base_ms: i64,
    silero: Option<PuertaDeSilero>,
    detector: Option<DetectorDeInterrupcion>,
    referencia: Option<Arc<ReferenciaDeLaVoz>>,
    vigia: VigiaDelSilencio,
    oido: Vec<i16>,
    /// La muestra (contada desde el principio) del primero de `oido`.
    base: i64,
    total: i64,
    resto: Vec<i16>,
    inicio: Option<i64>,
    pausa_dicha: bool,
    id_pausa: u32,
    en_la_ia: bool,
    /// Tras una interrupcion, lo que suena es del usuario aunque la voz
    /// tarde un poco en callar.
    interrumpida: bool,
    /// **El cancelador de eco con lo que suena** (Android `45d9962e`,
    /// [`super::eco::EcoEnElMicro`]): lo que suena se resta del microfono
    /// antes de todo lo demas. `None`: como antes.
    eco: Option<super::eco::EcoEnElMicro>,
    /// **Interrumpirla por lo que queda tras el eco** (Android `63e74e77`,
    /// [`super::voz_tras_el_eco`]): con el cancelador propio ya aprendido,
    /// Silero y la voz cercana sobre lo limpio la cortan sin esperar
    /// palabras, tambien por el altavoz. `None`: solo lo de siempre.
    voz_tras_eco: Option<super::voz_tras_el_eco::VozEncimaTrasElEco>,
    /// **El audio limpio, para quien lo quiera** (Android `PcmLimpio` y
    /// `PcmEnVivo`): la voz en la nube en streaming lo recibe segun se oye.
    pcm_limpio: Option<PcmLimpio>,
}

impl Oreja {
    pub fn nueva(
        silero: Option<PuertaDeSilero>,
        detector: Option<DetectorDeInterrupcion>,
        referencia: Option<Arc<ReferenciaDeLaVoz>>,
    ) -> Oreja {
        Oreja {
            vad: VadDeEnergia::default(),
            base_ms: VadDeEnergia::CALLADO_MS,
            silero,
            detector,
            referencia,
            vigia: VigiaDelSilencio::default(),
            oido: Vec::new(),
            base: 0,
            total: 0,
            resto: Vec::new(),
            inicio: None,
            pausa_dicha: false,
            id_pausa: 0,
            en_la_ia: false,
            interrumpida: false,
            eco: None,
            voz_tras_eco: None,
            pcm_limpio: None,
        }
    }

    /// Con el cancelador de eco propio delante ([`super::eco::EcoEnElMicro`]).
    pub fn con_eco(mut self, eco: super::eco::EcoEnElMicro) -> Oreja {
        self.eco = Some(eco);
        self
    }

    /// Con el vigia de lo limpio ([`super::voz_tras_el_eco`]): solo sirve
    /// con el cancelador propio delante ([`Oreja::con_eco`]).
    pub fn con_voz_tras_el_eco(mut self, v: super::voz_tras_el_eco::VozEncimaTrasElEco) -> Oreja {
        self.voz_tras_eco = Some(v);
        self
    }

    /// Con quien recibe el audio ya limpio (16 kHz, mono), trozo a trozo y
    /// desde el hilo del microfono: no debe bloquear.
    pub fn con_pcm_limpio(mut self, f: PcmLimpio) -> Oreja {
        self.pcm_limpio = Some(f);
        self
    }

    /// Como va el cancelador de eco propio (para el registro), si lo hay.
    pub fn estado_del_eco(&self) -> Option<super::eco::EstadoDelEco> {
        self.eco.as_ref().and_then(super::eco::EcoEnElMicro::estado)
    }

    /// El retraso del eco medido y lo que se quita (dB), para el registro.
    pub fn eco_medido(&self) -> Option<(Option<i64>, f64)> {
        self.eco
            .as_ref()
            .map(|e| (e.retraso_ms(), e.atenuacion_db()))
    }

    /// El silencio que cierra la frase ahora (lo aprendido).
    pub fn poner_base(&mut self, ms: i64) {
        self.base_ms = ms;
        if !self.vad.hablando() {
            self.vad.callado_ms = ms;
        }
    }

    /// **Lo que dijo Smart Turn** para la pausa `id`: el silencio que cierra
    /// esta frase.
    pub fn turno(&mut self, id: u32, p: Option<f32>, lento: bool) {
        if id == self.id_pausa && self.vad.hablando() {
            self.vad.callado_ms =
                super::smart_turn::DecisionDeTurno::espera(self.base_ms, p, false, lento);
        }
    }

    /// **El silencio que cierra esta frase**, segun lo que se entendio en la
    /// pausa `id` (si ya siguio hablando no vale).
    pub fn esperar(&mut self, id: u32, ms: i64) {
        if id == self.id_pausa && self.pausa_dicha && self.vad.hablando() {
            self.vad.callado_ms = ms;
        }
    }

    /// Si se esta oyendo una frase.
    pub fn hablando(&self) -> bool {
        self.vad.hablando()
    }

    /// El ruido de fondo de ahora (para el registro).
    pub fn ruido(&self) -> f64 {
        self.vad.ruido()
    }

    /// Lo que sabe Silero (para el registro).
    pub fn silero(&self) -> Option<String> {
        self.silero.as_ref().map(PuertaDeSilero::texto)
    }

    fn audio_desde(&self, desde: i64) -> Vec<i16> {
        let a = (desde - self.base).clamp(0, self.oido.len() as i64) as usize;
        self.oido[a..].to_vec()
    }

    /// **Audio nuevo** (16 kHz, mono) que acaba en `ahora_ms`.
    /// `ia_hablando`: suena su voz; `interrumpible`: se la puede cortar (no
    /// en el saludo ni mientras mira algo).
    pub fn trozo(
        &mut self,
        pcm: &[i16],
        ahora_ms: i64,
        ia_hablando: bool,
        interrumpible: bool,
    ) -> Vec<Oido> {
        // Lo que suena, restado antes de que lo oiga nadie.
        let limpio = self.eco.as_mut().and_then(|e| e.limpiar(pcm, ahora_ms));
        let pcm = limpio.as_deref().unwrap_or(pcm);
        if let Some(f) = &mut self.pcm_limpio {
            f(pcm);
        }
        let mut salida = Vec::new();
        if let Some(s) = &mut self.silero {
            s.alimentar(pcm);
        }
        if !ia_hablando {
            self.interrumpida = false;
        }
        let ia = ia_hablando && !self.interrumpida;
        self.resto.extend_from_slice(pcm);
        let trama = (VadDeEnergia::TRAMA_MS * HZ) as usize;
        let tramas = self.resto.len() / trama;
        let resto = std::mem::take(&mut self.resto);
        for (k, t) in resto.chunks_exact(trama).enumerate() {
            let empieza = self.total;
            self.oido.extend_from_slice(t);
            self.total += trama as i64;
            // La hora de esta trama en el reloj de la llamada.
            let quedan = (tramas - 1 - k) as i64 * VadDeEnergia::TRAMA_MS;
            let t_ms = ahora_ms - quedan;
            let (r, p) = (micro::rms(t), micro::pico(t));
            if self.vigia.mirar(p, r, VadDeEnergia::TRAMA_MS, !ia) {
                salida.push(Oido::Mudo);
            }
            let silero = self
                .silero
                .as_ref()
                .and_then(|s| s.en(empieza + trama as i64 / 2));
            if ia && !self.interrumpida {
                if !self.en_la_ia {
                    self.en_la_ia = true;
                    self.vad.reiniciar();
                    self.inicio = None;
                    if self.pausa_dicha {
                        self.pausa_dicha = false;
                        salida.push(Oido::Sigue);
                    }
                    if let Some(d) = &mut self.detector {
                        d.reiniciar();
                    }
                    if let Some(v) = &mut self.voz_tras_eco {
                        v.reiniciar();
                    }
                }
                self.vad.solo_suelo(r);
                // **Tras el eco** (Android `63e74e77`): con el cancelador
                // propio aprendido, lo limpio decide (sin esperar palabras).
                let limpia = match (&self.eco, &mut self.voz_tras_eco) {
                    (Some(e), Some(v)) if e.de_fiar(t_ms) => {
                        let voz = e.estado().map_or(0.0, |x| x.0.voz_cercana);
                        v.trama(r, self.vad.ruido(), silero, voz, t_ms)
                    }
                    _ => None,
                };
                if interrumpible && let Some(i) = limpia {
                    tracing::info!(
                        voz_ms = i.voz_ms,
                        vigia = self
                            .voz_tras_eco
                            .as_ref()
                            .map(|v| v.texto())
                            .unwrap_or_default(),
                        eco = self.estado_del_eco().map(|e| e.texto()).unwrap_or_default(),
                        "oido: le hablo encima (tras el eco)"
                    );
                    self.vad.forzar_inicio(i.voz_ms, i.mic);
                    self.vad.callado_ms = self.base_ms;
                    self.inicio = Some(self.total - (i.desde_ms + ANTES_MS) * HZ);
                    self.interrumpida = true;
                    self.en_la_ia = false;
                    salida.push(Oido::Interrumpe(i));
                    if let Some(d) = &mut self.detector {
                        salida.push(Oido::Eco(d.aprendido_ahora()));
                        d.reiniciar();
                    }
                    continue;
                }
                if interrumpible && let Some(d) = &mut self.detector {
                    let referencia = match &self.referencia {
                        Some(x) => x.maximo(
                            t_ms - DetectorDeInterrupcion::ECO_ANTES_MS,
                            t_ms + DetectorDeInterrupcion::ECO_DESPUES_MS,
                        ),
                        None => None,
                    };
                    let e = d.trama(
                        r,
                        referencia,
                        Some(micro::cruces(t)),
                        VadDeEnergia::TRAMA_MS,
                        silero,
                    );
                    match e {
                        Some(EventoEncima::Bajar) => salida.push(Oido::Bajar),
                        Some(EventoEncima::Reanudar) => salida.push(Oido::Reanudar),
                        Some(EventoEncima::Interrumpe(i)) => {
                            self.vad.forzar_inicio(i.voz_ms, i.mic);
                            self.vad.callado_ms = self.base_ms;
                            self.inicio = Some(self.total - (i.desde_ms + ANTES_MS) * HZ);
                            self.interrumpida = true;
                            self.en_la_ia = false;
                            salida.push(Oido::Interrumpe(i));
                        }
                        None => {}
                    }
                }
                continue;
            }
            if self.en_la_ia {
                self.en_la_ia = false;
                if let Some(d) = &mut self.detector {
                    salida.push(Oido::Eco(d.aprendido_ahora()));
                }
            }
            match self.vad.meter(r, VadDeEnergia::TRAMA_MS, silero) {
                Some(EventoVad::Empieza) => {
                    self.inicio = Some(empieza - (VadDeEnergia::ARRANQUE_MS + ANTES_MS) * HZ);
                    self.pausa_dicha = false;
                    salida.push(Oido::Empieza);
                }
                Some(EventoVad::Acaba {
                    ms_de_voz,
                    ms,
                    cierre,
                }) => {
                    let audio = self.audio_desde(self.inicio.unwrap_or(self.total));
                    self.inicio = None;
                    self.pausa_dicha = false;
                    self.vad.callado_ms = self.base_ms;
                    salida.push(Oido::Frase {
                        audio,
                        ms_de_voz,
                        ms,
                        cierre,
                    });
                }
                Some(EventoVad::Ruido) => {
                    self.inicio = None;
                    self.vad.callado_ms = self.base_ms;
                    if self.pausa_dicha {
                        self.pausa_dicha = false;
                        salida.push(Oido::Sigue);
                    }
                    salida.push(Oido::Ruido);
                }
                None if self.vad.hablando() => {
                    let s = self.vad.silencio_ms();
                    if s >= PAUSA_MS && !self.pausa_dicha {
                        self.pausa_dicha = true;
                        self.id_pausa += 1;
                        let audio = self.audio_desde(self.inicio.unwrap_or(self.total));
                        salida.push(Oido::Pausa {
                            id: self.id_pausa,
                            audio,
                        });
                    } else if s == 0 && self.pausa_dicha {
                        self.pausa_dicha = false;
                        self.vad.callado_ms = self.base_ms;
                        salida.push(Oido::Sigue);
                    }
                }
                None => {}
            }
        }
        let sobra = resto.len() - tramas * trama;
        self.resto = resto[resto.len() - sobra..].to_vec();
        // Lo que ya no hace falta, fuera.
        let guardar = match self.inicio {
            Some(i) => i.min(self.total - GUARDAR_MS * HZ),
            None => self.total - GUARDAR_MS * HZ,
        };
        if guardar > self.base {
            let quitar = ((guardar - self.base) as usize).min(self.oido.len());
            self.oido.drain(..quitar);
            self.base += quitar as i64;
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::llamada::interrumpir::Sensibilidad;
    use std::f64::consts::PI;

    fn todo() -> OidosDelPc {
        OidosDelPc {
            whisper: true,
            vosk: true,
            windows: true,
            servidor: true,
            servidor_confirmado: true,
        }
    }

    #[test]
    fn el_orden_de_los_reconocedores() {
        use Reconocedor::*;
        let auto = EleccionDelOido::Automatico;
        assert_eq!(orden(auto, todo()), [Whisper, Vosk, Windows]);
        // Sin modelo en el PC y con el si del servidor: el servidor primero.
        let sin_modelos = OidosDelPc {
            whisper: false,
            vosk: false,
            ..todo()
        };
        assert_eq!(orden(auto, sin_modelos), [Servidor, Windows]);
        // Sin confirmar, el ultimo.
        let sin_si = OidosDelPc {
            servidor_confirmado: false,
            ..sin_modelos
        };
        assert_eq!(orden(auto, sin_si), [Windows, Servidor]);
        assert!(orden(auto, OidosDelPc::default()).is_empty());
        // Elegido a mano, primero (si se puede).
        assert_eq!(
            orden(EleccionDelOido::Solo(Windows), todo()),
            [Windows, Whisper, Vosk]
        );
        assert_eq!(orden(EleccionDelOido::Solo(Servidor), todo())[0], Servidor);
        assert_eq!(
            orden(
                EleccionDelOido::Solo(Vosk),
                OidosDelPc {
                    vosk: false,
                    ..todo()
                }
            ),
            [Whisper, Windows]
        );
        // El servidor a la vez, solo con su si y si no es ya el primero.
        assert!(con_servidor_a_la_vez(Some(Whisper), todo()));
        assert!(!con_servidor_a_la_vez(Some(Servidor), todo()));
        assert!(!con_servidor_a_la_vez(Some(Whisper), sin_si));
        for e in EleccionDelOido::OPCIONES {
            assert_eq!(EleccionDelOido::de(e.guardar()), e);
        }
    }

    #[test]
    fn que_texto_vale() {
        let usar = |t: &str, s: bool| Texto::Usar {
            texto: t.into(),
            del_servidor: s,
        };
        assert_eq!(
            decidir_texto("hola", &Nube::Llego("Hola.".into()), 0),
            usar("Hola.", true)
        );
        assert_eq!(
            decidir_texto("hola", &Nube::Pendiente, 1_000),
            Texto::Esperar
        );
        assert_eq!(
            decidir_texto("hola", &Nube::Pendiente, 1_500),
            usar("hola", false)
        );
        assert_eq!(decidir_texto("", &Nube::Pendiente, 3_000), Texto::Esperar);
        assert_eq!(decidir_texto("", &Nube::Pendiente, 4_000), Texto::Nada);
        assert_eq!(
            decidir_texto(
                "hola",
                &Nube::Llego("Subtítulos realizados por la comunidad de Amara.org".into()),
                0
            ),
            usar("hola", false)
        );
        assert_eq!(
            decidir_texto(
                "",
                &Nube::Fallo {
                    motivo: "x".into(),
                    definitivo: false
                },
                0
            ),
            Texto::Nada
        );
    }

    #[test]
    fn lo_que_contesta_el_servidor() {
        let e = leer_estado(r#"{"configurada":true,"modelo":"whisper-large-v3-turbo","cupo":{"quedan":12,"tope":200}}"#).unwrap();
        assert!(e.vale());
        assert_eq!(e.quedan, Some(12));
        assert!(
            !leer_estado(r#"{"configurada":false,"modelo":null}"#)
                .unwrap()
                .vale()
        );
        assert!(
            !leer_estado(r#"{"configurada":true,"cupo":{"quedan":0}}"#)
                .unwrap()
                .vale()
        );
        assert_eq!(leer_estado("no"), None);
        assert_eq!(
            leer_texto(r#"{"texto":" hola ","ms":300}"#).as_deref(),
            Some("hola")
        );
        assert!(fallo_definitivo(503, r#"{"error":"voz_no_configurada"}"#));
        assert!(fallo_definitivo(401, ""));
        assert!(!fallo_definitivo(
            503,
            r#"{"error":"el_reconocedor_esta_ocupado"}"#
        ));
    }

    /// **La voz en la nube por persona** (el servidor, Android `03173ea3`):
    /// sin permiso, `configurada: false` con `permitida: false` y su motivo;
    /// el POST, 403 `voz_no_permitida` o `voz_solo_pago`, o 429 sin cupo.
    #[test]
    fn la_voz_por_persona_sin_permiso_solo_de_pago_o_sin_cupo() {
        let no = leer_estado(r#"{"configurada":false,"permitida":false,"error":"voz_no_permitida","motivo":"«voz.nube» no está activada para esta cuenta","modelo":null,"modo":"plan","cupo":{"total":150,"usado":0,"quedan":150}}"#).unwrap();
        assert!(!no.vale());
        assert_eq!(no.sin_nube(), Some(SinNube::NoPermitida));
        let pago = leer_estado(r#"{"configurada":false,"permitida":false,"error":"voz_solo_pago","modo":"pago","cupo":{"quedan":150}}"#).unwrap();
        assert_eq!(pago.sin_nube(), Some(SinNube::SoloPago));
        assert_eq!(pago.modo.as_deref(), Some("pago"));
        // Con permiso, el modelo que le toca y su modo.
        let si = leer_estado(r#"{"configurada":true,"permitida":true,"modelo":"whisper-large-v3","modo":"ilimitado","cupo":{"total":20000,"usado":3,"quedan":19997,"ilimitado":true}}"#).unwrap();
        assert!(si.vale());
        assert_eq!(si.sin_nube(), None);
        assert_eq!(si.modelo.as_deref(), Some("whisper-large-v3"));
        // Sin cupo hoy.
        let agotado = leer_estado(
            r#"{"configurada":true,"permitida":true,"modo":"limitado","cupo":{"quedan":0}}"#,
        )
        .unwrap();
        assert!(!agotado.vale());
        assert_eq!(agotado.sin_nube(), Some(SinNube::CupoAgotado));
        // Sin la clave de Groq en el servidor no se le dice nada.
        let sin_clave = leer_estado(r#"{"configurada":false,"permitida":true,"modelo":null,"motivo":"falta GROQ_API_KEY en el servidor"}"#).unwrap();
        assert!(!sin_clave.vale());
        assert_eq!(sin_clave.sin_nube(), None);
        // Un servidor de antes (sin «permitida»): como siempre.
        let viejo = leer_estado(r#"{"configurada":true,"cupo":{"quedan":3}}"#).unwrap();
        assert!(viejo.permitida && viejo.vale());
        // El POST.
        assert!(fallo_definitivo(403, r#"{"error":"voz_no_permitida"}"#));
        assert!(fallo_definitivo(403, r#"{"error":"voz_solo_pago"}"#));
        assert_eq!(
            SinNube::de_respuesta(r#"{"error":"voz_solo_pago"}"#),
            Some(SinNube::SoloPago)
        );
        assert_eq!(
            SinNube::de_respuesta(r#"{"error":"cupo_de_voz_agotado"}"#),
            Some(SinNube::CupoAgotado)
        );
        assert_eq!(SinNube::de_respuesta(r#"{"error":"sin_sesion"}"#), None);
        assert_eq!(SinNube::de_respuesta("no"), None);
        for m in [
            SinNube::NoPermitida,
            SinNube::SoloPago,
            SinNube::CupoAgotado,
        ] {
            assert_eq!(SinNube::de_numero(m.numero()), Some(m));
            assert!(m.clave_del_aviso().starts_with("voz-nube-"));
        }
        assert_eq!(SinNube::de_numero(0), None);
    }

    #[test]
    fn el_wav_es_el_que_acepta_el_servidor() {
        let w = wav_16k(&[1, -1, 300]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(w.len(), 44 + 6);
        // fmt: PCM, 1 canal, 16 kHz, 32000 bytes por segundo.
        assert_eq!(u16::from_le_bytes([w[20], w[21]]), 1);
        assert_eq!(u32::from_le_bytes([w[28], w[29], w[30], w[31]]), 32_000);
        assert_eq!(u32::from_le_bytes([w[40], w[41], w[42], w[43]]), 6);
    }

    // ------------------------------------------------------------ la oreja

    struct Banco {
        t: i64,
        oreja: Oreja,
        oido: Vec<Oido>,
    }

    impl Banco {
        fn nuevo(detector: bool) -> Banco {
            let d = detector.then(|| {
                DetectorDeInterrupcion::nuevo(
                    Sensibilidad::NORMAL,
                    EcoDelPc::default(),
                    false,
                    true,
                )
            });
            Banco {
                t: 0,
                oreja: Oreja::nueva(None, d, None),
                oido: Vec::new(),
            }
        }

        fn suena(&mut self, ms: i64, amplitud: f64, ia: bool) {
            for _ in 0..ms / 100 {
                let pcm: Vec<i16> = (0..1_600)
                    .map(|i| {
                        let k = self.t + i;
                        let fondo = ((k * 7919) % 41 - 20) as f64;
                        let voz = amplitud
                            * (0.15 + 0.85 * (PI * k as f64 / 2_560.0).sin().abs())
                            * (2.0 * PI * 220.0 * k as f64 / 16_000.0).sin();
                        (fondo + voz) as i16
                    })
                    .collect();
                self.t += 1_600;
                let e = self.oreja.trozo(&pcm, self.t / 16, ia, true);
                self.oido.extend(e);
            }
        }

        fn frases(&self) -> Vec<&Oido> {
            self.oido
                .iter()
                .filter(|o| matches!(o, Oido::Frase { .. }))
                .collect()
        }
    }

    #[test]
    fn una_frase_con_su_pausa_y_su_audio_entero() {
        let mut b = Banco::nuevo(false);
        b.suena(1_500, 0.0, false);
        b.suena(1_000, 4_000.0, false);
        b.suena(300, 0.0, false);
        // A los 200 ms de silencio, la pausa (con el audio hasta ahi).
        let pausas: Vec<_> = b
            .oido
            .iter()
            .filter_map(|o| match o {
                Oido::Pausa { audio, .. } => Some(audio.len()),
                _ => None,
            })
            .collect();
        assert_eq!(pausas.len(), 1);
        assert!(pausas[0] >= 16 * 1_200, "{}", pausas[0]);
        // Sigue hablando: se avisa.
        b.suena(500, 4_000.0, false);
        assert!(b.oido.contains(&Oido::Sigue));
        b.suena(1_000, 0.0, false);
        let f = b.frases();
        assert_eq!(f.len(), 1);
        if let Oido::Frase {
            audio, ms_de_voz, ..
        } = f[0]
        {
            assert!(*ms_de_voz >= 1_300);
            // Desde un poco antes de la voz: lo primero es fondo, luego voz.
            assert!(audio.len() >= 16 * 2_000);
            assert!(micro::rms(&audio[..16 * 100]) < 100.0);
        }
    }

    #[test]
    fn smart_turn_cierra_antes_o_espera() {
        let mut b = Banco::nuevo(false);
        b.suena(1_500, 0.0, false);
        b.suena(1_000, 4_000.0, false);
        b.suena(300, 0.0, false);
        let id = b
            .oido
            .iter()
            .find_map(|o| match o {
                Oido::Pausa { id, .. } => Some(*id),
                _ => None,
            })
            .unwrap();
        // «No ha acabado»: 1 s mas de silencio no cierra (espera 2,5 s).
        b.oreja.turno(id, Some(0.1), false);
        b.suena(1_000, 0.0, false);
        assert!(b.frases().is_empty());
        b.suena(1_500, 0.0, false);
        assert_eq!(b.frases().len(), 1);
        // «Ha acabado»: se cierra a los 300 ms.
        let mut b = Banco::nuevo(false);
        b.suena(1_500, 0.0, false);
        b.suena(1_000, 4_000.0, false);
        b.suena(300, 0.0, false);
        b.oreja.turno(1, Some(0.9), false);
        b.suena(100, 0.0, false);
        assert_eq!(b.frases().len(), 1);
    }

    #[test]
    fn hablarle_encima_la_corta_y_la_frase_va_entera() {
        let mut b = Banco::nuevo(true);
        b.suena(1_500, 0.0, false);
        // Habla la IA (sin eco: con cascos) y el usuario le habla encima.
        b.suena(1_000, 0.0, true);
        b.suena(1_000, 4_000.0, true);
        let i = b.oido.iter().position(|o| matches!(o, Oido::Interrumpe(_)));
        assert!(i.is_some(), "no la corto: {:?}", b.oido);
        // La IA calla; el usuario sigue y calla.
        b.suena(500, 4_000.0, false);
        b.suena(1_000, 0.0, false);
        let f = b.frases();
        assert_eq!(f.len(), 1);
        if let Oido::Frase { audio, .. } = f[0] {
            // Desde que empezo a hablarle encima: 1,5 s de voz, no 0,5.
            assert!(audio.len() >= 16 * 1_400, "{}", audio.len() / 16);
        }
    }

    #[test]
    fn el_microfono_mudo_se_dice() {
        let mut o = Oreja::nueva(None, None, None);
        let e = o.trozo(&vec![0i16; 16 * 900], 900, false, true);
        assert!(e.contains(&Oido::Mudo));
    }
}
