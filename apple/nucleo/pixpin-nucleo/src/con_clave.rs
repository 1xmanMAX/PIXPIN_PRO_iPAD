//! **Los archivos con contrasena** (Windows a852a63d, Android 0.210): un PDF,
//! Word, PowerPoint o Excel cifrado se descifra con `pindesk-conclave` a una
//! copia en claro en `<datos>/con-clave`, que lee el visor; lo anotado va al
//! original (`anotado::suplir`), que sigue cifrado en su sitio y es el que
//! viaja. Las copias se borran al cerrar el visor y, por si acaso, al
//! arrancar. La contrasena no se guarda, ni va a un registro ni al asistente.

use std::path::{Path, PathBuf};

use pindesk_conclave::archivos::{self, Examen, Resultado};

use crate::Nucleo;

/// Que hacer con un archivo antes de abrirlo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ExamenDeClave {
    /// Sin contrasena: se abre como siempre.
    Plano,
    /// Cifrado pero se abre sin preguntar (solo permisos, `VelvetSweatshop`):
    /// llamar a [`Nucleo::abrir_con_clave`] con la clave vacia.
    AbreSolo,
    /// Hay que pedir la contrasena.
    PideClave,
    /// No se puede abrir: la clave del texto que lo dice.
    NoSePuede { texto: String },
}

/// Lo que paso al probar una contrasena.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum AperturaConClave {
    /// La ruta de la copia en claro para el visor.
    Abierto { copia: String },
    ClaveMala,
    NoSePuede { texto: String },
}

fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("con-clave")
}

/// **Si `ruta` tiene contrasena** (lee el archivo entero solo si parece
/// cifrado). Trabajo de disco.
#[uniffi::export]
pub fn examinar_clave(ruta: String) -> ExamenDeClave {
    match archivos::examinar(Path::new(&ruta)) {
        Examen::Plano => ExamenDeClave::Plano,
        Examen::AbreSolo => ExamenDeClave::AbreSolo,
        Examen::PideClave => ExamenDeClave::PideClave,
        Examen::NoSePuede(p) => ExamenDeClave::NoSePuede {
            texto: p.clave_de_texto().into(),
        },
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Descifra `ruta` con `clave`** a una copia en claro (con una mala no
    /// queda nada). Lo anotado sobre la copia va al original.
    pub fn abrir_con_clave(&self, ruta: String, clave: String) -> AperturaConClave {
        let original = PathBuf::from(&ruta);
        match archivos::abrir(&original, &clave, &carpeta(self.ruta())) {
            Resultado::Abierto => {
                let copia = archivos::legible(&original);
                pindesk_proyecto::anotado::suplir(&copia, &original);
                AperturaConClave::Abierto {
                    copia: copia.to_string_lossy().into_owned(),
                }
            }
            Resultado::ClaveMala => AperturaConClave::ClaveMala,
            Resultado::NoSePuede(p) => AperturaConClave::NoSePuede {
                texto: p.clave_de_texto().into(),
            },
        }
    }

    /// El visor de `ruta` (el original) se cierra: cuando ya no lo usa
    /// ninguno, su copia en claro se borra.
    pub fn cerrar_con_clave(&self, ruta: String) {
        archivos::cerrar(Path::new(&ruta));
    }

    /// Al arrancar: las copias que quedaron de un cierre a la fuerza.
    pub fn limpiar_con_clave(&self) {
        archivos::limpiar(&carpeta(self.ruta()));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_archivo_normal_es_plano() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-clave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("nota.pdf");
        std::fs::write(&f, b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n").unwrap();
        assert_eq!(examinar_clave(f.to_string_lossy().into()), ExamenDeClave::Plano);
        // Caso negativo: lo que no existe tambien es plano (el visor dira
        // que no esta).
        assert_eq!(examinar_clave(dir.join("no.pdf").to_string_lossy().into()), ExamenDeClave::Plano);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// **La huella del archivo** (SHA-256 de su contenido): por ella se recuerda
/// su contrasena en el Llavero, no por el nombre (el mismo archivo en otra
/// carpeta la encuentra; otro con el mismo nombre, no).
#[uniffi::export]
pub fn huella_de_archivo(ruta: String) -> Option<String> {
    archivos::huella(Path::new(&ruta))
}
