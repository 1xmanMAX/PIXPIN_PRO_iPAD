//! **El emoji nitido a cualquier zoom** (Android `EmojiVectorial`,
//! 4-dic-2026, el usuario: «las pegatinas, que son los emojis, se anaden
//! como una foto medio pixelada; debe anadirse como los emojis pero en
//! vectorial»).
//!
//! El emoji se guarda **como texto** (un elemento `text`) y en pantalla lo
//! pinta DirectWrite con la letra de color del sistema, que en Direct2D son
//! capas vectoriales: nitido a cualquier tamano sin hacer nada. Lo que si
//! hace falta es **el PDF exportado**: ningun lector de PDF pinta los colores
//! de una letra (`COLR`), asi que alli va como una imagen grande con
//! transparencia ([`lado_para_pdf`]).

/// El lado mayor del mapa de un emoji.
pub const MAXIMO: u32 = 1024;

/// Lo que mide en el PDF el mapa de un emoji de letra `tamano` (en puntos):
/// de sobra para ampliarlo.
pub fn lado_para_pdf(tamano: f64) -> u32 {
    if !(tamano.is_finite() && tamano > 0.0) {
        256
    } else {
        (tamano * 8.0).clamp(256.0, MAXIMO as f64) as u32
    }
}

/// El lado (px) del mapa de un emoji que en pantalla mide `lado` px: por
/// escalones de 2^(1/4), hacia arriba (no se rehace en cada pixel de zoom).
pub fn lado_del_mapa(lado: f64) -> u32 {
    if !(lado.is_finite() && lado > 0.0) {
        return 96;
    }
    let paso = 2f64.powf((lado.log2() * 4.0 - 1e-9).ceil() / 4.0);
    (paso.ceil() as u32).clamp(1, MAXIMO)
}

/// **El escalon del aumento**: por pasos de 2^(1/2) y hacia arriba.
pub fn escalon(aumento: f64) -> f64 {
    if !(aumento.is_finite() && aumento > 0.0) {
        return 1.0;
    }
    let z = aumento.clamp(0.25, 16.0);
    2f64.powf((z.log2() * 2.0 - 1e-9).ceil() / 2.0)
}

/// Si `cp` es de los que forman un emoji (o lo modifican).
/// (Las banderas, U+1F1E6.., y los tonos de piel caen en el primer tramo.)
fn de_emoji(cp: u32) -> bool {
    matches!(cp,
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x2300..=0x23FF
        | 0xE0020..=0xE007F | 0x2194..=0x21AA | 0x25AA..=0x25FE
        | 0x200D | 0xFE0F | 0xFE0E | 0x20E3 | 0x3030 | 0x303D | 0x3297 | 0x3299
        | 0x00A9 | 0x00AE | 0x2122 | 0x2139 | 0x24C2 | 0x2934 | 0x2935)
}

/// Lo que solo modifica (no se ve solo).
fn modificador(cp: u32) -> bool {
    matches!(cp, 0x200D | 0xFE0F | 0xFE0E | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0x20E3)
}

/// **Si `texto` es solo emojis** (con espacios o saltos entre ellos), y al
/// menos uno.
pub fn es_solo_emoji(texto: &str) -> bool {
    let cs: Vec<char> = texto.chars().collect();
    let mut alguno = false;
    for (i, &c) in cs.iter().enumerate() {
        let cp = c as u32;
        if c == ' ' || c == '\n' {
            continue;
        }
        // Las teclas «1️⃣», «#️⃣»: la cifra va delante de su marco.
        if (c.is_ascii_digit() || c == '#' || c == '*')
            && cs[i + 1..cs.len().min(i + 3)].contains(&'\u{20E3}')
        {
            alguno = true;
            continue;
        }
        if !de_emoji(cp) {
            return false;
        }
        if !modificador(cp) {
            alguno = true;
        }
    }
    alguno
}
