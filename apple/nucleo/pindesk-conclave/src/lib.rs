//! pindesk-conclave — **abrir un PDF, Word, Excel o PowerPoint con
//! contrasena.**
//!
//! Puerto de `conclave/` de Android 0.210 (`396fa3a3`, `f41a2255`,
//! `fea776b0`, `8cd06373`, `a84b2898` y `0025e6a7`), escrito alli —y aqui— desde
//! las especificaciones publicas, sin copiar codigo de nadie:
//!
//! - [`pdf`]: el «Standard security handler» del PDF (ISO 32000-2 §7.6): RC4
//!   de 40 a 128 bits, AES-128 y AES-256 (revisiones 2 a 6), con la
//!   contrasena de usuario o la de propietario; un PDF remendado tambien.
//! - [`office`]: [MS-OFFCRYPTO] Agile y Standard (`.docx`, `.xlsx`, `.pptx`…)
//!   y el RC4 y RC4 CryptoAPI del Excel antiguo (`.xls`), con
//!   `VelvetSweatshop`.
//! - [`ole`]: el archivo compuesto de OLE ([MS-CFB]) que los envuelve.
//! - [`candado`]: la miniatura de un PDF con contrasena que no esta abierto.
//! - [`archivos`]: la puerta de los visores y **la vida de la copia en
//!   claro** (se escribe en la carpeta privada que diga la aplicacion, se lee
//!   por [`archivos::legible`] y se borra al cerrar).
//!
//! Crate puro: no sabe de Windows, sin `unsafe`. El dialogo de la contrasena
//! (`apps/pindesk/src/pedir_clave.rs`) y recordarla cifrada con DPAPI viven en la
//! aplicacion.
#![forbid(unsafe_code)]

pub mod archivos;
pub mod candado;
pub mod cripto;
pub mod office;
pub mod ole;
pub mod pdf;

/// **Por que no se abre**, para decirselo al usuario en su idioma. Los
/// descifradores dicen el suyo en espanol (para las pruebas y el registro);
/// la aplicacion traduce este.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Porque {
    /// Protegido con un certificado, no con una contrasena.
    Certificado,
    /// Tiene contrasena, pero esta danado y no se puede abrir.
    Danado,
    /// Cifrado de un modo que PinDesk no sabe abrir.
    NoSePuede,
    /// Demasiado grande para abrirlo con contrasena en este equipo.
    MuyGrande,
}

impl Porque {
    /// La clave del texto en el catalogo de la aplicacion
    /// (`crates/pindesk-store/i18n/*/main.ftl`).
    pub fn clave_de_texto(self) -> &'static str {
        match self {
            Porque::Certificado => "clave-certificado",
            Porque::Danado => "clave-danado",
            Porque::NoSePuede => "clave-no-se-puede",
            Porque::MuyGrande => "clave-muy-grande",
        }
    }
}
