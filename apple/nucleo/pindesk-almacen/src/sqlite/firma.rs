//! **La firma de trigramas** de un texto ya normalizado (`FirmaDeTrigramas.kt`
//! de Android, 878942df–941486bf), bit a bit igual: un filtro de Bloom de
//! los trigramas (en unidades UTF-16, como `Char` de Kotlin) que caben dentro
//! de cada trozo separado por espacio, tabulador o salto de linea. Sirve
//! para descartar, sin leer el mensaje, los que seguro que no llevan una
//! palabra como subcadena (la busqueda de `guardados.jsonl`).
//!
//! - Cada trigrama se mezcla con SplitMix64 y da [`SONDAS`] bits.
//! - [`BITS_POR_TRIGRAMA`] bits por trigrama distinto, entre [`MIN_BYTES`] y
//!   [`MAX_BYTES`] bytes.
//! - Un texto sin trigramas no tiene firma ([`de`] da `None`).

/// La version del formato (columna `indices.version`).
pub const VERSION: i64 = 1;
/// El nombre del indice en la tabla `indices`.
pub const NOMBRE: &str = "firmas";
pub const BITS_POR_TRIGRAMA: usize = 8;
pub const SONDAS: usize = 3;
pub const MIN_BYTES: usize = 4;
pub const MAX_BYTES: usize = 32 * 1024;
const MAX_TRIGRAMAS: usize = MAX_BYTES * 8 / BITS_POR_TRIGRAMA;
const POCAS_VENTANAS: usize = 4_096;
const TABLA: usize = 1 << 17;

fn separa(c: u16) -> bool {
    c == b' ' as u16 || c == b'\t' as u16 || c == b'\n' as u16
}

fn mezcla(a: u16, b: u16, c: u16) -> u64 {
    let mut z =
        (((a as u64) << 32) | ((b as u64) << 16) | c as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn recorrer(t: &[u16], mut cada: impl FnMut(u64)) {
    let (mut a, mut b, mut seguidos) = (0u16, 0u16, 0u32);
    for &c in t {
        if separa(c) {
            seguidos = 0;
            continue;
        }
        seguidos += 1;
        if seguidos >= 3 {
            cada(mezcla(a, b, c));
        }
        a = b;
        b = c;
    }
}

/// Las posiciones de bit de un trigrama `h` en una firma de `bits` bits
/// (aritmetica de `Int` de Kotlin: 32 bits con signo que dan la vuelta).
fn sondas(h: u64, bits: usize, mut cada: impl FnMut(usize) -> bool) -> bool {
    let mut x = (h >> 32) as u32 as i32;
    let paso = (h as u32 as i32) | 1;
    for _ in 0..SONDAS {
        if !cada(((x & 0x7fff_ffff) as usize) % bits) {
            return false;
        }
        x = x.wrapping_add(paso);
    }
    true
}

fn distintos(t: &[u16], ventanas: usize) -> usize {
    if ventanas <= POCAS_VENTANAS {
        let mut todos = Vec::with_capacity(ventanas);
        recorrer(t, |h| todos.push(h));
        // `LongArray.sort()` ordena con signo; para contar distintos da igual.
        todos.sort_unstable();
        todos.dedup();
        return todos.len().max(1);
    }
    // Un texto largo: direccionamiento abierto acotado (deja de contar al
    // pasar del maximo).
    let mut tabla = vec![0u64; TABLA];
    let mut usada = vec![false; TABLA];
    let mut d = 0usize;
    recorrer(t, |h| {
        if d > MAX_TRIGRAMAS {
            return;
        }
        let mut p = ((h ^ (h >> 29)) as u32 as usize) & (TABLA - 1);
        while usada[p] && tabla[p] != h {
            p = (p + 1) & (TABLA - 1);
        }
        if !usada[p] {
            usada[p] = true;
            tabla[p] = h;
            d += 1;
        }
    });
    d
}

/// La firma de un texto **ya normalizado** (ver
/// [`crate::codec::texto_de_busqueda`]); `None` si no tiene trigramas.
pub fn de(texto_normalizado: &str) -> Option<Vec<u8>> {
    let t: Vec<u16> = texto_normalizado.encode_utf16().collect();
    let mut ventanas = 0usize;
    recorrer(&t, |_| ventanas += 1);
    if ventanas == 0 {
        return None;
    }
    let distintos = distintos(&t, ventanas);
    let bytes = (distintos * BITS_POR_TRIGRAMA)
        .div_ceil(8)
        .clamp(MIN_BYTES, MAX_BYTES);
    let mut firma = vec![0u8; bytes];
    let bits = bytes * 8;
    recorrer(&t, |h| {
        sondas(h, bits, |p| {
            firma[p >> 3] |= 1 << (p & 7);
            true
        });
    });
    Some(firma)
}

/// Los trigramas distintos de las palabras de una consulta (ya
/// normalizadas, ver [`crate::codec::palabras_de`]), en orden de aparicion.
pub fn de_consulta(palabras: &[String]) -> Vec<u64> {
    let mut vistos = Vec::new();
    let mut ya = std::collections::HashSet::new();
    for p in palabras {
        let t: Vec<u16> = p.encode_utf16().collect();
        recorrer(&t, |h| {
            if ya.insert(h) {
                vistos.push(h);
            }
        });
    }
    vistos
}

/// Si la firma de `largo` bytes que empieza en `desde` puede llevar todos
/// los `trigramas` (falso positivo posible; falso negativo, nunca).
pub fn puede(firmas: &[u8], desde: usize, largo: usize, trigramas: &[u64]) -> bool {
    if largo == 0 {
        return false;
    }
    let bits = largo * 8;
    trigramas
        .iter()
        .all(|&h| sondas(h, bits, |p| (firmas[desde + (p >> 3)] >> (p & 7)) & 1 == 1))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::codec::{normalizar_para_subcadena, palabras_de};

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    /// Los valores fijos de `FirmaDeTrigramasTest` de Android: si cambian,
    /// las firmas de los dos aparatos dejarian de ser las mismas.
    #[test]
    fn valores_fijos_como_android() {
        assert_eq!(hex(&de("abc").unwrap()), "28001000");
        let t = normalizar_para_subcadena("Revisión del forjado 👷 E-102");
        assert_eq!(hex(&de(&t).unwrap()), "08018036e0080f0d230405800f076a");
        assert_eq!(de("abc").unwrap().len(), 4);
    }

    #[test]
    fn sin_trigramas_no_hay_firma() {
        for t in ["", "ab", "a b c\nde\tfg", "\n\n", "ab cd"] {
            assert!(de(t).is_none(), "{t:?}");
        }
    }

    #[test]
    fn el_orden_y_las_repeticiones_no_cambian_la_firma() {
        assert_eq!(de("viga losa"), de("losa\n\tviga  losa viga"));
    }

    #[test]
    fn puede_descarta_y_nunca_pierde() {
        let f = de("abc").unwrap();
        let no = de_consulta(&palabras_de("abd"));
        assert!(!puede(&f, 0, f.len(), &no));
        let texto = normalizar_para_subcadena("Revisión del forjado 👷 E-102 en la planta tercera");
        let f = de(&texto).unwrap();
        for q in ["revision", "FORJADO", "e-102", "planta terc", "del forj"] {
            let t = de_consulta(&palabras_de(q));
            assert!(puede(&f, 0, f.len(), &t), "{q}");
        }
        assert!(!puede(&f, 0, 0, &de_consulta(&palabras_de("abc"))));
    }

    #[test]
    fn un_texto_largo_cuenta_con_la_tabla() {
        let largo: String = (0..20_000).map(|i| format!("p{i} ")).collect();
        let f = de(&largo).unwrap();
        assert!(f.len() > MIN_BYTES && f.len() <= MAX_BYTES);
        let t = de_consulta(&palabras_de("p12345"));
        assert!(puede(&f, 0, f.len(), &t));
    }
}
