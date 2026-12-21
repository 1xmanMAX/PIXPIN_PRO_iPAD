//! **El almacen de siempre: un `guardados.jsonl` por chat** (`AlmacenJsonl.kt`
//! adaptado al PC: `<raiz>/proyectos/<ficha>/guardados.jsonl`).
//!
//! - Escribe con el cerrojo de `pindesk_proyecto::cuaderno` (el mismo que
//!   usan los demas que aun escriben el cuaderno a mano: nadie pisa a
//!   nadie) y con `pindesk_sistema::duradero` (temporal, `fsync`, renombrar;
//!   las altas, una linea al final con el `fsync` agrupado).
//! - Cada transaccion **relee el cuaderno** con el cerrojo puesto: ve lo
//!   ultimo aunque lo escribiera otro.
//! - **N1**: un cuaderno que existe y no se deja leer es un error, nunca una
//!   lista vacia con la que reescribirlo.
//! - Las lineas ilegibles se conservan tras el mensaje que tenian delante, y
//!   un mensaje que no cambio se reescribe con **su linea original**.
//! - Cache por chat con la firma del fichero (largo y fecha): si otro lo
//!   cambia, se vuelve a leer.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pindesk_proyecto::almacen::{Indice, carpeta};
use pindesk_proyecto::cuaderno;

use crate::codec;
use crate::contrato::*;
use crate::resumen::Resumidor;

/// Lo leido de un cuaderno.
#[derive(Debug, Clone, Default)]
pub struct Contenido {
    pub mensajes: Arc<Vec<Mensaje>>,
    /// La linea guardada de cada mensaje (mismo indice).
    pub lineas: Arc<Vec<String>>,
    /// Las lineas ilegibles con la clave del mensaje que tenian delante
    /// (`None`: al principio).
    pub ilegibles: Arc<Vec<(Option<String>, String)>>,
}

impl Contenido {
    /// Lee el texto de un cuaderno.
    pub fn de_texto(texto: &str) -> Contenido {
        let mut mensajes = Vec::new();
        let mut lineas = Vec::new();
        let mut ilegibles = Vec::new();
        let mut ancla: Option<String> = None;
        for l in texto.lines() {
            if l.trim().is_empty() {
                continue;
            }
            match codec::mensaje_de(l) {
                Some(m) => {
                    ancla = Some(m.codigo_unico());
                    mensajes.push(m);
                    lineas.push(l.to_string());
                }
                None => ilegibles.push((ancla.clone(), l.to_string())),
            }
        }
        Contenido {
            mensajes: Arc::new(mensajes),
            lineas: Arc::new(lineas),
            ilegibles: Arc::new(ilegibles),
        }
    }

    /// El texto del cuaderno: cada mensaje con su linea (la guardada si no
    /// cambio) y las ilegibles tras su ancla (o al final si ya no esta).
    pub fn a_texto(&self) -> String {
        let mut por_ancla: HashMap<Option<String>, Vec<&str>> = HashMap::new();
        let claves: BTreeSet<String> = self.mensajes.iter().map(Mensaje::codigo_unico).collect();
        let mut huerfanas = Vec::new();
        for (a, l) in self.ilegibles.iter() {
            match a {
                Some(c) if !claves.contains(c) => huerfanas.push(l.as_str()),
                _ => por_ancla.entry(a.clone()).or_default().push(l),
            }
        }
        let mut salida = String::new();
        let mut poner = |salida: &mut String, a: Option<String>| {
            if let Some(v) = por_ancla.remove(&a) {
                for l in v {
                    salida.push_str(l);
                    salida.push('\n');
                }
            }
        };
        poner(&mut salida, None);
        for (m, l) in self.mensajes.iter().zip(self.lineas.iter()) {
            salida.push_str(l);
            salida.push('\n');
            poner(&mut salida, Some(m.codigo_unico()));
        }
        for l in huerfanas {
            salida.push_str(l);
            salida.push('\n');
        }
        salida
    }

    /// Con los mensajes de una transaccion: la linea guardada de los que no
    /// cambiaron, la nueva de los demas.
    pub fn con(&self, nuevos: Vec<Mensaje>) -> Contenido {
        let mut viejas: HashMap<String, Vec<(&str, String)>> = HashMap::new();
        for (m, l) in self.mensajes.iter().zip(self.lineas.iter()) {
            viejas
                .entry(m.codigo_unico())
                .or_default()
                .push((l.as_str(), codec::linea_de(m)));
        }
        let lineas = nuevos
            .iter()
            .map(|m| {
                let nueva = codec::linea_de(m);
                viejas
                    .get(&m.codigo_unico())
                    .and_then(|v| v.iter().find(|(_, s)| *s == nueva))
                    .map_or(nueva.clone(), |(l, _)| l.to_string())
            })
            .collect();
        Contenido {
            mensajes: Arc::new(nuevos),
            lineas: Arc::new(lineas),
            ilegibles: self.ilegibles.clone(),
        }
    }
}

/// La firma barata de un fichero: largo, fecha y los ultimos 4 KB (como
/// la huella de las generaciones de Android: ni una reescritura del mismo
/// largo en el mismo instante de la fecha casa). 0 si no existe.
pub fn firma_de(ruta: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    use std::io::{Read, Seek, SeekFrom};
    let Ok(meta) = std::fs::metadata(ruta) else {
        return 0;
    };
    let mut h = Fnv::default();
    meta.len().hash(&mut h);
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .hash(&mut h);
    if let Ok(mut f) = std::fs::File::open(ruta) {
        let desde = meta.len().saturating_sub(4096);
        let mut cola = Vec::with_capacity(4096);
        if f.seek(SeekFrom::Start(desde)).is_ok() && f.take(4096).read_to_end(&mut cola).is_ok() {
            cola.hash(&mut h);
        }
    }
    h.finish() | 1
}

/// FNV-1a de 64 bits: estable entre versiones (la firma se guarda en la
/// base), a diferencia del `DefaultHasher`.
pub struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Lee un cuaderno: `Ok(None)` si no existe, error si no se deja leer (N1).
pub fn leer_cuaderno(ruta: &Path) -> R<Option<Contenido>> {
    match std::fs::read(ruta) {
        Ok(b) => Ok(Some(Contenido::de_texto(&String::from_utf8_lossy(&b)))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ErrorDeAlmacen(format!(
            "No se pudo leer {}: no se escribe encima ({e})",
            ruta.display()
        ))),
    }
}

struct EnCache {
    firma: u64,
    contenido: Contenido,
    resumenes: Option<Arc<BTreeMap<String, String>>>,
}

/// El almacen JSONL de una raiz de PinDesk.
pub struct AlmacenJsonl {
    raiz: PathBuf,
    resumidor: Resumidor,
    cache: Mutex<HashMap<String, EnCache>>,
    avisos: Avisos,
}

impl AlmacenJsonl {
    pub fn new(raiz: &Path, resumidor: Resumidor) -> AlmacenJsonl {
        AlmacenJsonl {
            raiz: raiz.to_path_buf(),
            resumidor,
            cache: Mutex::new(HashMap::new()),
            avisos: Avisos::default(),
        }
    }

    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    pub fn resumidor(&self) -> &Resumidor {
        &self.resumidor
    }

    /// El cuaderno de un chat.
    pub fn ruta(&self, chat: &str) -> PathBuf {
        carpeta(&self.raiz, chat).join("guardados.jsonl")
    }

    /// Lo leido de un chat (de la cache si el fichero no cambio).
    pub fn contenido(&self, chat: &str) -> R<Contenido> {
        let ruta = self.ruta(chat);
        let firma = firma_de(&ruta);
        if let Some(c) = self.cache().get(chat).filter(|c| c.firma == firma) {
            return Ok(c.contenido.clone());
        }
        let contenido = leer_cuaderno(&ruta)?.unwrap_or_default();
        // La firma de antes de leer: si cambio mientras, la proxima vez se relee.
        self.cache().insert(
            chat.to_string(),
            EnCache {
                firma,
                contenido: contenido.clone(),
                resumenes: None,
            },
        );
        Ok(contenido)
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, EnCache>> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Las fichas de la lista (los chats), en su orden.
    pub fn fichas(&self) -> Vec<String> {
        Indice::leer(&self.raiz)
            .proyectos
            .iter()
            .map(|f| f.id.clone())
            .collect()
    }

    /// Lleva al disco el contenido nuevo de un chat. Quien llama tiene el
    /// cerrojo del cuaderno.
    fn escribir(
        &self,
        chat: &str,
        antes: &Contenido,
        t: Transaccion,
        espera: Espera,
    ) -> R<Contenido> {
        let dir = carpeta(&self.raiz, chat);
        std::fs::create_dir_all(&dir)?;
        let ruta = dir.join("guardados.jsonl");
        let solo_altas = t.solo_altas();
        let (_, mensajes, ops) = t.en_partes();
        let nuevo = antes.con(mensajes);
        if solo_altas {
            let mut texto = String::new();
            for o in &ops {
                if let Op::Anadir(l) = o {
                    for m in l {
                        texto.push_str(&codec::linea_de(m));
                        texto.push('\n');
                    }
                }
            }
            pindesk_sistema::duradero::anadir(&ruta, texto.as_bytes())?;
            if espera == Espera::Duradera {
                pindesk_sistema::duradero::bajar_lo_pendiente();
            }
        } else {
            pindesk_sistema::duradero::escribir(&ruta, nuevo.a_texto().as_bytes())?;
        }
        cuaderno::apuntar_en_el_diario(&dir);
        Ok(nuevo)
    }

    /// [`AlmacenDeMensajes::transaccion_dyn`] que devuelve, si cambio algo,
    /// la firma del cuaderno de justo antes y de justo despues y lo que se
    /// hizo, **tomadas con el cerrojo puesto** (la cadena de generaciones de
    /// la migracion: nadie escribe entre medias).
    pub fn transaccion_con_firmas(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<Option<(u64, u64, Vec<Op>)>> {
        let _cerrojo = cuaderno::cerrojo();
        let ruta = self.ruta(chat);
        // Lo ultimo, aunque lo escribiera otro: se relee con el cerrojo.
        let antes = leer_cuaderno(&ruta)?.unwrap_or_default();
        let mut t = Transaccion::nueva(chat, (*antes.mensajes).clone());
        bloque(&mut t)?;
        if t.ops().is_empty() {
            return Ok(None);
        }
        let uids = t.uids_tocados();
        let firma_antes = firma_de(&ruta);
        let ops = t.ops().to_vec();
        match self.escribir(chat, &antes, t, espera) {
            Ok(nuevo) => {
                self.cache().insert(
                    chat.to_string(),
                    EnCache {
                        firma: firma_de(&ruta),
                        contenido: nuevo,
                        resumenes: None,
                    },
                );
                self.avisos.avisar([chat.to_string()].into(), uids);
                Ok(Some((firma_antes, firma_de(&ruta), ops)))
            }
            Err(e) => {
                self.cache().remove(chat);
                Err(e)
            }
        }
    }

    /// El texto de cada mensaje con su linea, para importar a la sombra.
    pub fn lineas_de(&self, chat: &str) -> R<Contenido> {
        self.contenido(chat)
    }
}

impl AlmacenDeMensajes for AlmacenJsonl {
    fn chats(&self) -> R<Vec<ResumenDeChat>> {
        let mut salida = Vec::new();
        for chat in self.fichas() {
            let c = self.contenido(&chat)?;
            salida.push(ResumenDeChat {
                mensajes: c.mensajes.len(),
                ultimo: c.mensajes.iter().map(|m| m.cuando).max().unwrap_or(0),
                mayor_numero: c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0),
                chat,
            });
        }
        Ok(salida)
    }

    fn del_chat(&self, chat: &str) -> R<Arc<Vec<Mensaje>>> {
        Ok(self.contenido(chat)?.mensajes)
    }

    fn buscar(
        &self,
        consulta: &str,
        chat: Option<&str>,
        limite: usize,
    ) -> R<Vec<(String, Mensaje)>> {
        let buscadas = codec::palabras(consulta);
        if buscadas.is_empty() {
            return Ok(Vec::new());
        }
        let chats = match chat {
            Some(c) => vec![c.to_string()],
            None => self.fichas(),
        };
        let mut salida = Vec::new();
        for c in chats {
            for m in self.del_chat(&c)?.iter() {
                let t: Vec<String> = codec::texto_buscable(m)
                    .split(' ')
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect();
                if codec::coincide(&t, &buscadas) {
                    salida.push((c.clone(), m.clone()));
                }
            }
        }
        salida.sort_by_key(|(_, m)| std::cmp::Reverse(m.cuando));
        salida.truncate(limite);
        Ok(salida)
    }

    fn resumenes(&self, chat: &str) -> R<BTreeMap<String, String>> {
        let c = self.contenido(chat)?;
        let firma = firma_de(&self.ruta(chat));
        if let Some(r) = self
            .cache()
            .get(chat)
            .filter(|e| e.firma == firma)
            .and_then(|e| e.resumenes.clone())
        {
            return Ok((*r).clone());
        }
        let mut r = BTreeMap::new();
        for (m, l) in c.mensajes.iter().zip(c.lineas.iter()) {
            let k = m.codigo_unico();
            r.entry(k).or_insert_with(|| (self.resumidor)(chat, l));
        }
        if let Some(e) = self.cache().get_mut(chat).filter(|e| e.firma == firma) {
            e.resumenes = Some(Arc::new(r.clone()));
        }
        Ok(r)
    }

    fn transaccion_dyn(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<()> {
        self.transaccion_con_firmas(chat, espera, bloque)
            .map(|_| ())
    }

    fn exportar_jsonl(&self, chat: &str, salida: &mut dyn Write) -> R<usize> {
        let c = self.contenido(chat)?;
        salida.write_all(c.a_texto().as_bytes())?;
        Ok(c.mensajes.len())
    }

    fn vaciar(&self) -> R<()> {
        pindesk_sistema::duradero::bajar_lo_pendiente();
        Ok(())
    }

    fn version(&self) -> u64 {
        self.avisos.version()
    }

    fn cambios_desde(&self, version: u64) -> Vec<CambioEnChats> {
        self.avisos.desde(version)
    }

    fn firma(&self, chat: &str) -> u64 {
        firma_de(&self.ruta(chat))
    }

    fn soltar_cache(&self) {
        self.cache().clear();
    }
}
