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

// ------------------------------------------------------------ restos de clases borradas

/// **De que clase es `m`** (`Contenedores.claveDeClase`): la nota misma si
/// es la nota de una clase o reunion grabada; si no, la nota de la que dice
/// ser (`enGrabacion.de`). Nada si no es de ninguna.
pub fn clave_de_clase(m: &Mensaje) -> Option<&str> {
    if es_de_una_clase(m) {
        Some(&m.id)
    } else {
        nota_de_la_pieza(m)
    }
}

/// **Lo que la nota de cada grupo dice llevar y no dice ser de ella** (una
/// foto de otro del chat puesta en la clase: esta en la lista de la nota,
/// sin `enGrabacion`), al grupo de su nota. Solo lo que no esta en ninguna
/// carpeta ni en otro grupo.
fn con_lo_enlazado(
    mensajes: &[Mensaje],
    grupos: &mut [(String, Vec<Mensaje>)],
    en_carpeta: &HashSet<String>,
) {
    if grupos.is_empty() {
        return;
    }
    let mut por_id: HashMap<&str, &Mensaje> = HashMap::new();
    for m in mensajes {
        por_id.entry(m.id.as_str()).or_insert(m);
    }
    let mut ya: HashSet<String> = grupos
        .iter()
        .flat_map(|(_, g)| g.iter().map(|m| m.id.clone()))
        .collect();
    for (clave, piezas) in grupos.iter_mut() {
        let Some(nota) = piezas.iter().find(|m| m.id == *clave).cloned() else {
            continue;
        };
        for id in enlazados_de_la_nota(&nota) {
            let Some(m) = por_id.get(id.as_str()) else {
                continue;
            };
            if es_contenedor(m) || en_carpeta.contains(&m.id) || !ya.insert(id) {
                continue;
            }
            piezas.push((*m).clone());
        }
    }
}

/// **Lo que queda de clases borradas** (`Contenedores.restosDeClasesBorradas`,
/// Android 29-nov-2026): lo de `mensajes` (un chat) que es de una clase sin
/// carpeta viva (su nota, sus capturas, su video, sus clips, lo que contesta
/// a ellos) y cuya clase **se sabe borrada** segun `se_borro(voz,
/// nota_viva)`. Es lo que dejaba un borrado de antes de 0.246, o un aparato
/// de antes que solo borro la tarjeta: piezas que apuntan a una clase que ya
/// no esta.
///
/// **Si hay duda, no se toca**: un grupo con algo `intocable` (un aviso de
/// «borrado en otro aparato», algo devuelto a proposito de la papelera) se
/// queda entero, y sin prueba de borrado tambien (una clase de antes de las
/// carpetas, una sincronizacion a medias). Lo que esta en alguna carpeta,
/// nunca.
pub fn restos_de_clases_borradas(
    mensajes: &[Mensaje],
    intocable: impl Fn(&Mensaje) -> bool,
    se_borro: impl Fn(&str, bool) -> bool,
) -> Vec<Mensaje> {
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
    let mut grupos: Vec<(String, Vec<Mensaje>)> = Vec::new();
    for m in mensajes {
        if es_contenedor(m) || en_carpeta.contains(&m.id) {
            continue;
        }
        let Some(clave) = clave_de_clase(m) else {
            continue;
        };
        if con_carpeta.contains(clave) {
            continue;
        }
        match grupos.iter_mut().find(|(c, _)| c == clave) {
            Some((_, g)) => g.push(m.clone()),
            None => grupos.push((clave.to_string(), vec![m.clone()])),
        }
    }
    con_lo_enlazado(mensajes, &mut grupos, &en_carpeta);
    if grupos.is_empty() {
        return Vec::new();
    }
    let mut respuestas: HashMap<&str, Vec<&Mensaje>> = HashMap::new();
    for m in mensajes {
        if let Some(r) = m.responde_a.as_deref()
            && !es_contenedor(m)
            && !en_carpeta.contains(&m.id)
        {
            respuestas.entry(r).or_default().push(m);
        }
    }
    let mut van: HashSet<String> = HashSet::new();
    for (clave, piezas) in &grupos {
        // Y lo que contesta a la nota o a cualquiera de sus piezas, a
        // cualquier profundidad.
        let mut todo: Vec<&Mensaje> = piezas.iter().collect();
        let mut vistos: HashSet<&str> = piezas.iter().map(|m| m.id.as_str()).collect();
        let mut pendientes: VecDeque<&str> = std::iter::once(clave.as_str())
            .chain(piezas.iter().map(|m| m.id.as_str()))
            .collect();
        while let Some(id) = pendientes.pop_front() {
            for r in respuestas.get(id).map(Vec::as_slice).unwrap_or_default() {
                if vistos.insert(r.id.as_str()) {
                    todo.push(*r);
                    pendientes.push_back(r.id.as_str());
                }
            }
        }
        if todo.iter().any(|m| intocable(m)) {
            continue;
        }
        if !se_borro(clave, piezas.iter().any(|m| m.id == *clave)) {
            continue;
        }
        van.extend(todo.iter().map(|m| m.id.clone()));
    }
    mensajes
        .iter()
        .filter(|m| van.contains(&m.id))
        .cloned()
        .collect()
}

/// **Las clases que hay en la papelera de un chat** (`ClasesEnLaPapelera`,
/// Android 29-nov-2026): que notas de clase estan tiradas y que carpetas de
/// grabacion (por la nota que llevan), con la clave de su entrada (su grupo,
/// o ella misma).
#[derive(Debug, Clone, Default)]
pub struct ClasesEnLaPapelera {
    notas: HashMap<String, String>,
    carpetas: HashMap<String, String>,
}

impl ClasesEnLaPapelera {
    /// De lo tirado de un chat: cada mensaje con su codigo unico y su
    /// grupo. Lo que esta en `fuera` (lo del lote que se esta tirando ahora,
    /// por codigo unico) no cuenta.
    pub fn de<'a>(
        tirados: impl IntoIterator<Item = (&'a Mensaje, &'a str, Option<&'a str>)>,
        fuera: &HashSet<String>,
    ) -> ClasesEnLaPapelera {
        let mut c = ClasesEnLaPapelera::default();
        for (m, uid, grupo) in tirados {
            if fuera.contains(uid) {
                continue;
            }
            let entrada = grupo.unwrap_or(uid).to_string();
            if es_de_una_clase(m) {
                c.notas
                    .entry(m.id.clone())
                    .or_insert_with(|| entrada.clone());
            }
            if let Some(k) =
                Carpeta::de_mensaje(m).filter(|k| k.es_grabacion() && !k.voz.is_empty())
            {
                c.carpetas.entry(k.voz).or_insert(entrada);
            }
        }
        c
    }

    /// La clave de la entrada de la clase de la nota `voz`: la de su carpeta
    /// si esta; si no, la de su nota.
    pub fn entrada_de(&self, voz: &str) -> Option<&str> {
        self.carpetas
            .get(voz)
            .or_else(|| self.notas.get(voz))
            .map(String::as_str)
    }

    /// Si su carpeta de grabacion esta tirada.
    pub fn carpeta_tirada(&self, voz: &str) -> bool {
        self.carpetas.contains_key(voz)
    }

    /// Si su nota esta tirada.
    pub fn nota_tirada(&self, voz: &str) -> bool {
        self.notas.contains_key(voz)
    }
}

/// **Lo de una clase que se va despues que su clase** (`Disco.gruposDeRestos`,
/// Android 29-nov-2026): una pieza que sobrevivio con su aviso y ahora se
/// borra, los restos de un borrado de antes que se recogen, lo que un
/// aparato de antes dejo al borrar solo la tarjeta. Va **con la entrada de
/// su clase** en la papelera, si sigue alli (su nota o su carpeta, aunque
/// esta llegase borrada de otro aparato): asi «Restaurar» la devuelve
/// entera. Si no esta, lo de una misma clase va junto, con la nota si va o
/// con la primera pieza por su hora.
///
/// `agrupados`: lo que ya dijo [grupos_para_la_papelera] (de cada `id` al
/// codigo unico de su contenedor). Devuelve lo mismo, ampliado.
pub fn grupos_de_restos(
    idos: &[Mensaje],
    agrupados: HashMap<String, String>,
    en_la_papelera: &ClasesEnLaPapelera,
) -> HashMap<String, String> {
    let idos_por_id: HashMap<&str, &Mensaje> = idos.iter().map(|m| (m.id.as_str(), m)).collect();
    // La nota de una clase que se va con lo suyo, cuando su carpeta ya esta
    // en la papelera (la borro un aparato de antes): todo con la entrada de
    // la carpeta.
    let mut ya = agrupados;
    let raiz_de: HashSet<String> = ya.values().cloned().collect();
    for r in idos
        .iter()
        .filter(|r| raiz_de.contains(&r.codigo_unico()) && es_de_una_clase(r))
    {
        let Some(suya) = en_la_papelera.entrada_de(&r.id) else {
            continue;
        };
        let u = r.codigo_unico();
        for v in ya.values_mut() {
            if *v == u {
                *v = suya.to_string();
            }
        }
        ya.insert(r.id.clone(), suya.to_string());
    }
    let claves: HashSet<String> = ya.values().cloned().collect();
    let notas_del_lote: HashSet<&str> = idos.iter().filter_map(nota_de_la_pieza).collect();
    let mut por_clase: Vec<(String, Vec<&Mensaje>)> = Vec::new();
    for m in idos {
        if ya.contains_key(&m.id) || claves.contains(&m.codigo_unico()) {
            continue;
        }
        // Lo que contesta a la nota (un comentario, los apuntes) o a una
        // pieza que se va tambien, con ella.
        let voz = clave_de_clase(m).or_else(|| {
            let r = m.responde_a.as_deref()?;
            match idos_por_id.get(r) {
                Some(x) => clave_de_clase(x),
                None => notas_del_lote.contains(r).then_some(r),
            }
        });
        let Some(voz) = voz else {
            continue;
        };
        match por_clase.iter_mut().find(|(v, _)| v == voz) {
            Some((_, g)) => g.push(m),
            None => por_clase.push((voz.to_string(), vec![m])),
        }
    }
    if por_clase.is_empty() {
        return ya;
    }
    let mut salida = ya.clone();
    for (voz, piezas) in por_clase {
        // La nota de la clase va en este mismo lote: ella es la entrada (si
        // no es ya de otra).
        let nota = idos_por_id.get(voz.as_str());
        let grupo = nota
            .and_then(|n| ya.get(&n.id).cloned())
            .or_else(|| en_la_papelera.entrada_de(&voz).map(str::to_string))
            .or_else(|| nota.map(|n| n.codigo_unico()))
            .or_else(|| {
                (piezas.len() >= 2)
                    .then(|| piezas.iter().min_by_key(|m| m.cuando))
                    .flatten()
                    .map(|m| m.codigo_unico())
            });
        let Some(grupo) = grupo else {
            continue;
        };
        for m in piezas {
            if m.codigo_unico() != grupo {
                salida.insert(m.id.clone(), grupo.clone());
            }
        }
    }
    salida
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
