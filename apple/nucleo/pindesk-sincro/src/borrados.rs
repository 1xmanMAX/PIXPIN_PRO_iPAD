//! **Lo borrado, bien borrado en todos los aparatos** (Android 0.245,
//! `sincro/Borrados.kt`, `docs/sincro-borrados.md` y la guia para Windows
//! §10).
//!
//! El usuario: «borro algo en un aparato y en el otro no se borra; como alli
//! sigue, vuelve al primero y reaparece». Lo que hay ahora, igual que en
//! Android:
//!
//! - **La marca lleva su testigo** (`Marca::visto`: el resumen de lo que se
//!   borro) y quien la puso. Si lo vivo del otro lado **es eso mismo**, se
//!   borra, se haya acordado algo antes o no (`diferencia::plan_con`). Si es
//!   otra cosa, se cambio despues: **gana lo cambiado** y queda un
//!   [AvisoDeBorrado] a la vista («Borrado en Tableta · hace 2 h»). No se
//!   compara ninguna hora.
//! - **Lo borrado va a la [papelera](Tirado)** [DIAS_EN_LA_PAPELERA] dias, en
//!   cada aparato que lo tenia: «Restaurar» lo devuelve con `devuelto`, que
//!   lo hace distinto de lo borrado y gana a las marcas que queden por ahi.
//! - **La lapida de un proyecto** lleva tambien su testigo
//!   (`LapidaDeChat::visto`) y se cumple sola si aqui no se toco
//!   (`protocolo`, `Sesion::resolver_lapidas`).
//!
//! Lo que viaja de mas solo va con quien dice [CAPACIDAD] en el saludo; con
//! un PinDesk de antes el cable es el de siempre.
//!
//! En disco, como Android y fuera de lo que viaja: `papelera/mensajes/<chat>~<uid>.json`
//! y `papelera/archivos/<uid>/…` (junto a los proyectos borrados enteros de
//! `pindesk_proyecto::almacen::papelera`, que son carpetas `<id>-<ms>`),
//! `sincro/avisos-de-borrado.json` y `sincro/conservados.jsonl`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::canonico::Json;
use crate::disco::{Disco, Marca, PORTATIL};
use crate::kotlin;
use crate::mensajes::{Aparato, LapidaDeChat};

/// En el saludo (`Hola::capacidades`): marcas con testigo, avisos y lapidas
/// con testigo.
pub const CAPACIDAD: &str = "borrados2";
pub const DIA: i64 = 24 * 60 * 60 * 1000;
/// Lo que aguanta algo en la papelera antes de irse del todo. La marca de
/// borrado no caduca.
pub const DIAS_EN_LA_PAPELERA: i64 = 30;
/// Desde cuantos dias sin verse se avisa de un aparato del grupo.
pub const DIAS_DORMIDO: i64 = DIAS_EN_LA_PAPELERA;

/// Lo que se contesta a un `borrarchat` que trae su lapida (`Respuesta::t`).
pub const BORRADO: &str = "borrado";
pub const CONSERVADO: &str = "conservado";
pub const PENDIENTE: &str = "pendiente";

/// El campo del mensaje que dice que alguien lo devolvio a proposito (la
/// hora, que solo sirve de marca).
pub const DEVUELTO: &str = "devuelto";

/// Se borro en otro aparato (o aqui) y aqui esta vivo porque se cambio
/// despues, o no se pudo saber.
pub const AQUI_SIGUE: &str = "aqui";
/// Lo borre yo y en otro aparato sigue, porque alli cambio despues.
pub const ALLI_SIGUE: &str = "alli";

fn aqui_sigue() -> String {
    AQUI_SIGUE.into()
}

fn es_falso(b: &bool) -> bool {
    !*b
}

/// **Algo que se borro en un aparato y aqui sigue**, para decirlo a la vista
/// en vez de que reaparezca en silencio. De un mensaje (`uid`) o de un chat
/// entero (`uid` nulo, con su `lapida`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvisoDeBorrado {
    pub chat: String,
    /// El codigo unico del mensaje, o nada si es del chat entero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    /// Quien lo borro: su id (para saber si fui yo) y su nombre de entonces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aparato: Option<String>,
    #[serde(rename = "deNombre", skip_serializing_if = "Option::is_none")]
    pub de_nombre: Option<String>,
    /// Cuando se borro, en la hora de este aparato.
    pub cuando: i64,
    pub clase: String,
    /// En un aviso de chat: la lapida de la que va.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lapida: Option<LapidaDeChat>,
    /// En [ALLI_SIGUE]: donde sigue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub donde: Option<String>,
    /// El usuario ya lo vio y dijo «Entendido»: no se enseña, pero se recuerda.
    #[serde(skip_serializing_if = "es_falso")]
    pub callado: bool,
}

impl Default for AvisoDeBorrado {
    fn default() -> Self {
        AvisoDeBorrado {
            chat: String::new(),
            uid: None,
            aparato: None,
            de_nombre: None,
            cuando: 0,
            clase: aqui_sigue(),
            lapida: None,
            donde: None,
            callado: false,
        }
    }
}

/// **Una ficha de la papelera** (`Papelera.Tirado`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tirado {
    pub chat: String,
    pub uid: String,
    /// El mensaje, en JSON portatil.
    pub mensaje: String,
    /// Cuando se borro (donde se borrara), en la hora de este aparato.
    pub cuando: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aparato: Option<String>,
    #[serde(rename = "deNombre", skip_serializing_if = "Option::is_none")]
    pub de_nombre: Option<String>,
    /// Ruta portatil → nombre con que se guardo en la papelera.
    pub archivos: BTreeMap<String, String>,
    /// Cuando entro en **esta** papelera: de aqui cuentan los dias.
    pub desde: i64,
    /// El codigo unico del contenedor con el que se fue (la clase, el
    /// cuaderno): la papelera lo enseña todo junto y lo devuelve todo junto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grupo: Option<String>,
}

impl Tirado {
    /// El mensaje tal como era, portatil.
    pub fn mensaje(&self) -> Option<Json> {
        kotlin::mensaje_de_texto(&self.mensaje)
    }

    /// Cuando se va del todo.
    pub fn caduca(&self) -> i64 {
        self.desde + DIAS_EN_LA_PAPELERA * DIA
    }
}

/// **Una entrada de la papelera**: lo que se fue solo, o un contenedor con
/// todo lo suyo («Clase X · 23 elementos»). `clave` es lo que se pasa a
/// «Restaurar» y «Borrar para siempre».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrada {
    pub chat: String,
    pub clave: String,
    pub principal: Tirado,
    pub dentro: Vec<Tirado>,
}

/// Lo que se sabe de unos borrados que llegan de otro aparato (`aplicar` con
/// `marcas`, o las marcas de su inventario): quien, cuando (ya en la hora de
/// aqui) y su testigo; y de quien llega todo, para decir «Borrado en …» si
/// la marca no lo trae.
#[derive(Debug, Clone, Default)]
pub struct Sabido<'a> {
    pub marcas: &'a [Marca],
    pub quien: Option<&'a Aparato>,
}

fn limpio(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

// ------------------------------------------------------------ la papelera

fn carpeta_de_la_papelera<D: Disco + ?Sized>(d: &D) -> PathBuf {
    d.raiz().join("papelera")
}

fn ficha<D: Disco + ?Sized>(d: &D, chat: &str, uid: &str) -> PathBuf {
    carpeta_de_la_papelera(d).join("mensajes").join(format!(
        "{}~{}.json",
        limpio(chat),
        limpio(uid)
    ))
}

fn carpeta_de<D: Disco + ?Sized>(d: &D, uid: &str) -> PathBuf {
    carpeta_de_la_papelera(d).join("archivos").join(limpio(uid))
}

fn leer_tirado(f: &std::path::Path) -> Option<Tirado> {
    serde_json::from_slice(&std::fs::read(f).ok()?).ok()
}

/// La ficha de `uid` en la papelera, si esta.
pub fn tirado<D: Disco + ?Sized>(d: &D, chat: &str, uid: &str) -> Option<Tirado> {
    leer_tirado(&ficha(d, chat, uid))
}

/// Lo que hay en la papelera, lo mas reciente primero.
pub fn papelera<D: Disco + ?Sized>(d: &D) -> Vec<Tirado> {
    let Ok(l) = std::fs::read_dir(carpeta_de_la_papelera(d).join("mensajes")) else {
        return Vec::new();
    };
    let mut v: Vec<Tirado> = l
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .filter_map(|e| leer_tirado(&e.path()))
        .collect();
    v.sort_by_key(|t| std::cmp::Reverse(t.cuando));
    v
}

/// Lo de un grupo: el contenedor `uid` y lo que se fue con el; o, si `uid`
/// no es de ningun grupo, solo el. Del chat `chat`.
pub fn del_grupo<D: Disco + ?Sized>(d: &D, chat: &str, uid: &str) -> Vec<Tirado> {
    papelera(d)
        .into_iter()
        .filter(|t| t.chat == chat && (t.uid == uid || t.grupo.as_deref() == Some(uid)))
        .collect()
}

/// Lo que hay, **por entradas**: cada contenedor con lo suyo, lo mas
/// reciente primero (`Papelera.entradas`).
pub fn entradas<D: Disco + ?Sized>(d: &D) -> Vec<Entrada> {
    entradas_de(papelera(d))
}

/// [entradas] de una lista ya leida.
pub fn entradas_de(todo: Vec<Tirado>) -> Vec<Entrada> {
    let mut salida: Vec<Entrada> = Vec::new();
    let mut vistos: HashSet<(String, String)> = HashSet::new();
    for t in &todo {
        let clave = (
            t.chat.clone(),
            t.grupo.clone().unwrap_or_else(|| t.uid.clone()),
        );
        if !vistos.insert(clave.clone()) {
            continue;
        }
        let dentro: Vec<Tirado> = todo
            .iter()
            .filter(|x| x.chat == clave.0 && x.grupo.as_deref() == Some(clave.1.as_str()))
            .cloned()
            .collect();
        let principal = todo
            .iter()
            .find(|x| x.chat == clave.0 && x.uid == clave.1)
            .unwrap_or(t)
            .clone();
        salida.push(Entrada {
            chat: clave.0,
            clave: clave.1,
            principal,
            dentro,
        });
    }
    salida
}

/// La ruta portatil (`guardados/…`) del adjunto de un mensaje, si tiene.
fn adjunto_de(m: &Json) -> Option<String> {
    kotlin::cadena(m, "ruta")
        .and_then(|r| r.strip_prefix(PORTATIL))
        .filter(|r| r.starts_with("guardados/"))
        .map(str::to_string)
}

/// **Mete `m` en la papelera**, con su adjunto (si es de `guardados/`) y lo
/// anotado con su codigo: los archivos **se mueven**, no se copian. Si ya
/// estaba, se juntan. `no_mover`: rutas portatiles que siguen siendo de
/// alguien. Devuelve las rutas que se fueron de su sitio.
#[allow(clippy::too_many_arguments)]
pub fn meter<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    m: &Json,
    cuando: i64,
    aparato: Option<&str>,
    de_nombre: Option<&str>,
    no_mover: &HashSet<String>,
    desde: i64,
    grupo: Option<&str>,
) -> io::Result<Vec<String>> {
    if crate::turno::es_local(Some(chat)) {
        return Ok(Vec::new());
    }
    let uid = kotlin::unico(m);
    let antes = tirado(d, chat, &uid);
    let mut movidos = antes
        .as_ref()
        .map(|t| t.archivos.clone())
        .unwrap_or_default();
    let mut fuera = Vec::new();
    let mut candidatos: Vec<String> = Vec::new();
    if let Some(r) = adjunto_de(m) {
        candidatos.push(r);
    }
    if crate::anotado::lleva_anotado(m) {
        for rel in d.anotado(chat) {
            let nombre = rel.rsplit('/').next().unwrap_or_default();
            if crate::anotado::uid_del_nombre(nombre) == Some(uid.as_str()) {
                candidatos.push(rel);
            }
        }
    }
    let carpeta = carpeta_de(d, &uid);
    for rel in candidatos {
        if no_mover.contains(&rel) || movidos.contains_key(&rel) {
            continue;
        }
        let origen = d.ruta(chat, &rel);
        if !origen.is_file() {
            continue;
        }
        std::fs::create_dir_all(&carpeta)?;
        let base = origen
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let mut nombre = format!("{}-{}", movidos.len(), limpio(&base));
        while carpeta.join(&nombre).exists() {
            nombre = format!("x{nombre}");
        }
        let destino = carpeta.join(&nombre);
        let movido = std::fs::rename(&origen, &destino).is_ok()
            || (std::fs::copy(&origen, &destino).is_ok() && std::fs::remove_file(&origen).is_ok());
        if movido {
            movidos.insert(rel.clone(), nombre);
            fuera.push(rel);
        }
    }
    let mut portatil = m.clone();
    if let Json::Objeto(o) = &mut portatil {
        o.quitar("recuerdaEn");
    }
    let t = Tirado {
        chat: chat.to_string(),
        uid: uid.clone(),
        mensaje: portatil.a_texto(),
        cuando: antes.as_ref().map_or(cuando, |a| a.cuando),
        aparato: antes
            .as_ref()
            .and_then(|a| a.aparato.clone())
            .or(aparato.map(str::to_string)),
        de_nombre: antes
            .as_ref()
            .and_then(|a| a.de_nombre.clone())
            .or(de_nombre.map(str::to_string)),
        archivos: movidos,
        desde: antes.as_ref().map_or(desde, |a| a.desde),
        grupo: grupo
            .map(str::to_string)
            .or_else(|| antes.as_ref().and_then(|a| a.grupo.clone())),
    };
    let f = ficha(d, chat, &uid);
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p)?;
    }
    crate::disco::escribir_atomico(&f, serde_json::to_string(&t)?.as_bytes())?;
    Ok(fuera)
}

/// **Saca `t` de la papelera**: sus archivos vuelven a su sitio (si nadie lo
/// ocupo entretanto) y la ficha se va. Devuelve las rutas repuestas.
pub fn sacar<D: Disco + ?Sized>(d: &D, t: &Tirado) -> Vec<String> {
    let mut repuestos = Vec::new();
    let carpeta = carpeta_de(d, &t.uid);
    for (rel, nombre) in &t.archivos {
        let origen = carpeta.join(nombre);
        let destino = d.ruta(&t.chat, rel);
        if !origen.is_file() {
            continue;
        }
        if destino.exists() {
            let _ = std::fs::remove_file(&origen);
            continue;
        }
        if let Some(p) = destino.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if std::fs::rename(&origen, &destino).is_ok()
            || (std::fs::copy(&origen, &destino).is_ok() && std::fs::remove_file(&origen).is_ok())
        {
            repuestos.push(rel.clone());
        }
    }
    let _ = std::fs::remove_dir_all(&carpeta);
    let _ = std::fs::remove_file(ficha(d, &t.chat, &t.uid));
    repuestos
}

/// **Para siempre**: la ficha y sus archivos, fuera.
pub fn tirar<D: Disco + ?Sized>(d: &D, t: &Tirado) {
    let _ = std::fs::remove_dir_all(carpeta_de(d, &t.uid));
    let _ = std::fs::remove_file(ficha(d, &t.chat, &t.uid));
}

/// Lo que lleva mas de [DIAS_EN_LA_PAPELERA] dias, fuera. Devuelve cuantos.
pub fn caducar<D: Disco + ?Sized>(d: &D, ahora: i64) -> usize {
    let viejos: Vec<Tirado> = papelera(d)
        .into_iter()
        .filter(|t| ahora > t.caduca())
        .collect();
    for t in &viejos {
        tirar(d, t);
    }
    viejos.len()
}

// ------------------------------------------------- avisos y conservados

fn archivo_de_avisos<D: Disco + ?Sized>(d: &D) -> PathBuf {
    d.sincro().join("avisos-de-borrado.json")
}

fn archivo_de_conservados<D: Disco + ?Sized>(d: &D) -> PathBuf {
    d.sincro().join("conservados.jsonl")
}

static CERROJO: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cerrojo() -> std::sync::MutexGuard<'static, ()> {
    CERROJO.lock().unwrap_or_else(|e| e.into_inner())
}

/// Los avisos de «se borro en otro aparato y aqui sigue».
pub fn avisos<D: Disco + ?Sized>(d: &D) -> Vec<AvisoDeBorrado> {
    std::fs::read(archivo_de_avisos(d))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Cambia la lista de avisos de una vez.
pub fn cambiar_avisos<D: Disco + ?Sized>(
    d: &D,
    cambio: impl FnOnce(Vec<AvisoDeBorrado>) -> Vec<AvisoDeBorrado>,
) {
    let _c = cerrojo();
    let antes = avisos(d);
    let despues = cambio(antes.clone());
    if despues == antes {
        return;
    }
    let f = archivo_de_avisos(d);
    if let Some(p) = f.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(t) = serde_json::to_vec(&despues) {
        let _ = crate::disco::escribir_atomico(&f, &t);
    }
}

/// Apunta un aviso; el mismo otra vez (cada vuelta lo repite mientras nadie
/// decida) se queda como estaba, callado si el usuario ya dijo «Entendido».
pub fn anotar_aviso<D: Disco + ?Sized>(d: &D, a: AvisoDeBorrado) {
    if crate::turno::es_local(Some(&a.chat)) {
        return;
    }
    cambiar_avisos(d, |mut l| {
        let antes = l
            .iter()
            .position(|x| x.chat == a.chat && x.uid == a.uid && x.clase == a.clase);
        match antes {
            Some(i)
                if l[i].lapida.is_none()
                    || a.lapida.is_none()
                    || l[i]
                        .lapida
                        .as_ref()
                        .zip(a.lapida.as_ref())
                        .is_some_and(|(x, y)| x.es_la_misma(y)) =>
            {
                let callado = l[i].callado;
                l[i] = AvisoDeBorrado { callado, ..a };
            }
            Some(i) => {
                l.remove(i);
                l.push(a);
            }
            None => l.push(a),
        }
        l
    });
}

/// «Entendido»: el aviso del chat `chat` deja de enseñarse, pero se
/// recuerda.
pub fn callar_avisos<D: Disco + ?Sized>(d: &D, chat: &str) {
    cambiar_avisos(d, |l| {
        l.into_iter()
            .map(|mut a| {
                if a.chat == chat && a.uid.is_none() {
                    a.callado = true;
                }
                a
            })
            .collect()
    });
}

/// Quita el aviso de un mensaje (`uid`) o, sin el, todos los de `chat`.
pub fn quitar_avisos<D: Disco + ?Sized>(d: &D, chat: &str, uid: Option<&str>) {
    cambiar_avisos(d, |l| {
        l.into_iter()
            .filter(|a| !(a.chat == chat && (uid.is_none() || a.uid.as_deref() == uid)))
            .collect()
    });
}

/// Las lapidas que el usuario decidio no cumplir (aqui o en otro aparato).
pub fn conservados<D: Disco + ?Sized>(d: &D) -> Vec<LapidaDeChat> {
    std::fs::read_to_string(archivo_de_conservados(d))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Si la lapida `l` se decidio no cumplir.
pub fn conservado<D: Disco + ?Sized>(d: &D, l: &LapidaDeChat) -> bool {
    conservados(d).iter().any(|x| x.es_la_misma(l))
}

pub fn anotar_conservado<D: Disco + ?Sized>(d: &D, l: &LapidaDeChat) {
    let _c = cerrojo();
    if conservados(d).iter().any(|x| x.es_la_misma(l)) {
        return;
    }
    let f = archivo_de_conservados(d);
    if let Some(p) = f.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(t) = serde_json::to_string(l) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&f)
        {
            let _ = writeln!(f, "{t}");
        }
    }
}

// --------------------------------------------------------------- reglas

/// **`m` esta vivo a proposito** y no por un conflicto: alguien lo devolvio
/// (`devuelto`) y, quitando eso, es lo mismo que la marca vio borrar
/// (`Disco.aProposito`). No merece aviso.
pub fn a_proposito(m: &Json, visto: Option<&str>) -> bool {
    let Some(o) = m.como_objeto() else {
        return false;
    };
    if o.obtener(DEVUELTO).is_none_or(|v| matches!(v, Json::Nulo)) {
        return false;
    }
    let Some(visto) = visto else {
        return true;
    };
    let mut sin = o.clone();
    sin.quitar(DEVUELTO);
    kotlin::resumen_de(&Json::Objeto(sin)) == visto
}

/// El mensaje con `devuelto` puesto a `ahora`.
pub fn con_devuelto(m: &Json, ahora: i64) -> Json {
    let mut m = m.clone();
    kotlin::poner(&mut m, DEVUELTO, Json::numero(ahora));
    m
}

/// **La huella de lo vivo de un chat**: sus mensajes por codigo y resumen
/// (sin las marcas), su proyecto canonico y sus archivos. Es el testigo de
/// una lapida (`Disco.huellaDeVivos`).
pub fn huella_de_vivos<D: Disco + ?Sized>(d: &D, chat: &str) -> io::Result<String> {
    let vivos: Vec<_> = d
        .apuntes(chat)?
        .into_iter()
        .filter(|a| !a.borrado)
        .collect();
    let proyecto = d.proyecto_portatil(chat)?.map(|p| p.a_texto());
    let archivos = d.archivos(chat, &HashMap::new())?;
    Ok(crate::diario::huella_de_inventario(
        &vivos,
        proyecto.as_deref(),
        &archivos,
    ))
}

/// Lo vivo de un lado **es exactamente lo acordado** en `base`
/// (`Disco.igualQueLoAcordado`).
pub fn igual_que_lo_acordado(
    base: &crate::base::Base,
    mensajes: &BTreeMap<String, String>,
    proyecto: Option<&str>,
    archivos: &BTreeMap<String, String>,
) -> bool {
    if base.mensajes.is_empty() && base.archivos.is_empty() && base.proyecto.is_none() {
        return false;
    }
    if mensajes
        .iter()
        .any(|(k, r)| base.mensajes.obtener(k) != Some(r.as_str()))
    {
        return false;
    }
    if archivos
        .iter()
        .any(|(k, r)| base.archivos.obtener(k) != Some(r.as_str()))
    {
        return false;
    }
    base.proyecto.as_deref().map(crate::canonico::de) == proyecto.map(crate::canonico::de)
}

/// **¿Esta `chat` aqui tal como lo vio quien lo borro?** Si su huella es el
/// testigo de la lapida, o si no se ha tocado desde lo ultimo acordado con
/// `otro` (quien trae la lapida). Si no se puede demostrar, no. Nunca mira
/// horas (`Disco.intacto`).
pub fn intacto<D: Disco + ?Sized>(d: &D, chat: &str, l: &LapidaDeChat, otro: Option<&str>) -> bool {
    if l.visto.is_some() && huella_de_vivos(d, chat).ok().as_deref() == l.visto.as_deref() {
        return true;
    }
    let Some(base) = otro.and_then(|o| d.base(o, chat)) else {
        return false;
    };
    let Ok(apuntes) = d.apuntes(chat) else {
        return false;
    };
    let mensajes: BTreeMap<String, String> = apuntes
        .into_iter()
        .filter(|a| !a.borrado)
        .map(|a| (a.sena, a.resumen))
        .collect();
    let proyecto = d
        .proyecto_portatil(chat)
        .ok()
        .flatten()
        .map(|p| p.a_texto());
    let archivos: BTreeMap<String, String> = d
        .archivos(chat, &HashMap::new())
        .unwrap_or_default()
        .into_iter()
        .map(|a| (a.ruta, a.resumen))
        .collect();
    igual_que_lo_acordado(&base, &mensajes, proyecto.as_deref(), &archivos)
}

/// La lapida con testigo que deja borrar `chat` aqui (`Disco.borrarChat`):
/// la que llega tal cual (con su `id`), o una nueva con quien borra, el
/// nombre del proyecto y su huella. Se calcula **antes** de tocar nada.
pub fn lapida_al_borrar<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    cuando: i64,
    aparato: &str,
    lapida: Option<&LapidaDeChat>,
) -> LapidaDeChat {
    if let Some(l) = lapida {
        return LapidaDeChat {
            chat: chat.into(),
            cuando,
            ..l.clone()
        };
    }
    let id = d.identidad().ok();
    let yo = id.as_ref().map(|i| i.yo.clone()).unwrap_or_default();
    let quien = if aparato.trim().is_empty() {
        yo.id.clone()
    } else {
        aparato.to_string()
    };
    let de_nombre = if quien == yo.id {
        Some(yo.nombre.clone()).filter(|n| !n.is_empty())
    } else {
        id.as_ref()
            .and_then(|i| i.miembros.iter().find(|m| m.id == quien))
            .map(|m| m.nombre.clone())
    };
    let nombre = d
        .chats()
        .ok()
        .and_then(|cs| cs.into_iter().find(|c| c.id == chat))
        .map(|c| c.nombre)
        .filter(|n| !n.is_empty());
    LapidaDeChat {
        chat: chat.into(),
        cuando,
        aparato: quien.clone(),
        id: Some(format!("{quien}:{cuando}")),
        de_nombre,
        nombre,
        visto: huella_de_vivos(d, chat).ok(),
    }
}

/// **Las marcas de un proyecto que se borra entero** (`Disco.borrarChat`):
/// «para siempre» (sus mensajes no llenan la papelera uno a uno: el proyecto
/// vuelve entero desde su copia), con quien borro. Lo llama quien borra el
/// chat, despues de dejar las marcas.
pub fn marcas_del_chat_borrado<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    claves: &[String],
    l: &LapidaDeChat,
) -> io::Result<()> {
    let claves: HashSet<&str> = claves.iter().map(String::as_str).collect();
    let marcas = d.marcas();
    let nuevas: Vec<Marca> = marcas
        .iter()
        .map(|m| {
            let mut m = m.clone();
            if m.chat == chat && m.uid.as_deref().is_some_and(|u| claves.contains(u)) && !m.fin {
                m.fin = true;
                if m.aparato.is_none() {
                    m.aparato = Some(l.aparato.clone()).filter(|a| !a.trim().is_empty());
                    m.de_nombre = l.de_nombre.clone();
                }
            }
            m
        })
        .collect();
    if nuevas != marcas {
        d.escribir_marcas(&nuevas)?;
    }
    quitar_avisos(d, chat, None);
    Ok(())
}

/// **Borrar un chat compartido con otras personas es salir de el**
/// (Android 0.245, `Disco.borrarChat`): a ellas no se les borra nada. Antes
/// este aparato seguia dentro, y la vuelta siguiente con una de ellas le
/// borraba los mensajes uno a uno y le dejaba el chat vacio.
pub fn salir_del_compartido<D: Disco + ?Sized>(d: &D, chat: &str, ahora: i64) {
    let c = crate::compartidos::CompartidosEnDisco::nuevo(&d.raiz());
    let Some(suyo) = c.de(chat) else {
        return;
    };
    let Ok(yo) = c.yo_de(d) else {
        return;
    };
    if crate::compartidos::dentro(&suyo, &yo.id)
        && let Ok(fuera) = crate::compartidos::quitar(&suyo, &yo, &yo.id, ahora)
    {
        let _ = c.poner(&fuera);
    }
}

// ------------------------------------------------------------- acciones

/// **`Disco.aplicarMensajes` con lo que se sabe de cada borrado** (Android
/// 0.245). Hace lo de siempre y ademas:
///
/// - lo que se va, a la papelera con su adjunto y lo anotado (salvo un «para
///   siempre»), con quien lo borro;
/// - las marcas que deja llevan quien, cuando y su testigo, de `sabido` o de
///   quien lo manda; una marca de algo que aqui nunca hubo se guarda igual
///   (para pasarla) y un «para siempre» saca lo suyo de la papelera;
/// - lo que llega vivo y aqui tenia marca gano a la marca: sale de la
///   papelera y, si no lo devolvieron a proposito, queda su aviso.
pub fn aplicar_sabiendo<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    poner: &[String],
    borrar: &[String],
    ahora: i64,
    sabido: &Sabido<'_>,
) -> io::Result<()> {
    aplicar_sabiendo_con_grupos(d, chat, poner, borrar, ahora, sabido, &HashMap::new())
}

/// [aplicar_sabiendo] diciendo con que contenedor se fue cada uno
/// (`uid` → codigo unico del contenedor), para que vayan juntos a la
/// papelera.
pub fn aplicar_sabiendo_con_grupos<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    poner: &[String],
    borrar: &[String],
    ahora: i64,
    sabido: &Sabido<'_>,
    grupos: &HashMap<String, String>,
) -> io::Result<()> {
    aplicar_sabiendo_por(
        d,
        chat,
        poner,
        borrar,
        ahora,
        sabido,
        grupos,
        &HashSet::new(),
        &|| d.aplicar_mensajes(chat, poner, borrar, ahora),
    )
}

/// [aplicar_sabiendo_con_grupos] con otra forma de aplicar (la de la valla
/// de un chat compartido, que aparta lo que es de otro chat) y sin mover a
/// la papelera los ficheros de `no_mover`.
#[allow(clippy::too_many_arguments)]
pub fn aplicar_sabiendo_por<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    poner: &[String],
    borrar: &[String],
    ahora: i64,
    sabido: &Sabido<'_>,
    grupos: &HashMap<String, String>,
    no_mover: &HashSet<PathBuf>,
    aplicar: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
    if crate::turno::es_local(Some(chat)) {
        return aplicar();
    }
    let por_uid: HashMap<&str, &Marca> = sabido
        .marcas
        .iter()
        .filter(|m| m.chat == chat)
        .filter_map(|m| m.uid.as_deref().map(|u| (u, m)))
        .collect();
    if poner.is_empty() && borrar.is_empty() && por_uid.is_empty() {
        return Ok(());
    }
    let viejas = d.marcas();
    let vivos = d.mensajes_por_clave(chat)?;
    let aqui: HashSet<&str> = vivos.iter().map(|(k, _)| k.as_str()).collect();
    let llegan: Vec<Json> = poner
        .iter()
        .filter_map(|t| kotlin::mensaje_de_texto(t))
        .filter(|m| kotlin::chat_de(m) == chat)
        .collect();
    let claves_llegan: HashSet<String> = llegan.iter().map(kotlin::unico).collect();
    let quitar: HashSet<&str> = borrar.iter().map(String::as_str).collect();

    // La ultima marca de este chat por codigo (lo que daba buscarla de atras
    // adelante en `viejas`): buscar por cada clave era recorrerlas enteras una
    // vez por clave (Android 0.261, f9422711).
    let mut ultima_vieja: HashMap<&str, &Marca> = HashMap::new();
    for mk in viejas.iter().filter(|mk| mk.chat == chat) {
        if let Some(u) = mk.uid.as_deref() {
            ultima_vieja.insert(u, mk);
        }
    }

    // Lo que llega vivo y aqui tenia marca: gano a la marca.
    let mut nuevos_avisos: Vec<AvisoDeBorrado> = Vec::new();
    let mut en_la_papelera: Option<Vec<Tirado>> = None;
    for m in &llegan {
        let k = kotlin::unico(m);
        if aqui.contains(k.as_str()) {
            continue;
        }
        // Llego a este chat desde otro (se movio en el otro aparato): lo que
        // se aparto al quitarlo del de antes vuelve con el.
        let lista = en_la_papelera.get_or_insert_with(|| papelera(d));
        for t in lista.iter().filter(|t| t.uid == k && t.chat != chat) {
            d.diario().archivos(&sacar(d, t));
        }
        let Some(mk) = ultima_vieja.get(k.as_str()).copied() else {
            continue;
        };
        if let Some(t) = tirado(d, chat, &k) {
            d.diario().archivos(&sacar(d, &t));
        }
        if !a_proposito(m, mk.visto.as_deref()) {
            nuevos_avisos.push(AvisoDeBorrado {
                chat: chat.into(),
                uid: Some(k.clone()),
                aparato: mk.aparato.clone(),
                de_nombre: mk.de_nombre.clone(),
                cuando: mk.cuando,
                ..Default::default()
            });
        }
    }

    // Lo que se va, a la papelera antes de que se borre su adjunto.
    let idos: Vec<&(String, Json)> = vivos
        .iter()
        .filter(|(k, _)| quitar.contains(k.as_str()) && !claves_llegan.contains(k))
        .collect();
    if !idos.is_empty() {
        let mut quedan: HashSet<String> = vivos
            .iter()
            .filter(|(k, _)| !quitar.contains(k.as_str()))
            .map(|(_, m)| m)
            .chain(llegan.iter())
            .filter_map(adjunto_de)
            .collect();
        if !no_mover.is_empty() {
            for (_, m) in &idos {
                if let Some(r) = adjunto_de(m)
                    && no_mover.contains(&d.ruta(chat, &r))
                {
                    quedan.insert(r);
                }
            }
            for rel in d.anotado(chat) {
                if no_mover.contains(&d.ruta(chat, &rel)) {
                    quedan.insert(rel);
                }
            }
        }
        let mut fuera = Vec::new();
        let mut grupos = grupos.clone();
        if idos.len() > 1 && grupos.is_empty() {
            let lista: Vec<Json> = idos.iter().map(|(_, m)| m.clone()).collect();
            grupos = d.grupos_para_la_papelera(&lista);
        }
        for (k, m) in &idos {
            let s = por_uid.get(k.as_str());
            if s.is_some_and(|s| s.fin) {
                continue;
            }
            let aparato = s
                .and_then(|s| s.aparato.clone())
                .or_else(|| sabido.quien.map(|q| q.id.clone()));
            let de_nombre = s
                .and_then(|s| s.de_nombre.clone())
                .or_else(|| sabido.quien.map(|q| q.nombre.clone()));
            let cuando = s.map_or(ahora, |s| s.cuando);
            let id = kotlin::cadena(m, "id").unwrap_or_default();
            fuera.extend(meter(
                d,
                chat,
                m,
                cuando,
                aparato.as_deref(),
                de_nombre.as_deref(),
                &quedan,
                ahora,
                grupos.get(id).map(String::as_str),
            )?);
        }
        d.diario().archivos(&fuera);
    }

    aplicar()?;

    // Las marcas, con lo que se sabe de cada una.
    let marcas = d.marcas();
    let mut nuevas = marcas.clone();
    let ya: HashSet<(String, String)> = viejas
        .iter()
        .filter_map(|m| m.uid.clone().map(|u| (m.chat.clone(), u)))
        .collect();
    // Sin repetir, con un conjunto (en la lista era recorrerla por cada una).
    let mut claves: Vec<&str> = borrar.iter().map(String::as_str).collect();
    let mut en_claves: HashSet<&str> = claves.iter().copied().collect();
    for k in por_uid.keys() {
        if en_claves.insert(k) {
            claves.push(k);
        }
    }
    // Donde esta la ultima marca de cada codigo de este chat en `nuevas` (que
    // empieza siendo `marcas` y solo crece por el final), sin recorrerla por
    // cada clave; y cada mensaje vivo por su clave, el primero, si hace falta.
    let mut sitios: HashMap<&str, usize> = HashMap::new();
    for (i, mk) in marcas.iter().enumerate() {
        if mk.chat == chat
            && let Some(u) = mk.uid.as_deref()
        {
            sitios.insert(u, i);
        }
    }
    let mut vivo_por_clave: Option<HashMap<&str, &Json>> = None;
    for k in claves {
        if claves_llegan.contains(k) {
            continue;
        }
        let s = por_uid.get(k).copied();
        let recien = !ya.contains(&(chat.to_string(), k.to_string()));
        let sitio = sitios.get(k).copied();
        match sitio {
            Some(i) if recien => {
                let mk = &mut nuevas[i];
                if let Some(s) = s {
                    if mk.sena.is_empty() {
                        mk.sena = s.sena.clone();
                    }
                    mk.cuando = s.cuando;
                    mk.aparato = s.aparato.clone();
                    mk.de_nombre = s.de_nombre.clone();
                    mk.visto = s.visto.clone().or(mk.visto.take());
                    mk.fin = s.fin;
                } else if let Some(q) = sabido.quien {
                    mk.aparato = Some(q.id.clone());
                    mk.de_nombre = Some(q.nombre.clone());
                }
                // El testigo, del mensaje portatil tal como estaba aqui.
                let vivo = || {
                    let mut mapa = HashMap::with_capacity(vivos.len());
                    for (x, m) in &vivos {
                        mapa.entry(x.as_str()).or_insert(m);
                    }
                    mapa
                };
                if mk.visto.is_none()
                    && let Some(m) = vivo_por_clave.get_or_insert_with(vivo).get(k)
                {
                    mk.visto = Some(kotlin::resumen_de(m));
                }
            }
            Some(i) => {
                // Un «para siempre» que llega para algo ya borrado aqui.
                if s.is_some_and(|s| s.fin) && !nuevas[i].fin {
                    nuevas[i].fin = true;
                }
            }
            None => {
                // Una marca de algo que aqui nunca hubo: se guarda para
                // pasarla a un tercero que si lo tenga.
                if let Some(s) = s {
                    nuevas.push(Marca {
                        chat: chat.into(),
                        ..s.clone()
                    });
                    if s.uid.as_deref() == Some(k) {
                        sitios.insert(k, nuevas.len() - 1);
                    }
                }
            }
        }
    }
    if nuevas != marcas {
        d.escribir_marcas(&nuevas)?;
    }
    // Lo que estaba en la papelera de algo que alguien borro para siempre.
    for mk in nuevas.iter().filter(|m| m.chat == chat && m.fin) {
        if let Some(t) = mk.uid.as_deref().and_then(|u| tirado(d, chat, u)) {
            tirar(d, &t);
        }
    }
    // Los avisos: fuera los de lo que se fue, dentro los nuevos.
    let fuera: HashSet<String> = idos.iter().map(|(k, _)| k.clone()).collect();
    if !nuevos_avisos.is_empty() || !fuera.is_empty() {
        let nuevos: HashSet<String> = nuevos_avisos.iter().filter_map(|a| a.uid.clone()).collect();
        cambiar_avisos(d, |l| {
            l.into_iter()
                .filter(|a| {
                    !(a.chat == chat
                        && a.uid
                            .as_ref()
                            .is_some_and(|u| fuera.contains(u) || nuevos.contains(u)))
                })
                .chain(nuevos_avisos)
                .collect()
        });
    }
    Ok(())
}

/// **«Restaurar» de la papelera** (`Disco.devolver`): el mensaje vuelve a su
/// chat con `devuelto` (distinto de lo que se borro: gana a las marcas de
/// los demas aparatos y viaja como un cambio), sus archivos a su sitio, y la
/// marca de aqui se quita. Un contenedor vuelve con todo lo suyo. Devuelve si
/// estaba.
pub fn devolver<D: Disco + ?Sized>(d: &D, chat: &str, uid: &str, ahora: i64) -> io::Result<bool> {
    devolver_varios(d, chat, &HashSet::from([uid.to_string()]), ahora)
}

/// **Varios de una vez** (Android 29-nov-2026, el «Deshacer» del chat): todo
/// lo de la papelera de `chat` cuyo codigo o grupo esta en `claves`, en una
/// sola escritura. Devuelve si volvio algo.
pub fn devolver_varios<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    claves: &HashSet<String>,
    ahora: i64,
) -> io::Result<bool> {
    if claves.is_empty() {
        return Ok(false);
    }
    let tirados: Vec<Tirado> = papelera(d)
        .into_iter()
        .filter(|t| {
            t.chat == chat
                && (claves.contains(&t.uid) || t.grupo.as_ref().is_some_and(|g| claves.contains(g)))
        })
        .collect();
    if tirados.is_empty() {
        return Ok(false);
    }
    let hay: HashSet<String> = d
        .mensajes_por_clave(chat)?
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let mut repuestos = Vec::new();
    let mut poner = Vec::new();
    let mut uids = HashSet::new();
    for t in &tirados {
        let Some(m) = t.mensaje() else {
            continue;
        };
        repuestos.extend(sacar(d, t));
        uids.insert(t.uid.clone());
        if !hay.contains(&t.uid) {
            poner.push(con_devuelto(&m, ahora).a_texto());
        }
    }
    if uids.is_empty() {
        return Ok(false);
    }
    d.diario().archivos(&repuestos);
    // Al llegar pierden su marca (`marcas_tras_aplicar`); las de lo que ya
    // estaba, tambien.
    d.aplicar_mensajes(chat, &poner, &[], ahora)?;
    let marcas = d.marcas();
    let quedan: Vec<Marca> = marcas
        .iter()
        .filter(|m| !(m.chat == chat && m.uid.as_ref().is_some_and(|u| uids.contains(u))))
        .cloned()
        .collect();
    if quedan.len() != marcas.len() {
        d.escribir_marcas(&quedan)?;
    }
    for u in &uids {
        quitar_avisos(d, chat, Some(u));
    }
    Ok(true)
}

/// **«Borrar para siempre»** (`Disco.borrarParaSiempre`): fuera de la
/// papelera de aqui y, con `fin` en la marca, de la de los demas. Un
/// contenedor, con todo lo que se fue con el.
pub fn borrar_para_siempre<D: Disco + ?Sized>(d: &D, chat: &str, uid: &str) -> io::Result<()> {
    let mut uids: HashSet<String> = HashSet::from([uid.to_string()]);
    for t in del_grupo(d, chat, uid) {
        tirar(d, &t);
        uids.insert(t.uid);
    }
    let marcas = d.marcas();
    if marcas
        .iter()
        .any(|m| m.chat == chat && m.uid.as_ref().is_some_and(|u| uids.contains(u)) && !m.fin)
    {
        let nuevas: Vec<Marca> = marcas
            .into_iter()
            .map(|mut m| {
                if m.chat == chat && m.uid.as_ref().is_some_and(|u| uids.contains(u)) {
                    m.fin = true;
                }
                m
            })
            .collect();
        d.escribir_marcas(&nuevas)?;
    }
    Ok(())
}

/// **«Vaciar la papelera»**: todo para siempre. Devuelve cuantos.
pub fn vaciar_papelera<D: Disco + ?Sized>(d: &D) -> io::Result<usize> {
    let todo = papelera(d);
    for t in &todo {
        borrar_para_siempre(d, &t.chat, &t.uid)?;
    }
    Ok(todo.len())
}

/// **«Conservar» lo que sobrevivio a un borrado**: se queda y ya; el aviso
/// se va. Si es un mensaje, lleva `devuelto` para que gane a las marcas que
/// queden por ahi.
pub fn conservar_mensaje<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    uid: &str,
    ahora: i64,
) -> io::Result<()> {
    if let Some((_, m)) = d
        .mensajes_por_clave(chat)?
        .into_iter()
        .find(|(k, _)| k == uid)
    {
        d.aplicar_mensajes(chat, &[con_devuelto(&m, ahora).a_texto()], &[], ahora)?;
    }
    quitar_avisos(d, chat, Some(uid));
    Ok(())
}

/// **«Borrar» lo que sobrevivio a un borrado**: se borra de verdad, ahora
/// con el testigo de lo que hay: se borra en todos.
pub fn borrar_mensaje<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    uid: &str,
    ahora: i64,
) -> io::Result<()> {
    let yo = d.identidad().ok().map(|i| i.yo);
    let marcas: Vec<Marca> = d
        .mensajes_por_clave(chat)?
        .into_iter()
        .filter(|(k, _)| k == uid)
        .flat_map(|(_, m)| crate::disco::marcas_de_quien(chat, &[m], ahora, yo.as_ref()))
        .collect();
    aplicar_sabiendo(
        d,
        chat,
        &[],
        &[uid.to_string()],
        ahora,
        &Sabido {
            marcas: &marcas,
            quien: yo.as_ref(),
        },
    )?;
    quitar_avisos(d, chat, Some(uid));
    Ok(())
}

/// **Se levanta la lapida de aqui porque el proyecto sigue vivo en otro
/// aparato a proposito** (`Disco.levantarLapida`): fuera la lapida y, con
/// `con_sus_marcas`, las marcas de sus mensajes que dejo borrarlo (las «para
/// siempre» de esa misma hora); apuntada como no cumplida.
pub fn levantar_lapida<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    con_sus_marcas: bool,
) -> io::Result<()> {
    let Some(l) = d.lapidas().into_iter().find(|l| l.chat == chat) else {
        return Ok(());
    };
    anotar_conservado(d, &l);
    if con_sus_marcas {
        let marcas = d.marcas();
        let quedan: Vec<Marca> = marcas
            .iter()
            .filter(|m| !(m.chat == chat && m.fin && m.cuando == l.cuando))
            .cloned()
            .collect();
        if quedan.len() != marcas.len() {
            d.escribir_marcas(&quedan)?;
        }
    }
    d.quitar_lapida(chat)?;
    quitar_avisos(d, chat, None);
    Ok(())
}

/// **Un proyecto con lapida que aqui vuelve a existir** (se creo otra vez
/// con el mismo id): la lapida ya no vale. Lo llama cada vuelta al empezar
/// (`Disco.repasarLapidas`).
pub fn repasar_lapidas<D: Disco + ?Sized>(d: &D) -> io::Result<()> {
    let lapidas = d.lapidas();
    if lapidas.is_empty() {
        return Ok(());
    }
    let vivos: HashSet<String> = d.chats()?.into_iter().map(|c| c.id).collect();
    for l in lapidas {
        if l.chat != crate::disco::GENERAL && vivos.contains(&l.chat) {
            levantar_lapida(d, &l.chat, false)?;
        }
    }
    Ok(())
}

/// **«Conservar» un proyecto que se borro en otro aparato**
/// (`Disco.conservarChat`): sus mensajes pasan a llevar `devuelto`, la
/// lapida queda apuntada como no cumplida para que quien la tenga la levante.
pub fn conservar_chat<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    lapida: Option<&LapidaDeChat>,
    ahora: i64,
) -> io::Result<()> {
    let poner: Vec<String> = d
        .mensajes_por_clave(chat)?
        .into_iter()
        .map(|(_, m)| con_devuelto(&m, ahora).a_texto())
        .collect();
    if !poner.is_empty() {
        d.aplicar_mensajes(chat, &poner, &[], ahora)?;
    }
    let mia = d.lapidas().into_iter().find(|l| l.chat == chat);
    if let Some(l) = lapida.or(mia.as_ref()) {
        anotar_conservado(d, l);
    }
    if mia.is_some() {
        levantar_lapida(d, chat, true)?;
    }
    quitar_avisos(d, chat, None);
    Ok(())
}

/// Antes de cada vuelta (`antesDeLaVuelta`): las lapidas de lo que volvio a
/// existir y lo que caduco de la papelera.
pub fn antes_de_la_vuelta<D: Disco + ?Sized>(d: &D, ahora: i64) {
    let _ = repasar_lapidas(d);
    caducar(d, ahora);
}

/// Un aparato del grupo que lleva mucho sin sincronizar con este.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dormido {
    pub aparato: Aparato,
    pub dias: i64,
}

/// Los aparatos del grupo que llevan [DIAS_DORMIDO] dias o mas sin
/// sincronizar con este: pueden traer cosas que aqui ya se borraron. Los que
/// nunca se vieron no cuentan.
pub fn dormidos<D: Disco + ?Sized>(d: &D, ahora: i64) -> Vec<Dormido> {
    let Ok(id) = d.identidad() else {
        return Vec::new();
    };
    let mut v: Vec<Dormido> = id
        .miembros
        .iter()
        .filter(|a| a.id != id.yo.id)
        .filter_map(|a| {
            let vez = d.ultima_vez(&a.id);
            if vez <= 0 {
                return None;
            }
            let dias = (ahora - vez) / DIA;
            (dias >= DIAS_DORMIDO).then(|| Dormido {
                aparato: a.clone(),
                dias,
            })
        })
        .collect();
    v.sort_by_key(|d| std::cmp::Reverse(d.dias));
    v
}

#[cfg(test)]
mod pruebas;
