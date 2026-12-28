//! **Sincronizar por iCloud**: la ronda de [`pindesk_sincro::nube::apple`]
//! sobre la base privada de CloudKit, que pone Swift ([`ArmarioICloud`]).
//!
//! Lleva todos los chats de este aparato a los demas de la misma persona, sin
//! servidor de nadie: solo lo que cambio (de un dibujo, la raya nueva). Cuando
//! hacer una ronda lo decide Swift (`Sincro/ICloudDePinDesk.swift`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::nube::apple::{
    self, Armario, Cabezas, Clase, FalloArmario, Leer, Novedades, Registro,
};
use pindesk_sincro::nube::sin_conexion::SinConexion;

use crate::{ErrorNucleo, Nucleo};

/// Un registro de CloudKit, tal como lo ve el nucleo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RegistroICloud {
    pub nombre: String,
    /// De tipo `Chat` (los que avisan a los demas aparatos) o `Pieza`.
    pub es_chat: bool,
    /// Sus campos de sistema (`encodeSystemFields`). `nil`: es nuevo.
    pub etiqueta: Option<Vec<u8>>,
    pub cabeza: Option<String>,
    pub datos: Option<Vec<u8>>,
    /// La ruta de su fichero (`CKAsset`).
    pub fichero: Option<String>,
}

/// Lo que cambio en iCloud desde una marca.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NovedadesICloud {
    pub marca: Vec<u8>,
    /// El campo `cabeza` de cada `Chat` cambiado.
    pub cabezas: Vec<String>,
    pub desde_cero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum FalloICloud {
    #[error("sin red")]
    SinRed,
    #[error("sin cuenta de iCloud")]
    SinCuenta,
    #[error("no queda sitio en iCloud")]
    SinSitio,
    /// La etiqueta de un registro ya no es la suya: no entro nada.
    #[error("otro aparato escribio antes")]
    Conflicto,
    #[error("{detalle}")]
    Otro { detalle: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for FalloICloud {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        FalloICloud::Otro { detalle: e.reason }
    }
}

impl From<FalloICloud> for FalloArmario {
    fn from(e: FalloICloud) -> Self {
        match e {
            FalloICloud::SinRed => FalloArmario::SinRed,
            FalloICloud::SinCuenta => FalloArmario::SinCuenta,
            FalloICloud::SinSitio => FalloArmario::SinSitio,
            FalloICloud::Conflicto => FalloArmario::Conflicto,
            FalloICloud::Otro { detalle } => FalloArmario::Otro(detalle),
        }
    }
}

impl From<FalloArmario> for FalloICloud {
    fn from(e: FalloArmario) -> Self {
        match e {
            FalloArmario::SinRed => FalloICloud::SinRed,
            FalloArmario::SinCuenta => FalloICloud::SinCuenta,
            FalloArmario::SinSitio => FalloICloud::SinSitio,
            FalloArmario::Conflicto => FalloICloud::Conflicto,
            FalloArmario::Otro(detalle) => FalloICloud::Otro { detalle },
        }
    }
}

/// **La base privada de CloudKit**, hecha en Swift. Cada funcion bloquea
/// hasta que iCloud contesta: se llama desde un hilo de fondo.
#[uniffi::export(foreign)]
pub trait ArmarioICloud: Send + Sync {
    /// Los que haya; con `todo`, tambien `datos` y `fichero`.
    fn leer(&self, nombres: Vec<String>, todo: bool) -> Result<Vec<RegistroICloud>, FalloICloud>;
    /// Todo o nada. Devuelve las etiquetas nuevas, en el orden de `poner`.
    fn guardar(
        &self,
        poner: Vec<RegistroICloud>,
        quitar: Vec<String>,
    ) -> Result<Vec<Vec<u8>>, FalloICloud>;
    fn novedades(&self, marca: Vec<u8>) -> Result<NovedadesICloud, FalloICloud>;
    /// Van `hechos` chats de `total`. `false`: parar aqui.
    fn avance(&self, hechos: u32, total: u32) -> bool;
}

struct Puente(Arc<dyn ArmarioICloud>);

impl Armario for Puente {
    fn leer(&self, nombres: &[String], que: Leer) -> Result<Vec<Registro>, FalloArmario> {
        let v = self.0.leer(nombres.to_vec(), que == Leer::Todo)?;
        Ok(v.into_iter()
            .map(|r| Registro {
                nombre: r.nombre,
                clase: if r.es_chat { Clase::Chat } else { Clase::Pieza },
                etiqueta: r.etiqueta,
                cabeza: r.cabeza,
                datos: r.datos,
                fichero: r.fichero.map(PathBuf::from),
            })
            .collect())
    }

    fn guardar(&self, poner: &[Registro], quitar: &[String]) -> Result<Vec<Vec<u8>>, FalloArmario> {
        let poner = poner
            .iter()
            .map(|r| RegistroICloud {
                nombre: r.nombre.clone(),
                es_chat: r.clase == Clase::Chat,
                etiqueta: r.etiqueta.clone(),
                cabeza: r.cabeza.clone(),
                datos: r.datos.clone(),
                fichero: r.fichero.as_ref().map(|f| f.to_string_lossy().into_owned()),
            })
            .collect();
        Ok(self.0.guardar(poner, quitar.to_vec())?)
    }

    fn novedades(&self, marca: &[u8]) -> Result<Novedades, FalloArmario> {
        let n = self.0.novedades(marca.to_vec())?;
        Ok(Novedades {
            marca: n.marca,
            cabezas: n.cabezas,
            desde_cero: n.desde_cero,
        })
    }
}

/// Como acabo una ronda con iCloud.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RondaICloud {
    /// Chats con algo nuevo de otro aparato (hay que releerlos).
    pub traidos: u32,
    pub subidos: u32,
    /// Chats que quedan para la siguiente.
    pub quedan: u32,
    pub fallo: Option<FalloICloud>,
}

/// Las cabezas recordadas de cada carpeta de datos, y el turno: una ronda a
/// la vez.
fn cabezas(raiz: &std::path::Path) -> Arc<Mutex<Cabezas>> {
    static TODAS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<Cabezas>>>>> = OnceLock::new();
    TODAS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(raiz.to_path_buf())
        .or_default()
        .clone()
}

#[uniffi::export]
impl Nucleo {
    /// **Una ronda con iCloud** (bloquea: red). Con `mirar`, pregunta antes
    /// que hay de nuevo; sin el, solo sube lo cambiado aqui.
    pub fn icloud_ronda(
        &self,
        armario: Arc<dyn ArmarioICloud>,
        mirar: bool,
    ) -> Result<RondaICloud, ErrorNucleo> {
        let raiz = self.ruta();
        let turno = cabezas(raiz);
        let g = turno.lock().unwrap_or_else(|e| e.into_inner());
        let d = DiscoPc::nuevo(raiz);
        let sc = SinConexion::nuevo(&raiz.join("sincro"));
        let avance = |i: usize, n: usize| armario.avance(i as u32, n as u32);
        let r = apple::ronda(
            &d,
            &Puente(armario.clone()),
            &g,
            &sc,
            crate::ahora_ms(),
            mirar,
            &avance,
        )?;
        Ok(RondaICloud {
            traidos: r.traidos as u32,
            subidos: r.subidos as u32,
            quedan: r.quedan as u32,
            fallo: r.fallo.map(Into::into),
        })
    }

    /// Olvida lo sabido de iCloud (otra cuenta, o se borro lo de alli). Los
    /// chats de aqui no se tocan.
    pub fn icloud_olvidar(&self) {
        let turno = cabezas(self.ruta());
        let mut g = turno.lock().unwrap_or_else(|e| e.into_inner());
        *g = Cabezas::default();
        apple::olvidar(&self.ruta().join("sincro"));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::BTreeMap;

    /// Un iCloud minimo, por el mismo puente que usa Swift.
    #[derive(Default)]
    struct Falso(Mutex<BTreeMap<String, (u64, RegistroICloud)>>);

    impl ArmarioICloud for Falso {
        fn leer(&self, n: Vec<String>, todo: bool) -> Result<Vec<RegistroICloud>, FalloICloud> {
            let m = self.0.lock().unwrap();
            Ok(n.iter()
                .filter_map(|n| m.get(n))
                .map(|(_, r)| RegistroICloud {
                    datos: r.datos.clone().filter(|_| todo),
                    ..r.clone()
                })
                .collect())
        }
        fn guardar(
            &self,
            poner: Vec<RegistroICloud>,
            quitar: Vec<String>,
        ) -> Result<Vec<Vec<u8>>, FalloICloud> {
            let mut m = self.0.lock().unwrap();
            if poner.iter().any(|r| {
                assert!(r.fichero.is_none(), "todo es pequeno en esta prueba");
                m.get(&r.nombre).and_then(|x| x.1.etiqueta.clone()) != r.etiqueta
            }) {
                return Err(FalloICloud::Conflicto);
            }
            for q in quitar {
                m.remove(&q);
            }
            let mut n = m.values().map(|x| x.0).max().unwrap_or(0);
            Ok(poner
                .into_iter()
                .map(|mut r| {
                    n += 1;
                    let e = n.to_be_bytes().to_vec();
                    r.etiqueta = Some(e.clone());
                    m.insert(r.nombre.clone(), (n, r));
                    e
                })
                .collect())
        }
        fn novedades(&self, marca: Vec<u8>) -> Result<NovedadesICloud, FalloICloud> {
            let m = self.0.lock().unwrap();
            let desde = marca.try_into().map_or(0, u64::from_be_bytes);
            Ok(NovedadesICloud {
                marca: m
                    .values()
                    .map(|x| x.0)
                    .max()
                    .unwrap_or(0)
                    .to_be_bytes()
                    .to_vec(),
                cabezas: m
                    .values()
                    .filter(|x| x.0 > desde && x.1.es_chat)
                    .filter_map(|x| x.1.cabeza.clone())
                    .collect(),
                desde_cero: desde == 0,
            })
        }
        fn avance(&self, _: u32, _: u32) -> bool {
            true
        }
    }

    #[test]
    fn un_chat_de_este_iphone_llega_al_ipad() {
        let base = std::env::temp_dir().join(format!("pixpin-icloud-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let nucleo = |n: &str| Nucleo::abrir(base.join(n).to_string_lossy().into_owned(), n.into()).unwrap();
        let (a, b) = (nucleo("a"), nucleo("b"));
        let nube: Arc<dyn ArmarioICloud> = Arc::new(Falso::default());
        let ficha = a.crear_chat("Obra".into()).unwrap();
        let r = a.icloud_ronda(nube.clone(), true).unwrap();
        assert_eq!(r.fallo, None);
        assert!(r.subidos >= 1);
        let r = b.icloud_ronda(nube.clone(), true).unwrap();
        assert_eq!((r.fallo, r.quedan), (None, 0));
        assert!(r.traidos >= 1);
        let hay = |n: &Nucleo| {
            use pindesk_sincro::disco::Disco;
            let v = DiscoPc::nuevo(n.ruta()).chats().unwrap();
            v.iter().filter(|c| c.nombre == "Obra").count()
        };
        assert_eq!((hay(&a), hay(&b)), (1, 1), "{ficha:?}");
        a.icloud_olvidar();
        let r = a.icloud_ronda(nube, true).unwrap();
        assert_eq!((r.fallo, hay(&a)), (None, 1), "olvidar no toca los chats");
        let _ = std::fs::remove_dir_all(&base);
    }
}
