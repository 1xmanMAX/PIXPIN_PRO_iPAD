//! **Una lista de tareas en la burbuja del chat**, como en el movil
//! (`MensajesActivity.FilaDeMiniApp`, la rama `MiniApp.TAREAS`): el icono de
//! la lista y su titulo en negrita, y debajo **sus tareas enteras**, cada una
//! con su casilla, hasta ocho; de las que no caben, «y N más». Lo hecho,
//! tachado y apagado.
//!
//! El usuario (11-nov-2026): «que las listas de tareas se vean como en
//! android en el chat también». Antes, en el PC, la burbuja era una fila de
//! archivo con el nombre y «3 de 7»: para saber que faltaba habia que abrir
//! la lista, que es justo lo que el movil evita («una lista de la compra que
//! hay que abrir para ver qué falta no sirve en la conversación»).
//!
//! Aqui solo las cuentas, sin pintar ni leer el documento: que filas se
//! ensenan ([`Tarjeta::de`]) y donde cae cada pieza ([`disponer`]). El texto
//! que se ensena de cada tarea (sin su fecha, su hora ni sus imagenes) lo
//! pone quien llama, que es quien sabe leer el documento.

use pindesk_geom::{Punto, Rect};

/// Cuantas tareas caben en la burbuja (`FILAS_DE_LA_MINIAPP` del movil): las
/// que se ven de un vistazo; las demas se cuentan.
pub const FILAS: usize = 8;

/// Medidas en pixeles logicos (al 100 %), las del movil en dp.
///
/// La cabecera: el icono de 18 y el titulo de 15 en negrita.
pub const ICONO: u32 = 18;
pub const AIRE_ICONO: u32 = 6;
pub const TITULO_TAM: u32 = 15;
pub const CABECERA_ALTO: u32 = 24;
/// Una tarea: `padding(vertical = 3.dp)` y la casilla de 19.
pub const CASILLA: u32 = 19;
pub const AIRE_CASILLA: u32 = 6;
pub const FILA_ALTO: u32 = 25;
pub const TAREA_TAM: u32 = 14;
/// «y N más»: la letra de 12 con `padding(top = 2.dp)`.
pub const SOBRANTES_TAM: u32 = 12;
pub const SOBRANTES_ALTO: u32 = 18;
/// Lo menos que mide de ancho: con dos tareas cortas la tarjeta no se queda
/// en un sello (en el escritorio sobra sitio, y la fila se pulsa mejor).
pub const ANCHO_MIN: u32 = 200;
/// Lo que se le deja de aire a la derecha del texto mas largo.
pub const AIRE_DERECHA: u32 = 4;

/// Una tarea de la tarjeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    /// Su numero en el documento (desde 0): lo que se marca al pulsarla.
    pub indice: usize,
    /// Lo que se ensena.
    pub texto: String,
    pub hecha: bool,
}

/// Lo que se ensena de una lista: sus primeras [`FILAS`] tareas, en el orden
/// del documento (el del movil: la burbuja no reordena, la lista es la que
/// el usuario escribio), y cuantas quedan fuera.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tarjeta {
    pub titulo: String,
    pub filas: Vec<Fila>,
    /// Las que no caben («y N más»).
    pub sobrantes: usize,
    /// Cuantas hay en total y cuantas estan hechas, contando las de fuera.
    pub total: usize,
    pub hechas: usize,
}

impl Tarjeta {
    /// La tarjeta de una lista con ese titulo y esas tareas (lo que se ve de
    /// cada una y si esta hecha), en el orden del documento.
    pub fn de(titulo: impl Into<String>, tareas: impl IntoIterator<Item = (String, bool)>) -> Self {
        let mut t = Tarjeta {
            titulo: titulo.into(),
            ..Default::default()
        };
        for (indice, (texto, hecha)) in tareas.into_iter().enumerate() {
            t.total += 1;
            t.hechas += usize::from(hecha);
            if t.filas.len() < FILAS {
                t.filas.push(Fila {
                    indice,
                    texto,
                    hecha,
                });
            } else {
                t.sobrantes += 1;
            }
        }
        t
    }

    /// La fila que es la tarea `indice` del documento, si se ve.
    pub fn fila(&self, indice: usize) -> Option<&Fila> {
        self.filas.iter().find(|f| f.indice == indice)
    }
}

/// Donde cae una tarea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilaPuesta {
    /// La fila entera, de lado a lado: lo que se pulsa para marcarla.
    pub caja: Rect,
    pub casilla: Rect,
    /// Donde empieza su texto y cuanto puede ocupar.
    pub texto: Rect,
}

/// Donde cae cada pieza de la tarjeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disposicion {
    pub icono: Rect,
    pub titulo: Rect,
    pub filas: Vec<FilaPuesta>,
    /// El renglon de «y N más», si hay sobrantes.
    pub sobrantes: Option<Rect>,
    pub alto: u32,
}

impl Disposicion {
    /// Que tarea (su posicion en `filas`) hay en el punto `p`.
    pub fn fila_en(&self, p: Punto) -> Option<usize> {
        self.filas.iter().position(|f| f.caja.contiene(p))
    }
}

/// Lo alto de la tarjeta con `filas` tareas a la vista y sobrantes o no.
pub fn alto(filas: usize, sobrantes: bool, escala_por_cien: u32) -> u32 {
    let e = |v: u32| v * escala_por_cien / 100;
    e(CABECERA_ALTO) + filas as u32 * e(FILA_ALTO) + if sobrantes { e(SOBRANTES_ALTO) } else { 0 }
}

/// Lo ancho que quiere la tarjeta: lo que pide la cabecera (`ancho_titulo`
/// del titulo en su letra) o la tarea mas larga (`ancho_tarea`), lo que sea
/// mas, sin bajar de [`ANCHO_MIN`] ni pasar de `ancho_max`. Es el
/// `IntrinsicSize.Max` del movil: la tarjeta, del ancho de lo que lleva.
pub fn ancho(ancho_titulo: u32, ancho_tarea: u32, ancho_max: u32, escala_por_cien: u32) -> u32 {
    let e = |v: u32| v * escala_por_cien / 100;
    let cabecera = e(ICONO) + e(AIRE_ICONO) + ancho_titulo;
    let fila = e(CASILLA) + e(AIRE_CASILLA) + ancho_tarea;
    (cabecera.max(fila) + e(AIRE_DERECHA))
        .max(e(ANCHO_MIN))
        .min(ancho_max)
}

/// Coloca la tarjeta en `x, y` con `ancho` de sitio: la cabecera arriba, las
/// `filas` tareas debajo, una por renglon, y «y N más» al final si hay
/// `sobrantes`. Nada se invierte en un hueco pequeno: el texto se queda en
/// cero antes que salirse por la izquierda.
pub fn disponer(
    x: i32,
    y: i32,
    ancho: u32,
    filas: usize,
    sobrantes: bool,
    escala_por_cien: u32,
) -> Disposicion {
    let e = |v: u32| v * escala_por_cien / 100;
    let cabecera = e(CABECERA_ALTO);
    let icono = Rect {
        x,
        y: y + (cabecera.saturating_sub(e(ICONO)) / 2) as i32,
        ancho: e(ICONO),
        alto: e(ICONO),
    };
    let titulo_x = icono.derecha() + e(AIRE_ICONO) as i32;
    let titulo = Rect {
        x: titulo_x,
        y,
        ancho: ancho.saturating_sub((titulo_x - x).max(0) as u32),
        alto: cabecera,
    };
    let alto_fila = e(FILA_ALTO);
    let puestas = (0..filas)
        .map(|k| {
            let fy = y + cabecera as i32 + (k as u32 * alto_fila) as i32;
            let caja = Rect {
                x,
                y: fy,
                ancho,
                alto: alto_fila,
            };
            let casilla = Rect {
                x,
                y: fy + (alto_fila.saturating_sub(e(CASILLA)) / 2) as i32,
                ancho: e(CASILLA),
                alto: e(CASILLA),
            };
            let tx = casilla.derecha() + e(AIRE_CASILLA) as i32;
            FilaPuesta {
                caja,
                casilla,
                texto: Rect {
                    x: tx,
                    y: fy,
                    ancho: ancho.saturating_sub((tx - x).max(0) as u32),
                    alto: alto_fila,
                },
            }
        })
        .collect::<Vec<_>>();
    let abajo = y + cabecera as i32 + (filas as u32 * alto_fila) as i32;
    let sobrantes = sobrantes.then(|| Rect {
        x,
        y: abajo,
        ancho,
        alto: e(SOBRANTES_ALTO),
    });
    Disposicion {
        icono,
        titulo,
        filas: puestas,
        sobrantes,
        alto: alto(filas, sobrantes.is_some(), escala_por_cien),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tareas(n: usize, hechas: &[usize]) -> Vec<(String, bool)> {
        (0..n)
            .map(|i| (format!("t{i}"), hechas.contains(&i)))
            .collect()
    }

    #[test]
    fn ensena_las_ocho_primeras_en_su_orden_y_cuenta_las_demas() {
        let t = Tarjeta::de("La compra", tareas(11, &[1, 9]));
        assert_eq!(t.titulo, "La compra");
        assert_eq!(t.filas.len(), FILAS);
        let indices: Vec<usize> = t.filas.iter().map(|f| f.indice).collect();
        assert_eq!(indices, (0..8).collect::<Vec<_>>());
        assert_eq!(t.sobrantes, 3);
        // Lo hecho de fuera tambien cuenta.
        assert_eq!((t.total, t.hechas), (11, 2));
        assert!(t.filas[1].hecha && !t.filas[0].hecha);
    }

    #[test]
    fn una_lista_corta_no_tiene_sobrantes_y_una_vacia_tampoco_filas() {
        let t = Tarjeta::de("x", tareas(3, &[]));
        assert_eq!((t.filas.len(), t.sobrantes), (3, 0));
        let v = Tarjeta::de("vacia", Vec::new());
        assert!(v.filas.is_empty());
        assert_eq!((v.total, v.hechas, v.sobrantes), (0, 0, 0));
        // Caso limite: justo ocho, sin «y 0 más».
        assert_eq!(Tarjeta::de("", tareas(8, &[])).sobrantes, 0);
    }

    #[test]
    fn fila_busca_por_su_numero_del_documento() {
        let t = Tarjeta::de("x", tareas(10, &[]));
        assert_eq!(t.fila(7).map(|f| f.texto.as_str()), Some("t7"));
        // Caso negativo: la novena no se ve.
        assert!(t.fila(8).is_none());
    }

    #[test]
    fn el_alto_suma_cabecera_filas_y_sobrantes_y_escala() {
        assert_eq!(alto(0, false, 100), CABECERA_ALTO);
        assert_eq!(
            alto(3, true, 100),
            CABECERA_ALTO + 3 * FILA_ALTO + SOBRANTES_ALTO
        );
        assert_eq!(alto(2, false, 200), 2 * (CABECERA_ALTO + 2 * FILA_ALTO));
    }

    #[test]
    fn el_ancho_es_el_de_lo_mas_largo_con_su_minimo_y_su_tope() {
        // Corto: el minimo.
        assert_eq!(ancho(20, 30, 1000, 100), ANCHO_MIN);
        // Una tarea larga manda.
        assert_eq!(
            ancho(50, 300, 1000, 100),
            CASILLA + AIRE_CASILLA + 300 + AIRE_DERECHA
        );
        // El titulo largo manda.
        assert_eq!(
            ancho(400, 30, 1000, 100),
            ICONO + AIRE_ICONO + 400 + AIRE_DERECHA
        );
        // Nunca mas que la columna.
        assert_eq!(ancho(4000, 30, 320, 100), 320);
        // Con la escala, el minimo tambien crece.
        assert_eq!(ancho(0, 0, 10_000, 150), ANCHO_MIN * 3 / 2);
    }

    #[test]
    fn disponer_pone_cada_fila_debajo_de_la_anterior() {
        let d = disponer(10, 100, 240, 3, true, 100);
        assert_eq!(d.icono.x, 10);
        assert_eq!(d.titulo.x, 10 + (ICONO + AIRE_ICONO) as i32);
        assert_eq!(d.titulo.derecha(), 250);
        assert_eq!(d.filas.len(), 3);
        for (k, f) in d.filas.iter().enumerate() {
            assert_eq!(
                f.caja.y,
                100 + (CABECERA_ALTO + k as u32 * FILA_ALTO) as i32
            );
            assert_eq!((f.caja.x, f.caja.ancho), (10, 240));
            // La casilla, centrada en su renglon y a la izquierda.
            assert_eq!(f.casilla.x, 10);
            assert_eq!(f.casilla.y - f.caja.y, ((FILA_ALTO - CASILLA) / 2) as i32);
            assert_eq!(f.texto.x, 10 + (CASILLA + AIRE_CASILLA) as i32);
            assert_eq!(f.texto.derecha(), 250);
        }
        let s = d.sobrantes.unwrap();
        assert_eq!(s.y, d.filas[2].caja.abajo());
        assert_eq!(d.alto, alto(3, true, 100));
        assert_eq!(s.abajo(), 100 + d.alto as i32);
    }

    #[test]
    fn fila_en_encuentra_la_pulsada_y_nada_fuera() {
        let d = disponer(0, 0, 200, 2, false, 100);
        let medio = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        assert_eq!(d.fila_en(medio(d.filas[1].caja)), Some(1));
        assert_eq!(d.fila_en(medio(d.filas[0].casilla)), Some(0));
        // Caso negativo: la cabecera no es una tarea.
        assert_eq!(d.fila_en(medio(d.titulo)), None);
        assert!(d.sobrantes.is_none());
    }

    #[test]
    fn en_un_hueco_estrecho_nada_se_invierte() {
        let d = disponer(0, 0, 5, 1, false, 100);
        assert_eq!(d.titulo.ancho, 0);
        assert_eq!(d.filas[0].texto.ancho, 0);
    }
}
