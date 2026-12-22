//! **La referencia a un archivo de un chat** (`ReferenciaDeArchivo.kt` de
//! Android; Mesa v3, decision 4): de un mensaje con adjunto sale un
//! [`RefArchivo::Mensaje`] con sus [`DatosDeArchivo`], que se vale solo en
//! otro aparato. El archivo **no se copia**.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use pindesk_bases::consultas::semantica::tipo_de_extension;
use pindesk_bases::modelo::{DatosDeArchivo, RefArchivo};
use pindesk_sincro::disco::PORTATIL;

use crate::cuaderno::{Clase, Mensaje, primer_enlace};
use crate::vista;

/// El tipo de una nota con un enlace.
pub const TIPO_ENLACE: &str = "enlace";

/// ¿Tiene `m` un archivo que enlazar? (foto, documento, audio, video…; no
/// las notas ni los documentos de Mesa).
pub fn enlazable(m: &Mensaje) -> bool {
    ruta_de(m).is_some() && matches!(m.clase, Some(Clase::Imagen | Clase::Archivo | Clase::Voz))
}

/// La referencia de `m`, del chat de `ficha_id`. `nombre_del_chat`: el del
/// chat de origen, si se sabe. Calcula el SHA-256 del archivo (se recuerda
/// por ruta, tamano y fecha): fuera del hilo de la pantalla. Un mensaje sin
/// archivo tambien se puede enlazar, sin ruta; el de un enlace lleva la
/// direccion como nombre y el tipo [`TIPO_ENLACE`].
pub fn de(raiz: &Path, ficha_id: &str, m: &Mensaje, nombre_del_chat: Option<&str>) -> RefArchivo {
    de_hasta(raiz, ficha_id, m, nombre_del_chat, i64::MAX)
}

/// Igual, sin calcular el SHA-256 de lo que pase de `max_sha` bytes (al
/// enlazar desde la pantalla, un video largo la pararia).
pub fn de_hasta(
    raiz: &Path,
    ficha_id: &str,
    m: &Mensaje,
    nombre_del_chat: Option<&str>,
    max_sha: i64,
) -> RefArchivo {
    let chat = vista::chat_de_ficha(raiz, ficha_id).unwrap_or_else(|| ficha_id.to_string());
    let fichero =
        ruta_de(m).and_then(|r| vista::ruta_real_con(raiz, ficha_id, r, || Some(chat.clone())));
    let bytes = if m.bytes > 0 {
        m.bytes
    } else {
        fichero
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .filter(|x| x.is_file())
            .map_or(0, |x| x.len() as i64)
    };
    RefArchivo::con_datos(
        m.codigo_unico(),
        DatosDeArchivo {
            nombre: nombre_de(m),
            tipo: Some(tipo_de(m)),
            bytes,
            sha: fichero
                .as_deref()
                .filter(|_| bytes <= max_sha)
                .and_then(sha),
            nombre_del_chat: nombre_del_chat
                .filter(|n| !n.trim().is_empty())
                .map(str::to_string),
            miniatura: m
                .resto
                .get("thumbhash")
                .and_then(|t| t.as_str())
                .map(str::to_string),
            ruta: ruta_de(m).and_then(|r| ruta_portatil(&chat, r)),
            cuando: Some(m.cuando),
            chat: Some(chat),
        },
    )
}

/// Si a la referencia le falta la huella y tiene archivo del que sacarla.
pub fn sin_huella(r: &RefArchivo) -> bool {
    r.datos()
        .is_some_and(|d| d.sha.is_none() && d.ruta.is_some())
}

/// **La referencia con el SHA-256 de su archivo**, si le faltaba y no pasa de
/// `max_sha` bytes: lo que [`de_hasta`] dejo sin hacer en el hilo de la
/// ventana. Lee el archivo entero: va en otro hilo.
pub fn con_huella(raiz: &Path, r: &RefArchivo, max_sha: i64) -> RefArchivo {
    let RefArchivo::Mensaje(uid, Some(d)) = r else {
        return r.clone();
    };
    let (true, Some(rel)) = (sin_huella(r) && d.bytes <= max_sha, d.ruta.as_deref()) else {
        return r.clone();
    };
    let chat = d.chat.as_deref().unwrap_or_default();
    let fichero = pindesk_sincro::disco::Disco::ruta(&vista::DiscoPc::nuevo(raiz), chat, rel);
    let mut d = (**d).clone();
    d.sha = sha(&fichero);
    RefArchivo::con_datos(uid.clone(), d)
}

/// Como viaja la ruta de un mensaje de `chat`, sin el `pixpin:files/`.
fn ruta_portatil(chat: &str, ruta: &str) -> Option<String> {
    match ruta.strip_prefix(PORTATIL) {
        Some(rel) => Some(rel.to_string()),
        None if vista::es_relativa(ruta) => Some(vista::virtual_de(chat, ruta)),
        None => None,
    }
}

fn ruta_de(m: &Mensaje) -> Option<&str> {
    m.ruta.as_deref().filter(|r| !r.trim().is_empty())
}

/// El nombre que ve el usuario: el del mensaje o el del archivo sin la
/// marca de tiempo con que se guardo.
pub fn nombre_de(m: &Mensaje) -> String {
    let n = m.nombre.trim();
    if !n.is_empty() {
        return n.to_string();
    }
    let del_fichero = m
        .ruta
        .as_deref()
        .and_then(|r| r.rsplit('/').next())
        .map(sin_marca_de_tiempo)
        .unwrap_or_default();
    if !del_fichero.is_empty() {
        return del_fichero.to_string();
    }
    enlace_de(m).unwrap_or_else(|| {
        m.texto
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_default()
            .trim()
            .chars()
            .take(120)
            .collect()
    })
}

/// `1700000000000_plano.pdf` → `plano.pdf` (`^\d{10,}_`).
fn sin_marca_de_tiempo(n: &str) -> &str {
    let cifras = n.bytes().take_while(u8::is_ascii_digit).count();
    match n[cifras..].strip_prefix('_') {
        Some(r) if cifras >= 10 => r,
        _ => n,
    }
}

/// La direccion de una nota con un enlace.
fn enlace_de(m: &Mensaje) -> Option<String> {
    matches!(m.clase, None | Some(Clase::Nota))
        .then(|| primer_enlace(&m.texto))
        .flatten()
}

/// `imagen`, `pdf`, `audio`, `video`, `plano`, `enlace` u `otro` (como
/// «Archivos contiene» del motor de consultas).
pub fn tipo_de(m: &Mensaje) -> String {
    match m.clase {
        Some(Clase::Imagen) => "imagen",
        Some(Clase::Voz) => "audio",
        None | Some(Clase::Nota) if enlace_de(m).is_some() => TIPO_ENLACE,
        None | Some(Clase::Nota) => "otro",
        _ => {
            let ext = extension(&nombre_de(m));
            tipo_de_extension(&if ext.is_empty() {
                extension(m.ruta.as_deref().unwrap_or_default())
            } else {
                ext
            })
        }
    }
    .to_string()
}

fn extension(nombre: &str) -> String {
    let n = nombre.rsplit('/').next().unwrap_or_default();
    n.rsplit_once('.')
        .map_or_else(String::new, |(_, e)| e.to_lowercase())
}

/// SHA-256 en hexadecimal; `None` si no se puede leer (aun no ha llegado).
pub fn sha(f: &Path) -> Option<String> {
    type Visto = (u64, Option<SystemTime>, String);
    static VISTOS: OnceLock<Mutex<HashMap<std::path::PathBuf, Visto>>> = OnceLock::new();
    let vistos = || {
        VISTOS
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    };
    let datos = f.metadata().ok().filter(|m| m.is_file())?;
    let (largo, fecha) = (datos.len(), datos.modified().ok());
    if let Some((l, t, s)) = vistos().get(f)
        && *l == largo
        && *t == fecha
    {
        return Some(s.clone());
    }
    let s = pindesk_sincro::disco::sha256_de(&mut std::fs::File::open(f).ok()?).ok()?;
    let mut v = vistos();
    if v.len() > 2000 {
        v.clear();
    }
    v.insert(f.to_path_buf(), (largo, fecha, s.clone()));
    Some(s)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn m(clase: Clase, nombre: &str, ruta: Option<&str>, texto: &str) -> Mensaje {
        Mensaje {
            id: "a".into(),
            uid: Some("U1".into()),
            cuando: 7,
            clase: Some(clase),
            nombre: nombre.into(),
            ruta: ruta.map(Into::into),
            texto: texto.into(),
            ..Default::default()
        }
    }

    /// En el hilo de la ventana, la referencia sin leer el archivo; en otro,
    /// su huella: sale lo mismo que de una vez.
    #[test]
    fn la_huella_se_pone_despues_y_sale_lo_mismo() {
        let raiz = std::env::temp_dir().join(format!("pindesk-huella-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let g = crate::almacen::asegurar_guardados(&raiz, 1, "PC01").unwrap();
        let origen = raiz.join("de fuera.pdf");
        std::fs::write(&origen, vec![7u8; 3_000_001]).unwrap();
        let (rel, bytes) =
            crate::almacen::copiar_adjunto(&raiz, &g.id, "de fuera.pdf", &origen).unwrap();
        assert_eq!((rel.as_str(), bytes), ("archivos/de fuera.pdf", 3_000_001));
        let otra = crate::almacen::copiar_adjunto(&raiz, &g.id, "de fuera.pdf", &origen).unwrap();
        assert_eq!(otra.0, "archivos/de fuera (1).pdf", "no pisa a otro");
        let carpeta = crate::almacen::carpeta(&raiz, &g.id).join("archivos");
        assert_eq!(
            std::fs::read(carpeta.join("de fuera.pdf")).unwrap(),
            std::fs::read(&origen).unwrap()
        );
        // Lo que no se puede leer no deja nada a medias.
        assert!(crate::almacen::copiar_adjunto(&raiz, &g.id, "x", &raiz.join("no")).is_err());
        assert_eq!(std::fs::read_dir(&carpeta).unwrap().count(), 2);

        // Varios a la vez con el mismo nombre: ninguno pisa a otro.
        std::thread::scope(|s| {
            for n in 0..8u8 {
                let (raiz, id) = (&raiz, &g.id);
                s.spawn(move || {
                    let f = raiz.join(format!("origen-{n}"));
                    std::fs::write(&f, [n; 9]).unwrap();
                    crate::almacen::copiar_adjunto(raiz, id, "igual.bin", &f).unwrap();
                });
            }
        });
        let distintos: std::collections::HashSet<Vec<u8>> = std::fs::read_dir(&carpeta)
            .unwrap()
            .map(|e| std::fs::read(e.unwrap().path()).unwrap())
            .filter(|b| b.len() == 9)
            .collect();
        assert_eq!(distintos.len(), 8);

        let m = m(Clase::Archivo, "de fuera.pdf", Some(&rel), "");
        let sin = de_hasta(&raiz, &g.id, &m, None, 0);
        assert!(sin_huella(&sin));
        let entera = de(&raiz, &g.id, &m, None);
        assert!(!sin_huella(&entera) && entera.datos().unwrap().sha.is_some());
        assert_eq!(con_huella(&raiz, &sin, i64::MAX), entera);
        assert_eq!(con_huella(&raiz, &sin, 10), sin, "de lo muy grande, no");
        let enlace = RefArchivo::Enlace("https://a.es".into());
        assert!(!sin_huella(&enlace) && con_huella(&raiz, &enlace, i64::MAX) == enlace);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_nombre_y_el_tipo_como_en_android() {
        let r = m(
            Clase::Archivo,
            "",
            Some("pixpin:files/guardados/1700000000000_plano.DWG"),
            "",
        );
        assert_eq!(
            (nombre_de(&r).as_str(), tipo_de(&r).as_str()),
            ("plano.DWG", "plano")
        );
        let n = m(Clase::Nota, "", None, "mira www.a.es/x.");
        assert_eq!(
            (nombre_de(&n).as_str(), tipo_de(&n).as_str()),
            ("https://www.a.es/x", TIPO_ENLACE)
        );
        assert!(!enlazable(&n) && enlazable(&r));
        let t = m(Clase::Nota, "", None, "\n  hola \n otra");
        assert_eq!(
            (nombre_de(&t).as_str(), tipo_de(&t).as_str()),
            ("hola", "otro")
        );
    }

    #[test]
    fn la_referencia_lleva_la_ruta_que_viaja_y_el_resumen() {
        let raiz = std::env::temp_dir().join(format!("pindesk-ref-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let dir = crate::almacen::carpeta(&raiz, "p1").join("archivos");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"abc").unwrap();
        let mut x = m(Clase::Archivo, "a.pdf", Some("archivos/a.pdf"), "");
        x.resto.insert("thumbhash".into(), "TH".into());
        let r = de(&raiz, "p1", &x, Some("Obra"));
        let d = r.datos().unwrap();
        assert_eq!(d.ruta.as_deref(), Some("guardados/pc/p1/archivos/a.pdf"));
        assert_eq!((d.bytes, d.miniatura.as_deref()), (3, Some("TH")));
        assert_eq!(
            d.sha.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
