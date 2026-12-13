//! **«Canciones»** (Android `e809a2d6`, el hueco «Canciones» de la barra
//! inferior; el usuario: «para cantar de forma sencilla»): la biblioteca de
//! audio solo con la musica, cada cancion en una fila alta con **su
//! portada** a la izquierda y un boton **«Cantar»** a la derecha que entra
//! al karaoke en un toque. Tocar el resto de la fila la hace sonar con las
//! demas detras, como siempre.
//!
//! Aqui, donde cae cada cosa (en px fisicos); lo pinta y lo hace
//! `ventana_chat.rs` (`pintar_biblioteca`).

use pindesk_geom::{Punto, Rect};

/// Lo alto de una fila (la portada cabe con su aire).
pub const FILA: u32 = 64;
/// El lado de la portada.
pub const PORTADA: u32 = 48;
/// Su radio.
pub const RADIO_PORTADA: f32 = 10.0;
/// El boton «Cantar»: ancho, alto y su radio (una pastilla).
pub const CANTAR_ANCHO: u32 = 104;
pub const CANTAR_ALTO: u32 = 36;
/// El aire a los lados de la lista.
pub const MARGEN: u32 = 12;
/// Lo que separa la portada del titulo.
pub const HUECO: u32 = 12;

/// Lo que hay bajo el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    /// La fila: suena.
    Fila(usize),
    /// Su «Cantar»: el karaoke.
    Cantar(usize),
}

/// **La lista** colocada en su `zona`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lista {
    pub zona: Rect,
    pub escala: u32,
}

impl Lista {
    fn e(&self, v: u32) -> u32 {
        v * self.escala / 100
    }

    /// La fila `n` con el desplazamiento ya restado (puede caer fuera).
    pub fn fila(&self, n: usize, scroll: i32) -> Rect {
        let alto = self.e(FILA);
        let m = self.e(MARGEN);
        Rect {
            x: self.zona.x + m as i32,
            y: self.zona.y + (n as i64 * alto as i64) as i32 - scroll,
            ancho: self.zona.ancho.saturating_sub(2 * m),
            alto,
        }
    }

    /// La portada de una fila, cuadrada y centrada en alto.
    pub fn portada(&self, fila: Rect) -> Rect {
        let lado = self.e(PORTADA).min(fila.alto);
        Rect {
            x: fila.x,
            y: fila.y + (fila.alto as i32 - lado as i32) / 2,
            ancho: lado,
            alto: lado,
        }
    }

    /// El «Cantar» de una fila, a la derecha. En una fila tan estrecha que
    /// no deja sitio al titulo, ninguno (y la fila entera suena).
    pub fn cantar(&self, fila: Rect) -> Rect {
        let ancho = self.e(CANTAR_ANCHO);
        let alto = self.e(CANTAR_ALTO).min(fila.alto);
        if fila.ancho < ancho + self.e(PORTADA) + 3 * self.e(HUECO) {
            return Rect {
                x: fila.derecha(),
                y: fila.y,
                ancho: 0,
                alto: 0,
            };
        }
        Rect {
            x: fila.derecha() - ancho as i32,
            y: fila.y + (fila.alto as i32 - alto as i32) / 2,
            ancho,
            alto,
        }
    }

    /// Donde va el texto (titulo y detalle): entre la portada y el boton.
    pub fn texto(&self, fila: Rect) -> Rect {
        let p = self.portada(fila);
        let c = self.cantar(fila);
        let x = p.derecha() + self.e(HUECO) as i32;
        let derecha = if c.ancho > 0 {
            c.x - self.e(HUECO) as i32
        } else {
            fila.derecha()
        };
        Rect {
            x,
            y: fila.y,
            ancho: (derecha - x).max(0) as u32,
            alto: fila.alto,
        }
    }

    /// Hasta donde se baja con `cuantas` filas.
    pub fn tope_scroll(&self, cuantas: usize) -> i32 {
        (cuantas as i64 * self.e(FILA) as i64 - self.zona.alto as i64).max(0) as i32
    }

    /// Que hay bajo `p`, de las `cuantas` filas.
    pub fn en(&self, p: Punto, cuantas: usize, scroll: i32) -> Option<Parte> {
        if !self.zona.contiene(p) {
            return None;
        }
        let n = (0..cuantas).find(|&n| self.fila(n, scroll).contiene(p))?;
        if self.cantar(self.fila(n, scroll)).contiene(p) {
            Some(Parte::Cantar(n))
        } else {
            Some(Parte::Fila(n))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista(ancho: u32, escala: u32) -> Lista {
        Lista {
            zona: Rect {
                x: 100,
                y: 50,
                ancho,
                alto: 400,
            },
            escala,
        }
    }

    fn centro(r: Rect) -> Punto {
        Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        }
    }

    #[test]
    fn la_portada_el_titulo_y_cantar_no_se_pisan() {
        for escala in [100, 150, 200] {
            let l = lista(500 * escala / 100, escala);
            let f = l.fila(0, 0);
            let (p, t, c) = (l.portada(f), l.texto(f), l.cantar(f));
            assert!(p.derecha() < t.x, "{p:?} {t:?}");
            assert!(t.derecha() < c.x, "{t:?} {c:?}");
            assert!(c.derecha() <= f.derecha());
            assert!(p.y >= f.y && p.abajo() <= f.abajo());
        }
    }

    #[test]
    fn cantar_y_la_fila_se_distinguen() {
        let l = lista(500, 100);
        let f = l.fila(2, 0);
        assert_eq!(l.en(centro(l.cantar(f)), 5, 0), Some(Parte::Cantar(2)));
        assert_eq!(l.en(centro(l.portada(f)), 5, 0), Some(Parte::Fila(2)));
        assert_eq!(l.en(centro(l.fila(7, 0)), 5, 0), None, "no hay fila 7");
        // Desplazada una fila, lo de debajo es la siguiente.
        let alto = FILA as i32;
        assert_eq!(l.en(centro(f), 5, alto), Some(Parte::Fila(3)));
    }

    #[test]
    fn muy_estrecha_no_lleva_cantar_y_toda_la_fila_suena() {
        let l = lista(150, 100);
        let f = l.fila(0, 0);
        assert_eq!(l.cantar(f).ancho, 0);
        assert_eq!(l.en(centro(f), 1, 0), Some(Parte::Fila(0)));
    }

    #[test]
    fn el_tope_deja_ver_la_ultima_entera() {
        let l = lista(500, 100);
        assert_eq!(l.tope_scroll(3), 0, "todo cabe");
        let tope = l.tope_scroll(20);
        assert_eq!(tope, 20 * FILA as i32 - 400);
        assert!(l.fila(19, tope).abajo() <= l.zona.abajo());
    }
}
