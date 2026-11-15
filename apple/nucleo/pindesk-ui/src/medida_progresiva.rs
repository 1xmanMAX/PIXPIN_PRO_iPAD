//! **Medir el historial poco a poco** (P4, 9-nov-2026). Al abrir un chat de
//! miles de mensajes se median todos en el primer fotograma: disponer el
//! texto de cada burbuja es lo caro, y en un i3 viejo el chat tardaba en
//! salir. Ahora se miden de verdad las de unas pantallas alrededor de donde
//! se va a mirar (abajo del todo, o donde se dejo, o el mensaje al que se
//! salta); las demas llevan un alto **estimado** y se van midiendo despues,
//! unos milisegundos por vuelta, de la mas cercana a la mas lejana. El ancla
//! del historial (`desliz`) absorbe lo que cambien las de encima, asi que lo
//! que se ve no se mueve.
//!
//! Aqui va la cuenta, sin fuentes ni Win32 para probarla: el alto estimado
//! ([`estimar`]), que tramo medir antes de pintar ([`zona`]) y en que orden
//! medir lo que queda ([`cercanas_primero`]).

use std::ops::Range;

use crate::historial::{self as h, Puesto};

/// Las pantallas que se miden de verdad antes de pintar el primer
/// fotograma: la que se ve y una por cada lado.
pub const PANTALLAS_AL_ABRIR: f32 = 3.0;

/// Lo que se puede gastar en cada vuelta midiendo lo estimado, en ms: con
/// esto el bucle sigue atendiendo al raton a 60 fotogramas por segundo.
pub const PRESUPUESTO_MS: u64 = 4;

/// Lo poco que se sabe de un mensaje sin medirlo: lo que cuesta mirarlo es
/// contar letras, no disponerlas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pista {
    /// Las letras de su texto.
    pub letras: usize,
    /// Los saltos de linea de su texto.
    pub saltos: usize,
    /// Lleva algo que se ve (una foto, un lienzo, una tabla).
    pub vista: bool,
    /// Lleva la fila de un archivo (una nota de voz, un PDF).
    pub fila: bool,
}

/// Lo que ocupa una letra de media y un renglon, al 100 % (la letra del
/// historial es de 13).
const LETRA_MEDIA: u32 = 7;
const RENGLON: u32 = 17;

/// **El alto (y el ancho) de una burbuja sin medirla**: los renglones que
/// darian sus letras en `ancho_contenido`, y lo que suele ocupar lo demas.
/// Solo tiene que parecerse: lo que se ve siempre esta medido de verdad.
pub fn estimar(p: Pista, ancho_contenido: u32, escala_por_cien: u32) -> (u32, u32) {
    let e = |v: u32| v * escala_por_cien / 100;
    let por_renglon = (ancho_contenido / e(LETRA_MEDIA).max(1)).max(1) as usize;
    let mut alto = e(RENGLON); // el renglon de la hora
    let mut ancho = e(60).min(ancho_contenido);
    if p.letras > 0 {
        let renglones = p.letras.div_ceil(por_renglon).saturating_add(p.saltos);
        alto += e(RENGLON) * renglones.min(400) as u32 + e(h::RELLENO_Y);
        let largo = if renglones > 1 {
            ancho_contenido
        } else {
            (p.letras as u32).saturating_mul(e(LETRA_MEDIA))
        };
        ancho = ancho.max(largo.min(ancho_contenido));
    }
    if p.vista {
        alto += e(h::VISTA_ALTO) + e(h::RELLENO_Y);
        ancho = ancho.max(e(h::VISTA_ANCHO).min(ancho_contenido));
    }
    if p.fila {
        alto += e(44) + e(h::RELLENO_Y);
        ancho = ancho.max(e(220).min(ancho_contenido));
    }
    (ancho, alto)
}

/// **El tramo de burbujas que se mide antes de pintar**: las que caen en
/// `pantallas` pantallas alrededor de la vista que empieza en `scroll` (la
/// que se ve y lo mismo por arriba y por abajo). Pegada abajo (o arriba),
/// el tramo no se sale del historial: se mira hacia dentro.
pub fn zona(
    puestos: &[Puesto],
    alto_total: u32,
    scroll: i32,
    alto_vista: u32,
    pantallas: f32,
) -> Range<usize> {
    let alto = alto_vista as i32;
    let largo = (alto_vista as f32 * pantallas.max(1.0)) as i32;
    let margen = (largo - alto) / 2;
    let mut arriba = scroll - margen;
    let mut abajo = scroll + alto + margen;
    if abajo > alto_total as i32 {
        arriba -= abajo - alto_total as i32;
        abajo = alto_total as i32;
    }
    if arriba < 0 {
        abajo -= arriba;
        arriba = 0;
    }
    tramo(puestos, arriba, abajo)
}

/// Las burbujas que asoman entre `arriba` y `abajo` (del documento).
pub fn tramo(puestos: &[Puesto], arriba: i32, abajo: i32) -> Range<usize> {
    let primero = puestos.partition_point(|p| p.burbuja.abajo() < arriba);
    let fin = primero + puestos[primero..].partition_point(|p| p.arriba() <= abajo);
    primero..fin
}

/// **Las estimadas, de la mas cercana a `vista` a la mas lejana**: una de
/// debajo, una de encima, y asi. Se para cuando quien la recorre se queda
/// sin tiempo.
pub fn cercanas_primero(
    estimadas: &[bool],
    vista: Range<usize>,
) -> impl Iterator<Item = usize> + '_ {
    let n = estimadas.len();
    let inicio = vista.start.min(n);
    let fin = vista.end.clamp(inicio, n);
    let dentro = (inicio..fin).filter(move |&k| estimadas[k]);
    let mut abajo = fin;
    let mut arriba = inicio;
    let mut turno_abajo = true;
    let fuera = std::iter::from_fn(move || {
        loop {
            let quedan_abajo = abajo < n;
            let quedan_arriba = arriba > 0;
            if !quedan_abajo && !quedan_arriba {
                return None;
            }
            let k = if (turno_abajo && quedan_abajo) || !quedan_arriba {
                abajo += 1;
                abajo - 1
            } else {
                arriba -= 1;
                arriba
            };
            turno_abajo = !turno_abajo;
            if estimadas[k] {
                return Some(k);
            }
        }
    });
    dentro.chain(fuera)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::Rect;

    fn columna(altos: &[u32]) -> Vec<Puesto> {
        let mut y = 0;
        altos
            .iter()
            .map(|&alto| {
                let p = Puesto {
                    burbuja: Rect {
                        x: 0,
                        y,
                        ancho: 100,
                        alto,
                    },
                    separador: None,
                    nombre: None,
                };
                y += alto as i32;
                p
            })
            .collect()
    }

    #[test]
    fn la_estimacion_crece_con_el_texto_y_con_lo_que_lleva() {
        let corta = estimar(
            Pista {
                letras: 10,
                ..Pista::default()
            },
            300,
            100,
        );
        let larga = estimar(
            Pista {
                letras: 2000,
                ..Pista::default()
            },
            300,
            100,
        );
        assert!(larga.1 > corta.1 * 10, "{corta:?} {larga:?}");
        assert_eq!(larga.0, 300, "una larga llena la columna");
        assert!(corta.0 < 300);
        let foto = estimar(
            Pista {
                vista: true,
                ..Pista::default()
            },
            300,
            100,
        );
        assert!(foto.1 >= h::VISTA_ALTO);
        // Al doble de escala, el doble de alto (mas o menos).
        let doble = estimar(
            Pista {
                letras: 10,
                ..Pista::default()
            },
            600,
            200,
        );
        assert!(doble.1 >= corta.1 * 2 - 2 && doble.1 <= corta.1 * 2 + 2);
        // Caso negativo: un texto descomunal no da un alto absurdo.
        let enorme = estimar(
            Pista {
                letras: usize::MAX / 2,
                ..Pista::default()
            },
            300,
            100,
        );
        assert!(enorme.1 < 10_000);
    }

    #[test]
    fn la_zona_son_tres_pantallas_alrededor_de_la_vista() {
        // Cien de 100; la vista (200 de alto) en 5000 ve la 50 y la 51.
        let p = columna(&[100; 100]);
        let z = zona(&p, 10_000, 5000, 200, 3.0);
        // Una pantalla (200) por cada lado: de 4800 a 5400.
        assert_eq!(z, 47..55);
        // Abajo del todo no se sale: se mide hacia arriba.
        let z = zona(&p, 10_000, 9800, 200, 3.0);
        assert_eq!(z.end, 100);
        assert!(z.start <= 94, "{z:?}");
        // Y arriba igual, hacia abajo.
        let z = zona(&p, 10_000, 0, 200, 3.0);
        assert_eq!(z.start, 0);
        assert!(z.end >= 6, "{z:?}");
        // Caso negativo: sin burbujas, nada.
        assert_eq!(zona(&[], 0, 0, 200, 3.0), 0..0);
    }

    #[test]
    fn se_mide_primero_lo_que_se_ve_y_luego_de_cerca_a_lejos() {
        let mut estimadas = vec![true; 10];
        estimadas[5] = false;
        let orden: Vec<usize> = cercanas_primero(&estimadas, 4..7).collect();
        // Las de la vista que faltan (la 4 y la 6), luego abajo, arriba...
        assert_eq!(orden, vec![4, 6, 7, 3, 8, 2, 9, 1, 0]);
        // Cada una una vez y ninguna medida.
        let mut todas = orden.clone();
        todas.sort_unstable();
        todas.dedup();
        assert_eq!(todas.len(), orden.len());
        assert!(!orden.contains(&5));
    }

    #[test]
    fn sin_estimadas_no_hay_nada_que_medir() {
        assert_eq!(cercanas_primero(&[false; 5], 1..3).count(), 0);
        assert_eq!(cercanas_primero(&[], 0..0).count(), 0);
        // Una vista que se sale de la lista no rompe nada.
        let orden: Vec<usize> = cercanas_primero(&[true; 3], 2..9).collect();
        assert_eq!(orden, vec![2, 1, 0]);
    }
}
