//! **Repasar en voz alta** (Windows `ventana_chat/repaso_oral.rs`,
//! 29-oct-2026): desde «Estudiar la clase», el alumno explica la clase de
//! viva voz y ve, punto clave a punto clave, cual cubre ✓, cual dice mal ✗,
//! cual falta · y cual no se entiende ?.
//!
//! **Los puntos clave** salen de la clase como en Windows: lo que Jev marco
//! como «entra en el examen» y como decision (con el renglon de ese minuto),
//! los marcadores con nota y los temas de la reunion tratados; doce como
//! mucho (los de examen y los marcadores primero), en el orden de la clase.
//! Cada trozo dicho va a `pindesk_typesafe::repaso` con todo lo explicado y
//! la tabla `Repaso::decidir` mueve los estados (lo dicho mal se queda).

use std::sync::{Arc, Mutex};

use pindesk_proyecto::clase::{self, TipoImportante};
use pindesk_store::Ubicacion;
use pindesk_typesafe::Cliente;
use pindesk_typesafe::repaso::{self, Estado, Repaso};

use crate::Nucleo;

const POR_PETICION: usize = pindesk_typesafe::preguntas::repaso::POR_PETICION;
const LARGO_PUNTO: usize = 160;

/// Un punto clave y como va.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoRepaso {
    pub texto: String,
    /// `falta`, `dudoso`, `cubierto` o `mal`.
    pub estado: String,
    /// El minuto de la clase, para volver ahi.
    pub ms: Option<i64>,
}

/// **Un repaso** (uno por vez que se abre).
#[derive(uniffi::Object)]
pub struct RepasoJev {
    cliente: Cliente,
    r: Mutex<Repaso>,
    ms: Vec<Option<i64>>,
}

fn recortar(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        return t.to_string();
    }
    let mut s: String = t.chars().take(n).collect();
    s.push('…');
    s
}

fn estado(e: Estado) -> String {
    match e {
        Estado::Falta => "falta",
        Estado::Dudoso => "dudoso",
        Estado::Cubierto => "cubierto",
        Estado::Mal => "mal",
    }
    .into()
}

#[uniffi::export]
impl Nucleo {
    /// **Si se puede repasar** la clase de la nota `voz` del chat `chat`:
    /// con la clave de TypeSafe, `[jev] repaso` encendido y algun punto
    /// clave. `None`: el boton no sale.
    pub fn repaso_jev(&self, chat: String, voz: String) -> Option<Arc<RepasoJev>> {
        let a = pindesk_store::cargar(&Ubicacion::Instalado {
            raiz: self.ruta().to_path_buf(),
        })
        .unwrap_or_default();
        if !a.jev.repaso {
            return None;
        }
        let cliente = super::cliente_sin_interruptor()?;
        let m = self.nota_de_voz(&chat, &voz).ok()?;
        let lineas: Vec<(Option<i64>, String)> = super::reunion::renglones_de(&m)
            .into_iter()
            .map(|r| (r.ms, r.texto))
            .collect();
        let tiempos: Vec<Option<i64>> = lineas.iter().map(|(ms, _)| *ms).collect();
        let renglon = |ms: i64| {
            clase::linea_en(&tiempos, ms)
                .and_then(|i| lineas.get(i))
                .map(|(_, t)| crate::anki::sin_marcas(t).trim().to_string())
                .filter(|t| !t.is_empty())
        };
        let mut v: Vec<(u8, String, Option<i64>)> = Vec::new();
        for i in clase::importantes_de(&m.resto).unwrap_or_default() {
            let prioridad = match i.tipo {
                TipoImportante::Examen => 0,
                TipoImportante::Decision => 2,
                _ => continue,
            };
            if let Some(t) = renglon(i.ms) {
                v.push((prioridad, t, Some(i.ms)));
            }
        }
        for mk in clase::marcadores_de(&m.resto) {
            let nota = mk.texto.trim();
            if !nota.is_empty() {
                v.push((1, nota.to_string(), Some(mk.ms)));
            }
        }
        for t in pindesk_proyecto::temas::temas_de(&m.resto) {
            if t.hecho && !t.texto.trim().is_empty() {
                v.push((3, t.texto.trim().to_string(), t.ms));
            }
        }
        let mut vistos = std::collections::HashSet::new();
        v.sort_by_key(|(p, _, ms)| (*p, *ms));
        v.retain(|(_, t, _)| vistos.insert(t.to_lowercase()));
        v.truncate(POR_PETICION);
        v.sort_by_key(|(_, _, ms)| ms.unwrap_or(i64::MAX));
        if v.is_empty() {
            return None;
        }
        let textos: Vec<String> = v.iter().map(|(_, t, _)| recortar(t, LARGO_PUNTO)).collect();
        let nombre = crate::anki::titulo_de_audio(&m);
        Some(Arc::new(RepasoJev {
            cliente,
            r: Mutex::new(Repaso::nuevo(&nombre, &textos)),
            ms: v.iter().map(|(_, _, ms)| *ms).collect(),
        }))
    }
}

#[uniffi::export]
impl RepasoJev {
    /// Los puntos y como van.
    pub fn puntos(&self) -> Vec<PuntoRepaso> {
        let r = self.r.lock().unwrap_or_else(|p| p.into_inner());
        r.puntos
            .iter()
            .zip(&r.estados)
            .zip(&self.ms)
            .map(|(((_, t), e), ms)| PuntoRepaso {
                texto: t.clone(),
                estado: estado(*e),
                ms: *ms,
            })
            .collect()
    }

    /// **Lo nuevo que dijo el alumno** (bloqueante: pregunta a Jev). `Err`
    /// si Jev fallo: los puntos se quedan como estaban.
    pub fn oir(&self, texto: String) -> Result<Vec<PuntoRepaso>, crate::ErrorNucleo> {
        let (clase, explicacion, por) = {
            let mut r = self.r.lock().unwrap_or_else(|p| p.into_inner());
            r.oir(&texto);
            (r.clase.clone(), r.explicacion.clone(), r.por_preguntar())
        };
        if !por.is_empty() {
            let senales =
                repaso::preguntar(&self.cliente, &clase, &explicacion, &por).map_err(|e| {
                    crate::ErrorNucleo::Asistente {
                        detalle: format!("{e:?}"),
                    }
                })?;
            self.r
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .decidir(&senales);
        }
        Ok(self.puntos())
    }
}
