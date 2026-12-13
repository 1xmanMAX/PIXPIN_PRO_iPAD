//! **Los ajustes dentro de la ventana del chat** (8-dic-2026, el dueno:
//! «la zona de configuraciones quiero que se ponga como en el celular,
//! dentro de la misma ventana del chat [...] como en Telegram: tu usuario
//! arriba, luego todos los puntos de configuracion con iconos grandes,
//! claros, alusivos al tema»).
//!
//! El engranaje de la fila del buscador de la lista (junto a Sincronizar,
//! como en Android) tapa todo lo de debajo de la barra con un panel como el
//! de Telegram de escritorio: arriba, «←», el titulo y el buscador; debajo,
//! la cabecera con el usuario (circulo con la inicial, nombre y correo) y
//! las secciones en grupos, cada una con su icono en blanco sobre un
//! cuadrito redondeado de color. Pulsar una la abre ahi mismo, dentro del
//! chat (9-dic-2026, el dueno: «que todo aparezca dentro de la misma
//! ventana»), en una columna centrada ([`hueco`]); Sincronizar tambien.
//!
//! Aqui, sin pintar nada: que entradas hay y en que orden ([`Entrada`],
//! [`visibles`], [`agrupar`]), que encuentra el buscador ([`buscar`]), donde
//! cae cada cosa ([`disponer`], con la rueda), las flechas ([`mover`]) y
//! donde va lo de dentro ([`hueco`]) y por donde se vuelve ([`Camino`]).

use pindesk_geom::{Punto, Rect};

use crate::buscador_ajustes;
use crate::paso_de_rueda::PasoDeRueda;

/// **Una entrada de la lista**: casi todas son una seccion de la ventana de
/// Ajustes; «Idioma» lleva a General, donde va el idioma (Telegram lo tiene
/// a la vista, y es lo primero que busca quien no entiende el puesto).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entrada {
    Cuenta,
    Sincro,
    General,
    Idioma,
    Apariencia,
    Atajos,
    Captura,
    Pinear,
    Lienzo,
    Tareas,
    Voz,
    Asistente,
    Apps,
    Integraciones,
    Avanzado,
}

impl Entrada {
    /// Todas, en el orden en que salen.
    pub const TODAS: [Entrada; 15] = [
        Entrada::Cuenta,
        Entrada::Sincro,
        Entrada::General,
        Entrada::Idioma,
        Entrada::Apariencia,
        Entrada::Atajos,
        Entrada::Captura,
        Entrada::Pinear,
        Entrada::Lienzo,
        Entrada::Tareas,
        Entrada::Voz,
        Entrada::Asistente,
        Entrada::Apps,
        Entrada::Integraciones,
        Entrada::Avanzado,
    ];

    /// **La seccion de la ventana de Ajustes** que abre (su nombre interno,
    /// el de `ventana_ajustes::ir_a_seccion`).
    pub fn seccion(self) -> &'static str {
        match self {
            Entrada::Cuenta => "cuenta",
            Entrada::Sincro => "sincro",
            Entrada::General | Entrada::Idioma => "general",
            Entrada::Apariencia => "apariencia",
            Entrada::Atajos => "atajos",
            Entrada::Captura => "captura",
            Entrada::Pinear => "pinear",
            Entrada::Lienzo => "lienzo",
            Entrada::Tareas => "tareas",
            Entrada::Voz => "voz",
            Entrada::Asistente => "asistente",
            Entrada::Apps => "apps",
            Entrada::Integraciones => "integraciones",
            Entrada::Avanzado => "avanzado",
        }
    }

    /// La clave Fluent de su nombre: el mismo de la columna de la ventana
    /// de Ajustes (y el del ajuste del idioma).
    pub fn clave_titulo(self) -> String {
        match self {
            Entrada::Idioma => "ajustes-idioma".to_string(),
            otra => format!("ajustes2-sec-{}", otra.seccion()),
        }
    }

    /// La clave Fluent de su linea de explicacion (la que sale al buscar).
    pub fn clave_detalle(self) -> String {
        match self {
            Entrada::Idioma => "ajustes2-ayuda-idioma".to_string(),
            otra => format!("ajustes2-sec-{}-sub", otra.seccion()),
        }
    }

    /// **El grupo** (cada uno en su tarjeta, como Telegram): tu cuenta; como
    /// se ve y se maneja PinDesk; lo que se hace con el; la voz y la IA; y
    /// lo que lo une al resto del equipo.
    pub fn grupo(self) -> u8 {
        match self {
            Entrada::Cuenta | Entrada::Sincro => 0,
            Entrada::General | Entrada::Idioma | Entrada::Apariencia | Entrada::Atajos => 1,
            Entrada::Captura | Entrada::Pinear | Entrada::Lienzo | Entrada::Tareas => 2,
            Entrada::Voz | Entrada::Asistente => 3,
            Entrada::Apps | Entrada::Integraciones | Entrada::Avanzado => 4,
        }
    }

    /// **El color de su cuadrito** (`0xRRGGBB`), con el icono en blanco
    /// encima: el mismo de dia y de noche, como los de Telegram, y cada uno
    /// el de lo que es (el rojo de las chinchetas para pinear, el morado del
    /// lapiz para el lienzo, el verde de hecho para las tareas...). Todos dan mas
    /// de 3:1 con el blanco (lo prueba `el_icono_blanco_se_ve_en_todos`).
    pub fn color(self) -> u32 {
        match self {
            Entrada::Cuenta => 0x2F7BEA,
            Entrada::Sincro => 0x0B8A5F,
            Entrada::General => 0x6B7280,
            Entrada::Idioma => 0x0F8F80,
            Entrada::Apariencia => 0xD6409F,
            Entrada::Atajos => 0xCF6A0B,
            Entrada::Captura => 0x0090C8,
            Entrada::Pinear => 0xE5484D,
            Entrada::Lienzo => 0x8E4EC6,
            Entrada::Tareas => 0x1F7A3A,
            Entrada::Voz => 0xB8325F,
            Entrada::Asistente => 0x6E56CF,
            Entrada::Apps => 0x3E63DD,
            Entrada::Integraciones => 0x2B7A9E,
            Entrada::Avanzado => 0x4B5563,
        }
    }
}

/// **Las entradas que se ven**, en su orden: las de `ve` (la edicion
/// restringida esconde lo que el catalogo oculta).
pub fn visibles(ve: impl Fn(Entrada) -> bool) -> Vec<Entrada> {
    Entrada::TODAS.into_iter().filter(|e| ve(*e)).collect()
}

/// Lo que se pulsa en el panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// La cabecera con el usuario: la cuenta (o entrar, sin sesion).
    Cuenta,
    Entrada(Entrada),
    /// Buscando: «Buscar en todos los ajustes», la ventana con lo escrito.
    BuscarEnTodo,
}

/// **En grupos**: las entradas, cada tanda de un mismo grupo junta y en su
/// orden.
pub fn agrupar(entradas: &[Entrada]) -> Vec<Vec<Que>> {
    let mut v: Vec<(u8, Vec<Que>)> = Vec::new();
    for e in entradas {
        match v.iter_mut().find(|(g, _)| *g == e.grupo()) {
            Some((_, l)) => l.push(Que::Entrada(*e)),
            None => v.push((e.grupo(), vec![Que::Entrada(*e)])),
        }
    }
    v.sort_by_key(|(g, _)| *g);
    v.into_iter().map(|(_, l)| l).collect()
}

/// **Lo que encuentra el buscador** (el de la ventana de Ajustes: sin
/// tildes, en plural, con erratas y sinonimos): cada entrada por su nombre y
/// su explicacion, ya traducidos (`textos`: entrada, nombre, explicacion).
/// Lo mejor primero; lo flojo (erratas) solo si no hay nada mejor.
pub fn buscar(consulta: &str, textos: &[(Entrada, String, String)]) -> Vec<Entrada> {
    let mut v: Vec<(u32, Entrada)> = textos
        .iter()
        .filter_map(|(e, titulo, detalle)| {
            buscador_ajustes::puntuar(consulta, titulo, "", detalle).map(|p| (p, *e))
        })
        .collect();
    let palabras = buscador_ajustes::buscadas(consulta).len();
    v = buscador_ajustes::quedarse_con_lo_bueno(v, palabras);
    // Estable: a igualdad, el orden de siempre.
    v.sort_by_key(|(p, _)| std::cmp::Reverse(*p));
    v.into_iter().map(|(_, e)| e).collect()
}

/// **Lo que se ensena buscando**: lo hallado en una tarjeta y, en otra,
/// «Buscar en todos los ajustes» (cada opcion de cada seccion, en la
/// ventana).
pub fn grupos_buscando(halladas: &[Entrada]) -> Vec<Vec<Que>> {
    let mut v = Vec::new();
    if !halladas.is_empty() {
        v.push(halladas.iter().map(|e| Que::Entrada(*e)).collect());
    }
    v.push(vec![Que::BuscarEnTodo]);
    v
}

// --- Medidas (pixeles logicos; `escala` las pasa a fisicos) ---------------

/// Lo mas ancha que se pone la columna (en una ventana grande se centra).
pub const COLUMNA_MAXIMA: u32 = 600;
/// El aire a los lados de la columna.
pub const MARGEN: u32 = 16;
/// La fila de arriba: «←» y el titulo.
pub const ARRIBA_ALTO: u32 = 56;
/// El boton de volver, cuadrado.
pub const ATRAS_LADO: u32 = 40;
/// El buscador, bajo la fila de arriba.
pub const BUSCADOR_ALTO: u32 = 40;
/// Lo que deja el buscador hasta la lista.
pub const BUSCADOR_AIRE: u32 = 12;
/// La cabecera con el usuario.
pub const CUENTA_ALTO: u32 = 104;
/// El circulo de la inicial.
pub const CUENTA_CIRCULO: u32 = 72;
/// Una fila (solo el nombre) y una con su explicacion (buscando).
pub const FILA_ALTO: u32 = 56;
pub const FILA_CON_DETALLE: u32 = 68;
/// El aire entre dos tarjetas.
pub const GRUPO_HUECO: u32 = 18;
/// El pie con la version.
pub const PIE_ALTO: u32 = 56;
/// El cuadrito de color del icono, su esquina y el icono dentro.
pub const ICONO_CAJA: u32 = 34;
pub const ICONO_RADIO: u32 = 9;
pub const ICONO_LADO: u32 = 22;
/// El relleno a los lados dentro de una tarjeta y su esquina.
pub const RELLENO: u32 = 14;
pub const TARJETA_RADIO: u32 = 12;
/// Las letras: el titulo, el nombre de una fila, su explicacion, el nombre
/// del usuario y su correo.
pub const TAM_TITULO: f32 = 20.0;
pub const TAM_FILA: f32 = 16.5;
pub const TAM_DETALLE: f32 = 13.0;
pub const TAM_NOMBRE: f32 = 20.0;
pub const TAM_CORREO: f32 = 14.0;
/// La letra del buscador.
pub const TAM_BUSCADOR: f32 = 15.0;
/// Lo que corre una vuelta de la rueda (120 de `WHEEL_DELTA`).
pub const PASO_RUEDA: i32 = 64;

fn e(v: u32, escala: u32) -> u32 {
    v * escala / 100
}

/// Lo que va en el panel.
#[derive(Debug, Clone, Copy)]
pub struct Contenido<'a> {
    /// Con la cabecera del usuario (hay servidor y no se esta buscando).
    pub cuenta: bool,
    pub grupos: &'a [Vec<Que>],
    /// Las filas con su explicacion debajo (buscando).
    pub con_detalle: bool,
    /// Con el pie de la version (sin buscar).
    pub pie: bool,
}

/// **Donde cae todo** en el panel, ya con la rueda corrida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    /// Todo el panel (lo de debajo de la barra de titulo).
    pub zona: Rect,
    /// La columna centrada donde va todo.
    pub columna: Rect,
    pub atras: Rect,
    /// Donde va el titulo «Ajustes».
    pub titulo: Rect,
    pub buscador: Rect,
    /// Lo que se desplaza con la rueda (y recorta lo de dentro).
    pub lista: Rect,
    pub cuenta: Option<Rect>,
    /// Las tarjetas de los grupos.
    pub tarjetas: Vec<Rect>,
    /// Cada fila con lo que es, en el orden de las flechas.
    pub filas: Vec<(Que, Rect)>,
    pub pie: Option<Rect>,
    /// Lo corrido ya sujeto a sus topes y lo mas que se puede correr.
    pub scroll: i32,
    pub scroll_maximo: i32,
}

/// **Dispone el panel** en `zona` (lo de debajo de la barra de titulo, en
/// pixeles fisicos) con lo corrido `scroll` (se sujeta a sus topes).
pub fn disponer(zona: Rect, escala: u32, c: Contenido, scroll: i32) -> Panel {
    let m = e(MARGEN, escala);
    let ancho = zona
        .ancho
        .saturating_sub(2 * m)
        .min(e(COLUMNA_MAXIMA, escala));
    let columna = Rect {
        x: zona.x + (zona.ancho as i32 - ancho as i32) / 2,
        y: zona.y,
        ancho,
        alto: zona.alto,
    };
    let arriba = e(ARRIBA_ALTO, escala).min(zona.alto);
    let lado = e(ATRAS_LADO, escala).min(arriba);
    let atras = Rect {
        x: columna.x,
        y: zona.y + (arriba as i32 - lado as i32) / 2,
        ancho: lado,
        alto: lado,
    };
    let titulo = Rect {
        x: atras.derecha() + e(8, escala) as i32,
        y: zona.y,
        ancho: (columna.derecha() - atras.derecha() - e(8, escala) as i32).max(0) as u32,
        alto: arriba,
    };
    let buscador = Rect {
        x: columna.x,
        y: zona.y + arriba as i32,
        ancho: columna.ancho,
        alto: e(BUSCADOR_ALTO, escala).min(zona.alto.saturating_sub(arriba)),
    };
    let fijo = (arriba + buscador.alto + e(BUSCADOR_AIRE, escala)).min(zona.alto);
    let lista = Rect {
        x: zona.x,
        y: zona.y + fijo as i32,
        ancho: zona.ancho,
        alto: zona.alto - fijo,
    };
    // Lo que mide todo, sin correr.
    let hueco = e(GRUPO_HUECO, escala);
    let fila = e(
        if c.con_detalle {
            FILA_CON_DETALLE
        } else {
            FILA_ALTO
        },
        escala,
    );
    let mut alto = 0u32;
    if c.cuenta {
        alto += e(CUENTA_ALTO, escala) + hueco;
    }
    for g in c.grupos {
        alto += g.len() as u32 * fila + hueco;
    }
    if c.pie {
        alto += e(PIE_ALTO, escala);
    }
    let scroll_maximo = (alto as i32 - lista.alto as i32).max(0);
    let scroll = scroll.clamp(0, scroll_maximo);
    let mut y = lista.y - scroll;
    let cuenta = c.cuenta.then(|| {
        let r = Rect {
            x: columna.x,
            y,
            ancho: columna.ancho,
            alto: e(CUENTA_ALTO, escala),
        };
        y += (r.alto + hueco) as i32;
        r
    });
    let mut tarjetas = Vec::new();
    let mut filas = Vec::new();
    for g in c.grupos {
        let t = Rect {
            x: columna.x,
            y,
            ancho: columna.ancho,
            alto: g.len() as u32 * fila,
        };
        for (i, q) in g.iter().enumerate() {
            filas.push((
                *q,
                Rect {
                    y: y + (i as u32 * fila) as i32,
                    alto: fila,
                    ..t
                },
            ));
        }
        y += (t.alto + hueco) as i32;
        tarjetas.push(t);
    }
    let pie = c.pie.then(|| Rect {
        x: columna.x,
        y,
        ancho: columna.ancho,
        alto: e(PIE_ALTO, escala),
    });
    Panel {
        zona,
        columna,
        atras,
        titulo,
        buscador,
        lista,
        cuenta,
        tarjetas,
        filas,
        pie,
        scroll,
        scroll_maximo,
    }
}

impl Panel {
    /// **Lo que hay bajo el punto**: «←» no esta (lo mira quien llama con
    /// [`Panel::atras`]); la cabecera del usuario o una fila, solo dentro de
    /// lo que se ve de la lista.
    pub fn en(&self, p: Punto) -> Option<Que> {
        if !self.lista.contiene(p) {
            return None;
        }
        if self.cuenta.is_some_and(|c| c.contiene(p)) {
            return Some(Que::Cuenta);
        }
        self.filas
            .iter()
            .find(|(_, r)| r.contiene(p))
            .map(|(q, _)| *q)
    }

    /// El indice (en [`Panel::filas`]) de la fila bajo el punto.
    pub fn indice_en(&self, p: Punto) -> Option<usize> {
        if !self.lista.contiene(p) {
            return None;
        }
        self.filas.iter().position(|(_, r)| r.contiene(p))
    }

    /// Lo corrido tras una vuelta de rueda de `delta` (120 por muesca; hacia
    /// arriba, positivo), ya sujeto. Con el paso del chat
    /// ([`PasoDeRueda`]): los trocitos de un panel tactil corren en
    /// proporcion y sin perder decimales entre uno y otro.
    pub fn con_rueda(&self, rueda: &mut PasoDeRueda, delta: i32, escala: u32) -> i32 {
        let paso = PASO_RUEDA * escala as i32 / 100;
        let px = rueda.girar(delta, paso, self.lista.alto as i32, false).px();
        (self.scroll - px).clamp(0, self.scroll_maximo)
    }

    /// Lo corrido para que se vea entera la fila `i` (las flechas).
    pub fn para_ver(&self, i: usize) -> i32 {
        let Some((_, r)) = self.filas.get(i) else {
            return self.scroll;
        };
        let mut s = self.scroll;
        if r.y < self.lista.y {
            s -= self.lista.y - r.y;
        } else if r.abajo() > self.lista.abajo() {
            s += r.abajo() - self.lista.abajo();
        }
        s.clamp(0, self.scroll_maximo)
    }
}

/// **Las flechas**: la fila elegida tras subir o bajar una entre `cuantas`.
/// Sin ninguna elegida, bajar elige la primera y subir la ultima; en los
/// extremos se queda (como la lista de Telegram).
pub fn mover(elegida: Option<usize>, abajo: bool, cuantas: usize) -> Option<usize> {
    if cuantas == 0 {
        return None;
    }
    Some(match (elegida, abajo) {
        (None, true) => 0,
        (None, false) => cuantas - 1,
        (Some(i), true) => (i + 1).min(cuantas - 1),
        (Some(i), false) => i.saturating_sub(1).min(cuantas - 1),
    })
}

// --- Lo que se abre dentro del panel ---------------------------------------

/// **Donde va lo que se abre dentro del panel** (9-dic-2026: una seccion de
/// los ajustes o la pantalla de Sincronizar, en vez de su ventana de antes):
/// una columna centrada en la zona del panel, y el origen desde el que se
/// pinta su «ventana» de siempre, corrido `oculto` logicos a la izquierda de
/// la columna (lo que de aquella ventana no se ve, como su columna de
/// secciones). Todo en fisicos menos `ancho` y `alto`, que son las medidas
/// logicas de esa «ventana» entera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hueco {
    /// Lo que se ve, centrado en la zona.
    pub columna: Rect,
    /// Donde cae el (0, 0) de la «ventana» de dentro.
    pub origen: Punto,
    /// Lo que mide la «ventana» de dentro, en logicos (con lo oculto).
    pub ancho: f32,
    pub alto: f32,
}

/// Lo ancha que se pone una seccion de los ajustes: sus controles (un
/// atajo, una caja con su boton, una eleccion de tres) piden sitio.
pub const SECCION_MAXIMA: u32 = 860;
/// Lo ancha que se pone Sincronizar: es la pantalla del movil.
pub const SINCRONIZAR_MAXIMA: u32 = 560;

/// **El hueco** en `zona` (fisicos) a `escala`, de `maximo` logicos de
/// ancho como mucho, con `oculto` logicos escondidos a la izquierda.
pub fn hueco(zona: Rect, escala: u32, maximo: u32, oculto: f32) -> Hueco {
    let ancho = zona.ancho.min(e(maximo, escala));
    let columna = Rect {
        x: zona.x + (zona.ancho as i32 - ancho as i32) / 2,
        y: zona.y,
        ancho,
        alto: zona.alto,
    };
    let f = escala.max(1) as f32 / 100.0;
    Hueco {
        columna,
        origen: Punto {
            x: columna.x - (oculto * f).round() as i32,
            y: columna.y,
        },
        ancho: oculto + ancho as f32 / f,
        alto: zona.alto as f32 / f,
    }
}

impl Hueco {
    /// Un punto de la ventana del chat (fisicos), desde el origen.
    pub fn local(&self, p: Punto) -> Punto {
        Punto {
            x: p.x - self.origen.x,
            y: p.y - self.origen.y,
        }
    }
}

// --- Atras por el mismo camino -----------------------------------------

/// **Una pantalla del panel** a la que se puede volver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lugar {
    /// La lista de las secciones (la portada de Ajustes).
    Lista,
    /// Una seccion abierta (su indice en la ventana de Ajustes), con lo que
    /// hubiera escrito en su buscador.
    Seccion { seccion: usize, busqueda: String },
    /// La pantalla de Sincronizar.
    Sincro,
}

/// **Por donde se llego a lo de ahora** (11-dic-2026, el dueno: «si entro
/// en Sincronizar con su boton desde el chat, al volver tiene que salir al
/// chat, no a la portada de Ajustes; si entre por Ajustes, a Ajustes»).
///
/// Una pila de verdad: cada vez que se pasa de una pantalla a otra se
/// apunta la de antes; «atras» (la flecha, Esc, el boton de atras del raton,
/// Alt+←) saca la ultima. Con la pila vacia, atras sale al chat: lo abierto
/// directamente desde el chat (su boton de Sincronizar, el de la cuenta, un
/// «Ajustes de...» de otro sitio) vuelve al chat de un paso.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Camino {
    pila: Vec<Lugar>,
}

impl Camino {
    /// Se pasa a otra pantalla desde `desde`.
    pub fn ir(&mut self, desde: Lugar) {
        // Volver a la lista sola, sin nada entre medias: no se apunta dos
        // veces la misma pantalla seguida.
        if self.pila.last() != Some(&desde) {
            self.pila.push(desde);
        }
    }

    /// **Atras**: a donde volver; `None`, al chat.
    pub fn atras(&mut self) -> Option<Lugar> {
        self.pila.pop()
    }

    /// Se entra desde el chat (o se vuelve a la portada, o se cierra): no
    /// hay nada detras.
    pub fn vaciar(&mut self) {
        self.pila.clear();
    }

    /// Cuantas pantallas hay detras.
    pub fn hondo(&self) -> usize {
        self.pila.len()
    }
}

/// `VK_BROWSER_BACK`: la tecla de atras de un teclado multimedia, y lo que
/// manda el boton de atras del raton (el lateral, `XBUTTON1`).
pub const VK_ATRAS: u32 = 0xA6;
const VK_IZQUIERDA: u32 = 0x25;

/// **Si una tecla es «atras»** (como en un navegador): la de atras (o el
/// boton de atras del raton, que llega como ella) o Alt+←. Esc es aparte:
/// antes suelta lo de encima (un buscador, una caja).
pub fn es_atras(vk: u32, alt: bool) -> bool {
    vk == VK_ATRAS || (alt && vk == VK_IZQUIERDA)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    fn zona(ancho: u32, alto: u32) -> Rect {
        Rect {
            x: 0,
            y: 24,
            ancho,
            alto,
        }
    }

    #[test]
    fn lo_de_dentro_va_centrado_con_su_tope_y_su_origen_corrido() {
        // Ancha: la columna se queda en su tope, centrada.
        let z = Rect {
            x: 0,
            y: 40,
            ancho: 1600,
            alto: 700,
        };
        let h = hueco(z, 100, SECCION_MAXIMA, 248.0);
        assert_eq!(h.columna.ancho, SECCION_MAXIMA);
        assert_eq!(h.columna.x, (1600 - SECCION_MAXIMA as i32) / 2);
        assert_eq!(
            h.origen,
            Punto {
                x: h.columna.x - 248,
                y: 40
            }
        );
        assert_eq!(h.ancho, 248.0 + SECCION_MAXIMA as f32);
        assert_eq!(h.alto, 700.0);
        // El borde izquierdo de lo que se ve es el logico `oculto`.
        let l = h.local(Punto {
            x: h.columna.x,
            y: 40,
        });
        assert_eq!((l.x, l.y), (248, 0));
        // A 150 %, en fisicos todo crece y en logicos no.
        let h = hueco(z, 150, SECCION_MAXIMA, 248.0);
        assert_eq!(h.columna.ancho, SECCION_MAXIMA * 3 / 2);
        assert_eq!(h.columna.x - h.origen.x, 372);
        assert!((h.ancho - (248.0 + SECCION_MAXIMA as f32)).abs() < 0.01);
        // Estrecha: toda la zona, sin salirse.
        let estrecha = Rect { ancho: 500, ..z };
        let h = hueco(estrecha, 100, SINCRONIZAR_MAXIMA, 0.0);
        assert_eq!(h.columna, estrecha);
        assert_eq!(h.origen, Punto { x: 0, y: 40 });
    }

    #[test]
    fn cada_entrada_abre_una_seccion_de_la_ventana_y_sus_textos_existen() {
        // Las secciones de `ventana_ajustes` (su nombre interno).
        let secciones = [
            "general",
            "cuenta",
            "captura",
            "pinear",
            "tareas",
            "lienzo",
            "voz",
            "asistente",
            "atajos",
            "sincro",
            "apps",
            "integraciones",
            "apariencia",
            "avanzado",
        ];
        let textos = pindesk_store::Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        for en in Entrada::TODAS {
            assert!(secciones.contains(&en.seccion()), "{en:?}");
            for clave in [en.clave_titulo(), en.clave_detalle()] {
                let t = textos.t(&clave);
                assert!(!t.is_empty() && t != clave, "falta {clave}");
            }
        }
        // Todas las secciones tienen su entrada.
        for s in secciones {
            assert!(Entrada::TODAS.iter().any(|e| e.seccion() == s), "{s}");
        }
    }

    #[test]
    fn el_icono_blanco_se_ve_en_todos() {
        // Contraste WCAG del blanco sobre cada cuadrito: 3:1 al menos (un
        // icono grande cuenta como texto grande).
        fn lineal(c: u32) -> f64 {
            let v = c as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        let mut vistos = HashSet::new();
        for en in Entrada::TODAS {
            let c = en.color();
            let l = 0.2126 * lineal(c >> 16 & 0xff)
                + 0.7152 * lineal(c >> 8 & 0xff)
                + 0.0722 * lineal(c & 0xff);
            let contraste = 1.05 / (l + 0.05);
            assert!(contraste >= 3.0, "{en:?}: {contraste:.2}");
            // Y ninguna repite el color de otra.
            assert!(vistos.insert(c), "{en:?} repite color");
        }
    }

    #[test]
    fn en_grupos_y_en_su_orden_sin_lo_que_no_se_ve() {
        let todas = visibles(|_| true);
        assert_eq!(todas.len(), Entrada::TODAS.len());
        let g = agrupar(&todas);
        assert_eq!(g.len(), 5);
        assert_eq!(
            g[0],
            vec![Que::Entrada(Entrada::Cuenta), Que::Entrada(Entrada::Sincro)]
        );
        assert_eq!(g[1][0], Que::Entrada(Entrada::General));
        // La edicion restringida sin sincronizar ni asistente.
        let algunas = visibles(|e| !matches!(e, Entrada::Sincro | Entrada::Asistente));
        let g = agrupar(&algunas);
        assert_eq!(g[0], vec![Que::Entrada(Entrada::Cuenta)]);
        assert_eq!(g[3], vec![Que::Entrada(Entrada::Voz)]);
        // Un grupo que se queda vacio no deja tarjeta.
        let g = agrupar(&[Entrada::Avanzado, Entrada::General]);
        assert_eq!(
            g,
            vec![
                vec![Que::Entrada(Entrada::General)],
                vec![Que::Entrada(Entrada::Avanzado)]
            ]
        );
    }

    fn textos_de(idioma: pindesk_store::Idioma) -> Vec<(Entrada, String, String)> {
        let t = pindesk_store::Catalogo::nuevo(idioma);
        Entrada::TODAS
            .iter()
            .map(|e| (*e, t.t(&e.clave_titulo()), t.t(&e.clave_detalle())))
            .collect()
    }

    #[test]
    fn el_buscador_encuentra_sin_tildes_con_erratas_y_en_otro_idioma() {
        let es = textos_de(pindesk_store::Idioma::Espanol);
        assert_eq!(buscar("idioma", &es).first(), Some(&Entrada::Idioma));
        assert_eq!(
            buscar("apariencia", &es).first(),
            Some(&Entrada::Apariencia)
        );
        assert_eq!(buscar("aparencia", &es).first(), Some(&Entrada::Apariencia));
        assert_eq!(buscar("sincronizar", &es).first(), Some(&Entrada::Sincro));
        assert!(buscar("voces", &es).contains(&Entrada::Voz));
        assert!(buscar("", &es).is_empty());
        assert!(buscar("zzzzqqq", &es).is_empty());
        let en = textos_de(pindesk_store::Idioma::Ingles);
        assert!(buscar("shortcuts", &en).contains(&Entrada::Atajos));
    }

    #[test]
    fn buscando_lo_hallado_y_buscar_en_todo() {
        assert_eq!(grupos_buscando(&[]), vec![vec![Que::BuscarEnTodo]]);
        assert_eq!(
            grupos_buscando(&[Entrada::Voz]),
            vec![vec![Que::Entrada(Entrada::Voz)], vec![Que::BuscarEnTodo]]
        );
    }

    #[test]
    fn la_columna_se_centra_y_no_pasa_de_su_maximo() {
        let g = agrupar(&visibles(|_| true));
        let c = Contenido {
            cuenta: true,
            grupos: &g,
            con_detalle: false,
            pie: true,
        };
        let p = disponer(zona(1400, 800), 100, c, 0);
        assert_eq!(p.columna.ancho, COLUMNA_MAXIMA);
        assert_eq!(p.columna.x, (1400 - COLUMNA_MAXIMA as i32) / 2);
        // Estrecha, con su margen a los lados.
        let p = disponer(zona(380, 800), 100, c, 0);
        assert_eq!(p.columna.x, MARGEN as i32);
        assert_eq!(p.columna.ancho, 380 - 2 * MARGEN);
        // La cabecera, luego las tarjetas, sin pisarse.
        let cuenta = p.cuenta.unwrap();
        assert_eq!(cuenta.y, p.lista.y);
        assert!(p.tarjetas[0].y >= cuenta.abajo());
        for par in p.tarjetas.windows(2) {
            assert!(par[1].y >= par[0].abajo() + GRUPO_HUECO as i32);
        }
        assert_eq!(p.filas.len(), Entrada::TODAS.len());
        assert!(p.lista.y > p.buscador.abajo());
        assert!(p.buscador.y >= p.atras.abajo());
    }

    #[test]
    fn la_rueda_corre_hasta_sus_topes_y_el_clic_acierta_lo_que_se_ve() {
        let g = agrupar(&visibles(|_| true));
        let c = Contenido {
            cuenta: true,
            grupos: &g,
            con_detalle: false,
            pie: true,
        };
        let p = disponer(zona(600, 500), 100, c, 0);
        assert!(p.scroll_maximo > 0, "15 filas no caben en 500");
        // Hacia arriba del todo no se pasa; hacia abajo, hasta el final.
        let mut r = PasoDeRueda::default();
        assert_eq!(p.con_rueda(&mut r, 120, 100), 0);
        let abajo = p.con_rueda(&mut r, -120 * 100, 100);
        // Los trocitos de un panel tactil tambien corren, cada uno.
        let mut d = 0;
        for t in [12, 20, 30, 15] {
            let p = disponer(zona(600, 500), 100, c, d);
            let nuevo = p.con_rueda(&mut r, -t, 100);
            assert!(nuevo > d, "el trocito {t} no movio la lista");
            d = nuevo;
        }
        assert_eq!(abajo, p.scroll_maximo);
        let p2 = disponer(zona(600, 500), 100, c, 10_000);
        assert_eq!(p2.scroll, p.scroll_maximo, "se sujeta al disponer");
        // La ultima fila acaba justo antes del pie, que acaba abajo.
        assert_eq!(p2.pie.unwrap().abajo(), p2.lista.abajo());
        // El clic en una fila la da; fuera de la lista (en el buscador), nada.
        let (q, r) = p.filas[2];
        let centro = Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        assert_eq!(p.en(centro), Some(q));
        assert_eq!(p.indice_en(centro), Some(2));
        let en_el_buscador = Punto {
            x: p.buscador.x + 5,
            y: p.buscador.y + 5,
        };
        assert_eq!(p.en(en_el_buscador), None);
        let en_la_cabecera = Punto {
            x: p.columna.x + 10,
            y: p.lista.y + 10,
        };
        assert_eq!(p.en(en_la_cabecera), Some(Que::Cuenta));
        // Una fila corrida por encima de la lista no se pulsa.
        let p3 = disponer(zona(600, 500), 100, c, 200);
        let (_, r0) = p3.filas[0];
        assert!(r0.y < p3.lista.y);
        assert_ne!(
            p3.en(Punto {
                x: r0.x + 5,
                y: r0.y + 2
            }),
            Some(p3.filas[0].0)
        );
    }

    #[test]
    fn las_flechas_llevan_la_fila_a_la_vista() {
        let g = agrupar(&visibles(|_| true));
        let c = Contenido {
            cuenta: true,
            grupos: &g,
            con_detalle: false,
            pie: true,
        };
        let p = disponer(zona(600, 500), 100, c, 0);
        let ultima = p.filas.len() - 1;
        let s = p.para_ver(ultima);
        let p2 = disponer(zona(600, 500), 100, c, s);
        let (_, r) = p2.filas[ultima];
        assert!(r.abajo() <= p2.lista.abajo() && r.y >= p2.lista.y);
        // Y de vuelta arriba.
        let s = p2.para_ver(0);
        let p3 = disponer(zona(600, 500), 100, c, s);
        assert!(p3.filas[0].1.y >= p3.lista.y);
        assert_eq!(mover(None, true, 5), Some(0));
        assert_eq!(mover(None, false, 5), Some(4));
        assert_eq!(mover(Some(4), true, 5), Some(4));
        assert_eq!(mover(Some(0), false, 5), Some(0));
        assert_eq!(mover(Some(2), true, 5), Some(3));
        assert_eq!(mover(Some(9), false, 5), Some(4), "una que ya no esta");
        assert_eq!(mover(Some(1), true, 0), None);
    }

    #[test]
    fn escala_con_el_monitor() {
        let g = agrupar(&visibles(|_| true));
        let c = Contenido {
            cuenta: false,
            grupos: &g,
            con_detalle: true,
            pie: false,
        };
        let p1 = disponer(zona(2000, 4000), 100, c, 0);
        let p2 = disponer(zona(2000, 4000), 200, c, 0);
        assert_eq!(p1.filas[0].1.alto, FILA_CON_DETALLE);
        assert_eq!(p2.filas[0].1.alto, 2 * FILA_CON_DETALLE);
        assert_eq!(p2.columna.ancho, 2 * COLUMNA_MAXIMA);
        assert_eq!(p2.atras.ancho, 2 * ATRAS_LADO);
        assert!(p1.cuenta.is_none() && p1.pie.is_none());
    }

    /// **Atras por el mismo camino** (11-dic-2026): entrar directo desde el
    /// chat y volver sale al chat; entrar por la lista vuelve a la lista;
    /// y lo de en medio se deshace en orden.
    #[test]
    fn atras_vuelve_por_donde_se_vino() {
        let cuenta = Lugar::Seccion {
            seccion: 3,
            busqueda: String::new(),
        };
        // Sincronizar con su boton, desde el chat: atras es el chat.
        let mut c = Camino::default();
        assert_eq!(c.atras(), None);
        // Por Ajustes: la lista, y luego el chat.
        c.ir(Lugar::Lista);
        assert_eq!(c.atras(), Some(Lugar::Lista));
        assert_eq!(c.atras(), None);
        // Lista -> Cuenta -> Sincronizar: atras, Cuenta; atras, la lista.
        c.ir(Lugar::Lista);
        c.ir(cuenta.clone());
        assert_eq!(c.hondo(), 2);
        assert_eq!(c.atras(), Some(cuenta.clone()));
        assert_eq!(c.atras(), Some(Lugar::Lista));
        assert_eq!(c.atras(), None);
        // La cuenta directa (el boton de la cuenta del chat) -> Sincronizar:
        // atras, la cuenta; atras, el chat (nunca la portada).
        c.ir(cuenta.clone());
        assert_eq!(c.atras(), Some(cuenta));
        assert_eq!(c.atras(), None);
        // Lo buscado se recuerda: volver de un ajuste encontrado deja los
        // resultados como estaban.
        let buscando = Lugar::Seccion {
            seccion: 0,
            busqueda: "voz".into(),
        };
        c.ir(Lugar::Lista);
        c.ir(buscando.clone());
        assert_eq!(c.atras(), Some(buscando));
        // Vaciar (cerrar, o el engranaje): nada detras.
        c.vaciar();
        assert_eq!(c.atras(), None);
    }

    #[test]
    fn atras_es_la_tecla_de_atras_el_boton_del_raton_y_alt_izquierda() {
        assert!(es_atras(VK_ATRAS, false));
        assert!(es_atras(0x25, true));
        // La flecha sola mueve la rayita de una caja; Esc va aparte.
        assert!(!es_atras(0x25, false));
        assert!(!es_atras(0x1B, false));
    }
}
