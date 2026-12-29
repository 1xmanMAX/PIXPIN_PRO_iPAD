//! **La coleccion de stickers** (el usuario, 26-dic-2026): un sticker es una
//! foto con fondo transparente cuyo nombre es `sticker-<huella>.png`. No hay
//! una carpeta aparte: la coleccion son los que hay en los chats, asi que
//! llega a los demas aparatos con ellos, por donde ya se sincronizan. Para
//! Windows y Android es una foto mas.

use pindesk_proyecto::almacen::{self, Indice};
use pindesk_proyecto::cuaderno::{Clase, Mensaje};

use crate::chats::validar_chat;
use crate::{ErrorNucleo, Nucleo};

/// Como empieza el nombre de un sticker.
pub const PREFIJO: &str = "sticker-";

/// Un sticker de la coleccion.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StickerGuardado {
    /// `sticker-<huella>.png`: el mismo dibujo, el mismo nombre.
    pub nombre: String,
    /// La ruta absoluta de su fichero en este aparato.
    pub ruta: String,
    /// La ultima vez que se uso.
    pub cuando: i64,
}

#[uniffi::export]
impl Nucleo {
    /// **Los stickers de todos los chats**, sin repetir y los usados hace menos
    /// primero; solo los que ya estan en este aparato. Bloqueante.
    pub fn stickers(&self) -> Result<Vec<StickerGuardado>, ErrorNucleo> {
        let indice = Indice::leer_si_esta(self.ruta())?;
        let mut v: Vec<StickerGuardado> = Vec::new();
        for ficha in &indice.proyectos {
            if validar_chat(&ficha.id).is_err() {
                continue;
            }
            let fichero = almacen::carpeta(self.ruta(), &ficha.id).join("guardados.jsonl");
            // Un cuaderno que no se lee no deja sin los demas.
            let Ok(texto) = std::fs::read_to_string(&fichero) else {
                continue;
            };
            for linea in texto.lines().filter(|l| l.contains(PREFIJO)) {
                let Ok(m) = serde_json::from_str::<Mensaje>(linea) else {
                    continue;
                };
                if m.en_buzon || m.clase != Some(Clase::Imagen) || !m.nombre.starts_with(PREFIJO) {
                    continue;
                }
                if let Some(ya) = v.iter_mut().find(|s| s.nombre == m.nombre) {
                    ya.cuando = ya.cuando.max(m.cuando);
                    continue;
                }
                let Some(ruta) = m
                    .ruta
                    .as_deref()
                    .and_then(|r| self.resolver(&ficha.id, r))
                    .filter(|r| r.is_file())
                else {
                    continue;
                };
                v.push(StickerGuardado {
                    nombre: m.nombre,
                    ruta: ruta.display().to_string(),
                    cuando: m.cuando,
                });
            }
        }
        v.sort_by(|a, b| b.cuando.cmp(&a.cuando).then_with(|| a.nombre.cmp(&b.nombre)));
        Ok(v)
    }
}

#[cfg(test)]
mod pruebas {
    use crate::Nucleo;

    #[test]
    fn la_coleccion_sale_de_los_chats_sin_repetir() {
        let r = std::env::temp_dir().join(format!("pixpin-stickers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.join("datos").display().to_string(), "iPad".into()).unwrap();
        let (a, b) = (
            n.crear_chat("A".into()).unwrap().id,
            n.crear_chat("B".into()).unwrap().id,
        );
        assert!(n.stickers().unwrap().is_empty());
        for nombre in ["sticker-aa.png", "sticker-bb.png", "foto.png"] {
            std::fs::write(r.join(nombre), format!("x{nombre}")).unwrap();
        }
        let mete = |chat: &str, nombre: &str| {
            n.adjuntar(chat.into(), r.join(nombre).display().to_string(), None).unwrap()
        };
        mete(&a, "sticker-aa.png");
        mete(&a, "foto.png");
        mete(&b, "sticker-bb.png");
        mete(&b, "sticker-aa.png");
        let v = n.stickers().unwrap();
        let mut nombres: Vec<_> = v.iter().map(|s| s.nombre.as_str()).collect();
        nombres.sort();
        assert_eq!(nombres, ["sticker-aa.png", "sticker-bb.png"], "ni la foto ni el repetido");
        assert!(v.iter().all(|s| std::path::Path::new(&s.ruta).is_file()));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn un_video_corto_llama_solo_si_se_elige() {
        let r = std::env::temp_dir().join(format!("pixpin-videocorto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.join("datos").display().to_string(), "iPad".into()).unwrap();
        let chat = n.crear_chat("A".into()).unwrap().id;
        let f = r.join("videomensaje-corazon-20261226_140500.mp4");
        std::fs::write(&f, "x").unwrap();
        let m = n.adjuntar(chat.clone(), f.display().to_string(), None).unwrap();
        assert!(n.llamada_secreta(chat.clone(), m.id.clone()).unwrap().is_none());
        n.poner_mensaje_llama(chat.clone(), m.id.clone(), true).unwrap();
        let l = n.llamada_secreta(chat.clone(), m.id.clone()).unwrap().expect("llama");
        assert!(l.audio.ends_with(".mp4"));
        assert_eq!(l.nombre, "Mensaje de vídeo");
        n.poner_mensaje_llama(chat.clone(), m.id.clone(), false).unwrap();
        assert!(n.llamada_secreta(chat, m.id).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&r);
    }
}
