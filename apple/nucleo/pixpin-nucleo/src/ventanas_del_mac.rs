//! **Las ventanas de PinDesk abiertas en el Mac**, de delante a atras, para
//! el agente (Windows 5d7ac779: el modo Estudio va de serie con un lector,
//! una nota o un lienzo delante, y «búscame el ejercicio 3 del tema 4»
//! busca en el documento abierto). Swift las cuenta cada vez que una
//! ventana pasa delante o se cierra ([`ventanas_del_mac`]).

use std::sync::Mutex;

use pindesk_agente::app::{Clase, Ventana};

/// Una ventana como la cuenta Swift: su titulo, su clase (`lector`,
/// `nota`, `lienzo`, `chat`, `ajustes` u `otra`) y, en un lector, la ruta
/// de su documento.
#[derive(Debug, Clone, uniffi::Record)]
pub struct VentanaDelMac {
    pub titulo: String,
    pub clase: String,
    pub documento: Option<String>,
}

static ABIERTAS: Mutex<Vec<VentanaDelMac>> = Mutex::new(Vec::new());

/// Las ventanas de ahora, de delante a atras.
#[uniffi::export]
pub fn ventanas_del_mac(lista: Vec<VentanaDelMac>) {
    *ABIERTAS.lock().unwrap_or_else(|e| e.into_inner()) = lista;
}

fn clase(c: &str) -> Clase {
    match c {
        "lector" => Clase::Lector,
        "nota" => Clase::Nota,
        "lienzo" => Clase::Lienzo,
        "chat" => Clase::Chat,
        "ajustes" => Clase::Ajustes,
        _ => Clase::Otra,
    }
}

/// Las del agente ([`pindesk_agente::app::App::ventanas`]).
pub(crate) fn para_el_agente() -> Vec<Ventana> {
    ABIERTAS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .enumerate()
        .map(|(i, v)| Ventana {
            id: i as i64 + 1,
            titulo: v.titulo.clone(),
            clase: clase(&v.clase),
            documento: v.documento.clone(),
        })
        .collect()
}

/// **El texto de cada pagina** de `ruta` (para la navegacion del modo
/// Estudio): el de un PDF, pagina a pagina; de lo demas, `None` (lo lee
/// la app entero).
pub(crate) fn paginas_de_pdf(ruta: &str) -> Option<Vec<String>> {
    let p = std::path::Path::new(ruta);
    let es_pdf = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if !es_pdf {
        return None;
    }
    pindesk_pdf::texto::de_fichero(p).ok().map(|v| v.into_iter().map(|h| h.texto).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_ventanas_llegan_al_agente() {
        ventanas_del_mac(vec![
            VentanaDelMac { titulo: "Tema 4".into(), clase: "lector".into(), documento: Some("/x/tema.pdf".into()) },
            VentanaDelMac { titulo: "Chat".into(), clase: "chat".into(), documento: None },
        ]);
        let v = para_el_agente();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].clase, Clase::Lector);
        assert_eq!(v[0].documento.as_deref(), Some("/x/tema.pdf"));
        assert_eq!(v[1].clase, Clase::Chat);
        assert!(paginas_de_pdf("/x/nota.md").is_none());
        ventanas_del_mac(Vec::new());
    }
}
