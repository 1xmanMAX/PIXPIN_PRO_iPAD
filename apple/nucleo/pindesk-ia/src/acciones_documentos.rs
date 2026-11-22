//! **Los documentos del usuario como herramientas del asistente**
//! (14-oct-2026, pedido «integracion completa con la app»):
//!
//! 1. una foto o un PDF de una tabla → una tabla del chat o un Excel;
//! 2. anotar un PDF, un Word o un plano (resaltar o subrayar un texto, una
//!    nota, encerrar una zona, dibujar), en las MISMAS capas que el lector y
//!    el visor de planos, para que se vea al abrir y viaje al movil;
//! 3. buscar un texto en un plano o un PDF y abrir el visor ahi;
//! 4. abrir un archivo por su nombre o lo que trata («el plano de
//!    senalizacion de Tahuantinsuyo»), sin pedir rutas ni codigos;
//! 5. exportar por el componente «Exportar» comun, en el formato pedido.
//!
//! Son filas de la **misma tabla** que el resto de la app ([`Accion`]):
//! mismo generador de JSON Schema, misma validacion y mismas claves para
//! elegirlas. Lo distinto es quien las hace: no son un pedido que se manda
//! tal cual, porque necesitan los adjuntos del chat y devolverle al modelo
//! lo que salio («12 filas y 4 columnas», «3 sitios: ...»). Las hace el
//! ejecutor del chat (`apps/pindesk/src/asistente/documentos_acciones.rs`),
//! que acaba mandando pedidos normales del protocolo (`tabla_nueva`,
//! `abrir` con `buscar`/`zona`, `chat` con `archivos`), asi el camino para
//! escribir en los cuadernos sigue siendo uno.
//!
//! **El modelo decide poco a proposito**: en la tabla, solo «tabla o Excel»,
//! el nombre y la cabecera (las celdas las saca un algoritmo,
//! [`crate::tabla_escaneada`]); al anotar, que y donde por el TEXTO del
//! documento, no por coordenadas que no ve. Menos que inventar, menos que
//! esperar.

use crate::acciones::{Accion, Categoria, Param, Tipo};

const fn p(
    nombre: &'static str,
    tipo: Tipo,
    obligatorio: bool,
    descripcion: &'static str,
) -> Param {
    Param {
        nombre,
        destino: "",
        tipo,
        obligatorio,
        descripcion,
        defecto: None,
        largo: None,
    }
}

const fn d(defecto: &'static str, mut p: Param) -> Param {
    p.defecto = Some(defecto);
    p
}

const ARCHIVO: &str = "nombre o descripcion del documento (ej. «plano de senalizacion Tahuantinsuyo»); omitir: el adjunto mas reciente del chat";

pub const TABLA: &str = "tabla_de_imagen";
pub const ANOTAR: &str = "anotar_documento";
pub const BUSCAR_EN: &str = "buscar_en_documento";
pub const ABRIR: &str = "abrir_por_nombre";
pub const EXPORTAR: &str = "exportar_documento";
/// **Proponer cambios** (Android `d7efdc36`, `PropuestaDeCambios`): una copia
/// con los cambios que el usuario acepta o rechaza; el original no se toca.
pub const PROPONER: &str = "proponer_cambios";
/// **Filtrar lo de los chats** (Android `4ce6cbcb`, `AccionesDeFiltro`):
/// por seccion, tipo de archivo, fechas dichas y un texto.
pub const FILTRAR: &str = "filtrar_contenido";
/// **Localizar sin ver** (Android `1ed2e144`, `Localizar`): el titulo, los
/// encabezados, el parrafo N, la fecha, la firma o un texto de un PDF, con
/// su pagina y su zona para anotarlo (sirve con DeepSeek, que no ve).
pub const LOCALIZAR: &str = "localizar_en_documento";
/// **Solo un trozo** (Android 0.241, `AccionesDeSecciones`): leer,
/// traducir, resumir o explicar una seccion, lo que empieza a media pagina,
/// el parrafo N o unos bloques, no la pagina entera.
pub const ACOTAR: &str = "texto_acotado";
/// **El texto con su estructura**: los bloques en orden de lectura, con sus
/// titulos, su pagina y su caja (para acotar despues con `texto_acotado`).
pub const ESTRUCTURA: &str = "texto_con_estructura";

/// Lo que se hace con el trozo.
pub const PARA: &[&str] = &["leer", "traducir", "resumir", "explicar"];
/// Hasta donde llega lo que empieza en una posicion.
pub const ALCANCES: &[&str] = &["seccion", "hasta_fin_de_pagina", "parrafo"];

/// Lo que se localiza por su papel.
pub const PAPELES: &[&str] = &[
    "texto",
    "titulo",
    "encabezados",
    "parrafo",
    "fecha",
    "firma",
];

/// Los tipos de [`FILTRAR`]: las secciones del chat y notas y listas.
pub const TIPOS_DE_FILTRO: &[&str] = &[
    "todo", "fotos", "videos", "archivos", "enlaces", "voz", "dibujos", "notas", "listas",
];

/// Lo que se puede hacer al anotar.
/// `flecha` (de un punto a otro) y `borrar_mio` (quitar lo que puso el
/// asistente, sin tocar lo del usuario) son del agente de la pildora
/// (Android `4ce6cbcb`, «dibujar en la capa de los visores»).
pub const TIPOS_DE_ANOTACION: &[&str] = &[
    "resaltar",
    "subrayar",
    "tachar",
    "nota",
    "encerrar",
    "marco",
    "dibujar",
    "flecha",
    "borrar_mio",
];

/// Los formatos de «Exportar» (los ids de `compartir`).
pub const FORMATOS: &[&str] = &[
    "pdf", "png", "jpg", "svg", "web", "dxf", "csv", "texto", "md", "original",
];

/// **La tabla de los documentos.** Una fila por herramienta.
pub const ACCIONES_DOCUMENTOS: &[Accion] = &[
    Accion {
        herramienta: TABLA,
        accion: TABLA,
        descripcion: "Pasa la tabla de una foto o un PDF (escaneado o no) a una tabla del chat o a un Excel. Las celdas las lee PinDesk; tu solo eliges destino, nombre y si la primera fila es cabecera.",
        categoria: Categoria::Notas,
        claves: &[
            "tabla",
            "excel",
            "xlsx",
            "hoja de calculo",
            "celdas",
            "columnas",
            "filas",
        ],
        fijos: "{}",
        params: &[
            d(
                r#""tabla""#,
                p(
                    "destino",
                    Tipo::Opciones(&["tabla", "excel"]),
                    false,
                    "tabla del chat o fichero Excel",
                ),
            ),
            p("nombre", Tipo::Texto, false, "nombre de la tabla"),
            p(
                "cabecera",
                Tipo::SiNo,
                false,
                "si la primera fila son titulos; omitir si no se sabe",
            ),
            p("archivo", Tipo::Texto, false, ARCHIVO),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "pagina del PDF, desde 1; omitir: la primera con tabla",
            ),
        ],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app y su resultado es la respuesta.
        hecho: "Hecho.",
    },
    Accion {
        herramienta: ANOTAR,
        accion: ANOTAR,
        descripcion: "Anota un PDF, Word o plano del chat en su capa de anotaciones (la del lapiz: se ve al abrirlo, sin el modo dibujo, y viaja al movil): resaltar, subrayar o tachar un texto; encerrar o marcar (marco) un texto o una zona; poner una nota; dibujar un trazo; una flecha de un punto a otro; o borrar_mio para quitar todo lo que puso el asistente (lo del usuario no se toca).",
        categoria: Categoria::Notas,
        claves: &[
            "resalta",
            "subraya",
            "tacha",
            "anota",
            "anotale",
            "encierra",
            "rodea",
            "circula",
            "marca en",
            "marca el",
            "marca la",
            "pon una nota",
            "ponle una nota",
            "nota en",
            "senala",
            "dibuja sobre",
            "dibuja en el plano",
            "dibuja en el pdf",
            "en la pagina",
            "pon una flecha",
            "senalalo con una flecha",
            "borra lo tuyo",
            "borra lo que pusiste",
            "quita lo que dibujaste",
        ],
        fijos: "{}",
        params: &[
            p(
                "tipo",
                Tipo::Opciones(TIPOS_DE_ANOTACION),
                true,
                "que se hace",
            ),
            p(
                "texto",
                Tipo::Texto,
                false,
                "el texto del documento sobre el que va (se busca)",
            ),
            p("nota", Tipo::Texto, false, "lo que dice la nota"),
            p("archivo", Tipo::Texto, false, ARCHIVO),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "pagina, desde 1; omitir: donde este el texto",
            ),
            p(
                "zona",
                Tipo::Numeros,
                false,
                "[x, y, ancho, alto] en fracciones 0-1 de la pagina o del plano, si no hay texto",
            ),
            p(
                "puntos",
                Tipo::Numeros,
                false,
                "dibujar: [x1, y1, x2, y2, ...] en fracciones 0-1; flecha: [desde_x, desde_y, hasta_x, hasta_y]",
            ),
            p(
                "color",
                Tipo::Texto,
                false,
                "amarillo, rojo, verde, azul... omitir: el de siempre",
            ),
        ],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app y su resultado es la respuesta.
        hecho: "Hecho.",
    },
    Accion {
        herramienta: BUSCAR_EN,
        accion: BUSCAR_EN,
        descripcion: "Busca un texto dentro de un plano (DWG/DXF), PDF o Word y abre el visor ahi, ampliado y marcado. Usala para «¿donde dice...?» o «llevame a...».",
        categoria: Categoria::Abrir,
        claves: &[
            "donde dice",
            "donde sale",
            "donde aparece",
            "donde pone",
            "busca en el plano",
            "busca en el pdf",
            "busca en el documento",
            "llevame",
            "lleva a",
            "encuentra en",
            "ubica",
            "localiza",
        ],
        fijos: "{}",
        params: &[
            p("texto", Tipo::Texto, true, "lo que se busca, tal cual"),
            p("archivo", Tipo::Texto, false, ARCHIVO),
            d(
                "true",
                p(
                    "abrir",
                    Tipo::SiNo,
                    false,
                    "abrir el visor en lo encontrado",
                ),
            ),
        ],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app y su resultado es la respuesta.
        hecho: "Hecho.",
    },
    Accion {
        herramienta: ABRIR,
        accion: ABRIR,
        descripcion: "Abre un documento, plano, Excel o imagen de los chats del usuario por su nombre o de que trata. Si hay varios parecidos te los dice para que preguntes cual.",
        categoria: Categoria::Abrir,
        claves: &[
            "abre el",
            "abre la",
            "abre mi",
            "abreme",
            "abrir el",
            "abrir la",
            "muestrame el",
            "muestrame la",
            "ensename el",
            "ensename la",
            "plano de",
            "pdf de",
            "documento de",
            "archivo de",
            "excel de",
        ],
        fijos: "{}",
        params: &[p(
            "descripcion",
            Tipo::Texto,
            true,
            "el nombre o lo que trata, con las palabras del usuario",
        )],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app y su resultado es la respuesta.
        hecho: "Hecho.",
    },
    Accion {
        herramienta: EXPORTAR,
        accion: EXPORTAR,
        descripcion: "Exporta un documento, plano, Excel o imagen (con lo anotado) en otro formato y lo deja en el chat.",
        categoria: Categoria::Abrir,
        claves: &[
            "exporta",
            "exportar",
            "exportalo",
            "guarda como",
            "guardalo como",
            "convierte a",
            "convertir a",
            "pasalo a",
            "en pdf",
            "a pdf",
            "a png",
            "a dxf",
            "como imagen",
            "en png",
        ],
        fijos: "{}",
        params: &[
            p("formato", Tipo::Opciones(FORMATOS), true, "el formato"),
            p("archivo", Tipo::Texto, false, ARCHIVO),
        ],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app y su resultado es la respuesta.
        hecho: "Hecho.",
    },
    // Anotar con cabeza (15-oct, `crate::anotacion`): lo hace el ejecutor del
    // chat (`asistente/anotar_inteligente.rs`), que le pasa el texto con
    // posiciones a un modelo y pinta en la capa lo que vuelve.
    Accion {
        herramienta: crate::anotacion::NOMBRE,
        accion: crate::anotacion::NOMBRE,
        descripcion: "Anota con criterio un PDF, Word, PowerPoint, Excel, foto/escaneo o plano: lee el texto de la pagina y pone en su capa \
                      recuadros sobre lo importante con la explicacion al margen, pasos numerados, errores con su correccion, \
                      el resumen de la pagina o de cada seccion, un glosario o preguntas de repaso. Usala para «señalame lo importante», \
                      «explicame esta formula al costado», «marca los errores», «resume cada seccion al margen». \
                      Para resaltar o encerrar un texto concreto que dice el usuario, anotar_documento.",
        categoria: Categoria::Notas,
        // Sin claves a proposito: es solo para la nube (Claude, DeepSeek), que
        // recibe el catalogo entero y la elige por su descripcion; la
        // seleccion por palabras del modelo local no la ofrece (el usuario,
        // 15-oct: «la IA local, aun dejala ahi, no la toques»).
        claves: &[],
        fijos: "{}",
        params: &[
            p(
                "pedido",
                Tipo::Texto,
                true,
                "lo que pidio el usuario, con sus palabras",
            ),
            p(
                "modo",
                Tipo::Opciones(&[
                    "importante",
                    "pasos",
                    "errores",
                    "resumen",
                    "glosario",
                    "preguntas",
                    "explicar",
                    "mixto",
                ]),
                false,
                "que anotar; omitir: lo decide el pedido",
            ),
            p(
                "foco",
                Tipo::Texto,
                false,
                "el trozo exacto a explicar (una formula, una frase), si el usuario lo dijo",
            ),
            p("archivo", Tipo::Texto, false, ARCHIVO),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "pagina desde 1; omitir: la que el usuario tiene abierta (o la 1)",
            ),
            p(
                "hasta",
                Tipo::Entero,
                false,
                "ultima pagina, para anotar varias seguidas (como mucho 5)",
            ),
            p(
                "celdas",
                Tipo::Texto,
                false,
                "en un Excel, el rango a mirar (\"A1:F40\"); omitir: lo usado de la hoja",
            ),
            p(
                "hoja",
                Tipo::Texto,
                false,
                "en un Excel, el nombre de la hoja; omitir: la primera",
            ),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
    Accion {
        herramienta: PROPONER,
        accion: PROPONER,
        descripcion: "Propone cambios a un Excel (.xlsx), CSV, Word (.docx), texto o nota (.txt, .md) del usuario: PinDesk hace una COPIA con los cambios y el usuario la acepta o la rechaza (aceptada, entra como «Nombre (revisado).ext» en el mismo chat; el original no se toca nunca). Un plano, un Revit o un PDF no se cambian: analizalos y di que cambiarias.",
        categoria: Categoria::Notas,
        claves: &[
            "propon cambios",
            "proponme cambios",
            "propon mejoras",
            "corrige el",
            "corrige la",
            "corrigelo",
            "mejora el documento",
            "mejora el excel",
            "mejora el texto",
            "cambia la celda",
            "cambia el valor",
            "revisa y corrige",
            "editalo",
            "edita el",
        ],
        fijos: "{}",
        params: &[
            p("archivo", Tipo::Texto, false, ARCHIVO),
            p(
                "cambios",
                Tipo::Textos,
                true,
                "un cambio por elemento: en un Excel o CSV «B3 = 150» o «Hoja2!C4 = Pagado» (sin formulas); en un Word, texto o nota «texto exacto de ahora => texto nuevo» (de un solo parrafo)",
            ),
            p("motivo", Tipo::Texto, false, "por que, en una frase"),
        ],
        confirmar: None,
        // Lo hace `documentos_acciones` de la app: el usuario decide luego.
        hecho: "Hecho.",
    },
    Accion {
        herramienta: FILTRAR,
        accion: FILTRAR,
        descripcion: "Filtra lo de los chats del usuario y dice que hay: por seccion (fotos, videos, archivos, enlaces, voz, dibujos, notas, listas), por tipo de archivo (pdf, word, excel, dwg...), por fechas dichas («hoy», «la semana pasada», «los ultimos 7 dias», «en octubre») y por un texto. Usala para «enseñame solo los PDF», «filtra los archivos de la obra a solo Excel» o «mis notas de la semana pasada». Devuelve cuantos y los primeros; si son de un solo chat, lo abre.",
        categoria: Categoria::Abrir,
        claves: &[
            "filtra",
            "filtrame",
            "solo los pdf",
            "solo pdf",
            "solo los excel",
            "solo las fotos",
            "solo los archivos",
            "enseñame solo",
            "ensename solo",
            "muestrame solo",
            "mis notas de",
            "mis archivos de",
            "de la semana pasada",
            "de este mes",
        ],
        fijos: "{}",
        params: &[
            p(
                "tipo",
                Tipo::Opciones(TIPOS_DE_FILTRO),
                false,
                "que seccion; omitir: todo (o archivos si se dice un tipo de archivo)",
            ),
            p(
                "extension",
                Tipo::Texto,
                false,
                "tipo de archivo: pdf, word, excel, dwg, powerpoint... (varios con comas)",
            ),
            p(
                "fechas",
                Tipo::Texto,
                false,
                "las fechas como las dijo: «hoy», «ayer», «esta semana», «la semana pasada», «este mes», «los ultimos 7 dias», «en octubre»",
            ),
            p(
                "consulta",
                Tipo::Texto,
                false,
                "un texto que tiene que salir en el nombre o en lo escrito",
            ),
            p(
                "chat",
                Tipo::Texto,
                false,
                "el chat por su nombre; omitir: todos",
            ),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
    Accion {
        herramienta: LOCALIZAR,
        accion: LOCALIZAR,
        descripcion: "Localiza en un PDF del chat (o el de delante) lo que nombra el usuario, sin capturas: un texto, o por su papel el título, los encabezados, el párrafo N, la fecha o la firma. Lee la capa de texto del PDF (o, si es escaneado, el OCR de la hoja) y da cada hallazgo con su página y su zona [x, y, ancho, alto] en fracciones: con eso, anotar_documento lo subraya, resalta o encierra exacto. Ejemplo: «subraya el título» → localizar_en_documento(que=titulo) y luego anotar_documento(tipo=subrayar, pagina=1, zona=[…]).",
        categoria: Categoria::Notas,
        claves: &[
            "subraya el titulo",
            "el titulo",
            "los encabezados",
            "el parrafo",
            "la firma",
            "la fecha",
            "localiza",
            "donde esta",
        ],
        fijos: "{}",
        params: &[
            p(
                "que",
                Tipo::Opciones(PAPELES),
                true,
                "qué se busca: un texto o su papel",
            ),
            p(
                "texto",
                Tipo::Texto,
                false,
                "con que=texto: lo que hay que encontrar, tal cual o un trozo",
            ),
            p("n", Tipo::Entero, false, "con que=parrafo: cuál, desde 1"),
            p("archivo", Tipo::Texto, false, ARCHIVO),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "solo en esta página, desde 1",
            ),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
    Accion {
        herramienta: ACOTAR,
        accion: ACOTAR,
        descripcion: "Da SOLO un trozo de un PDF (el de delante o uno del chat) para leerlo, traducirlo, resumirlo o explicarlo, no la página entera: una sección por su nombre o su número (hasta la siguiente de su nivel, aunque cruce páginas), lo que empieza a una altura de la hoja (posicion=mitad o 0.4; alcance=seccion, hasta_fin_de_pagina o parrafo), el párrafo N de una página (-1 el último) o unos bloques de texto_con_estructura (bloques=B3-B5). Devuelve el texto del trozo y qué es: haz con él lo pedido y di qué tomaste. Ejemplos: «tradúceme la sección 3.2» → texto_acotado(seccion=3.2, para=traducir); «tradúceme desde la mitad de la página 4» → texto_acotado(pagina=4, posicion=mitad, alcance=hasta_fin_de_pagina, para=traducir).",
        categoria: Categoria::Notas,
        claves: &[
            "esta seccion",
            "la seccion",
            "el apartado",
            "el capitulo",
            "el parrafo",
            "desde la mitad",
            "this section",
            "the paragraph",
        ],
        fijos: "{}",
        params: &[
            p(
                "para",
                Tipo::Opciones(PARA),
                true,
                "qué hace el usuario con el trozo",
            ),
            p(
                "seccion",
                Tipo::Texto,
                false,
                "el nombre o el número de la sección («3.2», «Metodología», «capítulo IV»)",
            ),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "la página, desde 1 (con posicion o parrafo)",
            ),
            p(
                "posicion",
                Tipo::Texto,
                false,
                "dónde empieza en la hoja: arriba, mitad, abajo o una fracción (0.4)",
            ),
            p(
                "alcance",
                Tipo::Opciones(ALCANCES),
                false,
                "con posicion: hasta dónde (de serie, la sección)",
            ),
            p(
                "parrafo",
                Tipo::Entero,
                false,
                "el párrafo N de la página (-1 el último)",
            ),
            p(
                "bloques",
                Tipo::Texto,
                false,
                "ids de texto_con_estructura: «B3», «B3-B5»",
            ),
            p(
                "idioma",
                Tipo::Texto,
                false,
                "con para=traducir: a qué idioma",
            ),
            p("archivo", Tipo::Texto, false, ARCHIVO),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
    Accion {
        herramienta: ESTRUCTURA,
        accion: ESTRUCTURA,
        descripcion: "Da el texto de unas páginas de un PDF (el de delante o uno del chat) con su estructura: cada bloque en orden de lectura con su id (B1, B2…), si es título y de qué nivel, su página y su caja. Úsala para saber dónde empieza y acaba algo antes de texto_acotado.",
        categoria: Categoria::Notas,
        claves: &["estructura", "titulos del documento", "indice"],
        fijos: "{}",
        params: &[
            p("pagina", Tipo::Entero, false, "desde esta página, desde 1"),
            p(
                "hasta",
                Tipo::Entero,
                false,
                "hasta esta página (de serie, la misma)",
            ),
            p("archivo", Tipo::Texto, false, ARCHIVO),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
    // La hoja al lienzo (14-oct): solo para la nube (`crate::hoja`); la hace
    // el ejecutor del chat (`asistente/hoja_a_lienzo.rs`), no se manda.
    Accion {
        herramienta: crate::hoja::NOMBRE,
        accion: crate::hoja::NOMBRE,
        descripcion: "Pasa al lienzo una hoja (foto, escaneo o pagina de un PDF) interpretandola: parrafos y titulos como texto, tablas como tabla, formulas como ecuacion, fotos recortadas y rayas, en su sitio y en orden de lectura. Usala para «pasa esta hoja/foto/pagina al lienzo» o «digitaliza esto» (mejor que calcarla si tiene texto).",
        categoria: Categoria::Notas,
        claves: &[
            "digitaliza",
            "hoja al lienzo",
            "pagina al lienzo",
            "escaneo al lienzo",
            "hoja en el lienzo",
            "pasa la hoja",
            "pasa esta hoja",
        ],
        fijos: "{}",
        params: &[
            p(
                "archivo",
                Tipo::Texto,
                false,
                "la foto o el PDF (nombre o descripcion); omitir: la imagen o el PDF mas reciente del chat",
            ),
            p(
                "pagina",
                Tipo::Entero,
                false,
                "pagina del PDF, desde 1; omitir: la primera",
            ),
            p(
                "ancho",
                Tipo::Entero,
                false,
                "ancho de la hoja en el lienzo en px; omitir: 1000",
            ),
            d(
                r#""editable""#,
                p(
                    "modo",
                    Tipo::Opciones(&["editable", "fiel"]),
                    false,
                    "editable: texto corrido y tablas; fiel: cada renglon en su sitio exacto",
                ),
            ),
        ],
        confirmar: None,
        hecho: "Hecho.",
    },
];

/// Si la herramienta es de esta tabla (la hace el ejecutor del chat, no se
/// manda como pedido).
pub fn es_de_documentos(herramienta: &str) -> bool {
    ACCIONES_DOCUMENTOS
        .iter()
        .any(|a| a.herramienta == herramienta)
}

/// **Para una pregunta** («¿donde dice JR. ANTISUYO en el plano?»): las de
/// esta tabla que encajan bien (una frase entera de sus claves). La
/// seleccion las pone antes que la ayuda, que si no se queda sola.
pub fn para_una_pregunta(q: &str) -> Vec<&'static Accion> {
    ACCIONES_DOCUMENTOS
        .iter()
        .filter(|a| {
            a.herramienta == BUSCAR_EN && a.claves.iter().any(|c| c.contains(' ') && q.contains(c))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Map, Value, json};

    use super::*;
    use crate::acciones::{herramienta, por_nombre, validar};

    fn args(s: &str) -> Map<String, Value> {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn salen_de_la_misma_tabla_y_no_chocan_con_las_de_la_app() {
        let mut nombres: Vec<&str> = crate::acciones::todas().map(|a| a.herramienta).collect();
        let n = nombres.len();
        nombres.sort();
        nombres.dedup();
        assert_eq!(nombres.len(), n, "un nombre repetido");
        for a in ACCIONES_DOCUMENTOS {
            assert!(por_nombre(a.herramienta).is_some());
            assert!(es_de_documentos(a.herramienta));
            let h = herramienta(a);
            assert_eq!(h.parametros["type"], "object", "{}", a.herramienta);
        }
        assert!(!es_de_documentos("abrir_fichero"));
        // Estan en el catalogo que se le da a la nube.
        let cat: Vec<String> = crate::herramientas::catalogo()
            .into_iter()
            .map(|h| h.nombre)
            .collect();
        for a in ACCIONES_DOCUMENTOS {
            assert!(
                cat.contains(&a.herramienta.to_string()),
                "{}",
                a.herramienta
            );
        }
    }

    #[test]
    fn la_validacion_es_la_comun() {
        let t = validar(
            por_nombre(TABLA).unwrap(),
            &args(r#"{"destino":"Excel","nombre":"Costos"}"#),
        )
        .unwrap();
        assert_eq!(t.pedido["destino"], "excel");
        let t = validar(por_nombre(TABLA).unwrap(), &Map::new()).unwrap();
        assert_eq!(t.pedido["destino"], "tabla");
        let a = validar(
            por_nombre(ANOTAR).unwrap(),
            &args(r#"{"tipo":"resaltar","texto":"JR. ANTISUYO","zona":[[0.1,0.2],[0.3,0.4]]}"#),
        )
        .unwrap();
        assert_eq!(a.pedido["zona"], json!([0.1, 0.2, 0.3, 0.4]));
        // Una zona escrita como texto tambien vale.
        let a = validar(
            por_nombre(ANOTAR).unwrap(),
            &args(r#"{"tipo":"encerrar","zona":"[0.1, 0.2, 0.3, 0.4]"}"#),
        )
        .unwrap();
        assert_eq!(a.pedido["zona"], json!([0.1, 0.2, 0.3, 0.4]));
        let b = validar(
            por_nombre(BUSCAR_EN).unwrap(),
            &args(r#"{"texto":"JR. ANTISUYO"}"#),
        )
        .unwrap();
        assert_eq!(b.pedido["abrir"], true);
        assert!(b.confirmar.is_none());
        // Casos negativos: lo que falta o no se entiende no pasa.
        assert!(validar(por_nombre(ANOTAR).unwrap(), &args(r#"{"tipo":"pintar"}"#)).is_err());
        assert!(
            validar(
                por_nombre(ANOTAR).unwrap(),
                &args(r#"{"tipo":"nota","zona":["a"]}"#)
            )
            .is_err()
        );
        assert!(validar(por_nombre(BUSCAR_EN).unwrap(), &Map::new()).is_err());
        assert!(
            validar(
                por_nombre(EXPORTAR).unwrap(),
                &args(r#"{"formato":"docx"}"#)
            )
            .is_err()
        );
        assert!(validar(por_nombre(ABRIR).unwrap(), &args(r#"{"descripcion":"  "}"#)).is_err());
    }

    #[test]
    fn una_pregunta_de_donde_dice_trae_la_busqueda() {
        let q = crate::acciones::normalizar("¿Dónde dice JR. ANTISUYO en el plano?");
        let n: Vec<&str> = para_una_pregunta(&q)
            .iter()
            .map(|a| a.herramienta)
            .collect();
        assert_eq!(n, vec![BUSCAR_EN]);
        assert!(para_una_pregunta("como hago una captura").is_empty());
    }
}
