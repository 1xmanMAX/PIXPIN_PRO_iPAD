//! **«Enviados» en el Mac** (Windows 6fd05b0f y d8b888c2, Android 0.236):
//! lo que llega suelto de mis aparatos (y no es una foto con un lienzo
//! delante) va a este chat de solo este aparato, que no se sincroniza ni se
//! comparte ni va a las copias. Su caducidad (1, 7 o 30 días, o nunca; lo
//! fijado no caduca) se elige en el menú de uno de sus mensajes, y «Guardar
//! en un chat» lo copia a un chat de verdad (que sí se sincroniza) y lo quita
//! de aquí. Lo que deciden es `pindesk_proyecto::enviados` y
//! `pindesk_sincro::turno`.

use pindesk_proyecto::almacen::Ficha;
use pindesk_proyecto::enviados::{self as e, Caducidad};

use crate::{ErrorNucleo, Nucleo};

/// El id fijo del chat «Enviados» (como ficha y como chat).
#[uniffi::export]
pub fn id_de_enviados() -> String {
    e::ENVIADOS.into()
}

/// **«Detener»** la sincronización (Windows 6fd05b0f): lo que esté en marcha
/// para en su siguiente punto seguro, sin contar como fallo, y la automática
/// se calla diez minutos o hasta la próxima manual.
#[uniffi::export]
pub fn detener_sincronizacion() {
    pindesk_sincro::turno::detener(crate::ahora_ms());
}

/// Si la automática está callada por «Detener».
#[uniffi::export]
pub fn automatica_en_pausa() -> bool {
    pindesk_sincro::turno::automatica_en_pausa(crate::ahora_ms())
}

impl Nucleo {
    /// «Enviados», creado si aún no está.
    pub(crate) fn asegurar_enviados(&self) -> Result<Ficha, ErrorNucleo> {
        let aparato = self.identidad()?.yo.codigo();
        Ok(e::asegurar(self.ruta(), "", crate::ahora_ms(), &aparato)?)
    }

    /// Lo caducado de «Enviados», fuera. Cuántos se fueron.
    pub(crate) fn limpiar_enviados(&self) -> u32 {
        match e::limpiar(self.ruta(), crate::ahora_ms()) {
            Ok(n) => {
                if n > 0 {
                    let carpeta = pindesk_proyecto::almacen::carpeta(self.ruta(), e::ENVIADOS);
                    self.cache_tomada().quitar(&carpeta.join("guardados.jsonl"));
                }
                n as u32
            }
            Err(err) => {
                eprintln!("PinDesk: no se pudo limpiar «Enviados»: {err}");
                0
            }
        }
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Borra lo caducado de «Enviados»** (al arrancar y al cambiar la
    /// caducidad); cuántos se fueron, para el globo.
    pub fn limpiar_lo_caducado_de_enviados(&self) -> u32 {
        self.limpiar_enviados()
    }

    /// La caducidad de «Enviados» en días (`None`: nunca).
    pub fn caducidad_de_enviados(&self) -> Option<u32> {
        e::caducidad(self.ruta()).dias().map(|d| d as u32)
    }

    /// **Pone la caducidad** (3 o 7 días; otro número o `None`, mantener,
    /// Windows 72a39366) y borra lo que ya tocaba. Cuántos se fueron.
    pub fn poner_caducidad_de_enviados(&self, dias: Option<u32>) -> Result<u32, ErrorNucleo> {
        let c = match dias {
            Some(3) => Caducidad::TresDias,
            Some(7) => Caducidad::SieteDias,
            _ => Caducidad::Nunca,
        };
        e::poner_caducidad(self.ruta(), c)?;
        Ok(self.limpiar_enviados())
    }

    /// **«Guardar en un chat»**: los mensajes `ids` de «Enviados» se copian a
    /// `destino` (que sí se sincroniza) y se quitan de «Enviados». Cuántos.
    pub fn guardar_de_enviados(&self, ids: Vec<String>, destino: String) -> Result<u32, ErrorNucleo> {
        if destino == e::ENVIADOS {
            return Ok(0);
        }
        let n = self.reenviar_mensajes(e::ENVIADOS.into(), ids.clone(), destino)?;
        if n > 0 {
            let carpeta = pindesk_proyecto::almacen::carpeta(self.ruta(), e::ENVIADOS);
            let fuera: std::collections::BTreeSet<String> = ids.into_iter().collect();
            pindesk_proyecto::cuaderno::quitar(&carpeta, &fuera)?;
            self.cache_tomada().quitar(&carpeta.join("guardados.jsonl"));
        }
        Ok(n)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn enviados_se_crea_una_vez_caduca_y_se_guarda_en_un_chat() {
        let r = std::env::temp_dir().join(format!("pixpin-enviados-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let f = n.asegurar_enviados().unwrap();
        assert_eq!(f.id, id_de_enviados());
        assert_eq!(n.asegurar_enviados().unwrap().id, f.id, "una sola vez");
        assert_eq!(n.caducidad_de_enviados(), Some(7));
        let nota = r.join("nota.txt");
        std::fs::write(&nota, "hola").unwrap();
        let m = n.adjuntar(f.id.clone(), nota.display().to_string(), Some("nota.txt".into())).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap();
        assert_eq!(n.guardar_de_enviados(vec![m.id.clone()], chat.id.clone()).unwrap(), 1);
        assert!(n.ultimos_mensajes(f.id.clone(), 10).unwrap().mensajes.is_empty());
        assert_eq!(n.ultimos_mensajes(chat.id, 10).unwrap().mensajes.len(), 1);
        // Caso negativo: a «Enviados» no se guarda nada desde «Enviados».
        assert_eq!(n.guardar_de_enviados(vec!["x".into()], f.id).unwrap(), 0);
        assert_eq!(n.poner_caducidad_de_enviados(None).unwrap(), 0);
        assert_eq!(n.caducidad_de_enviados(), None);
        let _ = std::fs::remove_dir_all(&r);
    }
}
