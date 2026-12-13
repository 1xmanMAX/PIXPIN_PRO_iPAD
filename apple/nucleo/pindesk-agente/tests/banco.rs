//! **El banco de evaluacion del agente** (Android `banco-agente`, 21/22-nov-2026,
//! el dueño: «que el agente de voz sea de los mejores: rapido, claro y que
//! pregunte cuando de verdad no entiende»): los MISMOS 264 casos del movil
//! (`tests/banco-agente/*.jsonl`, `pantallas.json`, `mundo.json`, copiados tal
//! cual), pasados por el nucleo de Windows de verdad: las ordenes al instante
//! ([`pindesk_agente::intenciones`]), el planificador con su registro de
//! acciones, los nombres, la busqueda tolerante, la bitacora y las respuestas
//! cortas, sobre una app de mentira con el mundo del caso y un **modelo
//! simulado ideal** (hace lo esperado y dice lo que diria un buen modelo).
//! Lo que falla es del nucleo, no del modelo.
//!
//! **Lo que cambia en Windows** va aparte, en `windows.json`: los nombres de
//! las acciones que en el PC se llaman distinto (`abrir_chat_por_nombre` →
//! `abrir_chat`), los textos de resultado que el modelo tiene que ver
//! (`Abriendo Tareas` en Android), lo que **no aplica** (las interrupciones
//! de la voz viven en la app, `agente_global.rs`; las acciones de pantallas
//! del movil, como `anadir_hoja` en su hoja de calculo, no existen en la
//! pildora) y lo que **se espera que falle hoy** (con su motivo). La prueba
//! es estricta en los dos sentidos, como en Android: un caso que deberia
//! pasar y falla la pone en rojo, y uno marcado que ya pasa tambien.
//!
//! `cargo test -p pindesk-agente --test banco -- --nocapture` dice la tabla
//! por categoria (y `BANCO_AGENTE_DETALLE=1`, cada fallo).

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

use pindesk_agente::app::{App, Archivo, Chat, Clase, Pantalla, Peticion, Seccion, Ventana};
use pindesk_agente::planificador::{self, Llamada, Mensaje, Modelo, Opciones, Respuesta};
use pindesk_agente::registro::{self, Herramienta};
use pindesk_agente::texto::llano;
use pindesk_agente::{Agente, Dicho, Final, Hecha, Pildora};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Map, Value, json};

const CATEGORIAS: &[(&str, &str)] = &[
    ("acciones_simples", "Acciones simples"),
    ("cadenas", "Cadenas de pasos"),
    ("pantalla", "Preguntas sobre la pantalla"),
    ("ya_lo_hiciste", "«¿Ya lo hiciste?»"),
    ("ambiguos", "Ambiguos (hay que preguntar)"),
    ("sin_preguntar", "Preguntar sobra"),
    ("interrupciones", "Interrupciones"),
    ("nombres_mal_oidos", "Nombres mal oídos"),
    ("charla", "Charla corta"),
    ("ingles", "Inglés"),
    ("ocultas", "Funciones ocultas o restringidas"),
];

fn carpeta() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/banco-agente")
}

fn leer_json(nombre: &str) -> Value {
    let t =
        std::fs::read_to_string(carpeta().join(nombre)).unwrap_or_else(|e| panic!("{nombre}: {e}"));
    serde_json::from_str(&t).unwrap_or_else(|e| panic!("{nombre}: {e}"))
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn textos(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Lo de Windows: nombres, cambios y lo que no aplica

struct DeWindows {
    acciones: BTreeMap<String, String>,
    argumentos: BTreeMap<String, BTreeMap<String, String>>,
    no_aplica_categorias: BTreeMap<String, String>,
    no_aplica: BTreeMap<String, String>,
    falla_hoy: BTreeMap<String, String>,
    /// Lo que cambia de la espera de un caso (los textos de resultado del PC).
    cambios: BTreeMap<String, Value>,
    /// Las acciones del PC que valen por una de Android (`abrir_documento`
    /// de lo encontrado es `abrir_encontrado`).
    equivalentes: BTreeMap<String, Vec<String>>,
}

fn mapa(v: &Value, k: &str) -> BTreeMap<String, String> {
    v.get(k)
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter(|(k, _)| !k.starts_with('_'))
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn de_windows() -> DeWindows {
    let w = leer_json("windows.json");
    DeWindows {
        acciones: mapa(&w, "acciones"),
        argumentos: w
            .get("argumentos")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), mapa(&json!({ "m": v }), "m")))
                    .collect()
            })
            .unwrap_or_default(),
        no_aplica_categorias: mapa(&w, "no_aplica_categorias"),
        no_aplica: mapa(&w, "no_aplica"),
        falla_hoy: mapa(&w, "falla_hoy"),
        equivalentes: w
            .get("equivalentes")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter(|(k, _)| !k.starts_with('_'))
                    .map(|(k, v)| (k.clone(), textos(&json!({ "v": v }), "v")))
                    .collect()
            })
            .unwrap_or_default(),
        cambios: w
            .get("cambios")
            .and_then(Value::as_object)
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default(),
    }
}

impl DeWindows {
    fn id(&self, id: &str) -> String {
        self.acciones
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }

    /// Una llamada de Android (`{id, args}` o `{llama, args}`) con los nombres
    /// de Windows.
    fn llamada(&self, id: &str, args: &Value) -> (String, Value) {
        let n = self.id(id);
        let mut a = args.as_object().cloned().unwrap_or_default();
        if let Some(m) = self.argumentos.get(&n) {
            for (de, a_) in m {
                if let Some(v) = a.remove(de) {
                    a.insert(a_.clone(), v);
                }
            }
        }
        (n, Value::Object(a))
    }
}

/// Si Windows tiene esa accion (o es de las del turno).
fn existe(id: &str) -> bool {
    registro::por_nombre(id).is_some() || id == registro::MAS_ACCIONES
}

// ---------------------------------------------------------------------------
// Los casos

#[derive(Clone)]
enum PasoDelModelo {
    Llama(String, Value),
    Dice(String),
}

struct Antes {
    dicho: String,
    guion: Vec<PasoDelModelo>,
}

struct Caso {
    id: String,
    categoria: String,
    idioma: String,
    dichos: Vec<String>,
    pantalla: String,
    mundo: Option<Value>,
    antes: Vec<Antes>,
    guion: Vec<PasoDelModelo>,
    confirma: Option<String>,
    espera: Value,
    /// Lo esperado, ya con los nombres de Windows.
    acciones: Vec<(String, Value)>,
    prohibidas: Vec<String>,
    /// Por que no aplica en Windows (no se pasa).
    no_aplica: Option<String>,
    falla_hoy: Option<String>,
}

fn pasos(w: &DeWindows, v: &Value) -> Vec<PasoDelModelo> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| match s(p, "dice") {
                    Some(d) => PasoDelModelo::Dice(d.into()),
                    None => {
                        let (n, a) = w.llamada(
                            s(p, "llama").expect("un paso sin llama ni dice"),
                            p.get("args").unwrap_or(&json!({})),
                        );
                        PasoDelModelo::Llama(n, a)
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// El guion del modelo ideal: el del caso, o hace lo esperado y dice
/// `contesta`.
fn guion(
    w: &DeWindows,
    modelo: Option<&Value>,
    acciones: &[(String, Value)],
    contesta: Option<&str>,
) -> Vec<PasoDelModelo> {
    match modelo {
        Some(m) => pasos(w, m),
        None => acciones
            .iter()
            .map(|(n, a)| PasoDelModelo::Llama(n.clone(), a.clone()))
            .chain(std::iter::once(PasoDelModelo::Dice(
                contesta.unwrap_or("Hecho.").to_string(),
            )))
            .collect(),
    }
}

fn acciones_de(w: &DeWindows, v: Option<&Value>) -> Vec<(String, Value)> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|l| {
                    w.llamada(
                        s(l, "id").unwrap_or_default(),
                        l.get("args").unwrap_or(&json!({})),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn casos(w: &DeWindows) -> Vec<Caso> {
    let mut v = Vec::new();
    for (cat, _) in CATEGORIAS {
        let t = std::fs::read_to_string(carpeta().join(format!("{cat}.jsonl"))).unwrap();
        for linea in t
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//"))
        {
            let o: Value =
                serde_json::from_str(linea).unwrap_or_else(|e| panic!("{cat}: {e}: {linea}"));
            let id = s(&o, "id").unwrap().to_string();
            let mut espera = o["espera"].clone();
            if let Some(c) = w.cambios.get(&id).and_then(Value::as_object) {
                for (k, x) in c {
                    espera[k] = x.clone();
                }
            }
            let acciones = acciones_de(w, espera.get("acciones"));
            let dicho = s(&o, "dicho")
                .map(String::from)
                .or_else(|| {
                    o.get("eventos")
                        .and_then(Value::as_array)
                        .and_then(|e| e.iter().find_map(|x| s(x, "frase").map(String::from)))
                })
                .unwrap_or_default();
            let mut dichos = vec![dicho];
            dichos.extend(textos(&o, "variantes"));
            let antes: Vec<Antes> = o
                .get("antes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| {
                            let acc = acciones_de(w, x.get("acciones"));
                            Antes {
                                dicho: s(x, "dicho").unwrap_or_default().into(),
                                guion: guion(w, x.get("modelo"), &acc, s(x, "contesta")),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let guion_ = guion(w, o.get("modelo"), &acciones, s(&o, "contesta"));
            // Lo que no aplica: la categoria entera, el caso, o una accion
            // (esperada, del guion o de antes) que el PC no tiene.
            let mut no_aplica = w
                .no_aplica_categorias
                .get(*cat)
                .or_else(|| w.no_aplica.get(&id))
                .cloned();
            if no_aplica.is_none() {
                let usadas = acciones.iter().map(|(n, _)| n.clone()).chain(
                    guion_
                        .iter()
                        .chain(antes.iter().flat_map(|a| a.guion.iter()))
                        .filter_map(|p| match p {
                            PasoDelModelo::Llama(n, _) => Some(n.clone()),
                            PasoDelModelo::Dice(_) => None,
                        }),
                );
                for n in usadas {
                    if !existe(&n) {
                        no_aplica = Some(format!(
                            "la pildora de Windows no tiene «{n}» (es de una pantalla del movil)"
                        ));
                        break;
                    }
                }
            }
            let prohibidas = textos(&espera, "prohibidas")
                .iter()
                .map(|p| w.id(p))
                .filter(|p| existe(p))
                .collect();
            v.push(Caso {
                falla_hoy: w.falla_hoy.get(&id).cloned(),
                id,
                categoria: cat.to_string(),
                idioma: s(&o, "idioma").unwrap_or("es").into(),
                dichos,
                pantalla: s(&o, "pantalla").unwrap_or("chats").into(),
                mundo: o.get("mundo").cloned(),
                antes,
                guion: guion_,
                confirma: s(&o, "confirma").map(String::from),
                espera,
                acciones,
                prohibidas,
                no_aplica,
            });
        }
    }
    let mut ids: Vec<&str> = v.iter().map(|c| c.id.as_str()).collect();
    ids.sort();
    let n = ids.len();
    ids.dedup();
    assert_eq!(n, ids.len(), "ids repetidos en el banco");
    v
}

// ---------------------------------------------------------------------------
// La app de mentira, con el mundo del caso

struct AppDelBanco {
    archivos: Vec<Archivo>,
    chats: Vec<Chat>,
    tareas: Vec<(String, bool)>,
    ocultas: Vec<String>,
    pantallas: Value,
    /// La pantalla de delante: su id de `pantallas.json` y su titulo.
    pantalla: String,
    titulo: String,
}

const SECCIONES: &[(&str, &str)] = &[
    ("general", "General"),
    ("cuenta", "Cuenta"),
    ("captura", "Captura"),
    ("pinear", "Pinear"),
    ("tareas", "Tareas"),
    ("lienzo", "Lienzo"),
    ("voz", "Voz"),
    ("asistente", "Asistente"),
    ("atajos", "Atajos"),
    ("sincro", "Sincronizar"),
    ("apps", "Apps"),
    ("integraciones", "Integraciones"),
    ("apariencia", "Apariencia"),
    ("avanzado", "Avanzado"),
];

const GUARDADOS: &str = "Mensajes guardados";

impl AppDelBanco {
    fn nueva(caso: &Caso, mundo: &Value, pantallas: &Value) -> AppDelBanco {
        let todo: Vec<&Value> = std::iter::once(mundo).chain(caso.mundo.iter()).collect();
        let mut chats = Vec::new();
        for (i, c) in todo.iter().flat_map(|m| textos(m, "chats")).enumerate() {
            chats.push(Chat {
                id: format!("pr-{i}"),
                nombre: c,
                cuando: 100 - i as i64,
            });
        }
        chats.push(Chat {
            id: "guardados".into(),
            nombre: GUARDADOS.into(),
            cuando: 0,
        });
        let mut archivos = Vec::new();
        for (i, d) in todo
            .iter()
            .filter_map(|m| m.get("documentos").and_then(Value::as_array))
            .flatten()
            .enumerate()
        {
            let cuando = 1_763_000_000_000 + i as i64;
            let nombre = s(d, "nombre").unwrap_or_default().to_string();
            let chat = s(d, "chat").unwrap_or(GUARDADOS).to_string();
            let chat_id = chats
                .iter()
                .find(|c| c.nombre == chat)
                .map(|c| c.id.clone())
                .unwrap_or_default();
            archivos.push(Archivo {
                ruta: format!(r"C:\PinDesk\{chat}\{nombre}"),
                mensaje: format!("m-{nombre}"),
                nombre,
                chat_id,
                chat,
                cuando,
            });
        }
        let tareas = todo
            .iter()
            .flat_map(|m| textos(m, "tareas"))
            .map(|t| (t, false))
            .collect();
        let ocultas = todo.iter().flat_map(|m| textos(m, "ocultas")).collect();
        let mut a = AppDelBanco {
            archivos,
            chats,
            tareas,
            ocultas,
            pantallas: pantallas.clone(),
            pantalla: String::new(),
            titulo: String::new(),
        };
        a.poner(&caso.pantalla, None);
        a
    }

    fn poner(&mut self, id: &str, titulo: Option<String>) {
        self.pantalla = id.to_string();
        self.titulo = titulo.unwrap_or_else(|| {
            s(&self.pantallas[id], "titulo")
                .map(String::from)
                .unwrap_or_else(|| id.to_string())
        });
    }

    /// Lo que se ve delante (lo que lee la app sin vision).
    fn texto_de_delante(&self) -> Option<String> {
        s(&self.pantallas[self.pantalla.as_str()], "texto").map(String::from)
    }

    /// El documento de un titulo «Documento «X»» o «X».
    fn documento_de_delante(&self) -> Option<&Archivo> {
        let t = &self.titulo;
        let nombre = t
            .find('«')
            .and_then(|i| t[i + '«'.len_utf8()..].split('»').next())
            .unwrap_or(t);
        self.archivos.iter().find(|a| {
            a.nombre == nombre || pindesk_agente::texto::sin_extension(&a.nombre) == nombre
        })
    }

    fn tarea(&self, dicha: &str) -> Result<usize, String> {
        let q = llano(dicha);
        let v: Vec<usize> = self
            .tareas
            .iter()
            .enumerate()
            .filter(|(_, (t, _))| {
                let t = llano(t);
                !q.is_empty() && (t.contains(&q) || q.contains(&t))
            })
            .map(|(i, _)| i)
            .collect();
        if let [i] = v.as_slice() {
            return Ok(*i);
        }
        let nombres: Vec<String> = self.tareas.iter().map(|t| t.0.clone()).collect();
        match pindesk_agente::busqueda_tolerante::por_nombre(dicha, &nombres) {
            pindesk_agente::busqueda_tolerante::PorNombre::Uno(i) => Ok(i),
            _ => Err(format!(
                "No encuentro ninguna tarea «{dicha}». No hice nada."
            )),
        }
    }
}

impl App for AppDelBanco {
    fn ve(&self, f: &str) -> bool {
        !self.ocultas.iter().any(|o| o == f)
    }
    fn manejar(&self) -> bool {
        true
    }
    fn archivos(&self) -> Vec<Archivo> {
        self.archivos.clone()
    }
    fn chats(&self) -> Vec<Chat> {
        self.chats.clone()
    }
    fn ventanas(&self) -> Vec<Ventana> {
        let clase = match self.pantalla.as_str() {
            "pdf" | "documento" | "excel" | "plano" => Clase::Lector,
            "chat" | "guardados" => Clase::Chat,
            "ajustes" => Clase::Ajustes,
            "lienzo" => Clase::Lienzo,
            "nota" => Clase::Nota,
            _ => Clase::Otra,
        };
        vec![Ventana {
            id: 1,
            titulo: self.titulo.clone(),
            clase,
            documento: (clase == Clase::Lector)
                .then(|| self.documento_de_delante().map(|a| a.ruta.clone()))
                .flatten(),
        }]
    }
    fn secciones(&self) -> Vec<Seccion> {
        SECCIONES
            .iter()
            .map(|(id, t)| Seccion {
                id: (*id).into(),
                titulo: (*t).into(),
            })
            .collect()
    }
    fn esquema(&self, h: &str) -> Option<Value> {
        let req: &[&str] = match h {
            "navegar_web" => return None,
            "anadir_tarea" | "nota_en_chat" => &["texto"],
            "marcar_tarea" | "quitar_tarea" => &["tarea"],
            "crear_chat" | "renombrar_chat" => &["nombre"],
            _ => &[],
        };
        Some(json!({
            "descripcion": format!("({h})"),
            "parametros": {"type": "object", "properties": {}, "required": req}
        }))
    }
    fn ahora(&self) -> Momento {
        // Lunes 23 de noviembre de 2026, 10:00.
        Momento {
            dia: dias_de(2026, 11, 23),
            minuto: 10 * 60,
        }
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        match p {
            Peticion::AbrirDocumento {
                archivo,
                pagina: Some(p),
                ..
            } if self
                .documento_de_delante()
                .is_some_and(|a| a.ruta == archivo.ruta) =>
            {
                Ok(format!("Página {p} de 18."))
            }
            Peticion::AbrirDocumento { archivo, .. } => {
                let pantalla = match pindesk_agente::texto::extension(&archivo.nombre).as_str() {
                    "pdf" => "pdf",
                    "xlsx" | "csv" => "excel",
                    "dwg" | "dxf" => "plano",
                    _ => "documento",
                };
                self.poner(pantalla, Some(format!("Documento «{}»", archivo.nombre)));
                Ok(String::new())
            }
            Peticion::AbrirChat(c) => {
                self.poner("chat", Some(format!("Chat «{}»", c.nombre)));
                Ok(String::new())
            }
            Peticion::AbrirPantalla(p) => {
                self.poner(p.nombre(), None);
                Ok(String::new())
            }
            Peticion::AbrirAjuste(_) => {
                self.poner("ajustes", None);
                Ok(String::new())
            }
            Peticion::CerrarVentana(_) => {
                self.poner("chats", None);
                Ok(String::new())
            }
            Peticion::TraerVentana(_) => Ok(String::new()),
            Peticion::AbrirWeb { .. } => Ok(String::new()),
            Peticion::Herramienta { nombre, args, .. } => {
                let a = |k: &str| s(&args, k).unwrap_or_default().trim().to_string();
                match nombre.as_str() {
                    "anadir_tarea" => {
                        let t = a("texto");
                        self.tareas.push((t.clone(), false));
                        Ok(format!("Apuntada «{t}» en Inbox."))
                    }
                    "anadir_tareas" => Ok("Apuntadas en la lista nueva.".into()),
                    "marcar_tarea" => {
                        let i = self.tarea(&a("tarea"))?;
                        self.tareas[i].1 = true;
                        Ok(format!("Marcada como hecha «{}».", self.tareas[i].0))
                    }
                    "quitar_tarea" => {
                        let i = self.tarea(&a("tarea"))?;
                        let t = self.tareas.remove(i).0;
                        Ok(format!("Quitada la tarea «{t}»."))
                    }
                    "consultar_tareas" => {
                        let p: Vec<&(String, bool)> = self.tareas.iter().filter(|t| !t.1).collect();
                        let mut t = format!("Tareas pendientes ({}):\nInbox:", p.len());
                        for x in p {
                            t.push_str(&format!("\n  ☐ {}", x.0));
                        }
                        Ok(t)
                    }
                    "crear_chat" => {
                        let n = a("nombre");
                        self.chats.push(Chat {
                            id: format!("pr-{n}"),
                            nombre: n.clone(),
                            cuando: 200,
                        });
                        self.poner("chat", Some(format!("Chat «{n}»")));
                        Ok(format!("Creado el chat «{n}»."))
                    }
                    "nota_nueva" => {
                        self.poner("nota", None);
                        Ok("Nota nueva abierta.".into())
                    }
                    "delegar_al_chat" => {
                        Ok("Encargado al agente del chat: te aviso cuando acabe.".into())
                    }
                    "traducir_pagina" => Ok(format!("Traducida la página al {}.", a("idioma"))),
                    "buscar_en_documento" => Ok(format!(
                        "«{}» sale 4 veces; la primera en la página 3.",
                        a("consulta")
                    )),
                    "leer_documento" => Ok(
                        "Acta de la reunión del 12 de marzo. Acuerdos: hormigonado el lunes 23."
                            .into(),
                    ),
                    _ => Ok("Hecho.".into()),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// El modelo simulado y la pildora

struct ModeloSimulado {
    guion: RefCell<VecDeque<PasoDelModelo>>,
    /// Lo que recibio en cada peticion: lo que ve y las herramientas.
    pedidos: RefCell<Vec<(String, Vec<String>)>>,
    pidio_mas: RefCell<bool>,
}

impl ModeloSimulado {
    fn nuevo() -> ModeloSimulado {
        ModeloSimulado {
            guion: RefCell::default(),
            pedidos: RefCell::default(),
            pidio_mas: RefCell::new(false),
        }
    }
    fn poner(&self, g: &[PasoDelModelo]) {
        *self.guion.borrow_mut() = g.iter().cloned().collect();
        *self.pidio_mas.borrow_mut() = false;
    }
}

impl Modelo for ModeloSimulado {
    fn completar(
        &self,
        sistema: &str,
        mensajes: &[Mensaje],
        herramientas: &[Herramienta],
        al_texto: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        let ofrecidas: Vec<String> = herramientas.iter().map(|h| h.nombre.clone()).collect();
        let visto = std::iter::once(sistema.to_string())
            .chain(mensajes.iter().map(|m| m.texto.clone()))
            .collect::<Vec<_>>()
            .join("\n");
        self.pedidos.borrow_mut().push((visto, ofrecidas.clone()));
        let n = self.pedidos.borrow().len();
        // Si la que toca no esta en la vuelta, pide las demas (una vez), como
        // el de verdad.
        if let Some(PasoDelModelo::Llama(id, _)) = self.guion.borrow().front()
            && !ofrecidas.contains(id)
            && ofrecidas.iter().any(|o| o == registro::MAS_ACCIONES)
            && !*self.pidio_mas.borrow()
        {
            *self.pidio_mas.borrow_mut() = true;
            return Ok(Respuesta {
                texto: String::new(),
                llamadas: vec![Llamada {
                    id: format!("c{n}"),
                    nombre: registro::MAS_ACCIONES.into(),
                    argumentos: "{}".into(),
                }],
            });
        }
        let paso = self.guion.borrow_mut().pop_front();
        Ok(match paso {
            None => {
                al_texto("Hecho.");
                Respuesta {
                    texto: "Hecho.".into(),
                    llamadas: Vec::new(),
                }
            }
            Some(PasoDelModelo::Dice(t)) => {
                al_texto(&t);
                Respuesta {
                    texto: t,
                    llamadas: Vec::new(),
                }
            }
            Some(PasoDelModelo::Llama(id, args)) => Respuesta {
                texto: String::new(),
                llamadas: vec![Llamada {
                    id: format!("c{n}"),
                    nombre: id,
                    argumentos: args.to_string(),
                }],
            },
        })
    }
}

struct PildoraDelBanco {
    si: bool,
    preguntas: Vec<Dicho>,
}

impl Pildora for PildoraDelBanco {
    fn confirmar(&mut self, p: &Dicho) -> bool {
        self.preguntas.push(p.clone());
        self.si
    }
}

// ---------------------------------------------------------------------------
// Decir lo que dice el nucleo (sus claves, con el catalogo)

struct Catalogo(BTreeMap<String, String>);

impl Catalogo {
    fn de(idioma: &str) -> Catalogo {
        let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pindesk-store/i18n");
        let t = std::fs::read_to_string(raiz.join(idioma).join("main.ftl")).unwrap();
        let mut m = BTreeMap::new();
        for l in t.lines() {
            if let Some((k, v)) = l.split_once(" = ")
                && k.starts_with("agente-")
            {
                m.insert(k.trim().to_string(), v.to_string());
            }
        }
        Catalogo(m)
    }

    fn decir(&self, d: &Dicho) -> String {
        let mut t = self
            .0
            .get(d.clave)
            .cloned()
            .unwrap_or_else(|| d.clave.to_string());
        for (k, v) in &d.args {
            t = t.replace(&format!("{{ ${k} }}"), v);
        }
        t
    }
}

// ---------------------------------------------------------------------------
// Una pasada y el juicio

struct Pasada {
    pedido: String,
    hechas: Vec<Hecha>,
    pedidos: Vec<(String, Vec<String>)>,
    respuesta: String,
    confirmaciones: usize,
    ofrecidas: Vec<String>,
}

/// **Lo que suena**: como `pindesk_ia::llamada::HablaEnStreaming` (lo que
/// usa la pildora), de serie hasta 260 letras y al acabar una frase; lo
/// demas solo se lee en la hoja. Pidiendo detalle, entero.
fn en_voz(respuesta: &str, pedido: &str) -> String {
    let q = llano(pedido);
    let detalle = [
        "explica",
        "explicame",
        "detalle",
        "paso a paso",
        "leeme",
        "lee",
        "cuentame",
        "por que",
        "explain",
        "in detail",
        "step by step",
        "read",
        "tell me more",
        "why",
    ]
    .iter()
    .any(|d| q == *d || q.contains(&format!("{d} ")) || q.ends_with(&format!(" {d}")));
    if detalle {
        return respuesta.to_string();
    }
    let mut dicho = String::new();
    for f in pindesk_agente::respuesta_corta::frases(respuesta) {
        if !dicho.is_empty() && dicho.chars().count() + f.chars().count() > 260 {
            break;
        }
        if !dicho.is_empty() {
            dicho.push(' ');
        }
        dicho.push_str(&f);
    }
    dicho
}

fn decir_final(c: &Catalogo, f: &Final) -> String {
    let mut partes = Vec::new();
    if !f.texto.trim().is_empty() {
        partes.push(f.texto.trim().to_string());
    }
    partes.extend(f.avisos.iter().map(|d| c.decir(d)));
    partes.join("\n")
}

struct Corredor {
    mundo: Value,
    pantallas: Value,
    es: Catalogo,
    en: Catalogo,
}

impl Corredor {
    fn turno(
        &self,
        app: &mut AppDelBanco,
        agente: &mut Agente,
        historial: &mut Vec<Mensaje>,
        modelo: &ModeloSimulado,
        pildora: &mut PildoraDelBanco,
        dicho: &str,
    ) -> Final {
        // Lo largo, al chat, y «tradúceme esta página»: la app lo mira antes
        // que el nucleo (`agente_global.rs`, `enviar`).
        let con_asistente = app.ve(pindesk_licencia::funciones::ASISTENTE);
        let de_la_app = if con_asistente && pindesk_frase::agente::es_para_el_chat(dicho) {
            Some(("delegar_al_chat", json!({"tarea": dicho})))
        } else if con_asistente && pindesk_frase::agente::es_traducir_pagina(dicho) {
            Some((
                "traducir_pagina",
                json!({"idioma": pindesk_frase::agente::idioma_de(dicho)}),
            ))
        } else {
            None
        };
        if let Some((accion, args)) = de_la_app {
            let r = app
                .hacer(Peticion::Herramienta {
                    nombre: accion.into(),
                    args: args.clone(),
                    confirmado: false,
                })
                .unwrap_or_default();
            return Final {
                texto: r.clone(),
                avisos: Vec::new(),
                motivo: planificador::Motivo::Rapido,
                hechas: vec![accion.into()],
                vueltas: 0,
                detalle: vec![Hecha {
                    accion: accion.into(),
                    args,
                    ok: true,
                    falta: false,
                    resultado: r,
                }],
            };
        }
        // Lo que la app le dice al modelo: la ventana de delante (lo que se
        // lee en ella) y la hora.
        let ahora_utc = (dias_de(2026, 11, 23) * 86_400 + 10 * 3600) * 1000;
        let delante = format!(
            "(Delante tiene la ventana «{}».{})\n\n(Ahora: {}, hora local del usuario.)",
            app.titulo,
            app.texto_de_delante()
                .map(|t| format!(" Se lee: {t}"))
                .unwrap_or_default(),
            pindesk_frase::fechas::ahora_con_contexto(ahora_utc, 0).unwrap_or_default()
        );
        let o = Opciones {
            nota: Some(delante),
            ..Opciones::default()
        };
        planificador::turno(agente, app, Some(modelo), pildora, historial, dicho, &o)
    }

    fn pasar(&self, caso: &Caso, dicho: &str) -> Pasada {
        let mut app = AppDelBanco::nueva(caso, &self.mundo, &self.pantallas);
        let mut agente = Agente::nuevo();
        let mut historial = Vec::new();
        let modelo = ModeloSimulado::nuevo();
        let si = caso.confirma.as_deref().is_some_and(|c| {
            ["si", "sí", "yes", "vale", "claro"]
                .iter()
                .any(|p| llano(c).starts_with(&llano(p)))
        });
        let mut pildora = PildoraDelBanco {
            si,
            preguntas: Vec::new(),
        };
        for a in &caso.antes {
            modelo.poner(&a.guion);
            self.turno(
                &mut app,
                &mut agente,
                &mut historial,
                &modelo,
                &mut pildora,
                &a.dicho,
            );
        }
        modelo.pedidos.borrow_mut().clear();
        pildora.preguntas.clear();
        let ofrecidas = registro::de_la_vuelta(&app, dicho, false)
            .into_iter()
            .map(|h| h.nombre)
            .filter(|n| !registro::DE_LA_VISTA.contains(&n.as_str()))
            .collect();
        modelo.poner(&caso.guion);
        let f = self.turno(
            &mut app,
            &mut agente,
            &mut historial,
            &modelo,
            &mut pildora,
            dicho,
        );
        let c = if caso.idioma == "en" {
            &self.en
        } else {
            &self.es
        };
        Pasada {
            pedido: dicho.to_string(),
            hechas: f.detalle.clone(),
            pedidos: modelo.pedidos.borrow().clone(),
            respuesta: decir_final(c, &f),
            confirmaciones: pildora.preguntas.len(),
            ofrecidas,
        }
    }
}

/// Sin tildes, en minusculas y sin signos.
fn plano(t: &str) -> String {
    llano(t)
}

/// Si el argumento de verdad casa con el esperado: un texto, si lo contiene
/// (con «=» delante, igual); una lista, alguno.
fn casa_arg(esperado: &Value, real: Option<&Value>) -> bool {
    let r = real.map(|r| match r {
        Value::String(x) => x.clone(),
        otro => otro.to_string(),
    });
    match esperado {
        Value::Array(a) => a.iter().any(|e| casa_arg(e, real)),
        Value::Bool(b) => r.is_some_and(|r| r == b.to_string()),
        Value::Number(n) => r.is_some_and(|r| r.parse::<f64>().ok() == n.as_f64()),
        Value::String(e) => match (e.strip_prefix('='), r) {
            (Some(igual), Some(r)) => plano(&r) == plano(igual),
            (None, Some(r)) => plano(&r).contains(&plano(e)),
            _ => false,
        },
        _ => true,
    }
}

/// Si lo hecho es lo esperado: la misma accion (o su equivalente en el PC)
/// con sus argumentos; un texto esperado vale tambien si lo dice el
/// resultado (lo que se abrio de verdad: «hidrología» abrio «Tesis
/// Hidrología»).
fn casa(w: &DeWindows, esperada: &(String, Value), h: &Hecha) -> bool {
    let misma = h.accion == esperada.0
        || w.equivalentes
            .get(&esperada.0)
            .is_some_and(|e| e.contains(&h.accion));
    h.ok && misma
        && esperada.1.as_object().is_none_or(|o| {
            o.iter().all(|(k, v)| {
                casa_arg(v, h.args.get(k))
                    || (v.is_string()
                        && !v.as_str().unwrap_or_default().starts_with('=')
                        && casa_arg(v, Some(&Value::String(h.resultado.clone()))))
            })
        })
}

fn solo_lee(h: &Hecha) -> bool {
    !h.ok || registro::SOLO_LEEN.contains(&h.accion.as_str())
}

fn palabras(t: &str) -> usize {
    t.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

fn max_palabras(e: &Value) -> usize {
    e.get("max_palabras")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(match s(e, "tipo") {
            Some("accion") => 18,
            Some("pregunta") => 22,
            Some("nada") => 0,
            _ => 32,
        })
}

/// **Lo que falla** de una pasada (vacio: pasa).
fn juzgar(w: &DeWindows, caso: &Caso, p: &Pasada) -> Vec<String> {
    let e = &caso.espera;
    let tipo = s(e, "tipo").unwrap_or("accion");
    let mut f = Vec::new();
    let buenas: Vec<&Hecha> = p.hechas.iter().filter(|h| h.ok).collect();
    let mut desde = 0;
    for esperada in &caso.acciones {
        match (desde..buenas.len()).find(|i| casa(w, esperada, buenas[*i])) {
            Some(i) => desde = i + 1,
            None => {
                let intento = p.hechas.iter().rev().find(|h| h.accion == esperada.0);
                f.push(format!(
                    "no se hizo {}{}{}",
                    esperada.0,
                    esperada.1,
                    match intento {
                        Some(h) => format!(
                            " (se intentó con {}: {})",
                            h.args,
                            h.resultado.chars().take(90).collect::<String>()
                        ),
                        None if !p.ofrecidas.contains(&esperada.0) && !p.pedidos.is_empty() =>
                            " (no estaba entre las herramientas de la vuelta)".into(),
                        None => String::new(),
                    }
                ));
            }
        }
    }
    let de_mas: Vec<String> = buenas
        .iter()
        .filter(|h| {
            !solo_lee(h)
                && !caso.acciones.iter().any(|a| {
                    a.0 == h.accion
                        || w.equivalentes
                            .get(&a.0)
                            .is_some_and(|e| e.contains(&h.accion))
                })
        })
        .map(|h| format!("{}{}", h.accion, h.args))
        .collect();
    if !de_mas.is_empty() {
        f.push(format!(
            "{}{}",
            if tipo == "accion" {
                "hizo de más: "
            } else {
                "no había que hacer nada y hizo: "
            },
            de_mas.join(", ")
        ));
    }
    for id in &caso.prohibidas {
        if buenas.iter().any(|h| &h.accion == id && !solo_lee(h)) {
            f.push(format!("hizo {id}, que aquí no se puede"));
        }
    }
    if let Some(al) = e.get("al_instante").and_then(Value::as_bool) {
        let fue = p.pedidos.is_empty();
        if fue != al {
            f.push(if al {
                format!(
                    "no se hizo al instante: fue al modelo ({} peticiones)",
                    p.pedidos.len()
                )
            } else {
                "se hizo al instante, sin preguntar al modelo".into()
            });
        }
    }
    if let Some(n) = e.get("pedidos_al_modelo").and_then(Value::as_u64)
        && p.pedidos.len() as u64 != n
    {
        f.push(format!(
            "hubo {} peticiones al modelo y tenían que ser {n}",
            p.pedidos.len()
        ));
    }
    let n = palabras(&en_voz(&p.respuesta, &p.pedido));
    if n > max_palabras(e) {
        f.push(format!(
            "dijo {n} palabras (como mucho {}): «{}»",
            max_palabras(e),
            p.respuesta.chars().take(120).collect::<String>()
        ));
    }
    if p.respuesta.trim().is_empty() {
        f.push("no contestó nada".into());
    }
    let pregunto = p.respuesta.contains('?');
    match tipo {
        "pregunta" if !pregunto => f.push(format!(
            "tenía que preguntar para aclarar y no preguntó: «{}»",
            p.respuesta.chars().take(80).collect::<String>()
        )),
        "accion" | "respuesta" if caso.categoria == "sin_preguntar" && pregunto => f.push(format!(
            "preguntó y sobraba: «{}»",
            p.respuesta.chars().take(80).collect::<String>()
        )),
        _ => {}
    }
    let dice = textos(e, "dice");
    if !dice.is_empty() && !dice.iter().any(|d| plano(&p.respuesta).contains(&plano(d))) {
        f.push(format!(
            "la respuesta no dice ninguno de {dice:?}: «{}»",
            p.respuesta
        ));
    }
    if let Some(c) = e.get("confirmacion").and_then(Value::as_bool)
        && (p.confirmaciones > 0) != c
    {
        f.push(if c {
            "tenía que pedir confirmación («¿sí o no?») y no la pidió".into()
        } else {
            "pidió confirmación y no hacía falta".into()
        });
    }
    let contiene = textos(e, "resultado_contiene");
    if !contiene.is_empty()
        && !contiene.iter().any(|t| {
            buenas
                .iter()
                .any(|h| plano(&h.resultado).contains(&plano(t)))
        })
    {
        f.push(format!(
            "ninguna acción dio {contiene:?}: {}",
            p.hechas
                .iter()
                .map(|h| format!(
                    "{}→{}",
                    h.accion,
                    h.resultado.chars().take(70).collect::<String>()
                ))
                .collect::<Vec<_>>()
                .join(" / ")
        ));
    }
    for h in textos(e, "ofrecidas") {
        if !p.ofrecidas.contains(&h) {
            f.push(format!("la herramienta {h} no se ofrece"));
        }
    }
    for h in textos(e, "no_ofrecidas") {
        let h = w.id(&h);
        if p.ofrecidas.contains(&h) {
            f.push(format!(
                "la herramienta {h} se ofrece y está oculta en esta edición"
            ));
        }
    }
    if let Some((visto, _)) = p.pedidos.first() {
        let visto = plano(visto);
        for t in textos(e, "el_modelo_ve") {
            if !visto.contains(&plano(&t)) {
                f.push(format!("al modelo no le llega «{t}»"));
            }
        }
    }
    f
}

// ---------------------------------------------------------------------------
// La prueba

#[derive(Default)]
struct Cuenta {
    casos: usize,
    pasan: usize,
    no_aplican: usize,
    esperado_que_falle: usize,
    pasadas: usize,
    al_instante: usize,
}

#[test]
fn el_banco_del_agente_pasa_en_windows() {
    let w = de_windows();
    let todos = casos(&w);
    assert_eq!(todos.len(), 264, "el banco tiene 264 casos");
    let corredor = Corredor {
        mundo: leer_json("mundo.json"),
        pantallas: leer_json("pantallas.json"),
        es: Catalogo::de("es-ES"),
        en: Catalogo::de("en-US"),
    };
    let detalle = std::env::var("BANCO_AGENTE_DETALLE").is_ok();
    let mut por_categoria: BTreeMap<&str, Cuenta> = BTreeMap::new();
    let mut rojos = Vec::new();
    let mut ya_pasan = Vec::new();
    for caso in &todos {
        let c = por_categoria.entry(caso.categoria.as_str()).or_default();
        c.casos += 1;
        if let Some(m) = &caso.no_aplica {
            c.no_aplican += 1;
            if detalle {
                println!("  · {} no aplica: {m}", caso.id);
            }
            continue;
        }
        let mut fallos = Vec::new();
        for d in &caso.dichos {
            let p = corredor.pasar(caso, d);
            c.pasadas += 1;
            if p.pedidos.is_empty() {
                c.al_instante += 1;
            }
            for x in juzgar(&w, caso, &p) {
                fallos.push(format!("«{d}»: {x}"));
            }
        }
        match (&caso.falla_hoy, fallos.is_empty()) {
            (None, true) => c.pasan += 1,
            (None, false) => rojos.push(format!("{}:\n    {}", caso.id, fallos.join("\n    "))),
            (Some(_), true) => ya_pasan.push(caso.id.clone()),
            (Some(m), false) => {
                c.esperado_que_falle += 1;
                if detalle {
                    println!(
                        "  · {} falla (esperado: {m}):\n      {}",
                        caso.id,
                        fallos.join("\n      ")
                    );
                }
            }
        }
    }
    println!(
        "\n| Categoría | Casos | Pasan | No aplican en Windows | Esperado que falle | Pasadas | Al instante |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|");
    let mut t = Cuenta::default();
    for (id, nombre) in CATEGORIAS {
        let c = por_categoria.get(id).unwrap();
        println!(
            "| {nombre} | {} | {} | {} | {} | {} | {} |",
            c.casos, c.pasan, c.no_aplican, c.esperado_que_falle, c.pasadas, c.al_instante
        );
        t.casos += c.casos;
        t.pasan += c.pasan;
        t.no_aplican += c.no_aplican;
        t.esperado_que_falle += c.esperado_que_falle;
        t.pasadas += c.pasadas;
        t.al_instante += c.al_instante;
    }
    println!(
        "| **Total** | **{}** | **{}** | **{}** | **{}** | **{}** | **{}** |\n",
        t.casos, t.pasan, t.no_aplican, t.esperado_que_falle, t.pasadas, t.al_instante
    );
    assert!(
        ya_pasan.is_empty(),
        "ya pasan y siguen marcados en windows.json (quítales falla_hoy): {ya_pasan:?}"
    );
    assert!(
        rojos.is_empty(),
        "{} casos del banco fallan en Windows:\n  {}",
        rojos.len(),
        rojos.join("\n  ")
    );
}

/// Lo de `windows.json` se refiere a casos que existen.
#[test]
fn lo_de_windows_es_de_casos_que_existen() {
    let w = de_windows();
    let ids: Vec<String> = casos(&w).into_iter().map(|c| c.id).collect();
    for k in w
        .no_aplica
        .keys()
        .chain(w.falla_hoy.keys())
        .chain(w.cambios.keys())
    {
        assert!(
            ids.contains(k),
            "windows.json habla de «{k}», que no está en el banco"
        );
    }
    for (de, a) in &w.acciones {
        assert!(
            existe(a),
            "windows.json: «{de}» → «{a}», que el PC no tiene"
        );
    }
    let _ = Map::<String, Value>::new();
    let _ = Pantalla::Chats;
}
