//! **Hacer una accion** (Android `AccionDePantalla.hacer` y `Planificador`
//! alrededor): mirar si se puede, preguntar antes lo que borra o envia,
//! resolver los nombres y pedirselo a la app. Lo mismo para la orden al
//! instante que para la que pide el modelo.

use serde_json::{Value, json};

use crate::Dicho;
use crate::app::{App, Archivo, Chat, Clase, Pantalla, Peticion, Ventana};
use crate::nombres::{self, Candidato, Eleccion};
use crate::registro::{self, Bloqueo};
use crate::texto::llano;

/// **Quien esta delante**: la pildora, que pregunta «Sí / No», ensena lo que
/// va pasando y sabe si se paro.
pub trait Pildora {
    /// Pregunta y espera. Sin respuesta, no.
    fn confirmar(&mut self, pregunta: &Dicho) -> bool;
    fn paso(&mut self, _paso: &crate::planificador::Paso) {}
    fn parado(&self) -> bool {
        false
    }
}

/// Lo ultimo encontrado (para «el segundo», «ese»).
#[derive(Debug, Clone, PartialEq)]
pub enum Hallado {
    Archivo(Archivo),
    Chat(Chat),
}

impl Hallado {
    pub fn nombre(&self) -> &str {
        match self {
            Hallado::Archivo(a) => &a.nombre,
            Hallado::Chat(c) => &c.nombre,
        }
    }
}

/// **Como acabo una accion.**
#[derive(Debug, Clone, PartialEq)]
pub struct Hecho {
    pub ok: bool,
    /// Lo que se le contesta al modelo.
    pub para_el_modelo: String,
    /// Lo que se le dice al usuario si no hay modelo de por medio (la orden
    /// al instante), y siempre en un bloqueo o un fallo.
    pub dicho: Option<Dicho>,
    /// Falta algo para hacerlo (cual de varios): se pregunta, no se sigue.
    pub falta: bool,
    /// El usuario dijo que no.
    pub no: bool,
    /// No se pudo por lo que esta apagado (se dice que encender).
    pub bloqueo: Option<Bloqueo>,
    /// Las imagenes que van con el resultado (lo mirado de cerca).
    pub imagenes: Vec<(Vec<u8>, String)>,
}

impl Hecho {
    pub(crate) fn bien(para_el_modelo: impl Into<String>, dicho: Dicho) -> Hecho {
        Hecho {
            ok: true,
            para_el_modelo: para_el_modelo.into(),
            dicho: Some(dicho),
            falta: false,
            no: false,
            bloqueo: None,
            imagenes: Vec::new(),
        }
    }

    pub(crate) fn mal(para_el_modelo: impl Into<String>, dicho: Dicho) -> Hecho {
        Hecho {
            ok: false,
            para_el_modelo: format!("ERROR: {}", para_el_modelo.into()),
            dicho: Some(dicho),
            falta: false,
            no: false,
            bloqueo: None,
            imagenes: Vec::new(),
        }
    }

    fn falta(para_el_modelo: impl Into<String>, dicho: Dicho) -> Hecho {
        Hecho {
            falta: true,
            ..Hecho::bien(para_el_modelo, dicho)
        }
    }

    /// El texto de un fallo de la app, para el usuario.
    pub(crate) fn fallo(e: &str) -> Hecho {
        Hecho::mal(e, Dicho::con("agente-no-pude", &[("motivo", e)]))
    }
}

/// El dicho de un bloqueo.
pub fn dicho_de_bloqueo(b: Bloqueo) -> Dicho {
    match b {
        Bloqueo::Funcion(f) => Dicho::con("agente-apagada-funcion", &[("funcion", f)]),
        Bloqueo::Manejar => Dicho::solo("agente-apagado-manejar"),
        Bloqueo::SinHerramienta => Dicho::solo("agente-apagada-herramienta"),
    }
}

fn texto<'a>(args: &'a Value, campo: &str) -> Option<&'a str> {
    args.get(campo)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn entero(args: &Value, campo: &str) -> Option<i64> {
    match args.get(campo)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Una lista para decirla: «1) A (chat X); 2) B».
fn numerada(nombres: &[String]) -> String {
    nombres
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{}) {n}", i + 1))
        .collect::<Vec<_>>()
        .join("; ")
}

fn de_archivo(a: &Archivo) -> String {
    if a.chat.is_empty() {
        a.nombre.clone()
    } else {
        format!("{} ({})", a.nombre, a.chat)
    }
}

/// Cuantos encontrados se dicen como mucho.
pub const ENCONTRADOS: usize = 8;

/// **El agente**: lo que recuerda entre un pedido y otro (lo encontrado).
#[derive(Debug, Default)]
pub struct Agente {
    pub hallados: Vec<Hallado>,
    /// Lo mirado (capturas y zonas), para acercar y marcar por coordenadas.
    pub vistas: crate::vista_precisa::Registro,
    /// Lo que aprovecha el modelo de este turno de cada imagen.
    pub presupuesto: crate::vista_precisa::Presupuesto,
    /// **Lo hecho en la sesion** («¿ya lo hiciste?»).
    pub bitacora: crate::bitacora::Bitacora,
    /// **El modo Estudio** (Android 0.280): lo elegido y el tema de cada
    /// documento.
    pub estudio: crate::estudio::Estudio,
    /// **Lo ultimo que contesto** (Android `LoUltimoDelAgente`), para
    /// «guárdalo» o «mándale esto a…».
    pub ultima_respuesta: Option<String>,
    /// **La ultima imagen que miro** (la zona marcada o la captura de
    /// delante, Android `LoUltimoDelAgente.imagenReciente`): va con lo
    /// guardado si se pide o, sin decirlo, si era una zona marcada.
    pub ultima_imagen: Option<ImagenVista>,
}

/// Una imagen que el agente miro: sus bytes, su tipo y si era una zona que
/// marco el usuario («Marcar zona»).
#[derive(Debug, Clone, PartialEq)]
pub struct ImagenVista {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub de_zona: bool,
}

impl ImagenVista {
    /// **Si va con lo guardado**: la pedida (`con_imagen`) o, sin decirlo,
    /// la de una zona marcada.
    pub fn va_con(&self, pedida: Option<bool>) -> bool {
        pedida.unwrap_or(self.de_zona)
    }
}

impl Agente {
    pub fn nuevo() -> Agente {
        Agente::default()
    }

    /// **Hace la accion `nombre`** con `args`.
    pub fn hacer(
        &mut self,
        app: &mut dyn App,
        pildora: &mut dyn Pildora,
        nombre: &str,
        args: &Value,
    ) -> Hecho {
        if crate::conectores::es_de_conector(nombre) {
            return usar_conector(app, pildora, nombre, args);
        }
        let Some(fila) = registro::por_nombre(nombre) else {
            return Hecho::mal(
                format!("no hay ninguna acción «{nombre}»"),
                Dicho::con("agente-no-pude", &[("motivo", nombre)]),
            );
        };
        if let Err(b) = registro::disponible(fila, app) {
            let mut h = Hecho::mal(
                match b {
                    Bloqueo::Funcion(f) => format!(
                        "«{nombre}» necesita la función «{f}», que no está en esta edición o en su plan: díselo y no lo intentes de otra forma"
                    ),
                    Bloqueo::Manejar => "el usuario apagó «Dejar que el agente maneje la app» (Ajustes › Asistente): díselo".into(),
                    Bloqueo::SinHerramienta => format!("«{nombre}» está apagado ahora en esta app"),
                },
                dicho_de_bloqueo(b),
            );
            h.bloqueo = Some(b);
            return h;
        }
        // Lo que falta antes de preguntar nada.
        if !fila.nativa
            && let Some(f) = falta_obligatorio(app, fila.nombre, args)
        {
            return Hecho::mal(
                format!("falta «{f}»: pregúntaselo al usuario"),
                Dicho::con("agente-falta-dato", &[("dato", &f)]),
            );
        }
        if let Some(clave) = fila.confirmar {
            let pregunta = pregunta(clave, args, app);
            if !pildora.confirmar(&pregunta) {
                return Hecho {
                    ok: false,
                    para_el_modelo: "El usuario dijo que no: no se hizo nada.".into(),
                    dicho: Some(Dicho::solo("agente-dijo-que-no")),
                    falta: false,
                    no: true,
                    bloqueo: None,
                    imagenes: Vec::new(),
                };
            }
        }
        match nombre {
            registro::ABRIR_DOCUMENTO => self.abrir_documento(app, args),
            registro::ABRIR_CHAT => self.abrir_chat(app, args),
            registro::ABRIR_PANTALLA => abrir_pantalla(app, texto(args, "pantalla").unwrap_or("")),
            registro::ABRIR_AJUSTE => abrir_ajuste(app, texto(args, "seccion").unwrap_or("")),
            registro::BUSCAR => self.buscar(app, args),
            registro::ABRIR_ENCONTRADO => {
                self.abrir_encontrado(app, texto(args, "cual").unwrap_or(""))
            }
            registro::CERRAR => cerrar(app, texto(args, "cual")),
            registro::VENTANAS => ventanas_abiertas(app),
            registro::IR_A_PAGINA => self.ir_a_pagina(app, args),
            registro::TEMPORIZADOR => temporizador(app, args),
            registro::ABRIR_WEB => abrir_web(app, texto(args, "sitio").unwrap_or("")),
            registro::LO_HECHO => {
                let que = if texto(args, "que") == Some("todo") {
                    crate::bitacora::Que::Todo
                } else {
                    crate::bitacora::Que::Ultimo
                };
                let t =
                    self.bitacora
                        .contestar(que, texto(args, "idioma") == Some("en"), app.ahora());
                Hecho::bien(t.clone(), Dicho::con("agente-texto", &[("texto", &t)]))
            }
            crate::estudio::navegacion::IR => self.ir_a_lo_de_estudio(app, args),
            crate::estudio::intenciones::GUARDAR => self.guardar_en_chat(app, args),
            crate::estudio::intenciones::APUNTAR => self.apuntar_en_notas(app, args),
            registro::VER_PANTALLA => self.ver_pantalla(app, args),
            registro::ACERCAR => self.acercar(app, args),
            registro::CUADRANTES => self.acercar_cuadrantes(app, args),
            registro::MARCAR => self.marcar_en_imagen(app, args),
            _ => {
                let r = app.hacer(Peticion::Herramienta {
                    nombre: nombre.to_string(),
                    args: args.clone(),
                    confirmado: fila.confirmar.is_some(),
                });
                match r {
                    Ok(t) => Hecho::bien(t.clone(), Dicho::con("agente-texto", &[("texto", &t)])),
                    Err(e) => Hecho::fallo(&e),
                }
            }
        }
    }

    fn abrir(app: &mut dyn App, a: Archivo, pagina: Option<u32>, buscar: Option<String>) -> Hecho {
        let nombre = a.nombre.clone();
        let visto = de_archivo(&a);
        match app.hacer(Peticion::AbrirDocumento {
            archivo: a,
            pagina,
            buscar,
        }) {
            Ok(t) => Hecho::bien(
                format!("Abierto «{visto}». {t}"),
                Dicho::con("agente-abriendo", &[("nombre", &nombre)]),
            ),
            Err(e) => Hecho::fallo(&e),
        }
    }

    fn abrir_chat_de_verdad(app: &mut dyn App, c: Chat) -> Hecho {
        let nombre = c.nombre.clone();
        match app.hacer(Peticion::AbrirChat(c)) {
            Ok(_) => Hecho::bien(
                format!("Abierto el chat «{nombre}»."),
                Dicho::con("agente-abriendo-chat", &[("nombre", &nombre)]),
            ),
            Err(e) => Hecho::fallo(&e),
        }
    }

    fn abrir_documento(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let nombre = texto(args, "nombre").unwrap_or("");
        let dicho = match texto(args, "tipo") {
            Some(t) if !llano(nombre).contains(t) => format!("{t} {nombre}"),
            _ => nombre.to_string(),
        };
        let pagina = entero(args, "pagina")
            .and_then(|p| u32::try_from(p).ok())
            .filter(|p| *p >= 1);
        let buscar = texto(args, "buscar").map(String::from);
        if llano(&dicho).is_empty() {
            return Hecho::mal(
                "falta el nombre del archivo: pregúntaselo",
                Dicho::con("agente-falta-dato", &[("dato", "nombre")]),
            );
        }
        // «Ábrelo», «el segundo»: de lo encontrado.
        if !self.hallados.is_empty() && nombres::ordinal(&dicho, self.hallados.len()).is_some() {
            return self.abrir_encontrado(app, &dicho);
        }
        let archivos = app.archivos();
        let c: Vec<Candidato> = archivos
            .iter()
            .map(|a| Candidato {
                nombre: &a.nombre,
                contexto: &a.chat,
                tipo: a.tipo(),
                cuando: a.cuando,
            })
            .collect();
        match nombres::elegir(&dicho, &c) {
            Eleccion::Uno(i) => Agente::abrir(app, archivos[i].clone(), pagina, buscar),
            Eleccion::Varios(v) => {
                let hallados: Vec<Archivo> = v
                    .iter()
                    .take(ENCONTRADOS)
                    .map(|i| archivos[*i].clone())
                    .collect();
                self.varios_archivos(hallados)
            }
            // **Buscar entendiendo** (Android 0.241): «el paper de dipsik»
            // es «DeepSeek-R1.pdf».
            Eleccion::Ninguno => self
                .tolerante(app, &dicho, &archivos, &[], true, pagina, buscar)
                .unwrap_or_else(|| {
                    Hecho::mal(
                        format!(
                            "no hay ningún archivo en los chats que se llame o trate de «{nombre}»; díselo y pregúntale el nombre (no inventes una ruta)"
                        ),
                        Dicho::con("agente-no-encuentro-archivo", &[("nombre", nombre)]),
                    )
                }),
        }
    }

    /// **La busqueda tolerante** (Android `BuscarEnChatsDelAgente`, 0.241)
    /// cuando lo de siempre no encontro nada: por como suena y sin relleno.
    /// Con `abrir`, lo claro se abre diciendo lo entendido; lo dudoso se
    /// ofrece («¿Quisiste decir…?», y «el segundo» lo abre); sin nada
    /// parecido, lo ultimo de ese tipo y de ese sitio. `None`: ni eso.
    #[allow(clippy::too_many_arguments)]
    fn tolerante(
        &mut self,
        app: &mut dyn App,
        consulta: &str,
        archivos: &[Archivo],
        chats: &[Chat],
        abrir: bool,
        pagina: Option<u32>,
        buscar: Option<String>,
    ) -> Option<Hecho> {
        use crate::busqueda_tolerante::{self as bt, Doc, Veredicto};
        let mut docs: Vec<Doc> = archivos
            .iter()
            .enumerate()
            .map(|(i, a)| {
                Doc::archivo(
                    &format!("a{i}"),
                    crate::texto::sin_extension(&a.nombre),
                    &a.nombre,
                    &a.chat,
                    a.cuando,
                )
            })
            .collect();
        docs.extend(chats.iter().enumerate().map(|(i, c)| Doc {
            id: format!("c{i}"),
            nombre: c.nombre.clone(),
            cuando: c.cuando,
            abrible: true,
            ..Doc::default()
        }));
        let hallado = |d: &Doc| -> Option<Hallado> {
            let (k, n) = d.id.split_at(1);
            let i: usize = n.parse().ok()?;
            match k {
                "a" => archivos.get(i).cloned().map(Hallado::Archivo),
                _ => chats.get(i).cloned().map(Hallado::Chat),
            }
        };
        let visto = |h: &Hallado| match h {
            Hallado::Archivo(a) => de_archivo(a),
            Hallado::Chat(c) => format!("chat «{}»", c.nombre),
        };
        let donde = |h: &Hallado| match h {
            Hallado::Archivo(a) if !a.chat.is_empty() => a.chat.clone(),
            Hallado::Archivo(a) => a.tipo().to_string(),
            Hallado::Chat(_) => "chat".to_string(),
        };
        let ofrecer = |s: &mut Agente, l: Vec<Hallado>| -> String {
            let nombres: Vec<String> = l.iter().map(visto).collect();
            s.hallados = l;
            numerada(&nombres)
        };
        match bt::decidir(consulta, &docs) {
            Veredicto::Exacto(c) => {
                let l: Vec<Hallado> = c.iter().filter_map(|k| hallado(&k.doc)).collect();
                if l.len() == 1 && abrir {
                    let h = l.into_iter().next()?;
                    self.hallados = vec![h.clone()];
                    return Some(self.abrir_hallado(app, h, pagina, buscar, None));
                }
                let lista = ofrecer(self, l);
                Some(Hecho::falta(
                    format!(
                        "Hay varios que encajan: {lista}. Pregúntale cuál (luego abrir_encontrado)."
                    ),
                    Dicho::con("agente-varios", &[("lista", &lista)]),
                ))
            }
            Veredicto::Claro { candidato, oido } => {
                let h = hallado(&candidato.doc)?;
                self.hallados = vec![h.clone()];
                // Si lo oido ya es el nombre, sin «Entendi…».
                let o = crate::fonetico::compacto(&oido);
                let mismo = !o.is_empty() && crate::fonetico::compacto(h.nombre()).contains(&o);
                if abrir {
                    let oido = (!mismo).then_some(oido);
                    return Some(self.abrir_hallado(app, h, pagina, buscar, oido.as_deref()));
                }
                let (n, d) = (h.nombre().to_string(), donde(&h));
                Some(Hecho::bien(
                    format!(
                        "Lo más parecido a «{oido}»: {} (no está escrito igual; ofrécelo, y abrir_encontrado lo abre).",
                        visto(&h)
                    ),
                    Dicho::con(
                        "agente-entendi-lo-abro",
                        &[("oido", &oido), ("nombre", &n), ("donde", &d)],
                    ),
                ))
            }
            Veredicto::Opciones { candidatos, oido } => {
                let l: Vec<Hallado> = candidatos.iter().filter_map(|k| hallado(&k.doc)).collect();
                if l.is_empty() {
                    return None;
                }
                let lista = ofrecer(self, l);
                Some(Hecho::falta(
                    format!(
                        "Sin coincidencia exacta para «{oido}». Lo más parecido: {lista}. Ofréceselo («¿Quisiste decir…?») y que elija; luego abrir_encontrado. No digas solo que no está."
                    ),
                    Dicho::con(
                        "agente-quisiste-decir",
                        &[("oido", &oido), ("lista", &lista)],
                    ),
                ))
            }
            Veredicto::Nada { recientes, oido } => {
                // Lo ultimo «de ese tipo y de ese sitio»: sin decir ni tipo ni
                // sitio, lo ultimo de todo no ayuda y se dice que no esta.
                let p = bt::pistas(consulta);
                let l: Vec<Hallado> = recientes.iter().filter_map(hallado).collect();
                if l.is_empty() || (p.tipo.is_none() && !p.en_guardados) {
                    return None;
                }
                let lista = ofrecer(self, l);
                Some(Hecho::falta(
                    format!(
                        "Nada se parece a «{oido}». Lo último que hay: {lista}. Pregúntale si es alguno (abrir_encontrado)."
                    ),
                    Dicho::con("agente-nada-pero", &[("oido", &oido), ("lista", &lista)]),
                ))
            }
        }
    }

    /// Abre lo hallado; con `oido`, lo dice («Entendi "dipsik": abro…»).
    fn abrir_hallado(
        &mut self,
        app: &mut dyn App,
        h: Hallado,
        pagina: Option<u32>,
        buscar: Option<String>,
        oido: Option<&str>,
    ) -> Hecho {
        let donde = match &h {
            Hallado::Archivo(a) if !a.chat.is_empty() => a.chat.clone(),
            Hallado::Archivo(a) => a.tipo().to_string(),
            Hallado::Chat(_) => "chat".to_string(),
        };
        let nombre = h.nombre().to_string();
        let mut hecho = match h {
            Hallado::Archivo(a) => Agente::abrir(app, a, pagina, buscar),
            Hallado::Chat(c) => Agente::abrir_chat_de_verdad(app, c),
        };
        if let Some(o) = oido
            && hecho.ok
        {
            hecho.para_el_modelo = format!("{} (lo oído fue «{o}»)", hecho.para_el_modelo);
            hecho.dicho = Some(Dicho::con(
                "agente-entendi-abro",
                &[("oido", o), ("nombre", &nombre), ("donde", &donde)],
            ));
        }
        hecho
    }

    fn varios_archivos(&mut self, hallados: Vec<Archivo>) -> Hecho {
        let nombres: Vec<String> = hallados.iter().map(de_archivo).collect();
        let lista = numerada(&nombres);
        self.hallados = hallados.into_iter().map(Hallado::Archivo).collect();
        Hecho::falta(
            format!(
                "Hay {} que encajan: {lista}. No abras nada todavía: pregúntale cuál (luego abrir_encontrado).",
                nombres.len()
            ),
            Dicho::con("agente-varios", &[("lista", &lista)]),
        )
    }

    fn abrir_chat(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let nombre = texto(args, "nombre").unwrap_or("");
        if !self.hallados.is_empty() && nombres::ordinal(nombre, self.hallados.len()).is_some() {
            return self.abrir_encontrado(app, nombre);
        }
        let chats = app.chats();
        match elegir_chat(nombre, &chats) {
            Eleccion::Uno(i) => Agente::abrir_chat_de_verdad(app, chats[i].clone()),
            Eleccion::Varios(v) => {
                let hallados: Vec<Chat> = v
                    .iter()
                    .take(ENCONTRADOS)
                    .map(|i| chats[*i].clone())
                    .collect();
                let lista = numerada(
                    &hallados
                        .iter()
                        .map(|c| c.nombre.clone())
                        .collect::<Vec<_>>(),
                );
                self.hallados = hallados.into_iter().map(Hallado::Chat).collect();
                Hecho::falta(
                    format!("Hay varios chats que encajan: {lista}. Pregúntale cuál."),
                    Dicho::con("agente-varios", &[("lista", &lista)]),
                )
            }
            Eleccion::Ninguno => Hecho::mal(
                format!("no hay ningún chat «{nombre}»; díselo"),
                Dicho::con("agente-no-encuentro-chat", &[("nombre", nombre)]),
            ),
        }
    }

    fn buscar(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let consulta = texto(args, "consulta").unwrap_or("");
        let q = match texto(args, "tipo") {
            Some(t) => format!("{t} {consulta}"),
            None => consulta.to_string(),
        };
        if llano(&q).is_empty() {
            return Hecho::mal(
                "falta qué buscar",
                Dicho::con("agente-falta-dato", &[("dato", "consulta")]),
            );
        }
        let archivos = app.archivos();
        let chats = app.chats();
        let mut puntos: Vec<(f64, i64, Hallado)> = Vec::new();
        for a in &archivos {
            let p = nombres::puntuar(
                &q,
                &Candidato {
                    nombre: &a.nombre,
                    contexto: &a.chat,
                    tipo: a.tipo(),
                    cuando: a.cuando,
                },
            );
            if p >= nombres::MINIMO {
                puntos.push((p, a.cuando, Hallado::Archivo(a.clone())));
            }
        }
        for c in &chats {
            let p = nombres::puntuar(
                &q,
                &Candidato {
                    nombre: &c.nombre,
                    contexto: "",
                    tipo: "",
                    cuando: c.cuando,
                },
            );
            if p >= nombres::MINIMO {
                puntos.push((p, c.cuando, Hallado::Chat(c.clone())));
            }
        }
        puntos.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        puntos.truncate(ENCONTRADOS);
        // **Buscar entendiendo** (Android 0.241): «el paper de dipsik en
        // guardados» no esta escrito asi en ningun sitio.
        if puntos.is_empty()
            && let Some(h) = self.tolerante(app, &q, &archivos, &chats, false, None, None)
        {
            return h;
        }
        if puntos.is_empty() {
            return Hecho::bien(
                format!(
                    "No hay nada que se llame «{consulta}» en los archivos ni en los chats (busca dentro del texto con buscar_en_mis_cosas si hace falta)."
                ),
                Dicho::con("agente-nada-encontrado", &[("consulta", consulta)]),
            );
        }
        self.hallados = puntos.into_iter().map(|(_, _, h)| h).collect();
        let nombres: Vec<String> = self
            .hallados
            .iter()
            .map(|h| match h {
                Hallado::Archivo(a) => de_archivo(a),
                Hallado::Chat(c) => format!("chat «{}»", c.nombre),
            })
            .collect();
        let lista = numerada(&nombres);
        Hecho::bien(
            format!("Encontrado: {lista}. (Para abrir uno: abrir_encontrado.)"),
            Dicho::con(
                "agente-encontrados",
                &[("cuantos", &nombres.len().to_string()), ("lista", &lista)],
            ),
        )
    }

    fn abrir_encontrado(&mut self, app: &mut dyn App, cual: &str) -> Hecho {
        if self.hallados.is_empty() {
            return Hecho::mal(
                "no hay nada encontrado ahora: busca primero",
                Dicho::solo("agente-nada-hallado"),
            );
        }
        let i = match nombres::ordinal(cual, self.hallados.len()) {
            Some(Ok(i)) => i,
            Some(Err(n)) => {
                return Hecho::mal(
                    format!("solo hay {n}"),
                    Dicho::con("agente-fuera-de-rango", &[("cuantos", &n.to_string())]),
                );
            }
            None => {
                let c: Vec<Candidato> = self
                    .hallados
                    .iter()
                    .map(|h| match h {
                        Hallado::Archivo(a) => Candidato {
                            nombre: &a.nombre,
                            contexto: &a.chat,
                            tipo: a.tipo(),
                            cuando: a.cuando,
                        },
                        Hallado::Chat(c) => Candidato {
                            nombre: &c.nombre,
                            contexto: "",
                            tipo: "",
                            cuando: c.cuando,
                        },
                    })
                    .collect();
                match nombres::elegir(cual, &c) {
                    Eleccion::Uno(i) => i,
                    _ => {
                        let lista = numerada(
                            &self
                                .hallados
                                .iter()
                                .map(|h| h.nombre().to_string())
                                .collect::<Vec<_>>(),
                        );
                        return Hecho::falta(
                            format!("No sé cuál de estos: {lista}. Pregúntale."),
                            Dicho::con("agente-varios", &[("lista", &lista)]),
                        );
                    }
                }
            }
        };
        match self.hallados[i].clone() {
            Hallado::Archivo(a) => Agente::abrir(app, a, None, None),
            Hallado::Chat(c) => Agente::abrir_chat_de_verdad(app, c),
        }
    }

    fn ir_a_pagina(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let pagina = entero(args, "pagina")
            .and_then(|p| u32::try_from(p).ok())
            .filter(|p| *p >= 1);
        let buscar = texto(args, "buscar").map(String::from);
        if pagina.is_none() && buscar.is_none() {
            return Hecho::mal(
                "falta la página o el texto",
                Dicho::con("agente-falta-dato", &[("dato", "pagina")]),
            );
        }
        if let Some(d) = texto(args, "documento") {
            let mut a = args.clone();
            a["nombre"] = json!(d);
            return self.abrir_documento(app, &a);
        }
        let Some(a) = documento_de_delante(app) else {
            return Hecho::mal(
                "no hay ningún documento abierto en el lector: pregúntale cuál",
                Dicho::solo("agente-sin-lector"),
            );
        };
        Agente::abrir(app, a, pagina, buscar)
    }

    /// **«Búscame el ejercicio 3 del tema 4»** (Android
    /// `NavegacionDeEstudio`): en el documento de delante, por su texto
    /// pagina a pagina, y lleva el lector alli.
    fn ir_a_lo_de_estudio(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        use crate::estudio::navegacion::{Referencia, buscar, entender};
        let Some(que) = texto(args, "que") else {
            return Hecho::mal(
                "falta qué buscar",
                Dicho::con("agente-falta-dato", &[("dato", "que")]),
            );
        };
        let Some(a) = documento_de_delante(app) else {
            return Hecho::mal(
                "no hay ningún documento abierto en el lector: pregúntale cuál",
                Dicho::solo("agente-sin-lector"),
            );
        };
        let r = entender(que)
            .or_else(|| entender(&format!("busca {que}")))
            .unwrap_or(Referencia {
                concepto: Some(que.to_string()),
                ..Default::default()
            });
        let paginas = match app.paginas(&a.ruta) {
            Ok(p) => p,
            Err(e) => return Hecho::fallo(&e),
        };
        let Some(h) = buscar(&paginas, &r) else {
            let t = format!(
                "No encontré «{}» en este documento. Si quieres, lo busco en sus otros documentos con buscar_en_mis_cosas.",
                r.dicha()
            );
            return Hecho::mal(t.clone(), Dicho::con("agente-texto", &[("texto", &t)]));
        };
        let mut abierto = Agente::abrir(app, a, Some(h.pagina as u32 + 1), None);
        if abierto.ok {
            let mut dicha = r.dicha();
            if let Some(p) = dicha.get(..1) {
                dicha = p.to_uppercase() + &dicha[1..];
            }
            let mut t = format!("{dicha}: página {}.", h.pagina + 1);
            if !h.renglon.is_empty() {
                let r: String = h.renglon.chars().take(90).collect();
                t.push_str(&format!(" Dice: «{r}»."));
            }
            if !h.en_su_contenedor
                && let (Some(c), Some(n)) = (r.contenedor, &r.numero_contenedor)
            {
                t.push_str(&format!(
                    " (No lo vi dentro del {c} {n}: es lo más parecido.)"
                ));
            }
            abierto.para_el_modelo = t.clone();
            abierto.dicho = Some(Dicho::con("agente-texto", &[("texto", &t)]));
        }
        abierto
    }

    /// **La imagen que va con lo guardado** (si la hay y toca, ver
    /// [`ImagenVista::va_con`]), ya en un archivo de la app: su ruta.
    fn imagen_para_guardar(&self, app: &mut dyn App, args: &Value) -> Option<String> {
        let i = self.ultima_imagen.as_ref()?;
        if !i.va_con(si_no(args, "con_imagen")) {
            return None;
        }
        // Si no se pudo dejar, se guarda sin ella.
        app.guardar_imagen(&i.bytes, &i.mime).ok()
    }

    /// Lo que se guarda: el texto dado o lo ultimo que contesto.
    fn que_guardar(&self, args: &Value) -> Option<String> {
        texto(args, "texto")
            .map(str::to_string)
            .or_else(|| self.ultima_respuesta.clone())
            .filter(|t| !t.trim().is_empty())
    }

    /// **`guardar_en_chat`** (Android `AccionesDeEstudiar.GUARDAR`): lo
    /// explicado a «Mensajes guardados», al chat abierto o al que diga, con
    /// `nota_en_chat` de siempre.
    fn guardar_en_chat(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        use crate::estudio::intenciones::{chat_dicho, es_este, es_guardados};
        let Some(mut t) = self.que_guardar(args) else {
            return Hecho::falta(
                "falta qué guardo: aún no contestaste nada que guardar; pregúntale qué",
                Dicho::con("agente-falta-dato", &[("dato", "texto")]),
            );
        };
        if let Some(titulo) = texto(args, "titulo") {
            t = format!("**{titulo}**\n\n{t}");
        }
        let dicho = texto(args, "chat").unwrap_or("");
        let n = llano(dicho);
        let n = chat_dicho(&n);
        let chat = if es_guardados(n) {
            Some(GUARDADOS.to_string())
        } else if es_este(n) {
            None
        } else {
            let chats = app.chats();
            match elegir_chat(dicho, &chats) {
                Eleccion::Uno(i) => Some(chats[i].nombre.clone()),
                Eleccion::Varios(v) => {
                    let nombres: Vec<String> =
                        v.iter().take(4).map(|&i| chats[i].nombre.clone()).collect();
                    return Hecho::falta(
                        format!(
                            "hay varios chats así: {}; pregúntale cuál",
                            nombres.join(", ")
                        ),
                        Dicho::con("agente-no-encuentro-chat", &[("nombre", dicho)]),
                    );
                }
                Eleccion::Ninguno => {
                    return Hecho::mal(
                        format!("no hay ningún chat «{dicho}»"),
                        Dicho::con("agente-no-encuentro-chat", &[("nombre", dicho)]),
                    );
                }
            }
        };
        // A un chat compartido se pregunta antes (lo veran sus personas,
        // Android `agente_preg_mandar_compartido`): lo hace la app, que
        // sabe cuales lo son.
        let mut a = json!({ "texto": t, "preguntar_si_compartido": true });
        if let Some(c) = chat {
            a["chat"] = json!(c);
        }
        if let Some(ruta) = self.imagen_para_guardar(app, args) {
            a["imagenes"] = json!([ruta]);
        }
        nota_en_chat(app, a)
    }

    /// **`apuntar_en_notas`** (Android `AccionesDeEstudiar.APUNTAR`): al chat
    /// de esa asignatura si lo hay; si no, al chat «Asignaturas» con su
    /// nombre delante.
    fn apuntar_en_notas(&mut self, app: &mut dyn App, args: &Value) -> Hecho {
        let Some(asignatura) = texto(args, "asignatura") else {
            return Hecho::falta(
                "falta la asignatura: pregúntasela",
                Dicho::con("agente-falta-dato", &[("dato", "asignatura")]),
            );
        };
        let Some(t) = self.que_guardar(args) else {
            return Hecho::falta(
                "falta qué apunto: aún no contestaste nada; pregúntale qué",
                Dicho::con("agente-falta-dato", &[("dato", "texto")]),
            );
        };
        let chats = app.chats();
        let (chat, t) = match elegir_chat(asignatura, &chats) {
            Eleccion::Uno(i) if llano(&chats[i].nombre) != llano(ASIGNATURAS) => {
                (chats[i].nombre.clone(), t)
            }
            _ => match chats
                .iter()
                .find(|c| llano(&c.nombre) == llano(ASIGNATURAS))
            {
                Some(c) => (c.nombre.clone(), format!("**{asignatura}** · {t}")),
                None => {
                    return Hecho::mal(
                        format!(
                            "no hay ningún chat «{asignatura}» ni el de «{ASIGNATURAS}»: pregúntale dónde lo apunto"
                        ),
                        Dicho::con("agente-no-encuentro-chat", &[("nombre", asignatura)]),
                    );
                }
            },
        };
        let mut a = json!({ "texto": t, "chat": chat, "preguntar_si_compartido": true });
        if let Some(ruta) = self.imagen_para_guardar(app, args) {
            a["imagenes"] = json!([ruta]);
        }
        nota_en_chat(app, a)
    }
}

/// Un si/no de los argumentos (`true`, «sí», `"false"`…).
fn si_no(args: &Value, k: &str) -> Option<bool> {
    match args.get(k)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match llano(s).as_str() {
            "true" | "si" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// **«Abre ChatGPT»** (Android `ee125307`): el asistente web por su nombre
/// o la direccion dicha, en el navegador de la app.
fn abrir_web(app: &mut dyn App, sitio: &str) -> Hecho {
    use pindesk_frase::asistentes_web as w;
    let (url, nombre) = match w::nombrado(sitio) {
        Some(a) => (a.url.to_string(), a.nombre.to_string()),
        None => match w::direccion(sitio) {
            Some(u) => {
                let nombre = w::de_la_direccion(&u).map(|a| a.nombre.to_string());
                let nombre = nombre.unwrap_or_else(|| {
                    u.split_once("://")
                        .map(|(_, r)| r.split('/').next().unwrap_or(r).to_string())
                        .unwrap_or_else(|| u.clone())
                });
                (u, nombre)
            }
            None => {
                return Hecho::falta(
                    format!("no sé qué web es «{sitio}»: pregúntale la dirección"),
                    Dicho::con("agente-falta-dato", &[("dato", "sitio")]),
                );
            }
        },
    };
    match app.hacer(Peticion::AbrirWeb {
        url: url.clone(),
        nombre: nombre.clone(),
    }) {
        Ok(_) => Hecho::bien(
            format!("Abierta {url} en el navegador."),
            Dicho::con("agente-abriendo-web", &[("nombre", &nombre)]),
        ),
        Err(e) => Hecho::fallo(&e),
    }
}

/// Como se llama «Mensajes guardados» para `nota_en_chat`.
const GUARDADOS: &str = "Mensajes guardados";
/// El chat de las asignaturas (`pindesk_proyecto::asignatura::NOMBRE_CHAT`).
const ASIGNATURAS: &str = "Asignaturas";

/// `nota_en_chat` del asistente de siempre.
fn nota_en_chat(app: &mut dyn App, args: Value) -> Hecho {
    match app.hacer(Peticion::Herramienta {
        nombre: "nota_en_chat".into(),
        args,
        confirmado: false,
    }) {
        Ok(t) => Hecho::bien(t.clone(), Dicho::con("agente-texto", &[("texto", &t)])),
        Err(e) => Hecho::fallo(&e),
    }
}

/// **El documento del lector de delante**, como archivo de un chat si lo
/// es.
fn documento_de_delante(app: &dyn App) -> Option<Archivo> {
    let ruta = app
        .ventanas()
        .into_iter()
        .find(|v| v.clase == Clase::Lector)
        .and_then(|v| v.documento)?;
    Some(
        app.archivos()
            .into_iter()
            .find(|a| a.ruta == ruta)
            .unwrap_or_else(|| Archivo {
                nombre: ruta.rsplit(['\\', '/']).next().unwrap_or(&ruta).to_string(),
                ruta: ruta.clone(),
                chat_id: String::new(),
                chat: String::new(),
                mensaje: String::new(),
                cuando: 0,
            }),
    )
}

/// La funcion del catalogo de una seccion de Ajustes que es de una (la
/// cuenta, las tareas…), o `None`.
pub fn funcion_de_seccion(id: &str) -> Option<&'static str> {
    use pindesk_licencia::funciones as f;
    match id {
        "cuenta" => Some(f::CUENTA),
        "tareas" => Some(f::TAREAS),
        "sincro" => Some(f::SINCRONIZAR),
        "lienzo" => Some(f::LIENZO),
        _ => None,
    }
}

/// Un chat por su nombre («guardados» tambien).
pub fn elegir_chat(nombre: &str, chats: &[Chat]) -> Eleccion {
    let c: Vec<Candidato> = chats
        .iter()
        .map(|c| Candidato {
            nombre: &c.nombre,
            contexto: "",
            tipo: "",
            cuando: c.cuando,
        })
        .collect();
    nombres::elegir(nombre, &c)
}

/// La pantalla que dice `dicho` (su nombre o como se dice).
pub fn pantalla_dicha(dicho: &str) -> Option<Pantalla> {
    let q = llano(dicho);
    let q = q
        .strip_prefix("la ")
        .or_else(|| q.strip_prefix("el "))
        .or_else(|| q.strip_prefix("los "))
        .or_else(|| q.strip_prefix("las "))
        .or_else(|| q.strip_prefix("the "))
        .unwrap_or(&q);
    Pantalla::de(q).or_else(|| {
        Pantalla::TODAS
            .into_iter()
            .find(|p| p.dichos().contains(&q))
    })
}

fn abrir_pantalla(app: &mut dyn App, dicho: &str) -> Hecho {
    let Some(p) = pantalla_dicha(dicho) else {
        return Hecho::mal(
            format!("no hay ninguna pantalla «{dicho}»"),
            Dicho::con("agente-no-encuentro-pantalla", &[("nombre", dicho)]),
        );
    };
    if let Some(f) = p.funcion()
        && !app.ve(f)
    {
        let mut h = Hecho::mal(
            format!(
                "«{}» necesita la función «{f}», que no está en esta edición",
                p.nombre()
            ),
            dicho_de_bloqueo(Bloqueo::Funcion(f)),
        );
        h.bloqueo = Some(Bloqueo::Funcion(f));
        return h;
    }
    match app.hacer(Peticion::AbrirPantalla(p)) {
        Ok(_) => Hecho::bien(
            format!("Abierta la pantalla {}.", p.nombre()),
            Dicho::solo(clave_de_pantalla(p)),
        ),
        Err(e) => Hecho::fallo(&e),
    }
}

/// La frase de «abriendo…» de cada pantalla.
pub fn clave_de_pantalla(p: Pantalla) -> &'static str {
    match p {
        Pantalla::Chats => "agente-abriendo-chats",
        Pantalla::Guardados => "agente-abriendo-guardados",
        Pantalla::Asistente => "agente-abriendo-asistente",
        Pantalla::Tareas => "agente-abriendo-tareas",
        Pantalla::Horario => "agente-abriendo-horario",
        Pantalla::Galeria => "agente-abriendo-galeria",
        Pantalla::Lecciones => "agente-abriendo-lecciones",
        Pantalla::Timeline => "agente-abriendo-timeline",
        Pantalla::Buscador => "agente-abriendo-buscador",
        Pantalla::Sincronizar => "agente-abriendo-sincronizar",
        Pantalla::Ajustes => "agente-abriendo-ajustes",
        Pantalla::Grabadora => "agente-abriendo-grabadora",
    }
}

/// Como se dice cada seccion de Ajustes, ademas de su titulo.
const SECCIONES_DICHAS: &[(&str, &[&str])] = &[
    ("general", &["general", "generales"]),
    (
        "cuenta",
        &["cuenta", "account", "perfil", "profile", "licencia", "plan"],
    ),
    (
        "captura",
        &[
            "captura",
            "capturas",
            "capture",
            "screenshot",
            "screenshots",
        ],
    ),
    ("pinear", &["pinear", "pines", "pin", "pins"]),
    ("tareas", &["tareas", "tasks", "recordatorios", "reminders"]),
    ("lienzo", &["lienzo", "canvas", "pizarra", "dibujo"]),
    (
        "voz",
        &[
            "voz",
            "voice",
            "microfono",
            "dictado",
            "hablar",
            "speech",
            "audio",
        ],
    ),
    (
        "asistente",
        &[
            "asistente",
            "assistant",
            "ia",
            "ai",
            "agente",
            "agent",
            "modelo",
            "claude",
            "deepseek",
        ],
    ),
    (
        "atajos",
        &[
            "atajos",
            "teclas",
            "shortcuts",
            "hotkeys",
            "teclado",
            "keyboard",
        ],
    ),
    (
        "sincro",
        &[
            "sincro",
            "sincronizar",
            "sincronizacion",
            "sync",
            "movil",
            "celular",
            "phone",
        ],
    ),
    ("apps", &["apps", "aplicaciones", "applications"]),
    (
        "integraciones",
        &["integraciones", "integrations", "conexiones", "connections"],
    ),
    (
        "apariencia",
        &[
            "apariencia",
            "appearance",
            "tema",
            "theme",
            "oscuro",
            "dark",
            "colores",
            "aspecto",
        ],
    ),
    ("avanzado", &["avanzado", "avanzados", "advanced"]),
];

/// La seccion de Ajustes que dice `dicho` («voz», «la cuenta», «voice»).
pub fn seccion_dicha(dicho: &str, secciones: &[crate::app::Seccion]) -> Option<usize> {
    let ps: Vec<String> = crate::texto::palabras(dicho)
        .into_iter()
        .filter(|w| {
            !matches!(
                w.as_str(),
                "de" | "del"
                    | "la"
                    | "el"
                    | "los"
                    | "las"
                    | "the"
                    | "settings"
                    | "ajustes"
                    | "configuracion"
                    | "seccion"
                    | "section"
            )
        })
        .collect();
    if ps.is_empty() {
        return None;
    }
    // Por su nombre interno o como se dice.
    for (i, s) in secciones.iter().enumerate() {
        let dichos = SECCIONES_DICHAS
            .iter()
            .find(|(id, _)| *id == s.id)
            .map(|(_, d)| *d)
            .unwrap_or(&[]);
        if ps
            .iter()
            .any(|w| *w == s.id || dichos.contains(&w.as_str()))
        {
            return Some(i);
        }
    }
    // Por su titulo en el idioma de la app.
    let c: Vec<Candidato> = secciones
        .iter()
        .map(|s| Candidato {
            nombre: &s.titulo,
            contexto: "",
            tipo: "",
            cuando: 0,
        })
        .collect();
    match nombres::elegir(&ps.join(" "), &c) {
        Eleccion::Uno(i) => Some(i),
        _ => None,
    }
}

fn abrir_ajuste(app: &mut dyn App, dicho: &str) -> Hecho {
    let secciones = app.secciones();
    let Some(i) = seccion_dicha(dicho, &secciones) else {
        let lista: Vec<String> = secciones.iter().map(|s| s.titulo.clone()).collect();
        return Hecho::mal(
            format!(
                "no hay ninguna sección de Ajustes «{dicho}»; hay: {}",
                lista.join(", ")
            ),
            Dicho::con("agente-no-encuentro-ajuste", &[("nombre", dicho)]),
        );
    };
    let s = secciones[i].clone();
    let titulo = s.titulo.clone();
    match app.hacer(Peticion::AbrirAjuste(s)) {
        Ok(_) => Hecho::bien(
            format!("Abierto Ajustes › {titulo}."),
            Dicho::con("agente-abriendo-ajuste", &[("seccion", &titulo)]),
        ),
        Err(e) => Hecho::fallo(&e),
    }
}

/// La ventana que dice `cual` (vacio: la de delante).
pub fn ventana_dicha(cual: Option<&str>, ventanas: &[Ventana]) -> Option<usize> {
    let Some(q) = cual.map(llano).filter(|q| {
        !q.is_empty()
            && !matches!(
                q.as_str(),
                "esto"
                    | "eso"
                    | "esta"
                    | "esta ventana"
                    | "la ventana"
                    | "this"
                    | "it"
                    | "this window"
                    | "ventana"
                    | "window"
            )
    }) else {
        return (!ventanas.is_empty()).then_some(0);
    };
    let clase = if [
        "lector",
        "documento",
        "pdf",
        "visor",
        "reader",
        "viewer",
        "document",
    ]
    .iter()
    .any(|w| q.split(' ').any(|x| x == *w))
    {
        Some(Clase::Lector)
    } else if ["ajustes", "configuracion", "settings"]
        .iter()
        .any(|w| q.contains(w))
    {
        Some(Clase::Ajustes)
    } else if ["lienzo", "canvas", "pizarra"]
        .iter()
        .any(|w| q.contains(w))
    {
        Some(Clase::Lienzo)
    } else if q.split(' ').any(|x| x == "nota" || x == "note") {
        Some(Clase::Nota)
    } else if q.split(' ').any(|x| x == "chat" || x == "chats") {
        Some(Clase::Chat)
    } else {
        None
    };
    // Por su titulo (el nombre del documento) antes que por su clase.
    let c: Vec<Candidato> = ventanas
        .iter()
        .map(|v| Candidato {
            nombre: &v.titulo,
            contexto: "",
            tipo: "",
            cuando: 0,
        })
        .collect();
    if let Eleccion::Uno(i) = nombres::elegir(&q, &c) {
        return Some(i);
    }
    clase.and_then(|k| ventanas.iter().position(|v| v.clase == k))
}

fn cerrar(app: &mut dyn App, cual: Option<&str>) -> Hecho {
    let ventanas = app.ventanas();
    if ventanas.is_empty() {
        return Hecho::mal(
            "no hay ninguna ventana de PinDesk abierta",
            Dicho::solo("agente-sin-ventanas"),
        );
    }
    let Some(i) = ventana_dicha(cual, &ventanas) else {
        return Hecho::mal(
            format!(
                "no hay ninguna ventana «{}» abierta",
                cual.unwrap_or_default()
            ),
            Dicho::con(
                "agente-no-encuentro-ventana",
                &[("nombre", cual.unwrap_or_default())],
            ),
        );
    };
    let v = ventanas[i].clone();
    let titulo = v.titulo.clone();
    match app.hacer(Peticion::CerrarVentana(v)) {
        Ok(_) => Hecho::bien(
            format!("Cerrada «{titulo}»."),
            Dicho::con("agente-cerrada", &[("nombre", &titulo)]),
        ),
        Err(e) => Hecho::fallo(&e),
    }
}

fn ventanas_abiertas(app: &mut dyn App) -> Hecho {
    let v = app.ventanas();
    if v.is_empty() {
        return Hecho::bien(
            "No hay ninguna ventana de PinDesk abierta.",
            Dicho::solo("agente-sin-ventanas"),
        );
    }
    let lineas: Vec<String> = v
        .iter()
        .map(|w| match &w.documento {
            Some(d) => format!("{} [{:?}: {d}]", w.titulo, w.clase),
            None => format!("{} [{:?}]", w.titulo, w.clase),
        })
        .collect();
    let lista = numerada(&v.iter().map(|w| w.titulo.clone()).collect::<Vec<_>>());
    Hecho::bien(
        format!("Abiertas, de delante a atrás: {}", lineas.join("; ")),
        Dicho::con("agente-ventanas", &[("lista", &lista)]),
    )
}

/// «Hoy a las HH:MM» (o mañana) dentro de `minutos`.
pub fn dentro_de(ahora: pindesk_frase::fechas::Momento, minutos: u32) -> String {
    let total = ahora.minuto + minutos;
    let (dias, minuto) = (total / 1440, total % 1440);
    let hora = format!("{:02}:{:02}", minuto / 60, minuto % 60);
    match dias {
        0 => format!("hoy a las {hora}"),
        1 => format!("mañana a las {hora}"),
        _ => format!("pasado mañana a las {hora}"),
    }
}

fn temporizador(app: &mut dyn App, args: &Value) -> Hecho {
    let Some(m) = entero(args, "minutos").filter(|m| (1..=1440).contains(m)) else {
        return Hecho::mal(
            "falta cuántos minutos (de 1 a 1440)",
            Dicho::con("agente-falta-dato", &[("dato", "minutos")]),
        );
    };
    let fecha = dentro_de(app.ahora(), m as u32);
    let texto = texto(args, "motivo")
        .map(|t| format!("⏱ {t}"))
        .unwrap_or_else(|| format!("⏱ {m} min"));
    match app.hacer(Peticion::Herramienta {
        nombre: "anadir_tarea".into(),
        args: json!({"texto": texto, "fecha": fecha}),
        confirmado: false,
    }) {
        Ok(t) => Hecho::bien(
            t,
            Dicho::con("agente-temporizador", &[("minutos", &m.to_string())]),
        ),
        Err(e) => Hecho::fallo(&e),
    }
}

/// **Una herramienta de un conector** (Android `AccionesDeConectores.usar`):
/// sin la funcion del catalogo no se hace; lo que no solo lee se pregunta
/// con lo que se manda; el resultado va al modelo entre marcas, como datos
/// de fuera ([`crate::conectores::acciones::envolver`]).
fn usar_conector(
    app: &mut dyn App,
    pildora: &mut dyn Pildora,
    nombre: &str,
    args: &Value,
) -> Hecho {
    use crate::conectores::{ErrorMcp, acciones as ac};
    if !app.ve(ac::FUNCION) {
        let b = Bloqueo::Funcion(ac::FUNCION);
        let mut h = Hecho::mal(
            format!(
                "«{nombre}» necesita la función «{}», que no está en esta edición o en su plan: díselo y no lo intentes de otra forma",
                ac::FUNCION
            ),
            dicho_de_bloqueo(b),
        );
        h.bloqueo = Some(b);
        return h;
    }
    let Some(a) = app.conectores().into_iter().find(|a| a.id == nombre) else {
        return Hecho::mal(
            format!("no hay ninguna acción «{nombre}» (el conector se quitó o se apagó)"),
            Dicho::con("agente-no-pude", &[("motivo", nombre)]),
        );
    };
    if a.pregunta() && !pildora.confirmar(&a.dicho_de_la_pregunta(args)) {
        return Hecho {
            ok: false,
            para_el_modelo: "El usuario dijo que no: no se hizo nada.".into(),
            dicho: Some(Dicho::solo("agente-dijo-que-no")),
            falta: false,
            no: true,
            bloqueo: None,
            imagenes: Vec::new(),
        };
    }
    match app.usar_conector(&a, args) {
        Ok(r) => {
            let t = ac::envolver(&a, args, &r);
            if r.es_error {
                Hecho::mal(t, Dicho::con("agente-no-pude", &[("motivo", &r.texto)]))
            } else {
                Hecho::bien(t, Dicho::con("agente-texto", &[("texto", &r.texto)]))
            }
        }
        Err(ErrorMcp::FaltaPermiso { .. }) => Hecho::fallo(&format!(
            "el conector «{}» pide volver a iniciar sesión (Ajustes › Asistente › Conectores)",
            a.conector
        )),
        Err(e) => Hecho::fallo(&format!("el conector «{}»: {e}", a.conector)),
    }
}

/// Lo obligatorio del esquema de la app que no vino.
fn falta_obligatorio(app: &dyn App, nombre: &str, args: &Value) -> Option<String> {
    let e = app.esquema(nombre)?;
    let esquema = e.get("parametros").unwrap_or(&e);
    let req = esquema.get("required")?.as_array()?;
    req.iter().filter_map(Value::as_str).find_map(|r| {
        let v = args.get(r);
        let vacio = match v {
            None | Some(Value::Null) => true,
            Some(Value::String(s)) => s.trim().is_empty(),
            Some(Value::Array(a)) => a.is_empty(),
            _ => false,
        };
        vacio.then(|| r.to_string())
    })
}

/// **La pregunta de antes** de una accion que borra, manda o comparte, con
/// los nombres que se puedan poner.
pub fn pregunta(clave: &'static str, args: &Value, app: &dyn App) -> Dicho {
    let t = |c: &str| texto(args, c).unwrap_or("").to_string();
    // El chat dicho, con su nombre de verdad si se encuentra; si no se dice,
    // el de la ventana de delante.
    let chat = |c: &str| -> String {
        match texto(args, c) {
            Some(n) => {
                let chats = app.chats();
                match elegir_chat(n, &chats) {
                    Eleccion::Uno(i) => chats[i].nombre.clone(),
                    _ => n.to_string(),
                }
            }
            None => app
                .ventanas()
                .into_iter()
                .find(|v| v.clase == Clase::Chat)
                .map(|v| v.titulo)
                .unwrap_or_default(),
        }
    };
    match clave {
        "agente-preg-borrar-chat" | "agente-preg-compartir-chat" => {
            Dicho::con(clave, &[("nombre", &chat("chat"))])
        }
        "agente-preg-borrar-mensaje" => Dicho::con(clave, &[("mensaje", &t("mensaje"))]),
        "agente-preg-mover-mensaje" | "agente-preg-reenviar" => Dicho::con(
            clave,
            &[("mensaje", &t("mensaje")), ("chat", &chat("destino"))],
        ),
        "agente-preg-quitar-tarea" => Dicho::con(clave, &[("tarea", &t("tarea"))]),
        "agente-preg-borrar-lista" => Dicho::con(clave, &[("lista", &t("lista"))]),
        "agente-preg-quitar-clase" => Dicho::con(clave, &[("asignatura", &t("asignatura"))]),
        "agente-preg-borrar-captura" => Dicho::con(clave, &[("ruta", &t("ruta"))]),
        _ => Dicho::solo(clave),
    }
}
