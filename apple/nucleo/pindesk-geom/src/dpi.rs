//! **La escala de Windows de cada monitor** (DPI mixto), como logica pura.
//!
//! El dueno: portatil de 14" 3K al 200 % y un monitor de 27" al 100 %. Los
//! visores tomaban la escala UNA vez, la del monitor principal, y al llevar
//! la ventana al otro monitor se quedaban del mismo tamano fisico y con las
//! barras y las letras a la escala vieja: «en el de 27" todo se ve MUY
//! grande». Lo que hay que saber hacer, sin Windows:
//!
//! - pasar el DPI que da Windows a tanto por ciento ([`escala_de_dpi`]);
//! - elegir el monitor de una ventana por su centro ([`monitor_de_rect`]);
//! - reescalar el tamano de la ventana al cambiar de DPI ([`reescalar`]);
//! - saber cuando NO tomar el rectangulo que sugiere Windows: a pantalla
//!   completa o maximizada la ventana ya ocupa su monitor
//!   ([`tomar_rect_sugerido`]);
//! - y, al tomarlo, que no vuelva al monitor de antes
//!   ([`centro_en_su_monitor`]).

use crate::monitores::{DisposicionMonitores, Monitor};
use crate::punto::Punto;
use crate::rect::Rect;

/// El DPI de referencia de Windows: 96 es el 100 %.
pub const DPI_BASE: u32 = 96;

/// El DPI de Windows en tanto por ciento (96 -> 100, 192 -> 200). Un DPI 0
/// (la ventana ya no existe) da 100.
pub fn escala_de_dpi(dpi: u32) -> u32 {
    if dpi == 0 {
        100
    } else {
        (dpi * 100 + DPI_BASE / 2) / DPI_BASE
    }
}

/// El factor (pixeles fisicos por pixel logico) de un tanto por ciento.
pub fn factor(escala_por_cien: u32) -> f32 {
    escala_por_cien.max(1) as f32 / 100.0
}

/// Si la escala `nueva` (por cien) es otra que la `vieja` (factor): la
/// nueva como factor, o `None` si es la misma (o no es valida).
pub fn escala_cambiada(vieja: f32, nueva_por_cien: u32) -> Option<f32> {
    if nueva_por_cien == 0 {
        return None;
    }
    let nueva = factor(nueva_por_cien);
    ((nueva - vieja).abs() > 0.004).then_some(nueva)
}

/// El centro de un rectangulo.
pub fn centro(r: Rect) -> Punto {
    Punto {
        x: r.x + r.ancho as i32 / 2,
        y: r.y + r.alto as i32 / 2,
    }
}

/// **El monitor de una ventana**: el que contiene su centro; si el centro
/// cae en un hueco del escritorio virtual, el que mas comparte con ella; y
/// si no toca ninguno, el principal.
pub fn monitor_de_rect(d: &DisposicionMonitores, r: Rect) -> Option<&Monitor> {
    d.monitor_en(centro(r))
        .or_else(|| {
            d.monitores()
                .iter()
                .filter_map(|m| m.area.interseccion(r).map(|i| (i.area(), m)))
                .max_by_key(|(a, _)| *a)
                .map(|(_, m)| m)
        })
        .or_else(|| d.principal())
}

/// La escala (por cien) del monitor de una ventana; 100 sin monitores.
pub fn escala_de_rect(d: &DisposicionMonitores, r: Rect) -> u32 {
    monitor_de_rect(d, r).map_or(100, |m| m.escala_por_cien)
}

/// Una medida fisica de una escala a otra (redondeada, al menos 1).
pub fn medida(px: u32, de: u32, a: u32) -> u32 {
    if de == 0 || a == 0 {
        return px;
    }
    ((px as u64 * a as u64 + de as u64 / 2) / de as u64).max(1) as u32
}

/// **El rectangulo de una ventana al pasar de la escala `de` a la `a`**
/// (por cien): el mismo tamano logico, y el punto `ancla` (el raton que la
/// lleva, o su esquina) en el mismo sitio relativo de la ventana.
pub fn reescalar(area: Rect, de: u32, a: u32, ancla: Punto) -> Rect {
    if de == a || de == 0 || a == 0 {
        return area;
    }
    let ancho = medida(area.ancho, de, a);
    let alto = medida(area.alto, de, a);
    let mueve = |ancla: i32, origen: i32| {
        let d = (ancla - origen) as i64 * a as i64 / de as i64;
        ancla - d as i32
    };
    Rect {
        x: mueve(ancla.x, area.x),
        y: mueve(ancla.y, area.y),
        ancho,
        alto,
    }
}

/// **Si se toma el rectangulo que sugiere Windows** al cambiar de DPI
/// (`WM_DPICHANGED`). No si la ventana esta maximizada, o si cubre su
/// monitor entero (pantalla completa, el overlay de captura sobre todo el
/// escritorio): esas ya tienen el tamano de su monitor y encogerlas o
/// agrandarlas las sacaria de el.
pub fn tomar_rect_sugerido(ventana: Rect, monitor: Rect, maximizada: bool) -> bool {
    if maximizada || ventana.esta_vacio() {
        return false;
    }
    let cubre = ventana.izquierda() <= monitor.izquierda()
        && ventana.arriba() <= monitor.arriba()
        && ventana.derecha() >= monitor.derecha()
        && ventana.abajo() >= monitor.abajo();
    !cubre
}

/// **El rectangulo sugerido, con su centro dentro del monitor que le dio
/// la escala nueva.** Al llevar una ventana a caballo entre dos monitores,
/// Windows cambia la escala cuando la mayor parte pasa al otro; si el
/// rectangulo encogido (o agrandado) quedara con el centro en el de antes,
/// la escala volveria a cambiar y la ventana iria y vendria entre las dos
/// medidas. Se corre lo justo para que el centro caiga en `monitor`.
pub fn centro_en_su_monitor(r: Rect, monitor: Rect) -> Rect {
    if monitor.esta_vacio() {
        return r;
    }
    let c = centro(r);
    let cx = c.x.clamp(monitor.izquierda(), monitor.derecha() - 1);
    let cy = c.y.clamp(monitor.arriba(), monitor.abajo() - 1);
    Rect {
        x: r.x + (cx - c.x),
        y: r.y + (cy - c.y),
        ..r
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_rectangulo_sugerido_no_vuelve_al_monitor_de_antes() {
        let m100 = r(3000, -200, 2560, 1440);
        // Encogida a la mitad con la esquina quieta: el centro queda aun en
        // el portatil (x 2900) y la escala volveria a cambiar.
        let encogida = r(2500, 0, 800, 600);
        let puesta = centro_en_su_monitor(encogida, m100);
        assert_eq!(centro(puesta).x, 3000);
        assert_eq!((puesta.ancho, puesta.alto, puesta.y), (800, 600, 0));
        // Caso negativo: con el centro ya en su monitor no se mueve.
        let bien = r(3100, 0, 800, 600);
        assert_eq!(centro_en_su_monitor(bien, m100), bien);
        // Y de vuelta al portatil (a su izquierda): el centro, dentro.
        let portatil = r(0, 0, 3000, 2000);
        let agrandada = r(2600, 100, 1600, 1200);
        assert_eq!(centro(centro_en_su_monitor(agrandada, portatil)).x, 2999);
    }

    fn r(x: i32, y: i32, ancho: u32, alto: u32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    /// El portatil 3K al 200 % de principal y el 27" al 100 % a su derecha.
    fn portatil_y_monitor() -> DisposicionMonitores {
        DisposicionMonitores::nueva(vec![
            Monitor {
                id: 1,
                area: r(0, 0, 3000, 2000),
                area_trabajo: r(0, 0, 3000, 1900),
                escala_por_cien: 200,
                principal: true,
            },
            Monitor {
                id: 2,
                area: r(3000, -200, 2560, 1440),
                area_trabajo: r(3000, -200, 2560, 1400),
                escala_por_cien: 100,
                principal: false,
            },
        ])
    }

    #[test]
    fn el_dpi_pasa_a_tanto_por_ciento() {
        assert_eq!(escala_de_dpi(96), 100);
        assert_eq!(escala_de_dpi(120), 125);
        assert_eq!(escala_de_dpi(144), 150);
        assert_eq!(escala_de_dpi(168), 175);
        assert_eq!(escala_de_dpi(192), 200);
        // Caso negativo: una ventana muerta (DPI 0) no da escala 0.
        assert_eq!(escala_de_dpi(0), 100);
    }

    #[test]
    fn solo_cuenta_como_cambio_una_escala_distinta() {
        assert_eq!(escala_cambiada(2.0, 100), Some(1.0));
        assert_eq!(escala_cambiada(1.0, 150), Some(1.5));
        // Casos negativos: la misma escala, o 0, no es cambio.
        assert_eq!(escala_cambiada(2.0, 200), None);
        assert_eq!(escala_cambiada(1.25, 125), None);
        assert_eq!(escala_cambiada(1.0, 0), None);
    }

    #[test]
    fn la_ventana_es_del_monitor_de_su_centro_no_del_principal() {
        let d = portatil_y_monitor();
        // En el 27": su escala, no la del portatil (el fallo del dueno).
        assert_eq!(escala_de_rect(&d, r(3200, 0, 1200, 900)), 100);
        // Mas de media ventana en el portatil: la del portatil.
        assert_eq!(escala_de_rect(&d, r(2000, 100, 1600, 900)), 200);
        // A caballo con el centro justo pasado al 27".
        assert_eq!(escala_de_rect(&d, r(2500, 0, 1200, 600)), 100);
    }

    #[test]
    fn con_el_centro_en_un_hueco_manda_el_que_mas_comparte() {
        let d = portatil_y_monitor();
        // El 27" acaba en y = 1240; el portatil sigue hasta 2000: debajo del
        // 27" hay hueco. Centro en el hueco, casi toda la ventana en el 27".
        let v = r(3100, 1000, 400, 500);
        assert!(d.monitor_en(centro(v)).is_none());
        assert_eq!(monitor_de_rect(&d, v).map(|m| m.id), Some(2));
        // Fuera de todo: el principal.
        assert_eq!(
            monitor_de_rect(&d, r(-9000, -9000, 10, 10)).map(|m| m.id),
            Some(1)
        );
        // Sin monitores: 100.
        assert_eq!(
            escala_de_rect(&DisposicionMonitores::default(), r(0, 0, 10, 10)),
            100
        );
    }

    #[test]
    fn al_pasar_del_200_al_100_la_ventana_mide_la_mitad() {
        // Llevada por la esquina: la esquina se queda donde estaba.
        let v = r(3100, 100, 1600, 1800);
        let nueva = reescalar(v, 200, 100, Punto { x: 3100, y: 100 });
        assert_eq!(nueva, r(3100, 100, 800, 900));
        // Y de vuelta, al doble.
        assert_eq!(reescalar(nueva, 100, 200, Punto { x: 3100, y: 100 }), v);
    }

    #[test]
    fn el_raton_que_la_lleva_sigue_en_el_mismo_sitio_de_la_ventana() {
        // Cogida a 400 px de su borde izquierdo y 20 por encima (la barra va
        // fuera, arriba): al 100 %, a 200 y a 10.
        let v = r(3000, 200, 1600, 1800);
        let raton = Punto { x: 3400, y: 180 };
        let nueva = reescalar(v, 200, 100, raton);
        assert_eq!((nueva.x, nueva.y), (3200, 190));
        assert_eq!((nueva.ancho, nueva.alto), (800, 900));
        // Caso negativo: la misma escala no la toca.
        assert_eq!(reescalar(v, 150, 150, raton), v);
        assert_eq!(reescalar(v, 0, 100, raton), v);
    }

    #[test]
    fn las_medidas_redondean_y_nunca_son_cero() {
        assert_eq!(medida(1001, 200, 100), 501);
        assert_eq!(medida(1, 200, 100), 1);
        assert_eq!(medida(100, 100, 125), 125);
        assert_eq!(medida(100, 0, 125), 100);
    }

    #[test]
    fn a_pantalla_completa_o_maximizada_no_se_toma_lo_sugerido() {
        let monitor = r(3000, -200, 2560, 1440);
        // Una ventana normal: si.
        assert!(tomar_rect_sugerido(r(3100, 0, 800, 600), monitor, false));
        // Maximizada: no.
        assert!(!tomar_rect_sugerido(r(3100, 0, 800, 600), monitor, true));
        // Cubriendo el monitor entero (pantalla completa): no.
        assert!(!tomar_rect_sugerido(monitor, monitor, false));
        // El overlay de captura sobre todo el escritorio: tampoco.
        assert!(!tomar_rect_sugerido(r(0, -200, 5560, 2200), monitor, false));
        // Casi entera pero sin cubrirlo (un pixel menos de alto): si.
        assert!(tomar_rect_sugerido(
            r(3000, -200, 2560, 1439),
            monitor,
            false
        ));
    }
}
