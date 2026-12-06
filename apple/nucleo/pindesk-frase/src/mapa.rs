//! **El mapa de la app** (Android `a1642fd5`, `MapaDeLaApp`, 14-nov-2026,
//! «La app legible»): los sitios de PinDesk que el agente lee para planear
//! a donde ir **en un paso**, como el mapa de una web, con como se llega a
//! cada uno.
//!
//! - **Las pantallas** ([`PANTALLAS`]): las ventanas de PinDesk en el PC
//!   (el chat, Tareas, el horario, la galeria, Ajustes…), para que sirve
//!   cada una, que tiene dentro y como se llega ([`Ir`]).
//! - **Ajustes**: sus secciones (las da la app, en su idioma).
//! - **Lo de dentro** ([`Fuentes`]): los chats por su nombre, los documentos
//!   por nombre, tipo, chat y fecha, y las listas de tareas.
//!
//! **La edicion restringida manda**: lo de una funcion oculta (el `ve` de
//! [`Mapa::nuevo`], con los ids del catalogo de `pindesk-licencia`) no sale
//! en el mapa. Todo en memoria, sin disco ni red: lo de dentro lo lee la app.

use crate::fechas::normalizar;

/// **Como se llega a un sitio**: lo que la app sabe abrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ir {
    /// Una ventana de PinDesk por su nombre interno (`chats`, `tareas`,
    /// `horario`, `galeria`, `lecciones`, `sincronizar`, `ajustes`,
    /// `timeline`, `buscar`, `asistente`).
    Ventana(String),
    /// Un chat por su nombre.
    Chat(String),
    /// Un documento de los chats, por su ruta (o su nombre si no hay ruta).
    Documento(String),
    /// Una seccion de Ajustes por su nombre interno (`voz`, `asistente`…).
    Ajustes(String),
    /// El navegador del agente (con lo que se busca).
    Navegar,
    /// Algo que hay que nombrar al llamar (`<nombre del chat>`).
    PorNombre(&'static str),
}

impl Ir {
    /// Como se llega, dicho al modelo con sus herramientas.
    pub fn dicho(&self) -> String {
        match self {
            Ir::Ventana(v) if v == "chats" => "abrir_chat()".into(),
            Ir::Ventana(v) if v == "ajustes" || v == "timeline" || v == "buscar" => {
                format!("abrir_otra_ventana(cual={v})")
            }
            Ir::Ventana(v) => format!("ir_en_la_app(objetivo=«{v}»)"),
            Ir::Chat(c) => format!("ir_al_chat(chat=«{c}»)"),
            Ir::Documento(n) => format!("abrir_por_nombre(nombre=«{n}»)"),
            Ir::Ajustes(s) => format!("ir_en_la_app(objetivo=«ajustes {s}»)"),
            Ir::Navegar => "navegar_web(objetivo=…)".into(),
            Ir::PorNombre(q) => format!("({q})"),
        }
    }

    /// Si se puede ir sin que el modelo diga nada mas.
    pub fn directo(&self) -> bool {
        !matches!(self, Ir::PorNombre(_) | Ir::Navegar)
    }
}

/// Que es un destino.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tipo {
    Pantalla,
    Chat,
    Documento,
    Lista,
    Seccion,
}

impl Tipo {
    pub fn nombre(self) -> &'static str {
        match self {
            Tipo::Pantalla => "pantalla",
            Tipo::Chat => "chat",
            Tipo::Documento => "documento",
            Tipo::Lista => "lista",
            Tipo::Seccion => "seccion",
        }
    }

    /// El tipo que pide el modelo («pantallas», «ajustes», «chats»…).
    pub fn de(t: &str) -> Option<Tipo> {
        let n = normalizar(t.trim());
        let n = n.trim_end_matches('s');
        Some(match n {
            "pantalla" => Tipo::Pantalla,
            "chat" => Tipo::Chat,
            "documento" => Tipo::Documento,
            "lista" | "tarea" => Tipo::Lista,
            "seccion" | "ajuste" | "ajustes" => Tipo::Seccion,
            _ => return None,
        })
    }
}

/// **Un sitio del mapa**: que es, para que, como se llega y que tiene dentro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    pub tipo: Tipo,
    pub nombre: String,
    pub para: String,
    pub ir: Ir,
    pub dentro: Vec<String>,
    /// Mas datos (el chat y la fecha de un documento).
    pub extra: Option<String>,
    /// Milisegundos desde 1970 (lo mas nuevo antes, a igualdad).
    pub cuando: i64,
}

impl Destino {
    /// Una linea para el modelo.
    pub fn renglon(&self) -> String {
        let mut s = format!("{} «{}»", self.tipo.nombre(), self.nombre);
        if !self.para.is_empty() {
            s.push_str(": ");
            s.push_str(&self.para);
        }
        if let Some(e) = &self.extra {
            s.push_str(&format!(" ({e})"));
        }
        if !self.dentro.is_empty() {
            s.push_str(" · dentro: ");
            s.push_str(&self.dentro.join(", "));
        }
        s.push_str(" → ");
        s.push_str(&self.ir.dicho());
        s
    }
}

/// Un documento de los chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documento {
    pub nombre: String,
    /// pdf, word, excel, powerpoint, plano, modelo, imagen, lienzo, nota,
    /// texto, web, voz o archivo ([`tipo_de`]).
    pub tipo: String,
    pub chat: Option<String>,
    pub cuando: i64,
    /// Su ruta en este PC, si la tiene.
    pub ruta: Option<String>,
}

/// Una lista de tareas, su chat y cuantas quedan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lista {
    pub titulo: String,
    pub chat: Option<String>,
    pub pendientes: usize,
}

/// **Lo de dentro de la app** (lo lee la app de sus chats; en las pruebas, a
/// mano).
#[derive(Debug, Clone, Default)]
pub struct Fuentes {
    pub chats: Vec<String>,
    pub documentos: Vec<Documento>,
    pub listas: Vec<Lista>,
    /// Las secciones de Ajustes: (nombre interno, titulo en su idioma).
    pub secciones: Vec<(String, String)>,
}

/// Una pantalla del catalogo fijo.
pub struct Pantalla {
    pub id: &'static str,
    pub titulo: &'static str,
    /// La funcion del catalogo (`pindesk_licencia::funciones`) que la pide.
    pub funcion: Option<&'static str>,
    pub para: &'static str,
    pub dentro: &'static [&'static str],
}

/// **Las pantallas de PinDesk en el PC** (las que se abren con un pedido y
/// las que se abren con un documento).
pub const PANTALLAS: &[Pantalla] = &[
    Pantalla {
        id: "chats",
        titulo: "Lista de chats",
        funcion: Some("chats"),
        para: "todos los chats (proyectos); crear uno, buscar en todos",
        dentro: &["buscar", "chat nuevo", "chat compartido", "papelera"],
    },
    Pantalla {
        id: "chat",
        titulo: "Un chat",
        funcion: Some("chats"),
        para: "los mensajes, archivos, planos, tareas y notas de un proyecto",
        dentro: &[
            "buscar", "fotos", "videos", "archivos", "enlaces", "voz", "dibujos", "clip",
        ],
    },
    Pantalla {
        id: "guardados",
        titulo: "Mensajes guardados",
        funcion: Some("chats"),
        para: "el chat general: notas, archivos y fotos sueltos",
        dentro: &[],
    },
    Pantalla {
        id: "tareas",
        titulo: "Tareas",
        funcion: Some("tareas"),
        para: "todas las listas de tareas de los chats",
        dentro: &["tarjetas", "kanban", "horario"],
    },
    Pantalla {
        id: "horario",
        titulo: "Horario",
        funcion: Some("horario"),
        para: "la semana de clases (la vista Horario de Tareas)",
        dentro: &["asignaturas", "semana"],
    },
    Pantalla {
        id: "asistente",
        titulo: "Chat del asistente",
        funcion: Some("asistente"),
        para: "hablar con el asistente por escrito (el chat «Asistente»)",
        dentro: &[],
    },
    Pantalla {
        id: "galeria",
        titulo: "Galería de capturas",
        funcion: Some("capturas"),
        para: "las capturas de pantalla hechas con PinDesk",
        dentro: &[],
    },
    Pantalla {
        id: "lecciones",
        titulo: "Lecciones",
        funcion: Some("lecciones"),
        para: "lecciones y clases grabadas para estudiar",
        dentro: &[],
    },
    Pantalla {
        id: "sincronizar",
        titulo: "Sincronizar",
        funcion: Some("sincronizar"),
        para: "el movil emparejado, las personas de los chats compartidos y las copias",
        dentro: &["aparatos", "personas", "papelera"],
    },
    Pantalla {
        id: "timeline",
        titulo: "Timeline",
        funcion: None,
        para: "lo hecho en el PC dia a dia",
        dentro: &[],
    },
    Pantalla {
        id: "buscar",
        titulo: "Buscador",
        funcion: None,
        para: "buscar en todo PinDesk",
        dentro: &[],
    },
    Pantalla {
        id: "ajustes",
        titulo: "Ajustes",
        funcion: None,
        para: "todos los ajustes de la app, por secciones",
        dentro: &[],
    },
    Pantalla {
        id: "pdf",
        titulo: "Lector de PDF",
        funcion: Some("visores"),
        para: "leer un PDF, Word o PowerPoint: ir a una pagina, buscar, anotar",
        dentro: &[],
    },
    Pantalla {
        id: "plano",
        titulo: "Plano",
        funcion: Some("visores"),
        para: "un plano DWG o DXF: capas, cotas, medir",
        dentro: &[],
    },
    Pantalla {
        id: "modelo3d",
        titulo: "Modelo 3D",
        funcion: Some("visores"),
        para: "un modelo Revit o IFC",
        dentro: &[],
    },
    Pantalla {
        id: "excel",
        titulo: "Hoja de cálculo",
        funcion: Some("visores"),
        para: "un Excel o CSV",
        dentro: &[],
    },
    Pantalla {
        id: "lienzo",
        titulo: "Lienzo",
        funcion: Some("lienzo"),
        para: "dibujar, diagramas, tablas y texto a mano alzada",
        dentro: &[],
    },
    Pantalla {
        id: "navegador",
        titulo: "Navegador",
        funcion: Some("asistente"),
        para: "navegar por internet en el navegador de PinDesk",
        dentro: &[],
    },
];

/// Como se llega a una pantalla del catalogo.
fn ir_a(p: &Pantalla) -> Ir {
    match p.id {
        "chat" => Ir::PorNombre("<nombre del chat>"),
        "guardados" => Ir::Chat("Mensajes guardados".into()),
        "pdf" | "plano" | "modelo3d" | "excel" | "lienzo" => {
            Ir::PorNombre("abrir_por_nombre con el nombre del documento")
        }
        "navegador" => Ir::Navegar,
        otro => Ir::Ventana(otro.into()),
    }
}

/// Cuantos destinos se dicen de una vez.
pub const MAXIMO: usize = 25;

/// Las palabras que no dicen nada del sitio.
const VACIAS: &[&str] = &[
    "el",
    "la",
    "los",
    "las",
    "un",
    "una",
    "de",
    "del",
    "en",
    "y",
    "o",
    "a",
    "al",
    "que",
    "mi",
    "mis",
    "me",
    "por",
    "para",
    "con",
    "abre",
    "abrir",
    "abreme",
    "ve",
    "ir",
    "llevame",
    "lleva",
    "pon",
    "quiero",
    "ensename",
    "muestrame",
    "the",
    "an",
    "of",
    "to",
    "in",
    "open",
    "go",
    "my",
    "and",
    "show",
    "me",
];

/// **Las palabras de una frase**: minusculas, sin tildes, sin signos y sin
/// las que no dicen nada.
pub fn palabras(s: &str) -> Vec<String> {
    normalizar(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2 && !VACIAS.contains(w))
        .map(str::to_string)
        .collect()
}

/// **El tipo de un documento** por su extension (el que dice el mapa).
pub fn tipo_de(nombre: &str) -> &'static str {
    let e = nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match e.as_str() {
        "pdf" => "pdf",
        "docx" | "doc" | "rtf" | "odt" => "word",
        "xlsx" | "xlsm" | "xls" | "csv" | "ods" => "excel",
        "pptx" | "ppt" => "powerpoint",
        "dwg" | "dxf" => "plano",
        "rvt" | "ifc" => "modelo",
        "s2k" | "e2k" | "f2k" | "b2k" | "std" | "sdb" | "edb" | "fdb" | "bdb" | "rtd" | "c3e"
        | "cyp" | "db1" => "modelo",
        "txt" | "md" | "markdown" | "json" | "log" => "texto",
        "html" | "htm" | "xhtml" | "epub" => "web",
        "jpg" | "jpeg" | "png" | "webp" | "heic" | "bmp" | "gif" => "imagen",
        "m4a" | "mp3" | "wav" | "ogg" | "opus" | "aac" | "flac" => "voz",
        "pindraw" => "lienzo",
        _ => "archivo",
    }
}

/// La fecha de unos ms desde 1970 (AAAA-MM-DD, en UTC: solo orienta).
fn fecha(ms: i64) -> Option<String> {
    if ms <= 0 {
        return None;
    }
    let (a, m, d) = crate::fechas::fecha_de(ms.div_euclid(86_400_000));
    Some(format!("{a:04}-{m:02}-{d:02}"))
}

/// **El mapa**, con lo de dentro y lo que se ve en esta edicion.
pub struct Mapa<'a> {
    fuentes: Fuentes,
    ve: &'a dyn Fn(&str) -> bool,
}

impl<'a> Mapa<'a> {
    pub fn nuevo(fuentes: Fuentes, ve: &'a dyn Fn(&str) -> bool) -> Mapa<'a> {
        Mapa { fuentes, ve }
    }

    fn se_ve(&self, funcion: Option<&str>) -> bool {
        funcion.is_none_or(|f| (self.ve)(f))
    }

    /// **Todos los destinos que se ven en esta edicion.**
    pub fn destinos(&self) -> Vec<Destino> {
        let mut l = Vec::new();
        for p in PANTALLAS.iter().filter(|p| self.se_ve(p.funcion)) {
            let dentro: Vec<String> = if p.id == "ajustes" {
                self.fuentes
                    .secciones
                    .iter()
                    .map(|(_, t)| t.clone())
                    .collect()
            } else {
                p.dentro.iter().map(|d| d.to_string()).collect()
            };
            l.push(Destino {
                tipo: Tipo::Pantalla,
                nombre: p.titulo.into(),
                para: p.para.into(),
                ir: ir_a(p),
                dentro,
                extra: None,
                cuando: 0,
            });
        }
        for (id, titulo) in &self.fuentes.secciones {
            l.push(Destino {
                tipo: Tipo::Seccion,
                nombre: format!("Ajustes › {titulo}"),
                para: String::new(),
                ir: Ir::Ajustes(id.clone()),
                dentro: Vec::new(),
                extra: None,
                cuando: 0,
            });
        }
        if self.se_ve(Some("chats")) {
            for c in &self.fuentes.chats {
                l.push(Destino {
                    tipo: Tipo::Chat,
                    nombre: c.clone(),
                    para: "un chat (proyecto) con sus mensajes, archivos y tareas".into(),
                    ir: Ir::Chat(c.clone()),
                    dentro: Vec::new(),
                    extra: None,
                    cuando: 0,
                });
            }
        }
        for d in &self.fuentes.documentos {
            let f = if d.tipo == "lienzo" {
                "lienzo"
            } else {
                "visores"
            };
            if !self.se_ve(Some(f)) {
                continue;
            }
            let extra: Vec<String> = d
                .chat
                .iter()
                .map(|c| format!("chat «{c}»"))
                .chain(fecha(d.cuando))
                .collect();
            l.push(Destino {
                tipo: Tipo::Documento,
                nombre: d.nombre.clone(),
                para: d.tipo.clone(),
                ir: Ir::Documento(d.ruta.clone().unwrap_or_else(|| d.nombre.clone())),
                dentro: Vec::new(),
                extra: (!extra.is_empty()).then(|| extra.join(", ")),
                cuando: d.cuando,
            });
        }
        if self.se_ve(Some("tareas")) {
            for t in &self.fuentes.listas {
                l.push(Destino {
                    tipo: Tipo::Lista,
                    nombre: t.titulo.clone(),
                    para: format!("lista de tareas ({} pendientes)", t.pendientes),
                    ir: Ir::Ventana("tareas".into()),
                    dentro: Vec::new(),
                    extra: t.chat.as_ref().map(|c| format!("chat «{c}»")),
                    cuando: 0,
                });
            }
        }
        l
    }

    /// **Busca en el mapa** los destinos que mas se parecen a `consulta`
    /// (por palabras del nombre, de para que sirve y de lo que tienen
    /// dentro), de un `tipo` si se dice. Sin consulta: las pantallas (o los
    /// de ese tipo, lo mas nuevo antes).
    pub fn buscar(&self, consulta: &str, tipo: Option<Tipo>, maximo: usize) -> Vec<Destino> {
        let todos: Vec<Destino> = self
            .destinos()
            .into_iter()
            .filter(|d| tipo.is_none_or(|t| d.tipo == t))
            .collect();
        let pal = palabras(consulta);
        if pal.is_empty() {
            let mut v: Vec<Destino> = match tipo {
                Some(_) => todos,
                None => todos
                    .into_iter()
                    .filter(|d| d.tipo == Tipo::Pantalla)
                    .collect(),
            };
            v.sort_by_key(|d| std::cmp::Reverse(d.cuando));
            v.truncate(maximo);
            return v;
        }
        let mut puntuados: Vec<(u32, Destino)> = todos
            .into_iter()
            .map(|d| (puntos(&d, &pal), d))
            .filter(|(p, _)| *p > 0)
            .collect();
        puntuados.sort_by(|(pa, a), (pb, b)| {
            pb.cmp(pa)
                .then(a.tipo.cmp(&b.tipo))
                .then(b.cuando.cmp(&a.cuando))
        });
        puntuados.into_iter().take(maximo).map(|(_, d)| d).collect()
    }

    /// El mejor destino para `consulta` al que se puede ir sin mas, o nada.
    pub fn mejor(&self, consulta: &str) -> Option<Destino> {
        self.buscar(consulta, None, 5)
            .into_iter()
            .find(|d| d.ir.directo())
    }

    /// **El mapa en texto** para el modelo: los destinos de [`Mapa::buscar`]
    /// y cuantos hay de cada cosa.
    pub fn consultar(&self, consulta: &str, tipo: Option<Tipo>, maximo: usize) -> String {
        let hallados = self.buscar(consulta, tipo, maximo);
        let todos = self.destinos();
        let cuenta: Vec<String> = [
            (Tipo::Chat, "chats"),
            (Tipo::Documento, "documentos"),
            (Tipo::Lista, "listas de tareas"),
            (Tipo::Seccion, "secciones de Ajustes"),
        ]
        .iter()
        .filter_map(|(t, n)| {
            let k = todos.iter().filter(|d| d.tipo == *t).count();
            (k > 0).then(|| format!("{k} {n}"))
        })
        .collect();
        let mut s = String::from("Mapa de PinDesk");
        if !consulta.trim().is_empty() {
            s.push_str(&format!(" para «{}»", consulta.trim()));
        }
        if !cuenta.is_empty() {
            s.push_str(&format!(" (en total: {})", cuenta.join(", ")));
        }
        s.push_str(":\n");
        if hallados.is_empty() {
            s.push_str("Nada parecido. Prueba otra palabra o mira las pantallas con mapa_de_la_app sin consulta.\n");
        }
        for d in &hallados {
            s.push_str("- ");
            s.push_str(&d.renglon());
            s.push('\n');
        }
        s.trim_end().to_string()
    }
}

fn puntos(d: &Destino, pal: &[String]) -> u32 {
    let nombre = palabras(&d.nombre);
    let resto = palabras(&format!(
        "{} {} {}",
        d.para,
        d.dentro.join(" "),
        d.extra.clone().unwrap_or_default()
    ));
    let mut p = 0;
    for w in pal {
        let w5: String = w.chars().take(5).collect();
        if nombre.iter().any(|n| n == w) {
            p += 4;
        } else if nombre
            .iter()
            .any(|n| n.starts_with(w.as_str()) || w.starts_with(n.as_str()))
        {
            p += 3;
        } else if resto
            .iter()
            .any(|r| r == w || (w.chars().count() >= 5 && r.starts_with(&w5)))
        {
            p += 1;
        }
    }
    p
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fuentes() -> Fuentes {
        Fuentes {
            chats: vec!["Mensajes guardados".into(), "Obra Juliaca".into()],
            documentos: vec![
                Documento {
                    nombre: "Planos de la obra.pdf".into(),
                    tipo: "pdf".into(),
                    chat: Some("Obra Juliaca".into()),
                    cuando: 1_760_000_000_000,
                    ruta: Some("C:\\datos\\planos.pdf".into()),
                },
                Documento {
                    nombre: "Croquis".into(),
                    tipo: "lienzo".into(),
                    chat: None,
                    cuando: 5,
                    ruta: None,
                },
            ],
            listas: vec![Lista {
                titulo: "Compras".into(),
                chat: Some("Mensajes guardados".into()),
                pendientes: 3,
            }],
            secciones: vec![
                ("voz".into(), "Voz".into()),
                ("asistente".into(), "Asistente".into()),
            ],
        }
    }

    #[test]
    fn busca_por_palabras_y_dice_como_se_llega() {
        let ve = |_: &str| true;
        let m = Mapa::nuevo(fuentes(), &ve);
        let d = m.mejor("abre los planos de la obra").unwrap();
        assert_eq!(d.tipo, Tipo::Documento);
        assert_eq!(d.ir, Ir::Documento("C:\\datos\\planos.pdf".into()));
        assert_eq!(
            m.mejor("llévame a las tareas").unwrap().ir,
            Ir::Ventana("tareas".into())
        );
        assert_eq!(
            m.mejor("ajustes de voz").unwrap().ir,
            Ir::Ajustes("voz".into())
        );
        assert_eq!(
            m.mejor("el chat obra").unwrap().ir,
            Ir::Chat("Obra Juliaca".into())
        );
        let t = m.consultar("compras", None, 5);
        assert!(t.contains("lista «Compras»"), "{t}");
        assert!(t.contains("1 listas de tareas"), "{t}");
        // Sin consulta: las pantallas.
        let p = m.buscar("", None, MAXIMO);
        assert!(p.iter().all(|d| d.tipo == Tipo::Pantalla));
        assert!(
            p.iter()
                .any(|d| d.nombre == "Ajustes" && d.dentro.contains(&"Voz".into()))
        );
    }

    #[test]
    fn lo_oculto_en_la_edicion_no_sale() {
        let ve = |f: &str| f != "tareas" && f != "lienzo";
        let m = Mapa::nuevo(fuentes(), &ve);
        let todos = m.destinos();
        assert!(!todos.iter().any(|d| d.nombre == "Tareas"));
        assert!(!todos.iter().any(|d| d.tipo == Tipo::Lista));
        assert!(!todos.iter().any(|d| d.nombre == "Croquis"));
        // Caso negativo: nada parecido no inventa un destino.
        assert!(m.mejor("zzzz qqqq").is_none());
        assert!(m.consultar("zzzz", None, 5).contains("Nada parecido"));
    }

    #[test]
    fn el_tipo_de_cada_documento() {
        assert_eq!(tipo_de("Memoria.DOCX"), "word");
        assert_eq!(tipo_de("plano.dwg"), "plano");
        assert_eq!(tipo_de("sin_extension"), "archivo");
        assert_eq!(Tipo::de("Documentos"), Some(Tipo::Documento));
        assert_eq!(Tipo::de("ajustes"), Some(Tipo::Seccion));
        assert_eq!(Tipo::de("otra cosa"), None);
    }
}
