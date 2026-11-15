//! **Preguntar al plano** (Windows 2478716e y 39ba03f3, Android v0.206
//! `PlanosDelChat.kt`): el asistente pregunta a un DWG/DXF del chat lo que
//! tiene (capas con sus cuentas, bloques puestos, textos, cotas y areas de
//! lo cerrado: el PXINFO de `pindesk_cad::info`) con las consultas de
//! `pindesk_artefactos::al_plano`. El archivo es el nombrado o el ultimo
//! plano del chat. Los modelos IFC/Revit y mirar una zona aun no se hacen
//! desde el Mac.

use std::path::{Path, PathBuf};

use pindesk_artefactos::al_plano::{self, InfoDelPlano, Opciones, Pedido, PlanoConTextos};
use pindesk_cad::info::InfoPlano;
use pindesk_proyecto::{almacen, cuaderno, vista};

/// Lo que se sabe de un plano: sus textos, extension y unidades, y lo
/// demas de `pindesk_cad::info`.
struct PlanoDelMac {
    base: PlanoConTextos,
    completa: InfoPlano,
}

impl PlanoDelMac {
    fn capa(&self, i: u32) -> String {
        self.completa.nombre_de_capa(i).to_string()
    }
}

impl InfoDelPlano for PlanoDelMac {
    fn unidades(&self) -> u32 {
        self.base.unidades
    }
    fn extension(&self) -> Option<[f64; 4]> {
        self.base.extension
    }
    fn textos(&self) -> &[al_plano::TextoDelPlano] {
        &self.base.textos
    }
    fn sin_dibujar(&self) -> Vec<(String, u32)> {
        self.base.sin_dibujar.clone()
    }
    fn capas(&self) -> Option<Vec<al_plano::Capa>> {
        let c = &self.completa;
        let mut n = vec![0usize; c.capas.len()];
        for k in &c.cuentas {
            if let Some(x) = n.get_mut(k.capa as usize) {
                *x += k.cuantas;
            }
        }
        Some(
            c.capas
                .iter()
                .zip(n)
                .map(|(x, entidades)| al_plano::Capa {
                    nombre: x.nombre.clone(),
                    visible: x.encendida && !x.congelada,
                    entidades,
                })
                .collect(),
        )
    }
    fn bloques(&self) -> Option<Vec<al_plano::Puesto>> {
        Some(
            self.completa
                .bloques
                .iter()
                .flat_map(|b| {
                    let p = al_plano::Puesto {
                        bloque: b.bloque.clone(),
                        capa: self.capa(b.capa),
                        x: b.x,
                        y: b.y,
                    };
                    // Un MINSERT cuenta tantas copias como lleva.
                    std::iter::repeat_n(p, b.copias.max(1))
                })
                .collect(),
        )
    }
    fn cotas(&self) -> Option<Vec<al_plano::Cota>> {
        Some(
            self.completa
                .cotas
                .iter()
                .map(|d| al_plano::Cota {
                    capa: self.capa(d.capa),
                    x: d.x,
                    y: d.y,
                    medida: d.medida,
                    texto: d.texto.clone(),
                })
                .collect(),
        )
    }
    fn areas(&self) -> Option<Vec<al_plano::Area>> {
        Some(
            self.completa
                .areas
                .iter()
                .map(|a| al_plano::Area {
                    capa: self.capa(a.capa),
                    area: a.area,
                    perimetro: a.perimetro,
                    caja: a.caja,
                })
                .collect(),
        )
    }
}

fn es_modelo(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    n.ends_with(".ifc") || n.ends_with(".rvt") || n.ends_with(".rfa")
}

/// **Un modelo IFC/Revit** para preguntarle: sus elementos y sus niveles
/// (de la cache del visor 3D, como Windows `modelo_bim`).
fn modelo_bim(raiz: &Path, ruta: &Path) -> Result<al_plano::ModeloBim, String> {
    let m = crate::modelos3d::modelo_con_cache(raiz, ruta).map_err(|e| e.to_string())?;
    let nivel = |i: Option<u32>| i.and_then(|i| m.niveles.get(i as usize)).map(|n| n.nombre.clone());
    Ok(al_plano::ModeloBim {
        elementos: m
            .elementos
            .iter()
            .map(|e| al_plano::ElementoBim {
                tipo: e.tipo.clone(),
                nombre: e.nombre.clone(),
                nivel: nivel(e.nivel),
                volumen: e.medidas.volumen as f64,
                area: e.medidas.planta as f64,
            })
            .collect(),
        niveles: m.niveles.iter().map(|n| (n.nombre.clone(), n.cota)).collect(),
    })
}

fn es_plano(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    n.ends_with(".dwg") || n.ends_with(".dxf")
}

/// Los archivos del chat (nombre y donde esta), del mas nuevo al mas viejo.
fn archivos_del_chat(raiz: &Path, chat: &str) -> Vec<(String, PathBuf)> {
    let Ok(c) = cuaderno::Cuaderno::leer_de(&almacen::carpeta(raiz, chat)) else {
        return Vec::new();
    };
    let mut v: Vec<(i64, String, PathBuf)> = c
        .mensajes
        .iter()
        .filter_map(|m| {
            let r = m.ruta.as_deref()?;
            let f = vista::ruta_real(raiz, chat, r)?;
            let nombre = if m.nombre.is_empty() {
                f.file_name()?.to_string_lossy().into_owned()
            } else {
                m.nombre.clone()
            };
            Some((m.cuando, nombre, f))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, n, f)| (n, f)).collect()
}

/// Lo que se sabe del plano en `ruta`.
fn info_del_plano(ruta: &Path) -> Result<PlanoDelMac, String> {
    let i = pindesk_cad::info::info_del_fichero(ruta)?;
    let textos = i
        .textos
        .iter()
        .map(|t| al_plano::TextoDelPlano {
            texto: t.texto.clone(),
            x: t.x,
            y: t.y,
            alto: t.alto,
        })
        .collect();
    let base = PlanoConTextos {
        unidades: i.insunits.max(0) as u32,
        extension: i.caja,
        textos,
        sin_dibujar: Vec::new(),
    };
    Ok(PlanoDelMac { base, completa: i })
}

/// **Hace el pedido** sobre los planos del chat `chat`.
pub(crate) fn hacer(p: &Pedido, raiz: &Path, chat: Option<&str>) -> Result<String, String> {
    let archivos = chat.map(|c| archivos_del_chat(raiz, c)).unwrap_or_default();
    let Pedido::Preguntar {
        archivo,
        que,
        buscar,
        capa,
        zona,
        nivel,
        ..
    } = p
    else {
        return Err("mirar una zona de un plano aun no se puede en PinDesk para Mac".into());
    };
    let (nombre, ruta) = match archivo {
        Some(a) => {
            let bajo = al_plano::llano(a.trim());
            archivos
                .iter()
                .find(|(n, _)| al_plano::llano(n) == bajo)
                .or_else(|| archivos.iter().find(|(n, _)| al_plano::llano(n).contains(&bajo)))
                .cloned()
                .ok_or_else(|| format!("no encuentro «{a}» en el chat"))?
        }
        None => {
            // Lo de un modelo (categorias, niveles, elementos) busca antes un
            // IFC/Revit (Android 75c98fd9).
            let del_modelo = al_plano::DEL_MODELO.contains(&que.as_str());
            let primero = |f: &dyn Fn(&str) -> bool| archivos.iter().find(|(n, _)| f(n)).cloned();
            (if del_modelo { primero(&es_modelo).or_else(|| primero(&es_plano)) } else {
                primero(&|n| es_plano(n) || es_modelo(n))
            })
            .ok_or("no hay ningun plano DWG/DXF ni modelo IFC/Revit en este chat: pidele al usuario que lo adjunte")?
        }
    };
    if es_modelo(&nombre) {
        let o = Opciones {
            buscar: buscar.clone(),
            capa: capa.clone(),
            zona: *zona,
            max: None,
        };
        let m = modelo_bim(raiz, &ruta)?;
        return Ok(format!("«{nombre}»: {}", al_plano::consultar_modelo(&m, que, &o, nivel.as_deref())));
    }
    if !es_plano(&nombre) {
        return Err(format!("«{nombre}» no es un plano DWG/DXF ni un modelo IFC/Revit"));
    }
    let o = Opciones {
        buscar: buscar.clone(),
        capa: capa.clone(),
        zona: *zona,
        max: None,
    };
    let info = info_del_plano(&ruta)?;
    Ok(format!("«{nombre}»: {}", al_plano::consultar_plano(&info, que, &o)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_planos_en_el_chat_lo_dice() {
        let p = Pedido::Preguntar {
            archivo: None,
            que: "resumen".into(),
            buscar: None,
            capa: None,
            nivel: None,
            zona: None,
            donde: al_plano::Donde::Todo,
            max: None,
        };
        let e = hacer(&p, &std::env::temp_dir(), None).unwrap_err();
        assert!(e.contains("ningun plano"), "{e}");
        assert!(es_plano("Planta Baja.DWG") && !es_plano("foto.png"));
    }
}
