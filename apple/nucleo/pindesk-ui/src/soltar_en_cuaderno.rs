//! **Donde cae lo que se arrastra a un cuaderno** (17-nov-2026, el usuario:
//! «que en Windows se pueda jalar y soltar al cuaderno directamente cualquier
//! documento, de forma que los pueda ordenar tambien todo de acuerdo a lo que
//! necesite»).
//!
//! Logica pura, la misma para lo que se arrastra dentro del cuaderno (una
//! pieza que cambia de sitio) y para lo que llega del Explorador: con las
//! cajas de las piezas tal como se pintaron y el cursor, dice si cae **entre
//! dos** (el hueco, con la raya de insercion que se pinta) o **dentro de un
//! subcuaderno** (la parte de en medio de su celda). En cuadricula el hueco
//! se elige por la fila y luego por la mitad de cada celda; en lista, por la
//! mitad de cada fila.
//!
//! Se llama una vez por fotograma con la ultima posicion del raton
//! (`docs/investigacion/2026-11-11-arrastre-del-lienzo.md`, §2): es recorrer
//! las cajas a la vista, nada que lea el disco.

use pindesk_geom::{Punto, Rect};

/// La raya que dice donde caeria: vertical entre dos celdas de la
/// cuadricula, horizontal entre dos filas de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linea {
    pub x: i32,
    pub y: i32,
    pub largo: u32,
    pub vertical: bool,
}

/// Donde cae lo que se suelta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Soltar {
    /// Entre dos: delante de la pieza `hueco` (`n`, al final), con su raya.
    Hueco { hueco: usize, linea: Option<Linea> },
    /// Dentro del subcuaderno de esa pieza.
    Dentro(usize),
}

/// Lo que se deja de margen a cada lado de la parte de en medio de un
/// subcuaderno: el primer y el ultimo cuarto son «entre dos».
const BORDE_DE_DENTRO: f32 = 0.25;

/// **Donde cae `p`** entre las piezas `cajas` (en su orden, como se
/// pintaron). `acoge(k)`: si la pieza `k` es un subcuaderno donde puede
/// entrar lo que se arrastra. `separacion`: el hueco entre dos celdas, para
/// poner la raya en medio. `reordenar`: si se puede soltar entre dos (no
/// mientras se busca o se filtra: el puesto que se ve no seria el suyo).
/// `None`: no cae en ningun sitio.
pub fn donde_soltar(
    cajas: &[Rect],
    acoge: impl Fn(usize) -> bool,
    p: Punto,
    en_lista: bool,
    separacion: u32,
    reordenar: bool,
) -> Option<Soltar> {
    // Dentro de un subcuaderno: la parte de en medio de su celda.
    if let Some(k) = cajas.iter().position(|c| c.contiene(p))
        && acoge(k)
    {
        let c = cajas[k];
        let (a, largo) = if en_lista {
            (p.y - c.y, c.alto)
        } else {
            (p.x - c.x, c.ancho)
        };
        let f = a as f32 / largo.max(1) as f32;
        if !reordenar || (BORDE_DE_DENTRO..=1.0 - BORDE_DE_DENTRO).contains(&f) {
            return Some(Soltar::Dentro(k));
        }
    }
    if !reordenar {
        return None;
    }
    let medio = (separacion / 2) as i32;
    let Some(&ultima) = cajas.last() else {
        return Some(Soltar::Hueco {
            hueco: 0,
            linea: None,
        });
    };
    let antes = |c: Rect| Linea {
        x: if en_lista { c.x } else { c.x - medio },
        y: if en_lista { c.y - medio } else { c.y },
        largo: if en_lista { c.ancho } else { c.alto },
        vertical: !en_lista,
    };
    let despues = |c: Rect| Linea {
        x: if en_lista { c.x } else { c.derecha() + medio },
        y: if en_lista { c.abajo() + medio } else { c.y },
        largo: if en_lista { c.ancho } else { c.alto },
        vertical: !en_lista,
    };
    if en_lista {
        let hueco = cajas
            .iter()
            .position(|c| p.y < c.y + c.alto as i32 / 2)
            .unwrap_or(cajas.len());
        let linea = match cajas.get(hueco) {
            Some(c) => antes(*c),
            None => despues(ultima),
        };
        return Some(Soltar::Hueco {
            hueco,
            linea: Some(linea),
        });
    }
    // La fila: la de la celda cuyo alto (con el hueco de debajo) cubre p.y;
    // por encima de todo, la primera; por debajo, la ultima.
    let inicio_de_fila = |k: usize| k == 0 || cajas[k].y != cajas[k - 1].y;
    let filas: Vec<usize> = (0..cajas.len()).filter(|&k| inicio_de_fila(k)).collect();
    let fila = filas
        .iter()
        .rposition(|&k| p.y >= cajas[k].y - medio)
        .unwrap_or(0);
    let desde = filas[fila];
    let hasta = filas.get(fila + 1).copied().unwrap_or(cajas.len());
    let en_la_fila = desde..hasta;
    match en_la_fila
        .clone()
        .find(|&k| p.x < cajas[k].x + cajas[k].ancho as i32 / 2)
    {
        Some(k) => Some(Soltar::Hueco {
            hueco: k,
            linea: Some(antes(cajas[k])),
        }),
        None => Some(Soltar::Hueco {
            hueco: hasta,
            linea: Some(despues(cajas[hasta - 1])),
        }),
    }
}

/// **Un arrastre que aun no lo es**: se pulsa en `desde` y solo cuenta como
/// arrastre al pasar del `umbral` (si no, es un clic). Esc lo cancela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrastre {
    pub desde: Punto,
    pub ahora: Punto,
    pub activo: bool,
}

impl Arrastre {
    pub fn nuevo(desde: Punto) -> Arrastre {
        Arrastre {
            desde,
            ahora: desde,
            activo: false,
        }
    }

    /// Lleva el arrastre a `p`. Devuelve si **acaba de empezar** a ser un
    /// arrastre de verdad (para capturar el raton o pintar el fantasma).
    pub fn mover(&mut self, p: Punto, umbral: i32) -> bool {
        self.ahora = p;
        if !self.activo
            && ((p.x - self.desde.x).abs() > umbral || (p.y - self.desde.y).abs() > umbral)
        {
            self.activo = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(x: i32, y: i32) -> Rect {
        Rect {
            x,
            y,
            ancho: 100,
            alto: 100,
        }
    }

    /// Tres columnas de 100 con 20 de hueco: dos filas, la segunda con dos.
    fn rejilla() -> Vec<Rect> {
        vec![r(0, 0), r(120, 0), r(240, 0), r(0, 120), r(120, 120)]
    }

    fn hueco(s: Option<Soltar>) -> usize {
        match s {
            Some(Soltar::Hueco { hueco, .. }) => hueco,
            otro => panic!("no es un hueco: {otro:?}"),
        }
    }

    #[test]
    fn en_cuadricula_el_hueco_sale_de_la_fila_y_la_mitad_de_la_celda() {
        let c = rejilla();
        let no = |_| false;
        let en = |x, y| hueco(donde_soltar(&c, no, Punto { x, y }, false, 20, true));
        assert_eq!(en(10, 50), 0, "mitad izquierda de la primera");
        assert_eq!(en(90, 50), 1, "mitad derecha de la primera");
        assert_eq!(en(115, 50), 1, "en el hueco entre dos");
        assert_eq!(en(330, 50), 3, "detras de la ultima de la fila");
        assert_eq!(en(500, 10), 3, "a la derecha de todo, en la fila");
        assert_eq!(en(10, 170), 3, "segunda fila, delante");
        assert_eq!(en(200, 170), 5, "segunda fila, al final");
        assert_eq!(en(20, -40), 0, "por encima de todo, la primera fila");
        assert_eq!(en(20, 900), 3, "por debajo, la ultima fila");
        // La raya: entre la 0 y la 1, en medio del hueco y del alto de la celda.
        match donde_soltar(&c, no, Punto { x: 90, y: 50 }, false, 20, true) {
            Some(Soltar::Hueco { linea: Some(l), .. }) => assert_eq!(
                l,
                Linea {
                    x: 110,
                    y: 0,
                    largo: 100,
                    vertical: true
                }
            ),
            otro => panic!("{otro:?}"),
        }
    }

    #[test]
    fn en_lista_el_hueco_sale_de_la_mitad_de_cada_fila() {
        let c: Vec<Rect> = (0..3)
            .map(|k| Rect {
                x: 0,
                y: k * 60,
                ancho: 400,
                alto: 50,
            })
            .collect();
        let en = |y| {
            hueco(donde_soltar(
                &c,
                |_| false,
                Punto { x: 30, y },
                true,
                10,
                true,
            ))
        };
        assert_eq!(en(10), 0);
        assert_eq!(en(40), 1);
        assert_eq!(en(130), 2);
        assert_eq!(en(150), 3);
        assert_eq!(en(999), 3);
        match donde_soltar(&c, |_| false, Punto { x: 0, y: 999 }, true, 10, true) {
            Some(Soltar::Hueco { linea: Some(l), .. }) => {
                assert!(!l.vertical);
                assert_eq!((l.y, l.largo), (175, 400), "debajo de la ultima");
            }
            otro => panic!("{otro:?}"),
        }
    }

    #[test]
    fn en_medio_de_un_subcuaderno_entra_y_en_su_borde_va_al_lado() {
        let c = rejilla();
        let sub = |k| k == 1;
        let en = |x, y, reordenar| donde_soltar(&c, sub, Punto { x, y }, false, 20, reordenar);
        assert_eq!(en(170, 50, true), Some(Soltar::Dentro(1)));
        assert_eq!(hueco(en(125, 50, true)), 1, "su borde izquierdo: delante");
        assert_eq!(hueco(en(215, 50, true)), 2, "su borde derecho: detras");
        // Filtrando no se reordena, pero se puede meter en el subcuaderno.
        assert_eq!(en(125, 50, false), Some(Soltar::Dentro(1)));
        assert_eq!(en(30, 50, false), None);
        // Caso negativo: una pieza que no es cuaderno no acoge.
        assert_eq!(hueco(en(50, 50, true)), 1);
    }

    #[test]
    fn sin_piezas_cae_al_principio() {
        assert_eq!(
            donde_soltar(&[], |_| false, Punto { x: 5, y: 5 }, false, 20, true),
            Some(Soltar::Hueco {
                hueco: 0,
                linea: None
            })
        );
    }

    #[test]
    fn el_arrastre_empieza_al_pasar_el_umbral() {
        let mut a = Arrastre::nuevo(Punto { x: 10, y: 10 });
        assert!(!a.mover(Punto { x: 14, y: 12 }, 6), "un clic que tiembla");
        assert!(!a.activo);
        assert!(a.mover(Punto { x: 30, y: 12 }, 6), "ahora si");
        assert!(!a.mover(Punto { x: 40, y: 12 }, 6), "y no vuelve a empezar");
        assert!(a.activo);
        assert_eq!(a.ahora, Punto { x: 40, y: 12 });
    }
}
