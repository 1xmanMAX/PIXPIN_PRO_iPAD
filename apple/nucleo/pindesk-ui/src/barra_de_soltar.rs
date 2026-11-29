//! **La barra de soltar** (22-nov-2026, el dueno: «que la ventana flotante
//! salga deslizandose por el lado de la pantalla, una barra lateral delgada
//! como la nueva de Telegram en el movil, con TODOS los cuadernos y TODAS las
//! clases grabadas, para soltar directamente en el que quiera»).
//!
//! Lo puro de la barra que sale del borde de la pantalla mientras se
//! arrastra algo del chat (una burbuja, ficheros del Explorador): de que
//! lado sale, su marco (todo el alto del area de trabajo), donde cae cada
//! fila (arriba lo fijo, «＋ Cuaderno nuevo»; debajo, por secciones,
//! Cuadernos, Clases grabadas y Reuniones), que fila hay bajo el cursor, el
//! desplazamiento solo al acercarse arriba o abajo, la entrada deslizandose
//! (y la salida, reversible a medias) y el «pop» de la fila de debajo.
//!
//! **Tambien es el panel lateral del chat** (25-nov-2026, como Android
//! 0.256, `pindesk_ui::panel_del_chat`): abierta a mano desde su boton de la
//! cabecera del chat lleva arriba el buscador y los botones de cerrar y de
//! fijar ([`Opciones`]), y las secciones vacias salen con una fila que lo
//! dice. Arrastrando, lo de siempre: lo fijo y, por secciones, Chats,
//! Cuadernos, Clases grabadas y Reuniones.
//!
//! Quien pinta y quien suelta es la app (`ventana_chat::barra_de_soltar`);
//! aqui solo cuentas, para probarlas sin ventana. Todo en pixeles de la
//! ventana de la barra salvo [`elegir_lado`], [`marco_de_la_ventana`] y
//! [`hacia_la_barra`], que van en los del escritorio.

use pindesk_geom::{Punto, Rect};

/// Lo ancho del panel, en pixeles logicos (como un panel de Telegram).
pub const ANCHO_LOGICO: u32 = 300;
/// Lo que se deja al lado de dentro para la sombra (transparente).
pub const SOMBRA_LOGICA: u32 = 22;
/// El margen de dentro del panel.
const MARGEN: u32 = 10;
/// La cabecera: el titulo («Suelta en un cuaderno · Esc cancela»).
const CABEZA: u32 = 44;
/// Una fila fija de arriba («＋ Cuaderno nuevo»).
const FILA_FIJA: u32 = 44;
/// El titulo de una seccion.
const SECCION: u32 = 30;
/// Una fila de cuaderno o clase: el sello, el nombre y lo que lleva.
const FILA: u32 = 60;
/// Lo que separa dos filas.
const HUECO: u32 = 4;
/// La caja de buscar del panel abierto a mano.
const BUSCADOR: u32 = 40;
/// La fila que dice que una seccion esta vacia.
const FILA_VACIA: u32 = 36;
/// Un boton de la cabecera (cerrar, fijar).
const BOTON: u32 = 34;
/// Lo que baja la lista cada muesca de la rueda (120 de Windows).
const PASO_RUEDA: i32 = 72;
/// Lo que separa lo fijo de la lista.
const SEPARACION: u32 = 10;
/// Lo alto de la franja de arriba y de abajo de la lista que la desplaza
/// sola al pasar con lo arrastrado.
const ZONA_AUTO: u32 = 56;
/// La velocidad del desplazamiento solo, en pixeles logicos por segundo:
/// al entrar en la franja y en su borde (o fuera de la lista).
const AUTO_MIN: f32 = 90.0;
const AUTO_MAX: f32 = 1400.0;
/// Lo que tarda en entrar y en irse, entera.
pub const ENTRAR_MS: u64 = 220;
pub const SALIR_MS: u64 = 170;
/// Lo que dura el «pop» de la fila que pasa a estar debajo.
pub const POP_MS: u64 = 220;
/// Cuanto crece la fila en lo mas alto del pop.
const POP_AMPLITUD: f32 = 0.045;

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien / 100
}

/// De que lado de la pantalla sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// **El lado con mas sitio** al lado de la ventana del chat, dentro del
/// area de trabajo de su monitor; a igualdad (o maximizada), la derecha.
pub fn elegir_lado(trabajo: Rect, chat: Rect) -> Lado {
    let a_la_derecha = trabajo.derecha() - chat.derecha();
    let a_la_izquierda = chat.x - trabajo.x;
    if a_la_izquierda > a_la_derecha {
        Lado::Izquierda
    } else {
        Lado::Derecha
    }
}

/// **El marco de la ventana de la barra**, pegada al borde `lado` del area
/// de trabajo y con todo su alto: el panel y, al lado de dentro, el sitio de
/// su sombra.
pub fn marco_de_la_ventana(trabajo: Rect, lado: Lado, escala_por_cien: u32) -> Rect {
    let ancho = e(ANCHO_LOGICO + SOMBRA_LOGICA, escala_por_cien).min(trabajo.ancho);
    let x = match lado {
        Lado::Derecha => trabajo.derecha() - ancho as i32,
        Lado::Izquierda => trabajo.x,
    };
    Rect {
        x,
        y: trabajo.y,
        ancho,
        alto: trabajo.alto,
    }
}

/// **Si `p` va de camino a la barra** (en el escritorio): dentro de ella o
/// en la franja entre el borde del chat y la barra. Mientras se ve, sacar
/// una burbuja del chat hacia ese lado no la exporta a otro programa
/// (`DoDragDrop`): va a la barra. Por los otros lados, como siempre.
pub fn hacia_la_barra(p: Punto, chat: Rect, barra: Rect) -> bool {
    if barra.contiene(p) {
        return true;
    }
    if p.y < barra.y || p.y >= barra.abajo() {
        return false;
    }
    if barra.x >= chat.derecha() {
        p.x >= chat.derecha() && p.x < barra.x
    } else if barra.derecha() <= chat.x {
        p.x >= barra.derecha() && p.x < chat.x
    } else {
        false
    }
}

/// Lo que es cada caja de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puesto {
    /// El titulo de la seccion `n` (de las que se pasaron, vacias incluidas).
    Seccion(usize),
    /// El destino `k`, numerado como los paso quien llama: primero los
    /// fijos y luego los de cada seccion, en orden.
    Destino(usize),
    /// La fila que dice que la seccion `n` no tiene nada (solo con
    /// [`Opciones::vacias`]).
    Vacia(usize),
}

/// **Como se arma**: la barra de soltar (lo de siempre, `default`) o el
/// panel abierto a mano.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Opciones {
    /// La caja de buscar, bajo la cabecera.
    pub buscador: bool,
    /// Cuantos botones lleva la cabecera, de fuera hacia dentro (cerrar,
    /// fijar).
    pub botones: usize,
    /// Las secciones vacias salen: su titulo y una fila que lo dice.
    pub vacias: bool,
}

/// **Donde cae cada cosa** en la ventana de la barra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disposicion {
    pub lado: Lado,
    /// El panel, sin la sombra.
    pub panel: Rect,
    /// La cabecera con el titulo (sin sus botones).
    pub cabeza: Rect,
    /// Los botones de la cabecera, del borde de fuera hacia dentro.
    pub botones: Vec<Rect>,
    /// La caja de buscar, si la lleva.
    pub buscador: Option<Rect>,
    /// Las filas fijas de arriba (los destinos `0..fijos.len()`).
    pub fijos: Vec<Rect>,
    /// La parte que se desplaza.
    pub lista: Rect,
    /// Lo de la lista, con `y` desde lo alto del contenido (sin desplazar).
    pub contenido: Vec<(Rect, Puesto)>,
    pub alto_contenido: i32,
    escala: u32,
}

impl Disposicion {
    /// Para una ventana de `ancho`×`alto` (la de [`marco_de_la_ventana`]),
    /// `fijos` filas fijas arriba y `secciones[n]` destinos en la seccion
    /// `n`. Una seccion vacia no sale (ni su titulo).
    pub fn nueva(
        ancho: u32,
        alto: u32,
        lado: Lado,
        escala_por_cien: u32,
        fijos: usize,
        secciones: &[usize],
    ) -> Disposicion {
        Self::con(
            ancho,
            alto,
            lado,
            escala_por_cien,
            Opciones::default(),
            fijos,
            secciones,
        )
    }

    /// [`Self::nueva`] con sus [`Opciones`]: el buscador y los botones de
    /// la cabecera del panel, y las secciones vacias a la vista.
    pub fn con(
        ancho: u32,
        alto: u32,
        lado: Lado,
        escala_por_cien: u32,
        opciones: Opciones,
        fijos: usize,
        secciones: &[usize],
    ) -> Disposicion {
        let s = |v: u32| e(v, escala_por_cien);
        let sombra = s(SOMBRA_LOGICA).min(ancho);
        let panel = Rect {
            x: match lado {
                Lado::Derecha => sombra as i32,
                Lado::Izquierda => 0,
            },
            y: 0,
            ancho: ancho - sombra,
            alto,
        };
        let margen = s(MARGEN) as i32;
        let x = panel.x + margen;
        let w = panel.ancho.saturating_sub(2 * s(MARGEN));
        let mut cabeza = Rect {
            x,
            y: margen,
            ancho: w,
            alto: s(CABEZA),
        };
        // Los botones, del borde de la pantalla hacia dentro: el de cerrar,
        // lo mas a mano del borde de fuera.
        let lado_boton = s(BOTON).min(cabeza.alto);
        let botones: Vec<Rect> = (0..opciones.botones)
            .map(|k| {
                let k = k as i32 + 1;
                let bx = match lado {
                    Lado::Derecha => cabeza.derecha() - k * lado_boton as i32,
                    Lado::Izquierda => cabeza.x + (k - 1) * lado_boton as i32,
                };
                Rect {
                    x: bx,
                    y: cabeza.y + (cabeza.alto as i32 - lado_boton as i32) / 2,
                    ancho: lado_boton,
                    alto: lado_boton,
                }
            })
            .collect();
        let ocupado = (lado_boton * opciones.botones as u32).min(cabeza.ancho);
        cabeza.ancho -= ocupado;
        if lado == Lado::Izquierda {
            cabeza.x += ocupado as i32;
        }
        let mut y = cabeza.abajo();
        let buscador = opciones.buscador.then(|| {
            let r = Rect {
                x,
                y,
                ancho: w,
                alto: s(BUSCADOR),
            };
            y += (s(BUSCADOR) + s(SEPARACION)) as i32;
            r
        });
        let fijos: Vec<Rect> = (0..fijos)
            .map(|_| {
                let r = Rect {
                    x,
                    y,
                    ancho: w,
                    alto: s(FILA_FIJA),
                };
                y += (s(FILA_FIJA) + s(HUECO)) as i32;
                r
            })
            .collect();
        y += s(SEPARACION) as i32;
        let lista = Rect {
            x,
            y,
            ancho: w,
            alto: (alto as i32 - margen - y).max(0) as u32,
        };
        let mut contenido = Vec::new();
        let mut k = fijos.len();
        let mut cy = 0i32;
        for (n, &cuantos) in secciones.iter().enumerate() {
            if cuantos == 0 && !opciones.vacias {
                continue;
            }
            contenido.push((
                Rect {
                    x,
                    y: cy,
                    ancho: w,
                    alto: s(SECCION),
                },
                Puesto::Seccion(n),
            ));
            cy += s(SECCION) as i32;
            if cuantos == 0 {
                contenido.push((
                    Rect {
                        x,
                        y: cy,
                        ancho: w,
                        alto: s(FILA_VACIA),
                    },
                    Puesto::Vacia(n),
                ));
                cy += (s(FILA_VACIA) + s(HUECO)) as i32;
            }
            for _ in 0..cuantos {
                contenido.push((
                    Rect {
                        x,
                        y: cy,
                        ancho: w,
                        alto: s(FILA),
                    },
                    Puesto::Destino(k),
                ));
                k += 1;
                cy += (s(FILA) + s(HUECO)) as i32;
            }
            cy += s(HUECO) as i32;
        }
        Disposicion {
            lado,
            panel,
            cabeza,
            botones,
            buscador,
            fijos,
            lista,
            contenido,
            alto_contenido: cy,
            escala: escala_por_cien,
        }
    }

    /// El boton de la cabecera bajo `p` (su numero en [`Self::botones`]).
    pub fn boton_en(&self, p: Punto) -> Option<usize> {
        self.botones.iter().position(|r| r.contiene(p))
    }

    /// Si `p` cae en la caja de buscar.
    pub fn en_el_buscador(&self, p: Punto) -> bool {
        self.buscador.is_some_and(|r| r.contiene(p))
    }

    /// **La lista tras una vuelta de la rueda** (`delta`, 120 por muesca
    /// y positivo hacia arriba), sin salirse.
    pub fn con_rueda(&self, scroll: i32, delta: i32) -> i32 {
        let paso = PASO_RUEDA * self.escala as i32 / 100;
        (scroll - delta * paso / 120).clamp(0, self.scroll_maximo())
    }

    /// Lo mas que se puede bajar la lista.
    pub fn scroll_maximo(&self) -> i32 {
        (self.alto_contenido - self.lista.alto as i32).max(0)
    }

    /// Una caja del contenido donde se ve en la ventana con `scroll`.
    pub fn a_la_ventana(&self, caja: Rect, scroll: i32) -> Rect {
        Rect {
            y: caja.y + self.lista.y - scroll,
            ..caja
        }
    }

    /// **El destino bajo `p`** (en la ventana): una fila fija o una de la
    /// lista que se ve (lo tapado por el borde de la lista no cuenta). Un
    /// titulo de seccion o el hueco entre dos no es ninguno.
    pub fn destino_en(&self, p: Punto, scroll: i32) -> Option<usize> {
        if let Some(k) = self.fijos.iter().position(|r| r.contiene(p)) {
            return Some(k);
        }
        if !self.lista.contiene(p) {
            return None;
        }
        self.contenido.iter().find_map(|(r, que)| match que {
            Puesto::Destino(k) if self.a_la_ventana(*r, scroll).contiene(p) => Some(*k),
            _ => None,
        })
    }

    /// Las cajas de la lista que se ven con `scroll`, ya en la ventana.
    pub fn a_la_vista(&self, scroll: i32) -> impl Iterator<Item = (Rect, Puesto)> + '_ {
        self.contenido.iter().filter_map(move |(r, que)| {
            let v = self.a_la_ventana(*r, scroll);
            (v.abajo() > self.lista.y && v.y < self.lista.abajo()).then_some((v, *que))
        })
    }

    /// **La velocidad del desplazamiento solo** con lo arrastrado en `p`
    /// (en la ventana), en pixeles por segundo: negativa hacia arriba. Solo
    /// con el cursor a lo ancho del panel y en la franja de arriba o de
    /// abajo de la lista (o pasada); mas rapido cuanto mas al borde. Cero si
    /// la lista ya no puede ir hacia alli.
    pub fn velocidad(&self, p: Punto, scroll: i32) -> f32 {
        if p.x < self.lista.x || p.x >= self.lista.derecha() || self.scroll_maximo() == 0 {
            return 0.0;
        }
        let zona = (e(ZONA_AUTO, self.escala) as i32).min(self.lista.alto as i32 / 3);
        if zona <= 0 {
            return 0.0;
        }
        let escala = self.escala as f32 / 100.0;
        let rapidez = |hondo: i32| {
            let d = (hondo as f32 / zona as f32).clamp(0.0, 1.0);
            (AUTO_MIN + (AUTO_MAX - AUTO_MIN) * d * d) * escala
        };
        let arriba = self.lista.y + zona;
        let abajo = self.lista.abajo() - zona;
        // Arriba, solo la franja de dentro: pasar por lo fijo de encima
        // («＋ Cuaderno nuevo») no la mueve. Abajo, tambien lo de debajo de
        // la lista (el margen, el borde de la pantalla).
        if p.y < arriba && p.y >= self.lista.y && scroll > 0 {
            -rapidez(arriba - p.y)
        } else if p.y >= abajo && scroll < self.scroll_maximo() {
            rapidez(p.y - abajo)
        } else {
            0.0
        }
    }
}

/// **El desplazamiento tras `ms`** a `velocidad` (pixeles por segundo), sin
/// salirse de `0..=maximo`.
pub fn avanzar(scroll: i32, velocidad: f32, ms: u64, maximo: i32) -> i32 {
    let paso = (velocidad * ms as f32 / 1000.0).round() as i32;
    // Un paso lento en un fotograma corto no puede quedarse en cero.
    let paso = if paso == 0 && velocidad != 0.0 {
        velocidad.signum() as i32
    } else {
        paso
    };
    (scroll + paso).clamp(0, maximo.max(0))
}

/// **La entrada y la salida deslizandose** desde el borde: reversible a
/// medias (soltar enseguida la devuelve desde donde iba, sin saltos).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Deslizamiento {
    entrando: bool,
    /// Lo que iba (0 fuera, 1 dentro, lineal) cuando se cambio de sentido.
    partida: f32,
    desde_ms: u64,
}

impl Deslizamiento {
    fn lineal(&self, ahora_ms: u64) -> f32 {
        let pasado = ahora_ms.saturating_sub(self.desde_ms) as f32;
        if self.entrando {
            (self.partida + pasado / ENTRAR_MS as f32).min(1.0)
        } else {
            (self.partida - pasado / SALIR_MS as f32).max(0.0)
        }
    }

    /// Que entre (si no lo estaba haciendo). Sin `animar` (las animaciones
    /// de Windows quitadas), del todo y ya.
    pub fn entrar(&mut self, ahora_ms: u64, animar: bool) {
        if self.entrando {
            return;
        }
        let p = if animar { self.lineal(ahora_ms) } else { 1.0 };
        *self = Deslizamiento {
            entrando: true,
            partida: p,
            desde_ms: ahora_ms,
        };
    }

    /// Que se vaya.
    pub fn salir(&mut self, ahora_ms: u64, animar: bool) {
        if !self.entrando {
            return;
        }
        let p = if animar { self.lineal(ahora_ms) } else { 0.0 };
        *self = Deslizamiento {
            entrando: false,
            partida: p,
            desde_ms: ahora_ms,
        };
    }

    pub fn entrando(&self) -> bool {
        self.entrando
    }

    /// Lo que se ve de ella, de 0 a 1, ya con su curva (sale rapido y
    /// frena al llegar; al irse, arranca suave y acelera).
    pub fn progreso(&self, ahora_ms: u64) -> f32 {
        let t = self.lineal(ahora_ms);
        1.0 - (1.0 - t).powi(3)
    }

    /// Si ya llego a donde iba (dentro del todo o fuera del todo).
    pub fn quieto(&self, ahora_ms: u64) -> bool {
        let t = self.lineal(ahora_ms);
        if self.entrando { t >= 1.0 } else { t <= 0.0 }
    }

    /// Si hay algo que ensenar (entrando, o yendose todavia).
    pub fn se_ve(&self, ahora_ms: u64) -> bool {
        self.entrando || self.lineal(ahora_ms) > 0.0
    }
}

/// **Cuanto se corre el panel hacia fuera** con `progreso`, en pixeles: a
/// la derecha positivo, a la izquierda negativo. `ancho`, el de la ventana.
pub fn corrimiento(lado: Lado, ancho: u32, progreso: f32) -> f32 {
    let fuera = (1.0 - progreso.clamp(0.0, 1.0)) * ancho as f32;
    match lado {
        Lado::Derecha => fuera,
        Lado::Izquierda => -fuera,
    }
}

/// **El «pop» de la fila que acaba de quedar debajo**: su escala `ms`
/// despues (1 antes y despues; un poco mas grande a medio camino).
pub fn pop(ms: u64) -> f32 {
    if ms >= POP_MS {
        return 1.0;
    }
    let t = ms as f32 / POP_MS as f32;
    1.0 + POP_AMPLITUD * (std::f32::consts::PI * t).sin()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(x: i32, y: i32, ancho: u32, alto: u32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    const TRABAJO: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    #[test]
    fn sale_del_lado_con_mas_sitio_y_a_igualdad_por_la_derecha() {
        assert_eq!(
            elegir_lado(TRABAJO, r(1200, 100, 600, 800)),
            Lado::Izquierda
        );
        assert_eq!(elegir_lado(TRABAJO, r(100, 100, 600, 800)), Lado::Derecha);
        // Maximizada: ningun sitio a ningun lado.
        assert_eq!(elegir_lado(TRABAJO, TRABAJO), Lado::Derecha);
        // En un segundo monitor a la izquierda (x negativas).
        let otro = r(-1920, 0, 1920, 1040);
        assert_eq!(elegir_lado(otro, r(-700, 0, 600, 800)), Lado::Izquierda);
    }

    #[test]
    fn el_marco_va_pegado_al_borde_con_todo_el_alto() {
        let m = marco_de_la_ventana(TRABAJO, Lado::Derecha, 100);
        assert_eq!(m.derecha(), 1920);
        assert_eq!((m.y, m.alto), (0, 1040));
        assert_eq!(m.ancho, ANCHO_LOGICO + SOMBRA_LOGICA);
        let m = marco_de_la_ventana(TRABAJO, Lado::Izquierda, 150);
        assert_eq!(m.x, 0);
        assert_eq!(m.ancho, (ANCHO_LOGICO + SOMBRA_LOGICA) * 3 / 2);
        // En una pantalla ridicula no se sale de ella.
        let chica = r(0, 0, 200, 300);
        assert_eq!(marco_de_la_ventana(chica, Lado::Derecha, 100).ancho, 200);
    }

    #[test]
    fn de_camino_a_la_barra_solo_por_su_lado() {
        let chat = r(300, 100, 800, 700);
        let barra = marco_de_la_ventana(TRABAJO, Lado::Derecha, 100);
        // En la barra y en la franja de en medio.
        assert!(hacia_la_barra(Punto { x: 1800, y: 500 }, chat, barra));
        assert!(hacia_la_barra(Punto { x: 1300, y: 50 }, chat, barra));
        // Por arriba, por abajo del area o por la izquierda: exportar.
        assert!(!hacia_la_barra(Punto { x: 600, y: 50 }, chat, barra));
        assert!(!hacia_la_barra(Punto { x: 200, y: 500 }, chat, barra));
        assert!(!hacia_la_barra(Punto { x: 1300, y: 1100 }, chat, barra));
        // A la izquierda, al reves.
        let chat = r(1100, 100, 800, 700);
        let barra = marco_de_la_ventana(TRABAJO, Lado::Izquierda, 100);
        assert!(hacia_la_barra(Punto { x: 600, y: 500 }, chat, barra));
        assert!(!hacia_la_barra(Punto { x: 1910, y: 500 }, chat, barra));
        // Encima del chat (maximizado): solo la barra misma.
        let barra = marco_de_la_ventana(TRABAJO, Lado::Derecha, 100);
        assert!(!hacia_la_barra(Punto { x: 1000, y: 500 }, TRABAJO, barra));
        assert!(hacia_la_barra(Punto { x: 1900, y: 500 }, TRABAJO, barra));
    }

    fn disposicion() -> Disposicion {
        // Un fijo («＋ Cuaderno nuevo»), 20 cuadernos, ninguna clase, 3
        // reuniones.
        Disposicion::nueva(
            ANCHO_LOGICO + SOMBRA_LOGICA,
            800,
            Lado::Derecha,
            100,
            1,
            &[20, 0, 3],
        )
    }

    #[test]
    fn lo_fijo_arriba_y_las_secciones_vacias_no_salen() {
        let d = disposicion();
        // La sombra queda al lado de dentro (a la izquierda).
        assert_eq!(d.panel.x, SOMBRA_LOGICA as i32);
        assert_eq!(d.fijos.len(), 1);
        assert!(d.fijos[0].y >= d.cabeza.abajo());
        assert!(d.lista.y > d.fijos[0].abajo());
        let secciones: Vec<_> = d
            .contenido
            .iter()
            .filter_map(|(_, p)| match p {
                Puesto::Seccion(n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(secciones, vec![0, 2]);
        let destinos: Vec<_> = d
            .contenido
            .iter()
            .filter_map(|(_, p)| match p {
                Puesto::Destino(k) => Some(*k),
                _ => None,
            })
            .collect();
        // Numerados detras de los fijos, en su orden.
        assert_eq!(destinos, (1..24).collect::<Vec<_>>());
        assert!(d.scroll_maximo() > 0);
        // A la izquierda, la sombra va a la derecha.
        let i = Disposicion::nueva(322, 800, Lado::Izquierda, 100, 1, &[1]);
        assert_eq!(i.panel.x, 0);
        assert_eq!(i.panel.ancho, 300);
    }

    #[test]
    fn el_destino_bajo_el_cursor_con_y_sin_desplazar() {
        let d = disposicion();
        let centro = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        assert_eq!(d.destino_en(centro(d.fijos[0]), 0), Some(0));
        // El titulo de la seccion no es un destino; la primera fila, si.
        let (titulo, _) = d.contenido[0];
        assert_eq!(d.destino_en(centro(d.a_la_ventana(titulo, 0)), 0), None);
        let (fila, que) = d.contenido[1];
        assert_eq!(que, Puesto::Destino(1));
        assert_eq!(d.destino_en(centro(d.a_la_ventana(fila, 0)), 0), Some(1));
        // Desplazada una fila entera, en el mismo sitio esta la siguiente.
        let paso = (FILA + HUECO) as i32;
        assert_eq!(d.destino_en(centro(d.a_la_ventana(fila, 0)), paso), Some(2));
        // Una fila tapada por lo fijo (desplazada hacia arriba) no cuenta:
        // lo de encima de la lista es el fijo o nada.
        let tapado = Punto {
            x: d.lista.x + 5,
            y: d.lista.y - 2,
        };
        assert_eq!(d.destino_en(tapado, 600), None);
        // Fuera del panel (en la sombra), nada.
        assert_eq!(d.destino_en(Punto { x: 3, y: 400 }, 0), None);
        // Lo que se ve: nada por encima ni por debajo de la lista.
        assert!(
            d.a_la_vista(200)
                .all(|(r, _)| r.abajo() > d.lista.y && r.y < d.lista.abajo())
        );
    }

    #[test]
    fn se_desplaza_sola_cerca_de_arriba_y_de_abajo() {
        let d = disposicion();
        let x = d.lista.x + 20;
        let max = d.scroll_maximo();
        // En medio, quieta.
        let medio = Punto {
            x,
            y: d.lista.y + d.lista.alto as i32 / 2,
        };
        assert_eq!(d.velocidad(medio, 100), 0.0);
        // Abajo, hacia abajo; mas rapido cuanto mas al borde.
        let cerca = Punto {
            x,
            y: d.lista.abajo() - ZONA_AUTO as i32 + 5,
        };
        let borde = Punto {
            x,
            y: d.lista.abajo() - 1,
        };
        let v1 = d.velocidad(cerca, 0);
        let v2 = d.velocidad(borde, 0);
        assert!(v1 > 0.0 && v2 > v1);
        // Ya abajo del todo, no.
        assert_eq!(d.velocidad(borde, max), 0.0);
        // Arriba, hacia arriba, y solo si se puede.
        let arriba = Punto {
            x,
            y: d.lista.y + 3,
        };
        assert!(d.velocidad(arriba, 50) < 0.0);
        assert_eq!(d.velocidad(arriba, 0), 0.0);
        // Fuera del panel a lo ancho, nada.
        assert_eq!(d.velocidad(Punto { x: 2, y: borde.y }, 0), 0.0);
        // Sin nada que desplazar, nada.
        let corta = Disposicion::nueva(322, 800, Lado::Derecha, 100, 1, &[2]);
        assert_eq!(corta.velocidad(borde, 0), 0.0);
    }

    /// El panel abierto a mano: Chats (3), Cuadernos (vacia), Clases (2) y
    /// Reuniones (vacia), sin nada fijo, con el buscador y dos botones.
    fn panel(lado: Lado) -> Disposicion {
        Disposicion::con(
            ANCHO_LOGICO + SOMBRA_LOGICA,
            800,
            lado,
            100,
            Opciones {
                buscador: true,
                botones: 2,
                vacias: true,
            },
            0,
            &[3, 0, 2, 0],
        )
    }

    #[test]
    fn el_panel_lleva_el_buscador_y_sus_botones_en_la_cabecera() {
        let d = panel(Lado::Derecha);
        let b = d.buscador.expect("con buscador");
        assert!(b.y >= d.cabeza.abajo() && d.lista.y > b.abajo());
        assert!(d.en_el_buscador(Punto {
            x: b.x + 5,
            y: b.y + 5
        }));
        assert!(!d.en_el_buscador(Punto {
            x: b.x + 5,
            y: d.lista.y + 5
        }));
        // Los botones, en la fila de la cabecera, el de cerrar al borde de
        // la pantalla; el titulo no se monta encima.
        assert_eq!(d.botones.len(), 2);
        assert!(d.botones[0].x > d.botones[1].x);
        assert_eq!(
            d.botones[0].derecha(),
            d.panel.x + d.panel.ancho as i32 - MARGEN as i32
        );
        assert!(d.cabeza.derecha() <= d.botones[1].x);
        let centro = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        assert_eq!(d.boton_en(centro(d.botones[0])), Some(0));
        assert_eq!(d.boton_en(centro(d.botones[1])), Some(1));
        assert_eq!(d.boton_en(centro(d.cabeza)), None);
        // A la izquierda, al reves: el de cerrar a la izquierda.
        let i = panel(Lado::Izquierda);
        assert!(i.botones[0].x < i.botones[1].x);
        assert!(i.cabeza.x >= i.botones[1].derecha());
        // La barra de soltar de siempre, sin nada de eso.
        let s = disposicion();
        assert!(s.buscador.is_none() && s.botones.is_empty());
    }

    #[test]
    fn en_el_panel_las_secciones_vacias_dicen_que_no_hay() {
        let d = panel(Lado::Derecha);
        let puestos: Vec<Puesto> = d.contenido.iter().map(|(_, p)| *p).collect();
        assert_eq!(
            puestos,
            vec![
                Puesto::Seccion(0),
                Puesto::Destino(0),
                Puesto::Destino(1),
                Puesto::Destino(2),
                Puesto::Seccion(1),
                Puesto::Vacia(1),
                Puesto::Seccion(2),
                Puesto::Destino(3),
                Puesto::Destino(4),
                Puesto::Seccion(3),
                Puesto::Vacia(3),
            ]
        );
        // La fila de «no hay» no es un destino.
        let (vacia, _) = d.contenido[5];
        let centro = d.a_la_ventana(vacia, 0);
        let p = Punto {
            x: centro.x + 10,
            y: centro.y + centro.alto as i32 / 2,
        };
        assert_eq!(d.destino_en(p, 0), None);
        // Y la primera clase, el destino 3 (tras los tres chats).
        let (clase, _) = d.contenido[7];
        let c = d.a_la_ventana(clase, 0);
        assert_eq!(
            d.destino_en(
                Punto {
                    x: c.x + 10,
                    y: c.y + 10
                },
                0
            ),
            Some(3)
        );
    }

    #[test]
    fn la_rueda_mueve_la_lista_sin_salirse() {
        let d = disposicion();
        let max = d.scroll_maximo();
        assert_eq!(d.con_rueda(0, -120), PASO_RUEDA);
        assert_eq!(d.con_rueda(PASO_RUEDA, 120), 0);
        assert_eq!(d.con_rueda(0, 120), 0);
        assert_eq!(d.con_rueda(max, -1200), max);
        // Sin nada que desplazar, quieta.
        let corta = Disposicion::nueva(322, 800, Lado::Derecha, 100, 1, &[2]);
        assert_eq!(corta.con_rueda(0, -120), 0);
    }

    #[test]
    fn avanzar_no_se_sale_y_no_se_queda_en_cero() {
        assert_eq!(avanzar(0, 1000.0, 16, 500), 16);
        assert_eq!(avanzar(490, 1000.0, 16, 500), 500);
        assert_eq!(avanzar(10, -1000.0, 16, 500), 0);
        // Muy lento en un fotograma corto: un pixel, no cero.
        assert_eq!(avanzar(10, 20.0, 16, 500), 11);
        assert_eq!(avanzar(10, 0.0, 16, 500), 10);
    }

    #[test]
    fn entra_deslizandose_y_vuelve_desde_donde_iba() {
        let mut d = Deslizamiento::default();
        assert!(!d.se_ve(0));
        d.entrar(1000, true);
        assert!(d.se_ve(1000));
        assert_eq!(d.progreso(1000), 0.0);
        let medio = d.progreso(1000 + ENTRAR_MS / 2);
        assert!(medio > 0.5 && medio < 1.0, "frena al llegar: {medio}");
        assert!(d.quieto(1000 + ENTRAR_MS));
        assert_eq!(d.progreso(1000 + ENTRAR_MS), 1.0);
        // Pedir entrar otra vez no la reinicia.
        d.entrar(1000 + ENTRAR_MS + 5, true);
        assert_eq!(d.progreso(1000 + ENTRAR_MS + 5), 1.0);
        // Soltar a medio camino: se va desde donde iba, sin saltar.
        let mut d = Deslizamiento::default();
        d.entrar(0, true);
        let antes = d.progreso(100);
        d.salir(100, true);
        assert!((d.progreso(100) - antes).abs() < 1e-5);
        assert!(!d.quieto(100));
        assert!(d.progreso(130) < antes);
        // Se va en menos de lo que tarda una salida entera.
        assert!(d.quieto(100 + SALIR_MS));
        assert!(!d.se_ve(100 + SALIR_MS));
        // Sin animaciones, de golpe.
        let mut d = Deslizamiento::default();
        d.entrar(0, false);
        assert!(d.quieto(0));
        assert_eq!(d.progreso(0), 1.0);
        d.salir(5, false);
        assert!(!d.se_ve(5));
    }

    #[test]
    fn el_corrimiento_va_hacia_su_borde() {
        assert_eq!(corrimiento(Lado::Derecha, 320, 0.0), 320.0);
        assert_eq!(corrimiento(Lado::Derecha, 320, 1.0), 0.0);
        assert_eq!(corrimiento(Lado::Izquierda, 320, 0.0), -320.0);
        assert_eq!(corrimiento(Lado::Izquierda, 320, 0.5), -160.0);
    }

    #[test]
    fn el_pop_crece_y_vuelve() {
        assert_eq!(pop(0), 1.0);
        let medio = pop(POP_MS / 2);
        assert!(medio > 1.03 && medio <= 1.0 + POP_AMPLITUD);
        assert_eq!(pop(POP_MS), 1.0);
        assert_eq!(pop(10_000), 1.0);
    }
}
