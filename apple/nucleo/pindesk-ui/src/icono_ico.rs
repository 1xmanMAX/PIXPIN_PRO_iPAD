//! **Un `.ico` de Windows con varias medidas** (6-dic-2026): los iconos de
//! los formatos que abre PinDesk (`pindesk_docs::formatos`), que se generan
//! con `examples/iconos_de_formatos.rs`.
//!
//! Cada medida va como PNG dentro del `.ico` (Windows lo lee asi desde
//! Vista, en todas las medidas): pesa poco y guarda el canal alfa tal cual.
//! El formato es el de siempre: la cabecera `ICONDIR` (6 bytes), una entrada
//! `ICONDIRENTRY` de 16 bytes por imagen y, detras, las imagenes.

/// Las medidas que lleva cada icono: las que pide el Explorador en las
/// vistas y escalas habituales (16 a 64) y la grande (256).
pub const MEDIDAS: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// **Junta las imagenes en un `.ico`**: `(lado, png)` por medida. Un lado de
/// 256 o mas se escribe como 0, que es como lo dice el formato.
pub fn empaquetar(imagenes: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let n = imagenes.len() as u16;
    let mut v = Vec::new();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&n.to_le_bytes());
    let mut sitio = 6 + 16 * imagenes.len() as u32;
    for (lado, png) in imagenes {
        let l = if *lado >= 256 { 0 } else { *lado as u8 };
        v.push(l);
        v.push(l);
        v.push(0); // sin paleta
        v.push(0); // reservado
        v.extend_from_slice(&1u16.to_le_bytes()); // planos
        v.extend_from_slice(&32u16.to_le_bytes()); // bits por pixel
        v.extend_from_slice(&(png.len() as u32).to_le_bytes());
        v.extend_from_slice(&sitio.to_le_bytes());
        sitio += png.len() as u32;
    }
    for (_, png) in imagenes {
        v.extend_from_slice(png);
    }
    v
}

/// **Lee el indice de un `.ico`**: `(lado, desde, cuanto)` de cada imagen, o
/// `None` si no es un `.ico` bien formado (para las pruebas y el generador).
pub fn indice(ico: &[u8]) -> Option<Vec<(u32, usize, usize)>> {
    let u16_en =
        |i: usize| -> Option<u16> { Some(u16::from_le_bytes([*ico.get(i)?, *ico.get(i + 1)?])) };
    let u32_en = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes([
            *ico.get(i)?,
            *ico.get(i + 1)?,
            *ico.get(i + 2)?,
            *ico.get(i + 3)?,
        ]))
    };
    if u16_en(0)? != 0 || u16_en(2)? != 1 {
        return None;
    }
    let n = u16_en(4)? as usize;
    let mut v = Vec::with_capacity(n);
    for k in 0..n {
        let e = 6 + 16 * k;
        let lado = match *ico.get(e)? {
            0 => 256,
            l => u32::from(l),
        };
        let cuanto = u32_en(e + 8)? as usize;
        let desde = u32_en(e + 12)? as usize;
        if desde.checked_add(cuanto)? > ico.len() {
            return None;
        }
        v.push((lado, desde, cuanto));
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_cabecera_y_las_entradas_dicen_donde_esta_cada_imagen() {
        let a = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let b = vec![0x89, b'P', b'N', b'G', 9];
        let ico = empaquetar(&[(16, a.clone()), (256, b.clone())]);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        // La de 256 va como 0 en el ancho y el alto.
        assert_eq!((ico[6], ico[7]), (16, 16));
        assert_eq!((ico[22], ico[23]), (0, 0));
        let i = indice(&ico).expect("indice");
        assert_eq!(i, vec![(16, 38, a.len()), (256, 38 + a.len(), b.len())]);
        assert_eq!(&ico[i[1].1..i[1].1 + i[1].2], b.as_slice());
        assert_eq!(ico.len(), 6 + 32 + a.len() + b.len());
    }

    #[test]
    fn lo_que_no_es_un_ico_no_se_lee() {
        assert!(indice(b"").is_none());
        assert!(
            indice(&[0, 0, 2, 0, 0, 0]).is_none(),
            "un cursor no es un icono"
        );
        // Una entrada que apunta fuera del fichero.
        let mut ico = empaquetar(&[(32, vec![1, 2, 3])]);
        ico.truncate(ico.len() - 1);
        assert!(indice(&ico).is_none());
        // Sin imagenes, vale (y no hay nada).
        assert_eq!(indice(&empaquetar(&[])), Some(vec![]));
    }

    #[test]
    fn las_medidas_van_de_menor_a_mayor_y_llegan_a_256() {
        assert!(MEDIDAS.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(MEDIDAS[0], 16);
        assert_eq!(*MEDIDAS.last().unwrap(), 256);
    }
}
