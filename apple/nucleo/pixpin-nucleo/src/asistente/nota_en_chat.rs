//! **«nota_en_chat» en el Mac** (Windows `la_app/chats.rs`, a6992fea): lo
//! que el agente guarda («guárdalo», «mándale esto a…», «apúntalo en las
//! notas de…») como una nota en un chat. Sin chat, el abierto o «Mensajes
//! guardados». A un chat compartido se pregunta antes si lo pide
//! (`preguntar_si_compartido`), y la imagen que miro el agente solo se
//! adjunta si es de su carpeta (`cache/agente/imagen-*`): el modelo no
//! puede colar otro archivo del disco en un chat.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use pindesk_ia::tareas::{Chat, FuenteTareas};

/// La carpeta de las imagenes del agente (la zona o la pagina mirada).
pub(crate) fn carpeta_de_imagenes(raiz: &Path) -> PathBuf {
    raiz.join("cache").join("agente")
}

/// Las `imagenes` de `args` que son de `carpeta` y estan (hasta 4).
fn imagenes_de_la_carpeta(args: &Value, carpeta: &Path) -> Vec<PathBuf> {
    args.get("imagenes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .filter(|r| r.parent() == Some(carpeta))
        .filter(|r| r.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.contains("..") && n.starts_with("imagen-")))
        .filter(|r| r.is_file())
        .take(4)
        .collect()
}

fn si_no(args: &Value, k: &str) -> Option<bool> {
    match args.get(k)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "si" | "sí" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn plegar(t: &str) -> String {
    crate::galeria::plegar(t.trim())
}

/// El chat donde se escribe: el nombrado, el abierto o «Mensajes guardados».
fn elegir(chats: &[Chat], nombre: Option<&str>, abierto: Option<&str>) -> Result<Chat, String> {
    match nombre.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => {
            let buscado = plegar(n);
            chats
                .iter()
                .find(|c| c.id == n || plegar(&c.nombre) == buscado)
                .or_else(|| chats.iter().find(|c| plegar(&c.nombre).contains(&buscado)))
                .cloned()
                .ok_or_else(|| format!("No hay un chat que se llame «{n}»."))
        }
        None => abierto
            .and_then(|a| chats.iter().find(|c| c.id == a))
            .or_else(|| chats.iter().find(|c| c.guardados))
            .cloned()
            .ok_or_else(|| "No encuentro «Mensajes guardados».".to_string()),
    }
}

fn es_compartido(raiz: &Path, id: &str) -> bool {
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, id).unwrap_or_else(|| id.to_string());
    let c = pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz);
    c.de(&chat).is_some() || c.de(id).is_some()
}

/// **Escribe la nota**: `args` como los pide la herramienta; `confirmar`
/// pregunta al usuario y `mandar` pasa el pedido «chat» a Swift.
pub(crate) fn hacer(
    args: &Value,
    raiz: &Path,
    fuente: &dyn FuenteTareas,
    abierto: Option<&str>,
    pregunta_compartido: &dyn Fn(&str) -> String,
    confirmar: &dyn Fn(&str) -> bool,
    mandar: &mut dyn FnMut(&Value) -> Result<(), String>,
) -> Result<String, String> {
    let texto = args
        .get("texto")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or("Falta qué escribo.")?;
    let c = elegir(&fuente.chats(), args.get("chat").and_then(Value::as_str), abierto)?;
    if si_no(args, "preguntar_si_compartido") == Some(true)
        && !c.guardados
        && es_compartido(raiz, &c.id)
        && !confirmar(&pregunta_compartido(&c.nombre))
    {
        return Ok("El usuario dijo que no; no hice nada.".into());
    }
    let imagenes = imagenes_de_la_carpeta(args, &carpeta_de_imagenes(raiz));
    mandar(&json!({"pindesk": 1, "accion": "chat", "texto": texto, "proyecto": c.id, "imagenes": imagenes}))?;
    let mut hecho = format!("Escrito en «{}».", c.nombre);
    if !imagenes.is_empty() {
        hecho.push_str(pindesk_agente::estudio::CON_LA_IMAGEN);
    }
    Ok(hecho)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Fuente(Vec<Chat>);
    impl FuenteTareas for Fuente {
        fn listas(&self) -> Vec<pindesk_ia::tareas::VistaLista> {
            Vec::new()
        }
        fn chats(&self) -> Vec<Chat> {
            self.0.clone()
        }
        fn ahora(&self) -> pindesk_ia::fechas::Momento {
            pindesk_ia::fechas::Momento::de_ms_locales(0)
        }
    }

    fn chat(id: &str, nombre: &str, guardados: bool) -> Chat {
        Chat { id: id.into(), nombre: nombre.into(), guardados }
    }

    #[test]
    fn escribe_en_el_chat_y_solo_con_imagenes_del_agente() {
        let raiz = std::env::temp_dir().join(format!("pixpin-nota-{}", std::process::id()));
        let carpeta = carpeta_de_imagenes(&raiz);
        std::fs::create_dir_all(&carpeta).unwrap();
        let buena = carpeta.join("imagen-1.jpg");
        std::fs::write(&buena, b"jpg").unwrap();
        let fuera = raiz.join("secreto.txt");
        std::fs::write(&fuera, b"no").unwrap();
        let f = Fuente(vec![chat("g", "Mensajes guardados", true), chat("m", "Matemáticas", false)]);
        let mut pedidos = Vec::new();
        let r = hacer(
            &json!({"texto": "la derivada", "chat": "matematicas", "imagenes": [buena.to_string_lossy(), fuera.to_string_lossy()]}),
            &raiz,
            &f,
            None,
            &|c| c.to_string(),
            &|_| true,
            &mut |p| {
                pedidos.push(p.clone());
                Ok(())
            },
        )
        .unwrap();
        assert!(r.starts_with("Escrito en «Matemáticas»."), "{r}");
        assert_eq!(pedidos[0]["proyecto"], "m");
        assert_eq!(pedidos[0]["imagenes"].as_array().unwrap().len(), 1);
        // Sin chat: «Mensajes guardados»; sin texto, nada.
        let r = hacer(&json!({"texto": "x"}), &raiz, &f, None, &|c| c.into(), &|_| true, &mut |_| Ok(())).unwrap();
        assert_eq!(r, "Escrito en «Mensajes guardados».");
        assert!(hacer(&json!({}), &raiz, &f, None, &|c| c.into(), &|_| true, &mut |_| Ok(())).is_err());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
