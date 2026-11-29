//! **Las cuentas del zoom del cronograma en el visor** (22-nov-2026).
//!
//! El usuario: la cabeza de la pagina (el plazo calendario, el avance, los
//! datos generales) se recolocaba al ancho de la ventana con cada paso del
//! zoom mientras la Gantt de debajo se ampliaba sin mas; el zoom iba a
//! tirones porque cada paso volvia a maquetar la pagina entera; y se podia
//! alejar hasta ver sobre todo papel en blanco.
//!
//! Ahora la pagina, dentro del visor, tiene **medidas fijas** (la cabeza
//! tambien: su ancho va en pixeles CSS, no en los de la ventana) y el zoom
//! es **una transformacion** de lo ya maquetado: mientras dura el gesto
//! solo cambia la escala y el desplazamiento de la capa (sin maquetar, sin
//! crear nada); al quedarse quieto se confirma una vez con el zoom del
//! navegador (`ZoomFactor`, que vuelve a pintar las letras nitidas a su
//! tamano) y, por debajo de lo que este deja (el 25 %), con el resto como
//! escala de la capa. Lo mas lejos es **ver la obra entera** ([`minimo`]),
//! centrada ([`encajar`]); no se puede arrastrar fuera de la vista.
//!
//! Estas son las cuentas, puras y probadas; el guion de la pagina
//! (`pagina::ALEJAR`) hace las mismas con las mismas constantes (una prueba
//! lo vigila) y el visor (`visor_html`) acota con [`zoom_del_navegador`] el
//! que se le pide.
//!
//! La rueda va como en el visor de planos (`pindesk_cad::acercar`): una
//! muesca acerca [`POR_MUESCA`] y la escala va suave hasta alli ([`paso`]);
//! el pellizco del panel tactil acerca la mitad ([`GANANCIA_DEL_PELLIZCO`]),
//! nunca mas de [`MAXIMO_POR_PASO`] de golpe, y en el acto.
//!
//! Las escalas son la **total**: pixeles de la pantalla por pixel CSS a un
//! zoom del 100 % (1 es el 100 %).

/// Cuanto acerca una muesca de la rueda del raton (la de los planos).
pub const POR_MUESCA: f64 = 1.25;

/// El pellizco acerca esta parte de lo que acercarian los dedos.
pub const GANANCIA_DEL_PELLIZCO: f64 = 0.5;

/// Lo mas que un solo paso del pellizco acerca o aleja.
pub const MAXIMO_POR_PASO: f64 = 1.15;

/// Lo que mide una muesca de la rueda en el `deltaY` del navegador.
pub const PX_POR_MUESCA: f64 = 100.0;

/// Lo mas cerca (el maximo del zoom de WebView2: el 500 %).
pub const ZOOM_MAXIMO: f64 = 5.0;

/// Lo menos que deja el zoom del navegador (el 25 %); por debajo, el resto
/// va en la escala de la capa ([`repartir`]).
pub const ZOOM_MINIMO_DEL_NAVEGADOR: f64 = 0.25;

/// La constante de tiempo del zoom suave de la rueda, en milisegundos.
pub const SUAVE_MS: f64 = 70.0;

/// Lo que tiene que estar quieto el gesto para confirmar el zoom (y pintar
/// las letras nitidas), en milisegundos.
pub const QUIETO_MS: f64 = 180.0;

/// **Cuanto acerca la rueda** con Ctrl (`dy`, el `deltaY` en pixeles; +
/// aleja, como el navegador): el factor de la escala (> 1 acerca) y si va
/// en el acto (el pellizco) en vez de suave (las muescas del raton).
pub fn factor_de_rueda(dy: f64, muesca: bool) -> (f64, bool) {
    if !dy.is_finite() || dy == 0.0 {
        return (1.0, false);
    }
    if muesca {
        return (POR_MUESCA.powf(-dy / PX_POR_MUESCA), false);
    }
    // El pellizco de Chromium llega como `deltaY = -100 * ln(escala)`.
    (factor_del_pellizco((-dy / PX_POR_MUESCA).exp()), true)
}

/// **El pellizco**, con su ganancia y acotado por paso: `dedos` es lo que
/// acercarian los dedos (> 1 acerca).
pub fn factor_del_pellizco(dedos: f64) -> f64 {
    if !(dedos.is_finite() && dedos > 0.0) {
        return 1.0;
    }
    dedos
        .powf(GANANCIA_DEL_PELLIZCO)
        .clamp(1.0 / MAXIMO_POR_PASO, MAXIMO_POR_PASO)
}

/// **Lo mas lejos**: la escala a la que la obra entera (`contenido`, en
/// pixeles CSS al 100 %, con su margen) cabe en la `vista` (pixeles CSS al
/// 100 %), en los dos sentidos. Si ya cabe al 100 %, el 100 %: no se aleja
/// para ver papel en blanco.
pub fn minimo(vista: [f64; 2], contenido: [f64; 2]) -> f64 {
    let eje = |v: f64, c: f64| {
        if v.is_finite() && c.is_finite() && v > 0.0 && c > 0.0 {
            v / c
        } else {
            1.0
        }
    };
    eje(vista[0], contenido[0])
        .min(eje(vista[1], contenido[1]))
        .clamp(1e-3, 1.0)
}

/// La escala entre [`minimo`] (`min`) y [`ZOOM_MAXIMO`].
pub fn acotar(escala: f64, min: f64) -> f64 {
    let min = if min.is_finite() && min > 0.0 {
        min.min(ZOOM_MAXIMO)
    } else {
        ZOOM_MINIMO_DEL_NAVEGADOR
    };
    if !escala.is_finite() {
        return min;
    }
    escala.clamp(min, ZOOM_MAXIMO)
}

/// **Como se reparte una escala**: el zoom del navegador (del 25 % al
/// 500 %) y lo que falta, que va en la escala de la capa (1 salvo por
/// debajo del 25 %).
pub fn repartir(escala: f64) -> (f64, f64) {
    let z = escala.clamp(ZOOM_MINIMO_DEL_NAVEGADOR, ZOOM_MAXIMO);
    (z, escala / z)
}

/// **El zoom que se le pone al navegador** cuando la pagina lo pide: un
/// numero de verdad, entre el 25 % y el 500 %. `None` si no lo es.
pub fn zoom_del_navegador(z: f64) -> Option<f64> {
    (z.is_finite() && z > 0.0).then(|| z.clamp(ZOOM_MINIMO_DEL_NAVEGADOR, ZOOM_MAXIMO))
}

/// **Donde va el borde del contenido en un eje**: `x0` es donde se queria
/// (pixeles de la vista), `tam` lo que mide ya escalado y `vista` lo que
/// mide la vista. Si cabe, centrado; si no, que no deje hueco (ni se vaya
/// de la vista): entre `vista - tam` y 0.
pub fn encajar(x0: f64, tam: f64, vista: f64) -> f64 {
    if !(x0.is_finite() && tam.is_finite() && vista.is_finite()) {
        return 0.0;
    }
    if tam <= vista {
        (vista - tam) / 2.0
    } else {
        x0.clamp(vista - tam, 0.0)
    }
}

/// **Acercar `f` veces alrededor de `punto`** (pixeles de la vista) una
/// vista que lleva el contenido con `escala` y desplazado `t`: la nueva
/// escala y el nuevo desplazamiento, con lo que estaba bajo el punto aun
/// bajo el punto.
pub fn acercar_en(escala: f64, t: [f64; 2], f: f64, punto: [f64; 2]) -> (f64, [f64; 2]) {
    if !(f.is_finite() && f > 0.0) {
        return (escala, t);
    }
    (
        escala * f,
        [
            punto[0] + (t[0] - punto[0]) * f,
            punto[1] + (t[1] - punto[1]) * f,
        ],
    )
}

/// **Un fotograma del zoom suave**: de `actual` hacia `destino` en `dt_ms`
/// milisegundos, en escala logaritmica (cada fotograma acerca la misma
/// parte, sea de cerca o de lejos). Muy cerca, el destino.
pub fn paso(actual: f64, destino: f64, dt_ms: f64) -> f64 {
    if !(actual.is_finite() && actual > 0.0) || !(destino.is_finite() && destino > 0.0) {
        return destino;
    }
    let falta = (destino / actual).ln();
    if falta.abs() < 2e-3 {
        return destino;
    }
    let k = 1.0 - (-dt_ms.max(0.0) / SUAVE_MS).exp();
    actual * (falta * k).exp()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn casi(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn la_rueda_y_el_pellizco_como_en_los_planos() {
        // Una muesca hacia arriba acerca 1,25 y va suave; dos hacia abajo
        // alejan 1,25².
        let (f, ya) = factor_de_rueda(-100.0, true);
        assert!(casi(f, 1.25) && !ya);
        assert!(casi(factor_de_rueda(200.0, true).0, 1.0 / 1.5625));
        // El pellizco: la mitad de lo de los dedos, en el acto.
        let (f, ya) = factor_de_rueda(-100.0 * 1.1f64.ln(), false);
        assert!(casi(f, 1.1f64.sqrt()) && ya);
        // Acotado por paso, en los dos sentidos.
        assert!(casi(factor_de_rueda(-1000.0, false).0, MAXIMO_POR_PASO));
        assert!(casi(
            factor_de_rueda(1000.0, false).0,
            1.0 / MAXIMO_POR_PASO
        ));
        // Caso negativo: nada, o basura, no mueve.
        assert_eq!(factor_de_rueda(0.0, true), (1.0, false));
        assert_eq!(factor_de_rueda(f64::NAN, false), (1.0, false));
        assert_eq!(factor_del_pellizco(-2.0), 1.0);
    }

    #[test]
    fn lo_mas_lejos_es_ver_la_obra_entera() {
        // Una Gantt de 2000 x 6000 en una vista de 1000 x 750: lo alto manda.
        let m = minimo([1000.0, 750.0], [2000.0, 6000.0]);
        assert!(casi(m, 0.125));
        assert!(casi(acotar(0.01, m), 0.125));
        assert!(casi(acotar(0.5, m), 0.5));
        assert!(casi(acotar(9.0, m), ZOOM_MAXIMO));
        // Si cabe al 100 %, no se aleja mas.
        assert!(casi(minimo([1600.0, 900.0], [1200.0, 800.0]), 1.0));
        // La ventana crece: el minimo sube (y el zoom de antes se acota).
        let mayor = minimo([2000.0, 1500.0], [2000.0, 6000.0]);
        assert!(mayor > m && casi(acotar(m, mayor), 0.25));
        // Caso negativo: sin medidas, el 100 %; sin minimo, el del navegador.
        assert!(casi(minimo([0.0, 0.0], [f64::NAN, 10.0]), 1.0));
        assert!(casi(acotar(0.1, f64::NAN), ZOOM_MINIMO_DEL_NAVEGADOR));
        assert!(casi(acotar(f64::INFINITY, 0.5), 0.5));
    }

    #[test]
    fn el_zoom_se_reparte_entre_el_navegador_y_la_capa() {
        assert_eq!(repartir(1.5), (1.5, 1.0));
        let (z, r) = repartir(0.125);
        assert!(casi(z, 0.25) && casi(r, 0.5) && casi(z * r, 0.125));
        assert_eq!(repartir(5.0), (5.0, 1.0));
        assert_eq!(zoom_del_navegador(0.1), Some(0.25));
        assert_eq!(zoom_del_navegador(1.3), Some(1.3));
        assert_eq!(zoom_del_navegador(40.0), Some(5.0));
        // Caso negativo.
        assert_eq!(zoom_del_navegador(-1.0), None);
        assert_eq!(zoom_del_navegador(f64::NAN), None);
    }

    #[test]
    fn encajar_centra_lo_que_cabe_y_no_deja_irse_lo_que_no() {
        // Cabe: centrado, se pida donde se pida.
        assert!(casi(encajar(-300.0, 600.0, 1000.0), 200.0));
        assert!(casi(encajar(900.0, 600.0, 1000.0), 200.0));
        // No cabe: sin hueco a la izquierda ni a la derecha.
        assert!(casi(encajar(50.0, 3000.0, 1000.0), 0.0));
        assert!(casi(encajar(-2500.0, 3000.0, 1000.0), -2000.0));
        assert!(casi(encajar(-700.0, 3000.0, 1000.0), -700.0));
        // Caso negativo: basura, al borde.
        assert_eq!(encajar(f64::NAN, 10.0, 100.0), 0.0);
    }

    #[test]
    fn acercar_deja_el_punto_bajo_el_cursor() {
        let (e, t) = (0.8, [-120.0, 40.0]);
        let punto = [300.0, 200.0];
        // El punto del contenido bajo el cursor, antes y despues.
        let bajo = |e: f64, t: [f64; 2]| [(punto[0] - t[0]) / e, (punto[1] - t[1]) / e];
        let antes = bajo(e, t);
        let (e2, t2) = acercar_en(e, t, 1.25, punto);
        assert!(casi(e2, 1.0));
        let despues = bajo(e2, t2);
        assert!(casi(antes[0], despues[0]) && casi(antes[1], despues[1]));
        // Caso negativo: un factor que no es, nada.
        assert_eq!(acercar_en(e, t, 0.0, punto), (e, t));
    }

    #[test]
    fn el_zoom_suave_llega_sin_pasarse() {
        let mut s = 1.0;
        let mut pasos = 0;
        while s != 2.0 && pasos < 200 {
            let antes = s;
            s = paso(s, 2.0, 16.0);
            assert!(s > antes && s <= 2.0);
            pasos += 1;
        }
        // A 60 fotogramas por segundo, en menos de medio segundo.
        assert!(s == 2.0 && pasos < 30, "{pasos}");
        // Hacia atras tambien, y sin tiempo no se mueve.
        assert!(paso(2.0, 1.0, 16.0) < 2.0);
        assert!(casi(paso(2.0, 1.0, 0.0), 2.0));
        // Caso negativo: desde basura, al destino.
        assert_eq!(paso(f64::NAN, 1.5, 16.0), 1.5);
    }
}
