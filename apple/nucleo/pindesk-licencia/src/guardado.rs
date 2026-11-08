//! **Lo que se guarda de la cuenta en este aparato**, cifrado.
//!
//! La sesion del servidor abre la cuenta (y gasta su cupo del asistente),
//! asi que se trata como una clave: va cifrada con la [`Boveda`] del sistema
//! (DPAPI en Windows, el llavero en Apple) en un fichero propio de la carpeta
//! LOCAL (nunca la que se sincroniza), y su `Debug` no la ensena. El catalogo
//! y la licencia se guardan en su forma FIRMADA: al leerlos se vuelven a
//! comprobar (como `Disponible.cargar` de Android), asi que tocar el fichero
//! no da Pro.
//!
//! Escribir es atomico (a un `.parte` y despues se cambia el nombre): un
//! corte a medias no deja la cuenta rota.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::documentos::{Cuenta, Cupo};

/// **Cifrar y descifrar** con lo que de el sistema.
pub trait Boveda {
    fn cifrar(&self, claro: &[u8]) -> Result<Vec<u8>, String>;
    fn descifrar(&self, cifrado: &[u8]) -> Result<Vec<u8>, String>;
}

/// Sin cifrar: para las pruebas y para un sistema sin nada mejor.
pub struct SinCifrar;

impl Boveda for SinCifrar {
    fn cifrar(&self, claro: &[u8]) -> Result<Vec<u8>, String> {
        Ok(claro.to_vec())
    }
    fn descifrar(&self, cifrado: &[u8]) -> Result<Vec<u8>, String> {
        Ok(cifrado.to_vec())
    }
}

/// **Todo lo de la cuenta.** Las fechas, en milisegundos.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Guardado {
    /// La sesion del servidor (`Authorization: Bearer`). `None`: sin entrar.
    #[serde(default)]
    pub sesion: Option<String>,
    #[serde(default)]
    pub cuenta: Option<Cuenta>,
    /// El ultimo catalogo firmado bueno (`{"datos","firma","clave"}`).
    #[serde(default)]
    pub catalogo: Option<Value>,
    /// La ultima licencia firmada buena.
    #[serde(default)]
    pub licencia: Option<Value>,
    /// El cupo del asistente la ultima vez que se miro.
    #[serde(default)]
    pub cupo: Option<Cupo>,
    /// La ultima vez que el servidor contesto.
    #[serde(default)]
    pub comprobado: i64,
}

impl std::fmt::Debug for Guardado {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guardado")
            .field("sesion", &self.sesion.as_ref().map(|_| "•••"))
            .field("cuenta", &self.cuenta)
            .field("catalogo", &self.catalogo.is_some())
            .field("licencia", &self.licencia.is_some())
            .field("cupo", &self.cupo)
            .field("comprobado", &self.comprobado)
            .finish()
    }
}

impl Guardado {
    /// Si se entro con la cuenta (hay sesion).
    pub fn con_cuenta(&self) -> bool {
        self.sesion.as_deref().is_some_and(|s| !s.is_empty())
    }

    /// **Salir**: fuera la sesion, la cuenta, la licencia y el cupo. El
    /// catalogo se queda (es el mismo para todos).
    pub fn sin_cuenta(&self) -> Guardado {
        Guardado {
            catalogo: self.catalogo.clone(),
            comprobado: self.comprobado,
            ..Default::default()
        }
    }
}

/// El fichero de la cuenta dentro de la carpeta local.
pub fn fichero(carpeta: &Path) -> PathBuf {
    carpeta.join("cuenta.cifrado")
}

/// **Lee** lo guardado. Sin fichero, o si no se descifra (otro usuario de
/// Windows, fichero danado, el de las licencias de antes): vacio, como sin
/// entrar.
pub fn leer(carpeta: &Path, boveda: &dyn Boveda) -> Guardado {
    let Ok(cifrado) = std::fs::read(fichero(carpeta)) else {
        return Guardado::default();
    };
    boveda
        .descifrar(&cifrado)
        .ok()
        .and_then(|claro| serde_json::from_slice(&claro).ok())
        .unwrap_or_default()
}

/// **Guarda**, cifrado y de una vez.
pub fn guardar(carpeta: &Path, g: &Guardado, boveda: &dyn Boveda) -> Result<(), String> {
    let claro = serde_json::to_vec(g).map_err(|e| e.to_string())?;
    let cifrado = boveda.cifrar(&claro)?;
    std::fs::create_dir_all(carpeta).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
    let ruta = fichero(carpeta);
    let parte = ruta.with_extension("cifrado.parte");
    std::fs::write(&parte, cifrado).map_err(|e| format!("no se pudo guardar la cuenta: {e}"))?;
    std::fs::rename(&parte, &ruta).map_err(|e| {
        let _ = std::fs::remove_file(&parte);
        format!("no se pudo guardar la cuenta: {e}")
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let c =
            std::env::temp_dir().join(format!("pindesk-licencia-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        c
    }

    /// Una boveda de mentira que si cambia los bytes (un XOR), para ver que
    /// lo escrito no es el JSON en claro.
    struct Xor;
    impl Boveda for Xor {
        fn cifrar(&self, claro: &[u8]) -> Result<Vec<u8>, String> {
            Ok(claro.iter().map(|b| b ^ 0x5a).collect())
        }
        fn descifrar(&self, c: &[u8]) -> Result<Vec<u8>, String> {
            Ok(c.iter().map(|b| b ^ 0x5a).collect())
        }
    }

    struct Rota;
    impl Boveda for Rota {
        fn cifrar(&self, _: &[u8]) -> Result<Vec<u8>, String> {
            Err("sin boveda".into())
        }
        fn descifrar(&self, _: &[u8]) -> Result<Vec<u8>, String> {
            Err("sin boveda".into())
        }
    }

    fn ejemplo() -> Guardado {
        Guardado {
            sesion: Some("sesion-secreta".into()),
            cuenta: Some(Cuenta {
                email: "ana@ejemplo.com".into(),
                nombre: Some("Ana".into()),
                foto: None,
            }),
            catalogo: Some(serde_json::json!({"datos": "e30", "firma": "x", "clave": "k"})),
            licencia: Some(serde_json::json!({"datos": "e30", "firma": "y", "clave": "k"})),
            cupo: Some(Cupo {
                total: 15,
                usado: 2,
                quedan: 13,
            }),
            comprobado: 70,
        }
    }

    #[test]
    fn va_y_vuelve_cifrado() {
        let c = carpeta("ida");
        let g = ejemplo();
        guardar(&c, &g, &Xor).unwrap();
        let crudo = std::fs::read(fichero(&c)).unwrap();
        assert!(!String::from_utf8_lossy(&crudo).contains("sesion-secreta"));
        assert_eq!(leer(&c, &Xor), g);
        assert!(!c.join("cuenta.cifrado.parte").exists());
        let _ = std::fs::remove_dir_all(&c);
    }

    #[test]
    fn sin_fichero_o_sin_descifrar_es_sin_cuenta() {
        let c = carpeta("vacio");
        assert!(!leer(&c, &SinCifrar).con_cuenta());
        guardar(&c, &ejemplo(), &SinCifrar).unwrap();
        assert!(leer(&c, &SinCifrar).con_cuenta());
        assert_eq!(leer(&c, &Rota), Guardado::default());
        std::fs::write(fichero(&c), b"basura").unwrap();
        assert_eq!(leer(&c, &SinCifrar), Guardado::default());
        assert!(guardar(&c, &ejemplo(), &Rota).is_err());
        let _ = std::fs::remove_dir_all(&c);
    }

    #[test]
    fn el_fichero_de_las_licencias_de_antes_se_lee_como_sin_cuenta_valida() {
        // El de `pdl1.` (7-nov-2026, el Worker que se quito): sus campos que
        // ya no existen se ignoran; su sesion era de otro servidor y este la
        // rechazara (401) al primer `/v1/estado`, que la quita sin tocar nada.
        let c = carpeta("antes");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(
            fichero(&c),
            br#"{"sesion":"vieja","email":"a@b.c","token":"pdl1.x.y","aparatos":[],"visto_max":1}"#,
        )
        .unwrap();
        let g = leer(&c, &SinCifrar);
        assert_eq!(g.sesion.as_deref(), Some("vieja"));
        assert!(g.licencia.is_none() && g.cuenta.is_none());
        let _ = std::fs::remove_dir_all(&c);
    }

    #[test]
    fn salir_quita_la_cuenta_y_deja_el_catalogo() {
        let g = ejemplo().sin_cuenta();
        assert!(!g.con_cuenta());
        assert!(g.licencia.is_none() && g.cuenta.is_none() && g.cupo.is_none());
        assert!(g.catalogo.is_some());
    }

    #[test]
    fn el_debug_no_ensena_la_sesion() {
        let d = format!("{:?}", ejemplo());
        assert!(!d.contains("sesion-secreta"), "{d}");
    }
}
