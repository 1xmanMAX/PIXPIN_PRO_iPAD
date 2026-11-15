//! **Lo que se lee de cada burbuja, cuando se va a ver** (9-nov-2026). Al
//! abrir un chat se leia el lienzo de cada dibujo, cada pagina anotada y
//! cada foto con algo encima (`pindesk_motor2d::cargar`, el excalidraw
//! entero y su grafito cocido) y se guardaba mientras el chat siguiera
//! abierto: en un chat de clase con cien dibujos eran segundos al abrir y
//! decenas de megas quietos. Ahora se lee lo que se ve y lo de cerca, y lo
//! que se queda lejos se suelta cuando no cabe.
//!
//! Aqui va la cuenta, sin Win32 para probarla: que burbujas se ven, cuales
//! se van a ver pronto y cuales conviene guardar ([`ventana`]), y en que
//! orden leer las que faltan ([`a_leer`]).

use std::ops::Range;

use crate::desliz::{Sentido, a_precargar};
use crate::historial::Puesto;

/// Las pantallas por cada lado que se van leyendo antes de que se vean: las
/// mismas que las fotos (`PANTALLAS_DE_PRECARGA` del chat).
pub const PANTALLAS_CERCA: f32 = 2.0;

/// Las pantallas por cada lado que se guardan leidas aunque no quepan en el
/// presupuesto: volver un poco atras no vuelve a leer nada.
pub const PANTALLAS_GUARDADAS: f32 = 6.0;

/// Las burbujas (por su posicion en `puestos`) que importan ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ventana {
    /// Las que se ven.
    pub visibles: Range<usize>,
    /// Las de [`PANTALLAS_CERCA`] por cada lado, primero hacia donde se va.
    pub cerca: Vec<usize>,
    /// Las de [`PANTALLAS_GUARDADAS`] por cada lado (sin las que se ven): lo
    /// que no se suelta.
    pub guardadas: Vec<usize>,
}

/// **Que burbujas importan** con la vista en `scroll` y `alto_vista` pixeles
/// de alto, yendo hacia `sentido`.
pub fn ventana(puestos: &[Puesto], scroll: i32, alto_vista: u32, sentido: Sentido) -> Ventana {
    let abajo = scroll + alto_vista as i32;
    let primero = puestos.partition_point(|p| p.burbuja.abajo() < scroll);
    let fin = primero + puestos[primero..].partition_point(|p| p.arriba() <= abajo);
    Ventana {
        visibles: primero..fin,
        cerca: a_precargar(puestos, scroll, alto_vista, PANTALLAS_CERCA, sentido),
        guardadas: a_precargar(puestos, scroll, alto_vista, PANTALLAS_GUARDADAS, sentido),
    }
}

/// **En que orden leer lo que falta**: todas las que se ven y no estan
/// leidas (`por_leer`), y despues como mucho `tope_cerca` de las de cerca,
/// en su orden. El segundo valor dice si quedaron de cerca sin leer (otra
/// vuelta enseguida).
pub fn a_leer(
    visibles: impl IntoIterator<Item = usize>,
    cerca: &[usize],
    por_leer: impl Fn(usize) -> bool,
    tope_cerca: usize,
) -> (Vec<usize>, bool) {
    let mut v: Vec<usize> = visibles.into_iter().filter(|&i| por_leer(i)).collect();
    let mut de_cerca = cerca
        .iter()
        .copied()
        .filter(|&i| por_leer(i) && !v.contains(&i));
    let mut puestas = Vec::new();
    for i in de_cerca.by_ref() {
        if puestas.len() == tope_cerca {
            // Hay una mas que no entra en esta vuelta.
            v.extend(puestas);
            return (v, true);
        }
        puestas.push(i);
    }
    v.extend(puestas);
    (v, false)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::Rect;

    /// Burbujas de 100 de alto, una debajo de otra, desde y = 0.
    fn puestos(n: usize) -> Vec<Puesto> {
        (0..n)
            .map(|i| Puesto {
                burbuja: Rect {
                    x: 0,
                    y: i as i32 * 100,
                    ancho: 300,
                    alto: 100,
                },
                separador: None,
                nombre: None,
            })
            .collect()
    }

    #[test]
    fn se_ven_las_de_la_pantalla_y_cerca_las_de_dos_pantallas() {
        let p = puestos(100);
        // La vista de 1050 a 1350: se ven de la 10 a la 13.
        let v = ventana(&p, 1050, 300, Sentido::Abajo);
        assert_eq!(v.visibles, 10..14);
        // Dos pantallas (600) por cada lado: primero hacia abajo.
        assert_eq!(v.cerca.first(), Some(&14));
        assert!(v.cerca.contains(&19) && v.cerca.contains(&4));
        assert!(!v.cerca.contains(&21) && !v.cerca.contains(&3));
        // Las que se ven no estan en cerca.
        assert!(v.cerca.iter().all(|i| !v.visibles.contains(i)));
        // Las guardadas llegan mas lejos y contienen las de cerca.
        assert!(v.guardadas.contains(&31) && !v.guardadas.contains(&32));
        assert!(v.cerca.iter().all(|i| v.guardadas.contains(i)));
    }

    #[test]
    fn subiendo_se_lee_antes_lo_de_arriba() {
        let p = puestos(100);
        let v = ventana(&p, 1050, 300, Sentido::Arriba);
        assert_eq!(v.cerca.first(), Some(&9));
    }

    #[test]
    fn en_los_bordes_no_se_sale_de_la_lista() {
        let p = puestos(5);
        let v = ventana(&p, 0, 300, Sentido::Abajo);
        assert_eq!(v.visibles, 0..4);
        assert_eq!(v.cerca, vec![4]);
        // Sin burbujas, nada (caso negativo).
        let v = ventana(&[], 0, 300, Sentido::Abajo);
        assert_eq!(v.visibles, 0..0);
        assert!(v.cerca.is_empty() && v.guardadas.is_empty());
    }

    #[test]
    fn se_leen_todas_las_que_se_ven_y_pocas_de_cerca() {
        let por_leer = |i: usize| i % 2 == 0;
        let (v, quedan) = a_leer(10..14, &[14, 9, 15, 8, 16, 7, 18], por_leer, 2);
        assert_eq!(v, vec![10, 12, 14, 8]);
        assert!(quedan, "la 16 y la 18 quedan para otra vuelta");
        // Con sitio para todas, no queda nada.
        let (v, quedan) = a_leer(10..14, &[14, 9, 16], por_leer, 5);
        assert_eq!(v, vec![10, 12, 14, 16]);
        assert!(!quedan);
        // Todo leido (caso negativo): ni una ni otra vuelta.
        let (v, quedan) = a_leer(10..14, &[14, 16], |_| false, 2);
        assert!(v.is_empty() && !quedan);
    }

    #[test]
    fn las_que_se_ven_entran_aunque_no_quede_cupo_de_cerca() {
        let (v, quedan) = a_leer(0..3, &[3, 4], |_| true, 0);
        assert_eq!(v, vec![0, 1, 2]);
        assert!(quedan);
        // Lo que se ve y tambien esta en cerca no se lee dos veces.
        let (v, _) = a_leer(0..2, &[1, 2], |_| true, 5);
        assert_eq!(v, vec![0, 1, 2]);
    }
}
