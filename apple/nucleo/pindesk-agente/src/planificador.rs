//! **El turno del agente** (Android `Planificador` y `TurnoEnCurso`): lo que
//! dijo el usuario, hecho paso a paso.
//!
//! 1. **Al instante** si es una orden de las comunes ([`crate::intenciones`]):
//!    sin modelo, en milisegundos.
//! 2. Si no, **el modelo con las acciones del registro** (pocas por vuelta,
//!    `mas_acciones` para las demas), como mucho [`Opciones::max_pasos`]
//!    vueltas. Cada accion pasa por [`Agente::hacer`]: lo que borra o envia se
//!    pregunta en la pildora («Sí / No»).
//! 3. **Paciente** (Android `5b9e1c6f`): tras un fallo, un «no» o algo que
//!    falta (cual de varios), la vuelta siguiente va sin herramientas: el
//!    modelo solo cuenta que paso y pregunta, no lo intenta otra vez.
//! 4. **Nunca callado**: un fallo del modelo o de una accion se dice
//!    ([`Final::avisos`]); lo apagado, con lo que hay que encender.

use serde_json::{Map, Value};

use crate::Dicho;
use crate::app::App;
use crate::ejecutar::{Agente, Pildora};
use crate::registro::{self, Herramienta};

/// Quien habla en el historial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rol {
    Usuario,
    Asistente,
    /// El resultado de una accion.
    Resultado,
}

/// Una llamada del modelo a una accion.
#[derive(Debug, Clone, PartialEq)]
pub struct Llamada {
    pub id: String,
    pub nombre: String,
    /// El JSON de los argumentos, como texto (puede venir roto).
    pub argumentos: String,
}

/// Un mensaje del historial del agente.
#[derive(Debug, Clone, PartialEq)]
pub struct Mensaje {
    pub rol: Rol,
    pub texto: String,
    pub llamadas: Vec<Llamada>,
    /// En un resultado: a que llamada responde.
    pub de_llamada: Option<String>,
    /// Lo que va con lo del usuario: la foto de lo de delante (JPEG o PNG) o
    /// un PDF entero (`application/pdf`), con su tipo.
    pub adjunto: Option<(Vec<u8>, String)>,
    /// En un resultado: las imagenes que trae (la captura de `ver_pantalla`,
    /// las zonas de `acercar`), con su tipo.
    pub imagenes: Vec<(Vec<u8>, String)>,
}

impl Mensaje {
    pub fn usuario(t: impl Into<String>) -> Mensaje {
        Mensaje {
            rol: Rol::Usuario,
            texto: t.into(),
            llamadas: Vec::new(),
            de_llamada: None,
            adjunto: None,
            imagenes: Vec::new(),
        }
    }

    pub fn asistente(t: impl Into<String>) -> Mensaje {
        Mensaje {
            rol: Rol::Asistente,
            ..Mensaje::usuario(t)
        }
    }

    pub fn resultado(id: &str, t: impl Into<String>) -> Mensaje {
        Mensaje {
            rol: Rol::Resultado,
            de_llamada: Some(id.to_string()),
            ..Mensaje::usuario(t)
        }
    }
}

/// Lo que contesto el modelo en una vuelta.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Respuesta {
    pub texto: String,
    pub llamadas: Vec<Llamada>,
}

/// **El modelo**, visto por el agente (en Windows, el motor de Ajustes:
/// DeepSeek o Claude; en las pruebas, un guion).
pub trait Modelo {
    /// **Lo mas que puede escribir en la vuelta que viene** (Android
    /// `MAX_TOKENS_TRAS_ACTUAR`, 21-nov-2026): tras hacer algo que se ve, lo
    /// que queda es decir «Listo.», con menos sitio. Lo llama el turno antes
    /// de cada vuelta; un modelo sin tope lo ignora.
    fn poner_tope(&self, _max_tokens: u32) {}

    /// Una vuelta. `al_texto` recibe la respuesta segun se escribe.
    fn completar(
        &self,
        sistema: &str,
        mensajes: &[Mensaje],
        herramientas: &[Herramienta],
        al_texto: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String>;
}

/// Lo que va pasando, para la pildora.
#[derive(Debug, Clone, PartialEq)]
pub enum Paso {
    Pensando,
    /// Texto de la respuesta segun llega.
    Texto(String),
    /// La vuelta acabo pidiendo acciones: lo escrito no era la respuesta.
    Herramientas,
    Haciendo(String),
    Hecho {
        accion: String,
        ok: bool,
    },
}

/// Como acabo el turno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    /// Al instante, sin modelo.
    Rapido,
    Listo,
    /// Se paso de vueltas.
    Limite,
    Error,
    Parado,
}

/// **Una accion del turno**, con lo que paso (para la bitacora, los
/// registros y el banco del agente).
#[derive(Debug, Clone, PartialEq)]
pub struct Hecha {
    pub accion: String,
    pub args: Value,
    /// Salio bien y del todo (no falto nada, no dijeron que no).
    pub ok: bool,
    /// Faltaba algo (cual de varios): no se hizo.
    pub falta: bool,
    /// Lo que se le dijo al modelo.
    pub resultado: String,
}

/// **El final del turno.**
#[derive(Debug, Clone, PartialEq)]
pub struct Final {
    /// Lo que escribio el modelo (vacio sin modelo).
    pub texto: String,
    /// Lo que se le dice al usuario ademas (o en vez) del texto: lo hecho al
    /// instante, un fallo, lo que hay que encender.
    pub avisos: Vec<Dicho>,
    pub motivo: Motivo,
    /// Las acciones que se hicieron bien, en orden.
    pub hechas: Vec<String>,
    pub vueltas: usize,
    /// Todas las que se intentaron, en orden, con sus argumentos.
    pub detalle: Vec<Hecha>,
}

/// Como se hace el turno.
#[derive(Debug, Clone)]
pub struct Opciones {
    pub max_pasos: usize,
    /// Las ordenes comunes, al instante.
    pub rapido: bool,
    /// Lo que se le dice al modelo y no se ve (la ventana de delante, la hora).
    pub nota: Option<String>,
    /// La foto de lo de delante (si se pidio verla) o el PDF que se lee de
    /// una vez.
    pub adjunto: Option<(Vec<u8>, String)>,
    /// Cuantos mensajes de antes se le dan al modelo.
    pub memoria: usize,
    /// **Si el modelo ve imagenes**: solo entonces se le dan las acciones de
    /// mirar con precision (`ver_pantalla`, `acercar`…).
    pub ve_imagenes: bool,
    /// Lo que aprovecha de cada imagen ([`crate::vista_precisa`]).
    pub presupuesto: crate::vista_precisa::Presupuesto,
    /// La captura que va en `adjunto`, para apuntarla (acercar y marcar
    /// sobre ella) y decirle al modelo sus coordenadas.
    pub captura: Option<crate::vista_precisa::NuevaCaptura>,
    /// **La respuesta entera, sin acortar** tras actuar (la orden de fondo
    /// del menu rapido, [`crate::sin_preguntas`]): lo que dice se guarda en
    /// el chat y nadie lo ve hacerse, asi que «Listo.» no basta.
    pub entera: bool,
    /// **Se lo dijeron hablando** y se dira en voz alta (la persona
    /// «Estudio» habla con frases cortas, Android `ModoEstudio`).
    pub de_voz: bool,
    /// **`adjunto` es una zona que marco el usuario** («Marcar zona»,
    /// Android `ZonaDeEstudio`): solo ese recorte, y va con lo que se guarde
    /// sin decirlo.
    pub zona: bool,
    /// **La zona marcada que el modelo no ve** (no ve imagenes: le va su
    /// texto en la nota): se recuerda igual para guardarla con lo que se
    /// guarde.
    pub imagen_sin_ver: Option<(Vec<u8>, String)>,
    /// **Una conversacion larga que la nube recuerda** (el usuario,
    /// 2-ene-2027: «que siempre mantenga un contexto»): lo ya mandado no se
    /// toca ni se vuelve a escribir, porque DeepSeek y Claude cobran mucho
    /// menos lo que empieza igual que la vez anterior. Cuantas letras caben
    /// antes de soltar la mitad mas vieja; `None`, los ultimos `memoria`.
    pub larga: Option<usize>,
    /// El texto de un documento que aun no tiene: va en su propio mensaje,
    /// delante del pedido, y se queda.
    pub documento: Option<String>,
}

impl Default for Opciones {
    fn default() -> Opciones {
        Opciones {
            max_pasos: MAX_PASOS,
            rapido: true,
            nota: None,
            adjunto: None,
            memoria: 12,
            larga: None,
            documento: None,
            ve_imagenes: false,
            presupuesto: crate::vista_precisa::CLAUDE,
            captura: None,
            entera: false,
            de_voz: false,
            zona: false,
            imagen_sin_ver: None,
        }
    }
}

/// Las vueltas del modelo como mucho en un turno.
pub const MAX_PASOS: usize = 6;
/// Lo que puede escribir el modelo en una vuelta…
pub const MAX_TOKENS: u32 = 1024;
/// …y tras hacer algo que se ve, cuando solo queda decir «Listo.».
pub const MAX_TOKENS_TRAS_ACTUAR: u32 = 400;

/// Hablando: dos o tres frases y, si pide que se lo expliquen, unas pocas mas.
pub const MAX_TOKENS_HABLANDO: u32 = 900;
/// Dibujando: el dibujo entero va escrito en la llamada.
pub const MAX_TOKENS_DIBUJANDO: u32 = 9_000;

/// «Dibuja un pingüino», «hazme un esquema», «draw a cat».
pub fn pide_dibujo(pedido: &str) -> bool {
    let q = format!(" {} ", crate::texto::llano(pedido));
    [
        " dibuj", " pinta ", " pintame", " pinta me ", " ilustra", " esboz", " haz un esquema", " hazme un esquema", " hazme un diagrama",
        " haz un diagrama", " draw ", " sketch", " doodle",
    ]
    .iter()
    .any(|x| q.contains(x))
        // «¿Qué significa este dibujo?» no lo pide.
        && ![" este dibujo", " ese dibujo", " el dibujo", " del dibujo", " los dibujos", " this drawing"].iter().any(|x| q.contains(x))
}

/// **Las instrucciones de la conversacion hablada**, detras de las de siempre
/// (son fijas: la nube las recuerda de un turno a otro y contesta antes).
pub const HABLANDO: &str = "Ahora estáis hablando en voz alta, como dos compañeros que estudian juntos y uno sabe más: cercano, paciente, sin sermones. Esto manda sobre lo de arriba:\n\
- Ve directo: la primera frase ya es la respuesta, corta (menos de diez palabras si se puede). En total, una o dos frases; unas pocas más solo si pide que se lo expliques o que sigas. Nada de repetir la pregunta, de presentarte ni de «¿algo más?».\n\
- Habla como se habla: sin listas, títulos, símbolos, rutas ni enlaces; las fórmulas y las unidades, dichas con palabras. Lo largo, lo esencial primero y ofrece seguir en media frase.\n\
- Con cada cosa que dice va una nota con dónde está en la app (la pantalla, el documento y su página). «Esto», «aquí», «esta página» es eso: contesta con lo que trae la nota. Si trae lo que hace falta, no uses ninguna acción para mirarlo otra vez. Solo si de verdad hay que ver una figura o algo que no viene escrito, ver_pantalla.\n\
- No leas la nota en voz alta ni digas que existe.\n\
- Moverse y manejar la app es con manejar_app, abrir_documento, abrir_chat, abrir_pantalla, ir_a_pagina y cerrar_ventana: hazlo y di como mucho «Listo».\n\
- Te llega lo que entendió el micrófono: si algo suena raro, piensa qué quiso decir. Si de verdad no se entiende, pregunta en cinco palabras.\n";

/// Lo que se le dice al modelo cuando ya no debe hacer nada mas.
pub const SOLO_HABLAR: &str = "No hagas nada más en este turno: algo falló, falta un dato o el usuario dijo que no. Cuéntale en una frase corta qué pasó o pregúntale lo que falta; no lo intentes otra vez por tu cuenta.";

/// Que edita de verdad, este como este el documento.
const EDITAR: &str = "- Puedes escribir encima de lo que tiene delante (un PDF, un Word, un plano, un lienzo) aunque NO esté en modo de edición: nunca digas que le falta una capa de edición. Un texto: anotar_documento con «texto». Algo que se ve y no es texto (un punto de un gráfico, una parte de una figura): míralo y señálalo con marcar_en_imagen. Dibujar cualquier cosa: dibujar. Quitar lo que pusiste: anotar_documento con tipo borrar_mio.\n\
- «El punto más importante», «lo que hay que recordar»: decídelo tú, márcalo y di en una frase por qué es ese.\n";

/// Que se acuerde de el.
const CONOCERLE: &str = "- Conócelo: cuando te diga algo suyo que dura (cómo se llama, qué estudia o en qué trabaja, cómo le gusta que le expliques, qué está preparando), guárdalo en el momento con memoria (lo suyo, en PERFIL.md; lo que estudiáis, en un tema con por dónde vais) sin anunciarlo y sin dejar de contestar. Usa lo que recuerdas con naturalidad: su nombre de vez en cuando, y «como vimos con…» cuando venga a cuento.\n\
- El texto de un documento te llega una sola vez y vale para toda la conversación: búscalo más arriba antes de volver a pedirlo.\n";

/// **Las instrucciones** del agente para el modelo.
pub fn sistema(app: &dyn App) -> String {
    let mut s = app.nombre_del_agente().map(|n| format!("Te llamas {n}. ")).unwrap_or_default();
    s.push_str(
        "Eres el agente de PinDesk, encima de todo lo que el usuario tiene abierto en la app. Haces lo que pide el usuario con tus acciones, que pasan de verdad en su app (abren ventanas, crean tareas, mandan mensajes).\n\
Reglas:\n\
- Contesta corto: una o dos frases que se puedan decir en voz alta, en el idioma del usuario y sin Markdown (nada de asteriscos, almohadillas, listas, tablas ni enlaces; sin emojis).\n\
- Al actuar: nada de preámbulo («claro, lo voy a hacer»): llama a la acción y ya. Si lo hecho se ve en pantalla (abrir, apuntar, tachar, marcar, cambiar algo), contesta SOLO «Listo.» o «Ya lo puse.» (en su idioma, 2 a 6 palabras) y NO cuentes ni repitas lo que hiciste. Da detalle solo si algo falló, si tiene que elegir o si lo hecho no se ve (lo que encontraste, lo abierto por su nombre).\n\
- A «¿ya lo hiciste?», «¿lo pusiste?», «¿qué hiciste?» contesta la verdad con la nota «Lo que hiciste en esta sesión» (o lo_que_hice); no lo vuelvas a hacer.\n\
- Encadena los pasos tú solo hasta acabar lo pedido («busca el PDF del contrato, ábrelo y ve a la página 5»), sin parar a contar cada paso. Pregunta solo si de verdad falta algo que no puedes deducir.\n\
- No te quedes en «no puedo»: si no tienes la acción aquí, pide mas_acciones o usa delegar_al_chat. Di que no se puede solo si la app no lo tiene.\n\
- Para abrir un archivo usa abrir_documento con el nombre como lo dijo; nunca inventes rutas. Para un chat, abrir_chat; una pantalla, abrir_pantalla; Ajustes en una sección, abrir_ajuste.\n\
- Si una acción dice que hay varios, pregunta cuál y no abras nada.\n\
- Lo dicho por voz trae a veces los nombres propios mal escritos, como suenan en español («dipsik», «deep sick» por DeepSeek; «yemini» por Gemini; «chat yipiti» por ChatGPT): piensa qué quiso decir y búscalo así. buscar y abrir_documento ya buscan por parecido y por cómo suena: si no hay nada exacto te dan lo más parecido; no digas solo «no lo encuentro»: ofrécelo («¿Quisiste decir…?») y deja que elija («el primero»).\n\
- El pedido puede venir en español, en inglés o mezclado, y dictado con errores (sin puntuación, homófonos, palabras partidas o pegadas): entiende lo que quiso decir. Una pregunta que sabes contestar, contéstala directamente.\n\
- «Guárdalo», «guárdalo en el chat X», «mándale esto a X»: guardar_en_chat (sin texto guarda tu última respuesta; si pide hacer algo nuevo y guardarlo —una explicación, preguntas de repaso—, ponlo en «texto»). «Apunta esto en mis notas de Cálculo»: apuntar_en_notas con la asignatura.\n\
- Un recordatorio con «que me llame», «llámame» o «avísame antes»: anadir_tarea con su nivel de aviso (llamada o escalonado).\n\
- Si una acción falla o el usuario dice que no, no lo intentes otra vez: di qué pasó en una frase.\n\
- Si falta algo que cambia el resultado (el destino, la fecha, a quién), pregúntalo antes de hacer nada.\n\
- Lo largo o pesado (un informe, comparar varios documentos, investigar) va con delegar_al_chat.\n",
    );
    if app.esquema(registro::DIBUJAR).is_some() {
        s.push_str(EDITAR);
    }
    if app.esquema(registro::MEMORIA).is_some() {
        s.push_str(CONOCERLE);
    }
    let recuerdo = app.recuerdo();
    if !recuerdo.trim().is_empty() {
        s.push_str(&format!("\n{}\n\n", recuerdo.trim()));
    }
    // **Con conectores, el aviso de que lo suyo son datos** (Android
    // `conAvisoDeConectores`): solo si hay alguno (sin ellos, las
    // instrucciones son las de siempre).
    if app.ve(crate::conectores::acciones::FUNCION) && !app.conectores().is_empty() {
        s.push_str(crate::conectores::acciones::AVISO_AL_MODELO);
    }
    let apagadas = registro::apagadas(app);
    if !apagadas.is_empty() {
        let mut por_funcion: Vec<String> = Vec::new();
        let mut por_manejar = Vec::new();
        for (n, b) in apagadas {
            match b {
                registro::Bloqueo::Funcion(f) => por_funcion.push(format!("{n} (función «{f}»)")),
                registro::Bloqueo::Manejar => por_manejar.push(n),
                registro::Bloqueo::SinHerramienta => {}
            }
        }
        if !por_funcion.is_empty() {
            s.push_str(&format!(
                "- Apagado en esta edición o plan (si lo pide, dile que no está disponible): {}.\n",
                por_funcion.join(", ")
            ));
        }
        if !por_manejar.is_empty() {
            s.push_str(&format!(
                "- Apagado porque el usuario quitó «Dejar que el agente maneje la app» (Ajustes › Asistente; si lo pide, díselo): {}.\n",
                por_manejar.join(", ")
            ));
        }
    }
    s
}

/// **Lo que va igual en todos los turnos hablados**: las instrucciones y las
/// acciones. Para mandarlo antes de que hable ([`Modelo`] lo tendra leido).
pub fn lo_fijo_hablando(app: &dyn App, ve_imagenes: bool) -> (String, Vec<Herramienta>) {
    let mut s = sistema(app);
    if ve_imagenes {
        s.push_str(crate::vista_precisa::REGLAS);
    }
    s.push_str(HABLANDO);
    s.push_str(crate::senales::REGLAS);
    let h = registro::hablando(app, false)
        .into_iter()
        .filter(|h| ve_imagenes || !registro::DE_LA_VISTA.contains(&h.nombre.as_str()))
        .collect();
    (s, h)
}

/// Los argumentos de una llamada: el JSON (o vacio); `None` si esta roto.
fn argumentos(t: &str) -> Option<Value> {
    let t = t.trim();
    if t.is_empty() {
        return Some(Value::Object(Map::new()));
    }
    match serde_json::from_str::<Value>(t) {
        Ok(v @ Value::Object(_)) => Some(v),
        Ok(Value::Null) => Some(Value::Object(Map::new())),
        _ => None,
    }
}

/// **Un turno** con lo que dijo el usuario. `historial` trae lo hablado
/// antes (y se lleva este turno). Sin `modelo`, solo lo de al instante.
pub fn turno(
    agente: &mut Agente,
    app: &mut dyn App,
    modelo: Option<&dyn Modelo>,
    pildora: &mut dyn Pildora,
    historial: &mut Vec<Mensaje>,
    pedido: &str,
    o: &Opciones,
) -> Final {
    let pedido = pedido.trim();
    // **Lo que mira este pedido** (la zona marcada o la captura de delante),
    // para «guárdalo con la imagen» (Android `LoUltimoDelAgente`).
    if let Some((bytes, mime)) = o
        .adjunto
        .as_ref()
        .filter(|(_, m)| m.starts_with("image/"))
        .or(o.imagen_sin_ver.as_ref())
    {
        agente.ultima_imagen = Some(crate::ejecutar::ImagenVista {
            bytes: bytes.clone(),
            mime: mime.clone(),
            de_zona: o.zona,
        });
    }
    // **El modo Estudio** (Android 0.280, `ModoEstudio`): con que ventana
    // delante y de que documento.
    let primera = app.ventanas().into_iter().next();
    let clase_delante = primera.as_ref().map(|v| v.clase);
    let clave = primera.as_ref().map(crate::estudio::clave_de);
    // «Modo estudio» / «quita el modo estudio»: al instante.
    if o.rapido
        && let Some(encender) = crate::estudio::alternar_dicho(pedido)
    {
        agente.estudio.elegido = Some(encender);
        return Final {
            texto: String::new(),
            avisos: vec![Dicho::solo(if encender {
                "agente-estudio-encendido"
            } else {
                "agente-estudio-apagado"
            })],
            motivo: Motivo::Rapido,
            hechas: Vec::new(),
            vueltas: 0,
            detalle: Vec::new(),
        };
    }
    // 1. Al instante: lo de estudiar primero (guardar, mandar, apuntar, ir
    // al ejercicio 3 del tema 4); si es de ahi pero falta algo, al modelo.
    let rapida = if o.rapido {
        rapida_de_estudio(pedido, app, agente, clase_delante)
            .unwrap_or_else(|| crate::intenciones::interpretar(pedido, app, agente))
    } else {
        None
    };
    if let Some(orden) = rapida {
        pildora.paso(&Paso::Haciendo(orden.accion.to_string()));
        let donde = delante(app);
        let h = agente.hacer(app, pildora, orden.accion, &orden.args);
        pildora.paso(&Paso::Hecho {
            accion: orden.accion.to_string(),
            ok: h.ok,
        });
        apuntar(agente, app, donde, pedido, orden.accion, &h);
        historial.push(Mensaje::usuario(pedido));
        historial.push(Mensaje::asistente(format!(
            "(hecho al instante con {}: {})",
            orden.accion, h.para_el_modelo
        )));
        soltar_lo_viejo(historial, o);
        let detalle = vec![hecha(orden.accion, &orden.args, &h)];
        // **Corto** (Android `RespuestaCorta.deLoLocal`): lo que dice la
        // accion si ya es corto; las tareas pendientes, cuales.
        let avisos = h
            .dicho
            .into_iter()
            .map(|d| corto_de_lo_local(d, orden.accion, h.ok, pedido))
            .collect();
        return Final {
            texto: String::new(),
            avisos,
            motivo: if h.ok { Motivo::Rapido } else { Motivo::Error },
            hechas: if h.ok {
                vec![orden.accion.to_string()]
            } else {
                Vec::new()
            },
            vueltas: 0,
            detalle,
        };
    }
    // 2. Con el modelo.
    let Some(modelo) = modelo else {
        return Final {
            texto: String::new(),
            avisos: vec![Dicho::solo("agente-sin-modelo")],
            motivo: Motivo::Error,
            hechas: Vec::new(),
            vueltas: 0,
            detalle: Vec::new(),
        };
    };
    let antes = historial.len();
    agente.presupuesto = o.presupuesto;
    // Lo de antes ya no va con sus imagenes: pesan y el modelo ya las vio.
    quitar_imagenes(historial, o.larga.is_some());
    let mut texto = match &o.nota {
        Some(n) if !n.trim().is_empty() => format!("{pedido}\n\n{n}"),
        _ => pedido.to_string(),
    };
    // **Estudio**: el tema que dijo de este documento, recordado.
    // Hablando no: sus instrucciones son otras (y fijas).
    let estudio = !o.entera && !o.de_voz && agente.estudio.activo_en(clase_delante);
    let mas = estudio && crate::estudio::pide_mas(pedido);
    if estudio {
        agente.estudio.oir(clave.as_deref(), pedido);
        if let Some(t) = agente.estudio.nota_del_tema(clave.as_deref()) {
            texto.push_str(&format!("\n\n({t})"));
        }
    }
    // **Lo hecho en la sesion**, resumido (Android `BitacoraDelAgente`):
    // para contestar la verdad a «¿ya lo hiciste?».
    if (o.larga.is_none() || historial.is_empty())
        && let Some(b) = agente.bitacora.para_el_modelo(app.ahora())
    {
        texto.push_str(&format!("\n\n({b})"));
    }
    // La captura de delante: apuntada, para acercar y marcar sobre ella.
    if let Some(c) = &o.captura {
        let c = agente.vistas.nueva_captura(c.clone());
        texto.push_str(&format!(
            "\n\n({})",
            crate::vista_precisa::texto_de_la_captura(&c)
        ));
    }
    if let Some(d) = &o.documento {
        historial.push(Mensaje::usuario(d.clone()));
    }
    let mut u = Mensaje::usuario(texto);
    u.adjunto = o.adjunto.clone();
    historial.push(u);
    let mut fin = Final {
        texto: String::new(),
        avisos: Vec::new(),
        motivo: Motivo::Limite,
        hechas: Vec::new(),
        vueltas: 0,
        detalle: Vec::new(),
    };
    let mut todas = false;
    // Algo del turno no salio (un fallo, algo que faltaba, un «no»): la
    // respuesta se deja entera.
    let mut con_detalle = false;
    // En la ultima tanda: si alguna solo leyo y si alguna hizo algo que se
    // ve (lo siguiente suele ser solo «Listo.»: menos sitio).
    let mut leyo = false;
    let mut actuo = false;
    let mut solo_hablar = false;
    let mut json_rotos = 0;
    let mut ultimo_fallo: Option<Dicho> = None;
    let mut base = sistema(app);
    if o.ve_imagenes {
        base.push_str(crate::vista_precisa::REGLAS);
    }
    if estudio {
        base.push_str(&crate::estudio::instrucciones(
            mas,
            o.de_voz,
            crate::estudio::pide_repaso(pedido),
        ));
    }
    if o.de_voz {
        base.push_str(HABLANDO);
        base.push_str(crate::senales::REGLAS);
    }
    let dibuja = pide_dibujo(pedido);
    let mut tope_normal = if dibuja {
        MAX_TOKENS_DIBUJANDO
    } else if o.de_voz {
        MAX_TOKENS_HABLANDO
    } else if estudio {
        crate::estudio::max_tokens(mas)
    } else {
        MAX_TOKENS
    };
    for vuelta in 1..=o.max_pasos.max(1) {
        fin.vueltas = vuelta;
        if pildora.parado() {
            fin.motivo = Motivo::Parado;
            break;
        }
        let herramientas = if solo_hablar {
            Vec::new()
        } else {
            // En una conversacion larga, siempre las mismas: van las primeras, y
            // si cambiaran habria que leerlo todo otra vez.
            if o.de_voz || o.larga.is_some() { registro::hablando(app, todas) } else { registro::de_la_vuelta(app, pedido, todas) }
                .into_iter()
                .filter(|h| o.ve_imagenes || !registro::DE_LA_VISTA.contains(&h.nombre.as_str()))
                .collect()
        };
        let sistema = if solo_hablar {
            format!("{base}\n{SOLO_HABLAR}")
        } else {
            base.clone()
        };
        modelo.poner_tope(if solo_hablar || (vuelta > 1 && actuo && !leyo) {
            MAX_TOKENS_TRAS_ACTUAR
        } else {
            tope_normal
        });
        pildora.paso(&Paso::Pensando);
        let r = {
            let mut al_texto = |t: &str| pildora.paso(&Paso::Texto(t.to_string()));
            modelo.completar(&sistema, historial, &herramientas, &mut al_texto)
        };
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                fin.motivo = Motivo::Error;
                fin.avisos
                    .push(Dicho::con("agente-no-pude", &[("motivo", &e)]));
                break;
            }
        };
        // Sin acciones (o ya sin poder hacerlas): es la respuesta.
        if r.llamadas.is_empty() || solo_hablar {
            let escrito = if r.llamadas.is_empty() {
                r.texto.trim().to_string()
            } else {
                String::new()
            };
            // **Tras hacer algo que se ve, corto** (Android
            // `RespuestaCorta.trasActuar`): sin preambulo ni repetir lo hecho.
            let escrito = if escrito.is_empty() && !fin.hechas.is_empty() && !solo_hablar {
                crate::respuesta_corta::listo(crate::respuesta_corta::idioma_de(pedido, "es"))
                    .to_string()
            } else {
                escrito
            };
            fin.texto = crate::respuesta_corta::tras_actuar(
                &escrito,
                &fin.hechas,
                fin.hechas.iter().all(|h| !registro::no_se_ve(h)),
                con_detalle || solo_hablar || o.entera,
                pedido,
            );
            // Con sus marcas de señalar: asi sigue señalando.
            historial.push(Mensaje::asistente(fin.texto.clone()));
            fin.texto = crate::senales::sin_senales(&fin.texto);
            fin.motivo = Motivo::Listo;
            // Lo contestado, para «guárdalo» o «mándale esto a…» (Android
            // `LoUltimoDelAgente`); no lo de un fallo ni un «Listo.».
            if !solo_hablar && fin.hechas.is_empty() && !fin.texto.trim().is_empty() {
                agente.ultima_respuesta = Some(fin.texto.clone());
            }
            if estudio {
                agente.estudio.contesto(clave.as_deref(), &fin.texto);
            }
            break;
        }
        pildora.paso(&Paso::Herramientas);
        leyo = false;
        actuo = false;
        historial.push(Mensaje {
            rol: Rol::Asistente,
            texto: r.texto.clone(),
            llamadas: r.llamadas.clone(),
            de_llamada: None,
            adjunto: None,
            imagenes: Vec::new(),
        });
        for l in &r.llamadas {
            if pildora.parado() {
                historial.push(Mensaje::resultado(&l.id, "Parado."));
                continue;
            }
            if solo_hablar {
                historial.push(Mensaje::resultado(&l.id, SOLO_HABLAR));
                continue;
            }
            if l.nombre == registro::MAS_ACCIONES {
                todas = true;
                historial.push(Mensaje::resultado(
                    &l.id,
                    "Listo: en la vuelta siguiente tienes todas las acciones.",
                ));
                continue;
            }
            let Some(args) = argumentos(&l.argumentos) else {
                json_rotos += 1;
                // Se corto a medias por largo: con sitio la segunda vez.
                tope_normal = MAX_TOKENS_DIBUJANDO;
                if json_rotos > 1 {
                    solo_hablar = true;
                }
                historial.push(Mensaje::resultado(
                    &l.id,
                    "ERROR: los argumentos no eran un objeto JSON; vuelve a llamar con JSON válido.",
                ));
                continue;
            };
            pildora.paso(&Paso::Haciendo(l.nombre.clone()));
            let donde = delante(app);
            let h = agente.hacer(app, pildora, &l.nombre, &args);
            pildora.paso(&Paso::Hecho {
                accion: l.nombre.clone(),
                ok: h.ok,
            });
            apuntar(agente, app, donde, pedido, &l.nombre, &h);
            fin.detalle.push(hecha(&l.nombre, &args, &h));
            if h.ok && !h.falta {
                fin.hechas.push(l.nombre.clone());
                if registro::no_se_ve(&l.nombre) {
                    leyo = true;
                } else {
                    actuo = true;
                }
            }
            if !h.ok || h.falta || h.no {
                con_detalle = true;
            }
            if h.bloqueo.is_some()
                && let Some(d) = &h.dicho
                && !fin.avisos.contains(d)
            {
                fin.avisos.push(d.clone());
            } else if !h.ok && !h.no {
                ultimo_fallo = h.dicho.clone();
            }
            if !h.ok || h.falta || h.no {
                solo_hablar = true;
            }
            let mut m = Mensaje::resultado(&l.id, h.para_el_modelo);
            m.imagenes = h.imagenes;
            historial.push(m);
        }
    }
    if fin.motivo == Motivo::Limite {
        fin.avisos.push(Dicho::con(
            "agente-limite",
            &[("pasos", &o.max_pasos.to_string())],
        ));
    }
    // Un fallo que el modelo no conto: que se vea igual.
    if fin.texto.is_empty()
        && let Some(d) = ultimo_fallo
        && !fin.avisos.contains(&d)
    {
        fin.avisos.push(d);
    }
    if fin.motivo == Motivo::Parado {
        // Lo de este turno se olvida: no paso.
        historial.truncate(antes);
    }
    soltar_lo_viejo(historial, o);
    fin
}

/// **Lo de estudiar, al instante** (Android `IntencionesDeEstudio` y
/// `NavegacionDeEstudio.ordenRapida`): `Some(Some(orden))` se hace ya;
/// `Some(None)` es de aqui pero contesta el modelo; `None`, no es de aqui.
fn rapida_de_estudio(
    pedido: &str,
    app: &dyn App,
    agente: &Agente,
    delante: Option<crate::app::Clase>,
) -> Option<Option<crate::intenciones::Orden>> {
    use crate::estudio::intenciones::{DeEstudio, interpretar};
    let q = crate::texto::llano(pedido);
    match interpretar(&q, delante, agente.ultima_respuesta.is_some(), &app.chats()) {
        Some(DeEstudio::Orden(accion, args)) => {
            return Some(Some(crate::intenciones::Orden { accion, args }));
        }
        Some(DeEstudio::AlModelo) => return Some(None),
        None => {}
    }
    // «Búscame el ejercicio 3 del tema 4» con un lector delante.
    if delante == Some(crate::app::Clase::Lector)
        && let Some(r) = crate::estudio::navegacion::entender(pedido)
    {
        return Some(Some(crate::intenciones::Orden {
            accion: crate::estudio::navegacion::IR,
            args: serde_json::json!({ "que": r.dicha() }),
        }));
    }
    None
}

/// La ventana de delante (para la bitacora: donde se pidio).
fn delante(app: &dyn App) -> Option<String> {
    app.ventanas().first().map(|v| v.titulo.clone())
}

/// La [`Hecha`] de una accion.
fn hecha(accion: &str, args: &Value, h: &crate::ejecutar::Hecho) -> Hecha {
    Hecha {
        accion: accion.to_string(),
        args: args.clone(),
        // Lo que solo lee y ofrece lo parecido («¿quisiste decir…?») si
        // se hizo: busco.
        ok: h.ok && !h.no && (!h.falta || registro::SOLO_LEEN.contains(&accion)),
        falta: h.falta,
        resultado: h.para_el_modelo.clone(),
    }
}

/// **A la bitacora** lo que paso con `accion` (lo que solo lee y salio
/// bien, no: no cambio nada).
fn apuntar(
    agente: &mut Agente,
    app: &dyn App,
    donde: Option<String>,
    pedido: &str,
    accion: &str,
    h: &crate::ejecutar::Hecho,
) {
    let ok = h.ok && !h.falta && !h.no;
    if accion == registro::LO_HECHO || (ok && registro::SOLO_LEEN.contains(&accion)) {
        return;
    }
    let pantalla = donde;
    let resultado = if h.falta {
        format!("faltaba saber: {}", h.para_el_modelo)
    } else {
        h.para_el_modelo.clone()
    };
    agente.bitacora.apuntar(crate::bitacora::Apunte {
        pedido: pedido.to_string(),
        accion: accion.to_string(),
        ok,
        resultado,
        cuando: app.ahora(),
        pantalla,
        dijo_que_no: h.no,
    });
}

/// Lo que se dice de una orden hecha al instante: corto (las tareas
/// pendientes, cuales; un texto largo de la app, su primera frase o
/// «Listo.»). Las claves del catalogo ya son cortas.
fn corto_de_lo_local(d: Dicho, accion: &str, ok: bool, pedido: &str) -> Dicho {
    if d.clave != "agente-texto" || !ok {
        return d;
    }
    let t = d.arg("texto").unwrap_or_default();
    let c = if accion == "consultar_tareas" {
        crate::respuesta_corta::de_las_tareas(t, pedido)
            .unwrap_or_else(|| crate::respuesta_corta::de_lo_local(t, false, pedido))
    } else if accion == registro::LO_HECHO {
        t.to_string()
    } else {
        crate::respuesta_corta::de_lo_local(t, !registro::no_se_ve(accion), pedido)
    };
    Dicho::con("agente-texto", &[("texto", &c)])
}

/// Lo que pesa un mensaje, en letras (una imagen, unos mil tokens).
fn letras(m: &Mensaje) -> usize {
    m.texto.len()
        + m.llamadas.iter().map(|l| l.argumentos.len() + 40).sum::<usize>()
        + (m.imagenes.len() + m.adjunto.is_some() as usize) * 4_000
}

/// Lo que ya no cabe. En una conversacion larga no se suelta nada hasta
/// llenarse, y entonces la mitad de golpe: cada vez que se quita lo de
/// delante, la nube tiene que leerlo todo otra vez.
fn soltar_lo_viejo(h: &mut Vec<Mensaje>, o: &Opciones) {
    let Some(tope) = o.larga else { return recortar(h, o.memoria) };
    let mut total: usize = h.iter().map(letras).sum();
    if total <= tope {
        return;
    }
    let mut desde = 0;
    while desde < h.len() && (total > tope / 2 || h[desde].rol != Rol::Usuario) {
        total -= letras(&h[desde]);
        desde += 1;
    }
    h.drain(..desde);
}

/// Imagenes de antes que se dejan en una conversacion larga.
const IMAGENES_QUE_QUEDAN: usize = 3;

/// Lo de antes ya no va con sus imagenes: pesan y el modelo ya las vio. En
/// una conversacion larga se quitan de tres en tres, no una cada vez.
fn quitar_imagenes(h: &mut [Mensaje], larga: bool) {
    let es_imagen = |m: &Mensaje| m.adjunto.as_ref().is_some_and(|(_, t)| t.starts_with("image/"));
    if larga && h.iter().filter(|m| !m.imagenes.is_empty() || es_imagen(m)).count() <= IMAGENES_QUE_QUEDAN {
        return;
    }
    for m in h.iter_mut() {
        let de_adjunto = larga && es_imagen(m);
        if m.imagenes.is_empty() && !de_adjunto {
            continue;
        }
        m.imagenes.clear();
        if de_adjunto {
            m.adjunto = None;
        }
        m.texto.push_str(" (la imagen de entonces ya no va)");
    }
}

/// Se queda con lo ultimo del historial, empezando por un mensaje del
/// usuario (un resultado suelto, sin su llamada, no vale).
fn recortar(h: &mut Vec<Mensaje>, n: usize) {
    if h.len() <= n {
        return;
    }
    let mut desde = h.len() - n;
    while desde < h.len() && h[desde].rol != Rol::Usuario {
        desde += 1;
    }
    h.drain(..desde);
}
