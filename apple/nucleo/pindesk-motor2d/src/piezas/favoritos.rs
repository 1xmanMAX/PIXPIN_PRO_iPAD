//! **Las piezas favoritas** (`FavoritosDePiezas` del movil, Android 0.250,
//! 23-nov-2026; el usuario: «un boton ★ para guardar la pieza con su
//! configuracion y una galeria con todas»): la pieza elegida con lo que se
//! le puso —color, textos, emoji, plantilla…— y un nombre si se quiere.
//!
//! Se guardan en `pins/draw/piezas-favoritas.json` (en el PC, dentro del
//! chat «Asistente», `android/pins/draw/…`, como `figuras.json`) y **viajan
//! a los demas aparatos** como la biblioteca de figuras: un mensaje
//! `ARCHIVO` de id fijo [`ID_MENSAJE`] se lleva el fichero, y si cambio en
//! los dos se junta favorito a favorito por su `id` (gana el `updated` mas
//! reciente, `pindesk_sincro::fusion::biblioteca`). **Borrar no quita la
//! fila**: la deja con `borrado: true`, para que el otro aparato no la
//! resucite al juntar.
//!
//! El formato (`docs/piezas-de-anotar.md` §6 del movil) es una lista de
//! `{id, nombre, entrada, tipo, pieza, updated, borrado?}`; `pieza` es la
//! receta como en `customData.pieza`, a escala 1 y sin lo que depende del
//! sitio. **Lo que no se conoce se conserva**: los campos de mas de una fila
//! vuelven a salir al escribirla.

use std::path::Path;

use serde_json::{Map, Value};

use super::catalogo::Entrada;
use super::{Receta, TipoDePieza};

/// La ruta, desde la carpeta de datos del movil (`files/`).
pub const RUTA: &str = "pins/draw/piezas-favoritas.json";
/// El id del mensaje que la senala en el chat «Asistente».
pub const ID_MENSAJE: &str = "auto-piezas-favoritas";
/// El texto de ese mensaje (el del movil).
pub const TEXTO_DEL_MENSAJE: &str =
    "★ Las piezas favoritas de anotar (se usan desde la galería de Piezas)";

/// Lo de una receta que no se guarda: a donde apuntaba lo puesto y su
/// tamano en la capa (la escala tampoco: es del visor).
const DEL_SITIO: [&str; 5] = ["dx", "dy", "cajas", "w", "h"];

/// Un favorito. `entrada` distingue lo que el tipo no dice (el kit de
/// revision es una cabecera).
#[derive(Debug, Clone, PartialEq)]
pub struct Favorito {
    pub id: String,
    pub nombre: String,
    pub entrada: Entrada,
    pub receta: Receta,
    /// ms UTC del ultimo cambio (guardar, renombrar, borrar).
    pub updated: i64,
    pub borrado: bool,
    /// Los campos de la fila que aqui no se conocen, tal cual.
    pub resto: Map<String, Value>,
}

/// La receta tal como se guarda: a escala 1 y sin lo que depende de donde
/// se puso.
pub fn limpia(r: &Receta) -> Receta {
    let mut r = r.clone().con_escala(1.0);
    r.textos.retain(|k, _| !DEL_SITIO.contains(&k.as_str()));
    r.numeros.retain(|k, _| !DEL_SITIO.contains(&k.as_str()));
    r
}

/// Un id nuevo: `fav-` y 12 caracteres, que no se repiten.
pub fn id_nuevo(ahora: i64) -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let mut h = RandomState::new().build_hasher();
    h.write_i64(ahora);
    h.write_u64(CUENTA.fetch_add(1, Ordering::Relaxed));
    h.write_u32(std::process::id());
    format!("fav-{:012x}", h.finish() & 0xffff_ffff_ffff)
}

/// Un favorito nuevo de `receta` (la de `entrada`), con su nombre recortado.
pub fn nuevo(entrada: Entrada, receta: &Receta, nombre: &str, ahora: i64) -> Favorito {
    Favorito {
        id: id_nuevo(ahora),
        nombre: nombre.trim().to_string(),
        entrada,
        receta: limpia(receta),
        updated: ahora,
        borrado: false,
        resto: Map::new(),
    }
}

/// Los que se ensenan: sin los borrados, el ultimo guardado delante.
pub fn vivos(todos: &[Favorito]) -> Vec<Favorito> {
    let mut v: Vec<Favorito> = todos.iter().filter(|f| !f.borrado).cloned().collect();
    // Estable, como `sortedByDescending`: a igual hora, el orden del fichero.
    v.sort_by_key(|f| std::cmp::Reverse(f.updated));
    v
}

/// La fila de un favorito.
pub fn a_json(f: &Favorito) -> Value {
    let mut o = f.resto.clone();
    o.insert("id".into(), Value::String(f.id.clone()));
    o.insert("nombre".into(), Value::String(f.nombre.clone()));
    o.insert(
        "entrada".into(),
        Value::String(f.entrada.palabra().to_string()),
    );
    o.insert(
        "tipo".into(),
        Value::String(f.receta.tipo.palabra().to_string()),
    );
    o.insert("pieza".into(), f.receta.a_json());
    o.insert("updated".into(), Value::from(f.updated));
    if f.borrado {
        o.insert("borrado".into(), Value::Bool(true));
    } else {
        o.remove("borrado");
    }
    Value::Object(o)
}

/// El fichero entero, en una linea como el del movil.
pub fn a_texto(todos: &[Favorito]) -> String {
    Value::Array(todos.iter().map(a_json).collect()).to_string()
}

/// Un favorito de su fila; `None` si no se entiende (sin `id`, otro tipo).
pub fn de_json(v: &Value) -> Option<Favorito> {
    let o = v.as_object()?;
    let t = |k: &str| o.get(k).and_then(Value::as_str);
    let id = t("id").filter(|s| !s.trim().is_empty())?.to_string();
    let tipo = TipoDePieza::de(t("tipo")?)?;
    let entrada = t("entrada")
        .and_then(Entrada::de_palabra)
        .or_else(|| Entrada::del_tipo(tipo))?;
    let vacio = Map::new();
    let pieza = o.get("pieza").and_then(Value::as_object).unwrap_or(&vacio);
    let resto: Map<String, Value> = o
        .iter()
        .filter(|(k, _)| {
            !matches!(
                k.as_str(),
                "id" | "nombre" | "entrada" | "tipo" | "pieza" | "updated" | "borrado"
            )
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Some(Favorito {
        id,
        nombre: t("nombre").unwrap_or("").to_string(),
        entrada,
        receta: limpia(&Receta::de_json(tipo, pieza)),
        updated: o
            .get("updated")
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(0),
        borrado: o.get("borrado").and_then(Value::as_bool) == Some(true),
        resto,
    })
}

/// Lo que se entiende de `texto`; lo que no (otro tipo, una fila rota), se
/// salta.
pub fn de_texto(texto: &str) -> Vec<Favorito> {
    match serde_json::from_str::<Value>(texto) {
        Ok(Value::Array(l)) => l.iter().filter_map(de_json).collect(),
        _ => Vec::new(),
    }
}

// -------------------------------------------------------------------------
// En el disco
// -------------------------------------------------------------------------

/// Todos, con los borrados (para juntar y escribir); la galeria usa
/// [`vivos`]. Sin fichero, ninguno.
pub fn leer(ruta: &Path) -> Vec<Favorito> {
    std::fs::read_to_string(ruta)
        .map(|t| de_texto(&t))
        .unwrap_or_default()
}

/// Escribe la lista entera de una vez (a un `.tmp` y luego en su sitio).
pub fn escribir(ruta: &Path, todos: &[Favorito]) -> bool {
    if let Some(dir) = ruta.parent()
        && std::fs::create_dir_all(dir).is_err()
    {
        return false;
    }
    let tmp = ruta.with_extension("json.tmp");
    if std::fs::write(&tmp, a_texto(todos)).is_err() {
        return false;
    }
    if std::fs::rename(&tmp, ruta).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(ruta);
    let ok = std::fs::rename(&tmp, ruta).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

/// Lee, cambia y escribe.
pub fn cambiar(ruta: &Path, cambio: impl FnOnce(&mut Vec<Favorito>)) -> bool {
    let mut lista = leer(ruta);
    cambio(&mut lista);
    escribir(ruta, &lista)
}

/// Guarda `f` delante (el del mismo id se va).
pub fn guardar(ruta: &Path, f: Favorito) -> bool {
    cambiar(ruta, |l| {
        l.retain(|v| v.id != f.id);
        l.insert(0, f);
    })
}

pub fn renombrar(ruta: &Path, id: &str, nombre: &str, ahora: i64) -> bool {
    cambiar(ruta, |l| {
        if let Some(f) = l.iter_mut().find(|f| f.id == id) {
            f.nombre = nombre.trim().to_string();
            f.updated = ahora;
        }
    })
}

/// Lo deja marcado como borrado (ver el principio del modulo).
pub fn borrar(ruta: &Path, id: &str, ahora: i64) -> bool {
    cambiar(ruta, |l| {
        if let Some(f) = l.iter_mut().find(|f| f.id == id) {
            f.borrado = true;
            f.updated = ahora;
        }
    })
}
