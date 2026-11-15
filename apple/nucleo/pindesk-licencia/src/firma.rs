//! **Lo que manda el servidor, comprobado** (7-nov-2026). Es lo mismo que
//! `Firmado.kt` de Android y `comprobar` de `servidor/pindesk/src/firma.mjs`:
//!
//! ```text
//! {"datos": "<JSON en base64url>", "firma": "<firma DER en base64url>", "clave": "<id>"}
//! ```
//!
//! - Se firman **los bytes del texto de `datos`** (el base64url tal cual, en
//!   ASCII), no el JSON de dentro: asi nadie depende de como se ordena un
//!   JSON.
//! - ECDSA P-256 con SHA-256; la firma en DER (lo que da `crypto.sign` de
//!   Node y lee `SHA256withECDSA` de Java).
//! - La clave publica va en la app como SPKI DER en base64 (lo que imprime
//!   `node src/claves.mjs`: la variable de compilacion `FIRMA_PUBLICA`).
//!
//! Si alguien cambia una coma por el camino o se inventa una licencia, la
//! firma no cuadra y el documento se descarta: es lo que impide «activar
//! todas las funciones» desde fuera.

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use p256::ecdsa::signature::Verifier as _;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

/// Una clave publica del servidor, ya leida.
#[derive(Clone, Debug)]
pub struct Publica(VerifyingKey);

impl Publica {
    /// De la SPKI DER en base64 (estandar, con o sin `=`, espacios y saltos
    /// de linea alrededor). `None` si no es una clave P-256.
    pub fn de_base64(b64: &str) -> Option<Publica> {
        // Como `base64("FIRMA_PUBLICA")` de Android: solo las letras del
        // base64 (y, si se pego con la cabecera PEM, sin sus lineas `-----`).
        let limpio: String = b64
            .lines()
            .filter(|l| !l.trim_start().starts_with("-----"))
            .flat_map(str::chars)
            .filter(|c| c.is_ascii_alphanumeric() || "+/=".contains(*c))
            .collect();
        if limpio.is_empty() {
            return None;
        }
        let der = STANDARD
            .decode(&limpio)
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(&limpio))
            .ok()?;
        VerifyingKey::from_public_key_der(&der).ok().map(Publica)
    }

    /// **El objeto de dentro** si la firma de `doc` es buena; si no, `None`.
    pub fn comprobar(&self, doc: &Value) -> Option<Value> {
        let datos = doc.get("datos")?.as_str()?;
        let firma = doc.get("firma")?.as_str()?;
        let der = deb64url(firma)?;
        let firma = Signature::from_der(&der).ok()?;
        self.0.verify(datos.as_bytes(), &firma).ok()?;
        let claro = deb64url(datos)?;
        let v: Value = serde_json::from_slice(&claro).ok()?;
        v.is_object().then_some(v)
    }

    /// Lo mismo, de un texto (lo guardado en disco).
    pub fn comprobar_texto(&self, texto: &str) -> Option<Value> {
        self.comprobar(&serde_json::from_str(texto).ok()?)
    }
}

/// El base64url del servidor (Node lo escribe sin `=`; se acepta con ellos).
fn deb64url(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s.trim().trim_end_matches('=')).ok()
}

/// **El id corto de una clave publica** (`idDeClave` del servidor: los 12
/// primeros caracteres hex del SHA-256 de la SPKI DER). Va en `"clave"` de
/// cada documento; aqui solo se ensena, para saber con cual se firmo.
pub fn id_de_clave(publica_b64: &str) -> Option<String> {
    let limpio: String = publica_b64.chars().filter(|c| !c.is_whitespace()).collect();
    let der = STANDARD.decode(limpio).ok()?;
    Some(hex(&Sha256::digest(der))[..12].to_string())
}

/// En hexadecimal, en minusculas.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// **La huella SHA-256** que se va calculando a trozos (la del ZIP de una
/// actualizacion mientras se baja).
#[derive(Default, Clone)]
pub struct Huella(Sha256);

impl Huella {
    pub fn nueva() -> Huella {
        Huella::default()
    }
    pub fn meter(&mut self, trozo: &[u8]) {
        self.0.update(trozo);
    }
    /// En hexadecimal, como la del servidor (`sha256`).
    pub fn hex(self) -> String {
        hex(&self.0.finalize())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_clave_que_no_es_p256_no_se_lee() {
        assert!(Publica::de_base64("").is_none());
        assert!(Publica::de_base64("no es base64 !!").is_none());
        assert!(Publica::de_base64("AAAA").is_none());
    }

    #[test]
    fn la_huella_es_el_sha256_de_siempre() {
        let mut h = Huella::nueva();
        h.meter(b"ab");
        h.meter(b"c");
        assert_eq!(
            h.hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sin_datos_o_sin_firma_no_vale() {
        // Una clave cualquiera, valida (la de las muestras del servidor).
        let m: Value = serde_json::from_str(include_str!("../pruebas/servidor.json")).unwrap();
        let k = Publica::de_base64(m["publica"].as_str().unwrap()).unwrap();
        assert!(k.comprobar(&serde_json::json!({})).is_none());
        assert!(k.comprobar(&serde_json::json!({"datos": "e30"})).is_none());
        assert!(
            k.comprobar(&serde_json::json!({"datos": "e30", "firma": "!!"}))
                .is_none()
        );
        assert!(k.comprobar_texto("basura").is_none());
    }

    #[test]
    fn la_clave_vale_tambien_pegada_como_pem_o_con_saltos() {
        let m: Value = serde_json::from_str(include_str!("../pruebas/servidor.json")).unwrap();
        let b64 = m["publica"].as_str().unwrap();
        let (a, b) = b64.split_at(b64.len() / 2);
        let pem = format!("-----BEGIN PUBLIC KEY-----\r\n{a}\n{b}\n-----END PUBLIC KEY-----\n");
        assert!(Publica::de_base64(&pem).is_some());
        assert!(Publica::de_base64(&format!(" {a} {b} ")).is_some());
    }
}
