//! **Las teselas** (dic-2026, el usuario: «al hacer zoom el texto se mueve un poquito y se ve borroso en partes; que
//! carguen rápido las nuevas partes»): la página a una escala se parte en una rejilla fija de cuadrados de `lado`
//! píxeles, y cada uno se pinta con su recorte de la lista de dibujo (que se interpreta una vez por página).
//!
//! **La geometría es exacta y la misma para todos**: el píxel (`px`, `py`) de la tesela (`x`, `y`) a `escala` cubre los
//! puntos de la vista `[(x·lado + px)/escala, (x·lado + px + 1)/escala)`. No hay redondeos en la posición de una
//! tesela: las de un nivel encajan sin costuras, y entre niveles (y con la hoja entera pintada a otra escala) lo mismo
//! cae en el mismo sitio. Quien muestra las teselas solo tiene que dibujarlas en ese rectángulo (en coma flotante).
//!
//! **La pirámide**: niveles discretos de aumento en pasos de √2 ([factor]); a un aumento se usa el primer nivel que lo
//! alcanza ([nivel_para]), así que como mucho se pinta un 41 % más de lado de lo que se ve, y moverse dentro de un
//! nivel no vuelve a pintar nada.
//!
//! [pintar_lote] pinta varias en paralelo (rayon, con la opción `paralelo`): cada hilo pinta teselas enteras, la lista y
//! las cachés (glifos, imágenes decodificadas y sus reducciones) se comparten.

use super::lista::M;
use super::{dibujar_con, Informe};
use crate::documento::Documento;
use crate::error::{Error, Resultado};
use std::sync::atomic::AtomicBool;

/// El lado de tesela que usa el teléfono: 256 px (256 KB en ARGB) se pinta en unos milisegundos y se cancela pronto.
pub const LADO_POR_DEFECTO: u32 = 256;

/// El nivel más alto que se acepta (2^(40/2) ≈ un millón de aumentos: más es un error de quien llama).
pub const NIVEL_MAXIMO: i32 = 40;

/// Una tesela de la rejilla de una escala: columna y fila (desde arriba a la izquierda de lo que se ve, ya girado).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tesela {
    pub x: i64,
    pub y: i64,
}

/// Cuánto amplía el nivel `n` sobre el 0: 2^(n/2) (pasos de √2; los pares son potencias de dos).
pub fn factor(nivel: i32) -> f64 {
    2f64.powf(nivel.clamp(-NIVEL_MAXIMO, NIVEL_MAXIMO) as f64 / 2.0)
}

/// El nivel más bajo que llega a `aumento` (aceptando ampliar hasta `tolerancia`, p. ej. 1,08: un 8 % estirado no se
/// nota y ahorra un nivel), sin pasar de `maximo`. Por debajo de 1, el 0.
pub fn nivel_para(aumento: f64, tolerancia: f64, maximo: i32) -> i32 {
    if !(aumento.is_finite() && aumento > 0.0) {
        return 0;
    }
    let objetivo = aumento / tolerancia.max(1.0);
    if objetivo <= 1.0 {
        return 0;
    }
    let n = (2.0 * objetivo.log2() - 1e-9).ceil() as i32;
    n.clamp(0, maximo.min(NIVEL_MAXIMO))
}

/// La transformación de la vista a los píxeles de la tesela `t`.
pub fn transformacion(escala: f64, lado: u32, t: Tesela) -> M {
    [escala, 0.0, 0.0, escala, -(t.x as f64 * lado as f64), -(t.y as f64 * lado as f64)]
}

/// El rectángulo de la vista (puntos) que cubre la tesela `t`: `[x0, y0, x1, y1]`.
pub fn caja(escala: f64, lado: u32, t: Tesela) -> [f64; 4] {
    let l = lado as f64;
    [t.x as f64 * l / escala, t.y as f64 * l / escala, (t.x + 1) as f64 * l / escala, (t.y + 1) as f64 * l / escala]
}

/// Columnas y filas de la rejilla de una página de `ancho`×`alto` puntos a `escala`.
pub fn rejilla(ancho: f64, alto: f64, escala: f64, lado: u32) -> (i64, i64) {
    let l = lado as f64;
    (((ancho * escala) / l).ceil().max(1.0) as i64, ((alto * escala) / l).ceil().max(1.0) as i64)
}

/// Las teselas que tocan la caja `[x0, y0, x1, y1]` de la vista, dentro de la rejilla de la página, **de la del centro
/// hacia fuera** (el orden en que conviene pintarlas).
pub fn cubren(caja: [f64; 4], ancho: f64, alto: f64, escala: f64, lado: u32) -> Vec<Tesela> {
    let l = lado as f64;
    let (cols, filas) = rejilla(ancho, alto, escala, lado);
    if !caja.iter().all(|v| v.is_finite()) || !(escala.is_finite() && escala > 0.0) {
        return Vec::new();
    }
    let x0 = ((caja[0] * escala / l).floor() as i64).clamp(0, cols - 1);
    let y0 = ((caja[1] * escala / l).floor() as i64).clamp(0, filas - 1);
    let x1 = (((caja[2] * escala / l).ceil() as i64) - 1).clamp(x0, cols - 1);
    let y1 = (((caja[3] * escala / l).ceil() as i64) - 1).clamp(y0, filas - 1);
    if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > 1 << 20 {
        return Vec::new();
    }
    let (cx, cy) = ((caja[0] + caja[2]) / 2.0 * escala / l, (caja[1] + caja[3]) / 2.0 * escala / l);
    let mut v: Vec<Tesela> = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| Tesela { x, y })).collect();
    v.sort_by(|a, b| {
        let da = (a.x as f64 + 0.5 - cx).powi(2) + (a.y as f64 + 0.5 - cy).powi(2);
        let db = (b.x as f64 + 0.5 - cx).powi(2) + (b.y as f64 + 0.5 - cy).powi(2);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b))
    });
    v
}

/// Pinta la tesela `t` de la página `pagina` a `escala` (píxeles por punto) en `destino` (`lado`×`lado`, RGBA
/// premultiplicado), con las letras normales (las finas son para la hoja entera: ver [super::dibujar_con]).
#[allow(clippy::too_many_arguments)]
pub fn pintar_tesela(doc: &Documento, pagina: usize, escala: f64, lado: u32, t: Tesela, destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>) -> Resultado<Informe> {
    if !(escala.is_finite() && escala > 0.0) || lado == 0 || lado > 4096 {
        return Err(Error::Formato("tesela no válida".into()));
    }
    dibujar_con(doc, pagina, transformacion(escala, lado, t), lado, lado, destino, fondo, cancelar, false)
}

/// **Pinta varias teselas de una página a la vez**, una detrás de otra en `destino` (`lado`×`lado`×4 bytes cada una):
/// en paralelo con la opción `paralelo` (rayon; `hilos` = 0, el reparto de rayon; si no, como mucho esos), y si no,
/// en este hilo. La lista de la página se hace una vez antes (los errores de la página salen aquí); cada tesela da su
/// [Informe] (con `cancelado` si se canceló a medias).
#[allow(clippy::too_many_arguments)]
pub fn pintar_lote(
    doc: &Documento, pagina: usize, escala: f64, lado: u32, teselas: &[Tesela], destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>,
) -> Resultado<Vec<Informe>> {
    pintar_lote_con_hilos(doc, pagina, escala, lado, teselas, destino, fondo, cancelar, 0)
}

/// [pintar_lote] con un tope de hilos (0: los de rayon).
#[allow(clippy::too_many_arguments)]
pub fn pintar_lote_con_hilos(
    doc: &Documento, pagina: usize, escala: f64, lado: u32, teselas: &[Tesela], destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>, hilos: usize,
) -> Resultado<Vec<Informe>> {
    if !(escala.is_finite() && escala > 0.0) || lado == 0 || lado > 4096 {
        return Err(Error::Formato("tesela no válida".into()));
    }
    let n = lado as usize * lado as usize * 4;
    if destino.len() < n * teselas.len() {
        return Err(Error::Formato("el destino no cabe las teselas".into()));
    }
    doc.lista_de_dibujo(pagina)?;
    let destino = &mut destino[..n * teselas.len()];
    let una = |(t, d): (&Tesela, &mut [u8])| pintar_tesela(doc, pagina, escala, lado, *t, d, fondo, cancelar);
    #[cfg(feature = "paralelo")]
    {
        use rayon::prelude::*;
        let hacer = |destino: &mut [u8]| -> Resultado<Vec<Informe>> { teselas.par_iter().zip(destino.par_chunks_mut(n)).map(una).collect() };
        if hilos == 0 || teselas.len() <= 1 {
            return hacer(destino);
        }
        match grupo(hilos) {
            Some(g) => g.install(|| hacer(destino)),
            None => hacer(destino),
        }
    }
    #[cfg(not(feature = "paralelo"))]
    {
        let _ = hilos;
        teselas.iter().zip(destino.chunks_mut(n)).map(una).collect()
    }
}

/// Un grupo de hilos de rayon por cada tope pedido (se hacen una vez y se guardan: el teléfono pide 1, 2 o 4).
#[cfg(feature = "paralelo")]
fn grupo(hilos: usize) -> Option<std::sync::Arc<rayon::ThreadPool>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static G: OnceLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> = OnceLock::new();
    let hilos = hilos.clamp(1, 64);
    let mut m = G.get_or_init(|| Mutex::new(HashMap::new())).lock().ok()?;
    if let Some(g) = m.get(&hilos) {
        return Some(g.clone());
    }
    let g = Arc::new(rayon::ThreadPoolBuilder::new().num_threads(hilos).thread_name(|i| format!("pixpinpdf-tesela-{i}")).build().ok()?);
    m.insert(hilos, g.clone());
    Some(g)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn niveles_de_la_piramide() {
        assert_eq!(nivel_para(1.0, 1.08, 30), 0);
        assert_eq!(nivel_para(1.05, 1.08, 30), 0);
        assert_eq!(nivel_para(1.3, 1.08, 30), 1);
        assert_eq!(nivel_para(2.0, 1.0, 30), 2);
        assert_eq!(nivel_para(2.1, 1.0, 30), 3);
        assert_eq!(nivel_para(8.0, 1.08, 30), 6);
        assert_eq!(nivel_para(1e9, 1.0, 12), 12);
        assert_eq!(nivel_para(f64::NAN, 1.0, 12), 0);
        for n in 0..20 {
            assert!(factor(nivel_para(factor(n), 1.0, 40)) >= factor(n) * 0.999);
        }
        assert!((factor(4) - 4.0).abs() < 1e-12);
    }

    #[test]
    fn las_teselas_cubren_y_van_del_centro_afuera() {
        let v = cubren([100.0, 100.0, 300.0, 200.0], 595.0, 842.0, 2.0, 256);
        assert!(!v.is_empty());
        // Todo lo pedido está cubierto.
        for (x, y) in [(100.0, 100.0), (299.0, 199.0), (200.0, 150.0)] {
            assert!(v.iter().any(|t| {
                let c = caja(2.0, 256, *t);
                x >= c[0] && x < c[2] && y >= c[1] && y < c[3]
            }));
        }
        let c = caja(2.0, 256, v[0]);
        assert!(c[0] <= 200.0 && c[2] >= 200.0 && c[1] <= 150.0 && c[3] >= 150.0, "la primera es la del centro");
        // Y no salen de la página.
        let (cols, filas) = rejilla(595.0, 842.0, 2.0, 256);
        assert!(cubren([-1e6, -1e6, 1e6, 1e6], 595.0, 842.0, 2.0, 256).iter().all(|t| t.x >= 0 && t.y >= 0 && t.x < cols && t.y < filas));
    }
}
