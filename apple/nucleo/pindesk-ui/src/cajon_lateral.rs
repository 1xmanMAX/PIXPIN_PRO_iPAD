//! **El panel lateral, dentro de la ventana del chat** (29-nov-2026, el
//! dueno, con la v0.25.2 delante: «la pastilla de la derecha solo con la
//! lupa y el panel; lo de los tres puntos, dentro del panel; el panel sin la
//! lista de chats, y que se abra DENTRO de la ventana, no como otra ventana
//! flotando fuera»).
//!
//! Es un cajon que entra deslizandose desde el borde derecho de la columna
//! del chat, bajo su cabecera, por encima de la conversacion, con las
//! esquinas redondas de las pastillas de la cabecera. Dentro, la lista del
//! panel (`lista_lateral::Disposicion` con sus [`Opciones`]): el buscador y el boton de cerrar, las acciones del chat y
//! los cuadernos, las clases grabadas y las reuniones de todos los chats.
//!
//! Aqui va lo que se decide sin ventana: su marco ([`marco`], que en una
//! ventana estrecha se queda con casi todo el ancho), donde va al entrar
//! ([`Cajon::corrido`]), que es un clic ([`que_es_el_clic`]: dentro, el
//! boton que lo abre y cierra, o fuera, que lo cierra) y como pasar un punto
//! de la ventana del chat al de su lista ([`Cajon::local`]). Quien lo pinta
//! y quien atiende lo pulsado es la app (`ventana_chat::cajon_lateral`).

use pindesk_geom::{Punto, Rect};

use crate::lista_lateral::{Disposicion, Lado, Opciones, SOMBRA_LOGICA};

/// Lo ancho del cajon, en pixeles logicos, si cabe.
pub const ANCHO_LOGICO: u32 = 340;
/// Lo menos ancho: por debajo, la lista no se lee.
pub const ANCHO_MINIMO: u32 = 260;
/// Lo que se deja a la vista a su izquierda en una columna estrecha, para
/// ver la conversacion y pulsar fuera.
pub const DEJA_A_LA_VISTA: u32 = 56;
/// Lo que lo separa de los bordes de la columna y de la cabecera (el aire de
/// las pastillas, `chat::PILDORA_AIRE`).
pub const AIRE: u32 = 6;
/// El radio de sus esquinas: el de las pastillas de la cabecera (la mitad
/// de `chat::PILDORA`).
pub const RADIO: u32 = 23;

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien / 100
}

/// **El marco del cajon** en la ventana del chat: pegado a la derecha de la
/// columna `chat`, de debajo de su `cabecera` hasta abajo, con su aire.
/// [`ANCHO_LOGICO`] si cabe dejando [`DEJA_A_LA_VISTA`] a la izquierda; si
/// no, lo que quede, sin bajar de [`ANCHO_MINIMO`] (ni pasar de la columna).
/// Sin columna, vacio.
pub fn marco(chat: Rect, cabecera: Rect, escala_por_cien: u32) -> Rect {
    let s = |v: u32| e(v, escala_por_cien);
    let aire = s(AIRE);
    let cabe = chat.ancho.saturating_sub(2 * aire);
    let arriba = cabecera.abajo().max(chat.y) + aire as i32;
    let alto = (chat.abajo() - aire as i32 - arriba).max(0) as u32;
    if cabe == 0 || alto == 0 {
        return Rect {
            x: chat.derecha(),
            y: arriba,
            ancho: 0,
            alto: 0,
        };
    }
    let ancho = s(ANCHO_LOGICO)
        .min(cabe.saturating_sub(s(DEJA_A_LA_VISTA)))
        .max(s(ANCHO_MINIMO))
        .min(cabe);
    Rect {
        x: chat.derecha() - aire as i32 - ancho as i32,
        y: arriba,
        ancho,
        alto,
    }
}

/// Lo que es un clic con el cajon abierto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clic {
    /// Dentro: es del cajon.
    Dentro,
    /// En el boton de la cabecera que lo abre y lo cierra: el boton lo
    /// cierra (cerrarlo antes lo volveria a abrir).
    Boton,
    /// Fuera: lo cierra.
    Fuera,
}

/// **Que es un clic en `p`** con el cajon en `cajon` y su boton de la
/// cabecera en `boton` (en la ventana del chat).
pub fn que_es_el_clic(p: Punto, cajon: Rect, boton: Rect) -> Clic {
    if cajon.contiene(p) {
        Clic::Dentro
    } else if boton.contiene(p) {
        Clic::Boton
    } else {
        Clic::Fuera
    }
}

/// **El cajon ya colocado**: su marco en la ventana del chat y donde cae
/// cada cosa de dentro (la disposicion de `lista_lateral`, con
/// su sitio de sombra a la izquierda, por fuera del marco).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cajon {
    pub marco: Rect,
    pub disp: Disposicion,
    sombra: u32,
}

impl Cajon {
    /// Para el marco `marco` (el de [`marco`]), con el buscador, el boton de
    /// cerrar, `acciones` acciones del chat y `secciones[n]` filas en cada
    /// seccion (las vacias, con `vacias`, dicen que no hay; con `nada` y sin
    /// ninguna fila, una sola linea lo dice: dentro de un chat que aun no
    /// tiene cuadernos, clases ni reuniones).
    pub fn nuevo(
        marco: Rect,
        escala_por_cien: u32,
        acciones: usize,
        secciones: &[usize],
        vacias: bool,
        nada: bool,
    ) -> Cajon {
        let sombra = e(SOMBRA_LOGICA, escala_por_cien);
        let disp = Disposicion::con(
            marco.ancho + sombra,
            marco.alto,
            Lado::Derecha,
            escala_por_cien,
            Opciones {
                buscador: true,
                botones: 1,
                vacias,
                acciones,
                nada,
            },
            secciones,
        );
        Cajon {
            marco,
            disp,
            sombra,
        }
    }

    /// Donde cae el (0, 0) de la disposicion en la ventana del chat: lo que
    /// hay que desplazar para pintarla (sin contar lo que se corre al
    /// entrar).
    pub fn origen(&self) -> Punto {
        Punto {
            x: self.marco.x - self.sombra as i32,
            y: self.marco.y,
        }
    }

    /// Un punto de la ventana del chat, en el de la disposicion.
    pub fn local(&self, p: Punto) -> Punto {
        let o = self.origen();
        Punto {
            x: p.x - o.x,
            y: p.y - o.y,
        }
    }

    /// **Cuanto se corre a la derecha** con `progreso` (0 fuera, 1 dentro):
    /// fuera del todo, pasado el borde de la columna.
    pub fn corrido(&self, progreso: f32, escala_por_cien: u32) -> f32 {
        let fuera = (self.marco.ancho + e(AIRE, escala_por_cien) + self.sombra) as f32;
        (1.0 - progreso.clamp(0.0, 1.0)) * fuera
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(x: i32, y: i32, ancho: u32, alto: u32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    /// La columna del chat y su cabecera, de 56 de alto.
    fn columna(x: i32, ancho: u32) -> (Rect, Rect) {
        (r(x, 32, ancho, 700), r(x, 32, ancho, 56))
    }

    #[test]
    fn en_una_ventana_ancha_mide_lo_suyo_pegado_a_la_derecha() {
        let (chat, cab) = columna(300, 900);
        let m = marco(chat, cab, 100);
        assert_eq!(m.ancho, ANCHO_LOGICO);
        assert_eq!(m.derecha(), chat.derecha() - AIRE as i32);
        // Bajo la cabecera, hasta abajo, con su aire.
        assert_eq!(m.y, cab.abajo() + AIRE as i32);
        assert_eq!(m.abajo(), chat.abajo() - AIRE as i32);
        // A otra escala, todo crece con ella.
        let m2 = marco(r(0, 0, 2000, 1400), r(0, 0, 2000, 112), 200);
        assert_eq!(m2.ancho, 2 * ANCHO_LOGICO);
        assert_eq!(m2.y, 112 + 2 * AIRE as i32);
    }

    #[test]
    fn en_una_ventana_estrecha_se_queda_con_casi_todo_el_ancho() {
        // La de la captura del dueno: unos 450 de ancho.
        let (chat, cab) = columna(0, 450);
        let m = marco(chat, cab, 100);
        assert_eq!(m.ancho, ANCHO_LOGICO, "340 de 450: casi todo");
        assert!(m.x - chat.x >= DEJA_A_LA_VISTA as i32);
        // Mas estrecha: deja su franja a la izquierda mientras no baje del
        // minimo.
        let (chat, cab) = columna(0, 360);
        let m = marco(chat, cab, 100);
        assert_eq!(m.ancho, 360 - 2 * AIRE - DEJA_A_LA_VISTA);
        // Y por debajo del minimo, el minimo aunque tape la franja.
        let (chat, cab) = columna(0, 290);
        assert_eq!(marco(chat, cab, 100).ancho, ANCHO_MINIMO);
        // Caso negativo: nunca mas que la columna.
        let (chat, cab) = columna(0, 200);
        let m = marco(chat, cab, 100);
        assert_eq!(m.ancho, 200 - 2 * AIRE);
        assert!(m.x >= chat.x);
    }

    #[test]
    fn sin_columna_no_hay_cajon() {
        let m = marco(r(500, 0, 0, 0), r(500, 0, 0, 0), 100);
        assert_eq!((m.ancho, m.alto), (0, 0));
        // Una columna tan baja que solo cabe la cabecera, tampoco.
        let m = marco(r(0, 0, 600, 60), r(0, 0, 600, 56), 100);
        assert_eq!(m.alto, 0);
    }

    #[test]
    fn el_clic_dentro_en_su_boton_o_fuera() {
        let cajon = r(100, 100, 300, 500);
        let boton = r(350, 40, 48, 46);
        assert_eq!(
            que_es_el_clic(Punto { x: 150, y: 300 }, cajon, boton),
            Clic::Dentro
        );
        assert_eq!(
            que_es_el_clic(Punto { x: 360, y: 60 }, cajon, boton),
            Clic::Boton
        );
        assert_eq!(
            que_es_el_clic(Punto { x: 50, y: 300 }, cajon, boton),
            Clic::Fuera
        );
        // Justo pasado su borde derecho, ya fuera.
        assert_eq!(
            que_es_el_clic(Punto { x: 400, y: 300 }, cajon, boton),
            Clic::Fuera
        );
    }

    #[test]
    fn su_lista_cae_dentro_del_marco_y_los_puntos_se_pasan_bien() {
        let (chat, cab) = columna(0, 450);
        let c = Cajon::nuevo(marco(chat, cab, 100), 100, 3, &[2, 0, 1], true, false);
        // El panel de la disposicion es justo el marco.
        let o = c.origen();
        assert_eq!(c.disp.panel.x + o.x, c.marco.x);
        assert_eq!(c.disp.panel.ancho, c.marco.ancho);
        assert_eq!(c.disp.panel.alto, c.marco.alto);
        // Lleva el buscador y un boton (cerrar), al borde de dentro.
        assert!(c.disp.buscador.is_some());
        assert_eq!(c.disp.botones.len(), 1);
        let b = c.disp.botones[0];
        assert!(c.disp.panel.contiene(Punto { x: b.x, y: b.y }));
        // Un punto de la ventana sobre el boton cae en el boton.
        let en_ventana = Punto {
            x: b.x + o.x + 3,
            y: b.y + o.y + 3,
        };
        assert_eq!(c.disp.boton_en(c.local(en_ventana)), Some(0));
        // La primera accion, a la vista y pulsable.
        let (primera, _) = c.disp.contenido[1];
        let v = c.disp.a_la_ventana(primera, 0);
        let p = Punto {
            x: v.x + o.x + 10,
            y: v.y + o.y + 10,
        };
        assert_eq!(c.disp.accion_en(c.local(p), 0), Some(0));
    }

    #[test]
    fn dentro_de_un_chat_sin_nada_una_sola_linea_lo_dice() {
        use crate::lista_lateral::Puesto;
        let (chat, cab) = columna(0, 900);
        let c = Cajon::nuevo(marco(chat, cab, 100), 100, 2, &[], true, true);
        let puestos: Vec<Puesto> = c.disp.contenido.iter().map(|(_, p)| *p).collect();
        assert_eq!(
            puestos,
            vec![
                Puesto::Acciones,
                Puesto::Accion(0),
                Puesto::Accion(1),
                Puesto::Nada
            ]
        );
        // Con algo que ensenar, la linea no sale.
        let con = Cajon::nuevo(marco(chat, cab, 100), 100, 0, &[1, 0, 0], true, true);
        assert!(!con.disp.contenido.iter().any(|(_, p)| *p == Puesto::Nada));
    }

    #[test]
    fn entra_desde_fuera_de_la_columna() {
        let (chat, cab) = columna(0, 900);
        let c = Cajon::nuevo(marco(chat, cab, 100), 100, 0, &[], true, false);
        assert_eq!(c.corrido(1.0, 100), 0.0);
        // Fuera del todo, su borde izquierdo (y su sombra) pasa el de la
        // columna.
        let fuera = c.corrido(0.0, 100);
        assert!(c.origen().x as f32 + fuera >= chat.derecha() as f32);
        assert!(c.corrido(0.5, 100) > 0.0 && c.corrido(0.5, 100) < fuera);
        // Fuera de 0..1, no se pasa.
        assert_eq!(c.corrido(2.0, 100), 0.0);
        assert_eq!(c.corrido(-1.0, 100), fuera);
    }
}
