//! La conversacion entre dos aparatos: quien responde y quien dirige.
//!
//! Puerto de `sincro/Protocolo.kt` (v0.51.0, protocolo 4). Uno **dirige** —el
//! que pulso «sincronizar», con su [Sesion]— y el otro **responde** —con su
//! [Respondedor]—. Cada chat va en dos pasos: los mensajes y el proyecto, y
//! despues los archivos; lo cambiado en un solo lado pasa y lo cambiado en
//! los dos se funde. Al acabar, los dos guardan lo acordado ([Base]).
//!
//! El orden de las peticiones, lo que lleva cada una y como van los trozos
//! de un archivo son los del movil byte a byte: si algo de aqui parece
//! mejorable, hay que cambiarlo tambien alli.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::base::{Base, Mapa};
use crate::borrados;
use crate::canal::{Canal, ErrorCanal, MAGIA_DE_INVITACION, TOPE_DE_TRAMO, Tipo};
use crate::canonico::{self, Json};
use crate::compartidos::{self, AccesoDePersona, ChatCompartido, CompartidosEnDisco};
use crate::diario;
use crate::diferencia::{self, Apunte, Paso};
use crate::diferencias;
use crate::disco::{self, Disco, Identidad, es_texto, permitida};
use crate::fusion::{self, Criterio, Cuenta};
use crate::galeria::{self, CapturasDelAparato};
use crate::grupo;
use crate::kotlin;
use crate::medidas::{Fase, Medidas};
use crate::mensajes::{
    Aparato, ArchivoInfo, Chat, Hola, LapidaDeChat, OCUPADO, Peticion, QUITADO, QUITADO_ALLI,
    Respuesta,
};
use crate::mezcla::Mando;
use crate::quitar_aparatos;
use crate::tras_corte::{Apartado, EnCurso};
use crate::turno;

mod por_trozos;
#[cfg(test)]
pub(crate) use por_trozos::gancho as gancho_de_trozos;

/// Lo que puede salir mal hablando con el otro.
#[derive(Debug, thiserror::Error)]
pub enum ErrorSincro {
    #[error(transparent)]
    Canal(#[from] ErrorCanal),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("JSON que no se entiende: {0}")]
    Json(#[from] serde_json::Error),
    /// Lo que contesto el otro como error, tal cual (por ejemplo
    /// [OCUPADO]).
    #[error("{0}")]
    Remoto(String),
    /// Algo que el otro hizo fuera del protocolo, o lo que dice el movil en
    /// las mismas circunstancias.
    #[error("{0}")]
    Protocolo(String),
}

impl ErrorSincro {
    /// Si es una vuelta automatica que cedio el paso a un envio o a una
    /// manual ([`turno::CEDIDO`]): no es un fallo, se repite enseguida.
    pub fn cedio(&self) -> bool {
        matches!(self, ErrorSincro::Protocolo(t) if t == turno::CEDIDO)
    }

    /// Si el otro contesto que ese chat esta archivado alli
    /// ([`crate::archivados::NO_VIAJA`], Android 0.286): se salta ese chat y
    /// la vuelta sigue con los demas.
    pub fn archivado_alli(&self) -> bool {
        matches!(self, ErrorSincro::Remoto(t) | ErrorSincro::Protocolo(t) if crate::archivados::es_no_viaja(t))
    }

    /// Lo que dijo el otro si **no pudo con esto** (un archivo que no lee, un
    /// chat roto) y se puede seguir con lo demas.
    pub fn no_pudo(&self) -> Option<&str> {
        match self {
            ErrorSincro::Remoto(t) if t != OCUPADO => Some(t),
            _ => None,
        }
    }

    /// Si el usuario la detuvo ([`turno::DETENIDA`]): tampoco es un fallo.
    pub fn detenida(&self) -> bool {
        matches!(self, ErrorSincro::Protocolo(t) if t == turno::DETENIDA)
    }

    /// Si la conexion se corto sin despedirse.
    pub fn es_corte(&self) -> bool {
        let io = match self {
            ErrorSincro::Canal(ErrorCanal::Io(e)) | ErrorSincro::Io(e) => e,
            _ => return false,
        };
        matches!(
            io.kind(),
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::BrokenPipe
        )
    }
}

pub type Resultado<T> = Result<T, ErrorSincro>;

fn fallo(t: impl Into<String>) -> ErrorSincro {
    ErrorSincro::Protocolo(t.into())
}

// ------------------------------------------------------------ una a la vez

/// **Una sincronizacion a la vez en cada aparato** (`Protocolo.ocupar`): si
/// dos aparatos pulsan «sincronizar» a la vez uno con otro, cada uno seria a
/// la vez el que dirige y el que responde, escribiendo el mismo chat desde
/// dos hilos. Por carpeta y no por proceso: en las pruebas los dos
/// «aparatos» viven en el mismo.
static OCUPADOS: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

pub fn ocupar<D: Disco + ?Sized>(d: &D) -> bool {
    OCUPADOS
        .lock()
        .map(|mut s| s.insert(d.raiz()))
        .unwrap_or(false)
}

pub fn soltar<D: Disco + ?Sized>(d: &D) {
    // Los objetos que la vuelta dejo sin base, una vez y no en cada chat.
    d.recoger_objetos_sueltos(ahora_de_verdad());
    d.resumenes().olvidar_lo_pequeno();
    if let Ok(mut s) = OCUPADOS.lock() {
        s.remove(&d.raiz());
    }
}

/// **El cerrojo, esperando el turno si es manual** (`Sesion.ocuparConTurno`
/// de Android 0.236, [`turno`]): mientras espera, la automatica de aqui cede
/// en su siguiente punto seguro y a quien atiende la del otro se le contesta
/// «ocupado» en su siguiente peticion. Sin `manual`, como siempre: libre o
/// no, sin esperar. Hasta `plazo` ms, mirando cada 150.
pub fn ocupar_con_turno<D: Disco + ?Sized>(
    d: &D,
    manual: bool,
    al_esperar: &mut dyn FnMut(&str),
    plazo: i64,
    ahora: &dyn Fn() -> i64,
    dormir: &dyn Fn(i64),
) -> bool {
    if ocupar(d) {
        return true;
    }
    if !manual {
        return false;
    }
    al_esperar("La sincronización automática termina lo que tiene a medias y te deja paso…");
    let hasta = ahora() + plazo;
    while ahora() < hasta {
        // A quien se atiende quieto (la automatica del otro que ni pide ni
        // se va), se le cierra: el cerrojo lo necesita esta manual.
        turno::cortar_las_quietas(ahora_de_verdad(), false);
        dormir(150);
        if ocupar(d) {
            return true;
        }
    }
    false
}

// ------------------------------------------------------------ el cable

/// Los JSON del protocolo salen comprimibles: con quien dijo `comprimido1`,
/// con Deflate ([Canal::mandar_comprimible]); con los demas, tal cual.
fn enviar<F: Read + Write, T: serde::Serialize>(c: &mut Canal<F>, cosa: &T) -> Resultado<()> {
    c.mandar_comprimible(Tipo::Json, &serde_json::to_vec(cosa)?)?;
    Ok(())
}

fn leer_peticion<F: Read + Write>(c: &mut Canal<F>) -> Resultado<Peticion> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Json {
        return Err(fallo("Se esperaba una petición"));
    }
    Ok(serde_json::from_slice(&datos)?)
}

/// La peticion y el JSON tal cual: `suelto` trae campos que `Peticion` no
/// tiene (`nombre`, `mime`, `destino`).
fn leer_peticion_cruda<F: Read + Write>(c: &mut Canal<F>) -> Resultado<(Peticion, Vec<u8>)> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Json {
        return Err(fallo("Se esperaba una petición"));
    }
    Ok((serde_json::from_slice(&datos)?, datos))
}

/// `Protocolo.leerRespuesta`: un error del otro se convierte en error aqui.
fn leer_respuesta<F: Read + Write>(c: &mut Canal<F>) -> Resultado<Respuesta> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Json {
        return Err(fallo("Se esperaba una respuesta"));
    }
    let r: Respuesta = serde_json::from_slice(&datos)?;
    if let Some(e) = r.error {
        return Err(ErrorSincro::Remoto(e));
    }
    Ok(r)
}

/// Un archivo listo para salir (`Protocolo.Salida`).
pub struct Salida {
    pub largo: i64,
    fuente: Fuente,
}

enum Fuente {
    Texto(Vec<u8>),
    /// El fichero, su fecha, desde que byte sale y cuanto mide entero.
    Archivo(PathBuf, i64, u64, u64),
}

impl Salida {
    /// `Protocolo.salida`: lo de texto sale portatil y descomprimido; lo
    /// demas, tal cual y a trozos, que un PDF de 300 MB no cabe en memoria.
    pub fn de<D: Disco + ?Sized>(d: &D, chat: &str, rel: &str) -> Resultado<Salida> {
        if es_texto(rel) {
            let b = d.texto_de(chat, rel)?.into_bytes();
            return Ok(Salida {
                largo: b.len() as i64,
                fuente: Fuente::Texto(b),
            });
        }
        let f = d.ruta(chat, rel);
        let meta = std::fs::metadata(&f)?;
        Ok(Salida {
            largo: meta.len() as i64,
            fuente: Fuente::Archivo(f, disco::milis(&meta), 0, meta.len()),
        })
    }

    /// **Solo desde el byte `desde`** (reanudar, 27-oct-2026): lo que va de
    /// ahi al final, con la cola del resumen de lo mandado. Lo de texto sale
    /// entero siempre.
    pub fn de_desde<D: Disco + ?Sized>(
        d: &D,
        chat: &str,
        rel: &str,
        desde: i64,
    ) -> Resultado<Salida> {
        if desde <= 0 || es_texto(rel) {
            return Salida::de(d, chat, rel);
        }
        let f = d.ruta(chat, rel);
        let meta = std::fs::metadata(&f)?;
        let inicio = (desde as u64).min(meta.len());
        Ok(Salida {
            largo: (meta.len() - inicio) as i64,
            fuente: Fuente::Archivo(f, disco::milis(&meta), inicio, meta.len()),
        })
    }

    /// Un fichero cualquiera de este equipo, tal cual y a trozos, sin pasar
    /// por un `Disco`: es lo que manda «una foto al lienzo del movil»
    /// (`al_lienzo`), que no es de ningun chat. Mismo troceo y misma cola que
    /// un archivo de la sincronizacion, para que el otro lado lo reciba con
    /// el `recibirTrozos` de siempre.
    pub fn de_fichero(ruta: &std::path::Path) -> Resultado<Salida> {
        let meta = std::fs::metadata(ruta)?;
        Ok(Salida {
            largo: meta.len() as i64,
            fuente: Fuente::Archivo(ruta.to_path_buf(), disco::milis(&meta), 0, meta.len()),
        })
    }

    /// [`Salida::de_fichero`] **solo desde el byte `desde`**: lo que sigue
    /// de una foto o un clip de la camara que se corto a medias
    /// (`camara`, `desdeByte`).
    pub fn de_fichero_desde(ruta: &std::path::Path, desde: i64) -> Resultado<Salida> {
        let meta = std::fs::metadata(ruta)?;
        let inicio = (desde.max(0) as u64).min(meta.len());
        Ok(Salida {
            largo: (meta.len() - inicio) as i64,
            fuente: Fuente::Archivo(ruta.to_path_buf(), disco::milis(&meta), inicio, meta.len()),
        })
    }

    /// Manda los trozos y detras la cola con el resumen. Devuelve el resumen,
    /// o None si el archivo cambio mientras se leia (la cola dice
    /// «saltado» y el otro no lo escribe: medio viejo y medio nuevo no vale).
    pub fn mandar<F: Read + Write>(
        self,
        c: &mut Canal<F>,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<Option<String>> {
        use sha2::Digest;
        match self.fuente {
            Fuente::Texto(b) => {
                // Lo de texto (lienzos, croquis, tablas) comprime bien; los
                // archivos de abajo (fotos, PDF, audio) ya van comprimidos.
                for trozo in b.chunks(TOPE_DE_TRAMO) {
                    c.mandar_comprimible(Tipo::Trozo, trozo)?;
                    avance(trozo.len() as u64);
                }
                let r = canonico::sha256_hex(&b);
                enviar(
                    c,
                    &Respuesta {
                        resumen: Some(r.clone()),
                        ..Default::default()
                    },
                )?;
                Ok(Some(r))
            }
            Fuente::Archivo(ruta, fecha, inicio, entero) => {
                use std::io::Seek;
                let largo = self.largo as u64;
                let mut md = sha2::Sha256::new();
                let mut corto = false;
                let mut entrada = std::fs::File::open(&ruta)?;
                if inicio > 0 {
                    entrada.seek(io::SeekFrom::Start(inicio))?;
                }
                let mut buf = vec![0u8; TOPE_DE_TRAMO];
                let mut quedan = largo;
                while quedan > 0 {
                    let quiero = (buf.len() as u64).min(quedan) as usize;
                    let mut n = 0;
                    while n < quiero {
                        let r = entrada.read(&mut buf[n..quiero])?;
                        if r == 0 {
                            break;
                        }
                        n += r;
                    }
                    // Se acorto a medias: se rellena para cumplir lo
                    // prometido y la cola lo invalida.
                    if n < quiero {
                        corto = true;
                        buf[n..quiero].fill(0);
                    }
                    md.update(&buf[..quiero]);
                    c.mandar(Tipo::Trozo, &buf[..quiero])?;
                    quedan -= quiero as u64;
                    avance(quiero as u64);
                }
                let ahora = std::fs::metadata(&ruta).ok();
                let cambio = corto
                    || ahora
                        .as_ref()
                        .is_none_or(|m| m.len() != entero || disco::milis(m) != fecha);
                let r = crate::hex::hex(&md.finalize());
                enviar(
                    c,
                    &Respuesta {
                        resumen: Some(r.clone()),
                        saltado: cambio,
                        ..Default::default()
                    },
                )?;
                Ok((!cambio).then_some(r))
            }
        }
    }
}

/// `Protocolo.recibirTrozos`: `largo` bytes hacia `salida` y la cola.
/// Devuelve el resumen de lo llegado, o None si el que manda dice que no
/// vale; falla si lo llegado no es lo que se mando.
pub fn recibir_trozos<F: Read + Write>(
    c: &mut Canal<F>,
    largo: i64,
    salida: &mut dyn Write,
    avance: &mut dyn FnMut(u64),
) -> Resultado<Option<String>> {
    use sha2::Digest;
    let mut md = sha2::Sha256::new();
    let mut quedan = largo;
    while quedan > 0 {
        let (tipo, datos) = c.recibir()?;
        if tipo != Tipo::Trozo {
            return Err(fallo("Se esperaba un trozo de archivo"));
        }
        // **Ni un byte de mas** (27-oct-2026): un trozo repetido o uno que se
        // pasa del largo prometido descuadraria el archivo y la conversacion.
        // Se corta aqui, sin escribirlo.
        if datos.len() as i64 > quedan {
            return Err(fallo("Llegó más de lo prometido"));
        }
        salida.write_all(&datos)?;
        md.update(&datos);
        quedan -= datos.len() as i64;
        avance(datos.len() as u64);
    }
    let cola = leer_respuesta(c)?;
    if cola.saltado {
        return Ok(None);
    }
    let r = crate::hex::hex(&md.finalize());
    if cola.resumen.as_ref().is_some_and(|x| *x != r) {
        return Err(fallo("Un archivo llegó distinto de como salió"));
    }
    Ok(Some(r))
}

/// `Protocolo.leerRespuestaSinLanzar`: una respuesta con su error dentro en
/// vez de convertirlo en error aqui, para lo opcional del protocolo (la
/// galeria, que un aparato de antes no conoce).
fn leer_respuesta_sin_lanzar<F: Read + Write>(c: &mut Canal<F>) -> Resultado<Respuesta> {
    let (tipo, datos) = c.recibir()?;
    if tipo != Tipo::Json {
        return Err(fallo("Se esperaba una respuesta"));
    }
    Ok(serde_json::from_slice(&datos)?)
}

/// Un escritor que **aguanta los fallos del disco**: el primero se apunta y
/// lo que sigue se tira. Asi un disco lleno a medio recibir no deja trozos
/// sin leer en el cable (la conversacion seguiria descuadrada): se leen
/// todos y la captura queda como no recibida.
struct Aguanta<'w> {
    dentro: &'w mut dyn Write,
    fallo: bool,
}

impl Write for Aguanta<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if !self.fallo && self.dentro.write_all(b).is_err() {
            self.fallo = true;
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.fallo && self.dentro.flush().is_err() {
            self.fallo = true;
        }
        Ok(())
    }
}

/// **Recibe una captura** de `largo` bytes que ya viene por el cable y la
/// guarda con lo que dice su entrada. `true` si quedo entera. Pase lo que
/// pase aqui, los trozos se leen todos: si no se pudo ni empezar a guardar,
/// se leen y se tiran. Solo falla si fallo la red.
fn recibir_captura<F: Read + Write>(
    canal: &mut Canal<F>,
    c: &dyn CapturasDelAparato,
    e: &galeria::Entrada,
    largo: i64,
    avance: &mut dyn FnMut(u64),
) -> Resultado<bool> {
    let mut leidos = false;
    let mut completo = false;
    let guardado = c.guardar(e, &mut |w| {
        leidos = true;
        let mut a = Aguanta {
            dentro: w,
            fallo: false,
        };
        let resumen = recibir_trozos(canal, largo, &mut a, avance)?;
        completo = true;
        Ok(resumen.is_some() && !a.fallo)
    });
    let entera = match guardado {
        Ok(b) => b,
        // A medio leer y por la red: no hay conversacion que salvar.
        Err(err) if leidos && !completo => return Err(err),
        // Lo demas (no se pudo crear el fichero, ni ponerlo en su sitio)
        // es de este aparato: la captura se queda para otra vez.
        Err(_) => false,
    };
    if !leidos {
        recibir_trozos(canal, largo, &mut io::sink(), &mut |_| {})?;
    }
    Ok(entera)
}

/// **Recibe una figura propia** de `largo` bytes que ya viene por el cable
/// (`FigurasQueViajan.guardar` con sus trozos). `true` si quedo entera.
/// Como [`recibir_captura`]: los trozos se leen todos pase lo que pase aqui,
/// y solo falla si fallo la red.
fn recibir_figura<F: Read + Write>(
    canal: &mut Canal<F>,
    raiz: &std::path::Path,
    e: &crate::figuras::Entrada,
    largo: i64,
    avance: &mut dyn FnMut(u64),
) -> Resultado<bool> {
    let mut leidos = false;
    let guardado = crate::figuras::guardar(raiz, e, |w| {
        leidos = true;
        let mut a = Aguanta {
            dentro: w,
            fallo: false,
        };
        let resumen = recibir_trozos(canal, largo, &mut a, avance)?;
        Ok::<bool, ErrorSincro>(resumen.is_some() && !a.fallo)
    });
    let entera = match guardado {
        Ok(Ok(b)) => b,
        // A medio leer y por la red: no hay conversacion que salvar.
        Ok(Err(err)) => return Err(err),
        // Lo de este aparato (no se pudo crear el fichero, ni ponerlo en su
        // sitio): la figura se queda para otra vez.
        Err(_) => false,
    };
    if !leidos {
        recibir_trozos(canal, largo, &mut io::sink(), &mut |_| {})?;
    }
    Ok(entera)
}

/// **Los aparatos de antes de las figuras**, para las pruebas: su
/// `Respondedor` contesta «No sé qué es «figuras»», como un PinDesk de
/// antes del 5-dic-2026.
#[cfg(test)]
pub(crate) mod sin_figuras {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static RAICES: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

    pub fn fingir(raiz: &Path) {
        RAICES.lock().unwrap().insert(raiz.to_path_buf());
    }

    pub fn es(raiz: &Path) -> bool {
        RAICES.lock().unwrap().contains(raiz)
    }
}

fn json(texto: &str) -> Resultado<Json> {
    Json::analizar(texto).map_err(|e| fallo(e.to_string()))
}

// ------------------------------------------------------------ parches

/// `Parches.poner`: pone `parche` sobre la version `desde` y lo escribe si
/// sale lo que tiene que salir. false: hay que mandarlo entero.
pub fn poner_parche<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    rel: &str,
    desde: Option<&str>,
    parche: Option<&str>,
    resumen: Option<&str>,
) -> io::Result<bool> {
    let (Some(desde), Some(parche), Some(resumen)) = (desde, parche, resumen) else {
        return Ok(false);
    };
    let Some(base) = d.texto_base(chat, rel, desde) else {
        return Ok(false);
    };
    let (Ok(b), Ok(p)) = (Json::analizar(&base), Json::analizar(parche)) else {
        return Ok(false);
    };
    let Ok(Some(puesto)) = fusion::aplicar(Some(&b), Some(&p)) else {
        return Ok(false);
    };
    let texto = puesto.a_texto();
    if canonico::resumen(&texto) != resumen {
        return Ok(false);
    }
    d.escribir_texto(chat, rel, &texto)
}

/// `Parches.sacar`: lo que cambio de la version `desde` a la de ahora, y el
/// resumen de la de ahora. None si aqui no esta esa version.
pub fn sacar_parche<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    rel: &str,
    desde: Option<&str>,
) -> io::Result<Option<(String, String)>> {
    let Some(desde) = desde else {
        return Ok(None);
    };
    let Some(base) = d.texto_base(chat, rel, desde) else {
        return Ok(None);
    };
    let actual = d.texto_de(chat, rel)?;
    let parche = match (Json::analizar(&base), Json::analizar(&actual)) {
        (Ok(b), Ok(a)) => fusion::diferencia(Some(&b), Some(&a)).map(|p| p.a_texto()),
        _ => None,
    };
    Ok(Some((
        parche.unwrap_or_else(|| "null".into()),
        canonico::resumen(&actual),
    )))
}

// ------------------------------------------------------------ responder

/// Quien da, para cada archivo `suelto` que llega de `otro`, al que lo recibe.
pub type FabricaDeSueltos<'a> = dyn Fn(&Aparato) -> Box<dyn crate::al_lienzo::Recibe + 'a> + 'a;

/// **El lado que responde.** Atiende una conexion entera. Si viene alguien a
/// unirse al grupo, le da la primera letra libre.
pub struct Respondedor<'a, D: Disco + ?Sized> {
    pub disco: &'a D,
    /// Que esta pasando, en palabras, para la pantalla del que responde.
    pub estado: &'a dyn Fn(&str),
    pub ahora: &'a dyn Fn() -> i64,
    /// Donde escucha este aparato, para decirselo al otro.
    pub mi_puerto: u32,
    /// Quien vino y en que puerto escucha el.
    pub al_saludar: &'a dyn Fn(&Aparato, u32),
    /// Quien atiende un archivo `suelto` (`al_lienzo`), uno nuevo por
    /// archivo. Sin el, «No sé qué es «suelto»», como un aparato de antes.
    /// No hace falta estar libre para esto: no toca lo sincronizado.
    pub suelto: Option<&'a FabricaDeSueltos<'a>>,
}

impl<D: Disco + ?Sized> Respondedor<'_, D> {
    /// Un `suelto` ya leido: lo atiende quien diga [`Respondedor::suelto`].
    /// Solo devuelve error si la red se corto.
    fn atender_suelto<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        cruda: &[u8],
    ) -> Resultado<()> {
        let Some(fabrica) = self.suelto else {
            return enviar(
                canal,
                &Respuesta {
                    error: Some(format!("No sé qué es «{}»", crate::al_lienzo::SUELTO)),
                    ..Default::default()
                },
            );
        };
        let p: crate::al_lienzo::Suelto = serde_json::from_slice(cruda)?;
        let carpeta = std::env::temp_dir().join("pixpin-suelto");
        let mut quien = fabrica(otro);
        crate::al_lienzo::responder(canal, &p, &carpeta, &mut *quien).map_err(|e| match e {
            crate::al_lienzo::ErrorAlLienzo::Canal(c) => ErrorSincro::Canal(c),
            crate::al_lienzo::ErrorAlLienzo::Io(i) => ErrorSincro::Io(i),
            otro => fallo(otro.to_string()),
        })
    }

    /// **`camara_remota`** ([`crate::camara`]): como va la grabacion de este
    /// aparato, con su reloj para que el otro mida el desfase. Lo contesta
    /// quien atiende los sueltos ([`crate::al_lienzo::Recibe::camara`]); sin
    /// el, como un aparato de antes. Solo devuelve error si la red se corto.
    ///
    /// **En el otro sentido** (28-oct-2026): si la peticion trae una
    /// `grabacion`, es el otro diciendo como va **la suya** (el movil que
    /// graba y deja que el PC le mande capturas): se le pasa a quien atiende
    /// ([`crate::camara::Camara::anuncio_ajeno`]) con el desfase de su reloj
    /// medido de una vez (su `reloj` menos el de aqui), y se contesta igual.
    ///
    /// **El aviso del PC** (iPad, 1-nov-2026, `alAvisoDeCamara` de Android):
    /// lo que llega se le pasa tambien entero, como anuncio, a quien atiende
    /// ([`crate::camara::Camara::aviso`]) con la hora de aqui al llegar.
    fn atender_camara<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        cruda: &[u8],
    ) -> Resultado<()> {
        let mut quien = self.suelto.map(|fabrica| fabrica(otro));
        let ahora = (self.ahora)();
        let pregunta: Option<crate::camara::Pregunta> = serde_json::from_slice(cruda).ok();
        let aviso: Option<crate::camara::Anuncio> = serde_json::from_slice(cruda).ok();
        let anuncio = match quien.as_mut().and_then(|q| q.camara()) {
            Some(c) => {
                if let Some(p) = pregunta
                    && let Some(a) = p.suya.filter(|a| !a.grabacion.is_empty())
                {
                    let suyo = if a.reloj > 0 { a.reloj } else { p.reloj };
                    let desfase = if suyo > 0 { suyo - ahora } else { 0 };
                    c.anuncio_ajeno(otro, &a, desfase);
                }
                let mio = crate::camara::Anuncio {
                    t: crate::camara::PETICION.into(),
                    reloj: ahora,
                    ..c.anuncio().unwrap_or_else(crate::camara::Anuncio::nada)
                };
                if let Some(a) = aviso.filter(|a| a.error.is_none()) {
                    c.aviso(otro, &a, ahora);
                }
                mio
            }
            None => crate::camara::Anuncio {
                error: Some(format!("No sé qué es «{}»", crate::camara::PETICION)),
                ..Default::default()
            },
        };
        enviar(canal, &anuncio)
    }

    /// Lo que dice este aparato en su `hola` al contestar: `capacidades`
    /// (las del protocolo, como el Mac) y la camara ([`crate::CAPACIDADES_DEL_IPAD`])
    /// solo si hay quien atienda los sueltos ([`Respondedor::suelto`]).
    fn mis_capacidades<'a>(&self, capacidades: &[&'a str]) -> Vec<&'a str> {
        let mut todas = capacidades.to_vec();
        if self.suelto.is_some() {
            for c in crate::CAPACIDADES_DEL_IPAD {
                if !todas.contains(&c) {
                    todas.push(c);
                }
            }
        }
        todas
    }

    pub fn atender<F: Read + Write>(&self, flujo: F, nonce: [u8; 32]) -> Resultado<()> {
        self.atender_con_galeria(flujo, nonce, None)
    }

    /// [`Respondedor::atender`] con la galeria de capturas de este aparato
    /// (`galeria`). Sin ella, las peticiones de la galeria se contestan «No
    /// sé qué es», como un aparato de antes. Va aparte y no como un campo
    /// mas para no romper a quien ya construye el `Respondedor` (el PC
    /// simulado de las pruebas de Android, entre otros).
    pub fn atender_con_galeria<F: Read + Write>(
        &self,
        flujo: F,
        nonce: [u8; 32],
        galeria: Option<&dyn CapturasDelAparato>,
    ) -> Resultado<()> {
        self.atender_con(flujo, nonce, galeria, &crate::CAPACIDADES)
    }

    /// [`Respondedor::atender_con_galeria`] diciendo saber hacer
    /// `capacidades` (27-oct-2026): las pruebas fingen asi un PixPin de antes
    /// con ninguna. Solo se usa lo que dicen los dos.
    pub fn atender_con<F: Read + Write>(
        &self,
        flujo: F,
        nonce: [u8; 32],
        galeria: Option<&dyn CapturasDelAparato>,
        capacidades: &[&str],
    ) -> Resultado<()> {
        // `variante1` solo si este aparato sabe hacerlas.
        let con_variantes = crate::variantes::con_la_capacidad(capacidades);
        let capacidades = &con_variantes[..];
        let d = self.disco;
        let id = d.identidad()?;
        let codigo = id
            .codigo
            .clone()
            .ok_or_else(|| fallo("Este aparato no está en un grupo"))?;
        let clave = crate::codigo::clave_de_grupo(&codigo);
        let mut canal = Canal::saludar(flujo, &clave, nonce, false)?;
        let primera = leer_peticion(&mut canal)?;
        let hola = primera.hola.ok_or_else(|| fallo("Faltó el saludo"))?;
        let ahora = (self.ahora)();
        let actual = d.identidad()?;
        let base = miembros_o_yo(&actual);
        let otro;
        // Las bajas de los dos (`quitar_aparatos`, Android dic-2026).
        let bajas = quitar_aparatos::juntar_bajas(&actual.bajas, &hola.bajas);
        if hola.unirme {
            // Un quitado no vuelve en la lista del que se une; el que se une
            // va aparte (su ficha guardada, si la hay), y entra como nuevo.
            let actual = Identidad {
                bajas: bajas.clone(),
                ..actual.clone()
            };
            let suyos: Vec<Aparato> = hola
                .miembros
                .iter()
                .filter(|x| x.id != hola.yo.id)
                .cloned()
                .collect();
            let mut miembros =
                quitar_aparatos::juntar_miembros(&base, &suyos, None, &bajas, Some(&actual.yo.id));
            if let Some(f) = actual
                .miembros
                .iter()
                .chain(&hola.miembros)
                .find(|x| x.id == hola.yo.id)
            {
                miembros.push(f.clone());
            }
            // Si vuelve alguien que ya estuvo, recupera su letra **si sigue
            // libre** (Android 29-nov-2026): antes la recuperaba aunque otro
            // la tuviera ya, y asi salian dos aparatos con la misma. Lo que
            // sello con ella sigue siendo suyo igual: lo de ahora lleva su
            // codigo, no su letra.
            let ocupadas: Vec<char> = miembros
                .iter()
                .filter(|x| x.id != hola.yo.id)
                .filter_map(|x| x.letra.as_ref().and_then(|l| l.chars().next()))
                .collect();
            let suya = miembros
                .iter()
                .find(|x| x.id == hola.yo.id)
                .and_then(|x| x.letra.as_ref())
                .and_then(|l| l.chars().next())
                .filter(|l| !ocupadas.contains(l));
            let libre = suya
                .or_else(|| grupo::sena::libre(&ocupadas))
                .ok_or_else(|| fallo("El grupo ya tiene 26 aparatos"))?;
            // **Si se quito y vuelve**, entra como nuevo: con un `desde`
            // despues de su baja, y la baja vieja ya no le toca.
            let nuevo = Aparato {
                letra: Some(libre.to_string()),
                desde: quitar_aparatos::desde_al_volver(&hola.yo.id, &bajas, ahora),
                ..hola.yo.clone()
            };
            let mut juntos = grupo::juntar(
                &miembros
                    .into_iter()
                    .filter(|x| x.id != nuevo.id)
                    .collect::<Vec<_>>(),
                &[],
                None,
            );
            juntos.push(nuevo.clone());
            d.guardar_identidad(&Identidad {
                miembros: juntos.clone(),
                ..actual.clone()
            })?;
            enviar(
                &mut canal,
                &respuesta_hola(
                    &actual,
                    juntos,
                    ahora,
                    self.mi_puerto,
                    &self.mis_capacidades(capacidades),
                ),
            )?;
            d.avisar(disco::Cambio::Identidad);
            (self.estado)(&format!(
                "{} se unió al grupo con la letra {libre}",
                nuevo.nombre
            ));
            otro = nuevo;
        } else {
            // **Un aparato quitado del grupo ya no sincroniza**
            // (`quitar_aparatos`): se le dice y se corta. Las bajas que trajo
            // no se apuntan: no se le hace caso a quien ya no es del grupo.
            if quitar_aparatos::saluda_un_quitado(&hola.yo, &actual.miembros, &bajas) {
                let _ = enviar(
                    &mut canal,
                    &Respuesta {
                        error: Some(QUITADO.into()),
                        ..Default::default()
                    },
                );
                let _ = canal.vaciar();
                (self.estado)(&format!(
                    "{} intentó sincronizar, pero se quitó del grupo",
                    hola.yo.nombre
                ));
                return Err(fallo(QUITADO));
            }
            // Si el otro trae a alguien que entro antes con mi letra, me pongo
            // otra ya, y se la digo en este mismo saludo
            // ([`grupo::sin_letra_repetida`]).
            let actual = grupo::con_letra_propia(Identidad {
                miembros: quitar_aparatos::juntar_miembros(
                    &base,
                    &hola.miembros,
                    Some(&hola.yo),
                    &bajas,
                    Some(&actual.yo.id),
                ),
                bajas: bajas.clone(),
                ..actual.clone()
            });
            d.guardar_identidad(&actual)?;
            d.avisar(disco::Cambio::Identidad);
            otro = hola.yo.clone();
            let juntos = actual.miembros.clone();
            enviar(
                &mut canal,
                &respuesta_hola(
                    &actual,
                    juntos,
                    ahora,
                    self.mi_puerto,
                    &self.mis_capacidades(capacidades),
                ),
            )?;
        }
        (self.al_saludar)(&otro, hola.puerto);
        // **Visto por ultima vez** (`Disco::visto_por_ultima_vez`): para
        // proponer quitar los que no se usan.
        let _ = d.apuntar_visto(&otro.id, ahora);
        // Lo que dice saber, para lo que depende de todos los aparatos
        // (`marcador::CAPACIDAD`, `capacidades_vistas`).
        let _ = d.apuntar_capacidades(&otro.id, &hola.capacidades);
        // **Lo pulsado a mano va antes** (Android 0.236, [`turno`]): con una
        // manual de aqui en marcha o esperando, la automatica del otro oye
        // «ocupado» y vuelve luego; la manual del otro no, espera su turno
        // con el cerrojo.
        let reloj = ahora_de_verdad();
        if (!hola.manual && turno::ahora().hay_manual(reloj)) || !ocupar(d) {
            // El otro la pidio a mano y aqui iba una automatica: que ceda.
            if hola.manual {
                turno::pedida_de_fuera(reloj);
            }
            // Un archivo suelto no toca lo sincronizado: se atiende aunque
            // este aparato este ocupado con otro. Y sin el «ocupado» de
            // delante: quien manda lo leia como la respuesta a su primer
            // archivo y lo daba por fallado; quien sincroniza lo oye igual
            // con su primera peticion.
            return self.contestar_ocupado(&mut canal, &otro, true, false);
        }
        antes_de_la_vuelta(d);
        let sus = en_comun(&hola.capacidades, capacidades);
        let atendida = turno::Atendida {
            manual: hola.manual,
        };
        let guarda = turno::Atendiendo::empezar(hola.manual, turno::cierre(), reloj);
        let desfase = if hola.reloj > 0 {
            hola.reloj - ahora
        } else {
            0
        };
        let hecho = self.responder(
            &mut canal,
            &otro,
            galeria,
            None,
            &sus,
            Some((atendida, &guarda)),
            desfase,
        );
        drop(guarda);
        soltar(d);
        hecho
    }

    #[allow(clippy::too_many_arguments)]
    fn responder<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        galeria: Option<&dyn CapturasDelAparato>,
        acceso: Option<&AccesoDePersona<'_, D>>,
        sus_capacidades: &BTreeSet<String>,
        atendida: Option<(turno::Atendida, &turno::Atendiendo)>,
        desfase: i64,
    ) -> Resultado<()> {
        // Con quien sabe comprimir (`comprimido1`), lo de texto sale con
        // Deflate; con los demas, tal cual.
        canal.poner_comprimir(sus_capacidades.contains(crate::COMPRIMIDO));
        let mut con = Conexion {
            con_diario: sus_capacidades.contains(crate::DIARIO) && diario::activo(),
            // Solo con quien los dice, dentro del grupo (`sus_capacidades`
            // son las que dicen los dos).
            por_diferencias: sus_capacidades.contains(crate::DIARIO)
                && diario::activo()
                && sus_capacidades.contains(diferencias::CAPACIDAD)
                && diferencias::activo()
                && acceso.is_none(),
            reanudable: sus_capacidades.contains(crate::REANUDAR),
            con_borrados: sus_capacidades.contains(crate::borrados::CAPACIDAD),
            desfase,
            trozos: sus_capacidades.contains(crate::trozos::CAPACIDAD) && acceso.is_none(),
            ademanda: sus_capacidades.contains(crate::ademanda::CAPACIDAD) && acceso.is_none(),
            variantes: sus_capacidades.contains(crate::variantes::CAPACIDAD)
                && crate::variantes::sabe_hacer()
                && acceso.is_none(),
            ..Default::default()
        };
        if con.trozos {
            // Lo de aqui que nadie retomo en una semana.
            crate::trozos::limpiar_viejos(&self.disco.raiz(), ahora_de_verdad());
        }
        loop {
            if let Some((_, g)) = atendida {
                g.antes_de_pedir(ahora_de_verdad());
            }
            let leida = leer_peticion_cruda(canal);
            if let Some((_, g)) = atendida {
                g.al_pedir(ahora_de_verdad());
            }
            let (p, cruda) = match leida {
                Ok(p) => p,
                Err(e) if e.es_corte() => return Ok(()),
                Err(e) => return Err(e),
            };
            // Si sigue hablando, es que guardo la base que mando.
            if let Some(c) = con.orden_por_confirmar.take() {
                self.disco.confirmar_otro_orden(&otro.id, &c)?;
            }
            #[cfg(test)]
            oido::apuntar(&p);
            // **Punto seguro** ([`turno::Atendida`]): una manual de aqui, y
            // esta es la automatica del otro. Lo hecho hasta aqui esta
            // entero en los dos lados; lo demas, en su proxima vuelta. Nunca
            // a mitad de un archivo: lo que trae datos detras se atiende y
            // se corta en la siguiente.
            // Con «Detener» aqui, tambien a la manual del otro
            // (`Atendida.cortarAntesDe` con `detener`).
            if atendida.is_some_and(|(a, g)| {
                a.cortar_antes_de(&p.t, &turno::ahora(), ahora_de_verdad())
                    || (g.detener()
                        && !turno::CON_DATOS_DETRAS.contains(&p.t.as_str())
                        && p.t != "adios")
            }) {
                return self.contestar_ocupado(canal, otro, true, true);
            }
            // **«Enviados» no viaja** ([`turno::ENVIADOS`]): ni se mira, ni
            // se escribe, ni se borra desde fuera. Un `pon` trae los trozos
            // detras (salvo el reanudable, que espera la respuesta): se leen
            // y se tiran.
            if turno::es_local(p.chat.as_deref()) {
                if p.t == "pon" && !(p.reanudar && con.reanudable) {
                    recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                }
                if p.t == crate::trozos::VAN {
                    por_trozos::tragar(canal, &cruda)?;
                }
                enviar(
                    canal,
                    &Respuesta {
                        error: Some(turno::NO_VIAJA.into()),
                        ..Default::default()
                    },
                )?;
                continue;
            }
            // **Lo archivado aqui no viaja** (Android 0.286,
            // [`crate::archivados`]): a quien pregunta por el (un PinDesk que
            // aun no lo sabe) se le contesta lo mismo que justo antes de
            // archivarlo —sus apuntes, su proyecto y sus archivos
            // congelados—, asi no ve nada que borrar ni que mandar; lo que lo
            // cambiaria se rechaza sin tocar nada.
            if let Some(chat) = p.chat.as_deref()
                && self.disco.archivado(chat)
            {
                self.contestar_archivado(canal, otro, &p, &cruda, &con, acceso.is_some(), chat)?;
                continue;
            }
            // **A una persona de un chat compartido, lo del aparato entero no
            // se le contesta**: como un PixPin de antes (`SOLO_DEL_GRUPO`).
            // (Un `suelto` espera el «vale» antes de mandar los trozos: con
            // el «no», no llega ninguno y la conversacion sigue sana.)
            if acceso.is_some() && solo_del_grupo(&p.t) {
                if p.t == crate::trozos::VAN {
                    por_trozos::tragar(canal, &cruda)?;
                }
                enviar(
                    canal,
                    &Respuesta {
                        error: Some(format!("No sé qué es «{}»", p.t)),
                        ..Default::default()
                    },
                )?;
                continue;
            }
            if p.t == crate::al_lienzo::SUELTO {
                self.atender_suelto(canal, otro, &cruda)?;
                continue;
            }
            if p.t == crate::camara::PETICION {
                self.atender_camara(canal, otro, &cruda)?;
                continue;
            }
            if p.t == "adios" {
                enviar(canal, &Respuesta::default())?;
                canal.vaciar()?;
                // La muestra de fondo de los resumenes recordados, ya con la
                // conversacion cerrada.
                if acceso.is_none() {
                    muestra_de_fondo(self.disco);
                }
                return Ok(());
            }
            // **La galeria** (8-oct-2026). Sin capturas en este aparato,
            // como uno de antes: «No sé qué es».
            // **Las figuras propias** de «Mias» (Android 5-dic-2026): en la
            // carpeta de datos, como en el movil. Ver `figuras`.
            let hecho = if crate::trozos::es_de_trozos(&p.t) {
                self.atender_trozos(canal, &p, &cruda, &mut con)
            } else if crate::figuras::es_de_figuras(&p.t) {
                self.responder_figuras(canal, &p)
            } else if galeria::es_de_galeria(&p.t) {
                match galeria {
                    Some(c) => self.responder_galeria(canal, &p, c),
                    None => Err(fallo(format!("No sé qué es «{}»", p.t))),
                }
            } else {
                self.una(canal, otro, &p, &mut con, acceso)
            };
            match hecho {
                Ok(()) => {}
                // Lo de la red corta: el otro ya no esta.
                Err(e @ ErrorSincro::Canal(_)) => return Err(e),
                // Lo demas se le cuenta al otro, que lo ensena tal cual.
                Err(e) => enviar(
                    canal,
                    &Respuesta {
                        error: Some(e.to_string()),
                        ..Default::default()
                    },
                )?,
            }
        }
    }

    /// **Las cuatro peticiones de la galeria** (`Respondedor.responderGaleria`).
    /// Solo devuelve un error de red si la conversacion ya no se puede
    /// seguir; lo demas va al otro como `{"error":…}`.
    fn responder_galeria<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        p: &Peticion,
        c: &dyn CapturasDelAparato,
    ) -> Resultado<()> {
        let ahora = (self.ahora)();
        match p.t.as_str() {
            galeria::PETICION => {
                (self.estado)("Comparando la galería…");
                let yo = self.disco.identidad()?.yo.id;
                let e = galeria::poner_al_dia(c, &yo, ahora)?;
                enviar(
                    canal,
                    &Respuesta {
                        galeria: Some(galeria::entradas_a_texto(&e.entradas)),
                        tengo: e.tenia.into_iter().collect(),
                        ..Default::default()
                    },
                )
            }
            galeria::JUNTA => {
                let juntas = galeria::entradas_de_texto(p.parche.as_deref().unwrap_or("[]"))?;
                galeria::aplicar_juntas(c, &juntas, ahora)?;
                c.avisar();
                enviar(canal, &Respuesta::default())
            }
            galeria::DAME => {
                let n = galeria::nombre_valido(p.ruta.as_deref()).map_err(fallo)?;
                let sale = c
                    .abrir(&n)
                    .and_then(|r| Salida::de_fichero(&r).ok())
                    .ok_or_else(|| fallo(format!("No tengo «{n}»")))?;
                (self.estado)(&format!("Mandando «{n}»"));
                enviar(
                    canal,
                    &Respuesta {
                        bytes: sale.largo,
                        ..Default::default()
                    },
                )?;
                sale.mandar(canal, &mut |_| {})?;
                Ok(())
            }
            galeria::PON => {
                let n = match galeria::nombre_valido(p.ruta.as_deref()) {
                    Ok(n) => n,
                    Err(m) => {
                        // Los trozos ya vienen de camino: se leen y se tiran,
                        // o la conversacion se descuadra.
                        recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                        return Err(fallo(m));
                    }
                };
                // Lo que dice de ella: lo juntado, que llego justo antes con
                // `galeriajunta`.
                let e = galeria::leer(&c.raiz())
                    .entradas
                    .into_iter()
                    .find(|x| x.nombre == n)
                    .unwrap_or_else(|| galeria::Entrada::nueva(&n, ahora));
                (self.estado)(&format!("Recibiendo «{n}»"));
                let entera = recibir_captura(canal, c, &e, p.bytes, &mut |_| {})?;
                if entera {
                    galeria::apuntar_que_llego(c, &n)?;
                    c.avisar();
                }
                enviar(
                    canal,
                    &Respuesta {
                        saltado: !entera,
                        ..Default::default()
                    },
                )
            }
            otra => Err(fallo(format!("No sé qué es «{otra}»"))),
        }
    }

    /// **Las cuatro peticiones de las figuras propias**
    /// (`Respondedor.responderFiguras`): lo que pide quien dirige
    /// ([`Sesion::figuras`]). Solo devuelve un error de red si la
    /// conversacion ya no se puede seguir; lo demas va al otro como
    /// `{"error":…}`.
    fn responder_figuras<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        p: &Peticion,
    ) -> Resultado<()> {
        use crate::figuras;
        let raiz = self.disco.raiz();
        #[cfg(test)]
        if sin_figuras::es(&raiz) {
            if p.t == figuras::PON {
                recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
            }
            return Err(fallo(format!("No sé qué es «{}»", p.t)));
        }
        let ahora = (self.ahora)();
        match p.t.as_str() {
            figuras::PETICION => {
                (self.estado)("Comparando las figuras…");
                let e = figuras::poner_al_dia(&raiz, ahora)?;
                enviar(
                    canal,
                    &Respuesta {
                        figuras: Some(figuras::entradas_a_texto(&e.entradas)),
                        tengo: e.tenia.into_iter().collect(),
                        ..Default::default()
                    },
                )
            }
            figuras::JUNTAS => {
                let juntas = figuras::entradas_de_texto(p.parche.as_deref().unwrap_or("[]"));
                figuras::aplicar_juntas(&raiz, &juntas)?;
                self.disco.avisar(disco::Cambio::Figuras);
                enviar(canal, &Respuesta::default())
            }
            figuras::DAME => {
                let id = figuras::id_valido(p.ruta.as_deref()).map_err(fallo)?;
                let sale = figuras::abrir(&raiz, &id)
                    .and_then(|r| Salida::de_fichero(&r).ok())
                    .ok_or_else(|| fallo(format!("No tengo «{id}»")))?;
                enviar(
                    canal,
                    &Respuesta {
                        bytes: sale.largo,
                        ..Default::default()
                    },
                )?;
                sale.mandar(canal, &mut |_| {})?;
                Ok(())
            }
            figuras::PON => {
                let id = match figuras::id_valido(p.ruta.as_deref()) {
                    Ok(id) => id,
                    Err(m) => {
                        // Los trozos ya vienen de camino: se leen y se tiran.
                        recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                        return Err(fallo(m));
                    }
                };
                // Lo que dice de ella: lo juntado, que llego justo antes.
                let e = figuras::leer(&raiz)
                    .entradas
                    .into_iter()
                    .find(|x| x.id == id)
                    .unwrap_or_else(|| figuras::Entrada::nueva(&id));
                let entera = recibir_figura(canal, &raiz, &e, p.bytes, &mut |_| {})?;
                if entera {
                    self.disco.avisar(disco::Cambio::Figuras);
                }
                enviar(
                    canal,
                    &Respuesta {
                        saltado: !entera,
                        ..Default::default()
                    },
                )
            }
            otra => Err(fallo(format!("No sé qué es «{otra}»"))),
        }
    }

    /// Lo que se contesta sobre un chat archivado aqui (`Respondedor` de
    /// Android 0.286): lo congelado a lo que solo mira, «bueno» a `base` y
    /// [`crate::archivados::NO_VIAJA`] a lo que lo cambiaria (con los datos
    /// que vengan detras leidos y tirados, como con «Enviados»).
    #[allow(clippy::too_many_arguments)]
    fn contestar_archivado<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        p: &Peticion,
        cruda: &[u8],
        con: &Conexion,
        de_persona: bool,
        chat: &str,
    ) -> Resultado<()> {
        let d = self.disco;
        let congelado = crate::archivados::de(&d.raiz(), chat);
        let error = |t: &str| Respuesta {
            error: Some(t.into()),
            ..Default::default()
        };
        let r = match (congelado, p.t.as_str()) {
            (None, _) => error(crate::archivados::NO_VIAJA),
            (Some(_), _) if de_persona => error("No es un chat compartido contigo"),
            (Some(c), "inventario") => Respuesta {
                apuntes: if con.con_borrados {
                    c.apuntes
                } else {
                    c.apuntes.iter().map(Apunte::de_antes).collect()
                },
                proyecto: c.proyecto_portatil,
                sello_de_base: d.base(&otro.id, chat).map(|b| b.sello()),
                ..Default::default()
            },
            (Some(c), "archivos") => Respuesta {
                archivos: c.inventario,
                ..Default::default()
            },
            (Some(_), "mensajes") => {
                let suyos = crate::archivados::mensajes_por_clave(&d.raiz(), chat);
                Respuesta {
                    mensajes: p
                        .senas
                        .iter()
                        .filter_map(|s| {
                            suyos.iter().find(|(k, _)| k == s).map(|(_, m)| m.a_texto())
                        })
                        .collect(),
                    ..Default::default()
                }
            }
            // Lo acordado se da por bueno sin guardar nada: lo de aqui sigue
            // como estaba.
            (Some(_), "base") => Respuesta::default(),
            (Some(_), t) => {
                if t == "pon" && !(p.reanudar && con.reanudable) {
                    recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                }
                if t == crate::trozos::VAN {
                    por_trozos::tragar(canal, cruda)?;
                }
                error(crate::archivados::NO_VIAJA)
            }
        };
        enviar(canal, &r)
    }

    fn una<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        p: &Peticion,
        con: &mut Conexion,
        acceso: Option<&AccesoDePersona<'_, D>>,
    ) -> Resultado<()> {
        let d = self.disco;
        let conocidos = &mut con.conocidos;
        let alcances = &mut con.alcances;
        let ahora = (self.ahora)();
        // `chatPermitido`: con una persona, cualquier peticion con un chat
        // que no compartimos los dos es un error, sea cual sea.
        let chat = || -> Resultado<String> {
            let c = p.chat.clone().ok_or_else(|| fallo("Falta el chat"))?;
            if let Some(a) = acceso
                && !a.puede(&c)
            {
                return Err(fallo("No es un chat compartido contigo"));
            }
            Ok(c)
        };
        let ruta = || p.ruta.clone().ok_or_else(|| fallo("Falta la ruta"));
        let nombre = |rel: &str| rel.rsplit('/').next().unwrap_or(rel).to_string();
        match p.t.as_str() {
            // **Va TODO el catalogo a proposito, no es un descuido.**
            //
            // Comprobado contra el movil: `Protocolo.kt:290` (rama `main`)
            // es esta misma linea, `"catalogo" -> enviar(Respuesta(chats =
            // disco.chats()))`, sin mirar ningun campo de la peticion; y su
            // `Disco.chats()` (`Disco.kt:156`) devuelve la general mas todos
            // los proyectos. Quien recorta es **el que inicia la vuelta**,
            // con los chats que el usuario marco para ese aparato
            // (`SincronizarActivity.kt:404-423`, aqui `vuelta::una`).
            //
            // Filtrar aqui exigiria un campo nuevo en `Peticion`, y un
            // movil que no lo manda se quedaria sin catalogo: seria romper
            // el alambre para adelantar un recorte que el otro lado ya hace.
            //
            // A una persona de un chat compartido, eso si: solo los chats
            // donde estamos dentro los dos.
            "catalogo" => enviar(
                canal,
                &Respuesta {
                    chats: d
                        .chats()?
                        .into_iter()
                        .filter(|c| !turno::es_local(Some(&c.id)))
                        .filter(|c| !d.archivado(&c.id))
                        .filter(|c| acceso.is_none_or(|a| a.puede(&c.id)))
                        .collect(),
                    // Los archivados aqui (Android 0.286): quien dirige no
                    // los pide. A una persona, nada.
                    archivados: if acceso.is_none() {
                        d.archivados().into_iter().collect()
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
            ),
            // Que proyectos se borraron aqui, para que el otro no los
            // devuelva. A una persona, nada: borrar un chat compartido es
            // salir de el, no borrarselo a ella.
            "lapidas" => enviar(
                canal,
                &Respuesta {
                    // Las de «Enviados» no: cada aparato tiene el suyo.
                    lapidas: if acceso.is_none() {
                        d.lapidas()
                            .into_iter()
                            .filter(|l| !turno::es_local(Some(&l.chat)))
                            .map(|l| if con.con_borrados { l } else { l.de_antes() })
                            .collect()
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
            ),
            // Borralo tu tambien: alli se borro y aqui no se ha tocado desde
            // entonces.
            "borrarchat" => {
                if acceso.is_some() {
                    return Err(fallo("Una persona no borra proyectos"));
                }
                let c = chat()?;
                // **Con su lapida, se decide aqui** (Android 0.245): quien lo
                // tiene vivo es quien sabe si lo toco. Sin tocar, se borra;
                // decidido conservar, se dice; si no se puede saber, se queda
                // con su aviso a la vista. Sin lapida, como siempre: se borra.
                let l = p
                    .lapida
                    .as_ref()
                    .filter(|_| con.con_borrados)
                    .map(|l| LapidaDeChat {
                        chat: c.clone(),
                        cuando: l.cuando - con.desfase,
                        ..l.clone()
                    });
                let vivo =
                    d.chats()?.iter().any(|x| x.id == c) || !d.mensajes_por_clave(&c)?.is_empty();
                let que = match &l {
                    None => borrados::BORRADO,
                    Some(l) if borrados::conservado(d, l) => borrados::CONSERVADO,
                    Some(l) if !vivo => {
                        if !d.lapidas().iter().any(|x| x.chat == c) {
                            disco::anotar_lapida_entera_en(&d.sincro(), l)?;
                        }
                        borrados::BORRADO
                    }
                    Some(l) if borrados::intacto(d, &c, l, Some(&otro.id)) => borrados::BORRADO,
                    Some(_) => borrados::PENDIENTE,
                };
                if que == borrados::BORRADO && (l.is_none() || vivo) {
                    let quien = l
                        .as_ref()
                        .and_then(|l| l.de_nombre.clone())
                        .unwrap_or_else(|| otro.nombre.clone());
                    (self.estado)(&format!(
                        "Borrando «{}», borrado en {quien}…",
                        nombre_de(d, &c),
                    ));
                    d.borrar_chat(
                        &c,
                        &format!("Antes de borrarlo, borrado en {quien}"),
                        ahora,
                        &otro.id,
                    )?;
                    if let Some(l) = &l {
                        // La lapida que se cumple, tal cual (con su `id` y su
                        // testigo), para pasarla igual a un tercero.
                        disco::anotar_lapida_entera_en(&d.sincro(), l)?;
                    }
                }
                if que == borrados::PENDIENTE
                    && let Some(l) = &l
                {
                    borrados::anotar_aviso(
                        d,
                        borrados::AvisoDeBorrado {
                            chat: c.clone(),
                            aparato: Some(if l.aparato.trim().is_empty() {
                                otro.id.clone()
                            } else {
                                l.aparato.clone()
                            }),
                            de_nombre: Some(
                                l.de_nombre.clone().unwrap_or_else(|| otro.nombre.clone()),
                            ),
                            cuando: l.cuando,
                            lapida: Some(l.clone()),
                            ..Default::default()
                        },
                    );
                }
                enviar(
                    canal,
                    &Respuesta {
                        t: l.as_ref().map(|_| que.to_string()),
                        ..Default::default()
                    },
                )
            }
            // **«Aqui se decidio conservarlo»** (Android 0.245): la lapida de
            // este aparato, si es esa, se levanta.
            "levantar" => {
                if !con.con_borrados || acceso.is_some() {
                    return Err(fallo("No sé qué es «levantar»"));
                }
                let c = chat()?;
                let mia = d.lapidas().into_iter().find(|l| l.chat == c);
                if let Some(l) = &p.lapida {
                    borrados::anotar_conservado(
                        d,
                        &LapidaDeChat {
                            chat: c.clone(),
                            ..l.clone()
                        },
                    );
                }
                let es_esa = |mia: &LapidaDeChat| match &p.lapida {
                    Some(l) if l.id.is_some() => mia.es_la_misma(&LapidaDeChat {
                        chat: c.clone(),
                        ..l.clone()
                    }),
                    _ => true,
                };
                if mia.as_ref().is_some_and(es_esa) {
                    borrados::levantar_lapida(d, &c, true)?;
                }
                enviar(canal, &Respuesta::default())
            }
            // **Que chats siguen como quedaron con quien pregunta** (diario,
            // 27-oct-2026): de esos no hace falta ni el inventario. Solo a
            // quien dijo saber de diarios; a los demas, como un PinDesk de
            // antes.
            "novedades" => {
                if !con.con_diario {
                    return Err(fallo("No sé qué es «novedades»"));
                }
                let diario = d.diario();
                let cs = diario.cursores(&otro.id);
                let desde = cs.chats.values().map(|c| c.n).min().unwrap_or(0);
                let vista = d.vista_del_diario(desde);
                let quietos: Vec<String> = cs
                    .chats
                    .keys()
                    .filter(|c| vista.quieto(&cs, c) && acceso.is_none_or(|a| a.puede(c)))
                    .cloned()
                    .collect();
                enviar(
                    canal,
                    &Respuesta {
                        quietos,
                        ..Default::default()
                    },
                )
            }
            "inventario" => {
                let c = chat()?;
                (self.estado)(&format!(
                    "Comparando «{}» con {}…",
                    nombre_de(d, &c),
                    otro.nombre
                ));
                // Antes de tocar nada, como estaba. Si la copia no se pudo
                // hacer, la vuelta se para aqui: sin ella no hay con que
                // volver si lo que llega viene roto. Con el diario, si el
                // chat no se ha tocado desde la ultima copia, ni se mira.
                d.hacer_copia_si_cambio(
                    &c,
                    &format!("Antes de sincronizar con {}", otro.nombre),
                    ahora,
                )?;
                d.sellar()?;
                d.adoptar_documentos()?;
                // **El numero del diario cuando se miro el chat**: si al
                // cerrar quedo identico al del otro, ese es el cursor.
                if con.con_diario {
                    con.visto_en.insert(c.clone(), d.diario().ultimo());
                }
                let mut apuntes = d.apuntes(&c)?;
                con.vistos
                    .insert(c.clone(), crate::a_mitad::visto(&apuntes));
                let base = d.base(&otro.id, &c);
                // **«Tus cambios desde tu numero»** ([`diferencias`]): solo
                // lo cambiado en los dos lados, si quedamos donde quien pide
                // cree y al diario no se le escapo nada; si no, el entero.
                let mut parcial = None;
                if let Some(n) = p.cursor.filter(|_| con.por_diferencias) {
                    let cs = d.diario().cursores(&otro.id);
                    let suyo = cs.chats.get(&c);
                    let vista = d.vista_del_diario(suyo.map_or(0, |x| x.n));
                    let suyo = suyo.filter(|x| vista.vale_libro(&cs) && vista.vale(x));
                    let pedido = diferencias::Pedido {
                        cursor: n,
                        sello: p.sello_de_base.as_deref(),
                        cambiados: &p.senas,
                    };
                    let del_diario = suyo.and_then(|x| d.cambiados_en_el_diario(&c, x.n));
                    if let Some((sub, p)) = diferencias::responder(
                        &apuntes,
                        base.as_ref(),
                        suyo,
                        &pedido,
                        vista.por_chat.get(&c).copied().unwrap_or(0),
                        del_diario.as_ref(),
                    ) {
                        apuntes = sub;
                        parcial = Some(p);
                    }
                }
                enviar(
                    canal,
                    &Respuesta {
                        // Los campos de los borrados con testigo, solo a
                        // quien los sabe (`borrados2`).
                        apuntes: if con.con_borrados {
                            apuntes
                        } else {
                            apuntes.iter().map(Apunte::de_antes).collect()
                        },
                        proyecto: d.proyecto_portatil(&c)?.map(|p| p.a_texto()),
                        sello_de_base: base.as_ref().map(|b| b.sello()),
                        sello_fijo: base
                            .as_ref()
                            .filter(|_| con.por_diferencias)
                            .map(|b| b.sello_fijo()),
                        parcial,
                        ..Default::default()
                    },
                )
            }
            "mensajes" => {
                let suyos = d.mensajes_por_clave(&chat()?)?;
                let mensajes = p
                    .senas
                    .iter()
                    .filter_map(|s| suyos.iter().find(|(k, _)| k == s).map(|(_, m)| m.a_texto()))
                    .collect();
                enviar(
                    canal,
                    &Respuesta {
                        mensajes,
                        ..Default::default()
                    },
                )
            }
            "aplicar" => {
                let c = chat()?;
                alcances.remove(&c);
                let acordado = d.base(&otro.id, &c).map(|b| b.mensajes);
                let visto = con.vistos.entry(c.clone()).or_default();
                let poner = crate::a_mitad::sin_pisar(d, &c, &p.poner, visto, acordado.as_ref())?;
                // Lo que manda es lo que el da por puesto aqui.
                for m in p.poner.iter().filter_map(|t| kotlin::mensaje_de_texto(t)) {
                    visto.insert(kotlin::unico(&m), kotlin::resumen_de(&m));
                }
                if let Some(a) = acceso {
                    // **De una persona, solo lo de este chat**: ni mensajes
                    // que nombren archivos de otros chats, ni otro proyecto;
                    // y al borrar, nada de otros chats.
                    let vedado = |rel: &str| a.vedado(&c, rel);
                    let poner = crate::valla::solo_de_este_chat(d, &c, &poner, &vedado);
                    let marcas = marcas_a_mi_hora(&p.marcas, &c, con);
                    crate::valla::aplicar_mensajes_guardando_sabiendo(
                        d,
                        &c,
                        &poner,
                        &p.borrar,
                        ahora,
                        &a.prohibidos(),
                        &borrados::Sabido {
                            marcas: &marcas,
                            quien: Some(otro),
                        },
                    )?;
                    avisos_que_llegan(d, &c, &p.avisos, otro, con);
                    let llega = p.proyecto.as_deref().and_then(kotlin::proyecto_de_texto);
                    if let Some(pr) = crate::valla::proyecto_seguro(d, &c, llega, &vedado) {
                        d.guardar_proyecto(&pr)?;
                    }
                    return enviar(canal, &Respuesta::default());
                }
                let marcas = marcas_a_mi_hora(&p.marcas, &c, con);
                borrados::aplicar_sabiendo(
                    d,
                    &c,
                    &poner,
                    &p.borrar,
                    ahora,
                    &borrados::Sabido {
                        marcas: &marcas,
                        quien: Some(otro),
                    },
                )?;
                // Lo de aqui que sobrevivio a un borrado del otro: se dice a la
                // vista.
                avisos_que_llegan(d, &c, &p.avisos, otro, con);
                if let Some(pr) = p.proyecto.as_deref().and_then(kotlin::proyecto_de_texto) {
                    // Si llega el proyecto es que alli decidieron que sigue
                    // vivo: se levanta la lapida o la vuelta siguiente lo
                    // borraria otra vez.
                    d.quitar_lapida(&c)?;
                    d.guardar_proyecto(&pr)?;
                }
                enviar(canal, &Respuesta::default())
            }
            // **La version de pantalla de una foto** (`variante1`, Android
            // 0.287.0): unos cientos de KB en vez del original, que sigue a
            // demanda en el otro. Nunca el original: `{}` si no se puede
            // hacer. Solo dentro del grupo y si los dos la dijeron.
            crate::variantes::DAME if con.variantes => {
                let rel = ruta()?;
                let c = chat()?;
                if !(permitida(&rel) && suyo(d, alcances, &c, &rel)?) {
                    return Err(fallo(format!("No es de este chat: {rel}")));
                }
                let raiz = d.raiz();
                let original = d.ruta(&c, &rel);
                // Pasado el tiempo de la vuelta, la que haya que hacer, en la
                // siguiente; la ya hecha se sigue dando.
                if con.tiempo_de_variantes >= crate::variantes::TIEMPO_POR_VUELTA
                    && !crate::variantes::sabida(&raiz, &c, &rel, &original)
                {
                    return enviar(
                        canal,
                        &Respuesta {
                            error: Some(crate::variantes::LUEGO.into()),
                            ..Default::default()
                        },
                    );
                }
                let desde = std::time::Instant::now();
                let v = crate::variantes::servir(&raiz, &c, &rel, &original);
                con.tiempo_de_variantes += desde.elapsed();
                let Some((b, resumen)) = v else {
                    return enviar(canal, &Respuesta::default());
                };
                enviar(
                    canal,
                    &Respuesta {
                        bytes: b.len() as i64,
                        resumen: Some(resumen),
                        ..Default::default()
                    },
                )?;
                for t in b.chunks(crate::variantes::TROZO) {
                    canal.mandar(Tipo::Trozo, t)?;
                }
                Ok(())
            }
            // **¿Cuantos mas lo tienen confirmado?** (`ademanda_copias`): lo
            // acordado con los demas aparatos, sin contar a quien pregunta,
            // con el resumen del inventario (no se relee ningun archivo).
            crate::ademanda::COPIAS if con.ademanda && acceso.is_none() => {
                let c = chat()?;
                let infos = d.archivos(&c, conocidos)?;
                for a in &infos {
                    conocidos.insert(a.ruta.clone(), a.clone());
                }
                let tengo = p
                    .rutas
                    .iter()
                    .take(crate::ademanda::OFRECIDOS_POR_AVISO)
                    .map(|rel| {
                        infos
                            .iter()
                            .find(|a| &a.ruta == rel)
                            .map_or(0, |a| {
                                crate::ademanda::copias_de(
                                    d,
                                    &c,
                                    rel,
                                    &a.resumen,
                                    Some(&otro.id),
                                    ahora,
                                )
                            })
                            .to_string()
                    })
                    .collect();
                enviar(
                    canal,
                    &Respuesta {
                        tengo,
                        ..Default::default()
                    },
                )
            }
            // **Lo que el otro tiene y no manda** (`ademanda_ofrezco`): con la
            // politica «Todos» no deberia llegar nada; se contesta `{}` y lo
            // trae la vuelta que dirija el PC.
            crate::ademanda::OFREZCO if con.ademanda && acceso.is_none() => {
                chat()?;
                enviar(canal, &Respuesta::default())
            }
            "archivos" => {
                let c = chat()?;
                // `entero`: la verificacion entera de quien pide; aqui
                // tambien se vuelve a leer lo recordado.
                let mut lista = d.archivos_con(&c, conocidos, p.entero)?;
                if let Some(a) = acceso {
                    lista.retain(|x| !a.vedado(&c, &x.ruta));
                }
                for a in &lista {
                    conocidos.insert(a.ruta.clone(), a.clone());
                }
                con.ultimo_chat = Some(c.clone());
                alcances.insert(c, lista.iter().map(|a| a.ruta.clone()).collect());
                enviar(
                    canal,
                    &Respuesta {
                        archivos: lista,
                        ..Default::default()
                    },
                )
            }
            // **Reanudable** (`reanudar1`): primero se dice cuanto hay ya de
            // esa version y luego llegan solo los trozos que faltan. Solo de
            // quien lo sabe hacer: el que no, manda los trozos sin esperar.
            "pon" if p.reanudar && con.reanudable => {
                let rel = ruta()?;
                let c = p.chat.clone().filter(|c| !c.trim().is_empty());
                let permitido = permitida(&rel)
                    && !es_texto(&rel)
                    && p.bytes >= 0
                    && p.resumen.is_some()
                    && c.as_ref().is_some_and(|c| {
                        acceso.is_none_or(|a| a.puede(c) && a.puede_escribir(c, &rel))
                    });
                let (Some(c), Some(resumen), true) = (c, p.resumen.clone(), permitido) else {
                    // Aun no ha salido ningun trozo: basta con decir que no.
                    return Err(fallo(format!("No es de este chat: {rel}")));
                };
                alcances.remove(&c);
                conocidos.remove(&rel);
                let desde = d.ya_llegado(&c, &rel, &resumen, p.bytes);
                enviar(
                    canal,
                    &Respuesta {
                        desde_byte: desde,
                        ..Default::default()
                    },
                )?;
                (self.estado)(&format!("Recibiendo {}", nombre(&rel)));
                let mut roto = None;
                let entero = d.escribir_reanudable(&c, &rel, &resumen, p.bytes, desde, &mut |s| {
                    match recibir_trozos(canal, p.bytes - desde, s, &mut |_| {}) {
                        Ok(r) => Ok(r.is_some()),
                        Err(e) => {
                            let texto = e.to_string();
                            roto = Some(e);
                            Err(io::Error::other(texto))
                        }
                    }
                });
                if let Some(e) = roto {
                    return Err(e);
                }
                enviar(
                    canal,
                    &Respuesta {
                        saltado: !entero?,
                        ..Default::default()
                    },
                )
            }
            "pon" => {
                let rel = ruta()?;
                // **De una persona, solo lo de este chat**: los trozos ya
                // vienen por el cable; se leen y se tiran, o la conversacion
                // se descuadra. Y se dice que no.
                if let Some(a) = acceso
                    && !p.chat.as_deref().is_some_and(|c| a.puede_escribir(c, &rel))
                {
                    recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                    return Err(fallo(format!("No es de este chat: {rel}")));
                }
                // Sin `chat` y sin un «archivos» previo que lo diga no se
                // sabe DE QUE conversacion es esto. Antes caia a la cadena
                // vacia, que no es un chat: el fichero se escribia con un id
                // que no existe y quedaba fuera de toda conversacion. Se
                // rechaza como una ruta no permitida, leyendo los trozos que
                // ya vienen para no perder el paso.
                let Some(c) = p
                    .chat
                    .clone()
                    .or_else(|| con.ultimo_chat.clone())
                    .filter(|c| !c.trim().is_empty())
                else {
                    recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                    return Err(fallo(format!("«pon» sin chat para {rel}")));
                };
                (self.estado)(&format!("Recibiendo {}", nombre(&rel)));
                conocidos.remove(&rel);
                alcances.remove(&c);
                if !permitida(&rel) {
                    // Los trozos ya vienen: se leen y se tiran para no
                    // perder el paso de la conversacion.
                    recibir_trozos(canal, p.bytes, &mut io::sink(), &mut |_| {})?;
                    return Err(fallo(format!("Ruta no permitida: {rel}")));
                }
                let mut roto = None;
                let entero = d.escribir_archivo_de(
                    &c,
                    &rel,
                    p.bytes,
                    &mut |s| match recibir_trozos(canal, p.bytes, s, &mut |_| {}) {
                        Ok(r) => Ok(r.is_some()),
                        Err(e) => {
                            let texto = e.to_string();
                            roto = Some(e);
                            Err(io::Error::other(texto))
                        }
                    },
                );
                if let Some(e) = roto {
                    return Err(e);
                }
                enviar(
                    canal,
                    &Respuesta {
                        saltado: !entero?,
                        ..Default::default()
                    },
                )
            }
            "parche" => {
                let rel = ruta()?;
                let c = p.chat.clone().unwrap_or_default();
                if !(permitida(&rel) && es_texto(&rel)) {
                    return Err(fallo(format!("No se puede parchear: {rel}")));
                }
                if let Some(a) = acceso {
                    let c = chat()?;
                    if !a.puede_escribir(&c, &rel) {
                        return Err(fallo(format!("No es de este chat: {rel}")));
                    }
                }
                (self.estado)(&format!("Recibiendo cambios de {}", nombre(&rel)));
                conocidos.remove(&rel);
                alcances.remove(&c);
                let puesto = poner_parche(
                    d,
                    &c,
                    &rel,
                    p.desde.as_deref(),
                    p.parche.as_deref(),
                    p.resumen.as_deref(),
                )?;
                enviar(
                    canal,
                    &Respuesta {
                        falta_base: !puesto,
                        ..Default::default()
                    },
                )
            }
            "damecambios" => {
                let rel = ruta()?;
                let c = chat()?;
                // De una persona, ademas, nada que sea tambien de otro chat.
                let es_suyo =
                    suyo(d, alcances, &c, &rel)? && acceso.is_none_or(|a| !a.vedado(&c, &rel));
                if !(permitida(&rel) && es_texto(&rel) && es_suyo) {
                    return Err(fallo(format!("No es de este chat: {rel}")));
                }
                (self.estado)(&format!("Mandando cambios de {}", nombre(&rel)));
                let r = match sacar_parche(d, &c, &rel, p.desde.as_deref())? {
                    None => Respuesta {
                        falta_base: true,
                        ..Default::default()
                    },
                    Some((parche, resumen)) => Respuesta {
                        parche: Some(parche),
                        resumen: Some(resumen),
                        ..Default::default()
                    },
                };
                enviar(canal, &r)
            }
            "dame" => {
                let rel = ruta()?;
                let c = chat()?;
                // De una persona, ademas, nada que sea tambien de otro chat.
                let es_suyo =
                    suyo(d, alcances, &c, &rel)? && acceso.is_none_or(|a| !a.vedado(&c, &rel));
                if !(permitida(&rel) && es_suyo) {
                    return Err(fallo(format!("No es de este chat: {rel}")));
                }
                (self.estado)(&format!("Mandando {}", nombre(&rel)));
                // Reanudar: solo lo que le falta, si lo pide quien sabe.
                let desde = if p.desde_byte > 0 && con.reanudable && !es_texto(&rel) {
                    p.desde_byte
                        .min(std::fs::metadata(d.ruta(&c, &rel)).map_or(0, |m| m.len() as i64))
                } else {
                    0
                };
                let sale = Salida::de_desde(d, &c, &rel, desde)?;
                enviar(
                    canal,
                    &Respuesta {
                        bytes: sale.largo,
                        desde_byte: desde,
                        ..Default::default()
                    },
                )?;
                sale.mandar(canal, &mut |_| {})?;
                Ok(())
            }
            "base" => {
                let c = chat()?;
                let base = p.base.clone().unwrap_or_default();
                // Antes que la base que los nombra.
                d.guardar_objetos_de_base(&c, &base);
                // **Lo mismo acordado, en otro orden**: se queda el de aqui
                // hasta que el otro diga algo mas (entonces ya guardo el
                // suyo); si se corta aqui, valen los dos.
                if d.es_otro_orden(&otro.id, &c, &base) {
                    d.guardar_otro_orden(&otro.id, &c, &base)?;
                    con.orden_por_confirmar = Some(c.clone());
                } else {
                    d.guardar_base(&otro.id, &c, &base)?;
                }
                d.apuntar_vez(&otro.id, ahora)?;
                // **Hasta donde quedo igual** (diario): solo si quien dirige
                // vio los dos lados identicos y lo dice; si no, lo de antes
                // ya no vale.
                // Con el sello de la base que acompana: un cursor de otra no
                // vale. Y el numero del otro, para pedirle lo mismo cuando
                // dirija yo.
                let mut mio = None;
                if con.con_diario {
                    let cursor =
                        con.visto_en
                            .get(&c)
                            .filter(|_| p.entero)
                            .map(|n| diario::Cursor {
                                n: *n,
                                sello: base.sello(),
                                suyo: p.cursor.filter(|_| con.por_diferencias).unwrap_or(-1),
                                ..Default::default()
                            });
                    mio = cursor.as_ref().map(|c| c.n).filter(|_| con.por_diferencias);
                    d.diario().poner_cursor(&otro.id, &c, cursor);
                }
                enviar(
                    canal,
                    &Respuesta {
                        cursor: mio,
                        ..Default::default()
                    },
                )?;
                (self.estado)(&format!(
                    "«{}» al día con {}",
                    nombre_de(d, &c),
                    otro.nombre
                ));
                Ok(())
            }
            // **Las listas de los chats compartidos, entre aparatos del
            // grupo** (13-oct-2026): se juntan enteras —son mias— y el otro
            // aparato entra en los que estoy yo.
            "compartidos" if acceso.is_none() => {
                let cd = CompartidosEnDisco::nuevo(&d.raiz());
                let yo = cd.yo_de(d)?;
                let su_ficha =
                    compartidos::ficha_de_texto(p.persona.as_deref()).filter(|f| f.id == otro.id);
                let suyos = compartidos::de_texto(p.compartidos.as_deref());
                let juntos = cd.cambiar(|mios| -> io::Result<_> {
                    Ok(compartidos::juntar_del_grupo(
                        &mios,
                        &suyos,
                        &yo,
                        su_ficha.as_ref(),
                        ahora,
                    ))
                })?;
                d.avisar(disco::Cambio::Identidad);
                enviar(
                    canal,
                    &Respuesta {
                        compartidos: Some(compartidos::a_texto(&juntos)),
                        persona: Some(compartidos::ficha_a_texto(&yo.ficha(0))),
                        ..Default::default()
                    },
                )
            }
            // **Las listas, con una persona**: solo las de los chats donde
            // constamos los dos, y sin admitir chats nuevos. Asi se entera
            // cada uno de quien entro y quien salio.
            "miembros" => {
                let Some(a) = acceso else {
                    return Err(fallo("No sé qué es «miembros»"));
                };
                let cd = CompartidosEnDisco::nuevo(&d.raiz());
                let rastro = compartidos::con_rastro(&cd.leer(), &a.yo, &otro.id);
                let suyos: Vec<ChatCompartido> = compartidos::de_texto(p.compartidos.as_deref())
                    .into_iter()
                    .filter(|c| rastro.contains(&c.chat))
                    .collect();
                let juntos = cd.cambiar(|mios| -> io::Result<_> {
                    Ok(compartidos::juntar_todos(&mios, &suyos, |_| false))
                })?;
                let mios: Vec<ChatCompartido> = juntos
                    .into_iter()
                    .filter(|c| rastro.contains(&c.chat))
                    .collect();
                enviar(
                    canal,
                    &Respuesta {
                        compartidos: Some(compartidos::a_texto(&mios)),
                        ..Default::default()
                    },
                )
            }
            otra => Err(fallo(format!("No sé qué es «{otra}»"))),
        }
    }

    /// Se sigue contestando «ocupado» hasta que el otro se despida o corte.
    /// Cerrar aqui mismo, como el movil, en Windows manda un RST si su
    /// siguiente peticion ya viene de camino, y ese RST se lleva el «ocupado»
    /// sin leer.
    ///
    /// `avisar_ya`: el «ocupado» va enseguida, sin esperar peticion. A una
    /// persona, como siempre; al grupo ya no tras el `hola` (Android 0.236):
    /// solo como respuesta a la peticion que se corta en un punto seguro.
    fn contestar_ocupado<F: Read + Write>(
        &self,
        canal: &mut Canal<F>,
        otro: &Aparato,
        con_sueltos: bool,
        avisar_ya: bool,
    ) -> Resultado<()> {
        let ocupado = Respuesta {
            error: Some(OCUPADO.into()),
            ..Default::default()
        };
        if avisar_ya {
            enviar(canal, &ocupado)?;
            canal.vaciar()?;
        }
        while let Ok((p, cruda)) = leer_peticion_cruda(canal) {
            if con_sueltos && p.t == crate::al_lienzo::SUELTO {
                if self.atender_suelto(canal, otro, &cruda).is_err() {
                    break;
                }
                continue;
            }
            // La camara del movil tampoco toca lo sincronizado.
            if con_sueltos && p.t == crate::camara::PETICION {
                if self.atender_camara(canal, otro, &cruda).is_err() {
                    break;
                }
                continue;
            }
            // Lo que trae trozos detras se lee entero, o se descuadra.
            if p.t == crate::trozos::VAN && por_trozos::tragar(canal, &cruda).is_err() {
                break;
            }
            let adios = p.t == "adios";
            let r = if adios {
                Respuesta::default()
            } else {
                ocupado.clone()
            };
            if enviar(canal, &r).is_err() || adios {
                break;
            }
        }
        Ok(())
    }

    /// **Atiende a una persona de un chat compartido**
    /// (`Respondedor.atenderPersona`, 13-oct-2026): la conversacion empieza
    /// con `PXC1` y no con el codigo del grupo. Solo se habla con quien esta
    /// en la lista de algun chat compartido conmigo, y solo de los chats
    /// donde estamos dentro los dos ([AccesoDePersona]). Lo del aparato
    /// entero (la galeria, borrar proyectos, archivos sueltos, las listas del
    /// grupo) se le contesta como un PixPin de antes.
    pub fn atender_persona<F: Read + Write>(&self, flujo: F, nonce: [u8; 32]) -> Resultado<()> {
        self.atender_persona_con(flujo, nonce, &crate::CAPACIDADES)
    }

    /// [`Respondedor::atender_persona`] diciendo saber hacer `capacidades`.
    pub fn atender_persona_con<F: Read + Write>(
        &self,
        flujo: F,
        nonce: [u8; 32],
        capacidades: &[&str],
    ) -> Resultado<()> {
        let d = self.disco;
        let cd = CompartidosEnDisco::nuevo(&d.raiz());
        let yo = cd.yo_de(d)?;
        let lista = cd.leer();
        let mut quien: Option<compartidos::Persona> = None;
        let (mut canal, _) = Canal::entre_personas(flujo, &yo.llaves, nonce, false, |clave| {
            quien = compartidos::por_clave(&lista, &yo.id, &compartidos::b64(clave));
            quien.is_some()
        })?;
        let persona = quien.ok_or(ErrorSincro::Canal(ErrorCanal::NoEsMiembro))?;
        let hola = leer_peticion(&mut canal)?
            .hola
            .ok_or_else(|| fallo("Faltó el saludo"))?;
        // La clave manda: el id que dice tener tiene que ser el de la ficha
        // de esa clave.
        if hola.yo.id != persona.id {
            return Err(fallo("No es quien dice ser"));
        }
        let otro = Aparato {
            id: persona.id.clone(),
            nombre: persona.nombre.clone(),
            ..Default::default()
        };
        enviar(
            &mut canal,
            &Respuesta {
                hola: Some(Hola {
                    yo: Aparato {
                        id: yo.id.clone(),
                        nombre: yo.nombre.clone(),
                        ..Default::default()
                    },
                    reloj: (self.ahora)(),
                    puerto: self.mi_puerto,
                    capacidades: capacidades.iter().map(|c| c.to_string()).collect(),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )?;
        (self.al_saludar)(&otro, hola.puerto);
        let reloj = ahora_de_verdad();
        if (!hola.manual && turno::ahora().hay_manual(reloj)) || !ocupar(d) {
            if hola.manual {
                turno::pedida_de_fuera(reloj);
            }
            return self.contestar_ocupado(&mut canal, &otro, false, true);
        }
        antes_de_la_vuelta(d);
        let acceso = AccesoDePersona::nuevo(d, &yo.id, &persona.id);
        let _ = d.apuntar_capacidades(&persona.id, &hola.capacidades);
        let sus = en_comun(&hola.capacidades, capacidades);
        let atendida = turno::Atendida {
            manual: hola.manual,
        };
        let guarda = turno::Atendiendo::empezar(hola.manual, turno::cierre(), reloj);
        let desfase = if hola.reloj > 0 {
            hola.reloj - (self.ahora)()
        } else {
            0
        };
        let hecho = self.responder(
            &mut canal,
            &otro,
            None,
            Some(&acceso),
            &sus,
            Some((atendida, &guarda)),
            desfase,
        );
        drop(guarda);
        soltar(d);
        hecho
    }

    /// **Alguien viene con una invitacion** (`Respondedor.atenderInvitacion`)
    /// al chat `chat`: el canal va con la clave del codigo de la invitacion
    /// (`PXI1`). Se le mete en la lista, firmado por este aparato, y se le da
    /// la lista entera; el chat en si lo pide despues como persona, ya con su
    /// clave ([Respondedor::atender_persona]). Devuelve su ficha, para decir
    /// quien entro.
    pub fn atender_invitacion<F: Read + Write>(
        &self,
        flujo: F,
        nonce: [u8; 32],
        codigo: &str,
        chat: &str,
    ) -> Resultado<compartidos::Persona> {
        let d = self.disco;
        let clave = crate::invitacion::clave(codigo);
        let mut canal = Canal::saludar_con(flujo, &clave, nonce, false, MAGIA_DE_INVITACION)?;
        let p = leer_peticion(&mut canal)?;
        if p.t != "unirme" {
            return Err(fallo("Se esperaba «unirme»"));
        }
        let hola = p.hola.ok_or_else(|| fallo("Faltó el saludo"))?;
        let ficha = compartidos::ficha_de_texto(p.persona.as_deref())
            .filter(|f| f.id == hola.yo.id && !f.clave.trim().is_empty())
            .ok_or_else(|| fallo("Faltó su ficha"))?;
        let cd = CompartidosEnDisco::nuevo(&d.raiz());
        let yo = cd.yo_de(d)?;
        let ahora = (self.ahora)();
        let hecho = cd.cambiar(|l| -> Resultado<_> {
            let c = l
                .iter()
                .find(|c| c.chat == chat)
                .ok_or_else(|| fallo("Este chat ya no está compartido"))?;
            let nuevo = compartidos::invitar(c, &yo, &ficha, ahora).map_err(fallo)?;
            Ok(l.into_iter()
                .map(|x| if x.chat == chat { nuevo.clone() } else { x })
                .collect())
        });
        let junto = match hecho {
            Ok(l) => l
                .into_iter()
                .find(|c| c.chat == chat)
                .ok_or_else(|| fallo("Este chat ya no está compartido"))?,
            Err(e) => {
                let _ = enviar(
                    &mut canal,
                    &Respuesta {
                        error: Some(e.to_string()),
                        ..Default::default()
                    },
                );
                let _ = canal.vaciar();
                return Err(e);
            }
        };
        enviar(
            &mut canal,
            &Respuesta {
                hola: Some(Hola {
                    yo: Aparato {
                        id: yo.id.clone(),
                        nombre: yo.nombre.clone(),
                        ..Default::default()
                    },
                    reloj: ahora,
                    puerto: self.mi_puerto,
                    ..Default::default()
                }),
                compartidos: Some(compartidos::a_texto(std::slice::from_ref(&junto))),
                ..Default::default()
            },
        )?;
        (self.al_saludar)(
            &Aparato {
                id: ficha.id.clone(),
                nombre: ficha.nombre.clone(),
                ..Default::default()
            },
            hola.puerto,
        );
        // El «adios»: si no llega, lo hecho hecho esta.
        if leer_peticion(&mut canal).is_ok() {
            let _ = enviar(&mut canal, &Respuesta::default());
            let _ = canal.vaciar();
        }
        d.avisar(disco::Cambio::Identidad);
        (self.estado)(&format!("{} entró en «{}»", ficha.nombre, junto.nombre));
        Ok(ficha)
    }
}

/// Lo que es del aparato entero y no de un chat: a una persona no se le
/// contesta (`SOLO_DEL_GRUPO`).
/// Las marcas que llegan en un `aplicar` (solo con `borrados2`), de ese chat
/// y en la hora de aqui.
fn marcas_a_mi_hora(marcas: &[disco::Marca], chat: &str, con: &Conexion) -> Vec<disco::Marca> {
    if !con.con_borrados {
        return Vec::new();
    }
    marcas
        .iter()
        .filter(|m| m.chat == chat)
        .map(|m| disco::Marca {
            cuando: m.cuando - con.desfase,
            ..m.clone()
        })
        .collect()
}

/// Los avisos que llegan en un `aplicar`: lo de aqui que sobrevivio a un
/// borrado del otro.
fn avisos_que_llegan<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    avisos: &[disco::Marca],
    otro: &Aparato,
    con: &Conexion,
) {
    if !con.con_borrados {
        return;
    }
    for m in avisos.iter().filter(|m| m.chat == chat) {
        let Some(uid) = &m.uid else {
            continue;
        };
        borrados::anotar_aviso(
            d,
            borrados::AvisoDeBorrado {
                chat: chat.into(),
                uid: Some(uid.clone()),
                aparato: Some(m.aparato.clone().unwrap_or_else(|| otro.id.clone())),
                de_nombre: Some(m.de_nombre.clone().unwrap_or_else(|| otro.nombre.clone())),
                cuando: m.cuando - con.desfase,
                ..Default::default()
            },
        );
    }
}

fn solo_del_grupo(t: &str) -> bool {
    t == crate::al_lienzo::SUELTO
        || t == crate::camara::PETICION
        || galeria::es_de_galeria(t)
        || crate::figuras::es_de_figuras(t)
        || t == "compartidos"
        || t == "borrarchat"
        || crate::trozos::es_de_trozos(t)
}

/// Si `rel` es de `chat`, con lo que es de cada chat calculado una vez por
/// conexion (**uno por chat**, 27-oct-2026: quien dirige ya pide los
/// archivos de varios chats mezclados, por prioridad). Lo que se escribe en
/// un chat le borra el suyo.
fn suyo<D: Disco + ?Sized>(
    d: &D,
    alcances: &mut HashMap<String, HashSet<String>>,
    chat: &str,
    rel: &str,
) -> Resultado<bool> {
    if let Some(r) = alcances.get(chat) {
        return Ok(r.contains(rel));
    }
    let rutas: HashSet<String> = d.alcance(chat)?.into_iter().map(|(r, _)| r).collect();
    let es = rutas.contains(rel);
    alcances.insert(chat.to_string(), rutas);
    Ok(es)
}

/// Lo que recuerda quien responde durante una conexion.
#[derive(Default)]
struct Conexion {
    /// Lo que es de cada chat, calculado al preguntar por sus archivos: sin
    /// esto, cada archivo pedido volveria a recorrer el chat entero.
    alcances: HashMap<String, HashSet<String>>,
    /// Los resumenes ya calculados en esta conexion.
    conocidos: HashMap<String, ArchivoInfo>,
    /// El chat del ultimo «archivos»: el de un «pon» que no dice el suyo.
    ultimo_chat: Option<String>,
    /// El numero del diario cuando se miro cada chat (`inventario`).
    visto_en: HashMap<String, i64>,
    /// Lo que se le dijo de cada chat, para no pisar lo que se toque despues
    /// ([`crate::a_mitad`]).
    vistos: HashMap<String, crate::a_mitad::Visto>,
    /// Con el otro se habla de diarios (`diario1`).
    con_diario: bool,
    /// Y se contesta el inventario por diferencias (`desde1`).
    por_diferencias: bool,
    /// El chat de una base con lo mismo que la de aqui en otro orden, a la
    /// espera de saber que el otro tambien la guardo.
    orden_por_confirmar: Option<String>,
    /// Y de reanudar (`reanudar1`).
    reanudable: bool,
    /// Y de borrados con testigo (`borrados2`, Android 0.245).
    con_borrados: bool,
    /// Cuanto va adelantado el reloj del otro (a ojo, del saludo): para poner
    /// sus marcas en la hora de aqui.
    desfase: i64,
    /// Con el otro se habla por trozos (`trozos1`, y no es una persona).
    trozos: bool,
    /// Lo que se esta recibiendo por trozos en esta conexion
    /// (`trozos_pon` → `trozos_van` → `trozos_fin`).
    llegando: HashMap<String, crate::trozos::Parcial>,
    /// Con el otro se habla de adjuntos a demanda (`ademanda1`).
    ademanda: bool,
    /// Y se le sirven versiones de pantalla (`variante1`).
    variantes: bool,
    /// Lo gastado en hacer variantes en esta conexion.
    tiempo_de_variantes: std::time::Duration,
}

/// Lo que baja solo este aparato, para el saludo, si dice `ademanda1`
/// (el PC: todo, [`crate::ademanda::Politica::del_pc`]).
fn descarga_de(capacidades: &[&str]) -> Option<crate::ademanda::Politica> {
    capacidades
        .contains(&crate::ademanda::CAPACIDAD)
        .then(crate::ademanda::Politica::del_pc)
}

/// Lo que saben hacer los dos: lo que dijo el otro y digo yo.
fn en_comun(suyas: &[String], mias: &[&str]) -> BTreeSet<String> {
    suyas
        .iter()
        .filter(|c| mias.contains(&c.as_str()))
        .cloned()
        .collect()
}

/// **Con el aparato ya ocupado y antes del primer chat** (27-oct-2026, los
/// dos lados): fuera los restos de una vuelta que murio a medias
/// ([Disco::limpiar_restos]) y el diario al dia con lo escrito sin apuntar
/// ([Disco::barrer]).
pub fn antes_de_la_vuelta<D: Disco + ?Sized>(d: &D) {
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |x| x.as_millis() as i64);
    d.resumenes().olvidar_lo_pequeno();
    d.limpiar_restos(ahora);
    // Las lapidas de lo que volvio a existir y lo que caduco de la papelera
    // (Android 0.245).
    crate::borrados::antes_de_la_vuelta(d, ahora);
    d.barrer();
}

/// **La verificacion de fondo** de los resumenes recordados
/// ([`crate::resumenes`]): una muestra pequena al acabar una vuelta. Lo que
/// no cuadre se apunta en el diario y su chat se mira la proxima vez.
pub(crate) fn muestra_de_fondo<D: Disco + ?Sized>(d: &D) {
    let malas = d.resumenes().muestra_si_toca(ahora_de_verdad());
    if !malas.is_empty() {
        d.diario().archivos(&malas);
    }
}

fn nombre_de<D: Disco + ?Sized>(d: &D, chat: &str) -> String {
    d.nombre_de_chat(chat)
}

fn miembros_o_yo(id: &Identidad) -> Vec<Aparato> {
    if id.miembros.is_empty() {
        vec![id.yo.clone()]
    } else {
        id.miembros.clone()
    }
}

fn respuesta_hola(
    yo: &Identidad,
    miembros: Vec<Aparato>,
    ahora: i64,
    puerto: u32,
    capacidades: &[&str],
) -> Respuesta {
    Respuesta {
        hola: Some(Hola {
            yo: yo.yo.clone(),
            miembros,
            reloj: ahora,
            puerto,
            capacidades: capacidades.iter().map(|c| c.to_string()).collect(),
            bajas: yo.bajas.clone(),
            descarga: descarga_de(capacidades),
            ..Default::default()
        }),
        ..Default::default()
    }
}

// ------------------------------------------------------------ dirigir

/// Lo que paso en una vuelta, para contarlo al acabar (`Sesion.Hecho`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hecho {
    pub traidos: usize,
    pub enviados: usize,
    pub borrados: usize,
    pub archivos: usize,
    /// Lo que cambio en los dos aparatos y se junto.
    pub fusionados: usize,
    /// Lo borrado en un lado que se quedo porque en el otro se cambio.
    pub rescatados: usize,
    /// Proyectos enteros borrados en un lado que se borraron en el otro
    /// (`Sesion::resolver_lapidas`).
    pub chats_borrados: usize,
    /// Lo borrado en un aparato que sigue vivo y ha quedado con su aviso a
    /// la vista (`borrados::AvisoDeBorrado`).
    pub avisados: usize,
    /// Bytes que no hizo falta mandar porque viajaron solo los cambios.
    pub ahorrados: i64,
    /// Lo que se estaba guardando mientras se mandaba.
    pub saltados: Vec<String>,
    /// Capturas de la galeria que pasaron de un aparato a otro.
    pub capturas: usize,
    /// Las quitadas aqui por quitarse a mano en el otro.
    pub capturas_tiradas: usize,
    /// Figuras propias que pasaron de un aparato a otro, y las quitadas
    /// aqui por borrarse alli (`crate::figuras`).
    pub figuras: usize,
    pub figuras_quitadas: usize,
    /// Chats que no hizo falta ni mirar: seguian como quedaron en los dos
    /// (diario, 27-oct-2026).
    pub quietos: usize,
    /// Algo no se pudo recibir aqui por falta de espacio.
    pub sin_espacio: bool,
    /// Los chats con los que el otro no pudo, por su nombre, y lo que dijo.
    pub chats_que_no: Vec<(String, String)>,
}

impl Hecho {
    /// Si esta vuelta dejo aqui algo que antes no estaba (o quito algo): lo
    /// que habria que repartir a los demas aparatos. Los archivos, las
    /// capturas y las figuras se cuentan juntos en los dos sentidos: ante la
    /// duda, si.
    pub fn trajo_algo(&self) -> bool {
        self.traidos
            + self.fusionados
            + self.borrados
            + self.rescatados
            + self.chats_borrados
            + self.avisados
            + self.archivos
            + self.capturas
            + self.capturas_tiradas
            + self.figuras
            + self.figuras_quitadas
            > 0
    }
}

/// El paso 1 preparado: que pasa con los mensajes de un chat.
#[derive(Debug, Clone)]
pub struct Preparado {
    pub chat: String,
    pub pasos: Vec<Paso>,
    pub base: Base,
    /// **Sigue como quedo en los dos** (diario): no hay nada que hacer y ni
    /// se pregunta. [Sesion::aplicar], [Sesion::preparar_archivos] y
    /// [Sesion::cerrar] no hacen nada con el.
    pub quieto: bool,
    suyo_proyecto: Option<String>,
    mios: HashMap<String, Apunte>,
    suyos: HashMap<String, Apunte>,
    /// Fue por diferencias ([`diferencias`]): el cursor de aqui con el que se
    /// pidio.
    parcial: Option<diario::Cursor>,
    /// Lo que contesto el otro, para cerrar sin volver a preguntarselo si
    /// no hubo nada que hacer ([Sesion::cerrar_con]).
    crudo: Option<Crudo>,
}

/// Con que se preparo un chat.
#[derive(Debug, Clone)]
struct Crudo {
    /// El numero del diario de antes de leer lo de aqui.
    n: Option<i64>,
    de_aqui: Vec<Apunte>,
    inv: Respuesta,
    parcial: Option<diferencias::Parcial>,
    mis_cambiados: Option<BTreeSet<String>>,
}

/// El paso 2 preparado: que archivos hay que mover.
#[derive(Debug, Clone)]
pub struct PreparadoArchivos {
    pub chat: String,
    pub pasos: Vec<Paso>,
    acordado: BTreeMap<String, String>,
    mios: HashMap<String, ArchivoInfo>,
    suyos: HashMap<String, ArchivoInfo>,
    /// Los suyos tal como los dijo: su huella depende del orden.
    suyos_en_orden: Vec<ArchivoInfo>,
    /// Ruta → (grupo, si es de una lista de tareas), para el orden
    /// (`prioridad`).
    pub grupos: HashMap<String, (String, bool)>,
}

impl PreparadoArchivos {
    /// Cuantos bytes hay que mover como mucho, para la barra.
    pub fn bytes(&self) -> u64 {
        self.pasos.iter().map(|p| self.bytes_de(p)).sum()
    }

    /// Lo que pesa un paso: lo mas grande de los dos lados.
    pub fn bytes_de(&self, p: &Paso) -> u64 {
        let m = self.mios.get(p.sena()).map_or(0, |a| a.bytes);
        let s = self.suyos.get(p.sena()).map_or(0, |a| a.bytes);
        m.max(s).max(0) as u64
    }

    /// **Los pasos de pequeno a grande** (26-oct-2026, `aplicarArchivos` de
    /// Android). Una grabacion son una nota, unas capturas y un video de
    /// cientos de megas; si la vuelta se corta a mitad del video (la Wi-Fi
    /// del telefono que se duerme, la aplicacion que se cierra), lo que iba
    /// detras no llegaba y la tarjeta salia sin nada que abrir. Asi la voz y
    /// las capturas ya estan cuando empieza el video, y el video se vuelve a
    /// ofrecer en la vuelta siguiente (el protocolo no reanuda). El orden no
    /// cambia lo que queda: cada archivo va por su lado. A igual peso, el
    /// orden del plan (la ordenacion es estable, como `sortedBy`).
    ///
    /// Desde el 27-oct-2026, ademas, **por niveles y grupos**
    /// (`prioridad::ordenar`): lo de las listas de tareas, documentos,
    /// lienzos y notas, y al final video y audio; una clase grabada va junta.
    pub fn en_orden(&self) -> Vec<&Paso> {
        crate::prioridad::ordenar(self.pasos.iter().collect(), |p| self.pieza(p, false))
    }

    /// La pieza de `p` para ordenarla (`prioridad::ordenar`), en un chat
    /// `compartido` o no.
    pub fn pieza(&self, p: &Paso, compartido: bool) -> crate::prioridad::Pieza {
        let g = self.grupos.get(p.sena());
        crate::prioridad::Pieza {
            rel: p.sena().to_string(),
            bytes: self.bytes_de(p) as i64,
            grupo: g.map(|(g, _)| format!("{}|{g}", self.chat)),
            de_tareas: g.is_some_and(|(_, t)| *t),
            compartido,
        }
    }

    fn nombre_de(&self, rel: &str) -> String {
        let e = self
            .mios
            .get(rel)
            .map(|a| a.etiqueta.clone())
            .or_else(|| self.suyos.get(rel).map(|a| a.etiqueta.clone()))
            .unwrap_or_default();
        if e.trim().is_empty() {
            rel.rsplit('/').next().unwrap_or(rel).to_string()
        } else {
            e
        }
    }
}

/// **El lado que dirige**, paso a paso: entre `preparar` y `aplicar` puede
/// haber que preguntarle al usuario.
pub struct Sesion<'a, D: Disco + ?Sized, F: Read + Write> {
    canal: Canal<F>,
    disco: &'a D,
    ahora: Box<dyn Fn() -> i64 + 'a>,
    /// El otro aparato, tal como se presento.
    pub otro: Aparato,
    /// Cuanto va adelantado el reloj del otro, en milisegundos.
    pub desfase: i64,
    /// En que puerto escucha el otro.
    pub puerto_del_otro: u32,
    /// Lo que paso de un lado a otro en esta vuelta, con su resumen:
    /// `m:<chat>:<clave>` y `f:<chat>:<ruta>`.
    /// Vive mas que la conexion: ver [`crate::tras_corte::Cortes::pasados`].
    pub pasados: HashMap<String, String>,
    /// La vuelta a mano hace tambien la verificacion del dia: con la
    /// automatica apagada no la haria nadie.
    pub verifica_tambien_a_mano: bool,
    conocidos: HashMap<String, ArchivoInfo>,
    chat_de_la_vuelta: String,
    terminada: bool,
    /// Quien decide cuando los dos lados no dicen lo mismo. Se pone desde la
    /// pantalla antes de `preparar`; ver [Sesion::quien_manda].
    mando: Mando,
    /// Las capturas de este aparato, si la vuelta lleva galeria. Ver
    /// [`Sesion::con_galeria`].
    capturas: Option<&'a dyn CapturasDelAparato>,
    /// **Con una persona de un chat compartido** y no con un aparato del
    /// grupo (ver [Sesion::conectar_con_persona]): solo se trabaja en los
    /// chats que compartimos y nada de los demas sale ni se pisa aqui,
    /// aunque lo que llega lo nombre. Nulo con el grupo.
    acceso: Option<AccesoDePersona<'a, D>>,
    /// Lo que saben hacer los dos (`Hola::capacidades`).
    pub capacidades: BTreeSet<String>,
    /// El diario en esta vuelta (ver [Sesion::preparar]).
    diario: ConDiario,
    /// **Esta vuelta cede el paso** (la automatica, [`turno`]): en sus
    /// puntos seguros se para si hay un envio o una manual. La pulsada a
    /// mano, no.
    cede: bool,
    /// Cuando empezo (reloj de verdad): un «Detener» de despues la para.
    empezo: i64,
    /// Cuanto tarda cada fase de esta vuelta ([`crate::medidas`]).
    pub medidas: Medidas,
    /// Lo que paso por trozos en la ultima vuelta (`trozos1`), para las
    /// pruebas y el registro: `"<rel> <que>"`.
    bitacora_de_trozos: Vec<String>,
    /// Los chats que el otro tiene archivados (de su `catalogo`, Android
    /// 0.286): no se le piden. Ver [`crate::archivados`].
    archivados_del_otro: BTreeSet<String>,
    /// Solo las pruebas: hace como un PinDesk de antes, que no lee
    /// `archivados` del catalogo y pide esos chats igual.
    pub ignorar_archivados_del_otro: bool,
    /// **La verificacion entera no va delante de nada** (27-dic-2026): se
    /// hace al final, con todo ya pasado ([Sesion::empezar_la_verificacion]).
    pub aplazar_verificacion: bool,
    /// A quien se avisa de lo que ya esta ([Hito]) sin esperar al final.
    pub al_hito: Option<Box<dyn Fn(Hito) + 'a>>,
    /// Lo ultimo que se le pidio al otro: si se corta, donde fue.
    pub en_curso: EnCurso,
    /// Cada peticion espera su respuesta, sin mandar varias seguidas.
    pub de_uno_en_uno: bool,
    /// Lo que esta vuelta no toca ([`crate::tras_corte`]).
    pub apartado: Apartado,
}

/// Lo que ya se puede ensenar a mitad de una vuelta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hito {
    /// Los chats con listas de tareas estan iguales en los dos.
    Tareas,
    /// Los mensajes de todos los chats; falta mover archivos.
    Mensajes,
}

/// Lo que la sesion sabe del diario en esta vuelta.
#[derive(Default)]
struct ConDiario {
    /// **Mirarlo todo esta vez** (verificacion entera, o el diario apagado).
    /// Se decide al primer chat.
    completa: Option<bool>,
    cursores: Option<diario::Cursores>,
    vista: Option<diario::Vista>,
    novedades_pedidas: bool,
    quietos_alli: Option<BTreeSet<String>>,
}

impl<D: Disco + ?Sized, F: Read + Write> Drop for Sesion<'_, D, F> {
    fn drop(&mut self) {
        if !self.terminada {
            self.terminada = true;
            soltar(self.disco);
        }
    }
}

impl<'a, D: Disco + ?Sized, F: Read + Write> Sesion<'a, D, F> {
    /// Se presenta al otro aparato. Con `unirme`, este aun no esta en el
    /// grupo: llega con el `codigo` tecleado y sale con su letra.
    pub fn conectar(
        flujo: F,
        disco: &'a D,
        unirme: bool,
        codigo: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
    ) -> Resultado<Sesion<'a, D, F>> {
        Sesion::conectar_con(
            flujo,
            disco,
            unirme,
            codigo,
            ahora,
            mi_puerto,
            nonce,
            &crate::CAPACIDADES,
        )
    }

    /// [Sesion::conectar] diciendo saber hacer `capacidades` (27-oct-2026):
    /// las pruebas fingen asi un PixPin de antes. Solo se usa lo que dicen
    /// los dos.
    #[allow(clippy::too_many_arguments)]
    pub fn conectar_con(
        flujo: F,
        disco: &'a D,
        unirme: bool,
        codigo: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
        capacidades: &[&str],
    ) -> Resultado<Sesion<'a, D, F>> {
        Sesion::conectar_con_turno(
            flujo,
            disco,
            unirme,
            codigo,
            ahora,
            mi_puerto,
            nonce,
            capacidades,
            false,
            &mut |_| {},
        )
    }

    /// **La pidio el usuario a mano** ([`turno`], Android 0.236): si este
    /// aparato esta con una automatica, se espera a que ceda en su siguiente
    /// punto seguro en vez de negarse (`al_esperar` lo dice), y el otro lo
    /// sabe por el `hola` (`manual: true`). Quien llama tiene puesta la
    /// guarda [`turno::Manual`] mientras dura la vuelta.
    #[allow(clippy::too_many_arguments)]
    pub fn conectar_a_mano(
        flujo: F,
        disco: &'a D,
        unirme: bool,
        codigo: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
        al_esperar: &mut dyn FnMut(&str),
    ) -> Resultado<Sesion<'a, D, F>> {
        Sesion::conectar_con_turno(
            flujo,
            disco,
            unirme,
            codigo,
            ahora,
            mi_puerto,
            nonce,
            &crate::CAPACIDADES,
            true,
            al_esperar,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn conectar_con_turno(
        flujo: F,
        disco: &'a D,
        unirme: bool,
        codigo: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
        capacidades: &[&str],
        manual: bool,
        al_esperar: &mut dyn FnMut(&str),
    ) -> Resultado<Sesion<'a, D, F>> {
        let id = disco.identidad()?;
        let el_codigo = codigo
            .map(str::to_string)
            .or(id.codigo.clone())
            .ok_or_else(|| fallo("Este aparato no está en un grupo"))?;
        if !ocupar_con_turno(
            disco,
            manual,
            al_esperar,
            turno::PLAZO_MANUAL / 2,
            &ahora_de_verdad,
            &|ms| std::thread::sleep(std::time::Duration::from_millis(ms as u64)),
        ) {
            return Err(ErrorSincro::Remoto(OCUPADO.into()));
        }
        let t0 = std::time::Instant::now();
        let ahora: Box<dyn Fn() -> i64 + 'a> = Box::new(ahora);
        let abierta = (|| -> Resultado<Sesion<'a, D, F>> {
            let clave = crate::codigo::clave_de_grupo(&el_codigo);
            let mut canal = Canal::saludar(flujo, &clave, nonce, true)?;
            let antes = ahora();
            enviar(
                &mut canal,
                &Peticion {
                    t: "hola".into(),
                    hola: Some(Hola {
                        yo: id.yo.clone(),
                        miembros: id.miembros.clone(),
                        reloj: antes,
                        unirme,
                        puerto: mi_puerto,
                        capacidades: capacidades.iter().map(|c| c.to_string()).collect(),
                        manual,
                        bajas: id.bajas.clone(),
                        descarga: descarga_de(capacidades),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )?;
            let r = leer_respuesta(&mut canal)?;
            let despues = ahora();
            let hola = r.hola.ok_or_else(|| fallo("El otro aparato no saludó"))?;
            if hola.version != crate::VERSION {
                return Err(fallo(
                    "El otro aparato tiene otra versión de PinDesk: actualiza los dos",
                ));
            }
            let desfase = hola.reloj - (antes + despues) / 2;
            if unirme {
                let yo = hola
                    .miembros
                    .iter()
                    .find(|x| x.id == id.yo.id)
                    .cloned()
                    .ok_or_else(|| fallo("El otro aparato no me dio letra"))?;
                // Mi tipo, si el otro no lo guardaba; y las bajas del grupo
                // al que se entra, para no traer de vuelta a nadie.
                let yo = Aparato {
                    tipo: yo.tipo.clone().or(id.yo.tipo.clone()),
                    ..yo
                };
                let miembros: Vec<Aparato> =
                    quitar_aparatos::sin_los_quitados(&hola.miembros, &hola.bajas, Some(&yo.id))
                        .into_iter()
                        .map(|x| if x.id == yo.id { yo.clone() } else { x })
                        .collect();
                disco.guardar_identidad(&grupo::con_letra_propia(Identidad {
                    yo,
                    codigo: Some(el_codigo.clone()),
                    miembros,
                    bajas: hola.bajas.clone(),
                }))?;
                disco.sellar()?;
            } else {
                let bajas = quitar_aparatos::juntar_bajas(&id.bajas, &hola.bajas);
                // El que contesta se quito del grupo (aqui o en otro
                // aparato): no se sincroniza con el.
                if quitar_aparatos::saluda_un_quitado(&hola.yo, &id.miembros, &bajas) {
                    return Err(fallo(QUITADO_ALLI));
                }
                // Mi letra, si ya la tenia otro que entro antes, cambia sola;
                // el otro lo sabra en el proximo saludo.
                let juntos = quitar_aparatos::juntar_miembros(
                    &miembros_o_yo(&id),
                    &hola.miembros,
                    Some(&hola.yo),
                    &bajas,
                    Some(&id.yo.id),
                );
                disco.guardar_identidad(&grupo::con_letra_propia(Identidad {
                    miembros: juntos,
                    bajas,
                    ..id.clone()
                }))?;
                let _ = disco.apuntar_visto(&hola.yo.id, despues);
            }
            disco.avisar(disco::Cambio::Identidad);
            antes_de_la_vuelta(disco);
            let _ = disco.apuntar_capacidades(&hola.yo.id, &hola.capacidades);
            let capacidades = en_comun(&hola.capacidades, capacidades);
            canal.poner_comprimir(capacidades.contains(crate::COMPRIMIDO));
            Ok(Sesion {
                canal,
                disco,
                ahora: Box::new(|| 0),
                capacidades,
                otro: hola.yo,
                desfase,
                puerto_del_otro: hola.puerto,
                pasados: HashMap::new(),
                verifica_tambien_a_mano: false,
                conocidos: HashMap::new(),
                chat_de_la_vuelta: String::new(),
                terminada: false,
                mando: Mando::default(),
                capturas: None,
                acceso: None,
                diario: ConDiario::default(),
                cede: false,
                empezo: ahora_de_verdad(),
                medidas: Medidas::desde(t0),
                bitacora_de_trozos: Vec::new(),
                aplazar_verificacion: false,
                al_hito: None,
                en_curso: EnCurso::default(),
                de_uno_en_uno: false,
                apartado: Apartado::default(),
                archivados_del_otro: BTreeSet::new(),
                ignorar_archivados_del_otro: false,
            })
        })();
        match abierta {
            Ok(mut s) => {
                s.ahora = ahora;
                Ok(s)
            }
            Err(e) => {
                soltar(disco);
                Err(e)
            }
        }
    }

    /// **Se presenta a una persona de un chat compartido**
    /// (`Sesion.conectarConPersona`, 13-oct-2026), con las claves de este
    /// aparato y no con el codigo del grupo. Solo se habla con alguien que
    /// esta en la lista de un chat donde tambien estoy yo; con `a_quien`,
    /// ademas, tiene que ser ese aparato. La sesion queda limitada a lo que
    /// compartimos ([Sesion::acceso]).
    pub fn conectar_con_persona(
        flujo: F,
        disco: &'a D,
        a_quien: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
    ) -> Resultado<Sesion<'a, D, F>> {
        Sesion::conectar_a_persona_con(
            flujo,
            disco,
            a_quien,
            ahora,
            mi_puerto,
            nonce,
            &crate::CAPACIDADES,
        )
    }

    /// [Sesion::conectar_con_persona] diciendo saber hacer `capacidades`.
    pub fn conectar_a_persona_con(
        flujo: F,
        disco: &'a D,
        a_quien: Option<&str>,
        ahora: impl Fn() -> i64 + 'a,
        mi_puerto: u32,
        nonce: [u8; 32],
        capacidades: &[&str],
    ) -> Resultado<Sesion<'a, D, F>> {
        if !ocupar(disco) {
            return Err(ErrorSincro::Remoto(OCUPADO.into()));
        }
        let t0 = std::time::Instant::now();
        let ahora: Box<dyn Fn() -> i64 + 'a> = Box::new(ahora);
        let abierta = (|| -> Resultado<Sesion<'a, D, F>> {
            let cd = CompartidosEnDisco::nuevo(&disco.raiz());
            let yo = cd.yo_de(disco)?;
            let lista = cd.leer();
            let mut quien: Option<compartidos::Persona> = None;
            let (mut canal, _) = Canal::entre_personas(flujo, &yo.llaves, nonce, true, |clave| {
                quien = compartidos::por_clave(&lista, &yo.id, &compartidos::b64(clave))
                    .filter(|p| a_quien.is_none_or(|q| q == p.id));
                quien.is_some()
            })?;
            let persona = quien.ok_or(ErrorSincro::Canal(ErrorCanal::NoEsMiembro))?;
            let antes = ahora();
            enviar(
                &mut canal,
                &Peticion {
                    t: "hola".into(),
                    hola: Some(Hola {
                        yo: Aparato {
                            id: yo.id.clone(),
                            nombre: yo.nombre.clone(),
                            ..Default::default()
                        },
                        reloj: antes,
                        puerto: mi_puerto,
                        capacidades: capacidades.iter().map(|c| c.to_string()).collect(),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )?;
            let r = leer_respuesta(&mut canal)?;
            let despues = ahora();
            let hola = r
                .hola
                .ok_or_else(|| fallo(format!("{} no saludó", persona.nombre)))?;
            if hola.version != crate::VERSION {
                return Err(fallo(format!(
                    "{} tiene otra versión de PinDesk: actualizad los dos",
                    persona.nombre
                )));
            }
            if hola.yo.id != persona.id {
                return Err(fallo("No es quien dice ser"));
            }
            antes_de_la_vuelta(disco);
            let _ = disco.apuntar_capacidades(&hola.yo.id, &hola.capacidades);
            let capacidades = en_comun(&hola.capacidades, capacidades);
            canal.poner_comprimir(capacidades.contains(crate::COMPRIMIDO));
            Ok(Sesion {
                canal,
                disco,
                ahora: Box::new(|| 0),
                capacidades,
                diario: ConDiario::default(),
                cede: false,
                empezo: ahora_de_verdad(),
                medidas: Medidas::desde(t0),
                bitacora_de_trozos: Vec::new(),
                aplazar_verificacion: false,
                al_hito: None,
                en_curso: EnCurso::default(),
                de_uno_en_uno: false,
                apartado: Apartado::default(),
                archivados_del_otro: BTreeSet::new(),
                ignorar_archivados_del_otro: false,
                otro: Aparato {
                    id: persona.id.clone(),
                    nombre: persona.nombre.clone(),
                    ..Default::default()
                },
                desfase: hola.reloj - (antes + despues) / 2,
                puerto_del_otro: hola.puerto,
                pasados: HashMap::new(),
                verifica_tambien_a_mano: false,
                conocidos: HashMap::new(),
                chat_de_la_vuelta: String::new(),
                terminada: false,
                mando: Mando::default(),
                capturas: None,
                acceso: Some(AccesoDePersona::nuevo(disco, &yo.id, &persona.id)),
            })
        })();
        match abierta {
            Ok(mut s) => {
                s.ahora = ahora;
                Ok(s)
            }
            Err(e) => {
                soltar(disco);
                Err(e)
            }
        }
    }

    /// Con una persona, lo que se puede tocar; con el grupo, nada.
    pub fn acceso(&self) -> Option<&AccesoDePersona<'a, D>> {
        self.acceso.as_ref()
    }

    /// Si `rel` de `chat` es de otro chat (solo con una persona).
    fn vedado(&self, chat: &str, rel: &str) -> bool {
        self.acceso.as_ref().is_some_and(|a| a.vedado(chat, rel))
    }

    /// **Las listas de los chats compartidos con otro aparato del grupo**
    /// (`Sesion.compartidosDelGrupo`): se juntan enteras, y cada uno mete al
    /// otro en los chats compartidos donde esta el (son la misma persona).
    /// Dos idas: en la primera el otro me mete a mi; en la segunda le llega
    /// lo que yo hice con el. Devuelve `false` si el otro no sabe de esto (un
    /// PixPin de antes): no pasa nada.
    pub fn compartidos_del_grupo(&mut self, ahora: i64) -> Resultado<bool> {
        if self.acceso.is_some() {
            return Ok(false);
        }
        let cd = CompartidosEnDisco::nuevo(&self.disco.raiz());
        let yo = cd.yo_de(self.disco)?;
        for _ in 0..2 {
            self.anotar("compartidos", None, None);
            enviar(
                &mut self.canal,
                &Peticion {
                    compartidos: Some(compartidos::a_texto(&cd.leer())),
                    persona: Some(compartidos::ficha_a_texto(&yo.ficha(0))),
                    ..Peticion::de("compartidos")
                },
            )?;
            let r = leer_respuesta_sin_lanzar(&mut self.canal)?;
            if r.error.is_some() {
                return Ok(false);
            }
            let su_ficha =
                compartidos::ficha_de_texto(r.persona.as_deref()).filter(|f| f.id == self.otro.id);
            let suyos = compartidos::de_texto(r.compartidos.as_deref());
            cd.cambiar(|mios| -> io::Result<_> {
                Ok(compartidos::juntar_del_grupo(
                    &mios,
                    &suyos,
                    &yo,
                    su_ficha.as_ref(),
                    ahora,
                ))
            })?;
        }
        self.disco.avisar(disco::Cambio::Identidad);
        Ok(true)
    }

    /// **Las listas de los chats que compartimos, con una persona**
    /// (`Sesion.juntarMiembros`): se juntan las de los chats donde constamos
    /// los dos. Va antes que los chats: si me quitaron, me entero aqui y ya
    /// no se pide nada mas.
    pub fn juntar_miembros(&mut self) -> Resultado<()> {
        let Some(a) = &self.acceso else {
            return Ok(());
        };
        let yo = a.yo.clone();
        let cd = CompartidosEnDisco::nuevo(&self.disco.raiz());
        let rastro = compartidos::con_rastro(&cd.leer(), &yo, &self.otro.id);
        let mios: Vec<ChatCompartido> = cd
            .leer()
            .into_iter()
            .filter(|c| rastro.contains(&c.chat))
            .collect();
        let r = self.pedir(&Peticion {
            compartidos: Some(compartidos::a_texto(&mios)),
            ..Peticion::de("miembros")
        })?;
        let suyos: Vec<ChatCompartido> = compartidos::de_texto(r.compartidos.as_deref())
            .into_iter()
            .filter(|c| rastro.contains(&c.chat))
            .collect();
        cd.cambiar(|mios| -> io::Result<_> {
            Ok(compartidos::juntar_todos(&mios, &suyos, |_| false))
        })?;
        self.disco.avisar(disco::Cambio::Identidad);
        Ok(())
    }

    /// **Lo mio manda** (`Sesion.loMioManda`, `sincro/Protocolo.kt:404-412`):
    /// sincronizar en una sola direccion, para los casos raros. El usuario
    /// vacio su portatil creyendo que el telefono lo volveria a llenar, y
    /// juntar —que es lo normal— hizo lo contrario: los borrados del portatil
    /// eran lo mas reciente y ganaron. Con [Mando::LoMioManda] aqui no se
    /// borra ni se cambia nada: mis mensajes vivos vuelven al otro aunque
    /// alli esten borrados, lo cambiado en los dos queda como aqui, el
    /// proyecto es el mio y mis archivos pisan a los suyos. Lo que solo tiene
    /// el otro se conserva y se trae.
    ///
    /// Los proyectos borrados (lapidas) se deciden antes, en la vuelta y
    /// preguntando: ver `vuelta::decidir_borrados`.
    pub fn quien_manda(&mut self, mando: Mando) {
        self.mando = mando;
    }

    /// Quien manda ahora mismo. Recien conectada es [Mando::Acordar].
    pub fn mando(&self) -> Mando {
        self.mando
    }

    pub fn enviados(&self) -> u64 {
        self.canal.enviados()
    }

    pub fn recibidos(&self) -> u64 {
        self.canal.recibidos()
    }

    /// Lo que de verdad paso por el cable: con `comprimido1`, menos que
    /// [Sesion::enviados] + [Sesion::recibidos].
    pub fn por_el_cable(&self) -> u64 {
        self.canal.enviados_por_el_cable() + self.canal.recibidos_por_el_cable()
    }

    /// **Lo acordado, con lo que paso despues y aun no se ha cerrado**
    /// ([`crate::tras_corte::Cortes::pasados`]): para saber quien se movio.
    fn con_lo_pasado(
        &self,
        tipo: &str,
        chat: &str,
        mut base: BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let de = format!("{tipo}:{chat}:");
        for (k, r) in &self.pasados {
            if let Some(k) = k.strip_prefix(&de) {
                base.insert(k.to_string(), r.clone());
            }
        }
        base
    }

    /// Manda `p` y recuerda que es lo que se esta pidiendo.
    fn mandar(&mut self, p: &Peticion) -> Resultado<()> {
        self.anotar(&p.t, p.chat.as_deref(), p.ruta.as_deref());
        enviar(&mut self.canal, p)
    }

    fn anotar(&mut self, t: &str, chat: Option<&str>, ruta: Option<&str>) {
        self.en_curso = EnCurso {
            t: t.into(),
            chat: chat.map(Into::into),
            ruta: ruta.map(Into::into),
        };
    }

    fn pedir(&mut self, p: &Peticion) -> Resultado<Respuesta> {
        self.mandar(p)?;
        leer_respuesta(&mut self.canal)
    }

    fn sobre(&self, t: &str) -> Peticion {
        Peticion::sobre(t, &self.chat_de_la_vuelta)
    }

    /// Los proyectos que el otro tiene borrados.
    pub fn lapidas(&mut self) -> Resultado<Vec<LapidaDeChat>> {
        // En la hora de aqui (Android 0.245).
        let desfase = self.desfase;
        Ok(self
            .pedir(&Peticion::de("lapidas"))?
            .lapidas
            .into_iter()
            .map(|l| LapidaDeChat {
                cuando: l.cuando - desfase,
                ..l
            })
            .collect())
    }

    /// Con el otro se habla de borrados con testigo (`borrados2`).
    pub fn con_borrados(&self) -> bool {
        self.capacidades.contains(borrados::CAPACIDAD)
    }

    /// La marca de un apunte de borrado (`Sesion.marcaDe`): suya, en la
    /// hora de aqui (`a_mi_hora`), o mia para mandarsela.
    fn marca_de(&self, chat: &str, a: &Apunte, a_mi_hora: bool) -> disco::Marca {
        // Quien no dice quien borro (un PinDesk de antes): se da por borrado
        // en el.
        let suya_sin_quien = a_mi_hora && !self.con_borrados();
        disco::Marca {
            chat: chat.into(),
            sena: a.alias.clone().unwrap_or_default(),
            cuando: if a_mi_hora {
                a.tocado - self.desfase
            } else {
                a.tocado
            },
            uid: Some(a.sena.clone()),
            aparato: a
                .aparato
                .clone()
                .or_else(|| suya_sin_quien.then(|| self.otro.id.clone())),
            de_nombre: a
                .de_nombre
                .clone()
                .or_else(|| suya_sin_quien.then(|| self.otro.nombre.clone())),
            visto: a.visto.clone(),
            fin: a.fin,
        }
    }

    /// **Le enseña mi lapida y decide el** (Android 0.245): `borrado` (lo
    /// tenia sin tocar y lo borro, o ya no lo tenia), `conservado` (alli se
    /// decidio que sigue) o `pendiente` (alli cambio).
    pub fn borrar_alla_si_no_se_toco(
        &mut self,
        chat: &str,
        lapida: &LapidaDeChat,
    ) -> Resultado<String> {
        let r = self.pedir(&Peticion {
            lapida: Some(lapida.clone()),
            ..Peticion::sobre("borrarchat", chat)
        })?;
        Ok(r.t.unwrap_or_else(|| borrados::BORRADO.into()))
    }

    /// **Con quien no sabe de testigos** (un PinDesk de antes), si `chat`
    /// esta alli **exactamente como se acordo** la ultima vez: entonces
    /// borrarlo alli no pisa nada. Se le piden su inventario y sus archivos,
    /// que son lecturas.
    fn intacto_alli(&mut self, chat: &str) -> Resultado<bool> {
        let Some(mia) = self.disco.base(&self.otro.id, chat) else {
            return Ok(false);
        };
        let inv = self.pedir(&Peticion::sobre("inventario", chat))?;
        if !self.disco.misma_base(
            &self.otro.id,
            chat,
            &mia,
            inv.sello_de_base.as_deref(),
            inv.sello_fijo.as_deref(),
        ) {
            return Ok(false);
        }
        let suyos = self.pedir(&Peticion::sobre("archivos", chat))?.archivos;
        let mensajes: BTreeMap<String, String> = inv
            .apuntes
            .into_iter()
            .filter(|a| !a.borrado)
            .map(|a| (a.sena, a.resumen))
            .collect();
        let archivos: BTreeMap<String, String> =
            suyos.into_iter().map(|a| (a.ruta, a.resumen)).collect();
        Ok(borrados::igual_que_lo_acordado(
            &mia,
            &mensajes,
            inv.proyecto.as_deref(),
            &archivos,
        ))
    }

    /// **Los proyectos borrados en un lado, sin preguntar y sin pisar nada**
    /// (Android 0.245, `Sesion.resolverLapidas`). Con `mios` y `suyos` (los
    /// catalogos):
    ///
    /// - **Borrado aqui, vivo alli**: quien sabe de testigos decide el; con
    ///   un PinDesk de antes se borra alli solo si esta como se acordo. Si
    ///   alli cambio, se queda alli y aqui se apunta («sigue en ‹aparato›»);
    ///   si alli se decidio conservarlo, vuelve.
    /// - **Borrado alli, vivo aqui**: sin tocar se borra aqui, con su copia;
    ///   si aqui cambio, se queda con su aviso; si aqui se decidio
    ///   conservarlo, se le dice que levante la suya.
    /// - Una lapida de algo que aqui no hay se guarda, para pasarla.
    ///
    /// Devuelve los chats que **no** entran en esta vuelta (borrados, o a la
    /// espera de que alguien decida).
    pub fn resolver_lapidas(
        &mut self,
        mios: &BTreeSet<String>,
        suyos: &HashMap<String, Chat>,
        hecho: &mut Hecho,
    ) -> Resultado<BTreeSet<String>> {
        let d = self.disco;
        let mis_lapidas: HashMap<String, LapidaDeChat> = d
            .lapidas()
            .into_iter()
            .filter(|l| !turno::es_local(Some(&l.chat)))
            .map(|l| (l.chat.clone(), l))
            .collect();
        let sus_lapidas: HashMap<String, LapidaDeChat> = self
            .lapidas()?
            .into_iter()
            .map(|l| (l.chat.clone(), l))
            .collect();
        let con_borrados = self.con_borrados();
        let mut fuera = BTreeSet::new();
        let mut mias: Vec<&LapidaDeChat> = mis_lapidas.values().collect();
        mias.sort_by(|a, b| a.chat.cmp(&b.chat));
        for l in mias {
            let chat = &l.chat;
            let suyo = suyos.get(chat);
            if suyo.is_none() || sus_lapidas.contains_key(chat) {
                fuera.insert(chat.clone());
                continue;
            }
            let que = if con_borrados {
                self.borrar_alla_si_no_se_toco(chat, l)?
            } else if self.intacto_alli(chat)? {
                self.borrar_alla(chat)?;
                borrados::BORRADO.to_string()
            } else {
                borrados::PENDIENTE.to_string()
            };
            match que.as_str() {
                borrados::CONSERVADO => borrados::levantar_lapida(d, chat, true)?,
                borrados::PENDIENTE => {
                    fuera.insert(chat.clone());
                    borrados::anotar_aviso(
                        d,
                        borrados::AvisoDeBorrado {
                            chat: chat.clone(),
                            aparato: Some(l.aparato.clone()).filter(|a| !a.trim().is_empty()),
                            de_nombre: l.de_nombre.clone(),
                            cuando: l.cuando,
                            clase: borrados::ALLI_SIGUE.into(),
                            lapida: Some(LapidaDeChat {
                                nombre: l.nombre.clone().or_else(|| suyo.map(|c| c.nombre.clone())),
                                ..l.clone()
                            }),
                            donde: Some(self.otro.nombre.clone()),
                            ..Default::default()
                        },
                    );
                }
                _ => {
                    fuera.insert(chat.clone());
                    hecho.chats_borrados += 1;
                }
            }
        }
        let mut suyas: Vec<&LapidaDeChat> = sus_lapidas.values().collect();
        suyas.sort_by(|a, b| a.chat.cmp(&b.chat));
        for l in suyas {
            let chat = &l.chat;
            if mis_lapidas.contains_key(chat) {
                continue;
            }
            // Lo archivado aqui no se borra ni se apunta: al desarchivarlo,
            // se resuelve como siempre (Android 0.286).
            if d.archivado(chat) {
                fuera.insert(chat.clone());
                continue;
            }
            let aqui = mios.contains(chat) || !d.mensajes_por_clave(chat)?.is_empty();
            if !aqui {
                // Aqui no hay nada de ese chat: la lapida se guarda para pasarla.
                if con_borrados && l.id.is_some() && !borrados::conservado(d, l) {
                    disco::anotar_lapida_entera_en(&d.sincro(), l)?;
                }
                fuera.insert(chat.clone());
            } else if borrados::conservado(d, l) {
                if con_borrados {
                    self.pedir(&Peticion {
                        lapida: Some(l.clone()),
                        ..Peticion::sobre("levantar", chat)
                    })?;
                }
            } else if borrados::intacto(d, chat, l, Some(&self.otro.id.clone())) {
                let quien = l
                    .de_nombre
                    .clone()
                    .unwrap_or_else(|| self.otro.nombre.clone());
                d.borrar_chat(
                    chat,
                    &format!("Antes de borrarlo, borrado en {quien}"),
                    (self.ahora)(),
                    &self.otro.id,
                )?;
                if l.id.is_some() {
                    disco::anotar_lapida_entera_en(&d.sincro(), l)?;
                }
                fuera.insert(chat.clone());
                hecho.chats_borrados += 1;
            } else {
                fuera.insert(chat.clone());
                let nombre = l.nombre.clone().or_else(|| {
                    d.chats()
                        .ok()
                        .and_then(|cs| cs.into_iter().find(|c| &c.id == chat))
                        .map(|c| c.nombre)
                });
                borrados::anotar_aviso(
                    d,
                    borrados::AvisoDeBorrado {
                        chat: chat.clone(),
                        aparato: Some(if l.aparato.trim().is_empty() {
                            self.otro.id.clone()
                        } else {
                            l.aparato.clone()
                        }),
                        de_nombre: Some(
                            l.de_nombre
                                .clone()
                                .unwrap_or_else(|| self.otro.nombre.clone()),
                        ),
                        cuando: l.cuando,
                        lapida: Some(LapidaDeChat {
                            nombre,
                            ..l.clone()
                        }),
                        ..Default::default()
                    },
                );
            }
        }
        Ok(fuera)
    }

    /// Le dice al otro que borre ese proyecto.
    pub fn borrar_alla(&mut self, chat: &str) -> Resultado<()> {
        self.pedir(&Peticion::sobre("borrarchat", chat))?;
        Ok(())
    }

    pub fn catalogo(&mut self) -> Resultado<Vec<Chat>> {
        let antes = self.medidas.pasar(Some(Fase::Catalogo));
        let r = self.pedir(&Peticion::de("catalogo"))?;
        self.medidas.pasar(antes);
        self.archivados_del_otro = if self.ignorar_archivados_del_otro {
            BTreeSet::new()
        } else {
            r.archivados.into_iter().collect()
        };
        Ok(r.chats)
    }

    /// Los chats que el otro dice tener archivados (su ultimo `catalogo`):
    /// no se le piden (Android 0.286, `Sesion.archivadosDelOtro`).
    pub fn archivados_del_otro(&self) -> &BTreeSet<String> {
        &self.archivados_del_otro
    }

    /// Con el otro se habla de diarios (`diario1`).
    fn con_diario(&self) -> bool {
        self.capacidades.contains(crate::DIARIO) && diario::activo()
    }

    /// Con el otro se pide «tus cambios desde tu numero» ([`diferencias`]).
    fn por_diferencias(&self) -> bool {
        self.con_diario()
            && diferencias::activo()
            && self.capacidades.contains(diferencias::CAPACIDAD)
            && self.acceso.is_none()
    }

    /// Con el otro se reanudan los archivos grandes (`reanudar1`).
    fn reanudable(&self) -> bool {
        self.capacidades.contains(crate::REANUDAR)
    }

    /// Si esta vuelta usa el diario (lo de aqui), mirando una vez los
    /// cursores con el otro: cada dia se mira todo.
    fn usar_diario(&mut self) -> bool {
        if let Some(c) = self.diario.completa {
            return !c;
        }
        let cs = self.disco.diario().cursores(&self.otro.id);
        let toca = !diario::activo()
            || (!self.aplazar_verificacion && cs.toca_verificar(ahora_de_verdad()));
        if !toca {
            let desde = cs.chats.values().map(|c| c.n).min().unwrap_or(0);
            self.diario.vista = Some(self.disco.vista_del_diario(desde));
        }
        self.diario.cursores = Some(cs);
        self.diario.completa = Some(toca);
        !toca
    }

    /// El cursor de `chat` si aqui sigue exactamente como quedo con el otro.
    fn cursor_quieto(&mut self, chat: &str) -> Option<diario::Cursor> {
        if !self.usar_diario() {
            return None;
        }
        let cs = self.diario.cursores.as_ref()?;
        let v = self.diario.vista.as_ref()?;
        cs.chats.get(chat).filter(|_| v.quieto(cs, chat)).cloned()
    }

    /// Los chats que el otro tiene como quedaron conmigo (`novedades`), o
    /// `None` si no lo sabe decir. «No sé qué es» no es un error; otro
    /// (ocupado) si.
    fn quietos_del_otro(&mut self) -> Resultado<Option<BTreeSet<String>>> {
        if !self.con_diario() || self.diario.completa == Some(true) {
            return Ok(None);
        }
        if !self.diario.novedades_pedidas {
            self.diario.novedades_pedidas = true;
            self.mandar(&Peticion::de("novedades"))?;
            let r = leer_respuesta_sin_lanzar(&mut self.canal)?;
            if let Some(e) = &r.error
                && !e.starts_with("No sé qué es")
            {
                return Err(ErrorSincro::Remoto(e.clone()));
            }
            self.diario.quietos_alli = r.error.is_none().then(|| r.quietos.into_iter().collect());
        }
        Ok(self.diario.quietos_alli.clone())
    }

    /// **Si toca la verificacion entera**, que se dejo para el final
    /// ([Sesion::aplazar_verificacion]); y se pone a hacerla: los chats que
    /// se preparen desde ahora se miran enteros.
    pub fn empezar_la_verificacion(&mut self) -> bool {
        let toca = diario::activo()
            && self.diario.completa == Some(false)
            && self
                .disco
                .diario()
                .cursores(&self.otro.id)
                .toca_verificar(ahora_de_verdad());
        if toca {
            self.aplazar_verificacion = false;
            self.diario = ConDiario::default();
        }
        toca
    }

    /// Si esta vuelta lo esta mirando todo (verificacion entera).
    pub fn mirando_todo(&self) -> bool {
        self.diario.completa != Some(false)
    }

    /// Lo que va en `entero` de `archivos`: la verificacion entera, en la que
    /// tambien el otro vuelve a leer lo recordado.
    fn mirando_todo_de_verdad(&self) -> bool {
        self.diario.completa == Some(true)
    }

    /// **Se cuenta la vuelta** para la verificacion entera: si fue entera,
    /// desde ahora; si no, una mas. Lo llama la vuelta al acabar bien (las
    /// recortadas de tareas no cuentan).
    pub fn contar_vuelta(&mut self) {
        if !diario::activo() {
            return;
        }
        let entera = self.diario.completa == Some(true);
        self.disco
            .diario()
            .cambiar_cursores(&self.otro.id, |mut cs| {
                if entera || cs.verificado == 0 {
                    cs.verificado = ahora_de_verdad();
                    cs.vueltas = 0;
                } else {
                    cs.vueltas += 1;
                }
                cs
            });
    }

    fn quieto(&self, chat: &str) -> Preparado {
        Preparado {
            chat: chat.into(),
            pasos: Vec::new(),
            base: Base::default(),
            quieto: true,
            suyo_proyecto: None,
            mios: HashMap::new(),
            suyos: HashMap::new(),
            parcial: None,
            crudo: None,
        }
    }

    /// Paso 1: que pasa con los mensajes de `chat`.
    ///
    /// **Primero, si hay algo que mirar** (27-oct-2026, ver `diario`). Si
    /// aqui no se ha tocado desde que los dos quedaron identicos y el otro
    /// dice lo mismo de lo suyo (`novedades`, un PinDesk con diario) o —uno
    /// que no lleva diario— su inventario y sus archivos siguen siendo los de
    /// entonces ([diario::huella_de_inventario]), el chat sale
    /// [Preparado::quieto]: ni copia de seguridad, ni sellar, ni leer el
    /// chat, ni resumir un archivo, ni cerrar. Si no, lo de siempre.
    pub fn preparar(&mut self, chat: &str) -> Resultado<Preparado> {
        let d = self.disco;
        if let Some(a) = &self.acceso
            && !a.puede(chat)
        {
            return Err(fallo(format!(
                "No es un chat compartido con {}",
                self.otro.nombre
            )));
        }
        // Lo archivado aqui no viaja (Android 0.286, [`crate::archivados`]).
        if d.archivado(chat) {
            return Err(fallo(crate::archivados::NO_VIAJA));
        }
        self.conocidos.clear();
        self.chat_de_la_vuelta = chat.to_string();
        self.medidas.chats += 1;
        let cursor = self.cursor_quieto(chat);
        let alli = match cursor {
            Some(_) => self.quietos_del_otro()?,
            None => None,
        };
        if cursor.is_some() && alli.as_ref().is_some_and(|q| q.contains(chat)) {
            self.medidas.quietos += 1;
            return Ok(self.quieto(chat));
        }
        // **«Tus cambios desde tu numero»** ([`diferencias`]); si no se
        // puede, el entero.
        let (hecho, previa) = self.preparar_por_diferencias(chat)?;
        if let Some(p) = hecho {
            self.medidas.parciales += 1;
            return Ok(p);
        }
        let r = match previa {
            Some(r) => r,
            None => {
                let antes = self.medidas.pasar(Some(Fase::Inventario));
                let r = self.pedir(&Peticion::sobre("inventario", chat))?;
                self.medidas.pasar(antes);
                r
            }
        };
        if let Some(c) = &cursor
            && alli.is_none()
            && !c.sello.is_empty()
            && r.sello_de_base.as_deref() == Some(c.sello.as_str())
            && d.base(&self.otro.id, chat).map(|b| b.sello()).as_deref() == Some(c.sello.as_str())
        {
            let suyos = self.pedir(&Peticion::sobre("archivos", chat))?.archivos;
            if diario::huella_de_inventario(&r.apuntes, r.proyecto.as_deref(), &suyos) == c.alli {
                self.medidas.quietos += 1;
                return Ok(self.quieto(chat));
            }
        }
        self.medidas.enteros += 1;
        self.copiar_antes(chat)?;
        d.sellar()?;
        d.adoptar_documentos()?;
        let mia = d.base(&self.otro.id, chat);
        // Lo acordado solo vale si los dos recuerdan lo mismo: si una vuelta
        // se corto a medias uno lo guardo y el otro no, y se hace como la
        // primera vez, que junta todo y nunca pisa nada.
        // **Lo que yo apunte la ultima vez** (Android 0.245): aunque lo
        // acordado no valga esta vez, sigue sirviendo para saber si lo vivo
        // se toco desde un borrado (`diferencia::plan_con`).
        let recuerdo = mia
            .as_ref()
            .map(|b| b.mensajes.a_btree())
            .unwrap_or_default();
        let base = match mia {
            Some(b)
                if d.misma_base(
                    &self.otro.id,
                    chat,
                    &b,
                    r.sello_de_base.as_deref(),
                    r.sello_fijo.as_deref(),
                ) =>
            {
                b
            }
            _ => Base::default(),
        };
        let n = diario::activo().then(|| d.diario().ultimo());
        let de_aqui = d.apuntes(chat)?;
        let por_sena = |l: Vec<Apunte>| -> HashMap<String, Apunte> {
            l.into_iter().map(|a| (a.sena.clone(), a)).collect()
        };
        let mios = por_sena(diferencia::con_marcas_viejas(&de_aqui, &r.apuntes));
        let suyos = por_sena(diferencia::con_marcas_viejas(&r.apuntes, &de_aqui));
        let lista_mia: Vec<Apunte> = mios.values().cloned().collect();
        let lista_suya: Vec<Apunte> = suyos.values().cloned().collect();
        let pasos = diferencia::plan_con(
            &lista_mia,
            &lista_suya,
            &self.con_lo_pasado("m", chat, base.mensajes.a_btree()),
            &self.con_lo_pasado("m", chat, recuerdo),
            true,
        );
        let pasos = self.lo_devuelto_gana(chat, pasos, &suyos)?;
        Ok(Preparado {
            chat: chat.into(),
            pasos,
            base,
            quieto: false,
            suyo_proyecto: r.proyecto.clone(),
            mios,
            suyos,
            parcial: None,
            crudo: Some(Crudo {
                n,
                de_aqui,
                inv: r,
                parcial: None,
                mis_cambiados: None,
            }),
        })
    }

    /// Sin copia no se sincroniza: ver `Disco::hacer_copia`. Con el diario,
    /// si el chat no se ha tocado desde la ultima, ni se mira.
    fn copiar_antes(&mut self, chat: &str) -> Resultado<()> {
        let motivo = format!("Antes de sincronizar con {}", self.otro.nombre);
        let ahora = (self.ahora)();
        if self.diario.completa == Some(false) {
            self.disco.hacer_copia_si_cambio(chat, &motivo, ahora)?;
        } else {
            self.disco.hacer_copia(chat, &motivo, ahora)?;
        }
        Ok(())
    }

    /// Pide a su numero solo lo cambiado de `chat` en los dos lados.
    /// Devuelve lo que contesto con su [`diferencias::Parcial`]; sin el, es
    /// el inventario entero (un hueco alli) y sirve tal cual. Nada, si lo que
    /// llego no vale como entrega.
    fn pedir_parcial(
        &mut self,
        chat: &str,
        c: &diario::Cursor,
        mis_cambiados: &BTreeSet<String>,
        sello: &str,
    ) -> Resultado<Option<(Respuesta, Option<diferencias::Parcial>)>> {
        let antes = self.medidas.pasar(Some(Fase::Inventario));
        let mut r = self.pedir(&Peticion {
            senas: mis_cambiados.iter().cloned().collect(),
            cursor: Some(c.suyo),
            sello_de_base: Some(sello.to_string()),
            ..Peticion::sobre("inventario", chat)
        })?;
        self.medidas.pasar(antes);
        let p = r.parcial.take();
        let vale = p.as_ref().is_none_or(|p| {
            diferencias::vale_la_entrega(
                p,
                c.suyo,
                &r.apuntes,
                mis_cambiados,
                r.sello_de_base.as_deref(),
                sello,
            )
        });
        Ok(vale.then_some((r, p)))
    }

    /// **Preparar por diferencias** ([`diferencias`]): con el cursor de aqui,
    /// el numero del otro y la misma base en los dos, se pide solo lo
    /// cambiado. Devuelve lo preparado o, si no se pudo, el inventario entero
    /// que contesto el otro (o nada, y entonces se pide).
    fn preparar_por_diferencias(
        &mut self,
        chat: &str,
    ) -> Resultado<(Option<Preparado>, Option<Respuesta>)> {
        if !self.por_diferencias() || !self.usar_diario() {
            return Ok((None, None));
        }
        let d = self.disco;
        let c = match (&self.diario.cursores, &self.diario.vista) {
            (Some(cs), Some(v)) => cs
                .chats
                .get(chat)
                .filter(|c| v.vale_libro(cs) && v.vale(c) && c.suyo >= 0)
                .cloned(),
            _ => None,
        };
        let (Some(c), Some(mia)) = (c, d.base(&self.otro.id, chat)) else {
            return Ok((None, None));
        };
        let sello = mia.sello();
        // La base de una vuelta y el cursor de otra: no se fia.
        if c.sello != sello {
            return Ok((None, None));
        }
        // Como en el camino de siempre, pero antes de mirar lo de aqui.
        self.copiar_antes(chat)?;
        d.sellar()?;
        d.adoptar_documentos()?;
        let n = diario::activo().then(|| d.diario().ultimo());
        let de_aqui = d.apuntes(chat)?;
        let del_diario = d.cambiados_en_el_diario(chat, c.n);
        let Some(mis_cambiados) = diferencias::cambiados(&de_aqui, &mia, del_diario.as_ref())
        else {
            self.medidas.huecos += 1;
            return Ok((None, None));
        };
        let (r, p) = match self.pedir_parcial(chat, &c, &mis_cambiados, &sello)? {
            Some((r, Some(p))) => (r, p),
            otro => {
                self.medidas.huecos += 1;
                return Ok((None, otro.map(|(r, _)| r)));
            }
        };
        let cambiados: HashSet<&str> = mis_cambiados
            .iter()
            .chain(&p.cambiados)
            .map(String::as_str)
            .collect();
        let lista_mia: Vec<Apunte> = de_aqui
            .iter()
            .filter(|a| cambiados.contains(a.sena.as_str()))
            .cloned()
            .collect();
        let acordado = self.con_lo_pasado("m", chat, mia.mensajes.a_btree());
        let pasos = diferencia::plan_con(&lista_mia, &r.apuntes, &acordado, &acordado, true);
        let por_sena = |l: Vec<Apunte>| -> HashMap<String, Apunte> {
            l.into_iter().map(|a| (a.sena.clone(), a)).collect()
        };
        let suyos = por_sena(r.apuntes.clone());
        let pasos = self.lo_devuelto_gana(chat, pasos, &suyos)?;
        Ok((
            Some(Preparado {
                chat: chat.into(),
                pasos,
                base: mia,
                quieto: false,
                suyo_proyecto: r.proyecto.clone(),
                mios: por_sena(lista_mia),
                suyos,
                parcial: Some(c),
                crudo: Some(Crudo {
                    n,
                    de_aqui,
                    inv: r,
                    parcial: Some(p),
                    mis_cambiados: Some(mis_cambiados),
                }),
            }),
            None,
        ))
    }

    /// **Lo devuelto de la papelera gana a la marca de ese mismo borrado**
    /// ([`borrados::a_proposito`]): se devolvio despues, diga lo que diga lo
    /// acordado. Pasa con un aparato restaurado de una copia de cuando aun
    /// estaba borrado: su marca vieja lo volvia a borrar en todos.
    fn lo_devuelto_gana(
        &self,
        chat: &str,
        pasos: Vec<Paso>,
        suyos: &HashMap<String, Apunte>,
    ) -> Resultado<Vec<Paso>> {
        let marca = |p: &Paso| match p {
            Paso::Traer(k) => suyos.get(k).filter(|a| a.borrado && a.visto.is_some()),
            _ => None,
        };
        if !pasos.iter().any(|p| marca(p).is_some()) {
            return Ok(pasos);
        }
        let mios: HashMap<String, Json> =
            self.disco.mensajes_por_clave(chat)?.into_iter().collect();
        let gana = |p: &Paso| {
            marca(p).is_some_and(|a| {
                mios.get(p.sena())
                    .is_some_and(|m| borrados::a_proposito(m, a.visto.as_deref()))
            })
        };
        Ok(pasos
            .into_iter()
            .map(|p| {
                if gana(&p) {
                    Paso::Mandar(p.sena().to_string())
                } else {
                    p
                }
            })
            .collect())
    }

    fn pedir_mensajes(&mut self, chat: &str, claves: &[String]) -> Resultado<Vec<String>> {
        let mut salida = Vec::new();
        for tanda in claves.chunks(crate::MENSAJES_POR_TANDA) {
            let r = self.pedir(&Peticion {
                senas: tanda.to_vec(),
                ..Peticion::sobre("mensajes", chat)
            })?;
            salida.extend(r.mensajes);
        }
        Ok(salida)
    }

    fn mis_archivos(&mut self, chat: &str) -> Resultado<BTreeMap<String, ArchivoInfo>> {
        // En la verificacion entera, sin lo recordado de otras vueltas.
        let verificar = self.mirando_todo_de_verdad();
        let lista = self.disco.archivos_con(chat, &self.conocidos, verificar)?;
        let mut salida = BTreeMap::new();
        for a in lista {
            self.conocidos.insert(a.ruta.clone(), a.clone());
            salida.insert(a.ruta.clone(), a);
        }
        Ok(salida)
    }

    /// Aplica el paso 1: trae, manda, borra y **fusiona** mensajes, y junta
    /// el proyecto.
    pub fn aplicar(&mut self, prep: &Preparado, hecho: &mut Hecho) -> Resultado<()> {
        if prep.quieto {
            hecho.quietos += 1;
            return Ok(());
        }
        let d = self.disco;
        let chat = prep.chat.as_str();
        self.chat_de_la_vuelta = chat.to_string();
        let (mut traer, mut mandar, mut fusionar) = (Vec::new(), Vec::new(), Vec::new());
        for p in &prep.pasos {
            match p {
                Paso::Traer(s) => traer.push(s.clone()),
                Paso::Mandar(s) => mandar.push(s.clone()),
                Paso::Fusionar(s) => fusionar.push(s.clone()),
            }
        }
        let borrado = |m: &HashMap<String, Apunte>, k: &str| m.get(k).map(|a| a.borrado);
        // Lo mio manda: lo cambiado en los dos no se junta, se manda; y lo
        // borrado alli que aqui sigue vivo no se borra aqui, vuelve alli.
        // Ver [Sesion::quien_manda] (`Protocolo.kt:520-524`).
        if self.mando == Mando::LoMioManda {
            mandar.append(&mut fusionar);
            let vuelven: Vec<String> = traer
                .iter()
                .filter(|k| {
                    borrado(&prep.suyos, k) == Some(true) && borrado(&prep.mios, k) == Some(false)
                })
                .cloned()
                .collect();
            traer.retain(|k| !vuelven.contains(k));
            mandar.extend(vuelven);
        }
        let traer_vivos: Vec<String> = traer
            .iter()
            .filter(|k| borrado(&prep.suyos, k) == Some(false))
            .cloned()
            .collect();
        let borrar_aqui: Vec<String> = traer
            .iter()
            .filter(|k| borrado(&prep.suyos, k) == Some(true))
            .cloned()
            .collect();
        let mut llegan = self.pedir_mensajes(chat, &traer_vivos)?;
        // De una persona, solo lo que es de este chat y no nombra nada de los
        // otros (`Disco.soloDeEsteChat`).
        let valla = self.acceso.as_ref().map(AccesoDePersona::valla);
        let vedado = |rel: &str| valla.as_ref().is_some_and(|v| v.vedado(chat, rel));
        if self.acceso.is_some() {
            llegan = crate::valla::solo_de_este_chat(d, chat, &llegan, &vedado);
        }

        // Lo cambiado en los dos, junto campo a campo, y el texto por
        // parrafos.
        let mut juntos: Vec<String> = Vec::new();
        if !fusionar.is_empty() {
            let suyos: Vec<(String, Json)> = self
                .pedir_mensajes(chat, &fusionar)?
                .iter()
                .filter_map(|j| {
                    let crudo = Json::analizar(j).ok()?;
                    let n = kotlin::normalizar_mensaje(&crudo)?;
                    Some((kotlin::unico(&n), crudo))
                })
                .collect();
            let mios = d.mensajes_por_clave(chat)?;
            let mut cuenta = Cuenta::default();
            let criterio = Criterio {
                mio_mas_nuevo: true,
                desfase: self.desfase,
            };
            for clave in &fusionar {
                let Some((_, mio)) = mios.iter().find(|(k, _)| k == clave) else {
                    continue;
                };
                let Some((_, suyo)) = suyos.iter().find(|(k, _)| k == clave) else {
                    continue;
                };
                let acordado = prep.base.mensajes.obtener(clave).or_else(|| {
                    prep.mios
                        .get(clave)
                        .and_then(|a| a.alias.as_deref())
                        .and_then(|al| prep.base.mensajes.obtener(al))
                });
                let base = acordado
                    .and_then(|r| d.objeto(r))
                    .and_then(|t| Json::analizar(&t).ok());
                if let Some(junto) =
                    fusion::json(base.as_ref(), Some(mio), Some(suyo), &criterio, &mut cuenta)
                {
                    juntos.push(junto.a_texto());
                }
            }
            if self.acceso.is_some() {
                juntos = crate::valla::solo_de_este_chat(d, chat, &juntos, &vedado);
            }
            hecho.fusionados += juntos.len();
            hecho.rescatados += cuenta.rescatados as usize;
        }
        let visto = crate::a_mitad::visto(prep.mios.values());
        let mut poner_aqui =
            crate::a_mitad::sin_pisar(d, chat, &llegan, &visto, Some(&prep.base.mensajes))?;
        poner_aqui.extend(juntos.iter().cloned());
        // **Sus marcas, con lo que dicen** (Android 0.245): quien borro,
        // cuando (en la hora de aqui) y su testigo. Las de algo que aqui
        // nunca hubo se guardan igual, para pasarlas.
        let con_borrados = self.con_borrados();
        let sus_marcas: Vec<disco::Marca> = borrar_aqui
            .iter()
            .filter_map(|k| prep.suyos.get(k))
            .map(|a| self.marca_de(chat, a, true))
            .collect();
        let tenia_vivos = borrar_aqui
            .iter()
            .filter(|k| borrado(&prep.mios, k) == Some(false))
            .count();
        // Lo vivo de aqui que le gano a una marca suya: el lo recibe y lo
        // avisa solo (tenia la marca); aqui se apunta con lo que su marca
        // decia. Y lo vivo suyo que gano a una marca mia: se le dice. Lo que
        // alguien devolvio a proposito no es un conflicto: sin aviso.
        let vivos_aqui: HashMap<String, Json> = d.mensajes_por_clave(chat)?.into_iter().collect();
        let ganaron_aqui: Vec<String> = mandar
            .iter()
            .filter(|k| {
                borrado(&prep.mios, k) == Some(false)
                    && borrado(&prep.suyos, k) == Some(true)
                    && !vivos_aqui.get(*k).is_some_and(|m| {
                        borrados::a_proposito(
                            m,
                            prep.suyos.get(*k).and_then(|a| a.visto.as_deref()),
                        )
                    })
            })
            .cloned()
            .collect();
        let ganaron_alli: Vec<Apunte> = if con_borrados {
            let suyos_vivos: HashMap<String, Json> = llegan
                .iter()
                .filter_map(|j| kotlin::mensaje_de_texto(j))
                .map(|m| (kotlin::unico(&m), m))
                .collect();
            traer_vivos
                .iter()
                .filter(|k| {
                    borrado(&prep.mios, k) == Some(true)
                        && !suyos_vivos.get(*k).is_some_and(|m| {
                            borrados::a_proposito(
                                m,
                                prep.mios.get(*k).and_then(|a| a.visto.as_deref()),
                            )
                        })
                })
                .filter_map(|k| prep.mios.get(k).cloned())
                .collect()
        } else {
            Vec::new()
        };
        let sabido = borrados::Sabido {
            marcas: &sus_marcas,
            quien: Some(&self.otro),
        };
        let reloj = (self.ahora)();
        match &self.acceso {
            // Lo que se borra por una persona no se lleva nada de otro chat.
            Some(a) => crate::valla::aplicar_mensajes_guardando_sabiendo(
                d,
                chat,
                &poner_aqui,
                &borrar_aqui,
                reloj,
                &a.prohibidos(),
                &sabido,
            )?,
            None => borrados::aplicar_sabiendo(d, chat, &poner_aqui, &borrar_aqui, reloj, &sabido)?,
        }
        for k in &ganaron_aqui {
            if let Some(a) = prep.suyos.get(k) {
                borrados::anotar_aviso(
                    d,
                    borrados::AvisoDeBorrado {
                        chat: chat.into(),
                        uid: Some(k.clone()),
                        aparato: Some(a.aparato.clone().unwrap_or_else(|| self.otro.id.clone())),
                        de_nombre: Some(
                            a.de_nombre
                                .clone()
                                .unwrap_or_else(|| self.otro.nombre.clone()),
                        ),
                        cuando: a.tocado - self.desfase,
                        ..Default::default()
                    },
                );
            }
        }
        hecho.avisados += ganaron_aqui.len() + ganaron_alli.len();
        hecho.traidos += llegan.len();
        hecho.borrados += tenia_vivos;

        // Lo que mando.
        let mios = d.mensajes_por_clave(chat)?;
        let mut poner: Vec<String> = mandar
            .iter()
            .filter(|k| borrado(&prep.mios, k) == Some(false))
            .filter_map(|k| mios.iter().find(|(x, _)| x == k).map(|(_, m)| m.a_texto()))
            .collect();
        poner.extend(juntos.iter().cloned());
        let borrar_alli: Vec<String> = mandar
            .iter()
            .filter(|k| borrado(&prep.mios, k) == Some(true))
            .cloned()
            .collect();

        // El proyecto, juntado. Para saber que hojas se cambiaron en cada
        // lado hacen falta los resumenes de sus archivos.
        let mio = d.proyecto_portatil(chat)?;
        let mut suyo = prep
            .suyo_proyecto
            .as_deref()
            .and_then(kotlin::proyecto_de_texto);
        if self.acceso.is_some() {
            suyo = crate::valla::proyecto_seguro(d, chat, suyo, &vedado);
        }
        let mut junto = mio.clone().or(suyo.clone());
        // Con `LoMioManda` ni se pregunta por los archivos del otro: el
        // proyecto de aqui queda entero y solo viaja el suyo si aqui no hay
        // ninguno (`Protocolo.kt:563-575`).
        if let (Some(m), Some(s)) = (&mio, &suyo)
            && m != s
            && self.mando == Mando::Acordar
        {
            let alli: HashMap<String, ArchivoInfo> = self
                .pedir(&Peticion::sobre("archivos", chat))?
                .archivos
                .into_iter()
                .map(|a| (a.ruta.clone(), a))
                .collect();
            let aqui: HashMap<String, ArchivoInfo> = self.mis_archivos(chat)?.into_iter().collect();
            let acordado = traducir(&prep.base.archivos, &aqui, &alli);
            let resumenes = |m: &HashMap<String, ArchivoInfo>| -> BTreeMap<String, String> {
                m.iter()
                    .map(|(k, a)| (k.clone(), a.resumen.clone()))
                    .collect()
            };
            let (de_aqui, de_alli) = (resumenes(&aqui), resumenes(&alli));
            let base = prep
                .base
                .proyecto
                .as_deref()
                .and_then(kotlin::proyecto_de_texto);
            junto = crate::mezcla::proyecto_con(
                Some(m),
                Some(s),
                base.as_ref(),
                &crate::mezcla::cambiadas(Some(m), &de_aqui, &acordado),
                &crate::mezcla::cambiadas(Some(s), &de_alli, &acordado),
                self.desfase,
                self.mando,
            )
            .and_then(|j| kotlin::normalizar_proyecto(&j));
        }
        if let Some(j) = &junto
            && Some(j) != mio.as_ref()
        {
            d.guardar_proyecto(j)?;
        }
        let para_alla = d
            .proyecto_portatil(chat)?
            .filter(|p| Some(p) != suyo.as_ref())
            .map(|p| p.a_texto());

        let tandas: Vec<&[String]> = poner.chunks(crate::MENSAJES_POR_TANDA).collect();
        if tandas.len() > 1 {
            for t in &tandas[..tandas.len() - 1] {
                self.pedir(&Peticion {
                    poner: t.to_vec(),
                    ..Peticion::sobre("aplicar", chat)
                })?;
            }
        }
        // Con quien sabe: mis marcas enteras (las de lo que se borra alli y
        // las que solo son para que las guarde) y los avisos de lo suyo que
        // sobrevivio. En mi hora: el la pasa a la suya.
        let marcas_para_alla: Vec<disco::Marca> = if con_borrados {
            borrar_alli
                .iter()
                .filter_map(|k| prep.mios.get(k))
                .map(|a| self.marca_de(chat, a, false))
                .collect()
        } else {
            Vec::new()
        };
        let avisos_para_alla: Vec<disco::Marca> = ganaron_alli
            .iter()
            .map(|a| self.marca_de(chat, a, false))
            .collect();
        if !poner.is_empty()
            || !borrar_alli.is_empty()
            || para_alla.is_some()
            || !avisos_para_alla.is_empty()
        {
            self.pedir(&Peticion {
                poner: tandas.last().map(|t| t.to_vec()).unwrap_or_default(),
                borrar: borrar_alli.clone(),
                proyecto: para_alla,
                marcas: marcas_para_alla,
                avisos: avisos_para_alla,
                ..Peticion::sobre("aplicar", chat)
            })?;
        }
        hecho.enviados += poner.len() - juntos.len();
        hecho.borrados += borrar_alli
            .iter()
            .filter(|k| borrado(&prep.suyos, k) == Some(false))
            .count();
        // **Lo acordado es lo que paso de un lado al otro, no lo que haya aqui
        // ahora**: si el usuario toco el mensaje mientras se mandaba, lo suyo
        // no ha viajado. Darlo por acordado haria pasar lo viejo del otro por
        // un cambio, y la vuelta siguiente lo pisaria. (Y una fila que llego
        // sin los datos de sus enlaces se guarda aqui con ellos,
        // `enlazados::sin_perder_datos`: la vuelta siguiente se los devuelve.)
        let pasaron: HashMap<String, String> = llegan
            .iter()
            .chain(&poner)
            .filter_map(|t| kotlin::mensaje_de_texto(t))
            .map(|m| (kotlin::unico(&m), kotlin::resumen_de(&m)))
            .collect();
        let borrados_aqui: HashMap<String, String> = d
            .apuntes(chat)?
            .into_iter()
            .filter(|a| a.borrado)
            .map(|a| (a.sena, a.resumen))
            .collect();
        for clave in traer.iter().chain(&mandar).chain(&fusionar) {
            if let Some(r) = pasaron.get(clave).or_else(|| borrados_aqui.get(clave)) {
                self.pasados.insert(format!("m:{chat}:{clave}"), r.clone());
            }
        }
        Ok(())
    }

    /// Paso 2: con los chats ya iguales, que archivos hay que mover.
    pub fn preparar_archivos(&mut self, prep: &Preparado) -> Resultado<PreparadoArchivos> {
        let chat = prep.chat.clone();
        if prep.quieto {
            return Ok(PreparadoArchivos {
                chat,
                pasos: Vec::new(),
                acordado: BTreeMap::new(),
                mios: HashMap::new(),
                suyos: HashMap::new(),
                suyos_en_orden: Vec::new(),
                grupos: HashMap::new(),
            });
        }
        self.chat_de_la_vuelta = chat.clone();
        let en_orden = self
            .pedir(&Peticion {
                entero: self.mirando_todo_de_verdad(),
                ..Peticion::sobre("archivos", &chat)
            })?
            .archivos;
        let suyos: HashMap<String, ArchivoInfo> = en_orden
            .iter()
            .map(|a| (a.ruta.clone(), a.clone()))
            .collect();
        let mios: HashMap<String, ArchivoInfo> = self.mis_archivos(&chat)?.into_iter().collect();
        let acordado = self.con_lo_pasado("f", &chat, traducir(&prep.base.archivos, &mios, &suyos));
        Ok(PreparadoArchivos {
            suyos_en_orden: en_orden,
            ..self.planear_archivos(chat, acordado, mios, suyos)
        })
    }

    fn planear_archivos(
        &self,
        chat: String,
        acordado: BTreeMap<String, String>,
        mios: HashMap<String, ArchivoInfo>,
        suyos: HashMap<String, ArchivoInfo>,
    ) -> PreparadoArchivos {
        let apunte = |a: &ArchivoInfo| Apunte {
            sena: a.ruta.clone(),
            creado: a.tocado,
            tocado: a.tocado,
            resumen: a.resumen.clone(),
            borrado: false,
            alias: None,
            ..Default::default()
        };
        let m: Vec<Apunte> = mios.values().map(apunte).collect();
        let s: Vec<Apunte> = suyos.values().map(apunte).collect();
        let pasos: Vec<Paso> = diferencia::plan(&m, &s, &acordado)
            .into_iter()
            // Con una persona, lo de los demas chats no entra en ningun plan.
            .filter(|p| permitida(p.sena()) && !self.vedado(&chat, p.sena()))
            .collect();
        let grupos = if pasos.is_empty() {
            HashMap::new()
        } else {
            self.disco.grupos_de_archivos(&chat)
        };
        PreparadoArchivos {
            chat,
            pasos,
            acordado,
            mios,
            suyos,
            suyos_en_orden: Vec::new(),
            grupos,
        }
    }

    /// **Solo este archivo** (`Sesion.soloEsteArchivo`).
    pub fn solo_este_archivo(&mut self, chat: &str, rel: &str) -> Resultado<PreparadoArchivos> {
        self.chat_de_la_vuelta = chat.to_string();
        let suyos: HashMap<String, ArchivoInfo> = self
            .pedir(&Peticion::sobre("archivos", chat))?
            .archivos
            .into_iter()
            .filter(|a| a.ruta == rel)
            .map(|a| (a.ruta.clone(), a))
            .collect();
        let mios: HashMap<String, ArchivoInfo> = self
            .mis_archivos(chat)?
            .into_iter()
            .filter(|(k, _)| k == rel)
            .collect();
        let base = self.disco.base(&self.otro.id, chat).unwrap_or_default();
        let solo: Mapa = base
            .archivos
            .iter()
            .filter(|(k, _)| *k == rel)
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let acordado = traducir(&solo, &mios, &suyos);
        Ok(self.planear_archivos(chat.into(), acordado, mios, suyos))
    }

    pub fn aplicar_archivos(
        &mut self,
        prep: &PreparadoArchivos,
        hecho: &mut Hecho,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<()> {
        // Lo pequeno primero: ver [PreparadoArchivos::en_orden].
        let pasos = prep.en_orden();
        self.aplicar_pasos(prep, &pasos, hecho, avance)
    }

    /// **Solo esos pasos de `prep`**, en ese orden (27-oct-2026): para que la
    /// vuelta entera pueda mover los archivos de todos los chats por orden
    /// de prioridad (ver `vuelta::prioridad_de_archivo`) y no chat a chat.
    /// Cada paso pide lo suyo con el chat de `prep`, asi que se pueden
    /// mezclar pasos de chats distintos en llamadas seguidas.
    pub fn aplicar_pasos(
        &mut self,
        prep: &PreparadoArchivos,
        pasos: &[&Paso],
        hecho: &mut Hecho,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<()> {
        let lote: Vec<(&PreparadoArchivos, &Paso)> = pasos.iter().map(|p| (prep, *p)).collect();
        self.aplicar_lote(&lote, hecho, false, &mut |_, n| avance(n))
    }

    /// **Los pasos de archivos de varios chats de una vez** (10-dic-2026),
    /// en ese orden. Con quien sabe de trozos (`trozos1`), los binarios
    /// enteros se apartan y van despues de lo demas, por trozos: primero
    /// todos sus manifiestos (con su previa) y luego los originales por la
    /// cola (`trozos::cola`), que adelanta lo pequeno a lo grande. Lo que el
    /// otro no quiso por trozos va por el camino de siempre. Con `ceder`, hay
    /// un punto seguro ([Sesion::ceder_si_toca]) antes de cada paso y entre
    /// ventana y ventana. `avance` recibe el chat y los bytes movidos.
    pub fn aplicar_lote(
        &mut self,
        pasos: &[(&PreparadoArchivos, &Paso)],
        hecho: &mut Hecho,
        ceder: bool,
        avance: &mut dyn FnMut(&str, u64),
    ) -> Resultado<()> {
        let mut cuenta = Cuenta::default();
        let mut apartados = Vec::new();
        // **Un archivo que es de dos chats en la misma vuelta pasa una sola
        // vez** (Mesa v3, decision 4): el que enlaza una fila esta en el
        // alcance de su chat y en el de la base. Los repetidos, al final.
        let mut vistos: HashMap<&Paso, usize> = HashMap::new();
        let mut repetidos = Vec::new();
        // Y dos a la vez por trozos del mismo archivo, tampoco aunque el paso
        // no sea el mismo en los dos (en uno falta, en el otro es distinto):
        // quien lo recibe lleva la cuenta por ruta, y al acabar el primero el
        // segundo paraba la vuelta («Sin trozos_pon»).
        let mut por_trozos: HashMap<&str, usize> = HashMap::new();
        for (orden, &(prep, p)) in pasos.iter().enumerate() {
            // Con este el otro corto la conexion: se queda para otra vez.
            if self.apartado.archivos.contains(p.sena()) {
                continue;
            }
            if !matches!(p, Paso::Fusionar(_))
                && disco::permitida(p.sena())
                && let Some(primero) = vistos.get(p)
            {
                repetidos.push((*primero, prep, p));
                continue;
            }
            vistos.insert(p, orden);
            if ceder {
                self.ceder_si_toca()?;
            }
            if let Some(t) = self.tarea_por_trozos(prep, p, orden) {
                if let Some(primero) = por_trozos.get(p.sena()) {
                    repetidos.push((*primero, prep, p));
                    continue;
                }
                por_trozos.insert(p.sena(), orden);
                apartados.push((prep, p, t));
                continue;
            }
            self.un_paso(prep, p, &mut cuenta, hecho, &mut |n| avance(&prep.chat, n))?;
        }
        if !apartados.is_empty() {
            let tareas: Vec<por_trozos::Tarea> =
                apartados.iter().map(|(_, _, t)| t.clone()).collect();
            let finales = self.lote_de_trozos(&tareas, hecho, ceder, &mut |i, n| {
                avance(&tareas[i].chat, n)
            })?;
            for ((prep, p, _), f) in apartados.into_iter().zip(finales) {
                match f {
                    por_trozos::Final::Puesto(r) => {
                        self.apuntar_paso(prep, p.sena(), Some(r), hecho)
                    }
                    por_trozos::Final::Saltado => self.apuntar_paso(prep, p.sena(), None, hecho),
                    // **El camino de siempre, por si acaso**: el otro no lo
                    // quiso por trozos. Si tampoco asi (lo de este chat
                    // cambio en la vuelta y el archivo ya no es suyo), se
                    // deja para la siguiente en vez de parar la vuelta.
                    por_trozos::Final::Clasico => {
                        match self
                            .un_paso(prep, p, &mut cuenta, hecho, &mut |n| avance(&prep.chat, n))
                        {
                            Err(ErrorSincro::Remoto(e)) if e != OCUPADO => {
                                self.apuntar_paso(prep, p.sena(), None, hecho)
                            }
                            otro => otro?,
                        }
                    }
                }
            }
        }
        for (primero, prep, p) in repetidos {
            if ceder {
                self.ceder_si_toca()?;
            }
            let (antes, rel) = (pasos[primero].0, p.sena());
            let puesto = self
                .pasados
                .get(&format!("f:{}:{rel}", antes.chat))
                .cloned()
                .filter(|_| self.ya_esta_en(p, antes, prep));
            match puesto {
                Some(r) => {
                    self.conocidos.remove(rel);
                    self.pasados.insert(format!("f:{}:{rel}", prep.chat), r);
                }
                None => {
                    self.un_paso(prep, p, &mut cuenta, hecho, &mut |n| avance(&prep.chat, n))?
                }
            }
        }
        hecho.rescatados += cuenta.rescatados as usize;
        if disco::tomar_sin_espacio(&self.disco.raiz()) {
            hecho.sin_espacio = true;
        }
        Ok(())
    }

    /// Si lo que ya paso por el chat de `antes` vale para el de `prep`: el
    /// otro lo tenia o lo pedia igual en los dos, y aqui es el mismo fichero
    /// (o se copia: en el PC dos chats corrientes tienen cada uno el suyo).
    fn ya_esta_en(&self, p: &Paso, antes: &PreparadoArchivos, prep: &PreparadoArchivos) -> bool {
        let rel = p.sena();
        let resumen = |m: &HashMap<String, ArchivoInfo>| m.get(rel).map(|a| a.resumen.clone());
        if resumen(&antes.mios) != resumen(&prep.mios)
            || resumen(&antes.suyos) != resumen(&prep.suyos)
            || self.vedado(&prep.chat, rel)
        {
            return false;
        }
        let (de, a) = (
            self.disco.ruta(&antes.chat, rel),
            self.disco.ruta(&prep.chat, rel),
        );
        de == a
            || (matches!(p, Paso::Traer(_))
                && !a.exists()
                && !es_texto(rel)
                && borrados::copiar_entero(&de, &a).is_ok())
    }

    /// Lo que quedo de un paso: el resumen puesto, o saltado.
    fn apuntar_paso(
        &mut self,
        prep: &PreparadoArchivos,
        rel: &str,
        puesto: Option<String>,
        hecho: &mut Hecho,
    ) {
        let Some(r) = puesto else {
            hecho.saltados.push(prep.nombre_de(rel));
            return;
        };
        self.conocidos.remove(rel);
        self.pasados.insert(format!("f:{}:{rel}", prep.chat), r);
        hecho.archivos += 1;
    }

    /// **Un paso por el camino de siempre** (`dame`, `pon`, parches,
    /// fusiones).
    fn un_paso(
        &mut self,
        prep: &PreparadoArchivos,
        p: &Paso,
        cuenta: &mut Cuenta,
        hecho: &mut Hecho,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<()> {
        self.chat_de_la_vuelta = prep.chat.clone();
        let rel = p.sena();
        let texto = es_texto(rel);
        let mio = prep.mios.get(rel);
        let suyo = prep.suyos.get(rel);
        let acordado = prep.acordado.get(rel).map(String::as_str);
        let intento: Resultado<Option<String>> = match p {
            // Lo mio manda: lo que tengo yo, va; solo se trae lo que aqui
            // no existe (`Protocolo.kt:680`).
            _ if self.mando == Mando::LoMioManda && mio.is_some() => {
                self.mandar_archivo(rel, suyo, acordado, avance, hecho, mio)
            }
            Paso::Fusionar(_) if texto && mio.is_some() && suyo.is_some() => self.fusionar_archivo(
                rel,
                mio.unwrap_or(&ArchivoInfo::default()),
                suyo.unwrap_or(&ArchivoInfo::default()),
                acordado,
                cuenta,
                hecho,
            ),
            // Una leccion aprendida cambiada en los dos se junta (mejora
            // del PC): se trae la suya, se une con la de aqui y la union
            // va de vuelta, para que los dos queden iguales.
            Paso::Fusionar(_)
                if rel.ends_with(pindesk_lecciones::leccion::EXTENSION)
                    && mio.is_some()
                    && suyo.is_some() =>
            {
                self.fusionar_leccion(rel, suyo, acordado, avance, hecho)
            }
            // La biblioteca de figuras cambiada en los dos se junta
            // figura a figura (25-oct-2026): guardar una en el movil y
            // otra en el PC antes de sincronizar ya no pierde ninguna. Y
            // las piezas favoritas (Android 0.250), favorito a favorito.
            Paso::Fusionar(_)
                if disco::es_lista_que_se_junta(rel) && mio.is_some() && suyo.is_some() =>
            {
                let tm = mio.map_or(0, |a| a.tocado);
                let ts = suyo.map_or(0, |a| a.tocado);
                let mio_mas_nuevo = tm >= ts - self.desfase;
                self.fusionar_biblioteca(rel, suyo, acordado, mio_mas_nuevo, avance, hecho)
            }
            // Un PDF o una foto no se juntan: se queda la version tocada
            // mas tarde (la otra sigue en la copia).
            Paso::Fusionar(_) => {
                let tm = mio.map_or(0, |a| a.tocado);
                let ts = suyo.map_or(0, |a| a.tocado);
                if tm >= ts - self.desfase {
                    self.mandar_archivo(rel, suyo, acordado, avance, hecho, mio)
                } else {
                    self.traer_archivo(rel, mio, acordado, avance, hecho, suyo)
                }
            }
            Paso::Mandar(_) => self.mandar_archivo(rel, suyo, acordado, avance, hecho, mio),
            Paso::Traer(_) => self.traer_archivo(rel, mio, acordado, avance, hecho, suyo),
        };
        let puesto = match intento {
            Ok(x) => x,
            // **Una persona dijo que no** a ese archivo: en su aparato
            // tambien es de otro chat suyo (un adjunto reenviado). Se
            // deja y se sigue. Con el grupo, igual (27-dic-2026): que el
            // otro no pueda con uno no para los demas.
            Err(ErrorSincro::Remoto(e)) if self.acceso.is_some() || e != OCUPADO => None,
            Err(e) => return Err(e),
        };
        self.apuntar_paso(prep, rel, puesto, hecho);
        Ok(())
    }

    /// Manda mi version: solo los cambios si el otro tiene lo acordado, o
    /// entera. Devuelve el resumen puesto.
    fn mandar_archivo(
        &mut self,
        rel: &str,
        suyo: Option<&ArchivoInfo>,
        acordado: Option<&str>,
        avance: &mut dyn FnMut(u64),
        hecho: &mut Hecho,
        mio: Option<&ArchivoInfo>,
    ) -> Resultado<Option<String>> {
        let d = self.disco;
        let chat = self.chat_de_la_vuelta.clone();
        if es_texto(rel)
            && suyo.is_some()
            && let Some(ac) = acordado
            && let Some(base) = d.texto_base(&chat, rel, ac)
        {
            let actual = d.texto_de(&chat, rel)?;
            let resumen = canonico::resumen(&actual);
            let parche = fusion::diferencia(Some(&json(&base)?), Some(&json(&actual)?))
                .map(|p| p.a_texto())
                .unwrap_or_else(|| "null".into());
            if self.mandar_parche(rel, ac, &parche, &resumen)? {
                hecho.ahorrados += (actual.len() as i64 - parche.len() as i64).max(0);
                return Ok(Some(resumen));
            }
        }
        // **Reanudable** (`reanudar1`): el otro dice cuanto tiene ya y salen
        // solo los trozos que faltan. Solo con quien lo sabe hacer y para lo
        // grande.
        let f = d.ruta(&chat, rel);
        let largo = std::fs::metadata(&f).map_or(-1, |m| m.len() as i64);
        if let Some(m) = mio.filter(|m| {
            self.reanudable()
                && !es_texto(rel)
                && largo >= crate::REANUDAR_DESDE
                && largo == m.bytes
                && !m.resumen.is_empty()
        }) {
            let r = self.pedir(&Peticion {
                ruta: Some(rel.into()),
                bytes: m.bytes,
                resumen: Some(m.resumen.clone()),
                reanudar: true,
                ..self.sobre("pon")
            })?;
            let tiene = r.desde_byte.clamp(0, m.bytes);
            let sale = Salida::de_desde(d, &chat, rel, tiene)?;
            let mandado = sale.mandar(&mut self.canal, avance)?;
            hecho.ahorrados += tiene;
            if leer_respuesta(&mut self.canal)?.saltado || mandado.is_none() {
                return Ok(None);
            }
            return Ok(Some(m.resumen.clone()));
        }
        let sale = Salida::de(d, &chat, rel)?;
        // Lo acordado de un texto es lo que sale, aunque se toque mientras.
        let de_texto = match &sale.fuente {
            Fuente::Texto(b) => Some(canonico::resumen(&String::from_utf8_lossy(b))),
            Fuente::Archivo(..) => None,
        };
        let pon = Peticion {
            ruta: Some(rel.into()),
            bytes: sale.largo,
            ..self.sobre("pon")
        };
        self.mandar(&pon)?;
        let resumen = sale.mandar(&mut self.canal, avance)?;
        if leer_respuesta(&mut self.canal)?.saltado || resumen.is_none() {
            return Ok(None);
        }
        Ok(de_texto.or(resumen))
    }

    fn mandar_parche(
        &mut self,
        rel: &str,
        desde: &str,
        parche: &str,
        resumen: &str,
    ) -> Resultado<bool> {
        let r = self.pedir(&Peticion {
            ruta: Some(rel.into()),
            desde: Some(desde.into()),
            parche: Some(parche.into()),
            resumen: Some(resumen.into()),
            ..self.sobre("parche")
        })?;
        Ok(!r.falta_base)
    }

    /// Me traigo la suya: solo los cambios si tengo lo acordado, o entera.
    fn traer_archivo(
        &mut self,
        rel: &str,
        mio: Option<&ArchivoInfo>,
        acordado: Option<&str>,
        avance: &mut dyn FnMut(u64),
        hecho: &mut Hecho,
        suyo: Option<&ArchivoInfo>,
    ) -> Resultado<Option<String>> {
        let d = self.disco;
        let chat = self.chat_de_la_vuelta.clone();
        if es_texto(rel)
            && mio.is_some()
            && let Some(ac) = acordado
            && d.texto_base(&chat, rel, ac).is_some()
            && let Some((suyo, resumen)) = self.pedir_cambios(rel, ac)?
            && canonico::resumen(&suyo) == resumen
        {
            d.escribir_texto(&chat, rel, &suyo)?;
            hecho.ahorrados += suyo.len() as i64;
            return Ok(Some(resumen));
        }
        // **Reanudable**: se pide desde lo que ya llego de esa misma version
        // en una vuelta cortada.
        if let Some(s) = suyo.filter(|s| {
            self.reanudable()
                && !es_texto(rel)
                && s.bytes >= crate::REANUDAR_DESDE
                && !s.resumen.is_empty()
        }) {
            let desde = d.ya_llegado(&chat, rel, &s.resumen, s.bytes);
            let cabecera = self.pedir(&Peticion {
                ruta: Some(rel.into()),
                desde_byte: desde,
                ..self.sobre("dame")
            })?;
            let desde_alli = cabecera.desde_byte;
            hecho.ahorrados += desde_alli;
            let canal = &mut self.canal;
            let mut roto = None;
            let entero =
                d.escribir_reanudable(&chat, rel, &s.resumen, s.bytes, desde_alli, &mut |w| {
                    recibir_trozos(canal, cabecera.bytes, w, avance)
                        .map(|r| r.is_some())
                        .map_err(|e| {
                            let t = e.to_string();
                            roto = Some(e);
                            io::Error::other(t)
                        })
                });
            if let Some(e) = roto {
                return Err(e);
            }
            return Ok(entero?.then(|| s.resumen.clone()));
        }
        let cabecera = self.pedir(&Peticion {
            ruta: Some(rel.into()),
            ..self.sobre("dame")
        })?;
        let canal = &mut self.canal;
        let mut roto = None;
        let mut llegado: Option<String> = None;
        let entero = d.escribir_archivo_de(&chat, rel, cabecera.bytes, &mut |s| {
            recibir_trozos(canal, cabecera.bytes, s, avance)
                .map(|r| {
                    let vale = r.is_some();
                    llegado = r;
                    vale
                })
                .map_err(|e| {
                    let t = e.to_string();
                    roto = Some(e);
                    io::Error::other(t)
                })
        });
        if let Some(e) = roto {
            return Err(e);
        }
        let entero = entero?;
        Ok(if !entero {
            None
        } else if let Some(sha) =
            llegado.filter(|_| disco::se_junta_al_llegar(rel) && !es_texto(rel))
        {
            // **Lo acordado es lo que llego, no lo juntado** (4-nov-2026,
            // `resumenAcordadoDe` de Android): si al escribirlo se junto con
            // lo de aqui (comentarios, urgencia, una leccion), el archivo de
            // ahora difiere de lo acordado, cuenta como cambiado aqui y lo
            // juntado vuelve al otro en la vuelta siguiente. Si no se junto
            // nada, es el mismo resumen que el del archivo.
            Some(sha)
        } else {
            Some(d.resumen_de_archivo(&chat, rel)?)
        })
    }

    /// Su version, reconstruida con lo acordado y los cambios que manda.
    fn pedir_cambios(&mut self, rel: &str, desde: &str) -> Resultado<Option<(String, String)>> {
        let Some(base) = self
            .disco
            .texto_base(&self.chat_de_la_vuelta.clone(), rel, desde)
        else {
            return Ok(None);
        };
        let r = self.pedir(&Peticion {
            ruta: Some(rel.into()),
            desde: Some(desde.into()),
            ..self.sobre("damecambios")
        })?;
        let Some(resumen) = r.resumen.filter(|_| !r.falta_base) else {
            return Ok(None);
        };
        let parche = match r.parche.as_deref() {
            Some(p) => Some(json(p)?),
            None => None,
        };
        match fusion::aplicar(Some(&json(&base)?), parche.as_ref()) {
            Ok(Some(j)) => Ok(Some((j.a_texto(), resumen))),
            _ => Ok(None),
        }
    }

    /// **Una leccion cambiada en los dos lados**: la suya a memoria, la union
    /// con la mia (`pindesk_lecciones::fusion::en_choque`) escrita aqui y
    /// mandada alli. Si alguna no se lee como leccion, se hace lo de
    /// cualquier archivo: gana la mas reciente (aqui, la suya: la mia sigue
    /// en la copia).
    fn fusionar_leccion(
        &mut self,
        rel: &str,
        suyo: Option<&ArchivoInfo>,
        acordado: Option<&str>,
        avance: &mut dyn FnMut(u64),
        hecho: &mut Hecho,
    ) -> Resultado<Option<String>> {
        let d = self.disco;
        let chat = self.chat_de_la_vuelta.clone();
        let Some(de_alli) = self.traer_entero(rel)? else {
            return Ok(None);
        };
        let aqui = std::fs::read_to_string(d.ruta(&chat, rel)).unwrap_or_default();
        let junta = pindesk_lecciones::fusion::en_choque(&aqui, &de_alli).unwrap_or(de_alli);
        d.escribir_texto(&chat, rel, &junta)?;
        self.mandar_archivo(rel, suyo, acordado, avance, hecho, None)
    }

    /// **La biblioteca de figuras cambiada en los dos**: se trae la suya, se
    /// junta con la de aqui ([fusion::biblioteca]) y la union va de vuelta,
    /// para que los dos queden iguales. Si alguna no se entiende, gana la
    /// tocada mas tarde, como cualquier archivo.
    fn fusionar_biblioteca(
        &mut self,
        rel: &str,
        suyo: Option<&ArchivoInfo>,
        acordado: Option<&str>,
        mio_mas_nuevo: bool,
        avance: &mut dyn FnMut(u64),
        hecho: &mut Hecho,
    ) -> Resultado<Option<String>> {
        let d = self.disco;
        let chat = self.chat_de_la_vuelta.clone();
        let Some(de_alli) = self.traer_entero(rel)? else {
            return Ok(None);
        };
        let aqui = std::fs::read_to_string(d.ruta(&chat, rel)).unwrap_or_default();
        let criterio = Criterio {
            mio_mas_nuevo,
            desfase: self.desfase,
        };
        let junta = match fusion::biblioteca(&aqui, &de_alli, &criterio) {
            Some(j) => j,
            None if mio_mas_nuevo => aqui,
            None => de_alli,
        };
        d.escribir_texto(&chat, rel, &junta)?;
        self.mandar_archivo(rel, suyo, acordado, avance, hecho, None)
    }

    /// Su version entera, a memoria.
    fn traer_entero(&mut self, rel: &str) -> Resultado<Option<String>> {
        let cabecera = self.pedir(&Peticion {
            ruta: Some(rel.into()),
            ..self.sobre("dame")
        })?;
        let mut bytes = Vec::new();
        if recibir_trozos(&mut self.canal, cabecera.bytes, &mut bytes, &mut |_| {})?.is_none() {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// **Un lienzo, tabla o croquis cambiado en los dos: se junta** con lo
    /// acordado y queda igual en los dos.
    fn fusionar_archivo(
        &mut self,
        rel: &str,
        mio: &ArchivoInfo,
        suyo: &ArchivoInfo,
        acordado: Option<&str>,
        cuenta: &mut Cuenta,
        hecho: &mut Hecho,
    ) -> Resultado<Option<String>> {
        let d = self.disco;
        let chat = self.chat_de_la_vuelta.clone();
        let por_cambios = match acordado {
            Some(a) => self.pedir_cambios(rel, a)?.map(|x| x.0),
            None => None,
        };
        let de_alli = match por_cambios {
            Some(t) => t,
            None => match self.traer_entero(rel)? {
                Some(t) => t,
                None => return Ok(None),
            },
        };
        let base = acordado
            .and_then(|a| d.texto_base(&chat, rel, a))
            .and_then(|t| Json::analizar(&t).ok());
        let aqui = d.texto_de(&chat, rel)?;
        let criterio = Criterio {
            mio_mas_nuevo: mio.tocado >= suyo.tocado - self.desfase,
            desfase: self.desfase,
        };
        let alli = json(&de_alli)?;
        let Some(junto) = fusion::json(
            base.as_ref(),
            Some(&json(&aqui)?),
            Some(&alli),
            &criterio,
            cuenta,
        ) else {
            return Ok(None);
        };
        let texto_junto = junto.a_texto();
        let resumen = canonico::resumen(&texto_junto);
        d.escribir_texto(&chat, rel, &texto_junto)?;
        let suyo_ahora = canonico::resumen(&de_alli);
        if resumen != suyo_ahora {
            let parche = fusion::diferencia(Some(&alli), Some(&junto))
                .map(|p| p.a_texto())
                .unwrap_or_else(|| "null".into());
            if !self.mandar_parche(rel, &suyo_ahora, &parche, &resumen)?
                && self
                    .mandar_archivo(rel, None, None, &mut |_| {}, hecho, None)?
                    .is_none()
            {
                return Ok(None);
            }
        }
        hecho.fusionados += 1;
        Ok(Some(resumen))
    }

    /// **Qué tiene el otro de un solo archivo**, sin mover nada.
    pub fn info_de(&mut self, chat: &str, rel: &str) -> Resultado<Option<ArchivoInfo>> {
        Ok(self
            .pedir(&Peticion::sobre("archivos", chat))?
            .archivos
            .into_iter()
            .find(|a| a.ruta == rel))
    }

    /// **Guarda lo acordado en los dos lados**, mirando otra vez como
    /// quedaron. Solo se apunta lo que de verdad esta igual en los dos; lo
    /// demas se queda con lo acordado antes.
    pub fn cerrar(&mut self, prep: &Preparado, ahora: i64) -> Resultado<()> {
        self.cerrar_con(prep, None, ahora)
    }

    /// [Sesion::cerrar] con lo que se acaba de mirar de sus archivos.
    ///
    /// **Si no hubo nada que juntar en sus mensajes, no se vuelve a
    /// preguntar** (27-dic-2026): cerrar pedia otra vez el inventario y los
    /// archivos que se tenian delante, y era la cuarta parte de la vuelta
    /// (11,5 s con 27 chats). No se pierde nada de lo que alguien toque
    /// mientras tanto: el cursor que se apunta, aqui y alli, es el de antes
    /// de mirar, y sale en la vuelta siguiente.
    pub fn cerrar_con(
        &mut self,
        prep: &Preparado,
        archivos: Option<&PreparadoArchivos>,
        ahora: i64,
    ) -> Resultado<()> {
        if prep.quieto {
            return Ok(());
        }
        let antes = self.medidas.pasar(Some(Fase::Cerrar));
        self.cerrar_ya(prep, archivos, ahora)?;
        self.medidas.pasar(antes);
        Ok(())
    }

    fn cerrar_ya(
        &mut self,
        prep: &Preparado,
        archivos: Option<&PreparadoArchivos>,
        ahora: i64,
    ) -> Resultado<()> {
        let d = self.disco;
        let chat = prep.chat.as_str();
        let otro = self.otro.id.clone();
        let antes = &prep.base;
        // El numero del diario **antes** de mirar como quedo esto: lo que se
        // escriba despues (el usuario, mientras tanto) queda por encima del
        // cursor y se vera la vuelta siguiente.
        let n_antes = diario::activo().then(|| d.diario().ultimo());
        let mis_apuntes = d.apuntes(chat)?;
        let mi_proyecto = d.proyecto_portatil(chat)?.map(|p| p.a_texto());
        let mismo_proyecto = match (&mi_proyecto, &prep.suyo_proyecto) {
            (Some(m), Some(s)) => canonico::de(m) == canonico::de(s),
            (None, None) => true,
            _ => false,
        };
        let sabido = prep
            .crudo
            .as_ref()
            .zip(archivos)
            .filter(|(k, _)| prep.pasos.is_empty() && mismo_proyecto && k.de_aqui == mis_apuntes);
        let n_antes = sabido.map_or(n_antes, |(k, _)| k.n);
        // **Por diferencias tambien al cerrar** ([`diferencias`]), con el
        // mismo cursor y la misma base que al preparar. En el segundo cierre
        // de un chat (el de despues de sus archivos) ya son otros.
        let c = prep.parcial.as_ref().filter(|c| {
            self.por_diferencias() && d.diario().cursores(&otro).chats.get(chat) == Some(c)
        });
        let (inv, parcial, mis_cambiados, lista_suya, mios) = if let Some((k, a)) = sabido {
            let mios = a.mios.iter().map(|(k, a)| (k.clone(), a.resumen.clone()));
            (
                k.inv.clone(),
                k.parcial.clone(),
                k.mis_cambiados.clone(),
                a.suyos_en_orden.clone(),
                mios.collect::<BTreeMap<String, String>>(),
            )
        } else {
            let mis_cambiados = c.and_then(|c| {
                let del_diario = d.cambiados_en_el_diario(chat, c.n);
                diferencias::cambiados(&mis_apuntes, antes, del_diario.as_ref())
            });
            let primera = match (c, &mis_cambiados) {
                (Some(c), Some(m)) => self.pedir_parcial(chat, c, m, &antes.sello())?,
                _ => None,
            };
            let (previa, parcial) = primera.map_or((None, None), |(r, p)| (Some(r), p));
            if c.is_some() && parcial.is_none() {
                self.medidas.huecos += 1;
            }
            let inv = match previa {
                Some(r) => r,
                None => self.pedir(&Peticion::sobre("inventario", chat))?,
            };
            let lista_suya = self
                .pedir(&Peticion {
                    entero: self.mirando_todo_de_verdad(),
                    ..Peticion::sobre("archivos", chat)
                })?
                .archivos;
            self.conocidos.clear();
            let mios: BTreeMap<String, String> = self
                .mis_archivos(chat)?
                .into_iter()
                .map(|(k, a)| (k, a.resumen))
                .collect();
            (inv, parcial, mis_cambiados, lista_suya, mios)
        };
        let suyos: BTreeMap<String, String> = lista_suya
            .iter()
            .map(|a| (a.ruta.clone(), a.resumen.clone()))
            .collect();
        // Lo acordado antes de los codigos iba por sena: lo que ya va por
        // codigo no se arrastra.
        let alias: HashSet<String> = mis_apuntes
            .iter()
            .chain(&inv.apuntes)
            .filter_map(|a| a.alias.clone())
            .chain(parcial.iter().flat_map(|p| p.alias.iter().cloned()))
            .collect();
        // Por diferencias solo se mira lo cambiado; lo demas es igual en los
        // dos lados y en la base.
        let cambiados: Option<BTreeSet<String>> = parcial.as_ref().map(|p| {
            mis_cambiados
                .iter()
                .flatten()
                .chain(&p.cambiados)
                .cloned()
                .collect()
        });
        let asociar = |l: &[Apunte]| -> BTreeMap<String, String> {
            l.iter()
                .map(|a| (a.sena.clone(), a.resumen.clone()))
                .collect()
        };
        let pasado = |tipo: &str, k: &str| self.pasados.get(&format!("{tipo}:{chat}:{k}")).cloned();
        let mensajes = diferencias::acordado(
            &antes.mensajes,
            &asociar(&mis_apuntes),
            &asociar(&inv.apuntes),
            cambiados.as_ref(),
            &alias,
            &|k| pasado("m", k),
        );
        let archivos = diferencias::acordado(
            &antes.archivos,
            &mios,
            &suyos,
            None,
            &HashSet::new(),
            &|k| pasado("f", k),
        );
        let proyecto = match (&mi_proyecto, &inv.proyecto) {
            (Some(m), Some(s)) if canonico::de(m) == canonico::de(s) => Some(m.clone()),
            _ => antes.proyecto.clone(),
        };
        let calculada = Base {
            mensajes,
            archivos,
            proyecto,
        };
        // **Si lo acordado no cambio, se manda tal cual estaba**, con su
        // orden y por tanto con su sello: asi un corte entre los dos cierres
        // (uno la guardo, el otro no) deja a los dos con lo mismo.
        let base = d
            .base(&otro, chat)
            .filter(|b| b.sello_fijo() == calculada.sello_fijo())
            .unwrap_or(calculada);
        // **¿Quedaron identicos?** Nada que traer ni que mandar, ni de
        // mensajes ni de archivos, y el mismo proyecto. Solo entonces vale
        // un cursor: desde aqui, mientras ninguno de los dos toque el chat,
        // la vuelta ni lo mira.
        let a_mirar: Vec<Apunte> = mis_apuntes
            .into_iter()
            .filter(|a| cambiados.as_ref().is_none_or(|c| c.contains(&a.sena)))
            .collect();
        let entero = self.identicos(
            &a_mirar,
            &inv,
            &mios,
            &suyos,
            &base,
            mi_proyecto.as_deref(),
            chat,
        );
        let su_cursor = self
            .pedir(&Peticion {
                base: Some(base.clone()),
                entero: entero && self.con_diario(),
                // Mi numero, para que si llama el tambien pueda ir por
                // diferencias.
                cursor: n_antes.filter(|_| entero && self.por_diferencias()),
                ..Peticion::sobre("base", chat)
            })?
            .cursor;
        d.guardar_objetos_de_base(chat, &base);
        d.guardar_base(&otro, chat, &base)?;
        // Ya esta en lo acordado: desde aqui manda eso.
        let suyos = [format!("m:{chat}:"), format!("f:{chat}:")];
        self.pasados
            .retain(|k, _| !suyos.iter().any(|s| k.starts_with(s)));
        d.apuntar_vez(&otro, ahora)?;
        if let Some(n) = n_antes {
            let cursor = entero.then(|| diario::Cursor {
                n,
                // Por diferencias no se tiene su inventario entero; su
                // huella solo se usa con quien no lleva diario.
                alli: if cambiados.is_some() {
                    String::new()
                } else {
                    diario::huella_de_inventario(&inv.apuntes, inv.proyecto.as_deref(), &lista_suya)
                },
                sello: base.sello(),
                suyo: su_cursor.filter(|_| self.por_diferencias()).unwrap_or(-1),
            });
            d.diario().poner_cursor(&otro, chat, cursor);
        }
        Ok(())
    }

    /// Si al cerrar los dos lados quedaron identicos en `chat`: el plan de
    /// mensajes con lo acordado sale vacio, el de archivos tambien (lo que
    /// una persona no puede ver no cuenta) y el proyecto es el mismo.
    #[allow(clippy::too_many_arguments)]
    fn identicos(
        &self,
        mis_apuntes: &[Apunte],
        inv: &Respuesta,
        mios: &BTreeMap<String, String>,
        suyos: &BTreeMap<String, String>,
        base: &Base,
        mi_proyecto: Option<&str>,
        chat: &str,
    ) -> bool {
        let acordado = base.mensajes.a_btree();
        if !diferencia::plan_con(mis_apuntes, &inv.apuntes, &acordado, &acordado, true).is_empty() {
            return false;
        }
        let como_apunte = |(r, h): (&String, &String)| Apunte {
            sena: r.clone(),
            creado: 0,
            tocado: 0,
            resumen: h.clone(),
            borrado: false,
            alias: None,
            ..Default::default()
        };
        let m: Vec<Apunte> = mios.iter().map(como_apunte).collect();
        let s: Vec<Apunte> = suyos.iter().map(como_apunte).collect();
        let archivos_iguales = diferencia::plan(&m, &s, &base.archivos.a_btree())
            .iter()
            .all(|p| !permitida(p.sena()) || self.vedado(chat, p.sena()));
        let proyecto_igual = match (mi_proyecto, inv.proyecto.as_deref()) {
            (None, None) => true,
            (Some(a), Some(b)) => canonico::de(a) == canonico::de(b),
            _ => false,
        };
        archivos_iguales && proyecto_igual
    }

    /// Se despide y deja libre el aparato. Se puede llamar mas de una vez.
    pub fn adios(&mut self) {
        if self.terminada {
            return;
        }
        self.terminada = true;
        if enviar(&mut self.canal, &Peticion::de("adios")).is_ok() {
            let _ = leer_respuesta(&mut self.canal);
        }
        soltar(self.disco);
    }

    /// Suelta el aparato sin despedirse, cuando la conexion ya se rompio.
    pub fn soltar(&mut self) {
        if self.terminada {
            return;
        }
        self.terminada = true;
        soltar(self.disco);
    }

    /// **Que esta vuelta ceda el paso** ([`turno`]): la automatica si; la
    /// pulsada a mano, no (es lo de por omision).
    pub fn ceder_el_paso(&mut self, si: bool) {
        self.cede = si;
    }

    /// **Un punto seguro de la vuelta** (entre chat y chat, entre archivo y
    /// archivo, `Sesion.cederSiToca`): si cede y hay un envio o una manual en
    /// marcha, se despide bien (lo pasado ya esta entero en los dos lados y
    /// el otro queda libre ya) y para con [`turno::CEDIDO`], que no es un
    /// fallo.
    pub fn ceder_si_toca(&mut self) -> Resultado<()> {
        // **«Detener»** ([`turno::detener`]): la manual tambien, y sin ser un
        // fallo (`SincroManual.DETENIDA`).
        if turno::detenida(self.empezo) {
            self.adios();
            return Err(ErrorSincro::Protocolo(turno::DETENIDA.into()));
        }
        if self.cede && turno::ahora().debe_ceder(turno::Turno::Automatica, ahora_de_verdad()) {
            self.adios();
            return Err(ErrorSincro::Protocolo(turno::CEDIDO.into()));
        }
        Ok(())
    }

    /// **Con galeria**: la vuelta pasa tambien la galeria de capturas de este
    /// aparato ([`Sesion::galeria`]), detras de los chats.
    pub fn con_galeria(&mut self, capturas: &'a dyn CapturasDelAparato) {
        self.capturas = Some(capturas);
    }

    /// Si esta vuelta lleva galeria.
    pub fn tiene_galeria(&self) -> bool {
        self.capturas.is_some()
    }

    /// El canal tal cual, para hablar a mano en las pruebas (los vectores
    /// de la guia de Android, §7.4 y §7.5).
    #[cfg(test)]
    pub(crate) fn canal_de_prueba(&mut self) -> &mut Canal<F> {
        &mut self.canal
    }

    /// Un `poncaptura` con el nombre que se quiera, para probar que el otro
    /// rechaza lo que no es un nombre sin descuadrar la conversacion.
    #[cfg(test)]
    pub(crate) fn poncaptura_de_prueba(
        &mut self,
        nombre: &str,
        fichero: &std::path::Path,
        _hecho: &mut Hecho,
    ) -> Resultado<Respuesta> {
        let sale = Salida::de_fichero(fichero)?;
        enviar(
            &mut self.canal,
            &Peticion {
                t: galeria::PON.into(),
                ruta: Some(nombre.into()),
                bytes: sale.largo,
                ..Default::default()
            },
        )?;
        sale.mandar(&mut self.canal, &mut |_| {})?;
        leer_respuesta(&mut self.canal)
    }

    /// **La galeria de capturas** (`Sesion.galeria`, ver `galeria`): se junta
    /// lo de los dos, cada uno se queda con las capturas vivas que le faltan
    /// y se tira lo quitado a mano en el otro. Devuelve `false` si el otro no
    /// sabe de galerias (un aparato de antes) o aqui no hay: entonces no se
    /// hace nada y la conversacion sigue sana. `avance` cuenta bytes, como
    /// los archivos de los chats.
    pub fn galeria(
        &mut self,
        hecho: &mut Hecho,
        ahora: i64,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<bool> {
        let Some(c) = self.capturas else {
            return Ok(false);
        };
        self.mandar(&Peticion::de(galeria::PETICION))?;
        let suya = leer_respuesta_sin_lanzar(&mut self.canal)?;
        // «No sé qué es»: un aparato de antes, o sin galeria.
        let (None, Some(sus_entradas)) = (suya.error, suya.galeria) else {
            return Ok(false);
        };
        let yo = self.disco.identidad()?.yo.id;
        let mia = galeria::poner_al_dia(c, &yo, ahora)?;
        let juntas = galeria::juntar(&mia.entradas, &galeria::entradas_de_texto(&sus_entradas)?);
        let mias = mia.tenia;
        let suyas: BTreeSet<String> = suya.tengo.into_iter().collect();
        // Primero lo acordado, alli y aqui: asi el otro sabe de cada captura
        // que le llega (su fecha, su tipo) y lo quitado a mano se va antes de
        // pasar nada.
        enviar(
            &mut self.canal,
            &Peticion {
                t: galeria::JUNTA.into(),
                parche: Some(galeria::entradas_a_texto(&juntas)),
                ..Default::default()
            },
        )?;
        leer_respuesta(&mut self.canal)?;
        hecho.capturas_tiradas += galeria::aplicar_juntas(c, &juntas, ahora)?;
        for e in galeria::que_traer(&juntas, &mias, &suyas, ahora) {
            enviar(
                &mut self.canal,
                &Peticion {
                    t: galeria::DAME.into(),
                    ruta: Some(e.nombre.clone()),
                    ..Default::default()
                },
            )?;
            let cabecera = leer_respuesta_sin_lanzar(&mut self.canal)?;
            if cabecera.error.is_some() {
                // Ya no la tiene: se quedara para otra vez.
                continue;
            }
            let entera = recibir_captura(&mut self.canal, c, &e, cabecera.bytes, avance)?;
            if entera {
                galeria::apuntar_que_llego(c, &e.nombre)?;
                hecho.capturas += 1;
            } else {
                hecho.saltados.push(e.nombre.clone());
            }
        }
        for e in galeria::que_mandar(&juntas, &mias, &suyas, ahora) {
            let Some(sale) = c.abrir(&e.nombre).and_then(|r| Salida::de_fichero(&r).ok()) else {
                continue;
            };
            enviar(
                &mut self.canal,
                &Peticion {
                    t: galeria::PON.into(),
                    ruta: Some(e.nombre.clone()),
                    bytes: sale.largo,
                    ..Default::default()
                },
            )?;
            let resumen = sale.mandar(&mut self.canal, avance)?;
            if leer_respuesta(&mut self.canal)?.saltado || resumen.is_none() {
                hecho.saltados.push(e.nombre.clone());
            } else {
                hecho.capturas += 1;
            }
        }
        c.avisar();
        Ok(true)
    }

    /// **Las figuras propias de «Mias»** (`Sesion.figuras`, Android
    /// 5-dic-2026, ver `figuras`): se junta el registro de los dos, cada uno
    /// quita lo borrado en el otro y se queda con las que le faltan.
    /// Devuelve `false` si el otro no sabe de figuras (un PinDesk de antes)
    /// o quien pregunta es una persona: entonces no se hace nada y la
    /// conversacion sigue sana.
    pub fn figuras(
        &mut self,
        hecho: &mut Hecho,
        ahora: i64,
        avance: &mut dyn FnMut(u64),
    ) -> Resultado<bool> {
        use crate::figuras;
        if self.acceso.is_some() {
            return Ok(false);
        }
        let raiz = self.disco.raiz();
        self.mandar(&Peticion::de(figuras::PETICION))?;
        let suya = leer_respuesta_sin_lanzar(&mut self.canal)?;
        // «No sé qué es»: un aparato de antes.
        let (None, Some(sus_entradas)) = (suya.error, suya.figuras) else {
            return Ok(false);
        };
        let mia = figuras::poner_al_dia(&raiz, ahora)?;
        let juntas = figuras::juntar(&mia.entradas, &figuras::entradas_de_texto(&sus_entradas));
        // Primero lo acordado, alli y aqui: lo borrado se va antes de pasar
        // nada.
        enviar(
            &mut self.canal,
            &Peticion {
                t: figuras::JUNTAS.into(),
                parche: Some(figuras::entradas_a_texto(&juntas)),
                ..Default::default()
            },
        )?;
        leer_respuesta(&mut self.canal)?;
        hecho.figuras_quitadas += figuras::aplicar_juntas(&raiz, &juntas)?;
        let mias: BTreeSet<String> = figuras::locales(&raiz).into_keys().collect();
        let suyas: BTreeSet<String> = suya
            .tengo
            .into_iter()
            .filter(|id| juntas.iter().any(|e| &e.id == id && e.viva()))
            .collect();
        for e in figuras::que_traer(&juntas, &mias) {
            enviar(
                &mut self.canal,
                &Peticion {
                    t: figuras::DAME.into(),
                    ruta: Some(e.id.clone()),
                    ..Default::default()
                },
            )?;
            let cabecera = leer_respuesta_sin_lanzar(&mut self.canal)?;
            if cabecera.error.is_some() {
                // El otro tampoco la tiene: llegara de un tercero.
                continue;
            }
            if recibir_figura(&mut self.canal, &raiz, &e, cabecera.bytes, avance)? {
                hecho.figuras += 1;
            } else {
                hecho.saltados.push(e.id.clone());
            }
        }
        for e in figuras::que_mandar(&juntas, &mias, &suyas) {
            let Some(sale) = figuras::abrir(&raiz, &e.id).and_then(|r| Salida::de_fichero(&r).ok())
            else {
                continue;
            };
            enviar(
                &mut self.canal,
                &Peticion {
                    t: figuras::PON.into(),
                    ruta: Some(e.id.clone()),
                    bytes: sale.largo,
                    ..Default::default()
                },
            )?;
            let resumen = sale.mandar(&mut self.canal, avance)?;
            if leer_respuesta(&mut self.canal)?.saltado || resumen.is_none() {
                hecho.saltados.push(e.id.clone());
            } else {
                hecho.figuras += 1;
            }
        }
        self.disco.avisar(disco::Cambio::Figuras);
        Ok(true)
    }

    /// El disco de este lado, para quien lleva la vuelta.
    pub fn disco(&self) -> &'a D {
        self.disco
    }

    /// **Una peticion cualquiera, tal cual**, con el error del otro dentro
    /// de la respuesta en vez de convertido en error aqui. Para probar que
    /// lo que el otro no conoce se contesta sin cortar la conversacion.
    pub fn pedir_sin_lanzar(&mut self, p: &Peticion) -> Resultado<Respuesta> {
        self.mandar(p)?;
        leer_respuesta_sin_lanzar(&mut self.canal)
    }

    /// `n` bytes que llegan en trozos sueltos, sin respuesta detras (la
    /// variante de pantalla). Para las pruebas.
    #[cfg(test)]
    pub(crate) fn recibir_bytes(&mut self, n: usize) -> Resultado<Vec<u8>> {
        let mut b = Vec::with_capacity(n);
        while b.len() < n {
            let (tipo, datos) = self.canal.recibir()?;
            if tipo != Tipo::Trozo {
                return Err(fallo("Se esperaba un trozo"));
            }
            b.extend_from_slice(&datos);
        }
        Ok(b)
    }
}

/// La hora de esta maquina en milisegundos (la de la verificacion entera,
/// que es de este aparato y no del reloj de la prueba).
pub(crate) fn ahora_de_verdad() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// `Sesion.traducir`: lo acordado antes del 15-sep-2026 se apunto con el
/// resumen de los bytes tal cual; si lo acordado es el crudo de un lado, se
/// cambia por su canonico.
fn traducir(
    acordado: &Mapa,
    mios: &HashMap<String, ArchivoInfo>,
    suyos: &HashMap<String, ArchivoInfo>,
) -> BTreeMap<String, String> {
    acordado
        .iter()
        .map(|(rel, r)| {
            let v = match (mios.get(rel), suyos.get(rel)) {
                (Some(m), _) if m.crudo == r => m.resumen.clone(),
                (_, Some(s)) if s.crudo == r => s.resumen.clone(),
                _ => r.to_string(),
            };
            (rel.to_string(), v)
        })
        .collect()
}

/// **Lo que oye quien responde, en las pruebas**: cada peticion que llega
/// (`t` y `chat`), en el hilo que la atiende. Para comprobar que una vuelta
/// pide exactamente lo de los vectores de la guia de Android (§7.2, §7.3).
#[cfg(test)]
pub(crate) mod oido {
    use std::cell::RefCell;

    thread_local! {
        static OIDO: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    pub fn escuchar() {
        OIDO.with(|o| *o.borrow_mut() = Some(Vec::new()));
    }

    pub fn lo_oido() -> Vec<String> {
        OIDO.with(|o| o.borrow_mut().take().unwrap_or_default())
    }

    pub(super) fn apuntar(p: &crate::mensajes::Peticion) {
        OIDO.with(|o| {
            if let Some(v) = o.borrow_mut().as_mut() {
                v.push(match &p.chat {
                    Some(c) => format!("{} {c}", p.t),
                    None => p.t.clone(),
                });
            }
        });
    }
}
