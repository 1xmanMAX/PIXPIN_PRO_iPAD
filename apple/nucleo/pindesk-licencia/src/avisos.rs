//! **Los avisos del servidor** (Android `39b7c616` y `5ccc8c2d`, 6-dic-2026,
//! `Avisos.kt`): «Novedades de PinDesk», «Hay una actualizacion»… Los
//! publica el panel del servidor (`GET /v1/avisos`, firmado como el
//! catalogo: nadie en medio puede colar un aviso con un enlace suyo).
//!
//! Aqui solo la regla, pura: de la lista ya comprobada, cuales tocan a este
//! PC ([`filtrar`]). Cada aviso dice a que ediciones va, hasta cuando, y
//! trae sus textos por idioma: se elige el de la app, si no el ingles, si no
//! el espanol. Uno cerrado (su `id#edicion`) no vuelve; si en el panel se
//! sube su «edicion», sale otra vez.
//!
//! **Una diferencia con Android**: `versionMinima` y `versionMaxima` son
//! `versionCode` del movil, que no se pueden comparar con la version del PC
//! (`0.25.6`); un aviso que las trae es para unas versiones de Android y
//! aqui no sale. Sin ellas, va a todas.
//!
//! **Mas ricos, sin actualizar la app** (Android `0d202477`, 7-dic-2026):
//! cada aviso dice su [`Aviso::formato`] (la tarjeta de arriba, un panel
//! grande que sale una vez, o un aviso abajo), puede traer una imagen por
//! https ([`Aviso::imagen`]) y un boton con su texto por idioma
//! ([`Aviso::boton`]) que abre un enlace https o hace algo de la app
//! ([`ACCIONES`]). Los avisos de antes (sin estos campos) son tarjetas.

use serde_json::Value;

/// Donde sale: arriba y pequeno, grande una vez, o abajo. Un formato
/// desconocido es una tarjeta.
pub const TARJETA: &str = "tarjeta";
pub const PANEL: &str = "panel";
pub const INFERIOR: &str = "inferior";
pub const FORMATOS: [&str; 3] = [TARJETA, PANEL, INFERIOR];

/// Lo que hace su boton: abrir un enlace https, actualizar la app, abrir el
/// aviso entero en grande («novedades»), los ajustes o la cuenta. Lo que no
/// esta aqui (de un servidor mas nuevo) se queda sin boton.
pub const ACCIONES: [&str; 5] = ["enlace", "actualizar", "novedades", "ajustes", "cuenta"];

/// Lo mas largo que se acepta de la direccion de una imagen.
const IMAGEN_MAX: usize = 1000;
/// Lo mas largo del texto de un boton (en caracteres).
const BOTON_MAX: usize = 30;

/// Solo `https://…` sin espacios (ni `http`, ni `javascript:`, ni `file:`).
pub fn es_https(u: &str) -> bool {
    u.starts_with("https://") && u.len() > 8 && !u.chars().any(char::is_whitespace)
}

/// **La cache de las imagenes** (Android `ImagenesDeAvisos`): acotada, cada
/// imagen como mucho [`IMAGEN_BYTES_MAX`] y como mucho [`IMAGENES_MAX`]
/// guardadas (se van las mas viejas).
pub const IMAGEN_BYTES_MAX: usize = 2 * 1024 * 1024;
pub const IMAGENES_MAX: usize = 16;

/// El nombre en la cache de la imagen de `url`: su huella (FNV-1a de 64
/// bits, la misma en cada arranque) y la extension si es de las que pinta
/// una notificacion de Windows (`png`, `jpg`, `jpeg`, `gif`); si no, `img`.
pub fn nombre_en_cache(url: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in url.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let sin_consulta = url.split(['?', '#']).next().unwrap_or(url);
    let ext = sin_consulta
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "gif"))
        .unwrap_or_else(|| "img".into());
    format!("{h:016x}.{ext}")
}

/// Si unos bytes son una imagen que se puede ensenar (por su cabecera: PNG,
/// JPEG o GIF). Lo demas (una pagina de error, un SVG) no se guarda.
pub fn es_imagen(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n")
        || b.starts_with(&[0xFF, 0xD8, 0xFF])
        || b.starts_with(b"GIF8")
}

/// **Que se borra de la cache** para quedarse con `tope`: de `guardadas`
/// (nombre y cuando se guardo), las mas viejas que sobran.
pub fn sobran(mut guardadas: Vec<(String, u64)>, tope: usize) -> Vec<String> {
    if guardadas.len() <= tope {
        return Vec::new();
    }
    guardadas.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let n = guardadas.len() - tope;
    guardadas.into_iter().take(n).map(|(n, _)| n).collect()
}

/// El primero que se ensena de cada formato.
pub fn primero<'a>(lista: &'a [Aviso], formato: &str) -> Option<&'a Aviso> {
    lista.iter().find(|a| a.formato == formato)
}

/// Un aviso para ensenar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    pub id: String,
    pub edicion: i64,
    pub titulo: String,
    pub texto: String,
    /// `novedades`, `actualizacion`, `info` o `importante`.
    pub tipo: String,
    /// `None` o una de [`ACCIONES`] (`enlace` abre [`Aviso::enlace`]).
    pub accion: Option<String>,
    /// Solo `https://`.
    pub enlace: Option<String>,
    /// Uno de [`FORMATOS`] (de fabrica, [`TARJETA`]).
    pub formato: String,
    /// La imagen, solo `https://`.
    pub imagen: Option<String>,
    /// El texto del boton en el idioma elegido (hasta 30 caracteres).
    pub boton: Option<String>,
}

impl Aviso {
    /// Lo que se apunta al cerrarlo (o, en el PC, al ensenarlo).
    pub fn clave(&self) -> String {
        format!("{}#{}", self.id, self.edicion)
    }
}

/// **Los avisos de `lista`** (ya comprobada la firma) que tocan a este PC:
/// activos, dentro de sus fechas (`ahora`, ms UTC), de su `edicion`
/// (`completa` o `restringida`), sin cerrar y con textos en `idioma` (o en
/// ingles, o en espanol).
pub fn filtrar(
    lista: Option<&Value>,
    edicion: &str,
    idioma: &str,
    cerrados: &[String],
    ahora: i64,
) -> Vec<Aviso> {
    let Some(lista) = lista.and_then(Value::as_array) else {
        return Vec::new();
    };
    lista
        .iter()
        .filter_map(|o| uno(o, edicion, idioma, cerrados, ahora))
        .collect()
}

fn uno(o: &Value, edicion: &str, idioma: &str, cerrados: &[String], ahora: i64) -> Option<Aviso> {
    let o = o.as_object()?;
    let texto = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
    let entero = |k: &str| o.get(k).and_then(Value::as_i64);
    let id = texto("id")?;
    let ed = entero("edicion").unwrap_or(1);
    if o.get("activo").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    if entero("desde").is_some_and(|d| d > ahora) || entero("hasta").is_some_and(|h| h <= ahora) {
        return None;
    }
    // Versiones de Android (ver el modulo).
    if entero("versionMinima").is_some() || entero("versionMaxima").is_some() {
        return None;
    }
    let ediciones: Vec<&str> = o
        .get("ediciones")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !ediciones.is_empty() && !ediciones.contains(&edicion) {
        return None;
    }
    if cerrados.iter().any(|c| *c == format!("{id}#{ed}")) {
        return None;
    }
    let textos = o.get("textos")?.as_object()?;
    // El indonesio: «id» en el servidor e «in» en Android; valen los dos.
    let otro = match idioma {
        "id" => "in",
        "in" => "id",
        x => x,
    };
    let suyo = [idioma, otro, "en", "es"]
        .iter()
        .find_map(|k| textos.get(*k).and_then(Value::as_object))?;
    let titulo = suyo
        .get("titulo")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let cuerpo = suyo
        .get("texto")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if titulo.trim().is_empty() && cuerpo.trim().is_empty() {
        return None;
    }
    let accion = texto("accion").filter(|a| ACCIONES.contains(&a.as_str()));
    // Un enlace solo https (el servidor ya lo exige; aqui otra vez).
    let enlace = texto("enlace").filter(|e| accion.as_deref() == Some("enlace") && es_https(e));
    let accion = if accion.as_deref() == Some("enlace") && enlace.is_none() {
        None
    } else {
        accion
    };
    Some(Aviso {
        id,
        edicion: ed,
        titulo: titulo.to_string(),
        texto: cuerpo.to_string(),
        tipo: texto("tipo").unwrap_or_else(|| "info".into()),
        accion,
        enlace,
        formato: texto("formato")
            .filter(|f| FORMATOS.contains(&f.as_str()))
            .unwrap_or_else(|| TARJETA.into()),
        imagen: texto("imagen")
            .map(|i| i.trim().to_string())
            .filter(|i| es_https(i) && i.len() <= IMAGEN_MAX),
        boton: suyo
            .get("boton")
            .and_then(Value::as_str)
            .map(|b| b.trim().chars().take(BOTON_MAX).collect::<String>())
            .map(|b| b.trim().to_string())
            .filter(|b| !b.is_empty()),
    })
}

#[cfg(test)]
mod pruebas {
    //! Las de `AvisosYActualizacionTest` de Android que valen en el PC.
    use super::*;
    use serde_json::json;

    const AHORA: i64 = 1_796_558_400_000;

    fn lista() -> Value {
        json!([
            {"id": "novedades", "edicion": 2, "tipo": "novedades",
             "textos": {"es": {"titulo": "Novedades", "texto": "Mira «Ejemplos»"},
                        "en": {"titulo": "What's new", "texto": "Check «Examples»"}},
             "accion": "enlace", "enlace": "https://example.com/n"},
            {"id": "solo-restringida", "ediciones": ["restringida"],
             "textos": {"en": {"titulo": "R", "texto": ""}}},
            {"id": "caducado", "hasta": AHORA - 1, "textos": {"en": {"titulo": "x"}}},
            {"id": "futuro", "desde": AHORA + 1, "textos": {"en": {"titulo": "x"}}},
            {"id": "apagado", "activo": false, "textos": {"en": {"titulo": "x"}}},
            {"id": "de-android", "versionMinima": 277, "textos": {"en": {"titulo": "x"}}},
            {"id": "sin-texto", "textos": {"en": {"titulo": " ", "texto": ""}}},
            {"id": "enlace-malo", "accion": "enlace", "enlace": "http://x",
             "textos": {"en": {"titulo": "y"}}},
            {"id": "indonesio", "textos": {"in": {"titulo": "Halo"}}}
        ])
    }

    #[test]
    fn solo_los_que_tocan_y_en_su_idioma() {
        let l = lista();
        let v = filtrar(Some(&l), "completa", "es", &[], AHORA);
        let ids: Vec<&str> = v.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["novedades", "enlace-malo"]);
        assert_eq!(v[0].titulo, "Novedades");
        assert_eq!(v[0].accion.as_deref(), Some("enlace"));
        assert_eq!(v[0].enlace.as_deref(), Some("https://example.com/n"));
        // Un enlace que no es https: ni enlace ni accion.
        assert_eq!(v[1].accion, None);
        assert_eq!(v[1].enlace, None);
    }

    #[test]
    fn por_edicion_idioma_de_reserva_e_indonesio() {
        let l = lista();
        let v = filtrar(Some(&l), "restringida", "fr", &[], AHORA);
        assert!(v.iter().any(|a| a.id == "solo-restringida"));
        // Sin frances: el ingles.
        assert_eq!(v[0].titulo, "What's new");
        let id = filtrar(Some(&l), "completa", "id", &[], AHORA);
        assert!(id.iter().any(|a| a.id == "indonesio" && a.titulo == "Halo"));
    }

    #[test]
    fn uno_cerrado_no_vuelve_hasta_otra_edicion() {
        let l = lista();
        let v = filtrar(Some(&l), "completa", "es", &["novedades#2".into()], AHORA);
        assert!(v.iter().all(|a| a.id != "novedades"));
        let v = filtrar(Some(&l), "completa", "es", &["novedades#1".into()], AHORA);
        assert!(v.iter().any(|a| a.id == "novedades"));
        assert_eq!(v[0].clave(), "novedades#2");
    }

    #[test]
    fn los_avisos_nuevos_con_formato_imagen_y_boton() {
        let l = json!([
            {"id": "grande", "formato": "panel", "imagen": "https://example.com/a.png",
             "accion": "novedades",
             "textos": {"es": {"titulo": "Nuevo", "texto": "Mira", "boton": "  Ver todo lo nuevo de PinDesk hoy mismo  "}}},
            {"id": "abajo", "formato": "inferior", "imagen": "http://example.com/a.png",
             "accion": "cuenta", "textos": {"es": {"titulo": "Entra", "boton": " "}}},
            {"id": "raro", "formato": "flotante", "imagen": "https://example.com/a b.png",
             "accion": "borrar-todo", "textos": {"es": {"titulo": "x"}}}
        ]);
        let v = filtrar(Some(&l), "completa", "es", &[], AHORA);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].formato, PANEL);
        assert_eq!(v[0].imagen.as_deref(), Some("https://example.com/a.png"));
        assert_eq!(v[0].accion.as_deref(), Some("novedades"));
        // El boton, recortado a 30 caracteres y sin espacios a los lados.
        assert_eq!(
            v[0].boton.as_deref(),
            Some("Ver todo lo nuevo de PinDesk h")
        );
        // Sin https no hay imagen; un boton en blanco no es boton.
        assert_eq!(v[1].formato, INFERIOR);
        assert_eq!(v[1].imagen, None);
        assert_eq!(v[1].boton, None);
        assert_eq!(v[1].accion.as_deref(), Some("cuenta"));
        // Lo desconocido: tarjeta, sin imagen con espacios y sin accion.
        assert_eq!(v[2].formato, TARJETA);
        assert_eq!(v[2].imagen, None);
        assert_eq!(v[2].accion, None);
        assert_eq!(primero(&v, INFERIOR).map(|a| a.id.as_str()), Some("abajo"));
        assert!(primero(&v[..1], TARJETA).is_none());
    }

    #[test]
    fn solo_https_de_verdad() {
        assert!(es_https("https://a.b/c"));
        assert!(!es_https("https://"));
        assert!(!es_https("http://a.b"));
        assert!(!es_https("javascript:alert(1)"));
        assert!(!es_https("https://a.b/c d"));
        // Los de antes siguen siendo tarjetas.
        let l = lista();
        let v = filtrar(Some(&l), "completa", "es", &[], AHORA);
        assert!(v.iter().all(|a| a.formato == TARJETA && a.imagen.is_none()));
    }

    #[test]
    fn la_cache_de_imagenes_acotada() {
        let a = nombre_en_cache("https://example.com/a.PNG?v=2");
        assert!(a.ends_with(".png"), "{a}");
        assert_eq!(a, nombre_en_cache("https://example.com/a.PNG?v=2"));
        assert_ne!(a, nombre_en_cache("https://example.com/b.png"));
        assert!(nombre_en_cache("https://example.com/a.webp").ends_with(".img"));
        assert!(nombre_en_cache("https://example.com/sin").ends_with(".img"));
        assert!(es_imagen(b"\x89PNG\r\n\x1a\nresto"));
        assert!(es_imagen(&[0xFF, 0xD8, 0xFF, 0xE0]));
        assert!(es_imagen(b"GIF89a"));
        assert!(!es_imagen(b"<html>"));
        let g = vec![("c".into(), 30), ("a".into(), 10), ("b".into(), 20)];
        assert_eq!(sobran(g.clone(), 2), vec!["a".to_string()]);
        assert!(sobran(g, 3).is_empty());
    }

    #[test]
    fn sin_lista_no_hay_nada() {
        assert!(filtrar(None, "completa", "es", &[], AHORA).is_empty());
        assert!(filtrar(Some(&json!({})), "completa", "es", &[], AHORA).is_empty());
    }
}
