//! **El informe de fallos** (Windows a135322f, Android 0.215–0.216): un
//! panico del nucleo deja en `<datos>/registros/fallo.txt` el motivo, el
//! sitio, la traza, la seccion de Ajustes abierta y los ultimos pasos.
//!
//! **En silencio y solo con fallos de verdad** (Windows 2f500d42, Android
//! 0194da5e): ya no salta nada al abrir. Una sesion que no se cerro bien
//! (forzar la salida, apagar, reinstalar) no es un fallo: solo se apunta en
//! el registro. Todo con `pindesk_sistema::informe_de_fallo`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

use pindesk_sistema::informe_de_fallo as f;

static CARPETA: Mutex<Option<PathBuf>> = Mutex::new(None);

fn carpeta() -> Option<PathBuf> {
    CARPETA.lock().ok()?.clone()
}

/// `<datos>/registros`, una vez puesta al arrancar.
pub(crate) fn carpeta_de_registros() -> Option<PathBuf> {
    carpeta()
}

/// **Al arrancar**: pone la carpeta (`<datos>/registros`), el gancho del
/// panico (que guarda el informe y sigue con el gancho de antes), recoge el
/// apunta en el registro si la sesion anterior no se cerro bien y abre la
/// sesion. Ya no devuelve nada que ensenar (`None` siempre; se queda la
/// firma para Swift).
#[uniffi::export]
pub fn informe_al_arrancar(datos: String, version: String) -> Option<String> {
    let c = Path::new(&datos).join("registros");
    f::instalar(&c);
    if let Ok(mut g) = CARPETA.lock() {
        *g = Some(c.clone());
    }
    static GANCHO: Once = Once::new();
    let v = version.clone();
    GANCHO.call_once(move || {
        let antes = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = f::al_panicar(info, &v);
            antes(info);
        }));
    });
    // Lo que quedo de la sesion anterior, para «Por qué se cerró PinDesk»
    // (`crate::por_que_se_cerro`): antes de abrir la nueva.
    if let Some(anterior) = f::sesion_anterior(&c) {
        eprintln!("PinDesk: la sesion anterior no se cerro bien (ultimo paso: {})", anterior.ultimo_paso);
        if let Ok(mut g) = crate::por_que_se_cerro::ANTERIOR.lock() {
            *g = Some(anterior);
        }
    }
    f::abrir_sesion(&c, &version);
    f::paso("PinDesk arranca");
    None
}

/// Lo primero del informe (el motivo y donde), para el aviso.
#[uniffi::export]
pub fn informe_resumen(informe: String) -> String {
    f::lo_ultimo(&informe).lines().take(8).collect::<Vec<_>>().join("\n")
}

/// Ya no hay aviso que descartar (Windows 2f500d42): no hace nada.
#[uniffi::export]
pub fn informe_descartar() {}

/// El informe guardado, si hay (para copiarlo desde Ajustes).
#[uniffi::export]
pub fn informe_guardado() -> Option<String> {
    carpeta().and_then(|c| f::leer(&c))
}

/// Un paso del rastro («Ajustes › Voz», un atajo...).
#[uniffi::export]
pub fn informe_paso(texto: String) {
    f::paso(texto);
}

/// La seccion de Ajustes abierta (vacio al cerrarlos).
#[uniffi::export]
pub fn informe_seccion(seccion: String) {
    f::poner_seccion((!seccion.is_empty()).then_some(seccion.as_str()));
}

/// **Al salir bien**: quita la marca de sesion.
#[uniffi::export]
pub fn informe_al_salir() {
    if let Some(c) = carpeta() {
        f::cerrar_sesion(&c);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_cierre_sin_traza_ya_no_salta_ni_deja_informe() {
        let d = std::env::temp_dir().join(format!("pindesk-mac-fallo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let ds = d.to_string_lossy().to_string();
        assert!(informe_al_arrancar(ds.clone(), "0.1.0".into()).is_none());
        informe_paso("abre Tareas".into());
        // Sin `informe_al_salir` (forzar la salida, reinstalar): no es un
        // fallo, no hay nada que ensenar ni informe guardado.
        assert!(informe_al_arrancar(ds.clone(), "0.1.0".into()).is_none());
        assert!(informe_guardado().is_none());
        // Un informe de verdad (un panico) se guarda y se puede leer.
        f::guardar(&d.join("registros"), "panico de prueba").unwrap();
        assert!(informe_guardado().is_some_and(|t| t.contains("panico de prueba")));
        informe_al_salir();
        let _ = std::fs::remove_dir_all(&d);
    }
}
