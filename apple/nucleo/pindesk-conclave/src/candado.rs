//! **La miniatura de un PDF con contrasena que no esta abierto**: una hoja
//! gris con un candado. Puerto de `conclave/CandadoDePdf.kt` (Android 0.210).
//!
//! Las miniaturas (la vista previa del chat, la galeria) no pueden preguntar
//! la contrasena, y `Windows.Data.Pdf` no pinta uno cifrado: antes salia en
//! blanco o no salia. Al abrirlo en el lector ya se ven sus hojas.

/// El fondo de la hoja y la tinta del candado (los de Android).
const FONDO: [u8; 3] = [0xEE, 0xEF, 0xF1];
const TINTA: [u8; 3] = [0x80, 0x86, 0x8B];

/// La hoja con el candado, de `ancho` pixeles (entre 16 y 2048) y en
/// proporcion A4: `(ancho, alto, rgba)`.
pub fn hoja(ancho: u32) -> (u32, u32, Vec<u8>) {
    let ancho = ancho.clamp(16, 2048);
    let alto = (ancho as f32 * 1.414) as u32;
    let (w, h) = (ancho as f32, alto as f32);
    let lado = w * 0.34;
    let (cx, cy) = (w / 2.0, h / 2.0);
    // El cuerpo.
    let (x0, y0, x1, y1) = (
        cx - lado / 2.0,
        cy - lado * 0.15,
        cx + lado / 2.0,
        cy + lado * 0.6,
    );
    let radio_esquina = lado * 0.1;
    // El arco: media circunferencia sobre el cuerpo, con sus dos patas.
    let grueso = lado * 0.13;
    let r = lado * 0.3;
    let centro_arco = y0 - r * 0.6;
    // El ojo de la cerradura.
    let ojo = (cx, (y0 + y1) / 2.0 - lado * 0.05, lado * 0.08);

    let tinta_en = |x: f32, y: f32| -> bool {
        let (dx, dy) = (x - ojo.0, y - ojo.1);
        if dx * dx + dy * dy <= ojo.2 * ojo.2 {
            return false;
        }
        // El cuerpo, con las esquinas redondas.
        if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
            let qx = (x0 + radio_esquina - x)
                .max(x - (x1 - radio_esquina))
                .max(0.0);
            let qy = (y0 + radio_esquina - y)
                .max(y - (y1 - radio_esquina))
                .max(0.0);
            if qx * qx + qy * qy <= radio_esquina * radio_esquina {
                return true;
            }
        }
        // El arco (la mitad de arriba) y las patas hasta el cuerpo.
        let (ax, ay) = (x - cx, y - centro_arco);
        let d = (ax * ax + ay * ay).sqrt();
        if y <= centro_arco && (d - r).abs() <= grueso / 2.0 {
            return true;
        }
        y >= centro_arco
            && y <= y0
            && ((x - (cx - r)).abs() <= grueso / 2.0 || (x - (cx + r)).abs() <= grueso / 2.0)
    };

    let mut rgba = Vec::with_capacity((ancho * alto * 4) as usize);
    for j in 0..alto {
        for i in 0..ancho {
            // Cuatro muestras por pixel: bordes suaves.
            let mut cubre = 0u32;
            for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                if tinta_en(i as f32 + sx, j as f32 + sy) {
                    cubre += 1;
                }
            }
            for k in 0..3 {
                let v = (FONDO[k] as u32 * (4 - cubre) + TINTA[k] as u32 * cubre) / 4;
                rgba.push(v as u8);
            }
            rgba.push(255);
        }
    }
    (ancho, alto, rgba)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn en(rgba: &[u8], ancho: u32, x: u32, y: u32) -> [u8; 3] {
        let p = ((y * ancho + x) * 4) as usize;
        [rgba[p], rgba[p + 1], rgba[p + 2]]
    }

    #[test]
    fn una_hoja_a4_gris_con_el_candado_en_medio() {
        let (w, h, rgba) = hoja(200);
        assert_eq!((w, h), (200, 282));
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        // Las esquinas, del fondo.
        assert_eq!(en(&rgba, w, 0, 0), FONDO);
        assert_eq!(en(&rgba, w, w - 1, h - 1), FONDO);
        // El cuerpo, de tinta (un poco por debajo del ojo).
        assert_eq!(en(&rgba, w, w / 2, h / 2 + 30), TINTA);
        // El ojo de la cerradura, del fondo otra vez.
        let lado = 200.0 * 0.34;
        let ojo_y =
            ((h as f32 / 2.0 - lado * 0.15) + (h as f32 / 2.0 + lado * 0.6)) / 2.0 - lado * 0.05;
        assert_eq!(en(&rgba, w, w / 2, ojo_y as u32), FONDO);
        // Siempre igual de opaca.
        assert!(rgba.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn el_ancho_se_acota() {
        assert_eq!(hoja(1).0, 16);
        assert_eq!(hoja(100_000).0, 2048);
    }
}
