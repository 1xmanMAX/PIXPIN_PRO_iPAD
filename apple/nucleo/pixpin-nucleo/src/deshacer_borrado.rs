//! **Un solo «Deshacer» para lo borrado en un chat** (Windows deed61e8,
//! Android 1e52755e): tras borrar sale «Borrado «…» con N elementos ·
//! Deshacer» y todo vuelve de la papelera de una vez (una clase entera, con
//! su nota, sus fotos, sus clips y sus archivos), y las fotos que se
//! conservaron en el chat vuelven a su clase. Lo mismo con los restos de
//! clases ya borradas que se recogen al abrir un chat. La logica de disco
//! es `pindesk_proyecto::vista::{deshacer_borrado, recoger_restos_de_clases}`;
//! aqui se guarda lo ultimo borrado hasta que Swift pulse «Deshacer» u
//! olvide el aviso. Los textos los pone Swift (`borr-cont-*`).

use std::path::PathBuf;
use std::sync::Mutex;

use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::vista;

use crate::chats::validar_chat;
use crate::{ErrorNucleo, Nucleo};

/// Lo que se puede devolver (uno a la vez, el ultimo).
struct Deshacer {
    raiz: PathBuf,
    ficha: String,
    van: Vec<Mensaje>,
    sueltas: Vec<Mensaje>,
}

static ULTIMO: Mutex<Option<Deshacer>> = Mutex::new(None);

fn guardar(d: Option<Deshacer>) {
    *ULTIMO.lock().unwrap_or_else(|e| e.into_inner()) = d;
}

fn se_puede(raiz: &std::path::Path, ficha: &str) -> bool {
    vista::chat_de_ficha(raiz, ficha).is_some_and(|c| vista::se_puede_deshacer(&c))
}

#[uniffi::export]
impl Nucleo {
    /// **Antes de borrar** `ids` del chat (y de soltar las fotos `sueltas`
    /// que se conservan): se apunta como son ahora para poder devolverlos.
    /// `false` si este chat no tiene papelera («Enviados») o no hay nada: no
    /// se ensena «Deshacer».
    pub fn preparar_deshacer(
        &self,
        chat: String,
        ids: Vec<String>,
        sueltas: Vec<String>,
    ) -> Result<bool, ErrorNucleo> {
        validar_chat(&chat)?;
        let raiz = self.ruta();
        if ids.is_empty() || !se_puede(raiz, &chat) {
            guardar(None);
            return Ok(false);
        }
        let carpeta = almacen::carpeta(raiz, &chat);
        let todos = cuaderno::Cuaderno::leer_de(&carpeta).unwrap_or_default().mensajes;
        let de = |v: &[String]| todos.iter().filter(|m| v.contains(&m.id)).cloned().collect::<Vec<_>>();
        let van = de(&ids);
        if van.is_empty() {
            guardar(None);
            return Ok(false);
        }
        guardar(Some(Deshacer {
            raiz: raiz.to_path_buf(),
            ficha: chat,
            van,
            sueltas: de(&sueltas),
        }));
        Ok(true)
    }

    /// **«Deshacer»**: devuelve lo ultimo borrado. Devuelve el chat en que
    /// volvio algo (para releerlo) o `None`.
    pub fn deshacer_borrado(&self) -> Result<Option<String>, ErrorNucleo> {
        let Some(d) = ULTIMO.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return Ok(None);
        };
        if d.raiz != self.ruta() {
            return Ok(None);
        }
        let algo = vista::deshacer_borrado(&d.raiz, &d.ficha, &d.van, &d.sueltas, crate::ahora_ms())?;
        let carpeta = almacen::carpeta(&d.raiz, &d.ficha);
        self.cache_tomada().quitar(&carpeta.join("guardados.jsonl"));
        Ok(algo.then_some(d.ficha))
    }

    /// El aviso se fue sin pulsar «Deshacer».
    pub fn olvidar_deshacer(&self) {
        guardar(None);
    }

    /// **Al abrir un chat** (`vista::recoger_restos_de_clases`): lo que
    /// dejaron sueltas las clases ya borradas va a la papelera con su clase.
    /// Devuelve cuantos se recogieron; con alguno, queda listo su
    /// «Deshacer».
    pub fn recoger_restos_de_clases(&self, chat: String) -> Result<u32, ErrorNucleo> {
        validar_chat(&chat)?;
        let raiz = self.ruta();
        let van = vista::recoger_restos_de_clases(raiz, &chat, crate::ahora_ms())?;
        if van.is_empty() {
            return Ok(0);
        }
        let carpeta = almacen::carpeta(raiz, &chat);
        self.cache_tomada().quitar(&carpeta.join("guardados.jsonl"));
        let n = van.len() as u32;
        if se_puede(raiz, &chat) {
            guardar(Some(Deshacer {
                raiz: raiz.to_path_buf(),
                ficha: chat,
                van,
                sueltas: Vec::new(),
            }));
        }
        Ok(n)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_borrado_vuelve_con_deshacer_y_sin_preparar_no_vuelve_nada() {
        let r = std::env::temp_dir().join(format!("pixpin-deshacer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap();
        let a = n.escribir_nota(chat.id.clone(), "uno".into(), None).unwrap();
        let b = n.escribir_nota(chat.id.clone(), "dos".into(), None).unwrap();
        assert!(n.preparar_deshacer(chat.id.clone(), vec![a.id.clone(), b.id.clone()], vec![]).unwrap());
        assert_eq!(n.borrar_mensajes(chat.id.clone(), vec![a.id.clone(), b.id.clone()]).unwrap(), 2);
        assert!(n.ultimos_mensajes(chat.id.clone(), 10).unwrap().mensajes.is_empty());
        assert_eq!(n.deshacer_borrado().unwrap(), Some(chat.id.clone()));
        let vuelven: Vec<String> = n
            .ultimos_mensajes(chat.id.clone(), 10)
            .unwrap()
            .mensajes
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert!(vuelven.contains(&a.id) && vuelven.contains(&b.id), "{vuelven:?}");
        // Caso negativo: una sola vez, y lo olvidado no vuelve.
        assert_eq!(n.deshacer_borrado().unwrap(), None);
        assert!(n.preparar_deshacer(chat.id.clone(), vec![a.id.clone()], vec![]).unwrap());
        n.olvidar_deshacer();
        n.borrar_mensajes(chat.id.clone(), vec![a.id.clone()]).unwrap();
        assert_eq!(n.deshacer_borrado().unwrap(), None);
        assert_eq!(n.recoger_restos_de_clases(chat.id).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&r);
    }
}
