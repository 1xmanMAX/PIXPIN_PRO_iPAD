//! **«Editar en…»** (Windows «Editar en Word…», Android 0.223 e62cbbcb): un
//! Word, Excel, PowerPoint, OpenDocument, RTF, Markdown, texto, CSV o HTML
//! del chat se abre **de verdad** (nunca una copia) en la app del Mac que lo
//! edita; lo que se guarde alli vuelve al chat con la marca «editado» {app,
//! fecha, veces} en su mensaje, la misma que pone el movil (viaja). Lo
//! abierto se apunta en `sincro/editando-fuera.txt` (no viaja) y se mira
//! cada poco (`pindesk_proyecto::editado_fuera`).

use std::path::Path;

use pindesk_proyecto::editado_fuera as ef;

use crate::{ErrorNucleo, Nucleo};

/// La marca «editado» de un mensaje.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EditadoFuera {
    /// La aplicacion («Microsoft Word», «Pages»…).
    pub app: String,
    /// Cuando se guardo por ultima vez (ms).
    pub fecha: i64,
    pub veces: u32,
}

/// Si el archivo de `ruta` se ofrece para editar fuera.
#[uniffi::export]
pub fn se_edita_fuera(ruta: String) -> bool {
    ef::se_edita(Path::new(&ruta))
}

/// El chat y el mensaje del archivo abierto en un visor (para «Editar»
/// desde la barra del visor, Windows 918d926d).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MensajeDelArchivo {
    pub chat: String,
    pub mensaje: String,
}

#[uniffi::export]
impl Nucleo {
    /// **De que mensaje es el archivo** abierto en un visor
    /// (`editado_fuera::mensaje_del_archivo`): si es de un chat, al editarlo
    /// fuera vuelve con la marca «editado»; si no, `None` y se abre tal cual.
    pub fn mensaje_del_archivo(&self, ruta: String) -> Option<MensajeDelArchivo> {
        ef::mensaje_del_archivo(self.ruta(), Path::new(&ruta))
            .map(|(chat, m)| MensajeDelArchivo { chat, mensaje: m.id })
    }

    /// **Apunta** que el archivo `ruta` del mensaje `mensaje` del chat `chat`
    /// se abrio en `app`, para traer lo que se guarde.
    pub fn editar_fuera_apuntar(
        &self,
        chat: String,
        mensaje: String,
        ruta: String,
        app: String,
    ) -> Result<(), ErrorNucleo> {
        ef::abierto(self.ruta(), &chat, &mensaje, Path::new(&ruta), &app, crate::ahora_ms())?;
        Ok(())
    }

    /// **Mira lo abierto fuera** y pone la marca a lo que cambio. Devuelve
    /// los chats y las apps de lo que volvio (para releer y avisar).
    pub fn editar_fuera_revisar(&self) -> Vec<VueltaDeFuera> {
        ef::revisar(self.ruta(), crate::ahora_ms())
            .into_iter()
            .map(|v| VueltaDeFuera {
                chat: v.ficha,
                mensaje: v.mensaje.id,
                app: v.app,
            })
            .collect()
    }

    /// Si queda algo abierto fuera que mirar.
    pub fn editar_fuera_pendiente(&self) -> bool {
        !ef::leer(self.ruta()).is_empty()
    }
}

/// Lo que volvio de otra aplicacion.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VueltaDeFuera {
    pub chat: String,
    pub mensaje: String,
    pub app: String,
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_ofrece_lo_que_se_guarda_de_vuelta() {
        assert!(se_edita_fuera("/tmp/informe.docx".into()));
        assert!(se_edita_fuera("/tmp/notas.md".into()));
        // Desde Windows 0.25.16 (Android 0.280), fotos y PDF tambien.
        assert!(se_edita_fuera("/tmp/plano.pdf".into()));
        assert!(se_edita_fuera("/tmp/foto.png".into()));
        // Caso negativo: lo que no tiene aplicacion que lo edite.
        assert!(!se_edita_fuera("/tmp/copia.zip".into()));
        assert!(!se_edita_fuera("/tmp/sin-extension".into()));
    }
}
