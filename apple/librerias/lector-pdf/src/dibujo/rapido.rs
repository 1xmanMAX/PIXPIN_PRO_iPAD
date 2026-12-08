//! **Los bucles calientes del pintor, sin saltos** (dic-2026, docs/procesadores.md): componer un glifo de la caché,
//! poner el papel debajo de lo pintado, rellenar tramos de un color liso, pasar de RGBA a BGRA y ver si una tesela es solo
//! papel. Antes iban píxel a píxel con `if` (transparente: saltar; opaco: copiar), y así el compilador no los podía
//! vectorizar. Ahora van **sin saltos, con la misma aritmética entera para todos los píxeles**, escritos canal a canal
//! para que LLVM los convierta en NEON con `ld4`/`st4` en arm64 y en armv7 (target `thumbv7neon`, ver `compilar.sh`) y
//! en SSE2/AVX2 en el PC. Comprobado en el ensamblador (docs/procesadores.md); sin `unsafe` ni intrínsecos.
//!
//! **El resultado es idéntico bit a bit** al de antes ([antes], que se queda para las pruebas y el banco): los casos que
//! se saltaban dan lo mismo con la fórmula general, porque `div255(x·255) = x` y `div255(x·0) = 0` son exactos:
//!
//! - cobertura 0 o tinta transparente: `s = 0` y `0 + div255(d·255) = d`;
//! - tinta opaca: `s + div255(d·0) = s`;
//! - papel sobre lo transparente: `0 + div255(papel·255) = papel`.
//!
//! Todo cabe en 16 bits (`255·255 + 128 + 254 < 65 536`): ocho canales por registro NEON de 128 bits.
//!
//! **Qué hace ya tiny-skia** (0.12, opción `simd`): sus tuberías de coma flotante y de 16 bits (`wide::f32x4`, `u16x16`)
//! usan NEON en arm64 y SSE/AVX en x86; en armv7 van en escalar y solo las vectoriza LLVM si se compila con `+neon`. Aquí no
//! se toca nada de tiny-skia: solo lo que el pintor propio hace a mano por fuera de su tubería.

/// `x/255` redondeado para `x ≤ 255·255` (sin dividir; exacto).
#[inline(always)]
fn div255(x: u16) -> u16 {
    let v = x + 128;
    (v + (v >> 8)) >> 8
}

/// **El papel `bg` (premultiplicado) debajo de lo pintado** (premultiplicado): `d + bg·(255 − a_d)/255`.
///
/// De 16 en 16 píxeles: si los 16 son opacos (una foto, un relleno) no se toca nada; si los 16 están vacíos (el papel
/// alrededor del texto) se copia el papel; si hay de todo, la fórmula entera, vectorizada ([canales::papel_debajo]).
/// Mirarlo es un AND y un OR de 16 palabras, que no cuesta lo que costaba el salto de cada píxel.
pub fn papel_debajo(dest: &mut [u8], bg: [u8; 4]) {
    let papel = u32::from_le_bytes(bg);
    let mut bloques = dest.chunks_exact_mut(64);
    for b in &mut bloques {
        let (mut y, mut o) = (u32::MAX, 0u32);
        for w in b.chunks_exact(4) {
            let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
            y &= v;
            o |= v;
        }
        if y >> 24 == 0xFF {
            continue;
        }
        if o == 0 {
            for w in b.chunks_exact_mut(4) {
                w.copy_from_slice(&papel.to_le_bytes());
            }
            continue;
        }
        canales::papel_debajo(b, bg);
    }
    canales::papel_debajo(bloques.into_remainder(), bg);
}

/// **Un glifo (cobertura 0–255) del color `pre` (premultiplicado, 0–255) sobre una fila**: `s = pre·cob/255`,
/// `d = s + d·(255 − s_a)/255`. `cob` tiene un byte por píxel y `d` cuatro.
///
/// En ARM, canal a canal ([canales::componer_cobertura], `ld4`/`st4`); en x86, que no tiene `ld4` y lo resuelve con
/// barajados, por bloques de 4 píxeles ([bloques::componer_cobertura]): es lo que midió mejor en cada uno.
#[inline]
pub fn componer_cobertura(cob: &[u8], d: &mut [u8], pre: [u8; 4]) {
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    bloques::componer_cobertura(cob, d, pre);
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    {
        // De 16 en 16 píxeles: los que no tienen cobertura (lo más común alrededor de una letra) no se tocan.
        let n = cob.len().min(d.len() / 4);
        let (mut dc, mut cc) = (d[..n * 4].chunks_exact_mut(64), cob[..n].chunks_exact(16));
        for (db, cb) in (&mut dc).zip(&mut cc) {
            if u128::from_ne_bytes(cb.try_into().unwrap()) != 0 {
                canales::componer_cobertura(cb, db, pre);
            }
        }
        canales::componer_cobertura(cc.remainder(), dc.into_remainder(), pre);
    }
}

/// **Un tramo de un color liso** (`pre` premultiplicado, alfa < 255) sobre una fila: `d = pre + d·(255 − a)/255`. Con alfa
/// 255 es una copia (lo hace quien llama). Como [componer_cobertura]: canal a canal en ARM, por bloques en x86.
#[inline]
pub fn rellenar_fila(fila: &mut [u8], pre: [u8; 4]) {
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    bloques::rellenar_fila(fila, pre);
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    canales::rellenar_fila(fila, pre);
}

/// Canal a canal sobre `chunks_exact_mut(4)`: acceso entrelazado (`ld4`/`st4` en NEON, 16 píxeles por vuelta en arm64 y
/// 8 en armv7).
#[doc(hidden)]
pub mod canales {
    use super::div255;

    /// [super::papel_debajo] sin mirar nada: la fórmula en todos los píxeles.
    pub fn papel_debajo(dest: &mut [u8], bg: [u8; 4]) {
        let b = bg.map(|v| v as u16);
        for px in dest.chunks_exact_mut(4) {
            let k = 255 - px[3] as u16;
            let r = (px[0] as u16 + div255(b[0] * k)).min(255) as u8;
            let g = (px[1] as u16 + div255(b[1] * k)).min(255) as u8;
            let bl = (px[2] as u16 + div255(b[2] * k)).min(255) as u8;
            let a = (px[3] as u16 + div255(b[3] * k)).min(255) as u8;
            px[0] = r;
            px[1] = g;
            px[2] = bl;
            px[3] = a;
        }
    }

    pub fn componer_cobertura(cob: &[u8], d: &mut [u8], pre: [u8; 4]) {
        let p = pre.map(|v| v as u16);
        let n = cob.len().min(d.len() / 4);
        let (cob, d) = (&cob[..n], &mut d[..n * 4]);
        for (i, px) in d.chunks_exact_mut(4).enumerate() {
            let c = cob[i] as u16;
            let (s0, s1, s2, s3) = (div255(p[0] * c), div255(p[1] * c), div255(p[2] * c), div255(p[3] * c));
            let k = 255 - s3;
            let r = (s0 + div255(px[0] as u16 * k)).min(255) as u8;
            let g = (s1 + div255(px[1] as u16 * k)).min(255) as u8;
            let b = (s2 + div255(px[2] as u16 * k)).min(255) as u8;
            let a = (s3 + div255(px[3] as u16 * k)).min(255) as u8;
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = a;
        }
    }

    pub fn rellenar_fila(fila: &mut [u8], pre: [u8; 4]) {
        let p = pre.map(|v| v as u16);
        let inv = 255 - p[3];
        for px in fila.chunks_exact_mut(4) {
            let r = (p[0] + div255(px[0] as u16 * inv)).min(255) as u8;
            let g = (p[1] + div255(px[1] as u16 * inv)).min(255) as u8;
            let b = (p[2] + div255(px[2] as u16 * inv)).min(255) as u8;
            let a = (p[3] + div255(px[3] as u16 * inv)).min(255) as u8;
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = a;
        }
    }
}

/// Por bloques de 4 píxeles (16 bytes) en arrays: lo mejor en x86 (SSE2/AVX2 sin `ld4`).
#[doc(hidden)]
pub mod bloques {
    use super::div255;

    pub fn componer_cobertura(cob: &[u8], d: &mut [u8], pre: [u8; 4]) {
        let n = cob.len().min(d.len() / 4);
        let (cob, d) = (&cob[..n], &mut d[..n * 4]);
        let pre16: [u16; 16] = std::array::from_fn(|i| pre[i & 3] as u16);
        let mut dc = d.chunks_exact_mut(16);
        let mut cc = cob.chunks_exact(4);
        for (db, cb) in (&mut dc).zip(&mut cc) {
            // Cuatro píxeles sin nada que poner (lo más común alrededor de una letra): nada.
            if u32::from_ne_bytes(cb.try_into().unwrap()) == 0 {
                continue;
            }
            let t: [u8; 16] = (&*db).try_into().unwrap();
            let s: [u16; 16] = std::array::from_fn(|i| div255(pre16[i] * cb[i >> 2] as u16));
            let o: [u8; 16] = std::array::from_fn(|i| (s[i] + div255(t[i] as u16 * (255 - s[(i & !3) + 3]))).min(255) as u8);
            db.copy_from_slice(&o);
        }
        super::canales::componer_cobertura(cc.remainder(), dc.into_remainder(), pre);
    }

    pub fn rellenar_fila(fila: &mut [u8], pre: [u8; 4]) {
        let inv = 255 - pre[3] as u16;
        let pre16: [u16; 16] = std::array::from_fn(|i| pre[i & 3] as u16);
        let mut bloques = fila.chunks_exact_mut(16);
        for b in &mut bloques {
            let t: [u8; 16] = (&*b).try_into().unwrap();
            let o: [u8; 16] = std::array::from_fn(|i| (pre16[i] + div255(t[i] as u16 * inv)).min(255) as u8);
            b.copy_from_slice(&o);
        }
        super::canales::rellenar_fila(bloques.into_remainder(), pre);
    }
}

/// **RGBA → BGRA** (o al revés): el mapa de bits de Windows y de los gráficos de escritorio de las pruebas. En Android no
/// hace falta (su ARGB_8888 guarda R, G, B, A en memoria). El intercambio de siempre ya lo vectoriza bien LLVM.
pub fn a_bgra(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
}

/// **Si todo es papel blanco opaco** (`FF FF FF FF`): para la tesela en blanco compartida de la app. De 64 en 64 bytes con
/// un AND (sin salir a cada byte, que no se vectoriza).
pub fn es_blanco(buf: &[u8]) -> bool {
    let mut bloques = buf.chunks_exact(64);
    for b in &mut bloques {
        if b.iter().fold(0xFFu8, |a, &x| a & x) != 0xFF {
            return false;
        }
    }
    bloques.remainder().iter().all(|&x| x == 0xFF)
}

/// **Lo de antes**, píxel a píxel con saltos: la referencia de las pruebas (igualdad bit a bit) y del banco
/// (`examples/procesador.rs`). No lo usa el pintor.
#[doc(hidden)]
pub mod antes {
    #[inline(always)]
    fn div255(v: u32) -> u32 {
        let v = v + 128;
        (v + (v >> 8)) >> 8
    }

    pub fn papel_debajo(dest: &mut [u8], bg8: [u8; 4]) {
        let bg = bg8.map(|v| v as u32);
        for px in dest.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a == 255 {
                continue;
            }
            if a == 0 && px[0] == 0 && px[1] == 0 && px[2] == 0 {
                px.copy_from_slice(&bg8);
                continue;
            }
            let k = 255 - a;
            for c in 0..4 {
                px[c] = (px[c] as u32 + div255(bg[c] * k)).min(255) as u8;
            }
        }
    }

    fn tinta(pre: [u32; 4], cob: u32) -> [u8; 4] {
        pre.map(|c| {
            let v = c * cob + 128;
            ((v + (v >> 8)) >> 8).min(255) as u8
        })
    }

    pub fn componer_cobertura(cob: &[u8], d: &mut [u8], pre8: [u8; 4]) {
        let pre = pre8.map(|v| v as u32);
        for (&c, d) in cob.iter().zip(d.chunks_exact_mut(4)) {
            if c == 0 {
                continue;
            }
            let s = tinta(pre, c as u32);
            let sa = s[3] as u32;
            if sa == 0 {
                continue;
            }
            if sa == 255 {
                d.copy_from_slice(&s);
                continue;
            }
            let k = 255 - sa;
            for j in 0..4 {
                let v = d[j] as u32 * k + 128;
                d[j] = (s[j] as u32 + ((v + (v >> 8)) >> 8)).min(255) as u8;
            }
        }
    }

    pub fn rellenar_fila(fila: &mut [u8], pre8: [u8; 4]) {
        let pre = pre8.map(|v| v as u32);
        let inv = 255 - pre[3];
        for px in fila.chunks_exact_mut(4) {
            for k in 0..4 {
                px[k] = (pre[k] + (px[k] as u32 * inv + 127) / 255).min(255) as u8;
            }
        }
    }

    pub fn a_bgra(buf: &mut [u8]) {
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }

    pub fn es_blanco(buf: &[u8]) -> bool {
        buf.iter().all(|&x| x == 0xFF)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Píxeles premultiplicados válidos (canal ≤ alfa) y algunos raros (canal > alfa, alfa 0 con color: los modos de
    /// mezcla pueden dejarlos), con todos los alfas.
    fn pixeles() -> Vec<u8> {
        let mut v = Vec::new();
        let mut x = 0x1234_5678u32;
        for a in 0..=255u32 {
            for _ in 0..40 {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                let raro = x % 7 == 0;
                let m = if raro { 255 } else { a };
                v.extend_from_slice(&[(x % (m + 1)) as u8, ((x >> 8) % (m + 1)) as u8, ((x >> 16) % (m + 1)) as u8, a as u8]);
            }
        }
        v.extend_from_slice(&[0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 255, 7, 0, 0, 0]);
        v
    }

    #[test]
    fn el_papel_da_lo_mismo_que_antes() {
        for bg in [[255u8; 4], [240, 230, 200, 255], [10, 20, 30, 128], [0, 0, 0, 0]] {
            for corte in [0usize, 4, 12, 16, 20] {
                let mut a = pixeles();
                a.truncate(a.len() - corte);
                // Con bloques enteros opacos y vacíos delante (los que se saltan o se copian).
                let mut a = [vec![255u8; 64 * 3], vec![0u8; 64 * 2], vec![9, 9, 9, 255].repeat(16), a].concat();
                let (mut b, mut c) = (a.clone(), a.clone());
                antes::papel_debajo(&mut a, bg);
                papel_debajo(&mut b, bg);
                canales::papel_debajo(&mut c, bg);
                assert_eq!(a, b, "papel {bg:?}");
                assert_eq!(a, c, "canales: papel {bg:?}");
            }
        }
    }

    #[test]
    fn el_glifo_da_lo_mismo_que_antes_en_todos_los_casos() {
        let fondo = pixeles();
        let n = fondo.len() / 4;
        // Todas las coberturas en todos los píxeles (desplazando la serie), con colores opacos, a medias y transparentes.
        for pre in [[0u8, 0, 0, 255], [255, 255, 255, 255], [12, 80, 200, 255], [60, 30, 10, 128], [1, 2, 3, 3], [0, 0, 0, 0]] {
            for paso in [0usize, 1, 3, 97] {
                // Con tramos de 16 y más sin cobertura (los que se saltan).
                let cob: Vec<u8> = (0..n).map(|i| if i % 9 == 0 || (i / 40) % 3 == 1 { 0 } else { ((i * 7 + paso) % 256) as u8 }).collect();
                for corte in [0usize, 1, 3] {
                    let (c, mut a) = (&cob[..n - corte], fondo[..(n - corte) * 4].to_vec());
                    let (mut b, mut b2, mut b3) = (a.clone(), a.clone(), a.clone());
                    antes::componer_cobertura(c, &mut a, pre);
                    canales::componer_cobertura(c, &mut b, pre);
                    bloques::componer_cobertura(c, &mut b2, pre);
                    componer_cobertura(c, &mut b3, pre);
                    assert_eq!(a, b, "canales: pre {pre:?}, paso {paso}");
                    assert_eq!(a, b2, "bloques: pre {pre:?}, paso {paso}");
                    assert_eq!(a, b3, "la que se usa: pre {pre:?}, paso {paso}");
                }
            }
        }
    }

    #[test]
    fn el_relleno_da_lo_mismo_que_antes() {
        // Exhaustivo en lo que importa: cada valor de canal con cada alfa del color.
        for a in 0..255u8 {
            let pre = [a / 3, a / 2, a, a];
            let mut x: Vec<u8> = (0..=255u8).flat_map(|v| [v, 255 - v, v / 2, v]).collect();
            x.extend_from_slice(&[9, 8, 7, 6, 5, 4, 3, 2]);
            let (mut y, mut y2) = (x.clone(), x.clone());
            antes::rellenar_fila(&mut x, pre);
            canales::rellenar_fila(&mut y, pre);
            bloques::rellenar_fila(&mut y2, pre);
            assert_eq!(x, y, "canales: alfa {a}");
            assert_eq!(x, y2, "bloques: alfa {a}");
        }
    }

    #[test]
    fn bgra_y_blanco() {
        let mut a = pixeles();
        let mut b = a.clone();
        antes::a_bgra(&mut a);
        a_bgra(&mut b);
        assert_eq!(a, b);
        let mut blanco = vec![0xFFu8; 256 * 256 * 4];
        assert!(es_blanco(&blanco));
        for i in [0, 63, 64, 1000, blanco.len() - 1] {
            blanco[i] = 0xFE;
            assert!(!es_blanco(&blanco) && !antes::es_blanco(&blanco));
            blanco[i] = 0xFF;
        }
        assert!(es_blanco(&blanco[..13]));
    }
}
