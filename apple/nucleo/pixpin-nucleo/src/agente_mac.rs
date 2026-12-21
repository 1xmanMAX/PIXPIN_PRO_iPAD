//! **El agente de la pildora en el Mac** (Windows `agente_global/nucleo.rs` y
//! `app.rs`, 0.23.1, con el nucleo portable `pindesk_agente`): lo que se le
//! pide en la barra de «Agente en todas las pantallas» pasa por el agente
//! nuevo: lo comun se hace al instante y sin modelo («abre el PDF
//! Presupuesto», «crea una tarea mañana a las 9»), los nombres de archivos y
//! chats se resuelven sin erratas, y lo demas lo planea el modelo de Ajustes
//! con pocas acciones por vuelta (nunca el catalogo entero, que con
//! DeepSeek pasaba de 128).
//!
//! Lo que abre va por el protocolo de pedidos de siempre (`AppIa::pedido`,
//! el de `pindesk://`), en el hilo principal; las herramientas del asistente
//! (tareas, notas, mensajes, horario...) las hace el ejecutor del chat
//! «Asistente» (`EjecutorDelMac`).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pindesk_agente::app::{App, Archivo, Chat, Pantalla, Peticion, Seccion, Ventana};
use pindesk_agente::planificador::{
    self, Llamada, Mensaje, Modelo, Opciones, Paso, Respuesta, Rol,
};
use pindesk_agente::{Agente, Dicho, Motivo, Pildora};
use pindesk_frase::fechas::Momento;
use pindesk_ia::agente::Ejecutor;
use pindesk_ia::motor::{Motor, Seguir, Trozo};
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{Clase as ClaseDeMensaje, Cuaderno};
use pindesk_store::Ubicacion;
use serde_json::{Value, json};

use crate::Nucleo;
use crate::asistente::turno::{AjustesIa, AppIa, EjecutorDelMac};
use crate::textos::CatalogoDeTextos;

/// **La barra del agente**, vista por el agente: sus preguntas, lo que va
/// pasando y si se paro. La pone Swift.
#[uniffi::export(with_foreign)]
pub trait PildoraMac: Send + Sync {
    /// Pregunta («¿Borro el chat Prueba?») y espera el «Sí / No».
    fn confirmar(&self, pregunta: String) -> bool;
    /// Lo que va escribiendo el modelo, o lo que hace.
    fn paso(&self, texto: String);
    fn parado(&self) -> bool;
}

/// Como acabo un pedido.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FinalDelAgente {
    /// Lo que se le dice al usuario, ya en su idioma.
    pub texto: String,
    pub ok: bool,
    /// Hecho al instante, sin modelo.
    pub al_instante: bool,
}

/// **El agente** (uno por app: recuerda lo encontrado, «el segundo», y lo
/// hablado entre un pedido y otro).
#[derive(uniffi::Object)]
pub struct AgenteMac {
    nucleo: Arc<Nucleo>,
    app: Arc<dyn AppIa>,
    textos: Arc<CatalogoDeTextos>,
    memoria: Mutex<(Agente, Vec<Mensaje>)>,
}

#[uniffi::export]
impl Nucleo {
    /// **El agente de la pildora** con las manos de la app (`app`).
    pub fn agente_mac(
        self: Arc<Self>,
        app: Arc<dyn AppIa>,
        textos: Arc<CatalogoDeTextos>,
    ) -> Arc<AgenteMac> {
        Arc::new(AgenteMac {
            nucleo: self,
            app,
            textos,
            memoria: Mutex::new((Agente::default(), Vec::new())),
        })
    }
}

/// Lo que dice el agente, en el idioma de la app.
fn decir(t: &CatalogoDeTextos, d: &Dicho) -> String {
    t.con_argumentos(
        d.clave.to_string(),
        d.args
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    )
}

#[uniffi::export]
impl AgenteMac {
    /// **Un pedido** (bloquea: puede preguntar al modelo y esperar un
    /// «Sí»). `ajustes`: el motor de Ajustes; `desfase_ms`: la hora local.
    pub fn pedir(
        &self,
        pedido: String,
        ajustes: AjustesIa,
        desfase_ms: i64,
        pildora: Arc<dyn PildoraMac>,
    ) -> FinalDelAgente {
        self.pedir_con(pedido, ajustes, desfase_ms, pildora, None)
    }

    /// **Un pedido sobre la zona marcada** («Marcar zona», Windows a6992fea,
    /// Android `ZonaDeEstudio`): solo ese recorte; al modelo que ve, la
    /// imagen; al que no, lo leido en ella (`zona.leido`). Va tambien con lo
    /// que se guarde sin decirlo.
    pub fn pedir_con_zona(
        &self,
        pedido: String,
        ajustes: AjustesIa,
        desfase_ms: i64,
        pildora: Arc<dyn PildoraMac>,
        zona: ZonaMarcada,
    ) -> FinalDelAgente {
        self.pedir_con(pedido, ajustes, desfase_ms, pildora, Some(zona))
    }

    /// Olvida lo hablado (la barra se cerro).
    pub fn olvidar(&self) {
        *self.memoria.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
    }
}

/// **La zona que marco el usuario** con el recorte de la captura: el JPEG,
/// su tamano y lo que se lee en ella (Vision).
#[derive(uniffi::Record, Clone)]
pub struct ZonaMarcada {
    pub jpeg: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    pub leido: String,
}

/// **«Marca una zona»** dicho o escrito: la pildora abre el recorte en vez
/// de mandarlo al agente.
#[uniffi::export]
pub fn agente_pide_marcar_zona(pedido: String) -> bool {
    pindesk_agente::estudio::pide_marcar_zona(&pedido)
}

/// Las opciones del turno con la zona marcada (o las de siempre).
fn opciones_con_zona(zona: Option<ZonaMarcada>, ve: bool) -> Opciones {
    let Some(z) = zona else { return Opciones::default() };
    let imagen = (z.jpeg, "image/jpeg".to_string());
    if ve {
        Opciones {
            adjunto: Some(imagen),
            nota: Some(pindesk_agente::estudio::nota_de_la_zona(z.ancho, z.alto)),
            ve_imagenes: true,
            zona: true,
            ..Opciones::default()
        }
    } else {
        Opciones {
            nota: Some(pindesk_agente::estudio::nota_de_la_zona_leida(&z.leido)),
            imagen_sin_ver: Some(imagen),
            zona: true,
            ..Opciones::default()
        }
    }
}

impl AgenteMac {
    fn pedir_con(
        &self,
        pedido: String,
        ajustes: AjustesIa,
        desfase_ms: i64,
        pildora: Arc<dyn PildoraMac>,
        zona: Option<ZonaMarcada>,
    ) -> FinalDelAgente {
        let parar = Arc::new(AtomicBool::new(false));
        let (motor, sin_modelo) = match crate::asistente::turno::motor_del_turno(&ajustes, &pedido)
        {
            Ok((m, _)) => (Some(m), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let ve = motor.as_ref().is_some_and(|m| m.ve_imagenes());
        let opciones = opciones_con_zona(zona, ve);
        let modelo = motor.map(|motor| ModeloDeAjustes {
            motor,
            parar: parar.clone(),
            pildora: pildora.clone(),
        });
        let mut app = AppDelMac {
            nucleo: self.nucleo.clone(),
            app: self.app.clone(),
            textos: self.textos.clone(),
            desfase_ms,
            ejecutor: None,
            ya_confirmado: Arc::new(AtomicBool::new(false)),
        };
        let mut p = PildoraDelMac {
            de_swift: pildora,
            textos: self.textos.clone(),
            parar,
        };
        let (mut agente, mut historial) =
            std::mem::take(&mut *self.memoria.lock().unwrap_or_else(|e| e.into_inner()));
        let f = planificador::turno(
            &mut agente,
            &mut app,
            modelo.as_ref().map(|m| m as &dyn Modelo),
            &mut p,
            &mut historial,
            &pedido,
            &opciones,
        );
        *self.memoria.lock().unwrap_or_else(|e| e.into_inner()) = (agente, historial);
        let avisos: Vec<String> = f
            .avisos
            .iter()
            .map(|d| match (d.clave, sin_modelo.as_deref()) {
                ("agente-sin-modelo", Some(m)) => m.to_string(),
                _ => decir(&self.textos, d),
            })
            .collect();
        let mut partes = Vec::new();
        if !f.texto.trim().is_empty() {
            partes.push(f.texto.trim().to_string());
        }
        partes.extend(avisos);
        FinalDelAgente {
            texto: partes.join("\n"),
            ok: !matches!(f.motivo, Motivo::Error),
            al_instante: f.motivo == Motivo::Rapido,
        }
    }

}

// ---------------------------------------------------------------- el modelo

struct ModeloDeAjustes {
    motor: Arc<dyn Motor>,
    parar: Arc<AtomicBool>,
    pildora: Arc<dyn PildoraMac>,
}

fn a_ia(m: &Mensaje) -> pindesk_ia::Mensaje {
    use pindesk_ia::motor::{LlamadaCruda, Parte};
    match m.rol {
        Rol::Usuario => {
            let mut u = pindesk_ia::Mensaje::usuario(m.texto.clone());
            if let Some((bytes, mime)) = &m.adjunto {
                let parte = if mime == "application/pdf" {
                    Parte::Documento {
                        bytes: bytes.clone(),
                        mime: mime.clone(),
                    }
                } else {
                    Parte::Imagen {
                        bytes: bytes.clone(),
                        mime: mime.clone(),
                    }
                };
                u.partes.insert(0, parte);
            }
            u
        }
        Rol::Asistente => pindesk_ia::Mensaje {
            rol: pindesk_ia::Rol::Asistente,
            partes: vec![Parte::Texto(m.texto.clone())],
            llamadas: m
                .llamadas
                .iter()
                .map(|l| LlamadaCruda {
                    id: l.id.clone(),
                    nombre: l.nombre.clone(),
                    argumentos: l.argumentos.clone(),
                })
                .collect(),
            id_llamada: None,
        },
        Rol::Resultado => {
            let mut r = pindesk_ia::Mensaje::resultado(
                m.de_llamada.as_deref().unwrap_or_default(),
                m.texto.clone(),
            );
            for (bytes, mime) in &m.imagenes {
                r.partes.push(Parte::Imagen {
                    bytes: bytes.clone(),
                    mime: mime.clone(),
                });
            }
            r
        }
    }
}

impl Modelo for ModeloDeAjustes {
    fn completar(
        &self,
        sistema: &str,
        mensajes: &[Mensaje],
        herramientas: &[pindesk_agente::Herramienta],
        al_texto: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        let mut m = vec![pindesk_ia::Mensaje::sistema(sistema)];
        m.extend(mensajes.iter().map(a_ia));
        let mut p = pindesk_ia::motor::Peticion::nueva(m);
        p.herramientas = herramientas
            .iter()
            .map(|h| pindesk_ia::Herramienta {
                nombre: h.nombre.clone(),
                descripcion: h.descripcion.clone(),
                parametros: h.parametros.clone(),
            })
            .collect();
        p.max_tokens = 1024;
        p.temperatura = 0.3;
        let (parar, pildora) = (self.parar.clone(), self.pildora.clone());
        let r = self
            .motor
            .completar(&p, &mut |t| {
                if let Trozo::Texto(s) = t {
                    al_texto(s);
                }
                if parar.load(Ordering::SeqCst) || pildora.parado() {
                    Seguir::Parar
                } else {
                    Seguir::Si
                }
            })
            .map_err(|e| pindesk_ia::agente::para_el_usuario(&e))?;
        Ok(Respuesta {
            texto: r.texto,
            llamadas: r
                .llamadas
                .into_iter()
                .map(|l| Llamada {
                    id: l.id,
                    nombre: l.nombre,
                    argumentos: l.argumentos,
                })
                .collect(),
        })
    }
}

// ---------------------------------------------------------------- la pildora

struct PildoraDelMac {
    de_swift: Arc<dyn PildoraMac>,
    textos: Arc<CatalogoDeTextos>,
    parar: Arc<AtomicBool>,
}

impl Pildora for PildoraDelMac {
    fn confirmar(&mut self, pregunta: &Dicho) -> bool {
        self.de_swift.confirmar(decir(&self.textos, pregunta))
    }

    fn paso(&mut self, p: &Paso) {
        if let Paso::Texto(t) = p
            && !t.is_empty()
        {
            self.de_swift.paso(t.clone());
        }
    }

    fn parado(&self) -> bool {
        self.parar.load(Ordering::SeqCst) || self.de_swift.parado()
    }
}

// ---------------------------------------------------------------- la app

struct AppDelMac {
    nucleo: Arc<Nucleo>,
    app: Arc<dyn AppIa>,
    textos: Arc<CatalogoDeTextos>,
    desfase_ms: i64,
    ejecutor: Option<EjecutorDelMac>,
    ya_confirmado: Arc<AtomicBool>,
}

/// Las secciones de Ajustes del Mac (`SeccionAjustes` de Swift).
const SECCIONES: [&str; 8] = [
    "general",
    "captura",
    "voz",
    "asistente",
    "atajos",
    "sincro",
    "apariencia",
    "avanzado",
];

impl AppDelMac {
    fn raiz(&self) -> &Path {
        self.nucleo.ruta()
    }

    fn pedido(&self, v: Value) -> Result<String, String> {
        match self.app.pedido(v.to_string()) {
            None => Ok(String::new()),
            Some(motivo) => Err(motivo),
        }
    }

    fn herramientas(&self) -> Vec<pindesk_ia::Herramienta> {
        crate::asistente::turno::herramientas_del_turno_en("", false, false, true, false)
    }

    fn ejecutor(&mut self) -> &mut EjecutorDelMac {
        if self.ejecutor.is_none() {
            // Lo que el agente ya pregunto en la barra no se vuelve a preguntar.
            let manos: Arc<dyn AppIa> = Arc::new(ManosConPermiso {
                de_la_app: self.app.clone(),
                ya: self.ya_confirmado.clone(),
            });
            let e = EjecutorDelMac::nuevo(Vec::new(), self.desfase_ms)
                .con_app(manos)
                .con_nucleo(Some(self.nucleo.clone()))
                .en_la_nube(true);
            self.ejecutor = Some(e);
        }
        self.ejecutor.as_mut().expect("recien puesto")
    }
}

impl App for AppDelMac {
    // **Los conectores** (Windows 8e7bdec3): las herramientas encendidas
    // de los servidores MCP del usuario (`crate::conectores`).
    fn conectores(&self) -> Vec<pindesk_agente::conectores::AccionDeConector> {
        crate::conectores::acciones()
    }

    fn usar_conector(
        &mut self,
        a: &pindesk_agente::conectores::AccionDeConector,
        args: &serde_json::Value,
    ) -> Result<pindesk_agente::conectores::ResultadoMcp, pindesk_agente::conectores::ErrorMcp> {
        crate::conectores::usar(a, args)
    }

    fn ve(&self, f: &str) -> bool {
        crate::edicion::funcion_se_puede(f.to_string())
    }

    fn manejar(&self) -> bool {
        pindesk_store::cargar(&Ubicacion::Instalado {
            raiz: self.raiz().to_path_buf(),
        })
        .map(|a| a.agente.manejar)
        .unwrap_or(true)
    }

    fn archivos(&self) -> Vec<Archivo> {
        let raiz = self.raiz();
        let mut v = Vec::new();
        for f in almacen::Indice::leer(raiz).proyectos {
            if f.es_asistente() {
                continue;
            }
            let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
                continue;
            };
            let chat = self.nombre_del_chat(&f);
            for m in &c.mensajes {
                if m.en_buzon
                    || !matches!(
                        m.clase,
                        Some(
                            ClaseDeMensaje::Archivo
                                | ClaseDeMensaje::Pagina
                                | ClaseDeMensaje::Imagen
                        )
                    )
                {
                    continue;
                }
                let Some(ruta) = m
                    .ruta
                    .as_deref()
                    .filter(|r| !r.is_empty())
                    .and_then(|r| self.nucleo.resolver(&f.id, r))
                    .filter(|r| r.is_file())
                else {
                    continue;
                };
                let nombre = if m.nombre.trim().is_empty() {
                    ruta.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    m.nombre.trim().to_string()
                };
                v.push(Archivo {
                    nombre,
                    ruta: ruta.display().to_string(),
                    chat_id: f.id.clone(),
                    chat: chat.clone(),
                    mensaje: m.id.clone(),
                    cuando: m.cuando,
                });
            }
        }
        v
    }

    fn chats(&self) -> Vec<Chat> {
        almacen::Indice::leer(self.raiz())
            .proyectos
            .iter()
            .map(|f| Chat {
                id: f.id.clone(),
                nombre: self.nombre_del_chat(f),
                cuando: f.tocado,
            })
            .collect()
    }

    /// Las ventanas de PinDesk abiertas, de delante a atras, como las
    /// cuenta Swift (`crate::ventanas_del_mac`): el modo Estudio va de serie
    /// con un lector, una nota o un lienzo delante (Windows 5d7ac779).
    fn ventanas(&self) -> Vec<Ventana> {
        crate::ventanas_del_mac::para_el_agente()
    }

    /// **El texto de cada pagina** del documento (para «búscame el
    /// ejercicio 3 del tema 4»): un PDF, pagina a pagina; lo demas, lo que
    /// lee la app, como una sola pagina.
    fn paginas(&mut self, ruta: &str) -> Result<Vec<String>, String> {
        if let Some(v) = crate::ventanas_del_mac::paginas_de_pdf(ruta) {
            return Ok(v);
        }
        self.app.leer_texto(ruta.to_string(), Vec::new()).map(|t| vec![t]).map_err(|e| e.to_string())
    }

    /// Una imagen a un archivo temporal («guárdalo con la imagen»).
    fn guardar_imagen(&mut self, bytes: &[u8], mime: &str) -> Result<String, String> {
        let ext = if mime.contains("png") { "png" } else { "jpg" };
        // Solo de aqui adjunta `nota_en_chat` (`asistente::nota_en_chat`).
        let dir = crate::asistente::nota_en_chat::carpeta_de_imagenes(self.raiz());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let ruta = dir.join(format!("imagen-{}.{ext}", crate::ahora_ms()));
        std::fs::write(&ruta, bytes).map_err(|e| e.to_string())?;
        Ok(ruta.to_string_lossy().into_owned())
    }

    fn secciones(&self) -> Vec<Seccion> {
        SECCIONES
            .iter()
            .map(|id| Seccion {
                id: id.to_string(),
                titulo: self.textos.t(format!("ajustes2-sec-{id}")),
            })
            .collect()
    }

    fn esquema(&self, h: &str) -> Option<Value> {
        self.herramientas()
            .into_iter()
            .find(|x| x.nombre == h)
            .map(|x| json!({"descripcion": x.descripcion, "parametros": x.parametros}))
    }

    fn ahora(&self) -> Momento {
        Momento::de_ms_locales(crate::ahora_ms() + self.desfase_ms)
    }

    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        match p {
            Peticion::AbrirDocumento { archivo, pagina, .. } => {
                if !Path::new(&archivo.ruta).is_file() {
                    return Err(format!("«{}» ya no está en este Mac", archivo.nombre));
                }
                // Con su pagina (el modo Estudio, Windows 5d7ac779).
                self.pedido(json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": archivo.ruta, "pagina": pagina}}))
            }
            Peticion::AbrirWeb { url, .. } => {
                self.pedido(json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "web", "url": url}}))
            }
            Peticion::AbrirChat(c) => {
                self.pedido(json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": c.id}))
            }
            Peticion::AbrirPantalla(p) => {
                let cual = match p {
                    Pantalla::Chats => {
                        return self.pedido(json!({"pindesk": 1, "accion": "ventana_principal"}));
                    }
                    Pantalla::Guardados | Pantalla::Asistente => {
                        let id = almacen::Indice::leer(self.raiz())
                            .proyectos
                            .iter()
                            .find(|f| {
                                if p == Pantalla::Guardados {
                                    f.es_guardados()
                                } else {
                                    f.es_asistente()
                                }
                            })
                            .map(|f| f.id.clone());
                        return self.pedido(
                            json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": id}),
                        );
                    }
                    Pantalla::Tareas => "tareas",
                    Pantalla::Horario => "horario",
                    Pantalla::Galeria => "galeria",
                    Pantalla::Lecciones => "lecciones",
                    Pantalla::Timeline => "timeline",
                    Pantalla::Buscador => "buscar",
                    Pantalla::Sincronizar => "sincronizar",
                    Pantalla::Ajustes => "ajustes",
                    Pantalla::Grabadora => "clase",
                };
                self.pedido(json!({"pindesk": 1, "accion": "ventana", "cual": cual}))
            }
            Peticion::AbrirAjuste(s) => self.pedido(
                json!({"pindesk": 1, "accion": "ventana", "cual": "ajustes", "seccion": s.id}),
            ),
            Peticion::CerrarVentana(_) | Peticion::TraerVentana(_) => {
                Err("en el Mac el agente aún no cierra ni trae ventanas".into())
            }
            Peticion::Herramienta {
                nombre,
                args,
                confirmado,
            } => {
                let herramientas = self.herramientas();
                let cruda = pindesk_ia::motor::LlamadaCruda {
                    id: format!("agente-{nombre}"),
                    nombre: nombre.clone(),
                    argumentos: args.to_string(),
                };
                let v = pindesk_ia::herramientas::validar(&cruda, &herramientas)
                    .map_err(|e| e.to_string())?;
                self.ya_confirmado.store(confirmado, Ordering::SeqCst);
                let r = self.ejecutor().ejecutar(&v.llamada);
                self.ya_confirmado.store(false, Ordering::SeqCst);
                r
            }
        }
    }
}

impl AppDelMac {
    fn nombre_del_chat(&self, f: &almacen::Ficha) -> String {
        if f.es_guardados() {
            self.textos.t("lista-icono-mensajes".into())
        } else {
            f.nombre.clone()
        }
    }
}

/// Las manos de la app con lo ya contestado en la barra: si el agente ya
/// pregunto por esta accion (y le dijeron que si), no se pregunta otra vez.
struct ManosConPermiso {
    de_la_app: Arc<dyn AppIa>,
    ya: Arc<AtomicBool>,
}

impl AppIa for ManosConPermiso {
    fn confirmar(&self, pregunta: String) -> bool {
        self.ya.load(Ordering::SeqCst) || self.de_la_app.confirmar(pregunta)
    }
    fn pedido(&self, json: String) -> Option<String> {
        self.de_la_app.pedido(json)
    }
    fn leer_texto(
        &self,
        ruta: String,
        paginas: Vec<crate::asistente::turno::RangoPaginas>,
    ) -> Result<String, crate::ErrorNucleo> {
        self.de_la_app.leer_texto(ruta, paginas)
    }
    fn pintar_vista(&self, vista: crate::asistente::ojos::VistaParaPintar) -> Option<Vec<u8>> {
        self.de_la_app.pintar_vista(vista)
    }
    fn paginas_de_pdf(&self, ruta: String) -> Vec<crate::asistente::turno::MedidaPagina> {
        self.de_la_app.paginas_de_pdf(ruta)
    }
    fn pintar_pagina(&self, ruta: String, pagina: u32, ancho: u32) -> Option<Vec<u8>> {
        self.de_la_app.pintar_pagina(ruta, pagina, ancho)
    }
    fn palabras_de_imagen(&self, imagen: Vec<u8>) -> Vec<crate::asistente::turno::PalabraLeida> {
        self.de_la_app.palabras_de_imagen(imagen)
    }
    fn exportar(
        &self,
        ruta: String,
        formato: String,
        carpeta: String,
    ) -> Result<Vec<String>, crate::ErrorNucleo> {
        self.de_la_app.exportar(ruta, formato, carpeta)
    }
}

#[cfg(test)]
mod pruebas {

    #[test]
    fn la_zona_va_como_imagen_o_como_lo_leido() {
        let z = ZonaMarcada { jpeg: vec![1, 2], ancho: 320, alto: 200, leido: "E = mc²".into() };
        let o = opciones_con_zona(Some(z.clone()), true);
        assert!(o.zona && o.ve_imagenes && o.adjunto.is_some() && o.imagen_sin_ver.is_none());
        assert!(o.nota.unwrap().contains("320×200"));
        let o = opciones_con_zona(Some(z), false);
        assert!(o.zona && o.adjunto.is_none() && o.imagen_sin_ver.is_some());
        assert!(o.nota.unwrap().contains("E = mc²"));
        assert!(!opciones_con_zona(None, true).zona);
        assert!(agente_pide_marcar_zona("Marcar zona".into()));
    }

    use super::*;

    #[derive(Default)]
    struct Manos(Mutex<Vec<String>>);
    impl AppIa for Manos {
        fn confirmar(&self, _: String) -> bool {
            false
        }
        fn pedido(&self, json: String) -> Option<String> {
            self.0.lock().unwrap().push(json);
            None
        }
        fn leer_texto(
            &self,
            _: String,
            _: Vec<crate::asistente::turno::RangoPaginas>,
        ) -> Result<String, crate::ErrorNucleo> {
            Ok(String::new())
        }
        fn pintar_vista(&self, _: crate::asistente::ojos::VistaParaPintar) -> Option<Vec<u8>> {
            None
        }
        fn paginas_de_pdf(&self, _: String) -> Vec<crate::asistente::turno::MedidaPagina> {
            Vec::new()
        }
        fn pintar_pagina(&self, _: String, _: u32, _: u32) -> Option<Vec<u8>> {
            None
        }
        fn palabras_de_imagen(&self, _: Vec<u8>) -> Vec<crate::asistente::turno::PalabraLeida> {
            Vec::new()
        }
        fn exportar(
            &self,
            _: String,
            _: String,
            _: String,
        ) -> Result<Vec<String>, crate::ErrorNucleo> {
            Ok(Vec::new())
        }
    }

    struct Barra;
    impl PildoraMac for Barra {
        fn confirmar(&self, _: String) -> bool {
            false
        }
        fn paso(&self, _: String) {}
        fn parado(&self) -> bool {
            false
        }
    }

    #[test]
    fn abrir_las_tareas_va_al_instante_y_sin_modelo() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-agente-{}", std::process::id()));
        let n = crate::Nucleo::abrir(dir.to_string_lossy().into(), "Mac".into()).unwrap();
        let manos = Arc::new(Manos::default());
        let t = CatalogoDeTextos::nuevo("sistema".into(), "es_ES".into());
        let a = n.clone().agente_mac(manos.clone(), t);
        let ajustes = AjustesIa {
            motor: String::new(),
            pensar: None,
            documentos_a_la_nube: String::new(),
        };
        let f = a.pedir("abre las tareas".into(), ajustes, 0, Arc::new(Barra));
        assert!(f.al_instante, "{f:?}");
        let pedidos = manos.0.lock().unwrap().clone();
        assert!(
            pedidos.iter().any(|p| p.contains("\"tareas\"")),
            "{pedidos:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
