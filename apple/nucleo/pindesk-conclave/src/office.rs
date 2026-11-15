//! **Un Word, Excel o PowerPoint con contrasena, abierto.** Puerto de
//! `conclave/OfficeConClave.kt` (Android 0.210). Escrito desde la
//! especificacion publica de Microsoft ([MS-OFFCRYPTO]).
//!
//! - **Office moderno** (`.docx`, `.xlsx`, `.pptx`…): con contrasena ya no es
//!   un ZIP, sino un archivo compuesto de OLE con dos flujos,
//!   `EncryptionInfo` y `EncryptedPackage` (el ZIP de siempre, cifrado). Se
//!   entienden los dos cifrados que usa Office:
//!   - **Agile** (Office 2010 en adelante): AES con SHA-1/256/384/512 y sus
//!     vueltas (`spinCount`);
//!   - **Standard** (Office 2007, y LibreOffice al guardar con contrasena):
//!     AES-128 con SHA-1.
//!
//!   El resultado es **el ZIP original**, que abre el lector de Office de
//!   siempre.
//! - **Excel antiguo** (`.xls`, BIFF8): el libro va cifrado registro a
//!   registro detras de un `FilePass`. Se entienden RC4 (el de Office
//!   97/2000) y RC4 CryptoAPI (Excel 2002 en adelante). El resultado es el
//!   mismo `.xls` con el flujo `Workbook` en claro y el `FilePass` cambiado
//!   por un registro que todos ignoran (mide lo mismo: no se mueve ninguna
//!   posicion). Un libro «cifrado» con la contrasena de fabrica de Excel
//!   (`VelvetSweatshop`: solo protegido contra escritura) abre sin preguntar.
//!
//! Los `.doc` y `.ppt` antiguos no se descifran, como en Android: la
//! aplicacion no los ensena por dentro ni sin contrasena (van a su programa).

use base64::Engine;

use crate::cripto::{
    Hash, aes_cbc_descifrar, aes_ecb_descifrar, copia, le16, le32, le64, md5, rc4, sha1, utf16le,
};
use crate::ole::{self, CompuestoOle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    Plano,
    AbreSolo,
    PideClave,
    NoSePuede,
}

/// Lo que no se entiende, con el porque (en espanol, para las pruebas).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoSePuede(pub String);

impl NoSePuede {
    fn danado() -> NoSePuede {
        NoSePuede("El archivo está dañado".into())
    }

    pub fn porque(&self) -> crate::Porque {
        if self.0.contains("certificado") {
            crate::Porque::Certificado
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

/// La contrasena que Excel pone cuando el usuario no pone ninguna
/// (proteccion contra escritura).
const DE_FABRICA_EXCEL: &str = "VelvetSweatshop";

/// Si `bytes` es un Office cifrado y si hara falta preguntar.
pub fn examinar(bytes: &[u8]) -> Estado {
    if !ole::es(bytes) {
        return Estado::Plano;
    }
    let Some(c) = CompuestoOle::leer(bytes) else {
        return Estado::Plano;
    };
    if c.entrada("EncryptedPackage").is_some() && c.entrada("EncryptionInfo").is_some() {
        return if esquema_ooxml(&c).is_ok() {
            Estado::PideClave
        } else {
            Estado::NoSePuede
        };
    }
    if c.entrada("Workbook").is_some() {
        let Some(libro) = c.flujo("Workbook") else {
            return Estado::Plano;
        };
        let Some((_, pase)) = file_pass(&libro) else {
            return Estado::Plano;
        };
        return match esquema_xls(&pase) {
            Ok(e) if e.clave(DE_FABRICA_EXCEL).is_some() => Estado::AbreSolo,
            Ok(_) => Estado::PideClave,
            Err(_) => Estado::NoSePuede,
        };
    }
    Estado::Plano
}

/// El archivo descifrado (el ZIP de un Office moderno, o el `.xls` en
/// claro), `Ok(None)` si `clave` no es la buena. Con [`Estado::AbreSolo`],
/// `clave` se ignora.
pub fn descifrar(bytes: &[u8], clave: &str) -> Result<Option<Vec<u8>>, NoSePuede> {
    let c = CompuestoOle::leer(bytes).ok_or_else(NoSePuede::danado)?;
    if c.entrada("EncryptedPackage").is_some() {
        let esquema = esquema_ooxml(&c)?;
        let paquete = c.flujo("EncryptedPackage").ok_or_else(NoSePuede::danado)?;
        let Some(llave) = esquema.clave(clave) else {
            return Ok(None);
        };
        return esquema.paquete(&llave, &paquete).map(Some);
    }
    let sin_cifrar = || NoSePuede("El archivo no está cifrado".into());
    let libro = c.flujo("Workbook").ok_or_else(sin_cifrar)?;
    let (sitio, datos) = file_pass(&libro).ok_or_else(sin_cifrar)?;
    let esquema = esquema_xls(&datos)?;
    let Some(llave) = esquema
        .clave(DE_FABRICA_EXCEL)
        .or_else(|| esquema.clave(clave))
    else {
        return Ok(None);
    };
    let mut claro = descifrar_libro(&libro, &esquema, &llave);
    // El FilePass pasa a ser un InterfaceEnd (0x00E2), del mismo tamano:
    // nadie lo lee.
    claro[sitio] = 0xE2;
    claro[sitio + 1] = 0;
    c.con_flujo("Workbook", &claro)
        .map(Some)
        .ok_or_else(NoSePuede::danado)
}

// ---------------------------------------------------------------- Office moderno

enum EsquemaOoxml {
    Standard(CabeceraCryptoApi),
    Agile(Box<Agile>),
}

impl EsquemaOoxml {
    fn clave(&self, clave: &str) -> Option<Vec<u8>> {
        match self {
            EsquemaOoxml::Standard(c) => standard_clave(c, clave),
            EsquemaOoxml::Agile(a) => a.clave(clave),
        }
    }

    fn paquete(&self, llave: &[u8], cifrado: &[u8]) -> Result<Vec<u8>, NoSePuede> {
        match self {
            EsquemaOoxml::Standard(_) => standard_paquete(llave, cifrado),
            EsquemaOoxml::Agile(a) => a.paquete(llave, cifrado),
        }
    }
}

fn esquema_ooxml(c: &CompuestoOle) -> Result<EsquemaOoxml, NoSePuede> {
    let info = c.flujo("EncryptionInfo").ok_or_else(NoSePuede::danado)?;
    if info.len() < 8 {
        return Err(NoSePuede::danado());
    }
    let mayor = le16(&info, 0);
    let menor = le16(&info, 2);
    match (mayor, menor) {
        (4, 4) => Ok(EsquemaOoxml::Agile(Box::new(Agile::de(
            &String::from_utf8_lossy(&info[8..]),
        )?))),
        (2..=4, 2) => {
            let c = CabeceraCryptoApi::de(&info, 4)?;
            if !c.es_aes() {
                return Err(NoSePuede("Cifrado de Office no admitido".into()));
            }
            Ok(EsquemaOoxml::Standard(c))
        }
        (4, 3) => Err(NoSePuede(
            "Cifrado de Office no admitido (extensible)".into(),
        )),
        _ => Err(NoSePuede(format!(
            "Cifrado de Office no admitido ({mayor}.{menor})"
        ))),
    }
}

/// La cabecera y el verificador de CryptoAPI ([MS-OFFCRYPTO] 2.3.2 y 2.3.3),
/// de Standard y del RC4 de Excel.
struct CabeceraCryptoApi {
    algoritmo: u32,
    bits_de_clave: u32,
    sal: Vec<u8>,
    verificador: Vec<u8>,
    hash_cifrado: Vec<u8>,
}

impl CabeceraCryptoApi {
    fn es_aes(&self) -> bool {
        (0x660E..=0x6610).contains(&self.algoritmo)
    }

    /// `p0` apunta a los `Flags` que van tras la version.
    fn de(b: &[u8], p0: usize) -> Result<CabeceraCryptoApi, NoSePuede> {
        let mut p = p0 + 4;
        let largo_cabecera = le32(b, p) as usize;
        p += 4;
        if largo_cabecera < 32 || p + largo_cabecera > b.len() {
            return Err(NoSePuede::danado());
        }
        let algoritmo = le32(b, p + 8);
        let bits = match le32(b, p + 16) {
            0 if (0x660E..=0x6610).contains(&algoritmo) => 128,
            0 => 40,
            n => n,
        };
        p += largo_cabecera;
        let tamano_sal = le32(b, p);
        p += 4;
        if tamano_sal != 16 || p + 36 > b.len() {
            return Err(NoSePuede::danado());
        }
        let sal = b[p..p + 16].to_vec();
        p += 16;
        let verificador = b[p..p + 16].to_vec();
        p += 16;
        let _tamano_hash = le32(b, p);
        p += 4;
        let hash_cifrado = b[p..b.len().min(p + 32)].to_vec();
        Ok(CabeceraCryptoApi {
            algoritmo,
            bits_de_clave: bits,
            sal,
            verificador,
            hash_cifrado,
        })
    }
}

/// Standard: AES-ECB con la clave de SHA-1 y 50 000 vueltas ([MS-OFFCRYPTO]
/// 2.3.4.7).
fn standard_clave(c: &CabeceraCryptoApi, clave: &str) -> Option<Vec<u8>> {
    let mut h = sha1(&[&c.sal, &utf16le(clave)]);
    for i in 0..50_000u32 {
        h = sha1(&[&i.to_le_bytes(), &h]);
    }
    h = sha1(&[&h, &0u32.to_le_bytes()]);
    let rellena = |x: u8| -> Vec<u8> {
        (0..64)
            .map(|i| x ^ h.get(i).copied().unwrap_or(0))
            .collect()
    };
    let x1 = sha1(&[&rellena(0x36)]);
    let x2 = sha1(&[&rellena(0x5C)]);
    let llave = copia(&[x1, x2].concat(), (c.bits_de_clave / 8) as usize);
    let v = aes_ecb_descifrar(&llave, &c.verificador)?;
    let hv = aes_ecb_descifrar(&llave, &copia(&c.hash_cifrado, 32))?;
    (sha1(&[&v]) == hv[..20]).then_some(llave)
}

fn standard_paquete(llave: &[u8], cifrado: &[u8]) -> Result<Vec<u8>, NoSePuede> {
    if cifrado.len() < 8 {
        return Err(NoSePuede::danado());
    }
    let tam = le64(cifrado, 0);
    let mut claro = aes_ecb_descifrar(llave, &cifrado[8..]).ok_or_else(NoSePuede::danado)?;
    if tam > claro.len() as u64 {
        return Err(NoSePuede::danado());
    }
    claro.truncate(tam as usize);
    Ok(claro)
}

/// Los parametros de un `keyData` o `encryptedKey` de Agile.
struct Param {
    sal: Vec<u8>,
    bloque: usize,
    bits_de_clave: usize,
    hash: Hash,
    tamano_hash: usize,
}

/// Agile ([MS-OFFCRYPTO] 2.3.4.10 a 2.3.4.15): el XML de `EncryptionInfo`
/// dice como.
struct Agile {
    datos: Param,
    clave: Param,
    vueltas: u32,
    entrada_cifrada: Vec<u8>,
    valor_cifrado: Vec<u8>,
    clave_cifrada: Vec<u8>,
}

const BLOQUE_ENTRADA: [u8; 8] = [0xfe, 0xa7, 0xd2, 0x76, 0x3b, 0x4b, 0x9e, 0x79];
const BLOQUE_VALOR: [u8; 8] = [0xd7, 0xaa, 0x0f, 0x6d, 0x30, 0x61, 0x34, 0x4e];
const BLOQUE_CLAVE: [u8; 8] = [0x14, 0x6e, 0x0b, 0xe7, 0xab, 0xac, 0xd0, 0xd6];

/// Los atributos de la primera etiqueta `etiqueta` (con o sin prefijo de
/// espacio de nombres) que cumpla `condicion`.
fn atributos(
    xml: &str,
    etiqueta: &str,
    condicion: impl Fn(&[(String, String)]) -> bool,
) -> Option<Vec<(String, String)>> {
    let mut i = 0;
    while let Some(j) = xml[i..].find('<') {
        let inicio = i + j + 1;
        let fin = xml[inicio..].find('>').map(|f| inicio + f)?;
        i = fin;
        let dentro = &xml[inicio..fin];
        let nombre_largo = dentro
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
            .map_or(dentro, |k| &dentro[..k]);
        let nombre = nombre_largo.rsplit(':').next().unwrap_or("");
        // `\b` del Kotlin: tras el nombre, lo que no sea letra.
        if nombre != etiqueta || nombre_largo.matches(':').count() > 1 {
            continue;
        }
        let resto = &dentro[nombre_largo.len()..];
        let mut lista = Vec::new();
        let mut k = 0;
        let r = resto.as_bytes();
        while k < r.len() {
            // `(\w+)="([^"]*)"`
            let ini = k;
            while k < r.len() && (r[k].is_ascii_alphanumeric() || r[k] == b'_') {
                k += 1;
            }
            if k > ini && r.get(k) == Some(&b'=') && r.get(k + 1) == Some(&b'"') {
                let clave = resto[ini..k].to_string();
                let desde = k + 2;
                let Some(hasta) = resto[desde..].find('"').map(|h| desde + h) else {
                    break;
                };
                lista.push((clave, resto[desde..hasta].to_string()));
                k = hasta + 1;
            } else {
                k = k.max(ini + 1);
            }
        }
        if condicion(&lista) {
            return Some(lista);
        }
    }
    None
}

fn atributo<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> {
    a.iter().find(|(c, _)| c == k).map(|(_, v)| v.as_str())
}

impl Agile {
    fn de(xml: &str) -> Result<Agile, NoSePuede> {
        let kd = atributos(xml, "keyData", |_| true).ok_or_else(NoSePuede::danado)?;
        let ek = atributos(xml, "encryptedKey", |a| atributo(a, "spinCount").is_some())
            .ok_or_else(|| {
                NoSePuede(
                    "Este archivo está protegido con un certificado, no con una contraseña".into(),
                )
            })?;
        fn b64(s: Option<&str>) -> Result<Vec<u8>, NoSePuede> {
            base64::engine::general_purpose::STANDARD
                .decode(s.ok_or_else(NoSePuede::danado)?.trim())
                .map_err(|_| NoSePuede::danado())
        }
        let param = |a: &[(String, String)]| -> Result<Param, NoSePuede> {
            let cifrado = atributo(a, "cipherAlgorithm");
            if cifrado != Some("AES") {
                return Err(NoSePuede(format!(
                    "Cifrado de Office no admitido ({})",
                    cifrado.unwrap_or("null")
                )));
            }
            let cadena = atributo(a, "cipherChaining");
            if cadena != Some("ChainingModeCBC") {
                return Err(NoSePuede(format!(
                    "Cifrado de Office no admitido ({})",
                    cadena.unwrap_or("null")
                )));
            }
            let hash = match atributo(a, "hashAlgorithm") {
                Some("SHA1") => Hash::Sha1,
                Some("SHA256") => Hash::Sha256,
                Some("SHA384") => Hash::Sha384,
                Some("SHA512") => Hash::Sha512,
                Some("MD5") => Hash::Md5,
                otro => {
                    return Err(NoSePuede(format!(
                        "Cifrado de Office no admitido ({})",
                        otro.unwrap_or("null")
                    )));
                }
            };
            let numero = |k: &str, defecto: usize| {
                atributo(a, k)
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(defecto)
            };
            Ok(Param {
                sal: b64(atributo(a, "saltValue"))?,
                bloque: numero("blockSize", 16),
                bits_de_clave: numero("keyBits", 128),
                hash,
                tamano_hash: numero("hashSize", hash.largo()),
            })
        };
        let vueltas = atributo(&ek, "spinCount")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v <= 10_000_000)
            .ok_or_else(NoSePuede::danado)?;
        Ok(Agile {
            datos: param(&kd)?,
            clave: param(&ek)?,
            vueltas,
            entrada_cifrada: b64(atributo(&ek, "encryptedVerifierHashInput"))?,
            valor_cifrado: b64(atributo(&ek, "encryptedVerifierHashValue"))?,
            clave_cifrada: b64(atributo(&ek, "encryptedKeyValue"))?,
        })
    }

    fn clave(&self, clave: &str) -> Option<Vec<u8>> {
        let p = &self.clave;
        let mut h = Hash::de(&[&p.sal, &utf16le(clave)], p.hash);
        for i in 0..self.vueltas {
            h = Hash::de(&[&i.to_le_bytes(), &h], p.hash);
        }
        let derivada =
            |bloque: &[u8]| ajustar(&Hash::de(&[&h, bloque], p.hash), p.bits_de_clave / 8);
        let iv = ajustar(&p.sal, p.bloque);
        let entrada = copia(
            &aes_cbc_descifrar(&derivada(&BLOQUE_ENTRADA), &iv, &self.entrada_cifrada)?,
            p.sal.len(),
        );
        let valor = copia(
            &aes_cbc_descifrar(&derivada(&BLOQUE_VALOR), &iv, &self.valor_cifrado)?,
            p.tamano_hash,
        );
        if copia(&Hash::de(&[&entrada], p.hash), p.tamano_hash) != valor {
            return None;
        }
        Some(copia(
            &aes_cbc_descifrar(&derivada(&BLOQUE_CLAVE), &iv, &self.clave_cifrada)?,
            self.datos.bits_de_clave / 8,
        ))
    }

    fn paquete(&self, llave: &[u8], cifrado: &[u8]) -> Result<Vec<u8>, NoSePuede> {
        if cifrado.len() < 8 {
            return Err(NoSePuede::danado());
        }
        let tam = le64(cifrado, 0);
        if tam > cifrado.len() as u64 {
            return Err(NoSePuede::danado());
        }
        let tam = tam as usize;
        let d = &self.datos;
        let mut out = Vec::with_capacity(cifrado.len());
        let mut p = 8;
        let mut segmento = 0u32;
        while p < cifrado.len() && out.len() < tam {
            let n = (cifrado.len() - p).min(4096) / 16 * 16;
            if n == 0 {
                break;
            }
            let iv = ajustar(
                &Hash::de(&[&d.sal, &segmento.to_le_bytes()], d.hash),
                d.bloque,
            );
            out.extend(
                aes_cbc_descifrar(llave, &iv, &cifrado[p..p + n]).ok_or_else(NoSePuede::danado)?,
            );
            p += 4096;
            segmento += 1;
        }
        if out.len() < tam {
            return Err(NoSePuede::danado());
        }
        out.truncate(tam);
        Ok(out)
    }
}

/// Cortado, o alargado con 0x36, hasta `n` bytes.
fn ajustar(b: &[u8], n: usize) -> Vec<u8> {
    let mut v = b[..b.len().min(n)].to_vec();
    v.resize(n, 0x36);
    v
}

// ---------------------------------------------------------------- Excel antiguo (BIFF8)

/// El sitio del registro `FilePass` y sus datos, si el libro lo lleva (solo
/// puede ir en los globales).
fn file_pass(libro: &[u8]) -> Option<(usize, Vec<u8>)> {
    let mut p = 0;
    while p + 4 <= libro.len() {
        let id = le16(libro, p);
        let largo = le16(libro, p + 2) as usize;
        if p + 4 + largo > libro.len() {
            return None;
        }
        if id == 0x002F {
            return Some((p, libro[p + 4..p + 4 + largo].to_vec()));
        }
        if id == 0x000A {
            return None; // EOF de los globales
        }
        p += 4 + largo;
    }
    None
}

enum EsquemaXls {
    /// RC4 de Office 97/2000 ([MS-OFFCRYPTO] 2.3.6): MD5 de la contrasena y
    /// la sal.
    Basico { sal: Vec<u8>, verificador: Vec<u8> },
    /// RC4 CryptoAPI ([MS-OFFCRYPTO] 2.3.5.2): SHA-1 de la sal y la contrasena.
    CryptoApi(CabeceraCryptoApi),
}

impl EsquemaXls {
    fn base(&self, clave: &str) -> Vec<u8> {
        match self {
            EsquemaXls::Basico { sal, .. } => {
                let quince: String = {
                    // Los 15 primeros caracteres en UTF-16, como `take(15)`.
                    let u: Vec<u16> = clave.encode_utf16().take(15).collect();
                    String::from_utf16_lossy(&u)
                };
                let h0 = copia(&md5(&[&utf16le(&quince)]), 5);
                let mut intermedio = Vec::with_capacity(336);
                for _ in 0..16 {
                    intermedio.extend_from_slice(&h0);
                    intermedio.extend_from_slice(sal);
                }
                copia(&md5(&[&intermedio]), 5)
            }
            EsquemaXls::CryptoApi(c) => sha1(&[&c.sal, &utf16le(clave)]),
        }
    }

    /// La clave de RC4 del bloque `bloque`.
    fn de_bloque(&self, base: &[u8], bloque: u32) -> Vec<u8> {
        match self {
            EsquemaXls::Basico { .. } => md5(&[base, &bloque.to_le_bytes()]),
            EsquemaXls::CryptoApi(c) => {
                let h = sha1(&[base, &bloque.to_le_bytes()]);
                // Una clave de 40 bits se completa con ceros hasta 128.
                if c.bits_de_clave == 40 {
                    copia(&h[..5], 16)
                } else {
                    copia(&h, (c.bits_de_clave / 8) as usize)
                }
            }
        }
    }

    fn verificador_y_hash(&self) -> Vec<u8> {
        match self {
            EsquemaXls::Basico { verificador, .. } => verificador.clone(),
            EsquemaXls::CryptoApi(c) => {
                [c.verificador.clone(), copia(&c.hash_cifrado, 20)].concat()
            }
        }
    }

    fn comprobar(&self, claro: &[u8]) -> bool {
        match self {
            EsquemaXls::Basico { .. } => md5(&[&claro[..16]]) == claro[16..32],
            EsquemaXls::CryptoApi(_) => sha1(&[&claro[..16]]) == claro[16..36],
        }
    }

    fn clave(&self, clave: &str) -> Option<Vec<u8>> {
        let b = self.base(clave);
        self.comprobar(&rc4(&self.de_bloque(&b, 0), &self.verificador_y_hash()))
            .then_some(b)
    }
}

fn esquema_xls(pase: &[u8]) -> Result<EsquemaXls, NoSePuede> {
    if pase.len() < 6 || le16(pase, 0) != 1 {
        return Err(NoSePuede("Cifrado de Excel no admitido (XOR)".into()));
    }
    let mayor = le16(pase, 2);
    let menor = le16(pase, 4);
    match (mayor, menor) {
        (1, 1) => {
            if pase.len() < 6 + 48 {
                return Err(NoSePuede::danado());
            }
            Ok(EsquemaXls::Basico {
                sal: pase[6..22].to_vec(),
                verificador: pase[22..54].to_vec(),
            })
        }
        (2..=4, 2) => {
            let c = CabeceraCryptoApi::de(pase, 6)?;
            if c.algoritmo != 0x6801 {
                return Err(NoSePuede("Cifrado de Excel no admitido".into()));
            }
            Ok(EsquemaXls::CryptoApi(c))
        }
        _ => Err(NoSePuede(format!(
            "Cifrado de Excel no admitido ({mayor}.{menor})"
        ))),
    }
}

/// Registros que no van cifrados ([MS-XLS] 2.2.10).
pub(crate) const EXENTOS: [u32; 7] = [0x0809, 0x002F, 0x0194, 0x0195, 0x00E1, 0x0196, 0x0138];

/// El flujo del libro en claro ([MS-XLS] 2.2.10): cada byte se cifra con el
/// RC4 del bloque de 1024 bytes en el que cae, contando desde el principio
/// del flujo. Las cabeceras de los registros no van cifradas (pero cuentan);
/// tampoco unos pocos registros enteros, ni la posicion de cada hoja del
/// `BoundSheet8`.
fn descifrar_libro(libro: &[u8], esquema: &EsquemaXls, base: &[u8]) -> Vec<u8> {
    let mut out = libro.to_vec();
    let mut bloque: Option<usize> = None;
    let mut flujo = vec![0u8; 1024];
    let mut p = 0;
    while p + 4 <= libro.len() {
        let id = le16(libro, p);
        let largo = le16(libro, p + 2) as usize;
        let desde = p + 4;
        let hasta = libro.len().min(desde + largo);
        if !EXENTOS.contains(&id) {
            let primero = if id == 0x0085 { desde + 4 } else { desde };
            for q in primero..hasta {
                let b = q / 1024;
                if bloque != Some(b) {
                    bloque = Some(b);
                    flujo = rc4(&esquema.de_bloque(base, b as u32), &[0u8; 1024]);
                }
                out[q] = libro[q] ^ flujo[q % 1024];
            }
        }
        p = desde + largo;
    }
    out
}

#[cfg(test)]
mod pruebas;
