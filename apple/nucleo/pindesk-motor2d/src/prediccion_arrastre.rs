//! **Predecir el raton al arrastrar**: adelantar lo que se arrastra lo que
//! va a tardar en llegar a la pantalla, para que no quede detras del cursor.
//!
//! # Por que hace falta (y por que leer antes no basta)
//!
//! El cursor de Windows es una capa del hardware: se recoloca en el siguiente
//! barrido de la pantalla, sin pasar por el compositor. Lo que se arrastra,
//! no: es una capa de DirectComposition, y DWM la compone en el fotograma que
//! empieza en el siguiente refresco y la ensena en el refresco de despues.
//! Medido en el codigo (`docs/investigacion/2026-11-11-arrastre-del-lienzo.md`,
//! «La latencia»), aunque el `Commit` salga a los microsegundos de llegar el
//! aviso, lo arrastrado va **un refresco entero** por detras del cursor: 17 ms
//! a 60 Hz, que a 1.000 px/s son 17 px. Ese fotograma es de DWM y no hay
//! lectura tardia que lo quite; solo se puede adelantar el dibujo.
//!
//! # Como (lo de Windows Ink y el predictor de Chrome, en pequeno)
//!
//! - **Velocidad por minimos cuadrados** sobre las ultimas muestras (hasta
//!   [`MUESTRAS`], las de los ultimos [`VENTANA_MS`]): una recta por la X y
//!   otra por la Y contra el tiempo. Sin Kalman: con cinco muestras de un
//!   raton la recta es igual de buena y no hay estado que pueda irse.
//! - **Frena antes que el raton.** La velocidad que se usa es la menor entre
//!   la de la recta y la del ultimo tramo: al decelerar, el ultimo tramo ya
//!   va mas despacio y la prediccion se encoge con el, en vez de pasarse.
//! - **En las curvas, menos.** Si el ultimo tramo se tuerce respecto a la
//!   recta, se multiplica por el coseno del giro al cuadrado; dando la vuelta
//!   (mas de 90 grados), nada.
//! - **Parado, nada.** Si la ultima muestra es vieja (mas de 1,5 veces lo que
//!   suele tardar en llegar la siguiente), la prediccion se apaga en el
//!   siguiente intervalo y medio. Quien la usa vuelve a preguntar
//!   ([`PredictorArrastre::revisar_en_ms`]) aunque no lleguen avisos: con el
//!   raton quieto no llega ninguno, y la capa se quedaria adelantada.
//! - **Con tope**: [`TOPE_PX`] de pantalla, y nada por debajo de
//!   [`VELOCIDAD_MINIMA`] (despacio el retraso no se ve y temblaria).
//!
//! **La prediccion no toca el dibujo.** Es un desplazamiento de la capa de
//! composicion, nada mas: la figura, el gesto y lo que se guarda van donde
//! dice el cursor. Al soltar se pinta donde esta de verdad.
//!
//! Puro: tiempos en milisegundos y pixeles de pantalla, sin reloj propio.

use serde::{Deserialize, Serialize};

/// Cuantas muestras se guardan.
pub const MUESTRAS: usize = 6;
/// Las muestras mas viejas que esto (respecto a la ultima) no cuentan.
pub const VENTANA_MS: f64 = 60.0;
/// Lo mas que se adelanta, en pixeles de pantalla.
pub const TOPE_PX: f32 = 40.0;
/// Por debajo de esto (pixeles por milisegundo, 60 px/s) no se predice.
pub const VELOCIDAD_MINIMA: f32 = 0.06;
/// Parte del horizonte que se adelanta de verdad. Quedarse algo corto no se
/// nota; pasarse, si: la figura iria por delante del cursor.
pub const PROPORCION: f32 = 0.85;

/// Lo que el usuario elige para arrastrar, en `[arrastre]` del fichero de
/// ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AjustesArrastre {
    /// «Predecir el raton al arrastrar». **Encendido de fabrica**: solo mueve
    /// la capa de composicion, nunca el dibujo, y se apaga solo al parar.
    pub predecir: bool,
    /// «Cursor dibujado al arrastrar»: el cursor de Windows se esconde y se
    /// pinta uno en la misma capa que lo arrastrado, de modo que los dos se
    /// mueven en el mismo fotograma y no pueden separarse. Apagado de
    /// fabrica: el cursor dibujado tambien va un refresco por detras de la
    /// mano (es el precio de ir pegado a la figura).
    pub cursor_dibujado: bool,
}

impl Default for AjustesArrastre {
    fn default() -> Self {
        Self {
            predecir: true,
            cursor_dibujado: false,
        }
    }
}

/// Las ultimas posiciones del cursor y cuando llegaron.
#[derive(Debug, Clone, Default)]
pub struct PredictorArrastre {
    /// `(t_ms, x, y)`, de la mas vieja a la mas nueva.
    muestras: Vec<(f64, f32, f32)>,
}

impl PredictorArrastre {
    pub fn nuevo() -> Self {
        Self {
            muestras: Vec::with_capacity(MUESTRAS),
        }
    }

    /// Empieza otro arrastre: nada de lo de antes vale.
    pub fn olvidar(&mut self) {
        self.muestras.clear();
    }

    /// Una posicion del cursor (pixeles de pantalla) a la hora `t_ms`. Una
    /// hora que no avanza sustituye a la ultima (dos avisos en el mismo
    /// instante son el mismo punto); una que va hacia atras empieza de cero.
    pub fn anotar(&mut self, t_ms: f64, x: f32, y: f32) {
        if !t_ms.is_finite() || !x.is_finite() || !y.is_finite() {
            return;
        }
        match self.muestras.last_mut() {
            Some(u) if t_ms < u.0 => self.muestras.clear(),
            Some(u) if t_ms == u.0 => {
                *u = (t_ms, x, y);
                return;
            }
            _ => {}
        }
        if self.muestras.len() == MUESTRAS {
            self.muestras.remove(0);
        }
        self.muestras.push((t_ms, x, y));
    }

    /// Las muestras que cuentan: las de la ventana, desde la ultima.
    fn vigentes(&self) -> &[(f64, f32, f32)] {
        let Some(u) = self.muestras.last() else {
            return &[];
        };
        let desde = self
            .muestras
            .iter()
            .position(|m| u.0 - m.0 <= VENTANA_MS)
            .unwrap_or(self.muestras.len());
        &self.muestras[desde..]
    }

    /// Lo que suele tardar en llegar la siguiente muestra (la mediana de los
    /// intervalos), entre 1 y 40 ms.
    fn intervalo(m: &[(f64, f32, f32)]) -> f64 {
        let mut d: Vec<f64> = m.windows(2).map(|w| w[1].0 - w[0].0).collect();
        d.sort_by(|a, b| a.total_cmp(b));
        d.get(d.len() / 2).copied().unwrap_or(8.0).clamp(1.0, 40.0)
    }

    /// Cuanto queda de la prediccion con la ultima muestra de hace `edad`
    /// ms: entera hasta 1,5 intervalos y nada a los 3.
    fn por_quieto(edad: f64, intervalo: f64) -> f32 {
        let desde = 1.5 * intervalo;
        let hasta = 3.0 * intervalo;
        if edad <= desde {
            1.0
        } else if edad >= hasta {
            0.0
        } else {
            (1.0 - (edad - desde) / (hasta - desde)) as f32
        }
    }

    /// **Cuanto adelantar** (pixeles de pantalla) para lo que se ensene
    /// dentro de `horizonte_ms`, preguntado a la hora `ahora_ms`. `(0, 0)`
    /// con menos de tres muestras, parado, despacio o dando la vuelta.
    pub fn prediccion(&self, ahora_ms: f64, horizonte_ms: f32) -> (f32, f32) {
        let m = self.vigentes();
        if m.len() < 3 || !horizonte_ms.is_finite() || horizonte_ms <= 0.0 {
            return (0.0, 0.0);
        }
        let u = m[m.len() - 1];
        let intervalo = Self::intervalo(m);
        let quieto = Self::por_quieto((ahora_ms - u.0).max(0.0), intervalo);
        if quieto <= 0.0 {
            return (0.0, 0.0);
        }
        // Minimos cuadrados de x(t) e y(t), con el tiempo centrado.
        let n = m.len() as f64;
        let tm = m.iter().map(|s| s.0).sum::<f64>() / n;
        let xm = m.iter().map(|s| s.1 as f64).sum::<f64>() / n;
        let ym = m.iter().map(|s| s.2 as f64).sum::<f64>() / n;
        let (mut stt, mut stx, mut sty) = (0.0, 0.0, 0.0);
        for s in m {
            let dt = s.0 - tm;
            stt += dt * dt;
            stx += dt * (s.1 as f64 - xm);
            sty += dt * (s.2 as f64 - ym);
        }
        if stt <= f64::EPSILON {
            return (0.0, 0.0);
        }
        let (vx, vy) = ((stx / stt) as f32, (sty / stt) as f32);
        let rapidez = vx.hypot(vy);
        if !rapidez.is_finite() || rapidez < VELOCIDAD_MINIMA {
            return (0.0, 0.0);
        }
        // El ultimo tramo: si va mas despacio, frena; si se tuerce, encoge.
        let p = m[m.len() - 2];
        let dt = (u.0 - p.0).max(0.001) as f32;
        let (lx, ly) = ((u.1 - p.1) / dt, (u.2 - p.2) / dt);
        let ultima = lx.hypot(ly);
        let frenado = (ultima / rapidez).min(1.0);
        let coseno = if ultima > 0.0 {
            ((vx * lx + vy * ly) / (rapidez * ultima)).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if coseno <= 0.0 {
            return (0.0, 0.0);
        }
        let factor = horizonte_ms * PROPORCION * frenado * coseno * coseno * quieto;
        let (mut dx, mut dy) = (vx * factor, vy * factor);
        let largo = dx.hypot(dy);
        if largo > TOPE_PX {
            dx *= TOPE_PX / largo;
            dy *= TOPE_PX / largo;
        }
        (dx, dy)
    }

    /// Dentro de cuanto (ms enteros, al menos 1) hay que volver a preguntar
    /// aunque no llegue ningun aviso: mientras la prediccion siga encendida y
    /// pueda apagarse sola al estar el raton quieto. `None` si ya no hay
    /// nada que deshacer.
    pub fn revisar_en_ms(&self, ahora_ms: f64, horizonte_ms: f32) -> Option<u32> {
        if self.prediccion(ahora_ms, horizonte_ms) == (0.0, 0.0) {
            return None;
        }
        let m = self.vigentes();
        let intervalo = Self::intervalo(m);
        // A medio intervalo: el apagado dura un intervalo y medio, y asi sale
        // en tres pasos y no de golpe.
        Some((intervalo / 2.0).ceil().max(1.0) as u32)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un raton de 125 Hz (una muestra cada 8 ms) a `v` px/ms en X.
    fn recta(v: f32, n: usize) -> (PredictorArrastre, f64) {
        let mut p = PredictorArrastre::nuevo();
        let mut t = 0.0;
        for i in 0..n {
            t = i as f64 * 8.0;
            p.anotar(t, v * t as f32, 100.0);
        }
        (p, t)
    }

    #[test]
    fn a_velocidad_constante_adelanta_lo_que_se_recorre_en_el_horizonte() {
        // 0,5 px/ms (500 px/s) y 16,7 ms: 8,35 px, por la proporcion.
        let (p, t) = recta(0.5, 6);
        let (dx, dy) = p.prediccion(t, 16.7);
        let esperado = 0.5 * 16.7 * PROPORCION;
        assert!((dx - esperado).abs() < 0.01, "{dx} vs {esperado}");
        assert!(dy.abs() < 1e-4, "{dy}");
    }

    #[test]
    fn con_menos_de_tres_muestras_no_predice() {
        let (p, t) = recta(0.5, 2);
        assert_eq!(p.prediccion(t, 16.7), (0.0, 0.0));
        assert_eq!(PredictorArrastre::nuevo().prediccion(0.0, 16.7), (0.0, 0.0));
    }

    #[test]
    fn con_el_raton_parado_se_apaga_sola_y_dice_cuando_volver_a_mirar() {
        let (p, t) = recta(0.5, 6);
        // Recien llegada la muestra: entera, y hay que volver a mirar.
        assert!(p.prediccion(t, 16.7).0 > 0.0);
        assert!(p.revisar_en_ms(t, 16.7).is_some());
        // A los 1,5 intervalos (12 ms) aun entera; a medio camino, a medias.
        let entera = p.prediccion(t, 16.7).0;
        assert!((p.prediccion(t + 12.0, 16.7).0 - entera).abs() < 1e-4);
        let media = p.prediccion(t + 18.0, 16.7).0;
        assert!(media > 0.0 && media < entera, "{media} {entera}");
        // A los 3 intervalos (24 ms), nada, y no hay que volver a mirar.
        assert_eq!(p.prediccion(t + 24.0, 16.7), (0.0, 0.0));
        assert_eq!(p.revisar_en_ms(t + 24.0, 16.7), None);
    }

    #[test]
    fn al_frenar_no_se_pasa_de_donde_para_el_raton() {
        // Va a 1 px/ms y el ultimo tramo ya va a 0,1: la prediccion es la de
        // 0,1, no la de la recta, que aun cree que va rapido.
        let mut p = PredictorArrastre::nuevo();
        let xs = [0.0, 8.0, 16.0, 24.0, 32.0, 32.8];
        for (i, x) in xs.iter().enumerate() {
            p.anotar(i as f64 * 8.0, *x, 0.0);
        }
        let (dx, _) = p.prediccion(40.0, 16.7);
        assert!(dx > 0.0);
        assert!(dx <= 0.1 * 16.7 * PROPORCION + 1e-3, "{dx}");
        // Y si el ultimo tramo esta quieto, nada.
        p.anotar(48.0, 32.8, 0.0);
        assert_eq!(p.prediccion(48.0, 16.7), (0.0, 0.0));
    }

    #[test]
    fn dando_la_vuelta_no_predice_y_en_una_curva_predice_menos() {
        let mut p = PredictorArrastre::nuevo();
        for (i, x) in [0.0, 8.0, 16.0, 24.0, 16.0].iter().enumerate() {
            p.anotar(i as f64 * 8.0, *x, 0.0);
        }
        assert_eq!(p.prediccion(32.0, 16.7), (0.0, 0.0), "de vuelta");
        // Recto a la derecha y el ultimo tramo a 45 grados: menos que recto.
        let (recto, t) = recta(1.0, 5);
        let mut curva = recto.clone();
        curva.anotar(t + 8.0, 40.0, 108.0);
        let (sin_curva, _) = recta(1.0, 6);
        let a = curva.prediccion(t + 8.0, 16.7);
        let b = sin_curva.prediccion(t + 8.0, 16.7);
        assert!(a.0.hypot(a.1) < b.0.hypot(b.1), "{a:?} {b:?}");
    }

    #[test]
    fn despacio_no_predice_y_deprisa_no_pasa_del_tope() {
        let (lento, t) = recta(0.03, 6);
        assert_eq!(lento.prediccion(t, 16.7), (0.0, 0.0));
        let (rapido, t) = recta(20.0, 6);
        let (dx, dy) = rapido.prediccion(t, 33.0);
        assert!((dx.hypot(dy) - TOPE_PX).abs() < 1e-3, "{dx}");
    }

    #[test]
    fn las_horas_raras_no_rompen_nada() {
        let mut p = PredictorArrastre::nuevo();
        p.anotar(f64::NAN, 1.0, 1.0);
        p.anotar(0.0, f32::INFINITY, 1.0);
        assert_eq!(p.prediccion(0.0, 16.7), (0.0, 0.0));
        // Hacia atras: empieza de cero, no da una velocidad negativa.
        let (mut p, t) = recta(0.5, 6);
        p.anotar(t - 100.0, 0.0, 0.0);
        assert_eq!(p.prediccion(t, 16.7), (0.0, 0.0));
        // La misma hora dos veces sustituye la muestra.
        let (mut p, t) = recta(0.5, 6);
        p.anotar(t, 0.5 * t as f32, 100.0);
        assert!(p.prediccion(t, 16.7).0 > 0.0);
        // Un horizonte sin sentido: nada.
        assert_eq!(p.prediccion(t, f32::NAN), (0.0, 0.0));
        assert_eq!(p.prediccion(t, -3.0), (0.0, 0.0));
    }

    #[test]
    fn olvidar_empieza_otro_arrastre() {
        let (mut p, t) = recta(0.5, 6);
        p.olvidar();
        assert_eq!(p.prediccion(t, 16.7), (0.0, 0.0));
    }

    #[test]
    fn las_muestras_viejas_de_la_ventana_no_cuentan() {
        // Tres muestras de hace mucho y dos nuevas: con dos no se predice.
        let mut p = PredictorArrastre::nuevo();
        for (t, x) in [
            (0.0, 0.0),
            (8.0, 8.0),
            (16.0, 16.0),
            (500.0, 500.0),
            (508.0, 508.0),
        ] {
            p.anotar(t, x, 0.0);
        }
        assert_eq!(p.prediccion(508.0, 16.7), (0.0, 0.0));
    }

    #[test]
    fn los_ajustes_nacen_con_la_prediccion_encendida_y_el_cursor_de_siempre() {
        let a = AjustesArrastre::default();
        assert!(a.predecir);
        assert!(!a.cursor_dibujado);
    }
}
