//! **El panel lateral del chat en el Mac** (Windows 6de38053, 2779f00c y
//! b89bd8ba; Android 0.256–0.262): con un buscador y, por este orden,
//! **Cuadernos**, **Clases grabadas** y **Reuniones**. Dentro de un chat,
//! solo los suyos; en «Mensajes guardados», los de todos. Sin los chats
//! (ya estan en la lista de la izquierda) y sin soltar nada encima (Windows
//! quito la barra de soltar: arrastrar es para mandar a otra aplicacion).
//! Lleva tambien las acciones del chat, filtradas por lo buscado
//! ([`acciones_del_panel_que_casan`]). Lo que se ensena es
//! `pindesk_ui::panel_del_chat`, lo mismo que Windows.

use std::sync::Arc;

use pindesk_proyecto::almacen::{self, Indice};
use pindesk_proyecto::carpeta_de_paginas::{self as cp, Carpeta};
use pindesk_proyecto::cuaderno;
use pindesk_ui::panel_del_chat::{self as pd, Elemento, Tipo};

use crate::textos::CatalogoDeTextos;
use crate::Nucleo;

/// Un elemento del panel.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ElementoDelPanel {
    pub clave: String,
    /// El chat (el suyo, si es un cuaderno).
    pub proyecto: String,
    /// El mensaje del cuaderno o la grabacion; `None` en un chat.
    pub carpeta: Option<String>,
    pub nombre: String,
    pub detalle: String,
}

/// Una seccion: `chat`, `cuaderno`, `clase` o `reunion`, su titulo, lo que
/// se dice si esta vacia y lo suyo.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SeccionDelPanel {
    pub tipo: String,
    pub titulo: String,
    pub vacio: String,
    pub elementos: Vec<ElementoDelPanel>,
}

fn nombre_tipo(t: Tipo) -> &'static str {
    match t {
        Tipo::Chat => "chat",
        Tipo::Cuaderno => "cuaderno",
        Tipo::Clase => "clase",
        Tipo::Reunion => "reunion",
    }
}

impl Nucleo {
    fn elementos_del_panel(&self, t: &pindesk_store::idioma::Catalogo) -> (Vec<Elemento>, Vec<Elemento>) {
        let raiz = self.ruta();
        let indice = Indice::leer(raiz);
        let prefijo = t.t("panel-lateral-reunion-prefijo");
        let mut chats = Vec::new();
        let mut carpetas = Vec::new();
        for f in indice.visibles() {
            if crate::chats::validar_chat(&f.id).is_err() {
                continue;
            }
            chats.push(Elemento::chat(&f.id, &f.nombre, &f.resumen, f.tocado));
            let dir = almacen::carpeta(raiz, &f.id);
            let Ok(c) = cuaderno::Cuaderno::leer_de(&dir) else { continue };
            let mensajes = c.mensajes;
            for d in pindesk_proyecto::pieza_de_cuaderno::cuadernos_de(&f.id, &mensajes) {
                let m = &mensajes[d.indice];
                let Some(doc) = Carpeta::de_mensaje(m) else { continue };
                let nombre = crate::carpetas::nombre_visible(m);
                let (tipo, detalle) = if d.grabacion {
                    let tipo = pd::tipo_de_grabacion(cp::es_reunion(m, &mensajes), &nombre, Some(&prefijo));
                    let dura = pd::duracion(doc.duracion_ms);
                    (tipo, if dura.is_empty() { f.nombre.clone() } else { format!("{dura} · {}", f.nombre) })
                } else {
                    (Tipo::Cuaderno, f.nombre.clone())
                };
                carpetas.push(Elemento::carpeta(tipo, &f.id, &m.id, &nombre, &detalle, d.cuando));
            }
        }
        (chats, carpetas)
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Lo que ensena el panel lateral** con el chat `chat` abierto,
    /// filtrado por `consulta`: sus cuadernos, clases y reuniones (los de
    /// todos en «Mensajes guardados» o sin chat). Dentro de un chat sin
    /// nada, ninguna seccion (Swift dice `panel-lateral-chat-vacio`).
    pub fn panel_del_chat(
        &self,
        chat: Option<String>,
        consulta: String,
        textos: Arc<CatalogoDeTextos>,
    ) -> Vec<SeccionDelPanel> {
        let t = textos.catalogo();
        let (_, carpetas) = self.elementos_del_panel(t);
        let ve = |x: Tipo| {
            pd::en_el_panel(x)
                && match x {
                    Tipo::Chat | Tipo::Cuaderno => true,
                    Tipo::Clase | Tipo::Reunion => crate::edicion::funcion_se_puede("grabar".into()),
                }
        };
        let dentro = chat.filter(|c| {
            !Indice::leer(self.ruta()).ordenadas().iter().any(|f| &f.id == c && f.es_guardados())
        });
        let todas = match &dentro {
            Some(c) => pd::secciones_de_un_chat(carpetas, c, ve),
            None => pd::secciones(Vec::new(), carpetas, ve),
        };
        pd::filtrar(&todas, &consulta)
            .into_iter()
            .map(|s| SeccionDelPanel {
                tipo: nombre_tipo(s.tipo).into(),
                titulo: t.t(match s.tipo {
                    Tipo::Chat => "panel-lateral-chats",
                    Tipo::Cuaderno => "funciones-cuadernos",
                    Tipo::Clase => "soltar-barra-clases",
                    Tipo::Reunion => "soltar-barra-reuniones",
                }),
                vacio: t.t(match s.tipo {
                    Tipo::Chat => "panel-lateral-sin-chats",
                    Tipo::Cuaderno => "panel-lateral-sin-cuadernos",
                    Tipo::Clase => "panel-lateral-sin-clases",
                    Tipo::Reunion => "panel-lateral-sin-reuniones",
                }),
                elementos: s
                    .elementos
                    .into_iter()
                    .map(|e| ElementoDelPanel {
                        clave: e.clave,
                        proyecto: e.proyecto,
                        carpeta: e.carpeta,
                        nombre: e.nombre,
                        detalle: e.detalle,
                    })
                    .collect(),
            })
            .collect()
    }
}

/// **Las acciones del chat que casan con `consulta`** (por sus rotulos, sin
/// tildes ni mayusculas; sin nada escrito, todas): sus posiciones.
#[uniffi::export]
pub fn acciones_del_panel_que_casan(rotulos: Vec<String>, consulta: String) -> Vec<u32> {
    pd::acciones_que_casan(&rotulos, &consulta).into_iter().map(|i| i as u32).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_panel_ensena_lo_del_chat_abierto_sin_los_chats() {
        let r = std::env::temp_dir().join(format!("pixpin-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        let obra = n.crear_chat("Obra".into()).unwrap();
        n.escribir_nota(obra.id.clone(), "planos".into(), None).unwrap();
        let casa = n.crear_chat("Casa".into()).unwrap();
        n.escribir_nota(casa.id.clone(), "medir la cocina".into(), None).unwrap();
        let cuaderno = n.crear_carpeta_de_paginas(obra.id.clone(), None).unwrap();
        // Sin chat (o en «Mensajes guardados»): lo de todos, sin los chats.
        let s = n.panel_del_chat(None, String::new(), t());
        assert!(s.iter().all(|x| x.tipo != "chat"));
        let cu = s.iter().find(|x| x.tipo == "cuaderno").unwrap();
        assert_eq!(cu.elementos.len(), 1);
        assert_eq!(cu.elementos[0].carpeta.as_deref(), Some(cuaderno.id.as_str()));
        // Dentro de Obra, su cuaderno; dentro de Casa, nada.
        let s = n.panel_del_chat(Some(obra.id.clone()), String::new(), t());
        assert!(s.iter().any(|x| x.elementos.iter().any(|e| e.proyecto == obra.id)));
        assert!(n.panel_del_chat(Some(casa.id.clone()), String::new(), t()).is_empty());
        // Y para Funciones del chat, sin leer los demas.
        assert_eq!(n.cuadernos_del_chat(obra.id.clone()).iter().map(|c| c.id.clone()).collect::<Vec<_>>(), [cuaderno.id.clone()]);
        assert!(n.cuadernos_del_chat(casa.id.clone()).is_empty());
        assert_eq!(n.todos_los_cuadernos().len(), 1);
        // Buscando, solo lo que casa; las acciones, por su rotulo.
        assert!(n.panel_del_chat(None, "zzz".into(), t()).is_empty());
        let rotulos = vec!["Buscar en el chat".to_string(), "Fotos y archivos".to_string()];
        assert_eq!(acciones_del_panel_que_casan(rotulos.clone(), "fotos".into()), vec![1]);
        assert_eq!(acciones_del_panel_que_casan(rotulos, String::new()).len(), 2);
        let _ = std::fs::remove_dir_all(&r);
    }
}
