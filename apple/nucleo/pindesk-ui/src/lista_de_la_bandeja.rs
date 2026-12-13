//! **La ventana de la bandeja temporal** (12-dic-2026), como logica pura:
//! donde va cada cosa y que hay bajo el raton. Es la bandeja sola, sin
//! visor: una columna con su cabecera (el titulo, «⋯» y cerrar), la pista
//! de como se usa y las filas del historial, que se desplazan; vacia, un
//! hueco grande de «suelta aqui».
//!
//! Las filas miden lo mismo que en la barra de los visores
//! ([`crate::panel_de_marcos::ALTO_FILA`]): es la misma bandeja.
//!
//! **13-dic-2026** (la bandeja en todo Windows): debajo de la cabecera va
//! una **barra de botones** con texto (en reposo «Seleccionar», «Agrupar»
//! las capturas y «Limpiar»; eligiendo varios, «Copiar», «Quitar» y
//! «Listo») y la logica de **elegir varios** ([`Seleccion`]: Ctrl+clic,
//! Mayus+clic, casillas, todo y nada) y del **doble clic** ([`DobleClic`]),
//! que es la misma en la ventana y en la barra de los visores.
//!
//! Y **dos secciones** bajo la cabecera, «Historial · n» y «Marcos · n»
//! ([`Zona::Seccion`]): la segunda recoge los marcos de los visores,
//! agrupados por documento, con una fila de cabecera mas baja por cada uno
//! ([`Lista::colocar_con`], [`ALTO_CABECERA_DOC`]).

use std::collections::BTreeSet;

use crate::lista_de_marcos::Caja;
use crate::panel_de_marcos::{ALTO_FILA, HUECO_FILA, PASO_DE_RUEDA};

/// El ancho de la ventana, en pixeles logicos.
pub const ANCHO: f32 = 300.0;
/// La cabecera (titulo y botones) y la linea de la pista.
pub const CABECERA: f32 = 46.0;
/// La barra de botones con texto, debajo de la cabecera.
pub const BOTONES: f32 = 34.0;
/// Las dos secciones («Historial» y «Marcos»), debajo de la cabecera.
pub const SECCIONES: f32 = 32.0;
/// La fila de cabecera de un documento en «Marcos» (su nombre).
pub const ALTO_CABECERA_DOC: f32 = 26.0;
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
    /// El boton `k` (0, 1 o 2) de la barra de botones: lo que hace depende
    /// de si se esta eligiendo (ver el modulo).
    Boton(usize),
    /// La seccion `k`: 0, el historial; 1, los marcos.
    Seccion(usize),
}

/// **Donde va cada cosa** en una ventana de `ancho` x `alto` (pixeles) con
/// `n` filas, desplazada `desplazado`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lista {
    pub cabecera: Caja,
    pub cerrar: Caja,
    pub mas: Caja,
    /// Los tres botones con texto de la barra, de izquierda a derecha.
    pub botones: [Caja; 3],
    /// Las dos secciones, «Historial» y «Marcos».
    pub secciones: [Caja; 2],
    pub pista: Caja,
    /// Donde se ven las filas (lo que se recorta al pintar).
    pub contenido: Caja,
    pub filas: Vec<Caja>,
    /// Vacia: el hueco de soltar.
    pub vacia: Option<Caja>,
    pub alto_total: f32,
}

impl Lista {
    /// Con `n` filas iguales.
    pub fn colocar(tam: (f32, f32), e: f32, n: usize, desplazado: f32) -> Lista {
        Lista::colocar_con(tam, e, &vec![false; n], desplazado)
    }

    /// Con una fila por cada elemento de `cabeceras`: las que son `true`
    /// son la cabecera de un documento (mas bajas).
    pub fn colocar_con(
        (ancho, alto): (f32, f32),
        e: f32,
        cabeceras: &[bool],
        desplazado: f32,
    ) -> Lista {
        let n = cabeceras.len();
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
        let hueco_sec = 4.0 * e;
        let ancho_sec = ((ancho - 2.0 * relleno - hueco_sec) / 2.0).max(1.0);
        let secciones = [0, 1].map(|k| Caja {
            x: relleno + k as f32 * (ancho_sec + hueco_sec),
            y: cabecera.alto + 2.0 * e,
            ancho: ancho_sec,
            alto: (SECCIONES - 4.0) * e,
        });
        let barra_y = cabecera.alto + SECCIONES * e;
        let hueco = 6.0 * e;
        let ancho_boton = ((ancho - 2.0 * relleno - 2.0 * hueco) / 3.0).max(1.0);
        let botones = [0, 1, 2].map(|k| Caja {
            x: relleno + k as f32 * (ancho_boton + hueco),
            y: barra_y + 3.0 * e,
            ancho: ancho_boton,
            alto: (BOTONES - 6.0) * e,
        });
        let pista = Caja {
            x: relleno,
            y: barra_y + BOTONES * e,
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
        let alto_de = |cab: bool| if cab { ALTO_CABECERA_DOC } else { ALTO_FILA } * e;
        let alto_filas: f32 = cabeceras.iter().map(|c| alto_de(*c) + HUECO_FILA * e).sum();
        let alto_total = if n == 0 {
            contenido.alto
        } else {
            relleno * 2.0 + alto_filas - HUECO_FILA * e
        };
        let desplazado = desplazado.clamp(0.0, (alto_total - contenido.alto).max(0.0));
        let mut y = contenido.y + relleno - desplazado;
        let filas = cabeceras
            .iter()
            .map(|c| {
                let caja = Caja {
                    x: relleno,
                    y,
                    ancho: interior,
                    alto: alto_de(*c),
                };
                y += caja.alto + HUECO_FILA * e;
                caja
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
            botones,
            secciones,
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
        if let Some(k) = self.botones.iter().position(|c| c.contiene(q)) {
            return Zona::Boton(k);
        }
        if let Some(k) = self.secciones.iter().position(|c| c.contiene(q)) {
            return Zona::Seccion(k);
        }
        if self.contenido.contiene(q)
            && let Some(k) = self.filas.iter().position(|c| c.contiene(q))
        {
            return Zona::Fila(k);
        }
        Zona::Fondo
    }
}

/// **Lo que hay que hacer tras un clic en una fila** ([`Seleccion::clic`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrasElClic {
    /// Un clic sin teclas: queda elegida sola y se copia (13-dic-2026, el
    /// dueno: «con un solo clic al elemento lo copie de nuevo»).
    Copiar(u64),
    /// Cambio lo elegido (Ctrl, Mayus o con las casillas): solo repintar.
    Elegir,
}

/// **Lo elegido de la bandeja**, por la clave estable de cada fila (no por
/// su sitio: la lista cambia mientras se mira). Como el Explorador:
///
/// - un clic sin teclas elige esa sola (y se copia);
/// - **Ctrl+clic** la pone o la quita y la deja de ancla;
/// - **Mayus+clic** elige el rango desde el ancla;
/// - con las **casillas** puestas (el boton «Seleccionar», para quien va
///   solo con el raton), un clic simple la pone o la quita;
/// - **Ctrl+A** todo y **Esc** nada.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seleccion {
    elegidas: BTreeSet<u64>,
    ancla: Option<u64>,
    /// Con las casillas a la vista.
    pub casillas: bool,
}

impl Seleccion {
    /// Un clic en la fila `clave` con Ctrl o Mayus pulsadas; `orden`, las
    /// claves en el orden en que se ven.
    pub fn clic(&mut self, clave: u64, ctrl: bool, mayus: bool, orden: &[u64]) -> TrasElClic {
        if mayus && let Some(ancla) = self.ancla {
            let (a, b) = (
                orden.iter().position(|c| *c == ancla),
                orden.iter().position(|c| *c == clave),
            );
            if let (Some(a), Some(b)) = (a, b) {
                let (a, b) = (a.min(b), a.max(b));
                if !ctrl {
                    self.elegidas.clear();
                }
                self.elegidas.extend(orden[a..=b].iter().copied());
                return TrasElClic::Elegir;
            }
        }
        if ctrl || mayus || self.casillas {
            self.alternar(clave);
            self.ancla = Some(clave);
            return TrasElClic::Elegir;
        }
        self.elegidas.clear();
        self.elegidas.insert(clave);
        self.ancla = Some(clave);
        TrasElClic::Copiar(clave)
    }

    /// La pone o la quita.
    pub fn alternar(&mut self, clave: u64) {
        if !self.elegidas.remove(&clave) {
            self.elegidas.insert(clave);
        }
    }

    pub fn todas(&mut self, orden: &[u64]) {
        self.elegidas = orden.iter().copied().collect();
    }

    /// Nada elegido y sin casillas (`Esc`, «Listo»).
    pub fn ninguna(&mut self) {
        self.elegidas.clear();
        self.ancla = None;
        self.casillas = false;
    }

    pub fn contiene(&self, clave: u64) -> bool {
        self.elegidas.contains(&clave)
    }

    pub fn cuantas(&self) -> usize {
        self.elegidas.len()
    }

    /// Si se esta eligiendo (varias, o con las casillas): la barra de
    /// botones cambia a «Copiar», «Quitar» y «Listo».
    pub fn eligiendo(&self) -> bool {
        self.casillas || self.elegidas.len() > 1
    }

    /// Olvida las que ya no estan en `orden`.
    pub fn retener(&mut self, orden: &[u64]) {
        self.elegidas.retain(|c| orden.contains(c));
        if self.ancla.is_some_and(|a| !orden.contains(&a)) {
            self.ancla = None;
        }
    }

    /// **Lo que se lleva un gesto sobre la fila `clave`** (arrastrar, el
    /// boton «Copiar»): todas las elegidas, en el orden en que se ven, si
    /// esa es una de ellas; si no, ella sola.
    pub fn las_de(&self, clave: u64, orden: &[u64]) -> Vec<u64> {
        if self.elegidas.len() > 1 && self.elegidas.contains(&clave) {
            self.en_orden(orden)
        } else {
            vec![clave]
        }
    }

    /// Las elegidas en el orden en que se ven.
    pub fn en_orden(&self, orden: &[u64]) -> Vec<u64> {
        orden
            .iter()
            .copied()
            .filter(|c| self.elegidas.contains(c))
            .collect()
    }
}

/// **El doble clic** sobre una fila: el segundo clic en la misma antes de
/// `tope_ms` (el `GetDoubleClickTime` de Windows) desde el primero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DobleClic {
    ultimo: Option<(u64, u64)>,
}

impl DobleClic {
    /// Un clic en `clave` a los `ahora_ms`: `true` si es el segundo de un
    /// doble clic (y entonces el siguiente vuelve a ser el primero).
    pub fn clic(&mut self, clave: u64, ahora_ms: u64, tope_ms: u64) -> bool {
        match self.ultimo {
            Some((c, t)) if c == clave && ahora_ms.saturating_sub(t) <= tope_ms => {
                self.ultimo = None;
                true
            }
            _ => {
                self.ultimo = Some((clave, ahora_ms));
                false
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elegir_como_en_el_explorador() {
        let orden = [10, 20, 30, 40, 50];
        let mut s = Seleccion::default();
        assert_eq!(s.clic(20, false, false, &orden), TrasElClic::Copiar(20));
        assert!(!s.eligiendo());
        // Ctrl+clic suma; Mayus+clic hace el rango desde el ancla.
        assert_eq!(s.clic(40, true, false, &orden), TrasElClic::Elegir);
        assert_eq!(s.en_orden(&orden), vec![20, 40]);
        assert!(s.eligiendo());
        assert_eq!(s.clic(50, false, true, &orden), TrasElClic::Elegir);
        assert_eq!(s.en_orden(&orden), vec![40, 50]);
        // Arrastrar una de las elegidas se lleva todas; otra, ella sola.
        assert_eq!(s.las_de(50, &orden), vec![40, 50]);
        assert_eq!(s.las_de(10, &orden), vec![10]);
        // Un clic simple vuelve a una sola (y se copia).
        assert_eq!(s.clic(30, false, false, &orden), TrasElClic::Copiar(30));
        assert_eq!(s.cuantas(), 1);
        s.todas(&orden);
        assert_eq!(s.cuantas(), 5);
        s.retener(&[10, 30]);
        assert_eq!(s.en_orden(&orden), vec![10, 30]);
        s.ninguna();
        assert_eq!(s.cuantas(), 0);
        // Caso negativo: con Ctrl, la misma dos veces se va.
        s.clic(10, true, false, &orden);
        s.clic(10, true, false, &orden);
        assert!(!s.contiene(10));
    }

    #[test]
    fn con_las_casillas_un_clic_simple_elige_y_no_copia() {
        let orden = [1, 2, 3];
        let mut s = Seleccion {
            casillas: true,
            ..Seleccion::default()
        };
        assert!(s.eligiendo());
        assert_eq!(s.clic(1, false, false, &orden), TrasElClic::Elegir);
        assert_eq!(s.clic(3, false, false, &orden), TrasElClic::Elegir);
        assert_eq!(s.en_orden(&orden), vec![1, 3]);
        // Caso negativo: «Listo» quita las casillas y lo elegido.
        s.ninguna();
        assert!(!s.casillas && !s.eligiendo());
    }

    #[test]
    fn el_doble_clic_es_en_la_misma_y_a_tiempo() {
        let mut d = DobleClic::default();
        assert!(!d.clic(7, 1000, 500));
        assert!(d.clic(7, 1400, 500));
        // El tercero vuelve a ser el primero.
        assert!(!d.clic(7, 1500, 500));
        // Caso negativo: tarde, u otra fila.
        assert!(!d.clic(7, 2100, 500));
        assert!(!d.clic(8, 2200, 500));
    }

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
        assert_eq!(l.zona(c(l.botones[0])), Zona::Boton(0));
        assert_eq!(l.zona(c(l.botones[2])), Zona::Boton(2));
        assert!(l.botones[2].x + l.botones[2].ancho <= 300.0 - RELLENO + 0.01);
        assert!(l.pista.y >= l.botones[0].abajo());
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

    #[test]
    fn las_secciones_y_las_cabeceras_de_documento() {
        let l = Lista::colocar_con((300.0, 600.0), 1.0, &[true, false, false, true, false], 0.0);
        let c = |r: Caja| (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
        assert_eq!(l.zona(c(l.secciones[0])), Zona::Seccion(0));
        assert_eq!(l.zona(c(l.secciones[1])), Zona::Seccion(1));
        assert!(l.secciones[0].y >= l.cabecera.abajo());
        assert!(l.botones[0].y >= l.secciones[0].abajo());
        assert!((l.filas[0].alto - ALTO_CABECERA_DOC).abs() < 0.01);
        assert!((l.filas[1].alto - ALTO_FILA).abs() < 0.01);
        assert!((l.filas[1].y - (l.filas[0].abajo() + HUECO_FILA)).abs() < 0.01);
        assert!((l.filas[4].y - (l.filas[3].abajo() + HUECO_FILA)).abs() < 0.01);
        assert_eq!(l.zona(c(l.filas[3])), Zona::Fila(3));
        // Caso negativo: sin cabeceras es lo mismo que `colocar`.
        assert_eq!(
            Lista::colocar_con((300.0, 600.0), 1.0, &[false; 3], 0.0),
            Lista::colocar((300.0, 600.0), 1.0, 3, 0.0)
        );
    }
}
