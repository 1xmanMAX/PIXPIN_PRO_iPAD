//! **Una linea de texto que se edita** (el buscador de la lista y los campos
//! de «+ Punto»): la rayita, lo elegido, escribir, borrar, moverse por
//! letras y palabras, y pegar. Sin ventanas: la ventana le pasa las teclas.

/// Las teclas que entiende (los codigos virtuales de Windows).
pub mod vk {
    pub const RETROCESO: u32 = 0x08;
    pub const SUPRIMIR: u32 = 0x2E;
    pub const IZQUIERDA: u32 = 0x25;
    pub const DERECHA: u32 = 0x27;
    pub const INICIO: u32 = 0x24;
    pub const FIN: u32 = 0x23;
    pub const A: u32 = 0x41;
    pub const C: u32 = 0x43;
    pub const V: u32 = 0x56;
    pub const X: u32 = 0x58;
}

/// Lo que paso con una tecla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hecho {
    /// Cambio el texto.
    Cambiado,
    /// Solo se movio la rayita o lo elegido.
    Movido,
    /// Ctrl+V: que la ventana traiga el portapapeles ([`Campo::pegar`]).
    Pegar,
    /// Ctrl+C o Ctrl+X: esto va al portapapeles (con Ctrl+X ya se quito).
    Copiar(String),
    /// No es suya.
    Nada,
}

/// El texto, la rayita y donde empieza lo elegido (en letras).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Campo {
    letras: Vec<char>,
    pub rayita: usize,
    pub ancla: Option<usize>,
}

impl Campo {
    pub fn con(t: &str) -> Campo {
        let letras: Vec<char> = t.chars().collect();
        let n = letras.len();
        Campo {
            letras,
            rayita: n,
            ancla: None,
        }
    }

    pub fn texto(&self) -> String {
        self.letras.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.letras.len()
    }

    pub fn is_empty(&self) -> bool {
        self.letras.is_empty()
    }

    /// Todo elegido (al entrar con Tab, como en Windows).
    pub fn elegir_todo(&mut self) {
        self.ancla = Some(0);
        self.rayita = self.letras.len();
    }

    /// Lo elegido, de menor a mayor (vacio si nada).
    pub fn eleccion(&self) -> (usize, usize) {
        match self.ancla {
            Some(a) if a != self.rayita => (a.min(self.rayita), a.max(self.rayita)),
            _ => (self.rayita, self.rayita),
        }
    }

    fn quitar_eleccion(&mut self) -> bool {
        let (a, b) = self.eleccion();
        self.ancla = None;
        if a == b {
            return false;
        }
        self.letras.drain(a..b);
        self.rayita = a;
        true
    }

    /// Escribe una letra (las de control no).
    pub fn escribir(&mut self, c: char) -> bool {
        if c.is_control() {
            return false;
        }
        self.quitar_eleccion();
        self.letras.insert(self.rayita, c);
        self.rayita += 1;
        true
    }

    /// Pega `t` (sin saltos de linea) en la rayita.
    pub fn pegar(&mut self, t: &str) -> bool {
        let limpio: Vec<char> = t
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        if limpio.is_empty() {
            return false;
        }
        self.quitar_eleccion();
        for c in limpio {
            self.letras.insert(self.rayita, c);
            self.rayita += 1;
        }
        true
    }

    fn palabra(&self, desde: usize, adelante: bool) -> usize {
        let es = |i: usize| self.letras.get(i).is_some_and(|c| c.is_alphanumeric());
        let mut i = desde;
        if adelante {
            while i < self.letras.len() && !es(i) {
                i += 1;
            }
            while i < self.letras.len() && es(i) {
                i += 1;
            }
        } else {
            while i > 0 && !es(i - 1) {
                i -= 1;
            }
            while i > 0 && es(i - 1) {
                i -= 1;
            }
        }
        i
    }

    fn mover(&mut self, a: usize, shift: bool) {
        if shift {
            self.ancla.get_or_insert(self.rayita);
        } else {
            self.ancla = None;
        }
        self.rayita = a.min(self.letras.len());
    }

    /// **Una tecla**: las flechas, Inicio y Fin (con Mayus, eligiendo; con
    /// Ctrl, por palabras), Retroceso y Suprimir, y Ctrl+A, C, X y V.
    pub fn tecla(&mut self, v: u32, shift: bool, ctrl: bool) -> Hecho {
        let (a, b) = self.eleccion();
        match v {
            vk::IZQUIERDA => {
                let d = if !shift && a != b {
                    a
                } else if ctrl {
                    self.palabra(self.rayita, false)
                } else {
                    self.rayita.saturating_sub(1)
                };
                self.mover(d, shift);
                Hecho::Movido
            }
            vk::DERECHA => {
                let d = if !shift && a != b {
                    b
                } else if ctrl {
                    self.palabra(self.rayita, true)
                } else {
                    self.rayita + 1
                };
                self.mover(d, shift);
                Hecho::Movido
            }
            vk::INICIO => {
                self.mover(0, shift);
                Hecho::Movido
            }
            vk::FIN => {
                self.mover(self.letras.len(), shift);
                Hecho::Movido
            }
            vk::RETROCESO => {
                if self.quitar_eleccion() {
                    return Hecho::Cambiado;
                }
                if self.rayita == 0 {
                    return Hecho::Movido;
                }
                let desde = if ctrl {
                    self.palabra(self.rayita, false)
                } else {
                    self.rayita - 1
                };
                self.letras.drain(desde..self.rayita);
                self.rayita = desde;
                Hecho::Cambiado
            }
            vk::SUPRIMIR => {
                if self.quitar_eleccion() {
                    return Hecho::Cambiado;
                }
                if self.rayita >= self.letras.len() {
                    return Hecho::Movido;
                }
                let hasta = if ctrl {
                    self.palabra(self.rayita, true)
                } else {
                    self.rayita + 1
                };
                self.letras.drain(self.rayita..hasta);
                Hecho::Cambiado
            }
            vk::A if ctrl => {
                self.elegir_todo();
                Hecho::Movido
            }
            vk::C | vk::X if ctrl => {
                let t: String = if a == b {
                    self.texto()
                } else {
                    self.letras[a..b].iter().collect()
                };
                if v == vk::X {
                    if a == b {
                        self.letras.clear();
                        self.rayita = 0;
                    } else {
                        self.quitar_eleccion();
                    }
                }
                Hecho::Copiar(t)
            }
            vk::V if ctrl => Hecho::Pegar,
            _ => Hecho::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn escribir_borrar_y_moverse() {
        let mut c = Campo::con("1002");
        assert!(c.escribir(','));
        assert!(c.escribir('5'));
        assert_eq!(c.texto(), "1002,5");
        assert_eq!(c.tecla(vk::IZQUIERDA, false, false), Hecho::Movido);
        assert_eq!(c.tecla(vk::RETROCESO, false, false), Hecho::Cambiado);
        assert_eq!(c.texto(), "10025");
        c.tecla(vk::INICIO, false, false);
        c.tecla(vk::SUPRIMIR, false, false);
        assert_eq!(c.texto(), "0025");
        // Con Mayus se elige, y lo escrito lo cambia.
        c.tecla(vk::FIN, true, false);
        assert_eq!(c.eleccion(), (0, 4));
        c.escribir('7');
        assert_eq!(c.texto(), "7");
        // Al entrar con Tab, todo elegido: escribir lo cambia entero.
        let mut d = Campo::con("L1");
        d.elegir_todo();
        d.escribir('X');
        assert_eq!(d.texto(), "X");
        // Caso negativo: las de control no se escriben.
        assert!(!d.escribir('\r'));
        assert_eq!(d.tecla(0x70, false, false), Hecho::Nada);
    }

    #[test]
    fn copiar_cortar_pegar_y_palabras() {
        let mut c = Campo::con("Borde de losa");
        c.tecla(vk::RETROCESO, false, true);
        assert_eq!(c.texto(), "Borde de ");
        assert_eq!(
            c.tecla(vk::C, false, true),
            Hecho::Copiar("Borde de ".into())
        );
        assert_eq!(c.tecla(vk::V, false, true), Hecho::Pegar);
        assert!(c.pegar("muro\r\n"));
        assert_eq!(c.texto(), "Borde de muro");
        c.tecla(vk::A, false, true);
        assert_eq!(
            c.tecla(vk::X, false, true),
            Hecho::Copiar("Borde de muro".into())
        );
        assert!(c.is_empty());
    }
}
