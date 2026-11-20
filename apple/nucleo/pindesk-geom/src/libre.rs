//! **Mover la vista libre, sin iman al centro** (17-nov-2026, el dueño:
//! «quita el imán que te lleva al centro de la pantalla; que sea libre»).
//!
//! La regla de todos los visores que se arrastran y se acercan (el lector de
//! PDF y Office, el de Markdown y texto, las imagenes que se acercan como en
//! un lienzo): lo que se ve se queda donde lo deja el usuario, en los dos
//! ejes y a cualquier aumento, aunque quepa entero. No hay animacion de
//! vuelta ni se recoloca solo. Solo se frena cuando del contenido quedaria a
//! la vista menos de [`SIEMPRE_A_LA_VISTA`] de la ventana (o menos del
//! contenido entero, si es mas pequeño): asi nunca se pierde del todo.
//!
//! Centrar sigue siendo cosa de quien lo pide: al abrir y con las ordenes
//! de encajar (Ctrl+0, ajustar al ancho, el doble clic).
//!
//! Puro y de un eje, para que lo use cualquier crate sin mas dependencias
//! (`pindesk_docs::vista::libre` lo aplica a los dos ejes de un documento).

/// La parte de la ventana que siempre se queda con contenido dentro al
/// moverlo a mano (o el contenido entero, si es mas pequeño que eso).
pub const SIEMPRE_A_LA_VISTA: f32 = 0.2;

/// **Donde puede estar la vista en un eje**: `v` es donde empieza la
/// ventana, el contenido va de `desde` a `hasta` y la ventana mide `vista`,
/// todo en las mismas unidades. Devuelve `v` tal cual mientras quede a la
/// vista lo que dice [`SIEMPRE_A_LA_VISTA`]; si no, lo justo para que quede.
/// Un `v` que no es un numero (o medidas imposibles) va a `por_defecto`.
pub fn en_eje(v: f32, por_defecto: f32, desde: f32, hasta: f32, vista: f32) -> f32 {
    if !v.is_finite() {
        return por_defecto;
    }
    let largo = (hasta - desde).max(0.0);
    let queda = (vista * SIEMPRE_A_LA_VISTA).min(largo).max(0.0);
    // La esquina de la vista entre `desde + queda - vista` (el contenido
    // asoma por el final de la ventana) y `hasta - queda` (asoma por el
    // principio).
    let (lo, hi) = (desde + queda - vista, hasta - queda);
    if lo > hi || !lo.is_finite() || !hi.is_finite() {
        por_defecto
    } else {
        v.clamp(lo, hi)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_queda_donde_se_deja_aunque_quepa_entero() {
        // Contenido de 0 a 100 en una ventana de 1000: cabe de sobra, y aun
        // asi no se lleva a ningun sitio.
        assert_eq!(en_eje(-300.0, 0.0, 0.0, 100.0, 1000.0), -300.0);
        assert_eq!(en_eje(-900.0, 0.0, 0.0, 100.0, 1000.0), -900.0);
        assert_eq!(en_eje(0.0, 7.0, 0.0, 100.0, 1000.0), 0.0);
        // Mas grande que la ventana: libre por dentro y un poco por fuera.
        assert_eq!(en_eje(250.0, 0.0, 0.0, 5000.0, 1000.0), 250.0);
        assert_eq!(en_eje(-500.0, 0.0, 0.0, 5000.0, 1000.0), -500.0);
    }

    #[test]
    fn caso_negativo_no_se_echa_fuera_del_todo() {
        // Grande: queda el 20 % de la ventana (200 de 1000).
        assert_eq!(en_eje(1e9, 0.0, 0.0, 5000.0, 1000.0), 4800.0);
        assert_eq!(en_eje(-1e9, 0.0, 0.0, 5000.0, 1000.0), -800.0);
        // Pequeño (menos que ese 20 %): se ve entero como poco.
        assert_eq!(en_eje(1e9, 0.0, 0.0, 100.0, 1000.0), 0.0);
        assert_eq!(en_eje(-1e9, 0.0, 0.0, 100.0, 1000.0), -900.0);
    }

    #[test]
    fn caso_negativo_lo_que_no_es_un_numero_va_al_sitio_por_defecto() {
        assert_eq!(en_eje(f32::NAN, 42.0, 0.0, 100.0, 1000.0), 42.0);
        assert_eq!(en_eje(f32::INFINITY, 42.0, 0.0, 100.0, 1000.0), 42.0);
        assert_eq!(en_eje(5.0, 42.0, 0.0, 100.0, f32::NAN), 42.0);
        // Un contenido sin largo: la ventana tiene que tocar su punto.
        assert_eq!(en_eje(-2000.0, 0.0, 50.0, 50.0, 1000.0), -950.0);
    }
}
