//! **El informe de fallos** (Windows a135322f, Android 0.215–0.216): un
//! panico del nucleo deja en `<datos>/registros/fallo.txt` el motivo, el
//! sitio, la traza, la seccion de Ajustes abierta y los ultimos pasos; un
//! cierre sin traza (la app de Swift se cayo) se nota porque la marca de
//! sesion sigue puesta al abrir, y deja su informe con el rastro paso a paso.
//! Al abrir otra vez, Swift ensena «PinDesk se cerró inesperadamente» con
//! «Copiar» y «Descartar». Todo con `pindesk_sistema::informe_de_fallo`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

use pindesk_sistema::informe_de_fallo as f;

static CARPETA: Mutex<Option<PathBuf>> = Mutex::new(None);

fn carpeta() -> Option<PathBuf> {
    CARPETA.lock().ok()?.clone()
}

/// **Al arrancar**: pone la carpeta (`<datos>/registros`), el gancho del
/// panico (que guarda el informe y sigue con el gancho de antes), recoge el
/// cierre sin traza de la vez anterior y abre la sesion. Devuelve el informe
/// pendiente, si lo hay, para ensenarlo.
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
    f::recoger_cierre_sin_traza(&c, &version);
    f::abrir_sesion(&c);
    f::paso("PinDesk arranca");
    f::pendiente(&c)
}

/// Lo primero del informe (el motivo y donde), para el aviso.
#[uniffi::export]
pub fn informe_resumen(informe: String) -> String {
    f::lo_ultimo(&informe).lines().take(8).collect::<Vec<_>>().join("\n")
}

/// Visto el aviso: deja de estar pendiente (el fichero se queda).
#[uniffi::export]
pub fn informe_descartar() {
    if let Some(c) = carpeta() {
        f::descartar(&c);
    }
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
    fn un_cierre_sin_traza_deja_informe_y_se_descarta() {
        let d = std::env::temp_dir().join(format!("pindesk-mac-fallo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let ds = d.to_string_lossy().to_string();
        // La primera vez no hay nada.
        assert!(informe_al_arrancar(ds.clone(), "0.1.0".into()).is_none());
        informe_paso("abre Tareas".into());
        // Sin `informe_al_salir`: la vez siguiente hay informe con el rastro.
        let i = informe_al_arrancar(ds.clone(), "0.1.0".into()).expect("cierre sin traza");
        assert!(i.contains("abre Tareas"), "{i}");
        assert!(!informe_resumen(i).is_empty());
        informe_descartar();
        informe_al_salir();
        // Caso negativo: salio bien, no hay informe.
        assert!(informe_al_arrancar(ds, "0.1.0".into()).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
