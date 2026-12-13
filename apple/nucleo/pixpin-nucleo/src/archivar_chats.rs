//! **Archivar chats** (Windows 0.25.21, Android 0.286): el chat entra
//! comprimido en el contenedor unico de este Mac
//! (`<datos>/archivados/chats-archivados.zip`) y sale de la lista, del
//! buscador, del asistente y de la sincronizacion. Desarchivar lo devuelve
//! tal cual. El trabajo es de `pindesk_proyecto::chats_archivados`; aqui,
//! lo que Swift necesita para el menu del chat y la hoja «Chats archivados».

use pindesk_proyecto::almacen;
use pindesk_proyecto::chats_archivados::{self as arc, Archivador};

use crate::{ErrorNucleo, Nucleo};

/// Un chat archivado, tal como se ensena en la hoja.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatArchivadoMac {
    /// El id con que se desarchiva.
    pub id: String,
    /// El id de chat (para ver sus mensajes).
    pub chat: String,
    pub nombre: String,
    /// Cuando se archivo (ms UTC).
    pub archivado_ms: i64,
    pub mensajes: i64,
    /// Lo que ocupan sus archivos.
    pub bytes: i64,
}

/// Lo hecho: cuantos y cuantos no (con por que, en `saltados`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ResultadoArchivo {
    pub hechos: Vec<String>,
    pub saltados: u32,
}

/// Un mensaje archivado, en solo lectura.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LineaArchivada {
    pub cuando_ms: i64,
    pub texto: String,
    pub adjunto: Option<String>,
}

fn resultado(r: arc::Resultado) -> ResultadoArchivo {
    ResultadoArchivo {
        hechos: r.hechos,
        saltados: r.saltados.len() as u32,
    }
}

#[uniffi::export]
impl Nucleo {
    /// Lo archivado, lo ultimo primero.
    pub fn chats_archivados(&self) -> Vec<ChatArchivadoMac> {
        arc::lista(self.ruta())
            .into_iter()
            .map(|a| ChatArchivadoMac {
                id: a.id(),
                bytes: a.chat.bytes(),
                chat: a.chat.id,
                nombre: a
                    .ficha
                    .as_ref()
                    .map(|f| f.nombre.clone())
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or(a.chat.nombre),
                archivado_ms: a.chat.archivado,
                mensajes: a.chat.mensajes,
            })
            .collect()
    }

    /// Cuantos hay (la fila «Archivados · N»).
    pub fn cuantos_chats_archivados(&self) -> u32 {
        arc::cuantos(self.ruta()) as u32
    }

    /// Si el chat `ficha` se puede archivar (para ofrecer «Archivar»): no
    /// se archivan «Mensajes guardados», el asistente, «Enviados», los
    /// compartidos con personas ni los guardados en una carpeta propia.
    pub fn se_puede_archivar(&self, ficha: String) -> bool {
        let raiz = self.ruta();
        almacen::Indice::leer(raiz)
            .proyectos
            .iter()
            .find(|f| f.id == ficha)
            .is_some_and(|f| arc::motivo_para_no(raiz, f).is_none())
    }

    /// **Archiva** las fichas `ids` (puede tardar con videos: llamalo fuera
    /// del hilo principal).
    pub fn archivar_chats(&self, ids: Vec<String>) -> Result<ResultadoArchivo, ErrorNucleo> {
        let a = Archivador::nuevo(self.ruta());
        a.repasar()?;
        Ok(resultado(a.archivar(&ids, crate::ahora_ms())?))
    }

    /// **Desarchiva** `ids` (los de [`ChatArchivadoMac::id`]).
    pub fn desarchivar_chats(&self, ids: Vec<String>) -> Result<ResultadoArchivo, ErrorNucleo> {
        let a = Archivador::nuevo(self.ruta());
        a.repasar()?;
        Ok(resultado(a.desarchivar(&ids)?))
    }

    /// Termina o deshace una operacion que se corto (al abrir la app).
    pub fn repasar_chats_archivados(&self) -> Result<(), ErrorNucleo> {
        Archivador::nuevo(self.ruta()).repasar()?;
        Ok(())
    }

    /// Los mensajes de un chat archivado, para verlos en solo lectura.
    pub fn mensajes_archivados(&self, chat: String) -> Vec<LineaArchivada> {
        arc::mensajes(self.ruta(), &chat)
            .into_iter()
            .map(|l| LineaArchivada {
                cuando_ms: l.cuando,
                texto: l.texto,
                adjunto: l.adjunto,
            })
            .collect()
    }
}


#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn archivar_y_desarchivar_un_chat() {
        let raiz = std::env::temp_dir().join(format!("pixpin-archivar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let n = Nucleo::abrir(raiz.to_string_lossy().into_owned(), "Mac de prueba".into()).unwrap();
        let ficha = n.crear_chat("Obra".into()).unwrap();
        assert!(n.se_puede_archivar(ficha.id.clone()));
        let r = n.archivar_chats(vec![ficha.id.clone()]).unwrap();
        assert_eq!(r.hechos, [ficha.id.clone()]);
        assert_eq!(n.cuantos_chats_archivados(), 1);
        assert!(!n.se_puede_archivar(ficha.id.clone()));
        let lista = n.chats_archivados();
        assert_eq!(lista[0].nombre, "Obra");
        let r = n.desarchivar_chats(vec![lista[0].id.clone()]).unwrap();
        assert_eq!(r.hechos.len(), 1);
        assert_eq!(n.cuantos_chats_archivados(), 0);
        assert!(n.se_puede_archivar(ficha.id));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
