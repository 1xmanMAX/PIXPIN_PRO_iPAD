//! **«Memoria de la clase»** (Windows d4f485db, Android v0.206 fe3a42a8):
//! el resumen de una grabacion por niveles (tramos de 6 min, secciones de
//! cuatro y la clase entera, cada uno con sus minutos) y los apuntes para
//! papel con la captura de cada seccion. La logica es de
//! `pindesk_proyecto::memoria_clase` (el mismo JSON que Android y Windows,
//! en `<datos>/memoria-de-clases/<id>.json`, que no viaja dentro del
//! mensaje). Windows lo pide al servidor de PinDesk; el Mac, a Claude con la
//! clave propia del Llavero (el mismo pedido), y rehace solo lo que falte.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_ia::nube::{Proveedor, claves};
use pindesk_proyecto::memoria_clase::{self as mc, Fallo, Memoria};
use serde_json::Value;

use crate::estudiar_clase::{CapturaParaEstudiar, LineaDeClase};
use crate::textos::CatalogoDeTextos;
use crate::{ErrorNucleo, Nucleo};

/// Como va la memoria (desde su hilo).
#[uniffi::export(foreign)]
pub trait AvanceDeMemoria: Send + Sync {
    fn avance(&self, hechos: u32, total: u32);
}

fn fichero(raiz: &Path, id: &str, ext: &str) -> PathBuf {
    let limpio: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    raiz.join("memoria-de-clases").join(format!("{limpio}.{ext}"))
}

fn leer(raiz: &Path, id: &str) -> Memoria {
    std::fs::read_to_string(fichero(raiz, id, "json"))
        .map(|s| mc::de_json(&s))
        .unwrap_or_default()
}

fn guardar(raiz: &Path, id: &str, m: &Memoria) {
    let f = fichero(raiz, id, "json");
    if let Some(c) = f.parent() {
        let _ = std::fs::create_dir_all(c);
    }
    let _ = std::fs::write(f, mc::a_json(m));
}

/// Las lineas con su minuto (las que no lo traen, el de la anterior).
fn lineas(de: &[LineaDeClase]) -> Vec<mc::Linea> {
    let mut ultimo = 0;
    de.iter()
        .filter_map(|l| {
            let ms = l.ms.unwrap_or(ultimo);
            ultimo = ms;
            let t = l.texto.trim();
            (!t.is_empty()).then(|| mc::Linea {
                ms,
                texto: t.to_string(),
            })
        })
        .collect()
}

/// El pedido a Claude con la clave propia (el cuerpo es el del servidor).
fn preguntar_a_claude(clave: &str, cuerpo: &Value) -> Result<String, Fallo> {
    let mut c = cuerpo.clone();
    if let Some(o) = c.as_object_mut() {
        o.insert("model".into(), Value::from(pindesk_ia::nube::calidad::HAIKU));
        // El esfuerzo es del servidor; la API de mensajes no lo necesita.
        o.remove("output_config");
    }
    let bytes = serde_json::to_vec(&c).map_err(|e| Fallo {
        mensaje: e.to_string(),
        definitivo: true,
    })?;
    let cabeceras = [
        ("x-api-key", clave.to_string()),
        ("anthropic-version", pindesk_ia::nube::claude::VERSION_API.to_string()),
        ("content-type", "application/json".to_string()),
    ];
    let r = pindesk_ia::nube::http::pedir("POST", pindesk_ia::nube::claude::URL, &cabeceras, &bytes, 4 << 20)
        .map_err(|e| Fallo {
            mensaje: format!("{e:?}"),
            definitivo: false,
        })?;
    Ok(mc::texto_de(&String::from_utf8_lossy(&r.cuerpo)))
}

#[uniffi::export]
impl Nucleo {
    /// **Hace la memoria de la clase** `id` (lo que falte) y escribe sus
    /// apuntes en HTML; devuelve la ruta de los apuntes. Bloquea: Swift lo
    /// llama en su hilo. Falla sin clave de Claude o si no salio nada.
    #[allow(clippy::too_many_arguments)]
    pub fn memoria_de_la_clase(
        &self,
        id: String,
        titulo: String,
        transcripcion: Vec<LineaDeClase>,
        duracion_ms: i64,
        capturas: Vec<CapturaParaEstudiar>,
        textos: Arc<CatalogoDeTextos>,
        avance: Arc<dyn AvanceDeMemoria>,
    ) -> Result<String, ErrorNucleo> {
        let clave = claves::leer(Proveedor::Claude).ok_or_else(|| ErrorNucleo::Asistente {
            detalle: "Falta la clave de Claude".into(),
        })?;
        let raiz = self.ruta().to_path_buf();
        let ls = lineas(&transcripcion);
        if ls.is_empty() {
            return Err(ErrorNucleo::Argumento {
                detalle: "la clase no tiene transcripcion".into(),
            });
        }
        let m0 = leer(&raiz, &id);
        let fin = mc::construir(
            &titulo,
            &m0,
            &ls,
            duracion_ms,
            &mut |cuerpo| preguntar_a_claude(&clave, cuerpo),
            &mut |m| guardar(&raiz, &id, m),
            &mut |h, t| avance.avance(h as u32, t as u32),
            &|| false,
        );
        guardar(&raiz, &id, &fin.memoria);
        if fin.memoria.clase.is_none() && fin.memoria.tramos.is_empty() {
            return Err(ErrorNucleo::Asistente {
                detalle: fin.error.unwrap_or_else(|| "no salio la memoria".into()),
            });
        }
        let c = textos.catalogo();
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("duracion", mc::marca(duracion_ms));
        let t = mc::TextosApuntes {
            subtitulo: c.t_args("memoria-apuntes-sub", &a),
            resumen: crate::textos::texto(c, "memoria-resumen-de-la-clase"),
        };
        let fotos: Vec<(i64, String)> = capturas.iter().map(|c| (c.ms, c.ruta.clone())).collect();
        let html = mc::apuntes_html(&titulo, &fin.memoria, &t, &|desde, hasta| {
            mc::captura_del_tramo(&fotos, desde, hasta).map(|r| format!("file://{r}"))
        });
        let f = fichero(&raiz, &id, "html");
        std::fs::write(&f, html).map_err(|e| ErrorNucleo::Disco { detalle: e.to_string() })?;
        Ok(f.to_string_lossy().into_owned())
    }

    /// La memoria ya hecha de la clase `id`, en texto (para leerla o
    /// preguntarle). Vacio si aun no hay.
    pub fn memoria_de_la_clase_en_texto(&self, id: String) -> String {
        let m = leer(self.ruta(), &id);
        if m.clase.is_none() && m.tramos.is_empty() {
            return String::new();
        }
        mc::en_texto(&m)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_lineas_sin_minuto_toman_el_de_antes() {
        let l = lineas(&[
            LineaDeClase { ms: Some(1_000), texto: "hola".into() },
            LineaDeClase { ms: None, texto: "sigo".into() },
            LineaDeClase { ms: Some(5_000), texto: "  ".into() },
        ]);
        assert_eq!(l.len(), 2);
        assert_eq!((l[1].ms, l[1].texto.as_str()), (1_000, "sigo"));
    }

    #[test]
    fn la_memoria_se_guarda_y_se_lee() {
        let raiz = std::env::temp_dir().join(format!("pindesk-mac-memoria-{}", std::process::id()));
        let m = Memoria::default();
        guardar(&raiz, "nota/1", &m);
        assert!(fichero(&raiz, "nota/1", "json").is_file());
        assert_eq!(leer(&raiz, "nota/1"), m);
        // Caso negativo: la de otra nota no esta.
        assert_eq!(leer(&raiz, "otra"), Memoria::default());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
