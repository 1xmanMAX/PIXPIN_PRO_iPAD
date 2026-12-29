//! Todo lo que la sincronizacion lee y escribe del disco de un aparato.
//!
//! Puerto de `sincro/Disco.kt` partido en dos: lo que depende de como guarda
//! cada aparato sus chats, su proyecto y sus archivos va en las funciones
//! que cada uno pone (el movil lo tiene todo en `files/`, el PC en una
//! carpeta por proyecto: ver `pindesk-proyecto::vista`); lo que es igual en
//! los dos —las marcas de borrado, las lapidas, lo acordado, los objetos, la
//! cache de resumenes, las copias— va aqui en metodos por defecto, escrito
//! una sola vez para que no pueda salir distinto en un lado.
//!
//! Todo lo que cruza este trait esta **en forma portatil**: las rutas son
//! las de Android relativas a `files` (`pins/draw/d1.excalidraw.gz`), los
//! mensajes y el proyecto son el JSON que viaja, ya normalizado al esquema de
//! Kotlin (ver `kotlin`), y los textos llevan `pixpin:files/` donde el
//! aparato tenia una ruta suya.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::base::{Base, Mapa};
use crate::canonico::{self, Json};
use crate::diario::{self, Diario};
use crate::diferencia::{Apunte, MARCA_VIEJA};
use crate::kotlin;
use crate::mensajes::{Aparato, ArchivoInfo, Chat, LapidaDeChat};

/// La conversacion general (`Disco.GENERAL`): la que no es de ningun proyecto.
pub const GENERAL: &str = "general";
/// Como se llama en la lista del movil.
pub const NOMBRE_GENERAL: &str = "Conversación general";
/// El resumen de un mensaje borrado.
pub const BORRADO: &str = "borrado";
/// Por encima de esto el resumen de un archivo **de texto** se recuerda por
/// tamano y fecha (sin su `crudo`, que pide leerlo). Los binarios se
/// recuerdan todos (8-nov-2026): con la nube, cada vuelta volvia a medir
/// cada foto de menos de 4 MB de cada chat, y en un portatil viejo eso se
/// nota. El resumen de un binario es el de sus bytes, el mismo que su
/// `crudo`.
pub const UMBRAL_DE_CACHE: u64 = 4 * 1024 * 1024;
/// Las carpetas de PinDesk donde se puede escribir lo que llega.
pub const CARPETAS: [&str; 7] = [
    "guardados/",
    "pins/",
    "proyectos/",
    "tablas/",
    "croquis3d/",
    "notas/",
    "voz/",
];
/// Lo que llega a medias de un archivo grande (27-oct-2026): ver
/// [escribir_reanudable].
pub const PARCIAL: &str = ".parcial";
/// Lo llegado a medias de hace mas de esto se tira.
pub const DIAS_DE_PARCIAL: i64 = 7;
/// Lo que se deja libre siempre al recibir: un disco lleno del todo no
/// arranca bien.
pub const MARGEN_DE_ESPACIO: u64 = 16 << 20;
/// El prefijo con que viajan las rutas de un aparato (`Rutas.PORTATIL`).
pub const PORTATIL: &str = "pixpin:files/";

/// Lo que hay que recargar despues de escribir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cambio {
    Mensajes,
    Proyectos,
    Archivos,
    Identidad,
    /// Las figuras propias de «Mias» (`crate::figuras`).
    Figuras,
}

/// `Identidad` de Android: este aparato, el codigo del grupo y los miembros.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identidad {
    pub yo: Aparato,
    pub codigo: Option<String>,
    pub miembros: Vec<Aparato>,
    /// **Los aparatos que se quitaron del grupo** (dic-2026, Android
    /// `Identidad.bajas`): viajan en cada saludo para que todos los olviden.
    /// Ver [`crate::quitar_aparatos`].
    pub bajas: Vec<crate::mensajes::Baja>,
}

/// La marca que deja un mensaje borrado (`Marca`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marca {
    pub chat: String,
    /// El codigo de chat que tenia (`47·K7Q2` o `47a`).
    pub sena: String,
    pub cuando: i64,
    /// Su codigo unico. Nulo en las de antes de los codigos.
    pub uid: Option<String>,
    /// **Quien lo borro** (Android 0.245, `crate::borrados`): el id del
    /// aparato y su nombre de entonces, para decir «Borrado en Tableta».
    /// Nulos en las marcas de antes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aparato: Option<String>,
    #[serde(rename = "deNombre", skip_serializing_if = "Option::is_none")]
    pub de_nombre: Option<String>,
    /// **El testigo: el resumen de lo que se borro** (`kotlin::resumen_de`).
    /// Con el se sabe, sin nada acordado y sin mirar ninguna hora, si lo que
    /// otro aparato tiene vivo es lo mismo que se borro (entonces se borra)
    /// u otra cosa (se cambio despues: se queda, con su aviso).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visto: Option<String>,
    /// «Borrar para siempre»: ya no esta en la papelera de quien lo borro, y
    /// sale de las demas.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fin: bool,
}

/// Lo que escribe un aparato cuando le llega un archivo: `llenar` escribe y
/// dice si lo escrito vale.
pub type Llenar<'a> = &'a mut dyn FnMut(&mut dyn Write) -> io::Result<bool>;

/// Lo que cada aparato pone.
pub trait Disco {
    /// La carpeta de datos (`files` en el movil). Tambien es la llave de
    /// «ocupado»: una sincronizacion a la vez por carpeta.
    fn raiz(&self) -> PathBuf;

    /// Donde vive lo de sincronizar: `files/sincro`.
    fn sincro(&self) -> PathBuf {
        self.raiz().join("sincro")
    }

    fn identidad(&self) -> io::Result<Identidad>;
    fn guardar_identidad(&self, i: &Identidad) -> io::Result<()>;

    /// Avisa a la aplicacion de que algo cambio en disco.
    fn avisar(&self, _c: Cambio) {}

    /// La conversacion general y una por proyecto.
    fn chats(&self) -> io::Result<Vec<Chat>>;

    /// Los mensajes de un chat, portatiles y normalizados, en el orden en que
    /// estan. Lo que no se pueda leer no sale.
    fn mensajes(&self, chat: &str) -> io::Result<Vec<Json>>;

    /// Los mensajes con el resumen SHA que ya tenga guardado el almacen
    /// (S4: la columna `sha` de SQLite), o `None` para calcularlo. Lo de
    /// serie no tiene ninguno.
    fn mensajes_con_resumen(&self, chat: &str) -> io::Result<Vec<(Json, Option<String>)>> {
        Ok(self
            .mensajes(chat)?
            .into_iter()
            .map(|m| (m, None))
            .collect())
    }

    /// `Disco.aplicarMensajes`: `poner` en JSON portatil; lo que ya hubiera
    /// con ese codigo unico se sustituye conservando el recordatorio, que es
    /// de este aparato. `borrar` son codigos unicos y dejan marca.
    fn aplicar_mensajes(
        &self,
        chat: &str,
        poner: &[String],
        borrar: &[String],
        ahora: i64,
    ) -> io::Result<()>;

    /// `Disco.sellar`: los codigos que le falten a lo guardado.
    fn sellar(&self) -> io::Result<()>;

    /// `Disco.adoptarDocumentos`: meter dentro lo que un proyecto tenga
    /// fuera de la carpeta. En el PC no hace falta: todo vive dentro.
    fn adoptar_documentos(&self) -> io::Result<()> {
        Ok(())
    }

    /// `Disco.borrarChat`: copia, marcas de todos sus mensajes, fuera de la
    /// lista y lapida.
    fn borrar_chat(&self, chat: &str, motivo: &str, cuando: i64, aparato: &str) -> io::Result<()>;

    /// El proyecto de un chat, portatil y normalizado.
    fn proyecto_portatil(&self, chat: &str) -> io::Result<Option<Json>>;

    /// `Disco.guardarProyecto` con `Proyectos.actualizada`.
    fn guardar_proyecto(&self, p: &Json) -> io::Result<()>;

    /// `Disco.alcance`: que archivos (rutas portatiles que existen) son de un
    /// chat, y con que se nombran. Igual en todos los aparatos: sale de los
    /// mensajes y del proyecto portatiles.
    fn alcance(&self, chat: &str) -> io::Result<Vec<(String, String)>> {
        alcance_de(self, chat)
    }

    /// Donde esta en este aparato el archivo portatil `rel` de `chat`.
    fn ruta(&self, chat: &str, rel: &str) -> PathBuf;

    /// Un texto guardado, a su forma portatil (`Rutas.aPortatil`).
    fn a_portatil(&self, chat: &str, rel: &str, texto: String) -> String;

    /// Un texto que llega, a como se guarda aqui (`Rutas.aLocal`).
    fn a_local(&self, chat: &str, texto: String) -> String;

    /// **Lo anotado sobre los adjuntos de `chat` que hay en disco**
    /// (`AnotacionesDelAdjunto.porUid`), en rutas portatiles
    /// (`pins/draw/anot-<uid>…`). Por defecto, lo que haya en la carpeta
    /// donde este aparato pone `pins/draw/` (la del movil); un aparato que
    /// reparte esa carpeta en dos (el PC: los dibujos en `lienzos/`) lo dice.
    fn anotado(&self, chat: &str) -> Vec<String> {
        let dir = self.ruta(chat, &crate::anotado::rel("x", ".marcas"));
        let Some(dir) = dir.parent() else {
            return Vec::new();
        };
        let Ok(l) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut salida: Vec<String> = l
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| crate::anotado::uid_del_nombre(n).is_some())
            .map(|n| format!("{}/{n}", crate::anotado::CARPETA))
            .collect();
        salida.sort();
        salida
    }

    /// **Lo que se va junto a la papelera** (Android 0.246): de cada `id` de
    /// `idos` (portatiles), el codigo unico del contenedor con que se fue
    /// (una clase, un cuaderno). Por defecto, nada: cada uno por su lado.
    fn grupos_para_la_papelera(&self, _idos: &[Json]) -> HashMap<String, String> {
        HashMap::new()
    }

    /// Borra lo anotado sobre el mensaje `uid` de `chat` (`todoDe(...).delete()`):
    /// sin su mensaje ya no viaja ni se abre.
    fn borrar_anotado(&self, chat: &str, uid: &str) {
        self.borrar_anotado_salvo(chat, uid, &HashSet::new());
    }

    /// [`Disco::borrar_anotado`] dejando lo que sigue enlazado
    /// ([`crate::enlazados::protegidas`]).
    fn borrar_anotado_salvo(&self, chat: &str, uid: &str, salvo: &HashSet<String>) {
        for rel in self.anotado(chat) {
            let nombre = rel.rsplit('/').next().unwrap_or_default();
            if crate::anotado::uid_del_nombre(nombre) == Some(uid) && !salvo.contains(&rel) {
                let _ = std::fs::remove_file(self.ruta(chat, &rel));
            }
        }
    }

    // ------------------------------------------------ el diario de cambios

    /// **El diario de cambios** de este aparato (27-oct-2026): ver `diario`.
    /// Todo lo que la sincronizacion escribe aqui se apunta.
    fn diario(&self) -> Diario {
        Diario::de(&self.raiz())
    }

    // ------------------------------------------- lo que enlaza la Mesa

    /// **Las filas de todas las bases de datos** (Mesa v3,
    /// [`crate::enlazados`]). Un fallo al leer sube: quien iba a destruir
    /// algo no destruye nada.
    fn filas_de_mesa(&self) -> io::Result<Vec<crate::enlazados::FilaDeMesa>> {
        crate::enlazados::filas_por_mensajes(self)
    }

    /// De cada mensaje de `chat`, por su codigo, su adjunto como viaja.
    fn adjuntos_por_uid(
        &self,
        chat: &str,
    ) -> io::Result<std::sync::Arc<HashMap<String, Option<String>>>> {
        Ok(std::sync::Arc::new(adjuntos_por_uid_de(
            &self.mensajes(chat)?,
        )))
    }

    /// En que chat esta cada mensaje, con su adjunto. Los de `primero` ganan.
    fn donde_estan(&self, primero: &str) -> HashMap<String, (String, Option<String>)> {
        let mut salida = HashMap::new();
        let otros = self.chats().unwrap_or_default().into_iter().map(|c| c.id);
        for c in std::iter::once(primero.to_string()).chain(otros) {
            if let Ok(l) = self.adjuntos_por_uid(&c) {
                for (u, r) in l.iter() {
                    salida
                        .entry(u.clone())
                        .or_insert_with(|| (c.clone(), r.clone()));
                }
            }
        }
        salida
    }

    /// Lo anotado, por el codigo de aquello sobre lo que se anoto, este en
    /// el chat que este: en cual y su ruta. Con un solo sitio para todos (el
    /// movil), lo de [`Disco::anotado`].
    fn anotado_por_uid(&self, chat: &str) -> HashMap<String, Vec<(String, String)>> {
        let mut salida = HashMap::new();
        juntar_anotado(&mut salida, chat, self.anotado(chat));
        salida
    }

    /// Donde esta `rel` de `chat`, relativo a la raiz y con `/`: el nombre
    /// que lleva en el diario. `None` si no cae dentro de la raiz.
    fn local_de(&self, chat: &str, rel: &str) -> Option<String> {
        relativa(&self.raiz(), &self.ruta(chat, rel))
    }

    /// Las carpetas (relativas a la raiz, con la barra del final) donde vive
    /// lo que viaja: las que recorre el barrido y donde se limpian los restos
    /// de una vuelta que murio. Por defecto las del movil.
    fn carpetas_que_viajan(&self) -> Vec<String> {
        CARPETAS.iter().map(|c| c.to_string()).collect()
    }

    /// **El barrido** al empezar cada vuelta (`Diario.barrer`): lo escrito
    /// sin apuntar se apunta. Por defecto como el movil: lo de las carpetas
    /// que viajan es un archivo y los indices de muchos chats son «todo».
    fn barrer(&self) -> usize {
        let detectado = |rel: &str, a: &str| {
            let k = if INDICES.contains(&rel) {
                diario::TODO
            } else {
                diario::ARCHIVO
            };
            vec![diario::Apunte::nuevo(k, None, rel, a)]
        };
        self.diario().barrer(&diario::Barrido {
            carpetas: self.carpetas_que_viajan(),
            sueltos: INDICES.iter().map(|s| s.to_string()).collect(),
            virtuales: Vec::new(),
            detectado: &detectado,
        })
    }

    /// **De que chats son estos archivos** (rutas del diario) que el indice
    /// no conoce (`Disco.chatsQueNombran`): los chats cuyo alcance los
    /// nombra. Lo que no nombra nadie no es de ningun chat. `None` si no se
    /// pudo saber.
    fn chats_que_nombran(
        &self,
        rels: &BTreeSet<String>,
    ) -> Option<HashMap<String, BTreeSet<String>>> {
        let mut salida: HashMap<String, BTreeSet<String>> = HashMap::new();
        for c in self.chats().ok()? {
            for (rel, _) in self.alcance(&c.id).ok()? {
                if let Some(l) = self.local_de(&c.id, &rel)
                    && rels.contains(&l)
                {
                    salida.entry(l).or_default().insert(c.id.clone());
                }
            }
        }
        Some(salida)
    }

    /// Como se llama `chat`, para decirlo en la pantalla (sin contar sus
    /// mensajes si el disco sabe hacerlo).
    fn nombre_de_chat(&self, chat: &str) -> String {
        self.chats()
            .ok()
            .and_then(|l| l.into_iter().find(|c| c.id == chat))
            .map_or_else(|| chat.to_string(), |c| c.nombre)
    }

    /// Lo que dice el diario por chats, resolviendo con
    /// [Disco::chats_que_nombran] lo apuntado despues de `desde`.
    fn vista_del_diario(&self, desde: i64) -> diario::Vista {
        self.diario().vista(desde, &|r| self.chats_que_nombran(r))
    }

    /// Lo de `chat` apuntado en el diario despues de `desde`
    /// ([`diario::Diario::cambiados_desde`]).
    fn cambiados_en_el_diario(&self, chat: &str, desde: i64) -> Option<diario::CambiadosDesde> {
        self.diario().cambiados_desde(chat, desde)
    }

    /// Los chats que tienen alguna lista de tareas (o tabla del chat): van
    /// los primeros en la vuelta (`Disco.chatsConTareas`).
    fn chats_con_tareas(&self) -> BTreeSet<String> {
        let Ok(chats) = self.chats() else {
            return BTreeSet::new();
        };
        chats
            .into_iter()
            .filter(|c| {
                self.mensajes(&c.id)
                    .is_ok_and(|l| l.iter().any(crate::prioridad::es_de_tareas))
            })
            .map(|c| c.id)
            .collect()
    }

    /// Los grupos de archivos de un chat, para el orden de la vuelta: ver
    /// `prioridad::grupos_de_archivos`.
    fn grupos_de_archivos(&self, chat: &str) -> HashMap<String, (String, bool)> {
        crate::prioridad::grupos_de_archivos(self, chat)
    }

    /// **Los restos de una vuelta que no acabo** (`Disco.limpiarRestos`): los
    /// temporales `.sincro` se tiran siempre —con el aparato ocupado no hay
    /// otra vuelta escribiendolos— y lo llegado a medias cuando tiene mas de
    /// [DIAS_DE_PARCIAL] dias. Devuelve cuantos tiro.
    fn limpiar_restos(&self, ahora: i64) -> usize {
        let raiz = self.raiz();
        let mut n = 0;
        let mut pendientes: Vec<(PathBuf, u32)> = self
            .carpetas_que_viajan()
            .iter()
            .map(|c| (raiz.join(c), 0))
            .collect();
        while let Some((d, hondo)) = pendientes.pop() {
            let Ok(l) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in l.flatten() {
                let ruta = e.path();
                let Ok(meta) = std::fs::metadata(&ruta) else {
                    continue;
                };
                if meta.is_dir() {
                    if hondo < 24 {
                        pendientes.push((ruta, hondo + 1));
                    }
                    continue;
                }
                let nombre = e.file_name().to_string_lossy().to_string();
                let viejo = ahora - milis(&meta) > DIAS_DE_PARCIAL * 24 * 3_600_000;
                let tirar = nombre.ends_with(".sincro")
                    || ((nombre.ends_with(PARCIAL)
                        || nombre.ends_with(&format!("{PARCIAL}.json")))
                        && viejo);
                if tirar && std::fs::remove_file(&ruta).is_ok() {
                    n += 1;
                }
            }
        }
        n
    }

    /// `Copias.hacer` **mirando el diario primero** (27-oct-2026): si el chat
    /// no se ha tocado desde la ultima vez que se miro aqui, la ultima copia
    /// sigue valiendo y no se relee nada. Solo desde la sincronizacion, que
    /// ha barrido el diario justo antes.
    fn hacer_copia_si_cambio(&self, chat: &str, motivo: &str, ahora: i64) -> io::Result<bool> {
        crate::copias::hacer_si_cambio(self, chat, motivo, ahora)
    }

    // ------------------------------------------------------------ por defecto

    /// `Disco.apuntes`: uno por mensaje, por su codigo unico, y uno por cada
    /// marca de borrado. Una marca de antes de los codigos va por su sena.
    fn apuntes(&self, chat: &str) -> io::Result<Vec<Apunte>> {
        let mut vistos = HashSet::new();
        let mut vivos = Vec::new();
        for (m, guardado) in self.mensajes_con_resumen(chat)? {
            let clave = kotlin::unico(&m);
            if !vistos.insert(clave.clone()) {
                continue;
            }
            let cuando = kotlin::numero(&m, "cuando").unwrap_or(0);
            vivos.push(Apunte {
                sena: clave,
                creado: cuando,
                tocado: cuando,
                resumen: guardado.unwrap_or_else(|| kotlin::resumen_de(&m)),
                borrado: false,
                alias: kotlin::de_chat(&m),
                ..Default::default()
            });
        }
        let senas: HashSet<String> = vivos.iter().filter_map(|a| a.alias.clone()).collect();
        let mut borrados: Vec<Apunte> = Vec::new();
        for mk in self.marcas().into_iter().filter(|mk| mk.chat == chat) {
            let sigue = match &mk.uid {
                Some(u) => !vistos.contains(u),
                None => !senas.contains(&mk.sena),
            };
            if !sigue {
                continue;
            }
            let ap = Apunte {
                sena: mk
                    .uid
                    .clone()
                    .unwrap_or_else(|| format!("{MARCA_VIEJA}{}", mk.sena)),
                creado: mk.cuando,
                tocado: mk.cuando,
                resumen: BORRADO.into(),
                borrado: true,
                alias: Some(mk.sena.clone()).filter(|s| !s.trim().is_empty()),
                visto: mk.visto.clone(),
                aparato: mk.aparato.clone(),
                de_nombre: mk.de_nombre.clone(),
                fin: mk.fin,
            };
            // `associateBy`: la ultima gana, en el sitio de la primera.
            match borrados.iter_mut().find(|a| a.sena == ap.sena) {
                Some(a) => *a = ap,
                None => borrados.push(ap),
            }
        }
        vivos.extend(borrados);
        Ok(vivos)
    }

    /// Los mensajes de un chat por su codigo unico; de uno repetido, el
    /// primero.
    fn mensajes_por_clave(&self, chat: &str) -> io::Result<Vec<(String, Json)>> {
        let mut vistos = HashSet::new();
        Ok(self
            .mensajes(chat)?
            .into_iter()
            .filter_map(|m| {
                let k = kotlin::unico(&m);
                vistos.insert(k.clone()).then_some((k, m))
            })
            .collect())
    }

    // ------------------------------------------------ marcas de borrado

    fn marcas(&self) -> Vec<Marca> {
        leer_lineas(&self.sincro().join("borrados.jsonl"))
    }

    fn anotar_borrados(&self, nuevas: &[Marca]) -> io::Result<()> {
        anotar_marcas_en(&self.sincro(), nuevas)
    }

    fn escribir_marcas(&self, lista: &[Marca]) -> io::Result<()> {
        escribir_lineas(&self.sincro().join("borrados.jsonl"), lista)?;
        diario_de_sincro(&self.sincro()).marcas(&[]);
        Ok(())
    }

    /// Las marcas despues de poner y quitar mensajes en un chat
    /// (`aplicarMensajes`, la segunda mitad): lo que vuelve pierde su marca y
    /// lo que se va deja la suya.
    fn marcas_tras_aplicar(
        &self,
        chat: &str,
        llegan: &[Json],
        quitar: &[String],
        quitados: &[Json],
        ahora: i64,
    ) -> io::Result<()> {
        let viejas = self.marcas();
        let claves: HashSet<String> = llegan.iter().map(kotlin::unico).collect();
        let senas: HashSet<String> = llegan.iter().filter_map(kotlin::de_chat).collect();
        let mut nuevas: Vec<Marca> = viejas
            .iter()
            .filter(|mk| {
                !(mk.chat == chat
                    && match &mk.uid {
                        Some(u) => claves.contains(u),
                        None => senas.contains(&mk.sena),
                    })
            })
            .cloned()
            .collect();
        let mut vistas = HashSet::new();
        for k in quitar {
            if !vistas.insert(k.clone()) {
                continue;
            }
            if viejas
                .iter()
                .any(|mk| mk.chat == chat && mk.uid.as_deref() == Some(k))
            {
                continue;
            }
            let ido = quitados.iter().find(|m| kotlin::unico(m) == *k);
            let sena = ido.and_then(kotlin::de_chat).unwrap_or_default();
            nuevas.push(Marca {
                chat: chat.into(),
                sena,
                cuando: ahora,
                uid: Some(k.clone()),
                // El testigo de lo que se fue (Android 0.245); quien lo borro
                // lo pone `borrados::aplicar_sabiendo` si se sabe.
                visto: ido.map(kotlin::resumen_de),
                ..Default::default()
            });
        }
        if nuevas != viejas {
            self.escribir_marcas(&nuevas)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ lapidas

    /// Los proyectos borrados aqui; de cada chat manda la ultima linea.
    fn lapidas(&self) -> Vec<LapidaDeChat> {
        let mut salida: Vec<LapidaDeChat> = Vec::new();
        for l in leer_lineas::<LapidaDeChat>(&self.sincro().join("chatsborrados.jsonl")) {
            match salida.iter_mut().find(|x| x.chat == l.chat) {
                Some(x) => *x = l,
                None => salida.push(l),
            }
        }
        salida
    }

    fn anotar_lapida(&self, chat: &str, cuando: i64, aparato: &str) -> io::Result<()> {
        anotar_lapida_en(&self.sincro(), chat, cuando, aparato)
    }

    /// El proyecto vuelve a estar vivo aqui.
    fn quitar_lapida(&self, chat: &str) -> io::Result<()> {
        quitar_lapida_en(&self.sincro(), chat)
    }

    // ------------------------------------------------------------ archivos

    /// El contenido de un archivo de texto, ya portatil y descomprimido.
    fn texto_de(&self, chat: &str, rel: &str) -> io::Result<String> {
        let f = self.ruta(chat, rel);
        let bytes = std::fs::read(&f)?;
        let crudo = if f.extension().is_some_and(|e| e == "gz") {
            let mut s = String::new();
            flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut s)?;
            s
        } else {
            String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        };
        Ok(self.a_portatil(chat, rel, crudo))
    }

    /// `Disco.escribirArchivo`: primero a un temporal y se cambia al acabar.
    /// Si `llenar` dice que no vale, el de antes se queda como estaba. Lo de
    /// texto se pasa a local y se comprime si su sitio acaba en `.gz`.
    fn escribir_archivo(&self, chat: &str, rel: &str, llenar: Llenar<'_>) -> io::Result<bool> {
        self.escribir_archivo_de(chat, rel, -1, llenar)
    }

    /// **Escribe un archivo que llega de `bytes` bytes** (-1: no se sabe)
    /// sin perder lo de antes ni descuadrar la conversacion (27-oct-2026,
    /// `Disco.escribirArchivo` de Android):
    ///
    /// - El temporal se baja a disco (`fsync`) y se renombra **encima** del
    ///   de antes, de un paso ([reemplazar]).
    /// - **Sin sitio** (lo que llega no cabe con [MARGEN_DE_ESPACIO] de
    ///   margen, o el disco se llena a medias): lo que viene por el cable se
    ///   lee y se tira para que la conversacion siga en su sitio, el temporal
    ///   se borra y se devuelve `false` (el que manda lo ve «saltado").
    ///   [tomar_sin_espacio] lo dice despues.
    /// - Lo escrito se apunta en el diario.
    fn escribir_archivo_de(
        &self,
        chat: &str,
        rel: &str,
        bytes: i64,
        llenar: Llenar<'_>,
    ) -> io::Result<bool> {
        if !permitida(rel) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Ruta no permitida: {rel}"),
            ));
        }
        let destino = self.ruta(chat, rel);
        let carpeta = destino
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(self.raiz());
        std::fs::create_dir_all(&carpeta)?;
        if bytes >= 0 && !cabe(&self.raiz(), &carpeta, bytes as u64) {
            marcar_sin_espacio(&self.raiz());
            llenar(&mut io::sink())?;
            return Ok(false);
        }
        let tmp = con_sufijo(&destino, ".sincro");
        let hecho = (|| -> io::Result<bool> {
            let mut a = Aguanta::nuevo(std::fs::File::create(&tmp)?);
            let entero = llenar(&mut a)?;
            if a.cerrar_y_bajar().is_err() {
                marcar_sin_espacio(&self.raiz());
                return Ok(false);
            }
            if !entero {
                return Ok(false);
            }
            if es_texto(rel) {
                let texto = String::from_utf8(std::fs::read(&tmp)?)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                let local = self.a_local(chat, texto);
                if destino.extension().is_some_and(|e| e == "gz") {
                    let mut gz = flate2::write::GzEncoder::new(
                        std::fs::File::create(&tmp)?,
                        flate2::Compression::default(),
                    );
                    gz.write_all(local.as_bytes())?;
                    gz.finish()?.sync_all()?;
                } else {
                    escribir_y_bajar(&tmp, local.as_bytes())?;
                }
            }
            // Una leccion aprendida que tambien cambio aqui no se pisa: se
            // junta con lo que llega.
            juntar_leccion(rel, &destino, &tmp)?;
            // Y unas pegatinas de comentario: se suman por id.
            juntar_comentarios(rel, &destino, &tmp)?;
            // Y la revision de urgencia de una lista: tarea a tarea.
            juntar_urgencia(rel, &destino, &tmp)?;
            // Y el avance de un replanteo: punto a punto.
            juntar_replanteo(rel, &destino, &tmp)?;
            crate::resumenes::apartar_danado(&self.raiz(), &destino);
            reemplazar(&tmp, &destino)?;
            Ok(true)
        })();
        if !matches!(hecho, Ok(true)) {
            let _ = std::fs::remove_file(&tmp);
        }
        if matches!(hecho, Ok(true)) {
            self.avisar(Cambio::Archivos);
            if let Some(l) = self.local_de(chat, rel) {
                self.diario().archivo(&l);
            }
        }
        hecho
    }

    /// **Cuanto hay ya de `rel` en la version `resumen`** de `largo` bytes,
    /// de una vuelta que se corto a medias (`Disco.yaLlegado`). 0 si no hay
    /// nada de esa version.
    fn ya_llegado(&self, chat: &str, rel: &str, resumen: &str, largo: i64) -> i64 {
        if !permitida(rel) {
            return 0;
        }
        let destino = self.ruta(chat, rel);
        let parcial = con_sufijo(&destino, PARCIAL);
        let ficha: Option<Parcial> =
            std::fs::read_to_string(con_sufijo(&destino, &format!("{PARCIAL}.json")))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
        let Ok(m) = std::fs::metadata(&parcial) else {
            return 0;
        };
        match ficha {
            Some(f)
                if m.is_file()
                    && f.resumen == resumen
                    && f.largo == largo
                    && m.len() as i64 <= largo =>
            {
                m.len() as i64
            }
            _ => 0,
        }
    }

    /// **Escribe un archivo grande que puede llegar en varias vueltas**
    /// (`Disco.escribirReanudable`). Lo llegado se va guardando en
    /// `<ruta>.parcial` (con su ficha `<ruta>.parcial.json`); si la conexion
    /// se corta se queda ahi (con `fsync`), y la vuelta siguiente pide solo
    /// lo que falta ([Disco::ya_llegado]). Al completarse se comprueba el
    /// SHA-256 **del archivo entero** contra `resumen` antes de ponerlo en su
    /// sitio. `desde` es lo que ya habia. Devuelve si quedo escrito; falla si
    /// se corto la conexion (lo llegado se conserva).
    fn escribir_reanudable(
        &self,
        chat: &str,
        rel: &str,
        resumen: &str,
        largo: i64,
        desde: i64,
        llenar: Llenar<'_>,
    ) -> io::Result<bool> {
        if !permitida(rel) || es_texto(rel) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Ruta no permitida: {rel}"),
            ));
        }
        let destino = self.ruta(chat, rel);
        let carpeta = destino
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(self.raiz());
        std::fs::create_dir_all(&carpeta)?;
        let parcial = con_sufijo(&destino, PARCIAL);
        let ficha = con_sufijo(&destino, &format!("{PARCIAL}.json"));
        if desde == 0 || self.ya_llegado(chat, rel, resumen, largo) != desde {
            let _ = std::fs::remove_file(&parcial);
            let p = Parcial {
                resumen: resumen.into(),
                largo,
                cuando: ahora_ms(),
            };
            escribir_atomico(
                &ficha,
                serde_json::to_string(&p)
                    .map_err(io::Error::other)?
                    .as_bytes(),
            )?;
        }
        let ya = std::fs::metadata(&parcial).map_or(0, |m| m.len()) as i64;
        if !cabe(&self.raiz(), &carpeta, (largo - ya).max(0) as u64) {
            marcar_sin_espacio(&self.raiz());
            llenar(&mut io::sink())?;
            return Ok(false);
        }
        let tirar = || {
            let _ = std::fs::remove_file(&parcial);
            let _ = std::fs::remove_file(&ficha);
            Ok(false)
        };
        let mut a = Aguanta::nuevo(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&parcial)?,
        );
        let entero = llenar(&mut a);
        // Lo llegado se queda en disco aunque se corte: es lo que la vuelta
        // siguiente no pedira.
        let bajado = a.cerrar_y_bajar();
        let entero = entero?;
        if bajado.is_err() {
            marcar_sin_espacio(&self.raiz());
            return tirar();
        }
        if !entero {
            return tirar();
        }
        let completo = std::fs::metadata(&parcial).is_ok_and(|m| m.len() as i64 == largo)
            && sha256_de(&mut std::fs::File::open(&parcial)?)? == resumen;
        if !completo {
            return tirar();
        }
        crate::resumenes::apartar_danado(&self.raiz(), &destino);
        reemplazar(&parcial, &destino)?;
        let _ = std::fs::remove_file(&ficha);
        self.avisar(Cambio::Archivos);
        if let Some(l) = self.local_de(chat, rel) {
            self.diario().archivo(&l);
        }
        Ok(true)
    }

    /// **Un binario que llego entero por trozos** (`trozos1`, Android
    /// `Disco.ponerLlegado`), ya comprobado y bajado a disco: se **renombra**
    /// encima de `rel` de un paso (sin copiarlo, [reemplazar]) y se apunta
    /// como cualquier archivo que llega. Solo binarios: lo de texto y lo que
    /// se junta al llegar van por [Disco::escribir_archivo_de]. Devuelve si
    /// quedo en su sitio.
    fn poner_llegado(&self, chat: &str, rel: &str, llegado: &Path) -> io::Result<bool> {
        if !permitida(rel) || es_texto(rel) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Ruta no permitida: {rel}"),
            ));
        }
        let destino = self.ruta(chat, rel);
        if let Some(c) = destino.parent() {
            std::fs::create_dir_all(c)?;
        }
        crate::resumenes::apartar_danado(&self.raiz(), &destino);
        reemplazar(llegado, &destino)?;
        if !destino.is_file() {
            return Ok(false);
        }
        self.avisar(Cambio::Archivos);
        if let Some(l) = self.local_de(chat, rel) {
            self.diario().archivo(&l);
        }
        Ok(true)
    }

    fn escribir_texto(&self, chat: &str, rel: &str, portatil: &str) -> io::Result<bool> {
        self.escribir_archivo(chat, rel, &mut |s| {
            s.write_all(portatil.as_bytes())?;
            Ok(true)
        })
    }

    /// El resumen de un archivo como lo cuenta la sincronizacion: canonico si
    /// es de texto.
    fn resumen_de_archivo(&self, chat: &str, rel: &str) -> io::Result<String> {
        if es_texto(rel) {
            return Ok(canonico::resumen(&self.texto_de(chat, rel)?));
        }
        sha256_de(&mut std::fs::File::open(self.ruta(chat, rel))?)
    }

    /// Los resumenes de los archivos binarios, recordados entre vueltas y
    /// compartidos con las copias ([`crate::resumenes`]).
    fn resumenes(&self) -> std::sync::Arc<crate::resumenes::ResumenesDeArchivos> {
        crate::resumenes::ResumenesDeArchivos::de(&self.raiz())
    }

    /// `rel` se estropeo en el disco sin que nadie lo escribiera.
    fn danado(&self, chat: &str, rel: &str) -> bool {
        !es_texto(rel) && self.resumenes().danado(&self.ruta(chat, rel))
    }

    /// `Disco.archivos`: resumen, tamano y fecha de cada archivo del chat.
    fn archivos(
        &self,
        chat: &str,
        conocidos: &HashMap<String, ArchivoInfo>,
    ) -> io::Result<Vec<ArchivoInfo>> {
        self.archivos_con(chat, conocidos, false)
    }

    /// [Disco::archivos]; con `verificar` (la verificacion entera) se vuelve
    /// a leer lo recordado de otras vueltas que lleve un dia sin
    /// comprobarse.
    fn archivos_con(
        &self,
        chat: &str,
        conocidos: &HashMap<String, ArchivoInfo>,
        verificar: bool,
    ) -> io::Result<Vec<ArchivoInfo>> {
        let recordados = self.resumenes();
        let cache = Resumenes::de(&self.sincro().join("resumenes.txt"));
        let mut tocada = false;
        let mut salida = Vec::new();
        let alcance = self.alcance(chat)?;
        // Lo que es de este chat, para el diario: un archivo cambiado dice
        // asi de que chat es (`Disco.alcance` de Android).
        let locales: BTreeSet<String> = alcance
            .iter()
            .filter_map(|(rel, _)| self.local_de(chat, rel))
            .collect();
        self.diario().indexar(chat, &locales);
        for (rel, etiqueta) in alcance {
            let f = self.ruta(chat, &rel);
            let Ok(meta) = std::fs::metadata(&f) else {
                continue;
            };
            let (largo, fecha) = (meta.len() as i64, milis(&meta));
            if let Some(c) = conocidos
                .get(&rel)
                .filter(|c| c.bytes == largo && c.tocado == fecha)
                .filter(|_| es_texto(&rel) || !recordados.danado(&f))
            {
                salida.push(ArchivoInfo {
                    etiqueta,
                    ..c.clone()
                });
                continue;
            }
            let sello = format!("{largo}:{fecha}");
            let texto = es_texto(&rel);
            let guardado = cache.get(&rel);
            let info = match guardado {
                // De lo de texto, solo lo grande se fia de la fecha.
                Some(g)
                    if texto
                        && !verificar
                        && largo as u64 > UMBRAL_DE_CACHE
                        && g.split('|').next() == Some(sello.as_str()) =>
                {
                    let resumen: String = g.split_once('|').map(|x| x.1).unwrap_or("").into();
                    ArchivoInfo {
                        ruta: rel.clone(),
                        // El de los bytes no se sabe sin leerlo.
                        crudo: String::new(),
                        resumen,
                        bytes: largo,
                        tocado: fecha,
                        etiqueta,
                    }
                }
                _ if texto => {
                    let texto = self.texto_de(chat, &rel)?;
                    let resumen = canonico::resumen(&texto);
                    tocada |= cache.poner(&rel, format!("{sello}|{resumen}"));
                    ArchivoInfo {
                        ruta: rel.clone(),
                        resumen,
                        bytes: largo,
                        tocado: fecha,
                        etiqueta,
                        crudo: canonico::sha256_hex(texto.as_bytes()),
                    }
                }
                _ => {
                    let resumen = recordados.resumen(&rel, &f, verificar)?;
                    // **Lo danado en el disco no se cuenta como de aqui**: no
                    // sale hacia nadie, y quien tenga la copia buena la manda
                    // (o se le trae) como lo que falta.
                    if recordados.danado(&f) {
                        continue;
                    }
                    ArchivoInfo {
                        ruta: rel.clone(),
                        resumen: resumen.clone(),
                        bytes: largo,
                        tocado: fecha,
                        etiqueta,
                        crudo: resumen,
                    }
                }
            };
            salida.push(info);
        }
        if tocada {
            cache.guardar()?;
        }
        recordados.guardar(true);
        Ok(salida)
    }

    /// `Disco.textoBase`: el texto de la version `resumen` de un archivo: lo
    /// acordado guardado, o el de ahora si es esa.
    fn texto_base(&self, chat: &str, rel: &str, resumen: &str) -> Option<String> {
        if let Some(o) = self.objeto(resumen) {
            return Some(o);
        }
        if !self.ruta(chat, rel).is_file() {
            return None;
        }
        let ahora = self.texto_de(chat, rel).ok()?;
        (canonico::resumen(&ahora) == resumen).then_some(ahora)
    }

    // ------------------------------------------------------ lo acordado

    fn archivo_de_base(&self, otro: &str, chat: &str) -> PathBuf {
        self.sincro()
            .join("base")
            .join(limpio(otro))
            .join(format!("{}.json", limpio(chat)))
    }

    fn base(&self, otro: &str, chat: &str) -> Option<Base> {
        let t = std::fs::read_to_string(self.archivo_de_base(otro, chat)).ok()?;
        serde_json::from_str(&t).ok()
    }

    /// Se guarda con el texto de Kotlin: el orden de sus mapas es el sello.
    fn guardar_base(&self, otro: &str, chat: &str, base: &Base) -> io::Result<()> {
        // Lo que esta base deja de senalar se recoge al acabar la vuelta
        // ([Disco::recoger_objetos_sueltos]).
        if let Some(vieja) = self.base(otro, chat) {
            let siguen: HashSet<&str> = base
                .mensajes
                .valores()
                .chain(base.archivos.valores())
                .collect();
            sueltos_de(&self.raiz(), |s| {
                s.extend(
                    vieja
                        .mensajes
                        .valores()
                        .chain(vieja.archivos.valores())
                        .filter(|r| !siguen.contains(r))
                        .map(str::to_string),
                )
            });
        }
        escribir_atomico(
            &self.archivo_de_base(otro, chat),
            base.texto_kotlin().as_bytes(),
        )?;
        let _ = std::fs::remove_file(self.archivo_de_otro_orden(otro, chat));
        Ok(())
    }

    /// **Lo mismo acordado, en otro orden** (`Disco.esOtroOrden` y
    /// companeros, Android 0.288.0). El sello de la base depende del orden de
    /// sus claves, y un aparato de antes que dirige puede sacar otro para lo
    /// mismo. Si se corta justo despues de mandarla no se sabe si el la
    /// guardo: se deja aparte y, hasta saberlo, valen los dos sellos
    /// ([Disco::misma_base]). Antes se fusionaba sin base.
    fn archivo_de_otro_orden(&self, otro: &str, chat: &str) -> PathBuf {
        self.archivo_de_base(otro, chat)
            .with_file_name(format!("{}.orden", limpio(chat)))
    }

    fn es_otro_orden(&self, otro: &str, chat: &str, base: &Base) -> bool {
        self.base(otro, chat)
            .is_some_and(|m| m.sello() != base.sello() && m.sello_fijo() == base.sello_fijo())
    }

    fn guardar_otro_orden(&self, otro: &str, chat: &str, base: &Base) -> io::Result<()> {
        escribir_atomico(
            &self.archivo_de_otro_orden(otro, chat),
            base.texto_kotlin().as_bytes(),
        )
    }

    fn otro_orden(&self, otro: &str, chat: &str) -> Option<Base> {
        let t = std::fs::read_to_string(self.archivo_de_otro_orden(otro, chat)).ok()?;
        serde_json::from_str(&t).ok()
    }

    /// El otro siguio hablando despues de mandar esa base: la guardo. Pasa a
    /// ser la de aqui.
    fn confirmar_otro_orden(&self, otro: &str, chat: &str) -> io::Result<()> {
        match self.otro_orden(otro, chat) {
            Some(b) if self.es_otro_orden(otro, chat, &b) => self.guardar_base(otro, chat, &b),
            _ => {
                let _ = std::fs::remove_file(self.archivo_de_otro_orden(otro, chat));
                Ok(())
            }
        }
    }

    /// Si el otro recuerda lo mismo que `mia`: por el sello de siempre, por
    /// el que no mira el orden, o por el que quedo por confirmar.
    fn misma_base(
        &self,
        otro: &str,
        chat: &str,
        mia: &Base,
        sello: Option<&str>,
        sello_fijo: Option<&str>,
    ) -> bool {
        let Some(sello) = sello else {
            return false;
        };
        if sello == mia.sello() {
            return true;
        }
        match sello_fijo {
            Some(f) => f == mia.sello_fijo(),
            None => self
                .otro_orden(otro, chat)
                .is_some_and(|b| b.sello() == sello && b.sello_fijo() == mia.sello_fijo()),
        }
    }

    fn carpeta_de_objetos(&self) -> PathBuf {
        self.sincro().join("objetos")
    }

    fn archivo_de_objeto(&self, resumen: &str) -> PathBuf {
        self.carpeta_de_objetos().join(format!("{resumen}.gz"))
    }

    /// El contenido de lo acordado, por su resumen, comprimido. **Solo si es
    /// el suyo**: uno vacio, a medias o de ceros (un apagon) es como si no
    /// estuviera.
    fn objeto(&self, resumen: &str) -> Option<String> {
        if resumen.is_empty() || !resumen.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let f = self.archivo_de_objeto(resumen);
        let sello = sello_de(&f)?;
        let bytes = std::fs::read(&f).ok()?;
        let mut s = String::new();
        flate2::read::GzDecoder::new(&bytes[..])
            .read_to_string(&mut s)
            .ok()?;
        if canonico::sha256_hex(s.as_bytes()) != resumen {
            return None;
        }
        objetos_buenos(&self.raiz(), |b| b.insert(resumen.into(), sello));
        Some(s)
    }

    /// Si esta y es bueno ([Disco::objeto]). Se lee una vez por proceso: el
    /// que ya se comprobo y sigue con su tamano y su fecha no se relee (al
    /// cerrar un chat se pregunta por cada uno de sus mensajes).
    fn hay_objeto(&self, resumen: &str) -> bool {
        let Some(sello) = sello_de(&self.archivo_de_objeto(resumen)) else {
            return false;
        };
        objetos_buenos(&self.raiz(), |b| b.get(resumen) == Some(&sello))
            || self.objeto(resumen).is_some()
    }

    fn escribir_objeto(&self, resumen: &str, canonico: &str) -> io::Result<()> {
        if self.hay_objeto(resumen) {
            return Ok(());
        }
        escribir_atomico(&self.archivo_de_objeto(resumen), &comprimido(canonico)?)
    }

    /// Escribe `objetos` (resumen y contenido) y vuelve **con todos en el
    /// disco** (`pindesk_sistema::duradero::escribir_varios`).
    fn escribir_objetos(&self, objetos: &mut Vec<(String, String)>) {
        let ficheros: Vec<(PathBuf, Vec<u8>)> = objetos
            .iter()
            .filter_map(|(r, t)| Some((self.archivo_de_objeto(r), comprimido(t).ok()?)))
            .collect();
        let hechos = pindesk_sistema::duradero::escribir_varios(&ficheros);
        // Lo recien escrito, comprobado: es lo que se acaba de resumir.
        let sellos: Vec<(String, Sello)> = ficheros
            .iter()
            .zip(hechos)
            .filter(|(_, bien)| *bien)
            .filter_map(|((f, _), _)| {
                let r = f.file_stem()?.to_string_lossy().to_string();
                Some((r, sello_de(f)?))
            })
            .collect();
        objetos_buenos(&self.raiz(), |b| b.extend(sellos));
        objetos.clear();
    }

    /// `Disco.guardarObjetosDeBase`: guarda lo acordado que siga aqui igual.
    /// **Va antes que [Disco::guardar_base]** (23-dic-2026): al volver estan
    /// en el disco, asi que un apagon nunca deja una base que nombre lo que
    /// no llego a escribirse. De uno en uno, cada mensaje costaba dos esperas
    /// al disco: era casi todo el cierre de la primera vuelta.
    /// Lo que ya no senala ninguna base se tira al acabar la vuelta
    /// ([Disco::recoger_objetos_sueltos]).
    fn guardar_objetos_de_base(&self, chat: &str, base: &Base) {
        // Los que van juntos al disco. Dos mensajes iguales son un objeto.
        let mut juntos: Vec<(String, String)> = Vec::new();
        let mut pesan = 0;
        let mut vistos: HashSet<String> = HashSet::new();
        let mut poner = |resumen: &str, t: String| {
            if vistos.insert(resumen.to_string()) {
                pesan += t.len();
                juntos.push((resumen.to_string(), t));
                if pesan >= OBJETOS_JUNTOS {
                    self.escribir_objetos(&mut juntos);
                    pesan = 0;
                }
            }
        };
        for (rel, resumen) in base.archivos.iter() {
            if !es_texto(rel) || self.hay_objeto(resumen) || !self.ruta(chat, rel).is_file() {
                continue;
            }
            if let Ok(t) = self.texto_de(chat, rel) {
                let c = canonico::de(&t);
                if canonico::sha256_hex(c.as_bytes()) == resumen {
                    poner(resumen, c);
                }
            }
        }
        let faltan: Vec<(&str, &str)> = base
            .mensajes
            .iter()
            .filter(|(_, r)| *r != BORRADO && !self.hay_objeto(r))
            .collect();
        if !faltan.is_empty()
            && let Ok(l) = self.mensajes_por_clave(chat)
        {
            let mut por_clave = HashMap::new();
            for (k, m) in &l {
                por_clave.entry(k.as_str()).or_insert(m);
            }
            for (clave, resumen) in faltan {
                let Some(m) = por_clave.get(clave) else {
                    continue;
                };
                let t = kotlin::texto_de_base(m);
                if canonico::sha256_hex(t.as_bytes()) == resumen {
                    poner(resumen, t);
                }
            }
        }
        self.escribir_objetos(&mut juntos);
    }

    /// **Tira los objetos que esta vuelta dejo sin dueno**
    /// (`Disco.recogerObjetosSueltos`, Android 0.288.0). Antes, al cerrar
    /// cada chat se leian las bases de todos: con 100 chats era lo que mas
    /// tardaba de una vuelta. Va una vez, al soltar la conexion, y solo mira
    /// lo que se dejo de senalar. La limpieza entera, una vez al dia, por si
    /// una vuelta murio antes o se borro una base. Si alguna base no se puede
    /// leer, no se tira nada.
    fn recoger_objetos_sueltos(&self, ahora: i64) {
        let mut sobran = sueltos_de(&self.raiz(), std::mem::take);
        let marca = self.sincro().join("objetos-recogidos");
        let ultima = std::fs::metadata(&marca).map_or(0, |m| milis(&m));
        let toda = !(0..24 * 3_600_000).contains(&(ahora - ultima));
        if toda {
            sobran = std::fs::read_dir(self.carpeta_de_objetos())
                .map(|l| {
                    l.flatten()
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().to_string();
                            n.strip_suffix(".gz").map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else {
            // Bueno o no: aqui solo se trata de borrarlo.
            sobran.retain(|r| self.archivo_de_objeto(r).is_file());
        }
        let bases = self.sincro().join("base");
        if !bases.is_dir() {
            return;
        }
        if !sobran.is_empty() && !quitar_los_de_las_bases(&bases, &mut sobran) {
            return;
        }
        for r in &sobran {
            let _ = std::fs::remove_file(self.archivo_de_objeto(r));
        }
        objetos_buenos(&self.raiz(), |b| b.retain(|r, _| !sobran.contains(r)));
        if toda {
            let _ = std::fs::write(&marca, b"");
        }
    }

    // ------------------------------------------------ elegidos y fechas

    /// **Los chats archivados en este aparato** ([`crate::archivados`],
    /// Android 0.286): estan en su contenedor y, como «Enviados», no viajan
    /// por ningun camino. Es lo que se dice en `archivados` del `catalogo`.
    fn archivados(&self) -> BTreeSet<String> {
        crate::archivados::ids(&self.raiz())
    }

    /// Si `chat` esta archivado aqui.
    fn archivado(&self, chat: &str) -> bool {
        self.archivados().contains(chat)
    }

    /// **Los chats del asistente** de este aparato (los marcados como suyos):
    /// viajan, pero no salen en la lista de elegir que sincronizar
    /// (`lista_de_elegir`, Android 82782bd3).
    fn chats_del_asistente(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }

    fn elegidos(&self, otro: &str) -> Option<BTreeSet<String>> {
        let t = std::fs::read_to_string(
            self.sincro()
                .join("elegidos")
                .join(format!("{}.txt", limpio(otro))),
        )
        .ok()?;
        Some(
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect(),
        )
    }

    fn guardar_elegidos(&self, otro: &str, chats: &BTreeSet<String>) -> io::Result<()> {
        let texto = chats.iter().cloned().collect::<Vec<_>>().join("\n");
        escribir_atomico(
            &self
                .sincro()
                .join("elegidos")
                .join(format!("{}.txt", limpio(otro))),
            texto.as_bytes(),
        )
    }

    /// **Los chats que se ofrecieron** la ultima vez que se eligio con
    /// `otro` (`Disco.ofrecidos` de Android, 26-oct-2026): con eso se sabe
    /// despues cuales nacieron mas tarde. `None` si no se apunto (elegido
    /// con una version de antes). Ver [Disco::elegidos_ahora].
    fn ofrecidos(&self, otro: &str) -> Option<BTreeSet<String>> {
        let t = std::fs::read_to_string(
            self.sincro()
                .join("elegidos")
                .join(format!("{}.ofrecidos", limpio(otro))),
        )
        .ok()?;
        Some(
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect(),
        )
    }

    /// `guardarElegidos(otro, chats, ofrecidos)` de Android: lo elegido y,
    /// en `elegidos/<otro>.ofrecidos`, lo que se ofrecio (con lo elegido
    /// dentro), una linea por chat. El mismo fichero y el mismo formato que
    /// el movil.
    fn guardar_elegidos_de(
        &self,
        otro: &str,
        chats: &BTreeSet<String>,
        ofrecidos: &BTreeSet<String>,
    ) -> io::Result<()> {
        self.guardar_elegidos(otro, chats)?;
        let todos: BTreeSet<&String> = ofrecidos.iter().chain(chats.iter()).collect();
        let texto = todos.into_iter().cloned().collect::<Vec<_>>().join("\n");
        escribir_atomico(
            &self
                .sincro()
                .join("elegidos")
                .join(format!("{}.ofrecidos", limpio(otro))),
            texto.as_bytes(),
        )
    }

    /// **Los chats que van con `otro` ahora**, de entre `candidatos`
    /// (`Disco.elegidosAhora` de Android, 26-oct-2026): los elegidos la
    /// ultima vez y, ademas, **los que nacieron despues** (no se ofrecieron
    /// entonces). `None` si nunca se eligio: van todos.
    ///
    /// Con la eleccion guardada, un chat nuevo —el proyecto donde se grabo
    /// la clase, el chat que se creo en el otro aparato— no estaba en la
    /// lista y **no viajaba nunca** sin preguntar. Lo que se desmarco a
    /// proposito sigue fuera; lo que nadie llego a ver, entra. Sin la lista
    /// de ofrecidos, como antes: solo lo elegido.
    fn elegidos_ahora(&self, otro: &str, candidatos: &[String]) -> Option<BTreeSet<String>> {
        let mut elegidos = self.elegidos(otro)?;
        let Some(vistos) = self.ofrecidos(otro) else {
            return Some(elegidos);
        };
        elegidos.extend(candidatos.iter().filter(|c| !vistos.contains(*c)).cloned());
        Some(elegidos)
    }

    fn ultima_vez(&self, otro: &str) -> i64 {
        std::fs::read_to_string(
            self.sincro()
                .join("elegidos")
                .join(format!("{}.cuando", limpio(otro))),
        )
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
    }

    fn apuntar_vez(&self, otro: &str, cuando: i64) -> io::Result<()> {
        escribir_atomico(
            &self
                .sincro()
                .join("elegidos")
                .join(format!("{}.cuando", limpio(otro))),
            cuando.to_string().as_bytes(),
        )
    }

    /// **Cuando se vio por ultima vez a `otro`** (dic-2026, Android
    /// `Disco.vistoPorUltimaVez`): la ultima vuelta con el ([`Disco::ultima_vez`])
    /// o el ultimo saludo o sonda que contesto ([`Disco::apuntar_visto`]), lo
    /// mas nuevo. 0 si nunca se vio desde aqui.
    fn visto_por_ultima_vez(&self, otro: &str) -> i64 {
        let visto = std::fs::read_to_string(
            self.sincro()
                .join("elegidos")
                .join(format!("{}.visto", limpio(otro))),
        )
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0);
        self.ultima_vez(otro).max(visto)
    }

    /// Apunta que `otro` se vio ahora (`elegidos/<id>.visto`, como Android):
    /// un saludo con el o una sonda que contesto.
    fn apuntar_visto(&self, otro: &str, cuando: i64) -> io::Result<()> {
        if otro.is_empty() {
            return Ok(());
        }
        escribir_atomico(
            &self
                .sincro()
                .join("elegidos")
                .join(format!("{}.visto", limpio(otro))),
            cuando.to_string().as_bytes(),
        )
    }

    /// **Lo que `otro` dijo saber la ultima vez que saludo a este**
    /// (`CapacidadesVistas` de Android, 14-dic-2026): las capacidades de su
    /// `Hola`, en `sincro/capacidades/<id>.txt`, una por linea y ordenadas.
    /// Solo escribe si cambio. No viaja.
    fn apuntar_capacidades(&self, otro: &str, capacidades: &[String]) -> io::Result<()> {
        if otro.trim().is_empty() {
            return Ok(());
        }
        let mut v: Vec<&str> = capacidades
            .iter()
            .map(String::as_str)
            .filter(|c| !c.trim().is_empty())
            .collect();
        v.sort_unstable();
        v.dedup();
        let texto = v.join("\n");
        let f = self
            .sincro()
            .join("capacidades")
            .join(format!("{}.txt", limpio(otro)));
        if std::fs::read_to_string(&f).is_ok_and(|t| t == texto) {
            return Ok(());
        }
        escribir_atomico(&f, texto.as_bytes())
    }

    /// Lo que `otro` dijo saber la ultima vez ([`Disco::apuntar_capacidades`]),
    /// o `None` si nunca saludo a este desde que se apunta: cuenta como uno
    /// que no sabe nada, que es lo seguro.
    fn capacidades_vistas(&self, otro: &str) -> Option<std::collections::BTreeSet<String>> {
        if otro.trim().is_empty() {
            return None;
        }
        let t = std::fs::read_to_string(
            self.sincro()
                .join("capacidades")
                .join(format!("{}.txt", limpio(otro))),
        )
        .ok()?;
        Some(
            t.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect(),
        )
    }

    /// **Quita del grupo los aparatos `ids`** (dic-2026, Android
    /// `Disco.quitarDelGrupo`, ver [`crate::quitar_aparatos`]). Nunca a este
    /// mismo: se ignora (para eso esta «Salir del grupo»). Fuera de la lista
    /// de miembros, con su baja para que el resto lo sepa en el proximo
    /// saludo, y fuera lo que este aparato guardaba de cada uno
    /// ([`Disco::olvidar_aparato`]). Devuelve los que se quitaron.
    fn quitar_del_grupo(&self, ids: &[String], ahora: i64) -> io::Result<Vec<Aparato>> {
        let actual = self.identidad()?;
        let (nueva, quitados) = crate::quitar_aparatos::quitar(&actual, ids, ahora);
        if quitados.is_empty() {
            return Ok(quitados);
        }
        self.guardar_identidad(&nueva)?;
        for a in &quitados {
            self.olvidar_aparato(&a.id);
        }
        self.avisar(Cambio::Identidad);
        Ok(quitados)
    }

    /// Lo que este aparato guarda de `otro`, fuera (Android
    /// `Disco.olvidarAparato`): lo elegido, cuando se vio, lo acordado (las
    /// bases y los cursores del diario) y su direccion. Ningun mensaje,
    /// proyecto ni archivo.
    fn olvidar_aparato(&self, otro: &str) {
        let l = limpio(otro);
        let elegidos = self.sincro().join("elegidos");
        for ext in ["txt", "ofrecidos", "cuando", "visto"] {
            let _ = std::fs::remove_file(elegidos.join(format!("{l}.{ext}")));
        }
        let _ = std::fs::remove_dir_all(self.sincro().join("base").join(&l));
        self.diario().olvidar_cursores_de(otro);
        let archivo = self.sincro().join("direcciones.txt");
        if let Ok(t) = std::fs::read_to_string(&archivo) {
            let quedan: String = t
                .lines()
                .filter(|linea| !linea.is_empty() && linea.split('\t').next() != Some(otro))
                .map(|linea| format!("{linea}\n"))
                .collect();
            if quedan.len() != t.len() {
                let _ = escribir_atomico(&archivo, quedan.as_bytes());
            }
        }
    }

    // ------------------------------------------------------------ copias

    /// `Copias.hacer`: como esta un chat ahora, antes de que nada lo pise.
    /// Devuelve si se hizo (no se repite una igual a la ultima).
    ///
    /// **Si no se pudo hacer, el error sube y lo que iba a escribir encima se
    /// para.** La copia es la unica forma de volver atras si la
    /// sincronizacion trae algo roto, y seguir sin ella es exactamente el
    /// caso que costo los lienzos de «Tesis»: escribir encima sin red.
    fn hacer_copia(&self, chat: &str, motivo: &str, ahora: i64) -> io::Result<bool> {
        crate::copias::hacer_verificando(self, chat, motivo, ahora)
    }
}

// ------------------------------------------------------------------ comun

/// `Disco.esTexto`: los lienzos, croquis y tablas viajan como texto
/// portatil.
pub fn es_texto(rel: &str) -> bool {
    // `.pindesk.gz` tambien (Android 0.243, `FormatoLienzo.esDelAlmacen`).
    crate::formato_lienzo::es_del_almacen(rel)
        || rel.ends_with(".croquis.gz")
        || (rel.starts_with("tablas/") && rel.ends_with(".json"))
}

/// **La biblioteca de figuras** (`BibliotecaStore.kt` del movil,
/// `biblioteca_figuras.rs` del PC): donde la tienen los dos, senalada por el
/// mensaje `auto-figuras` del chat «Asistente».
pub const BIBLIOTECA_DE_FIGURAS: &str = "pins/draw/figuras.json";

/// Si `rel` es la biblioteca de figuras. Para el cable sigue siendo un
/// archivo binario (no es [es_texto]); solo cambia que, si cambio en los dos
/// aparatos, se junta figura a figura en vez de quedarse la ultima
/// (`fusion::biblioteca`).
pub fn es_biblioteca_de_figuras(rel: &str) -> bool {
    rel == BIBLIOTECA_DE_FIGURAS
}

/// **Las piezas favoritas de anotar** (`FavoritosDePiezas` del movil,
/// Android 0.250, 23-nov-2026; `pindesk_motor2d::piezas::favoritos` del PC):
/// una lista de `{id, nombre, entrada, tipo, pieza, updated, borrado?}`
/// senalada por el mensaje `auto-piezas-favoritas`, que se junta como la
/// biblioteca de figuras.
pub const PIEZAS_FAVORITAS: &str = "pins/draw/piezas-favoritas.json";

/// **Los archivos que, cambiados en los dos aparatos, se juntan elemento a
/// elemento por su `id`** (`fusion::biblioteca`): la biblioteca de figuras y
/// las piezas favoritas (`Disco.esListaQueSeJunta` del movil).
pub fn es_lista_que_se_junta(rel: &str) -> bool {
    rel == BIBLIOTECA_DE_FIGURAS || rel == PIEZAS_FAVORITAS
}

/// **Lo que llega de una leccion aprendida, junto con lo de aqui** (mejora
/// del PC, 3-oct-2026). En el movil un `.leccion` es un archivo mas y gana
/// el tocado mas tarde; aqui, si el de este equipo tiene algo que lo que
/// llega no trae (una repeticion, un repaso, etiquetas de una edicion mas
/// nueva), se escribe en `tmp` la fusion en vez de lo que llego
/// (`pindesk_lecciones::fusion::al_llegar`). Si lo que llega ya lo trae todo,
/// `tmp` se queda como estaba, byte a byte: asi no se fabrica una diferencia
/// que volveria a viajar.
///
/// No cambia el protocolo: para el cable sigue siendo un archivo binario
/// (`es_texto` no lo incluye, igual que `Disco.kt`). Si la fusion difiere de
/// lo que tiene el otro, la vuelta siguiente se la manda.
pub fn juntar_leccion(rel: &str, destino: &Path, tmp: &Path) -> io::Result<()> {
    if !rel.ends_with(pindesk_lecciones::leccion::EXTENSION) || !destino.is_file() {
        return Ok(());
    }
    let (Ok(aqui), Ok(llega)) = (
        std::fs::read_to_string(destino),
        std::fs::read_to_string(tmp),
    ) else {
        return Ok(());
    };
    if let Some(junta) = pindesk_lecciones::fusion::al_llegar(&aqui, &llega) {
        std::fs::write(tmp, junta)?;
    }
    Ok(())
}

/// **Las pegatinas de comentario que llegan, junto con las de aqui**
/// (3-nov-2026, `pindesk_comentarios::fusion`): un `.comentarios.json` que
/// cambio en los dos aparatos no se pisa; se suman las pegatinas por id y
/// las entradas de cada hilo (lo de la pegatina, gana el ultimo cambio). Lo
/// demas del fichero (los comentarios de una nota) es lo que llega, como
/// siempre. Si lo que llega ya lo trae todo, `tmp` no se toca.
pub fn juntar_comentarios(rel: &str, destino: &Path, tmp: &Path) -> io::Result<()> {
    if !rel.ends_with(crate::anotado::COMENTARIOS) || !destino.is_file() {
        return Ok(());
    }
    let (Ok(aqui), Ok(llega)) = (
        std::fs::read_to_string(destino),
        std::fs::read_to_string(tmp),
    ) else {
        return Ok(());
    };
    if !pindesk_comentarios::fusion::lleva_pegatinas(&aqui) {
        return Ok(());
    }
    if let Some(junta) = pindesk_comentarios::fusion::al_llegar(&aqui, &llega) {
        std::fs::write(tmp, junta)?;
    }
    Ok(())
}

/// **La revision de urgencia que llega, junto con la de aqui** (4-nov-2026,
/// Android `Disco.escribirArchivo`): por tarea, gana la respuesta mas nueva
/// ([`crate::urgencias::al_llegar`]). Si lo que llega ya lo trae todo, o
/// esta roto, `tmp` no se toca.
pub fn juntar_urgencia(rel: &str, destino: &Path, tmp: &Path) -> io::Result<()> {
    if !rel.ends_with(crate::anotado::URGENCIA) || !destino.is_file() {
        return Ok(());
    }
    let (Ok(aqui), Ok(llega)) = (
        std::fs::read_to_string(destino),
        std::fs::read_to_string(tmp),
    ) else {
        return Ok(());
    };
    if let Some(junta) = crate::urgencias::al_llegar(&aqui, &llega) {
        std::fs::write(tmp, junta)?;
    }
    Ok(())
}

/// **El avance del replanteo que llega, junto con el de aqui** (Android
/// 0.238, `Disco.escribirArchivo`): cada punto con su marca mas reciente, y
/// lo tomado y las lineas por su codigo
/// ([`pindesk_replanteo::avance::al_llegar`]). Si alguno esta roto, `tmp`
/// no se toca.
pub fn juntar_replanteo(rel: &str, destino: &Path, tmp: &Path) -> io::Result<()> {
    if !rel.ends_with(crate::anotado::REPLANTEO) || !destino.is_file() {
        return Ok(());
    }
    let (Ok(aqui), Ok(llega)) = (
        std::fs::read_to_string(destino),
        std::fs::read_to_string(tmp),
    ) else {
        return Ok(());
    };
    if let Some(junto) = pindesk_replanteo::avance::al_llegar(&aqui, &llega) {
        std::fs::write(tmp, junto)?;
    }
    Ok(())
}

/// **Si `rel` se junta con lo de aqui al llegar** (los comentarios, la
/// urgencia y las lecciones) en vez de pisarlo. De esos, lo acordado tras
/// traerlos es el resumen de lo que LLEGO, no el de lo juntado
/// (`resumenAcordadoDe` de Android): asi lo juntado cuenta como cambiado
/// aqui, vuelve al otro en la vuelta siguiente y los dos quedan iguales.
pub fn se_junta_al_llegar(rel: &str) -> bool {
    rel.ends_with(crate::anotado::COMENTARIOS)
        || rel.ends_with(crate::anotado::URGENCIA)
        || rel.ends_with(crate::anotado::REPLANTEO)
        || rel.ends_with(pindesk_lecciones::leccion::EXTENSION)
}

/// `Disco.permitida`: solo dentro de las carpetas de PinDesk y nunca los
/// indices; nada de `..` ni de `\`, que en Windows tambien separa carpetas.
pub fn permitida(rel: &str) -> bool {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.contains("..") || rel.contains('\\') {
        return false;
    }
    if rel.ends_with(".tmp")
        || rel.ends_with(".sincro")
        || rel.ends_with(PARCIAL)
        || rel.ends_with(&format!("{PARCIAL}.json"))
    {
        return false;
    }
    if rel == "proyectos/proyectos.json" {
        return false;
    }
    CARPETAS.iter().any(|c| rel.starts_with(c))
}

/// `limpio` de Kotlin: todo lo que no sea letra, cifra, `.`, `_` o `-`, a
/// `_`, por unidad UTF-16.
pub fn limpio(s: &str) -> String {
    s.encode_utf16()
        .map(|u| match char::from_u32(u as u32) {
            Some(c) if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') => c,
            _ => '_',
        })
        .collect()
}

/// Las rutas portatiles que aparecen en un texto (`Rutas.enTexto`, solo la
/// parte de `pixpin:files/`: lo local ya se paso a portatil antes).
pub fn en_texto(texto: &str) -> Vec<String> {
    const FIN: [char; 7] = ['"', ')', '\\', '\n', '<', '>', '\''];
    let mut salida = Vec::new();
    let mut desde = 0;
    while let Some(i) = texto[desde..].find(PORTATIL) {
        let inicio = desde + i + PORTATIL.len();
        let fin = texto[inicio..]
            .find(|c: char| FIN.contains(&c))
            .map(|j| inicio + j)
            .unwrap_or(texto.len());
        if fin > inicio {
            salida.push(texto[inicio..fin].to_string());
        }
        desde = fin;
    }
    salida
}

/// `RegistroDelChat.horaEn`: la primera fecha con sentido (2020-2100) que
/// lleve un id dentro, en trece cifras seguidas.
pub fn hora_en(id: &str) -> Option<i64> {
    let b = id.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let j = (i..b.len())
                .find(|&k| !b[k].is_ascii_digit())
                .unwrap_or(b.len());
            // `Regex("\\d{13}")` sin anclas: de un numero mas largo toma los
            // trozos de trece por la izquierda.
            let mut k = i;
            while k + 13 <= j {
                if let Ok(n) = id[k..k + 13].parse::<i64>()
                    && (1_577_836_800_000..=4_102_444_800_000).contains(&n)
                {
                    return Some(n);
                }
                k += 13;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

/// `Disco.aplicarMensajes`, la parte que no toca disco: `lista` son los
/// mensajes de este aparato (de todos los chats o de uno), `llegan` los que
/// vienen para `chat` ya normalizados. Devuelve la lista nueva y los
/// quitados.
pub fn aplicar_en_lista(
    lista: Vec<Json>,
    chat: &str,
    llegan: &[Json],
    quitar: &HashSet<String>,
) -> (Vec<Json>, Vec<Json>) {
    let mut por_clave: Vec<(String, &Json)> = Vec::new();
    for m in llegan {
        let k = kotlin::unico(m);
        // `associateBy`: el ultimo que llega con esa clave gana.
        match por_clave.iter_mut().find(|(x, _)| *x == k) {
            Some(p) => p.1 = m,
            None => por_clave.push((k, m)),
        }
    }
    let mut puestos = HashSet::new();
    let mut quitados = Vec::new();
    let mut salida = Vec::with_capacity(lista.len() + llegan.len());
    for m in lista {
        let clave = (kotlin::chat_de(&m) == chat).then(|| kotlin::unico(&m));
        match clave {
            Some(k) if por_clave.iter().any(|(x, _)| *x == k) => {
                if puestos.insert(k.clone()) {
                    let nuevo = por_clave.iter().find(|(x, _)| *x == k).map(|p| p.1);
                    if let Some(n) = nuevo {
                        let mut n = n.clone();
                        let recuerda = m
                            .como_objeto()
                            .and_then(|o| o.obtener("recuerdaEn"))
                            .cloned()
                            .unwrap_or(Json::Nulo);
                        kotlin::poner(&mut n, "recuerdaEn", recuerda);
                        for k in kotlin::AVISOS_QUE_VIAJAN {
                            let mio = m.como_objeto().and_then(|o| o.obtener(k));
                            let trae = n.como_objeto().is_some_and(|o| o.contiene(k));
                            if let Some(v) = mio.filter(|_| !trae) {
                                kotlin::poner(&mut n, k, v.clone());
                            }
                        }
                        salida.push(n);
                    }
                }
            }
            Some(k) if quitar.contains(&k) => quitados.push(m),
            _ => salida.push(m),
        }
    }
    for (k, m) in &por_clave {
        if !puestos.contains(k) {
            let mut n = (*m).clone();
            kotlin::poner(&mut n, "recuerdaEn", Json::Nulo);
            salida.push(n);
        }
    }
    (sin_registros_repetidos(salida), quitados)
}

/// `Disco.sinRegistrosRepetidos`: dos aparatos que repararon su chat por
/// separado ponen el mismo mensaje con el mismo id y senas distintas. Queda
/// el de la sena menor, la misma eleccion en los dos lados.
pub fn sin_registros_repetidos(lista: Vec<Json>) -> Vec<Json> {
    const PREFIJO: &str = "registro-";
    let es_registro = |m: &Json| kotlin::cadena(m, "id").is_some_and(|i| i.starts_with(PREFIJO));
    if lista.iter().filter(|m| es_registro(m)).count() < 2 {
        return lista;
    }
    let clave = |m: &Json| {
        (
            kotlin::chat_de(m),
            kotlin::cadena(m, "id").unwrap_or_default().to_string(),
        )
    };
    let mut grupos: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (i, m) in lista.iter().enumerate().filter(|(_, m)| es_registro(m)) {
        grupos.entry(clave(m)).or_default().push(i);
    }
    let mut fuera = HashSet::new();
    for idx in grupos.values().filter(|v| v.len() > 1) {
        let queda = idx
            .iter()
            .copied()
            .min_by(|a, b| {
                let sa = kotlin::de_chat(&lista[*a]).unwrap_or_default();
                let sb = kotlin::de_chat(&lista[*b]).unwrap_or_default();
                canonico::comparar_como_kotlin(&sa, &sb).then(a.cmp(b))
            })
            .unwrap_or(idx[0]);
        fuera.extend(idx.iter().copied().filter(|i| *i != queda));
    }
    lista
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !fuera.contains(i))
        .map(|(_, m)| m)
        .collect()
}

/// `Codigos.sellar(m, aparato)` y el numero de `Disco.sellar`, sobre los
/// mensajes de UN chat (en el orden en que estan). Devuelve los indices que
/// cambiaron.
pub fn sellar_chat(mensajes: &mut [Json], aparato: &str) -> Vec<usize> {
    let mut orden: Vec<usize> = (0..mensajes.len()).collect();
    orden.sort_by_key(|&i| kotlin::numero(&mensajes[i], "cuando").unwrap_or(0));
    let total = mensajes.len() as i64;
    let mut mayor = mensajes
        .iter()
        .filter_map(|m| kotlin::numero(m, "numero"))
        .max()
        .unwrap_or(0);
    let mut sin_numero = 0;
    let mut vistas = HashSet::new();
    let mut cambiados = Vec::new();
    for i in orden {
        let m = &mensajes[i];
        let antes = m.clone();
        let mut s = m.clone();
        if kotlin::cadena(&s, "uid").is_none() {
            kotlin::poner(&mut s, "uid", Json::cadena(kotlin::unico(m)));
        }
        if kotlin::cadena(&s, "aparato").is_none() && kotlin::cadena(&s, "letra").is_none() {
            kotlin::poner(&mut s, "aparato", Json::cadena(aparato));
        }
        let propio = kotlin::numero(m, "numero").unwrap_or(0);
        let mut n = if propio > 0 {
            propio
        } else {
            sin_numero += 1;
            sin_numero
        };
        let quien = kotlin::cadena(&s, "aparato")
            .or(kotlin::cadena(&s, "letra"))
            .unwrap_or_default()
            .to_string();
        if vistas.contains(&format!("{n}|{quien}")) && quien == aparato {
            n = mayor.max(total) + 1;
        }
        mayor = mayor.max(n);
        vistas.insert(format!("{n}|{quien}"));
        if n != kotlin::numero(&s, "numero").unwrap_or(0) {
            kotlin::poner(&mut s, "numero", Json::numero(n));
        }
        if s != antes {
            mensajes[i] = s;
            cambiados.push(i);
        }
    }
    cambiados
}

/// `Codigos.sellar(p)` de un proyecto: el codigo unico, la fecha de creacion
/// si su id la lleva y el codigo de cada hoja.
pub fn sellar_proyecto(p: &mut Json) {
    if kotlin::cadena(p, "uid").is_none() {
        let u = kotlin::unico_de_proyecto(p);
        kotlin::poner(p, "uid", Json::cadena(u));
    }
    if kotlin::numero(p, "creado").unwrap_or(0) <= 0 {
        let h = hora_en(kotlin::cadena(p, "id").unwrap_or_default()).unwrap_or(0);
        kotlin::poner(p, "creado", Json::numero(h));
    }
    if let Json::Objeto(o) = p
        && let Some(Json::Lista(hojas)) = o.obtener("hojas").cloned()
    {
        let hojas = hojas
            .into_iter()
            .map(|mut h| {
                if kotlin::cadena(&h, "uid").is_none() {
                    let u = kotlin::unico_de_hoja(&h);
                    kotlin::poner(&mut h, "uid", Json::cadena(u));
                }
                h
            })
            .collect();
        o.poner("hojas", Json::Lista(hojas));
    }
}

/// `Proyectos.actualizada(lista, nuevo)` para un proyecto: `antes` es el que
/// habia. Sin hojas repetidas, con las marcas de quitadas de los dos y sin
/// perder los codigos que ya tenia.
pub fn actualizado(antes: Option<&Json>, nuevo: &Json) -> Json {
    let mut p = nuevo.clone();
    // `sinHojasRepetidas`: la primera de cada id.
    let hojas: Vec<Json> = lista(&p, "hojas");
    let mut vistas = HashSet::new();
    let sin: Vec<Json> = hojas
        .iter()
        .filter(|h| vistas.insert(kotlin::cadena(h, "id").unwrap_or_default().to_string()))
        .cloned()
        .collect();
    if sin.len() != hojas.len() {
        kotlin::poner(&mut p, "hojas", Json::Lista(sin.clone()));
    }
    // `conMarcasDeQuitadas`.
    let hay: HashSet<String> = sin
        .iter()
        .filter_map(|h| kotlin::cadena(h, "id").map(str::to_string))
        .collect();
    let mut marcas: Vec<String> = Vec::new();
    let mut todas: Vec<String> = cadenas(&p, "quitadas");
    if let Some(a) = antes {
        todas.extend(cadenas(a, "quitadas"));
    }
    for m in todas {
        if !hay.contains(&m) && !marcas.contains(&m) {
            marcas.push(m);
        }
    }
    let tope = crate::mezcla::MARCAS_DE_QUITADAS;
    if marcas.len() > tope {
        marcas.drain(..marcas.len() - tope);
    }
    if marcas != cadenas(&p, "quitadas") {
        kotlin::poner(
            &mut p,
            "quitadas",
            Json::Lista(marcas.into_iter().map(Json::cadena).collect()),
        );
    }
    if let Some(a) = antes {
        if kotlin::cadena(&p, "uid").is_none()
            && let Some(u) = kotlin::cadena(a, "uid")
        {
            kotlin::poner(&mut p, "uid", Json::cadena(u));
        }
        if kotlin::numero(&p, "creado").unwrap_or(0) == 0 {
            let c = kotlin::numero(a, "creado").unwrap_or(0);
            if c != 0 {
                kotlin::poner(&mut p, "creado", Json::numero(c));
            }
        }
        if kotlin::cadena(&p, "aparato").is_none()
            && let Some(x) = kotlin::cadena(a, "aparato")
        {
            kotlin::poner(&mut p, "aparato", Json::cadena(x));
        }
        let hojas = lista(&p, "hojas");
        if hojas.iter().any(|h| kotlin::cadena(h, "uid").is_none()) {
            let suyos: HashMap<String, String> = lista(a, "hojas")
                .iter()
                .filter_map(|h| {
                    Some((
                        kotlin::cadena(h, "id")?.to_string(),
                        kotlin::cadena(h, "uid")?.to_string(),
                    ))
                })
                .collect();
            if !suyos.is_empty() {
                let hojas = hojas
                    .into_iter()
                    .map(|mut h| {
                        if kotlin::cadena(&h, "uid").is_none()
                            && let Some(u) = kotlin::cadena(&h, "id").and_then(|i| suyos.get(i))
                        {
                            kotlin::poner(&mut h, "uid", Json::cadena(u.clone()));
                        }
                        h
                    })
                    .collect();
                kotlin::poner(&mut p, "hojas", Json::Lista(hojas));
            }
        }
    }
    p
}

fn lista(o: &Json, clave: &str) -> Vec<Json> {
    o.como_objeto()
        .and_then(|x| x.obtener(clave))
        .and_then(Json::como_lista)
        .map(<[Json]>::to_vec)
        .unwrap_or_default()
}

fn cadenas(o: &Json, clave: &str) -> Vec<String> {
    lista(o, clave)
        .iter()
        .filter_map(|x| x.como_cadena().map(str::to_string))
        .collect()
}

/// Las marcas de borrado de unos mensajes que se van (`Disco.borradosEntre`).
/// Llevan su testigo (el resumen de lo que se fue, Android 0.245); quien lo
/// borra, con [marcas_de_quien].
pub fn marcas_de(chat: &str, quitados: &[Json], ahora: i64) -> Vec<Marca> {
    marcas_de_quien(chat, quitados, ahora, None)
}

/// [marcas_de] diciendo quien borra (`borradosEntre` con `quien`): con ello
/// el otro aparato dice «Borrado en ‹nombre›».
pub fn marcas_de_quien(
    chat: &str,
    quitados: &[Json],
    ahora: i64,
    quien: Option<&Aparato>,
) -> Vec<Marca> {
    quitados
        .iter()
        .map(|m| Marca {
            chat: chat.into(),
            // Uno aun sin sellar nacio aqui: su sena es la que le pondria el
            // sellado, con el codigo del aparato y no con su letra, que otro
            // del grupo podria tener (Android 29-nov-2026).
            sena: kotlin::de_chat(m)
                .or_else(|| {
                    let q = quien?;
                    let mut m = m.clone();
                    kotlin::poner(
                        &mut m,
                        "aparato",
                        Json::cadena(crate::grupo::codigo_de_aparato(&q.id)),
                    );
                    kotlin::de_chat(&m)
                })
                .unwrap_or_default(),
            cuando: ahora,
            uid: Some(kotlin::unico(m)),
            aparato: quien.map(|a| a.id.clone()),
            de_nombre: quien.map(|a| a.nombre.clone()),
            visto: Some(kotlin::resumen_de(m)),
            fin: false,
        })
        .collect()
}

/// Apunta una lapida en la carpeta `sincro` dada: la usa tambien quien
/// borra proyectos sin pasar por un `Disco`.
pub fn anotar_lapida_en(sincro: &Path, chat: &str, cuando: i64, aparato: &str) -> io::Result<()> {
    anadir_lineas(
        &sincro.join("chatsborrados.jsonl"),
        &[LapidaDeChat {
            chat: chat.into(),
            cuando,
            aparato: aparato.into(),
            ..Default::default()
        }],
    )?;
    diario_de_sincro(sincro).lapida(chat, diario::ALTA);
    Ok(())
}

/// Apunta la lapida entera, con su testigo y de quien es (Android 0.245,
/// `Disco.anotarLapida(l)`).
pub fn anotar_lapida_entera_en(sincro: &Path, l: &LapidaDeChat) -> io::Result<()> {
    // Tampoco de lo archivado aqui (Android 0.286): al desarchivarlo, la
    // lapida del otro se resuelve como siempre.
    let archivado = sincro
        .parent()
        .is_some_and(|raiz| crate::archivados::ids(raiz).contains(&l.chat));
    if crate::turno::es_local(Some(&l.chat)) || archivado {
        return Ok(());
    }
    anadir_lineas(&sincro.join("chatsborrados.jsonl"), std::slice::from_ref(l))?;
    diario_de_sincro(sincro).lapida(&l.chat, diario::ALTA);
    Ok(())
}

/// El diario de la carpeta de datos de `sincro` (su carpeta de arriba).
pub fn diario_de_sincro(sincro: &Path) -> Diario {
    Diario::de(sincro.parent().unwrap_or(sincro))
}

/// Quita las lapidas de un chat en la carpeta `sincro` dada: lo usa la
/// papelera al recuperar un proyecto sin pasar por un `Disco`. Sin esto, la
/// siguiente vuelta lo volveria a borrar nada mas recuperarlo.
pub fn quitar_lapida_en(sincro: &Path, chat: &str) -> io::Result<()> {
    let f = sincro.join("chatsborrados.jsonl");
    if !f.exists() {
        return Ok(());
    }
    let todas = leer_lineas::<LapidaDeChat>(&f);
    let quedan: Vec<LapidaDeChat> = todas.iter().filter(|l| l.chat != chat).cloned().collect();
    if quedan.len() == todas.len() {
        return Ok(());
    }
    escribir_lineas(&f, &quedan)?;
    diario_de_sincro(sincro).lapida(chat, diario::BAJA);
    Ok(())
}

/// Olvida lo acordado de un chat con todos los aparatos. Lo usa la papelera
/// al recuperar un proyecto entero: con la base de antes, las marcas de
/// borrado que el otro puso al borrarlo serian «un cambio suyo» y la vuelta
/// siguiente volveria a quitar sus mensajes uno a uno. Sin base, lo vivo
/// gana a lo borrado (`diferencia::plan`), que es lo que se quiere.
pub fn olvidar_bases_en(sincro: &Path, chat: &str) -> io::Result<()> {
    let Ok(otros) = std::fs::read_dir(sincro.join("base")) else {
        return Ok(());
    };
    let nombre = format!("{}.json", limpio(chat));
    for otro in otros.flatten().filter(|e| e.path().is_dir()) {
        let f = otro.path().join(&nombre);
        if f.is_file() {
            std::fs::remove_file(f)?;
        }
    }
    Ok(())
}

/// Apunta marcas de borrado en la carpeta `sincro` dada.
pub fn anotar_marcas_en(sincro: &Path, marcas: &[Marca]) -> io::Result<()> {
    if marcas.is_empty() {
        return Ok(());
    }
    anadir_lineas(&sincro.join("borrados.jsonl"), marcas)?;
    diario_de_sincro(sincro).marcas(marcas);
    Ok(())
}

/// Los indices de muchos chats del movil: cambiados sin apunte, no se sabe
/// de cual (`Diario.INDICES`).
pub const INDICES: [&str; 4] = [
    "guardados.jsonl",
    "proyectos/proyectos.json",
    diario::RUTA_DE_MARCAS,
    diario::RUTA_DE_LAPIDAS,
];

/// `fichero` relativo a `raiz`, con `/`. `None` si no esta dentro.
pub fn relativa(raiz: &Path, fichero: &Path) -> Option<String> {
    let r = fichero.strip_prefix(raiz).ok()?;
    let partes: Vec<String> = r
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    (!partes.is_empty()).then(|| partes.join("/"))
}

/// La ficha de lo llegado a medias (`<ruta>.parcial.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Parcial {
    resumen: String,
    largo: i64,
    cuando: i64,
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Escribe `bytes` en `f` y lo baja a disco antes de volver.
pub fn escribir_y_bajar(f: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut a = std::fs::File::create(f)?;
    a.write_all(bytes)?;
    a.sync_all()
}

/// **Una salida que no se cae** (`SalidaQueAguanta` de Android): escribe en
/// el fichero hasta el primer fallo (el disco lleno) y desde entonces tira lo
/// que le llega sin fallar. Asi quien recibe sigue leyendo los trozos del
/// cable hasta su cola y la conversacion no se descuadra; despues mira
/// [Aguanta::cerrar_y_bajar].
pub struct Aguanta {
    dentro: io::BufWriter<std::fs::File>,
    fallo: Option<io::Error>,
}

impl Aguanta {
    pub fn nuevo(f: std::fs::File) -> Aguanta {
        Aguanta {
            dentro: io::BufWriter::with_capacity(1 << 16, f),
            fallo: None,
        }
    }

    /// Lo que quede, a disco y bajado (`fsync`). El primer fallo, si lo hubo.
    pub fn cerrar_y_bajar(mut self) -> io::Result<()> {
        if let Some(e) = self.fallo.take() {
            return Err(e);
        }
        self.dentro.flush()?;
        let f = self.dentro.into_inner().map_err(|e| e.into_error())?;
        f.sync_all()
    }
}

impl Write for Aguanta {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.fallo.is_none()
            && let Err(e) = self.dentro.write_all(b)
        {
            self.fallo = Some(e);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fallo.is_none()
            && let Err(e) = self.dentro.flush()
        {
            self.fallo = Some(e);
        }
        Ok(())
    }
}

/// Los aparatos (por su raiz) que se quedaron sin sitio al recibir.
static SIN_ESPACIO: std::sync::Mutex<BTreeSet<PathBuf>> = std::sync::Mutex::new(BTreeSet::new());
/// El espacio libre que fingen las pruebas, por raiz.
static ESPACIO_FINGIDO: std::sync::Mutex<BTreeMap<PathBuf, u64>> =
    std::sync::Mutex::new(BTreeMap::new());

/// **Para las pruebas**: el espacio libre que se finge en el aparato de
/// `raiz` (`None`: el de verdad).
pub fn fingir_espacio(raiz: &Path, libre: Option<u64>) {
    if let Ok(mut m) = ESPACIO_FINGIDO.lock() {
        match libre {
            Some(b) => {
                m.insert(raiz.to_path_buf(), b);
            }
            None => {
                m.remove(raiz);
            }
        }
    }
}

/// Si en `carpeta` del aparato de `raiz` caben `bytes` mas el margen. Sin
/// saberlo, se intenta.
pub fn cabe(raiz: &Path, carpeta: &Path, bytes: u64) -> bool {
    let fingido = ESPACIO_FINGIDO
        .lock()
        .ok()
        .and_then(|m| m.get(raiz).copied());
    let libre = fingido.or_else(|| pindesk_sistema::archivos::espacio_libre(carpeta));
    match libre {
        None | Some(0) => true,
        Some(l) => l >= bytes.saturating_add(MARGEN_DE_ESPACIO),
    }
}

pub(crate) fn marcar_sin_espacio(raiz: &Path) {
    if let Ok(mut s) = SIN_ESPACIO.lock() {
        s.insert(raiz.to_path_buf());
    }
}

/// Si algo que llegaba al aparato de `raiz` no cupo desde la ultima vez que
/// se pregunto (y lo olvida).
pub fn tomar_sin_espacio(raiz: &Path) -> bool {
    SIN_ESPACIO
        .lock()
        .map(|mut s| s.remove(raiz))
        .unwrap_or(false)
}

/// Los resumenes que alguna base de esta vuelta dejo de senalar, por carpeta
/// de datos.
static SUELTOS: std::sync::Mutex<BTreeMap<PathBuf, HashSet<String>>> =
    std::sync::Mutex::new(BTreeMap::new());

fn sueltos_de<T>(raiz: &Path, con: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    let mut s = SUELTOS.lock().unwrap_or_else(|e| e.into_inner());
    con(s.entry(raiz.to_path_buf()).or_default())
}

/// Lo que se junta de lo acordado antes de escribirlo ([Disco::guardar_objetos_de_base]).
const OBJETOS_JUNTOS: usize = 8 << 20;

type ObjetosBuenos = HashMap<String, Sello>;

/// Los objetos ya comprobados, por carpeta de datos ([Disco::hay_objeto]).
static OBJETOS_BUENOS: std::sync::Mutex<BTreeMap<PathBuf, ObjetosBuenos>> =
    std::sync::Mutex::new(BTreeMap::new());

fn objetos_buenos<T>(raiz: &Path, con: impl FnOnce(&mut ObjetosBuenos) -> T) -> T {
    let mut s = OBJETOS_BUENOS.lock().unwrap_or_else(|e| e.into_inner());
    con(s.entry(raiz.to_path_buf()).or_default())
}

/// Para las pruebas: como un proceso recien abierto.
#[cfg(test)]
pub(crate) fn olvidar_objetos_buenos(raiz: &Path) {
    objetos_buenos(raiz, ObjetosBuenos::clear);
}

fn comprimido(t: &str) -> io::Result<Vec<u8>> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(t.as_bytes())?;
    gz.finish()
}

/// **Quita de `resumenes` los que salen entre comillas en `json`** (un
/// SHA-256 en hexadecimal, tal cual se escribe), sin descodificarlo.
pub fn quitar_nombrados(resumenes: &mut HashSet<String>, json: &str) {
    let mut antes = None;
    for (i, _) in json.match_indices('"') {
        // Cada comilla puede abrir o cerrar: se mira todo tramo de 64.
        if let Some(a) = antes
            && i - a == 65
        {
            resumenes.remove(&json[a + 1..i]);
        }
        antes = Some(i);
        if resumenes.is_empty() {
            return;
        }
    }
}

/// Quita de `resumenes` lo que nombre cualquier base de `carpeta`. `false`
/// si alguna no se pudo leer entera: entonces no se sabe.
fn quitar_los_de_las_bases(carpeta: &Path, resumenes: &mut HashSet<String>) -> bool {
    let Ok(l) = std::fs::read_dir(carpeta) else {
        return false;
    };
    for e in l {
        let Ok(p) = e.map(|e| e.path()) else {
            return false;
        };
        if p.is_dir() {
            if !quitar_los_de_las_bases(&p, resumenes) {
                return false;
            }
        } else if p.extension().is_some_and(|x| x == "json") {
            let Ok(t) = std::fs::read_to_string(&p) else {
                return false;
            };
            // A medias o a ceros: lo suyo no se sabe.
            if !(t.trim_start().starts_with('{') && t.trim_end().ends_with('}')) {
                return false;
            }
            quitar_nombrados(resumenes, &t);
        }
    }
    true
}

fn leer_lineas<T: for<'de> Deserialize<'de>>(f: &Path) -> Vec<T> {
    std::fs::read_to_string(f)
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn anadir_lineas<T: Serialize>(f: &Path, lineas: &[T]) -> io::Result<()> {
    if lineas.is_empty() {
        return Ok(());
    }
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p)?;
    }
    let mut texto = String::new();
    for l in lineas {
        texto.push_str(&serde_json::to_string(l).map_err(io::Error::other)?);
        texto.push('\n');
    }
    // Bajado al disco agrupando (paso 0 del almacen de Android).
    pindesk_sistema::duradero::anadir(f, texto.as_bytes())
}

fn escribir_lineas<T: Serialize>(f: &Path, lineas: &[T]) -> io::Result<()> {
    let mut texto = String::new();
    for l in lineas {
        texto.push_str(&serde_json::to_string(l).map_err(io::Error::other)?);
        texto.push('\n');
    }
    escribir_atomico(f, texto.as_bytes())
}

/// Un nombre de fichero con algo pegado detras (`x.gz` → `x.gz.sincro`).
pub fn con_sufijo(p: &Path, sufijo: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(sufijo);
    PathBuf::from(s)
}

/// Pone `tmp` en el sitio de `destino`, **sin que el destino deje de existir
/// en ningun momento**.
///
/// El `rename` de Rust en Windows es `MoveFileExW` con
/// `MOVEFILE_REPLACE_EXISTING`: ya sustituye un fichero que existe, de un
/// golpe, y es lo que se prueba primero. Si falla es porque alguien tiene el
/// destino abierto sin compartir el borrado, y entonces se escribe ENCIMA,
/// que es lo que hace el Kotlin del movil (`copyTo(overwrite = true)`).
///
/// Lo que **no** se hace es borrar el destino y volver a probar, que es lo
/// que hacia antes: entre el borrado y el segundo intento no habia fichero,
/// y si el segundo intento tambien fallaba —o el programa se caia ahi— no
/// quedaba nada. Este es el camino por el que se escriben `guardados.jsonl`
/// y los indices de `base/`: perderlo es perder la conversacion.
///
/// **Un PDF no se escribe encima nunca** (Android `57584116`): el lector
/// propio proyecta en memoria los grandes, y en Windows un fichero proyectado
/// no se deja sustituir, ni recortar, ni borrar, pero si cambiarle el
/// nombre. Asi que, si el `rename` no sale, el PDF de antes se **aparta**
/// (`<nombre>.apartado-<n>`, quien lo lee sigue viendolo), el nuevo ocupa su
/// sitio y el apartado se borra en cuanto se deja ([`barrer_apartados`]). Si
/// el nuevo no entrara, el de antes vuelve a su nombre. Solo con PDF: el resto
/// no se proyecta y asi el destino no deja de existir ni un instante.
///
/// **Bajado al disco** (paso 0 del almacen de Android, 13-dic-2026): el
/// temporal se baja antes de ponerlo en su sitio y el cambio de nombre es el
/// de `pindesk_sistema::duradero::renombrar` (en Windows `MoveFileExW` con
/// escritura directa); asi un apagon deja el de antes o el nuevo, no uno a
/// medias. Escribir encima, si hace falta, tambien se baja.
pub fn reemplazar(tmp: &Path, destino: &Path) -> io::Result<()> {
    pindesk_sistema::duradero::bajar(tmp)?;
    reemplazar_con(tmp, destino, &pindesk_sistema::duradero::renombrar)
}

fn reemplazar_con(
    tmp: &Path,
    destino: &Path,
    renombrar: &dyn Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    barrer_apartados();
    if renombrar(tmp, destino).is_ok() {
        return Ok(());
    }
    // Se lee ANTES de tocar el destino: si el temporal no esta (o no se
    // puede leer), el destino se queda como estaba y el error se cuenta.
    let datos = std::fs::read(tmp)?;
    let es_pdf = destino
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("pdf"));
    if es_pdf {
        if destino.exists() {
            let apartado = con_sufijo(destino, &format!(".apartado-{}", marca_unica()));
            if renombrar(destino, &apartado).is_ok() {
                if renombrar(tmp, destino).is_ok() {
                    if std::fs::remove_file(&apartado).is_err() {
                        apartados().push(apartado);
                    }
                    return Ok(());
                }
                // El de antes, a su nombre.
                let _ = renombrar(&apartado, destino);
            }
        }
        // Ni sustituir ni apartar: encima no (seria escribir en lo que se
        // esta leyendo). Se queda el de antes y se cuenta.
        return Err(io::Error::other(format!(
            "no se pudo sustituir {}",
            destino.display()
        )));
    }
    escribir_y_bajar(destino, &datos)?;
    let _ = std::fs::remove_file(tmp);
    Ok(())
}

/// Los PDF apartados por [`reemplazar`] que aun no se dejaban borrar.
static APARTADOS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn apartados() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    APARTADOS.lock().unwrap_or_else(|e| e.into_inner())
}

/// **Borra los PDF apartados** que ya se dejan (el lector los solto).
/// Barato si no hay ninguno; se llama en cada [`reemplazar`].
pub fn barrer_apartados() {
    let mut v = apartados();
    if !v.is_empty() {
        v.retain(|a| a.exists() && std::fs::remove_file(a).is_err());
    }
}

fn marca_unica() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{}-{ns:x}-{}",
        std::process::id(),
        CUENTA.fetch_add(1, Ordering::Relaxed)
    )
}

/// Escribe entero o nada, y bajado al disco: temporal bajado y cambio de
/// nombre ([`reemplazar`], que sabe apartar un PDF abierto).
pub fn escribir_atomico(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(p) = destino.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = con_sufijo(destino, ".tmp");
    // `reemplazar` lo baja antes de ponerlo en su sitio.
    std::fs::write(&tmp, bytes)?;
    reemplazar(&tmp, destino)
}

// ------------------------------------------------------ resumenes.txt

/// **`sincro/resumenes.txt` en memoria** (8-nov-2026): antes cada
/// [`Disco::archivos`] lo leia entero y, si habia medido algo (y con los
/// textos siempre), lo reescribia entero. Ahora se lee una vez por proceso
/// y se vuelve a leer solo si el fichero cambio por fuera (su tamano o su
/// fecha); se escribe solo si cambio algun resumen. El formato es el de
/// siempre: una linea `ruta\ttamano:fecha|resumen` por archivo.
pub struct Resumenes {
    ruta: PathBuf,
    dentro: std::sync::Mutex<DentroDeResumenes>,
}

#[derive(Default)]
struct DentroDeResumenes {
    /// El tamano y la fecha del fichero cuando se leyo o se escribio
    /// (`None` dentro: no estaba); `None`: aun no se leyo.
    sello: Option<Option<Sello>>,
    mapa: HashMap<String, String>,
}

/// Las de este proceso (una por carpeta de datos; pocas, salvo en pruebas).
static RESUMENES: std::sync::Mutex<Vec<std::sync::Arc<Resumenes>>> =
    std::sync::Mutex::new(Vec::new());
/// Cuantas se guardan como mucho: las pruebas crean muchas carpetas.
const TOPE_DE_RESUMENES: usize = 8;

type Sello = (u64, Option<std::time::SystemTime>);

fn sello_de(ruta: &Path) -> Option<Sello> {
    std::fs::metadata(ruta)
        .ok()
        .map(|m| (m.len(), m.modified().ok()))
}

fn leer_resumenes(ruta: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(ruta)
        .map(|t| {
            t.lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

impl Resumenes {
    /// La de `ruta`, al dia con el disco.
    pub fn de(ruta: &Path) -> std::sync::Arc<Resumenes> {
        let r = {
            let mut v = RESUMENES.lock().unwrap_or_else(|e| e.into_inner());
            match v.iter().position(|r| r.ruta == ruta) {
                Some(i) => {
                    // La ultima usada, al final.
                    let r = v.remove(i);
                    v.push(r.clone());
                    r
                }
                None => {
                    let r = std::sync::Arc::new(Resumenes {
                        ruta: ruta.to_path_buf(),
                        dentro: std::sync::Mutex::new(DentroDeResumenes::default()),
                    });
                    if v.len() >= TOPE_DE_RESUMENES {
                        v.remove(0);
                    }
                    v.push(r.clone());
                    r
                }
            }
        };
        r.al_dia();
        r
    }

    fn dentro(&self) -> std::sync::MutexGuard<'_, DentroDeResumenes> {
        self.dentro.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Si el fichero cambio por fuera (o no se leyo nunca), se relee.
    fn al_dia(&self) {
        let ahora = sello_de(&self.ruta);
        let mut d = self.dentro();
        if d.sello != Some(ahora) {
            d.mapa = leer_resumenes(&self.ruta);
            d.sello = Some(ahora);
        }
    }

    /// Lo apuntado de `rel` (`tamano:fecha|resumen`).
    pub fn get(&self, rel: &str) -> Option<String> {
        self.dentro().mapa.get(rel).cloned()
    }

    /// Apunta lo de `rel`. Devuelve si cambio algo (si hay que guardar).
    pub fn poner(&self, rel: &str, valor: String) -> bool {
        let mut d = self.dentro();
        if d.mapa.get(rel) == Some(&valor) {
            return false;
        }
        d.mapa.insert(rel.to_string(), valor);
        true
    }

    /// Lo escribe entero, como siempre.
    pub fn guardar(&self) -> io::Result<()> {
        let mut d = self.dentro();
        let texto: String = d.mapa.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
        escribir_atomico(&self.ruta, texto.as_bytes())?;
        d.sello = Some(sello_de(&self.ruta));
        Ok(())
    }
}

/// La fecha de un fichero en milisegundos, como `File.lastModified()`.
pub fn milis(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// SHA-256 de lo que se lea, a trozos.
pub fn sha256_de(entrada: &mut dyn Read) -> io::Result<String> {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = entrada.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(crate::hex::hex(&h.finalize()))
}

/// Para quien necesite un mapa ordenado de lo acordado.
pub fn mapa(m: &Mapa) -> std::collections::BTreeMap<String, String> {
    m.a_btree()
}

/// `Disco.etiquetaDe`: con que se nombra un archivo en la pantalla, por el
/// mensaje que lo trae (`#47·K7Q2 · Planta baja`).
pub fn etiqueta_de(m: &Json) -> String {
    let sena = kotlin::de_chat(m)
        .map(|s| format!("#{s} · "))
        .unwrap_or_default();
    let nombre = kotlin::cadena(m, "nombre").unwrap_or_default();
    let base: String = if !nombre.trim().is_empty() {
        nombre.to_string()
    } else {
        kotlin::cadena(m, "texto")
            .unwrap_or_default()
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_default()
            .chars()
            .take(60)
            .collect()
    };
    let base = if base.trim().is_empty() {
        kotlin::cadena(m, "clase")
            .unwrap_or_default()
            .to_lowercase()
    } else {
        base
    };
    sena + &base
}

/// Suma lo anotado de `chat` a lo de [`Disco::anotado_por_uid`]; una ruta que
/// ya esta (en otro chat) no se repite.
pub fn juntar_anotado(
    salida: &mut HashMap<String, Vec<(String, String)>>,
    chat: &str,
    rutas: Vec<String>,
) {
    for r in rutas {
        let nombre = r.rsplit('/').next().unwrap_or_default();
        if let Some(u) = crate::anotado::uid_del_nombre(nombre) {
            let l = salida.entry(u.to_string()).or_default();
            if !l.iter().any(|(_, x)| *x == r) {
                l.push((chat.to_string(), r.clone()));
            }
        }
    }
}

/// Lo de [`Disco::adjuntos_por_uid`] de unos mensajes portatiles.
pub fn adjuntos_por_uid_de(mensajes: &[Json]) -> HashMap<String, Option<String>> {
    mensajes
        .iter()
        .map(|m| {
            let r = kotlin::cadena(m, "ruta").and_then(|r| r.strip_prefix(PORTATIL));
            (kotlin::unico(m), r.map(str::to_string))
        })
        .collect()
}

/// `Disco.alcance`: los adjuntos de sus mensajes, lo que senalan (un lienzo,
/// una tabla, un croquis), lo del proyecto (su PDF, sus hojas) y, dentro de
/// cada lienzo o croquis, las fotos que lleva. Solo lo que existe.
pub fn alcance_de<D: Disco + ?Sized>(d: &D, chat: &str) -> io::Result<Vec<(String, String)>> {
    let mut salida: Vec<(String, String)> = Vec::new();
    let poner = |rel: Option<String>, etiqueta: &str, salida: &mut Vec<(String, String)>| {
        let Some(rel) = rel else { return };
        // Los marcadores de un lienzo, con el (`marcasJuntoA`, v0.96), y la
        // vista de cada uno (25-oct-2026).
        let marcas = crate::anotado::marcas_junto_a(&rel);
        let vistas = crate::anotado::vistas_junto_a(&rel);
        // Y sus pegatinas de comentario con lo que se les adjunto (3-nov).
        let comentarios = crate::anotado::comentarios_junto_a(&rel);
        let adjuntos: Vec<String> = comentarios
            .as_ref()
            .filter(|c| !c.contains(&format!("/{}", crate::anotado::PREFIJO)))
            .and_then(|c| std::fs::read_to_string(d.ruta(chat, c)).ok())
            .map(|t| crate::anotado::rutas_de_comentarios(&t))
            .unwrap_or_default();
        for r in std::iter::once(rel)
            .chain(marcas)
            .chain(vistas)
            .chain(comentarios)
            .chain(adjuntos)
        {
            if salida.iter().any(|(x, _)| *x == r) || !permitida(&r) {
                continue;
            }
            if !d.ruta(chat, &r).is_file() {
                continue;
            }
            salida.push((r, etiqueta.to_string()));
        }
    };
    // Lo anotado sobre los adjuntos (PDF suelto, Word, libro), nombrado por
    // el codigo del mensaje: tinta, marcadores, espacios, maqueta, voz y
    // sitio. Una sola lectura de la carpeta por vuelta, como `porUid`.
    let lista_anotado = d.anotado(chat);
    let anotado = crate::anotado::por_uid(lista_anotado.iter().map(String::as_str));
    let dibujo = |id: Option<&str>| id.map(|i| format!("pins/draw/{i}.excalidraw.gz"));
    let croquis = |id: Option<&str>| id.map(|i| format!("croquis3d/{i}.croquis.gz"));
    let tabla = |id: Option<&str>| id.map(|i| format!("tablas/{}.json", limpio(i)));
    // Donde vive cada mensaje, si alguna fila cita alguno.
    let mut citados: Option<HashMap<String, (String, Option<String>)>> = None;
    let mut anotados: Option<HashMap<String, Vec<(String, String)>>> = None;
    for m in d.mensajes(chat)? {
        let etiqueta = etiqueta_de(&m);
        for rel in en_texto(&m.a_texto()) {
            poner(Some(rel), &etiqueta, &mut salida);
        }
        // La ruta del adjunto, ENTERA (Android `alcanceCon`, 1-oct-2026):
        // `en_texto` corta en `)` por los enlaces de Markdown, y «Clase
        // (1).mp4» se quedaba en «Clase (1»: no viajaba nunca y el otro lo
        // volvia a mandar en cada vuelta.
        if let Some(rel) = kotlin::cadena(&m, "ruta").and_then(|r| r.strip_prefix(PORTATIL)) {
            poner(Some(rel.to_string()), &etiqueta, &mut salida);
        }
        // Lo anotado con su codigo, de CUALQUIER mensaje (4-nov-2026,
        // Android `alcanceCon`): antes solo de un adjunto o una nota, y la
        // revision de urgencia de una lista de tareas (`.urgencia.json`), sus
        // pegatinas y lo adjuntado a ellas no viajaban. Lo que se borra con
        // el mensaje sigue siendo solo lo de [`crate::anotado::lleva_anotado`].
        if let Some(l) = anotado.get(&kotlin::unico(&m)) {
            for rel in l {
                poner(Some(rel.clone()), &etiqueta, &mut salida);
            }
        }
        // (Mesa v3, decision 4) **Lo que cita una fila viaja con su chat**: el
        // archivo enlazado y lo anotado encima, aunque su mensaje viva en
        // otro chat, se haya borrado o no este en este aparato.
        let texto = kotlin::cadena(&m, "texto");
        for uid in crate::registros::citas(texto) {
            let suyo = citados
                .get_or_insert_with(|| d.donde_estan(chat))
                .get(&uid)
                .cloned();
            if suyo.as_ref().is_some_and(|(c, _)| c == chat) {
                continue;
            }
            let anotado = anotados.get_or_insert_with(|| d.anotado_por_uid(chat));
            for (_, rel) in anotado.get(&uid).into_iter().flatten() {
                poner(Some(rel.clone()), &etiqueta, &mut salida);
            }
            poner(suyo.and_then(|(_, r)| r), &etiqueta, &mut salida);
        }
        for rel in crate::registros::rutas_de(texto) {
            poner(Some(rel), &etiqueta, &mut salida);
        }
        let referencia = kotlin::cadena(&m, "referencia");
        match kotlin::cadena(&m, "clase").unwrap_or_default() {
            "DIBUJO" | "PAGINA" => poner(dibujo(referencia), &etiqueta, &mut salida),
            "IMAGEN" => {
                let foto = format!("foto-{}", kotlin::cadena(&m, "id").unwrap_or_default());
                poner(
                    dibujo(Some(referencia.unwrap_or(&foto))),
                    &etiqueta,
                    &mut salida,
                )
            }
            "TABLA" => poner(tabla(referencia), &etiqueta, &mut salida),
            "CROQUIS" => poner(croquis(referencia), &etiqueta, &mut salida),
            "ARCHIVO" => {
                let id = kotlin::cadena(&m, "id").unwrap_or_default().to_string();
                let mut i = 0;
                loop {
                    let rel = format!("tablas/{}.json", limpio(&format!("libro-{id}-{i}")));
                    if !d.ruta(chat, &rel).exists() {
                        break;
                    }
                    poner(Some(rel), &etiqueta, &mut salida);
                    i += 1;
                }
            }
            _ => {}
        }
    }
    if let Some(p) = d.proyecto_portatil(chat)? {
        let nombre = kotlin::cadena(&p, "nombre").unwrap_or_default().to_string();
        for rel in en_texto(&p.a_texto()) {
            poner(Some(rel), &nombre, &mut salida);
        }
        // Los marcadores y espacios de su PDF, con el codigo del proyecto.
        if let Some(l) = anotado.get(&kotlin::unico_de_proyecto(&p)) {
            for rel in l {
                poner(Some(rel.clone()), &nombre, &mut salida);
            }
        }
        let lista = |k: &str| {
            p.como_objeto()
                .and_then(|o| o.obtener(k))
                .and_then(Json::como_lista)
                .map(<[Json]>::to_vec)
                .unwrap_or_default()
        };
        for h in lista("hojas") {
            let n = kotlin::cadena(&h, "nombre").unwrap_or_default();
            let e = if n.trim().is_empty() {
                nombre.as_str()
            } else {
                n
            };
            poner(dibujo(kotlin::cadena(&h, "dibujo")), e, &mut salida);
            poner(tabla(kotlin::cadena(&h, "tabla")), e, &mut salida);
            poner(croquis(kotlin::cadena(&h, "croquis")), e, &mut salida);
            // Los comentarios de una hoja `nota`, con el codigo de la hoja.
            if let Some(l) = anotado.get(&kotlin::unico_de_hoja(&h)) {
                for rel in l {
                    poner(Some(rel.clone()), e, &mut salida);
                }
            }
        }
        for c in lista("croquis") {
            poner(croquis(c.como_cadena()), &nombre, &mut salida);
        }
    }
    // Lo que llevan dentro los lienzos y los croquis: sus fotos, en el orden
    // en que salieron, como la cola de Kotlin.
    let mut i = 0;
    while i < salida.len() {
        let (rel, etiqueta) = salida[i].clone();
        i += 1;
        if !es_texto(&rel) {
            continue;
        }
        let Ok(texto) = d.texto_de(chat, &rel) else {
            continue;
        };
        for dentro in en_texto(&texto) {
            poner(Some(dentro), &etiqueta, &mut salida);
        }
    }
    Ok(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_borrado_sin_sellar_lleva_la_sena_con_el_codigo_del_aparato() {
        // `LetraRepetidaTest` de Android: no con su letra, que otro del grupo
        // podria tener.
        let m = Json::analizar(r#"{"id":"x","cuando":5,"clase":"NOTA","texto":"x","numero":7}"#)
            .unwrap();
        let yo = Aparato {
            id: "id-phone".into(),
            nombre: "MaxPhone".into(),
            letra: Some("a".into()),
            desde: 200,
            ..Default::default()
        };
        let mk = &marcas_de_quien(GENERAL, std::slice::from_ref(&m), 9, Some(&yo))[0];
        assert_eq!(
            mk.sena,
            format!("7·{}", crate::grupo::codigo_de_aparato("id-phone"))
        );
        assert_eq!(mk.aparato.as_deref(), Some("id-phone"));
        // Sin saber quien, como antes: sin sena.
        assert_eq!(marcas_de(GENERAL, &[m], 9)[0].sena, "");
    }

    #[test]
    fn los_resumenes_se_leen_una_vez_y_se_releen_si_cambian_por_fuera() {
        let d = std::env::temp_dir().join(format!("pixpin-resumenes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let ruta = d.join("resumenes.txt");
        // El formato de siempre, escrito por una version de antes.
        std::fs::write(&ruta, "pins/a.png\t10:5|aaa\n").unwrap();
        let r = Resumenes::de(&ruta);
        assert_eq!(r.get("pins/a.png").as_deref(), Some("10:5|aaa"));
        // Caso negativo: lo mismo no cuenta como cambio.
        assert!(!r.poner("pins/a.png", "10:5|aaa".into()));
        assert!(r.poner("pins/b.png", "20:6|bbb".into()));
        r.guardar().unwrap();
        let escrito = std::fs::read_to_string(&ruta).unwrap();
        assert!(escrito.contains("pins/a.png\t10:5|aaa\n"));
        assert!(escrito.contains("pins/b.png\t20:6|bbb\n"));
        // La misma, sin releer: lo de memoria.
        let otra = Resumenes::de(&ruta);
        assert_eq!(otra.get("pins/b.png").as_deref(), Some("20:6|bbb"));
        // Otro programa la cambia (otro tamano): se relee.
        std::fs::write(&ruta, "pins/c.png\t30:7|ccc\n").unwrap();
        let otra = Resumenes::de(&ruta);
        assert_eq!(otra.get("pins/c.png").as_deref(), Some("30:7|ccc"));
        assert_eq!(otra.get("pins/b.png"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn solo_se_escribe_dentro_de_las_carpetas_de_pindesk() {
        assert!(!permitida("../../etc/passwd"));
        assert!(!permitida("guardados.jsonl"));
        assert!(!permitida("proyectos/proyectos.json"));
        assert!(!permitida("sincro/identidad.json"));
        assert!(!permitida(r"guardados\..\x"));
        assert!(!permitida("pins/draw/d1.excalidraw.gz.sincro"));
        assert!(permitida("guardados/1_foto.jpg"));
        assert!(permitida("pins/draw/d1.excalidraw.gz"));
    }

    #[test]
    fn las_rutas_se_encuentran_en_el_texto() {
        let t = r#"{"a":"pixpin:files/guardados/x.pdf","b":"(pixpin:files/pins/y.png)","c":"pixpin:files/"}"#;
        assert_eq!(en_texto(t), ["guardados/x.pdf", "pins/y.png"]);
    }

    #[test]
    fn la_hora_de_un_id_es_la_primera_con_sentido() {
        assert_eq!(hora_en("hoja-1726243200000"), Some(1_726_243_200_000));
        assert_eq!(
            hora_en("x-0000000000001-1726000000000"),
            Some(1_726_000_000_000)
        );
        assert_eq!(hora_en("pr-1"), None);
    }

    #[test]
    fn limpio_es_el_de_kotlin() {
        assert_eq!(limpio("../a b/ñ"), ".._a_b__");
        assert_eq!(limpio("id-tab_1.x"), "id-tab_1.x");
    }

    fn carpeta_de_prueba(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixpin-disco-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn reemplazar_pone_lo_nuevo_en_el_sitio_de_lo_viejo() {
        let d = carpeta_de_prueba("reemplazar");
        let (tmp, destino) = (d.join("x.tmp"), d.join("x"));
        std::fs::write(&destino, b"viejo").unwrap();
        std::fs::write(&tmp, b"nuevo").unwrap();
        reemplazar(&tmp, &destino).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b"nuevo");
        assert!(!tmp.exists(), "el temporal no se queda por ahi");
    }

    #[test]
    fn las_pegatinas_que_llegan_se_suman_a_las_de_aqui() {
        use pindesk_comentarios::{Ancla, Pegatinas, Quien, Tipo, fichero};
        let d = carpeta_de_prueba("pegatinas");
        let q = |a: &str| Quien {
            autor: a.into(),
            aparato: a.into(),
        };
        let mut base = Pegatinas::default();
        let id = base.poner(Tipo::Urgente, Ancla::pagina(0, 1.0, 2.0), &q("pc"), 100);
        let mut aqui = base.clone();
        aqui.escribir(&id, &q("pc"), 200, "desde aqui", vec![]);
        let mut llega = base.clone();
        llega.escribir(&id, &q("and"), 150, "desde el movil", vec![]);
        let rel = "pins/draw/anot-ABCDE23456.comentarios.json";
        let (tmp, destino) = (d.join("c.sincro"), d.join("c.json"));
        std::fs::write(&destino, fichero::escribir("", &aqui).unwrap()).unwrap();
        std::fs::write(&tmp, fichero::escribir("", &llega).unwrap()).unwrap();
        juntar_comentarios(rel, &destino, &tmp).unwrap();
        let p = fichero::leer(&std::fs::read_to_string(&tmp).unwrap()).unwrap();
        assert_eq!(p.get(&id).unwrap().entradas().count(), 2);
        // Caso negativo: los comentarios de una nota sin pegatinas pasan
        // como siempre (gana lo que llega), y otro fichero no se toca.
        std::fs::write(&destino, r#"{"comentarios":[{"id":"x"}]}"#).unwrap();
        std::fs::write(&tmp, r#"{"comentarios":[]}"#).unwrap();
        juntar_comentarios(rel, &destino, &tmp).unwrap();
        assert_eq!(
            std::fs::read_to_string(&tmp).unwrap(),
            r#"{"comentarios":[]}"#
        );
        std::fs::write(&tmp, b"foto").unwrap();
        juntar_comentarios("pins/draw/anot-ABCDE23456.marcas", &destino, &tmp).unwrap();
        assert_eq!(std::fs::read(&tmp).unwrap(), b"foto");
    }

    #[test]
    fn una_leccion_que_llega_se_junta_con_la_de_aqui_y_lo_demas_no_se_toca() {
        use pindesk_lecciones::{Leccion, Repaso};
        let d = carpeta_de_prueba("leccion");
        let base = Leccion::nueva("k", 1000, "Revisar puntales");
        // Aqui: me volvio a pasar, mas tarde que lo que llega.
        let aqui = Repaso::repetida(&base, 9000);
        let llega = Leccion {
            tocada: 5000,
            etiquetas: vec!["obra".into()],
            ..base
        };
        let (tmp, destino) = (d.join("k.leccion.sincro"), d.join("k.leccion"));
        std::fs::write(&destino, aqui.escribir()).unwrap();
        std::fs::write(&tmp, llega.escribir()).unwrap();
        juntar_leccion("guardados/lecciones/k.leccion", &destino, &tmp).unwrap();
        let junta = Leccion::leer(&std::fs::read_to_string(&tmp).unwrap()).unwrap();
        assert_eq!(
            junta.repeticiones,
            vec![9000],
            "la repeticion de aqui no se pierde"
        );
        assert_eq!(junta.etiquetas, vec!["obra"], "ni la etiqueta de alli");
        // Caso negativo: un archivo que no es una leccion pasa tal cual.
        std::fs::write(&tmp, b"foto").unwrap();
        juntar_leccion("guardados/foto.jpg", &destino, &tmp).unwrap();
        assert_eq!(std::fs::read(&tmp).unwrap(), b"foto");
    }

    #[test]
    fn si_no_se_puede_sustituir_lo_que_habia_sigue_entero() {
        // Caso negativo y razon de ser del arreglo: antes, cuando el primer
        // `rename` fallaba se BORRABA el destino para volver a probar, y si
        // el segundo intento tampoco salia no quedaba nada. Este es el camino
        // por el que se escribe `guardados.jsonl`: era perder el chat entero.
        let d = carpeta_de_prueba("reemplazar-falla");
        let destino = d.join("guardados.jsonl");
        std::fs::write(&destino, b"la conversacion\n").unwrap();
        let tmp = d.join("no-esta.tmp");
        assert!(
            reemplazar(&tmp, &destino).is_err(),
            "no hay con que sustituir"
        );
        assert_eq!(
            std::fs::read(&destino).unwrap(),
            b"la conversacion\n",
            "lo que habia no se toca si no hay con que sustituirlo"
        );
    }

    /// El `rename` de Windows con `bloqueado` proyectado: no se deja
    /// sustituir (que es borrarlo), pero si cambiarle el nombre.
    fn como_windows(bloqueado: &Path) -> impl Fn(&Path, &Path) -> io::Result<()> + '_ {
        move |a: &Path, b: &Path| {
            if b == bloqueado && b.exists() {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(a, b)
        }
    }

    #[test]
    fn un_pdf_proyectado_se_aparta_y_no_se_escribe_encima() {
        let d = carpeta_de_prueba("reemplazar-pdf");
        let (tmp, destino) = (d.join("plano.pdf.sincro"), d.join("plano.pdf"));
        std::fs::write(&destino, b"viejo").unwrap();
        std::fs::write(&tmp, b"nuevo").unwrap();
        reemplazar_con(&tmp, &destino, &como_windows(&destino)).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b"nuevo");
        assert!(!tmp.exists());
        // En Linux el apartado se deja borrar al momento: no queda nada.
        let quedan: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().collect();
        assert_eq!(quedan.len(), 1);
    }

    #[test]
    fn un_pdf_que_no_se_deja_ni_apartar_sigue_entero() {
        // Caso negativo: sin poder apartarlo, el de antes no se pisa (el
        // `copyTo(overwrite)` del movil daba SIGBUS al lector).
        let d = carpeta_de_prueba("reemplazar-pdf-quieto");
        let (tmp, destino) = (d.join("a.pdf.sincro"), d.join("a.pdf"));
        std::fs::write(&destino, b"viejo").unwrap();
        std::fs::write(&tmp, b"nuevo").unwrap();
        let nada = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(reemplazar_con(&tmp, &destino, &nada).is_err());
        assert_eq!(std::fs::read(&destino).unwrap(), b"viejo");
        // Lo que no es PDF sigue como siempre: encima.
        let (tmp, destino) = (d.join("g.tmp"), d.join("guardados.jsonl"));
        std::fs::write(&destino, b"viejo").unwrap();
        std::fs::write(&tmp, b"nuevo").unwrap();
        reemplazar_con(&tmp, &destino, &nada).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b"nuevo");
    }

    #[test]
    fn escribir_atomico_no_deja_nada_a_medias_ni_temporales() {
        let d = carpeta_de_prueba("atomico");
        let f = d.join("sub").join("base.json");
        escribir_atomico(&f, b"{}").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"{}");
        assert!(!con_sufijo(&f, ".tmp").exists());
    }
}
