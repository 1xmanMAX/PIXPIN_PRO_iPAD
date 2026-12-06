//! **La barra de lo que suena, compacta y la misma en toda la app** (Android
//! 0.247 y 0.248: `BarraCompactaDelReproductor.kt`, `BarraDeLoQueSuena.kt`
//! y `Reproductor.kt`). Geometria y cuentas puras: aqui no se sabe que suena
//! ni se toca la tarjeta. Quien pinta lee el estado de
//! `pindesk_audio::reloj::Estado` y usa estos rectangulos y estas cuentas.
//!
//! Lo que pidio el usuario en el movil (22-nov-2026): «aparece una interfaz
//! gruesa y grande, con botones grandes; quiero que sea mas pequena y simple
//! sin perder funciones». Y al dia siguiente: «que todo audio, en cualquier
//! parte, se reproduzca con la misma interfaz y el mismo aspecto».
//!
//! - **Una fila**: play o pausa (con anterior y siguiente pequenos a los lados
//!   si hay cola), el titulo con «0:12 / 3:40» debajo, la velocidad de un
//!   toque (1× → 1,5× → 2× → 1×), «⋮» y el aspa. En el «⋮» ([`menu`]) solo
//!   lo que no esta ya a la vista (Android f53ee82d, 29-nov-2026): cambiar
//!   por donde suena, ir al mensaje, la letra y lo propio de cada pantalla.
//!   Los ±10 s se hacen con la raya (arrastrar, la rueda de lado, las
//!   flechas) y la velocidad con su boton.
//! - **La raya del progreso, fina** ([`RAYA_FINA`]), en el canto de arriba de
//!   la barra. Se arrastra desde **cualquier punto** de la barra que no sea un
//!   boton y el audio avanza o retrocede **lo que se mueve** el raton
//!   ([`destino`]), como en TikTok: no salta al punto pinchado. Mientras se
//!   arrastra, la raya se ensancha ([`RAYA_ANCHA`]) y sale una burbuja con el
//!   tiempo al que se ira ([`Compacta::burbuja`]); al soltar se va ahi.
//! - **Un clic sin arrastrar es play o pausa** ([`Gesto`]): lo que se va
//!   antes en vertical no toca el audio.
//! - **Encima de la raya, en cambio, se va al punto pinchado** (el dueno, en
//!   Windows: «que se pueda cambiar por donde va con el raton»): la zona que
//!   agarra la raya ([`Compacta::agarre`], mas alta que lo pintado) es como
//!   la de cualquier reproductor de escritorio, y arrastrar desde ella lleva
//!   la raya bajo el raton ([`Gesto::en_la_raya`]). La rueda de lado y las
//!   flechas son de `raya_de_audio`.
//! - **Las marcas** (capturas y banderas de una clase) son rayitas sobre la
//!   raya ([`Compacta::marca`]).
//! - **A todo el ancho, y la pildora del agente encima** (Android 5d896e2f y
//!   79f18fcf, 29-nov-2026, el usuario: «la barra de audio no sale con el
//!   ancho completo; el agente, un poco mas arriba»): la barra ya no deja a
//!   la izquierda el sitio de la pildora; la pildora sube a ponerse encima
//!   de ella ([`techo_sobre_la_barra`]) y el historial deja libre abajo lo
//!   que la pildora sube por encima de el ([`techo_de_la_pildora`]).
//! - **La cola de la musica** ([`siguiente_en_la_cola`], [`al_acabar`]):
//!   anterior y siguiente, el aleatorio y el bucle son del audio, no de una
//!   pantalla.

use pindesk_geom::{Punto, Rect};

/// Lo que mide la barra entera, con su aire de abajo (la misma altura que la
/// barra de «a quien se contesta», que va en el mismo sitio).
pub const ALTO: u32 = 46;
/// El aire de debajo de la tarjeta, hasta la isla de escribir.
pub const AIRE_ABAJO: u32 = 6;
/// El radio de la tarjeta (`RoundedCornerShape(16.dp)`).
pub const RADIO: u32 = 16;
/// El boton de play o pausa.
pub const TOCAR: u32 = 40;
/// Los botones pequenos de anterior y siguiente (`30 x 40`).
pub const PASO: u32 = 30;
/// El «⋮» y el aspa.
pub const BOTON: u32 = 36;
/// La velocidad, que se escribe: `44 x 36`.
pub const VELOCIDAD: u32 = 44;
/// Los tamanos de letra del titulo y del tiempo.
pub const TITULO_TAM: f32 = 13.0;
pub const TIEMPO_TAM: f32 = 11.0;
/// La raya del progreso en reposo y con el raton arrastrando, en pixeles
/// logicos.
pub const RAYA_FINA: f32 = 2.5;
pub const RAYA_ANCHA: f32 = 9.0;
/// Lo que la raya se separa de los cantos de la barra.
pub const RAYA_MARGEN: u32 = 14;
/// La burbuja del tiempo: su ancho y lo que sube por encima de la raya.
pub const BURBUJA_ANCHO: u32 = 96;
pub const BURBUJA_SOBRE: u32 = 30;
/// Lo que se mueve el raton antes de que un clic pase a ser un arrastre.
pub const HOLGURA: i32 = 4;
/// Cuanto saltan ±10 s.
pub const SALTO_MS: i64 = 10_000;
/// Pasado esto, «anterior» vuelve al principio de la que suena en vez de ir
/// a la de antes (como todos los reproductores).
pub const ANTERIOR_REINICIA_MS: i64 = 3_000;

/// Las velocidades de un toque: 1×, 1,5× y 2×, y vuelta a empezar.
pub const DE_UN_TOQUE: [f32; 3] = [1.0, 1.5, 2.0];
/// Las que quedan para el «⋮».
pub const EN_EL_MENU: [f32; 2] = [0.75, 1.25];

/// La siguiente de un toque: la primera mayor que `v` o, pasada la ultima,
/// 1×. Una velocidad de fuera de la lista (0,75×) sube a la siguiente.
pub fn siguiente_de_un_toque(v: f32) -> f32 {
    DE_UN_TOQUE
        .iter()
        .copied()
        .find(|d| *d > v + 0.01)
        .unwrap_or(DE_UN_TOQUE[0])
}

/// Las velocidades del «⋮», de menor a mayor y sin la que ya suena.
pub fn velocidades_del_menu(actual: f32) -> Vec<f32> {
    let mut v: Vec<f32> = EN_EL_MENU
        .iter()
        .chain(DE_UN_TOQUE.iter())
        .copied()
        .collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v.retain(|x| (x - actual).abs() > 0.01);
    v
}

/// **El arrastre relativo, como TikTok**: no se salta al punto pinchado, se
/// avanza o retrocede lo que se mueve el raton. El ancho entero de la barra
/// es el audio entero: mover la mitad del ancho avanza la mitad de lo que
/// dura, empiece donde empiece. Sin duracion o sin ancho, se queda donde iba.
pub fn destino(inicio_ms: i64, desplazamiento_px: i32, ancho_px: u32, duracion_ms: i64) -> i64 {
    if duracion_ms <= 0 || ancho_px == 0 {
        return inicio_ms.max(0);
    }
    let delta = (desplazamiento_px as f64 / ancho_px as f64 * duracion_ms as f64).round() as i64;
    inicio_ms.saturating_add(delta).clamp(0, duracion_ms)
}

/// Por donde va, de 0 a 1 (0 sin duracion).
pub fn fraccion(posicion_ms: i64, duracion_ms: i64) -> f32 {
    if duracion_ms <= 0 {
        return 0.0;
    }
    (posicion_ms as f32 / duracion_ms as f32).clamp(0.0, 1.0)
}

/// Los botones de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    Anterior,
    Tocar,
    Siguiente,
    Velocidad,
    Mas,
    Cerrar,
}

/// **Como queda repartida la barra**, en pixeles fisicos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compacta {
    /// Todo el sitio de la barra: lo que agarra el arrastre.
    pub sitio: Rect,
    /// La tarjeta que se pinta (el sitio sin su aire de abajo).
    pub tarjeta: Rect,
    pub anterior: Option<Rect>,
    pub tocar: Rect,
    pub siguiente: Option<Rect>,
    /// El titulo arriba y el tiempo debajo. Puede medir cero.
    pub texto: Rect,
    pub velocidad: Rect,
    pub mas: Rect,
    /// El aspa: soltar lo que suena. `None` donde la barra no se cierra (en
    /// Estudiar la clase, la barra es de la ventana).
    pub cerrar: Option<Rect>,
    /// Lo que se pinta de la raya fina: a lo ancho de la tarjeta menos sus
    /// margenes, pegada al canto de arriba.
    pub raya: Rect,
    escala: u32,
}

impl Compacta {
    /// Reparte `sitio`. Con `con_pasos`, anterior y siguiente a los lados del
    /// play (la musica con cola). Nada se invierte en una barra estrecha: los
    /// botones se ponen desde los cantos y el texto se queda lo que sobre,
    /// que puede ser cero.
    pub fn calcular(sitio: Rect, escala_por_cien: u32, con_pasos: bool) -> Compacta {
        Compacta::calcular_con(sitio, escala_por_cien, con_pasos, true)
    }

    /// Como [`Compacta::calcular`], con o sin el aspa.
    pub fn calcular_con(
        sitio: Rect,
        escala_por_cien: u32,
        con_pasos: bool,
        con_cerrar: bool,
    ) -> Compacta {
        let e = |v: u32| v * escala_por_cien / 100;
        let tarjeta = Rect {
            alto: sitio
                .alto
                .saturating_sub(e(AIRE_ABAJO))
                .max(1)
                .min(sitio.alto),
            ..sitio
        };
        let medio = tarjeta.y + tarjeta.alto as i32 / 2;
        let caja = |x: i32, ancho: u32, alto: u32| {
            let alto = alto.min(tarjeta.alto);
            Rect {
                x,
                y: medio - alto as i32 / 2,
                ancho,
                alto,
            }
        };
        let mut x = tarjeta.x + e(2) as i32;
        let anterior = con_pasos.then(|| {
            let r = caja(x, e(PASO), e(TOCAR));
            x = r.derecha();
            r
        });
        let tocar = caja(x, e(TOCAR), e(TOCAR));
        x = tocar.derecha();
        let siguiente = con_pasos.then(|| {
            let r = caja(x, e(PASO), e(TOCAR));
            x = r.derecha();
            r
        });
        let derecha = tarjeta.derecha() - e(2) as i32;
        let cerrar = con_cerrar.then(|| caja(derecha - e(BOTON) as i32, e(BOTON), e(BOTON)));
        let mas = caja(
            cerrar.map_or(derecha, |c| c.x) - e(BOTON) as i32,
            e(BOTON),
            e(BOTON),
        );
        let velocidad = caja(mas.x - e(VELOCIDAD) as i32, e(VELOCIDAD), e(BOTON));
        let x_texto = x + e(2) as i32;
        let texto = Rect {
            x: x_texto,
            y: tarjeta.y,
            ancho: (velocidad.x - e(4) as i32 - x_texto).max(0) as u32,
            alto: tarjeta.alto,
        };
        let margen = e(RAYA_MARGEN);
        let fina = ((RAYA_FINA * escala_por_cien as f32 / 100.0).round() as u32).max(1);
        let raya = Rect {
            x: tarjeta.x + margen as i32,
            y: tarjeta.y,
            ancho: tarjeta.ancho.saturating_sub(2 * margen),
            alto: fina.min(tarjeta.alto),
        };
        Compacta {
            sitio,
            tarjeta,
            anterior,
            tocar,
            siguiente,
            texto,
            velocidad,
            mas,
            cerrar,
            raya,
            escala: escala_por_cien,
        }
    }

    /// Los botones con su caja.
    pub fn botones(&self) -> Vec<(Boton, Rect)> {
        let mut v = Vec::with_capacity(6);
        if let Some(r) = self.anterior {
            v.push((Boton::Anterior, r));
        }
        v.push((Boton::Tocar, self.tocar));
        if let Some(r) = self.siguiente {
            v.push((Boton::Siguiente, r));
        }
        v.push((Boton::Velocidad, self.velocidad));
        v.push((Boton::Mas, self.mas));
        if let Some(r) = self.cerrar {
            v.push((Boton::Cerrar, r));
        }
        v
    }

    /// El boton bajo `p`, si hay alguno.
    pub fn boton_en(&self, p: Punto) -> Option<Boton> {
        self.botones()
            .into_iter()
            .find(|(_, r)| r.contiene(p))
            .map(|(b, _)| b)
    }

    /// **Si `p` agarra la raya**: en la zona de la raya ([`Compacta::agarre`])
    /// o dentro del sitio de la barra y fuera de los botones (cada boton se
    /// queda con su clic).
    pub fn agarra(&self, p: Punto) -> bool {
        self.agarre().contiene(p) || (self.sitio.contiene(p) && self.boton_en(p).is_none())
    }

    /// **La zona de la raya**: mas alta y algo mas ancha que lo pintado
    /// (`raya_de_audio::agarre`). Ahi un clic va al punto pinchado y el
    /// raton encima ensena el minuto; gana a los botones en su franja, que es
    /// el canto de arriba de la tarjeta, donde los botones no pintan nada.
    pub fn agarre(&self) -> Rect {
        crate::raya_de_audio::agarre(self.raya, self.escala)
    }

    /// **El gesto que empieza al pulsar en `p`**: en la raya, al punto
    /// pinchado ([`Gesto::en_la_raya`]); en el resto de la barra, el de
    /// siempre (un clic es play o pausa y arrastrar lleva lo movido).
    pub fn empezar(&self, p: Punto, posicion_ms: i64, duracion_ms: i64) -> Gesto {
        if self.agarre().contiene(p) {
            Gesto::en_la_raya(p, self.raya, posicion_ms, duracion_ms)
        } else {
            Gesto::empezar(p, posicion_ms)
        }
    }

    /// La raya con el raton encima: un poco mas gruesa que la fina (crece
    /// hacia arriba, como la de arrastrar).
    pub fn raya_sobre(&self) -> Rect {
        self.raya_de(crate::raya_de_audio::RAYA_SOBRE)
    }

    fn raya_de(&self, grueso: f32) -> Rect {
        let alto = ((grueso * self.escala as f32 / 100.0).round() as u32).max(self.raya.alto);
        let sube = alto.saturating_sub(self.raya.alto) as i32;
        Rect {
            y: self.raya.y - sube,
            alto,
            ..self.raya
        }
    }

    /// La raya con el grueso que toque: fina en reposo, ancha arrastrando.
    /// **Crece hacia arriba**, desde el canto de la tarjeta: no empuja nada
    /// ni tapa los mandos.
    pub fn raya_con(&self, arrastrando: bool) -> Rect {
        if !arrastrando {
            return self.raya;
        }
        self.raya_de(RAYA_ANCHA)
    }

    /// Lo lleno de `raya`, de 0 a 1.
    pub fn lleno(raya: Rect, f: f32) -> Rect {
        let f = if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
        Rect {
            ancho: (raya.ancho as f32 * f).round() as u32,
            ..raya
        }
    }

    /// **Una marca** en la fraccion `f`: una rayita de 2 que asoma 3 por
    /// encima de la raya (se ve tambien fina).
    pub fn marca(raya: Rect, f: f32, escala_por_cien: u32) -> Rect {
        let e = |v: u32| v * escala_por_cien / 100;
        let f = if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
        let grosor = e(2).max(1);
        let sobre = e(3);
        let x = raya.x + (raya.ancho as f32 * f).round() as i32 - grosor as i32 / 2;
        Rect {
            x,
            y: raya.y - sobre as i32,
            ancho: grosor,
            alto: raya.alto + sobre,
        }
    }

    /// **La burbuja del tiempo** mientras se arrastra: encima de la raya, por
    /// donde iria, y sin salirse de la barra por los lados.
    pub fn burbuja(&self, f: f32, raya: Rect) -> Rect {
        let e = |v: u32| v * self.escala / 100;
        let ancho = e(BURBUJA_ANCHO).min(self.sitio.ancho);
        let alto = e(22);
        let f = if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
        let centro = raya.x + (raya.ancho as f32 * f).round() as i32;
        let min = self.sitio.x;
        let max = (self.sitio.derecha() - ancho as i32).max(min);
        Rect {
            x: (centro - ancho as i32 / 2).clamp(min, max),
            y: raya.y - e(BURBUJA_SOBRE) as i32,
            ancho,
            alto,
        }
    }
}

/// **El gesto de la raya**: de pulsar a soltar. Un clic sin moverse es play o
/// pausa; lo que se va en horizontal arrastra la raya; lo que se va antes en
/// vertical no toca el audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gesto {
    desde: Punto,
    inicio_ms: i64,
    /// Empezo en la raya: va al punto del raton (no lo movido) en esta raya.
    raya: Option<Rect>,
    /// Ya decidido: arrastra la raya.
    horizontal: bool,
    /// Ya decidido: se fue en vertical y no es de la barra.
    vertical: bool,
    destino: Option<i64>,
}

/// Lo que pasa al soltar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinDelGesto {
    /// Un clic sin arrastrar: play o pausa.
    Toque,
    /// Ir a este punto, en ms.
    Ir(i64),
    /// Nada (se fue en vertical).
    Nada,
}

impl Gesto {
    /// Se pulso en `p` con el audio en `posicion_ms`.
    pub fn empezar(p: Punto, posicion_ms: i64) -> Gesto {
        Gesto {
            desde: p,
            inicio_ms: posicion_ms.max(0),
            raya: None,
            horizontal: false,
            vertical: false,
            destino: None,
        }
    }

    /// **Se pulso en la raya** `raya` (en `p`): ya es un arrastre, y va al
    /// minuto bajo el raton desde el primer momento. Soltar sin moverse va
    /// ahi; sin duracion todavia, soltar no hace nada.
    pub fn en_la_raya(p: Punto, raya: Rect, posicion_ms: i64, duracion_ms: i64) -> Gesto {
        Gesto {
            desde: p,
            inicio_ms: posicion_ms.max(0),
            raya: Some(raya),
            horizontal: true,
            vertical: false,
            destino: (duracion_ms > 0)
                .then(|| crate::raya_de_audio::ms_en_la_raya(p.x, raya, duracion_ms)),
        }
    }

    /// El raton en `p`. Con `ancho_px` (el de la barra) y `duracion_ms`,
    /// devuelve a donde se iria si se soltara ahora, si se esta arrastrando.
    pub fn mover(
        &mut self,
        p: Punto,
        holgura: i32,
        ancho_px: u32,
        duracion_ms: i64,
    ) -> Option<i64> {
        if let Some(raya) = self.raya {
            // En la raya se va a donde esta el raton, se mueva como se mueva.
            if duracion_ms > 0 {
                self.destino = Some(crate::raya_de_audio::ms_en_la_raya(p.x, raya, duracion_ms));
            }
            return self.destino;
        }
        if self.vertical {
            return None;
        }
        let (dx, dy) = (p.x - self.desde.x, p.y - self.desde.y);
        if !self.horizontal {
            if dx.abs() > holgura && dx.abs() > dy.abs() {
                self.horizontal = true;
            } else if dy.abs() > holgura {
                self.vertical = true;
                return None;
            }
        }
        if self.horizontal {
            self.destino = Some(destino(self.inicio_ms, dx, ancho_px, duracion_ms));
        }
        self.destino
    }

    /// A donde se iria ahora, si se arrastra.
    pub fn destino(&self) -> Option<i64> {
        self.destino.filter(|_| self.horizontal)
    }

    /// Si la raya va ancha (se esta arrastrando).
    pub fn arrastrando(&self) -> bool {
        self.horizontal
    }

    /// Si empezo en la raya ([`Gesto::en_la_raya`]): va al punto del raton.
    pub fn va_al_punto(&self) -> bool {
        self.raya.is_some()
    }

    /// Se solto.
    pub fn soltar(self) -> FinDelGesto {
        match (self.horizontal, self.vertical, self.destino) {
            (true, _, Some(ms)) => FinDelGesto::Ir(ms),
            (true, _, None) | (_, true, _) => FinDelGesto::Nada,
            (false, false, _) => FinDelGesto::Toque,
        }
    }
}

/// **La marca de antes** de `posicion_ms` (Android: la ultima que queda mas
/// de 1,5 s atras, para que pulsar otra vez no se quede en la misma).
pub fn marca_anterior(posicion_ms: i64, marcas: &[i64]) -> Option<i64> {
    marcas
        .iter()
        .copied()
        .filter(|m| *m < posicion_ms - 1_500)
        .max()
}

/// **La marca de despues** de `posicion_ms` (la primera a mas de 0,5 s).
pub fn marca_siguiente(posicion_ms: i64, marcas: &[i64]) -> Option<i64> {
    marcas
        .iter()
        .copied()
        .filter(|m| *m > posicion_ms + 500)
        .min()
}

/// **Lo que lleva el «⋮»**, en su orden (Android f53ee82d, 29-nov-2026:
/// «solo con "Cambiar por dónde suena", "Ir al mensaje" y "Abrir la letra o
/// el texto", con iconos»), y despues lo propio de la pantalla. Los ±10 s,
/// las velocidades, el bucle y el aleatorio salen del menu: los saltos se
/// hacen con la raya y la velocidad con su boton de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcion {
    /// Por donde suena (en el PC, la salida de sonido de Windows).
    Salida,
    IrAlMensaje,
    AbrirLaLetra,
    /// La `n`-esima de las de la pantalla.
    Propia(usize),
}

/// Lo que decide que lleva el «⋮».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelMenu {
    /// «Cambiar por dónde suena» (todo audio).
    pub salida: bool,
    pub ir_al_mensaje: bool,
    pub letra: bool,
    /// Cuantas opciones propias pone la pantalla.
    pub propias: usize,
}

impl Default for DelMenu {
    fn default() -> Self {
        DelMenu {
            salida: true,
            ir_al_mensaje: false,
            letra: false,
            propias: 0,
        }
    }
}

/// Las opciones del «⋮».
pub fn menu(m: &DelMenu) -> Vec<Opcion> {
    let mut v = Vec::new();
    if m.salida {
        v.push(Opcion::Salida);
    }
    if m.ir_al_mensaje {
        v.push(Opcion::IrAlMensaje);
    }
    if m.letra {
        v.push(Opcion::AbrirLaLetra);
    }
    v.extend((0..m.propias).map(Opcion::Propia));
    v
}

/// **La siguiente de la cola** desde `i` (`None`: lo que suena no esta en
/// ella) en una cola de `n`: tras la ultima, la primera; con `aleatorio`,
/// otra cualquiera que no sea la de ahora, elegida con `azar`. `None` sin
/// cola (menos de dos).
pub fn siguiente_en_la_cola(
    i: Option<usize>,
    n: usize,
    aleatorio: bool,
    azar: u64,
) -> Option<usize> {
    if n < 2 {
        return None;
    }
    if aleatorio {
        let j = (azar % (n as u64 - 1)) as usize;
        return Some(match i {
            Some(i) if j >= i => j + 1,
            _ => j,
        });
    }
    Some(match i {
        None => 0,
        Some(i) => (i + 1) % n,
    })
}

/// La anterior de `i`: antes de la primera, la ultima. `None` sin cola.
pub fn anterior_en_la_cola(i: Option<usize>, n: usize) -> Option<usize> {
    if n < 2 {
        return None;
    }
    Some(match i {
        None | Some(0) => n - 1,
        Some(i) => (i - 1).min(n - 1),
    })
}

/// Lo que se hace al acabar un audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlAcabar {
    /// El bucle: otra vez desde el principio.
    OtraVez,
    /// La siguiente de la cola.
    Siguiente,
    /// Al principio y en pausa, como siempre.
    Parar,
}

/// **Al acabar**: con el bucle, otra vez; con cola, la siguiente (con el
/// aleatorio siempre, sin el hasta la ultima); si no, se para.
pub fn al_acabar(repetir: bool, en_la_cola: Option<usize>, n: usize, aleatorio: bool) -> AlAcabar {
    if repetir {
        return AlAcabar::OtraVez;
    }
    let antes_de_la_ultima = en_la_cola.is_none_or(|i| i + 1 < n);
    if n > 1 && (aleatorio || antes_de_la_ultima) {
        AlAcabar::Siguiente
    } else {
        AlAcabar::Parar
    }
}

/// **Cuanto sube la pildora del agente para ir encima de la barra de lo
/// que suena** (Android `SitioDeLaPildora.ponerBarraDeSonido`, 29-nov-2026):
/// la barra va a todo el ancho y la pildora, que esta abajo a la izquierda,
/// se pone encima. `abajo` es donde acabaria la pildora (su canto de abajo),
/// `x`/`ancho` los suyos y `barra` la barra que suena, todo en el mismo
/// sistema de coordenadas. Devuelve el nuevo canto de abajo: `aire` por
/// encima de la barra si la pisaria; si no, el mismo.
pub fn techo_sobre_la_barra(x: i32, ancho: u32, abajo: i32, barra: Option<Rect>, aire: u32) -> i32 {
    let Some(b) = barra.filter(|b| b.ancho > 0 && b.alto > 0) else {
        return abajo;
    };
    let cruza_x = x < b.derecha() && b.x < x + ancho as i32;
    if cruza_x && abajo > b.y {
        abajo.min(b.y - aire as i32)
    } else {
        abajo
    }
}

/// **Lo que el historial tiene que dejar libre abajo** para que el ultimo
/// mensaje no quede debajo de la pildora (Android `SitioDeLaPildora.techoEn`):
/// cuanto sube la pildora por encima del canto de abajo de `historial`, con
/// `aire`. Cero si no lo pisa.
pub fn techo_de_la_pildora(historial: Rect, pildora: Option<Rect>, aire: u32) -> u32 {
    let Some(p) = pildora.filter(|p| p.ancho > 0 && p.alto > 0) else {
        return 0;
    };
    let cruza_x = p.x < historial.derecha() && historial.x < p.derecha();
    if !cruza_x || p.y >= historial.abajo() || p.abajo() <= historial.y {
        return 0;
    }
    (historial.abajo() - p.y + aire as i32).clamp(0, historial.alto as i32) as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sitio() -> Rect {
        Rect {
            x: 100,
            y: 500,
            ancho: 400,
            alto: ALTO,
        }
    }

    fn punto(x: i32, y: i32) -> Punto {
        Punto { x, y }
    }

    #[test]
    fn la_velocidad_de_un_toque_va_de_uno_a_uno_y_medio_a_dos_y_vuelve() {
        assert_eq!(siguiente_de_un_toque(1.0), 1.5);
        assert_eq!(siguiente_de_un_toque(1.5), 2.0);
        assert_eq!(siguiente_de_un_toque(2.0), 1.0);
        // Una del menu sube a la siguiente de un toque.
        assert_eq!(siguiente_de_un_toque(0.75), 1.0);
        assert_eq!(siguiente_de_un_toque(1.25), 1.5);
    }

    #[test]
    fn el_menu_ofrece_las_otras_velocidades_ordenadas_y_sin_la_de_ahora() {
        assert_eq!(velocidades_del_menu(1.0), vec![0.75, 1.25, 1.5, 2.0]);
        assert_eq!(velocidades_del_menu(2.0), vec![0.75, 1.0, 1.25, 1.5]);
    }

    #[test]
    fn el_arrastre_es_relativo_y_no_salta_al_punto_pinchado() {
        // La mitad del ancho es la mitad de lo que dura, empiece donde empiece.
        assert_eq!(destino(10_000, 200, 400, 100_000), 60_000);
        assert_eq!(destino(10_000, -200, 400, 100_000), 0);
        assert_eq!(destino(90_000, 200, 400, 100_000), 100_000);
        // Sin mover, donde iba.
        assert_eq!(destino(42_000, 0, 400, 100_000), 42_000);
        // Caso negativo: sin duracion o sin ancho no se inventa nada.
        assert_eq!(destino(5_000, 200, 400, 0), 5_000);
        assert_eq!(destino(5_000, 200, 0, 100_000), 5_000);
        assert_eq!(destino(-3, 0, 0, 0), 0);
    }

    #[test]
    fn un_clic_sin_mover_es_play_o_pausa() {
        let mut g = Gesto::empezar(punto(200, 520), 30_000);
        assert_eq!(g.mover(punto(202, 521), HOLGURA, 400, 100_000), None);
        assert!(!g.arrastrando());
        assert_eq!(g.soltar(), FinDelGesto::Toque);
    }

    #[test]
    fn arrastrar_en_horizontal_lleva_lo_movido_y_ensancha_la_raya() {
        let mut g = Gesto::empezar(punto(200, 520), 30_000);
        assert_eq!(
            g.mover(punto(300, 522), HOLGURA, 400, 100_000),
            Some(55_000)
        );
        assert!(g.arrastrando());
        assert_eq!(g.destino(), Some(55_000));
        // Vuelve hacia atras: cuenta desde donde se pulso.
        assert_eq!(g.mover(punto(100, 530), HOLGURA, 400, 100_000), Some(5_000));
        assert_eq!(g.soltar(), FinDelGesto::Ir(5_000));
    }

    #[test]
    fn lo_que_se_va_antes_en_vertical_no_toca_el_audio() {
        let mut g = Gesto::empezar(punto(200, 520), 30_000);
        assert_eq!(g.mover(punto(203, 500), HOLGURA, 400, 100_000), None);
        // Aunque luego se vaya en horizontal.
        assert_eq!(g.mover(punto(380, 500), HOLGURA, 400, 100_000), None);
        assert!(!g.arrastrando());
        assert_eq!(g.soltar(), FinDelGesto::Nada);
    }

    #[test]
    fn la_barra_reparte_play_texto_velocidad_mas_y_cerrar_sin_pisarse() {
        let b = Compacta::calcular(sitio(), 100, false);
        assert!(b.anterior.is_none() && b.siguiente.is_none());
        assert_eq!(b.tarjeta.alto, ALTO - AIRE_ABAJO);
        assert!(b.tocar.derecha() <= b.texto.x);
        assert!(b.texto.derecha() <= b.velocidad.x);
        assert!(b.velocidad.derecha() <= b.mas.x);
        let cerrar = b.cerrar.unwrap();
        assert!(b.mas.derecha() <= cerrar.x);
        assert!(cerrar.derecha() <= sitio().derecha());
        assert!(b.texto.ancho > 0);
        // Todos dentro de la tarjeta, de arriba abajo.
        for (_, r) in b.botones() {
            assert!(
                r.y >= b.tarjeta.y && r.abajo() <= b.tarjeta.abajo(),
                "{r:?}"
            );
        }
    }

    #[test]
    fn con_cola_anterior_y_siguiente_van_a_los_lados_del_play() {
        let b = Compacta::calcular(sitio(), 100, true);
        let (a, s) = (b.anterior.unwrap(), b.siguiente.unwrap());
        assert_eq!(a.derecha(), b.tocar.x);
        assert_eq!(b.tocar.derecha(), s.x);
        assert!(s.derecha() <= b.texto.x);
        assert_eq!(b.boton_en(punto(a.x + 2, a.y + 2)), Some(Boton::Anterior));
    }

    #[test]
    fn una_barra_estrecha_deja_el_texto_en_cero_y_no_da_la_vuelta() {
        let b = Compacta::calcular(
            Rect {
                ancho: 60,
                ..sitio()
            },
            100,
            true,
        );
        assert_eq!(b.texto.ancho, 0);
        assert_eq!(b.raya.ancho, 32);
    }

    #[test]
    fn agarrar_la_raya_es_fuera_de_los_botones() {
        let b = Compacta::calcular(sitio(), 100, false);
        assert!(b.agarra(punto(b.texto.x + 5, b.texto.y + 5)));
        // En los iconos de los botones, no (la franja de arriba de la
        // tarjeta es de la raya: ver `pinchar_en_la_raya_va_al_punto`).
        let centro = |r: Rect| punto(r.x + r.ancho as i32 / 2, r.y + r.alto as i32 / 2);
        assert!(!b.agarra(centro(b.tocar)));
        assert!(!b.agarra(punto(b.tocar.x + 5, b.tocar.y + 12)));
        let cerrar = b.cerrar.unwrap();
        assert!(!b.agarra(centro(cerrar)));
        // Caso negativo: fuera de la barra no agarra nada.
        assert!(!b.agarra(punto(sitio().x - 3, sitio().y + 5)));
    }

    #[test]
    fn pinchar_en_la_raya_va_al_punto_y_arrastrar_la_lleva_bajo_el_raton() {
        let b = Compacta::calcular(sitio(), 100, false);
        let r = b.raya;
        let z = b.agarre();
        assert!(z.alto >= crate::raya_de_audio::AGARRE_ALTO);
        // Un poco por encima de la raya pintada tambien la agarra.
        let mitad = punto(r.x + r.ancho as i32 / 2, r.y - 4);
        assert!(b.agarra(mitad));
        let mut g = b.empezar(mitad, 5_000, 60_000);
        assert!(g.arrastrando());
        assert_eq!(g.destino(), Some(30_000));
        // Va donde esta el raton, aunque se vaya en vertical.
        assert_eq!(
            g.mover(punto(r.x + r.ancho as i32 / 4, r.y + 80), 4, 400, 60_000),
            Some(15_000)
        );
        assert_eq!(
            g.mover(punto(r.x - 50, r.y), 4, 400, 60_000),
            Some(0),
            "fuera por la izquierda, el principio"
        );
        assert_eq!(g.soltar(), FinDelGesto::Ir(0));
        // Un clic quieto en la raya va al punto pinchado (no es play).
        let g = b.empezar(mitad, 5_000, 60_000);
        assert_eq!(g.soltar(), FinDelGesto::Ir(30_000));
        // Sin duracion todavia, no hace nada.
        let mut g = b.empezar(mitad, 0, 0);
        assert_eq!(g.mover(punto(r.x, r.y), 4, 400, 0), None);
        assert_eq!(g.soltar(), FinDelGesto::Nada);
        // En el texto, el gesto de siempre: un clic es play o pausa.
        let g = b.empezar(punto(b.texto.x + 5, b.texto.y + 20), 5_000, 60_000);
        assert!(!g.arrastrando());
        assert_eq!(g.soltar(), FinDelGesto::Toque);
    }

    #[test]
    fn con_el_raton_encima_la_raya_engorda_sin_llegar_a_la_de_arrastrar() {
        let b = Compacta::calcular(sitio(), 100, false);
        let sobre = b.raya_sobre();
        assert!(sobre.alto > b.raya.alto && sobre.alto < b.raya_con(true).alto);
        assert_eq!(sobre.abajo(), b.raya.abajo());
    }

    #[test]
    fn la_raya_es_fina_en_reposo_y_crece_hacia_arriba_al_arrastrar() {
        let b = Compacta::calcular(sitio(), 100, false);
        let fina = b.raya_con(false);
        let ancha = b.raya_con(true);
        assert_eq!(fina.alto, 3);
        assert_eq!(ancha.alto, 9);
        // El canto de abajo no se mueve: no empuja los mandos.
        assert_eq!(fina.abajo(), ancha.abajo());
        assert_eq!(fina.x, sitio().x + RAYA_MARGEN as i32);
        assert_eq!(Compacta::lleno(fina, 0.5).ancho, fina.ancho / 2);
        assert_eq!(Compacta::lleno(fina, 7.0).ancho, fina.ancho);
        assert_eq!(Compacta::lleno(fina, f32::NAN).ancho, 0);
    }

    #[test]
    fn las_marcas_asoman_encima_de_la_raya_en_su_sitio() {
        let b = Compacta::calcular(sitio(), 100, false);
        let m = Compacta::marca(b.raya, 0.5, 100);
        assert_eq!(m.x + 1, b.raya.x + b.raya.ancho as i32 / 2);
        assert!(m.y < b.raya.y);
        assert_eq!(m.abajo(), b.raya.abajo());
    }

    #[test]
    fn la_burbuja_va_por_donde_iria_sin_salirse() {
        let b = Compacta::calcular(sitio(), 100, false);
        let raya = b.raya_con(true);
        let medio = b.burbuja(0.5, raya);
        assert_eq!(
            medio.x + medio.ancho as i32 / 2,
            raya.x + raya.ancho as i32 / 2
        );
        assert!(medio.abajo() <= raya.y);
        assert_eq!(b.burbuja(0.0, raya).x, sitio().x);
        assert_eq!(b.burbuja(1.0, raya).derecha(), sitio().derecha());
    }

    #[test]
    fn sin_aspa_el_menu_se_pega_al_canto() {
        let b = Compacta::calcular_con(sitio(), 100, false, false);
        assert!(b.cerrar.is_none());
        assert_eq!(b.mas.derecha(), sitio().derecha() - 2);
        assert!(!b.botones().iter().any(|(x, _)| *x == Boton::Cerrar));
    }

    #[test]
    fn las_marcas_de_antes_y_de_despues_no_se_quedan_en_la_misma() {
        let marcas = [10_000, 30_000, 60_000];
        assert_eq!(marca_siguiente(10_000, &marcas), Some(30_000));
        assert_eq!(marca_anterior(30_000, &marcas), Some(10_000));
        // Recien pasada una marca, «anterior» va a la de antes de ella.
        assert_eq!(marca_anterior(31_000, &marcas), Some(10_000));
        assert_eq!(marca_anterior(32_000, &marcas), Some(30_000));
        // Caso negativo: antes de la primera y tras la ultima, nada.
        assert_eq!(marca_anterior(5_000, &marcas), None);
        assert_eq!(marca_siguiente(60_000, &marcas), None);
        assert_eq!(marca_siguiente(0, &[]), None);
    }

    #[test]
    fn el_menu_solo_lleva_la_salida_ir_al_mensaje_la_letra_y_lo_de_cada_sitio() {
        let m = menu(&DelMenu {
            ir_al_mensaje: true,
            letra: true,
            propias: 2,
            ..DelMenu::default()
        });
        assert_eq!(
            m,
            vec![
                Opcion::Salida,
                Opcion::IrAlMensaje,
                Opcion::AbrirLaLetra,
                Opcion::Propia(0),
                Opcion::Propia(1),
            ]
        );
        // Sin mensaje ni letra (Estudiar la clase), la salida y lo suyo.
        let clase = menu(&DelMenu {
            propias: 1,
            ..DelMenu::default()
        });
        assert_eq!(clase, vec![Opcion::Salida, Opcion::Propia(0)]);
    }

    #[test]
    fn la_cola_da_la_vuelta_y_el_aleatorio_no_repite_la_de_ahora() {
        assert_eq!(siguiente_en_la_cola(Some(0), 3, false, 0), Some(1));
        assert_eq!(siguiente_en_la_cola(Some(2), 3, false, 0), Some(0));
        assert_eq!(siguiente_en_la_cola(None, 3, false, 0), Some(0));
        for azar in 0..20 {
            let j = siguiente_en_la_cola(Some(1), 3, true, azar).unwrap();
            assert!(j != 1 && j < 3, "{j}");
        }
        assert_eq!(anterior_en_la_cola(Some(0), 3), Some(2));
        assert_eq!(anterior_en_la_cola(Some(2), 3), Some(1));
        // Caso negativo: un audio suelto no tiene cola.
        assert_eq!(siguiente_en_la_cola(Some(0), 1, false, 0), None);
        assert_eq!(anterior_en_la_cola(Some(0), 1), None);
    }

    #[test]
    fn al_acabar_el_bucle_repite_la_cola_sigue_y_lo_suelto_para() {
        assert_eq!(al_acabar(true, None, 0, false), AlAcabar::OtraVez);
        assert_eq!(al_acabar(false, Some(0), 3, false), AlAcabar::Siguiente);
        assert_eq!(al_acabar(false, Some(2), 3, false), AlAcabar::Parar);
        assert_eq!(al_acabar(false, Some(2), 3, true), AlAcabar::Siguiente);
        assert_eq!(al_acabar(false, None, 1, false), AlAcabar::Parar);
    }

    #[test]
    fn la_pildora_sube_encima_de_la_barra_entera_solo_si_la_pisa() {
        // La barra a todo el ancho, de 100 a 500, abajo.
        let barra = sitio();
        // La pildora abajo a la izquierda acabaria a 560: sube a 8 por
        // encima de la barra.
        assert_eq!(
            techo_sobre_la_barra(90, 40, 560, Some(barra), 8),
            barra.y - 8
        );
        // Ya encima, se queda.
        assert_eq!(techo_sobre_la_barra(90, 40, 400, Some(barra), 8), 400);
        // A un lado, o sin barra, tampoco se mueve.
        assert_eq!(techo_sobre_la_barra(600, 40, 560, Some(barra), 8), 560);
        assert_eq!(techo_sobre_la_barra(90, 40, 560, None, 8), 560);
    }

    #[test]
    fn el_historial_deja_libre_lo_que_sube_la_pildora() {
        let historial = Rect {
            x: 0,
            y: 60,
            ancho: 600,
            alto: 440,
        };
        let pildora = Rect {
            x: 8,
            y: 400,
            ancho: 40,
            alto: 164,
        };
        assert_eq!(techo_de_la_pildora(historial, Some(pildora), 8), 108);
        // Debajo del historial, o a un lado, no pide nada.
        let abajo = Rect { y: 520, ..pildora };
        assert_eq!(techo_de_la_pildora(historial, Some(abajo), 8), 0);
        let al_lado = Rect { x: 700, ..pildora };
        assert_eq!(techo_de_la_pildora(historial, Some(al_lado), 8), 0);
        assert_eq!(techo_de_la_pildora(historial, None, 8), 0);
    }
}
