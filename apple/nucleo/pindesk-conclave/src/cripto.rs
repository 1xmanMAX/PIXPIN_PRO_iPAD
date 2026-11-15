//! Las piezas de cifrado que piden las dos normas: RC4, AES sin relleno
//! (ECB y CBC) y los hashes. Solo para **leer** archivos ajenos.

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use md5::Digest;

/// RC4 (ARCFOUR), el de toda la vida; aqui solo para leer archivos ajenos.
/// Una clave vacia no cifra nada (y no rompe).
pub fn rc4(clave: &[u8], datos: &[u8]) -> Vec<u8> {
    if clave.is_empty() {
        return datos.to_vec();
    }
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(clave[i % clave.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    datos
        .iter()
        .map(|&b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

pub fn md5(partes: &[&[u8]]) -> Vec<u8> {
    let mut h = md5::Md5::new();
    for p in partes {
        h.update(p);
    }
    h.finalize().to_vec()
}

pub fn sha1(partes: &[&[u8]]) -> Vec<u8> {
    let mut h = sha1::Sha1::new();
    for p in partes {
        h.update(p);
    }
    h.finalize().to_vec()
}

pub fn sha256(partes: &[&[u8]]) -> Vec<u8> {
    let mut h = sha2::Sha256::new();
    for p in partes {
        h.update(p);
    }
    h.finalize().to_vec()
}

/// Los hashes que nombra el XML de Office (`hashAlgorithm`) y el algoritmo
/// 2.B del PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hash {
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    pub fn de(partes: &[&[u8]], cual: Hash) -> Vec<u8> {
        fn con<D: Digest>(partes: &[&[u8]]) -> Vec<u8> {
            let mut h = D::new();
            for p in partes {
                h.update(p);
            }
            h.finalize().to_vec()
        }
        match cual {
            Hash::Md5 => con::<md5::Md5>(partes),
            Hash::Sha1 => con::<sha1::Sha1>(partes),
            Hash::Sha256 => con::<sha2::Sha256>(partes),
            Hash::Sha384 => con::<sha2::Sha384>(partes),
            Hash::Sha512 => con::<sha2::Sha512>(partes),
        }
    }

    pub fn largo(self) -> usize {
        match self {
            Hash::Md5 => 16,
            Hash::Sha1 => 20,
            Hash::Sha256 => 32,
            Hash::Sha384 => 48,
            Hash::Sha512 => 64,
        }
    }
}

/// Un cifrador AES de 128, 192 o 256 bits segun el largo de la clave.
enum Aes {
    A128(aes::Aes128),
    A192(aes::Aes192),
    A256(aes::Aes256),
}

impl Aes {
    fn nuevo(clave: &[u8]) -> Option<Aes> {
        Some(match clave.len() {
            16 => Aes::A128(aes::Aes128::new_from_slice(clave).ok()?),
            24 => Aes::A192(aes::Aes192::new_from_slice(clave).ok()?),
            32 => Aes::A256(aes::Aes256::new_from_slice(clave).ok()?),
            _ => return None,
        })
    }

    fn descifrar(&self, bloque: &mut [u8]) {
        let b = GenericArray::from_mut_slice(bloque);
        match self {
            Aes::A128(c) => c.decrypt_block(b),
            Aes::A192(c) => c.decrypt_block(b),
            Aes::A256(c) => c.decrypt_block(b),
        }
    }

    fn cifrar(&self, bloque: &mut [u8]) {
        let b = GenericArray::from_mut_slice(bloque);
        match self {
            Aes::A128(c) => c.encrypt_block(b),
            Aes::A192(c) => c.encrypt_block(b),
            Aes::A256(c) => c.encrypt_block(b),
        }
    }
}

/// AES-ECB sin relleno: descifra los bloques enteros de `datos` (lo que
/// sobra al final se queda fuera). `None` con una clave de largo raro.
pub fn aes_ecb_descifrar(clave: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let c = Aes::nuevo(clave)?;
    let mut out = datos[..datos.len() / 16 * 16].to_vec();
    for b in out.chunks_exact_mut(16) {
        c.descifrar(b);
    }
    Some(out)
}

/// AES-CBC sin relleno con el vector `iv` (16 bytes): descifra los bloques
/// enteros de `datos`.
pub fn aes_cbc_descifrar(clave: &[u8], iv: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let c = Aes::nuevo(clave)?;
    if iv.len() != 16 {
        return None;
    }
    let mut out = datos[..datos.len() / 16 * 16].to_vec();
    let mut anterior: [u8; 16] = iv.try_into().ok()?;
    for b in out.chunks_exact_mut(16) {
        let cifrado: [u8; 16] = (&*b).try_into().ok()?;
        c.descifrar(b);
        for (x, a) in b.iter_mut().zip(anterior) {
            *x ^= a;
        }
        anterior = cifrado;
    }
    Some(out)
}

/// AES-CBC sin relleno, cifrando (el algoritmo 2.B del PDF lo pide).
/// `datos` tiene que medir bloques enteros.
pub fn aes_cbc_cifrar(clave: &[u8], iv: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let c = Aes::nuevo(clave)?;
    if iv.len() != 16 || datos.len() % 16 != 0 {
        return None;
    }
    let mut out = datos.to_vec();
    let mut anterior: [u8; 16] = iv.try_into().ok()?;
    for b in out.chunks_exact_mut(16) {
        for (x, a) in b.iter_mut().zip(anterior) {
            *x ^= a;
        }
        c.cifrar(b);
        anterior = (&*b).try_into().ok()?;
    }
    Some(out)
}

/// Una copia de `b` de `n` bytes: cortada, o alargada con ceros (el
/// `copyOf` de Kotlin).
pub fn copia(b: &[u8], n: usize) -> Vec<u8> {
    let mut v = b[..b.len().min(n)].to_vec();
    v.resize(n, 0);
    v
}

pub fn le16(b: &[u8], p: usize) -> u32 {
    match b.get(p..p + 2) {
        Some(x) => u16::from_le_bytes([x[0], x[1]]) as u32,
        None => 0,
    }
}

pub fn le32(b: &[u8], p: usize) -> u32 {
    match b.get(p..p + 4) {
        Some(x) => u32::from_le_bytes([x[0], x[1], x[2], x[3]]),
        None => 0,
    }
}

pub fn le64(b: &[u8], p: usize) -> u64 {
    le32(b, p) as u64 | ((le32(b, p + 4) as u64) << 32)
}

/// La contrasena en UTF-16LE, como la quiere Office.
pub fn utf16le(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn rc4_conocido_de_la_rfc_6229() {
        // RFC 6229, clave de 40 bits 0x0102030405: los primeros 16 bytes.
        let flujo = rc4(&[1, 2, 3, 4, 5], &[0u8; 16]);
        assert_eq!(flujo, hex("b2396305f03dc027ccc3524a0a1118a8"));
    }

    #[test]
    fn aes_conocido_de_la_fips_197() {
        // FIPS-197, apendice C.1 (AES-128) y C.3 (AES-256).
        let claro = hex("00112233445566778899aabbccddeeff");
        let k128 = hex("000102030405060708090a0b0c0d0e0f");
        let c128 = aes_cbc_cifrar(&k128, &[0; 16], &claro).unwrap();
        assert_eq!(c128, hex("69c4e0d86a7b0430d8cdb78070b4c55a"));
        assert_eq!(aes_ecb_descifrar(&k128, &c128).unwrap(), claro);
        let k256 = hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let c256 = aes_cbc_cifrar(&k256, &[0; 16], &claro).unwrap();
        assert_eq!(c256, hex("8ea2b7ca516745bfeafc49904b496089"));
        assert_eq!(aes_cbc_descifrar(&k256, &[0; 16], &c256).unwrap(), claro);
    }

    #[test]
    fn cbc_de_varios_bloques_va_y_vuelve() {
        let k = [7u8; 16];
        let iv = [9u8; 16];
        let claro: Vec<u8> = (0..64u8).collect();
        let c = aes_cbc_cifrar(&k, &iv, &claro).unwrap();
        assert_ne!(c, claro);
        assert_eq!(aes_cbc_descifrar(&k, &iv, &c).unwrap(), claro);
    }

    #[test]
    fn copia_corta_y_alarga() {
        assert_eq!(copia(&[1, 2, 3], 2), vec![1, 2]);
        assert_eq!(copia(&[1, 2], 4), vec![1, 2, 0, 0]);
    }
}
