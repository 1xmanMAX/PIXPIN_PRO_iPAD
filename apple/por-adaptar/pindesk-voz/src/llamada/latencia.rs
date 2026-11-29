//! **Lo que tarda un turno de voz, por etapas** (Android `1bd0915e`,
//! `agente/LatenciaDeVoz.kt`; el dueno: «que conteste nada mas acabar de
//! hablar, como el modo de voz de ChatGPT o Claude»). Desde que el usuario
//! calla hasta que suena la respuesta:
//!
//! | Hito                | Que es                                              |
//! |---------------------|-----------------------------------------------------|
//! | [`Hito::Callo`]     | dejo de sonar su voz                                |
//! | [`Hito::Turno`]     | se dio la frase por acabada (VAD, Smart Turn)       |
//! | [`Hito::Texto`]     | llego el texto bueno (el servidor o Qwen3-ASR)      |
//! | [`Hito::Pedido`]    | salio la peticion al modelo                         |
//! | [`Hito::Token`]     | llego lo primero del modelo                         |
//! | [`Hito::Trozo`]     | el primer trozo que se puede decir fue a la voz     |
//! | [`Hito::Audio`]     | la voz tiene el audio del primer trozo              |
//! | [`Hito::Suena`]     | empezo a sonar                                      |
//!
//! Cada hito se apunta una vez ([`LatenciaDeVoz::marcar`]); [`LatenciaDeVoz::linea`]
//! da la linea compacta del registro (`PinDeskLatencia`). Con la peticion
//! adelantada ([`LatenciaDeVoz::especulativo`]) el pedido puede salir antes
//! que el texto bueno; [`ConfirmacionDelTurno`] dice cuando se puede hablar.
//!
//! Puro: las pruebas son las de Android (`ContestaAlInstanteTest`).

/// Un hito del turno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hito {
    Callo,
    Turno,
    Texto,
    Pedido,
    Token,
    Trozo,
    Audio,
    Suena,
}

impl Hito {
    pub const TODOS: [Hito; 8] = [
        Hito::Callo,
        Hito::Turno,
        Hito::Texto,
        Hito::Pedido,
        Hito::Token,
        Hito::Trozo,
        Hito::Audio,
        Hito::Suena,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            Hito::Callo => "calló",
            Hito::Turno => "fin de turno",
            Hito::Texto => "texto",
            Hito::Pedido => "pedido",
            Hito::Token => "1.er token",
            Hito::Trozo => "1.er trozo",
            Hito::Audio => "audio",
            Hito::Suena => "suena",
        }
    }
}

/// La etiqueta del registro (como `adb logcat -s PinDeskLatencia`).
pub const ETIQUETA: &str = "PinDeskLatencia";

/// **La linea de tiempo de un turno** (ms en el reloj que se quiera).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LatenciaDeVoz {
    hitos: [Option<i64>; 8],
    /// La peticion salio antes del texto bueno (con lo que se iba oyendo).
    pub especulativo: bool,
    /// Las veces que se tiro lo adelantado y se volvio a pedir.
    pub reempezado: u32,
    /// Cuando sono un «un momento» mientras trabajaba.
    pub relleno: Option<i64>,
    /// Quien contesto («DeepSeek», «Claude»…).
    pub modelo: Option<String>,
    /// **Lo que se espero a la correccion** (ms, Android 0.248,
    /// [`super::como_el_dictado`]): lo que el metodo del dictado anadio al
    /// turno. `None`: no espero.
    pub correccion: Option<i64>,
    /// Sono (o se pidio) sin esperar mas a la correccion: paso el plazo.
    pub por_plazo: bool,
}

impl LatenciaDeVoz {
    pub fn nueva() -> LatenciaDeVoz {
        LatenciaDeVoz::default()
    }

    /// Apunta `hito` en `ms` (solo la primera vez); da si lo apunto.
    pub fn marcar(&mut self, hito: Hito, ms: i64) -> bool {
        let h = &mut self.hitos[hito as usize];
        if h.is_some() {
            return false;
        }
        *h = Some(ms);
        true
    }

    pub fn en(&self, hito: Hito) -> Option<i64> {
        self.hitos[hito as usize]
    }

    /// Desde donde se cuenta: cuando callo (o, sin saberlo, el fin de turno,
    /// el texto o el pedido).
    pub fn origen(&self) -> Option<i64> {
        [Hito::Callo, Hito::Turno, Hito::Texto, Hito::Pedido]
            .into_iter()
            .find_map(|h| self.en(h))
    }

    /// **Lo que tardo en sonar** desde que callo (o hasta lo ultimo que se
    /// sepa de la voz).
    pub fn total(&self) -> Option<i64> {
        let o = self.origen()?;
        let fin = [Hito::Suena, Hito::Audio, Hito::Trozo]
            .into_iter()
            .find_map(|h| self.en(h))?;
        Some(fin - o)
    }

    /// Cada hito apuntado, en ms desde el origen, por orden de hora.
    pub fn desde_el_origen(&self) -> Vec<(Hito, i64)> {
        let Some(o) = self.origen() else {
            return Vec::new();
        };
        let mut v: Vec<(Hito, i64)> = Hito::TODOS
            .into_iter()
            .filter_map(|h| self.en(h).map(|ms| (h, ms)))
            .collect();
        v.sort_by_key(|(h, ms)| (*ms, *h));
        v.into_iter().map(|(h, ms)| (h, ms - o)).collect()
    }

    /// **Las etapas** (lo que tardo cada una, ms), las que se sepan.
    pub fn etapas(&self) -> Vec<(&'static str, i64)> {
        let mut v = Vec::new();
        let mut d = |a: Option<Hito>, b: Hito, nombre: &'static str| {
            if let (Some(x), Some(y)) = (a.and_then(|a| self.en(a)), self.en(b)) {
                v.push((nombre, y - x));
            }
        };
        d(Some(Hito::Callo), Hito::Turno, "fin de turno");
        d(Some(Hito::Turno), Hito::Texto, "texto");
        let pedido = self.en(Hito::Pedido);
        let antes_del_pedido = [Hito::Texto, Hito::Turno, Hito::Callo]
            .into_iter()
            .filter(|h| matches!((self.en(*h), pedido), (Some(x), Some(p)) if x <= p))
            .max_by_key(|h| self.en(*h));
        d(antes_del_pedido, Hito::Pedido, "pedido");
        d(Some(Hito::Pedido), Hito::Token, "modelo");
        d(Some(Hito::Token), Hito::Trozo, "1.er trozo");
        d(Some(Hito::Trozo), Hito::Audio, "audio");
        d(Some(Hito::Audio), Hito::Suena, "suena");
        if let Some(c) = self.correccion {
            v.push(("corrección", c));
        }
        v
    }

    /// Una etapa por su nombre.
    pub fn etapa(&self, nombre: &str) -> Option<i64> {
        self.etapas()
            .into_iter()
            .find(|(n, _)| *n == nombre)
            .map(|x| x.1)
    }

    /// **La linea compacta**: «total 980 ms · fin de turno +450 · pedido
    /// +470 · … · DeepSeek · adelantado».
    pub fn linea(&self) -> String {
        let mut partes = vec![format!(
            "total {}",
            self.total()
                .map_or_else(|| "?".to_string(), |t| format!("{t} ms"))
        )];
        for (h, ms) in self.desde_el_origen() {
            if h != Hito::Callo {
                partes.push(format!("{} +{ms}", h.rotulo()));
            }
        }
        if let (Some(r), Some(o)) = (self.relleno, self.origen()) {
            partes.push(format!("«un momento» +{}", r - o));
        }
        if let Some(m) = &self.modelo {
            partes.push(m.clone());
        }
        if self.especulativo {
            partes.push(if self.reempezado > 0 {
                format!("adelantado (repetido {})", self.reempezado)
            } else {
                "adelantado".to_string()
            });
        }
        if let Some(c) = self.correccion {
            partes.push(if self.por_plazo {
                format!("esperó a la corrección {c} ms (plazo: con el texto rápido)")
            } else {
                format!("esperó a la corrección {c} ms")
            });
        }
        partes.join(" · ")
    }
}

/// **Lo empezado no suena ni actua hasta confirmarse** (Android
/// `ConfirmacionDelTurno`): la peticion sale en cuanto se cree que acabo
/// (con lo oido antes del texto bueno), pero no se habla ni se hace nada
/// hasta que el texto con que se pidio es el bueno y lleva callado
/// [`ConfirmacionDelTurno::SILENCIO_ANTES_DE_HABLAR_MS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmacionDelTurno {
    callo: Option<i64>,
    texto: bool,
    cancelada: bool,
    silencio_minimo_ms: i64,
    /// **El plazo para decir sin la correccion** (Android 0.248,
    /// [`super::como_el_dictado::PLAZO_PARA_DECIR_MS`]): con lo contestado
    /// ya listo y el silencio cumplido, lo mas que se espera al texto bueno
    /// antes de dejarlo sonar. `None`: sin plazo. Las acciones nunca lo usan.
    plazo_para_decir_ms: Option<i64>,
    por_plazo: bool,
    esperado_por_el_texto: i64,
}

impl ConfirmacionDelTurno {
    /// Lo que tiene que llevar callado antes de que suene o haga algo.
    pub const SILENCIO_ANTES_DE_HABLAR_MS: i64 = 950;
    /// Lo mas que se espera el texto bueno.
    pub const ESPERA_MAXIMA_MS: i64 = 6_000;
    pub const PASO_MS: i64 = 20;

    pub fn nueva(callo: Option<i64>, texto_confirmado: bool) -> ConfirmacionDelTurno {
        ConfirmacionDelTurno {
            callo,
            texto: texto_confirmado,
            cancelada: false,
            silencio_minimo_ms: Self::SILENCIO_ANTES_DE_HABLAR_MS,
            plazo_para_decir_ms: None,
            por_plazo: false,
            esperado_por_el_texto: 0,
        }
    }

    /// Con el plazo para decir lo contestado sin la correccion.
    pub fn con_plazo_para_decir(mut self, ms: i64) -> ConfirmacionDelTurno {
        self.plazo_para_decir_ms = Some(ms);
        self
    }

    /// Si el texto bueno ya llego.
    pub fn confirmado(&self) -> bool {
        self.texto
    }

    /// **Se dejo sonar sin la correccion** (paso el plazo): si la correccion
    /// cambia el sentido, vuelta atras.
    pub fn por_plazo(&self) -> bool {
        self.por_plazo
    }

    /// Lo que lo contestado ya listo lleva esperando al texto bueno (ms).
    pub fn esperado_por_el_texto(&self) -> i64 {
        self.esperado_por_el_texto
    }

    pub fn confirmar_texto(&mut self) {
        self.texto = true;
    }

    pub fn cancelar(&mut self) {
        self.cancelada = true;
    }

    pub fn cancelada(&self) -> bool {
        self.cancelada
    }

    /// Lo que falta de silencio en `ahora` (ms; 0: ya).
    pub fn falta(&self, ahora: i64) -> i64 {
        self.callo
            .map_or(0, |c| (c + self.silencio_minimo_ms - ahora).max(0))
    }

    /// Si ya se puede hablar y actuar.
    pub fn abierta(&self, ahora: i64) -> bool {
        !self.cancelada && self.texto && self.falta(ahora) == 0
    }

    /// **Espera a que se confirme** (o se cancele, o `parar`), como mucho
    /// `max_ms`, con el reloj y el dormir que se le den. Da si se puede seguir.
    pub fn esperar(
        &mut self,
        reloj: &mut dyn FnMut() -> i64,
        dormir: &mut dyn FnMut(i64),
        parar: &dyn Fn() -> bool,
        max_ms: i64,
    ) -> bool {
        self.esperar_con(reloj, dormir, parar, max_ms, false)
    }

    /// Lo mismo; con `para_decir` (lo contestado, no una accion) vale el
    /// plazo de la correccion ([`ConfirmacionDelTurno::con_plazo_para_decir`]).
    pub fn esperar_con(
        &mut self,
        reloj: &mut dyn FnMut() -> i64,
        dormir: &mut dyn FnMut(i64),
        parar: &dyn Fn() -> bool,
        max_ms: i64,
        para_decir: bool,
    ) -> bool {
        let hasta = reloj() + max_ms;
        let mut dormido = 0;
        loop {
            if self.cancelada || parar() {
                return false;
            }
            let ahora = reloj();
            if self.abierta(ahora) {
                return true;
            }
            let solo_el_texto = !self.texto && self.falta(ahora) == 0;
            if para_decir
                && solo_el_texto
                && (self.por_plazo
                    || self
                        .plazo_para_decir_ms
                        .is_some_and(|p| self.esperado_por_el_texto >= p))
            {
                self.por_plazo = true;
                return true;
            }
            if ahora >= hasta || dormido >= max_ms {
                self.cancelar();
                return false;
            }
            let f = self.falta(ahora);
            let paso = if f > 0 && self.texto {
                f.min(Self::PASO_MS)
            } else {
                Self::PASO_MS
            };
            dormir(paso);
            dormido += paso;
            if solo_el_texto {
                self.esperado_por_el_texto += paso;
            }
        }
    }

    /// **Si lo pedido por adelantado vale** con el texto bueno: las mismas
    /// palabras (sin mayusculas, tildes ni signos).
    pub fn mismo_pedido(adelantado: &str, bueno: &str) -> bool {
        let a = super::comparable(adelantado);
        !a.is_empty() && a == super::comparable(bueno)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn la_linea_de_tiempo_cuenta_cada_etapa_desde_que_callo() {
        let mut l = LatenciaDeVoz::nueva();
        assert_eq!(l.total(), None);
        l.marcar(Hito::Callo, 1_000);
        l.marcar(Hito::Turno, 1_450);
        l.marcar(Hito::Pedido, 1_470);
        l.marcar(Hito::Texto, 1_900);
        l.marcar(Hito::Token, 1_850);
        l.marcar(Hito::Trozo, 1_960);
        l.marcar(Hito::Audio, 2_250);
        l.marcar(Hito::Suena, 2_290);
        // Solo la primera vez.
        assert!(!l.marcar(Hito::Token, 5_000));
        assert_eq!(l.total(), Some(1_290));
        assert_eq!(l.etapa("fin de turno"), Some(450));
        assert_eq!(l.etapa("texto"), Some(450));
        // Adelantada: la peticion salio tras el fin de turno, antes del texto.
        assert_eq!(l.etapa("pedido"), Some(20));
        assert_eq!(l.etapa("modelo"), Some(380));
        assert_eq!(l.etapa("1.er trozo"), Some(110));
        assert_eq!(l.etapa("audio"), Some(290));
        assert_eq!(l.etapa("suena"), Some(40));
        // Por orden de hora: el token llego antes que el texto bueno.
        assert_eq!(
            l.desde_el_origen().iter().map(|x| x.0).collect::<Vec<_>>(),
            [
                Hito::Callo,
                Hito::Turno,
                Hito::Pedido,
                Hito::Token,
                Hito::Texto,
                Hito::Trozo,
                Hito::Audio,
                Hito::Suena
            ]
        );
        l.especulativo = true;
        l.modelo = Some("DeepSeek".into());
        let linea = l.linea();
        assert!(
            linea.starts_with(
                "total 1290 ms · fin de turno +450 · pedido +470 · 1.er token +850 · texto +900"
            ),
            "{linea}"
        );
        assert!(
            linea.ends_with("suena +1290 · DeepSeek · adelantado"),
            "{linea}"
        );
    }

    #[test]
    fn sin_saber_cuando_callo_se_cuenta_desde_el_texto() {
        let mut l = LatenciaDeVoz::nueva();
        l.marcar(Hito::Texto, 100);
        l.marcar(Hito::Pedido, 130);
        l.marcar(Hito::Trozo, 700);
        assert_eq!(l.total(), Some(600));
        assert_eq!(l.etapa("pedido"), Some(30));
    }

    #[test]
    fn lo_adelantado_no_se_abre_hasta_el_texto_bueno_y_el_silencio() {
        let mut c = ConfirmacionDelTurno::nueva(Some(1_000), false);
        assert!(!c.abierta(1_000));
        assert_eq!(
            c.falta(1_000),
            ConfirmacionDelTurno::SILENCIO_ANTES_DE_HABLAR_MS
        );
        assert!(!c.abierta(3_000), "sin el texto bueno, no");
        c.confirmar_texto();
        assert!(c.abierta(3_000));
        // Esperar: el reloj avanza con lo que duerme.
        let ahora = Cell::new(5_450i64);
        let mut d = ConfirmacionDelTurno::nueva(Some(5_000), true);
        let mut dormido = 0;
        assert!(d.esperar(
            &mut || ahora.get(),
            &mut |ms| {
                ahora.set(ahora.get() + ms);
                dormido += ms;
            },
            &|| false,
            ConfirmacionDelTurno::ESPERA_MAXIMA_MS
        ));
        assert_eq!(dormido, 500);
        // Cancelada (siguio hablando), no.
        let mut x = ConfirmacionDelTurno::nueva(Some(ahora.get()), true);
        x.cancelar();
        assert!(!x.esperar(&mut || ahora.get(), &mut |_| {}, &|| false, 1_000));
        // Sin texto bueno nunca: se rinde y se cancela (con un reloj quieto).
        let mut y = ConfirmacionDelTurno::nueva(None, false);
        assert!(!y.esperar(&mut || 0, &mut |_| {}, &|| false, 200));
        assert!(y.cancelada());
        // Sin saber cuando callo, no se espera.
        assert!(ConfirmacionDelTurno::nueva(None, true).abierta(0));
    }

    #[test]
    fn el_plazo_solo_vale_para_decir_no_para_actuar() {
        // `AgenteComoElDictadoTest.kt`.
        use super::super::como_el_dictado::PLAZO_PARA_DECIR_MS;
        let ahora = Cell::new(0i64);
        let nueva = || {
            ConfirmacionDelTurno::nueva(Some(0), false).con_plazo_para_decir(PLAZO_PARA_DECIR_MS)
        };
        // Actuar: sin la correccion no se hace nada (se rinde y se cancela).
        let mut d = nueva();
        assert!(!d.esperar(
            &mut || ahora.get(),
            &mut |ms| ahora.set(ahora.get() + ms),
            &|| false,
            3_000
        ));
        // Decir: el silencio (950 ms, que no cuenta) y el plazo; luego suena,
        // con el texto aun sin confirmar.
        ahora.set(0);
        let mut c = nueva();
        assert!(c.esperar_con(
            &mut || ahora.get(),
            &mut |ms| ahora.set(ahora.get() + ms),
            &|| false,
            ConfirmacionDelTurno::ESPERA_MAXIMA_MS,
            true
        ));
        assert!(c.por_plazo());
        assert!(!c.confirmado());
        assert_eq!(c.esperado_por_el_texto(), PLAZO_PARA_DECIR_MS);
        let minimo = ConfirmacionDelTurno::SILENCIO_ANTES_DE_HABLAR_MS + PLAZO_PARA_DECIR_MS;
        assert!(
            (minimo..=minimo + 40).contains(&ahora.get()),
            "{}",
            ahora.get()
        );
        // Y actuar sigue esperando la correccion.
        assert!(!c.abierta(ahora.get()));
        c.confirmar_texto();
        assert!(c.esperar(
            &mut || ahora.get(),
            &mut |ms| ahora.set(ahora.get() + ms),
            &|| false,
            1_000
        ));
        // Sin plazo (lo de siempre), decir tambien espera al texto bueno.
        let mut sin = ConfirmacionDelTurno::nueva(Some(0), false);
        assert!(!sin.esperar_con(&mut || 0, &mut |_| {}, &|| false, 2_000, true));
    }

    #[test]
    fn la_correccion_va_a_la_linea_y_a_sus_etapas() {
        let mut l = LatenciaDeVoz::nueva();
        l.marcar(Hito::Callo, 0);
        l.marcar(Hito::Turno, 450);
        l.marcar(Hito::Texto, 600);
        l.marcar(Hito::Pedido, 620);
        l.marcar(Hito::Trozo, 1_500);
        assert_eq!(l.etapa("corrección"), None);
        l.correccion = Some(700);
        l.por_plazo = true;
        assert_eq!(l.etapa("corrección"), Some(700));
        assert!(
            l.linea()
                .ends_with("esperó a la corrección 700 ms (plazo: con el texto rápido)"),
            "{}",
            l.linea()
        );
    }

    #[test]
    fn el_mismo_pedido_sin_mayusculas_tildes_ni_signos() {
        assert!(ConfirmacionDelTurno::mismo_pedido(
            "abre las tareas",
            "Abre las tareas."
        ));
        assert!(ConfirmacionDelTurno::mismo_pedido(
            "que hora es",
            "¿Qué hora es?"
        ));
        assert!(!ConfirmacionDelTurno::mismo_pedido(
            "abre las notas",
            "Abre las tareas."
        ));
        assert!(!ConfirmacionDelTurno::mismo_pedido(
            "llama a juan",
            "Llama a Joan."
        ));
        assert!(!ConfirmacionDelTurno::mismo_pedido("", ""));
    }
}
