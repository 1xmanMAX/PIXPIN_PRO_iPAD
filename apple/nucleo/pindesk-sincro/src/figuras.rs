//! **Las figuras propias al sincronizar** (Android `FigurasQueViajan.kt`,
//! 5-dic-2026, el usuario: «que todas esas fotos y pegatinas sean
//! sincronizables»). Son los PNG de «Mias» en
//! `<datos>/figuras-propias/<id>.png` (`files/figuras-propias/` en el
//! movil), que no son de ningun chat: van en un paso propio de cada vuelta,
//! detras de la galeria. Un aparato que no lo conoce (un PinDesk de antes)
//! contesta «No sé qué es «figuras»» y se sigue sin ellas.
//!
//! **Las figuras vectoriales** (Android `94caf066`, «Tomar del PDF»): un
//! SVG propio `<id>.svg` viaja igual. Su extension va en la entrada
//! ([`Entrada::ext`], que no se escribe si es `png`: un registro de antes
//! vale igual y un aparato de antes la ignora) y, al guardar una que llega,
//! se mira ademas su contenido ([`extension_de`]).
//!
//! Cada aparato lleva su registro en `sincro/figuras-propias.json`:
//!
//! - **las entradas**: cada figura que se conoce, con el resumen de sus
//!   bytes, su largo, su hora y, si se borro, cuando (la lapida, que se queda
//!   para que no vuelva);
//! - **las que habia aqui** la ultima vez que se miro ([`Estado::tenia`]):
//!   si una de esas ya no esta en la carpeta, se borro aqui y se borra en
//!   todos. Una que nunca llego no esta en la lista: se pide, no se borra.
//!
//! Al juntar, una figura borrada en cualquier lado queda borrada, y **dos
//! figuras con los mismos bytes** (el mismo recorte pegado en los dos
//! aparatos antes de sincronizar) se quedan en una: la de nombre menor, que
//! es la misma eleccion en los dos lados.
//!
//! ```text
//! dirige → {"t":"figuras"}                          ← {"figuras":"[entradas]","tengo":[ids]}
//!          {"t":"figurasjuntas","parche":"[juntas]"} ← {}   (el otro borra lo borrado)
//!          {"t":"damefigura","ruta":id}             ← {"bytes":N} + TROZOS + cola
//!          {"t":"ponfigura","ruta":id,"bytes":N} + TROZOS + cola  ← {"saltado":…}
//! ```
//!
//! El cable es el de Android byte a byte (los nombres de los campos, los que
//! no se escriben si van vacios): lo prueban las pruebas de este modulo.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Lo que se pide para empezar.
pub const PETICION: &str = "figuras";
/// Lo juntado, para que el otro lo guarde.
pub const JUNTAS: &str = "figurasjuntas";
/// «Dame esta figura».
pub const DAME: &str = "damefigura";
/// «Toma esta figura».
pub const PON: &str = "ponfigura";

/// La carpeta de las figuras, dentro de la raiz de los datos.
pub const CARPETA: &str = "figuras-propias";
/// El registro, dentro de la raiz de los datos.
pub const REGISTRO: &str = "sincro/figuras-propias.json";

/// La extension de las de siempre (un PNG).
pub const PNG: &str = "png";
/// La de una figura vectorial (el SVG propio de «Tomar del PDF»).
pub const SVG: &str = "svg";
/// Las extensiones que viajan.
pub const EXTENSIONES: [&str; 2] = [PNG, SVG];

/// Si una peticion es de las figuras.
pub fn es_de_figuras(t: &str) -> bool {
    matches!(t, PETICION | JUNTAS | DAME | PON)
}

fn es_vacio(s: &str) -> bool {
    s.is_empty()
}

fn es_cero(n: &i64) -> bool {
    *n == 0
}

fn es_png(s: &str) -> bool {
    s == PNG
}

fn png() -> String {
    PNG.into()
}

/// Una figura que se conoce (`FigurasQueViajan.Entrada`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entrada {
    pub id: String,
    /// El SHA-256 de sus bytes.
    #[serde(skip_serializing_if = "es_vacio")]
    pub resumen: String,
    #[serde(skip_serializing_if = "es_cero")]
    pub bytes: i64,
    /// Su hora (la del fichero): el orden en «Mias».
    #[serde(skip_serializing_if = "es_cero")]
    pub cuando: i64,
    /// Cuando se borro; `None` si sigue viva.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrada: Option<i64>,
    /// Su extension: `png` (las de siempre; no se escribe, asi un registro
    /// de antes vale igual) o `svg` (una figura vectorial). Un aparato de
    /// antes la ignora; al guardar se mira ademas el contenido.
    #[serde(skip_serializing_if = "es_png", default = "png")]
    pub ext: String,
}

impl Default for Entrada {
    fn default() -> Entrada {
        Entrada {
            id: String::new(),
            resumen: String::new(),
            bytes: 0,
            cuando: 0,
            borrada: None,
            ext: png(),
        }
    }
}

impl Entrada {
    pub fn nueva(id: &str) -> Entrada {
        Entrada {
            id: id.into(),
            ..Default::default()
        }
    }

    pub fn viva(&self) -> bool {
        self.borrada.is_none()
    }
}

/// El registro de este aparato.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Estado {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entradas: Vec<Entrada>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub tenia: BTreeSet<String>,
}

impl Estado {
    pub fn por_id(&self) -> HashMap<String, Entrada> {
        self.entradas
            .iter()
            .map(|e| (e.id.clone(), e.clone()))
            .collect()
    }
}

static CERROJO: Mutex<()> = Mutex::new(());

pub fn entradas_a_texto(l: &[Entrada]) -> String {
    serde_json::to_string(l).unwrap_or_else(|_| "[]".into())
}

/// Lo que no se entiende es una lista vacia, como en Android.
pub fn entradas_de_texto(t: &str) -> Vec<Entrada> {
    serde_json::from_str(t).unwrap_or_default()
}

pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join(CARPETA)
}

/// El id que viene del otro, comprobado: nada de rutas, solo letras y
/// cifras ASCII, guiones y subrayados.
pub fn es_id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn id_valido(id: Option<&str>) -> Result<String, String> {
    match id {
        Some(i) if es_id_valido(i) => Ok(i.to_string()),
        _ => Err("Nombre de figura no válido".into()),
    }
}

/// Las figuras que hay de verdad en la carpeta, por su id.
pub fn locales(raiz: &Path) -> BTreeMap<String, PathBuf> {
    let Ok(l) = std::fs::read_dir(carpeta(raiz)) else {
        return BTreeMap::new();
    };
    l.flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let n = e.file_name().to_str()?.to_string();
            let (id, ext) = n.rsplit_once('.')?;
            (EXTENSIONES.contains(&ext) && es_id_valido(id)).then(|| (id.to_string(), e.path()))
        })
        .collect()
}

fn leer_sin_cerrojo(raiz: &Path) -> Estado {
    std::fs::read(raiz.join(REGISTRO))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn leer(raiz: &Path) -> Estado {
    let _c = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    leer_sin_cerrojo(raiz)
}

fn cambiar(raiz: &Path, f: impl FnOnce(Estado) -> Estado) -> io::Result<Estado> {
    let _c = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    let nuevo = f(leer_sin_cerrojo(raiz));
    let ruta = raiz.join(REGISTRO);
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = raiz.join(format!("{REGISTRO}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(&nuevo).map_err(io::Error::other)?)?;
    std::fs::rename(&tmp, &ruta)?;
    Ok(nuevo)
}

pub fn resumen_de(f: &Path) -> io::Result<String> {
    crate::disco::sha256_de(&mut std::fs::File::open(f)?)
}

fn largo_y_hora(f: &Path) -> (i64, i64) {
    std::fs::metadata(f).map_or((0, 0), |m| (m.len() as i64, crate::disco::milis(&m)))
}

/// **Lo de aqui, al dia** (`ponerAlDia`): las figuras nuevas entran en el
/// registro (con su resumen, que solo se recalcula si cambio el largo), las
/// que habia y ya no estan quedan borradas desde `ahora`, y lo borrado que
/// siga en la carpeta se quita (la lapida manda).
pub fn poner_al_dia(raiz: &Path, ahora: i64) -> io::Result<Estado> {
    let aqui = locales(raiz);
    let mut quitadas = false;
    let e = cambiar(raiz, |antes| {
        let por_id = antes.por_id();
        let mut salida: BTreeMap<String, Entrada> = antes
            .entradas
            .iter()
            .map(|e| (e.id.clone(), e.clone()))
            .collect();
        for (id, f) in &aqui {
            let (largo, hora) = largo_y_hora(f);
            match por_id.get(id) {
                Some(p) if !p.viva() => {
                    let _ = std::fs::remove_file(f);
                    quitadas = true;
                }
                // Una figura no se cambia (se hace otra): con el mismo
                // largo, es la misma. La hora puede bailar de un sistema de
                // ficheros a otro y no obliga a releerla.
                Some(p) if p.bytes == largo && !p.resumen.is_empty() => {}
                _ => {
                    if let Ok(resumen) = resumen_de(f) {
                        salida.insert(
                            id.clone(),
                            Entrada {
                                id: id.clone(),
                                resumen,
                                bytes: largo,
                                cuando: hora,
                                borrada: None,
                                ext: extension_del_nombre(f),
                            },
                        );
                    }
                }
            }
        }
        for id in &antes.tenia {
            if let Some(en) = salida.get_mut(id)
                && en.viva()
                && !aqui.contains_key(id)
            {
                en.borrada = Some(ahora);
            }
        }
        let tenia = aqui
            .keys()
            .filter(|id| salida.get(*id).is_some_and(Entrada::viva))
            .cloned()
            .collect();
        Estado {
            entradas: salida.into_values().collect(),
            tenia,
        }
    })?;
    if quitadas {
        let por_id = e.por_id();
        let tenia = locales(raiz)
            .into_keys()
            .filter(|id| por_id.get(id).is_some_and(Entrada::viva))
            .collect();
        return Ok(Estado { tenia, ..e });
    }
    Ok(e)
}

/// **Lo de los dos, junto** (`juntar`; lo mismo se llame en el orden que
/// sea): lo borrado en cualquiera, borrado (con la hora mas temprana), y de
/// dos figuras con los mismos bytes, la de nombre menor.
pub fn juntar(a: &[Entrada], b: &[Entrada]) -> Vec<Entrada> {
    let mut todas: Vec<&Entrada> = a.iter().chain(b).collect();
    // Estable, como `sortedBy` de Kotlin.
    todas.sort_by(|x, y| x.id.cmp(&y.id));
    let mut por_id: BTreeMap<String, Entrada> = BTreeMap::new();
    for e in todas {
        let nueva = match por_id.get(&e.id) {
            None => e.clone(),
            Some(ya) => match (ya.borrada, e.borrada) {
                (Some(y), Some(x)) => {
                    if x < y {
                        e.clone()
                    } else {
                        ya.clone()
                    }
                }
                (Some(_), None) => ya.clone(),
                (None, Some(_)) => e.clone(),
                // Las dos vivas y distintas (no deberia pasar: el nombre
                // lleva azar): la del resumen menor. Con el mismo resumen,
                // la que sabe que es vectorial (uno de antes no lo apunta).
                (None, None) if e.resumen == ya.resumen => {
                    if e.ext != PNG {
                        e.clone()
                    } else {
                        ya.clone()
                    }
                }
                (None, None) => {
                    if e.resumen < ya.resumen {
                        e.clone()
                    } else {
                        ya.clone()
                    }
                }
            },
        };
        por_id.insert(e.id.clone(), nueva);
    }
    // Las repetidas: queda la de id menor; las demas, borradas a la hora mas
    // tardia del grupo (la misma en los dos).
    let mut grupos: HashMap<String, Vec<String>> = HashMap::new();
    for e in por_id
        .values()
        .filter(|e| e.viva() && !e.resumen.is_empty())
    {
        grupos
            .entry(e.resumen.clone())
            .or_default()
            .push(e.id.clone());
    }
    for ids in grupos.values().filter(|g| g.len() >= 2) {
        let cuando = ids.iter().map(|i| por_id[i].cuando).max().unwrap_or(0);
        let mut ids = ids.clone();
        ids.sort();
        for id in &ids[1..] {
            if let Some(e) = por_id.get_mut(id) {
                e.borrada = Some(cuando);
            }
        }
    }
    por_id.into_values().collect()
}

/// **Lo juntado, aqui** (`aplicarJuntas`): se guarda el registro y se quitan
/// de la carpeta las borradas. Devuelve cuantas se quitaron.
pub fn aplicar_juntas(raiz: &Path, juntas: &[Entrada]) -> io::Result<usize> {
    let por_id: HashMap<&str, &Entrada> = juntas.iter().map(|e| (e.id.as_str(), e)).collect();
    let mut quitadas = 0;
    for (id, f) in locales(raiz) {
        if por_id.get(id.as_str()).is_some_and(|e| !e.viva()) && std::fs::remove_file(f).is_ok() {
            quitadas += 1;
        }
    }
    let aqui: BTreeSet<String> = locales(raiz)
        .into_keys()
        .filter(|id| por_id.get(id.as_str()).is_none_or(|e| e.viva()))
        .collect();
    cambiar(raiz, |_| Estado {
        entradas: juntas.to_vec(),
        tenia: aqui,
    })?;
    Ok(quitadas)
}

/// Las vivas que `mias` no tiene: hay que traerlas.
pub fn que_traer(juntas: &[Entrada], mias: &BTreeSet<String>) -> Vec<Entrada> {
    juntas
        .iter()
        .filter(|e| e.viva() && !mias.contains(&e.id))
        .cloned()
        .collect()
}

/// Las vivas que tengo y `suyas` no: hay que mandarlas.
pub fn que_mandar(
    juntas: &[Entrada],
    mias: &BTreeSet<String>,
    suyas: &BTreeSet<String>,
) -> Vec<Entrada> {
    juntas
        .iter()
        .filter(|e| e.viva() && mias.contains(&e.id) && !suyas.contains(&e.id))
        .cloned()
        .collect()
}

/// El fichero de una figura de aqui; `None` si no esta.
pub fn abrir(raiz: &Path, id: &str) -> Option<PathBuf> {
    if !es_id_valido(id) {
        return None;
    }
    EXTENSIONES
        .iter()
        .map(|x| carpeta(raiz).join(format!("{id}.{x}")))
        .find(|f| f.is_file())
}

/// La extension del nombre de `f` (`svg` o, si no, `png`).
fn extension_del_nombre(f: &Path) -> String {
    match f.extension().and_then(|x| x.to_str()) {
        Some(x) if x.eq_ignore_ascii_case(SVG) => SVG.into(),
        _ => png(),
    }
}

/// **La extension por el contenido** (`extensionDe`): `svg` si empieza
/// (tras blancos y la marca de UTF-8) por `<`, si no `png`.
pub fn extension_de_bytes(b: &[u8]) -> &'static str {
    match b
        .iter()
        .find(|c| !matches!(c, b' ' | b'\n' | b'\r' | b'\t' | 0xEF | 0xBB | 0xBF))
    {
        Some(b'<') => SVG,
        _ => PNG,
    }
}

/// [`extension_de_bytes`] de los primeros bytes del fichero `f`.
pub fn extension_de(f: &Path) -> &'static str {
    use std::io::Read;
    let mut ini = [0u8; 64];
    let n = std::fs::File::open(f)
        .and_then(|mut a| a.read(&mut ini))
        .unwrap_or(0);
    extension_de_bytes(&ini[..n])
}

/// **Guarda una que llega** (`guardar`): primero aparte y, si sus bytes son
/// los que dice su entrada, en su sitio con su hora. Desde ahora es de las
/// que hay aqui (si se borra, se borra en todos). `escribir` vuelca los
/// trozos y dice si llegaron enteros; sus errores (la red) se devuelven
/// tal cual. Devuelve si quedo entera.
pub fn guardar<E>(
    raiz: &Path,
    e: &Entrada,
    escribir: impl FnOnce(&mut dyn Write) -> Result<bool, E>,
) -> Result<Result<bool, E>, io::Error> {
    let dir = carpeta(raiz);
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(".{}.llegando", e.id));
    let mut f = std::fs::File::create(&tmp)?;
    let bien = match escribir(&mut f) {
        Ok(b) => b,
        Err(err) => {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            return Ok(Err(err));
        }
    };
    let escrito = f.flush().and_then(|_| f.sync_all());
    drop(f);
    let bien = bien
        && escrito.is_ok()
        && (e.resumen.is_empty() || resumen_de(&tmp).is_ok_and(|r| r == e.resumen));
    if !bien {
        let _ = std::fs::remove_file(&tmp);
        return Ok(Ok(false));
    }
    let ext = extension_de(&tmp);
    let destino = dir.join(format!("{}.{ext}", e.id));
    // La misma con la otra extension (no deberia haberla): fuera, que solo
    // quede una.
    for otra in EXTENSIONES.iter().filter(|x| **x != ext) {
        let _ = std::fs::remove_file(dir.join(format!("{}.{otra}", e.id)));
    }
    std::fs::rename(&tmp, &destino)?;
    if e.cuando > 0
        && let Ok(f) = std::fs::OpenOptions::new().write(true).open(&destino)
    {
        let _ = f.set_modified(
            std::time::UNIX_EPOCH + std::time::Duration::from_millis(e.cuando as u64),
        );
    }
    let (largo, hora) = largo_y_hora(&destino);
    let resumen = if e.resumen.is_empty() {
        resumen_de(&destino)?
    } else {
        e.resumen.clone()
    };
    let nueva = Entrada {
        bytes: largo,
        cuando: hora,
        resumen,
        ext: ext.into(),
        ..e.clone()
    };
    cambiar(raiz, |mut s| {
        s.entradas.retain(|x| x.id != e.id);
        s.entradas.push(nueva);
        s.entradas.sort_by(|a, b| a.id.cmp(&b.id));
        s.tenia.insert(e.id.clone());
        s
    })?;
    Ok(Ok(true))
}

#[cfg(test)]
mod pruebas;
