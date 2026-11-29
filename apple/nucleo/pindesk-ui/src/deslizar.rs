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
//! - **Nada se hace con los dedos puestos** (22-nov-2026, el dueño con la
//!   v0.24.8: «en Telegram no se ejecuta nada mientras los dedos siguen en
//!   el panel»). Se puede pasar el umbral, volver por debajo (se anula) y
//!   pasarlo otra vez: solo cuenta como esta el gesto **el instante de
//!   levantar los dedos**. La rueda no lo dice; lo dice el panel por su
//!   entrada cruda (`pindesk_sistema::dedos`), y quien llama pasa en cada
//!   giro y en cada vuelta si los dedos siguen puestos. Un gesto que alguna
//!   vez los vio puestos acaba solo cuando se levantan (o al pulsar un
//!   boton), por mucho que la rueda pare.
//! - **Sin panel que informe** (un raton con rueda de lado, un panel que no
//!   es de precision): lo de antes, el gesto se da por acabado a los
//!   [`QUIETO_MS`] sin rueda.
//! - **La inercia se traga.** Al levantar los dedos Windows sigue mandando
//!   rueda un rato, cada vez menos. Tras un gesto de lado que hacia algo,
//!   esa rueda no desplaza ni empieza otro gesto: se traga hasta que la
//!   rueda pare [`QUIETO_MS`] o vuelvan a ponerse los dedos.
//! - **El eje se decide al empezar** con lo acumulado: si de lado gana por
//!   mas de un pixel, es horizontal y la rueda de arriba abajo se traga
//!   hasta que acabe; si gana la vertical, el gesto desplaza como siempre.
//! - **El sentido es el del primer trocito de lado**, y lo que se mide es lo
//!   recorrido en ese sentido ([`Pintado::ratio`], 1 = el umbral).
//! - **Umbral**: [`UMBRAL`] pixeles logicos por el ritmo de cada gesto
//!   ([`Tipo::ritmo`]): responder pide el umbral entero; volver, un 35 %.
//! - **El icono sale de la nada** (la flecha de responder, el circulo de
//!   volver): crece con lo recorrido hasta [`ESCALA_PREVIA`]. **Al pasar el
//!   umbral se infla** como un globo ([`inflar`], [`INFLAR_MS`]): crece,
//!   encoge, crece y se asienta en su tamano, con una onda que se abre y se
//!   apaga; y ahi se queda mientras los dedos siguen. **Volviendo por debajo
//!   se desinfla** ([`DESINFLAR_MS`]) a lo que toque. Se deja de contar como
//!   alcanzado por debajo de [`HISTERESIS`]: un temblor en el umbral no lo
//!   enciende y apaga.
//! - **Pasado el umbral**, la burbuja sigue pero frenada (un logaritmo,
//!   [`traslacion`]).
//! - **Al soltar**, el ratio se recorta a [`SUELTA_MAXIMA`]; si llega a 1, se
//!   hace lo suyo, y todo vuelve a su sitio con suavidad en un tiempo
//!   proporcional a lo recorrido ([`VUELTA_MS`]).
//! - **Sin animaciones** (Windows con los efectos quitados): ni inflarse ni
//!   onda, y la vuelta es inmediata.
//!
//! Solo cuentas: la ventana da la rueda, el reloj, los dedos y si el
//! desplazamiento es «natural», y pinta lo que diga [`Deslizar::pintado`].

/// Pixeles logicos por unidad de rueda: los 120 de una muesca son 24 px.
/// Es la conversion de Telegram, asi el panel pide el mismo recorrido.
pub const RUEDA_A_PIXELES: f32 = 0.2;

/// El umbral de responder, en pixeles logicos (al 100 %).
pub const UMBRAL: f32 = 50.0;

/// Lo que se responde: el umbral entero.
pub const RITMO_RESPONDER: f32 = 1.0;

/// Volver o ir adelante: con un 35 % del umbral basta (17,5 px).
pub const RITMO_NAVEGAR: f32 = 0.35;

/// Sin rueda durante esto, el gesto se acabo si el panel no dice nada de
/// los dedos; y la inercia que se tragaba, tambien.
pub const QUIETO_MS: u64 = 120;

/// Lo que dura inflarse el icono al pasar el umbral.
pub const INFLAR_MS: u64 = 420;

/// Lo que tarda en desinflarse al volver por debajo.
pub const DESINFLAR_MS: u64 = 180;

/// El tamano del icono justo antes del umbral (1 = el suyo): crece de la
/// nada hasta aqui y, al pasarlo, se infla.
pub const ESCALA_PREVIA: f32 = 0.72;

/// **Como se infla**: los tamanos por los que pasa, en fraccion de
/// [`INFLAR_MS`]: crece, encoge, crece y se asienta, cada vez menos, como un
/// muelle que se para.
pub const INFLADO: [(f32, f32); 4] = [(0.28, 1.25), (0.52, 0.90), (0.76, 1.08), (1.0, 1.0)];

/// La vuelta a su sitio desde el umbral (proporcional: desde la mitad,
/// la mitad).
pub const VUELTA_MS: u64 = 200;

/// Lo mas que cuenta el ratio al soltar.
pub const SUELTA_MAXIMA: f32 = 1.5;

/// Por debajo de este ratio, lo alcanzado se olvida.
pub const HISTERESIS: f32 = 0.95;

/// Lo que crece la onda del icono, en pixeles logicos.
pub const ONDA_PX: f32 = 10.0;

/// Lo que crece el icono en lo alto del inflado.
pub const SALTO: f32 = 0.25;

/// Cada cuanto se repinta mientras algo se mueve solo (~60 por segundo), y
/// cada cuanto se mira si los dedos se levantaron.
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
    /// Es del gesto (o de su inercia): no se desplaza nada.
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
    /// El panel dijo alguna vez que los dedos estaban puestos: el gesto
    /// acaba al levantarlos, no cuando para la rueda.
    con_dedos: bool,
    alcanzado: bool,
    /// Cuando empezo a inflarse y desde que tamano.
    inflado: Option<(u64, f32)>,
    /// Cuando empezo a desinflarse y desde que tamano.
    desinflado: Option<(u64, f32)>,
}

impl EnCurso {
    fn ratio(&self) -> f32 {
        match (self.tipo, self.sentido) {
            (Some(t), Some(s)) => (self.dx * s.signo() / (UMBRAL * t.ritmo())).max(0.0),
            _ => 0.0,
        }
    }

    /// El tamano del icono en `ms`.
    fn escala(&self, ms: u64, quieto: bool) -> f32 {
        let previa = previa(self.ratio());
        if self.alcanzado {
            return match self.inflado.filter(|_| !quieto) {
                Some((t, desde)) => {
                    let p = ms.saturating_sub(t) as f32 / INFLAR_MS as f32;
                    if p < 1.0 { inflar(p, desde) } else { 1.0 }
                }
                None => 1.0,
            };
        }
        match self.desinflado.filter(|_| !quieto) {
            Some((t, desde)) => {
                let p = ms.saturating_sub(t) as f32 / DESINFLAR_MS as f32;
                if p < 1.0 {
                    desde + (previa - desde) * frenada(p)
                } else {
                    previa
                }
            }
            None => previa,
        }
    }

    /// Si el icono se esta inflando o desinflando en `ms`.
    fn animando(&self, ms: u64) -> bool {
        let vivo =
            |a: Option<(u64, f32)>, dura: u64| a.is_some_and(|(t, _)| ms.saturating_sub(t) < dura);
        vivo(self.inflado, INFLAR_MS) || vivo(self.desinflado, DESINFLAR_MS)
    }

    fn mirar_umbral(&mut self, ms: u64, quieto: bool) {
        let r = self.ratio();
        if !self.alcanzado && r >= 1.0 {
            let desde = self.escala(ms, quieto);
            self.alcanzado = true;
            self.inflado = Some((ms, desde));
            self.desinflado = None;
        } else if self.alcanzado && r < HISTERESIS {
            let desde = self.escala(ms, quieto);
            self.alcanzado = false;
            self.desinflado = Some((ms, desde));
            self.inflado = None;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vuelta {
    tipo: Tipo,
    desde_ratio: f32,
    desde_escala: f32,
    desde_ms: u64,
    dura_ms: u64,
    /// Se solto pasado el umbral: el icono sigue lleno mientras se va.
    hecho: bool,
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
    /// El tamano del icono entero (el circulo y lo de dentro; 1 = el suyo):
    /// de 0 a [`ESCALA_PREVIA`] antes del umbral, inflandose pasado.
    pub escala_icono: f32,
    pub onda: Option<Onda>,
    /// Pasado el umbral: soltar ya lo hace.
    pub alcanzado: bool,
}

impl Pintado {
    /// Lo opaco del icono o del circulo: entra con el gesto, algo antes que
    /// su tamano.
    pub fn opacidad(&self) -> f32 {
        (self.ratio * 1.6).clamp(0.0, 1.0)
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
    /// Tragando la inercia de un gesto acabado al levantar los dedos: la
    /// hora del ultimo giro tragado (o del final del gesto).
    inercia: Option<u64>,
    /// Windows con las animaciones quitadas: sin inflarse, sin onda y sin
    /// vuelta.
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

fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **El tamano del icono antes del umbral**: sale de la nada y llega a
/// [`ESCALA_PREVIA`] en el umbral, deprisa al principio.
pub fn previa(ratio: f32) -> f32 {
    let q = 1.0 - ratio.clamp(0.0, 1.0);
    ESCALA_PREVIA * (1.0 - q * q)
}

/// **El inflado del icono**, de 0 a 1 de [`INFLAR_MS`], desde el tamano
/// `desde` que tenia al pasar el umbral: por los tamanos de [`INFLADO`]
/// (1,25 → 0,9 → 1,08 → 1), sin esquinas, hasta quedarse en 1.
pub fn inflar(p: f32, desde: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    let (mut t0, mut v0) = (0.0, desde);
    for (t1, v1) in INFLADO {
        if p <= t1 {
            return v0 + (v1 - v0) * suave((p - t0) / (t1 - t0));
        }
        (t0, v0) = (t1, v1);
    }
    1.0
}

/// La frenada (cubica): sale deprisa y llega despacio.
fn frenada(p: f32) -> f32 {
    let q = 1.0 - p.clamp(0.0, 1.0);
    1.0 - q * q * q
}

/// **Donde va el circulo de volver**, de `lado` de diametro: su borde
/// izquierdo respecto al de la ventana (negativo: medio fuera). Entra de
/// `-0,8·lado` a `-0,5·lado` con el ratio (en el umbral su centro queda en
/// el borde) y, pasado, sigue a los dedos un poco, frenado. Para ir
/// adelante es lo mismo desde el borde derecho, de espejo.
pub fn disco(ratio: f32, lado: f32) -> f32 {
    let r = ratio.max(0.0);
    lado * (-0.8 + 0.3 * r.min(1.0) + 0.1 * (1.0 + (r - 1.0).max(0.0)).ln())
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
    /// sigue. `dedos`: el panel dice que hay dos dedos puestos
    /// (`pindesk_sistema::dedos`).
    pub fn rueda(
        &mut self,
        delta: i32,
        horizontal: bool,
        ms: u64,
        natural: bool,
        dedos: bool,
    ) -> Rueda {
        if delta == 0 {
            return Rueda::Pasar;
        }
        // La inercia de un gesto acabado: hasta que la rueda pare o vuelvan
        // los dedos.
        if let Some(t) = self.inercia {
            if !dedos && ms.saturating_sub(t) < QUIETO_MS {
                self.inercia = Some(ms);
                return Rueda::Tragar;
            }
            self.inercia = None;
        }
        if let Some(g) = self.en_curso {
            if g.con_dedos && !dedos {
                // Los dedos se levantaron y el bucle aun no lo vio: este giro
                // ya es inercia.
                self.acabar(ms);
                if self.inercia.is_some() {
                    return Rueda::Tragar;
                }
            } else if !g.con_dedos && ms.saturating_sub(g.ultimo_ms) >= QUIETO_MS {
                // Un gesto que el bucle no llego a cerrar a tiempo se cierra
                // aqui: este giro es de otro.
                self.acabar(ms);
            }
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
                con_dedos: dedos,
                alcanzado: false,
                inflado: None,
                desinflado: None,
            });
        }
        let quieto = self.quieto;
        let Some(g) = self.en_curso.as_mut() else {
            return Rueda::Pasar;
        };
        g.ultimo_ms = ms;
        g.con_dedos |= dedos;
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
                g.mirar_umbral(ms, quieto);
                Rueda::Tragar
            }
        }
    }

    /// Lo que hara el gesto, elegido por quien llama tras [`Rueda::Decidir`]
    /// mirando que hay bajo el raton. `None`: no hay nada que hacer de ese
    /// lado, y el gesto se deja correr sin tragarse nada.
    pub fn elegir(&mut self, tipo: Option<Tipo>, ms: u64) {
        let quieto = self.quieto;
        if let Some(g) = self.en_curso.as_mut()
            && g.eje == Eje::Horizontal
        {
            g.tipo = tipo;
            g.mirar_umbral(ms, quieto);
        }
    }

    /// Si el gesto en marcha es de lado y tiene que hacer algo: la rueda de
    /// arriba abajo no se mueve.
    pub fn tragando(&self) -> bool {
        self.en_curso
            .is_some_and(|g| g.eje == Eje::Horizontal && g.tipo.is_some())
    }

    /// **Soltar ya** (se pulso un boton del raton): como levantar los dedos,
    /// pero lo que venga de la rueda ya no se traga.
    pub fn cortar(&mut self, ms: u64) {
        if self.en_curso.is_some() {
            self.acabar(ms);
        }
        self.inercia = None;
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
        // Acabado al levantar los dedos: lo que siga llegando de la rueda es
        // su inercia. (Acabado porque la rueda paro, ya no queda inercia.)
        if g.con_dedos {
            self.inercia = Some(ms);
        }
        let escala = g.escala(ms, self.quieto);
        let r = g.ratio().clamp(0.0, SUELTA_MAXIMA);
        let hecho = r >= 1.0;
        if hecho {
            self.pendiente = Some(tipo);
        }
        self.vuelta = (!self.quieto && r > 0.0).then(|| Vuelta {
            tipo,
            desde_ratio: r,
            desde_escala: escala,
            desde_ms: ms,
            dura_ms: ((r.min(1.0) * VUELTA_MS as f32).round() as u64).max(1),
            hecho,
        });
    }

    /// **Lo que toca por el reloj**, en cada vuelta del bucle: si los dedos
    /// se levantaron (`dedos` falso tras haberlos visto puestos) o, sin
    /// panel que informe, la rueda lleva [`QUIETO_MS`] parada, se suelta; y
    /// si se solto pasado el umbral devuelve lo que hay que hacer (una sola
    /// vez).
    pub fn al_pasar_el_tiempo(&mut self, ms: u64, dedos: bool) -> Option<Tipo> {
        if let Some(g) = self.en_curso.as_mut() {
            // Un gesto empezado justo antes de que llegara el informe del
            // panel: desde ahora acaba al levantar.
            g.con_dedos |= dedos;
            let acaba = if g.con_dedos {
                !dedos
            } else {
                ms.saturating_sub(g.ultimo_ms) >= QUIETO_MS
            };
            if acaba {
                self.acabar(ms);
            }
        }
        if self
            .inercia
            .is_some_and(|t| ms.saturating_sub(t) >= QUIETO_MS)
        {
            self.inercia = None;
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
    /// fotograma si algo se anima solo o hay que mirar si los dedos se
    /// levantaron. `None`: nada en marcha.
    pub fn ms_hasta(&self, ms: u64) -> Option<u32> {
        if self.pendiente.is_some() {
            return Some(0);
        }
        let mut hasta: Option<u32> = None;
        let mut con = |m: u32| hasta = Some(hasta.map_or(m, |h| h.min(m)));
        // Un gesto que no hace nada (desplazar de arriba abajo) no despierta
        // a nadie: la rueda siguiente ya lo cierra si hace falta.
        if let Some(g) = self.en_curso.filter(|g| g.tipo.is_some()) {
            if g.con_dedos {
                con(FOTOGRAMA_MS);
            } else {
                con((QUIETO_MS.saturating_sub(ms.saturating_sub(g.ultimo_ms)) as u32).max(1));
            }
            if !self.quieto && g.animando(ms) {
                con(FOTOGRAMA_MS);
            }
        }
        if self.vuelta.is_some() {
            con(FOTOGRAMA_MS);
        }
        hasta
    }

    /// Si en `ms` algo se mueve solo (el inflado y su onda, el desinflado,
    /// la vuelta): hay que repintar aunque no llegue rueda.
    pub fn animando(&self, ms: u64) -> bool {
        self.vuelta.is_some()
            || (!self.quieto
                && self
                    .en_curso
                    .is_some_and(|g| g.tipo.is_some() && g.animando(ms)))
    }

    /// **Lo que se ve ahora**: la burbuja corrida y su flecha, o el circulo
    /// del borde. `None`: nada.
    pub fn pintado(&self, ms: u64) -> Option<Pintado> {
        if let Some(g) = self.en_curso
            && let Some(tipo) = g.tipo
        {
            let ratio = g.ratio();
            let mut onda = None;
            if !self.quieto
                && g.alcanzado
                && let Some((t, _)) = g.inflado
            {
                let pasado = ms.saturating_sub(t);
                if pasado < INFLAR_MS {
                    let p = pasado as f32 / INFLAR_MS as f32;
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
                escala_icono: g.escala(ms, self.quieto),
                onda,
                alcanzado: g.alcanzado,
            });
        }
        let v = self.vuelta?;
        let pasado = ms.saturating_sub(v.desde_ms);
        if pasado >= v.dura_ms {
            return None;
        }
        let queda = 1.0 - frenada(pasado as f32 / v.dura_ms as f32);
        let ratio = v.desde_ratio * queda;
        Some(Pintado {
            tipo: v.tipo,
            ratio,
            traslacion: if v.tipo == Tipo::Responder {
                traslacion(ratio)
            } else {
                0.0
            },
            escala_icono: v.desde_escala * queda,
            onda: None,
            alcanzado: v.hecho,
        })
    }

    /// Si hay algo que se ve o que hacer (un gesto de lado con algo que
    /// hacer, su vuelta o lo soltado sin recoger). Desplazar de arriba abajo
    /// con el panel no cuenta, ni tragarse la inercia.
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
    /// derecha) con el desplazamiento natural, con el panel diciendo si hay
    /// dos dedos puestos.
    fn de_lado_con(d: &mut Deslizar, dedos: f32, ms: u64, puestos: bool) -> Rueda {
        // Natural: los dedos a la derecha son delta negativo. Se evita caer
        // en un multiplo de 120.
        let mut delta = (-dedos / RUEDA_A_PIXELES).round() as i32;
        if delta % 120 == 0 {
            delta += delta.signum().max(1);
        }
        d.rueda(delta, true, ms, true, puestos)
    }

    /// Lo mismo sin panel que informe (un raton, un panel viejo).
    fn de_lado(d: &mut Deslizar, dedos: f32, ms: u64) -> Rueda {
        de_lado_con(d, dedos, ms, false)
    }

    fn empezado_con(sentido: Sentido, tipo: Tipo, puestos: bool) -> Deslizar {
        let mut d = Deslizar::nuevo();
        let dedos = sentido.signo() * 2.2;
        assert_eq!(
            de_lado_con(&mut d, dedos, 0, puestos),
            Rueda::Decidir(sentido)
        );
        d.elegir(Some(tipo), 0);
        d
    }

    fn empezado(sentido: Sentido, tipo: Tipo) -> Deslizar {
        empezado_con(sentido, tipo, false)
    }

    #[test]
    fn una_muesca_no_empieza_nunca_un_gesto() {
        let mut d = Deslizar::nuevo();
        assert_eq!(d.rueda(120, true, 0, true, false), Rueda::Pasar);
        assert_eq!(d.rueda(-240, true, 5, true, false), Rueda::Pasar);
        assert_eq!(d.rueda(120, false, 10, true, false), Rueda::Pasar);
        assert!(!d.en_marcha());
        assert!(es_de_panel(37));
        assert!(!es_de_panel(-360));
        assert!(!es_de_panel(0));
    }

    #[test]
    fn el_eje_se_decide_con_lo_acumulado() {
        // Un poco de lado y mucho de arriba abajo: vertical, todo pasa.
        let mut d = Deslizar::nuevo();
        assert_eq!(d.rueda(3, true, 0, true, false), Rueda::Pasar);
        assert_eq!(d.rueda(-40, false, 5, true, false), Rueda::Pasar);
        // Ya vertical: lo de lado que venga despues tampoco es gesto.
        assert_eq!(d.rueda(-200, true, 10, true, false), Rueda::Pasar);
        assert_eq!(d.rueda(-200, true, 15, true, false), Rueda::Pasar);
        assert!(!d.tragando());
        assert_eq!(d.pintado(15), None);
    }

    #[test]
    fn de_lado_se_decide_y_luego_se_traga_lo_vertical() {
        let mut d = Deslizar::nuevo();
        // Medio pixel: aun sin decidir.
        assert_eq!(d.rueda(-3, true, 0, true, false), Rueda::Pasar);
        // 1,6 px a la derecha de los dedos: horizontal.
        assert_eq!(
            d.rueda(-5, true, 5, true, false),
            Rueda::Decidir(Sentido::Derecha)
        );
        d.elegir(Some(Tipo::Atras), 5);
        assert!(d.tragando());
        assert_eq!(d.rueda(-30, false, 10, true, false), Rueda::Tragar);
        assert_eq!(d.rueda(-30, true, 15, true, false), Rueda::Tragar);
    }

    #[test]
    fn sin_nada_que_hacer_el_gesto_no_se_traga_nada() {
        let mut d = Deslizar::nuevo();
        assert_eq!(de_lado(&mut d, 5.0, 0), Rueda::Decidir(Sentido::Derecha));
        d.elegir(None, 0);
        assert!(!d.tragando());
        assert_eq!(d.rueda(-30, false, 5, true, false), Rueda::Pasar);
        assert_eq!(de_lado(&mut d, 200.0, 10), Rueda::Pasar);
        assert_eq!(d.pintado(10), None);
        assert_eq!(d.al_pasar_el_tiempo(500, false), None);
    }

    #[test]
    fn el_sentido_natural_hace_que_la_burbuja_siga_a_los_dedos() {
        // Natural: la vista a la derecha (delta > 0) es dedos a la izquierda.
        let mut d = Deslizar::nuevo();
        assert_eq!(
            d.rueda(30, true, 0, true, false),
            Rueda::Decidir(Sentido::Izquierda)
        );
        // Al reves, el de siempre: delta > 0 es dedos a la derecha.
        let mut d = Deslizar::nuevo();
        assert_eq!(
            d.rueda(30, true, 0, false, false),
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
    fn sin_panel_soltar_es_que_pare_la_rueda() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -60.0, 10);
        // Aun con los dedos puestos (o con inercia): nada.
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS - 1, false), None);
        assert_eq!(
            d.al_pasar_el_tiempo(10 + QUIETO_MS, false),
            Some(Tipo::Responder)
        );
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS + 1, false), None);
        assert!(!d.tragando());
        // Sin panel no se traga inercia: la rueda de despues es la de
        // siempre.
        assert_eq!(
            d.rueda(-40, false, 10 + QUIETO_MS + 5, true, false),
            Rueda::Pasar
        );
    }

    #[test]
    fn con_los_dedos_puestos_no_se_hace_nada_aunque_pare_la_rueda() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -60.0, 10, true);
        assert!(d.pintado(10).is_some_and(|p| p.alcanzado));
        // Los dedos quietos, pasado el umbral, mucho rato: nada.
        for t in [100, 500, 2_000, 10_000] {
            assert_eq!(d.al_pasar_el_tiempo(t, true), None);
            assert!(d.pintado(t).is_some_and(|p| p.alcanzado));
        }
        // Y el bucle mira cada fotograma si se levantaron.
        assert_eq!(d.ms_hasta(10_000), Some(FOTOGRAMA_MS));
        // Se levantan: ahora si, una vez.
        assert_eq!(d.al_pasar_el_tiempo(10_005, false), Some(Tipo::Responder));
        assert_eq!(d.al_pasar_el_tiempo(10_010, false), None);
    }

    #[test]
    fn pasar_el_umbral_y_volver_por_debajo_lo_anula() {
        let mut d = empezado_con(Sentido::Derecha, Tipo::Atras, true);
        de_lado_con(&mut d, 30.0, 10, true);
        assert!(d.pintado(10).is_some_and(|p| p.alcanzado));
        // Vuelta atras con los dedos puestos, por debajo del umbral.
        de_lado_con(&mut d, -25.0, 200, true);
        assert!(!d.pintado(200).is_some_and(|p| p.alcanzado));
        assert_eq!(d.al_pasar_el_tiempo(400, true), None);
        // Soltar ahi no hace nada; solo vuelve.
        assert_eq!(d.al_pasar_el_tiempo(410, false), None);
        assert!(d.pintado(410).is_some());
        assert!(!d.pintado(410).is_some_and(|p| p.alcanzado));
    }

    #[test]
    fn pasar_volver_y_pasar_otra_vez_lo_hace_al_soltar() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -60.0, 10, true);
        de_lado_con(&mut d, 40.0, 100, true);
        assert!(!d.pintado(100).is_some_and(|p| p.alcanzado));
        de_lado_con(&mut d, -40.0, 200, true);
        assert!(d.pintado(200).is_some_and(|p| p.alcanzado));
        assert_eq!(d.al_pasar_el_tiempo(300, true), None);
        assert_eq!(d.al_pasar_el_tiempo(310, false), Some(Tipo::Responder));
    }

    #[test]
    fn la_inercia_se_traga_hasta_que_para_la_rueda() {
        let mut d = empezado_con(Sentido::Derecha, Tipo::Atras, true);
        de_lado_con(&mut d, 30.0, 10, true);
        assert_eq!(d.al_pasar_el_tiempo(20, false), Some(Tipo::Atras));
        // La inercia: de lado y de arriba abajo, cada vez menos, tragada.
        let mut t = 28;
        for paso in [9.0, 6.0, 4.0, 2.5, 1.5, 0.8] {
            assert_eq!(de_lado_con(&mut d, paso, t, false), Rueda::Tragar);
            assert_eq!(d.rueda(-7, false, t + 2, true, false), Rueda::Tragar);
            t += 16;
        }
        // Ni empieza otro gesto ni se suma a nada.
        assert_eq!(d.al_pasar_el_tiempo(t, false), None);
        // La rueda para: lo siguiente es de siempre.
        let despues = t + QUIETO_MS;
        assert_eq!(d.rueda(-40, false, despues, true, false), Rueda::Pasar);
    }

    #[test]
    fn la_inercia_se_acaba_si_vuelven_los_dedos() {
        let mut d = empezado_con(Sentido::Derecha, Tipo::Atras, true);
        de_lado_con(&mut d, 30.0, 10, true);
        assert_eq!(d.al_pasar_el_tiempo(20, false), Some(Tipo::Atras));
        assert_eq!(de_lado_con(&mut d, 5.0, 30, false), Rueda::Tragar);
        // Los dedos otra vez en el panel: un gesto nuevo, de arriba abajo.
        assert_eq!(d.rueda(-40, false, 40, true, true), Rueda::Pasar);
        assert_eq!(d.rueda(-40, false, 50, true, true), Rueda::Pasar);
    }

    #[test]
    fn levantar_lo_ve_tambien_la_rueda() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -60.0, 10, true);
        // El bucle no miro aun, pero llega rueda con los dedos ya fuera: es
        // inercia, y el gesto se suelta como estaba.
        assert_eq!(de_lado_con(&mut d, -30.0, 20, false), Rueda::Tragar);
        assert_eq!(d.al_pasar_el_tiempo(21, false), Some(Tipo::Responder));
        // La inercia no movio la burbuja: vuelve desde donde estaba.
        let r = d.pintado(21).map(|p| p.ratio).unwrap_or_default();
        assert!(r < 1.3, "{r}");
    }

    #[test]
    fn un_gesto_empezado_antes_del_informe_se_ata_a_los_dedos() {
        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 30.0, 10);
        // Llega el informe del panel: dedos puestos.
        assert_eq!(d.al_pasar_el_tiempo(20, true), None);
        // Ya no acaba porque pare la rueda.
        assert_eq!(d.al_pasar_el_tiempo(10 + QUIETO_MS * 3, true), None);
        assert_eq!(
            d.al_pasar_el_tiempo(10 + QUIETO_MS * 3 + 1, false),
            Some(Tipo::Atras)
        );
    }

    #[test]
    fn soltar_antes_del_umbral_solo_vuelve() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        de_lado(&mut d, -20.0, 10);
        let fin = 10 + QUIETO_MS;
        assert_eq!(d.al_pasar_el_tiempo(fin, false), None);
        // La vuelta: de donde estaba a cero, y en proporcion a lo recorrido.
        let p0 = d.pintado(fin).expect("vuelve");
        let r0 = p0.ratio;
        assert!(r0 > 0.4, "{r0}");
        let dura = (r0 * VUELTA_MS as f32).round() as u64;
        let medio = d.pintado(fin + dura / 2).expect("vuelve");
        assert!(0.0 < medio.ratio && medio.ratio < r0, "{medio:?}");
        // El icono se encoge con ella.
        assert!(medio.escala_icono < p0.escala_icono);
        assert_eq!(d.pintado(fin + dura), None);
        d.al_pasar_el_tiempo(fin + dura, false);
        assert!(!d.en_marcha());
    }

    #[test]
    fn la_vuelta_es_suave_y_sin_saltos() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -60.0, 10, true);
        assert_eq!(d.al_pasar_el_tiempo(500, false), Some(Tipo::Responder));
        let mut antes = d.pintado(500).map(|p| p.traslacion).unwrap_or_default();
        // Se queda lleno mientras se va: ya se hizo.
        assert!(d.pintado(500).is_some_and(|p| p.alcanzado));
        for t in 501..500 + VUELTA_MS {
            let Some(p) = d.pintado(t) else { break };
            assert!(p.traslacion <= antes + 1e-4);
            // Ningun paso de un milisegundo salta mas de 2 px.
            assert!(antes - p.traslacion < 2.0, "{t}");
            antes = p.traslacion;
        }
        assert_eq!(d.pintado(500 + VUELTA_MS), None);
    }

    #[test]
    fn pulsar_un_boton_suelta_ya() {
        let mut d = empezado_con(Sentido::Derecha, Tipo::Atras, true);
        de_lado_con(&mut d, 30.0, 10, true);
        d.cortar(20);
        assert_eq!(d.al_pasar_el_tiempo(20, true), Some(Tipo::Atras));
        // Lo que venga luego no se traga.
        assert_eq!(d.rueda(-40, false, 25, true, true), Rueda::Pasar);
    }

    #[test]
    fn un_gesto_viejo_que_no_se_cerro_se_cierra_con_la_rueda_siguiente() {
        let mut d = empezado(Sentido::Derecha, Tipo::Atras);
        de_lado(&mut d, 30.0, 10);
        // El bucle no miro el reloj; llega otro gesto mucho despues.
        assert_eq!(d.rueda(-7, false, 1_000, true, false), Rueda::Pasar);
        assert_eq!(d.al_pasar_el_tiempo(1_000, false), Some(Tipo::Atras));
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
        assert_eq!(
            d.al_pasar_el_tiempo(10 + QUIETO_MS, false),
            Some(Tipo::Responder)
        );
        // La vuelta sale de 1,5, no de 8.
        let r = d
            .pintado(10 + QUIETO_MS)
            .map(|p| p.ratio)
            .unwrap_or_default();
        assert!((r - SUELTA_MAXIMA).abs() < 1e-4, "{r}");
    }

    #[test]
    fn el_icono_sale_de_la_nada() {
        assert_eq!(previa(0.0), 0.0);
        assert_eq!(previa(-1.0), 0.0);
        assert!((previa(1.0) - ESCALA_PREVIA).abs() < 1e-6);
        assert!((previa(3.0) - ESCALA_PREVIA).abs() < 1e-6);
        let mut antes = 0.0;
        for k in 1..=20 {
            let v = previa(k as f32 / 20.0);
            assert!(v > antes);
            antes = v;
        }
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -10.0, 10, true);
        let p = d.pintado(10).expect("en marcha");
        assert!(
            0.0 < p.escala_icono && p.escala_icono < ESCALA_PREVIA,
            "{p:?}"
        );
    }

    #[test]
    fn se_infla_al_pasar_el_umbral_y_se_queda() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -50.0, 100, true);
        let p = d.pintado(100).expect("en marcha");
        assert!(p.alcanzado);
        // Sale del tamano que tenia, sin saltar.
        assert!((p.escala_icono - ESCALA_PREVIA).abs() < 1e-4, "{p:?}");
        let onda = p.onda.expect("onda");
        assert_eq!(onda.crece, 0.0);
        assert_eq!(onda.opacidad, 1.0);
        let en = |f: f32| {
            let t = 100 + (f * INFLAR_MS as f32).round() as u64;
            d.pintado(t).expect("en marcha").escala_icono
        };
        // Crece, encoge, crece y se asienta.
        assert!((en(0.28) - 1.25).abs() < 0.01, "{}", en(0.28));
        assert!((en(0.52) - 0.90).abs() < 0.01, "{}", en(0.52));
        assert!((en(0.76) - 1.08).abs() < 0.01, "{}", en(0.76));
        // Mientras se infla, el bucle despierta cada fotograma y repinta.
        assert_eq!(d.ms_hasta(110), Some(FOTOGRAMA_MS));
        assert!(d.animando(110));
        // Acabado: su tamano y sin onda, con los dedos aun puestos.
        let fin = d.pintado(100 + INFLAR_MS).expect("en marcha");
        assert_eq!(fin.escala_icono, 1.0);
        assert_eq!(fin.onda, None);
        assert!(!d.animando(100 + INFLAR_MS));
        assert!(d.pintado(5_000).is_some_and(|p| p.escala_icono == 1.0));
    }

    #[test]
    fn el_inflado_es_un_muelle_que_se_para() {
        assert!((inflar(0.0, 0.7) - 0.7).abs() < 1e-6);
        assert!((inflar(0.28, 0.7) - 1.25).abs() < 1e-6);
        assert!((inflar(0.52, 0.7) - 0.90).abs() < 1e-6);
        assert!((inflar(0.76, 0.7) - 1.08).abs() < 1e-6);
        assert!((inflar(1.0, 0.7) - 1.0).abs() < 1e-6);
        assert!((inflar(7.0, 0.7) - 1.0).abs() < 1e-6);
        // Sin saltos, y entre 0,9 y 1,25 una vez arriba.
        let mut antes = inflar(0.0, 0.7);
        for k in 1..=400 {
            let p = k as f32 / 400.0;
            let v = inflar(p, 0.7);
            assert!((v - antes).abs() < 0.02, "{p} {v}");
            if p > 0.28 {
                assert!((0.9 - 1e-4..=1.25 + 1e-4).contains(&v), "{p} {v}");
            }
            antes = v;
        }
        // Cada vez rebota menos.
        let [(_, a), (_, b), (_, c), (_, fin)] = INFLADO;
        assert!(a - fin > fin - b && fin - b > c - fin && fin == 1.0);
    }

    #[test]
    fn volviendo_por_debajo_se_desinfla() {
        let mut d = empezado_con(Sentido::Izquierda, Tipo::Responder, true);
        de_lado_con(&mut d, -50.0, 100, true);
        // A medio inflar (mas grande que el suyo) se vuelve atras.
        let t = 100 + INFLAR_MS / 4;
        let grande = d.pintado(t).expect("en marcha").escala_icono;
        assert!(grande > 1.1, "{grande}");
        de_lado_con(&mut d, 20.0, t, true);
        let p = d.pintado(t).expect("en marcha");
        assert!(!p.alcanzado);
        // Sin saltar: sale de lo que tenia y baja a lo que toca.
        assert!((p.escala_icono - grande).abs() < 1e-3, "{p:?}");
        let medio = d.pintado(t + DESINFLAR_MS / 2).expect("en marcha");
        let objetivo = previa(medio.ratio);
        assert!(objetivo < medio.escala_icono && medio.escala_icono < grande);
        let fin = d.pintado(t + DESINFLAR_MS).expect("en marcha");
        assert!((fin.escala_icono - objetivo).abs() < 1e-4);
        assert!(d.animando(t + 1));
        assert!(!d.animando(t + DESINFLAR_MS));
    }

    #[test]
    fn sin_animaciones_ni_inflarse_ni_onda_ni_vuelta() {
        let mut d = Deslizar::nuevo();
        d.sin_animaciones(true);
        assert_eq!(de_lado(&mut d, -2.2, 0), Rueda::Decidir(Sentido::Izquierda));
        d.elegir(Some(Tipo::Responder), 0);
        de_lado(&mut d, -60.0, 10);
        let p = d.pintado(10 + INFLAR_MS / 4).expect("en marcha");
        assert_eq!(p.escala_icono, 1.0);
        assert_eq!(p.onda, None);
        assert!(!d.animando(10 + INFLAR_MS / 4));
        // Solo despierta para darlo por soltado, no por fotogramas.
        assert_eq!(d.ms_hasta(10), Some(QUIETO_MS as u32));
        assert_eq!(
            d.al_pasar_el_tiempo(10 + QUIETO_MS, false),
            Some(Tipo::Responder)
        );
        assert_eq!(d.pintado(10 + QUIETO_MS), None);
        assert!(!d.en_marcha());
    }

    #[test]
    fn el_bucle_duerme_lo_justo() {
        let mut d = Deslizar::nuevo();
        assert_eq!(d.ms_hasta(0), None);
        // Desplazar de arriba abajo con el panel no despierta a nadie.
        let _ = d.rueda(-37, false, 0, true, true);
        assert_eq!(d.ms_hasta(20), None);
        assert!(!d.en_marcha());
        let mut d = Deslizar::nuevo();
        assert_eq!(
            d.rueda(-7, true, 0, true, false),
            Rueda::Decidir(Sentido::Derecha)
        );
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
        d.al_pasar_el_tiempo(20, false);
        // La vuelta, a fotogramas.
        assert_eq!(d.ms_hasta(21), Some(FOTOGRAMA_MS));
        assert!(d.animando(21));
    }

    #[test]
    fn el_circulo_de_volver_entra_desde_el_borde() {
        let lado = 100.0;
        assert!((disco(0.0, lado) + 80.0).abs() < 1e-4);
        assert!((disco(0.5, lado) + 65.0).abs() < 1e-4);
        assert!((disco(1.0, lado) + 50.0).abs() < 1e-4);
        // Pasado el umbral sigue a los dedos, pero poco.
        let mas = disco(1.4, lado);
        assert!(-50.0 < mas && mas < -45.0, "{mas}");
        assert!(disco(3.0, lado) > mas);
        let p = Pintado {
            tipo: Tipo::Atras,
            ratio: 1.3,
            traslacion: 0.0,
            escala_icono: 1.0,
            onda: None,
            alcanzado: true,
        };
        assert_eq!(p.opacidad(), 1.0);
        assert_eq!(Pintado { ratio: 0.0, ..p }.opacidad(), 0.0);
    }

    #[test]
    fn olvidar_lo_quita_todo_menos_el_ajuste() {
        let mut d = empezado(Sentido::Izquierda, Tipo::Responder);
        d.sin_animaciones(true);
        de_lado(&mut d, -60.0, 10);
        d.olvidar();
        assert!(!d.en_marcha());
        assert_eq!(d.al_pasar_el_tiempo(1_000, false), None);
        assert!(d.quieto);
    }

    #[test]
    fn los_ritmos() {
        assert_eq!(Tipo::Responder.ritmo(), 1.0);
        assert_eq!(Tipo::Atras.ritmo(), 0.35);
        assert_eq!(Tipo::Adelante.ritmo(), 0.35);
    }
}
