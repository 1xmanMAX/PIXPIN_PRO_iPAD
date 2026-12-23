//! **Los SHA-256 de los archivos binarios, recordados** (sincro rapida).
//! Puerto de `sincro/ResumenesDeArchivos.kt` de Android 0.288.0.
//!
//! Un chat con un mensaje nuevo volvia a resumir todos sus adjuntos en la
//! copia previa (hasta 40 MB cada uno), en cada vuelta. Aqui se guarda el
//! resumen de cada archivo con lo que el sistema dice de el sin leerlo:
//! tamano, fecha en nanosegundos, nodo y fecha de cambio
//! ([`pindesk_sistema::archivos::Estado`]). Mientras siga igual, vale.
//!
//! **Ante la duda, se vuelve a leer**:
//!
//! - lo de texto y lo que se junta al llegar no entra: se lee siempre;
//! - lo de menos de [DESDE_BYTES] solo se recuerda dentro de una vuelta
//!   (23-dic-2026: en cada una se leia tres o cuatro veces), con las mismas
//!   dudas, y no se guarda ([ResumenesDeArchivos::olvidar_lo_pequeno]);
//! - lo escrito justo antes de resumirlo no se fia (otra escritura en el
//!   mismo tic podria dejar la misma fecha);
//! - si cambia mientras se lee, no se recuerda nada;
//! - sin fecha de cambio (FAT), solo lo grande se fia de tamano y fecha,
//!   como hasta ahora;
//! - en la verificacion entera, lo que lleve un dia sin comprobarse se relee
//!   (hasta 4 MB; lo mayor, en la muestra);
//! - y al acabar cada vuelta, una muestra pequena de lo mas viejo
//!   ([ResumenesDeArchivos::muestra_si_toca]).
//!
//! **Danado no es cambiado.** Otro contenido con el mismo tamano, fecha,
//! nodo y fecha de cambio no lo escribio nadie: es dano del disco. Antes
//! pasaba por un cambio del usuario y pisaba la copia buena de los demas. Se
//! marca ([ResumenesDeArchivos::danado]), no sale en el inventario y quien
//! tenga la buena la repone; lo danado se aparta en `copias/danados`.
//!
//! *Distinto de Android*: en Windows, un fichero que otro programa tiene
//! abierto para escribir puede tener las fechas sin poner al dia. Por eso solo
//! se da por danado si nadie lo tiene abierto asi
//! ([`pindesk_sistema::archivos::sin_nadie_escribiendo`]) y, mirado otra vez,
//! sigue igual. Si no, cuenta como un cambio, como antes.
//!
//! Vive en `sincro/resumenes-de-archivos.tsv`, con un CRC por linea. Si
//! falta o esta roto solo cuesta volver a leer. Las rutas son las del disco
//! de este equipo: dos chats que comparten un archivo comparten su resumen.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use pindesk_sistema::archivos::{Estado, estado_de, sin_nadie_escribiendo};

use crate::disco::{self, UMBRAL_DE_CACHE, sha256_de};

pub const NOMBRE: &str = "resumenes-de-archivos.tsv";
const VERSION: u32 = 2;
/// Por debajo, resumir cuesta menos de un milisegundo: no se guarda.
pub const DESDE_BYTES: u64 = 64 * 1024;
/// Lo escrito a menos de esto de resumirlo se vuelve a leer.
pub const RECIENTE_MS: i64 = crate::diario::RECIENTE_MS;
/// De sobra para el tic del reloj del sistema.
pub const TIC_MS: i64 = 100;
/// Lo que se relee como mucho en cada muestra.
pub const MUESTRA: usize = 8;
pub const PRESUPUESTO: u64 = 32 << 20;
/// Y en un dia entero.
pub const TOPE_DIARIO: u64 = 256 << 20;
/// Lo comprobado hace menos de esto no entra en la muestra.
pub const ESPACIO_MS: i64 = 24 * 3_600_000;
pub const ENTRE_MUESTRAS_MS: i64 = 10 * 60_000;
/// Cuantos danados se conservan apartados.
pub const DANADOS_GUARDADOS: usize = 10;

#[derive(Debug, Clone)]
struct Entrada {
    estado: Estado,
    resumen: String,
    calculado: i64,
    verificado: i64,
    /// Si esta danado, el resumen de cuando estaba bien.
    bueno: String,
}

#[derive(Default)]
struct Dentro {
    cargada: bool,
    sucia: bool,
    mapa: HashMap<String, Entrada>,
    /// Lo de menos de [DESDE_BYTES] leido en esta vuelta. Nunca al disco.
    pequenos: HashMap<String, Entrada>,
    /// El dia de la ultima relectura de fondo y los bytes que lleva.
    dia: i64,
    releido: u64,
    ultima_muestra: i64,
    guardado: Option<std::time::Instant>,
    cuentas: Cuentas,
}

/// Lo leido y lo recordado desde [ResumenesDeArchivos::reiniciar_cuentas].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cuentas {
    pub recordados: u32,
    pub leidos: u32,
    pub bytes: u64,
}

pub struct ResumenesDeArchivos {
    raiz: PathBuf,
    dentro: Mutex<Dentro>,
}

static POR_CARPETA: Mutex<Vec<Arc<ResumenesDeArchivos>>> = Mutex::new(Vec::new());
/// Cuantas carpetas de datos se tienen a la vez (las pruebas crean muchas).
const TOPE_DE_CARPETAS: usize = 16;

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn leer(f: &Path) -> io::Result<String> {
    sha256_de(&mut std::fs::File::open(f)?)
}

fn con_suma(l: &str) -> String {
    format!("{l}\t{:x}\n", crc32fast::hash(l.as_bytes()))
}

fn sin_suma(l: &str) -> Option<&str> {
    let (antes, suma) = l.rsplit_once('\t')?;
    (format!("{:x}", crc32fast::hash(antes.as_bytes())) == suma).then_some(antes)
}

/// Toca volver a comprobarlo; lo comprobado «en el futuro» tambien.
fn caducado(e: &Entrada, ahora: i64) -> bool {
    !(0..ESPACIO_MS).contains(&(ahora - e.verificado))
}

/// Lo recordado sigue valiendo con lo que el sistema dice ahora.
fn fiable(e: &Entrada, ahora: &Estado) -> bool {
    e.estado == *ahora
        && e.calculado - ahora.fecha / 1_000_000 >= RECIENTE_MS
        && if ahora.cambio >= 0 {
            e.calculado - ahora.cambio / 1_000_000 >= TIC_MS
        } else {
            ahora.bytes > UMBRAL_DE_CACHE
        }
}

impl ResumenesDeArchivos {
    /// Los de la carpeta de datos `raiz`: uno por carpeta y proceso.
    pub fn de(raiz: &Path) -> Arc<ResumenesDeArchivos> {
        let raiz = std::fs::canonicalize(raiz).unwrap_or_else(|_| raiz.to_path_buf());
        let mut v = POR_CARPETA.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = v.iter().position(|r| r.raiz == raiz) {
            let r = v.remove(i);
            v.push(r.clone());
            return r;
        }
        if v.len() >= TOPE_DE_CARPETAS {
            v.remove(0);
        }
        let r = Arc::new(ResumenesDeArchivos {
            raiz,
            dentro: Mutex::default(),
        });
        v.push(r.clone());
        r
    }

    fn archivo(&self) -> PathBuf {
        self.raiz.join("sincro").join(NOMBRE)
    }

    fn dentro(&self) -> MutexGuard<'_, Dentro> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        if !d.cargada {
            d.cargada = true;
            cargar(&self.archivo(), &mut d);
        }
        d
    }

    /// Como se llama `f` aqui: relativo a la carpeta de datos.
    fn clave(&self, f: &Path) -> Option<String> {
        let rel = match f.strip_prefix(&self.raiz) {
            Ok(r) => r.to_path_buf(),
            // La raiz sin resolver (un enlace, `\\?\` en Windows).
            Err(_) => std::fs::canonicalize(f)
                .ok()
                .and_then(|c| c.strip_prefix(&self.raiz).ok().map(Path::to_path_buf))
                .unwrap_or_else(|| f.to_path_buf()),
        };
        let t = rel.to_string_lossy().replace('\\', "/");
        (!t.contains(['\t', '\n', '\r'])).then_some(t)
    }

    fn donde(&self, clave: &str) -> PathBuf {
        self.raiz.join(clave)
    }

    /// Si `rel` puede guardarse aqui de una vuelta a otra.
    pub fn entra(rel: &str, bytes: u64) -> bool {
        bytes >= DESDE_BYTES && Self::se_puede_recordar(rel)
    }

    fn se_puede_recordar(rel: &str) -> bool {
        !disco::es_texto(rel)
            && !disco::es_lista_que_se_junta(rel)
            && !disco::se_junta_al_llegar(rel)
    }

    pub fn cuentas(&self) -> Cuentas {
        self.dentro().cuentas
    }

    pub fn reiniciar_cuentas(&self) {
        self.dentro().cuentas = Cuentas::default();
    }

    /// Lo pequeno se lee otra vez en cada vuelta: se llama al empezarla y al
    /// acabarla, en los dos lados.
    pub fn olvidar_lo_pequeno(&self) {
        self.dentro().pequenos = HashMap::new();
    }

    /// Lo de [Self::resumen] con un archivo de menos de [DESDE_BYTES].
    fn resumen_pequeno(&self, clave: String, f: &Path, antes: Estado) -> io::Result<String> {
        {
            let mut d = self.dentro();
            if let Some(r) = d
                .pequenos
                .get(&clave)
                .filter(|e| fiable(e, &antes))
                .map(|e| e.resumen.clone())
            {
                d.cuentas.recordados += 1;
                return Ok(r);
            }
        }
        let resumen = leer(f)?;
        let ahora = ahora_ms();
        // Si cambio mientras se leia, puede ser una mezcla.
        let quieto = estado_de(f).as_ref() == Some(&antes);
        let mut d = self.dentro();
        d.cuentas.leidos += 1;
        d.cuentas.bytes += antes.bytes;
        if quieto {
            d.pequenos.insert(
                clave,
                Entrada {
                    estado: antes,
                    resumen: resumen.clone(),
                    calculado: ahora,
                    verificado: ahora,
                    bueno: String::new(),
                },
            );
        } else {
            d.pequenos.remove(&clave);
        }
        Ok(resumen)
    }

    /// **El SHA-256 de los bytes de `f`** (`rel` es como viaja), recordado si
    /// se puede. Con `verificar`, lo que lleve un dia sin comprobarse se
    /// vuelve a leer.
    pub fn resumen(&self, rel: &str, f: &Path, verificar: bool) -> io::Result<String> {
        let antes = estado_de(f);
        let clave = antes
            .as_ref()
            .filter(|_| Self::se_puede_recordar(rel))
            .and_then(|_| self.clave(f));
        let (Some(antes), Some(clave)) = (antes, clave) else {
            let r = leer(f)?;
            let mut d = self.dentro();
            d.cuentas.leidos += 1;
            d.cuentas.bytes += std::fs::metadata(f).map_or(0, |m| m.len());
            return Ok(r);
        };
        if antes.bytes < DESDE_BYTES {
            return self.resumen_pequeno(clave, f, antes);
        }
        let previa = self.dentro().mapa.get(&clave).cloned();
        if let Some(e) = &previa {
            let toca = verificar && antes.bytes <= UMBRAL_DE_CACHE && caducado(e, ahora_ms());
            if !toca && fiable(e, &antes) {
                self.dentro().cuentas.recordados += 1;
                return Ok(e.resumen.clone());
            }
        }
        let mut resumen = leer(f)?;
        // Distinto de lo recordado: una lectura mala que no se repite no
        // cuenta.
        if previa
            .as_ref()
            .is_some_and(|e| e.estado == antes && e.resumen != resumen)
        {
            resumen = leer(f)?;
        }
        let ahora = ahora_ms();
        let bueno = bueno_de(previa.as_ref(), f, &antes, &resumen);
        let mut d = self.dentro();
        d.cuentas.leidos += 1;
        d.cuentas.bytes += antes.bytes;
        if estado_de(f).as_ref() != Some(&antes) {
            // Cambio mientras se leia: puede ser una mezcla.
            d.sucia |= d.mapa.remove(&clave).is_some();
            return Ok(resumen);
        }
        d.mapa.insert(
            clave,
            Entrada {
                estado: antes,
                resumen: resumen.clone(),
                calculado: ahora,
                verificado: ahora,
                bueno,
            },
        );
        d.sucia = true;
        Ok(resumen)
    }

    /// `f` esta danado y nadie lo ha escrito desde que se vio.
    pub fn danado(&self, f: &Path) -> bool {
        let Some(clave) = self.clave(f) else {
            return false;
        };
        let e = match self.dentro().mapa.get(&clave) {
            Some(e) if !e.bueno.is_empty() => e.estado.clone(),
            _ => return false,
        };
        estado_de(f) == Some(e)
    }

    /// Lo que hay danado ahora ([`Self::danado`]), relativo a la carpeta de
    /// datos.
    pub fn danados(&self) -> Vec<String> {
        let hay: Vec<(String, Estado)> = self
            .dentro()
            .mapa
            .iter()
            .filter(|(_, e)| !e.bueno.is_empty())
            .map(|(k, e)| (k.clone(), e.estado.clone()))
            .collect();
        let mut v: Vec<String> = hay
            .into_iter()
            .filter(|(k, e)| estado_de(&self.donde(k)).as_ref() == Some(e))
            .map(|(k, _)| k)
            .collect();
        v.sort();
        v
    }

    /// Escribe lo recordado si cambio. Nunca falla: perderlo solo cuesta
    /// volver a leer. Con `si_toca`, no mas de una vez cada diez segundos (a
    /// mitad de vuelta se llama chat a chat).
    pub fn guardar(&self, si_toca: bool) {
        let mut d = self.dentro();
        if !d.sucia || (si_toca && d.guardado.is_some_and(|t| t.elapsed().as_secs() < 10)) {
            return;
        }
        d.guardado = Some(std::time::Instant::now());
        // Lo que ya no existe se olvida al guardar.
        d.mapa.retain(|k, _| self.donde(k).is_file());
        let mut t = con_suma(&format!("#{VERSION}\t{}\t{}", d.dia, d.releido));
        for (k, e) in &d.mapa {
            let s = &e.estado;
            t.push_str(&con_suma(&format!(
                "{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                s.bytes, s.fecha, s.nodo, s.cambio, e.resumen, e.calculado, e.verificado, e.bueno
            )));
        }
        if disco::escribir_atomico(&self.archivo(), t.as_bytes()).is_ok() {
            d.sucia = false;
        }
    }

    /// La muestra de fondo, como mucho cada [ENTRE_MUESTRAS_MS]. Devuelve lo
    /// que no cuadraba (relativo a la carpeta de datos): su chat hay que
    /// apuntarlo en el diario para que la vuelta siguiente lo mire.
    pub fn muestra_si_toca(&self, ahora: i64) -> Vec<String> {
        {
            let mut d = self.dentro();
            if d.ultima_muestra != 0 && (0..ENTRE_MUESTRAS_MS).contains(&(ahora - d.ultima_muestra))
            {
                drop(d);
                self.guardar(false);
                return Vec::new();
            }
            d.ultima_muestra = ahora;
        }
        self.verificar_muestra(MUESTRA, PRESUPUESTO, ahora)
    }

    /// Vuelve a leer hasta `maximo` archivos, los que llevan mas sin
    /// comprobarse, sin pasar de `presupuesto` bytes (el primero cuenta
    /// aunque no quepa) ni de [TOPE_DIARIO] al dia.
    pub fn verificar_muestra(&self, maximo: usize, presupuesto: u64, ahora: i64) -> Vec<String> {
        let mut elegidos: Vec<(String, Entrada)> = {
            let mut d = self.dentro();
            let dia = ahora / 86_400_000;
            if dia != d.dia {
                (d.dia, d.releido) = (dia, 0);
            }
            d.mapa
                .iter()
                .filter(|(_, e)| caducado(e, ahora))
                .map(|(k, e)| (k.clone(), e.clone()))
                .collect()
        };
        elegidos.sort_by_key(|(_, e)| e.verificado);
        let mut corregidas = Vec::new();
        let (mut gastado, mut vistos) = (0u64, 0usize);
        for (k, e) in elegidos {
            if vistos >= maximo || (vistos > 0 && gastado + e.estado.bytes > presupuesto) {
                break;
            }
            let releido = self.dentro().releido;
            if releido > 0 && releido + e.estado.bytes > TOPE_DIARIO {
                continue;
            }
            let f = self.donde(&k);
            let Some(st) = estado_de(&f) else {
                let mut d = self.dentro();
                d.mapa.remove(&k);
                d.sucia = true;
                continue;
            };
            // Cambio por lo que dice el sistema: lo resumira quien lo pida.
            if st != e.estado {
                continue;
            }
            vistos += 1;
            gastado += st.bytes;
            {
                let mut d = self.dentro();
                d.releido += st.bytes;
                d.sucia = true;
            }
            let Ok(mut leido) = leer(&f) else {
                continue;
            };
            if leido != e.resumen {
                match leer(&f) {
                    Ok(otra) => leido = otra,
                    Err(_) => continue,
                }
            }
            let bueno = bueno_de(Some(&e), &f, &st, &leido);
            let mut d = self.dentro();
            if estado_de(&f).as_ref() != Some(&st) {
                continue;
            }
            let Some(x) = d.mapa.get_mut(&k) else {
                continue;
            };
            x.verificado = ahora;
            if leido != e.resumen {
                (x.resumen, x.calculado, x.bueno) = (leido, ahora, bueno);
                corregidas.push(k);
            }
        }
        self.guardar(false);
        corregidas
    }

    /// Para las pruebas: olvida lo de memoria y lo vuelve a leer.
    #[cfg(any(test, feature = "simulador"))]
    pub fn releer(&self) {
        *self.dentro.lock().unwrap() = Dentro::default();
    }

    /// Para las pruebas: como si `f` se hubiera comprobado entonces.
    #[cfg(any(test, feature = "simulador"))]
    pub fn envejecer(&self, f: &Path, verificado: i64) {
        let k = self.clave(f).unwrap();
        if let Some(e) = self.dentro().mapa.get_mut(&k) {
            e.verificado = verificado;
        }
    }

    /// Para las pruebas: `f` **como esta ahora** pero con el resumen de
    /// antes, que es como queda la ficha cuando el disco estropea un byte.
    #[cfg(any(test, feature = "simulador"))]
    pub fn fingir_dano(&self, f: &Path, resumen: &str) {
        let k = self.clave(f).unwrap();
        let estado = estado_de(f).unwrap();
        let calculado = estado.fecha.max(estado.cambio) / 1_000_000 + RECIENTE_MS + TIC_MS;
        let mut d = self.dentro();
        d.sucia = true;
        d.mapa.insert(
            k,
            Entrada {
                estado,
                resumen: resumen.into(),
                calculado,
                verificado: 0,
                bueno: String::new(),
            },
        );
    }

    #[cfg(any(test, feature = "simulador"))]
    pub fn recordados(&self) -> usize {
        self.dentro().mapa.len()
    }
}

/// El resumen de antes del dano si `leido`, lo que hay ahora en `f`, esta
/// danado; vacio si esta bien o lo cambio alguien.
fn bueno_de(e: Option<&Entrada>, f: &Path, ahora: &Estado, leido: &str) -> String {
    let Some(e) = e else {
        return String::new();
    };
    if leido == e.bueno {
        return String::new();
    }
    if leido == e.resumen {
        // Lo danado sigue danado aunque lo copien o lo muevan.
        return e.bueno.clone();
    }
    if ahora.cambio >= 0
        && fiable(e, ahora)
        && sin_nadie_escribiendo(f)
        && estado_de(f).as_ref() == Some(ahora)
    {
        return if e.bueno.is_empty() {
            e.resumen.clone()
        } else {
            e.bueno.clone()
        };
    }
    String::new()
}

fn cargar(archivo: &Path, d: &mut Dentro) {
    let Ok(t) = std::fs::read_to_string(archivo) else {
        return;
    };
    let mut lineas = t.lines();
    let Some(cabeza) = lineas.next().and_then(sin_suma) else {
        return;
    };
    let c: Vec<&str> = cabeza.split('\t').collect();
    if c.len() != 3 || c[0] != format!("#{VERSION}") {
        return;
    }
    d.dia = c[1].parse().unwrap_or(0);
    d.releido = c[2].parse().unwrap_or(0);
    for l in lineas {
        // Una linea que no cuadra con su suma no se cree: se vuelve a leer.
        let Some(p) = sin_suma(l).map(|l| l.split('\t').collect::<Vec<_>>()) else {
            continue;
        };
        let [
            k,
            bytes,
            fecha,
            nodo,
            cambio,
            resumen,
            calculado,
            verificado,
            bueno,
        ] = p[..]
        else {
            continue;
        };
        let (Ok(bytes), Ok(fecha), Ok(cambio), Ok(calculado), Ok(verificado)) = (
            bytes.parse(),
            fecha.parse(),
            cambio.parse(),
            calculado.parse(),
            verificado.parse(),
        ) else {
            continue;
        };
        if resumen.len() == 64 {
            d.mapa.insert(
                k.into(),
                Entrada {
                    estado: Estado {
                        bytes,
                        fecha,
                        nodo: nodo.into(),
                        cambio,
                    },
                    resumen: resumen.into(),
                    calculado,
                    verificado,
                    bueno: bueno.into(),
                },
            );
        }
    }
}

/// **Lo danado se guarda antes de poner encima la copia buena**, pese lo que
/// pese: puede ser lo unico que quede de un cambio reciente. Se renombra; se
/// guardan los [DANADOS_GUARDADOS] ultimos.
pub fn apartar_danado(raiz: &Path, f: &Path) {
    if !f.is_file() || !ResumenesDeArchivos::de(raiz).danado(f) {
        return;
    }
    let carpeta = raiz.join(crate::copias::CARPETA).join("danados");
    let nombre = f.file_name().unwrap_or_default().to_string_lossy();
    if std::fs::create_dir_all(&carpeta).is_err()
        || std::fs::rename(f, carpeta.join(format!("{}-{nombre}", ahora_ms()))).is_err()
    {
        return;
    }
    let mut l: Vec<PathBuf> = std::fs::read_dir(&carpeta)
        .map(|l| l.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    l.sort();
    let sobran = l.len().saturating_sub(DANADOS_GUARDADOS);
    for v in &l[..sobran] {
        let _ = std::fs::remove_file(v);
    }
}

#[cfg(test)]
mod pruebas;
