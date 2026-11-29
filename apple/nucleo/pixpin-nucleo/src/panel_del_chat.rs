//! **El panel lateral del chat en el Mac** (Windows 6de38053 y 2c086da9,
//! Android 0.256): con un buscador y, por este orden, **Chats**,
//! **Cuadernos**, **Clases grabadas** y **Reuniones** de todos los chats.
//! Pulsar uno lo abre; soltar encima un mensaje del chat o ficheros del
//! Finder lo mete en ese chat o ese cuaderno. Lo que se ensena y lo que se
//! hace al soltar es `pindesk_ui::panel_del_chat`, lo mismo que Windows.

use std::sync::Arc;

use pindesk_proyecto::almacen::{self, Indice};
use pindesk_proyecto::carpeta_de_paginas::{self as cp, Carpeta};
use pindesk_proyecto::cuaderno;
use pindesk_ui::panel_del_chat::{self as pd, Accion, Elemento, Tipo};

use crate::textos::CatalogoDeTextos;
use crate::{ErrorNucleo, Nucleo};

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

fn tipo_de(s: &str) -> Tipo {
    match s {
        "cuaderno" => Tipo::Cuaderno,
        "clase" => Tipo::Clase,
        "reunion" => Tipo::Reunion,
        _ => Tipo::Chat,
    }
}

fn con(t: &pindesk_store::idioma::Catalogo, clave: &str, k: &str, v: &str) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set(k, v.to_string());
    t.t_args(clave, &a)
}

impl Nucleo {
    fn elementos_del_panel(&self, t: &pindesk_store::idioma::Catalogo) -> (Vec<Elemento>, Vec<Elemento>) {
        let raiz = self.ruta();
        let indice = Indice::leer(raiz);
        let prefijo = t.t("panel-lateral-reunion-prefijo");
        let mut chats = Vec::new();
        let mut carpetas = Vec::new();
        for f in indice.ordenadas() {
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

    fn ultimo_mensaje(&self, chat: &str) -> Option<String> {
        let dir = almacen::carpeta(self.ruta(), chat);
        cuaderno::Cuaderno::leer_de(&dir).ok()?.mensajes.last().map(|m| m.id.clone())
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Lo que ensena el panel lateral**, filtrado por `consulta`.
    pub fn panel_del_chat(&self, consulta: String, textos: Arc<CatalogoDeTextos>) -> Vec<SeccionDelPanel> {
        let t = textos.catalogo();
        let (chats, carpetas) = self.elementos_del_panel(t);
        let ve = |x: Tipo| match x {
            Tipo::Chat | Tipo::Cuaderno => true,
            Tipo::Clase | Tipo::Reunion => crate::edicion::funcion_se_puede("grabar".into()),
        };
        let todas = pd::secciones(chats, carpetas, ve);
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

    /// **Un mensaje del chat `origen` soltado sobre un elemento** del panel
    /// (`tipo`, `proyecto`, `carpeta`, `nombre`): a otro chat va su copia; a
    /// un cuaderno de este chat entra tal cual, y al de otro, su copia.
    /// Devuelve lo que decir.
    pub fn soltar_mensaje_en_el_panel(
        &self,
        origen: String,
        mensaje: String,
        tipo: String,
        proyecto: String,
        carpeta: Option<String>,
        nombre: String,
        textos: Arc<CatalogoDeTextos>,
    ) -> Result<String, ErrorNucleo> {
        let t = textos.catalogo();
        let destino = match &carpeta {
            Some(c) => Elemento::carpeta(tipo_de(&tipo), &proyecto, c, &nombre, "", 0),
            None => Elemento::chat(&proyecto, &nombre, "", 0),
        };
        let se_mete = self.se_puede_anadir_a_carpeta(origen.clone(), mensaje.clone());
        Ok(match pd::al_soltar(&destino, true, Some(&origen), se_mete) {
            Accion::Nada if destino.tipo == Tipo::Chat => con(t, "panel-lateral-ya-esta-aqui", "nombre", &nombre),
            Accion::Nada => t.t("panel-lateral-no-se-pudo"),
            Accion::AlChat(p) => {
                if self.reenviar_mensajes(origen, vec![mensaje], p)? > 0 {
                    con(t, "panel-lateral-enviado-a", "nombre", &nombre)
                } else {
                    t.t("panel-lateral-no-se-pudo")
                }
            }
            Accion::AlCuaderno { carpeta, proyecto, copiar_antes } => {
                let pieza = if copiar_antes || proyecto != origen {
                    if self.reenviar_mensajes(origen, vec![mensaje], proyecto.clone())? == 0 {
                        return Ok(t.t("panel-lateral-no-se-pudo"));
                    }
                    match self.ultimo_mensaje(&proyecto) {
                        Some(id) => id,
                        None => return Ok(t.t("panel-lateral-no-se-pudo")),
                    }
                } else {
                    mensaje
                };
                self.meter_en_el_cuaderno(&proyecto, &carpeta, &pieza, &nombre, t)?
            }
        })
    }

    /// **Ficheros del Finder soltados sobre un elemento** del panel: entran
    /// en ese chat como adjuntos y, si es un cuaderno, tambien en el.
    pub fn soltar_ficheros_en_el_panel(
        &self,
        rutas: Vec<String>,
        proyecto: String,
        carpeta: Option<String>,
        nombre: String,
        textos: Arc<CatalogoDeTextos>,
    ) -> Result<String, ErrorNucleo> {
        let t = textos.catalogo();
        let mut ultimo = t.t("panel-lateral-no-se-pudo");
        for r in rutas {
            let m = self.adjuntar(proyecto.clone(), r, None)?;
            ultimo = match &carpeta {
                Some(c) => self.meter_en_el_cuaderno(&proyecto, c, &m.id, &nombre, t)?,
                None => con(t, "panel-lateral-enviado-a", "nombre", &nombre),
            };
        }
        Ok(ultimo)
    }
}

impl Nucleo {
    fn meter_en_el_cuaderno(
        &self,
        proyecto: &str,
        carpeta: &str,
        pieza: &str,
        nombre: &str,
        t: &pindesk_store::idioma::Catalogo,
    ) -> Result<String, ErrorNucleo> {
        Ok(match self.anadir_a_carpeta(proyecto.into(), carpeta.into(), pieza.into())? {
            Some(a) if a.ya_estaba => con(t, "carpeta-ya-estaba", "carpeta", nombre),
            Some(_) => con(t, "carpeta-metido", "carpeta", nombre),
            None => t.t("panel-lateral-no-se-pudo"),
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_panel_ensena_los_chats_y_sus_cuadernos_y_lo_soltado_entra() {
        let r = std::env::temp_dir().join(format!("pixpin-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        let obra = n.crear_chat("Obra".into()).unwrap();
        n.escribir_nota(obra.id.clone(), "planos".into(), None).unwrap();
        let casa = n.crear_chat("Casa".into()).unwrap();
        let cuaderno = n.crear_carpeta_de_paginas(obra.id.clone(), None).unwrap();
        let nota = n.escribir_nota(casa.id.clone(), "medir la cocina".into(), None).unwrap();
        let s = n.panel_del_chat(String::new(), t());
        assert_eq!(s[0].tipo, "chat");
        assert!(s[0].elementos.iter().any(|e| e.nombre == "Obra"));
        let cu = s.iter().find(|x| x.tipo == "cuaderno").unwrap();
        assert_eq!(cu.elementos.len(), 1);
        assert_eq!(cu.elementos[0].carpeta.as_deref(), Some(cuaderno.id.as_str()));
        // La nota de Casa, soltada en el cuaderno de Obra: entra su copia.
        let dicho = n
            .soltar_mensaje_en_el_panel(
                casa.id.clone(),
                nota.id.clone(),
                "cuaderno".into(),
                obra.id.clone(),
                Some(cuaderno.id.clone()),
                "Cuaderno".into(),
                t(),
            )
            .unwrap();
        assert!(dicho.starts_with("Guardado en"), "{dicho}");
        let c = n.carpeta_de_paginas(obra.id.clone(), cuaderno.id.clone()).unwrap().unwrap();
        assert_eq!(c.paginas.len(), 1);
        // Caso negativo: en su propio chat no hace nada.
        let dicho = n
            .soltar_mensaje_en_el_panel(casa.id.clone(), nota.id, "chat".into(), casa.id.clone(), None, "Casa".into(), t())
            .unwrap();
        assert!(dicho.starts_with("Ya está"), "{dicho}");
        // Y buscando, solo lo que casa.
        let s = n.panel_del_chat("obr".into(), t());
        assert!(s.iter().all(|x| x.elementos.iter().all(|e| e.nombre == "Obra" || e.detalle.contains("Obra"))));
        let _ = std::fs::remove_dir_all(&r);
    }
}
