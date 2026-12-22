//! Copias de seguridad de un chat antes de que nada lo pise.
//!
//! Puerto de `Copias.hacer` de `sincro/Copias.kt`: antes de sincronizar se
//! guarda como estaba el proyecto, sus mensajes y sus archivos, cada archivo
//! una vez por su contenido. Si nada cambio desde la ultima copia no se hace
//! otra, y se quedan las [POR_PROYECTO] mas nuevas. Viven en `copias/`, fuera
//! de lo que viaja: son de este aparato.
//!
//! **Volver a una copia no borra lo nuevo**: se ponen otra vez el proyecto,
//! los archivos y los mensajes de entonces, y lo que se escribio despues y no
//! estaba en la copia se queda. Y antes de volver se hace otra copia, asi que
//! volver tambien se deshace. Los ficheros llevan el mismo formato que en el
//! movil.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::canonico::Json;
use crate::disco::{Cambio, Disco, escribir_atomico, limpio};
use crate::kotlin;

pub const CARPETA: &str = "copias";
pub const POR_PROYECTO: usize = 30;
/// Lo que pase de esto **no se copia**, como en el movil: treinta copias de
/// un PDF de trescientos megas llenarian el disco.
///
/// Dicho sin adornos, porque es una renuncia y no una optimizacion: **de un
/// fichero asi no se puede volver atras**. La copia apunta su ruta en
/// `sin_copiar` para que la pantalla de copias lo diga, y la razon por la que
/// se aguanta es que nadie los reescribe: el PDF de un proyecto se guarda una
/// vez y lo que se dibuja encima va en otro fichero. Si algun dia algo los
/// pisara, esto tendria que cambiar antes.
pub const TOPE_POR_ARCHIVO: u64 = 40 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Copia {
    pub id: String,
    pub chat: String,
    pub cuando: i64,
    pub motivo: String,
    pub nombre: String,
    pub hojas: usize,
    pub proyecto: Option<String>,
    pub mensajes: Vec<String>,
    pub archivos: std::collections::BTreeMap<String, String>,
    pub sin_copiar: Vec<String>,
}

fn raiz<D: Disco + ?Sized>(d: &D) -> PathBuf {
    d.raiz().join(CARPETA)
}

fn carpeta_de<D: Disco + ?Sized>(d: &D, chat: &str) -> PathBuf {
    raiz(d).join("proyectos").join(limpio(chat))
}

/// Las copias de un chat, la mas nueva primero.
pub fn lista<D: Disco + ?Sized>(d: &D, chat: &str) -> Vec<Copia> {
    let mut v: Vec<Copia> = std::fs::read_dir(carpeta_de(d, chat))
        .map(|l| {
            l.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|t| serde_json::from_str(&t).ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|c| std::cmp::Reverse(c.cuando));
    v
}

/// Los archivos de las copias de `chat`, la mas nueva primero, **sin
/// abrirlos** (sincro rapida): el nombre es la hora en que se hizo (y `-1`,
/// `-2`… si hubo varias en el mismo milisegundo). Abrir las treinta para mirar
/// la ultima eran treinta chats enteros en cada vuelta.
fn archivos_de<D: Disco + ?Sized>(d: &D, chat: &str) -> Vec<PathBuf> {
    let mut v: Vec<((i64, u32), PathBuf)> = std::fs::read_dir(carpeta_de(d, chat))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let n = n.strip_suffix(".json")?;
            let (hora, vez) = n.split_once('-').unwrap_or((n, "0"));
            Some((
                (hora.parse().unwrap_or(0), vez.parse().unwrap_or(0)),
                e.path(),
            ))
        })
        .collect();
    v.sort_by_key(|(k, _)| std::cmp::Reverse(*k));
    v.into_iter().map(|(_, p)| p).collect()
}

fn leer(f: &Path) -> Option<Copia> {
    serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()
}

/// La ultima copia de `chat` que se puede leer.
fn ultima<D: Disco + ?Sized>(d: &D, chat: &str) -> Option<Copia> {
    archivos_de(d, chat).iter().find_map(|f| leer(f))
}

/// Las copias de todos los chats, la mas nueva primero (`Copias.todas`).
pub fn todas<D: Disco + ?Sized>(d: &D) -> Vec<Copia> {
    let mut v = Vec::new();
    if let Ok(l) = std::fs::read_dir(raiz(d).join("proyectos")) {
        for e in l.flatten().filter(|e| e.path().is_dir()) {
            v.extend(
                std::fs::read_dir(e.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|f| f.file_name().to_string_lossy().ends_with(".json"))
                    .filter_map(|f| std::fs::read_to_string(f.path()).ok())
                    .filter_map(|t| serde_json::from_str::<Copia>(&t).ok()),
            );
        }
    }
    v.sort_by_key(|c| std::cmp::Reverse(c.cuando));
    v
}

/// Hace la copia. `Ok(false)` si no habia nada o era igual que la ultima.
pub fn hacer<D: Disco + ?Sized>(d: &D, chat: &str, motivo: &str, ahora: i64) -> io::Result<bool> {
    hacer_con(d, chat, motivo, ahora, &[], false)
}

/// [hacer] en la verificacion entera: se vuelve a leer lo que lleve un dia
/// sin comprobarse ([`crate::resumenes`]).
pub fn hacer_verificando<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    motivo: &str,
    ahora: i64,
) -> io::Result<bool> {
    hacer_con(d, chat, motivo, ahora, &[], true)
}

/// **Hace la copia mirando el diario primero** (27-oct-2026, `Copias.hacer`
/// con `conDiario` de Android): si el chat no se ha tocado desde la ultima
/// vez que se miro aqui, la ultima copia sigue valiendo y **no se relee
/// nada** (antes se leia el chat y se resumian todos sus archivos para
/// acabar viendo que era igual). Lo mirado se apunta en `copias/diario.tsv`:
/// `chat`, libro y numero del diario. Solo desde la sincronizacion, que ha
/// barrido el diario justo antes.
pub fn hacer_si_cambio<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    motivo: &str,
    ahora: i64,
) -> io::Result<bool> {
    if crate::diario::activo() && sigue_igual(d, chat) {
        return Ok(false);
    }
    let diario = d.diario();
    let n = diario.ultimo();
    let hecho = hacer(d, chat, motivo, ahora)?;
    apuntar_mirado(d, chat, &diario.libro(), n);
    Ok(hecho)
}

fn archivo_de_mirados<D: Disco + ?Sized>(d: &D) -> PathBuf {
    raiz(d).join("diario.tsv")
}

/// El chat no ha cambiado desde que se miro aqui por ultima vez.
fn sigue_igual<D: Disco + ?Sized>(d: &D, chat: &str) -> bool {
    let Ok(texto) = std::fs::read_to_string(archivo_de_mirados(d)) else {
        return false;
    };
    let Some(l) = texto.lines().rfind(|l| l.split('\t').next() == Some(chat)) else {
        return false;
    };
    let p: Vec<&str> = l.split('\t').collect();
    let (Some(libro), Some(Ok(n))) = (p.get(1), p.get(2).map(|x| x.parse::<i64>())) else {
        return false;
    };
    let v = d.vista_del_diario(n);
    *libro == v.libro && n >= v.piso && n <= v.ultimo && !v.cambio(chat, n)
}

fn apuntar_mirado<D: Disco + ?Sized>(d: &D, chat: &str, libro: &str, n: i64) {
    let f = archivo_de_mirados(d);
    let mut lineas: Vec<String> = std::fs::read_to_string(&f)
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty() && l.split('\t').next() != Some(chat))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    lineas.push(format!("{chat}\t{libro}\t{n}"));
    let _ = escribir_atomico(&f, (lineas.join("\n") + "\n").as_bytes());
}

/// Lo mismo, guardando ademas los ficheros de `ademas` aunque ya no sean del
/// chat: al volver a una copia se van a escribir encima, y sin esto no habria
/// como deshacerlo.
fn hacer_con<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    motivo: &str,
    ahora: i64,
    ademas: &[String],
    verificar: bool,
) -> io::Result<bool> {
    // «Enviados» no lleva copias de seguridad (`Copias` de Android): no es
    // de ninguna vuelta y caduca solo.
    // Ni lo archivado (Android 0.286): ya esta entero en su contenedor.
    if crate::turno::es_local(Some(chat)) || d.archivado(chat) {
        return Ok(false);
    }
    let p = d.proyecto_portatil(chat)?;
    let mensajes: Vec<String> = d.mensajes(chat)?.iter().map(|m| m.a_texto()).collect();
    if p.is_none() && mensajes.is_empty() {
        return Ok(false);
    }
    let objetos = raiz(d).join("objetos");
    std::fs::create_dir_all(&objetos)?;
    let mut archivos = std::collections::BTreeMap::new();
    let mut grandes = Vec::new();
    let mut rutas: Vec<String> = d.alcance(chat)?.into_iter().map(|(rel, _)| rel).collect();
    for extra in ademas {
        if !rutas.contains(extra) {
            rutas.push(extra.clone());
        }
    }
    let recordados = d.resumenes();
    for rel in rutas {
        let f = d.ruta(chat, &rel);
        let Ok(meta) = std::fs::metadata(&f) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > TOPE_POR_ARCHIVO {
            grandes.push(rel);
            continue;
        }
        // Los bytes, recordados: lo de texto, lo pequeno y lo recien escrito
        // se leen siempre. Lo que se guarda va por lo que se leyo de verdad.
        let mut resumen = recordados.resumen(&rel, &f, verificar)?;
        if !objetos.join(&resumen).exists() {
            let bytes = std::fs::read(&f)?;
            resumen = crate::canonico::sha256_hex(&bytes);
            let destino = objetos.join(&resumen);
            if !destino.exists() {
                escribir_atomico(&destino, &bytes)?;
            }
        }
        archivos.insert(rel, resumen);
    }
    let copia = Copia {
        id: ahora.to_string(),
        chat: chat.into(),
        cuando: ahora,
        motivo: motivo.into(),
        nombre: p
            .as_ref()
            .and_then(|p| kotlin::cadena(p, "nombre"))
            .unwrap_or("Conversación")
            .into(),
        hojas: p
            .as_ref()
            .and_then(|p| {
                p.como_objeto()?
                    .obtener("hojas")?
                    .como_lista()
                    .map(<[_]>::len)
            })
            .unwrap_or(0),
        proyecto: p.as_ref().map(|p| p.a_texto()),
        mensajes,
        archivos,
        sin_copiar: grandes,
    };
    recordados.guardar(true);
    if let Some(u) = ultima(d, chat)
        && u.proyecto == copia.proyecto
        && u.mensajes == copia.mensajes
        && u.archivos == copia.archivos
    {
        return Ok(false);
    }
    let carpeta = carpeta_de(d, chat);
    std::fs::create_dir_all(&carpeta)?;
    let mut nombre = format!("{}.json", copia.id);
    let mut n = 1;
    while carpeta.join(&nombre).exists() {
        nombre = format!("{}-{n}.json", copia.id);
        n += 1;
    }
    let puesta = Copia {
        id: nombre.trim_end_matches(".json").into(),
        ..copia
    };
    escribir_atomico(
        &carpeta.join(&nombre),
        serde_json::to_string(&puesta)
            .map_err(io::Error::other)?
            .as_bytes(),
    )?;
    podar(d, chat);
    Ok(true)
}

/// **Vuelve a la copia** (`Copias.restaurar` del movil).
///
/// Antes guarda como esta ahora, asi que volver tambien se deshace. Despues
/// pone en su sitio los archivos de la copia, devuelve los mensajes que
/// falten y deja el proyecto como estaba **conservando al final los lienzos
/// que se anadieron despues**: volver a una copia no es borrar.
pub fn restaurar<D: Disco + ?Sized>(d: &D, c: &Copia, ahora: i64) -> io::Result<()> {
    restaurar_contando(d, c, ahora).map(|_| ())
}

/// [restaurar], diciendo cuantos mensajes de la copia **no** volvieron por
/// estar borrados a proposito (Android 0.245, `Copias.sinDevolver`).
///
/// **Restaurar no resucita lo borrado a proposito**: si el proyecto sigue
/// vivo, los mensajes que se borraron despues de la copia (tienen su marca)
/// no vuelven; siguen en la papelera, de donde se restauran uno a uno. Si lo
/// que se recupera es un proyecto borrado entero (tiene lapida), vuelve todo
/// con `devuelto`, y la lapida queda apuntada como no cumplida.
pub fn restaurar_contando<D: Disco + ?Sized>(d: &D, c: &Copia, ahora: i64) -> io::Result<usize> {
    // Un chat archivado no vuelve desde una copia: se desarchiva (Android
    // 0.286, `Copias.restaurar`).
    if d.archivado(&c.chat) {
        return Err(io::Error::other(crate::archivados::NO_VIAJA));
    }
    let extra: Vec<String> = c.archivos.keys().cloned().collect();
    hacer_con(
        d,
        &c.chat,
        &motivo_de_vuelta(&c.motivo),
        ahora,
        &extra,
        false,
    )?;
    let lapida = d.lapidas().into_iter().find(|l| l.chat == c.chat);
    let borrados: HashSet<String> = if lapida.is_some() {
        HashSet::new()
    } else {
        d.marcas()
            .into_iter()
            .filter(|m| m.chat == c.chat)
            .filter_map(|m| m.uid)
            .collect()
    };
    let mensajes: Vec<Json> = c
        .mensajes
        .iter()
        .filter_map(|t| crate::kotlin::mensaje_de_texto(t))
        .collect();
    let vuelven: Vec<&Json> = mensajes
        .iter()
        .filter(|m| !borrados.contains(&crate::kotlin::unico(m)))
        .collect();
    let sin_devolver = mensajes.len() - vuelven.len();
    let adjuntos_de_borrados: HashSet<&str> = mensajes
        .iter()
        .filter(|m| borrados.contains(&crate::kotlin::unico(m)))
        .filter_map(|m| crate::kotlin::cadena(m, "ruta"))
        .filter_map(|r| r.strip_prefix(crate::disco::PORTATIL))
        .collect();
    let objetos = raiz(d).join("objetos");
    for (rel, resumen) in &c.archivos {
        if adjuntos_de_borrados.contains(rel.as_str()) {
            continue;
        }
        let origen = objetos.join(resumen);
        if !origen.is_file() {
            // El objeto se recogio (ninguna copia lo senalaba ya). Lo que
            // esta en disco se queda como esta: mejor eso que vaciarlo.
            continue;
        }
        let destino = d.ruta(&c.chat, rel);
        if let Some(p) = destino.parent() {
            std::fs::create_dir_all(p)?;
        }
        // Por un temporal y `reemplazar`: el fichero que habia no deja de
        // existir mientras se escribe el de la copia.
        let tmp = crate::disco::con_sufijo(&destino, ".restaurando");
        std::fs::copy(&origen, &tmp)?;
        crate::disco::reemplazar(&tmp, &destino)?;
    }
    // Los mensajes de entonces vuelven; los de despues siguen donde estan,
    // porque `aplicar_mensajes` pone y cambia, pero sin `borrar` no quita.
    let poner: Vec<String> =
        if mensajes.len() == c.mensajes.len() && sin_devolver == 0 && lapida.is_none() {
            c.mensajes.clone()
        } else {
            vuelven
                .iter()
                .map(|m| {
                    if lapida.is_some() {
                        crate::borrados::con_devuelto(m, ahora).a_texto()
                    } else {
                        m.a_texto()
                    }
                })
                .collect()
        };
    d.aplicar_mensajes(&c.chat, &poner, &[], ahora)?;
    if let Some(l) = &lapida {
        // El proyecto estaba borrado y deja de estarlo: la lapida no se
        // cumple, y los demas la levantan.
        crate::borrados::anotar_conservado(d, l);
        d.quitar_lapida(&c.chat)?;
    }
    if let Some(texto) = &c.proyecto
        && let Ok(de_entonces) = Json::analizar(texto)
    {
        d.guardar_proyecto(&con_las_hojas_de_despues(
            de_entonces,
            d.proyecto_portatil(&c.chat)?,
            ahora,
        ))?;
    }
    d.avisar(Cambio::Archivos);
    Ok(sin_devolver)
}

/// «Antes de volver a la copia de antes de sincronizar con Tableta».
fn motivo_de_vuelta(motivo: &str) -> String {
    let mut cs = motivo.chars();
    let minuscula = match cs.next() {
        Some(c) => c.to_lowercase().collect::<String>() + cs.as_str(),
        None => String::new(),
    };
    format!("Antes de volver a la copia de {minuscula}")
}

/// El proyecto de la copia con las hojas que se anadieron despues pegadas al
/// final: volver atras no puede llevarse por delante lo que se hizo luego.
fn con_las_hojas_de_despues(de_entonces: Json, ahora_p: Option<Json>, ahora: i64) -> Json {
    let mut puesto = de_entonces;
    let suyas: Vec<Json> = puesto
        .como_objeto()
        .and_then(|o| o.obtener("hojas"))
        .and_then(Json::como_lista)
        .map(<[Json]>::to_vec)
        .unwrap_or_default();
    let ids: HashSet<String> = suyas
        .iter()
        .filter_map(|h| kotlin::cadena(h, "id").map(str::to_string))
        .collect();
    let despues: Vec<Json> = ahora_p
        .as_ref()
        .and_then(|p| p.como_objeto()?.obtener("hojas")?.como_lista())
        .map(|l| {
            l.iter()
                .filter(|h| !kotlin::cadena(h, "id").is_some_and(|i| ids.contains(i)))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let mut todas = suyas;
    todas.extend(despues);
    kotlin::poner(&mut puesto, "hojas", Json::Lista(todas));
    kotlin::poner(&mut puesto, "tocado", Json::numero(ahora));
    puesto
}

/// Sin leerla entera: empieza y acaba como un JSON.
fn parece_entera(f: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let leer = || -> io::Result<[u8; 2]> {
        let mut a = std::fs::File::open(f)?;
        let mut b = [0u8; 2];
        a.read_exact(&mut b[..1])?;
        a.seek(SeekFrom::End(-1))?;
        a.read_exact(&mut b[1..])?;
        Ok(b)
    };
    leer().is_ok_and(|b| &b == b"{}")
}

/// Deja las [POR_PROYECTO] copias enteras mas nuevas de `chat` (una ilegible
/// no ocupa el sitio de una buena) y tira los objetos que solo nombraban las
/// que se van. Se busca por el texto de las que quedan: lo que nombre una que
/// ya no se deja leer tambien se queda.
fn podar<D: Disco + ?Sized>(d: &D, chat: &str) {
    let todas = archivos_de(d, chat);
    let Some((corte, _)) = todas
        .iter()
        .enumerate()
        .filter(|(_, f)| parece_entera(f))
        .nth(POR_PROYECTO - 1)
    else {
        return;
    };
    let (quedan, sobran) = todas.split_at(corte + 1);
    if sobran.is_empty() {
        return;
    }
    let mut se_van: HashSet<String> = HashSet::new();
    let mut ilegible = false;
    for f in sobran {
        match leer(f) {
            Some(c) => se_van.extend(c.archivos.into_values()),
            None => ilegible = true,
        }
        let _ = std::fs::remove_file(f);
    }
    let objetos = raiz(d).join("objetos");
    if ilegible {
        // De una ilegible no se sabe que nombraba: se mira todo.
        se_van = std::fs::read_dir(&objetos)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
    }
    // Primero las del mismo chat: casi siempre lo sigue nombrando otra.
    let mut mirar: Vec<PathBuf> = quedan.to_vec();
    let Ok(chats) = std::fs::read_dir(raiz(d).join("proyectos")) else {
        return;
    };
    for c in chats {
        let Ok(c) = c.map(|c| c.path()) else {
            return;
        };
        if !c.is_dir() {
            continue;
        }
        let Ok(l) = std::fs::read_dir(&c) else {
            return;
        };
        for f in l {
            let Ok(f) = f else {
                return;
            };
            if f.file_name().to_string_lossy().ends_with(".json") {
                mirar.push(f.path());
            }
        }
    }
    for f in mirar {
        if se_van.is_empty() {
            return;
        }
        // Si una no se puede leer, no se sabe: no se tira nada.
        let Ok(b) = std::fs::read(&f) else {
            return;
        };
        crate::disco::quitar_nombrados(&mut se_van, &String::from_utf8_lossy(&b));
    }
    for r in se_van {
        let _ = std::fs::remove_file(objetos.join(r));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::disco_android::DiscoAndroid;
    use crate::disco_android::prueba::presentar;
    use serde_json::json;

    /// Un «aparato» con su carpeta, como en `de_verdad`.
    struct Aparato {
        dir: PathBuf,
        d: DiscoAndroid,
    }

    impl Drop for Aparato {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn montar(etiqueta: &str) -> Aparato {
        let dir =
            std::env::temp_dir().join(format!("pixpin-copias-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = DiscoAndroid::nuevo(dir.join("files"), "tel");
        presentar(&d, "id-tel", "Teléfono");
        Aparato { dir, d }
    }

    /// Un proyecto con sus hojas, sus lienzos en disco y un mensaje.
    fn poner(a: &Aparato, hojas: &[(&str, &str)], texto: &str) {
        let hs: Vec<serde_json::Value> = hojas
            .iter()
            .map(|(id, dibujo)| json!({"id": id, "nombre": id, "dibujo": dibujo, "uid": null}))
            .collect();
        a.d.escribir_proyectos(&[Json::de_valor(&json!({
            "id": "p1", "nombre": "Tesis", "hojas": hs, "tocado": 10,
        }))])
        .unwrap();
        for (_, dibujo) in hojas {
            let ruta = a.d.ruta("p1", &format!("pins/draw/{dibujo}.excalidraw.gz"));
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(&ruta, texto.as_bytes()).unwrap();
        }
    }

    fn mensaje(a: &Aparato, id: &str, texto: &str, cuando: i64) {
        a.d.anadir_mensaje(&Json::de_valor(&json!({
            "id": id, "cuando": cuando, "clase": "NOTA", "texto": texto,
            "proyecto": "p1", "numero": cuando, "letra": "a",
        })))
        .unwrap();
    }

    fn hojas_de(a: &Aparato) -> Vec<String> {
        a.d.proyecto_portatil("p1")
            .unwrap()
            .and_then(|p| {
                p.como_objeto()?
                    .obtener("hojas")?
                    .como_lista()
                    .map(<[Json]>::to_vec)
            })
            .unwrap_or_default()
            .iter()
            .filter_map(|h| kotlin::cadena(h, "id").map(str::to_string))
            .collect()
    }

    #[test]
    fn volver_a_una_copia_devuelve_el_lienzo_pisado_y_no_se_lleva_lo_de_despues() {
        // Es el caso de «Tesis», entero: se copia, luego algo pisa un lienzo
        // y quita otro, y volver atras tiene que devolver lo pisado sin
        // borrar el lienzo y el mensaje que se anadieron despues.
        let a = montar("volver");
        poner(&a, &[("h1", "d1"), ("h2", "d2")], "lo bueno");
        mensaje(&a, "m1", "el de antes", 100);
        assert!(hacer(&a.d, "p1", "Antes de sincronizar con Tableta", 1_000).unwrap());
        let copia = lista(&a.d, "p1").remove(0);

        // Y ahora lo de siempre: un envio pisa `d1`, se lleva `h2` por
        // delante y se anade una hoja nueva y un mensaje nuevo.
        poner(&a, &[("h1", "d1"), ("h3", "d3")], "lo pisado");
        mensaje(&a, "m2", "el de despues", 200);

        restaurar(&a.d, &copia, 2_000).unwrap();

        assert_eq!(
            std::fs::read_to_string(a.d.ruta("p1", "pins/draw/d1.excalidraw.gz")).unwrap(),
            "lo bueno",
            "el lienzo pisado vuelve a ser el de la copia"
        );
        let hs = hojas_de(&a);
        assert!(
            hs.contains(&"h2".to_string()),
            "la hoja que se perdio vuelve: {hs:?}"
        );
        assert!(
            hs.contains(&"h3".to_string()),
            "y la de despues se queda: volver no es borrar ({hs:?})"
        );
        let textos: Vec<String> =
            a.d.mensajes("p1")
                .unwrap()
                .iter()
                .filter_map(|m| kotlin::cadena(m, "texto").map(str::to_string))
                .collect();
        assert!(textos.contains(&"el de antes".to_string()), "{textos:?}");
        assert!(
            textos.contains(&"el de despues".to_string()),
            "los mensajes de despues no se borran: {textos:?}"
        );
    }

    #[test]
    fn volver_atras_tambien_se_deshace() {
        // Antes de volver se guarda como estaba: si la vuelta no era lo que
        // se queria, se vuelve de la vuelta.
        let a = montar("deshacer");
        poner(&a, &[("h1", "d1")], "version uno");
        mensaje(&a, "m1", "uno", 100);
        assert!(hacer(&a.d, "p1", "Antes de sincronizar con Tableta", 1_000).unwrap());
        let primera = lista(&a.d, "p1").remove(0);

        poner(&a, &[("h1", "d1")], "version dos");
        restaurar(&a.d, &primera, 2_000).unwrap();
        let despues = lista(&a.d, "p1");
        assert_eq!(despues.len(), 2, "volver dejo su propia copia");
        assert!(
            despues[0]
                .motivo
                .starts_with("Antes de volver a la copia de antes de sincronizar"),
            "{:?}",
            despues[0].motivo
        );

        restaurar(&a.d, &despues[0].clone(), 3_000).unwrap();
        assert_eq!(
            std::fs::read_to_string(a.d.ruta("p1", "pins/draw/d1.excalidraw.gz")).unwrap(),
            "version dos",
            "deshacer la vuelta devuelve lo que habia antes de volver"
        );
    }

    #[test]
    fn una_copia_de_un_chat_vacio_no_se_hace_y_dos_iguales_seguidas_tampoco() {
        // Casos negativos: sin nada que copiar no hay copia, y sincronizar
        // cinco veces seguidas no llena la lista de copias identicas.
        let a = montar("vacia");
        assert!(!hacer(&a.d, "p1", "Antes de nada", 1_000).unwrap());
        poner(&a, &[("h1", "d1")], "algo");
        assert!(hacer(&a.d, "p1", "Antes de sincronizar", 1_100).unwrap());
        assert!(
            !hacer(&a.d, "p1", "Antes de sincronizar", 1_200).unwrap(),
            "nada cambio: la de antes ya sirve"
        );
        assert_eq!(lista(&a.d, "p1").len(), 1);
    }

    #[test]
    fn todas_junta_las_de_todos_los_chats_con_la_mas_nueva_delante() {
        let a = montar("todas");
        poner(&a, &[("h1", "d1")], "algo");
        mensaje(&a, "m1", "uno", 100);
        assert!(hacer(&a.d, "p1", "Antes de sincronizar", 1_100).unwrap());
        a.d.anadir_mensaje(&Json::de_valor(&json!({
            "id": "g1", "cuando": 50, "clase": "NOTA", "texto": "general", "numero": 1, "letra": "a",
        })))
        .unwrap();
        assert!(hacer(&a.d, crate::disco::GENERAL, "Antes de recibir", 1_500).unwrap());
        let t = todas(&a.d);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].cuando, 1_500, "la mas nueva primero");
    }

    #[test]
    fn una_copia_ilegible_no_ocupa_el_sitio_de_una_buena() {
        let a = montar("ilegibles");
        poner(&a, &[("h1", "d1")], "uno");
        for i in 1..=POR_PROYECTO as i64 + 1 {
            mensaje(&a, &format!("m{i}"), &format!("nota {i}"), i);
            assert!(hacer(&a.d, "p1", "Antes de sincronizar", i * 1_000).unwrap());
        }
        let antes = archivos_de(&a.d, "p1");
        assert_eq!(antes.len(), POR_PROYECTO);
        // Se estropean la mas nueva y otra de en medio.
        for i in [0, 12] {
            std::fs::write(&antes[i], r#"{"id":"x","cha"#).unwrap();
        }
        for i in 40..42 {
            mensaje(&a, &format!("m{i}"), &format!("nota {i}"), i);
            assert!(hacer(&a.d, "p1", "Antes de sincronizar", i * 1_000).unwrap());
        }
        let quedan = archivos_de(&a.d, "p1");
        let buenas = quedan.iter().filter(|f| leer(f).is_some()).count();
        assert_eq!(buenas, POR_PROYECTO, "las buenas, todas las que caben");
        // Y lo que nombran sigue entero.
        for c in lista(&a.d, "p1") {
            for r in c.archivos.values() {
                assert!(raiz(&a.d).join("objetos").join(r).is_file());
            }
        }
    }
}
