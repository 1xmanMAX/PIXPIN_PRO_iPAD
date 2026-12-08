//! **Los dibujos del boton «Tomar»** (Android 18c99979, 6570e27c, 1771c1aa,
//! d06625ec y 31e19138): el ladron con cizalla, el cirujano con bisturi y
//! el estudiante con libro y tijeras, a color, como un emoticono, con un
//! halo blanco para que se lean sobre el riel oscuro.
//!
//! **Cada dibujo es un fichero, facil de cambiar**: los mismos
//! `res/drawable/tomar_<id>.xml` del movil (`VectorDrawable` de 128 x 128,
//! dibujos propios de PinDesk), copiados tal cual en
//! `crates/pindesk-ui/recursos/tomar/`. Cambiar uno en los dos es copiar el
//! fichero; aqui se leen y se pasan a pixeles con
//! [`pindesk_motor2d::vector_android`].
//!
//! Cual se ve lo dice el ajuste `[pdf] icono_de_tomar`
//! (`pindesk_store::ajustes::IconoDeTomar`); aqui van por su `id`. El dibujo
//! es decorativo: el boton se llama «Tomar».

use pindesk_motor2d::vector_android::{self, Dibujo};

/// Los `id` de los tres, en el orden del menu.
pub const IDS: [&str; 3] = ["ladron", "cirujano", "estudiante"];

/// El fichero de cada uno.
pub fn xml(id: &str) -> Option<&'static str> {
    Some(match id {
        "ladron" => include_str!("../recursos/tomar/tomar_ladron.xml"),
        "cirujano" => include_str!("../recursos/tomar/tomar_cirujano.xml"),
        "estudiante" => include_str!("../recursos/tomar/tomar_estudiante.xml"),
        _ => return None,
    })
}

/// El dibujo leido.
pub fn dibujo(id: &str) -> Option<Dibujo> {
    vector_android::leer(xml(id)?)
}

/// **El dibujo en pixeles**, en un cuadrado de `lado` x `lado`: RGBA sin
/// premultiplicar, transparente alrededor. Quien lo pinta muchas veces lo
/// guarda (la app, un bitmap por tamano).
pub fn pixeles(id: &str, lado: u32) -> Option<Vec<u8>> {
    vector_android::rasterizar(&dibujo(id)?, lado)
}

/// El lado del dibujo en el riel, en pixeles logicos (el de Android: 32 dp
/// en un boton de 42).
pub const LADO_EN_EL_RIEL: f32 = 30.0;
/// En el menu del clic derecho y en la tarjeta de los ajustes (40 dp).
pub const LADO_EN_EL_MENU: u32 = 40;

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_store::ajustes::IconoDeTomar;

    #[test]
    fn los_tres_ajustes_tienen_su_dibujo_y_nada_mas() {
        let del_ajuste: Vec<&str> = IconoDeTomar::TODOS.iter().map(|i| i.id()).collect();
        assert_eq!(del_ajuste, IDS);
        for id in IDS {
            let d = dibujo(id).unwrap_or_else(|| panic!("{id} no se lee"));
            // La rejilla de Android: 128 x 128, cuadrada.
            assert_eq!((d.ancho, d.alto), (128.0, 128.0), "{id}");
            assert!(d.caminos.len() > 20, "{id}: {} caminos", d.caminos.len());
        }
        // Caso negativo: un id que no es de ninguno.
        assert!(xml("pirata").is_none());
        assert!(pixeles("", 32).is_none());
    }

    /// Lo de Android (`losTresDibujosDeTomarSonRecursosQueSeVenEnClaroYEnOscuro`):
    /// pintados sobre un fondo claro y uno oscuro, ni vacios ni un borron, a
    /// color, con el halo blanco y distintos entre si.
    #[test]
    fn los_tres_dibujos_se_ven_a_color_en_claro_y_en_oscuro_y_son_distintos() {
        let lado = 96u32;
        let mut huellas = Vec::new();
        for id in IDS {
            let v = pixeles(id, lado).unwrap();
            assert_eq!(v.len(), (lado * lado * 4) as usize);
            // Para mirarlos (como `PIXPIN_ICONOS_TOMAR` en el movil): RGBA
            // crudo de `lado` x `lado` en esa carpeta.
            if let Some(c) = std::env::var_os("PINDESK_ICONOS_TOMAR") {
                let c = std::path::PathBuf::from(c);
                let _ = std::fs::create_dir_all(&c);
                let _ = std::fs::write(c.join(format!("{id}-{lado}.rgba")), &v);
            }
            for fondo in [[0xFF, 0xFB, 0xFE], [0x14, 0x18, 0x2B]] {
                let mut tinta = 0usize;
                let mut tonos = std::collections::HashSet::new();
                let mut huella = Vec::new();
                for q in v.chunks_exact(4) {
                    let a = q[3] as u32;
                    let mezcla: Vec<u8> = (0..3)
                        .map(|c| ((q[c] as u32 * a + fondo[c] as u32 * (255 - a)) / 255) as u8)
                        .collect();
                    let distinto = (0..3).any(|c| mezcla[c].abs_diff(fondo[c]) > 24);
                    if distinto {
                        tinta += 1;
                        tonos.insert([mezcla[0] / 32, mezcla[1] / 32, mezcla[2] / 32]);
                    }
                    huella.push(distinto);
                }
                let parte = tinta as f32 / (lado * lado) as f32;
                assert!(
                    (0.1..=0.85).contains(&parte),
                    "{id} sobre {fondo:?}: tinta {parte}"
                );
                assert!(
                    tonos.len() >= 6,
                    "{id}: no es a color ({} tonos)",
                    tonos.len()
                );
                huellas.push(huella);
            }
            // El halo blanco: hay blanco opaco (lo que lo despega del riel).
            let blancos = v
                .chunks_exact(4)
                .filter(|q| q[3] > 240 && q[0] > 240 && q[1] > 240 && q[2] > 240)
                .count();
            assert!(blancos > 200, "{id} sin halo blanco: {blancos}");
            // Alrededor, transparente: es un emoticono, no un cuadrado.
            assert_eq!(v[3], 0, "{id}: la esquina no es transparente");
        }
        // Distintos entre si (sobre el mismo fondo).
        assert_ne!(huellas[0], huellas[2]);
        assert_ne!(huellas[0], huellas[4]);
        assert_ne!(huellas[2], huellas[4]);
    }
}
