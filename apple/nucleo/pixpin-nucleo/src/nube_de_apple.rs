//! **Sincronizar por iCloud**: la ronda de [`pindesk_sincro::nube::apple`]
//! sobre la base privada de CloudKit, que pone Swift ([`ArmarioICloud`]).
//!
//! Lleva todos los chats de este aparato a los demas de la misma persona, sin
//! servidor de nadie: solo lo que cambio (de un dibujo, la raya nueva). Cuando
//! hacer una ronda lo decide Swift (`Sincro/ICloudDePinDesk.swift`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::nube::apple::{
    self, Ambito, Armario, Cabezas, Clase, FalloArmario, Leer, Novedades, Registro,
};
use pindesk_sincro::nube::sin_conexion::SinConexion;
use pindesk_sincro::compartidos::{self, CompartidosEnDisco};
use pindesk_sincro::disco::GENERAL;
use serde::{Deserialize, Serialize};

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
    /// El chat compartido ya no lo esta (o ya no con esta persona).
    #[error("ya no se comparte")]
    Cerrado,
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
            FalloICloud::Cerrado => FalloArmario::Cerrado,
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
            FalloArmario::Cerrado => FalloICloud::Cerrado,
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
    /// Solo de un chat compartido de otra persona: aqui se borro, toca salir.
    pub me_voy: bool,
}

impl From<apple::Ronda> for RondaICloud {
    fn from(r: apple::Ronda) -> Self {
        RondaICloud {
            traidos: r.traidos as u32,
            subidos: r.subidos as u32,
            quedan: r.quedan as u32,
            fallo: r.fallo.map(Into::into),
            me_voy: r.me_voy,
        }
    }
}

// -------------------------------------------- los chats compartidos por iCloud

/// Uno de los chats que van por su propia zona (`sincro/icloud-chats/lista.json`,
/// solo de este aparato).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Entrada {
    zona: String,
    /// De quien es la zona. Vacio: de esta persona.
    dueno: String,
    /// El id que viaja. `None`: aun no se sabe (la zona estaba vacia).
    chat: Option<String>,
    nombre: String,
    /// Ya habia aqui un chat con ese id: no se juntan sin preguntar.
    por_confirmar: bool,
    /// Este aparato ya se presento en la zona.
    presentado: bool,
    /// Se borro: no se vuelve a adoptar.
    enterrado: bool,
}

/// Un chat compartido por iCloud, para la ventana «Chats compartidos».
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatPorICloud {
    pub zona: String,
    /// De quien es su zona de iCloud. Vacio: mio.
    pub dueno: String,
    /// El id que viaja. `nil`: aun no llego nada.
    pub chat: Option<String>,
    /// Su ficha, si ya esta aqui.
    pub ficha: Option<String>,
    pub nombre: String,
    /// Aqui ya hay un chat igual: hay que decir si se juntan.
    pub por_confirmar: bool,
}

fn carpeta_de_compartidos(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("icloud-chats")
}

fn carpeta_de_zona(raiz: &Path, zona: &str, dueno: &str) -> PathBuf {
    let limpio = |s: &str| pindesk_sincro::disco::limpio(s);
    carpeta_de_compartidos(raiz).join(format!("{}@{}", limpio(zona), limpio(dueno)))
}

fn leer_entradas(raiz: &Path) -> Vec<Entrada> {
    std::fs::read(carpeta_de_compartidos(raiz).join("lista.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn cambiar_entradas<T>(raiz: &Path, f: impl FnOnce(&mut Vec<Entrada>) -> T) -> Result<T, ErrorNucleo> {
    static CERROJO: Mutex<()> = Mutex::new(());
    let _g = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    let antes = leer_entradas(raiz);
    let mut v = antes.clone();
    let r = f(&mut v);
    if v != antes {
        let b = serde_json::to_vec_pretty(&v).map_err(std::io::Error::other)?;
        pindesk_sincro::disco::escribir_atomico(&carpeta_de_compartidos(raiz).join("lista.json"), &b)?;
    }
    Ok(r)
}

impl Nucleo {
    fn ver_por_icloud(&self, d: &DiscoPc, e: Entrada) -> ChatPorICloud {
        let f = e.chat.as_deref().and_then(|c| d.ficha_de(c));
        ChatPorICloud {
            nombre: f.as_ref().map_or(e.nombre, |f| f.nombre.clone()),
            ficha: f.map(|f| f.id),
            zona: e.zona,
            dueno: e.dueno,
            chat: e.chat,
            por_confirmar: e.por_confirmar,
        }
    }

    fn cambiar_entrada(&self, zona: &str, dueno: &str, f: impl FnOnce(&mut Entrada)) -> Result<(), ErrorNucleo> {
        cambiar_entradas(self.ruta(), |v| {
            if let Some(e) = v.iter_mut().find(|e| e.zona == zona && e.dueno == dueno) {
                f(e);
            }
        })
    }
}

/// Las cabezas recordadas de cada carpeta de lo sabido, y el turno: una ronda a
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
        let fuera: HashSet<String> = leer_entradas(raiz)
            .into_iter()
            .filter(|e| !e.enterrado && !e.por_confirmar)
            .filter_map(|e| e.chat)
            .collect();
        let que = Ambito {
            carpeta: apple::carpeta(&raiz.join("sincro")),
            solo: None,
            ajeno: false,
            fuera: &fuera,
        };
        let r = apple::ronda_de(
            &d,
            &Puente(armario.clone()),
            &que,
            &g,
            &sc,
            crate::ahora_ms(),
            mirar,
            &avance,
        )?;
        Ok(r.into())
    }

    // ---------------------------------------- compartir un chat por iCloud

    /// Los chats compartidos por iCloud que conoce este aparato.
    pub fn icloud_compartidos(&self) -> Vec<ChatPorICloud> {
        let d = DiscoPc::nuevo(self.ruta());
        leer_entradas(self.ruta())
            .into_iter()
            .filter(|e| !e.enterrado)
            .map(|e| self.ver_por_icloud(&d, e))
            .collect()
    }

    /// **Comparte por iCloud el chat de la ficha `ficha`**: queda como chat
    /// compartido (en la misma lista que los de la Wi-Fi) y con su zona
    /// apuntada. Si ya iba por iCloud, el que hay.
    pub fn icloud_compartir(&self, ficha: String) -> Result<ChatPorICloud, ErrorNucleo> {
        let c = self.compartir_chat(ficha)?;
        if c.chat == GENERAL || pindesk_sincro::turno::es_local(Some(&c.chat)) {
            return Err(ErrorNucleo::Argumento {
                detalle: "este chat no se puede compartir".into(),
            });
        }
        let e = cambiar_entradas(self.ruta(), |v| {
            let ya = v.iter().find(|e| e.chat.as_ref() == Some(&c.chat) && !e.enterrado);
            if let Some(e) = ya {
                return e.clone();
            }
            let e = Entrada {
                zona: apple::zona_de(&c.chat, crate::ahora_ms()),
                chat: Some(c.chat.clone()),
                nombre: c.nombre.clone(),
                ..Entrada::default()
            };
            v.push(e.clone());
            e
        })?;
        Ok(self.ver_por_icloud(&DiscoPc::nuevo(self.ruta()), e))
    }

    /// **Una zona encontrada en iCloud**: la de una invitacion aceptada o la
    /// que abrio otro aparato de esta persona. `false`: ya se conocia, o no es
    /// de un chat.
    pub fn icloud_apuntar(&self, zona: String, dueno: String, nombre: String) -> Result<bool, ErrorNucleo> {
        if !zona.starts_with(apple::PREFIJO_DE_ZONA) {
            return Ok(false);
        }
        cambiar_entradas(self.ruta(), |v| {
            if v.iter().any(|e| e.zona == zona && e.dueno == dueno) {
                return false;
            }
            v.push(Entrada { zona, dueno, nombre, ..Entrada::default() });
            true
        })
    }

    /// **«Juntarlos»**: el chat que ya habia aqui es el mismo que me comparten.
    pub fn icloud_juntar(&self, zona: String, dueno: String) -> Result<(), ErrorNucleo> {
        self.cambiar_entrada(&zona, &dueno, |e| e.por_confirmar = false)
    }

    /// Ese chat deja de ir por iCloud en este aparato. El chat se queda.
    pub fn icloud_soltar(&self, zona: String, dueno: String) -> Result<(), ErrorNucleo> {
        let suyo = carpeta_de_zona(self.ruta(), &zona, &dueno);
        let turno = cabezas(&suyo);
        let mut g = turno.lock().unwrap_or_else(|e| e.into_inner());
        *g = Cabezas::default();
        cambiar_entradas(self.ruta(), |v| v.retain(|e| e.zona != zona || e.dueno != dueno))?;
        let _ = std::fs::remove_dir_all(suyo);
        Ok(())
    }

    /// **Una ronda de un chat compartido** con su zona (bloquea: red).
    /// `armario` es el de esa zona.
    pub fn icloud_ronda_compartido(
        &self,
        armario: Arc<dyn ArmarioICloud>,
        zona: String,
        dueno: String,
        mirar: bool,
    ) -> Result<RondaICloud, ErrorNucleo> {
        let raiz = self.ruta();
        let suyo = carpeta_de_zona(raiz, &zona, &dueno);
        let turno = cabezas(&suyo);
        let g = turno.lock().unwrap_or_else(|e| e.into_inner());
        let mut fin = apple::Ronda::default();
        let Some(e) = leer_entradas(raiz).into_iter().find(|e| e.zona == zona && e.dueno == dueno) else {
            return Ok(fin.into());
        };
        let ajeno = !dueno.is_empty();
        let d = DiscoPc::nuevo(raiz);
        let puente = Puente(armario.clone());
        let chat = match e.chat {
            Some(c) => c,
            None => match apple::chat_de_la_zona(&puente, &zona) {
                Ok(Some(c)) => {
                    let hay = d.ficha_de(&c).is_some() || c == GENERAL;
                    self.cambiar_entrada(&zona, &dueno, |e| {
                        e.chat = Some(c.clone());
                        e.por_confirmar = ajeno && hay;
                    })?;
                    if ajeno && hay {
                        return Ok(fin.into());
                    }
                    c
                }
                Ok(None) => {
                    fin.quedan = 1;
                    return Ok(fin.into());
                }
                Err(f) => {
                    fin.fallo = Some(f);
                    return Ok(fin.into());
                }
            },
        };
        if e.enterrado || e.por_confirmar {
            return Ok(fin.into());
        }
        let sc = SinConexion::nuevo(&raiz.join("sincro"));
        let avance = |i: usize, n: usize| armario.avance(i as u32, n as u32);
        let que = Ambito {
            carpeta: suyo,
            solo: Some(&chat),
            ajeno,
            fuera: &HashSet::new(),
        };
        let r = apple::ronda_de(&d, &puente, &que, &g, &sc, crate::ahora_ms(), mirar, &avance)?;
        if r.enterrado {
            self.cambiar_entrada(&zona, &dueno, |e| e.enterrado = true)?;
        }
        // Quien entra se presenta: alguien de dentro firma su entrada y sale en
        // la lista con su nombre.
        if r.fallo.is_none() && !r.me_voy && !r.enterrado && !e.presentado {
            let yo = self.yo_compartido()?;
            let dentro = CompartidosEnDisco::nuevo(raiz)
                .de(&chat)
                .is_some_and(|c| compartidos::dentro(&c, &yo.id));
            if dentro || apple::presentarse(&puente, &yo, crate::ahora_ms()).is_ok() {
                self.cambiar_entrada(&zona, &dueno, |e| e.presentado = true)?;
            }
        }
        Ok(r.into())
    }

    /// Otra cuenta de iCloud: ningun chat va ya por la de antes. Se quedan.
    pub fn icloud_olvidar_compartidos(&self) -> Result<(), ErrorNucleo> {
        for e in leer_entradas(self.ruta()) {
            self.icloud_soltar(e.zona, e.dueno)?;
        }
        Ok(())
    }

    /// El registro de iCloud donde se presento la persona `id` (para saber
    /// que cuenta de iCloud es).
    pub fn icloud_registro_de_persona(&self, id: String) -> String {
        apple::nombre_de_persona(&id)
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
    fn un_chat_compartido_lleva_la_llamada_a_la_otra_persona() {
        let base = std::env::temp_dir().join(format!("pixpin-icloud-junto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let abrir = |n: &str| Nucleo::abrir(base.join(n).to_string_lossy().into_owned(), n.into()).unwrap();
        let (a, b) = (abrir("ana"), abrir("beto"));
        let zona: Arc<dyn ArmarioICloud> = Arc::new(Falso::default());
        let ficha = a.crear_chat("Obra".into()).unwrap().id;
        a.crear_chat("Privado".into()).unwrap();
        let c = a.icloud_compartir(ficha.clone()).unwrap();
        assert_eq!(a.icloud_compartir(ficha.clone()).unwrap(), c, "dos veces es el mismo");
        let va = |n: &Nucleo, dueno: &str| {
            let r = n.icloud_ronda_compartido(zona.clone(), c.zona.clone(), dueno.into(), true).unwrap();
            assert_eq!((r.fallo.clone(), r.quedan), (None, 0), "{r:?}");
            r
        };
        // Beto acepta antes de que haya nada: espera.
        assert!(b.icloud_apuntar(c.zona.clone(), "_ana".into(), "Obra".into()).unwrap());
        assert!(!b.icloud_apuntar(c.zona.clone(), "_ana".into(), "Obra".into()).unwrap());
        assert!(!b.icloud_apuntar("PinDesk".into(), "_ana".into(), "x".into()).unwrap());
        let r = b.icloud_ronda_compartido(zona.clone(), c.zona.clone(), "_ana".into(), true).unwrap();
        assert_eq!(r.quedan, 1);
        va(&a, "");
        va(&b, "_ana");
        va(&a, "");
        va(&b, "_ana");
        assert_eq!(b.chats().unwrap().iter().filter(|f| f.nombre == "Privado").count(), 0);
        let suya = b.icloud_compartidos().remove(0).ficha.unwrap();
        for (n, f) in [(&a, &ficha), (&b, &suya)] {
            let c = n.chat_compartido(f.clone()).unwrap().unwrap();
            assert!(c.estoy_dentro && c.personas.len() == 2, "{c:?}");
        }
        // Beto pone una llamada: le suena tambien a Ana, y al quitarla, a nadie.
        let m = b.escribir_nota(suya.clone(), "llamar al notario".into(), None).unwrap();
        b.poner_mensaje_llama(suya.clone(), m.id.clone(), true).unwrap();
        b.volver_a_recordar(suya.clone(), m.id, crate::ahora_ms() + 3_600_000).unwrap();
        va(&b, "_ana");
        va(&a, "");
        let r = a.recordatorios(0).unwrap();
        assert_eq!((r.len(), r[0].nivel), (1, 2), "{r:?}");
        assert!(a.olvidar_recordatorio(r[0].chat.clone(), r[0].id.clone()).unwrap());
        va(&a, "");
        va(&b, "_ana");
        assert!(b.recordatorios(0).unwrap().is_empty());
        // Beto lo borra: sale. Y si vuelve teniendolo, se le pregunta.
        b.icloud_soltar(c.zona.clone(), "_ana".into()).unwrap();
        b.icloud_apuntar(c.zona.clone(), "_ana".into(), "Obra".into()).unwrap();
        va(&b, "_ana");
        assert!(b.icloud_compartidos()[0].por_confirmar);
        b.icloud_juntar(c.zona.clone(), "_ana".into()).unwrap();
        va(&b, "_ana");
        // Lo compartido no va tambien por su iCloud privado.
        let privado: Arc<dyn ArmarioICloud> = Arc::new(Falso::default());
        a.icloud_ronda(privado.clone(), true).unwrap();
        let t = privado.novedades(Vec::new()).unwrap().cabezas.join(" ");
        assert!(!t.contains(c.chat.as_ref().unwrap().as_str()), "{t}");
        let _ = std::fs::remove_dir_all(&base);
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
