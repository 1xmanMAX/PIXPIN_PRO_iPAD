//! **Los widgets del móvil en el Mac** (Windows c2e6f5b3, Android 0.242):
//! «Hoy» y «Próxima clase», como pines (ventanitas fijas encima de todo), y
//! «Lista de un grupo», el pin de una lista de tareas elegida desde la barra
//! de menús. Lo que deciden —qué tareas salen y en qué orden, qué dice cada
//! fila, cuál es la clase de ahora— es `pindesk_ui::widgets`, lo mismo que
//! Windows; aquí se traducen las listas y el horario del Mac a sus piezas.

use std::sync::Arc;

use pindesk_ui::widgets as w;

use crate::textos::CatalogoDeTextos;
use crate::{ErrorNucleo, Nucleo};

/// Una fila de un widget: lo que dice y lo de debajo (la hora, la lista).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FilaDeWidget {
    pub texto: String,
    pub detalle: String,
    /// La lista (el `id` de su mensaje) y su chat, para abrirla.
    pub lista: String,
    pub chat: String,
}

/// **Lo que enseña un widget** ahora.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ContenidoDeWidget {
    pub titulo: String,
    /// La línea de debajo del título: el próximo recordatorio o cuándo es
    /// la clase.
    pub sub: String,
    pub filas: Vec<FilaDeWidget>,
    /// Lo que se dice sin nada.
    pub vacio: String,
    /// La clase a la vista: su nombre, su tramo y aula, y su color.
    pub clase: Option<String>,
    pub clase_detalle: String,
    pub clase_color: u32,
}

/// Una lista que se puede poner como widget (las que tienen algo pendiente
/// delante), con su chat y lo que queda.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ListaParaWidget {
    pub mensaje: String,
    pub chat: String,
    pub titulo: String,
    pub donde: String,
    pub pendientes: u32,
    /// El documento de la lista (lo que abre su pin).
    pub documento: String,
}

const DIA: i64 = 86_400_000;

/// «10:30» hoy, «mañana 9:00» o «22/11 9:00»: la hora corta de un
/// recordatorio, como la de los avisos.
fn hora_corta(ms: i64, ahora: i64, t: &pindesk_store::idioma::Catalogo) -> String {
    let m = ms.rem_euclid(DIA) / 60_000;
    let hora = format!("{}:{:02}", m / 60, m % 60);
    match ms.div_euclid(DIA) - ahora.div_euclid(DIA) {
        0 => hora,
        1 => format!("{} {hora}", t.t("fecha-manana").to_lowercase()),
        _ => {
            let (_, mes, dia) = pindesk_ui::fecha_y_hora::fecha_de(ms.div_euclid(DIA));
            format!("{dia}/{mes} {hora}")
        }
    }
}

fn con(t: &pindesk_store::idioma::Catalogo, clave: &str, k: &str, v: String) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set(k, v);
    t.t_args(clave, &a)
}

impl Nucleo {
    fn listas_de_widget(&self, desfase_ms: i64) -> Result<Vec<(w::Lista, String)>, ErrorNucleo> {
        Ok(self
            .tareas(desfase_ms)?
            .into_iter()
            .map(|l| {
                let tareas = l
                    .tareas
                    .iter()
                    .map(|t| w::Tarea {
                        indice: t.indice as usize,
                        texto: t.texto.clone(),
                        hecha: t.hecha,
                        hora: t.recuerda,
                        llama: false,
                    })
                    .collect();
                (
                    w::Lista {
                        codigo: l.mensaje.clone(),
                        titulo: l.titulo.clone(),
                        chat: l.nombre_chat.clone(),
                        guardados: l.guardados,
                        tareas,
                    },
                    l.chat,
                )
            })
            .collect())
    }
}

#[uniffi::export]
impl Nucleo {
    /// **El widget «Hoy»**: lo pendiente que suena hoy y lo atrasado, y el
    /// próximo recordatorio. `desfase_ms`: la hora local menos UTC.
    pub fn widget_hoy(&self, desfase_ms: i64, textos: Arc<CatalogoDeTextos>) -> ContenidoDeWidget {
        let t = textos.catalogo();
        let ahora = crate::ahora_ms() + desfase_ms;
        let listas = self.listas_de_widget(desfase_ms).unwrap_or_default();
        let chats: std::collections::HashMap<String, String> =
            listas.iter().map(|(l, c)| (l.codigo.clone(), c.clone())).collect();
        let solo: Vec<w::Lista> = listas.into_iter().map(|(l, _)| l).collect();
        let corta = |ms: i64| hora_corta(ms, ahora, t);
        let h = w::de_hoy(&solo, ahora, &corta, &t.t("mini-tareas"), w::MAX_FILAS);
        let sub = h.proximo.map(|p| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("hora", corta(p.cuando));
            a.set("texto", p.texto);
            t.t_args("widget-hoy-proximo", &a)
        });
        ContenidoDeWidget {
            titulo: t.t("widget-hoy-nombre"),
            sub: sub.unwrap_or_default(),
            filas: h
                .filas
                .into_iter()
                .map(|f| FilaDeWidget {
                    chat: chats.get(&f.codigo).cloned().unwrap_or_default(),
                    lista: f.codigo,
                    texto: f.texto,
                    detalle: f.detalle,
                })
                .collect(),
            vacio: t.t("widget-hoy-nada"),
            clase: None,
            clase_detalle: String::new(),
            clase_color: 0,
        }
    }

    /// **El widget «Próxima clase»**: la que está en marcha o la siguiente
    /// de los próximos siete días, con cuándo es.
    pub fn widget_clase(&self, desfase_ms: i64, textos: Arc<CatalogoDeTextos>) -> ContenidoDeWidget {
        let t = textos.catalogo();
        let ahora = crate::ahora_ms() + desfase_ms;
        let h = crate::horario::de_disco(self.ruta(), pindesk_ia::fechas::Momento::de_ms_locales(ahora));
        let clases: Vec<w::Clase> = h
            .clases
            .iter()
            .map(|c| w::Clase { dias: c.dias.clone(), inicio: c.inicio, fin: c.fin })
            .collect();
        let nada = ContenidoDeWidget {
            titulo: t.t("widget-clase-nombre"),
            sub: String::new(),
            filas: Vec::new(),
            vacio: t.t("widget-clase-nada"),
            clase: None,
            clase_detalle: String::new(),
            clase_color: 0,
        };
        let Some(v) = w::proxima_clase(&clases, ahora, 7) else {
            return nada;
        };
        let c = &h.clases[v.indice];
        let sub = match w::cuando_de_clase(&v, c.fin, ahora) {
            w::Cuando::Hasta(fin) => con(t, "widget-clase-hasta", "hora", format!("{}:{:02}", fin / 60, fin % 60)),
            w::Cuando::EnMinutos(n) => con(t, "widget-clase-en-min", "n", n.to_string()),
            w::Cuando::Hoy => t.t("fecha-hoy"),
            w::Cuando::Manana => t.t("fecha-manana"),
            w::Cuando::Dia(d) => {
                let n = t.t(&format!("galeria-dia-{d}"));
                let mut l = n.chars();
                l.next().map(|p| p.to_uppercase().chain(l).collect()).unwrap_or(n)
            }
        };
        let norma = |s: &str| s.trim().to_lowercase();
        let color = h
            .asignaturas
            .iter()
            .find(|a| norma(&a.nombre) == norma(&c.nombre))
            .and_then(|a| a.color)
            .unwrap_or_else(|| crate::horario::semana::color_por_nombre(&c.nombre));
        ContenidoDeWidget {
            titulo: t.t(if v.en_curso { "widget-clase-ahora" } else { "widget-clase-nombre" }),
            sub,
            clase: Some(c.nombre.clone()),
            clase_detalle: std::iter::once(w::tramo(c.inicio, c.fin))
                .chain(c.aula.clone())
                .collect::<Vec<_>>()
                .join(" · "),
            clase_color: color,
            vacio: String::new(),
            ..nada
        }
    }

    /// **Las listas que se pueden poner como widget** («Lista de un
    /// grupo»): las que tienen algo pendiente delante, con su chat.
    pub fn listas_para_widget(&self, desfase_ms: i64, textos: Arc<CatalogoDeTextos>) -> Vec<ListaParaWidget> {
        let t = textos.catalogo();
        let listas = self.listas_de_widget(desfase_ms).unwrap_or_default();
        let chats: std::collections::HashMap<String, String> =
            listas.iter().map(|(l, c)| (l.codigo.clone(), c.clone())).collect();
        let solo: Vec<w::Lista> = listas.into_iter().map(|(l, _)| l).collect();
        let sin_titulo = t.t("mini-tareas");
        w::listas_para_elegir(&solo)
            .into_iter()
            .filter_map(|e| {
                let l = solo.iter().find(|l| l.codigo == e.codigo)?;
                let chat = chats.get(&e.codigo).cloned().unwrap_or_default();
                let documento = pindesk_proyecto::cuaderno::Cuaderno::leer_de(&pindesk_proyecto::almacen::carpeta(self.ruta(), &chat))
                    .ok()
                    .and_then(|c| c.mensajes.into_iter().find(|m| m.id == e.codigo))
                    .map(|m| m.texto)?;
                Some(ListaParaWidget {
                    documento,
                    chat,
                    mensaje: e.codigo.clone(),
                    titulo: w::titulo_de(l),
                    donde: w::donde_de(l, &sin_titulo),
                    pendientes: l.pendientes() as u32,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_tareas_ni_horario_los_widgets_dicen_que_no_hay_nada() {
        let r = std::env::temp_dir().join(format!("pixpin-widgets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let t = || CatalogoDeTextos::nuevo("es".into(), "es_ES".into());
        let hoy = n.widget_hoy(0, t());
        assert_eq!(hoy.titulo, "Hoy");
        assert!(hoy.filas.is_empty() && hoy.vacio == "Nada para hoy");
        let c = n.widget_clase(0, t());
        assert!(c.clase.is_none());
        assert!(c.vacio.starts_with("Sin clases"));
        assert!(n.listas_para_widget(0, t()).is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }
}
