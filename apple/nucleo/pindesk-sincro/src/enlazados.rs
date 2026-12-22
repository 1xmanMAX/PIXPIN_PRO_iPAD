//! **Nada que enlace una fila viva se destruye** (Mesa v3, decision 4;
//! `ArchivosEnlazados.kt` y `CuidadoDeEnlaces.kt` de Android). La regla es
//! una y se mira en tres momentos:
//!
//! - al borrar un mensaje ([`protegidas`]): su archivo y lo anotado encima
//!   **se quedan en su sitio** si una fila los enlaza;
//! - al destruir algo de la papelera ([`crate::borrados::tirar`], por donde
//!   pasan vaciar, caducar y «para siempre»): lo enlazado vuelve antes a su
//!   sitio;
//! - al escribir una fila, venga de donde venga ([`tras_escribir`]): lo que
//!   enlaza y este en la papelera se rescata, y lo que se quedo sin mensaje
//!   y sin ninguna fila va a la papelera, a la vista.
//!
//! Cuenta como enlazado lo que cita alguna fila de cualquier base de datos,
//! tambien de una en la papelera de bases: por el codigo del mensaje
//! (`{"m":uid}`, tambien lo de la 0.287.0) o por la ruta de la referencia
//! (`"r"`). **Si no se puede leer, cuenta como enlazado**: ante la duda no se
//! borra nada.
//!
//! Aqui se protege por la ruta **como viaja**, no por el fichero: en el PC
//! cada chat tiene su carpeta y la misma ruta puede estar en dos; a lo sumo
//! se protege de mas.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

use pindesk_bases::formato::documento::DocumentoDeRegistros;
use pindesk_bases::json::Json as JsonDeMesa;

use crate::borrados;
use crate::canonico::Json;
use crate::disco::{Disco, GENERAL, PORTATIL};
use crate::kotlin;
use crate::registros;

/// El prefijo del chat de una base de datos (`ChatsDeColeccion.PREFIJO`).
pub const PREFIJO: &str = "col";

/// Si `chat` es el de una base de datos.
pub fn es_chat_de_base(chat: &str) -> bool {
    chat.len() > PREFIJO.len() && chat.starts_with(PREFIJO)
}

/// Una fila (o pagina) de una base, o una linea de su chat que no se deja
/// leer: esa cuenta como que cita todo lo que nombra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilaDeMesa {
    pub chat: String,
    pub uid: String,
    pub texto: String,
    pub ilegible: bool,
}

/// De lo que se pregunto, lo que alguna fila enlaza: el codigo del mensaje y
/// la ruta como viaja, con el chat de una base que lo cita.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vivos {
    pub uids: BTreeMap<String, String>,
    pub rutas: BTreeMap<String, String>,
}

impl Vivos {
    pub fn hay(&self, uid: Option<&str>, rel: Option<&str>) -> bool {
        self.chat_de(uid, rel).is_some()
    }

    /// El chat de la base que cita ese mensaje o esa ruta.
    pub fn chat_de(&self, uid: Option<&str>, rel: Option<&str>) -> Option<&str> {
        uid.and_then(|u| self.uids.get(u))
            .or_else(|| rel.and_then(|r| self.rutas.get(r)))
            .map(String::as_str)
    }

    pub fn es_vacio(&self) -> bool {
        self.uids.is_empty() && self.rutas.is_empty()
    }
}

/// Las filas de todas las bases (`Disco::filas_de_mesa` por defecto).
pub(crate) fn filas_por_mensajes<D: Disco + ?Sized>(d: &D) -> io::Result<Vec<FilaDeMesa>> {
    let mut salida = Vec::new();
    for c in d.chats()? {
        if !es_chat_de_base(&c.id) {
            continue;
        }
        salida.extend(d.mensajes(&c.id)?.iter().filter_map(|m| fila_de(&c.id, m)));
    }
    Ok(salida)
}

/// `m` como fila de la base `chat`, si es un documento de registros.
pub fn fila_de(chat: &str, m: &Json) -> Option<FilaDeMesa> {
    let texto = kotlin::cadena(m, "texto")?;
    registros::es_documento(Some(texto)).then(|| FilaDeMesa {
        chat: chat.to_string(),
        uid: kotlin::unico(m),
        texto: texto.to_string(),
        ilegible: false,
    })
}

/// Lo que cita `f` de lo que se pregunta.
fn cita(
    f: &FilaDeMesa,
    uids: &HashSet<String>,
    rutas: &HashSet<String>,
) -> (Vec<String>, Vec<String>) {
    let como_json = |r: &str| {
        serde_json::to_string(r)
            .map(|t| t[1..t.len() - 1].to_string())
            .unwrap_or_default()
    };
    // En una linea cruda la ruta va escapada dos veces (el documento es una
    // cadena dentro del mensaje).
    let nombra = |t: &str, x: &str| {
        let una = como_json(x);
        t.contains(x) || t.contains(&una) || t.contains(&como_json(&una))
    };
    let u: Vec<&String> = uids.iter().filter(|u| nombra(&f.texto, u)).collect();
    let r: Vec<&String> = rutas.iter().filter(|r| nombra(&f.texto, r)).collect();
    if u.is_empty() && r.is_empty() {
        return Default::default();
    }
    let todo = |l: &[&String]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let Some(doc) = (!f.ilegible)
        .then(|| DocumentoDeRegistros::leer(&f.texto))
        .flatten()
    else {
        return (todo(&u), todo(&r));
    };
    // Un registro suelto que no se entiende tampoco se da por no citado.
    let sueltas = |x: &str| doc.sueltas.iter().any(|l| nombra(&l.linea, x));
    let citados = registros::citas(Some(&f.texto));
    let enlazadas = registros::rutas_de(Some(&f.texto));
    (
        u.into_iter()
            .filter(|x| citados.contains(x) || sueltas(x))
            .cloned()
            .collect(),
        r.into_iter()
            .filter(|x| enlazadas.contains(x) || sueltas(x))
            .cloned()
            .collect(),
    )
}

/// Lo enlazado de `uids` y `rutas`; **`None` si no se pudo leer** (entonces
/// nadie borra). `sin`: filas que no cuentan.
pub fn vivos<D: Disco + ?Sized>(
    d: &D,
    uids: &HashSet<String>,
    rutas: &HashSet<String>,
    sin: &HashSet<String>,
) -> Option<Vivos> {
    let mut v = Vivos::default();
    if uids.is_empty() && rutas.is_empty() {
        return Some(v);
    }
    for f in d.filas_de_mesa().ok()? {
        if !f.ilegible && sin.contains(&f.uid) {
            continue;
        }
        let (u, r) = cita(&f, uids, rutas);
        for x in u {
            v.uids.entry(x).or_insert_with(|| f.chat.clone());
        }
        for x in r {
            v.rutas.entry(x).or_insert_with(|| f.chat.clone());
        }
    }
    Some(v)
}

/// Los nombres de las bases con alguna fila que enlace algo de `uids` o
/// `rutas`.
pub fn nombres_de_bases<D: Disco + ?Sized>(
    d: &D,
    uids: &HashSet<String>,
    rutas: &HashSet<String>,
) -> Vec<String> {
    let mut salida: Vec<String> = Vec::new();
    let mut vistos = HashSet::new();
    let filas = d.filas_de_mesa().unwrap_or_default();
    for f in &filas {
        if vistos.contains(&f.chat) {
            continue;
        }
        let (u, r) = cita(f, uids, rutas);
        if u.is_empty() && r.is_empty() {
            continue;
        }
        vistos.insert(f.chat.clone());
        let nombre = filas
            .iter()
            .filter(|b| b.chat == f.chat)
            .find(|b| DocumentoDeRegistros::tipo_de(Some(&b.texto)).as_deref() == Some("basedatos"))
            .and_then(|b| DocumentoDeRegistros::leer(&b.texto))
            .and_then(|b| texto(&b.cabecera, "nombre").map(str::to_string))
            .unwrap_or_default();
        if !salida.contains(&nombre) {
            salida.push(nombre);
        }
    }
    salida
}

/// El adjunto de `m` (portatil), si es de `guardados/`.
pub(crate) fn adjunto_de(m: &Json) -> Option<String> {
    kotlin::cadena(m, "ruta")
        .and_then(|r| r.strip_prefix(PORTATIL))
        .filter(|r| r.starts_with("guardados/"))
        .map(str::to_string)
}

/// De los mensajes `idos` de `chat` (portatiles), las rutas que se quedan en
/// su sitio porque alguna fila las sigue enlazando: el adjunto y, si la fila
/// cita ese mensaje, lo anotado sobre el.
pub fn protegidas<D: Disco + ?Sized>(d: &D, chat: &str, idos: &[&Json]) -> HashSet<String> {
    let por_uid: BTreeMap<String, String> = idos
        .iter()
        .filter_map(|m| adjunto_de(m).map(|r| (kotlin::unico(m), r)))
        .collect();
    if por_uid.is_empty() {
        return HashSet::new();
    }
    let v = vivos(
        d,
        &por_uid.keys().cloned().collect(),
        &por_uid.values().cloned().collect(),
        &idos.iter().map(|m| kotlin::unico(m)).collect(),
    );
    let mut salida = HashSet::new();
    let mut citados = HashSet::new();
    for (uid, rel) in &por_uid {
        if v.as_ref().is_none_or(|v| v.hay(Some(uid), Some(rel))) {
            salida.insert(rel.clone());
        }
        if v.as_ref().is_none_or(|v| v.uids.contains_key(uid)) {
            citados.insert(uid.as_str());
        }
    }
    if !citados.is_empty() {
        salida.extend(d.anotado(chat).into_iter().filter(|rel| {
            crate::anotado::uid_del_nombre(rel.rsplit('/').next().unwrap_or_default())
                .is_some_and(|u| citados.contains(u))
        }));
    }
    salida
}

/// ¿Enlaza alguna fila el archivo `rel` (o, si es algo anotado, el mensaje
/// sobre el que se anoto)? Si tambien si no se sabe.
pub fn enlazada<D: Disco + ?Sized>(d: &D, rel: &str) -> bool {
    let uids = crate::anotado::uid_del_nombre(rel.rsplit('/').next().unwrap_or_default())
        .map(str::to_string)
        .into_iter()
        .collect();
    vivos(d, &uids, &HashSet::from([rel.to_string()]), &HashSet::new())
        .is_none_or(|v| !v.es_vacio())
}

// ------------------------------------------------- el cuidado de los enlaces

/// Lo que cambio de un mensaje: como estaba y como queda (portatiles).
#[derive(Debug, Clone, Default)]
pub struct Cambiado {
    pub antes: Option<Json>,
    pub despues: Option<Json>,
}

/// Lo que cambia al aplicar `llegan` (portatiles) y quitar `quitados` en un
/// chat que tenia `antes`: solo lo que puede importar a [`tras_escribir`].
pub fn cambiados(antes: &[Json], llegan: &[Json], quitados: &[Json]) -> Vec<Cambiado> {
    let importa = |m: &Json| {
        kotlin::cadena(m, "ruta").is_some()
            || kotlin::cadena(m, "texto").is_some_and(|t| registros::es_documento(Some(t)))
    };
    let mut salida: Vec<Cambiado> = quitados
        .iter()
        .map(|m| Cambiado {
            antes: Some(m.clone()),
            despues: None,
        })
        .collect();
    let interesan: Vec<&Json> = llegan.iter().filter(|m| importa(m)).collect();
    if interesan.is_empty() {
        return salida;
    }
    let por_uid: HashMap<String, &Json> = antes
        .iter()
        .filter(|m| importa(m))
        .map(|m| (kotlin::unico(m), m))
        .collect();
    for m in interesan {
        let a = por_uid.get(&kotlin::unico(m)).map(|m| (*m).clone());
        if a.as_ref() != Some(m) {
            salida.push(Cambiado {
                antes: a,
                despues: Some(m.clone()),
            });
        }
    }
    salida
}

/// **Un par de la 0.287.0 reescribe la fila sin los datos de sus enlaces**:
/// los de aqui se conservan. Lo acordado con el sigue siendo lo que mando
/// (se guarda su contenido), asi que la vuelta siguiente se los devuelve y
/// luego todo queda quieto.
pub fn sin_perder_datos<D: Disco + ?Sized>(d: &D, aqui: &[Json], llegan: &mut [Json]) {
    let documento = |m: &Json| {
        kotlin::cadena(m, "texto")
            .filter(|t| registros::es_documento(Some(t)))
            .map(str::to_string)
    };
    let llegan: Vec<(&mut Json, String)> = llegan
        .iter_mut()
        .filter_map(|m| documento(m).map(|t| (m, t)))
        .collect();
    if llegan.is_empty() {
        return;
    }
    // Una sola pasada por lo de aqui: en una base llegan miles de filas.
    let mut por_uid: HashMap<String, &Json> = HashMap::new();
    for a in aqui {
        por_uid.entry(kotlin::unico(a)).or_insert(a);
    }
    for (m, t) in llegan {
        let Some(mio) = por_uid.get(&kotlin::unico(m)).and_then(|a| documento(a)) else {
            continue;
        };
        let con = registros::con_datos(&t, &[&mio]);
        if con != t {
            let _ = d.escribir_objeto(&kotlin::resumen_de(m), &kotlin::texto_de_base(m));
            kotlin::poner(m, "texto", Json::cadena(con));
        }
    }
}

/// Lo que cita una fila: codigo → la ruta de su referencia, si la lleva.
fn citas_de(m: Option<&Json>) -> BTreeMap<String, Option<String>> {
    let Some(t) = m
        .and_then(|m| kotlin::cadena(m, "texto"))
        .filter(|t| es_fila(t))
    else {
        return BTreeMap::new();
    };
    let mut salida: BTreeMap<String, Option<String>> = registros::citas(Some(t))
        .into_iter()
        .map(|u| (u, None))
        .collect();
    for (u, o) in referencias(t) {
        let r = texto(&o, "r")
            .filter(|r| registros::ruta_valida(r))
            .map(str::to_string);
        salida.insert(u, r);
    }
    salida
}

fn es_fila(t: &str) -> bool {
    t.contains("\"m\"") && DocumentoDeRegistros::tipo_de(Some(t)).as_deref() == Some("fila")
}

type Referencia = pindesk_bases::json::Objeto;

/// Las referencias de una fila por el mensaje que citan (la que mas sabe).
pub fn referencias(t: &str) -> BTreeMap<String, Referencia> {
    let mut salida: BTreeMap<String, Referencia> = BTreeMap::new();
    let Some(d) = DocumentoDeRegistros::leer(t) else {
        return salida;
    };
    for r in d.registros.iter().filter(|r| r.k == "x") {
        let Some(JsonDeMesa::Lista(l)) = r.json.get("v") else {
            continue;
        };
        for o in l.iter().filter_map(JsonDeMesa::como_objeto) {
            if let Some(u) = texto(o, "m")
                && o.len() > salida.get(u).map_or(0, |x| x.len())
            {
                salida.insert(u.to_string(), o.clone());
            }
        }
    }
    salida
}

fn texto<'a>(o: &'a Referencia, k: &str) -> Option<&'a str> {
    match o.get(k) {
        Some(JsonDeMesa::Texto(t)) => Some(t),
        _ => None,
    }
}

fn largo(o: &Referencia, k: &str) -> Option<i64> {
    o.get(k)
        .and_then(|v| pindesk_bases::json::escribir(v).parse().ok())
}

/// **Los archivos siguen a las filas que los enlazan**: tras escribir unos
/// mensajes (editar, deshacer, restaurar, sincronizar, reponer una copia):
///
/// - una fila que aparece, vuelve o enlaza algo nuevo **rescata** de la
///   papelera el archivo y lo anotado;
/// - si se va el ultimo enlace de un archivo cuyo mensaje ya no existe, el
///   archivo va **a la papelera**, a la vista y con sus dias por delante
///   (salvo con `soltar` a falso: filas que se archivan, no se borran);
/// - si un mensaje enlazado cambia de archivo, las filas apuntan al nuevo.
///
/// Un fallo aqui no estropea la escritura: queda apuntado y se reintenta al
/// arrancar y en la vuelta siguiente ([`borrados::repasar`]); y tirar nunca
/// destruye lo enlazado.
pub fn tras_escribir<D: Disco + ?Sized>(d: &D, cambios: &[Cambiado], soltar: bool, ahora: i64) {
    let mut nuevas = Vivos::default();
    let mut sueltas: BTreeMap<String, Suelta> = BTreeMap::new();
    let mut se_van: HashMap<String, String> = HashMap::new();
    let mut bases_que_se_van = HashSet::new();
    let mut mal = false;
    for c in cambios {
        let (a, x) = (c.antes.as_ref(), c.despues.as_ref());
        if let (Some(a), None) = (a, x) {
            se_van.insert(kotlin::unico(a), kotlin::chat_de(a));
            if DocumentoDeRegistros::tipo_de(kotlin::cadena(a, "texto")).as_deref()
                == Some("basedatos")
            {
                bases_que_se_van.insert(kotlin::chat_de(a));
            }
        }
        if let (Some(a), Some(x)) = (a, x)
            && let (Some(ra), Some(rx)) = (kotlin::cadena(a, "ruta"), kotlin::cadena(x, "ruta"))
            && ra != rx
            && con_otro_archivo(d, x, ahora).is_err()
        {
            mal = true;
        }
        let (ca, cx) = (citas_de(a), citas_de(x));
        if ca == cx {
            continue;
        }
        if let Some(x) = x {
            let chat = kotlin::chat_de(x);
            for (u, r) in &cx {
                if ca.get(u) != Some(r) {
                    nuevas.uids.insert(u.clone(), chat.clone());
                    if let Some(r) = r {
                        nuevas.rutas.insert(r.clone(), chat.clone());
                    }
                }
            }
        }
        if let Some(a) = a
            && ca.keys().any(|u| !cx.contains_key(u))
        {
            let datos = referencias(kotlin::cadena(a, "texto").unwrap_or_default());
            for u in ca.keys().filter(|u| !cx.contains_key(*u)) {
                sueltas.insert(
                    u.clone(),
                    Suelta {
                        datos: datos.get(u).cloned().unwrap_or_default(),
                        chat: kotlin::chat_de(a),
                    },
                );
            }
        }
    }
    if !nuevas.es_vacio() {
        let vuelven = borrados::rescatar(d, &nuevas);
        d.diario().archivos(&vuelven);
    }
    if soltar && !sueltas.is_empty() {
        mal |= soltar_sueltas(d, sueltas, &se_van, &bases_que_se_van, ahora).is_err();
    }
    if mal {
        borrados::apuntar_pendiente(d);
    }
}

/// Un enlace que se quito: lo que sabia la referencia y el chat de su base.
struct Suelta {
    datos: Referencia,
    chat: String,
}

fn soltar_sueltas<D: Disco + ?Sized>(
    d: &D,
    mut sueltas: BTreeMap<String, Suelta>,
    se_van: &HashMap<String, String>,
    bases_que_se_van: &HashSet<String>,
    ahora: i64,
) -> io::Result<()> {
    // Si se va con la base entera, ya se ocupa quien la borra.
    sueltas.retain(|u, x| se_van.get(u) != Some(&x.chat));
    // Sin ruta no hay nada que soltar, y es lo que evita leer los chats.
    let rel_de = |x: &Suelta| {
        texto(&x.datos, "r")
            .filter(|r| registros::ruta_valida(r) && d.ruta(&x.chat, r).is_file())
            .map(str::to_string)
    };
    let mut quedan: BTreeMap<String, (String, Suelta)> = sueltas
        .into_iter()
        .filter_map(|(u, x)| rel_de(&x).map(|r| (u, (r, x))))
        .collect();
    if quedan.is_empty() {
        return Ok(());
    }
    let pregunta = |q: &BTreeMap<String, (String, Suelta)>| {
        vivos(
            d,
            &q.keys().cloned().collect(),
            &q.values().map(|(r, _)| r.clone()).collect(),
            &HashSet::new(),
        )
    };
    let Some(v) = pregunta(&quedan) else {
        return Err(io::Error::other("no se pudo leer lo enlazado"));
    };
    quedan.retain(|u, (r, _)| !v.hay(Some(u), Some(r)));
    if quedan.is_empty() {
        return Ok(());
    }
    // Con el mensaje vivo, el archivo sigue siendo suyo; y otro mensaje (o
    // un proyecto) puede nombrar el mismo archivo.
    let mut chats: HashSet<String> = d.chats()?.into_iter().map(|c| c.id).collect();
    chats.insert(GENERAL.into());
    let mut nombrados = HashSet::new();
    for c in &chats {
        for (u, r) in d.adjuntos_por_uid(c)?.iter() {
            quedan.remove(u);
            nombrados.extend(r.clone());
        }
        if let Some(p) = d.proyecto_portatil(c)? {
            for campo in ["pdfOrigen", "pdfLimpio"] {
                nombrados.extend(
                    kotlin::cadena(&p, campo)
                        .and_then(|r| r.strip_prefix(PORTATIL))
                        .map(str::to_string),
                );
            }
        }
    }
    // Si lo que se va es la base entera, su chat tambien: ahi no se podria
    // restaurar nada.
    chats.retain(|c| !bases_que_se_van.contains(c));
    quedan.retain(|_, (r, _)| !nombrados.contains(r));
    let mut fuera = Vec::new();
    for (u, (r, x)) in &quedan {
        let m = mensaje_del_suelto(d, u, r, x, &chats);
        fuera.extend(borrados::soltar(d, &m, u, &x.chat, ahora)?);
    }
    // Si entretanto otra fila lo enlazo, vuelve.
    match pregunta(&quedan) {
        Some(v) if v.es_vacio() => {}
        Some(v) => {
            borrados::rescatar(d, &v);
        }
        None => {
            let todo = Vivos {
                uids: quedan
                    .iter()
                    .map(|(u, (_, x))| (u.clone(), x.chat.clone()))
                    .collect(),
                rutas: quedan
                    .values()
                    .map(|(r, x)| (r.clone(), x.chat.clone()))
                    .collect(),
            };
            borrados::rescatar(d, &todo);
        }
    }
    d.diario().archivos(&fuera);
    Ok(())
}

/// El mensaje con el que se ve (y se restaura) un archivo suelto. Si aqui
/// consta que su mensaje se borro de un chat que sigue estando, vuelve a ese
/// chat con su codigo; si no, al chat de la base —o a «Mensajes guardados»—
/// con un codigo sacado del citado y del chat: el mismo en todos los
/// aparatos, para que restaurarlo en dos de un solo mensaje.
fn mensaje_del_suelto<D: Disco + ?Sized>(
    d: &D,
    uid: &str,
    rel: &str,
    x: &Suelta,
    chats: &HashSet<String>,
) -> Json {
    let o = &x.datos;
    let suyo = texto(o, "c").filter(|c| {
        chats.contains(*c)
            && d.marcas()
                .iter()
                .any(|m| m.uid.as_deref() == Some(uid) && m.chat == **c)
    });
    let chat = match suyo {
        Some(c) => c.to_string(),
        None if chats.contains(&x.chat) => x.chat.clone(),
        None => GENERAL.to_string(),
    };
    let datos = d.ruta(&x.chat, rel).metadata().ok();
    let fecha = || {
        datos
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |t| t.as_millis() as i64)
    };
    let mut m = Json::de_valor(&serde_json::json!({
        "id": if chat == x.chat && suyo.is_none() {
            format!("suelto-{uid}")
        } else {
            format!("suelto-{uid}-{chat}")
        },
        "cuando": largo(o, "w").unwrap_or_else(fecha),
        "clase": if texto(o, "t") == Some("imagen") { "IMAGEN" } else { "ARCHIVO" },
        "ruta": format!("{PORTATIL}{rel}"),
        "nombre": texto(o, "n").unwrap_or_else(|| rel.rsplit('/').next().unwrap_or_default()),
        "bytes": datos.as_ref().map_or(0, |m| m.len() as i64),
        "uid": match suyo {
            Some(_) => uid.to_string(),
            None => kotlin::codigo_de(&format!("suelto|{uid}|{chat}")),
        },
    }));
    if chat != GENERAL {
        kotlin::poner(&mut m, "proyecto", Json::cadena(chat));
    }
    if let Some(t) = texto(o, "th") {
        kotlin::poner(&mut m, "thumbhash", Json::cadena(t.to_string()));
    }
    kotlin::normalizar_mensaje(&m).unwrap_or(m)
}

/// **El mensaje `m` tiene otro archivo** (se reedito un escaneo): las
/// referencias que lo citan apuntan al nuevo, para que valgan solas si el
/// mensaje se borra. Sale igual en todos los aparatos (solo de lo que dice
/// el mensaje; el resumen de antes se quita).
pub fn con_otro_archivo<D: Disco + ?Sized>(d: &D, m: &Json, ahora: i64) -> io::Result<()> {
    let uid = kotlin::unico(m);
    let Some(rel) = kotlin::cadena(m, "ruta")
        .and_then(|r| r.strip_prefix(PORTATIL))
        .filter(|r| registros::ruta_valida(r))
    else {
        return Ok(());
    };
    let mut por_chat: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    for f in d.filas_de_mesa()? {
        if !f.ilegible && f.texto.contains(&uid) && con_ruta(&f.texto, &uid, rel, m) != f.texto {
            por_chat.entry(f.chat).or_default().insert(f.uid);
        }
    }
    for (chat, uids) in por_chat {
        // En una base de otro que aqui es de solo lectura no se escribe.
        if es_lector_de(d, &chat)? {
            continue;
        }
        let poner: Vec<String> = d
            .mensajes_por_clave(&chat)?
            .into_iter()
            .filter(|(k, _)| uids.contains(k))
            .map(|(_, mut f)| {
                let t = con_ruta(
                    kotlin::cadena(&f, "texto").unwrap_or_default(),
                    &uid,
                    rel,
                    m,
                );
                kotlin::poner(&mut f, "texto", Json::cadena(t));
                f.a_texto()
            })
            .collect();
        d.aplicar_mensajes(&chat, &poner, &[], ahora)?;
    }
    Ok(())
}

fn con_ruta(t: &str, uid: &str, rel: &str, m: &Json) -> String {
    registros::con_referencias(t, |_, o| {
        if texto(o, "m") != Some(uid) || o.get("r").is_none() || texto(o, "r") == Some(rel) {
            return None;
        }
        let mut n = o.clone();
        let mut poner = |k: &str, v: Option<JsonDeMesa>| match v {
            Some(v) => {
                n.insert(k.to_string(), v);
            }
            None => {
                n.remove(k);
            }
        };
        let nombre = nombre_del_adjunto(m, rel);
        poner("r", Some(JsonDeMesa::Texto(rel.to_string())));
        poner("t", Some(JsonDeMesa::Texto(tipo_del_adjunto(m, &nombre))));
        poner("n", Some(JsonDeMesa::Texto(nombre)));
        poner("h", None);
        poner(
            "b",
            kotlin::numero(m, "bytes")
                .filter(|b| *b > 0)
                .map(|b| JsonDeMesa::Numero(b.to_string())),
        );
        poner(
            "th",
            kotlin::cadena(m, "thumbhash").map(|t| JsonDeMesa::Texto(t.to_string())),
        );
        Some(n)
    })
}

/// El nombre de un adjunto: el del mensaje o el del fichero sin la marca de
/// tiempo con que se guardo (`1700000000000_plano.pdf` → `plano.pdf`).
pub fn nombre_del_adjunto(m: &Json, rel: &str) -> String {
    let n = kotlin::cadena(m, "nombre").unwrap_or_default().trim();
    if n.is_empty() {
        sin_marca_de_tiempo(rel.rsplit('/').next().unwrap_or_default()).to_string()
    } else {
        n.to_string()
    }
}

/// `^\d{10,}_` fuera.
pub fn sin_marca_de_tiempo(n: &str) -> &str {
    let cifras = n.bytes().take_while(u8::is_ascii_digit).count();
    match n[cifras..].strip_prefix('_') {
        Some(r) if cifras >= 10 => r,
        _ => n,
    }
}

fn tipo_del_adjunto(m: &Json, nombre: &str) -> String {
    match kotlin::cadena(m, "clase") {
        Some("IMAGEN") => "imagen",
        Some("VOZ") => "audio",
        _ => pindesk_bases::consultas::semantica::tipo_de_extension(
            nombre.rsplit_once('.').map_or("", |(_, e)| e),
        ),
    }
    .to_string()
}

/// Si `chat` es una base compartida que aqui es de solo lectura
/// (`Disco.esLectorDe`).
pub fn es_lector_de<D: Disco + ?Sized>(d: &D, chat: &str) -> io::Result<bool> {
    let ms = d.mensajes(chat)?;
    if crate::bases1::permisos_de(&ms).is_none() {
        return Ok(false);
    }
    Ok(!crate::bases1::acepta_cambios_de(
        Some(&d.identidad()?.yo.id),
        &ms,
    ))
}

#[cfg(test)]
mod pruebas;
