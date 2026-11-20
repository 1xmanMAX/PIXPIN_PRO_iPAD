//! **Jev en la reunion, mientras se graba** (Windows `jev/en_vivo.rs` y
//! `ventana_chat/grabar_clase/reunion.rs`, 29-oct-2026, `docs/jev.md`): lo
//! que se dice llega frase a frase (el reconocimiento de voz del Mac, en
//! vivo) y Jev saca, con una sola peticion por frase
//! (`pindesk_typesafe::en_la_reunion::Mesa`), las tareas dichas, las fechas
//! para el horario, las decisiones, las preguntas que nadie contesta, el
//! tiempo de cada tema de la agenda y el aviso del tema olvidado.
//!
//! Lo que propone se acepta o se descarta (nunca se apunta solo): una tarea
//! o un evento aceptado va al Inbox de Tareas con su `⏰`. Al guardar la
//! nota, todo va a su `resto` con el formato comun (`acta_viva`), el mismo
//! que leen Windows, «Estudiar la clase», la pagina compartida y el movil.
//!
//! Los siete interruptores son los de `[jev]` de Windows (`tareas_dichas`,
//! `urgencia_en_vivo`, `decisiones`, `preguntas_pendientes`,
//! `fechas_al_horario`, `tiempo_por_tema`, `tema_olvidado`), en el mismo
//! `pindesk.toml`.

use std::sync::{Arc, Mutex};

use pindesk_proyecto::acta_viva::{
    self, Acta, Dicho, EstadoPropuesta, Propuesta, TiempoDeTema, TiempoPorTema, Tipo,
};
use pindesk_store::Ubicacion;
use pindesk_typesafe::Cliente;
use pindesk_typesafe::compromisos::Responsable;
use pindesk_typesafe::en_la_reunion::{Ideas, Mesa, Suceso};
use pindesk_typesafe::fechas::{Fecha, Momento};
use pindesk_typesafe::tiempo_de_temas::Aviso;
use pindesk_typesafe::urgencia::Prioridad;
use pindesk_typesafe::vivo::Frase;

use crate::tareas::frase;
use crate::{ErrorNucleo, Nucleo};

/// **Lo que sale de una frase**, para la ventanita de grabar.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FichaJev {
    /// `p1`, `p2`... para aceptar o descartar una propuesta; vacio en lo
    /// demas.
    pub id: String,
    /// `tarea`, `evento`, `decision`, `pregunta`, `contestada` o `aviso`.
    pub tipo: String,
    pub texto: String,
    /// Lo de al lado: quien, cuando, la prioridad o los temas.
    pub detalle: String,
    /// El minuto de la grabacion.
    pub ms: i64,
}

/// **Una lista de tareas para la agenda** (Windows `temas::listas`): sus
/// tareas pendientes son los temas.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AgendaDeReunion {
    pub chat: String,
    pub mensaje: String,
    pub titulo: String,
    pub temas: Vec<String>,
}

struct Estado {
    mesa: Mesa,
    /// Lo que lleva cada tema (ms), de la ultima cuenta.
    por_tema: Vec<i64>,
    acta: Acta,
    /// Las preguntas que siguen abiertas (su id de la mesa y lo dicho).
    abiertas: Vec<(String, Dicho)>,
}

/// **Una reunion con Jev** (una por grabacion).
#[derive(uniffi::Object)]
pub struct ReunionJev {
    cliente: Cliente,
    e: Mutex<Estado>,
    titulo: String,
    agenda: Vec<String>,
    textos: Arc<crate::textos::CatalogoDeTextos>,
    /// La lista de la agenda, `(chat, mensaje)`.
    lista: Option<(String, String)>,
}

fn hoy() -> Fecha {
    let dia = crate::ahora_ms().div_euclid(86_400_000);
    Fecha::de_dias(dia)
}

fn corta(m: &Momento) -> String {
    match m.hora {
        Some(h) => format!("{} {h}", m.fecha),
        None => m.fecha.to_string(),
    }
}

fn minuto(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

#[uniffi::export]
impl Nucleo {
    /// **Las listas que pueden ser la agenda**: las que tienen algo
    /// pendiente, primero las del chat `chat`.
    pub fn agendas_de_reunion(&self, chat: String, desfase_ms: i64) -> Vec<AgendaDeReunion> {
        let mut v: Vec<AgendaDeReunion> = self
            .tareas(desfase_ms)
            .unwrap_or_default()
            .into_iter()
            .map(|l| AgendaDeReunion {
                temas: l
                    .tareas
                    .iter()
                    .filter(|t| !t.hecha)
                    .map(|t| pindesk_proyecto::temas::limpio(&t.texto))
                    .filter(|t| !t.is_empty())
                    .collect(),
                chat: l.chat,
                mensaje: l.mensaje,
                titulo: l.titulo,
            })
            .filter(|l| !l.temas.is_empty())
            .collect();
        v.sort_by_key(|l| l.chat != chat);
        v
    }

    /// **Si Jev escucha la reunion**: con la clave de TypeSafe y alguna de
    /// las siete ideas encendida. `None`: se graba como siempre.
    /// `agenda`: los temas (si se eligio una lista); `duracion_min`: la
    /// prevista, para los avisos de tiempo.
    pub fn reunion_jev(
        &self,
        titulo: String,
        agenda: Option<AgendaDeReunion>,
        duracion_min: Option<u32>,
        textos: Arc<crate::textos::CatalogoDeTextos>,
    ) -> Option<Arc<ReunionJev>> {
        let lista = agenda.as_ref().map(|a| (a.chat.clone(), a.mensaje.clone()));
        let agenda: Vec<String> = agenda.map(|a| a.temas).unwrap_or_default();
        let a = pindesk_store::cargar(&Ubicacion::Instalado {
            raiz: self.ruta().to_path_buf(),
        })
        .unwrap_or_default();
        let j = &a.jev;
        let ideas = Ideas {
            tareas: j.tareas_dichas,
            urgencia: false,
            decisiones: j.decisiones,
            preguntas: j.preguntas_pendientes,
            citas: j.fechas_al_horario,
            tiempo_por_tema: j.tiempo_por_tema && !agenda.is_empty(),
            tema_olvidado: j.tema_olvidado && !agenda.is_empty(),
        };
        if !ideas.alguna() {
            return None;
        }
        let cliente = super::cliente_sin_interruptor()?;
        let mesa = Mesa::nueva(
            ideas,
            &titulo,
            agenda.clone(),
            hoy(),
            duracion_min.map(|m| i64::from(m) * 60_000),
            Vec::new(),
        );
        Some(Arc::new(ReunionJev {
            cliente,
            e: Mutex::new(Estado {
                mesa,
                acta: Acta::default(),
                abiertas: Vec::new(),
                por_tema: Vec::new(),
            }),
            titulo,
            agenda,
            textos,
            lista,
        }))
    }
}

#[uniffi::export]
impl ReunionJev {
    /// **Una frase dicha** (bloqueante: pregunta a Jev). `ms`: cuando empezo
    /// en la grabacion; `fin_ms`, cuando acabo. Lo que sale, para ensenarlo.
    pub fn frase(&self, ms: i64, fin_ms: i64, texto: String) -> Vec<FichaJev> {
        let f = Frase {
            ms,
            quien: pindesk_typesafe::en_la_reunion::QUIEN_NO_SE.into(),
            dice: texto,
        };
        let (vale, mesa) = {
            let g = self.e.lock().unwrap_or_else(|p| p.into_inner());
            (g.mesa.vale_la_pena(&f), g.mesa.clone())
        };
        // La peticion, sin el cerrojo (tarda).
        let respuesta = if vale {
            mesa.preguntar(&self.cliente, &f).ok()
        } else {
            None
        };
        let mut g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        let sucesos = g.mesa.tras_frase(f, respuesta.as_ref(), fin_ms);
        let mut fichas = Vec::new();
        for s in sucesos {
            self.meter(&mut g, s, &mut fichas);
        }
        fichas
    }

    /// **Acepta una propuesta**: la tarea (o el evento) al Inbox de Tareas,
    /// con su `⏰`. Devuelve si se apunto.
    pub fn aceptar(
        &self,
        nucleo: Arc<Nucleo>,
        id: String,
        desfase_ms: i64,
    ) -> Result<bool, ErrorNucleo> {
        let texto = {
            let g = self.e.lock().unwrap_or_else(|p| p.into_inner());
            let Some(p) = g
                .acta
                .propuestas
                .iter()
                .find(|p| p.id == id && p.estado == EstadoPropuesta::Pendiente)
            else {
                return Ok(false);
            };
            texto_de(p, &self.titulo)
        };
        nucleo.apuntar_tarea(texto, desfase_ms)?;
        self.poner_estado(&id, EstadoPropuesta::Aceptada);
        Ok(true)
    }

    /// Descarta una propuesta (queda en el acta como descartada).
    pub fn descartar(&self, id: String) {
        self.poner_estado(&id, EstadoPropuesta::Descartada);
    }

    /// **El acta a la nota de voz** `voz` del chat `chat` (su `resto`, el
    /// formato comun). Sin nada que contar, la nota no cambia.
    pub fn a_la_nota(
        &self,
        nucleo: Arc<Nucleo>,
        chat: String,
        voz: String,
    ) -> Result<bool, ErrorNucleo> {
        let acta = self.acta();
        if acta == Acta::default() && self.agenda.is_empty() {
            return Ok(false);
        }
        let temas = self.temas();
        let lista = self.lista.clone();
        nucleo.cambiar_nota_de_voz(&chat, &voz, |n| {
            acta_viva::poner(&mut n.resto, &acta);
            // La agenda: sus temas con lo tratado (por los minutos) y la
            // lista que los lleva (Windows `temas.rs`).
            if !temas.is_empty() {
                pindesk_proyecto::temas::poner_temas(&mut n.resto, &temas);
                if let Some((c, m)) = &lista {
                    pindesk_proyecto::temas::poner_lista(&mut n.resto, c, m);
                }
            }
            true
        })
    }

    /// Lo que se ensena del acta: cuantas decisiones, preguntas abiertas y
    /// propuestas aceptadas.
    pub fn resumen(&self) -> Vec<u32> {
        let a = self.acta();
        vec![
            a.decisiones.len() as u32,
            a.preguntas_abiertas.len() as u32,
            a.propuestas
                .iter()
                .filter(|p| p.estado == EstadoPropuesta::Aceptada)
                .count() as u32,
        ]
    }
}

impl ReunionJev {
    /// El acta con las preguntas que siguen abiertas.
    fn acta(&self) -> Acta {
        let g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        let mut a = g.acta.clone();
        a.preguntas_abiertas = g.abiertas.iter().map(|(_, d)| d.clone()).collect();
        a
    }

    /// Los temas de la agenda, con los tratados (los que llevan al menos
    /// `MINIMO_TRATADO_MS`) marcados por Jev.
    fn temas(&self) -> Vec<pindesk_proyecto::temas::Tema> {
        let g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        self.agenda
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let ms = g.por_tema.get(i).copied().unwrap_or(0);
                let hecho = ms >= pindesk_typesafe::tiempo_de_temas::MINIMO_TRATADO_MS;
                pindesk_proyecto::temas::Tema {
                    id: format!("t{}", i + 1),
                    texto: t.clone(),
                    hecho,
                    ms: None,
                    p: None,
                    por_jev: hecho,
                    a_mano: false,
                }
            })
            .collect()
    }

    fn poner_estado(&self, id: &str, estado: EstadoPropuesta) {
        let mut g = self.e.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(p) = g.acta.propuestas.iter_mut().find(|p| p.id == id) {
            p.estado = estado;
        }
    }

    fn nombres_de(&self, v: &[usize]) -> String {
        v.iter()
            .filter_map(|i| self.agenda.get(*i))
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn meter(&self, g: &mut Estado, s: Suceso, fichas: &mut Vec<FichaJev>) {
        match s {
            Suceso::Tarea(t) => {
                let id = format!("p{}", g.acta.propuestas.len() + 1);
                let responsable = match &t.responsable {
                    Responsable::Nombre(n) => Some(n.clone()),
                    _ => None,
                };
                let mut detalle = Vec::new();
                if let Some(n) = &responsable {
                    detalle.push(n.clone());
                }
                if let Some(m) = &t.fecha {
                    detalle.push(corta(m));
                }
                g.acta.propuestas.push(Propuesta {
                    id: id.clone(),
                    tipo: Tipo::Tarea,
                    ms: t.ms,
                    texto: t.texto.clone(),
                    responsable,
                    fecha: t.fecha.map(|m| m.fecha.to_string()),
                    hora: t.fecha.and_then(|m| m.hora).map(|h| h.to_string()),
                    prioridad: Some(t.prioridad.id().to_string()),
                    estado: EstadoPropuesta::Pendiente,
                });
                fichas.push(FichaJev {
                    id,
                    tipo: "tarea".into(),
                    texto: t.texto,
                    detalle: detalle.join(" · "),
                    ms: t.ms,
                });
            }
            Suceso::Evento(e) => {
                let id = format!("p{}", g.acta.propuestas.len() + 1);
                g.acta.propuestas.push(Propuesta {
                    id: id.clone(),
                    tipo: Tipo::Evento,
                    ms: e.ms,
                    texto: e.titulo.clone(),
                    responsable: None,
                    fecha: Some(e.momento.fecha.to_string()),
                    hora: e.momento.hora.map(|h| h.to_string()),
                    prioridad: None,
                    estado: EstadoPropuesta::Pendiente,
                });
                fichas.push(FichaJev {
                    id,
                    tipo: "evento".into(),
                    texto: e.titulo,
                    detalle: corta(&e.momento),
                    ms: e.ms,
                });
            }
            // Sin tareas de partida (Mesa sin tareas) no llegan cambios.
            Suceso::Cambio(..) => {}
            Suceso::Decision { ms, texto } => {
                g.acta.decisiones.push(Dicho {
                    ms,
                    texto: texto.clone(),
                });
                fichas.push(FichaJev {
                    id: String::new(),
                    tipo: "decision".into(),
                    texto,
                    detalle: minuto(ms),
                    ms,
                });
            }
            Suceso::Abierta(a) => {
                g.abiertas.push((
                    a.id.clone(),
                    Dicho {
                        ms: a.ms,
                        texto: a.texto.clone(),
                    },
                ));
                fichas.push(FichaJev {
                    id: String::new(),
                    tipo: "pregunta".into(),
                    texto: a.texto,
                    detalle: minuto(a.ms),
                    ms: a.ms,
                });
            }
            Suceso::Contestada(c) => {
                g.abiertas.retain(|(id, _)| *id != c.pregunta.id);
                fichas.push(FichaJev {
                    id: String::new(),
                    tipo: "contestada".into(),
                    texto: c.pregunta.texto,
                    detalle: minuto(c.ms),
                    ms: c.ms,
                });
            }
            Suceso::Tiempos { por_tema, otro, .. } => {
                let temas = self
                    .agenda
                    .iter()
                    .enumerate()
                    .zip(por_tema)
                    .map(|((i, _), ms)| TiempoDeTema {
                        id: format!("t{}", i + 1),
                        ms,
                    })
                    .collect();
                g.acta.tiempo_por_tema = Some(TiempoPorTema { temas, otro });
                g.por_tema = g
                    .acta
                    .tiempo_por_tema
                    .as_ref()
                    .map(|t| t.temas.iter().map(|x| x.ms).collect())
                    .unwrap_or_default();
            }
            Suceso::Aviso(a) => {
                let con = |clave: &str, args: &[(&str, String)]| {
                    self.textos.con_argumentos(
                        clave.into(),
                        args.iter()
                            .map(|(k, v)| (k.to_string(), v.clone()))
                            .collect(),
                    )
                };
                let (texto, ms) = match &a {
                    Aviso::QuedaPoco { quedan_ms, temas } => (
                        con(
                            "clase-vivo-queda-poco",
                            &[
                                ("minutos", ((quedan_ms + 59_999) / 60_000).to_string()),
                                ("temas", self.nombres_de(temas)),
                            ],
                        ),
                        0,
                    ),
                    Aviso::TiempoCumplido { temas } => (
                        con("clase-vivo-cumplido", &[("temas", self.nombres_de(temas))]),
                        0,
                    ),
                    Aviso::Cierran { temas } => (
                        con("clase-vivo-cierran", &[("temas", self.nombres_de(temas))]),
                        0,
                    ),
                };
                fichas.push(FichaJev {
                    id: String::new(),
                    tipo: "aviso".into(),
                    texto,
                    detalle: String::new(),
                    ms,
                });
            }
        }
    }
}

/// La urgencia de Tareas para una prioridad de Jev: urgente → ⏫, alta → 🔼.
fn urgencia_de(p: Option<&str>) -> frase::Urgencia {
    match p.and_then(Prioridad::de_id) {
        Some(Prioridad::Urgente) => frase::Urgencia::MuyUrgente,
        Some(Prioridad::Alta) => frase::Urgencia::Urgente,
        _ => frase::Urgencia::Normal,
    }
}

/// El `⏰` de una fecha y una hora escritas en la propuesta.
fn momento_de(fecha: Option<&str>, hora: Option<&str>) -> Option<pindesk_frase::fechas::Momento> {
    let f = Fecha::de_texto(fecha?)?;
    let minuto = hora
        .and_then(|h| {
            let (a, b) = h.split_once(':')?;
            Some(a.trim().parse::<u32>().ok()? * 60 + b.trim().parse::<u32>().ok()?)
        })
        .filter(|m| *m < 24 * 60)
        .unwrap_or(pindesk_frase::fechas::HORA_POR_OMISION);
    Some(pindesk_frase::fechas::Momento {
        dia: f.dias(),
        minuto,
    })
}

/// **El texto de la tarea** de una propuesta (Windows `texto_de`): lo dicho,
/// su urgencia, la nota (quien y de que reunion) y su `⏰`.
fn texto_de(p: &Propuesta, reunion: &str) -> String {
    let mut nota = Vec::new();
    if let Some(r) = p.responsable.as_deref().filter(|r| !r.trim().is_empty()) {
        nota.push(r.trim().to_string());
    }
    if !reunion.trim().is_empty() {
        nota.push(format!("🎙 {}", reunion.trim()));
    }
    frase::Frase {
        titulo: p.texto.trim().to_string(),
        urgencia: urgencia_de(p.prioridad.as_deref()),
        etiquetas: Vec::new(),
        hora: momento_de(p.fecha.as_deref(), p.hora.as_deref()),
        nota: (!nota.is_empty()).then(|| nota.join(" · ")),
    }
    .texto()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tarea_lleva_su_urgencia_quien_la_reunion_y_su_hora() {
        let p = Propuesta {
            id: "p1".into(),
            tipo: Tipo::Tarea,
            ms: 1000,
            texto: "mandar la cotización".into(),
            responsable: Some("Luis".into()),
            fecha: Some("2026-11-20".into()),
            hora: Some("15:00".into()),
            prioridad: Some("urgente".into()),
            estado: EstadoPropuesta::Pendiente,
        };
        let t = texto_de(&p, "Comité");
        assert!(t.contains("mandar la cotización"), "{t}");
        assert!(t.contains('⏫'), "{t}");
        assert!(t.contains("Luis"), "{t}");
        assert!(t.contains("🎙 Comité"), "{t}");
        assert!(t.contains('⏰'), "{t}");
    }

    #[test]
    fn sin_clave_jev_no_escucha() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-jev-vivo-{}", std::process::id()));
        let n = crate::Nucleo::abrir(dir.to_string_lossy().into(), "Mac".into()).unwrap();
        let t = crate::textos::CatalogoDeTextos::nuevo("sistema".into(), "es_ES".into());
        assert!(n.reunion_jev("Comité".into(), None, None, t).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// **Lo dictado que Jev propone anotar en otro chat** (Windows
/// `ventana_chat/dictado_a_chat.rs`): «anota en el chat de la obra que
/// faltan tornillos».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct NotaDictada {
    /// El chat dicho (uno de los nombres pasados); `None`: no se dijo.
    pub chat: Option<String>,
    pub texto: String,
}

#[uniffi::export]
impl Nucleo {
    /// **Dictar al chat** (bloqueante: una pregunta a Jev). `frase`: lo
    /// dictado; `antes`: lo de antes (lo ya escrito en la caja); `chats`:
    /// los nombres de los chats recientes. `None`: no es para anotar (o no
    /// hay clave, o `[jev] dictado` esta apagado).
    pub fn jev_dictado_a_chat(
        &self,
        frase: String,
        antes: Vec<String>,
        chats: Vec<String>,
    ) -> Option<NotaDictada> {
        use pindesk_typesafe::dictado::{self, Resultado};
        use pindesk_typesafe::vivo::{self, Contexto, Partes};
        let a = pindesk_store::cargar(&Ubicacion::Instalado {
            raiz: self.ruta().to_path_buf(),
        })
        .unwrap_or_default();
        if !a.jev.dictado || chats.is_empty() {
            return None;
        }
        let cliente = super::cliente_sin_interruptor()?;
        let quien = pindesk_typesafe::en_la_reunion::QUIEN_NO_SE.to_string();
        let f = Frase {
            ms: 0,
            quien: quien.clone(),
            dice: frase,
        };
        if !vivo::vale_la_pena(&f) {
            return None;
        }
        let antes: Vec<Frase> = antes
            .into_iter()
            .filter(|t| !t.trim().is_empty())
            .map(|dice| Frase {
                ms: 0,
                quien: quien.clone(),
                dice,
            })
            .collect();
        let ctx = Contexto {
            reunion: "",
            participantes: &[],
            agenda: &[],
            antes: &antes,
            frase: &f,
            hoy: hoy(),
            tema_anterior: None,
        };
        let partes = Partes {
            chats: &chats,
            ..Partes::default()
        };
        let (senales, _) = vivo::preguntar(&cliente, &ctx, &partes).ok()?;
        match dictado::decidir(&f, senales.dictado.as_ref(), &chats) {
            Resultado::Nota(n) => Some(NotaDictada {
                chat: n.chat,
                texto: n.texto,
            }),
            _ => None,
        }
    }
}
