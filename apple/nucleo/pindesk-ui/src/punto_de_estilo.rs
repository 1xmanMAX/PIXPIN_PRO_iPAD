//! **El punto del estilo y su abanico de colores** (Android
//! `ui/PuntoDeEstilo.kt`, 0.241; el usuario: «al tocar el lapiz aparece en
//! el lateral un punto con el color de la herramienta; lo toco y despliega
//! la barra lateral, y otro toque la oculta. Lo quiero igual en el lienzo.
//! Y arrastrando ese punto, poder elegir el color»).
//!
//! En el PC el punto es el boton de quitar y sacar el panel del lienzo
//! (arriba a la izquierda): dentro, el color de ahora, y **su tamaño dice el
//! grosor**. Un clic despliega o recoge el panel; **arrastrar desde el**
//! abre un abanico con los colores recientes y una paleta corta, y «…» al
//! final, que abre el selector entero. Soltar sobre uno lo elige; soltar
//! fuera no cambia nada.
//!
//! Aqui, las cuentas: donde cae cada color ([`sitios_del_abanico`]), cual
//! hay bajo el raton ([`cual_del_abanico`]), que colores salen
//! ([`colores_del_abanico`]) y lo que mide el punto de dentro
//! ([`lado_de_dentro`]).

use pindesk_motor2d::elemento::ColorRgba;

/// Lo que mide el radio del abanico y cada color, en pixeles logicos
/// (Android: 92 y 34 dp).
pub const RADIO_DEL_ABANICO: f32 = 96.0;
pub const BOLA_DEL_ABANICO: f32 = 30.0;
/// Cuantos van en cada arco (con mas, otro arco mas afuera).
pub const POR_ARCO: usize = 5;
/// Cuantos colores salen como mucho (sin contar «…»).
pub const MAS_DEL_ABANICO: usize = 10;
/// Lo que se mueve el raton antes de que el clic sea un arrastre.
pub const UMBRAL_DE_ARRASTRE: f32 = 6.0;

/// **La paleta corta de siempre**: tinta, rojo, verde, azul, naranja,
/// violeta y blanco (Android `PALETA_CORTA`).
pub const PALETA_CORTA: [u32; 7] = [
    0x1e1e1e, 0xe03131, 0x2f9e44, 0x1971c2, 0xf08c00, 0x9c36b5, 0xffffff,
];

fn de_rgb(v: u32) -> ColorRgba {
    let c = |s: u32| ((v >> s) & 0xff) as f32 / 255.0;
    ColorRgba {
        r: c(16),
        g: c(8),
        b: c(0),
        a: 1.0,
    }
}

/// **Donde cae cada uno de los `n` del abanico** respecto del centro del
/// punto: arcos de `radio` de `desde` a `hasta` grados (0 a la derecha, 90
/// abajo), [`POR_ARCO`] en cada uno, y con muchos, otro arco mas afuera.
pub fn sitios_del_abanico(n: usize, radio: f32, desde: f32, hasta: f32) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| {
            let arco = i / POR_ARCO;
            let en_este = POR_ARCO.min(n - arco * POR_ARCO);
            let k = i % POR_ARCO;
            let grados = if en_este == 1 {
                (desde + hasta) / 2.0
            } else {
                desde + (hasta - desde) * k as f32 / (en_este - 1) as f32
            };
            let r = radio * (1.0 + 0.62 * arco as f32);
            let a = grados.to_radians();
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

/// **Los del rincon de arriba a la izquierda** (el boton del panel del
/// lienzo): hacia el lienzo, de la derecha hacia abajo.
pub fn sitios_del_rincon(n: usize, escala: f32) -> Vec<(f32, f32)> {
    sitios_del_abanico(n, RADIO_DEL_ABANICO * escala, 0.0, 90.0)
}

/// **El del abanico bajo `dedo`** (respecto del centro del punto), o `None`.
pub fn cual_del_abanico(dedo: (f32, f32), sitios: &[(f32, f32)], bola: f32) -> Option<usize> {
    let mut mejor = None;
    let mut cerca = bola * 0.9;
    for (i, p) in sitios.iter().enumerate() {
        let d = ((p.0 - dedo.0).powi(2) + (p.1 - dedo.1).powi(2)).sqrt();
        if d <= cerca {
            cerca = d;
            mejor = Some(i);
        }
    }
    mejor
}

/// **Los colores del abanico**: los recientes y la paleta corta, sin
/// repetir y como mucho [`MAS_DEL_ABANICO`].
pub fn colores_del_abanico(recientes: &[ColorRgba]) -> Vec<ColorRgba> {
    let mut v: Vec<ColorRgba> = Vec::new();
    for c in recientes
        .iter()
        .copied()
        .chain(PALETA_CORTA.iter().map(|x| de_rgb(*x)))
    {
        let c = ColorRgba { a: 1.0, ..c };
        if !v.iter().any(|o| crate::selector_color::iguales(*o, c)) {
            v.push(c);
        }
    }
    v.truncate(MAS_DEL_ABANICO);
    v
}

/// **Lo que mide el punto de dentro** (pixeles logicos) para el grosor
/// que se ve del lapiz, `ancho` (Android: de 12 a 32 dp, 1,6 por punto del
/// mando).
pub fn lado_de_dentro(ancho: f32) -> f32 {
    (12.0 + ancho.clamp(0.0, 20.0) * 1.6).min(28.0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_abanico_se_abre_hacia_el_lienzo_y_cada_color_se_encuentra() {
        let s = sitios_del_rincon(11, 1.0);
        assert_eq!(s.len(), 11);
        // Ninguno hacia arriba ni hacia la izquierda (fuera de la ventana).
        for p in &s {
            assert!(p.0 > -10.0 && p.1 > -10.0, "{p:?}");
        }
        // Cada uno, bajo el raton, es el suyo; y lejos de todos, ninguno.
        for (i, p) in s.iter().enumerate() {
            assert_eq!(cual_del_abanico(*p, &s, BOLA_DEL_ABANICO), Some(i));
        }
        assert_eq!(cual_del_abanico((0.0, 0.0), &s, BOLA_DEL_ABANICO), None);
        // No se pisan.
        for (i, a) in s.iter().enumerate() {
            for b in &s[i + 1..] {
                let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
                assert!(d >= BOLA_DEL_ABANICO, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn el_de_android_es_medio_circulo_de_arriba_abajo() {
        let s = sitios_del_abanico(3, 100.0, -80.0, 80.0);
        assert!(s[0].1 < 0.0 && s[2].1 > 0.0);
        assert!((s[1].0 - 100.0).abs() < 1e-3 && s[1].1.abs() < 1e-3);
        assert_eq!(sitios_del_abanico(1, 50.0, -80.0, 80.0), [(50.0, 0.0)]);
    }

    #[test]
    fn los_colores_los_recientes_primero_sin_repetir_y_con_tope() {
        let rojo = de_rgb(0xe03131);
        let mio = de_rgb(0x123456);
        let c = colores_del_abanico(&[mio, rojo]);
        assert!(crate::selector_color::iguales(c[0], mio));
        assert!(crate::selector_color::iguales(c[1], rojo));
        assert_eq!(
            c.iter()
                .filter(|x| crate::selector_color::iguales(**x, rojo))
                .count(),
            1
        );
        assert_eq!(c.len(), 8);
        let muchos: Vec<ColorRgba> = (0..20).map(|i| de_rgb(i * 0x010203)).collect();
        assert_eq!(colores_del_abanico(&muchos).len(), MAS_DEL_ABANICO);
    }

    #[test]
    fn el_punto_de_dentro_crece_con_el_grosor() {
        assert!(lado_de_dentro(2.0) < lado_de_dentro(8.0));
        assert_eq!(lado_de_dentro(100.0), 28.0);
        assert_eq!(lado_de_dentro(0.0), 12.0);
    }
}
