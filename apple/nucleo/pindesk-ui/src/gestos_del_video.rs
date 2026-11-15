//! **El video como TikTok, con los gestos de VLC** (13-nov-2026, puerto de
//! `GestosDelVideo.kt`, `SaltoDelVideo.kt` y `NivelesDelVideo.kt` de
//! Android 0.211). Logica pura, sin ventanas: la usa el video de la clase a
//! pantalla entera (`ventana_chat::estudiar_clase`).
//!
//! Con el raton en vez del dedo:
//!
//! - **Clic**: reproduce o pausa.
//! - **Arrastrar a los lados** en cualquier sitio: adelanta o atrasa segun
//!   lo arrastrado desde donde se pulso (salto relativo, [`destino_ms`]), no
//!   segun donde esta el raton.
//! - **Arrastrar arriba o abajo**: en la mitad izquierda, el brillo; en la
//!   derecha, el volumen (como VLC). Subir sube.
//! - **La rueda**: el volumen.
//!
//! En el PC no hay bordes de gestos del sistema ni barra fina propia (la
//! barra del tiempo de la ventana sigue siendo la suya), asi que de
//! `GestosDelVideo.clasificar` solo queda lo que decide entre salto, brillo
//! y volumen.

/// Lo que hace un arrastre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesto {
    Brillo,
    Volumen,
    /// Salto relativo: arrastrar a los lados.
    Salto,
}

/// El gesto que sale de un arrastre que empezo en `x0` (desde el borde
/// izquierdo de lo que se ve, de `ancho`) y va (`dx`, `dy`); `None` si aun no
/// pasa del margen de clic (`margen`) y puede ser un clic.
pub fn clasificar(x0: f32, dx: f32, dy: f32, ancho: f32, margen: f32) -> Option<Gesto> {
    if dx * dx + dy * dy < margen * margen {
        return None;
    }
    Some(if dx.abs() >= dy.abs() {
        Gesto::Salto
    } else if x0 < ancho / 2.0 {
        Gesto::Brillo
    } else {
        Gesto::Volumen
    })
}

// ---------------------------------------------------------------------------
// El salto (`SaltoDelVideo.kt`)

/// Lo que vale todo el ancho como mucho.
pub const VENTANA_MAX_MS: i64 = 90_000;
/// Desde cuanto un video es largo: la segunda mitad del ancho corre mas.
pub const LARGO_MS: i64 = 3 * VENTANA_MAX_MS;
/// Lo que corre la segunda mitad del ancho en un video largo.
pub const ACELERON: f32 = 3.0;

/// Lo que vale todo el ancho, sin aceleron: lo que dure el video o
/// [`VENTANA_MAX_MS`], lo que sea menor.
pub fn ventana_ms(duracion_ms: i64) -> i64 {
    duracion_ms.clamp(0, VENTANA_MAX_MS)
}

/// Cuanto se mueve el video por un arrastre de `dx` en un ancho de `ancho`.
/// En un video largo (mas de [`LARGO_MS`]) la primera mitad del ancho es fina
/// y la segunda corre [`ACELERON`] veces mas, para llegar lejos sin soltar.
pub fn desplazamiento_ms(dx: f32, ancho: f32, duracion_ms: i64) -> i64 {
    if ancho <= 0.0 || duracion_ms <= 0 || dx == 0.0 {
        return 0;
    }
    let x = dx.abs() / ancho;
    let f = if duracion_ms <= LARGO_MS || x <= 0.5 {
        x
    } else {
        0.5 + (x - 0.5) * ACELERON
    };
    let ms = (f as f64 * ventana_ms(duracion_ms) as f64).round() as i64;
    if dx < 0.0 { -ms } else { ms }
}

/// Adonde va: desde `inicio_ms`, movido por el arrastre, sin salirse.
pub fn destino_ms(inicio_ms: i64, dx: f32, ancho: f32, duracion_ms: i64) -> i64 {
    (inicio_ms + desplazamiento_ms(dx, ancho, duracion_ms)).clamp(0, duracion_ms.max(0))
}

/// `1:23` o `1:02:03`.
pub fn marca(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, s) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// El salto con su signo: `+12 s`, `−45 s`, `+1:30`. Menos de un segundo,
/// `0 s`.
pub fn con_signo(ms: i64) -> String {
    let s = ms.abs() / 1000;
    if s == 0 {
        return "0 s".into();
    }
    let signo = if ms < 0 { "−" } else { "+" };
    if s < 60 {
        format!("{signo}{s} s")
    } else {
        format!("{signo}{}", marca(s * 1000))
    }
}

// ---------------------------------------------------------------------------
// Los niveles (`NivelesDelVideo.kt`)

/// La fraccion del alto que recorre el nivel entero.
pub const RECORRIDO: f32 = 0.6;
/// Lo que sube o baja el volumen cada muesca de la rueda.
pub const PASO_RUEDA: f32 = 0.05;
/// Lo mas oscuro que se deja la imagen: a cero no se veria nada.
pub const BRILLO_MINIMO: f32 = 0.15;

/// El nivel (de 0 a 1) tras arrastrar `dy` (negativo hacia arriba) desde
/// `inicio`, en un alto de `alto`. Subir lo sube.
pub fn tras(inicio: f32, dy: f32, alto: f32) -> f32 {
    if alto <= 0.0 {
        return inicio.clamp(0.0, 1.0);
    }
    (inicio - dy / (alto * RECORRIDO)).clamp(0.0, 1.0)
}

/// El volumen tras `muescas` de la rueda (positivas: arriba).
pub fn tras_rueda(volumen: f32, muescas: f32) -> f32 {
    (volumen + muescas * PASO_RUEDA).clamp(0.0, 1.0)
}

/// **Lo que se oscurece la imagen** para un brillo: en el PC no se toca el
/// brillo de la pantalla (es de todo el equipo), se pone un velo negro
/// encima del video. 1 es la imagen tal cual; 0, lo mas oscuro que se deja.
pub fn velo(brillo: f32) -> f32 {
    (1.0 - brillo.clamp(0.0, 1.0)) * (1.0 - BRILLO_MINIMO)
}

/// El tanto por ciento de un nivel, para el rotulo.
pub fn porcentaje(nivel: f32) -> u32 {
    (nivel.clamp(0.0, 1.0) * 100.0).round() as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_clic_no_es_arrastre_y_cada_lado_tiene_su_gesto() {
        assert_eq!(clasificar(100.0, 2.0, 1.0, 1000.0, 6.0), None);
        assert_eq!(
            clasificar(100.0, 40.0, 5.0, 1000.0, 6.0),
            Some(Gesto::Salto)
        );
        assert_eq!(
            clasificar(900.0, -40.0, 10.0, 1000.0, 6.0),
            Some(Gesto::Salto)
        );
        assert_eq!(
            clasificar(100.0, 5.0, -40.0, 1000.0, 6.0),
            Some(Gesto::Brillo)
        );
        assert_eq!(
            clasificar(700.0, 5.0, 40.0, 1000.0, 6.0),
            Some(Gesto::Volumen)
        );
    }

    #[test]
    fn el_salto_es_relativo_y_un_arrastre_corto_mueve_poco() {
        // Video de 10 min: todo el ancho son 90 s.
        let d = 600_000;
        assert_eq!(desplazamiento_ms(100.0, 1000.0, d), 9_000);
        assert_eq!(desplazamiento_ms(-100.0, 1000.0, d), -9_000);
        assert_eq!(destino_ms(60_000, 100.0, 1000.0, d), 69_000);
        // Volver atras rebobina desde el mismo inicio.
        assert_eq!(destino_ms(60_000, -100.0, 1000.0, d), 51_000);
        // Sin salirse.
        assert_eq!(destino_ms(1_000, -500.0, 1000.0, d), 0);
        assert_eq!(destino_ms(599_000, 500.0, 1000.0, d), d);
    }

    #[test]
    fn un_video_corto_cabe_entero_en_el_ancho_y_uno_largo_acelera() {
        // 30 s: todo el ancho son 30 s.
        assert_eq!(desplazamiento_ms(1000.0, 1000.0, 30_000), 30_000);
        // Largo (1 h): la primera mitad, fina; la segunda, triple.
        assert_eq!(desplazamiento_ms(500.0, 1000.0, 3_600_000), 45_000);
        assert_eq!(desplazamiento_ms(1000.0, 1000.0, 3_600_000), 180_000);
        // Caso negativo: sin ancho o sin duracion no se mueve.
        assert_eq!(desplazamiento_ms(100.0, 0.0, 600_000), 0);
        assert_eq!(desplazamiento_ms(100.0, 1000.0, 0), 0);
    }

    #[test]
    fn los_niveles_suben_al_subir_y_no_se_salen() {
        assert!((tras(0.5, -300.0, 1000.0) - 1.0).abs() < 1e-6);
        assert!((tras(0.5, 300.0, 1000.0) - 0.0).abs() < 1e-6);
        assert!((tras(0.5, -60.0, 1000.0) - 0.6).abs() < 1e-6);
        assert_eq!(tras(2.0, 0.0, 0.0), 1.0);
        assert!((tras_rueda(0.5, 2.0) - 0.6).abs() < 1e-6);
        assert_eq!(tras_rueda(0.98, 3.0), 1.0);
        assert_eq!(tras_rueda(0.02, -3.0), 0.0);
        assert_eq!(porcentaje(0.456), 46);
    }

    #[test]
    fn el_velo_no_apaga_del_todo() {
        assert_eq!(velo(1.0), 0.0);
        assert!((velo(0.0) - (1.0 - BRILLO_MINIMO)).abs() < 1e-6);
        assert!(velo(0.5) > 0.0 && velo(0.5) < velo(0.0));
    }

    #[test]
    fn los_saltos_se_leen_con_su_signo() {
        assert_eq!(con_signo(12_400), "+12 s");
        assert_eq!(con_signo(-45_000), "−45 s");
        assert_eq!(con_signo(90_000), "+1:30");
        assert_eq!(con_signo(300), "0 s");
        assert_eq!(marca(3_723_000), "1:02:03");
    }
}
