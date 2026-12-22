//! **Archivar chats en el PC** (12-dic-2026, puerto de
//! `archivados/ChatsArchivados.kt` de Android 0.286; el contenedor y la
//! sincronizacion, en `pindesk_sincro::archivados`).
//!
//! Archivar un chat lo mete **comprimido** en el contenedor unico
//! (`<datos>/archivados/chats-archivados.zip`) y lo **saca** de la lista
//! (`proyectos/indice.json`) y del disco (su carpeta `proyectos/<id>/`): como
//! todo lo que lista o busca lee esos dos sitios —la lista de chats, el
//! buscador y su seccion «Mensajes», «Archivos», el asistente, las tareas,
//! los recordatorios, los atajos—, nada lo ve, y el espacio de sus ficheros
//! se libera (queda solo lo comprimido). Desarchivar lo devuelve **tal
//! cual**: la misma ficha (nombre, codigos, foto, marcas) y la carpeta byte a
//! byte (mensajes, adjuntos, fotos, lienzos, tareas…).
//!
//! En el contenedor, cada chat lleva (ver `pindesk_sincro::archivados`):
//!
//! - `mensajes.jsonl` y `proyecto.json` en su forma portatil (la que veria
//!   el movil), para verlo en solo lectura y contestar a la sincronizacion;
//! - `archivos/proyectos/<id>/…`: **la carpeta entera**, con el tamano y el
//!   SHA-256 de cada fichero en el indice;
//! - `ficha.json`: su fila de la lista.
//!
//! **Sin perder nada**, como en el movil:
//!
//! 1. Se apunta la operacion (`archivados/operacion.json`).
//! 2. El contenedor nuevo (lo que habia + lo nuevo) se escribe en un
//!    temporal, se baja al disco y se relee entero (CRC, indice, tamano y
//!    SHA-256 de cada fichero).
//! 3. Sustituye al de antes de un golpe.
//! 4. Solo entonces sale la ficha de la lista y se borran los ficheros
//!    **identicos** a lo guardado (uno cambiado mientras tanto se queda).
//!
//! Desarchivar, al reves: primero los ficheros (cada uno a un temporal,
//! comprobado su SHA-256), luego la ficha y al final se quita del contenedor.
//! Si se corta en cualquier punto, [`repasar`] (al abrir el chat y antes de
//! cada operacion) lo termina o lo deshace.
//!
//! **No se archivan**: «Mensajes guardados» (la conversacion general), el
//! asistente, «Enviados», los chats compartidos con otras personas y los
//! guardados en una carpeta elegida por el usuario (borrar su carpeta seria
//! tocar algo suyo fuera de PinDesk).

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_sincro::archivados::{
    self as arc, ArchivoGuardado, ChatArchivado, FICHA, IndiceDeArchivados, Nuevo, Operacion, Paso,
};
use pindesk_sincro::canonico::Json;
use pindesk_sincro::disco::Disco;
use pindesk_sincro::kotlin;

use crate::almacen::{self, Ficha, Indice};
use crate::vista::{self, DiscoPc};

/// Por que no se archiva un chat (`ChatsArchivados.Motivo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    /// «Mensajes guardados»: la conversacion general.
    General,
    /// «Enviados»: es solo de este aparato y caduca solo.
    Local,
    /// El asistente: el PC deja ahi sus automatizaciones.
    Asistente,
    /// Compartido con otras personas: su sincronizacion no sabe de esto.
    Compartido,
    /// Guardado en una carpeta elegida por el usuario.
    EnOtraCarpeta,
    YaArchivado,
    NoExiste,
    /// En el contenedor pero sin su ficha (no lo archivo este PC).
    Ajeno,
    /// Se escribio en el mientras se archivaba: lo guardado ya no es lo que
    /// hay, y se queda donde estaba.
    Cambio,
}

/// Lo hecho y lo que no, con su motivo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resultado {
    /// Los ids de ficha hechos.
    pub hechos: Vec<String>,
    pub saltados: Vec<(String, Motivo)>,
}

/// Una operacion a la vez en todo el proceso: archivar y desarchivar tocan
/// el mismo contenedor.
static CERROJO: Mutex<()> = Mutex::new(());

fn cerrojo() -> std::sync::MutexGuard<'static, ()> {
    CERROJO.lock().unwrap_or_else(|e| e.into_inner())
}

/// **El archivador de una carpeta de datos.** `fallar_en` es solo para las
/// pruebas: falla al llegar a ese paso.
pub struct Archivador {
    pub raiz: PathBuf,
    pub fallar_en: Option<Paso>,
}

/// Un chat archivado tal como se ensena en «Archivados».
#[derive(Debug, Clone, PartialEq)]
pub struct Archivado {
    pub chat: ChatArchivado,
    /// Su fila de la lista de antes (sin ella, no lo archivo este PC).
    pub ficha: Option<Ficha>,
}

impl Archivado {
    /// El id de ficha con que se desarchiva (o el de chat si no hay ficha).
    pub fn id(&self) -> String {
        self.ficha
            .as_ref()
            .map_or_else(|| self.chat.id.clone(), |f| f.id.clone())
    }
}

/// **Lo archivado**, lo ultimo archivado primero.
pub fn lista(raiz: &Path) -> Vec<Archivado> {
    let indice = arc::leer_indice(raiz);
    let mut v: Vec<Archivado> = indice
        .chats
        .into_iter()
        .map(|c| Archivado {
            ficha: ficha_de(raiz, &c),
            chat: c,
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.chat.archivado));
    v
}

/// Cuantos chats hay archivados (la fila «Archivados · N»).
pub fn cuantos(raiz: &Path) -> usize {
    arc::leer_indice(raiz).chats.len()
}

fn ficha_de(raiz: &Path, c: &ChatArchivado) -> Option<Ficha> {
    let b = arc::leer_entrada(raiz, c, FICHA).ok()??;
    serde_json::from_slice(&b).ok()
}

/// Lo que se ve de un mensaje archivado en solo lectura.
#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    pub cuando: i64,
    pub texto: String,
    /// El nombre de su adjunto, si lleva.
    pub adjunto: Option<String>,
}

/// **Los mensajes de un chat archivado**, para verlos en solo lectura: su
/// texto y el nombre de su adjunto, en orden.
pub fn mensajes(raiz: &Path, chat: &str) -> Vec<Linea> {
    let mut v: Vec<Linea> = arc::mensajes(raiz, chat)
        .iter()
        .map(|m| Linea {
            cuando: kotlin::numero(m, "cuando").unwrap_or(0),
            texto: kotlin::cadena(m, "texto").unwrap_or_default().to_string(),
            adjunto: ["nombreArchivo", "archivo", "ruta", "imagen"]
                .iter()
                .find_map(|k| kotlin::cadena(m, k))
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.rsplit(['/', '\\']).next().unwrap_or(s).to_string()),
        })
        .collect();
    v.sort_by_key(|l| l.cuando);
    v
}

/// Los chats compartidos con otras personas (no otro aparato mio).
fn compartidos(raiz: &Path) -> BTreeSet<String> {
    pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz)
        .leer()
        .into_iter()
        .filter(|c| pindesk_sincro::compartidos::nombres_dentro(c).len() > 1)
        .map(|c| c.chat)
        .collect()
}

/// **Por que no se puede archivar la ficha `f`**, o nada si se puede.
pub fn motivo_para_no(raiz: &Path, f: &Ficha) -> Option<Motivo> {
    let chat = vista::chat_de_ficha(raiz, &f.id).unwrap_or_else(|| f.id.clone());
    motivo_con(raiz, f, &chat, &compartidos(raiz))
}

fn motivo_con(
    raiz: &Path,
    f: &Ficha,
    chat: &str,
    compartidos: &BTreeSet<String>,
) -> Option<Motivo> {
    let carpeta = almacen::carpeta(raiz, &f.id);
    if f.es_guardados() || chat == pindesk_sincro::disco::GENERAL {
        Some(Motivo::General)
    } else if crate::enviados::es_enviados(f) || pindesk_sincro::turno::es_local(Some(chat)) {
        Some(Motivo::Local)
    } else if f.es_asistente() {
        Some(Motivo::Asistente)
    } else if compartidos.contains(chat) {
        Some(Motivo::Compartido)
    } else if f.ubicacion.is_some() || pindesk_sistema::union::es_union(&carpeta) {
        Some(Motivo::EnOtraCarpeta)
    } else if arc::ids(raiz).contains(chat) {
        Some(Motivo::YaArchivado)
    } else {
        None
    }
}

/// Un `id` de ficha que es un nombre de carpeta normal (como en
/// `almacen::borrar_proyectos`).
fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Todos los ficheros de `dir`, con su ruta relativa a `raiz` con `/`.
fn ficheros(raiz: &Path, dir: &Path, salida: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let Ok(lista) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for e in lista {
        let e = e?;
        let tipo = e.file_type()?;
        let p = e.path();
        if tipo.is_dir() {
            ficheros(raiz, &p, salida)?;
        } else if tipo.is_file()
            && let Ok(rel) = p.strip_prefix(raiz)
        {
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            salida.push((rel, p));
        }
    }
    Ok(())
}

/// Si el cuaderno de la ficha `f` ya no es el que se guardo en `c`: alguien
/// escribio mientras se archivaba, y sacarlo de la lista seria perderlo.
fn escrito_despues(raiz: &Path, c: &ChatArchivado, f: &Ficha) -> bool {
    let guardados = almacen::carpeta(raiz, &f.id).join("guardados.jsonl");
    let rel = format!("proyectos/{}/guardados.jsonl", f.id);
    match c.archivos.iter().find(|a| a.ruta == rel) {
        // Si ya no esta, se corto a medio borrar: se acaba.
        Some(a) => guardados.is_file() && sha256(&guardados).map_or(true, |s| s != a.sha256),
        None => guardados.is_file(),
    }
}

fn sha256(f: &Path) -> io::Result<String> {
    pindesk_sincro::disco::sha256_de(&mut std::fs::File::open(f)?)
}

/// Una ruta del contenedor que vuelve dentro de `proyectos/` y sin salirse.
fn destino_seguro(raiz: &Path, ruta: &str) -> Option<PathBuf> {
    let partes: Vec<&str> = ruta.split('/').collect();
    let buena = partes.first() == Some(&"proyectos")
        && partes.len() >= 3
        && partes
            .iter()
            .all(|p| !p.is_empty() && *p != "." && *p != ".." && !p.contains(['\\', ':']));
    buena.then(|| partes.iter().fold(raiz.to_path_buf(), |r, p| r.join(p)))
}

impl Archivador {
    pub fn nuevo(raiz: &Path) -> Archivador {
        Archivador {
            raiz: raiz.to_path_buf(),
            fallar_en: None,
        }
    }

    fn falla(&self, p: Paso) -> io::Result<()> {
        arc::falla(self.fallar_en, p)
    }

    /// **Archiva las fichas `ids`**: las mete en el contenedor (con lo que
    /// ya hubiera) y las saca de la lista y del disco.
    pub fn archivar(&self, ids: &[String], ahora: i64) -> io::Result<Resultado> {
        let _g = cerrojo();
        self.repasar_sin_cerrojo()?;
        let raiz = &self.raiz;
        let indice = Indice::leer_si_esta(raiz)?;
        let comp = compartidos(raiz);
        let d = DiscoPc::nuevo(raiz);
        let mut r = Resultado::default();
        let mut nuevos: Vec<(Nuevo, String)> = Vec::new();
        let mut vistos = BTreeSet::new();
        for id in ids {
            if !vistos.insert(id.clone()) {
                continue;
            }
            let Some(f) = indice.buscar(id).filter(|_| id_valido(id)) else {
                r.saltados.push((id.clone(), Motivo::NoExiste));
                continue;
            };
            let chat = vista::leer_chat_de_ficha(raiz, id)?.unwrap_or_else(|| id.clone());
            if let Some(m) = motivo_con(raiz, f, &chat, &comp) {
                r.saltados.push((id.clone(), m));
                continue;
            }
            nuevos.push((self.preparar(&d, f, &chat, ahora)?, id.clone()));
        }
        if nuevos.is_empty() {
            return Ok(r);
        }
        let chats: Vec<String> = nuevos.iter().map(|(n, _)| n.chat.id.clone()).collect();
        // (Mesa v3) Lo que enlaza una fila no se va con el chat: antes de
        // tocar nada, una copia en la carpeta de su base. Si no se puede, no
        // se archiva.
        vista::dejar_todo_lo_que_usan_otros(&d, &chats)?;
        arc::apuntar_operacion(
            raiz,
            &Operacion {
                tipo: Operacion::ARCHIVAR.into(),
                chats,
            },
        )?;
        // 2 y 3: el contenedor nuevo, comprobado, en su sitio.
        let mut nuevo = arc::indice_seguro(raiz)?;
        nuevo
            .chats
            .extend(nuevos.iter().map(|(n, _)| n.chat.clone()));
        let solo: Vec<Nuevo> = nuevos
            .into_iter()
            .map(|(n, id)| {
                r.hechos.push(id);
                n
            })
            .collect();
        if let Err(e) = arc::escribir(raiz, &nuevo, &solo, self.fallar_en) {
            // Nada cambio: lo de antes sigue en su sitio.
            arc::borrar_operacion(raiz);
            return Err(e);
        }
        self.falla(Paso::TrasSustituir)?;
        // 4: fuera de la lista y del disco.
        let dentro: Vec<ChatArchivado> = solo.into_iter().map(|n| n.chat).collect();
        for id in self.quitar_de_los_almacenes(&dentro)? {
            r.hechos.retain(|h| *h != id);
            r.saltados.push((id, Motivo::Cambio));
        }
        arc::borrar_operacion(raiz);
        Ok(r)
    }

    /// Lo que entra en el contenedor de la ficha `f` (chat `chat`).
    fn preparar(&self, d: &DiscoPc, f: &Ficha, chat: &str, ahora: i64) -> io::Result<Nuevo> {
        let raiz = &self.raiz;
        // Un chat que no se puede leer no se archiva vacio.
        let mensajes = d.mensajes(chat)?;
        let proyecto = d.proyecto_portatil(chat)?;
        let mut fs = Vec::new();
        ficheros(raiz, &almacen::carpeta(raiz, &f.id), &mut fs)?;
        fs.sort();
        let mut archivos = Vec::new();
        let mut origen = Vec::new();
        for (rel, p) in fs {
            let bytes = std::fs::metadata(&p)?.len() as i64;
            archivos.push(ArchivoGuardado {
                ruta: rel,
                bytes,
                sha256: sha256(&p)?,
                propio: true,
            });
            origen.push(p);
        }
        let ultimo = mensajes
            .iter()
            .filter_map(|m| kotlin::numero(m, "cuando"))
            .max()
            .unwrap_or(f.tocado);
        let c = ChatArchivado {
            id: chat.to_string(),
            nombre: f.nombre.clone(),
            archivado: ahora,
            mensajes: mensajes.len() as i64,
            ultimo,
            con_proyecto: proyecto.is_some(),
            archivos,
            apuntes: d.apuntes(chat)?,
            inventario: d.archivos(chat, &HashMap::new())?,
            proyecto_portatil: proyecto.as_ref().map(Json::a_texto),
            clave: arc::clave_de(chat, ahora),
        };
        Ok(Nuevo {
            chat: c,
            mensajes,
            proyecto,
            extras: vec![(
                FICHA.to_string(),
                serde_json::to_vec_pretty(f).map_err(io::Error::other)?,
            )],
            origen,
        })
    }

    /// Saca de la lista las fichas de `chats` y borra sus ficheros
    /// identicos a lo guardado. Los que cambiaron desde que se guardaron se
    /// quedan (y salen del contenedor): devuelve los ids de sus fichas.
    fn quitar_de_los_almacenes(&self, chats: &[ChatArchivado]) -> io::Result<Vec<String>> {
        let raiz = &self.raiz;
        let con_ficha: Vec<(&ChatArchivado, Ficha)> = chats
            .iter()
            .filter_map(|c| Some((c, ficha_de(raiz, c)?)))
            .collect();
        // Otra vez, justo antes de borrar: al acabar un archivar que se corto
        // puede haber filas nuevas. Los que aun estan en la lista; de los que
        // ya no, la copia se dejo antes de sacarlos.
        let d = DiscoPc::nuevo(raiz);
        let hay: BTreeSet<String> = d.leer_mapa()?.into_iter().map(|(c, _)| c).collect();
        let aun: Vec<String> = chats
            .iter()
            .map(|c| c.id.clone())
            .filter(|c| hay.contains(c))
            .collect();
        vista::dejar_todo_lo_que_usan_otros(&d, &aun)?;
        let cambiados: BTreeSet<String> = Indice::cambiar(raiz, |i| {
            let cambiados: BTreeSet<String> = con_ficha
                .iter()
                .filter(|(c, f)| i.buscar(&f.id).is_some() && escrito_despues(raiz, c, f))
                .map(|(_, f)| f.id.clone())
                .collect();
            i.proyectos.retain(|f| {
                cambiados.contains(&f.id) || !con_ficha.iter().any(|(_, x)| x.id == f.id)
            });
            Ok(cambiados)
        })?;
        if !cambiados.is_empty() {
            let fuera = con_ficha
                .iter()
                .filter(|(_, f)| cambiados.contains(&f.id))
                .map(|(c, _)| c.id.clone())
                .collect();
            arc::quitar(raiz, &fuera)?;
        }
        let con_ficha: Vec<(&ChatArchivado, Ficha)> = con_ficha
            .into_iter()
            .filter(|(_, f)| !cambiados.contains(&f.id))
            .collect();
        // Y lo que se enlazo mientras se copiaba: sus ficheros siguen aqui.
        // Si no se puede, no se borra ninguno y `repasar` lo vuelve a
        // intentar.
        let vienen: Vec<(String, PathBuf)> = con_ficha
            .iter()
            .map(|(c, f)| (c.id.clone(), almacen::carpeta(raiz, &f.id)))
            .collect();
        vista::dejar_lo_de(&d, &vienen)?;
        let mut borrados = 0;
        for (c, _) in &con_ficha {
            for a in c.archivos.iter().filter(|a| a.propio) {
                let Some(f) = destino_seguro(raiz, &a.ruta) else {
                    continue;
                };
                let igual = std::fs::metadata(&f).is_ok_and(|m| m.len() as i64 == a.bytes)
                    && sha256(&f).is_ok_and(|s| s == a.sha256);
                if igual && std::fs::remove_file(&f).is_ok() {
                    borrados += 1;
                    if borrados == 1 {
                        self.falla(Paso::AMedioBorrar)?;
                    }
                }
            }
        }
        for (_, f) in &con_ficha {
            quitar_carpetas_vacias(&almacen::carpeta(raiz, &f.id));
        }
        Ok(cambiados.into_iter().collect())
    }

    /// **Devuelve las fichas (o chats) `ids` a su sitio**, tal como estaban.
    pub fn desarchivar(&self, ids: &[String]) -> io::Result<Resultado> {
        let _g = cerrojo();
        self.repasar_sin_cerrojo()?;
        let raiz = &self.raiz;
        let hay = lista(raiz);
        let mut r = Resultado::default();
        let mut van: Vec<String> = Vec::new();
        for id in ids {
            match hay.iter().find(|a| a.id() == *id || a.chat.id == *id) {
                None => r.saltados.push((id.clone(), Motivo::NoExiste)),
                Some(a) if a.ficha.is_none() => r.saltados.push((id.clone(), Motivo::Ajeno)),
                Some(a) if !van.contains(&a.chat.id) => {
                    van.push(a.chat.id.clone());
                    r.hechos.push(id.clone());
                }
                Some(_) => {}
            }
        }
        if van.is_empty() {
            return Ok(r);
        }
        arc::apuntar_operacion(
            raiz,
            &Operacion {
                tipo: Operacion::DESARCHIVAR.into(),
                chats: van.clone(),
            },
        )?;
        self.devolver(&van)?;
        self.falla(Paso::TrasDevolver)?;
        arc::quitar(raiz, &van.into_iter().collect())?;
        arc::borrar_operacion(raiz);
        Ok(r)
    }

    /// Devuelve `chats` del contenedor a su sitio sin quitarlos de el. Lo
    /// que ya esta no se toca.
    fn devolver(&self, chats: &[String]) -> io::Result<()> {
        let raiz = &self.raiz;
        let indice: IndiceDeArchivados = arc::indice_seguro(raiz)?;
        for id in chats {
            let Some(c) = indice.chats.iter().find(|c| c.id == *id) else {
                continue;
            };
            let Some(f) = ficha_de(raiz, c) else {
                continue;
            };
            // Los ficheros primero, comprobados: asi la ficha que vuelve ya
            // los encuentra.
            for a in &c.archivos {
                let destino = destino_seguro(raiz, &a.ruta).ok_or_else(|| {
                    io::Error::other(format!("Ruta que no vuelve a su sitio: {}", a.ruta))
                })?;
                arc::devolver_archivo(raiz, c, a, &destino)?;
            }
            Indice::cambiar(raiz, |i| {
                if i.buscar(&f.id).is_none() {
                    i.proyectos.push(f);
                }
                Ok(())
            })?;
            // Lo que se dejo con las bases mientras estaba archivado sobra:
            // las filas lo ven otra vez aqui.
            // Si no se puede, solo ocupa sitio.
            let _ = vista::quitar_copias_repetidas(&DiscoPc::nuevo(raiz), id);
        }
        Ok(())
    }

    /// **Termina una operacion que se corto** (`repasar`). Sin nada a
    /// medias no hace nada. Archivar cortado antes de sustituir el
    /// contenedor se deshace (todo seguia en su sitio); despues, se acaba.
    /// Desarchivar cortado se acaba.
    pub fn repasar(&self) -> io::Result<()> {
        let _g = cerrojo();
        self.repasar_sin_cerrojo()
    }

    fn repasar_sin_cerrojo(&self) -> io::Result<()> {
        let raiz = &self.raiz;
        arc::tirar_temporal(raiz);
        let Some(op) = arc::leer_operacion(raiz) else {
            return Ok(());
        };
        let dentro = arc::indice_seguro(raiz)?;
        let en: Vec<ChatArchivado> = dentro
            .chats
            .into_iter()
            .filter(|c| op.chats.contains(&c.id))
            .collect();
        let sin_fallos = Archivador::nuevo(raiz);
        if op.tipo == Operacion::ARCHIVAR {
            sin_fallos.quitar_de_los_almacenes(&en)?;
        } else if op.tipo == Operacion::DESARCHIVAR && !en.is_empty() {
            let van: Vec<String> = en.iter().map(|c| c.id.clone()).collect();
            sin_fallos.devolver(&van)?;
            arc::quitar(raiz, &van.into_iter().collect())?;
        }
        arc::borrar_operacion(raiz);
        Ok(())
    }
}

/// Quita `dir` y sus carpetas de dentro si se quedaron vacias.
fn quitar_carpetas_vacias(dir: &Path) {
    if let Ok(lista) = std::fs::read_dir(dir) {
        for e in lista.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                quitar_carpetas_vacias(&e.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
#[path = "chats_archivados/pruebas.rs"]
mod pruebas;
