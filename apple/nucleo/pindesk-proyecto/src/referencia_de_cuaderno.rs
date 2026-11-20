//! **Comentar en el chat algo que esta dentro de un cuaderno** (18-nov-2026,
//! puerto de `guardados/ReferenciaDeCuaderno.kt` de Android 0.236, commit
//! `5abdca51`; el usuario: «añade también la opción de poder referenciar
//! cualquier documento de un cuaderno en el chat para anotar algo sobre este
//! ahí»).
//!
//! ## Sin formato nuevo: es responder
//!
//! Lo que esta en un cuaderno **sigue siendo un mensaje del chat**, con su
//! `id` (el mismo que la carpeta guarda en `paginas[].id`), y el chat ya sabia
//! contestar a un mensaje: `respondeA` lleva el `id` del citado y viaja por
//! todos los caminos (`guardados.jsonl`, la sincronizacion, los chats
//! compartidos, la nube, el `.pindesk`). Asi que **referenciar algo de un
//! cuaderno es responder a ese mensaje escondido**: ni una clave nueva en el
//! mensaje ni en el documento de la carpeta (sigue `formato: 1`). Un aparato
//! viejo lo ve como una respuesta normal; uno nuevo, el telefono o el PC, como
//! la tarjeta de referencia. Ver el §6 bis de la guia de sincronizacion de
//! Android para Windows.
//!
//! Todo lo demas **se deduce al pintar**, de los mensajes y nada mas, y por
//! eso sale igual en cualquier aparato tras sincronizar:
//!
//! - **La tarjeta** ([`Indice::en_cuaderno`]): si el citado esta dentro de
//!   algun cuaderno, su tipo, su nombre en el cuaderno y el camino
//!   («📒 Obra › Planos»). Movido a otro cuaderno, el camino es el nuevo;
//!   sacado de todos, vuelve a ser una cita normal.
//! - **«Ya no esta»** ([`Indice::perdida`]): contesta a un `id` que ya no
//!   existe en el chat (se borro).
//! - **El contador** ([`comentarios`]): cuantos mensajes contestan a cada
//!   uno; en el cuaderno, «💬 N».

use std::collections::{HashMap, HashSet};

use crate::carpeta_de_paginas::{self as carpetas, Carpeta};
use crate::cuaderno::{Clase, Mensaje};

/// **Un elemento de un cuaderno, para la tarjeta**: donde esta el mensaje,
/// su titulo en el cuaderno (vacio: se ensena su nombre) y el camino de
/// cuadernos que lo llevan, del de mas fuera al que lo tiene, por su
/// posicion en los mensajes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnCuaderno {
    pub indice: usize,
    pub titulo: String,
    pub camino: Vec<usize>,
}

/// **Quien lleva dentro a quien**, hecho una vez por lista (no por burbuja):
/// de cada mensaje, el primer cuaderno que lo tiene, en el orden de la lista
/// (como [`carpetas::ruta_de`]).
#[derive(Debug, Clone, Default)]
pub struct Indice {
    por_id: HashMap<String, usize>,
    /// El `id` de cada posicion.
    ids: Vec<String>,
    /// De cada `id` de dentro: el cuaderno (su posicion) y su titulo alli.
    padre: HashMap<String, (usize, String)>,
}

impl Indice {
    pub fn nuevo(mensajes: &[Mensaje]) -> Indice {
        let mut por_id = HashMap::with_capacity(mensajes.len());
        for (i, m) in mensajes.iter().enumerate() {
            por_id.entry(m.id.clone()).or_insert(i);
        }
        let mut padre = HashMap::new();
        for (i, m) in mensajes.iter().enumerate() {
            let Some(c) = Carpeta::de_mensaje(m) else {
                continue;
            };
            for p in c.paginas {
                if p.id != m.id && !padre.contains_key(&p.id) {
                    padre.insert(p.id, (i, p.titulo));
                }
            }
        }
        Indice {
            por_id,
            ids: mensajes.iter().map(|m| m.id.clone()).collect(),
            padre,
        }
    }

    /// Si `id` existe y esta dentro de algun cuaderno de la lista.
    pub fn esta_dentro(&self, id: &str) -> bool {
        self.padre.contains_key(id) && self.por_id.contains_key(id)
    }

    /// **La tarjeta de `id`**, si existe y esta dentro de un cuaderno; si
    /// no, `None` (una cita normal, o perdida).
    pub fn en_cuaderno(&self, id: &str) -> Option<EnCuaderno> {
        let indice = *self.por_id.get(id)?;
        let (carpeta, titulo) = self.padre.get(id)?;
        Some(EnCuaderno {
            indice,
            titulo: titulo.clone(),
            camino: self.camino(*carpeta),
        })
    }

    /// **Contesta a algo que ya no esta** en el chat: `responde_a` puesto y
    /// sin su mensaje.
    pub fn perdida(&self, responde_a: Option<&str>) -> bool {
        responde_a.is_some_and(|r| !r.is_empty() && !self.por_id.contains_key(r))
    }

    /// Los cuadernos de fuera a dentro hasta `carpeta` (ella incluida), por
    /// su posicion. Un circulo se corta.
    pub fn camino(&self, carpeta: usize) -> Vec<usize> {
        let mut camino = Vec::new();
        let mut vistos = HashSet::new();
        let mut actual = Some(carpeta);
        while let Some(i) = actual {
            if !vistos.insert(i) {
                break;
            }
            camino.insert(0, i);
            actual = self
                .ids
                .get(i)
                .and_then(|id| self.padre.get(id))
                .map(|(p, _)| *p);
        }
        camino
    }
}

/// **El archivo de `m`** para el logo de su tipo, como la cara de una pieza
/// del cuaderno: el nombre (o la ruta) si es un documento con extension. Un
/// cuaderno, una nota o un lienzo no lo llevan: van con el icono de lo que
/// son.
pub fn archivo_de(m: &Mensaje) -> Option<String> {
    if carpetas::es_carpeta(m) || matches!(m.clase, None | Some(Clase::Nota) | Some(Clase::Dibujo))
    {
        return None;
    }
    let nombre = if m.nombre.trim().is_empty() {
        m.ruta.as_deref().unwrap_or("")
    } else {
        m.nombre.as_str()
    };
    let archivo = nombre.rsplit(['/', '\\']).next().unwrap_or(nombre);
    (archivo.contains('.') && !archivo.ends_with('.')).then(|| archivo.to_string())
}

/// **Cuantos comentarios tiene cada mensaje**: los que le contestan
/// (`respondeA`).
pub fn comentarios(mensajes: &[Mensaje]) -> HashMap<String, usize> {
    let mut n = HashMap::new();
    for r in mensajes
        .iter()
        .filter_map(|m| m.responde_a.as_deref())
        .filter(|r| !r.is_empty())
    {
        *n.entry(r.to_string()).or_insert(0) += 1;
    }
    n
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mensaje(id: &str, clase: Clase, nombre: &str) -> Mensaje {
        Mensaje {
            id: id.into(),
            cuando: 1,
            clase: Some(clase),
            nombre: nombre.into(),
            ..Default::default()
        }
    }

    fn cuaderno(id: &str, nombre: &str, dentro: &[(&str, &str)]) -> Mensaje {
        let mut c = Carpeta::default();
        for (id, titulo) in dentro {
            c.anadir(id, titulo);
        }
        let mut m = mensaje(id, Clase::MiniApp, nombre);
        m.miniapp = Some(carpetas::MINIAPP.into());
        m.texto = c.escribir();
        m
    }

    fn respuesta(id: &str, a: &str) -> Mensaje {
        Mensaje {
            responde_a: Some(a.into()),
            ..mensaje(id, Clase::Nota, "")
        }
    }

    #[test]
    fn lo_de_un_cuaderno_sale_con_su_titulo_y_su_camino_de_fuera_a_dentro() {
        let ms = vec![
            cuaderno("obra", "Obra", &[("planos", "")]),
            cuaderno("planos", "Planos", &[("pdf", "Planta baja")]),
            mensaje("pdf", Clase::Archivo, "planta.pdf"),
            respuesta("r1", "pdf"),
        ];
        let i = Indice::nuevo(&ms);
        assert!(i.esta_dentro("pdf"));
        let r = i.en_cuaderno("pdf").unwrap();
        assert_eq!(r.indice, 2);
        assert_eq!(r.titulo, "Planta baja");
        assert_eq!(r.camino, vec![0, 1], "Obra › Planos");
        assert_eq!(archivo_de(&ms[r.indice]).as_deref(), Some("planta.pdf"));
        assert_eq!(comentarios(&ms).get("pdf"), Some(&1));
        assert!(!i.perdida(ms[3].responde_a.as_deref()));
        // En `guardados.jsonl` va como cualquier respuesta, igual que en
        // Android: `respondeA` con el `id` de la pieza, y nada mas.
        let linea = serde_json::to_string(&ms[3]).unwrap();
        assert!(linea.contains(r#""respondeA":"pdf""#), "{linea}");
        assert!(!linea.contains("cuaderno"), "sin claves nuevas: {linea}");
    }

    #[test]
    fn caso_negativo_fuera_de_los_cuadernos_es_una_cita_normal_y_lo_borrado_no_esta() {
        let ms = vec![
            cuaderno("obra", "Obra", &[]),
            mensaje("suelto", Clase::Nota, ""),
            respuesta("r1", "suelto"),
            respuesta("r2", "borrado"),
        ];
        let i = Indice::nuevo(&ms);
        assert!(i.en_cuaderno("suelto").is_none());
        assert!(!i.esta_dentro("suelto"));
        assert!(i.en_cuaderno("borrado").is_none());
        assert!(i.perdida(Some("borrado")));
        assert!(!i.perdida(Some("suelto")));
        assert!(!i.perdida(None));
        assert!(!i.perdida(Some("")));
    }

    #[test]
    fn movido_a_otro_cuaderno_el_camino_es_el_nuevo() {
        let antes = vec![
            cuaderno("a", "A", &[("x", "")]),
            cuaderno("b", "B", &[]),
            mensaje("x", Clase::Imagen, "foto.jpg"),
        ];
        assert_eq!(
            Indice::nuevo(&antes).en_cuaderno("x").unwrap().camino,
            vec![0]
        );
        let despues = vec![
            cuaderno("a", "A", &[]),
            cuaderno("b", "B", &[("x", "")]),
            mensaje("x", Clase::Imagen, "foto.jpg"),
        ];
        assert_eq!(
            Indice::nuevo(&despues).en_cuaderno("x").unwrap().camino,
            vec![1]
        );
    }

    #[test]
    fn un_circulo_llegado_de_fuera_no_se_cuelga() {
        let ms = vec![
            cuaderno("a", "A", &[("b", "")]),
            cuaderno("b", "B", &[("a", ""), ("x", "")]),
            mensaje("x", Clase::Nota, ""),
        ];
        let r = Indice::nuevo(&ms).en_cuaderno("x").unwrap();
        assert_eq!(r.camino, vec![0, 1]);
    }

    #[test]
    fn el_logo_solo_para_documentos_con_extension() {
        assert_eq!(
            archivo_de(&mensaje("d", Clase::Archivo, "Obra.rvt")).as_deref(),
            Some("Obra.rvt")
        );
        let mut sin_nombre = mensaje("d", Clase::Archivo, "");
        sin_nombre.ruta = Some("adjuntos/2026/memoria.docx".into());
        assert_eq!(archivo_de(&sin_nombre).as_deref(), Some("memoria.docx"));
        assert_eq!(archivo_de(&mensaje("n", Clase::Nota, "a.txt")), None);
        assert_eq!(
            archivo_de(&mensaje("l", Clase::Dibujo, "x.excalidraw")),
            None
        );
        assert_eq!(
            archivo_de(&mensaje("s", Clase::Archivo, "sin-extension")),
            None
        );
        assert_eq!(archivo_de(&cuaderno("c", "Obra.v2", &[])), None);
    }
}
