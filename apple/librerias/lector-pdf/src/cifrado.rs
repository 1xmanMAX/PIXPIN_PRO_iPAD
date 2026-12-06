//! **El gestor de seguridad estándar** (ISO 32000-1, 7.6.3; ISO 32000-2, 7.6.4): revisiones 2 a 6, RC4 de 40 a 128
//! bits y AES de 128 y 256 bits, con la contraseña de usuario (la vacía, casi siempre) o la de propietario.
//!
//! RC4 es tan corto que va escrito aquí; AES, MD5 y SHA-2 son de los crates `aes`, `md-5` y `sha2` (MIT/Apache).

use crate::error::{Error, Resultado};
use crate::objeto::{Dicc, Obj, Ref};
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use md5::{Digest, Md5};
use sha2::{Sha256, Sha384, Sha512};

/// El relleno de las contraseñas (Algoritmo 2, paso a).
pub const RELLENO: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00,
    0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metodo {
    Ninguno,
    Rc4,
    Aes128,
    Aes256,
}

#[derive(Clone, Debug)]
pub struct Cifrador {
    pub clave: Vec<u8>,
    pub revision: i64,
    pub flujos: Metodo,
    pub cadenas: Metodo,
    pub metadatos_cifrados: bool,
    /// Si se entró con la contraseña de propietario.
    pub propietario: bool,
    pub permisos: i32,
}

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
            b ^ s[(s[i as usize].wrapping_add(s[j as usize])) as usize]
        })
        .collect()
}

fn md5(partes: &[&[u8]]) -> [u8; 16] {
    let mut h = Md5::new();
    for p in partes {
        h.update(p);
    }
    h.finalize().into()
}

/// AES-CBC sin relleno (para las claves de AES-256 y el hash de la revisión 6).
fn aes_cbc_descifrar_sin_relleno(clave: &[u8], iv: &[u8; 16], datos: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(datos.len());
    let mut previo = *iv;
    macro_rules! hacer {
        ($c:expr) => {{
            let c = $c;
            for bloque in datos.chunks_exact(16) {
                let mut b = aes::Block::clone_from_slice(bloque);
                c.decrypt_block(&mut b);
                for k in 0..16 {
                    out.push(b[k] ^ previo[k]);
                }
                previo.copy_from_slice(bloque);
            }
        }};
    }
    match clave.len() {
        16 => hacer!(aes::Aes128::new_from_slice(clave).unwrap()),
        32 => hacer!(aes::Aes256::new_from_slice(clave).unwrap()),
        _ => {}
    }
    out
}

pub fn aes_cbc_cifrar_sin_relleno(clave: &[u8], iv: &[u8; 16], datos: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(datos.len());
    let mut previo = *iv;
    macro_rules! hacer {
        ($c:expr) => {{
            let c = $c;
            for bloque in datos.chunks_exact(16) {
                let mut b = aes::Block::default();
                for k in 0..16 {
                    b[k] = bloque[k] ^ previo[k];
                }
                c.encrypt_block(&mut b);
                out.extend_from_slice(&b);
                previo.copy_from_slice(&b);
            }
        }};
    }
    match clave.len() {
        16 => hacer!(aes::Aes128::new_from_slice(clave).unwrap()),
        32 => hacer!(aes::Aes256::new_from_slice(clave).unwrap()),
        _ => {}
    }
    out
}

/// Descifra un flujo o cadena AES-CBC con el IV delante y relleno PKCS#5 (7.6.2). Tolerante: relleno malo, se deja.
fn aes_descifrar(clave: &[u8], datos: &[u8]) -> Vec<u8> {
    if datos.len() < 16 {
        return Vec::new();
    }
    let iv: [u8; 16] = datos[..16].try_into().unwrap();
    let cuerpo = &datos[16..datos.len() - (datos.len() - 16) % 16];
    let mut v = aes_cbc_descifrar_sin_relleno(clave, &iv, cuerpo);
    if let Some(&p) = v.last() {
        let p = p as usize;
        if (1..=16).contains(&p) && p <= v.len() && v[v.len() - p..].iter().all(|&x| x as usize == p) {
            v.truncate(v.len() - p);
        }
    }
    v
}

fn rellenar(clave: &[u8]) -> [u8; 32] {
    let mut p = [0u8; 32];
    let n = clave.len().min(32);
    p[..n].copy_from_slice(&clave[..n]);
    p[n..].copy_from_slice(&RELLENO[..32 - n]);
    p
}

/// Algoritmo 2: la clave del archivo a partir de una contraseña de usuario (revisiones 2–4).
pub fn clave_r4(clave_usuario: &[u8], o: &[u8], p: i32, id0: &[u8], r: i64, largo: usize, meta_cifrada: bool) -> Vec<u8> {
    let mut h = Md5::new();
    h.update(rellenar(clave_usuario));
    h.update(&o[..o.len().min(32)]);
    h.update(p.to_le_bytes());
    h.update(id0);
    if r >= 4 && !meta_cifrada {
        h.update([0xFF; 4]);
    }
    let mut k: [u8; 16] = h.finalize().into();
    let n = largo.clamp(5, 16);
    if r >= 3 {
        for _ in 0..50 {
            k = md5(&[&k[..n]]);
        }
    }
    k[..n].to_vec()
}

/// Algoritmos 4 y 5: el `/U` que corresponde a una clave de archivo.
pub fn valor_u_r4(clave: &[u8], id0: &[u8], r: i64) -> Vec<u8> {
    if r == 2 {
        rc4(clave, &RELLENO)
    } else {
        let mut x = rc4(clave, &md5(&[&RELLENO, id0]));
        for i in 1..=19u8 {
            let k: Vec<u8> = clave.iter().map(|b| b ^ i).collect();
            x = rc4(&k, &x);
        }
        x.resize(32, 0);
        x
    }
}

/// Algoritmo 3: el `/O` (lo usan las pruebas para escribir archivos cifrados, y el algoritmo 7 al revés).
fn clave_o_r4(clave_propietario: &[u8], r: i64, largo: usize) -> Vec<u8> {
    let mut k = md5(&[&rellenar(clave_propietario)]);
    let n = if r == 2 { 5 } else { largo.clamp(5, 16) };
    if r >= 3 {
        for _ in 0..50 {
            k = md5(&[&k[..n]]);
        }
    }
    k[..n].to_vec()
}

pub fn valor_o_r4(clave_propietario: &[u8], clave_usuario: &[u8], r: i64, largo: usize) -> Vec<u8> {
    let k = clave_o_r4(clave_propietario, r, largo);
    let mut x = rc4(&k, &rellenar(clave_usuario));
    if r >= 3 {
        for i in 1..=19u8 {
            let kk: Vec<u8> = k.iter().map(|b| b ^ i).collect();
            x = rc4(&kk, &x);
        }
    }
    x
}

/// Algoritmo 2.B (revisión 6): el hash iterado de SHA-256/384/512 con AES-128.
pub fn hash_r6(clave: &[u8], sal: &[u8], u: &[u8]) -> [u8; 32] {
    let mut k: Vec<u8> = {
        let mut h = Sha256::new();
        h.update(clave);
        h.update(sal);
        h.update(u);
        h.finalize().to_vec()
    };
    let mut ronda = 0u32;
    loop {
        let mut k1 = Vec::with_capacity(64 * (clave.len() + k.len() + u.len()));
        for _ in 0..64 {
            k1.extend_from_slice(clave);
            k1.extend_from_slice(&k);
            k1.extend_from_slice(u);
        }
        let iv: [u8; 16] = k[16..32].try_into().unwrap();
        let e = aes_cbc_cifrar_sin_relleno(&k[..16], &iv, &k1);
        let resto = e[..16].iter().map(|&b| b as u32).sum::<u32>() % 3;
        k = match resto {
            0 => Sha256::digest(&e).to_vec(),
            1 => Sha384::digest(&e).to_vec(),
            _ => Sha512::digest(&e).to_vec(),
        };
        ronda += 1;
        if ronda >= 64 && (*e.last().unwrap() as u32) <= ronda - 32 {
            break;
        }
        if ronda > 2000 {
            break;
        }
    }
    k[..32].try_into().unwrap()
}

fn hash_r56(r: i64, clave: &[u8], sal: &[u8], u: &[u8]) -> [u8; 32] {
    if r >= 6 {
        hash_r6(clave, sal, u)
    } else {
        let mut h = Sha256::new();
        h.update(clave);
        h.update(sal);
        h.update(u);
        h.finalize().into()
    }
}

fn metodo_de(encrypt: &Dicc, nombre: Option<&[u8]>, v: i64, resolver: &dyn Fn(&Obj) -> Obj) -> Resultado<Metodo> {
    if v < 4 {
        return Ok(Metodo::Rc4);
    }
    let nombre = nombre.unwrap_or(b"Identity");
    if nombre == b"Identity" {
        return Ok(Metodo::Ninguno);
    }
    let cf = encrypt.get(b"CF").map(resolver);
    let filtro = cf.as_ref().and_then(|c| c.como_dicc()).and_then(|c| c.get(nombre)).map(resolver);
    let cfm = filtro.as_ref().and_then(|f| f.como_dicc()).and_then(|f| f.nombre(b"CFM").map(|x| x.to_vec()));
    match cfm.as_deref() {
        Some(b"V2") => Ok(Metodo::Rc4),
        Some(b"AESV2") => Ok(Metodo::Aes128),
        Some(b"AESV3") => Ok(Metodo::Aes256),
        Some(b"None") => Ok(Metodo::Ninguno),
        None => Ok(if v >= 5 { Metodo::Aes256 } else { Metodo::Rc4 }),
        Some(otro) => Err(Error::CifradoNoSoportado(String::from_utf8_lossy(otro).into_owned())),
    }
}

impl Cifrador {
    /// Prepara el descifrado con `/Encrypt` (ya resuelto) y el primer `/ID`. Con `clave` None se prueba la vacía.
    pub fn nuevo(encrypt: &Dicc, id0: &[u8], clave: Option<&[u8]>, resolver: &dyn Fn(&Obj) -> Obj) -> Resultado<Cifrador> {
        let filtro = encrypt.nombre(b"Filter").unwrap_or(b"Standard");
        if filtro != b"Standard" {
            return Err(Error::CifradoNoSoportado(String::from_utf8_lossy(filtro).into_owned()));
        }
        let num = |k: &[u8]| encrypt.get(k).map(resolver).and_then(|o| o.como_entero());
        let cad = |k: &[u8]| encrypt.get(k).map(resolver).and_then(|o| o.como_cadena().map(|s| s.to_vec())).unwrap_or_default();
        let v = num(b"V").unwrap_or(0);
        let r = num(b"R").unwrap_or(2);
        let largo_bits = num(b"Length").unwrap_or(40);
        let largo = if v == 1 { 5 } else { (largo_bits / 8).clamp(5, 16) as usize };
        let p = num(b"P").unwrap_or(-1) as i32;
        let o = cad(b"O");
        let u = cad(b"U");
        let meta = encrypt.get(b"EncryptMetadata").map(resolver).and_then(|o| o.como_bool()).unwrap_or(true);
        if !(2..=6).contains(&r) {
            return Err(Error::CifradoNoSoportado(format!("revisión {r}")));
        }
        let stmf = encrypt.nombre(b"StmF").map(|x| x.to_vec());
        let strf = encrypt.nombre(b"StrF").map(|x| x.to_vec());
        let flujos = metodo_de(encrypt, stmf.as_deref(), v, resolver)?;
        let cadenas = metodo_de(encrypt, strf.as_deref(), v, resolver)?;
        let intentos: Vec<&[u8]> = match clave {
            Some(c) if !c.is_empty() => vec![c, b""],
            _ => vec![b""],
        };
        if r >= 5 {
            if o.len() < 48 || u.len() < 48 {
                return Err(Error::Formato("/O o /U cortos para AES-256".into()));
            }
            let oe = cad(b"OE");
            let ue = cad(b"UE");
            for c in intentos {
                let c = &c[..c.len().min(127)];
                // ¿Propietario?
                if hash_r56(r, c, &o[32..40], &u[..48]) == o[..32] {
                    let k = hash_r56(r, c, &o[40..48], &u[..48]);
                    let clave = aes_cbc_descifrar_sin_relleno(&k, &[0; 16], &oe[..oe.len().min(32)]);
                    if clave.len() == 32 {
                        return Ok(Cifrador { clave, revision: r, flujos, cadenas, metadatos_cifrados: meta, propietario: true, permisos: p });
                    }
                }
                if hash_r56(r, c, &u[32..40], &[]) == u[..32] {
                    let k = hash_r56(r, c, &u[40..48], &[]);
                    let clave = aes_cbc_descifrar_sin_relleno(&k, &[0; 16], &ue[..ue.len().min(32)]);
                    if clave.len() == 32 {
                        return Ok(Cifrador { clave, revision: r, flujos, cadenas, metadatos_cifrados: meta, propietario: false, permisos: p });
                    }
                }
            }
            return Err(Error::Clave);
        }
        let comparar = |k: &[u8]| -> bool {
            let calc = valor_u_r4(k, id0, r);
            let n = if r == 2 { 32 } else { 16 };
            u.len() >= n && calc[..n] == u[..n]
        };
        for c in intentos {
            // Como usuario.
            let k = clave_r4(c, &o, p, id0, r, largo, meta);
            if comparar(&k) {
                return Ok(Cifrador { clave: k, revision: r, flujos, cadenas, metadatos_cifrados: meta, propietario: false, permisos: p });
            }
            // Como propietario (Algoritmo 7): de /O sale la contraseña de usuario.
            let ko = clave_o_r4(c, r, largo);
            let mut x = o[..o.len().min(32)].to_vec();
            if r == 2 {
                x = rc4(&ko, &x);
            } else {
                for i in (0..=19u8).rev() {
                    let kk: Vec<u8> = ko.iter().map(|b| b ^ i).collect();
                    x = rc4(&kk, &x);
                }
            }
            let k = clave_r4(&x, &o, p, id0, r, largo, meta);
            if comparar(&k) {
                return Ok(Cifrador { clave: k, revision: r, flujos, cadenas, metadatos_cifrados: meta, propietario: true, permisos: p });
            }
        }
        Err(Error::Clave)
    }

    /// La clave de un objeto (Algoritmo 1).
    fn clave_objeto(&self, r: Ref, metodo: Metodo) -> Vec<u8> {
        if metodo == Metodo::Aes256 {
            return self.clave.clone();
        }
        let mut h = Md5::new();
        h.update(&self.clave);
        h.update(&r.num.to_le_bytes()[..3]);
        h.update(r.gen.to_le_bytes());
        if metodo == Metodo::Aes128 {
            h.update(b"sAlT");
        }
        let k: [u8; 16] = h.finalize().into();
        k[..(self.clave.len() + 5).min(16)].to_vec()
    }

    fn descifrar(&self, r: Ref, metodo: Metodo, datos: &[u8]) -> Vec<u8> {
        match metodo {
            Metodo::Ninguno => datos.to_vec(),
            Metodo::Rc4 => rc4(&self.clave_objeto(r, metodo), datos),
            Metodo::Aes128 | Metodo::Aes256 => aes_descifrar(&self.clave_objeto(r, metodo), datos),
        }
    }

    pub fn flujo(&self, r: Ref, datos: &[u8]) -> Vec<u8> {
        self.descifrar(r, self.flujos, datos)
    }

    pub fn cadena(&self, r: Ref, datos: &[u8]) -> Vec<u8> {
        self.descifrar(r, self.cadenas, datos)
    }

    /// Descifra todas las cadenas de un objeto recién leído (las de dentro de listas y diccionarios también).
    pub fn cadenas_de(&self, r: Ref, o: &mut Obj) {
        if self.cadenas == Metodo::Ninguno {
            return;
        }
        match o {
            Obj::Cadena(s) => *s = self.cadena(r, s),
            Obj::Lista(l) => l.iter_mut().for_each(|x| self.cadenas_de(r, x)),
            Obj::Dicc(d) => d.0.iter_mut().for_each(|(_, x)| self.cadenas_de(r, x)),
            Obj::Flujo(f) => f.dicc.0.iter_mut().for_each(|(_, x)| self.cadenas_de(r, x)),
            _ => {}
        }
    }
}

/// Para el escritor de pruebas: los valores `/O`, `/U`, `/OE`, `/UE` de AES-256 (revisión 6) y la clave del archivo.
pub fn valores_r6(clave_usuario: &[u8], clave_propietario: &[u8], clave_archivo: &[u8; 32], sales: [[u8; 8]; 4]) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut u = hash_r6(clave_usuario, &sales[0], &[]).to_vec();
    u.extend_from_slice(&sales[0]);
    u.extend_from_slice(&sales[1]);
    let ku = hash_r6(clave_usuario, &sales[1], &[]);
    let ue = aes_cbc_cifrar_sin_relleno(&ku, &[0; 16], clave_archivo);
    let mut o = hash_r6(clave_propietario, &sales[2], &u).to_vec();
    o.extend_from_slice(&sales[2]);
    o.extend_from_slice(&sales[3]);
    let ko = hash_r6(clave_propietario, &sales[3], &u);
    let oe = aes_cbc_cifrar_sin_relleno(&ko, &[0; 16], clave_archivo);
    (o, u, oe, ue)
}

/// Para el escritor de pruebas: cifra con AES-CBC, el IV delante y relleno PKCS#5.
pub fn aes_cifrar(clave: &[u8], iv: [u8; 16], datos: &[u8]) -> Vec<u8> {
    let p = 16 - datos.len() % 16;
    let mut d = datos.to_vec();
    d.extend(std::iter::repeat_n(p as u8, p));
    let mut out = iv.to_vec();
    out.extend(aes_cbc_cifrar_sin_relleno(clave, &iv, &d));
    out
}

/// Para el escritor de pruebas: la clave de un objeto con el método dado.
pub fn clave_de_objeto(clave: &[u8], r: Ref, aes: bool) -> Vec<u8> {
    let c = Cifrador {
        clave: clave.to_vec(),
        revision: 4,
        flujos: Metodo::Rc4,
        cadenas: Metodo::Rc4,
        metadatos_cifrados: true,
        propietario: false,
        permisos: 0,
    };
    c.clave_objeto(r, if aes { Metodo::Aes128 } else { Metodo::Rc4 })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rc4_vector_conocido() {
        // Vector clásico: clave "Key", texto "Plaintext".
        assert_eq!(rc4(b"Key", b"Plaintext"), vec![0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]);
    }

    #[test]
    fn aes_ida_y_vuelta() {
        let k = [7u8; 16];
        let c = aes_cifrar(&k, [3; 16], b"hola mundo");
        assert_eq!(aes_descifrar(&k, &c), b"hola mundo");
    }
}
