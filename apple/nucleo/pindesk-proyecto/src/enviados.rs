//! **«Enviados» en el PC** (§9.4 de la guia de Android para Windows, puerto
//! de `EnviadosEnElTelefono` de `sincro/Enviados.kt`, Android 0.236).
//!
//! Lo que llega de otro aparato propio (por `suelto`, o por el codigo/QR
//! desde un aparato del grupo) entra en un chat de **solo este equipo**, con
//! el id fijo [`ENVIADOS`] (el mismo en todos los aparatos, a proposito), y
//! no en el chat abierto ni en «Mensajes guardados»: desde ahi la vuelta
//! siguiente lo devolvia a todos los aparatos («absurdo», dijo el usuario).
//!
//! - **No viaja**: la sincronizacion lo salta en los dos sentidos
//!   (`pindesk_sincro::turno`), no se comparte con personas ni sube a la
//!   nube, sus lapidas no se mandan y no lleva copias de seguridad.
//! - **Caduca** ([`Caducidad`]: en 3 o en 7 dias —7 si no se cambia— o se
//!   mantiene; lo fijado no): [`limpiar`] lo borra con su adjunto. Se elige
//!   con los tres botones de arriba del chat (21-nov-2026, el dueno), y cada
//!   cosa dice cuando llego y cuando se borra ([`se_borra_el`]).
//! - **«Guardar en un chat»** lo copia a un chat normal (como «Reenviar»,
//!   con codigos nuevos) y lo quita de aqui: desde ahi se sincroniza.
//!
//! Lo que se elige de la caducidad vive en `<raiz>/sincro/enviados.json`
//! (`{"caducidad":"SIETE_DIAS"}`): no viaja.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::almacen::{self, Ficha, Indice};
use crate::cuaderno;
pub use pindesk_sincro::turno::{Caducidad, ENVIADOS, NOMBRE_ENVIADOS};

/// Si la ficha es la de «Enviados».
pub fn es_enviados(f: &Ficha) -> bool {
    f.id == ENVIADOS
}

/// **El chat «Enviados», creado si aun no esta** (`asegurar`). Su id de
/// ficha y de chat es [`ENVIADOS`]; el nombre que se ve, `nombre` (el del
/// idioma), solo al nacer.
pub fn asegurar(raiz: &Path, nombre: &str, cuando: i64, aparato: &str) -> std::io::Result<Ficha> {
    let ya = |i: &Indice| i.proyectos.iter().find(|f| es_enviados(f)).cloned();
    if let Some(f) = ya(&Indice::leer_si_esta(raiz)?) {
        return Ok(f);
    }
    let mut f = Ficha::nueva(
        if nombre.trim().is_empty() {
            NOMBRE_ENVIADOS
        } else {
            nombre
        },
        cuando,
        aparato,
    );
    f.id = ENVIADOS.to_string();
    f.resto.insert(
        crate::vista::MARCA_CHAT.into(),
        serde_json::Value::String(ENVIADOS.into()),
    );
    std::fs::create_dir_all(almacen::carpeta(raiz, ENVIADOS))?;
    Indice::cambiar(raiz, |i| {
        if let Some(f) = ya(i) {
            return Ok(f);
        }
        i.proyectos.push(f.clone());
        Ok(f)
    })
}

fn archivo_de_ajustes(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("enviados.json")
}

/// La caducidad elegida (7 dias si nada).
pub fn caducidad(raiz: &Path) -> Caducidad {
    let leida = std::fs::read_to_string(archivo_de_ajustes(raiz))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    Caducidad::de(
        leida
            .as_ref()
            .and_then(|v| v.get("caducidad"))
            .and_then(|v| v.as_str()),
    )
}

pub fn poner_caducidad(raiz: &Path, c: Caducidad) -> std::io::Result<()> {
    let f = archivo_de_ajustes(raiz);
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p)?;
    }
    pindesk_sincro::disco::escribir_atomico(
        &f,
        serde_json::json!({ "caducidad": c.nombre() })
            .to_string()
            .as_bytes(),
    )
}

/// Los mensajes de «Enviados» que ya tocaba borrar.
pub fn caducados(mensajes: &[cuaderno::Mensaje], ahora: i64, c: Caducidad) -> Vec<String> {
    mensajes
        .iter()
        .filter(|m| c.caducado(Some(ENVIADOS), m.fijado, m.cuando, ahora))
        .map(|m| m.id.clone())
        .collect()
}

/// **Cuando se borra** un mensaje de «Enviados» con la caducidad `c`
/// (milisegundos UTC), o `None` si se mantiene (fijado, o «Mantener»): la
/// fecha de «Se borra el …» de su burbuja.
pub fn se_borra_el(m: &cuaderno::Mensaje, c: Caducidad) -> Option<i64> {
    c.caduca(Some(ENVIADOS), m.fijado, m.cuando)
}

/// Cuantos se borran en menos de un dia (el aviso de arriba del chat).
pub fn por_caducar(mensajes: &[cuaderno::Mensaje], ahora: i64, c: Caducidad) -> usize {
    mensajes
        .iter()
        .filter(|m| c.por_caducar(Some(ENVIADOS), m.fijado, m.cuando, ahora))
        .count()
}

/// **Borra lo caducado**, con su adjunto (`EnviadosEnElTelefono.limpiar`).
/// Devuelve cuantos se fueron: quien llama avisa.
///
/// El archivo que enlaza una fila de la Mesa **se queda en su sitio**, donde
/// la fila lo encuentra; cuando se quite el ultimo enlace ira a la papelera,
/// como cualquier otro sin mensaje. Si no se puede leer lo que enlaza la
/// Mesa, no caduca nada: se queda para la proxima.
pub fn limpiar(raiz: &Path, ahora: i64) -> std::io::Result<usize> {
    let carpeta = almacen::carpeta(raiz, ENVIADOS);
    if !carpeta.join("guardados.jsonl").is_file() {
        return Ok(0);
    }
    let c = cuaderno::Cuaderno::leer_de(&carpeta)?;
    let fuera: BTreeSet<String> = caducados(&c.mensajes, ahora, caducidad(raiz))
        .into_iter()
        .collect();
    if fuera.is_empty() {
        return Ok(0);
    }
    pindesk_sincro::disco::Disco::filas_de_mesa(&crate::vista::DiscoPc::nuevo(raiz))?;
    let quitados = cuaderno::quitar(&carpeta, &fuera)?;
    for m in &quitados {
        // Se pregunta por cada uno, ya sin su mensaje: una fila pudo
        // enlazarlo entretanto.
        if !crate::vista::enlazado(raiz, ENVIADOS, m) {
            borrar_su_adjunto(&carpeta, m);
        }
    }
    Ok(quitados.len())
}

/// El fichero de un mensaje de «Enviados», si es de su carpeta y ningun otro
/// mensaje lo nombra.
fn borrar_su_adjunto(carpeta: &Path, m: &cuaderno::Mensaje) {
    let Some(rel) = m.ruta.as_deref().filter(|r| r.starts_with("archivos/")) else {
        return;
    };
    if rel.split(['/', '\\']).any(|t| t == "..") {
        return;
    }
    let sigue = cuaderno::Cuaderno::leer_de(carpeta)
        .map(|c| c.mensajes.iter().any(|o| o.ruta.as_deref() == Some(rel)))
        .unwrap_or(true);
    if !sigue {
        let _ = std::fs::remove_file(carpeta.join(rel));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DIA: i64 = 24 * 60 * 60 * 1000;

    fn temporal(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-enviados-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn adjunto(raiz: &Path, nombre: &str, cuando: i64, fijado: bool) -> String {
        let rel = almacen::guardar_adjunto(raiz, ENVIADOS, nombre, b"datos").unwrap();
        let mut m = cuaderno::Mensaje::adjunto(
            cuaderno::Clase::Archivo,
            nombre,
            &rel,
            5,
            &cuaderno::Sello {
                cuando,
                numero: 1,
                aparato: "PC01".into(),
                proyecto: ENVIADOS.into(),
            },
        );
        m.fijado = fijado;
        cuaderno::anadir(&almacen::carpeta(raiz, ENVIADOS), &m).unwrap();
        rel
    }

    #[test]
    fn nace_una_vez_con_su_id_fijo_y_su_chat_es_enviados() {
        let raiz = temporal("nace");
        let f = asegurar(&raiz, "Enviados", 1, "PC01").unwrap();
        assert_eq!(f.id, ENVIADOS);
        let otra = asegurar(&raiz, "Sent", 2, "PC01").unwrap();
        assert_eq!(otra.nombre, "Enviados", "no se duplica ni se renombra");
        assert_eq!(Indice::leer(&raiz).proyectos.len(), 1);
        assert_eq!(
            crate::vista::chat_de_ficha(&raiz, ENVIADOS).as_deref(),
            Some(ENVIADOS),
            "con el id con que la sincronizacion lo reconoce"
        );
    }

    #[test]
    fn lo_caducado_se_va_con_su_adjunto_y_lo_fijado_se_queda() {
        let raiz = temporal("caduca");
        asegurar(&raiz, "Enviados", 1, "PC01").unwrap();
        let viejo = adjunto(&raiz, "viejo.pdf", 0, false);
        let fijado = adjunto(&raiz, "fijado.pdf", 1, true);
        let nuevo = adjunto(&raiz, "nuevo.pdf", 6 * DIA, false);
        assert_eq!(caducidad(&raiz), Caducidad::SieteDias);
        assert_eq!(limpiar(&raiz, 6 * DIA).unwrap(), 0, "aun no");
        assert_eq!(
            limpiar(&raiz, 7 * DIA).unwrap(),
            1,
            "el viejo, no el fijado"
        );
        let carpeta = almacen::carpeta(&raiz, ENVIADOS);
        assert!(!carpeta.join(&viejo).exists());
        assert!(carpeta.join(&fijado).exists());
        assert!(carpeta.join(&nuevo).exists());
        let c = cuaderno::Cuaderno::leer_de(&carpeta).unwrap();
        assert_eq!(c.mensajes.len(), 2);
        assert_eq!(
            por_caducar(&c.mensajes, 12 * DIA + 1, Caducidad::SieteDias),
            1
        );
        // Con «nunca», nada se va.
        poner_caducidad(&raiz, Caducidad::Nunca).unwrap();
        assert_eq!(caducidad(&raiz), Caducidad::Nunca);
        assert_eq!(limpiar(&raiz, 999 * DIA).unwrap(), 0);
        // Y con tres dias, lo de hace cuatro se va.
        poner_caducidad(&raiz, Caducidad::TresDias).unwrap();
        assert_eq!(caducidad(&raiz), Caducidad::TresDias);
        assert_eq!(
            limpiar(&raiz, 9 * DIA - 1).unwrap(),
            0,
            "el nuevo es del 6: aun no"
        );
        assert_eq!(limpiar(&raiz, 9 * DIA).unwrap(), 1);
    }

    /// Cada cosa dice cuando se borra (21-nov-2026); lo fijado y
    /// «Mantener», ninguna fecha.
    #[test]
    fn se_borra_el_dia_de_su_caducidad() {
        let mut m = cuaderno::Mensaje {
            cuando: 5 * DIA,
            ..cuaderno::Mensaje::default()
        };
        assert_eq!(se_borra_el(&m, Caducidad::TresDias), Some(8 * DIA));
        assert_eq!(se_borra_el(&m, Caducidad::SieteDias), Some(12 * DIA));
        assert_eq!(se_borra_el(&m, Caducidad::Nunca), None);
        m.fijado = true;
        assert_eq!(se_borra_el(&m, Caducidad::TresDias), None);
    }

    #[test]
    fn sin_enviados_limpiar_no_hace_nada() {
        let raiz = temporal("sin");
        assert_eq!(limpiar(&raiz, i64::MAX / 2).unwrap(), 0);
    }
}
