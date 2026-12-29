//! **La nube, guardada en el iCloud de cada uno** (27-dic-2026).
//!
//! El cliente y el ciclo son los de siempre ([`super::vuelta`]): solo sube lo
//! que cambio y, de un lienzo o una tinta, **solo los trazos nuevos**. Lo que
//! cambia es quien contesta. En vez de la web de la obra, [`EnICloud`] hace de
//! servidor aqui mismo y guarda los registros en un [`Armario`]: la base
//! privada de CloudKit (Swift) o uno en memoria (las pruebas).
//!
//! Los registros de un chat (`h` es el resumen de su id):
//!
//! | Nombre | Que lleva |
//! |---|---|
//! | `c-h` | la cabeza ([`Cabeza`]: por que revision va) |
//! | `i-h-<base>` | el inventario entero de la revision `base` |
//! | `m-h-<revision>` | lo que cambio en esa revision ([`Parche`]) |
//! | `o-h-<sha>` | un objeto: un fichero, un lienzo o unos trazos nuevos |
//! | `o-h-<sha>-<i>` | los trozos de mas de un objeto grande |
//!
//! **Una raya es un solo envio**: sus trazos, el parche y la cabeza van juntos
//! y entran todos o ninguno. Si otro aparato escribio antes, la etiqueta de la
//! cabeza ya no es la de aqui, no entra nada y se contesta 409: el cliente baja
//! lo suyo, lo junta y vuelve a intentarlo.
//!
//! Cada [`COMPACTAR`] revisiones se rehace el inventario y se tira lo que ya no
//! usa nadie, en ese mismo envio: iCloud cuenta contra el espacio de la persona.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::cliente::{Contestado, FalloNube, LIMITE_EN_MEMORIA, Nube, Transporte};
use super::estado::EstadoDeChat;
use super::sin_conexion::Retencion;
use super::tipos::{Archivo, Inventario, Parche};
use super::vuelta::{self, Opciones};
use crate::borrados;
use crate::canonico::sha256_hex;
use crate::compartidos::{self, CompartidosEnDisco, Persona, Yo};
use crate::disco::{self, Disco, GENERAL};
use crate::mensajes::LapidaDeChat;
use crate::protocolo;

/// Lo que cabe dentro del registro (1 MB como mucho); lo demas va en fichero.
const EN_LINEA: usize = 500 * 1024;
/// Lo que se junta en memoria antes de mandarlo (2 MB por envio).
const JUNTAR: usize = 1024 * 1024;
/// Los objetos que se juntan en un envio (400 registros por envio).
const JUNTAR_N: usize = 150;
/// Los registros que se tiran o se piden de una vez.
const LOTE: usize = 200;
/// De que tamano van los trozos de un objeto grande.
pub const TROZO: u64 = 32 * 1024 * 1024;
/// Cada cuantas revisiones se rehace el inventario.
pub const COMPACTAR: i64 = 60;
/// Cuantos cambios se piden de paso con la cabeza.
const DE_PASO: i64 = 8;
/// Un delta que se baja de paso con su parche.
const DELTA_PEQUENO: u64 = 64 * 1024;

// ------------------------------------------------------------ el armario

/// Que es un registro (su tipo en CloudKit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    /// La cabeza de un chat: de estos avisa iCloud a los demas aparatos.
    Chat,
    /// Lo demas.
    Pieza,
}

/// Un registro del armario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registro {
    pub nombre: String,
    pub clase: Clase,
    /// La que puso el armario la ultima vez. Al guardar: `None`, es nuevo;
    /// si ya no es la suya, [`FalloArmario::Conflicto`].
    pub etiqueta: Option<Vec<u8>>,
    pub cabeza: Option<String>,
    pub datos: Option<Vec<u8>>,
    pub fichero: Option<PathBuf>,
}

/// Que se lee de un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leer {
    /// Solo la cabeza (y si esta).
    Cabeza,
    Todo,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FalloArmario {
    #[error("sin red")]
    SinRed,
    #[error("sin cuenta de iCloud")]
    SinCuenta,
    #[error("no queda sitio en iCloud")]
    SinSitio,
    #[error("otro aparato escribio antes")]
    Conflicto,
    /// El chat ya no se comparte (o ya no con esta persona).
    #[error("ya no se comparte")]
    Cerrado,
    #[error("{0}")]
    Otro(String),
}

/// Lo que cambio en el armario desde una marca.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Novedades {
    /// Hasta donde se miro.
    pub marca: Vec<u8>,
    /// Las cabezas cambiadas.
    pub cabezas: Vec<String>,
    /// La marca ya no valia, o el armario esta vacio de nuevo: esto es todo.
    pub desde_cero: bool,
}

/// **Donde se guarda**: la base privada de CloudKit. Bloquea.
pub trait Armario: Send + Sync {
    /// Los que haya de `nombres` (los que no estan, no salen).
    fn leer(&self, nombres: &[String], que: Leer) -> Result<Vec<Registro>, FalloArmario>;
    /// Pone y quita **todo o nada**. De un registro que ya estaba, lo que va a
    /// `None` se queda como estaba. Devuelve las etiquetas nuevas, en orden.
    fn guardar(&self, poner: &[Registro], quitar: &[String]) -> Result<Vec<Vec<u8>>, FalloArmario>;
    /// Que chats cambiaron desde `marca` (vacia: todos).
    fn novedades(&self, marca: &[u8]) -> Result<Novedades, FalloArmario>;
}

/// Lo que dice la cabeza de un chat.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cabeza {
    pub chat: String,
    pub revision: i64,
    /// La revision del inventario guardado (0: aun no hay, se parte de nada).
    pub base: i64,
    /// Desde que revision estan los cambios.
    pub corte: i64,
    /// Se borro entero en un aparato.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrado: Option<LapidaDeChat>,
}

fn de_chat(chat: &str) -> String {
    sha256_hex(chat.as_bytes())[..24].to_string()
}

fn nombre_cabeza(h: &str) -> String {
    format!("c-{h}")
}

fn nombre_inventario(h: &str, base: i64) -> String {
    format!("i-{h}-{base}")
}

fn nombre_cambio(h: &str, revision: i64) -> String {
    format!("m-{h}-{revision}")
}

fn nombre_objeto(h: &str, sha: &str) -> String {
    format!("o-{h}-{sha}")
}

/// Todos los registros de un objeto de `bytes` bytes.
fn nombres_de_objeto(h: &str, sha: &str, bytes: u64) -> Vec<String> {
    let mut v = vec![nombre_objeto(h, sha)];
    v.extend((1..bytes.div_ceil(TROZO)).map(|i| format!("o-{h}-{sha}-{i}")));
    v
}

/// Los objetos que nombra una lista de ficheros, con lo que pesan.
fn objetos_de<'a>(archivos: impl IntoIterator<Item = &'a Archivo>) -> BTreeMap<String, u64> {
    let mut m = BTreeMap::new();
    for a in archivos {
        m.insert(a.sha256.clone(), a.bytes);
        for d in a.deltas() {
            m.insert(d.sha256.clone(), d.bytes);
        }
    }
    m
}

fn comprimir(v: &impl Serialize) -> Result<Vec<u8>, FalloArmario> {
    let t = serde_json::to_string(v).map_err(|e| FalloArmario::Otro(e.to_string()))?;
    Ok(vuelta::comprimir(&t))
}

fn leer_json<T: serde::de::DeserializeOwned>(b: &[u8]) -> Result<T, FalloArmario> {
    let t = vuelta::descomprimir(b).map_err(|e| FalloArmario::Otro(e.to_string()))?;
    serde_json::from_str(&t).map_err(|e| FalloArmario::Otro(e.to_string()))
}

fn del_disco(e: std::io::Error) -> FalloArmario {
    FalloArmario::Otro(e.to_string())
}

impl Registro {
    fn nuevo(nombre: String, clase: Clase) -> Registro {
        Registro {
            nombre,
            clase,
            etiqueta: None,
            cabeza: None,
            datos: None,
            fichero: None,
        }
    }

    /// Lo de dentro, este en el registro o en su fichero.
    fn contenido(self) -> Result<Vec<u8>, FalloArmario> {
        match (self.datos, self.fichero) {
            (Some(d), _) => Ok(d),
            (None, Some(f)) => {
                let b = std::fs::read(&f).map_err(del_disco);
                let _ = std::fs::remove_file(&f);
                b
            }
            (None, None) => Err(FalloArmario::Otro(format!("{} vino vacio", self.nombre))),
        }
    }
}

// --------------------------------------------------------- el servidor

/// Lo que se recuerda de la cabeza de cada chat entre vueltas: con ella una
/// raya no pregunta nada antes de subir.
#[derive(Default)]
pub struct Cabezas(Mutex<HashMap<String, (Cabeza, Vec<u8>)>>);

impl Cabezas {
    fn con<T>(&self, f: impl FnOnce(&mut HashMap<String, (Cabeza, Vec<u8>)>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

#[derive(Default)]
struct Dentro {
    /// Objetos pequenos que suben con el parche.
    pendientes: BTreeMap<String, Vec<u8>>,
    /// Trazos que vinieron de paso con los cambios.
    traidos: HashMap<String, Vec<u8>>,
    fallo: Option<FalloArmario>,
    n: u64,
}

/// **El que contesta como la nube** a la vuelta de un chat, sobre un armario.
pub struct EnICloud<'a> {
    armario: &'a dyn Armario,
    cabezas: &'a Cabezas,
    /// Donde dejar lo que va o viene en ficheros.
    tmp: PathBuf,
    chat: String,
    h: String,
    dentro: Mutex<Dentro>,
}

type R<T> = Result<T, FalloArmario>;

impl<'a> EnICloud<'a> {
    pub fn nuevo(armario: &'a dyn Armario, cabezas: &'a Cabezas, tmp: &Path, chat: &str) -> Self {
        EnICloud {
            armario,
            cabezas,
            tmp: tmp.to_path_buf(),
            chat: chat.to_string(),
            h: de_chat(chat),
            dentro: Mutex::default(),
        }
    }

    /// Lo ultimo que fallo, con su nombre (el cliente solo ve un codigo).
    pub fn fallo(&self) -> Option<FalloArmario> {
        self.con(|d| d.fallo.clone())
    }

    fn con<T>(&self, f: impl FnOnce(&mut Dentro) -> T) -> T {
        f(&mut self.dentro.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn temporal(&self) -> R<PathBuf> {
        std::fs::create_dir_all(&self.tmp).map_err(del_disco)?;
        let n = self.con(|d| {
            d.n += 1;
            d.n
        });
        Ok(self.tmp.join(format!("{}-{n}", self.h)))
    }

    /// `r` con `b` dentro: en linea si cabe, y si no en un fichero.
    fn llenar(&self, r: &mut Registro, b: Vec<u8>) -> R<()> {
        if b.len() <= EN_LINEA {
            r.datos = Some(b);
        } else {
            let f = self.temporal()?;
            std::fs::write(&f, &b).map_err(del_disco)?;
            r.fichero = Some(f);
        }
        Ok(())
    }

    fn registro_de_inventario(&self, inv: &Inventario, base: i64) -> R<Registro> {
        let mut r = Registro::nuevo(nombre_inventario(&self.h, base), Clase::Pieza);
        self.llenar(&mut r, comprimir(inv)?)?;
        Ok(r)
    }

    fn uno(&self, nombre: String) -> R<Option<Vec<u8>>> {
        let v = self.armario.leer(&[nombre], Leer::Todo)?;
        v.into_iter().next().map(Registro::contenido).transpose()
    }

    /// La cabeza de ahora, leida del armario.
    fn cabeza(&self) -> R<Option<(Cabeza, Vec<u8>)>> {
        let v = self
            .armario
            .leer(&[nombre_cabeza(&self.h)], Leer::Cabeza)?;
        self.apuntar_cabeza(v.into_iter().next())
    }

    fn apuntar_cabeza(&self, r: Option<Registro>) -> R<Option<(Cabeza, Vec<u8>)>> {
        let c = match r {
            Some(Registro {
                cabeza: Some(t),
                etiqueta: Some(e),
                ..
            }) => {
                let c = serde_json::from_str(&t).map_err(|e| FalloArmario::Otro(e.to_string()))?;
                Some((c, e))
            }
            _ => None,
        };
        self.cabezas.con(|m| match &c {
            Some(c) => m.insert(self.h.clone(), c.clone()),
            None => m.remove(&self.h),
        });
        Ok(c)
    }

    /// La cabeza sobre la que se va a escribir la revision siguiente a
    /// `base`: la recordada si vale, y si no la del armario.
    fn cabeza_para(&self, base: i64) -> R<Option<(Cabeza, Vec<u8>)>> {
        match self.cabezas.con(|m| m.get(&self.h).cloned()) {
            Some(c) if c.0.revision == base => Ok(Some(c)),
            _ => self.cabeza(),
        }
    }

    /// Los cambios de las revisiones `desde+1..=hasta`, o `None` si falta
    /// alguno (se compactaron entre medias).
    fn cambios(&self, desde: i64, hasta: i64, ya: Vec<Registro>) -> R<Option<Vec<Parche>>> {
        let mut m: HashMap<String, Registro> =
            ya.into_iter().map(|r| (r.nombre.clone(), r)).collect();
        let nombres: Vec<String> = (desde + 1..=hasta)
            .map(|i| nombre_cambio(&self.h, i))
            .collect();
        let faltan: Vec<String> = nombres
            .iter()
            .filter(|n| !m.contains_key(*n))
            .cloned()
            .collect();
        for l in faltan.chunks(LOTE) {
            for r in self.armario.leer(l, Leer::Todo)? {
                m.insert(r.nombre.clone(), r);
            }
        }
        let mut v = Vec::with_capacity(nombres.len());
        for n in &nombres {
            let Some(r) = m.remove(n) else {
                return Ok(None);
            };
            v.push(leer_json::<Parche>(&r.contenido()?)?);
        }
        Ok(Some(v))
    }

    /// El inventario de la revision `base` de una cabeza.
    /// (`None`: se compacto entre medias).
    fn base(&self, c: &Cabeza) -> R<Option<Inventario>> {
        if c.base == 0 {
            return Ok(Some(Inventario::default()));
        }
        let b = self.uno(nombre_inventario(&self.h, c.base))?;
        b.map(|b| leer_json(&b)).transpose()
    }

    // ------------------------------------------------------ las puertas

    fn leer_inventario(&self) -> R<Contestado> {
        // Otro puede compactar justo entre medias: se mira otra vez.
        for _ in 0..3 {
            let Some((c, _)) = self.cabeza()? else {
                return contestar(404, json!({"error": "no está"}));
            };
            let Some(mut inv) = self.base(&c)? else {
                continue;
            };
            let Some(ps) = self.cambios(c.base, c.revision, Vec::new())? else {
                continue;
            };
            for p in &ps {
                inv.aplicar(p);
            }
            inv.revision = Some(c.revision);
            return contestar(200, serde_json::to_value(inv).unwrap_or_default());
        }
        Err(FalloArmario::Conflicto)
    }

    fn leer_cambios(&self, desde: i64) -> R<Contestado> {
        // La cabeza y los primeros cambios, de una vez.
        let mut nombres = vec![nombre_cabeza(&self.h)];
        if desde > 0 {
            nombres.extend((desde + 1..=desde + DE_PASO).map(|i| nombre_cambio(&self.h, i)));
        }
        let mut ya = self.armario.leer(&nombres, Leer::Todo)?;
        let i = ya.iter().position(|r| r.nombre == nombres[0]);
        let cab = self.apuntar_cabeza(i.map(|i| ya.swap_remove(i)))?;
        let Some((c, _)) = cab else {
            return contestar(404, json!({"error": "no está"}));
        };
        let otra_vez = json!({"revision": c.revision, "reiniciar": true, "cambios": []});
        if desde > c.revision || desde < c.corte {
            return contestar(200, otra_vez);
        }
        let Some(ps) = self.cambios(desde, c.revision, ya)? else {
            return contestar(200, otra_vez);
        };
        self.traer_deltas(&ps)?;
        contestar(
            200,
            json!({"revision": c.revision, "reiniciar": false, "cambios": ps}),
        )
    }

    /// Los trazos nuevos de unos cambios, todos en una peticion.
    fn traer_deltas(&self, ps: &[Parche]) -> R<()> {
        let mut quiero: Vec<String> = Vec::new();
        for a in ps.iter().flat_map(|p| &p.archivos.poner) {
            for d in a.deltas().iter().filter(|d| d.bytes <= DELTA_PEQUENO) {
                if !quiero.contains(&d.sha256) {
                    quiero.push(d.sha256.clone());
                }
            }
        }
        // Los ultimos: los de antes suelen estar ya aqui.
        let quiero = &quiero[quiero.len().saturating_sub(20)..];
        if quiero.len() < 2 {
            return Ok(());
        }
        let nombres: Vec<String> = quiero.iter().map(|s| nombre_objeto(&self.h, s)).collect();
        for r in self.armario.leer(&nombres, Leer::Todo)? {
            let sha = r.nombre.rsplit('-').next().unwrap_or_default().to_string();
            let b = r.contenido()?;
            self.con(|d| d.traidos.insert(sha, b));
        }
        Ok(())
    }

    /// Escribe la revision siguiente con lo que cambio.
    fn poner_parche(&self, cuerpo: &[u8]) -> R<Contestado> {
        let mut p: Parche =
            serde_json::from_slice(cuerpo).map_err(|e| FalloArmario::Otro(e.to_string()))?;
        let previa = self.cabeza_para(p.base)?;
        let rev = previa.as_ref().map_or(0, |c| c.0.revision);
        if p.base != rev {
            return contestar(409, json!({"revision": rev}));
        }
        let (mut c, etiqueta) = match previa {
            Some((c, e)) => (c, Some(e)),
            None => (Cabeza::default(), None),
        };
        let nueva = rev + 1;
        p.revision = Some(nueva);
        p.espacio = Some(ESPACIO.into());
        let mut cambio = Registro::nuevo(nombre_cambio(&self.h, nueva), Clase::Pieza);
        self.llenar(&mut cambio, comprimir(&p)?)?;
        let mut cab = Registro::nuevo(nombre_cabeza(&self.h), Clase::Chat);
        cab.etiqueta = etiqueta;
        let mut mas = vec![cambio];
        let mut quitar = Vec::new();
        if nueva - c.base >= COMPACTAR {
            match self.compactar(&c, &p) {
                Ok((inv, q)) => {
                    mas.push(self.registro_de_inventario(&inv, nueva)?);
                    quitar = q;
                    c.corte = c.base;
                    c.base = nueva;
                }
                Err(FalloArmario::Conflicto) => return self.conflicto(),
                Err(e) => return Err(e),
            }
        }
        c.revision = nueva;
        c.borrado = None;
        self.escribir(c, cab, mas, quitar)
    }

    /// El inventario entero (la primera vez, si el chat es muy grande).
    fn poner_inventario(&self, cuerpo: &[u8]) -> R<Contestado> {
        let inv: Inventario =
            serde_json::from_slice(cuerpo).map_err(|e| FalloArmario::Otro(e.to_string()))?;
        let previa = self.cabeza()?;
        let rev = previa.as_ref().map_or(0, |c| c.0.revision);
        if inv.base.unwrap_or(0) != rev {
            return contestar(409, json!({"revision": rev}));
        }
        let (mut c, etiqueta) = match previa {
            Some((c, e)) => (c, Some(e)),
            None => (Cabeza::default(), None),
        };
        let mut quitar: Vec<String> = (c.corte + 1..=rev)
            .map(|i| nombre_cambio(&self.h, i))
            .collect();
        if c.base > 0 {
            quitar.push(nombre_inventario(&self.h, c.base));
        }
        let inv = Inventario { base: None, ..inv };
        let mut cab = Registro::nuevo(nombre_cabeza(&self.h), Clase::Chat);
        cab.etiqueta = etiqueta;
        let entero = self.registro_de_inventario(&inv, rev + 1)?;
        c.revision = rev + 1;
        c.base = c.revision;
        c.corte = c.revision;
        c.borrado = None;
        let r = self.escribir(c, cab, vec![entero], quitar)?;
        if r.codigo != 200 {
            return Ok(r);
        }
        // Que falta: aqui el inventario va antes que sus objetos.
        let objetos: Vec<String> = objetos_de(&inv.archivos).into_keys().collect();
        let mut faltan = Vec::new();
        for l in objetos.chunks(LOTE) {
            let nombres: Vec<String> = l.iter().map(|s| nombre_objeto(&self.h, s)).collect();
            let hay: HashSet<String> = self
                .armario
                .leer(&nombres, Leer::Cabeza)?
                .into_iter()
                .map(|r| r.nombre)
                .collect();
            faltan.extend(
                l.iter()
                    .filter(|s| !hay.contains(&nombre_objeto(&self.h, s)))
                    .cloned(),
            );
        }
        contestar(
            200,
            json!({"ok": true, "espacio": ESPACIO, "revision": rev + 1, "faltan": faltan}),
        )
    }

    /// La cabeza, lo suyo y los objetos que esperaban, en un envio.
    fn escribir(
        &self,
        mut c: Cabeza,
        mut cab: Registro,
        mas: Vec<Registro>,
        quitar: Vec<String>,
    ) -> R<Contestado> {
        c.chat = self.chat.clone();
        cab.cabeza =
            Some(serde_json::to_string(&c).map_err(|e| FalloArmario::Otro(e.to_string()))?);
        let etiqueta = cab.etiqueta.clone();
        let mut poner = vec![cab];
        poner.extend(mas);
        poner.extend(self.con(|d| self.registros_de(&d.pendientes)));
        // Lo que no quepa en este envio se tira despues.
        let ahora = quitar.len().min(LOTE);
        let mut r = self.armario.guardar(&poner, &quitar[..ahora]);
        if r == Err(FalloArmario::Conflicto)
            && self.cabeza()?.map(|c| c.1) == etiqueta
            && poner.len() > 1
        {
            // No es otro aparato: uno de los objetos ya estaba (se llaman
            // como lo que llevan, asi que es el mismo).
            let nombres: Vec<String> = poner[1..].iter().map(|r| r.nombre.clone()).collect();
            let hay: HashSet<String> = self
                .armario
                .leer(&nombres, Leer::Cabeza)?
                .into_iter()
                .map(|r| r.nombre)
                .collect();
            poner.retain(|r| !hay.contains(&r.nombre));
            r = self.armario.guardar(&poner, &quitar[..ahora]);
        }
        for f in poner.iter().filter_map(|x| x.fichero.as_ref()) {
            let _ = std::fs::remove_file(f);
        }
        let etiquetas = match r {
            Ok(e) => e,
            Err(FalloArmario::Conflicto) => return self.conflicto(),
            Err(e) => {
                // No se sabe si llego a entrar: la recordada ya no vale.
                self.cabezas.con(|m| m.remove(&self.h));
                return Err(e);
            }
        };
        self.con(|d| d.pendientes.clear());
        let revision = c.revision;
        if let Some(e) = etiquetas.into_iter().next() {
            self.cabezas.con(|m| m.insert(self.h.clone(), (c, e)));
        }
        for l in quitar[ahora..].chunks(LOTE) {
            // Si no sale, solo ocupa: no lo nombra nadie.
            let _ = self.armario.guardar(&[], l);
        }
        contestar(
            200,
            json!({"ok": true, "espacio": ESPACIO, "revision": revision, "faltan": []}),
        )
    }

    /// Otro escribio antes: se dice por que revision va.
    fn conflicto(&self) -> R<Contestado> {
        let rev = self.cabeza()?.map_or(0, |c| c.0.revision);
        contestar(409, json!({"revision": rev}))
    }

    /// **Rehace el inventario** con lo que hay y `p` encima, y dice que
    /// registros sobran. Los cambios desde la base anterior se quedan: un
    /// aparato que vaya un poco atras sigue bajando solo lo que le falta.
    fn compactar(&self, c: &Cabeza, p: &Parche) -> R<(Inventario, Vec<String>)> {
        let mut inv = self.base(c)?.ok_or(FalloArmario::Conflicto)?;
        let viejos = self
            .cambios(c.corte, c.base, Vec::new())?
            .ok_or(FalloArmario::Conflicto)?;
        let vivos = self
            .cambios(c.base, c.revision, Vec::new())?
            .ok_or(FalloArmario::Conflicto)?;
        let mut sobra = objetos_de(&inv.archivos);
        sobra.extend(objetos_de(viejos.iter().flat_map(|p| &p.archivos.poner)));
        for x in vivos.iter().chain([p]) {
            inv.aplicar(x);
        }
        let mut usa = objetos_de(&inv.archivos);
        usa.extend(objetos_de(
            vivos.iter().chain([p]).flat_map(|p| &p.archivos.poner),
        ));
        let mut quitar: Vec<String> = sobra
            .iter()
            .filter(|(s, _)| !usa.contains_key(*s))
            .flat_map(|(s, n)| nombres_de_objeto(&self.h, s, *n))
            .collect();
        quitar.extend((c.corte + 1..=c.base).map(|i| nombre_cambio(&self.h, i)));
        if c.base > 0 {
            quitar.push(nombre_inventario(&self.h, c.base));
        }
        inv.base = None;
        inv.revision = None;
        Ok((inv, quitar))
    }

    fn registros_de(&self, objetos: &BTreeMap<String, Vec<u8>>) -> Vec<Registro> {
        objetos
            .iter()
            .map(|(s, b)| Registro {
                cabeza: Some("1".into()),
                datos: Some(b.clone()),
                ..Registro::nuevo(nombre_objeto(&self.h, s), Clase::Pieza)
            })
            .collect()
    }

    /// Sube ya los objetos pequenos que esperaban.
    fn vaciar(&self) -> R<()> {
        let p = self.con(|d| std::mem::take(&mut d.pendientes));
        if p.is_empty() {
            return Ok(());
        }
        self.poner_objetos(&self.registros_de(&p))
    }

    /// Un objeto se llama como lo que lleva: si ya estaba, es el mismo.
    fn poner_objetos(&self, v: &[Registro]) -> R<()> {
        match self.armario.guardar(v, &[]) {
            Err(FalloArmario::Conflicto) if v.len() > 1 => {
                let nombres: Vec<String> = v.iter().map(|r| r.nombre.clone()).collect();
                let hay: HashSet<String> = self
                    .armario
                    .leer(&nombres, Leer::Cabeza)?
                    .into_iter()
                    .map(|r| r.nombre)
                    .collect();
                let faltan: Vec<Registro> = v
                    .iter()
                    .filter(|r| !hay.contains(&r.nombre))
                    .cloned()
                    .collect();
                if faltan.is_empty() {
                    return Ok(());
                }
                self.armario.guardar(&faltan, &[]).map(|_| ())
            }
            Err(FalloArmario::Conflicto) => Ok(()),
            r => r.map(|_| ()),
        }
    }

    fn poner_objeto(&self, sha: &str, fuente: &mut dyn Read, largo: u64) -> R<Contestado> {
        if largo <= EN_LINEA as u64 {
            let mut b = Vec::new();
            fuente
                .take(largo + 1)
                .read_to_end(&mut b)
                .map_err(del_disco)?;
            if sha256_hex(&b) != sha {
                return contestar(400, json!({"error": "no coincide"}));
            }
            let lleno = self.con(|d| {
                d.pendientes.insert(sha.to_string(), b);
                d.pendientes.len() >= JUNTAR_N
                    || d.pendientes.values().map(Vec::len).sum::<usize>() >= JUNTAR
            });
            if lleno {
                self.vaciar()?;
            }
            return contestar(201, json!({"ok": true}));
        }
        // Grande: a trozos por un fichero, con el primero el ultimo. Mientras
        // no este el primero, el objeto no existe para nadie.
        use sha2::{Digest, Sha256};
        let mut resumen = Sha256::new();
        let mut primero = None;
        let mut leido = 0u64;
        let trozos = largo.div_ceil(TROZO);
        let mut hecho = || -> R<bool> {
            for i in 0..trozos {
                let f = self.temporal()?;
                let mut s = std::fs::File::create(&f).map_err(del_disco)?;
                let mut resto = TROZO.min(largo - leido);
                let mut b = vec![0u8; 256 * 1024];
                while resto > 0 {
                    let n = resto.min(b.len() as u64) as usize;
                    fuente.read_exact(&mut b[..n]).map_err(del_disco)?;
                    s.write_all(&b[..n]).map_err(del_disco)?;
                    resumen.update(&b[..n]);
                    resto -= n as u64;
                    leido += n as u64;
                }
                drop(s);
                if i == 0 {
                    primero = Some(f);
                    continue;
                }
                let r = Registro {
                    fichero: Some(f.clone()),
                    ..Registro::nuevo(format!("o-{}-{sha}-{i}", self.h), Clase::Pieza)
                };
                let r = self.poner_objetos(&[r]);
                let _ = std::fs::remove_file(&f);
                r?;
            }
            let dio: String = resumen
                .finalize_reset()
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect();
            if dio != sha {
                return Ok(false);
            }
            self.poner_objetos(&[Registro {
                cabeza: Some(trozos.to_string()),
                fichero: primero.clone(),
                ..Registro::nuevo(nombre_objeto(&self.h, sha), Clase::Pieza)
            }])?;
            Ok(true)
        };
        let r = hecho();
        if let Some(f) = primero {
            let _ = std::fs::remove_file(f);
        }
        if r? {
            contestar(201, json!({"ok": true}))
        } else {
            contestar(400, json!({"error": "no coincide"}))
        }
    }

    /// Baja un objeto a `destino`. `false`: no esta.
    fn sacar_objeto(&self, sha: &str, destino: &mut dyn Write) -> R<bool> {
        if let Some(b) = self.con(|d| d.traidos.remove(sha)) {
            destino.write_all(&b).map_err(del_disco)?;
            return Ok(true);
        }
        let nombre = nombre_objeto(&self.h, sha);
        let Some(r) = self
            .armario
            .leer(&[nombre], Leer::Todo)?
            .into_iter()
            .next()
        else {
            return Ok(false);
        };
        let trozos: u64 = r
            .cabeza
            .as_deref()
            .and_then(|t| t.parse().ok())
            .unwrap_or(1);
        let mut copiar = |r: Registro| -> R<()> {
            match r.fichero.clone() {
                Some(f) if r.datos.is_none() => {
                    let r = std::fs::File::open(&f)
                        .and_then(|mut s| std::io::copy(&mut s, destino))
                        .map_err(del_disco);
                    let _ = std::fs::remove_file(&f);
                    r.map(|_| ())
                }
                _ => destino.write_all(&r.contenido()?).map_err(del_disco),
            }
        };
        copiar(r)?;
        for i in 1..trozos {
            let n = format!("o-{}-{sha}-{i}", self.h);
            let Some(r) = self.armario.leer(&[n], Leer::Todo)?.into_iter().next() else {
                return Ok(false);
            };
            copiar(r)?;
        }
        Ok(true)
    }

    fn hay_objeto(&self, sha: &str) -> R<bool> {
        if self.con(|d| d.pendientes.contains_key(sha)) {
            return Ok(true);
        }
        let n = nombre_objeto(&self.h, sha);
        Ok(!self.armario.leer(&[n], Leer::Cabeza)?.is_empty())
    }

    /// Un fallo del armario, como lo entiende el cliente.
    fn traducir(&self, r: R<Contestado>) -> Result<Contestado, String> {
        let e = match r {
            Ok(c) => return Ok(c),
            Err(e) => e,
        };
        self.con(|d| d.fallo = Some(e.clone()));
        let codigo = match &e {
            FalloArmario::SinRed => return Err(e.to_string()),
            FalloArmario::SinCuenta => 401,
            FalloArmario::SinSitio => 413,
            FalloArmario::Conflicto | FalloArmario::Cerrado | FalloArmario::Otro(_) => 500,
        };
        contestar(codigo, json!({"error": e.to_string()})).map_err(|e| e.to_string())
    }

    fn atender(&self, metodo: &str, url: &str, cuerpo: &[u8]) -> R<Contestado> {
        let ruta = url.split("/nube/api/v1/").nth(1).unwrap_or_default();
        let (ruta, q) = ruta.split_once('?').unwrap_or((ruta, ""));
        let partes: Vec<&str> = ruta.split('/').collect();
        match (metodo, partes.as_slice()) {
            ("HEAD", ["objetos", s]) => {
                contestar(if self.hay_objeto(s)? { 200 } else { 404 }, json!({}))
            }
            ("PUT", ["objetos", s]) => self.poner_objeto(s, &mut &cuerpo[..], cuerpo.len() as u64),
            ("GET", ["objetos", s]) => {
                let mut b = Tope(Vec::new());
                if self.sacar_objeto(s, &mut b)? {
                    Ok(Contestado {
                        codigo: 200,
                        cuerpo: b.0,
                    })
                } else {
                    contestar(404, json!({"error": "no está"}))
                }
            }
            ("GET", ["chats", _]) => self.leer_inventario(),
            ("PUT", ["chats", _]) => self.poner_inventario(cuerpo),
            ("PATCH", ["chats", _]) => self.poner_parche(cuerpo),
            ("GET", ["chats", _, "cambios"]) => {
                let desde = q
                    .split('&')
                    .find_map(|x| x.strip_prefix("desde="))
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
                self.leer_cambios(desde)
            }
            _ => contestar(404, json!({"error": format!("{metodo} {ruta}")})),
        }
    }
}

/// El espacio que se dice (aqui solo hay uno: el de la persona).
const ESPACIO: &str = "icloud";

fn contestar(codigo: u16, v: Value) -> R<Contestado> {
    Ok(Contestado {
        codigo,
        cuerpo: serde_json::to_vec(&v).unwrap_or_default(),
    })
}

/// Lo que se junta en memoria, con su tope.
struct Tope(Vec<u8>);

impl Write for Tope {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.0.len() + b.len() > LIMITE_EN_MEMORIA {
            return Err(std::io::Error::other("demasiado grande para la memoria"));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Transporte for EnICloud<'_> {
    fn enviar(
        &self,
        metodo: &str,
        url: &str,
        _: &[(&'static str, String)],
        cuerpo: &[u8],
        _: Duration,
    ) -> Result<Contestado, String> {
        self.traducir(self.atender(metodo, url, cuerpo))
    }

    fn subir_desde(
        &self,
        _: &str,
        url: &str,
        _: &[(&'static str, String)],
        fuente: &mut dyn Read,
        largo: u64,
        _: Duration,
    ) -> Result<Contestado, String> {
        let sha = url.rsplit('/').next().unwrap_or_default();
        self.traducir(self.poner_objeto(sha, fuente, largo))
    }

    fn bajar_en(
        &self,
        url: &str,
        _: &[(&'static str, String)],
        destino: &mut dyn Write,
        _: Duration,
    ) -> Result<Contestado, String> {
        let sha = url.rsplit('/').next().unwrap_or_default();
        let r = self.sacar_objeto(sha, destino).and_then(|hay| {
            if hay {
                Ok(Contestado {
                    codigo: 200,
                    cuerpo: Vec::new(),
                })
            } else {
                contestar(404, json!({"error": "no está"}))
            }
        });
        self.traducir(r)
    }
}

// ----------------------------------------------------------- borrar un chat

impl EnICloud<'_> {
    /// **El chat se borro entero aqui**: fuera todo lo suyo de iCloud, y la
    /// cabeza se queda con la lapida para que los demas se enteren. Con `base`
    /// se dice que revision se conocia: si otro escribio despues, no se borra
    /// nada ([`FalloArmario::Conflicto`]).
    fn enterrar(&self, base: i64, l: &LapidaDeChat) -> R<()> {
        let Some((c, etiqueta)) = self.cabeza()? else {
            return Ok(());
        };
        if c.borrado.is_some() {
            return Ok(());
        }
        if c.revision != base {
            return Err(FalloArmario::Conflicto);
        }
        let inv = self.base(&c)?.ok_or(FalloArmario::Conflicto)?;
        let ps = self
            .cambios(c.corte, c.revision, Vec::new())?
            .ok_or(FalloArmario::Conflicto)?;
        let mut usa = objetos_de(&inv.archivos);
        usa.extend(objetos_de(ps.iter().flat_map(|p| &p.archivos.poner)));
        let mut quitar: Vec<String> = usa
            .iter()
            .flat_map(|(s, n)| nombres_de_objeto(&self.h, s, *n))
            .collect();
        quitar.extend((c.corte + 1..=c.revision).map(|i| nombre_cambio(&self.h, i)));
        if c.base > 0 {
            quitar.push(nombre_inventario(&self.h, c.base));
        }
        let r = c.revision + 1;
        let nueva = Cabeza {
            chat: self.chat.clone(),
            revision: r,
            base: r,
            corte: r,
            borrado: Some(l.clone()),
        };
        let mut cab = Registro::nuevo(nombre_cabeza(&self.h), Clase::Chat);
        cab.etiqueta = Some(etiqueta);
        let vacio = self.registro_de_inventario(&Inventario::default(), r)?;
        let r = self.escribir(nueva, cab, vec![vacio], quitar)?;
        if r.codigo == 200 {
            Ok(())
        } else {
            Err(FalloArmario::Conflicto)
        }
    }
}

// -------------------------------------------------------- chats compartidos

/// **El sitio propio de un chat compartido** (una zona de CloudKit por chat:
/// se comparte entera y nada mas que ella). `vez` la hace unica: volver a
/// compartir un chat empieza de nuevo.
pub fn zona_de(chat: &str, vez: i64) -> String {
    format!("{PREFIJO_DE_ZONA}{}-{vez}", de_chat(chat))
}

/// Como empiezan las zonas de los chats compartidos.
pub const PREFIJO_DE_ZONA: &str = "chat-";

/// Lo que deja en la zona quien entra, para que alguien de dentro firme su
/// entrada en la lista del chat (`compartidos.json`): asi todos saben su
/// nombre, y de quien es cada mensaje.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Anuncio {
    persona: Persona,
    /// Cuando pidio entrar: a quien quitaron despues no le vale.
    cuando: i64,
}

/// El registro donde se presenta el aparato `id`.
pub fn nombre_de_persona(id: &str) -> String {
    format!("p-{}", de_chat(id))
}

/// **Que chat hay en la zona `zona`**, o `None` si aun no subio nada. Solo
/// vale el que le toca por el nombre: quien invita no puede hacer pasar un
/// chat por otro.
pub fn chat_de_la_zona(armario: &dyn Armario, zona: &str) -> Result<Option<String>, FalloArmario> {
    let n = armario.novedades(&[])?;
    Ok(n.cabezas
        .iter()
        .filter_map(|t| serde_json::from_str::<Cabeza>(t).ok())
        .map(|c| c.chat)
        .find(|c| {
            !c.is_empty() && zona.starts_with(&format!("{PREFIJO_DE_ZONA}{}-", de_chat(c)))
        }))
}

/// **Se presenta en la zona** de un chat compartido.
pub fn presentarse(armario: &dyn Armario, yo: &Yo, ahora: i64) -> Result<(), FalloArmario> {
    let a = Anuncio {
        persona: yo.ficha(ahora),
        cuando: ahora,
    };
    let mut r = Registro::nuevo(nombre_de_persona(&yo.id), Clase::Chat);
    r.cabeza = Some(serde_json::to_string(&a).map_err(|e| FalloArmario::Otro(e.to_string()))?);
    let antes = armario.leer(std::slice::from_ref(&r.nombre), Leer::Cabeza)?;
    r.etiqueta = antes.into_iter().next().and_then(|x| x.etiqueta);
    armario.guardar(&[r], &[]).map(|_| ())
}

/// Firma la entrada de quien se presento. Solo sirve si este aparato esta
/// dentro; si no, ya lo hara otro.
fn admitir<D: Disco + ?Sized>(d: &D, chat: &str, a: &Anuncio, ahora: i64) -> std::io::Result<()> {
    let cd = CompartidosEnDisco::nuevo(&d.raiz());
    let yo = cd.yo_de(d)?;
    cd.cambiar(|l| -> std::io::Result<_> {
        Ok(l.into_iter()
            .map(|c| {
                let ido = c.persona(&a.persona.id).map_or(0, |p| p.fuera);
                if c.chat != chat || a.cuando <= ido {
                    return c;
                }
                compartidos::invitar(&c, &yo, &a.persona, ahora).unwrap_or(c)
            })
            .collect())
    })
    .map(|_| ())
}

// ----------------------------------------------------------------- la ronda

/// **Que lleva una ronda**: todos los chats de la persona, a su iCloud, o uno
/// compartido, a su zona.
pub struct Ambito<'a> {
    /// Donde se guarda lo sabido entre rondas.
    pub carpeta: PathBuf,
    /// Solo este chat.
    pub solo: Option<&'a str>,
    /// La zona es de otra persona: borrar el chat aqui es irse, y no se
    /// borra nada porque lo borre su dueno.
    pub ajeno: bool,
    /// Los que van por su propia zona.
    pub fuera: &'a HashSet<String>,
}

/// Lo que se recuerda entre rondas (`sincro/icloud/ronda.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Recuerdo {
    /// Hasta donde se miraron las novedades de iCloud.
    marca: Vec<u8>,
    /// Chats con algo que bajar.
    por_bajar: BTreeSet<String>,
    /// El diario de este aparato cuando cada chat quedo al dia.
    libro: String,
    vistos: BTreeMap<String, i64>,
}

/// La carpeta de iCloud dentro de `sincro/` (no viaja).
pub fn carpeta(sincro: &Path) -> PathBuf {
    sincro.join("icloud")
}

fn ruta_del_recuerdo(suyo: &Path) -> PathBuf {
    suyo.join("ronda.json")
}

impl Recuerdo {
    fn leer(suyo: &Path) -> Recuerdo {
        std::fs::read(ruta_del_recuerdo(suyo))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn guardar(&self, suyo: &Path) -> std::io::Result<()> {
        let b = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        disco::escribir_atomico(&ruta_del_recuerdo(suyo), &b)
    }
}

/// **Olvida lo sabido de iCloud** (otra cuenta, o lo borro la persona): la
/// ronda siguiente compara de nuevo. No toca ningun chat.
pub fn olvidar(sincro: &Path) {
    let _ = std::fs::remove_dir_all(carpeta(sincro));
}

/// Como acabo una ronda.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ronda {
    /// Chats con algo nuevo de otro aparato.
    pub traidos: usize,
    /// Chats de los que se subio algo.
    pub subidos: usize,
    /// Chats que quedan para la siguiente.
    pub quedan: usize,
    pub fallo: Option<FalloArmario>,
    /// Un chat compartido de otra persona se borro aqui: toca salir de el.
    pub me_voy: bool,
    /// Un chat compartido propio quedo borrado en todos mis aparatos.
    pub enterrado: bool,
}

/// Lo que va diciendo una ronda; `false` la para en el siguiente chat.
pub type Avance<'a> = &'a dyn Fn(usize, usize) -> bool;

/// Suelta el cerrojo de la carpeta al acabar.
struct Ocupado<'a, D: Disco + ?Sized>(&'a D);

impl<D: Disco + ?Sized> Drop for Ocupado<'_, D> {
    fn drop(&mut self) {
        protocolo::soltar(self.0);
    }
}

/// **Una ronda**: con `mirar`, pregunta que cambio en iCloud; baja eso, y sube
/// lo que aqui cambio desde la ronda anterior. Lo que no cambio no se lee: lo
/// dice el diario.
pub fn ronda<D: Disco + ?Sized>(
    d: &D,
    armario: &dyn Armario,
    cabezas: &Cabezas,
    retencion: &dyn Retencion,
    ahora: i64,
    mirar: bool,
    avance: Avance<'_>,
) -> std::io::Result<Ronda> {
    let todo = Ambito {
        carpeta: carpeta(&d.sincro()),
        solo: None,
        ajeno: false,
        fuera: &HashSet::new(),
    };
    ronda_de(d, armario, &todo, cabezas, retencion, ahora, mirar, avance)
}

/// [`ronda`] de lo que diga `que`.
#[allow(clippy::too_many_arguments)]
pub fn ronda_de<D: Disco + ?Sized>(
    d: &D,
    armario: &dyn Armario,
    que: &Ambito<'_>,
    cabezas: &Cabezas,
    retencion: &dyn Retencion,
    ahora: i64,
    mirar: bool,
    avance: Avance<'_>,
) -> std::io::Result<Ronda> {
    let sincro = d.sincro();
    let suyo = que.carpeta.clone();
    // Lo de este ambito: nunca la conversacion general por una zona de otro.
    let toca = |chat: &str| match que.solo {
        Some(s) => chat == s && chat != GENERAL,
        None => !chat.is_empty(),
    };
    let tmp = suyo.join("tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut rec = Recuerdo::leer(&suyo);
    let mut inf = Ronda::default();
    let de = |chat: &str| EnICloud::nuevo(armario, cabezas, &tmp, chat);

    if let Some(chat) = que.solo.filter(|_| que.ajeno)
        && rec.vistos.contains_key(chat)
        && !d.archivado(chat)
        && !d.chats()?.iter().any(|c| c.id == chat)
    {
        inf.me_voy = true;
        return Ok(inf);
    }

    let mut enterrados: Vec<(String, LapidaDeChat)> = Vec::new();
    if mirar || rec.marca.is_empty() {
        match armario.novedades(&rec.marca) {
            Ok(n) => {
                let cabezas: Vec<Cabeza> = n
                    .cabezas
                    .iter()
                    .filter_map(|t| serde_json::from_str(t).ok())
                    .filter(|c: &Cabeza| toca(&c.chat))
                    .collect();
                if let Some(chat) = que.solo {
                    for a in n.cabezas.iter().filter_map(|t| serde_json::from_str(t).ok()) {
                        admitir(d, chat, &a, ahora)?;
                    }
                }
                if n.desde_cero && !rec.marca.is_empty() {
                    // iCloud se vacio (la persona borro lo de la app): lo que
                    // ya no esta se vuelve a comparar y a subir.
                    let hay: HashSet<&str> = cabezas.iter().map(|c| c.chat.as_str()).collect();
                    for c in rec.vistos.keys().cloned().collect::<Vec<_>>() {
                        if !hay.contains(c.as_str()) {
                            EstadoDeChat::olvidar(&suyo, &c);
                            rec.vistos.remove(&c);
                        }
                    }
                }
                for c in cabezas {
                    let mia = EstadoDeChat::leer(&suyo, &c.chat).revision;
                    // Desde cero puede ir por menos que lo de aqui.
                    if mia == c.revision || (mia > c.revision && !n.desde_cero) {
                        continue;
                    }
                    match c.borrado {
                        Some(_) if que.ajeno => {
                            inf.fallo = Some(FalloArmario::Cerrado);
                            return Ok(inf);
                        }
                        Some(l) => enterrados.push((c.chat, l)),
                        None => {
                            rec.por_bajar.insert(c.chat);
                        }
                    }
                }
                rec.marca = n.marca;
            }
            Err(e) => {
                inf.fallo = Some(e);
                return Ok(inf);
            }
        }
    }

    d.barrer();
    let vista = d.vista_del_diario(rec.vistos.values().copied().min().unwrap_or(0));
    if rec.libro != vista.libro {
        rec.libro = vista.libro.clone();
        rec.vistos.clear();
    }

    // Lo que otro aparato borro entero.
    for (chat, l) in enterrados {
        rec.por_bajar.remove(&chat);
        if d.archivado(&chat) || !d.chats()?.iter().any(|c| c.id == chat) {
            EstadoDeChat::olvidar(&suyo, &chat);
            rec.vistos.remove(&chat);
            continue;
        }
        let est = EstadoDeChat::leer(&suyo, &chat);
        let op = opciones(ahora, retencion, false);
        let igual = borrados::intacto(d, &chat, &l, None)
            || (est.revision > 0 && vuelta::nada_que_subir(d, &chat, &est, &op).unwrap_or(false));
        EstadoDeChat::olvidar(&suyo, &chat);
        rec.vistos.remove(&chat);
        if igual && chat != GENERAL {
            if !protocolo::ocupar(d) {
                // Se esta sincronizando por la red: se mira en la siguiente.
                rec.marca.clear();
                inf.quedan += 1;
                continue;
            }
            let _o = Ocupado(d);
            d.borrar_chat(&chat, "icloud", l.cuando, &l.aparato)?;
            disco::anotar_lapida_entera_en(&sincro, &l)?;
            inf.traidos += 1;
            inf.enterrado = que.solo.is_some();
        }
        // Si aqui se toco despues, manda: vuelve a subir entero.
    }

    let mut chats = d.chats()?;
    let vivos: HashSet<String> = chats.iter().map(|c| c.id.clone()).collect();

    // Lo que se borro entero aqui.
    let lapidas = d.lapidas();
    for chat in rec.vistos.keys().cloned().collect::<Vec<_>>() {
        if vivos.contains(&chat) || d.archivado(&chat) {
            continue;
        }
        let Some(l) = lapidas.iter().find(|l| l.chat == chat) else {
            continue;
        };
        let est = EstadoDeChat::leer(&suyo, &chat);
        match de(&chat).enterrar(est.revision, l) {
            Ok(()) => {
                inf.subidos += 1;
                inf.enterrado = que.solo.is_some();
            }
            Err(FalloArmario::Conflicto) => {
                // Otro escribio en el despues: sigue vivo, y vuelve.
                borrados::levantar_lapida(d, &chat, true)?;
                rec.por_bajar.insert(chat.clone());
            }
            Err(e) => {
                inf.fallo = Some(e);
                rec.guardar(&suyo)?;
                return Ok(inf);
            }
        }
        EstadoDeChat::olvidar(&suyo, &chat);
        rec.vistos.remove(&chat);
    }
    rec.guardar(&suyo)?;

    // Primero lo tocado hace menos; lo que aun no esta aqui, al final.
    chats.sort_by_key(|c| std::cmp::Reverse(c.tocado));
    let mut cola: Vec<String> = chats
        .into_iter()
        .map(|c| c.id)
        .filter(|c| {
            !d.archivado(c)
                && toca(c)
                && !que.fuera.contains(c)
                && (rec.por_bajar.contains(c)
                    || rec.vistos.get(c).is_none_or(|n| vista.cambio(c, *n))
                    || que.solo.is_some() && otras_personas(d, &suyo, c))
        })
        .collect();
    cola.extend(
        rec.por_bajar
            .iter()
            .filter(|c| !vivos.contains(*c) && !d.archivado(c) && !que.fuera.contains(*c))
            .cloned(),
    );
    let total = cola.len();
    for (i, chat) in cola.iter().enumerate() {
        if !avance(i, total) {
            inf.quedan += total - i;
            break;
        }
        let baja = rec.por_bajar.contains(chat);
        // Lo que escribe aqui no se cruza con una vuelta por la red local.
        let _o = if baja {
            if !protocolo::ocupar(d) {
                inf.quedan += 1;
                continue;
            }
            Some(Ocupado(d))
        } else {
            None
        };
        // Un aparato lo borro y otro lo sigue usando: vive.
        if !vivos.contains(chat) && lapidas.iter().any(|l| l.chat == *chat) {
            borrados::levantar_lapida(d, chat, true)?;
        }
        let t = de(chat);
        let nube = Nube {
            direccion: "icloud:".into(),
            llave: String::new(),
            t: &t,
        };
        match vuelta::vuelta_con_estado(d, &nube, chat, &opciones(ahora, retencion, baja), &suyo) {
            Ok(x) => {
                inf.traidos += usize::from(x.bajados > 0);
                inf.subidos += usize::from(x.subido);
                rec.por_bajar.remove(chat);
                rec.vistos.insert(chat.clone(), vista.ultimo);
                rec.guardar(&suyo)?;
            }
            Err(e) => {
                inf.quedan += 1;
                let f = t.fallo().unwrap_or_else(|| FalloArmario::Otro(e.to_string()));
                let seguir = matches!(f, FalloArmario::Otro(_) | FalloArmario::Conflicto)
                    && !matches!(e, FalloNube::Red(_));
                inf.fallo = Some(f);
                // Uno que no sale no para a los demas; sin red o sin sitio, si.
                if !seguir {
                    inf.quedan += total - i - 1;
                    break;
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(inf)
}

/// Si la lista de personas de `chat` cambio desde la ultima vuelta (el diario
/// solo habla de lo de dentro del chat).
fn otras_personas<D: Disco + ?Sized>(d: &D, suyo: &Path, chat: &str) -> bool {
    vuelta::compartido_de(d, chat).map(|c| vuelta::resumen_de_compartido(&c))
        != EstadoDeChat::leer(suyo, chat).compartido
}

fn opciones(ahora: i64, retencion: &dyn Retencion, bajar: bool) -> Opciones<'_> {
    Opciones {
        deltas: true,
        ahora,
        retencion,
        bajar,
        avisos: true,
    }
}
