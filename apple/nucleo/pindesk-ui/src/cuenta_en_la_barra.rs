//! **«Iniciar sesión» en la barra de titulo del chat** (8-dic-2026, el
//! dueno: «que no entren ya con la cuenta porque no este disponible [...];
//! directamente entrar, y un boton visible»). Como el avatar de la lista de
//! chats de Android 0.278: PinDesk abre siempre directo y entrar es
//! opcional; sin sesion, una pastilla «Iniciar sesión» a la vista abre la
//! ventana de entrar de siempre (Google o el codigo por correo); con sesion,
//! el circulo con la inicial y el nombre lleva a Ajustes › Cuenta.
//!
//! Desde el 9-dic-2026 va en la fila del buscador de la lista, redonda y
//! a la izquierda de Sincronizar, como en Android
//! (`chat::Disposicion::boton_cuenta`). Aqui, sin pintar nada: cuando se ve
//! ([`boton`]), la letra del circulo ([`inicial`]) y la pastilla de la barra
//! de titulo de antes ([`sitio`]).

use pindesk_geom::Rect;

/// Lo que ensena la pastilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    /// Sin sesion: «Iniciar sesión» (abre la ventana de entrar).
    IniciarSesion,
    /// Esperando al navegador para entrar con Google: lo dice y, pulsada,
    /// vuelve a la ventana de entrar.
    Entrando,
    /// Con sesion: la inicial y el nombre (abre Ajustes › Cuenta).
    Cuenta,
}

/// **Si se ve y que ensena.** Sin servidor en la compilacion
/// (`configurado`: `false`) no hay a donde entrar: no se ve nada, nunca un
/// boton que lleve a «no disponible». Con la sesion dentro, la cuenta; sin
/// ella, «Iniciar sesión» (o que se esta esperando al navegador).
pub fn boton(configurado: bool, con_cuenta: bool, entrando: bool) -> Option<Boton> {
    if !configurado {
        None
    } else if con_cuenta {
        Some(Boton::Cuenta)
    } else if entrando {
        Some(Boton::Entrando)
    } else {
        Some(Boton::IniciarSesion)
    }
}

/// Lo que se le quita al alto de la barra, arriba y abajo (el del
/// interruptor, `interruptor::INTERRUPTOR_AIRE_Y`).
pub const AIRE_Y: u32 = 3;
/// El relleno a los lados del texto.
pub const RELLENO_X: u32 = 10;
/// Entre el circulo y el texto.
pub const HUECO: u32 = 6;
/// Lo que la separa del boton de minimizar.
pub const SEPARACION: u32 = 6;
/// Lo que se deja libre para el interruptor Chat · Funciones antes de
/// encoger la pastilla a solo el circulo (sus dos mitades de
/// `interruptor::INTERRUPTOR_MITAD`, con su aire).
pub const RESERVA_INTERRUPTOR: u32 = 2 * crate::interruptor::INTERRUPTOR_MITAD + 2 * AIRE_Y;
/// La letra del texto.
pub const TAM: f32 = 11.0;
/// Lo mas ancho que se deja al texto (un nombre largo se corta).
pub const TEXTO_MAXIMO: u32 = 180;

fn e(v: u32, escala: u32) -> u32 {
    v * escala / 100
}

/// Donde va la pastilla y como.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sitio {
    /// La pastilla entera (lo que se pulsa).
    pub caja: Rect,
    /// El circulo de la izquierda (el icono o la inicial).
    pub circulo: Rect,
    /// Donde va el texto; vacio si no cabe (solo el circulo).
    pub texto: Rect,
}

impl Sitio {
    /// Si quedo solo el circulo, sin texto.
    pub fn compacto(&self) -> bool {
        self.texto.ancho == 0
    }
}

/// **Donde va**: en la `barra` de titulo, acabando `SEPARACION` antes de
/// `hasta` (donde empiezan minimizar, maximizar y cerrar) y sin pasar de
/// `desde` (donde acaba el nombre del programa). `ancho_texto`: lo que mide
/// el texto ya medido (en pixeles fisicos; se corta en `TEXTO_MAXIMO`).
///
/// Entera si cabe dejando [`RESERVA_INTERRUPTOR`] al interruptor; si no,
/// solo el circulo (que se sigue viendo y pulsando); y si ni eso cabe,
/// `None`.
pub fn sitio(barra: Rect, desde: i32, hasta: i32, ancho_texto: u32, escala: u32) -> Option<Sitio> {
    if barra.ancho == 0 || barra.alto == 0 {
        return None;
    }
    let aire = e(AIRE_Y, escala);
    let alto = barra.alto.saturating_sub(2 * aire).max(1);
    let y = barra.y + aire as i32;
    let derecha = hasta - e(SEPARACION, escala) as i32;
    let texto = ancho_texto.min(e(TEXTO_MAXIMO, escala));
    let entera = alto + e(HUECO, escala) + texto + e(RELLENO_X, escala);
    let libre = derecha - desde;
    let (ancho, con_texto) = if texto > 0
        && libre >= (entera + e(RESERVA_INTERRUPTOR, escala) + e(SEPARACION, escala)) as i32
    {
        (entera, true)
    } else if libre >= alto as i32 {
        (alto, false)
    } else {
        return None;
    };
    let caja = Rect {
        x: derecha - ancho as i32,
        y,
        ancho,
        alto,
    };
    let circulo = Rect {
        ancho: alto,
        ..caja
    };
    let texto = if con_texto {
        Rect {
            x: circulo.derecha() + e(HUECO, escala) as i32,
            y,
            ancho: texto,
            alto,
        }
    } else {
        Rect {
            x: circulo.derecha(),
            y,
            ancho: 0,
            alto,
        }
    };
    Some(Sitio {
        caja,
        circulo,
        texto,
    })
}

/// **La letra del circulo** con sesion: la primera letra o cifra del nombre
/// (o del correo), en mayuscula. Sin ninguna, `None` (se pinta el icono de
/// persona).
pub fn inicial(nombre: &str) -> Option<String> {
    nombre
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn barra(ancho: u32) -> Rect {
        Rect {
            x: 0,
            y: 0,
            ancho,
            alto: 24,
        }
    }

    #[test]
    fn sin_servidor_no_hay_boton_nunca() {
        for con in [false, true] {
            for entrando in [false, true] {
                assert_eq!(boton(false, con, entrando), None);
            }
        }
    }

    #[test]
    fn sin_sesion_iniciar_y_con_sesion_la_cuenta() {
        assert_eq!(boton(true, false, false), Some(Boton::IniciarSesion));
        assert_eq!(boton(true, false, true), Some(Boton::Entrando));
        // Con la sesion dentro manda la cuenta, aunque quede algo esperando.
        assert_eq!(boton(true, true, false), Some(Boton::Cuenta));
        assert_eq!(boton(true, true, true), Some(Boton::Cuenta));
    }

    #[test]
    fn entera_pegada_a_minimizar_y_dentro_de_la_barra() {
        let b = barra(1000);
        let hasta = 1000 - 108;
        let s = sitio(b, 80, hasta, 70, 100).unwrap();
        assert!(!s.compacto());
        assert_eq!(s.caja.derecha(), hasta - SEPARACION as i32);
        assert_eq!(s.caja.y, AIRE_Y as i32);
        assert_eq!(s.caja.alto, 24 - 2 * AIRE_Y);
        assert_eq!(s.circulo.x, s.caja.x);
        assert_eq!(s.circulo.ancho, s.caja.alto);
        assert_eq!(s.texto.ancho, 70);
        assert!(s.texto.derecha() <= s.caja.derecha());
        assert!(s.texto.x >= s.circulo.derecha());
    }

    #[test]
    fn estrecha_solo_el_circulo_y_sin_sitio_nada() {
        // La ventana mas estrecha del chat (380): el interruptor necesita su
        // sitio, la pastilla se queda en el circulo y se sigue viendo.
        let s = sitio(barra(380), 80, 380 - 108, 90, 100).unwrap();
        assert!(s.compacto());
        assert_eq!(s.caja.ancho, s.caja.alto);
        assert!(s.caja.x >= 80);
        // Sin texto medido, tambien el circulo.
        assert!(sitio(barra(1000), 80, 892, 0, 100).unwrap().compacto());
        // Ni el circulo cabe: nada.
        assert_eq!(sitio(barra(120), 80, 100, 90, 100), None);
        assert_eq!(sitio(barra(0), 0, 0, 90, 100), None);
    }

    #[test]
    fn un_nombre_largo_se_corta_y_escala_con_el_monitor() {
        let s = sitio(barra(2000), 80, 1892, 900, 100).unwrap();
        assert_eq!(s.texto.ancho, TEXTO_MAXIMO);
        let b2 = Rect {
            alto: 48,
            ..barra(2000)
        };
        let s2 = sitio(b2, 160, 1784, 140, 200).unwrap();
        assert_eq!(s2.caja.alto, 48 - 2 * 2 * AIRE_Y);
        assert_eq!(s2.caja.derecha(), 1784 - 2 * SEPARACION as i32);
    }

    #[test]
    fn la_inicial_del_nombre_o_del_correo() {
        assert_eq!(inicial("ana lópez").as_deref(), Some("A"));
        assert_eq!(inicial("  _álvaro").as_deref(), Some("Á"));
        assert_eq!(inicial("7rios@x.com").as_deref(), Some("7"));
        assert_eq!(inicial(" .-_ "), None);
        assert_eq!(inicial(""), None);
    }
}
