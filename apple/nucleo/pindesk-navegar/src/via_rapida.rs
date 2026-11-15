//! **La vía rápida** (Android `ViaRapida`): un paso de Jev sobre la página de
//! ahora, decidido en código con los umbrales de la guía de TypeSafe (Noul:
//! sí por encima de 0,7; Choice: la probabilidad de la opción con la que se
//! actúa y su ventaja sobre la segunda). Por orden:
//!
//! 1. Un captcha para siempre (se pasa al usuario).
//! 2. Pone los datos del encargo que falten en los campos que Jev elige
//!    (sin enviar).
//! 3. Si la página ya responde, [`Paso::Logrado`] con las fichas ordenadas
//!    **en código** (la hora pedida primero).
//! 4. Si no, pulsa el elemento que elige Jev… **solo si está seguro**; si
//!    duda, [`Paso::Escalar`]: un paso de Claude.
//!
//! Lo delicado (comprar, entrar, mandar, descargar) lo pregunta
//! [`crate::acciones`] igual que con Claude.

use std::collections::{HashMap, HashSet};

use pindesk_frase::calendario;

use crate::acciones::Acciones;
use crate::encargo::{Dato, Encargo};
use crate::instantanea::{Articulo, Elemento};
use crate::jev::{self, Eleccion, Preguntar};
use crate::seguridad;
use crate::texto::cortar;

/// Un Noul es «sí» desde aquí.
pub const SI: f64 = 0.7;
pub const CAMPO_HAY: f64 = 0.6;
pub const CAMPO_PROB: f64 = 0.5;
pub const HAY_PASO: f64 = 0.5;
pub const PASO_PROB: f64 = 0.45;
/// La elegida, al menos tanto así de probable que la segunda.
pub const VENTAJA: f64 = 1.5;
pub const MAX_EN_LA_MISMA: u32 = 6;

/// Lo que salió de un paso.
#[derive(Debug, Clone, PartialEq)]
pub enum Paso {
    /// Hizo algo; `rotulo` para la burbuja.
    Hizo {
        rotulo: String,
        texto: String,
    },
    Logrado {
        fichas: Vec<Articulo>,
    },
    Captcha {
        dominio: String,
    },
    Escalar {
        motivo: String,
    },
}

/// Lo que lleva la vía rápida de una navegación.
#[derive(Debug, Clone, Default)]
pub struct Estado {
    pub rellenados: HashSet<String>,
    pub pulsados: HashMap<String, HashSet<i64>>,
    pub notas: Vec<String>,
    pub ultima_url: Option<String>,
    pub en_la_misma: u32,
    /// Cuántas preguntas fueron en la última petición.
    pub preguntas: usize,
}

/// El valor para el campo: la fecha y la hora en su forma («2026-11-15») si
/// el campo es de fecha u hora.
pub fn valor_para(e: &Elemento, d: &Dato, encargo: &Encargo) -> String {
    match e.tipo.as_deref() {
        Some("date") => encargo.fecha.clone().unwrap_or_else(|| d.valor.clone()),
        Some("time") => encargo.hora.clone().unwrap_or_else(|| d.valor.clone()),
        Some("datetime-local") => match (&encargo.fecha, &encargo.hora) {
            (Some(f), Some(h)) => format!("{f}T{h}"),
            _ => d.valor.clone(),
        },
        _ => d.valor.clone(),
    }
}

fn minutos(h: &str) -> Option<u32> {
    let (a, b) = h.split_once(':')?;
    let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a < 24 && b < 60).then_some(a * 60 + b)
}

/// **Las fichas, en código**: con hora pedida, primero las de esa hora (o la
/// más cercana, contando la otra lectura de una hora ambigua); luego por lo
/// que diga Jev de la mejor. Las cinco primeras.
pub fn ordenar_fichas(
    fichas: &[Articulo],
    mejor: Option<&Eleccion>,
    encargo: &Encargo,
) -> Vec<Articulo> {
    let mut horas: Vec<u32> = Vec::new();
    if let Some(h) = encargo.hora.as_deref().and_then(minutos) {
        horas.push(h);
    }
    for c in &encargo.condiciones {
        for h in calendario::horas_en(c) {
            if !horas.contains(&h) {
                horas.push(h);
            }
        }
    }
    let distancia = |a: &Articulo| -> u32 {
        if horas.is_empty() {
            return 0;
        }
        let de: Vec<u32> = a.horas.iter().filter_map(|h| minutos(h)).collect();
        if de.is_empty() {
            return 24 * 60;
        }
        de.iter()
            .map(|x| {
                horas
                    .iter()
                    .map(|h| x.abs_diff(*h))
                    .min()
                    .unwrap_or(24 * 60)
            })
            .min()
            .unwrap_or(24 * 60)
    };
    let prob = |a: &Articulo| mejor.map_or(0.0, |m| m.de_la(&format!("a{}", a.n)));
    let mut v: Vec<Articulo> = fichas.to_vec();
    v.sort_by(|a, b| {
        distancia(a)
            .cmp(&distancia(b))
            .then_with(|| prob(b).total_cmp(&prob(a)))
    });
    v.truncate(5);
    v
}

/// **Un paso de Jev** sobre la página de ahora.
pub fn paso(
    encargo: &Encargo,
    est: &mut Estado,
    acciones: &mut Acciones,
    jev_: &dyn Preguntar,
) -> Paso {
    let Some(p) = acciones.mirar_o_la_ultima() else {
        return Paso::Escalar {
            motivo: "aún no hay ninguna página abierta".into(),
        };
    };
    if seguridad::hay_captcha(&p) {
        return Paso::Captcha {
            dominio: p.dominio(),
        };
    }
    if est.ultima_url.as_deref() == Some(p.url.as_str()) {
        est.en_la_misma += 1;
    } else {
        est.en_la_misma = 0;
        est.ultima_url = Some(p.url.clone());
    }
    if est.en_la_misma >= MAX_EN_LA_MISMA {
        return Paso::Escalar {
            motivo: format!(
                "Jev lleva {} pasos en la misma página sin avanzar",
                est.en_la_misma
            ),
        };
    }
    let pendientes: Vec<Dato> = encargo
        .datos
        .iter()
        .filter(|d| !est.rellenados.contains(&d.clave))
        .cloned()
        .collect();
    let evitar = est.pulsados.get(&p.url).cloned().unwrap_or_default();
    let l = match jev::leer(jev_, encargo, &p, &est.notas, &pendientes, &evitar) {
        Ok(l) => l,
        Err(e) => {
            return Paso::Escalar {
                motivo: format!("Jev no contestó ({})", cortar(&e, 80)),
            };
        }
    };
    est.preguntas = l.preguntas;
    if l.captcha >= SI {
        return Paso::Captcha {
            dominio: p.dominio(),
        };
    }

    // 1. Los datos que falten, donde Jev diga (un dato por campo).
    let mut puestos = Vec::new();
    let mut usados = HashSet::new();
    for d in &pendientes {
        let Some((_, el, hay)) = l.campos.iter().find(|(k, _, _)| *k == d.clave) else {
            continue;
        };
        if *hay < CAMPO_HAY || el.probabilidad < CAMPO_PROB {
            continue;
        }
        let Some(id) = el
            .elegida
            .strip_prefix('e')
            .and_then(|x| x.parse::<i64>().ok())
        else {
            continue;
        };
        let Some(e) = p.elemento(id).cloned() else {
            continue;
        };
        if !usados.insert(id) {
            continue;
        }
        let valor = valor_para(&e, d, encargo);
        let r = if e.rol == "lista" {
            acciones.elegir(id, &valor)
        } else {
            acciones.escribir(id, &valor, false)
        };
        match r {
            Ok(_) => {
                est.rellenados.insert(d.clave.clone());
                let n = if e.nombre.trim().is_empty() {
                    &d.etiqueta
                } else {
                    &e.nombre
                };
                puestos.push(format!("«{n}» = {valor}"));
            }
            Err(x) => est
                .notas
                .push(format!("no pude poner {}: {}", d.clave, cortar(&x, 80))),
        }
    }
    if !puestos.is_empty() {
        let t = format!("Escrito {}", puestos.join(", "));
        est.notas.push(t.clone());
        return Paso::Hizo {
            rotulo: if puestos.len() == 1 {
                "Rellenando 1 campo…".into()
            } else {
                format!("Rellenando {} campos…", puestos.len())
            },
            texto: t,
        };
    }

    // 2. ¿Ya está?
    if l.muro >= SI {
        return Paso::Escalar {
            motivo: format!("{} pide iniciar sesión", p.dominio()),
        };
    }
    if l.logrado >= SI {
        return Paso::Logrado {
            fichas: ordenar_fichas(&p.articulos, l.mejor.as_ref(), encargo),
        };
    }

    // 3. El siguiente clic, solo si Jev lo tiene claro.
    let Some(paso) = l.paso else {
        return Paso::Escalar {
            motivo: format!("no hay nada que pulsar en {}", p.dominio()),
        };
    };
    if l.hay_paso < HAY_PASO || paso.probabilidad < PASO_PROB || paso.ventaja < VENTAJA {
        return Paso::Escalar {
            motivo: format!(
                "Jev duda del siguiente paso en {} (lo mejor, «{}», {}%; ninguno sirve: {}%)",
                p.dominio(),
                paso.elegida,
                (paso.probabilidad * 100.0) as i64,
                ((1.0 - l.hay_paso) * 100.0) as i64
            ),
        };
    }
    let Some(id) = paso
        .elegida
        .strip_prefix('e')
        .and_then(|x| x.parse::<i64>().ok())
    else {
        return Paso::Escalar {
            motivo: "Jev eligió algo que no es un elemento".into(),
        };
    };
    let Some(e) = p.elemento(id).cloned() else {
        return Paso::Escalar {
            motivo: format!("el elemento [{id}] ya no está"),
        };
    };
    let texto = match acciones.pulsar(id) {
        Ok(t) => t,
        Err(x) => {
            return Paso::Escalar {
                motivo: format!("no se pudo pulsar «{}»: {}", e.nombre, cortar(&x, 120)),
            };
        }
    };
    est.pulsados.entry(p.url.clone()).or_default().insert(id);
    est.notas
        .push(format!("pulsado «{}»", cortar(&e.nombre, 60)));
    let n = if e.nombre.trim().is_empty() {
        format!("[{id}]")
    } else {
        cortar(&e.nombre, 40)
    };
    Paso::Hizo {
        rotulo: format!("Pulsando «{n}»…"),
        texto,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_fichas_se_ordenan_en_codigo_por_la_hora_pedida() {
        let f = |n: usize, h: &str| Articulo {
            n,
            titulo: format!("{n}"),
            texto: String::new(),
            id: Some(n as i64),
            precios: vec![],
            horas: if h.is_empty() { vec![] } else { vec![h.into()] },
        };
        let fichas = vec![f(0, "07:10"), f(1, "17:35"), f(2, "")];
        let e = Encargo {
            hora: Some("17:40".into()),
            ..Default::default()
        };
        let orden = |e: &Encargo| {
            ordenar_fichas(&fichas, None, e)
                .iter()
                .map(|a| a.n)
                .collect::<Vec<_>>()
        };
        assert_eq!(orden(&e), vec![1, 0, 2]);
        // Sin hora pedida, como estaban.
        assert_eq!(orden(&Encargo::default()), vec![0, 1, 2]);
    }

    #[test]
    fn la_fecha_va_en_su_forma_en_un_campo_de_fecha() {
        let e = Elemento {
            tipo: Some("date".into()),
            ..Default::default()
        };
        let d = Dato {
            clave: "fecha".into(),
            etiqueta: "Ida".into(),
            valor: "15/11/2026".into(),
        };
        let en = Encargo {
            fecha: Some("2026-11-15".into()),
            ..Default::default()
        };
        assert_eq!(valor_para(&e, &d, &en), "2026-11-15");
        assert_eq!(valor_para(&Elemento::default(), &d, &en), "15/11/2026");
    }
}
