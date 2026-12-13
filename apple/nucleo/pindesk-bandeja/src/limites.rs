//! **Lo mas que se guarda** y que se va al limpiar.
//!
//! La bandeja es temporal: sin tope se comeria el disco a fuerza de
//! capturas. Se limpia sola (al abrirla y al guardar algo): primero lo que
//! lleva mas de [`Limites::dias`] sin volver a guardarse y luego, si aun
//! sobran, lo mas viejo hasta quedar en [`Limites::elementos`] y
//! [`Limites::bytes`]. **Lo fijado no se va nunca**, aunque pase de todo.

use crate::modelo::Historial;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limites {
    /// Cuantos elementos sin fijar como mucho.
    pub elementos: usize,
    /// Lo que pesan como mucho las copias sin fijar.
    pub bytes: u64,
    /// Los dias que aguanta un elemento sin fijar.
    pub dias: u64,
    /// Lo mas grande que se **copia**: lo que pasa de aqui (un video de
    /// horas, un modelo enorme) y las carpetas se guardan como enlace al
    /// original.
    pub copia_maxima: u64,
}

impl Default for Limites {
    fn default() -> Self {
        Limites {
            elementos: 200,
            bytes: 2 * 1024 * 1024 * 1024,
            dias: 30,
            copia_maxima: 300 * 1024 * 1024,
        }
    }
}

const MS_DIA: u64 = 86_400_000;

impl Limites {
    /// **Que se va** del historial a la hora `ahora_ms`: los ids, de lo mas
    /// viejo a lo mas nuevo. No toca nada.
    pub fn a_limpiar(&self, h: &Historial, ahora_ms: u64) -> Vec<u64> {
        let tope_ms = self.dias.saturating_mul(MS_DIA);
        // Los que pueden irse, del mas viejo al mas nuevo.
        let mut sueltos: Vec<(u64, u64, u64)> = h
            .elementos
            .iter()
            .filter(|e| !e.fijado)
            .map(|e| (e.usado_ms.max(e.creado_ms), e.id, e.bytes))
            .collect();
        sueltos.sort();
        let mut fuera = Vec::new();
        let mut quedan = sueltos.len();
        let mut pesan: u64 = sueltos.iter().map(|s| s.2).sum();
        for (usado, id, bytes) in sueltos {
            let viejo = ahora_ms.saturating_sub(usado) > tope_ms;
            if viejo || quedan > self.elementos || pesan > self.bytes {
                fuera.push(id);
                quedan -= 1;
                pesan -= bytes;
            } else {
                break;
            }
        }
        fuera
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Elemento;

    fn h(v: &[(u64, u64, u64, bool)]) -> Historial {
        let mut h = Historial::default();
        for (id, usado, bytes, fijado) in v {
            h.meter(Elemento {
                id: *id,
                usado_ms: *usado,
                creado_ms: *usado,
                bytes: *bytes,
                fijado: *fijado,
                ..Elemento::default()
            });
        }
        h
    }

    #[test]
    fn se_va_lo_viejo_y_lo_que_sobra_pero_nunca_lo_fijado() {
        let l = Limites {
            elementos: 2,
            bytes: 1000,
            dias: 30,
            copia_maxima: 100,
        };
        let ahora = 100 * MS_DIA;
        // 1 es de hace 40 dias; 2 fijado y viejisimo; 3, 4 y 5 recientes.
        let hist = h(&[
            (1, ahora - 40 * MS_DIA, 10, false),
            (2, 0, 10, true),
            (3, ahora - 3 * MS_DIA, 10, false),
            (4, ahora - 2 * MS_DIA, 10, false),
            (5, ahora - MS_DIA, 10, false),
        ]);
        // El viejo por los dias y el 3 porque solo caben dos sueltos.
        assert_eq!(l.a_limpiar(&hist, ahora), vec![1, 3]);
    }

    #[test]
    fn el_peso_tambien_echa_lo_mas_viejo() {
        let l = Limites {
            elementos: 100,
            bytes: 250,
            dias: 30,
            copia_maxima: 100,
        };
        let hist = h(&[
            (1, 10, 100, false),
            (2, 20, 100, false),
            (3, 30, 100, false),
        ]);
        assert_eq!(l.a_limpiar(&hist, 40), vec![1]);
        // Caso negativo: dentro de los limites no se va nada.
        let hist = h(&[(1, 10, 100, false), (2, 20, 100, false)]);
        assert!(l.a_limpiar(&hist, 40).is_empty());
        // Caso negativo: lo fijado no cuenta ni se va, aunque pese mucho.
        let hist = h(&[(1, 10, 10_000, true), (2, 20, 100, false)]);
        assert!(l.a_limpiar(&hist, 40).is_empty());
    }
}
