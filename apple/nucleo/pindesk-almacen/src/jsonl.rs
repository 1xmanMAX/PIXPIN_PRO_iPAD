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
//!   cambia, se vuelve a leer. Una transaccion no se fia de la firma: lee los
//!   bytes siempre, y si son los de la ultima vez se ahorra entenderlos.
//! - **En su sitio** (paso 8, fase A): si solo cambian mensajes que ya
//!   estaban y se anaden nuevos, solo se rehacen esas lineas. El fichero
//!   queda byte a byte igual que por el camino entero.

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
    pub lineas: Arc<Vec<Arc<str>>>,
    /// Las lineas ilegibles con la clave del mensaje que tenian delante
    /// (`None`: al principio).
    pub ilegibles: Arc<Vec<(Option<String>, String)>>,
    pub indice: IndicePorUid,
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
                    lineas.push(l.into());
                }
                None => ilegibles.push((ancla.clone(), l.to_string())),
            }
        }
        Contenido::nuevo(mensajes, lineas, ilegibles)
    }

    pub fn nuevo(
        mensajes: Vec<Mensaje>,
        lineas: Vec<Arc<str>>,
        ilegibles: Vec<(Option<String>, String)>,
    ) -> Contenido {
        Contenido {
            indice: IndicePorUid::de(&mensajes),
            mensajes: Arc::new(mensajes),
            lineas: Arc::new(lineas),
            ilegibles: Arc::new(ilegibles),
        }
    }

    /// El primero con ese codigo unico, con su linea.
    pub fn por_uid(&self, uid: &str) -> Option<(&Mensaje, &Arc<str>)> {
        let i = self.indice.donde(uid)?;
        Some((&self.mensajes[i], &self.lineas[i]))
    }

    /// El texto del cuaderno: cada mensaje con su linea (la guardada si no
    /// cambio) y las ilegibles tras su ancla (o al final si ya no esta).
    pub fn a_texto(&self) -> String {
        if self.ilegibles.is_empty() {
            let largo = self.lineas.iter().map(|l| l.len() + 1).sum();
            let mut salida = String::with_capacity(largo);
            for l in self.lineas.iter() {
                salida.push_str(l);
                salida.push('\n');
            }
            return salida;
        }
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

    /// Con lo que dejo una transaccion: la linea guardada de los que no
    /// cambiaron, la nueva de los demas.
    pub fn con(&self, mensajes: Arc<Vec<Mensaje>>, en_su_sitio: Option<EnSuSitio>) -> Contenido {
        let Some(e) = en_su_sitio else {
            return self.con_todo(mensajes);
        };
        let mut lineas = (*self.lineas).clone();
        for i in &e.cambiadas {
            let nueva = codec::linea_de(&mensajes[*i]);
            if nueva != codec::linea_de(&self.mensajes[*i]) {
                lineas[*i] = nueva.into();
            }
        }
        lineas.extend(
            mensajes[e.desde..]
                .iter()
                .map(|m| Arc::from(codec::linea_de(m))),
        );
        Contenido {
            mensajes,
            lineas: Arc::new(lineas),
            ilegibles: self.ilegibles.clone(),
            indice: e.indice,
        }
    }

    /// El camino entero: por codigo unico, con repetidos y en otro orden.
    fn con_todo(&self, nuevos: Arc<Vec<Mensaje>>) -> Contenido {
        let mut viejas: HashMap<String, Vec<(&Arc<str>, String)>> = HashMap::new();
        for (m, l) in self.mensajes.iter().zip(self.lineas.iter()) {
            viejas
                .entry(m.codigo_unico())
                .or_default()
                .push((l, codec::linea_de(m)));
        }
        let lineas = nuevos
            .iter()
            .map(|m| {
                let nueva = codec::linea_de(m);
                viejas
                    .get(&m.codigo_unico())
                    .and_then(|v| v.iter().find(|(_, s)| *s == nueva))
                    .map_or_else(|| Arc::from(nueva.as_str()), |(l, _)| Arc::clone(l))
            })
            .collect();
        Contenido {
            indice: IndicePorUid::de(&nuevos),
            mensajes: nuevos,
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
    Ok(leer_crudo(ruta)?.map(|b| Contenido::de_texto(&String::from_utf8_lossy(&b))))
}

fn leer_crudo(ruta: &Path) -> R<Option<Vec<u8>>> {
    match std::fs::read(ruta) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ErrorDeAlmacen(format!(
            "No se pudo leer {}: no se escribe encima ({e})",
            ruta.display()
        ))),
    }
}

struct EnCache {
    firma: u64,
    /// El resumen de los bytes que dan justo este contenido (`None`: lo que
    /// hay en el fichero podria leerse de otra manera).
    bytes: Option<Bytes>,
    contenido: Contenido,
    resumenes: Option<Arc<BTreeMap<String, String>>>,
}

/// Un resumen de los bytes de un cuaderno que se puede seguir con lo que se
/// anade al final. Solo en memoria.
#[derive(Clone)]
struct Bytes {
    largo: usize,
    resumen: std::collections::hash_map::DefaultHasher,
    con_salto: bool,
}

impl Bytes {
    fn de(b: &[u8]) -> Bytes {
        Bytes {
            largo: 0,
            resumen: Default::default(),
            con_salto: true,
        }
        .mas(b)
    }

    fn mas(mut self, b: &[u8]) -> Bytes {
        use std::hash::Hasher;
        self.largo += b.len();
        self.resumen.write(b);
        if let Some(u) = b.last() {
            self.con_salto = *u == b'\n';
        }
        self
    }

    fn son(&self, otros: &Bytes) -> bool {
        use std::hash::Hasher;
        self.largo == otros.largo && self.resumen.finish() == otros.resumen.finish()
    }
}

/// Si lo que se acaba de escribir se volveria a leer tal cual (`comoSeLee`
/// de Android): un mensaje con una clave repetida no siempre.
fn se_lee_igual(m: &Mensaje) -> bool {
    let l = codec::linea_de(m);
    codec::mensaje_de(&l).is_some_and(|x| codec::linea_de(&x) == l)
}

/// Cuanto se lee de una vez del final de un cuaderno.
const TROZO_DEL_FINAL: u64 = 64 * 1024;

/// Los ultimos `cuantos` de un cuaderno sin leerlo entero.
fn final_de(ruta: &Path, cuantos: usize) -> R<Vec<Mensaje>> {
    use std::io::{Read, Seek, SeekFrom};
    let no = |e: std::io::Error| ErrorDeAlmacen(format!("No se pudo leer {}: {e}", ruta.display()));
    let mut f = match std::fs::File::open(ruta) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(no(e)),
    };
    let mut desde = f.metadata().map_err(no)?.len();
    let mut cola: Vec<u8> = Vec::new();
    let mut trozo = TROZO_DEL_FINAL;
    loop {
        let n = trozo.min(desde);
        desde -= n;
        let mut b = vec![0; n as usize];
        f.seek(SeekFrom::Start(desde)).map_err(no)?;
        f.read_exact(&mut b).map_err(no)?;
        b.extend_from_slice(&cola);
        cola = b;
        // La primera linea puede estar a medias: solo cuenta desde un salto.
        let enteras = match desde {
            0 => Some(0),
            _ => cola.iter().position(|c| *c == b'\n').map(|i| i + 1),
        };
        if let Some(i) = enteras {
            let mut l: Vec<Mensaje> = String::from_utf8_lossy(&cola[i..])
                .lines()
                .rev()
                .filter(|l| !l.trim().is_empty())
                .filter_map(codec::mensaje_de)
                .take(cuantos)
                .collect();
            if l.len() == cuantos || desde == 0 {
                l.reverse();
                return Ok(l);
            }
        }
        trozo *= 4;
    }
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
        // La firma de antes de leer: si cambio mientras, la proxima vez se relee.
        self.releer(chat, &ruta, firma)
    }

    /// Lo que hay en el fichero ahora. Entenderlo solo cuesta si los bytes no
    /// son los de la ultima vez.
    fn releer(&self, chat: &str, ruta: &Path, firma: u64) -> R<Contenido> {
        let crudo = leer_crudo(ruta)?.unwrap_or_default();
        let bytes = Bytes::de(&crudo);
        {
            let mut cache = self.cache();
            if let Some(c) = cache.get_mut(chat)
                && c.bytes.as_ref().is_some_and(|b| b.son(&bytes))
            {
                c.firma = firma;
                return Ok(c.contenido.clone());
            }
        }
        let contenido = Contenido::de_texto(&String::from_utf8_lossy(&crudo));
        self.cache().insert(
            chat.to_string(),
            EnCache {
                firma,
                bytes: Some(bytes),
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

    /// Lleva al disco el contenido nuevo de un chat y da los bytes con que
    /// quedo. Quien llama tiene el cerrojo del cuaderno.
    fn escribir(
        &self,
        chat: &str,
        antes: Option<Bytes>,
        nuevo: &Contenido,
        ops: &[Op],
        espera: Espera,
    ) -> R<Option<Bytes>> {
        let dir = carpeta(&self.raiz, chat);
        std::fs::create_dir_all(&dir)?;
        let ruta = dir.join("guardados.jsonl");
        let bytes = if ops.iter().all(|o| matches!(o, Op::Anadir(_))) {
            let mut texto = String::new();
            for o in ops {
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
            antes.map(|b| {
                // `duradero::anadir` cierra antes una linea a medias.
                let b = if b.con_salto { b } else { b.mas(b"\n") };
                b.mas(texto.as_bytes())
            })
        } else {
            let texto = nuevo.a_texto();
            pindesk_sistema::duradero::escribir(&ruta, texto.as_bytes())?;
            // Las ilegibles que perdieron su ancla cambian de sitio al leer.
            nuevo
                .ilegibles
                .is_empty()
                .then(|| Bytes::de(texto.as_bytes()))
        };
        cuaderno::apuntar_en_el_diario(&dir);
        Ok(bytes)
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
        let (hecho, cambios) = self.transaccion_con_cambios(chat, espera, bloque)?;
        // (Mesa v3) Los archivos siguen a las filas que los enlazan. Con el
        // cerrojo ya suelto.
        if !cambios.is_empty() {
            pindesk_proyecto::vista::tras_escribir(&self.raiz, chat, &cambios);
        }
        Ok(hecho)
    }

    #[allow(clippy::type_complexity)]
    fn transaccion_con_cambios(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<(Option<(u64, u64, Vec<Op>)>, Vec<Cambio>)> {
        let _cerrojo = cuaderno::cerrojo();
        let ruta = self.ruta(chat);
        // Lo ultimo, aunque lo escribiera otro: se relee con el cerrojo.
        let firma_antes = firma_de(&ruta);
        let antes = self.releer(chat, &ruta, firma_antes)?;
        let mut t = Transaccion::con_indice(chat, antes.mensajes.clone(), antes.indice.clone());
        bloque(&mut t)?;
        if t.ops().is_empty() {
            return Ok((None, Vec::new()));
        }
        let uids = t.uids_tocados();
        let (mensajes, ops, en_su_sitio) = t.en_partes();
        // Lo tocado: por posiciones o, si no, por su codigo.
        let (tocados, nuevos): (Vec<&Mensaje>, Vec<&Mensaje>) = match &en_su_sitio {
            Some(e) => (
                e.cambiadas.iter().map(|i| &antes.mensajes[*i]).collect(),
                e.cambiadas
                    .iter()
                    .map(|i| &mensajes[*i])
                    .chain(&mensajes[e.desde..])
                    .collect(),
            ),
            None => {
                let toca =
                    |m: &&Mensaje| uids.as_ref().is_none_or(|t| t.contains(&m.codigo_unico()));
                (
                    antes.mensajes.iter().filter(toca).collect(),
                    mensajes.iter().filter(toca).collect(),
                )
            }
        };
        let cambios = cambios_de(&tocados, &nuevos);
        let se_lee_igual = nuevos.iter().all(|m| se_lee_igual(m));
        let bytes_antes = self
            .cache()
            .get(chat)
            .and_then(|c| c.bytes.clone())
            .filter(|_| se_lee_igual);
        let nuevo = antes.con(mensajes, en_su_sitio);
        match self.escribir(chat, bytes_antes, &nuevo, &ops, espera) {
            Ok(bytes) => {
                let firma = firma_de(&ruta);
                self.cache().insert(
                    chat.to_string(),
                    EnCache {
                        firma,
                        bytes: bytes.filter(|_| se_lee_igual),
                        contenido: nuevo,
                        resumenes: None,
                    },
                );
                self.avisos.avisar([chat.to_string()].into(), uids);
                Ok((Some((firma_antes, firma, ops)), cambios))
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

    /// Sin cargar el chat: lo recordado, o solo el final del fichero.
    fn final_del_chat(&self, chat: &str, cuantos: usize) -> R<Vec<Mensaje>> {
        let ruta = self.ruta(chat);
        let firma = firma_de(&ruta);
        if let Some(c) = self.cache().get(chat).filter(|c| c.firma == firma) {
            let l = &c.contenido.mensajes;
            return Ok(l[l.len().saturating_sub(cuantos)..].to_vec());
        }
        final_de(&ruta, cuantos)
    }

    fn por_uid(&self, chat: &str, uid: &str) -> R<Option<Mensaje>> {
        Ok(self.contenido(chat)?.por_uid(uid).map(|(m, _)| m.clone()))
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
/// Un mensaje antes y despues de una escritura.
type Cambio = (Option<Mensaje>, Option<Mensaje>);

/// De lo tocado, lo que importa a los archivos que enlaza la Mesa: filas con
/// enlaces, bases que se van y mensajes que cambian de archivo. Casi siempre
/// nada (una celda, un mensaje de texto).
fn cambios_de(antes: &[&Mensaje], despues: &[&Mensaje]) -> Vec<Cambio> {
    let importa = |m: &&&Mensaje| {
        m.ruta.is_some() || m.texto.contains("\"m\"") || m.texto.contains("\"basedatos\"")
    };
    let por_uid = |l: &[&Mensaje]| -> BTreeMap<String, Mensaje> {
        l.iter()
            .filter(importa)
            .map(|m| (m.codigo_unico(), (*m).clone()))
            .collect()
    };
    let (mut a, mut d) = (por_uid(antes), por_uid(despues));
    // Lo que queda sin enlaces ni archivo sigue estando: no es un borrado.
    for m in despues {
        let u = m.codigo_unico();
        if a.contains_key(&u) && !d.contains_key(&u) {
            d.insert(u, (*m).clone());
        }
    }
    let claves: BTreeSet<String> = a.keys().chain(d.keys()).cloned().collect();
    claves
        .into_iter()
        .map(|u| (a.remove(&u), d.remove(&u)))
        .filter(|(a, d)| match (a, d) {
            (Some(a), Some(d)) => a.texto != d.texto || a.ruta != d.ruta,
            // Un archivo suelto que llega o se va no toca ninguna fila.
            (x, y) => [x, y].into_iter().flatten().any(|m| m.texto.contains('"')),
        })
        .collect()
}
