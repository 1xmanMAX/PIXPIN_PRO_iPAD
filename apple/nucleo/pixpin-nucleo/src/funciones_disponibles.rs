//! **Que funciones se ven y cuales se pueden usar** en el iPad y el iPhone
//! (8-nov-2026), con las MISMAS reglas, ids y servidor que Android
//! (`cuenta/Disponible.kt`) y Windows (`pindesk-licencia`, que esta aqui
//! tal cual).
//!
//! - **La edicion completa** (`apple/edicion.txt` = `completa`, la rama
//!   `claude/vibrant-gates-0lx4dc`): todo se ve y se usa.
//! - **La restringida** (la rama `restringida`): manda el catalogo firmado
//!   del servidor; sin servidor, o hasta que llega el primero, el de
//!   fabrica (visores, asistente, tareas, cuenta y pines). Lo oculto no se
//!   ve; lo de Pro se ve, pero sin Pro no se usa.
//!
//! Nunca se borra nada del usuario: si algo deja de verse, lo suyo sigue en
//! el disco. Lo guardado (el ultimo catalogo y la licencia buenos) va en
//! `<datos>/cuenta/`, dentro de la app (iOS ya lo protege).

use std::path::PathBuf;
use std::sync::Mutex;

use pindesk_licencia::{Disponible, Edicion, Guardado, Publica, SinCifrar, funciones, guardado};

/// La edicion de `apple/edicion.txt` (build.rs).
pub fn edicion() -> Edicion {
    Edicion::de_texto(env!("PINDESK_EDICION")).unwrap_or_default()
}

fn no_vacio(v: Option<&'static str>) -> Option<&'static str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

fn publica() -> Option<Publica> {
    no_vacio(option_env!("FIRMA_PUBLICA")).and_then(Publica::de_base64)
}

struct Estado {
    carpeta: Option<PathBuf>,
    g: Guardado,
    d: Disponible,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

fn con<R>(f: impl FnOnce(&mut Estado) -> R) -> R {
    let mut l = ESTADO.lock().unwrap_or_else(|e| e.into_inner());
    let x = l.get_or_insert_with(|| Estado {
        carpeta: None,
        g: Guardado::default(),
        d: Disponible::nuevo(edicion()),
    });
    f(x)
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn rehacer(x: &mut Estado) {
    x.d = pindesk_licencia::disponible_de(edicion(), &x.g, publica().as_ref());
}

/// **La edicion de esta app**: `completa` o `restringida`.
#[uniffi::export]
pub fn edicion_de_la_app() -> String {
    edicion().texto().to_string()
}

/// Si es la edicion completa (todo abierto, sin avisos de Pro).
#[uniffi::export]
pub fn edicion_completa() -> bool {
    edicion() == Edicion::Completa
}

/// **Al arrancar**: lee lo guardado en `<datos>/cuenta/` (solo vale si su
/// firma cuadra con la clave publica de esta compilacion).
#[uniffi::export]
pub fn abrir_funciones_disponibles(datos: String) {
    let carpeta = PathBuf::from(datos).join("cuenta");
    let _ = std::fs::create_dir_all(&carpeta);
    let g = guardado::leer(&carpeta, &SinCifrar);
    con(|x| {
        x.carpeta = Some(carpeta);
        x.g = g;
        rehacer(x);
    });
}

/// **Si la funcion `id` se ve** (en Funciones, el «+», el riel, los
/// ajustes…). Oculta: no se ve ni arranca nada suyo. En la completa, todo.
#[uniffi::export]
pub fn funcion_se_ve(id: String) -> bool {
    edicion_completa() || con(|x| x.d.ve(&id, ahora_ms()))
}

/// **Si la funcion `id` se puede usar ya.** Una de Pro sin Pro se ve, pero
/// al tocarla se ofrece Pro.
#[uniffi::export]
pub fn funcion_se_puede_usar(id: String) -> bool {
    edicion_completa() || con(|x| x.d.puede(&id, ahora_ms()))
}

/// El estado de `id`: `oculta`, `gratis` o `pro` (en la completa, gratis).
#[uniffi::export]
pub fn estado_de_funcion(id: String) -> String {
    if edicion_completa() {
        return "gratis".into();
    }
    con(|x| x.d.estado(&id).texto().to_string())
}

/// El aviso del panel para `id` («Desde el 14 sera parte de Pro»).
#[uniffi::export]
pub fn aviso_de_funcion(id: String) -> Option<String> {
    con(|x| x.d.aviso(&id))
}

/// Los ids de todas las funciones del catalogo (los de Android).
#[uniffi::export]
pub fn ids_de_funciones() -> Vec<String> {
    funciones::DE_ANDROID.iter().map(|s| s.to_string()).collect()
}

/// La direccion del servidor de PinDesk si esta compilacion la trae (y su
/// clave publica): para pedir `GET /v1/catalogo`. Sin ella, manda el
/// catalogo de fabrica.
#[uniffi::export]
pub fn servidor_de_funciones() -> Option<String> {
    let s = no_vacio(option_env!("SERVIDOR_PINDESK"))?
        .trim_end_matches('/')
        .to_string();
    (s.starts_with("https://") && publica().is_some()).then_some(s)
}

/// **Lo que contesta el servidor** (`/v1/catalogo` o `/v1/estado`): el
/// catalogo y la licencia firmados. Solo se guarda y se aplica lo que
/// cuadra con la clave publica. `true` si cambio algo de lo que se ve.
#[uniffi::export]
pub fn recibir_funciones_del_servidor(respuesta: String) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&respuesta) else {
        return false;
    };
    let Some(k) = publica() else { return false };
    let cat = v.get("catalogo").filter(|c| k.comprobar(c).is_some()).cloned();
    let lic = v.get("licencia").filter(|l| k.comprobar(l).is_some()).cloned();
    if cat.is_none() && lic.is_none() {
        return false;
    }
    con(|x| {
        let antes = x.d.clone();
        if cat.is_some() {
            x.g.catalogo = cat;
        }
        if lic.is_some() {
            x.g.licencia = lic;
        }
        x.g.comprobado = ahora_ms();
        rehacer(x);
        if let Some(c) = &x.carpeta {
            let _ = guardado::guardar(c, &x.g, &SinCifrar);
        }
        antes != x.d
    })
}

/// **La rejilla de Funciones con `cuantos` mosaicos** (los que se ven en
/// esta edicion, mas «Abrir un archivo» y «Asistente» en la restringida,
/// como Android): las mismas cuentas que [`crate::funciones::rejilla_de_funciones`].
#[uniffi::export]
pub fn rejilla_de_funciones_con(ancho: u32, alto: u32, cuantos: u32) -> crate::funciones::RejillaDeFunciones {
    let zona = pindesk_geom::Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    let g = pindesk_ui::funciones::rejilla(zona, cuantos.max(1) as usize, 100);
    crate::funciones::RejillaDeFunciones {
        titulo: g.titulo.into(),
        mosaicos: g.mosaicos.iter().take(cuantos as usize).map(|r| (*r).into()).collect(),
        columnas: g.columnas as u32,
        solo_iconos: g.solo_iconos,
        con_detalle: g.con_detalle,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_edicion_es_la_del_fichero() {
        // Salvo si se forzo al compilar (`PINDESK_EDICION`).
        let f = include_str!("../../../edicion.txt");
        let forzada = std::env::var("PINDESK_EDICION").ok().filter(|s| !s.trim().is_empty());
        let esperada = Edicion::de_texto(forzada.as_deref().unwrap_or(f)).unwrap();
        assert_eq!(edicion(), esperada);
    }

    #[test]
    fn en_la_completa_todo_se_ve_y_en_la_restringida_el_de_fabrica() {
        let d = Disponible::nuevo(Edicion::Restringida);
        assert!(d.ve(funciones::VISORES, 0));
        assert!(d.ve(funciones::TAREAS, 0));
        assert!(!d.ve(funciones::CHATS, 0));
        assert!(!d.puede(funciones::LIENZO, 0));
        let c = Disponible::nuevo(Edicion::Completa);
        assert!(c.ve(funciones::CHATS, 0) && c.puede(funciones::LIENZO, 0));
        if edicion_completa() {
            assert!(funcion_se_ve("chats".into()));
            assert_eq!(estado_de_funcion("lienzo".into()), "gratis");
        }
        assert_eq!(ids_de_funciones().len(), 25);
        let r = rejilla_de_funciones_con(600, 800, 3);
        assert_eq!(r.mosaicos.len(), 3);
        assert_eq!(rejilla_de_funciones_con(600, 800, 7), crate::funciones::rejilla_de_funciones(600, 800));
    }

    #[test]
    fn lo_que_no_esta_firmado_no_se_aplica() {
        assert!(!recibir_funciones_del_servidor("{\"catalogo\":{\"tipo\":\"catalogo\"}}".into()));
        assert!(!recibir_funciones_del_servidor("no es json".into()));
    }
}
