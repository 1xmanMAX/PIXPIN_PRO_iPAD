//! **Lo que contiene un contenedor del chat, y borrarlo entero** (Android
//! 0.246, `guardados/Contenedores.kt`, `docs/sincro-borrados.md` §2.9 y la
//! guia para Windows §10.5).
//!
//! El usuario: «borro una clase grabada y solo se borra el contenedor: lo de
//! dentro se queda suelto en el chat y aparecen de golpe unos 20 mensajes».
//! Una clase (o una reunion presencial) es una **carpeta de grabacion**
//! (`carpeta_de_paginas`, `tipo: "grabacion"`) mas una nota de voz, su video,
//! sus capturas, sus fotos y sus clips, **cada uno un mensaje normal**; cada
//! pieza dice de que nota es (`enGrabacion.de`). Borrar quitaba solo la
//! tarjeta, y el chat enseña suelto lo que no tiene su carpeta al lado.
//!
//! Ahora, como en Android:
//!
//! - [plan]: lo que se va al borrar unos mensajes que llevan contenedores.
//!   Su contenido, a cualquier profundidad y del mismo chat: sus paginas, lo
//!   de sus subcuadernos, y en una grabacion su `voz`, su `video` y todo lo
//!   enlazado a su nota (`enGrabacion.de`, sus `capturas`, su `video`, sus
//!   `clips`) aunque no este en la carpeta; y los comentarios que contestan
//!   a cualquiera de ellos. **Lo que tambien esta en otro contenedor que se
//!   queda, se queda.**
//! - [grupos_para_la_papelera]: a la papelera van juntos, una entrada por
//!   contenedor.
//! - [huerfanos]: lo de una clase que perdio su carpeta se junta en un grupo
//!   («Clase sin contenedor»).
//!
//! El cable no cambia: cada pieza deja su marca con su testigo. Todo esto es
//! puro (sin disco).

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::Value;

use crate::carpeta_de_paginas::{self, Carpeta};
use crate::cuaderno::{Clase, Mensaje};

/// El campo con que una pieza dice de que nota de clase es.
pub const EN_GRABACION: &str = "enGrabacion";
/// Y el de una foto hecha para una grabacion.
pub const PARA_GRABACION: &str = "paraGrabacion";

/// Si `m` contiene otros mensajes: una carpeta del chat (cuaderno,
/// subcuaderno, grabacion).
pub fn es_contenedor(m: &Mensaje) -> bool {
    carpeta_de_paginas::es_carpeta(m)
}

/// De que nota de clase cuelga `m` (`enGrabacion.de`), o nada.
pub fn nota_de_la_pieza(m: &Mensaje) -> Option<&str> {
    m.resto
        .get(EN_GRABACION)?
        .get("de")?
        .as_str()
        .filter(|s| !s.trim().is_empty())
}

/// Si `m` es la nota de voz de una clase (`EstudiarClase.esDeUnaClase`).
pub fn es_de_una_clase(m: &Mensaje) -> bool {
    m.clase == Some(Clase::Voz)
        && (m.resto.get("grabacion").and_then(Value::as_str) == Some("clase")
            || m.resto
                .get(crate::clase::CAPTURAS)
                .is_some_and(|v| !v.is_null()))
}

/// Si `m` es la nota de una grabacion (lleva `grabacion`).
fn es_nota_de_grabacion(m: &Mensaje) -> bool {
    es_de_una_clase(m) || m.resto.get("grabacion").is_some_and(|v| !v.is_null())
}

/// Los `id` que la nota de una clase dice llevar: sus capturas, su video y
/// sus clips.
fn enlazados_de_la_nota(voz: &Mensaje) -> Vec<String> {
    let mut v: Vec<String> = crate::clase::capturas_de(&voz.resto)
        .into_iter()
        .map(|(_, id)| id)
        .collect();
    if let Some(id) = voz
        .resto
        .get("video")
        .and_then(|x| x.get("id"))
        .and_then(Value::as_str)
    {
        v.push(id.to_string());
    }
    v.extend(
        crate::presencial::clips_de(&voz.resto)
            .into_iter()
            .map(|c| c.id),
    );
    v
}

/// **Lo que va a borrarse**: `elegidos` (lo que el usuario eligio) y
/// `contenido` (lo que cuelga de ellos y no eligio).
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub elegidos: Vec<Mensaje>,
    pub contenido: Vec<Mensaje>,
    pub nombre: String,
    /// Si alguno es una clase o reunion grabada.
    pub de_grabacion: bool,
}

impl Plan {
    /// Las fotos de dentro: lo que se puede conservar en el chat.
    pub fn fotos(&self) -> Vec<&Mensaje> {
        self.contenido
            .iter()
            .filter(|m| m.clase == Some(Clase::Imagen))
            .collect()
    }

    /// Si hay algo mas que lo elegido: entonces se pregunta.
    pub fn con_contenido(&self) -> bool {
        !self.contenido.is_empty()
    }

    /// Cuantos elementos se van con lo elegido.
    pub fn cuantos(&self) -> usize {
        self.contenido.len()
    }

    /// Lo que se borra de verdad: todo, o todo menos las fotos.
    pub fn a_borrar(&self, conservar_fotos: bool) -> Vec<&Mensaje> {
        self.elegidos
            .iter()
            .chain(
                self.contenido
                    .iter()
                    .filter(|m| !conservar_fotos || m.clase != Some(Clase::Imagen)),
            )
            .collect()
    }
}

/// **El plan de borrar `elegidos`** de `todos` (el chat entero). Sin ningun
/// contenedor entre ellos, el plan no lleva contenido y se borra como
/// siempre.
pub fn plan(elegidos: &[Mensaje], todos: &[Mensaje]) -> Plan {
    let ids: HashSet<&str> = elegidos.iter().map(|m| m.id.as_str()).collect();
    let dentro: Vec<Mensaje> = contenido_de(elegidos, todos)
        .into_iter()
        .filter(|m| !ids.contains(m.id.as_str()))
        .collect();
    let raiz = elegidos
        .iter()
        .find(|m| es_contenedor(m))
        .or(elegidos.first());
    Plan {
        elegidos: elegidos.to_vec(),
        contenido: dentro,
        nombre: raiz.map(nombre_de).unwrap_or_default(),
        de_grabacion: elegidos
            .iter()
            .any(|m| carpeta_de_paginas::es_grabacion(m) || es_de_una_clase(m)),
    }
}

/// El nombre de un contenedor para decirlo: el suyo, o la primera linea de
/// su texto.
pub fn nombre_de(m: &Mensaje) -> String {
    let n = m.nombre.trim();
    let n = n.strip_suffix(".m4a").unwrap_or(n);
    if !n.is_empty() {
        return n.to_string();
    }
    m.texto
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.chars().take(60).collect())
        .unwrap_or_default()
}

/// **Todo lo que cuelga de `raices`** en `todos`, sin ellas, en el orden de
/// `todos` (`Contenedores.contenidoDe`). Lo que tambien esta en un
/// contenedor que se queda no se cuenta.
pub fn contenido_de(raices: &[Mensaje], todos: &[Mensaje]) -> Vec<Mensaje> {
    if raices.is_empty() {
        return Vec::new();
    }
    let chats: HashSet<Option<&str>> = raices.iter().map(|m| m.proyecto.as_deref()).collect();
    let del_chat: Vec<&Mensaje> = todos
        .iter()
        .filter(|m| chats.contains(&m.proyecto.as_deref()))
        .collect();
    let por_id: HashMap<&str, &Mensaje> = del_chat.iter().map(|m| (m.id.as_str(), *m)).collect();
    let raiz: HashSet<String> = raices.iter().map(|m| m.id.clone()).collect();
    let mut de_por_nota: HashMap<&str, Vec<String>> = HashMap::new();
    let mut respuestas: HashMap<&str, Vec<String>> = HashMap::new();
    let mut contenido_por: HashMap<String, Vec<String>> = HashMap::new();
    for m in &del_chat {
        if let Some(n) = nota_de_la_pieza(m) {
            de_por_nota.entry(n).or_default().push(m.id.clone());
        }
        if let Some(r) = m.responde_a.as_deref() {
            respuestas.entry(r).or_default().push(m.id.clone());
        }
        if let Some(c) = Carpeta::de_mensaje(m) {
            for p in c.paginas {
                contenido_por.entry(p.id).or_default().push(m.id.clone());
            }
        }
    }
    let mut excluidos: HashSet<String> = HashSet::new();
    loop {
        let mut alcanzados: Vec<String> = raices.iter().map(|m| m.id.clone()).collect();
        let mut vistos: HashSet<String> = alcanzados.iter().cloned().collect();
        let mut pendientes: VecDeque<String> = alcanzados.iter().cloned().collect();
        while let Some(id) = pendientes.pop_front() {
            let Some(m) = por_id.get(id.as_str()) else {
                continue;
            };
            let mut hijos: Vec<String> = Vec::new();
            if let Some(c) = Carpeta::de_mensaje(m) {
                hijos.extend(c.paginas.iter().map(|p| p.id.clone()));
                if c.es_grabacion() && !c.voz.is_empty() {
                    hijos.push(c.voz.clone());
                }
                if c.es_grabacion() && !c.video.is_empty() {
                    hijos.push(c.video.clone());
                }
            }
            if es_nota_de_grabacion(m) {
                hijos.extend(de_por_nota.get(m.id.as_str()).cloned().unwrap_or_default());
                hijos.extend(enlazados_de_la_nota(m));
            }
            hijos.extend(respuestas.get(m.id.as_str()).cloned().unwrap_or_default());
            for h in hijos {
                if !excluidos.contains(&h)
                    && por_id.contains_key(h.as_str())
                    && vistos.insert(h.clone())
                {
                    alcanzados.push(h.clone());
                    pendientes.push_back(h);
                }
            }
        }
        // Lo que esta tambien en una carpeta que no se borra, se queda (y lo
        // suyo con ello).
        let anclados: HashSet<String> = alcanzados
            .iter()
            .filter(|id| {
                !raiz.contains(*id)
                    && contenido_por
                        .get(*id)
                        .is_some_and(|cs| cs.iter().any(|c| !vistos.contains(c)))
            })
            .cloned()
            .collect();
        if anclados.is_empty() {
            return del_chat
                .iter()
                .filter(|m| vistos.contains(&m.id) && !raiz.contains(&m.id))
                .map(|m| (*m).clone())
                .collect();
        }
        excluidos.extend(anclados);
    }
}

/// **Que va junto en la papelera** (`Contenedores.gruposParaLaPapelera`): de
/// `idos`, el `id` de cada uno al `id` de su contenedor mas de fuera que
/// tambien se fue, segun `antes`. El contenedor no se apunta a si mismo.
pub fn grupos_para_la_papelera(idos: &[Mensaje], antes: &[Mensaje]) -> HashMap<String, String> {
    if idos.len() < 2 {
        return HashMap::new();
    }
    let ido: HashSet<&str> = idos.iter().map(|m| m.id.as_str()).collect();
    let raices: Vec<&Mensaje> = idos
        .iter()
        .filter(|m| es_contenedor(m) || es_de_una_clase(m))
        .collect();
    if raices.is_empty() {
        return HashMap::new();
    }
    let mut dentro_de_otra: HashSet<String> = HashSet::new();
    for r in &raices {
        for m in contenido_de(std::slice::from_ref(*r), antes) {
            if m.id != r.id {
                dentro_de_otra.insert(m.id);
            }
        }
    }
    let mut de_fuera: Vec<&Mensaje> = raices
        .into_iter()
        .filter(|r| !dentro_de_otra.contains(&r.id))
        .collect();
    // Los contenedores delante de las notas sueltas.
    de_fuera.sort_by_key(|r| !es_contenedor(r));
    let mut salida = HashMap::new();
    for r in de_fuera {
        for m in contenido_de(std::slice::from_ref(r), antes) {
            if ido.contains(m.id.as_str()) && m.id != r.id && !salida.contains_key(&m.id) {
                salida.insert(m.id, r.id.clone());
            }
        }
    }
    salida
}

/// **Conservar las fotos en el chat**: se quedan como mensajes sueltos de
/// verdad, sin `enGrabacion` ni `paraGrabacion` (apuntaban a una nota que
/// ya no esta). Devuelve si cambio algo.
pub fn soltar_de_la_grabacion(m: &mut Mensaje) -> bool {
    let a = m.resto.remove(EN_GRABACION).is_some();
    let b = m.resto.remove(PARA_GRABACION).is_some();
    a || b
}

// ------------------------------------------------------------ huerfanos

/// **Lo de una clase que no tiene su carpeta**: la nota `voz` (su `id`,
/// aunque la nota no este) y sus `piezas` por su hora.
#[derive(Debug, Clone)]
pub struct Huerfanos {
    pub voz: String,
    pub piezas: Vec<Mensaje>,
}

impl Huerfanos {
    /// Lo que el chat enseña: la nota si esta; si no, la primera pieza.
    pub fn representante(&self) -> &Mensaje {
        self.nota().unwrap_or(&self.piezas[0])
    }

    pub fn nota(&self) -> Option<&Mensaje> {
        self.piezas.iter().find(|m| m.id == self.voz)
    }

    pub fn nombre(&self) -> String {
        self.nota().map(nombre_de).unwrap_or_default()
    }
}

/// **Los grupos de huerfanos de `mensajes`** (`Contenedores.huerfanos`): lo
/// enlazado a una nota de clase cuando no hay ninguna carpeta de esa
/// grabacion ni nada de ello esta en alguna carpeta. De dos piezas arriba.
pub fn huerfanos(mensajes: &[Mensaje]) -> Vec<Huerfanos> {
    let mut con_carpeta: HashSet<String> = HashSet::new();
    let mut en_carpeta: HashSet<String> = HashSet::new();
    for m in mensajes {
        if let Some(c) = Carpeta::de_mensaje(m) {
            if c.es_grabacion() && !c.voz.is_empty() {
                con_carpeta.insert(c.voz.clone());
            }
            en_carpeta.extend(c.paginas.into_iter().map(|p| p.id));
        }
    }
    let mut orden: Vec<String> = Vec::new();
    let mut grupos: HashMap<String, Vec<Mensaje>> = HashMap::new();
    for m in mensajes {
        if es_contenedor(m) || en_carpeta.contains(&m.id) {
            continue;
        }
        let clave = if es_de_una_clase(m) {
            Some(m.id.clone())
        } else {
            nota_de_la_pieza(m).map(str::to_string)
        };
        let Some(clave) = clave else {
            continue;
        };
        if con_carpeta.contains(&clave) {
            continue;
        }
        if !grupos.contains_key(&clave) {
            orden.push(clave.clone());
        }
        grupos.entry(clave).or_default().push(m.clone());
    }
    orden
        .into_iter()
        .filter_map(|voz| {
            let mut piezas = grupos.remove(&voz)?;
            if piezas.len() < 2 {
                return None;
            }
            piezas.sort_by_key(|m| m.cuando);
            Some(Huerfanos { voz, piezas })
        })
        .collect()
}

/// **El plan de «Borrar todo»** en un grupo de huerfanos.
pub fn plan_de_huerfanos(g: &Huerfanos, todos: &[Mensaje]) -> Plan {
    let ids: HashSet<&str> = g.piezas.iter().map(|m| m.id.as_str()).collect();
    let mas: Vec<Mensaje> = contenido_de(&g.piezas, todos)
        .into_iter()
        .filter(|m| !ids.contains(m.id.as_str()))
        .collect();
    let r = g.representante().clone();
    Plan {
        contenido: g
            .piezas
            .iter()
            .filter(|m| m.id != r.id)
            .cloned()
            .chain(mas)
            .collect(),
        elegidos: vec![r],
        nombre: g.nombre(),
        de_grabacion: true,
    }
}

/// **Lo que el chat no enseña** porque lo representa su grupo de huerfanos.
pub fn escondidos_por_huerfanos(grupos: &[Huerfanos]) -> HashSet<String> {
    grupos
        .iter()
        .flat_map(|g| {
            let r = g.representante().id.clone();
            g.piezas
                .iter()
                .map(|m| m.id.clone())
                .filter(move |id| *id != r)
        })
        .collect()
}

#[cfg(test)]
mod pruebas;
