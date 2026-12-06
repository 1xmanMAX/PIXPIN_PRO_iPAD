//! **Si un lienzo que no esta en este aparato va a llegar** (29-nov-2026).
//!
//! El dueno vio en el PC varios lienzos de hace dos meses con «El lienzo
//! llegara al sincronizar». Llegar no iban a llegar: la sincronizacion trae
//! todo archivo que el otro aparato ofrece y aqui falta (`diferencia::plan`,
//! «solo el lo tiene: me lo traigo»), y el movil solo ofrece los lienzos que
//! tiene en su disco (`Disco.alcanceCon` de Android: `if (!f.isFile) return`).
//! Un lienzo que tampoco esta en el movil no viaja nunca, y el PC lo esperaba
//! para siempre.
//!
//! Lo que si se sabe aqui es **lo acordado** con cada aparato al cerrar cada
//! chat (`Base`, en `sincro/base/<aparato>/<chat>.json`, el mismo en los dos
//! lados): los mensajes que los dos tenian y los archivos que los dos tenian
//! iguales. Si con algun aparato ya se acordo el mensaje del lienzo (o la hoja
//! del proyecto que lo nombra) y su lienzo **no** entro en lo acordado, en
//! esa vuelta el lienzo no paso: el otro no lo tenia (o no se pudo pasar). No
//! es «llegara»: es [Paradero::NoLlego], y la burbuja lo dice para que se
//! abra en el otro aparato (al abrirlo alli se guarda y viaja).
//!
//! Mientras ningun aparato haya acordado el mensaje (acaba de llegar y la
//! vuelta aun no cerro, o nunca se sincronizo ese chat), es
//! [Paradero::Pendiente]: lo de siempre.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use crate::base::Base;
use crate::disco::limpio;
use crate::formato_lienzo;

/// Que se sabe de un lienzo que no esta en este aparato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paradero {
    /// Aun no se ha cerrado ninguna vuelta con su mensaje: llegara.
    Pendiente,
    /// Ya se acordo su mensaje con otro aparato y el lienzo no paso.
    NoLlego,
}

/// Lo que hace falta de una `Base` para responder, sin el resto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Acordado {
    /// Los codigos unicos de los mensajes acordados.
    mensajes: HashSet<String>,
    /// Los dibujos cuyo lienzo se acordo (`pins/draw/<id>.excalidraw.gz` o
    /// `.pindesk.gz`).
    lienzos: HashSet<String>,
    /// Los dibujos de las hojas del proyecto acordado.
    hojas: HashSet<String>,
}

impl Acordado {
    /// Lo que importa de `base`.
    pub fn de(base: &Base) -> Acordado {
        let lienzos = base
            .archivos
            .claves()
            .filter_map(|rel| rel.strip_prefix("pins/draw/"))
            .filter(|r| formato_lienzo::es_del_almacen(r))
            .map(|r| formato_lienzo::sin_almacen(r).to_string())
            .collect();
        let hojas = base
            .proyecto
            .as_deref()
            .and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())
            .and_then(|p| p.get("hojas").and_then(|h| h.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|h| h.get("dibujo").and_then(|d| d.as_str()))
            .map(str::to_string)
            .collect();
        Acordado {
            mensajes: base.mensajes.claves().map(str::to_string).collect(),
            lienzos,
            hojas,
        }
    }
}

/// **La regla, sin disco**: de lo acordado con cada aparato, `unico` (el
/// codigo unico del mensaje) y `dibujo` (su `referencia`).
pub fn paradero_en(acordados: &[Acordado], unico: &str, dibujo: &str) -> Paradero {
    let mut con_el = acordados
        .iter()
        .filter(|a| a.mensajes.contains(unico) || a.hojas.contains(dibujo))
        .peekable();
    if con_el.peek().is_none() {
        return Paradero::Pendiente;
    }
    if con_el.any(|a| a.lienzos.contains(dibujo)) {
        // Con ese aparato si se acordo: si aqui falta, se borro despues y la
        // vuelta siguiente lo trae.
        Paradero::Pendiente
    } else {
        Paradero::NoLlego
    }
}

/// Lo acordado leido, por fichero y con su fecha: una burbuja se lee de
/// nuevo con cada sincronizacion y no hay que releer las bases cada vez.
type Recordado = HashMap<PathBuf, (Option<SystemTime>, u64, Acordado)>;

static RECORDADO: Mutex<Option<Recordado>> = Mutex::new(None);

/// Lo acordado de `chat` con cada aparato, de `sincro` (la carpeta
/// `sincro/` de la raiz).
pub fn acordados(sincro: &Path, chat: &str) -> Vec<Acordado> {
    let nombre = format!("{}.json", limpio(chat));
    let Ok(aparatos) = std::fs::read_dir(sincro.join("base")) else {
        return Vec::new();
    };
    let mut salida = Vec::new();
    let mut recordado = RECORDADO.lock().unwrap_or_else(|e| e.into_inner());
    let recordado = recordado.get_or_insert_with(HashMap::new);
    for a in aparatos.flatten() {
        let ruta = a.path().join(&nombre);
        let Ok(meta) = std::fs::metadata(&ruta) else {
            continue;
        };
        let sello = (meta.modified().ok(), meta.len());
        if let Some((f, l, ac)) = recordado.get(&ruta)
            && (*f, *l) == sello
        {
            salida.push(ac.clone());
            continue;
        }
        let Some(base) = std::fs::read_to_string(&ruta)
            .ok()
            .and_then(|t| serde_json::from_str::<Base>(&t).ok())
        else {
            continue;
        };
        let ac = Acordado::de(&base);
        recordado.insert(ruta, (sello.0, sello.1, ac.clone()));
        salida.push(ac);
    }
    salida
}

/// [paradero_en] con lo acordado en disco.
pub fn paradero(sincro: &Path, chat: &str, unico: &str, dibujo: &str) -> Paradero {
    paradero_en(&acordados(sincro, chat), unico, dibujo)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::base::Mapa;

    fn base(mensajes: &[&str], archivos: &[&str], proyecto: Option<&str>) -> Base {
        Base {
            mensajes: mensajes
                .iter()
                .map(|m| (m.to_string(), "r".to_string()))
                .collect::<Mapa>(),
            archivos: archivos
                .iter()
                .map(|a| (a.to_string(), "r".to_string()))
                .collect::<Mapa>(),
            proyecto: proyecto.map(str::to_string),
        }
    }

    #[test]
    fn un_mensaje_acordado_sin_su_lienzo_no_llego() {
        let a = Acordado::de(&base(&["U1"], &["pins/draw/otro.excalidraw.gz"], None));
        assert_eq!(paradero_en(&[a], "U1", "dib-1"), Paradero::NoLlego);
    }

    #[test]
    fn sin_acordar_el_mensaje_aun_llegara() {
        // Ningun aparato: nunca se sincronizo el chat.
        assert_eq!(paradero_en(&[], "U1", "dib-1"), Paradero::Pendiente);
        // Lo acordado es de antes de que llegara el mensaje.
        let a = Acordado::de(&base(&["U0"], &[], None));
        assert_eq!(paradero_en(&[a], "U1", "dib-1"), Paradero::Pendiente);
    }

    #[test]
    fn si_con_algun_aparato_se_acordo_el_lienzo_llegara() {
        let sin = Acordado::de(&base(&["U1"], &[], None));
        for rel in [
            "pins/draw/dib-1.excalidraw.gz",
            "pins/draw/dib-1.pindesk.gz",
        ] {
            let con = Acordado::de(&base(&["U1"], &[rel], None));
            assert_eq!(
                paradero_en(&[sin.clone(), con], "U1", "dib-1"),
                Paradero::Pendiente,
                "{rel}"
            );
        }
        // Caso negativo: un lienzo de nombre parecido no es el suyo.
        let parecido = Acordado::de(&base(&["U1"], &["pins/draw/dib-10.excalidraw.gz"], None));
        assert_eq!(paradero_en(&[parecido], "U1", "dib-1"), Paradero::NoLlego);
    }

    #[test]
    fn la_hoja_del_proyecto_acordado_cuenta_como_su_mensaje() {
        // La hoja sin mensaje que el PC ensena en el chat: su codigo es el de
        // la hoja, que no esta en los mensajes; la hoja si, en el proyecto.
        let p = r#"{"id":"p","hojas":[{"id":"h1","dibujo":"dib-1"}]}"#;
        let a = Acordado::de(&base(&[], &[], Some(p)));
        assert_eq!(paradero_en(&[a], "HOJA", "dib-1"), Paradero::NoLlego);
        let b = Acordado::de(&base(&[], &[], Some(p)));
        assert_eq!(paradero_en(&[b], "HOJA", "dib-2"), Paradero::Pendiente);
    }

    #[test]
    fn se_lee_lo_acordado_de_cada_aparato_y_se_relee_si_cambia() {
        let dir = std::env::temp_dir().join(format!("pindesk-paradero-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sincro = dir.join("sincro");
        let escribir = |aparato: &str, b: &Base| {
            let f = sincro.join("base").join(aparato).join("chat_1.json");
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b.texto_kotlin()).unwrap();
        };
        assert_eq!(
            paradero(&sincro, "chat 1", "U1", "dib-1"),
            Paradero::Pendiente
        );
        escribir("movil", &base(&["U1"], &[], None));
        assert_eq!(
            paradero(&sincro, "chat 1", "U1", "dib-1"),
            Paradero::NoLlego
        );
        // Otro chat no cuenta.
        assert_eq!(
            paradero(&sincro, "chat 2", "U1", "dib-1"),
            Paradero::Pendiente
        );
        // Llega en la vuelta siguiente: lo acordado cambia y se relee.
        std::thread::sleep(std::time::Duration::from_millis(20));
        escribir(
            "movil",
            &base(
                &["U1"],
                &["pins/draw/dib-1.excalidraw.gz", "x/y.json"],
                None,
            ),
        );
        assert_eq!(
            paradero(&sincro, "chat 1", "U1", "dib-1"),
            Paradero::Pendiente
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
