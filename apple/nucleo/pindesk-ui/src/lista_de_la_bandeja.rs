//! **La ventana de la bandeja temporal** (12-dic-2026), como logica pura:
//! donde va cada cosa y que hay bajo el raton. Es la bandeja sola, sin
//! visor: una columna con su cabecera (el titulo, «⋯» y cerrar), la pista
//! de como se usa y las filas del historial, que se desplazan; vacia, un
//! hueco grande de «suelta aqui».
//!
//! Las filas miden lo mismo que en la barra de los visores
//! ([`crate::panel_de_marcos::ALTO_FILA`]): es la misma bandeja.

use crate::lista_de_marcos::Caja;
use crate::panel_de_marcos::{ALTO_FILA, HUECO_FILA, PASO_DE_RUEDA};

/// El ancho de la ventana, en pixeles logicos.
pub const ANCHO: f32 = 300.0;
/// La cabecera (titulo y botones) y la linea de la pista.
pub const CABECERA: f32 = 46.0;
pub const PISTA: f32 = 26.0;
pub const RELLENO: f32 = 10.0;
pub const LADO_BOTON: f32 = 28.0;

/// Que hay bajo el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    /// La cabecera sin botones: mover la ventana.
    Cabecera,
    Cerrar,
    /// «⋯»: vaciar el historial y abrir la carpeta.
    Mas,
    /// La fila `k` (en el orden en que se ve).
    Fila(usize),
    /// Lo demas de dentro (los huecos, el de soltar).
    Fondo,
}

/// **Donde va cada cosa** en una ventana de `ancho` x `alto` (pixeles) con
/// `n` filas, desplazada `desplazado`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lista {
    pub cabecera: Caja,
    pub cerrar: Caja,
    pub mas: Caja,
    pub pista: Caja,
    /// Donde se ven las filas (lo que se recorta al pintar).
    pub contenido: Caja,
    pub filas: Vec<Caja>,
    /// Vacia: el hueco de soltar.
    pub vacia: Option<Caja>,
    pub alto_total: f32,
}

impl Lista {
    pub fn colocar((ancho, alto): (f32, f32), e: f32, n: usize, desplazado: f32) -> Lista {
        let relleno = RELLENO * e;
        let lado = LADO_BOTON * e;
        let cabecera = Caja {
            x: 0.0,
            y: 0.0,
            ancho,
            alto: CABECERA * e,
        };
        let cerrar = Caja {
            x: ancho - relleno - lado,
            y: (cabecera.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        let mas = Caja {
            x: cerrar.x - lado - 4.0 * e,
            ..cerrar
        };
        let pista = Caja {
            x: relleno,
            y: cabecera.alto,
            ancho: (ancho - 2.0 * relleno).max(1.0),
            alto: PISTA * e,
        };
        let contenido = Caja {
            x: 0.0,
            y: pista.y + pista.alto,
            ancho,
            alto: (alto - pista.y - pista.alto).max(0.0),
        };
        let interior = (ancho - 2.0 * relleno).max(1.0);
        let paso = (ALTO_FILA + HUECO_FILA) * e;
        let alto_total = if n == 0 {
            contenido.alto
        } else {
            relleno * 2.0 + paso * n as f32 - HUECO_FILA * e
        };
        let desplazado = desplazado.clamp(0.0, (alto_total - contenido.alto).max(0.0));
        let y0 = contenido.y + relleno - desplazado;
        let filas = (0..n)
            .map(|k| Caja {
                x: relleno,
                y: y0 + paso * k as f32,
                ancho: interior,
                alto: ALTO_FILA * e,
            })
            .collect();
        let vacia = (n == 0).then(|| Caja {
            x: relleno,
            y: contenido.y + relleno,
            ancho: interior,
            alto: (contenido.alto - 2.0 * relleno).max(0.0),
        });
        Lista {
            cabecera,
            cerrar,
            mas,
            pista,
            contenido,
            filas,
            vacia,
            alto_total,
        }
    }

    pub fn desplazado_maximo(&self) -> f32 {
        (self.alto_total - self.contenido.alto).max(0.0)
    }

    /// Lo desplazado tras `muescas` de rueda (positivas, hacia arriba).
    pub fn rueda(&self, desplazado: f32, muescas: f32, e: f32) -> f32 {
        (desplazado - muescas * PASO_DE_RUEDA * e).clamp(0.0, self.desplazado_maximo())
    }

    pub fn zona(&self, q: (f32, f32)) -> Zona {
        if self.cerrar.contiene(q) {
            return Zona::Cerrar;
        }
        if self.mas.contiene(q) {
            return Zona::Mas;
        }
        if self.cabecera.contiene(q) {
            return Zona::Cabecera;
        }
        if self.contenido.contiene(q)
            && let Some(k) = self.filas.iter().position(|c| c.contiene(q))
        {
            return Zona::Fila(k);
        }
        Zona::Fondo
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_filas_van_una_debajo_de_otra_y_se_desplazan() {
        let l = Lista::colocar((300.0, 400.0), 1.0, 10, 0.0);
        assert_eq!(l.filas.len(), 10);
        assert!((l.filas[0].y - (l.contenido.y + RELLENO)).abs() < 0.01);
        assert!((l.filas[1].y - (l.filas[0].abajo() + HUECO_FILA)).abs() < 0.01);
        assert!(l.vacia.is_none());
        let max = l.desplazado_maximo();
        assert!(max > 0.0, "diez filas no caben en 400");
        assert!((l.rueda(0.0, -1.0, 1.0) - PASO_DE_RUEDA).abs() < 0.01);
        assert_eq!(l.rueda(0.0, -1000.0, 1.0), max);
        let d = Lista::colocar((300.0, 400.0), 1.0, 10, max);
        assert!((d.filas[9].abajo() + RELLENO - d.contenido.abajo()).abs() < 0.01);
        // Caso negativo: no se desplaza de mas ni hacia arriba.
        assert_eq!(l.rueda(0.0, 5.0, 1.0), 0.0);
    }

    #[test]
    fn que_hay_bajo_el_raton_y_la_vacia() {
        let l = Lista::colocar((300.0, 400.0), 1.0, 2, 0.0);
        let c = |r: Caja| (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
        assert_eq!(l.zona(c(l.cerrar)), Zona::Cerrar);
        assert_eq!(l.zona(c(l.mas)), Zona::Mas);
        assert_eq!(l.zona((20.0, 10.0)), Zona::Cabecera);
        assert_eq!(l.zona(c(l.filas[1])), Zona::Fila(1));
        assert_eq!(l.zona((150.0, 390.0)), Zona::Fondo);
        let v = Lista::colocar((300.0, 400.0), 1.0, 0, 0.0);
        assert!(v.filas.is_empty());
        let h = v.vacia.unwrap();
        assert!(h.alto > 200.0, "el hueco de soltar llena la ventana");
        // Caso negativo: una fila desplazada fuera de la vista no se pulsa.
        let d = Lista::colocar((300.0, 200.0), 1.0, 10, 1000.0);
        let arriba = d.filas[0];
        assert!(arriba.abajo() < d.contenido.y);
        assert_ne!(d.zona((20.0, d.cabecera.alto + 1.0)), Zona::Fila(0));
    }
}
