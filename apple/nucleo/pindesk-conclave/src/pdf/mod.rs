//! **Un PDF con contrasena, abierto.** Puerto de `conclave/PdfConClave.kt`
//! (Android 0.210: `396fa3a3`, `fea776b0` y `a84b2898`).
//!
//! Se descifra entero —escrito desde la especificacion publica del formato,
//! PDF 1.7 / ISO 32000-2, §7.6 «Standard security handler»— y se escribe
//! otra vez **sin cifrar**, que es lo que ya saben abrir todos los lectores
//! de la aplicacion (`Windows.Data.Pdf`, el texto, las miniaturas, el
//! asistente).
//!
//! Lo que entiende:
//! - **RC4** de 40 a 128 bits (V1/V2, revisiones 2 y 3);
//! - **AES-128** (V4, revision 4, filtros `/AESV2`, tambien con `/V2` = RC4 o
//!   `/Identity`);
//! - **AES-256** (V5: la revision 5 de Acrobat 9 y la 6 de PDF 2.0, con su
//!   hash de SHA-256/384/512);
//! - la contrasena de **usuario** o la de **propietario**: con cualquiera de
//!   las dos se abre;
//! - un PDF que **solo tiene contrasena de propietario** (permisos: no
//!   imprimir, no copiar…) abre con la de usuario vacia: [`examinar`] lo dice
//!   ([`Estado::AbreSolo`]) y no se pregunta nada;
//! - los **remendados** (algo delante del `%PDF-`, un `startxref` que no
//!   apunta a nada): se rehace el indice recorriendo el archivo.
//!
//! Lo que no: el manejador de clave publica (certificados), que no lleva
//! contrasena.

pub mod sintaxis;

use std::collections::{BTreeMap, HashMap};

use sintaxis::{
    Archivo, Dicc, Lector, Paquete, Sitio, Valor, abrir_paquete, buscar, en, entero, es_blanco,
    es_delimitador, nombre, numero_de, objeto_en, serializar,
};
use unicode_normalization::UnicodeNormalization;

use crate::cripto::{aes_cbc_cifrar, aes_cbc_descifrar, copia, md5, rc4, sha256};

/// Si un PDF esta cifrado y si hara falta preguntar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    /// No esta cifrado.
    Plano,
    /// Cifrado, pero abre sin preguntar (solo contrasena de propietario).
    AbreSolo,
    /// Hace falta la contrasena.
    PideClave,
    /// Cifrado de un modo que no se entiende (certificados, un algoritmo raro) o roto.
    NoSePuede,
}

/// Lo que no se entiende, con el porque (en espanol, para el registro y las
/// pruebas; la aplicacion dice el suyo traducido por [`NoSePuede::porque`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoSePuede(pub String);

impl NoSePuede {
    fn danado() -> NoSePuede {
        NoSePuede("El PDF está dañado".into())
    }

    /// Por que, para el usuario.
    pub fn porque(&self) -> crate::Porque {
        if self.0.contains("certificado") {
            crate::Porque::Certificado
        } else if self.0.contains("dañado") {
            crate::Porque::Danado
        } else {
            crate::Porque::NoSePuede
        }
    }
}

impl std::fmt::Display for NoSePuede {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Si `cabeza` (los primeros bytes del archivo; con 1024 basta) es de un
/// PDF. Como los visores, el `%PDF-` vale en cualquier sitio del primer
/// kilobyte: hay correos y descargas que dejan algo delante.
pub fn es_pdf(cabeza: &[u8]) -> bool {
    inicio_del_pdf(cabeza).is_some()
}

/// Donde empieza el `%PDF-` en el primer kilobyte.
pub fn inicio_del_pdf(bytes: &[u8]) -> Option<usize> {
    buscar(&bytes[..bytes.len().min(1024)], 0, b"%PDF-")
}

/// Si `bytes` es un PDF cifrado y si hara falta preguntar.
pub fn examinar(bytes: &[u8]) -> Estado {
    let Some(archivo) = leer(bytes) else {
        return if tiene_encrypt(bytes) {
            Estado::NoSePuede
        } else {
            Estado::Plano
        };
    };
    if !archivo.cifrado() {
        return Estado::Plano;
    }
    let Ok(m) = Manejador::de(&archivo) else {
        return Estado::NoSePuede;
    };
    if m.clave_del_archivo("").is_some() {
        Estado::AbreSolo
    } else {
        Estado::PideClave
    }
}

/// **El esquema, para el registro de depuracion** (nunca la contrasena ni
/// nada del contenido): «Standard V5 R6 AESV3/AESV3 256 bits, metadatos
/// cifrados», «sin cifrar» o por que no se entiende.
pub fn describir(bytes: &[u8]) -> String {
    let Some(archivo) = leer(bytes) else {
        return if tiene_encrypt(bytes) {
            "cifrado, pero el índice no se lee".into()
        } else {
            "no se lee".into()
        };
    };
    if !archivo.cifrado() {
        return "sin cifrar".into();
    }
    let Some(e) = archivo.dicc_de(en(&archivo.trailer, "Encrypt")) else {
        return "cifrado, sin diccionario /Encrypt legible".into();
    };
    let mut s = String::from_utf8_lossy(nombre(en(&e, "Filter")).unwrap_or(b"?")).into_owned();
    s.push_str(&format!(
        " V{} R{}",
        entero(en(&e, "V")).unwrap_or(0),
        entero(en(&e, "R")).map_or("?".to_string(), |r| r.to_string())
    ));
    match Manejador::de(&archivo) {
        Ok(m) => s.push_str(&format!(
            " {:?}/{:?} {} bits, {}",
            m.de_flujos,
            m.de_cadenas,
            m.largo * 8,
            if m.cifra_metadatos {
                "metadatos cifrados"
            } else {
                "metadatos en claro"
            }
        )),
        Err(e) => s.push_str(&format!(" ({e})")),
    }
    s
}

/// Por que no se abre un PDF cifrado que no se entiende: con contrasena pero
/// danado, protegido con un certificado, o de un modo que no se sabe.
pub fn porque(bytes: &[u8]) -> crate::Porque {
    let d = describir(bytes);
    if d.contains("certificado") {
        crate::Porque::Certificado
    } else if d.starts_with("cifrado,") || d.contains("dañado") {
        crate::Porque::Danado
    } else {
        crate::Porque::NoSePuede
    }
}

/// **Si el PDF lleva `/Encrypt`**, sin entenderlo entero: en la cola del
/// archivo (el trailer o el diccionario de su indice comprimido) o, si esta
/// linealizado, en la primera revision del principio.
pub fn tiene_encrypt(bytes: &[u8]) -> bool {
    const TROZO: usize = 256 * 1024;
    buscar(&bytes[..bytes.len().min(TROZO)], 0, b"/Encrypt").is_some()
        || (bytes.len() > TROZO && buscar(&bytes[bytes.len() - TROZO..], 0, b"/Encrypt").is_some())
}

/// El PDF descifrado, `Ok(None)` si `clave` no es la buena, o por que no se
/// puede.
pub fn descifrar(bytes: &[u8], clave: &str) -> Result<Option<Vec<u8>>, NoSePuede> {
    let archivo = leer(bytes).ok_or_else(NoSePuede::danado)?;
    if !archivo.cifrado() {
        return Err(NoSePuede("El PDF no está cifrado".into()));
    }
    let m = Manejador::de(&archivo)?;
    let Some(llave) = m.clave_del_archivo(clave) else {
        return Ok(None);
    };
    Ok(Some(
        Reescritura::nueva(&archivo, &m, &llave).escribir(bytes.len() + 1024),
    ))
}

// ---------------------------------------------------------------- Leerlo aunque este remendado

/// **El PDF, aunque su indice mienta.** El lector estricto da `None` con el
/// `startxref` o los desplazamientos movidos (algo delante del `%PDF-`, un
/// programa que calcula mal, un correo que cambio los saltos de linea). Si
/// no lo lee o no ve el `/Encrypt` que el archivo si lleva, se rehace el
/// indice recorriendo el archivo: cada `N G obj`, el ultimo que aparece, y
/// la cola de todos los `trailer` (y de los indices comprimidos) juntos, la
/// ultima mandando.
pub fn leer(bytes: &[u8]) -> Option<Archivo<'_>> {
    let normal = Archivo::leer(bytes);
    if let Some(a) = &normal {
        // Cifrado y con su `/Encrypt` donde dice el indice: bien.
        if a.cifrado() && a.dicc_de(en(&a.trailer, "Encrypt")).is_some() {
            return normal;
        }
        if !a.cifrado() && !tiene_encrypt(bytes) {
            return normal;
        }
    } else if !tiene_encrypt(bytes) {
        return None;
    }
    match reconstruir(bytes) {
        Some(r) if r.cifrado() => Some(r),
        _ => normal,
    }
}

const COLA: [&str; 4] = ["Root", "Info", "ID", "Encrypt"];

fn reconstruir(bytes: &[u8]) -> Option<Archivo<'_>> {
    let mut indice = BTreeMap::new();
    let mut i = buscar(bytes, 0, b"obj");
    while let Some(j) = i {
        if let Some((n, desde)) = objeto_en_marca(bytes, j) {
            indice.insert(n, Sitio::Suelto(desde));
        }
        i = buscar(bytes, j + 3, b"obj");
    }
    if indice.is_empty() {
        return None;
    }
    let mut cola: Vec<(Vec<u8>, Valor)> = Vec::new();
    let mut poner = |d: &Dicc| {
        for (k, v) in d {
            if COLA.iter().any(|c| c.as_bytes() == k.as_slice()) {
                cola.retain(|(k2, _)| k2 != k);
                cola.push((k.clone(), v.clone()));
            }
        }
    };
    // Los indices comprimidos (en orden de aparicion, como las revisiones).
    let mut por_sitio: Vec<(usize, u32)> = indice
        .iter()
        .filter_map(|(n, s)| match s {
            Sitio::Suelto(o) => Some((*o, *n)),
            _ => None,
        })
        .collect();
    por_sitio.sort();
    for (o, _) in &por_sitio {
        if let Some((_, _, Valor::Flujo(d, _))) = objeto_en(bytes, *o, None)
            && nombre(en(&d, "Type")) == Some(b"XRef")
        {
            poner(&d);
        }
    }
    let mut j = buscar(bytes, 0, b"trailer");
    while let Some(t) = j {
        if let Some(Valor::Dicc(d)) = Lector::new(bytes, t + 7).valor(None, 0) {
            poner(&d);
        }
        j = buscar(bytes, t + 7, b"trailer");
    }
    en(&cola, "Encrypt")?;
    Some(Archivo::con(bytes, indice, cola))
}

/// Si en `i` acaba un `N G obj` de verdad (con blancos delante), su numero
/// y donde empieza.
fn objeto_en_marca(b: &[u8], i: usize) -> Option<(u32, usize)> {
    if let Some(&c) = b.get(i + 3)
        && !es_blanco(c)
        && !es_delimitador(c)
    {
        return None;
    }
    let mut k = i as isize - 1;
    let blancos = |k: &mut isize| {
        let a = *k;
        while *k >= 0 && es_blanco(b[*k as usize]) {
            *k -= 1;
        }
        *k < a
    };
    let digitos = |k: &mut isize| {
        let a = *k;
        while *k >= 0 && b[*k as usize].is_ascii_digit() {
            *k -= 1;
        }
        *k < a && a - *k <= 10
    };
    if !blancos(&mut k) || !digitos(&mut k) || !blancos(&mut k) {
        return None;
    }
    let fin_numero = k;
    if !digitos(&mut k) {
        return None;
    }
    if k >= 0 {
        let c = b[k as usize];
        if !es_blanco(c) && !es_delimitador(c) {
            return None;
        }
    }
    let desde = (k + 1) as usize;
    let n: u32 = std::str::from_utf8(&b[desde..=fin_numero as usize])
        .ok()?
        .parse()
        .ok()?;
    (n > 0).then_some((n, desde))
}

// ---------------------------------------------------------------- El manejador estandar

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Metodo {
    Ninguno,
    Rc4,
    Aesv2,
    Aesv3,
}

struct Manejador {
    r: i64,
    /// Bytes de la clave del archivo.
    largo: usize,
    o: Vec<u8>,
    u: Vec<u8>,
    oe: Option<Vec<u8>>,
    ue: Option<Vec<u8>>,
    p: i32,
    id0: Vec<u8>,
    cifra_metadatos: bool,
    de_flujos: Metodo,
    de_cadenas: Metodo,
    /// El objeto del diccionario `/Encrypt`, que no se descifra ni se copia.
    numero_del_cifrado: Option<u32>,
}

/// El relleno de las contrasenas de las revisiones 2 a 4 (algoritmo 2).
const RELLENO: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

impl Manejador {
    fn de(a: &Archivo) -> Result<Manejador, NoSePuede> {
        let referencia = en(&a.trailer, "Encrypt");
        let e = a.dicc_de(referencia).ok_or_else(NoSePuede::danado)?;
        if nombre(en(&e, "Filter")) != Some(b"Standard") {
            return Err(NoSePuede(
                "Este PDF está protegido con un certificado, no con una contraseña".into(),
            ));
        }
        let v = entero(en(&e, "V")).unwrap_or(0);
        let r = entero(en(&e, "R")).ok_or_else(NoSePuede::danado)?;
        let cadena = |k: &str| match a.resolver(en(&e, k)) {
            Some(Valor::Cadena(b)) => Some(b),
            _ => None,
        };
        let o = cadena("O").ok_or_else(NoSePuede::danado)?;
        let u = cadena("U").ok_or_else(NoSePuede::danado)?;
        let p = numero_de(a.resolver(en(&e, "P")).as_ref()).map_or(0, |n| n as i64 as i32);
        let id0 = match a.resolver(en(&a.trailer, "ID")) {
            Some(Valor::Lista(l)) => match a.resolver(l.first()) {
                Some(Valor::Cadena(b)) => b,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let metadatos = !matches!(en(&e, "EncryptMetadata"), Some(Valor::Booleano(false)));
        let largo_dicho = |defecto: f64| {
            numero_de(a.resolver(en(&e, "Length")).as_ref()).unwrap_or(defecto) as i64 / 8
        };
        let mut largo: i64 = match v {
            1 => 5,
            2 | 3 => largo_dicho(40.0),
            4 => largo_dicho(128.0),
            5 => 32,
            _ => return Err(NoSePuede(format!("Cifrado de PDF no admitido (V{v})"))),
        };
        if r == 2 {
            largo = 5;
        }
        let mut largo = largo.clamp(5, 32) as usize;
        let mut flujos = if v >= 5 { Metodo::Aesv3 } else { Metodo::Rc4 };
        let mut cadenas = flujos;
        if v >= 4 {
            let filtros = a.dicc_de(en(&e, "CF"));
            let metodo = |n: Option<&[u8]>| -> Result<Metodo, NoSePuede> {
                let Some(n) = n.filter(|n| *n != b"Identity") else {
                    return Ok(Metodo::Ninguno);
                };
                let cf = filtros
                    .as_ref()
                    .and_then(|f| a.dicc_de(f.iter().rev().find(|(k, _)| k == n).map(|(_, v)| v)))
                    .ok_or_else(NoSePuede::danado)?;
                match nombre(en(&cf, "CFM")) {
                    Some(b"V2") => Ok(Metodo::Rc4),
                    Some(b"AESV2") => Ok(Metodo::Aesv2),
                    Some(b"AESV3") => Ok(Metodo::Aesv3),
                    None | Some(b"None") => Ok(Metodo::Ninguno),
                    Some(otro) => Err(NoSePuede(format!(
                        "Cifrado de PDF no admitido ({})",
                        String::from_utf8_lossy(otro)
                    ))),
                }
            };
            flujos = metodo(nombre(en(&e, "StmF")))?;
            cadenas = metodo(nombre(en(&e, "StrF")))?;
            if v == 4 && (flujos == Metodo::Aesv2 || cadenas == Metodo::Aesv2) {
                largo = 16;
            }
        }
        if !(2..=6).contains(&r) {
            return Err(NoSePuede(format!("Cifrado de PDF no admitido (R{r})")));
        }
        Ok(Manejador {
            r,
            largo,
            o,
            u,
            oe: cadena("OE"),
            ue: cadena("UE"),
            p,
            id0,
            cifra_metadatos: metadatos,
            de_flujos: flujos,
            de_cadenas: cadenas,
            numero_del_cifrado: match referencia {
                Some(Valor::Ref(n, _)) => Some(*n),
                _ => None,
            },
        })
    }

    /// La clave del archivo si `clave` es la de usuario o la de propietario.
    fn clave_del_archivo(&self, clave: &str) -> Option<Vec<u8>> {
        if self.r >= 5 {
            self.clave_aes256(clave)
        } else {
            self.clave_rc4(clave)
        }
    }

    // ---- Revisiones 2 a 4 (algoritmos 2, 6 y 7 de la especificacion) ----

    fn clave_rc4(&self, clave: &str) -> Option<Vec<u8>> {
        for pw in candidatas(clave) {
            let relleno = rellenar(&pw);
            if let Some(k) = self.clave_por_usuario(&relleno) {
                return Some(k);
            }
            // Como propietario: su clave descifra /O y da la de usuario
            // (rellena ya). Las 50 vueltas de MD5 son sobre los 16 bytes,
            // como dice la norma; PDFBox las hace sobre los de la clave, que
            // con menos de 128 bits (un RC4 de 40 en revision 3) es otra: se
            // prueban las dos.
            let formas: &[bool] = if self.r >= 3 && self.largo < 16 {
                &[false, true]
            } else {
                &[false]
            };
            for &corta in formas {
                let mut k = md5(&[&relleno]);
                if self.r >= 3 {
                    for _ in 0..50 {
                        k = md5(&[if corta { &k[..self.largo] } else { &k }]);
                    }
                }
                k.truncate(if self.r == 2 { 5 } else { self.largo });
                let mut x = copia(&self.o, 32);
                if self.r == 2 {
                    x = rc4(&k, &x);
                } else {
                    for i in (0..=19u8).rev() {
                        x = rc4(&xor(&k, i), &x);
                    }
                }
                if let Some(k) = self.clave_por_usuario(&x) {
                    return Some(k);
                }
            }
        }
        None
    }

    fn clave_por_usuario(&self, relleno: &[u8]) -> Option<Vec<u8>> {
        let o32 = copia(&self.o, 32);
        let p = self.p.to_le_bytes();
        let sin_metadatos: &[u8] = if self.r >= 4 && !self.cifra_metadatos {
            &[0xFF; 4]
        } else {
            &[]
        };
        let mut k = md5(&[relleno, &o32, &p, &self.id0, sin_metadatos]);
        if self.r >= 3 {
            for _ in 0..50 {
                k = md5(&[&k[..self.largo]]);
            }
        }
        k.truncate(self.largo);
        let bien = if self.r == 2 {
            rc4(&k, &RELLENO) == copia(&self.u, 32)
        } else {
            let mut x = rc4(&k, &md5(&[&RELLENO, &self.id0]));
            for i in 1..=19u8 {
                x = rc4(&xor(&k, i), &x);
            }
            x == copia(&self.u, 16)
        };
        bien.then_some(k)
    }

    // ---- Revisiones 5 y 6 (AES-256; algoritmos 2.A y 2.B) ----

    fn clave_aes256(&self, clave: &str) -> Option<Vec<u8>> {
        if self.u.len() < 48 || self.o.len() < 48 {
            return None;
        }
        // La norma pide SASLprep y UTF-8, como mucho 127 bytes. Acrobat lo
        // hace; qpdf y pypdf la mandan tal cual.
        let mut formas: Vec<Vec<u8>> = Vec::new();
        for f in [sasl_prep(clave), clave.nfkc().collect(), clave.to_string()] {
            let mut b = f.into_bytes();
            b.truncate(127);
            if !formas.contains(&b) {
                formas.push(b);
            }
        }
        let u48 = &self.u[..48];
        for pw in formas {
            if self.hash(&pw, &self.o[32..40], u48) == self.o[..32] {
                return aes256_sin_iv(&self.hash(&pw, &self.o[40..48], u48), self.oe.as_ref()?);
            }
            if self.hash(&pw, &self.u[32..40], &[]) == self.u[..32] {
                return aes256_sin_iv(&self.hash(&pw, &self.u[40..48], &[]), self.ue.as_ref()?);
            }
        }
        None
    }

    /// El hash de la revision 5 (SHA-256 a secas) o de la 6 (algoritmo 2.B).
    fn hash(&self, pw: &[u8], sal: &[u8], extra: &[u8]) -> Vec<u8> {
        let mut k = sha256(&[pw, sal, extra]);
        if self.r == 5 {
            return k;
        }
        let mut vuelta = 0u32;
        loop {
            let una: Vec<u8> = [pw, &k, extra].concat();
            let k1 = una.repeat(64);
            let Some(e) = aes_cbc_cifrar(&k[..16], &k[16..32], &k1) else {
                return k;
            };
            // Los 16 primeros bytes como un numero, modulo 3: como
            // 256 ≡ 1 (mod 3), es la suma de los bytes.
            let suma: u32 = e[..16].iter().map(|&b| b as u32).sum();
            let cual = match suma % 3 {
                0 => crate::cripto::Hash::Sha256,
                1 => crate::cripto::Hash::Sha384,
                _ => crate::cripto::Hash::Sha512,
            };
            k = crate::cripto::Hash::de(&[&e], cual);
            vuelta += 1;
            if vuelta >= 64 && (*e.last().unwrap_or(&0) as u32) <= vuelta - 32 {
                break;
            }
        }
        k.truncate(32);
        k
    }

    // ---- Descifrar un objeto ----

    fn cadena(&self, llave: &[u8], n: u32, g: u16, datos: &[u8]) -> Vec<u8> {
        self.descifrar(self.de_cadenas, llave, n, g, datos)
    }

    fn flujo(&self, llave: &[u8], n: u32, g: u16, datos: &[u8]) -> Vec<u8> {
        self.descifrar(self.de_flujos, llave, n, g, datos)
    }

    fn descifrar(&self, metodo: Metodo, llave: &[u8], n: u32, g: u16, datos: &[u8]) -> Vec<u8> {
        match metodo {
            Metodo::Ninguno => datos.to_vec(),
            Metodo::Rc4 => rc4(&clave_del_objeto(llave, n, g, false), datos),
            Metodo::Aesv2 => aes_cbc(&clave_del_objeto(llave, n, g, true), datos),
            Metodo::Aesv3 => aes_cbc(llave, datos),
        }
    }
}

/// Algoritmo 1: la clave del archivo con el numero y la generacion del objeto.
fn clave_del_objeto(llave: &[u8], n: u32, g: u16, aes: bool) -> Vec<u8> {
    let ng = [
        n as u8,
        (n >> 8) as u8,
        (n >> 16) as u8,
        g as u8,
        (g >> 8) as u8,
    ];
    let sal: &[u8] = if aes { b"sAlT" } else { &[] };
    let mut k = md5(&[llave, &ng, sal]);
    k.truncate((llave.len() + 5).min(16));
    k
}

fn aes256_sin_iv(k: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    if datos.len() < 32 {
        return None;
    }
    aes_cbc_descifrar(k, &[0; 16], &datos[..32])
}

/// AES-CBC con el vector delante (16 bytes) y relleno PKCS#5; un relleno
/// malo se deja, no se rompe.
fn aes_cbc(clave: &[u8], datos: &[u8]) -> Vec<u8> {
    if datos.len() < 32 {
        return Vec::new();
    }
    let largo = (datos.len() - 16) / 16 * 16;
    let Some(mut claro) = aes_cbc_descifrar(clave, &datos[..16], &datos[16..16 + largo]) else {
        return Vec::new();
    };
    let relleno = *claro.last().unwrap_or(&0) as usize;
    let bueno = (1..=16).contains(&relleno)
        && relleno <= claro.len()
        && claro[claro.len() - relleno..]
            .iter()
            .all(|&b| b as usize == relleno);
    if bueno {
        claro.truncate(claro.len() - relleno);
    }
    claro
}

fn xor(k: &[u8], i: u8) -> Vec<u8> {
    k.iter().map(|b| b ^ i).collect()
}

fn rellenar(pw: &[u8]) -> Vec<u8> {
    let mut v = pw[..pw.len().min(32)].to_vec();
    v.extend_from_slice(&RELLENO);
    v.truncate(32);
    v
}

/// Las formas de pasar a bytes la contrasena. La norma dice
/// PDFDocEncoding, pero cada herramienta hace lo suyo: qpdf y Acrobat,
/// PDFDocEncoding (el € es 0xA0); LibreOffice, Windows-1252 (el € es 0x80);
/// otras, Latin-1 o UTF-8. Se prueban todas: son una docena de MD5.
fn candidatas(clave: &str) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for f in [
        pdf_doc(clave),
        cp1252(clave),
        latin1(clave),
        Some(clave.as_bytes().to_vec()),
    ]
    .into_iter()
    .flatten()
    {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// Lo de 0x18-0x1F y 0x80-0xA0 en PDFDocEncoding (0x9F no tiene).
const PDFDOC: [char; 41] = [
    '\u{02D8}', '\u{02C7}', '\u{02C6}', '\u{02D9}', '\u{02DD}', '\u{02DB}', '\u{02DA}', '\u{02DC}',
    '\u{2022}', '\u{2020}', '\u{2021}', '\u{2026}', '\u{2014}', '\u{2013}', '\u{0192}', '\u{2044}',
    '\u{2039}', '\u{203A}', '\u{2212}', '\u{2030}', '\u{201E}', '\u{201C}', '\u{201D}', '\u{2018}',
    '\u{2019}', '\u{201A}', '\u{2122}', '\u{FB01}', '\u{FB02}', '\u{0141}', '\u{0152}', '\u{0160}',
    '\u{0178}', '\u{017D}', '\u{0131}', '\u{0142}', '\u{0153}', '\u{0161}', '\u{017E}', '\u{FFFF}',
    '\u{20AC}',
];

/// PDFDocEncoding: Latin-1 salvo 0x18-0x1F y 0x80-0xA0. `None` si algun
/// caracter no cabe.
fn pdf_doc(clave: &str) -> Option<Vec<u8>> {
    clave
        .chars()
        .map(|ch| {
            let k = ch as u32;
            if let Some(propio) = PDFDOC.iter().position(|&c| c == ch) {
                Some(if propio < 8 {
                    0x18 + propio as u8
                } else {
                    0x80 + (propio - 8) as u8
                })
            } else if k < 0x18 || (0x20..=0x7E).contains(&k) || (0xA1..=0xFF).contains(&k) {
                Some(k as u8)
            } else {
                None
            }
        })
        .collect()
}

/// Windows-1252: Latin-1 salvo 0x80-0x9F.
fn cp1252(clave: &str) -> Option<Vec<u8>> {
    const ALTOS: [Option<char>; 32] = [
        Some('€'),
        None,
        Some('‚'),
        Some('ƒ'),
        Some('„'),
        Some('…'),
        Some('†'),
        Some('‡'),
        Some('ˆ'),
        Some('‰'),
        Some('Š'),
        Some('‹'),
        Some('Œ'),
        None,
        Some('Ž'),
        None,
        None,
        Some('‘'),
        Some('’'),
        Some('“'),
        Some('”'),
        Some('•'),
        Some('–'),
        Some('—'),
        Some('˜'),
        Some('™'),
        Some('š'),
        Some('›'),
        Some('œ'),
        None,
        Some('ž'),
        Some('Ÿ'),
    ];
    clave
        .chars()
        .map(|ch| {
            if let Some(i) = ALTOS.iter().position(|&c| c == Some(ch)) {
                Some(0x80 + i as u8)
            } else {
                let k = ch as u32;
                (k < 0x80 || (0xA0..=0xFF).contains(&k)).then_some(k as u8)
            }
        })
        .collect()
}

fn latin1(clave: &str) -> Option<Vec<u8>> {
    clave.chars().map(|c| u8::try_from(c as u32).ok()).collect()
}

/// SASLprep (RFC 4013) en lo que cambia la contrasena: los espacios raros
/// pasan a espacio, lo que «no se ve» (guion blando, selectores de variante,
/// espacios de ancho cero) desaparece, y NFKC. Lo prohibido no se rechaza:
/// si no cuadra, se probara la contrasena tal cual.
pub fn sasl_prep(clave: &str) -> String {
    let mut b = String::with_capacity(clave.len());
    for ch in clave.chars() {
        let k = ch as u32;
        if k == 0x00AD
            || k == 0x034F
            || k == 0x1806
            || (0x180B..=0x180D).contains(&k)
            || (0x200B..=0x200D).contains(&k)
            || k == 0x2060
            || (0xFE00..=0xFE0F).contains(&k)
            || k == 0xFEFF
        {
            continue;
        }
        if k == 0x00A0
            || k == 0x1680
            || (0x2000..=0x200A).contains(&k)
            || k == 0x202F
            || k == 0x205F
            || k == 0x3000
        {
            b.push(' ');
        } else {
            b.push(ch);
        }
    }
    b.nfkc().collect()
}

// ---------------------------------------------------------------- Reescribir sin cifrar

/// Se copian todos los objetos vivos, descifrados, a un PDF nuevo con indice
/// clasico. Los empaquetados (`/ObjStm`) se desempaquetan —su paquete era lo
/// cifrado— y los indices comprimidos (`/XRef`) y el `/Encrypt` se quedan
/// fuera: el indice se escribe nuevo.
struct Reescritura<'a, 'b> {
    a: &'a Archivo<'b>,
    m: &'a Manejador,
    llave: &'a [u8],
    paquetes: HashMap<u32, Option<std::rc::Rc<Paquete>>>,
}

impl<'a, 'b> Reescritura<'a, 'b> {
    fn nueva(a: &'a Archivo<'b>, m: &'a Manejador, llave: &'a [u8]) -> Self {
        Reescritura {
            a,
            m,
            llave,
            paquetes: HashMap::new(),
        }
    }

    fn escribir(mut self, capacidad: usize) -> Vec<u8> {
        let mut s: Vec<u8> = Vec::with_capacity(capacidad);
        let cabeza = &self.a.bytes[..self.a.bytes.len().min(16)];
        let version = if cabeza.starts_with(b"%PDF-")
            && cabeza.len() >= 8
            && cabeza[5].is_ascii_digit()
            && cabeza[6] == b'.'
            && cabeza[7].is_ascii_digit()
        {
            String::from_utf8_lossy(&cabeza[5..8]).into_owned()
        } else {
            "1.7".into()
        };
        s.extend_from_slice(format!("%PDF-{version}\n").as_bytes());
        s.extend_from_slice(&[b'%', 0xE2, 0xE3, 0xCF, 0xD3, b'\n']);
        let mut sitios: BTreeMap<u32, (usize, u16)> = BTreeMap::new();
        // Lo que hay en un paquete y el indice no dice (un indice rehecho,
        // o uno que se olvido alguno).
        let mut de_mas: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        let numeros: Vec<u32> = self.a.indice.keys().copied().collect();
        for n in numeros {
            if n == 0 || Some(n) == self.m.numero_del_cifrado {
                continue;
            }
            let Some((g, valor)) = self.objeto(n) else {
                continue;
            };
            if let Valor::Flujo(d, _) = &valor {
                let tipo = nombre(en(d, "Type"));
                if tipo == Some(b"ObjStm") {
                    if let Some(p) = self.paquete(n) {
                        for (i, (dentro, _)) in p.objetos.iter().enumerate() {
                            if *dentro > 0
                                && !self.a.indice.contains_key(dentro)
                                && Some(*dentro) != self.m.numero_del_cifrado
                            {
                                de_mas.entry(*dentro).or_insert((n, i as u32));
                            }
                        }
                    }
                }
                if tipo == Some(b"XRef") || tipo == Some(b"ObjStm") {
                    continue;
                }
            }
            // El diccionario de linealizado habla de desplazamientos que ya
            // no son: fuera (nadie lo referencia).
            if let Valor::Dicc(d) = &valor
                && en(d, "Linearized").is_some()
            {
                continue;
            }
            sitios.insert(n, (s.len(), g));
            escribir_objeto(&mut s, n, g, &valor);
        }
        for (n, (paquete, i)) in de_mas {
            let Some(valor) = self.empaquetado(paquete, i) else {
                continue;
            };
            sitios.insert(n, (s.len(), 0));
            escribir_objeto(&mut s, n, 0, &valor);
        }
        let tamano = sitios.keys().max().map_or(0, |m| m + 1).max(1);
        let indice = s.len();
        s.extend_from_slice(format!("xref\n0 {tamano}\n0000000000 65535 f \n").as_bytes());
        for n in 1..tamano {
            match sitios.get(&n) {
                Some((o, g)) => s.extend_from_slice(format!("{o:010} {g:05} n \n").as_bytes()),
                None => s.extend_from_slice(b"0000000000 00000 f \n"),
            }
        }
        const FUERA: [&str; 11] = [
            "Encrypt",
            "Prev",
            "XRefStm",
            "Type",
            "W",
            "Index",
            "Filter",
            "DecodeParms",
            "Length",
            "Size",
            "DL",
        ];
        let mut cola: Dicc = vec![(
            b"Size".to_vec(),
            Valor::Numero(tamano.to_string().into_bytes()),
        )];
        for (k, v) in &self.a.trailer {
            if !FUERA.iter().any(|f| f.as_bytes() == k.as_slice()) {
                cola.retain(|(k2, _)| k2 != k);
                cola.push((k.clone(), v.clone()));
            }
        }
        s.extend_from_slice(b"trailer\n");
        serializar(&Valor::Dicc(cola), &mut s);
        s.extend_from_slice(format!("\nstartxref\n{indice}\n%%EOF\n").as_bytes());
        s
    }

    /// El objeto `n` descifrado, con su generacion.
    fn objeto(&mut self, n: u32) -> Option<(u16, Valor)> {
        match *self.a.indice.get(&n)? {
            Sitio::Suelto(off) => self.suelto(n, off),
            Sitio::Empaquetado { paquete, indice } => {
                self.empaquetado(paquete, indice).map(|v| (0, v))
            }
        }
    }

    fn suelto(&self, n: u32, desde: usize) -> Option<(u16, Valor)> {
        let (m, g, valor) = objeto_en(self.a.bytes, desde, Some(self.a))?;
        if m != n {
            return None;
        }
        Some((g, self.descifrar_valor(valor, n, g)))
    }

    fn descifrar_valor(&self, v: Valor, n: u32, g: u16) -> Valor {
        match v {
            Valor::Cadena(b) => Valor::Cadena(self.m.cadena(self.llave, n, g, &b)),
            Valor::Lista(l) => Valor::Lista(
                l.into_iter()
                    .map(|x| self.descifrar_valor(x, n, g))
                    .collect(),
            ),
            Valor::Dicc(d) => Valor::Dicc(self.descifrar_dicc(d, n, g)),
            Valor::Flujo(d, datos) => {
                let tipo = nombre(en(&d, "Type")).map(|t| t.to_vec());
                let en_claro = tipo.as_deref() == Some(b"XRef")
                    || (tipo.as_deref() == Some(b"Metadata") && !self.m.cifra_metadatos)
                    || tiene_filtro_crypt(&d);
                let datos = if en_claro {
                    datos
                } else {
                    self.m.flujo(self.llave, n, g, &datos)
                };
                Valor::Flujo(self.descifrar_dicc(d, n, g), datos)
            }
            otro => otro,
        }
    }

    fn descifrar_dicc(&self, d: Dicc, n: u32, g: u16) -> Dicc {
        d.into_iter()
            .map(|(k, v)| (k, self.descifrar_valor(v, n, g)))
            .collect()
    }

    fn empaquetado(&mut self, paquete: u32, i: u32) -> Option<Valor> {
        let p = self.paquete(paquete)?;
        let (_, inicio) = *p.objetos.get(i as usize)?;
        if inicio >= p.datos.len() {
            return None;
        }
        // Lo de dentro de un paquete no lleva cifrado propio: ya lo llevaba
        // el paquete.
        Lector::new(&p.datos, inicio).valor(None, 0)
    }

    fn paquete(&mut self, numero: u32) -> Option<std::rc::Rc<Paquete>> {
        if let Some(p) = self.paquetes.get(&numero) {
            return p.clone();
        }
        let p = match self.a.indice.get(&numero) {
            Some(Sitio::Suelto(off)) => match self.suelto(numero, *off) {
                Some((_, Valor::Flujo(d, datos))) => {
                    abrir_paquete(&d, &datos).map(std::rc::Rc::new)
                }
                _ => None,
            },
            _ => None,
        };
        self.paquetes.insert(numero, p.clone());
        p
    }
}

fn escribir_objeto(s: &mut Vec<u8>, n: u32, g: u16, v: &Valor) {
    s.extend_from_slice(format!("{n} {g} obj\n").as_bytes());
    serializar(v, s);
    s.extend_from_slice(b"\nendobj\n");
}

/// Un flujo con su propio filtro `/Crypt` (casi siempre `/Identity`): se
/// deja como viene.
fn tiene_filtro_crypt(d: &Dicc) -> bool {
    match en(d, "Filter") {
        Some(Valor::Nombre(f)) => f == b"Crypt",
        Some(Valor::Lista(l)) => l
            .iter()
            .any(|v| matches!(v, Valor::Nombre(f) if f == b"Crypt")),
        _ => false,
    }
}

#[cfg(test)]
mod pruebas;
