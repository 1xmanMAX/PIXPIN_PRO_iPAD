//! **Deslizar con dos dedos en el panel tactil, como Telegram** (21-nov-2026,
//! el dueño: que los gestos de dos dedos de Telegram Desktop esten en
//! PinDesk «como Telegram», porque le encantan).
//!
//! Dos gestos, la misma cuenta:
//!
//! - **Deslizar para responder**: dos dedos sobre un mensaje, hacia la
//!   izquierda. La burbuja se corre con los dedos y a su derecha asoma la
//!   flecha de responder; soltando pasado el umbral, ese mensaje es al que
//!   se contesta. Soltando antes, vuelve a su sitio.
//! - **Deslizar para volver** (o para ir adelante): de lado donde no hay un
//!   mensaje que responder (o hacia el otro lado). Desde el borde de la
//!   ventana entra un circulo con un chevron; soltando pasado el umbral se
//!   vuelve atras (o se va adelante): cerrar lo abierto encima, cambiar de
//!   pestana, salir del chat a la lista.
//!
//! El comportamiento es el de Telegram Desktop, rehecho aqui con nuestras
//! cuentas (su codigo es GPL y no se copia):
//!
//! - **La rueda es el gesto.** Un panel tactil de precision manda los dos
//!   dedos de lado como `WM_MOUSEHWHEEL` y de arriba abajo como
//!   `WM_MOUSEWHEEL`, en trocitos que no son multiplos de 120. Una rueda con
//!   muescas (o la inclinacion de lado de un raton) manda multiplos de 120:
//!   esa **nunca empieza un gesto**, para no responder sin querer.
//! - **Sin fases**: Windows no dice cuando se levantan los dedos. El gesto se
//!   da por acabado a los [`QUIETO_MS`] sin rueda (o al pulsar un boton).
//! - **El eje se decide al empezar** con lo acumulado: si de lado gana por
//!   mas de un pixel, es horizontal y la rueda de arriba abajo se traga
//!   hasta que acabe; si gana la vertical, el gesto desplaza como siempre.
//! - **El sentido es el del primer trocito de lado**, y lo que se mide es lo
//!   recorrido en ese sentido ([`Pintado::ratio`], 1 = el umbral).
//! - **Umbral**: [`UMBRAL`] pixeles logicos por el ritmo de cada gesto
//!   ([`Tipo::ritmo`]): responder pide el umbral entero; volver, un 35 %.
//! - **Pasado el umbral**, la burbuja sigue pero frenada (un logaritmo,
//!   [`traslacion`]), y el icono da un salto ([`REBOTE_MS`]) con una onda que
//!   se abre y se apaga. Se deja de contar como alcanzado por debajo de
//!   [`HISTERESIS`]: un temblor en el umbral no lo enciende y apaga.
//! - **Al soltar**, el ratio se recorta a [`SUELTA_MAXIMA`]; si llega a 1, se
//!   hace lo suyo, y todo vuelve a su sitio en un tiempo proporcional a lo
//!   recorrido ([`VUELTA_MS`]).
//! - **Sin animaciones** (Windows con los efectos quitados): ni salto ni
//!   onda, y la vuelta es inmediata.
//!
//! Solo cuentas: la ventana da la rueda, el reloj y si el desplazamiento es
//! «natural», y pinta lo que diga [`Deslizar::pintado`].

/// Pixeles logicos por unidad de rueda: los 120 de una muesca son 24 px.
/// Es la conversion de Telegram, asi el panel pide el mismo recorrido.
pub const RUEDA_A_PIXELES: f32 = 0.2;

/// El umbral de responder, en pixeles logicos (al 100 %).
pub const UMBRAL: f32 = 50.0;

/// Lo que se responde: el umbral entero.
pub const RITMO_RESPONDER: f32 = 1.0;

/// Volver o ir adelante: con un 35 % del umbral basta (17,5 px).
pub const RITMO_NAVEGAR: f32 = 0.35;

/// Sin rueda durante esto, el gesto se acabo (los dedos se levantaron y la
/// inercia, si la hubo, ya paro).
pub const QUIETO_MS: u64 = 120;

/// El salto del icono al pasar el umbral.
pub const REBOTE_MS: u64 = 500;

/// La vuelta a su sitio desde el umbral (proporcional: desde la mitad,
/// la mitad).
pub const VUELTA_MS: u64 = 200;

/// Lo mas que cuenta el ratio al soltar.
pub const SUELTA_MAXIMA: f32 = 1.5;

/// Por debajo de este ratio, lo alcanzado se olvida.
pub const HISTERESIS: f32 = 0.95;

/// Lo que crece la onda del icono, en pixeles logicos.
pub const ONDA_PX: f32 = 10.0;

/// Lo que crece el icono en lo alto del salto.
pub const SALTO: f32 = 0.25;

/// Cada cuanto se repinta mientras algo se mueve solo (~60 por segundo).
pub const FOTOGRAMA_MS: u32 = 15;

/// Lo que gana un eje al otro para decidirse, en pixeles logicos.
const DECIDE_PX: f32 = 1.0;

/// Hacia donde van los dedos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sentido {
    Izquierda,
    Derecha,
}

impl Sentido {
    fn signo(self) -> f32 {
        match self {
            Sentido::Izquierda => -1.0,
            Sentido::Derecha => 1.0,
        }
    }
}

/// Lo que hace el gesto al soltarlo pasado el umbral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    /// Contestar al mensaje de debajo (la burbuja se corre).
    Responder,
    /// Volver: el circulo entra por el borde izquierdo.
    Atras,
    /// Ir adelante: el circulo entra por el borde derecho.
    Adelante,
}

impl Tipo {
    /// Lo que se multiplica el umbral.
    pub fn ritmo(self) -> f32 {
        match self {
            Tipo::Responder => RITMO_RESPONDER,
            Tipo::Atras | Tipo::Adelante => RITMO_NAVEGAR,
        }
    }
}

/// Que hacer con el giro de rueda que se acaba de dar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rueda {
    /// Lo de siempre: que lo desplace quien lo desplazaba.
    Pasar,
    /// Es del gesto: no se desplaza nada.
    Tragar,
    /// El gesto acaba de quedar horizontal: quien llama mira que hay debajo
    /// y llama a [`Deslizar::elegir`]. Este giro ya es del gesto (se traga).
    Decidir(Sentido),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Eje {
    Pendiente,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EnCurso {
    /// Lo recorrido por los dedos, en pixeles logicos (positivo: derecha).
    dx: f32,
    dy: f32,
    eje: Eje,
    sentido: Option<Sentido>,
    ultimo_ms: u64,
    /// `None` con el eje horizontal: no habia nada que hacer, el gesto se
    /// deja correr sin tragarse nada.
    tipo: Option<Tipo>,
    alcanzado: bool,
    rebote_desde: Option<u64>,
}

impl EnCurso {
    fn ratio(&self) -> f32 {
        match (self.tipo, self.sentido) {
            (Some(t), Some(s)) => (self.dx * s.signo() / (UMBRAL * t.ritmo())).max(0.0),
            _ => 0.0,
        }
    }

    fn mirar_umbral(&mut self, ms: u64) {
        let r = self.ratio();
        if !self.alcanzado && r >= 1.0 {
            self.alcanzado = true;
            self.rebote_desde = Some(ms);
        } else if self.alcanzado && r < HISTERESIS {
            self.alcanzado = false;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vuelta {
    tipo: Tipo,
    desde_ratio: f32,
    desde_ms: u64,
    dura_ms: u64,
}

/// La onda que se abre alrededor del icono al pasar el umbral.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Onda {
    /// Lo que se sale del icono, en pixeles logicos (de 0 a [`ONDA_PX`]).
    pub crece: f32,
    /// De 1 a 0.
    pub opacidad: f32,
}

/// Lo que hay que pintar en este fotograma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pintado {
    pub tipo: Tipo,
    /// Lo recorrido respecto al umbral (1 = el umbral), sin recortar.
    pub ratio: f32,
    /// Lo que se corre la burbuja al responder, en pixeles logicos y hacia
    /// donde van los dedos (0 para volver y adelante).
    pub traslacion: f32,
    /// El tamano del icono (1 = el suyo; hasta `1 + SALTO` en el salto).
    pub escala_icono: f32,
    pub onda: Option<Onda>,
    /// Pasado el umbral: soltar ya lo hace.
    pub alcanzado: bool,
}

impl Pintado {
    /// Lo opaco del icono o del circulo: entra con el gesto.
    pub fn opacidad(&self) -> f32 {
        self.ratio.clamp(0.0, 1.0)
    }
}

/// **El gesto de dos dedos**, de la primera rueda a que todo vuelve a su
/// sitio.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Deslizar {
    en_curso: Option<EnCurso>,
    vuelta: Option<Vuelta>,
    /// Lo que se solto pasado el umbral y aun no se ha recogido.
    pendiente: Option<Tipo>,
    /// Windows con las animaciones quitadas: sin salto, sin onda y sin vuelta.
    quieto: bool,
}

/// Si un giro viene de un panel tactil (trocitos) y no de una muesca.
pub fn es_de_panel(delta: i32) -> bool {
    delta != 0 && delta % 120 != 0
}

/// **Lo que se corre la burbuja** para un ratio, en pixeles logicos: hasta
/// el umbral, lo mismo que los dedos; pasado, cada vez menos
/// (`16·ln(1 + exceso/10)`). Con 1,5 son 70; con 2, unos 79.
pub fn traslacion(ratio: f32) -> f32 {
    let r = ratio.max(0.0);
    let hasta = r.min(1.0) * UMBRAL;
    let exceso = (r - 1.0).max(0.0) * UMBRAL;
    hasta + 16.0 * (1.0 + exceso / 10.0).ln()
}

/// **El salto del icono**, de 0 a 1 de [`REBOTE_MS`]: crece a `1 + SALTO`
/// en el primer cuarto y vuelve a 1 en el resto, sin esquinas.
pub fn rebote(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    let suave = |t: f32| t * t * (3.0 - 2.0 * t);
    let subida = if p <= 0.25 {
        suave(p / 0.25)
    } else {
        1.0 - suave((p - 0.25) / 0.75)
    };
    1.0 + SALTO * subida
}

/// La frenada de la vuelta (cubica): sale deprisa y llega despacio.
fn frenada(p: f32) -> f32 {
    let q = 1.0 - p.clamp(0.0, 1.0);
    1.0 - q * q * q
}

/// **Donde va el circulo de volver**, de `lado` de diametro: su borde
/// izquierdo respecto al de la ventana (negativo: medio fuera). Entra de
/// `-0,8·lado` a `-0,5·lado` con el ratio. Para ir adelante es lo mismo
/// desde el borde derecho, de espejo.
pub fn disco(ratio: f32, lado: f32) -> f32 {
    lado * (-0.8 + 0.3 * ratio.clamp(0.0, 1.0))
}

impl Deslizar {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Con las animaciones de Windows quitadas (`entorno::animaciones_quitadas`).
    pub fn sin_animaciones(&mut self, quitadas: bool) {
        self.quieto = quitadas;
        if quitadas {
            self.vuelta = None;
        }
    }

    /// **Un giro de rueda** (`delta` como lo da Windows: positivo arriba o a
    /// la derecha) en el instante `ms`. `natural` es el desplazamiento
    /// «natural» del panel (el contenido sigue a los dedos, lo de Windows
    /// por omision): asi se sabe hacia donde van los dedos y la burbuja los
    /// sigue.
    pub fn rueda(&mut self, delta: i32, horizontal: bool, ms: u64, natural: bool) -> Rueda {
        if delta == 0 {
            return Rueda::Pasar;
        }
        // Un gesto que el bucle no llego a cerrar a tiempo se cierra aqui:
        // este giro es de otro.
        if self
            .en_curso
            .is_some_and(|g| ms.saturating_sub(g.ultimo_ms) >= QUIETO_MS)
        {
            self.acabar(ms);
        }
        if self.en_curso.is_none() {
            if !es_de_panel(delta) {
                return Rueda::Pasar;
            }
            self.en_curso = Some(EnCurso {
                dx: 0.0,
                dy: 0.0,
                eje: Eje::Pendiente,
                sentido: None,
                ultimo_ms: ms,
                tipo: None,
                alcanzado: false,
                rebote_desde: None,
            });
        }
        let Some(g) = self.en_curso.as_mut() else {
            return Rueda::Pasar;
        };
        g.ultimo_ms = ms;
        let px = delta as f32 * RUEDA_A_PIXELES;
        if horizontal {
            // Natural: la vista va a la derecha (delta > 0) cuando los dedos
            // van a la izquierda, que el contenido les sigue.
            let dedos = if natural { -px } else { px };
            g.dx += dedos;
            if g.sentido.is_none() {
                g.sentido = Some(if dedos > 0.0 {
                    Sentido::Derecha
                } else {
                    Sentido::Izquierda
                });
            }
        } else {
            g.dy += px;
        }
        match g.eje {
            Eje::Pendiente => {
                let gana = g.dx.abs() - g.dy.abs();
                if gana > DECIDE_PX {
                    g.eje = Eje::Horizontal;
                    let s = g.sentido.unwrap_or(if g.dx > 0.0 {
                        Sentido::Derecha
                    } else {
                        Sentido::Izquierda
                    });
                    Rueda::Decidir(s)
                } else {
                    if gana < -DECIDE_PX {
                        g.eje = Eje::Vertical;
                    }
                    Rueda::Pasar
                }
            }
            Eje::Vertical => Rueda::Pasar,
            Eje::Horizontal if g.tipo.is_none() => Rueda::Pasar,
            Eje::Horizontal => {
                g.mirar_umbral(ms);
                Rueda::Tragar
            }
        }
    }

    /// Lo que hara el gesto, elegido por quien llama tras [`Rueda::Decidir`]
    /// mirando que hay bajo el raton. `None`: no hay nada que hacer de ese
    /// lado, y el gesto se deja correr sin tragarse nada.
    pub fn elegir(&mut self, tipo: Option<Tipo>, ms: u64) {
        if let Some(g) = self.en_curso.as_mut()
            && g.eje == Eje::Horizontal
        {
            g.tipo = tipo;
            g.mirar_umbral(ms);
        }
    }

    /// Si el gesto en marcha es de lado y tiene que hacer algo: la rueda de
    /// arriba abajo no se mueve.
    pub fn tragando(&self) -> bool {
        self.en_curso
            .is_some_and(|g| g.eje == Eje::Horizontal && g.tipo.is_some())
    }

    /// **Soltar ya** (se pulso un boton del raton): como levantar los dedos.
    pub fn cortar(&mut self, ms: u64) {
        if self.en_curso.is_some() {
            self.acabar(ms);
        }
    }

    /// Se olvida todo sin hacer nada (se cerro lo que habia debajo).
    pub fn olvidar(&mut self) {
        *self = Self {
            quieto: self.quieto,
            ..Self::default()
        };
    }

    fn acabar(&mut self, ms: u64) {
        let Some(g) = self.en_curso.take() else {
            return;
        };
        let Some(tipo) = g.tipo else {
            return;
        };
        let r = g.ratio().clamp(0.0, SUELTA_MAXIMA);
        if r >= 1.0 {
            self.pendiente = Some(tipo);
        }
        self.vuelta = (!self.quieto && r > 0.0).then(|| Vuelta {
            tipo,
            desde_ratio: r,
            desde_ms: ms,
            dura_ms: ((r.min(1.0) * VUELTA_MS as f32).round() as u64).max(1),
        });
    }

    /// **Lo que toca por el reloj**, en cada vuelta del bucle: si los dedos
    /// llevan [`QUIETO_MS`] sin moverse se suelta, y si se solto pasado el
    /// umbral devuelve lo que hay que hacer (una sola vez).
    pub fn al_pasar_el_tiempo(&mut self, ms: u64) -> Option<Tipo> {
        if self
            .en_curso
            .is_some_and(|g| ms.saturating_sub(g.ultimo_ms) >= QUIETO_MS)
        {
            self.acabar(ms);
        }
        if self
            .vuelta
            .is_some_and(|v| ms.saturating_sub(v.desde_ms) >= v.dura_ms)
        {
            self.vuelta = None;
        }
        self.pendiente.take()
    }

    /// Cuanto puede dormir el bucle: hasta darlo por soltado, o un
    /// fotograma si algo se anima solo. `None`: nada en marcha.
    pub fn ms_hasta(&self, ms: u64) -> Option<u32> {
        if self.pendiente.is_some() {
            return Some(0);
        }
        let mut hasta: Option<u32> = None;
        let mut con = |m: u32| hasta = Some(hasta.map_or(m, |h| h.min(m)));
        // Un gesto que no hace nada (desplazar de arriba abajo) no despierta
        // a nadie: la rueda siguiente ya lo cierra si hace falta.
        if let Some(g) = self.en_curso.filter(|g| g.tipo.is_some()) {
            con((QUIETO_MS.saturating_sub(ms.saturating_sub(g.ultimo_ms)) as u32).max(1));
            if !self.quieto
                && g.rebote_desde
                    .is_some_and(|t| ms.saturating_sub(t) < REBOTE_MS)
            {
                con(FOTOGRAMA_MS);
            }
        }
        if self.vuelta.is_some() {
            con(FOTOGRAMA_MS);
        }
        hasta
    }

    /// **Lo que se ve ahora**: la burbuja corrida y su flecha, o el circulo
    /// del borde. `None`: nada.
    pub fn pintado(&self, ms: u64) -> Option<Pintado> {
        if let Some(g) = self.en_curso
            && let Some(tipo) = g.tipo
        {
            let ratio = g.ratio();
            let mut escala_icono = 1.0;
            let mut onda = None;
            if !self.quieto
                && let Some(t) = g.rebote_desde
            {
                let pasado = ms.saturating_sub(t);
                if pasado < REBOTE_MS {
                    let p = pasado as f32 / REBOTE_MS as f32;
                    escala_icono = rebote(p);
                    onda = Some(Onda {
                        crece: ONDA_PX * frenada(p),
                        opacidad: 1.0 - p,
                    });
                }
            }
            return Some(Pintado {
                tipo,
                ratio,
                traslacion: if tipo == Tipo::Responder {
                    traslacion(ratio)
                } else {
                    0.0
                },
                escala_icono,
                onda,
                alcanzado: g.alcanzado,
            });
        }
        let v = self.vuelta?;
        let pasado = ms.saturating_sub(v.desde_ms);
        if pasado >= v.dura_ms {
            return None;
        }
        let ratio = v.desde_ratio * (1.0 - frenada(pasado as f32 / v.dura_ms as f32));
        Some(Pintado {
            tipo: v.tipo,
            ratio,
            traslacion: if v.tipo == Tipo::Responder {
                traslacion(ratio)
            } else {
                0.0
            },
            escala_icono: 1.0,
            onda: None,
            alcanzado: false,
        })
    }

    /// Si hay algo que se ve o que hacer (un gesto de lado con algo que
    /// hacer, su vuelta o lo soltado sin recoger). Desplazar de arriba abajo
    /// con el panel no cuenta.
    pub fn en_marcha(&self) -> bool {
        self.en_curso.is_some_and(|g| g.tipo.is_some())
            || self.vuelta.is_some()
            || self.pendiente.is_some()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un giro de panel de lado: `dedos` pixeles logicos (positivo:
    /// derecha) con el desplazamiento natural.
    fn de_lado(d: &mut Deslizar, dedos: f32, ms: u64) -> Rueda {
        // Natural: los dedos a la derecha son delta negativo. Se evita caer
        // en un multiplo de 120.
        let mut delta = (-dedos / RUEDA_A_PIXELES).round() as i32;
        if delta % 120 == 0 {
            delta += delta.signum().max(1);
        }
        d.rueda(delta, true, ms, true)
    }

    fn empezado(sentido: Sentido, tipo: Tipo) -> Deslizar {
        let mut d = Deslizar::nuevo();
        let dedos = sentido.signo() * 2.2;
        assert_eq!(de_lado(&mut d, dedos, 0), Rueda::Decidir(sentido));
        d.elegir(Some(tipo), 0);
        d
    }

    #[test]
    fn una_muesca_no_empieza_nunca_un_gesto() {
        let mut d = Deslizar::nuevo();
        assert_eq!(d.rueda(120, true, 0, true), Rueda::Pasar);
        assert_eq!(d.rueda(-240, true, 5, true), Rueda::Pasar);
        assert_eq!(d.rueda(120, false, 10, true), Rueda::Pasar);
        assert!(!d.en_marcha());
        assert!(es_de_panel(37));
        assert!(!es_de_panel(-360));
        assert!(!es_de_panel(0));
    }

    #[test]
    fn el_eje_se_decide_con_lo_acumulado() {
        // Un poco de lado y mucho de arriba abajo: vertical, todo pasa.
        let mut d = Deslizar::nuevo();
        assert_eq!(d.rueda(3, true, 0, true), Rueda::Pasar);
        assert_eq!(d.rueda(-40, false, 5, true), Rueda::Pasar);
        // Ya vertical: lo de lado que venga despues tampoco es gesto.
        assert_eq!(d.rueda(-200, true, 10, true), Rueda::Pasar);
        assert_eq!(d.rueda(-200, true, 15, true), Rueda::Pasar);
        assert!(!d.tragando());
        assert_eq!(d.pintado(15), None);
    }

    #[test]
    fn de_lado_se_decide_y_luego_se_traga_lo_vertical() {
        let mut d = Deslizar::nuevo();
        // Medio pixel: aun sin decidir.
        assert_eq!(d.rueda(-3, true, 0, true), Rueda::Pasar);
        // 1,6 px a la derecha de los dedos: horizontal.
        assert_eq!(d.rueda(-5, true, 5, true), Rueda::Decidir(Sentido::Derecha));
        d.elegir(Some(Tipo::Atras), 5);
        assert!(d.tragando());
        assert_eq!(d.rueda(-30, false, 10, true), Rueda::Tragar);
        assert_eq!(d.rueda(-30, true, 15, true), Rueda::Tragar);
    }

    #[test]
    fn sin_nada_que_hacer_el_gesto_no_se_traga_nada() {
        let mut d = Deslizar::nuevo();
        assert_eq!(de_lado(&mut d, 5.0, 0), Rueda::Decidir(Sentido::Derecha));
        d.elegir(None, 0);
        assert!(!d.tragando());
        assert_eq!(d.rueda(-30, false, 5, true), Rueda::Pasar);
        assert_eq!(de_lado(&mut d, 200.0, 10), Rueda::Pasar);
        assert_eq!(d.pintado(10), None);
        assert_eq!(d.al_pasar_el_tiempo(500), None);
    }

    #[test]
    fn el_sentido_natural_hace_que_la_burbuja_siga_a_los_dedos() {
        // Natural: la vista a la derecha (delta > 0) es dedos a la izquierda.
        let mut d = Deslizar::nuevo();
        assert_eq!(
            d.rueda(30, true, 0, true),
            Rueda::Decidir(Sentido::Izquierda)
        );
        // Al reves, el de siempre: delta > 0 es dedos a la derecha.
        let mut d = Deslizar::nuevo();
        assert_eq!(
            d.rueda(30, true, 0, false),
            Rueda::Decidir(Sentido::Derecha)
        );
    }

    #[test]
    fn el_sentido_es_el_del_primer_trozo_y_volver_atras_no_resta_de_cero() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -20.0, 5);
        let r = d.pintado(5).map(|p| p.ratio).unwrap_or_default();
        assert!((r - 22.2 / 50.0).abs() < 0.02, "{r}");
        // Los dedos vuelven y pasan del principio: ratio 0, no negativo.
        de_lado(&mut d, 60.0, 10);
        assert_eq!(d.pintado(10).map(|p| p.ratio), Some(0.0));
    }

    #[test]
    fn el_umbral_de_responder_es_50_y_el_de_volver_17_y_medio() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -45.0, 5);
        assert!(!d.pintado(5).is_some_and(|p| p.alcanzado));
        de_lado(&mut d, -4.0, 10);
        assert!(d.pintado(10).is_some_and(|p| p.alcanzado));

        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 14.0, 5);
        assert!(!d.pintado(5).is_some_and(|p| p.alcanzado));
        de_lado(&mut d, 1.6, 10);
        let p = d.pintado(10).expect("en marcha");
        assert!(p.alcanzado, "{p:?}");
        // Volver no corre ninguna burbuja.
        assert_eq!(p.traslacion, 0.0);
    }

    #[test]
    fn la_histeresis_no_apaga_lo_alcanzado_por_un_temblor() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -48.0, 5); // 50,2: alcanzado
        assert!(d.pintado(5).is_some_and(|p| p.alcanzado));
        de_lado(&mut d, 1.5, 10); // 48,7: 0,974, sigue
        assert!(d.pintado(10).is_some_and(|p| p.alcanzado));
        de_lado(&mut d, 2.0, 15); // 46,7: 0,934, se apaga
        assert!(!d.pintado(15).is_some_and(|p| p.alcanzado));
    }

    #[test]
    fn soltar_pasado_el_umbral_lo_hace_una_vez() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -60.0, 10);
        // Aun con los dedos puestos (o con inercia): nada.
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS - 1), None);
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS), Some(Tipo::Responder));
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS + 1), None);
        assert!(!d.tragando());
    }

    #[test]
    fn soltar_antes_del_umbral_solo_vuelve() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -20.0, 10);
        let fin = 10 + QUIETO_MS;
        assert_eq!(d.al_pasar_el_tiempo(fin), None);
        // La vuelta: de donde estaba a cero, y en proporcion a lo recorrido.
        let r0 = d.pintado(fin).map(|p| p.ratio).unwrap_or_default();
        assert!(r0 > 0.4, "{r0}");
        let dura = (r0 * VUELTA_MS as f32).round() as u64;
        let medio = d
            .pintado(fin + dura / 2)
            .map(|p| p.ratio)
            .unwrap_or_default();
        assert!(0.0 < medio && medio < r0, "{medio}");
        assert_eq!(d.pintado(fin + dura), None);
        d.al_pasar_el_tiempo(fin + dura);
        assert!(!d.en_marcha());
    }

    #[test]
    fn pulsar_un_boton_suelta_ya() {
        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 30.0, 10);
        d.cortar(20);
        assert_eq!(d.al_pasar_el_tiempo(20), Some(Tipo::Atras));
    }

    #[test]
    fn un_gesto_viejo_que_no_se_cerro_se_cierra_con_la_rueda_siguiente() {
        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 30.0, 10);
        // El bucle no miro el reloj; llega otro gesto mucho despues.
        assert_eq!(d.rueda(-7, false, 1_000, true), Rueda::Pasar);
        assert_eq!(d.al_pasar_el_tiempo(1_000), Some(Tipo::Atras));
    }

    #[test]
    fn la_burbuja_frena_pasado_el_umbral() {
        assert_eq!(traslacion(0.0), 0.0);
        assert_eq!(traslacion(-1.0), 0.0);
        assert!((traslacion(0.5) - 25.0).abs() < 1e-4);
        assert!((traslacion(1.0) - 50.0).abs() < 1e-4);
        assert!((traslacion(1.5) - 70.04).abs() < 0.05);
        assert!((traslacion(2.0) - 78.67).abs() < 0.05);
        // Siempre crece, cada vez menos.
        let mut antes = 0.0;
        let mut paso_antes = f32::MAX;
        for k in 1..60 {
            let t = traslacion(1.0 + k as f32 * 0.05);
            assert!(t > antes);
            let paso = t - antes;
            if k > 1 {
                assert!(paso <= paso_antes + 1e-3);
            }
            paso_antes = paso;
            antes = t;
        }
    }

    #[test]
    fn soltando_mucho_cuenta_como_uno_y_medio() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -400.0, 10);
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS), Some(Tipo::Responder));
        // La vuelta sale de 1,5, no de 8.
        let r = d
            .pintado(10 + QUIETO_MS)
            .map(|p| p.ratio)
            .unwrap_or_default();
        assert!((r - SUELTA_MAXIMA).abs() < 1e-4, "{r}");
    }

    #[test]
    fn el_salto_y_la_onda_al_pasar_el_umbral() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -50.0, 100);
        let p = d.pintado(100).expect("en marcha");
        assert!(p.alcanzado);
        assert_eq!(p.escala_icono, 1.0);
        let onda = p.onda.expect("onda");
        assert_eq!(onda.crece, 0.0);
        assert_eq!(onda.opacidad, 1.0);
        // En lo alto del salto: 1,25.
        let alto = d.pintado(100 + REBOTE_MS / 4).expect("en marcha");
        assert!((alto.escala_icono - (1.0 + SALTO)).abs() < 1e-4);
        // Mientras salta, el bucle despierta cada fotograma.
        assert_eq!(d.ms_hasta(100 + 10), Some(FOTOGRAMA_MS));
        // Acabado: tamano suyo y sin onda (con los dedos aun puestos).
        for t in [200, 300, 400, 500, 590] {
            assert_eq!(d.rueda(-3, false, t, true), Rueda::Tragar);
        }
        let fin = d.pintado(100 + REBOTE_MS).expect("en marcha");
        assert_eq!(fin.escala_icono, 1.0);
        assert_eq!(fin.onda, None);
    }

    #[test]
    fn el_salto_va_de_uno_a_uno_y_cuarto_y_vuelve() {
        assert_eq!(rebote(0.0), 1.0);
        assert!((rebote(0.25) - 1.25).abs() < 1e-6);
        assert!((rebote(1.0) - 1.0).abs() < 1e-6);
        for k in 0..=100 {
            let v = rebote(k as f32 / 100.0);
            assert!((1.0..=1.25 + 1e-6).contains(&v), "{v}");
        }
        assert!(rebote(0.1) < rebote(0.2));
        assert!(rebote(0.5) > rebote(0.8));
    }

    #[test]
    fn sin_animaciones_ni_salto_ni_onda_ni_vuelta() {
        let mut d = Deslizar::nuevo();
        d.sin_animaciones(true);
        assert_eq!(de_lado(&mut d, -2.2, 0), Rueda::Decidir(Sentido::Izquierda));
        d.elegir(Some(Tipo::Responder), 0);
        de_lado(&mut d, -60.0, 10);
        let p = d.pintado(10 + REBOTE_MS / 4).expect("en marcha");
        assert_eq!(p.escala_icono, 1.0);
        assert_eq!(p.onda, None);
        // Solo despierta para darlo por soltado, no por fotogramas.
        assert_eq!(d.ms_hasta(10), Some(QUIETO_MS as u32));
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS), Some(Tipo::Responder));
        assert_eq!(d.pintado(10 + QUIETO_MS), None);
        assert!(!d.en_marcha());
    }

    #[test]
    fn el_bucle_duerme_lo_justo() {
        let mut d = Deslizar::nuevo();
        assert_eq!(d.ms_hasta(0), None);
        // Desplazar de arriba abajo con el panel no despierta a nadie.
        let _ = d.rueda(-37, false, 0, true);
        assert_eq!(d.ms_hasta(20), None);
        assert!(!d.en_marcha());
        let mut d = Deslizar::nuevo();
        assert_eq!(d.rueda(-7, true, 0, true), Rueda::Decidir(Sentido::Derecha));
        d.elegir(Some(Tipo::Atras), 0);
        assert!(d.en_marcha());
        assert_eq!(d.ms_hasta(20), Some((QUIETO_MS - 20) as u32));
        // Pasado el tope, al menos 1 (nunca 0 sin nada pendiente).
        assert_eq!(d.ms_hasta(QUIETO_MS + 50), Some(1));
        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 30.0, 10);
        d.cortar(20);
        // Lo soltado espera a que se recoja: ya.
        assert_eq!(d.ms_hasta(20), Some(0));
        d.al_pasar_el_tiempo(20);
        // La vuelta, a fotogramas.
        assert_eq!(d.ms_hasta(21), Some(FOTOGRAMA_MS));
    }

    #[test]
    fn el_circulo_de_volver_entra_desde_el_borde() {
        let lado = 100.0;
        assert!((disco(0.0, lado) + 80.0).abs() < 1e-4);
        assert!((disco(0.5, lado) + 65.0).abs() < 1e-4);
        assert!((disco(1.0, lado) + 50.0).abs() < 1e-4);
        // Pasado el umbral no entra mas.
        assert!((disco(1.4, lado) + 50.0).abs() < 1e-4);
        let p = Pintado {
            tipo: Tipo::Atras,
            ratio: 1.3,
            traslacion: 0.0,
            escala_icono: 1.0,
            onda: None,
            alcanzado: true,
        };
        assert_eq!(p.opacidad(), 1.0);
    }

    #[test]
    fn olvidar_lo_quita_todo_menos_el_ajuste() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        d.sin_animaciones(true);
        de_lado(&mut d, -60.0, 10);
        d.olvidar();
        assert!(!d.en_marcha());
        assert_eq!(d.al_pasar_el_tiempo(1_000), None);
        assert!(d.quieto);
    }

    #[test]
    fn los_ritmos() {
        assert_eq!(Tipo::Responder.ritmo(), 1.0);
        assert_eq!(Tipo::Atras.ritmo(), 0.35);
        assert_eq!(Tipo::Adelante.ritmo(), 0.35);
    }
}
